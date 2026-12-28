use std::hint::black_box;
use std::time::{Duration, Instant};

use openfovea_core::{FullFrame, Point};
use openfovea_vision::{EyeCorners, EyeNetwork, EyePictures};

const WIDTH: u32 = 700;
const HEIGHT: u32 = 600;
const WEIGHT_COUNT: usize = 515_624;
const PICTURES: usize = 300;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut last: u64 = 1;
    let weights: Vec<u8> = (0..WEIGHT_COUNT)
        .map(|_| {
            last = (last * 1_103_515_245 + 12_345) % (1 << 31);
            (last as f64 / f64::from(1_u32 << 31) - 0.5) * 0.3
        })
        .flat_map(|weight| (weight as f32).to_le_bytes())
        .collect();
    let network = EyeNetwork::from_weights(&weights)?;
    let corners = EyeCorners {
        from_left_to_right: [207.0, 287.0, 393.0, 473.0].map(|x| Point { x, y: 300.0 }),
    };

    let mut cutting_ms = Vec::with_capacity(PICTURES);
    let mut network_ms = Vec::with_capacity(PICTURES);
    for picture in 0..PICTURES {
        let pixels = (0..WIDTH * HEIGHT).map(|n| (n * 31 % 251 + picture as u32 % 5) as u8);
        let frame = FullFrame::new(pixels.collect(), WIDTH, HEIGHT, Duration::ZERO)?;
        let started = Instant::now();
        let eyes = EyePictures::cut(frame, corners)?;
        let cut = Instant::now();
        black_box(network.numbers(&eyes));
        cutting_ms.push((cut - started).as_secs_f64() * 1000.0);
        network_ms.push(cut.elapsed().as_secs_f64() * 1000.0);
    }
    for (name, mut ms) in [("cutting", cutting_ms), ("network", network_ms)] {
        ms.sort_by(f64::total_cmp);
        let (median, late) = (ms[PICTURES / 2], ms[PICTURES * 95 / 100]);
        println!("{name}: {median:.2} ms, 95% within {late:.2} ms");
    }
    Ok(())
}
