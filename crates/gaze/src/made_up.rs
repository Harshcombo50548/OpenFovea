use openfovea_core::{EyePair, FromScreenCentre, Point};

use crate::calibration::Look;
use crate::place::{Camera, EyeGap, Place};
use crate::vector::{Vector, cross, dot, subtract, unit};
use crate::view::{Mounting, ScreenView};

pub const FEATURES: usize = 10;
pub const CAMERA: Camera = Camera {
    focal_px: 1500.0,
    centre: Point { x: 540.0, y: 960.0 },
};
pub const HOME: Head = Head {
    cm_from_camera: [-3.0, -1.0, 63.0],
    tilt_deg: 0.0,
};
const GAP_CM: f64 = 6.3;
const LOOKS_UP_DEG: f64 = 36.0;
const BELOW_CM: f64 = 22.0;
const IN_FRONT_CM: f64 = 5.0;

#[derive(Clone, Copy, Debug)]
pub struct Head {
    pub cm_from_camera: Vector,
    pub tilt_deg: f64,
}

pub fn gap() -> EyeGap {
    EyeGap::from_iris(GAP_CM, 1.17).unwrap()
}

pub fn screen() -> ScreenView {
    ScreenView::new(Mounting {
        looks_up_deg: LOOKS_UP_DEG,
        below_screen_centre_cm: BELOW_CM,
        in_front_of_screen_cm: IN_FRONT_CM,
    })
}

pub fn at(right_cm: f64, up_cm: f64) -> FromScreenCentre {
    FromScreenCentre { right_cm, up_cm }
}

pub fn miss_cm(got: FromScreenCentre, expected: FromScreenCentre) -> f64 {
    (got.right_cm - expected.right_cm).hypot(got.up_cm - expected.up_cm)
}

impl Head {
    pub fn eyes(self) -> EyePair {
        let [x, y, z] = self.cm_from_camera;
        let (sin, cos) = self.tilt_deg.to_radians().sin_cos();
        let point = |along_cm: f64| Point {
            x: ((x + along_cm * cos) / z * CAMERA.focal_px + 540.0) as f32,
            y: ((y + along_cm * sin) / z * CAMERA.focal_px + 960.0) as f32,
        };
        EyePair {
            left: point(-GAP_CM / 2.0),
            right: point(GAP_CM / 2.0),
        }
    }

    pub fn place(self) -> Place {
        CAMERA.place(self.eyes(), gap()).unwrap()
    }

    pub fn level_eye_features(self, target: FromScreenCentre) -> [f32; FEATURES] {
        let gaze = subtract(cm_from_camera(target), self.cm_from_camera);
        let [x, y, z] = self.axes_of_the_level_picture().map(|axis| dot(axis, gaze));
        let (across, down) = (x / z, y / z);
        [
            1.0,
            across,
            down,
            across * across,
            across * down,
            down * down,
            across * across * across,
            across * across * down,
            across * down * down,
            down * down * down,
        ]
        .map(|feature| 100.0 * feature as f32)
    }

    fn axes_of_the_level_picture(self) -> [Vector; 3] {
        const SMALL_STEP: f64 = 1e-6;
        let [x, y, z] = self.cm_from_camera;
        let (sin, cos) = self.tilt_deg.to_radians().sin_cos();
        let ray_after = |step: f64| unit([x / z + step * cos, y / z + step * sin, 1.0]);
        let forward = ray_after(0.0);
        let right = unit(subtract(ray_after(SMALL_STEP), forward));
        [right, cross(forward, right), forward]
    }

    pub fn look(self, target: FromScreenCentre) -> Look<FEATURES> {
        Look {
            level_eye_features: self.level_eye_features(target),
            weight: 1.0,
            eyes: self.place(),
            target,
        }
    }

    pub fn thirteen_dots(self) -> Vec<Look<FEATURES>> {
        let grid = [-27.0, 0.0, 27.0]
            .into_iter()
            .flat_map(|right_cm| [-15.3, 0.0, 15.3].map(|up_cm| at(right_cm, up_cm)));
        let between = [(-13.5, -7.6), (13.5, -7.6), (-13.5, 7.6), (13.5, 7.6)];
        grid.chain(between.map(|(right_cm, up_cm)| at(right_cm, up_cm)))
            .map(|target| self.look(target))
            .collect()
    }
}

fn cm_from_camera(target: FromScreenCentre) -> Vector {
    let (sin, cos) = LOOKS_UP_DEG.to_radians().sin_cos();
    let up_cm = target.up_cm + BELOW_CM;
    [
        -target.right_cm,
        -up_cm * cos - IN_FRONT_CM * sin,
        up_cm * sin - IN_FRONT_CM * cos,
    ]
}
