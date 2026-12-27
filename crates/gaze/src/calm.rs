use std::time::Duration;

use openfovea_core::FromScreenCentre;

use crate::recent::{LastSeen, Recent};

const REST_PICTURES: usize = 15;
const JITTER_PICTURES: usize = 60;
const FEWEST_JITTER_PICTURES: usize = 10;
const JUMP_PER_JITTER: f64 = 2.5;
const MEDIAN_STEP_PER_JITTER: f64 = 1.665;
const NARROWEST_JUMP_LIMIT_DEG: f64 = 1.0;
const WIDEST_JUMP_LIMIT_DEG: f64 = 5.0;

#[derive(Clone, Debug)]
pub struct Calm {
    one_degree_cm: f64,
    rest: Recent<FromScreenCentre>,
    outlier: Option<FromScreenCentre>,
    last_two: Recent<FromScreenCentre>,
    steps_deg: Recent<f64>,
    last_seen: LastSeen,
}

impl Calm {
    pub fn new(eyes_to_screen_cm: f64) -> Self {
        Self {
            one_degree_cm: eyes_to_screen_cm * 1.0_f64.to_radians().tan(),
            rest: Recent::new(REST_PICTURES),
            outlier: None,
            last_two: Recent::new(2),
            steps_deg: Recent::new(JITTER_PICTURES),
            last_seen: LastSeen::default(),
        }
    }

    pub fn settle(&mut self, gaze: FromScreenCentre, taken_at: Duration) -> FromScreenCentre {
        if self.last_seen.was_long_before(taken_at) {
            self.rest.clear();
            self.last_two.clear();
        }
        if let Some(two_ago) = self.last_two.oldest_if_full() {
            self.steps_deg.push(length(self.offset_deg(two_ago, gaze)));
        }
        self.last_two.push(gaze);

        let centre = middle(&self.rest).unwrap_or(gaze);
        let offset = self.offset_deg(centre, gaze);
        let is_far = length(offset) > self.jump_limit_deg();
        match self.outlier.take() {
            Some(first) if is_far && same_side(offset, self.offset_deg(centre, first)) => {
                self.rest.clear();
                self.rest.push(first);
                self.rest.push(gaze);
            }
            _ if is_far => self.outlier = Some(gaze),
            _ => self.rest.push(gaze),
        }
        middle(&self.rest).unwrap_or(gaze)
    }

    fn jump_limit_deg(&self) -> f64 {
        if self.steps_deg.len() < FEWEST_JITTER_PICTURES {
            return WIDEST_JUMP_LIMIT_DEG;
        }
        let step_deg = median::<JITTER_PICTURES>(self.steps_deg.iter()).unwrap_or(0.0);
        (JUMP_PER_JITTER * step_deg / MEDIAN_STEP_PER_JITTER)
            .clamp(NARROWEST_JUMP_LIMIT_DEG, WIDEST_JUMP_LIMIT_DEG)
    }

    fn offset_deg(&self, from: FromScreenCentre, to: FromScreenCentre) -> [f64; 2] {
        [to.right_cm - from.right_cm, to.up_cm - from.up_cm].map(|cm| cm / self.one_degree_cm)
    }
}

fn length([right, up]: [f64; 2]) -> f64 {
    right.hypot(up)
}

fn same_side(a: [f64; 2], b: [f64; 2]) -> bool {
    a[0] * b[0] + a[1] * b[1] > 0.0
}

fn middle(rest: &Recent<FromScreenCentre>) -> Option<FromScreenCentre> {
    Some(FromScreenCentre {
        right_cm: median::<REST_PICTURES>(rest.iter().map(|gaze| gaze.right_cm))?,
        up_cm: median::<REST_PICTURES>(rest.iter().map(|gaze| gaze.up_cm))?,
    })
}

fn median<const MOST: usize>(values: impl Iterator<Item = f64>) -> Option<f64> {
    let mut sorted = [f64::INFINITY; MOST];
    let mut count = 0;
    for (slot, value) in sorted.iter_mut().zip(values) {
        *slot = value;
        count += 1;
    }
    sorted.sort_unstable_by(f64::total_cmp);
    let above = sorted.get(count / 2).filter(|_| count > 0)?;
    Some((sorted[(count - 1) / 2] + above) / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EYES_TO_SCREEN_CM: f64 = 60.0;
    const ONE_DEGREE_CM: f64 = 1.0473;
    const PICTURE: Duration = Duration::from_millis(16);

    struct Watch {
        calm: Calm,
        taken_at: Duration,
        jitter_deg: f64,
        pictures: usize,
    }

    impl Watch {
        fn new(jitter_deg: f64) -> Self {
            Self {
                calm: Calm::new(EYES_TO_SCREEN_CM),
                taken_at: Duration::ZERO,
                jitter_deg,
                pictures: 0,
            }
        }

        fn look_at(&mut self, right_deg: f64) -> f64 {
            let jitter = [0.9, -0.4, -1.1, 0.2, 1.0, -0.7, 0.1][self.pictures % 7];
            self.look(right_deg + jitter * self.jitter_deg, 0.0)[0]
        }

        fn look(&mut self, right_deg: f64, up_deg: f64) -> [f64; 2] {
            self.pictures += 1;
            self.taken_at += PICTURE;
            let gaze = FromScreenCentre {
                right_cm: right_deg * ONE_DEGREE_CM,
                up_cm: up_deg * ONE_DEGREE_CM,
            };
            let calm = self.calm.settle(gaze, self.taken_at);
            [calm.right_cm, calm.up_cm].map(|cm| cm / ONE_DEGREE_CM)
        }

        fn rest_at(&mut self, right_deg: f64) {
            for _ in 0..70 {
                self.look_at(right_deg);
            }
        }
    }

    #[test]
    fn a_resting_eye_stays_within_a_fifth_of_its_jitter() {
        let mut watch = Watch::new(0.5);
        watch.rest_at(3.0);
        for _ in 0..20 {
            let off_deg = watch.look_at(3.0) - 3.0;
            assert!(off_deg.abs() <= 0.1, "{off_deg}");
        }
    }

    #[test]
    fn a_two_degree_jump_is_followed_on_its_second_picture() {
        let mut watch = Watch::new(0.2);
        watch.rest_at(0.0);
        assert!(watch.look_at(2.0) < 0.2);
        assert!(watch.look_at(2.0) > 1.7);
    }

    #[test]
    fn a_single_stray_picture_is_ignored() {
        let mut watch = Watch::new(0.2);
        watch.rest_at(0.0);
        assert!(watch.look_at(9.0) < 0.2);
        assert!(watch.look_at(0.0) < 0.2);
        assert!(watch.look_at(-9.0) > -0.2);
    }

    #[test]
    fn strays_to_opposite_sides_are_not_a_jump() {
        let mut watch = Watch::new(0.2);
        watch.rest_at(0.0);
        watch.look_at(9.0);
        assert!(watch.look_at(-5.0).abs() < 0.2);
    }

    #[test]
    fn a_jump_right_after_a_stray_picture_is_followed_as_fast() {
        let mut watch = Watch::new(0.2);
        watch.rest_at(0.0);
        watch.look_at(-9.0);
        watch.look_at(9.0);
        assert!(watch.look_at(9.0) > 8.7);
    }

    #[test]
    fn a_jump_upwards_is_followed_too() {
        let mut watch = Watch::new(0.0);
        watch.rest_at(0.0);
        watch.look(0.0, 6.0);
        let [_, up_deg] = watch.look(0.0, 6.4);
        assert!((up_deg - 6.2).abs() < 1e-3, "{up_deg}");
    }

    #[test]
    fn a_six_degree_jump_is_followed_before_the_jitter_is_known() {
        let mut watch = Watch::new(0.0);
        for _ in 0..5 {
            watch.look_at(0.0);
        }
        watch.look_at(6.0);
        assert!((watch.look_at(6.0) - 6.0).abs() < 1e-3);
    }

    #[test]
    fn a_clock_that_goes_back_does_not_disturb_a_rest() {
        let mut watch = Watch::new(0.2);
        watch.taken_at = Duration::from_secs(1000);
        watch.rest_at(4.0);
        watch.taken_at = Duration::ZERO;
        assert!((watch.look_at(4.0) - 4.0).abs() < 0.2);
    }

    #[test]
    fn a_shaky_gaze_needs_a_wider_jump() {
        let mut watch = Watch::new(1.5);
        watch.rest_at(0.0);
        watch.look_at(2.0);
        assert!(watch.look_at(2.0) < 1.0);
    }

    #[test]
    fn starts_anew_when_the_eyes_were_gone() {
        let mut watch = Watch::new(0.0);
        watch.rest_at(0.0);
        watch.taken_at += Duration::from_millis(250);
        assert!((watch.look_at(7.0) - 7.0).abs() < 1e-9);
    }
}
