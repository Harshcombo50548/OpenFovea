use std::array;

const REGIONS_PER_SIDE: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenSize {
    pub width_cm: f64,
    pub height_cm: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FromScreenCentre {
    pub right_cm: f64,
    pub up_cm: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EyePosition {
    pub in_front_of: FromScreenCentre,
    pub distance_cm: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub gaze: FromScreenCentre,
    pub eye: EyePosition,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fixation {
    pub target: FromScreenCentre,
    pub samples: Vec<Sample>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Precision {
    pub rms_s2s_deg: f64,
    pub sd_deg: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Accuracy {
    pub median_deg: f64,
    pub p95_deg: f64,
    pub median_deg_from_top_left: [[Option<f64>; REGIONS_PER_SIDE]; REGIONS_PER_SIDE],
    pub precision: Option<Precision>,
}

impl Accuracy {
    pub fn measure(screen: ScreenSize, fixations: &[Fixation]) -> Option<Self> {
        let errors_deg: Vec<f64> = fixations.iter().flat_map(Fixation::errors_deg).collect();
        Some(Self {
            median_deg: quantile(errors_deg.clone(), 0.5)?,
            p95_deg: quantile(errors_deg, 0.95)?,
            median_deg_from_top_left: array::from_fn(|row| {
                array::from_fn(|column| {
                    let in_region = fixations
                        .iter()
                        .filter(|fixation| screen.region(fixation.target) == (row, column));
                    quantile(in_region.flat_map(Fixation::errors_deg).collect(), 0.5)
                })
            }),
            precision: typical_precision(fixations),
        })
    }
}

impl ScreenSize {
    fn region(self, point: FromScreenCentre) -> (usize, usize) {
        let third = |share: f64| {
            let region = (share * REGIONS_PER_SIDE as f64) as usize;
            region.min(REGIONS_PER_SIDE - 1)
        };
        (
            third(0.5 - point.up_cm / self.height_cm),
            third(0.5 + point.right_cm / self.width_cm),
        )
    }
}

impl EyePosition {
    fn angle_between_deg(self, a: FromScreenCentre, b: FromScreenCentre) -> f64 {
        let [ax, ay, az] = self.towards(a);
        let [bx, by, bz] = self.towards(b);
        let cross = [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx];
        let dot = ax * bx + ay * by + az * bz;
        let cross_length = cross.iter().map(|c| c * c).sum::<f64>().sqrt();
        cross_length.atan2(dot).to_degrees()
    }

    fn towards(self, point: FromScreenCentre) -> [f64; 3] {
        [
            point.right_cm - self.in_front_of.right_cm,
            point.up_cm - self.in_front_of.up_cm,
            -self.distance_cm,
        ]
    }
}

impl Fixation {
    fn errors_deg(&self) -> impl Iterator<Item = f64> {
        self.samples
            .iter()
            .map(|sample| sample.eye.angle_between_deg(self.target, sample.gaze))
    }

    fn precision(&self) -> Option<Precision> {
        if self.samples.len() < 2 {
            return None;
        }
        let steps_deg = self
            .samples
            .windows(2)
            .map(|pair| pair[1].eye.angle_between_deg(pair[0].gaze, pair[1].gaze));
        let centre = self.mean_gaze();
        let spread_deg = self
            .samples
            .iter()
            .map(|sample| sample.eye.angle_between_deg(centre, sample.gaze));
        Some(Precision {
            rms_s2s_deg: root_mean_square(steps_deg),
            sd_deg: root_mean_square(spread_deg),
        })
    }

    fn mean_gaze(&self) -> FromScreenCentre {
        let mean = |part: fn(&Sample) -> f64| {
            self.samples.iter().map(part).sum::<f64>() / self.samples.len() as f64
        };
        FromScreenCentre {
            right_cm: mean(|sample| sample.gaze.right_cm),
            up_cm: mean(|sample| sample.gaze.up_cm),
        }
    }
}

fn typical_precision(fixations: &[Fixation]) -> Option<Precision> {
    let (rms_s2s_deg, sd_deg) = fixations
        .iter()
        .filter_map(Fixation::precision)
        .map(|precision| (precision.rms_s2s_deg, precision.sd_deg))
        .unzip();
    Some(Precision {
        rms_s2s_deg: quantile(rms_s2s_deg, 0.5)?,
        sd_deg: quantile(sd_deg, 0.5)?,
    })
}

fn root_mean_square(values: impl ExactSizeIterator<Item = f64>) -> f64 {
    let count = values.len() as f64;
    (values.map(|value| value * value).sum::<f64>() / count).sqrt()
}

fn quantile(mut values: Vec<f64>, share: f64) -> Option<f64> {
    values.sort_unstable_by(f64::total_cmp);
    let position = values.len().checked_sub(1)? as f64 * share;
    let below = *values.get(position.floor() as usize)?;
    let above = *values.get(position.ceil() as usize)?;
    Some(below + (above - below) * position.fract())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISTANCE_CM: f64 = 65.0;
    const SCREEN: ScreenSize = ScreenSize {
        width_cm: 60.0,
        height_cm: 34.0,
    };
    const CENTRE: FromScreenCentre = at(0.0, 0.0);

    const fn at(right_cm: f64, up_cm: f64) -> FromScreenCentre {
        FromScreenCentre { right_cm, up_cm }
    }

    fn fixation(target: FromScreenCentre, degrees_right_of_target: &[f64]) -> Fixation {
        let samples = degrees_right_of_target
            .iter()
            .map(|degrees| Sample {
                gaze: at(
                    target.right_cm + DISTANCE_CM * degrees.to_radians().tan(),
                    target.up_cm,
                ),
                eye: EyePosition {
                    in_front_of: target,
                    distance_cm: DISTANCE_CM,
                },
            })
            .collect();
        Fixation { target, samples }
    }

    fn measure(fixations: &[Fixation]) -> Accuracy {
        Accuracy::measure(SCREEN, fixations).unwrap()
    }

    fn assert_close(measured: f64, expected: f64) {
        assert!(
            (measured - expected).abs() < 1e-9,
            "measured {measured}, expected {expected}"
        );
    }

    #[test]
    fn error_in_a_screen_corner_is_the_angle_at_the_eye() {
        let eye = EyePosition {
            in_front_of: CENTRE,
            distance_cm: DISTANCE_CM,
        };
        let error_deg = eye.angle_between_deg(at(30.0, 17.0), at(31.13, 17.0));
        assert!((error_deg - 0.798).abs() < 0.0005, "{error_deg}");
    }

    #[test]
    fn a_miss_as_wide_as_the_viewing_distance_is_45_degrees() {
        let eye = EyePosition {
            in_front_of: at(10.0, 5.0),
            distance_cm: 40.0,
        };
        for gaze in [at(50.0, 5.0), at(-30.0, 5.0), at(10.0, 45.0)] {
            assert_close(eye.angle_between_deg(at(10.0, 5.0), gaze), 45.0);
        }
    }

    #[test]
    fn a_tiny_miss_is_not_rounded_to_zero() {
        let eye = EyePosition {
            in_front_of: CENTRE,
            distance_cm: 100.0,
        };
        let error_deg = eye.angle_between_deg(CENTRE, at(1e-7, 0.0));
        assert!((error_deg.to_radians() / 1e-9 - 1.0).abs() < 1e-6);
    }

    #[test]
    fn median_and_95th_percentile_ignore_the_order_of_samples() {
        let mut errors_deg: Vec<f64> = (0..=20).map(f64::from).collect();
        errors_deg.rotate_left(7);
        let accuracy = measure(&[fixation(CENTRE, &errors_deg)]);
        assert_close(accuracy.median_deg, 10.0);
        assert_close(accuracy.p95_deg, 19.0);
    }

    #[test]
    fn an_even_number_of_samples_meets_in_the_middle() {
        let accuracy = measure(&[fixation(CENTRE, &[1.0, 4.0])]);
        assert_close(accuracy.median_deg, 2.5);
    }

    #[test]
    fn each_region_reports_the_median_of_its_own_targets() {
        let accuracy = measure(&[
            fixation(at(-30.0, 17.0), &[8.0, 1.0]),
            fixation(at(-20.0, 10.0), &[3.0]),
            fixation(CENTRE, &[1.0]),
            fixation(at(30.0, 0.0), &[2.0]),
            fixation(at(0.0, -17.0), &[4.0]),
        ]);
        let rounded = accuracy
            .median_deg_from_top_left
            .map(|row| row.map(|median| median.map(f64::round)));
        assert_eq!(
            rounded,
            [
                [Some(3.0), None, None],
                [None, Some(1.0), Some(2.0)],
                [None, Some(4.0), None],
            ]
        );
    }

    #[test]
    fn a_steady_miss_is_inaccurate_but_precise() {
        let accuracy = measure(&[fixation(CENTRE, &[3.0; 10])]);
        assert_close(accuracy.median_deg, 3.0);
        let precision = accuracy.precision.unwrap();
        assert_close(precision.rms_s2s_deg, 0.0);
        assert_close(precision.sd_deg, 0.0);
    }

    #[test]
    fn flicker_shows_most_in_rms_s2s() {
        let flicker = [1.0, -1.0].repeat(10);
        let precision = measure(&[fixation(CENTRE, &flicker)]).precision.unwrap();
        assert_close(precision.rms_s2s_deg, 2.0);
        assert_close(precision.sd_deg, 1.0);
    }

    #[test]
    fn slow_drift_hides_in_rms_s2s_and_shows_in_sd() {
        let drift: Vec<f64> = (-10..=10).map(|step| f64::from(step) / 10.0).collect();
        let precision = measure(&[fixation(CENTRE, &drift)]).precision.unwrap();
        assert_close(precision.rms_s2s_deg, 0.1);
        assert_close(precision.sd_deg, (7.7_f64 / 21.0).sqrt());
    }

    #[test]
    fn the_jump_to_the_next_target_is_not_jitter() {
        let precision = measure(&[
            fixation(at(-25.0, 0.0), &[0.0; 5]),
            fixation(at(25.0, 0.0), &[0.0; 5]),
        ])
        .precision
        .unwrap();
        assert_close(precision.rms_s2s_deg, 0.0);
        assert_close(precision.sd_deg, 0.0);
    }

    #[test]
    fn one_shaky_target_does_not_decide_the_precision() {
        let fixations = [1.0, 2.0, 9.0].map(|size| fixation(CENTRE, &[size, -size]));
        let precision = measure(&fixations).precision.unwrap();
        assert_close(precision.rms_s2s_deg, 4.0);
        assert_close(precision.sd_deg, 2.0);
    }

    #[test]
    fn too_few_samples_give_no_result_instead_of_a_perfect_one() {
        assert_eq!(Accuracy::measure(SCREEN, &[fixation(CENTRE, &[])]), None);
        assert_eq!(measure(&[fixation(CENTRE, &[1.0])]).precision, None);
    }
}
