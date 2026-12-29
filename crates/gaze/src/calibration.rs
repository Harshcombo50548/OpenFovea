use std::array;
use std::fmt;

use openfovea_core::FromScreenCentre;

use crate::place::Place;
use crate::view::ScreenView;

const PULL_TOWARDS_THE_CENTRE: f64 = 30.0;
const FEWEST_TARGETS: usize = 5;

#[derive(Clone, Debug, PartialEq)]
pub struct Look<const FEATURES: usize> {
    pub level_eye_features: [f32; FEATURES],
    pub weight: f32,
    pub eyes: Place,
    pub target: FromScreenCentre,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalibrationError {
    TooFewTargets,
    LooksAwayFromTheScreen,
    BadNumbers,
}

impl fmt::Display for CalibrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooFewTargets => "five different places on the screen are needed",
            Self::LooksAwayFromTheScreen => "an eye place does not fit a look at the screen",
            Self::BadNumbers => "features or weights are not usable numbers",
        })
    }
}

impl std::error::Error for CalibrationError {}

#[derive(Clone, Debug, PartialEq)]
pub struct Calibration<const FEATURES: usize> {
    screen: ScreenView,
    home: Place,
    right_cm: [f64; FEATURES],
    up_cm: [f64; FEATURES],
}

impl<const FEATURES: usize> Calibration<FEATURES> {
    pub fn learn(screen: ScreenView, looks: &[Look<FEATURES>]) -> Result<Self, CalibrationError> {
        let home = middle_place(looks)
            .filter(|_| has_enough_targets(looks))
            .ok_or(CalibrationError::TooFewTargets)?;
        if looks.iter().any(|look| look.weight < 0.0) {
            return Err(CalibrationError::BadNumbers);
        }
        let mean_weight =
            looks.iter().map(|look| f64::from(look.weight)).sum::<f64>() / looks.len() as f64;

        let mut squares = vec![[0.0; FEATURES]; FEATURES];
        let mut right_cm = [0.0; FEATURES];
        let mut up_cm = [0.0; FEATURES];
        for look in looks {
            let at_home = screen
                .after_moving(look.eyes, home, look.target)
                .ok_or(CalibrationError::LooksAwayFromTheScreen)?;
            let features = look.level_eye_features.map(f64::from);
            let weight = f64::from(look.weight) / mean_weight;
            for (row, feature) in features.iter().enumerate() {
                let weighted = feature * weight;
                for (sum, other) in squares[row].iter_mut().zip(features) {
                    *sum += weighted * other;
                }
                right_cm[row] += weighted * at_home.right_cm;
                up_cm[row] += weighted * at_home.up_cm;
            }
        }
        for (index, row) in squares.iter_mut().enumerate() {
            row[index] += PULL_TOWARDS_THE_CENTRE;
        }

        let factor = lower_factor(squares).ok_or(CalibrationError::BadNumbers)?;
        Ok(Self {
            screen,
            home,
            right_cm: solve(&factor, right_cm),
            up_cm: solve(&factor, up_cm),
        })
    }

    pub(crate) fn eyes_to_screen_cm(&self) -> f64 {
        self.screen.distance_cm(self.home)
    }

    pub fn gaze(
        &self,
        level_eye_features: &[f32; FEATURES],
        eyes: Place,
    ) -> Option<FromScreenCentre> {
        let sum = |map: &[f64; FEATURES]| {
            let products = map
                .iter()
                .zip(level_eye_features)
                .map(|(m, f)| m * f64::from(*f));
            products.sum::<f64>()
        };
        let from_home = FromScreenCentre {
            right_cm: sum(&self.right_cm),
            up_cm: sum(&self.up_cm),
        };
        self.screen.after_moving(self.home, eyes, from_home)
    }
}

fn has_enough_targets<const FEATURES: usize>(looks: &[Look<FEATURES>]) -> bool {
    let mut different: Vec<FromScreenCentre> = Vec::with_capacity(FEWEST_TARGETS);
    for look in looks {
        if different.len() < FEWEST_TARGETS && !different.contains(&look.target) {
            different.push(look.target);
        }
    }
    different.len() == FEWEST_TARGETS
}

fn middle_place<const FEATURES: usize>(looks: &[Look<FEATURES>]) -> Option<Place> {
    let middle = looks.len().checked_sub(1)? / 2;
    let parts = array::from_fn(|part| {
        let mut values: Vec<f64> = looks
            .iter()
            .map(|look| look.eyes.cm_from_camera()[part])
            .collect();
        *values.select_nth_unstable_by(middle, f64::total_cmp).1
    });
    Some(Place::upright_at(parts))
}

fn lower_factor<const N: usize>(mut matrix: Vec<[f64; N]>) -> Option<Vec<[f64; N]>> {
    for row in 0..N {
        for column in 0..=row {
            let known: f64 = (0..column)
                .map(|k| matrix[row][k] * matrix[column][k])
                .sum();
            let rest = matrix[row][column] - known;
            matrix[row][column] = if row == column {
                (rest.is_finite() && rest > 0.0).then(|| rest.sqrt())?
            } else {
                rest / matrix[column][column]
            };
        }
    }
    Some(matrix)
}

fn solve<const N: usize>(factor: &[[f64; N]], mut values: [f64; N]) -> [f64; N] {
    for row in 0..N {
        let known: f64 = (0..row).map(|k| factor[row][k] * values[k]).sum();
        values[row] = (values[row] - known) / factor[row][row];
    }
    for row in (0..N).rev() {
        let known: f64 = (row + 1..N).map(|k| factor[k][row] * values[k]).sum();
        values[row] = (values[row] - known) / factor[row][row];
    }
    values
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::made_up::{FEATURES, HOME, Head, at, miss_cm, screen};

    const PICTURES_A_SECOND: usize = 30;
    const ELEVEN_CM_ASIDE: Head = Head {
        cm_from_camera: [-14.0, 0.0, 62.0],
        tilt_deg: 0.0,
    };
    const CLOSER_AND_TILTED: Head = Head {
        cm_from_camera: [4.0, 3.0, 56.0],
        tilt_deg: -14.0,
    };
    const FAR_FROM_THE_MIDDLE_BOTH_WAYS: Head = Head {
        cm_from_camera: [-15.0, 14.5, 57.4],
        tilt_deg: 12.0,
    };

    fn a_second_on_each(dots: Vec<Look<FEATURES>>) -> Vec<Look<FEATURES>> {
        let pictures = dots.len() * PICTURES_A_SECOND;
        dots.into_iter().cycle().take(pictures).collect()
    }

    fn worst_miss_cm(calibration: &Calibration<FEATURES>, head: Head) -> f64 {
        [(-20.0, 11.0), (4.0, -12.0), (22.0, 3.0), (-9.0, -4.0)]
            .map(|(right_cm, up_cm)| {
                let target = at(right_cm, up_cm);
                let gaze = calibration.gaze(&head.level_eye_features(target), head.place());
                miss_cm(gaze.unwrap(), target)
            })
            .into_iter()
            .fold(0.0, f64::max)
    }

    #[test]
    fn thirteen_dots_with_the_head_still_also_work_from_other_places() {
        let looks = a_second_on_each(HOME.thirteen_dots());
        let calibration = Calibration::learn(screen(), &looks).unwrap();
        for head in [
            HOME,
            ELEVEN_CM_ASIDE,
            CLOSER_AND_TILTED,
            FAR_FROM_THE_MIDDLE_BOTH_WAYS,
        ] {
            let miss = worst_miss_cm(&calibration, head);
            assert!(miss < 0.3, "{miss} cm from {head:?}");
        }
    }

    #[test]
    fn only_the_share_of_a_weight_counts() {
        let looks = a_second_on_each(HOME.thirteen_dots());
        let mut heavier = looks.clone();
        for look in &mut heavier {
            look.weight *= 8.0;
        }
        let calibration = Calibration::learn(screen(), &looks);
        assert!(calibration.is_ok());
        assert_eq!(calibration, Calibration::learn(screen(), &heavier));
    }

    #[test]
    fn dots_seen_from_two_places_fit_together() {
        let mut dots = HOME.thirteen_dots();
        dots.extend(CLOSER_AND_TILTED.thirteen_dots());
        let calibration = Calibration::learn(screen(), &a_second_on_each(dots)).unwrap();
        for head in [HOME, ELEVEN_CM_ASIDE, CLOSER_AND_TILTED] {
            let miss = worst_miss_cm(&calibration, head);
            assert!(miss < 0.3, "{miss} cm from {head:?}");
        }
    }

    #[test]
    fn eyes_63_cm_from_a_camera_looking_up_36_deg_are_55_cm_from_the_screen() {
        let calibration = Calibration::learn(screen(), &HOME.thirteen_dots()).unwrap();
        assert!((calibration.eyes_to_screen_cm() - 55.38).abs() < 0.01);
    }

    #[test]
    fn a_look_without_weight_is_ignored() {
        let mut looks = HOME.thirteen_dots();
        let clean = Calibration::learn(screen(), &looks).unwrap();
        let mut wrong = HOME.look(at(4.0, -12.0));
        wrong.target.right_cm = -27.0;
        wrong.weight = 0.0;
        looks.push(wrong.clone());
        let ignored = Calibration::learn(screen(), &looks).unwrap();
        assert!(worst_miss_cm(&ignored, HOME) < worst_miss_cm(&clean, HOME) + 0.05);

        wrong.weight = 1.0;
        looks.push(wrong);
        let misled = Calibration::learn(screen(), &looks).unwrap();
        assert!(worst_miss_cm(&misled, HOME) > 2.0);
    }

    #[test]
    fn many_looks_at_four_dots_are_too_few() {
        let four = HOME.thirteen_dots().into_iter().take(4);
        let looks: Vec<_> = four.cycle().take(100).collect();
        let refused = Calibration::learn(screen(), &looks);
        assert_eq!(refused, Err(CalibrationError::TooFewTargets));
    }

    #[test]
    fn refuses_what_it_cannot_learn_from() {
        let mut broken = HOME.thirteen_dots();
        broken[3].level_eye_features[1] = f32::NAN;
        let refused = Calibration::learn(screen(), &broken);
        assert_eq!(refused, Err(CalibrationError::BadNumbers));

        let mut below_zero = HOME.thirteen_dots();
        below_zero[3].weight = -0.5;
        let refused = Calibration::learn(screen(), &below_zero);
        assert_eq!(refused, Err(CalibrationError::BadNumbers));

        let beside_the_camera = Head {
            cm_from_camera: [-50.0, 0.0, 15.0],
            tilt_deg: 0.0,
        };
        let mut looks_away = HOME.thirteen_dots();
        looks_away.push(beside_the_camera.look(at(80.0, 0.0)));
        let refused = Calibration::learn(screen(), &looks_away);
        assert_eq!(refused, Err(CalibrationError::LooksAwayFromTheScreen));
    }
}
