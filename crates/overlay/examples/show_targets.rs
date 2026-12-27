use std::env;
use std::error::Error;

use openfovea_overlay::{Session, Target, screens, show_targets};

fn main() -> Result<(), Box<dyn Error>> {
    let screens = screens()?;
    for (number, screen) in screens.iter().enumerate() {
        println!(
            "screen {number}: {} x {} px",
            screen.width_px(),
            screen.height_px()
        );
    }
    let Some(number) = env::args().nth(1) else {
        println!("give a screen number to show nine targets on it for 18 seconds, Esc ends it");
        return Ok(());
    };
    let screen = screens
        .get(number.parse::<usize>()?)
        .ok_or("no such screen")?;

    let (right, bottom) = (screen.width_px() - 1, screen.height_px() - 1);
    let targets: Vec<Target> = [0, bottom / 2, bottom]
        .into_iter()
        .flat_map(|y_px| [0, right / 2, right].map(|x_px| Target { x_px, y_px }))
        .collect();
    match show_targets(screen, &targets)? {
        Session::Finished(shown) => {
            for shown in shown {
                let Target { x_px, y_px } = shown.target;
                println!("{:.4} s  {x_px}, {y_px} px", shown.appeared.as_secs_f64());
            }
        }
        Session::Ended => println!("ended early"),
    }
    Ok(())
}
