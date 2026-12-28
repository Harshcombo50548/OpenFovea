use openfovea_core::FromScreenCentre;

use crate::place::Place;
use crate::vector::{Axes, Vector, add, dot, scale, subtract};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mounting {
    pub looks_up_deg: f64,
    pub below_screen_centre_cm: f64,
    pub in_front_of_screen_cm: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenView {
    centre: Vector,
    right_down_behind: Axes,
}

impl ScreenView {
    pub fn new(camera: Mounting) -> Self {
        let (sin, cos) = camera.looks_up_deg.to_radians().sin_cos();
        let up = [0.0, -cos, sin];
        let towards_person = [0.0, sin, cos];
        Self {
            centre: subtract(
                scale(up, camera.below_screen_centre_cm),
                scale(towards_person, camera.in_front_of_screen_cm),
            ),
            right_down_behind: Axes([
                [-1.0, 0.0, 0.0],
                scale(up, -1.0),
                scale(towards_person, -1.0),
            ]),
        }
    }

    pub(crate) fn distance_cm(&self, eyes: Place) -> f64 {
        let [.., behind] = self.right_down_behind.0;
        dot(subtract(self.centre, eyes.cm_from_camera()), behind)
    }

    pub(crate) fn after_moving(
        &self,
        from: Place,
        to: Place,
        looked_at: FromScreenCentre,
    ) -> Option<FromScreenCentre> {
        let on_screen = [looked_at.right_cm, -looked_at.up_cm, 0.0];
        let target = add(self.centre, self.right_down_behind.direction(on_screen));
        let towards_target = subtract(target, from.cm_from_camera());
        let as_seen = from
            .axes_of_a_camera_that_sees_it_level()
            .measure(towards_target);
        let sight = to.axes_of_a_camera_that_sees_it_level().direction(as_seen);

        let eye = subtract(to.cm_from_camera(), self.centre);
        let [.., behind] = self.right_down_behind.0;
        let approach = dot(sight, behind);
        let hit = add(eye, scale(sight, -dot(eye, behind) / approach));
        let [right_cm, down_cm, _] = self.right_down_behind.measure(hit);
        (approach > 0.0).then_some(FromScreenCentre {
            right_cm,
            up_cm: -down_cm,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STRAIGHT_AHEAD: Mounting = Mounting {
        looks_up_deg: 0.0,
        below_screen_centre_cm: 0.0,
        in_front_of_screen_cm: 0.0,
    };

    fn lands(
        camera: Mounting,
        from: Vector,
        to: Vector,
        looked_at: (f64, f64),
    ) -> Option<(f64, f64)> {
        let [from, to] = [from, to].map(Place::upright_at);
        let looked_at = FromScreenCentre {
            right_cm: looked_at.0,
            up_cm: looked_at.1,
        };
        let landed = ScreenView::new(camera).after_moving(from, to, looked_at)?;
        Some((landed.right_cm, landed.up_cm))
    }

    fn assert_lands(got: Option<(f64, f64)>, expected: (f64, f64)) {
        let (right, up) = got.unwrap();
        let off = (right - expected.0).hypot(up - expected.1);
        assert!(off < 1e-9, "({right}, {up}) instead of {expected:?}");
    }

    #[test]
    fn a_head_that_stays_keeps_its_gaze_wherever_the_camera_stands() {
        for (looks_up_deg, below_screen_centre_cm) in [(36.0, 22.0), (0.0, 0.0), (-20.0, -19.0)] {
            let camera = Mounting {
                looks_up_deg,
                below_screen_centre_cm,
                in_front_of_screen_cm: 5.0,
            };
            let eye = [-3.0, 1.0, 63.0];
            assert_lands(lands(camera, eye, eye, (21.0, -9.0)), (21.0, -9.0));
        }
    }

    #[test]
    fn the_same_look_from_half_the_distance_moves_half_as_far() {
        let landed = lands(
            STRAIGHT_AHEAD,
            [0.0, 0.0, 60.0],
            [0.0, 0.0, 30.0],
            (24.0, 10.0),
        );
        assert_lands(landed, (12.0, 5.0));
    }

    #[test]
    fn a_look_into_the_camera_stays_there_when_the_head_moves() {
        let landed = lands(
            STRAIGHT_AHEAD,
            [0.0, 0.0, 60.0],
            [35.0, -12.0, 50.0],
            (0.0, 0.0),
        );
        assert_lands(landed, (0.0, 0.0));
    }

    #[test]
    fn a_camera_below_the_screen_finds_itself_below_the_centre() {
        let camera = Mounting {
            looks_up_deg: 36.0,
            below_screen_centre_cm: 22.0,
            in_front_of_screen_cm: 0.0,
        };
        let landed = lands(camera, [0.0, 0.0, 65.0], [10.0, 5.0, 60.0], (0.0, -22.0));
        assert_lands(landed, (0.0, -22.0));
    }

    #[test]
    fn a_look_away_from_the_screen_has_no_place_on_it() {
        let landed = lands(
            STRAIGHT_AHEAD,
            [0.0, 0.0, 10.0],
            [60.0, 0.0, 10.0],
            (60.0, 0.0),
        );
        assert_eq!(landed, None);
    }
}
