use openfovea_core::{EyePair, EyeStrip, FullFrame, Point, StripArea, StripError, Wiped};

pub const ROWS: usize = 40;
pub const COLUMNS: usize = 64;
pub const PIXELS: usize = ROWS * COLUMNS;
const PIXELS_PER_EYE_DISTANCE: f32 = 100.0;
const NEIGHBOURS_IN_GAP: f32 = 4.0;
const DARKEST: f32 = 0.03;
const WEAKEST_CONTRAST: f32 = 0.02;
const REACH_OF_SLOW_LIGHT_PX: [usize; 2] = [9, 5];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EyeCorners {
    pub from_left_to_right: [Point; 4],
}

impl EyeCorners {
    pub fn eyes(&self) -> EyePair {
        let [a, b, c, d] = self.from_left_to_right;
        EyePair {
            left: middle(a, b),
            right: middle(c, d),
        }
    }
}

pub struct EyePictures {
    pub(crate) eyes: [Wiped<f32>; 2],
    pub(crate) corners: [f32; 8],
}

openfovea_core::must_not_implement!(EyePictures: Clone, std::fmt::Debug, std::fmt::Display);

impl EyePictures {
    pub fn cut(frame: FullFrame, corners: EyeCorners) -> Result<Self, StripError> {
        let eyes = corners.eyes();
        let centre = middle(eyes.left, eyes.right);
        let across = [eyes.right.x - eyes.left.x, eyes.right.y - eyes.left.y];
        let eye_distance = across[0].hypot(across[1]);
        let step = eye_distance / PIXELS_PER_EYE_DISTANCE;
        let strip = frame.into_eye_strip(
            eyes,
            StripArea {
                centre,
                width: (eye_distance + COLUMNS as f32 * step).ceil() as u32,
                height: (ROWS as f32 * step).ceil() as u32,
                gap: (eye_distance - COLUMNS as f32 * step - NEIGHBOURS_IN_GAP) as u32,
            },
        )?;

        let level = across.map(|part| part / (eye_distance * eye_distance));
        let mut on_eye_line = [0.0; 8];
        for (pair, corner) in on_eye_line
            .chunks_exact_mut(2)
            .zip(corners.from_left_to_right)
        {
            let (x, y) = (corner.x - centre.x, corner.y - centre.y);
            pair.copy_from_slice(&[x * level[0] + y * level[1], y * level[0] - x * level[1]]);
        }
        let across_eye_line = on_eye_line.iter().step_by(2);
        if !across_eye_line.is_sorted_by(|before, after| before < after) {
            return Err(StripError::BadEyes);
        }
        let shrunk = Shrunk::new(&strip, step);
        Ok(Self {
            eyes: [
                even_light(shrunk.eye(-eye_distance / 2.0, 1.0)),
                even_light(shrunk.eye(eye_distance / 2.0, -1.0)),
            ],
            corners: on_eye_line,
        })
    }
}

fn middle(a: Point, b: Point) -> Point {
    Point {
        x: (a.x + b.x) / 2.0,
        y: (a.y + b.y) / 2.0,
    }
}

struct Shrunk {
    lines: Wiped<f32>,
    width: usize,
    step: f32,
}

impl Shrunk {
    fn new(strip: &EyeStrip, step: f32) -> Self {
        let area = strip.area();
        let width = area.width as usize;
        let samples = samples_per_pixel(step);
        let share = 1.0 / (samples * samples * 255) as f32;
        let mut lines = Wiped::new(vec![0.0; ROWS * width]);
        let down = sample_places(ROWS, area.height, 0.0, step);
        for (sums, near) in lines
            .chunks_exact_mut(width)
            .zip(down.chunks_exact(samples))
        {
            for &(above, below, y) in near {
                let above = &strip.pixels()[above * width..][..width];
                let below = &strip.pixels()[below * width..][..width];
                for ((sum, above), below) in sums.iter_mut().zip(above).zip(below) {
                    *sum += (f32::from(*above) * (1.0 - y) + f32::from(*below) * y) * share;
                }
            }
        }
        Self { lines, width, step }
    }

    fn eye(&self, from_centre_px: f32, direction: f32) -> Wiped<f32> {
        let step = self.step * direction;
        let across = sample_places(COLUMNS, self.width as u32, from_centre_px, step);
        let samples = samples_per_pixel(self.step);
        let mut pixels = Wiped::new(Vec::with_capacity(PIXELS));
        for line in self.lines.chunks_exact(self.width) {
            let between =
                |&(left, right, x): &(usize, usize, f32)| line[left] * (1.0 - x) + line[right] * x;
            let sums = across.chunks_exact(samples);
            pixels.extend(sums.map(|near| near.iter().map(between).sum::<f32>()));
        }
        pixels
    }
}

fn samples_per_pixel(step: f32) -> usize {
    (step.abs().ceil() as usize).max(1)
}

fn sample_places(
    count: usize,
    length: u32,
    from_centre_px: f32,
    step: f32,
) -> Vec<(usize, usize, f32)> {
    let samples = samples_per_pixel(step);
    let apart = step / samples as f32;
    let middle = length as f32 / 2.0 + from_centre_px;
    let from_middle = |place| place as f32 + 0.5 - (count * samples) as f32 / 2.0;
    (0..count * samples)
        .map(|place| neighbours(middle + from_middle(place) * apart, length as usize))
        .collect()
}

fn neighbours(position: f32, count: usize) -> (usize, usize, f32) {
    let last = count - 1;
    let from_first = (position - 0.5).clamp(0.0, last as f32);
    let before = from_first as usize;
    (before, (before + 1).min(last), from_first - before as f32)
}

fn even_light(mut picture: Wiped<f32>) -> Wiped<f32> {
    for pixel in picture.iter_mut() {
        *pixel = (*pixel + DARKEST).ln();
    }
    let slow = REACH_OF_SLOW_LIGHT_PX
        .iter()
        .fold(Wiped::new(picture.to_vec()), |light, &reach| {
            blurred(&light, reach)
        });
    for (pixel, light) in picture.iter_mut().zip(slow.iter()) {
        *pixel -= light;
    }
    let mean = picture.iter().sum::<f32>() / PIXELS as f32;
    let squares: f32 = picture.iter().map(|pixel| (pixel - mean).powi(2)).sum();
    let contrast = (squares / (PIXELS - 1) as f32).sqrt() + WEAKEST_CONTRAST;
    for pixel in picture.iter_mut() {
        *pixel /= contrast;
    }
    picture
}

fn blurred(picture: &[f32], reach: usize) -> Wiped<f32> {
    let down = means_down_turned::<COLUMNS, ROWS>(picture, reach);
    means_down_turned::<ROWS, COLUMNS>(&down, reach)
}

fn means_down_turned<const WIDTH: usize, const HEIGHT: usize>(
    picture: &[f32],
    reach: usize,
) -> Wiped<f32> {
    let lines = picture.as_chunks::<WIDTH>().0;
    let line = |place: usize| &lines[place.saturating_sub(reach).min(HEIGHT - 1)];
    let mut sums = [0.0; WIDTH];
    for place in 0..=2 * reach {
        for (sum, value) in sums.iter_mut().zip(line(place)) {
            *sum += f64::from(*value);
        }
    }
    let mut turned = Wiped::new(vec![0.0; WIDTH * HEIGHT]);
    for place in 0..HEIGHT {
        let means = sums.map(|sum| (sum / (2 * reach + 1) as f64) as f32);
        for (line, mean) in turned.as_chunks_mut::<HEIGHT>().0.iter_mut().zip(means) {
            line[place] = mean;
        }
        let (next, last) = (line(place + 2 * reach + 1), line(place));
        for ((sum, next), last) in sums.iter_mut().zip(next).zip(last) {
            *sum += f64::from(*next) - f64::from(*last);
        }
    }
    turned
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use zeroize::ZeroizeOnDrop;

    use super::*;

    const WIDTH: u32 = 700;
    const HEIGHT: u32 = 600;

    #[derive(Clone, Copy)]
    struct Face {
        middle: Point,
        eye_distance_px: f32,
        tilt_deg: f32,
        light_from_left: f32,
    }

    const FACE: Face = Face {
        middle: Point { x: 340.0, y: 290.0 },
        eye_distance_px: 200.0,
        tilt_deg: 0.0,
        light_from_left: 0.0,
    };

    impl Face {
        fn point(&self, across: f32, down: f32) -> Point {
            let (sin, cos) = self.tilt_deg.to_radians().sin_cos();
            Point {
                x: self.middle.x + (across * cos - down * sin) * self.eye_distance_px,
                y: self.middle.y + (across * sin + down * cos) * self.eye_distance_px,
            }
        }

        fn corners(&self) -> EyeCorners {
            let on_eye_line = [(-0.7, 0.02), (-0.3, -0.02), (0.3, -0.02), (0.7, 0.02)];
            EyeCorners {
                from_left_to_right: on_eye_line.map(|(across, down)| self.point(across, down)),
            }
        }

        fn brightness(&self, x: f32, y: f32) -> f32 {
            let (x, y) = (x - self.middle.x, y - self.middle.y);
            let (sin, cos) = self.tilt_deg.to_radians().sin_cos();
            let across = (x * cos + y * sin) / self.eye_distance_px;
            let down = (y * cos - x * sin) / self.eye_distance_px;
            let from_eye = across.abs() - 0.5;
            let spot = |at: (f32, f32), size: f32| {
                let squares = (from_eye - at.0).powi(2) + (down - at.1).powi(2);
                (-squares / (2.0 * size * size)).exp()
            };
            let skin_and_eye =
                150.0 - 110.0 * spot((0.05, 0.01), 0.06) + 60.0 * spot((-0.12, 0.0), 0.05);
            skin_and_eye * (self.light_from_left * across).exp()
        }

        fn frame(&self) -> FullFrame {
            let pixels = (0..HEIGHT)
                .flat_map(|y| (0..WIDTH).map(move |x| (x as f32 + 0.5, y as f32 + 0.5)))
                .map(|(x, y)| self.brightness(x, y) as u8)
                .collect();
            FullFrame::new(pixels, WIDTH, HEIGHT, Duration::ZERO).unwrap()
        }

        fn pictures(&self) -> EyePictures {
            EyePictures::cut(self.frame(), self.corners()).unwrap()
        }
    }

    fn furthest_apart(a: &[f32], b: &[f32]) -> f32 {
        let apart = a.iter().zip(b).map(|(a, b)| (a - b).abs());
        apart.fold(0.0, f32::max)
    }

    fn assert_same_as_upright(face: Face, limit: f32) {
        let (expected, got) = (FACE.pictures(), face.pictures());
        for (expected, got) in expected.eyes.iter().zip(got.eyes.iter()) {
            let apart = furthest_apart(expected, got);
            assert!(apart < limit, "{apart}");
        }
        assert!(furthest_apart(&expected.corners, &got.corners) < 1e-4);
    }

    #[test]
    fn eye_pictures_are_wiped() {
        fn is_wiped(_: &impl ZeroizeOnDrop) {}
        is_wiped(&FACE.pictures().eyes);
    }

    #[test]
    fn the_second_eye_is_mirrored_so_that_both_look_alike() {
        let pictures = FACE.pictures();
        assert!(furthest_apart(&pictures.eyes[0], &pictures.eyes[1]) < 0.1);
        let darkest = |eye: &[f32]| {
            let columns = eye.iter().enumerate();
            columns.min_by(|a, b| a.1.total_cmp(b.1)).unwrap().0 % COLUMNS
        };
        assert!((25..=28).contains(&darkest(&pictures.eyes[0])));
    }

    #[test]
    fn looks_the_way_the_network_was_taught() {
        let from_training = [
            (20, 27, -5.75),
            (20, 44, 1.76),
            (20, 20, -1.24),
            (20, 34, -0.54),
            (13, 27, -0.75),
            (28, 27, -0.74),
            (20, 8, 0.23),
        ];
        let [eye, _] = &FACE.pictures().eyes;
        for (row, column, expected) in from_training {
            let got = eye[row * COLUMNS + column];
            assert!((got - expected).abs() < 0.06, "{got}, not {expected}");
        }
    }

    #[test]
    fn every_pixel_of_a_large_face_counts_when_it_is_shrunk() {
        let face = Face {
            eye_distance_px: 300.0,
            ..FACE
        };
        let one_bright_in_each_three = |x: u32| {
            let (three, place) = (x.div_ceil(3), (x + 2) % 3);
            if three % 3 == place { 240 } else { 0 }
        };
        let pixels = (0..WIDTH * HEIGHT).map(|n| one_bright_in_each_three(n % WIDTH));
        let frame = FullFrame::new(pixels.collect(), WIDTH, HEIGHT, Duration::ZERO).unwrap();
        let pictures = EyePictures::cut(frame, face.corners()).unwrap();
        assert!(furthest_apart(&pictures.eyes[0], &[0.0; PIXELS]) < 1e-3);
    }

    #[test]
    fn corners_are_shares_of_the_distance_between_the_eyes() {
        let expected = [-0.7, 0.02, -0.3, -0.02, 0.3, -0.02, 0.7, 0.02];
        assert!(furthest_apart(&FACE.pictures().corners, &expected) < 1e-5);
    }

    #[test]
    fn a_tilted_head_gives_the_same_pictures() {
        assert_same_as_upright(
            Face {
                tilt_deg: 17.0,
                ..FACE
            },
            0.15,
        );
    }

    #[test]
    fn a_face_closer_to_the_camera_gives_the_same_pictures() {
        assert_same_as_upright(
            Face {
                eye_distance_px: 290.0,
                ..FACE
            },
            0.15,
        );
    }

    #[test]
    fn light_from_the_side_hardly_shows() {
        assert_same_as_upright(
            Face {
                light_from_left: 0.6,
                ..FACE
            },
            0.35,
        );
    }

    #[test]
    fn eyes_at_the_edge_of_the_picture_are_refused() {
        let face = Face {
            middle: Point { x: 120.0, y: 290.0 },
            ..FACE
        };
        let refused = EyePictures::cut(face.frame(), face.corners()).err();
        assert_eq!(refused, Some(StripError::OutsideFrame));
    }

    #[test]
    fn corners_in_another_order_are_refused() {
        let [a, b, c, d] = FACE.corners().from_left_to_right;
        let on_its_side = Face {
            tilt_deg: 90.0,
            ..FACE
        };
        let mut sorted_by_x = on_its_side.corners();
        sorted_by_x
            .from_left_to_right
            .sort_by(|a, b| a.x.total_cmp(&b.x));
        let wrong_orders = [[b, a, d, c], [a, c, b, d], [a, a, c, d]];
        let wrong = wrong_orders.map(|from_left_to_right| EyeCorners { from_left_to_right });
        for corners in wrong {
            let refused = EyePictures::cut(FACE.frame(), corners).err();
            assert_eq!(refused, Some(StripError::BadEyes), "{corners:?}");
        }
        let refused = EyePictures::cut(on_its_side.frame(), sorted_by_x).err();
        assert_eq!(refused, Some(StripError::BadEyes));
    }
}
