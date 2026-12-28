use std::time::Duration;

use openfovea_core::{FullFrame, Point};
use zeroize::Zeroizing;

use crate::eye_pictures::{COLUMNS, EyeCorners, EyePictures, ROWS};

pub const WIDTH: u32 = 700;
pub const HEIGHT: u32 = 600;

#[derive(Clone, Copy)]
pub struct Face {
    pub middle: Point,
    pub eye_distance_px: f32,
    pub tilt_deg: f32,
    pub light_from_left: f32,
}

pub const FACE: Face = Face {
    middle: Point { x: 340.0, y: 290.0 },
    eye_distance_px: 200.0,
    tilt_deg: 0.0,
    light_from_left: 0.0,
};

impl Face {
    fn point(&self, across: f32, down: f32) -> Point {
        let (sin, cos) = self.tilt_deg.to_radians().sin_cos();
        Point {
            x: self.middle.x + (across * cos - down * sin) * self.eye_distance_px,
            y: self.middle.y + (across * sin + down * cos) * self.eye_distance_px,
        }
    }

    pub fn corners(&self) -> EyeCorners {
        let on_eye_line = [(-0.7, 0.02), (-0.3, -0.02), (0.3, -0.02), (0.7, 0.02)];
        EyeCorners {
            from_left_to_right: on_eye_line.map(|(across, down)| self.point(across, down)),
        }
    }

    fn brightness(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x - self.middle.x, y - self.middle.y);
        let (sin, cos) = self.tilt_deg.to_radians().sin_cos();
        let across = (x * cos + y * sin) / self.eye_distance_px;
        let down = (y * cos - x * sin) / self.eye_distance_px;
        let from_eye = across.abs() - 0.5;
        let spot = |at: (f32, f32), size: f32| {
            let squares = (from_eye - at.0).powi(2) + (down - at.1).powi(2);
            (-squares / (2.0 * size * size)).exp()
        };
        let skin_and_eye =
            150.0 - 110.0 * spot((0.05, 0.01), 0.06) + 60.0 * spot((-0.12, 0.0), 0.05);
        skin_and_eye * (self.light_from_left * across).exp()
    }

    pub fn frame(&self) -> FullFrame {
        let pixels = (0..HEIGHT)
            .flat_map(|y| (0..WIDTH).map(move |x| (x as f32 + 0.5, y as f32 + 0.5)))
            .map(|(x, y)| self.brightness(x, y) as u8)
            .collect();
        FullFrame::new(pixels, WIDTH, HEIGHT, Duration::ZERO).unwrap()
    }

    pub fn pictures(&self) -> EyePictures {
        EyePictures::cut(self.frame(), self.corners()).unwrap()
    }
}

pub fn weights(count: usize) -> Vec<u8> {
    let mut last: u64 = 1;
    (0..count)
        .map(|_| {
            last = (last * 1_103_515_245 + 12_345) % (1 << 31);
            (last as f64 / f64::from(1_u32 << 31) - 0.5) * 0.3
        })
        .flat_map(|weight| (weight as f32).to_le_bytes())
        .collect()
}

pub fn pictures() -> EyePictures {
    let picture = |eye: usize| {
        let values = (0..ROWS)
            .flat_map(|row| (0..COLUMNS).map(move |column| (row * 7 + column * 13 + eye * 5) % 17));
        values.map(|value| value as f32 / 8.0 - 1.0).collect()
    };
    EyePictures {
        eyes: Zeroizing::new([picture(0), picture(1)]),
        corners: [-0.5, -0.375, -0.25, -0.125, 0.0, 0.125, 0.25, 0.375],
    }
}
