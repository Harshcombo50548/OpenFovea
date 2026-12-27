use std::time::Duration;

use openfovea_core::{EyePair, FromScreenCentre};

use crate::calibration::Calibration;
use crate::calm::Calm;
use crate::place::{Camera, EyeGap, Place};
use crate::recent::{LastSeen, Recent};
use crate::vector::{Vector, add, scale};

const PLACE_PICTURES: usize = 10;

#[derive(Clone, Debug)]
pub struct SteadyPlace {
    camera: Camera,
    gap: EyeGap,
    recent: Recent<Vector>,
    last_seen: LastSeen,
}

impl SteadyPlace {
    pub fn new(camera: Camera, gap: EyeGap) -> Self {
        Self {
            camera,
            gap,
            recent: Recent::new(PLACE_PICTURES),
            last_seen: LastSeen::default(),
        }
    }

    pub fn follow(&mut self, eyes: EyePair, taken_at: Duration) -> Option<Place> {
        let place = self.camera.place(eyes, self.gap)?;
        if self.last_seen.was_long_before(taken_at) {
            self.recent.clear();
        }
        self.recent.push(place.cm_from_camera());
        let sum = self.recent.iter().fold([0.0; 3], add);
        Some(Place::at(scale(sum, 1.0 / self.recent.len() as f64)))
    }
}

#[derive(Clone, Debug)]
pub struct Tracker<const FEATURES: usize> {
    calibration: Calibration<FEATURES>,
    place: SteadyPlace,
    calm: Calm,
}

impl<const FEATURES: usize> Tracker<FEATURES> {
    pub fn new(calibration: Calibration<FEATURES>, place: SteadyPlace) -> Self {
        Self {
            calm: Calm::new(calibration.eyes_to_screen_cm()),
            calibration,
            place,
        }
    }

    pub fn gaze(
        &mut self,
        upright_eye_features: &[f32; FEATURES],
        eyes: EyePair,
        taken_at: Duration,
    ) -> Option<FromScreenCentre> {
        let place = self.place.follow(eyes, taken_at)?;
        let gaze = self.calibration.gaze(upright_eye_features, place)?;
        Some(self.calm.settle(gaze, taken_at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::made_up::{CAMERA, HOME, Head, at, gap, miss_cm, screen};

    const PICTURE: Duration = Duration::from_millis(16);

    fn right_cm(place: Place) -> f64 {
        let [right_cm, ..] = place.cm_from_camera();
        right_cm
    }

    fn aside(cm: f64) -> EyePair {
        let head = Head {
            cm_from_camera: [cm, 0.0, 60.0],
            tilt_deg: 0.0,
        };
        head.eyes()
    }

    #[test]
    fn a_place_is_the_mean_of_the_last_ten_pictures() {
        let mut steady = SteadyPlace::new(CAMERA, gap());
        let mut follow = |cm, picture: u32| steady.follow(aside(cm), PICTURE * picture).unwrap();
        follow(30.0, 0);
        for picture in 1..10 {
            follow(1.0, picture);
        }
        assert!((right_cm(follow(1.0, 10)) - 1.0).abs() < 1e-3);
        assert!((right_cm(follow(6.0, 11)) - 1.5).abs() < 1e-3);
    }

    #[test]
    fn a_head_that_comes_back_elsewhere_is_there_at_once() {
        let mut steady = SteadyPlace::new(CAMERA, gap());
        steady.follow(aside(-8.0), PICTURE).unwrap();
        let back = steady.follow(aside(12.0), Duration::from_secs(5)).unwrap();
        assert!((right_cm(back) - 12.0).abs() < 1e-3);
    }

    #[test]
    fn follows_a_rest_a_jump_and_a_return_from_elsewhere() {
        let calibration = Calibration::learn(screen(), &HOME.thirteen_dots()).unwrap();
        let mut tracker = Tracker::new(calibration, SteadyPlace::new(CAMERA, gap()));
        let mut taken_at = Duration::ZERO;
        let mut watch = |head: Head, target| {
            taken_at += PICTURE;
            let gaze = tracker.gaze(&head.upright_eye_features(target), head.eyes(), taken_at);
            miss_cm(gaze.unwrap(), target)
        };

        let (first, second) = (at(-20.0, 8.0), at(15.0, -10.0));
        for _ in 0..70 {
            assert!(watch(HOME, first) < 0.5);
        }
        assert!(watch(HOME, second) > 30.0);
        assert!(watch(HOME, second) < 0.5);

        taken_at += Duration::from_secs(5);
        let elsewhere = Head {
            cm_from_camera: [9.0, 4.0, 82.0],
            tilt_deg: 11.0,
        };
        let gaze = tracker.gaze(
            &elsewhere.upright_eye_features(first),
            elsewhere.eyes(),
            taken_at,
        );
        assert!(miss_cm(gaze.unwrap(), first) < 0.5);
    }
}
