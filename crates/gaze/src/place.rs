use openfovea_core::{EyePair, Point};

use crate::vector::{Axes, Vector, add, cross, scale, unit};

const IRIS_WIDTH_CM: f64 = 1.17;
const USUAL_EYE_GAP_CM: f64 = 6.3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub focal_px: f64,
    pub centre: Point,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EyeGap {
    cm: f64,
}

impl EyeGap {
    pub fn from_iris(eye_gap_px: f64, iris_width_px: f64) -> Option<Self> {
        let by_iris = IRIS_WIDTH_CM * eye_gap_px / iris_width_px;
        let cm = (by_iris + USUAL_EYE_GAP_CM) / 2.0;
        (cm.is_finite() && by_iris > 0.0).then_some(Self { cm })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    cm_from_camera: Vector,
    tilt_rad: f64,
}

impl Camera {
    pub fn place(&self, eyes: EyePair, gap: EyeGap) -> Option<Place> {
        let [left, right] = [eyes.left, eyes.right].map(|eye| [f64::from(eye.x), f64::from(eye.y)]);
        let (along_x, along_y) = (right[0] - left[0], right[1] - left[1]);
        let eye_gap_px = along_x.hypot(along_y);
        let forward = self.focal_px * gap.cm / eye_gap_px;
        let across = |left: f64, right: f64, centre: f32| {
            ((left + right) / 2.0 - f64::from(centre)) / self.focal_px * forward
        };
        let cm_from_camera = [
            across(left[0], right[0], self.centre.x),
            across(left[1], right[1], self.centre.y),
            forward,
        ];
        let is_in_front = forward > 0.0 && cm_from_camera.iter().all(|cm| cm.is_finite());
        is_in_front.then_some(Place {
            cm_from_camera,
            tilt_rad: along_y.atan2(along_x),
        })
    }
}

impl Place {
    pub(crate) fn cm_from_camera(self) -> Vector {
        self.cm_from_camera
    }

    pub(crate) fn upright_at(cm_from_camera: Vector) -> Self {
        Self {
            cm_from_camera,
            tilt_rad: 0.0,
        }
    }

    pub(crate) fn moved_to(self, cm_from_camera: Vector) -> Self {
        Self {
            cm_from_camera,
            ..self
        }
    }

    pub(crate) fn axes_of_a_camera_that_sees_it_level(self) -> Axes {
        let forward = unit(self.cm_from_camera);
        let untilted_right = unit([forward[2], 0.0, -forward[0]]);
        let untilted_down = cross(forward, untilted_right);
        let (sin, cos) = self.tilt_rad.sin_cos();
        let right = add(scale(untilted_right, cos), scale(untilted_down, sin));
        Axes([right, cross(forward, right), forward])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAMERA: Camera = Camera {
        focal_px: 1000.0,
        centre: Point { x: 500.0, y: 400.0 },
    };
    const SIX_CM: EyeGap = EyeGap { cm: 6.0 };

    fn eyes(left: (f32, f32), right: (f32, f32)) -> EyePair {
        let point = |(x, y)| Point { x, y };
        EyePair {
            left: point(left),
            right: point(right),
        }
    }

    fn assert_close(got: Vector, expected: Vector) {
        let off = got.into_iter().zip(expected).map(|(a, b)| (a - b).abs());
        assert!(off.fold(0.0, f64::max) < 1e-6, "{got:?}, not {expected:?}");
    }

    #[test]
    fn eyes_a_tenth_of_the_focal_length_apart_are_ten_gaps_away() {
        let pair = eyes((500.0, 500.0), (600.0, 500.0));
        let place = CAMERA.place(pair, SIX_CM).unwrap();
        assert_close(place.cm_from_camera(), [3.0, 6.0, 60.0]);
    }

    #[test]
    fn tilted_eyes_are_as_far_away_as_level_ones() {
        let pair = eyes((470.0, 360.0), (530.0, 440.0));
        let place = CAMERA.place(pair, SIX_CM).unwrap();
        assert_close(place.cm_from_camera(), [0.0, 0.0, 60.0]);
    }

    #[test]
    fn a_wide_gap_beside_a_usual_iris_counts_half() {
        let gap = EyeGap::from_iris(660.0, 117.0).unwrap();
        assert!((gap.cm - 6.45).abs() < 1e-9);
    }

    #[test]
    fn eyes_on_the_same_spot_have_no_place() {
        assert_eq!(CAMERA.place(eyes((9.0, 9.0), (9.0, 9.0)), SIX_CM), None);
        assert_eq!(EyeGap::from_iris(0.0, 50.0), None);
        assert_eq!(EyeGap::from_iris(100.0, 0.0), None);
    }
}
