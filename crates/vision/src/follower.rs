use std::fmt;

use openfovea_core::{EyePair, FullFrame, Point, StripError};

use crate::eye_pictures::{EyeCorners, EyePictures};
use crate::layers::{EyeLayers, Linear, remove_negatives};
use crate::network::{Weights, WeightsError};

const NUMBERS_PER_EYE: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FollowError {
    Unsure,
    NotCut(StripError),
}

impl fmt::Display for FollowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsure => f.write_str("the eyes are lost"),
            Self::NotCut(error) => write!(f, "the eyes cannot be cut out: {error}"),
        }
    }
}

impl std::error::Error for FollowError {}

impl From<StripError> for FollowError {
    fn from(error: StripError) -> Self {
        Self::NotCut(error)
    }
}

pub struct FollowedEyes {
    pub corners: EyeCorners,
    pub pictures: EyePictures,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EyeFollower {
    eye: EyeLayers,
    both: [Linear; 2],
}

impl EyeFollower {
    pub fn from_weights(bytes: &[u8]) -> Result<Self, WeightsError> {
        let mut from = Weights::new(bytes);
        let follower = Self {
            eye: EyeLayers::read(
                &mut from,
                12,
                &[(2, 12), (2, 24), (2, 48)],
                16,
                NUMBERS_PER_EYE,
            )?,
            both: [
                Linear::read(&mut from, 2 * NUMBERS_PER_EYE, 64)?,
                Linear::read(&mut from, 64, 9)?,
            ],
        };
        from.end()?;
        Ok(follower)
    }

    pub fn follow(&self, frame: FullFrame, guess: EyeCorners) -> Result<FollowedEyes, FollowError> {
        let mut corners = guess;
        let mut is_second_look = false;
        let strip =
            frame.into_eye_strip_after_two_looks(guess.eyes(), guess.strip_area(), |strip| {
                let answer = self.answer(&EyePictures::from_strip(strip, corners)?);
                if is_second_look && !answer.is_sure {
                    return Err(FollowError::Unsure);
                }
                is_second_look = true;
                corners = answer.corners(corners);
                Ok((corners.eyes(), corners.strip_area()))
            })?;
        Ok(FollowedEyes {
            corners,
            pictures: EyePictures::from_strip(&strip, corners)?,
        })
    }

    fn answer(&self, pictures: &EyePictures) -> Answer {
        let eyes: Vec<f32> = pictures
            .eyes
            .iter()
            .flat_map(|eye| self.eye.run(eye))
            .collect();
        let [first, last] = &self.both;
        let mut values = first.run(&eyes);
        remove_negatives(&mut values);
        let numbers = last.run(&values);
        let mut from_eye_middles = [0.0; 8];
        from_eye_middles.copy_from_slice(&numbers[..8]);
        Answer {
            from_eye_middles,
            is_sure: numbers[8] >= 0.0,
        }
    }
}

struct Answer {
    from_eye_middles: [f32; 8],
    is_sure: bool,
}

impl Answer {
    fn corners(&self, guess: EyeCorners) -> EyeCorners {
        let EyePair { left, right } = guess.eyes();
        let (x, y) = (right.x - left.x, right.y - left.y);
        let at = |eye: Point, sideways: f32, down: f32| Point {
            x: eye.x + sideways * x - down * y,
            y: eye.y + sideways * y + down * x,
        };
        let [
            left_outer_x,
            left_outer_y,
            left_inner_x,
            left_inner_y,
            right_outer_x,
            right_outer_y,
            right_inner_x,
            right_inner_y,
        ] = self.from_eye_middles;
        EyeCorners {
            from_left_to_right: [
                at(left, left_outer_x, left_outer_y),
                at(left, left_inner_x, left_inner_y),
                at(right, -right_inner_x, right_inner_y),
                at(right, -right_outer_x, right_outer_y),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::made_up::{self, FACE, Face, HEIGHT, WIDTH};

    const COUNT: usize = 94_077;
    const DARKNESS_OF_ONE_EYE: f32 = 275.0;

    fn layer(inputs: usize, outputs: usize, set: &[(usize, usize, f32)]) -> Vec<f32> {
        let bias_as_last_input = 1;
        let mut numbers = vec![0.0; (inputs + bias_as_last_input) * outputs];
        for &(input, output, number) in set {
            numbers[input * outputs + output] = number;
        }
        numbers
    }

    fn follower(layers: &[Vec<f32>]) -> EyeFollower {
        let numbers = layers.iter().flatten();
        let bytes: Vec<u8> = numbers.flat_map(|number| number.to_le_bytes()).collect();
        EyeFollower::from_weights(&bytes).unwrap()
    }

    fn follower_of_dark_spots() -> EyeFollower {
        let mut layers = vec![layer(9, 12, &[(4, 0, -1.0), (9, 0, -1.0)])];
        for (depth_in, depth) in [(12, 12), (12, 24), (24, 48)] {
            let share = [0.5, 1.0, 0.5];
            let halved: Vec<_> = (0..9)
                .map(|place| (place * depth_in, 0, share[place / 3] * share[place % 3]))
                .collect();
            layers.push(layer(9 * depth_in, depth, &halved));
            layers.push(layer(9 * depth, depth, &[(4 * depth, 0, 1.0)]));
            layers.push(layer(depth_in, depth, &[]));
        }
        layers.push(layer(48, 16, &[(0, 0, 1.0)]));
        let dark_and_where: Vec<_> = (0..40)
            .flat_map(|place| {
                let (row_px, column_px) = (place / 8 * 8, place % 8 * 8);
                let sums = [1.0, column_px as f32, row_px as f32];
                (0..3).map(move |sum| (place, sum, sums[sum]))
            })
            .collect();
        layers.push(layer(640, 64, &dark_and_where));
        let side_by_side = [0, 1, 2, 64, 65, 66].into_iter().enumerate();
        let side_by_side: Vec<_> = side_by_side.map(|(to, from)| (from, to, 1.0)).collect();
        layers.push(layer(128, 64, &side_by_side));

        let mut last = vec![(64, 8, -1.5)];
        for eye in 0..2 {
            let dark = eye * 3;
            last.push((dark, 8, 1.0 / DARKNESS_OF_ONE_EYE));
            let from_spot = [
                (1, 31.5, -0.15),
                (2, 19.5, 0.01),
                (1, 31.5, 0.25),
                (2, 19.5, -0.03),
            ];
            for (number, (sum, middle_px, corner)) in from_spot.into_iter().enumerate() {
                let share = 1.0 / (100.0 * DARKNESS_OF_ONE_EYE);
                last.push((dark + sum, eye * 4 + number, share));
                last.push((dark, eye * 4 + number, -middle_px * share));
                last.push((64, eye * 4 + number, corner));
            }
        }
        layers.push(layer(64, 9, &last));
        follower(&layers)
    }

    fn follower_that_always_says(numbers: [f32; 9]) -> EyeFollower {
        let bias = COUNT - numbers.len();
        follower(&[vec![0.0; bias], numbers.to_vec()])
    }

    fn furthest_apart(a: EyeCorners, b: EyeCorners) -> f32 {
        let pairs = a.from_left_to_right.into_iter().zip(b.from_left_to_right);
        let apart = pairs.map(|(a, b)| (a.x - b.x).hypot(a.y - b.y));
        apart.fold(0.0, f32::max)
    }

    fn refused(follower: &EyeFollower, frame: FullFrame, guess: EyeCorners) -> Option<FollowError> {
        follower.follow(frame, guess).err()
    }

    #[test]
    fn gives_the_answers_pytorch_gives_for_the_same_weights() {
        let follower = EyeFollower::from_weights(&made_up::weights(COUNT)).unwrap();
        let from_pytorch = [
            -0.01505, 0.08382, -0.04194, -0.04464, -0.09502, -0.13688, -0.02703, 0.04354,
        ];
        let answer = follower.answer(&made_up::pictures());
        for (number, expected) in answer.from_eye_middles.iter().zip(from_pytorch) {
            assert!((number - expected).abs() < 2e-5, "{number}, not {expected}");
        }
        assert!(!answer.is_sure);
    }

    #[test]
    fn refuses_weights_of_another_size() {
        for count in [COUNT - 1, COUNT + 1] {
            let refused = EyeFollower::from_weights(&made_up::weights(count));
            assert_eq!(refused, Err(WeightsError::WrongLength));
        }
    }

    #[test]
    fn answers_lead_back_to_the_picture_for_level_and_tilted_eyes_and_a_head_on_its_side() {
        let corners = |places: [(f32, f32); 4]| EyeCorners {
            from_left_to_right: places.map(|(x, y)| Point { x, y }),
        };
        let answer = Answer {
            from_eye_middles: [-0.25, 0.05, 0.125, -0.1, -0.2, 0.025, 0.3, 0.15],
            is_sure: true,
        };
        for (guess, from_training) in [
            (
                [
                    (100.0, 200.0),
                    (160.0, 200.0),
                    (240.0, 200.0),
                    (300.0, 200.0),
                ],
                [
                    (95.0, 207.0),
                    (147.5, 186.0),
                    (228.0, 221.0),
                    (298.0, 203.5),
                ],
            ),
            (
                [
                    (120.0, 140.0),
                    (168.0, 176.0),
                    (232.0, 224.0),
                    (280.0, 260.0),
                ],
                [
                    (111.8, 142.6),
                    (166.4, 157.3),
                    (209.8, 233.6),
                    (276.3, 261.6),
                ],
            ),
            (
                [
                    (200.0, 100.0),
                    (200.0, 160.0),
                    (200.0, 240.0),
                    (200.0, 300.0),
                ],
                [
                    (193.0, 95.0),
                    (214.0, 147.5),
                    (179.0, 228.0),
                    (196.5, 298.0),
                ],
            ),
        ] {
            let got = answer.corners(corners(guess));
            assert!(
                furthest_apart(got, corners(from_training)) < 1e-3,
                "{got:?}"
            );
        }
    }

    #[test]
    fn follows_a_face_that_moves_turns_and_changes_size() {
        let follower = follower_of_dark_spots();
        let mut corners = FACE.corners();
        let mut furthest_guess = 0.0_f32;
        for step in 1..=24 {
            let (sin, cos) = (step as f32 * 0.26).sin_cos();
            let face = Face {
                middle: Point {
                    x: 340.0 + 90.0 * sin,
                    y: 340.0 - 50.0 * cos,
                },
                eye_distance_px: 200.0 + 60.0 * sin,
                tilt_deg: 35.0 * sin,
                ..FACE
            };
            let miss = |corners| furthest_apart(corners, face.corners()) / face.eye_distance_px;
            furthest_guess = furthest_guess.max(miss(corners));
            corners = follower.follow(face.frame(), corners).unwrap().corners;
            assert!(miss(corners) < 0.02, "{} after {step}", miss(corners));
        }
        assert!(furthest_guess > 0.2, "{furthest_guess}");
    }

    #[test]
    fn gives_the_pictures_cut_at_the_corners_found() {
        let guess = Face {
            tilt_deg: 5.0,
            ..FACE
        }
        .corners();
        let eyes = follower_of_dark_spots()
            .follow(FACE.frame(), guess)
            .unwrap();
        let expected = EyePictures::cut(FACE.frame(), eyes.corners).unwrap();
        assert_eq!(
            eyes.pictures.eyes.each_ref().map(|eye| eye.to_vec()),
            expected.eyes.each_ref().map(|eye| eye.to_vec())
        );
        assert_eq!(eyes.pictures.corners, expected.corners);
    }

    #[test]
    fn only_the_second_look_has_to_be_sure() {
        let follower = follower_of_dark_spots();
        let too_high = Face {
            middle: Point { x: 340.0, y: 260.0 },
            ..FACE
        };
        let first_pictures = EyePictures::cut(FACE.frame(), too_high.corners()).unwrap();
        assert!(!follower.answer(&first_pictures).is_sure);
        let eyes = follower.follow(FACE.frame(), too_high.corners()).unwrap();
        assert!(furthest_apart(eyes.corners, FACE.corners()) < 4.0);
    }

    #[test]
    fn a_picture_without_eyes_makes_it_unsure() {
        let pixels = (0..WIDTH * HEIGHT).map(|n| (60 + n % WIDTH / 8) as u8);
        let frame = FullFrame::new(pixels.collect(), WIDTH, HEIGHT, Duration::ZERO).unwrap();
        let refused = refused(&follower_of_dark_spots(), frame, FACE.corners());
        assert_eq!(refused, Some(FollowError::Unsure));
    }

    #[test]
    fn a_guess_that_cannot_be_cut_is_refused() {
        let follower = follower_of_dark_spots();
        let at_the_edge = Face {
            middle: Point { x: 120.0, y: 290.0 },
            ..FACE
        };
        let refused_there = refused(&follower, at_the_edge.frame(), at_the_edge.corners());
        assert_eq!(
            refused_there,
            Some(FollowError::NotCut(StripError::OutsideFrame))
        );

        let [a, b, c, d] = FACE.corners().from_left_to_right;
        let wrong_order = EyeCorners {
            from_left_to_right: [b, a, d, c],
        };
        let refused = refused(&follower, FACE.frame(), wrong_order);
        assert_eq!(refused, Some(FollowError::NotCut(StripError::BadEyes)));
    }

    #[test]
    fn answers_that_lead_out_of_the_picture_or_swap_corners_are_refused() {
        let out_of_the_picture = [-0.2, -0.65, 0.2, -0.65, -0.2, -0.65, 0.2, -0.65, 1.0];
        let swapped = [0.2, 0.0, -0.2, 0.0, 0.2, 0.0, -0.2, 0.0, 1.0];
        for (numbers, expected) in [
            (out_of_the_picture, StripError::OutsideFrame),
            (swapped, StripError::BadEyes),
        ] {
            let follower = follower_that_always_says(numbers);
            let refused = refused(&follower, FACE.frame(), FACE.corners());
            assert_eq!(refused, Some(FollowError::NotCut(expected)));
        }
    }
}
