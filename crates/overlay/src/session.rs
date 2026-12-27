use std::hash::{BuildHasher, RandomState};
use std::time::Duration;

const TIME_PER_TARGET: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub x_px: u32,
    pub y_px: u32,
}

impl Target {
    pub(crate) fn fits(self, width_px: u32, height_px: u32) -> bool {
        self.x_px < width_px && self.y_px < height_px
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShownTarget {
    pub target: Target,
    pub appeared: Duration,
}

#[derive(Debug)]
pub enum Session {
    Finished(Vec<ShownTarget>),
    Ended,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Show(Target),
    Wait(Duration),
    Finish(Vec<ShownTarget>),
}

pub(crate) struct Schedule {
    waiting: Vec<Target>,
    shown: Vec<ShownTarget>,
}

impl Schedule {
    pub(crate) fn in_random_order(targets: &[Target]) -> Self {
        let mut waiting = targets.to_vec();
        let random = RandomState::new();
        for last in (1..waiting.len()).rev() {
            let pick = random.hash_one(last) % (last as u64 + 1);
            waiting.swap(last, pick as usize);
        }
        Self {
            waiting,
            shown: Vec::new(),
        }
    }

    pub(crate) fn next(&mut self, now: Duration) -> Step {
        if let Some(current) = self.shown.last() {
            let left = (current.appeared + TIME_PER_TARGET).saturating_sub(now);
            if !left.is_zero() {
                return Step::Wait(left);
            }
        }
        match self.waiting.pop() {
            Some(target) => Step::Show(target),
            None => Step::Finish(std::mem::take(&mut self.shown)),
        }
    }

    pub(crate) fn appeared(&mut self, target: Target, at: Duration) {
        self.shown.push(ShownTarget {
            target,
            appeared: at,
        });
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    const DRAWING_TIME: Duration = Duration::from_millis(23);

    fn row_of(count: u32) -> Vec<Target> {
        (0..count).map(|x_px| Target { x_px, y_px: 7 }).collect()
    }

    fn play(targets: &[Target]) -> Vec<ShownTarget> {
        let mut schedule = Schedule::in_random_order(targets);
        let mut now = Duration::from_secs(90_000);
        loop {
            match schedule.next(now) {
                Step::Show(target) => {
                    now += DRAWING_TIME;
                    schedule.appeared(target, now);
                }
                Step::Wait(time) => now += time,
                Step::Finish(shown) => {
                    if let Some(last) = shown.last() {
                        assert_eq!(now, last.appeared + Duration::from_secs(2));
                    }
                    return shown;
                }
            }
        }
    }

    fn order(shown: &[ShownTarget]) -> Vec<u32> {
        shown.iter().map(|shown| shown.target.x_px).collect()
    }

    #[test]
    fn the_corner_pixels_are_the_last_ones_that_fit() {
        let fits = |x_px, y_px| Target { x_px, y_px }.fits(1920, 1080);
        assert!(fits(0, 0) && fits(1919, 1079));
        assert!(!fits(1920, 1079) && !fits(1919, 1080));
    }

    #[test]
    fn every_target_is_shown_exactly_once() {
        for count in [0, 1, 2, 20] {
            let mut seen = order(&play(&row_of(count)));
            seen.sort_unstable();
            assert_eq!(seen, (0..count).collect::<Vec<_>>());
        }
    }

    #[test]
    fn a_target_given_twice_is_shown_twice() {
        let target = Target { x_px: 3, y_px: 4 };
        let seen: Vec<Target> = play(&[target; 2]).iter().map(|s| s.target).collect();
        assert_eq!(seen, [target; 2]);
    }

    #[test]
    fn each_target_stays_two_seconds_after_it_appeared() {
        for pair in play(&row_of(5)).windows(2) {
            let time_on_screen = pair[1].appeared - pair[0].appeared;
            assert_eq!(time_on_screen, Duration::from_millis(2023));
        }
    }

    #[test]
    fn waiting_counts_from_when_the_target_appeared() {
        let target = Target { x_px: 1, y_px: 2 };
        let mut schedule = Schedule::in_random_order(&[target]);
        let started = Duration::from_millis(100);
        assert_eq!(schedule.next(started), Step::Show(target));
        schedule.appeared(target, Duration::from_millis(130));
        let left = |ms| Step::Wait(Duration::from_millis(ms));
        assert_eq!(schedule.next(Duration::from_millis(130)), left(2000));
        assert_eq!(schedule.next(Duration::from_millis(2129)), left(1));
        let shown = ShownTarget {
            target,
            appeared: Duration::from_millis(130),
        };
        assert_eq!(
            schedule.next(Duration::from_millis(2130)),
            Step::Finish(vec![shown])
        );
    }

    #[test]
    fn every_order_is_equally_likely() {
        let mut times_seen: HashMap<Vec<u32>, u32> = HashMap::new();
        for _ in 0..6000 {
            *times_seen.entry(order(&play(&row_of(3)))).or_default() += 1;
        }
        assert_eq!(times_seen.len(), 6);
        for (order, times) in times_seen {
            assert!((800..1200).contains(&times), "{order:?} came {times} times");
        }
    }
}
