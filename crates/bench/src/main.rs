use std::env;
use std::error::Error;
use std::io;
use std::process::ExitCode;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use openfovea_bench::{
    GazeSample, PixelPosition, RefusedLine, ScreenSize, SessionResult, Setup, ShownTarget,
    read_samples,
};
use openfovea_overlay::{Session, Target, screens, show_targets};

const USAGE: &str =
    "usage: <tracker> | openfovea-bench <screen> <width_cm> <height_cm> <distance_cm>";
const COLUMNS_PERCENT: [u32; 5] = [5, 28, 50, 72, 95];
const ROWS_PERCENT: [u32; 4] = [5, 35, 65, 95];
const LONGEST_SILENCE: Duration = Duration::from_secs(1);

type Line = Result<GazeSample, RefusedLine>;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let screens = screens()?;
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [number, width_cm, height_cm, distance_cm] = arguments.as_slice() else {
        println!("{USAGE}");
        for (number, screen) in screens.iter().enumerate() {
            let (width_px, height_px) = (screen.width_px(), screen.height_px());
            println!("screen {number}: {width_px} x {height_px} px");
        }
        return Ok(());
    };
    let screen = screens
        .get(number.parse::<usize>()?)
        .ok_or("no such screen")?;
    let size = ScreenSize {
        width_cm: width_cm.parse()?,
        height_cm: height_cm.parse()?,
    };
    let (width_px, height_px) = (screen.width_px(), screen.height_px());
    let setup = Setup::new(width_px, height_px, size, distance_cm.parse()?)?;

    eprintln!(
        "waiting for the tracker, then look at each target until it moves. Esc or a click ends it"
    );
    let lines = read_in_background();
    lines.recv().map_err(|_| "the tracker sent nothing")??;
    let Session::Finished(shown) = show_targets(screen, &targets(width_px, height_px))? else {
        return Err("no result: Esc was pressed or another window took the focus".into());
    };
    let shown: Vec<ShownTarget> = shown.into_iter().map(as_measured).collect();
    let end_ms = shown
        .iter()
        .map(ShownTarget::counts_until_ms)
        .fold(0.0, f64::max);
    let samples = collect(&lines, end_ms)?;
    println!("{}", SessionResult::measure(setup, &shown, &samples));
    Ok(())
}

fn targets(width_px: u32, height_px: u32) -> Vec<Target> {
    ROWS_PERCENT
        .into_iter()
        .flat_map(|down| {
            COLUMNS_PERCENT.map(|across| Target {
                x_px: width_px * across / 100,
                y_px: height_px * down / 100,
            })
        })
        .collect()
}

fn as_measured(shown: openfovea_overlay::ShownTarget) -> ShownTarget {
    ShownTarget {
        position: PixelPosition {
            x_px: f64::from(shown.target.x_px),
            y_px: f64::from(shown.target.y_px),
        },
        appeared_ms: shown.appeared.as_secs_f64() * 1000.0,
    }
}

fn read_in_background() -> Receiver<Line> {
    let (sender, lines) = mpsc::channel();
    thread::spawn(move || {
        for line in read_samples(io::stdin().lock()) {
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    lines
}

fn collect(lines: &Receiver<Line>, end_ms: f64) -> Result<Vec<GazeSample>, RefusedLine> {
    let mut samples = Vec::new();
    while let Ok(line) = lines.recv_timeout(LONGEST_SILENCE) {
        let sample = line?;
        samples.push(sample);
        if sample.time_ms() > end_ms {
            break;
        }
    }
    Ok(samples)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn sent(input: &str) -> (mpsc::Sender<Line>, Receiver<Line>) {
        let (sender, lines) = mpsc::channel();
        for line in read_samples(input.as_bytes()) {
            sender.send(line).unwrap();
        }
        (sender, lines)
    }

    fn times_ms(samples: &[GazeSample]) -> Vec<f64> {
        samples.iter().map(GazeSample::time_ms).collect()
    }

    #[test]
    fn targets_reach_every_region_and_stay_on_the_screen() {
        for (width_px, height_px) in [(1920, 1080), (2560, 1440), (1366, 768)] {
            let targets = targets(width_px, height_px);
            assert_eq!(targets.len(), 20);
            let regions: HashSet<(u32, u32)> = targets
                .iter()
                .map(|target| (target.x_px * 3 / width_px, target.y_px * 3 / height_px))
                .collect();
            assert_eq!(regions.len(), 9);
            assert!(regions.iter().all(|&(across, down)| across < 3 && down < 3));
        }
    }

    #[test]
    fn a_target_keeps_its_place_and_its_time_in_milliseconds() {
        let shown = openfovea_overlay::ShownTarget {
            target: Target { x_px: 12, y_px: 34 },
            appeared: Duration::from_micros(81_234_500),
        };
        let position = PixelPosition {
            x_px: 12.0,
            y_px: 34.0,
        };
        let expected = ShownTarget {
            position,
            appeared_ms: 81_234.5,
        };
        assert_eq!(as_measured(shown), expected);
    }

    #[test]
    fn collecting_stops_once_the_tracker_has_passed_the_end() {
        let (_still_running, lines) = sent("10,1,1\n20,,\n30,1,1\n31,1,1\n40,1,1\n");
        let samples = collect(&lines, 30.0).unwrap();
        assert_eq!(times_ms(&samples), [10.0, 20.0, 30.0, 31.0]);
    }

    #[test]
    fn a_tracker_that_stops_or_goes_silent_keeps_what_it_sent() {
        let (running, lines) = sent("10,1,1\n20,1,1\n");
        let silent = collect(&lines, 30.0).unwrap();
        assert_eq!(times_ms(&silent), [10.0, 20.0]);
        drop(running);
        assert_eq!(collect(&lines, 30.0).unwrap(), []);
    }

    #[test]
    fn a_line_that_cannot_be_read_stops_the_run() {
        let (_still_running, lines) = sent("10,1,1\nx\n30,1,1\n");
        assert_eq!(collect(&lines, 20.0).unwrap_err().number, 2);
    }
}
