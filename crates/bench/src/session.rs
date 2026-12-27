use std::fmt;
use std::ops::RangeInclusive;

use openfovea_core::FromScreenCentre;

use crate::accuracy::{Accuracy, EyePosition, Fixation, Sample, ScreenSize};
use crate::samples::{GazeSample, PixelPosition};

const COUNTED_MS_AFTER_TARGET: RangeInclusive<f64> = 800.0..=1800.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setup {
    width_px: f64,
    height_px: f64,
    screen: ScreenSize,
    eye: EyePosition,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SetupError {
    pub measure: &'static str,
    pub value: f64,
}

impl fmt::Display for SetupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} is {} but has to be a finite number above zero",
            self.measure, self.value
        )
    }
}

impl std::error::Error for SetupError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShownTarget {
    pub position: PixelPosition,
    pub appeared_ms: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SessionResult {
    pub setup: Setup,
    pub targets: usize,
    pub targets_without_gaze: usize,
    pub samples: usize,
    pub lost_samples: usize,
    pub accuracy: Option<Accuracy>,
}

impl ShownTarget {
    pub fn counts_until_ms(&self) -> f64 {
        self.appeared_ms + COUNTED_MS_AFTER_TARGET.end()
    }
}

impl Setup {
    pub fn new(
        width_px: u32,
        height_px: u32,
        screen: ScreenSize,
        viewing_distance_cm: f64,
    ) -> Result<Self, SetupError> {
        let (width_px, height_px) = (f64::from(width_px), f64::from(height_px));
        for (measure, value) in [
            ("screen width in pixels", width_px),
            ("screen height in pixels", height_px),
            ("screen width in cm", screen.width_cm),
            ("screen height in cm", screen.height_cm),
            ("viewing distance in cm", viewing_distance_cm),
        ] {
            if !(value.is_finite() && value > 0.0) {
                return Err(SetupError { measure, value });
            }
        }
        Ok(Self {
            width_px,
            height_px,
            screen,
            eye: EyePosition {
                in_front_of: FromScreenCentre {
                    right_cm: 0.0,
                    up_cm: 0.0,
                },
                distance_cm: viewing_distance_cm,
            },
        })
    }

    fn on_screen(&self, position: PixelPosition) -> FromScreenCentre {
        FromScreenCentre {
            right_cm: (position.x_px / self.width_px - 0.5) * self.screen.width_cm,
            up_cm: (0.5 - position.y_px / self.height_px) * self.screen.height_cm,
        }
    }

    fn fixation(&self, target: &ShownTarget, samples: &[GazeSample]) -> Fixation {
        let counted = samples.iter().filter(|sample| {
            COUNTED_MS_AFTER_TARGET.contains(&(sample.time_ms - target.appeared_ms))
        });
        Fixation {
            target: self.on_screen(target.position),
            samples: counted
                .map(|sample| {
                    sample.gaze.map(|gaze| Sample {
                        gaze: self.on_screen(gaze),
                        eye: self.eye,
                    })
                })
                .collect(),
        }
    }
}

impl SessionResult {
    pub fn measure(setup: Setup, targets: &[ShownTarget], samples: &[GazeSample]) -> Self {
        let fixations: Vec<Fixation> = targets
            .iter()
            .map(|target| setup.fixation(target, samples))
            .collect();
        let counted = || fixations.iter().flat_map(|fixation| &fixation.samples);
        Self {
            setup,
            targets: targets.len(),
            targets_without_gaze: fixations
                .iter()
                .filter(|fixation| fixation.samples.iter().all(Option::is_none))
                .count(),
            samples: counted().count(),
            lost_samples: counted().filter(|sample| sample.is_none()).count(),
            accuracy: Accuracy::measure(setup.screen, &fixations),
        }
    }
}

impl fmt::Display for SessionResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Setup {
            width_px,
            height_px,
            screen,
            eye,
        } = self.setup;
        writeln!(
            f,
            "screen: {width_px} x {height_px} px, {} x {} cm",
            screen.width_cm, screen.height_cm
        )?;
        writeln!(
            f,
            "eye position: assumed {} cm in front of the screen centre",
            eye.distance_cm
        )?;
        writeln!(
            f,
            "targets without gaze: {} of {}",
            self.targets_without_gaze, self.targets
        )?;
        writeln!(f, "lost samples: {} of {}", self.lost_samples, self.samples)?;
        let Some(accuracy) = &self.accuracy else {
            return f.write_str("no result: not one target has gaze");
        };
        writeln!(f, "median error: {:.3} deg", accuracy.median_deg)?;
        writeln!(f, "95th percentile: {:.3} deg", accuracy.p95_deg)?;
        writeln!(f, "RMS-S2S: {}", degrees_or_none(accuracy.rms_s2s_deg))?;
        writeln!(f, "SD: {}", degrees_or_none(accuracy.sd_deg))?;
        f.write_str("median error per screen region:")?;
        for row in accuracy.median_deg_from_top_left {
            let [left, middle, right] = row.map(degrees_or_none);
            write!(f, "\n{left:>12}{middle:>12}{right:>12}")?;
        }
        Ok(())
    }
}

fn degrees_or_none(value: Option<f64>) -> String {
    value.map_or_else(|| "none".to_owned(), |degrees| format!("{degrees:.3} deg"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples::read_samples;

    const SCREEN: ScreenSize = ScreenSize {
        width_cm: 100.0,
        height_cm: 50.0,
    };
    const DISTANCE_CM: f64 = 50.0;
    const CENTRE: PixelPosition = at(1000.0, 500.0);

    const fn at(x_px: f64, y_px: f64) -> PixelPosition {
        PixelPosition { x_px, y_px }
    }

    fn shown(position: PixelPosition, appeared_ms: f64) -> ShownTarget {
        ShownTarget {
            position,
            appeared_ms,
        }
    }

    fn measure(targets: &[ShownTarget], input: &str) -> SessionResult {
        let setup = Setup::new(2000, 1000, SCREEN, DISTANCE_CM).unwrap();
        let samples: Vec<GazeSample> = read_samples(input.as_bytes()).map(Result::unwrap).collect();
        SessionResult::measure(setup, targets, &samples)
    }

    #[test]
    fn a_target_counts_until_1800_ms_after_it_appeared() {
        let position = PixelPosition {
            x_px: 0.0,
            y_px: 0.0,
        };
        let shown = ShownTarget {
            position,
            appeared_ms: 500.0,
        };
        assert_eq!(shown.counts_until_ms(), 2300.0);
    }

    #[test]
    fn refuses_a_setup_that_is_not_above_zero_and_finite() {
        let refused = |width_px, height_px, width_cm, height_cm, distance_cm| {
            let screen = ScreenSize {
                width_cm,
                height_cm,
            };
            Setup::new(width_px, height_px, screen, distance_cm)
                .unwrap_err()
                .measure
        };
        assert_eq!(refused(0, 1, 1.0, 1.0, 1.0), "screen width in pixels");
        assert_eq!(refused(1, 0, 1.0, 1.0, 1.0), "screen height in pixels");
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(refused(1, 1, bad, 1.0, 1.0), "screen width in cm");
            assert_eq!(refused(1, 1, 1.0, bad, 1.0), "screen height in cm");
            assert_eq!(refused(1, 1, 1.0, 1.0, bad), "viewing distance in cm");
        }
    }

    #[test]
    fn pixels_count_from_the_top_left_corner_and_cm_from_the_centre() {
        let setup = Setup::new(2000, 1000, SCREEN, DISTANCE_CM).unwrap();
        for (position, right_cm, up_cm) in [
            (at(0.0, 0.0), -50.0, 25.0),
            (CENTRE, 0.0, 0.0),
            (at(2000.0, 750.0), 50.0, -12.5),
            (at(-500.0, 1250.0), -75.0, -37.5),
        ] {
            let expected = FromScreenCentre { right_cm, up_cm };
            assert_eq!(setup.on_screen(position), expected);
        }
    }

    #[test]
    fn samples_count_from_800_to_1800_ms_after_the_target_appeared() {
        let input = "5799,,\n5800,,\n6300,1000,500\n6800,,\n6801,,\n";
        let result = measure(&[shown(CENTRE, 5000.0)], input);
        assert_eq!((result.samples, result.lost_samples), (3, 2));
    }

    #[test]
    fn each_target_gets_its_own_samples() {
        let (left, right) = (at(100.0, 100.0), at(1900.0, 900.0));
        let targets = [shown(left, 0.0), shown(right, 2000.0)];
        let result = measure(&targets, "1000,100,100\n3000,1900,900\n");
        let accuracy = result.accuracy.unwrap();
        assert_eq!((result.samples, accuracy.p95_deg), (2, 0.0));
        assert_eq!(accuracy.median_deg_from_top_left[0][0], Some(0.0));
        assert_eq!(accuracy.median_deg_from_top_left[2][2], Some(0.0));
    }

    #[test]
    fn a_target_with_no_or_only_lost_samples_counts_as_without_gaze() {
        let targets = [0.0, 2000.0, 4000.0].map(|appeared_ms| shown(CENTRE, appeared_ms));
        let result = measure(&targets, "1000,1000,500\n3000,,\n3010,,\n");
        assert_eq!((result.targets_without_gaze, result.targets), (2, 3));
    }

    #[test]
    fn prints_the_whole_result() {
        let targets = [
            shown(CENTRE, 0.0),
            shown(CENTRE, 2000.0),
            shown(at(1900.0, 100.0), 4000.0),
        ];
        let input = "1000,2000,500\n1010,2000,500\n1020,,\n1030,0,500\n1040,1000,500\n";
        assert_eq!(
            measure(&targets, input).to_string(),
            "screen: 2000 x 1000 px, 100 x 50 cm
eye position: assumed 50 cm in front of the screen centre
targets without gaze: 2 of 3
lost samples: 1 of 5
median error: 45.000 deg
95th percentile: 45.000 deg
RMS-S2S: 31.820 deg
SD: 37.416 deg
median error per screen region:
        none        none        none
        none  45.000 deg        none
        none        none        none"
        );
    }

    #[test]
    fn prints_no_error_when_no_target_has_gaze() {
        let result = measure(&[shown(CENTRE, 0.0)], "1000,,\n9000,1000,500\n");
        assert_eq!(
            result.to_string(),
            "screen: 2000 x 1000 px, 100 x 50 cm
eye position: assumed 50 cm in front of the screen centre
targets without gaze: 1 of 1
lost samples: 1 of 1
no result: not one target has gaze"
        );
    }
}
