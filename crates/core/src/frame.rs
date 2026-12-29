use std::array;
use std::fmt;
use std::time::Duration;

use zeroize::Zeroizing;

use crate::wiped::Wiped;

const MAX_STRIP_WIDTH_PER_EYE_DISTANCE: f32 = 2.0;
const MAX_STRIP_HEIGHT_PER_EYE_DISTANCE: f32 = 0.5;
const MAX_SIDEWAYS_OFFSET_PER_EYE_DISTANCE: f32 = 0.15;
const MAX_UP_OR_DOWN_OFFSET_PER_EYE_DISTANCE: f32 = 0.05;
const MAX_EYE_DISTANCE_PER_SHORTER_SIDE: f32 = 0.5;
const PIXELS_AT_ONCE: usize = 16;
const FIRST_WITHOUT_FRACTION: f32 = 8_388_608.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EyePair {
    pub left: Point,
    pub right: Point,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripArea {
    pub centre: Point,
    pub width: u32,
    pub height: u32,
    pub gap: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameError {
    Empty,
    WrongSize { expected_bytes: u64, got_bytes: u64 },
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("frame has no width or no height"),
            Self::WrongSize {
                expected_bytes,
                got_bytes,
            } => write!(f, "frame needs {expected_bytes} bytes but has {got_bytes}"),
        }
    }
}

impl std::error::Error for FrameError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StripError {
    BadEyes,
    Empty,
    TooLarge,
    OffCentre,
    OutsideFrame,
}

impl fmt::Display for StripError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::BadEyes => "eye positions cannot belong to one face in the frame",
            Self::Empty => "strip is empty",
            Self::TooLarge => "strip is larger than two eyes",
            Self::OffCentre => "strip is not centred between the eyes",
            Self::OutsideFrame => "strip needs pixels from outside the frame",
        })
    }
}

impl std::error::Error for StripError {}

struct EyeLine {
    middle: Point,
    distance: f32,
    along: Point,
}

impl EyeLine {
    fn check_limits(&self, area: StripArea) -> Result<(), StripError> {
        if area.width <= area.gap || area.height == 0 {
            return Err(StripError::Empty);
        }
        if area.width as f32 > self.distance * MAX_STRIP_WIDTH_PER_EYE_DISTANCE
            || area.height as f32 > self.distance * MAX_STRIP_HEIGHT_PER_EYE_DISTANCE
        {
            return Err(StripError::TooLarge);
        }
        let x = area.centre.x - self.middle.x;
        let y = area.centre.y - self.middle.y;
        let sideways = x * self.along.x + y * self.along.y;
        let down = y * self.along.x - x * self.along.y;
        if sideways.abs() <= self.distance * MAX_SIDEWAYS_OFFSET_PER_EYE_DISTANCE
            && down.abs() <= self.distance * MAX_UP_OR_DOWN_OFFSET_PER_EYE_DISTANCE
        {
            Ok(())
        } else {
            Err(StripError::OffCentre)
        }
    }

    fn pixel_centre(&self, area: StripArea, column: u32, row: u32) -> Point {
        let sideways = column as f32 + 0.5 - area.width as f32 / 2.0;
        let down = row as f32 + 0.5 - area.height as f32 / 2.0;
        Point {
            x: area.centre.x + sideways * self.along.x - down * self.along.y,
            y: area.centre.y + sideways * self.along.y + down * self.along.x,
        }
    }
}

fn whole_part(position: f32) -> f32 {
    let nearest = (position + FIRST_WITHOUT_FRACTION) - FIRST_WITHOUT_FRACTION;
    nearest - if nearest > position { 1.0 } else { 0.0 }
}

fn whole_number(whole: f32) -> u32 {
    (whole + FIRST_WITHOUT_FRACTION).to_bits() - FIRST_WITHOUT_FRACTION.to_bits()
}

fn catmull_rom_weights(t: [f32; PIXELS_AT_ONCE]) -> [[f32; PIXELS_AT_ONCE]; 4] {
    [
        t.map(|t| (-(t * t * t) + 2.0 * (t * t) - t) / 2.0),
        t.map(|t| (3.0 * (t * t * t) - 5.0 * (t * t) + 2.0) / 2.0),
        t.map(|t| (-3.0 * (t * t * t) + 4.0 * (t * t) + t) / 2.0),
        t.map(|t| (t * t * t - t * t) / 2.0),
    ]
}

pub struct FullFrame {
    pixels: Wiped<u8>,
    width: u32,
    height: u32,
    captured_at: Duration,
}

#[macro_export]
macro_rules! must_not_implement {
    ($type:ty: $($forbidden:path),+) => {
        $(const _: fn() = || {
            trait AmbiguousIfImplemented<A> {
                fn check() {}
            }
            impl<T: ?Sized> AmbiguousIfImplemented<()> for T {}
            struct HasForbiddenTrait;
            impl<T: ?Sized + $forbidden> AmbiguousIfImplemented<HasForbiddenTrait> for T {}
            let _ = <$type as AmbiguousIfImplemented<_>>::check;
        };)+
    };
}

must_not_implement!(FullFrame: Clone, fmt::Debug, fmt::Display, AsRef<[u8]>);
must_not_implement!(EyeStrip: Clone, fmt::Debug, fmt::Display);

impl FullFrame {
    pub fn new(
        pixels: Vec<u8>,
        width: u32,
        height: u32,
        captured_at: Duration,
    ) -> Result<Self, FrameError> {
        // WHY: wrapped before the checks, so a refused frame is wiped too.
        let pixels = Wiped::new(pixels);
        if width == 0 || height == 0 {
            return Err(FrameError::Empty);
        }
        let expected_bytes = u64::from(width) * u64::from(height);
        let got_bytes = pixels.len() as u64;
        if got_bytes != expected_bytes {
            return Err(FrameError::WrongSize {
                expected_bytes,
                got_bytes,
            });
        }
        Ok(Self {
            pixels,
            width,
            height,
            captured_at,
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn captured_at(&self) -> Duration {
        self.captured_at
    }

    pub fn into_eye_strip(self, eyes: EyePair, area: StripArea) -> Result<EyeStrip, StripError> {
        self.eye_strip(eyes, area)
    }

    pub fn into_eye_strip_after_two_looks<E: From<StripError>>(
        self,
        eyes: EyePair,
        area: StripArea,
        mut look: impl FnMut(&EyeStrip) -> Result<(EyePair, StripArea), E>,
    ) -> Result<EyeStrip, E> {
        let (eyes, area) = look(&self.eye_strip(eyes, area)?)?;
        let (eyes, area) = look(&self.eye_strip(eyes, area)?)?;
        Ok(self.eye_strip(eyes, area)?)
    }

    fn eye_strip(&self, eyes: EyePair, area: StripArea) -> Result<EyeStrip, StripError> {
        let line = self.eye_line_if_one_face(eyes)?;
        line.check_limits(area)?;
        let (last_column, last_row) = (area.width - 1, area.height - 1);
        let corners = [
            (0, 0),
            (last_column, 0),
            (0, last_row),
            (last_column, last_row),
        ];
        if !corners
            .iter()
            .all(|&(column, row)| self.can_sample(line.pixel_centre(area, column, row)))
        {
            return Err(StripError::OutsideFrame);
        }

        let before_gap = (area.width - area.gap) / 2;
        let width = area.width as usize;
        let mut pixels = Wiped::new(vec![0; width * area.height as usize]);
        let mut near = Zeroizing::new([[0; PIXELS_AT_ONCE]; 4]);
        for (row, pixels) in (0..area.height).zip(pixels.chunks_exact_mut(width)) {
            for side in [0..before_gap, before_gap + area.gap..area.width] {
                let blocks =
                    pixels[side.start as usize..side.end as usize].chunks_mut(PIXELS_AT_ONCE);
                for (first, pixels) in side.step_by(PIXELS_AT_ONCE).zip(blocks) {
                    let points = array::from_fn(|index| {
                        let column = (first + index as u32).min(last_column);
                        line.pixel_centre(area, column, row)
                    });
                    self.sample(points, &mut near, pixels);
                }
            }
        }
        Ok(EyeStrip {
            pixels,
            area,
            captured_at: self.captured_at,
        })
    }

    fn eye_line_if_one_face(&self, eyes: EyePair) -> Result<EyeLine, StripError> {
        let (width, height) = (self.width as f32, self.height as f32);
        let inside = |p: Point| (0.0..width).contains(&p.x) && (0.0..height).contains(&p.y);
        let (x, y) = (eyes.right.x - eyes.left.x, eyes.right.y - eyes.left.y);
        let distance = x.hypot(y);
        if inside(eyes.left)
            && inside(eyes.right)
            && distance > 0.0
            && distance <= width.min(height) * MAX_EYE_DISTANCE_PER_SHORTER_SIDE
        {
            Ok(EyeLine {
                middle: Point {
                    x: (eyes.left.x + eyes.right.x) / 2.0,
                    y: (eyes.left.y + eyes.right.y) / 2.0,
                },
                distance,
                along: Point {
                    x: x / distance,
                    y: y / distance,
                },
            })
        } else {
            Err(StripError::BadEyes)
        }
    }

    fn can_sample(&self, point: Point) -> bool {
        (1.5..self.width as f32 - 1.5).contains(&point.x)
            && (1.5..self.height as f32 - 1.5).contains(&point.y)
    }

    fn sample(
        &self,
        points: [Point; PIXELS_AT_ONCE],
        near: &mut [[u32; PIXELS_AT_ONCE]; 4],
        pixels: &mut [u8],
    ) {
        let (x, y) = (points.map(|p| p.x - 1.5), points.map(|p| p.y - 1.5));
        let (left, top) = (x.map(whole_part), y.map(whole_part));
        let column_weights = catmull_rom_weights(array::from_fn(|i| x[i] - left[i]));
        let row_weights = catmull_rom_weights(array::from_fn(|i| y[i] - top[i]));

        let width = self.width as usize;
        let first: [usize; PIXELS_AT_ONCE] = array::from_fn(|i| {
            whole_number(top[i]) as usize * width + whole_number(left[i]) as usize
        });
        let length = self.pixels.len() - 3 * width;
        let rows: [&[u8]; 4] = array::from_fn(|row| &self.pixels[row * width..][..length]);
        for (i, first) in first.into_iter().enumerate() {
            for (near, row) in near.iter_mut().zip(rows) {
                let four = &row[first..first + 4];
                near[i] = u32::from_le_bytes([four[0], four[1], four[2], four[3]]);
            }
        }

        let mut sums = [0.0; PIXELS_AT_ONCE];
        for (column, weights) in column_weights.iter().enumerate() {
            for (i, sum) in sums.iter_mut().enumerate() {
                let weighted = |row: usize| {
                    let pixel = near[row][i] >> (8 * column) & 0xff;
                    row_weights[row][i] * pixel as f32
                };
                *sum += (weighted(0) + weighted(1) + weighted(2) + weighted(3)) * weights[i];
            }
        }
        let grey = sums.map(|sum| whole_number(whole_part((sum + 0.5).clamp(0.0, 255.0))) as u8);
        pixels.copy_from_slice(&grey[..pixels.len()]);
    }
}

pub struct EyeStrip {
    pixels: Wiped<u8>,
    area: StripArea,
    captured_at: Duration,
}

impl EyeStrip {
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn area(&self) -> StripArea {
        self.area
    }

    pub fn captured_at(&self) -> Duration {
        self.captured_at
    }
}

#[cfg(test)]
mod tests {
    use zeroize::ZeroizeOnDrop;

    use super::*;

    const WIDTH: u32 = 320;
    const HEIGHT: u32 = 240;
    const LEVEL: EyePair = EyePair {
        left: Point { x: 110.0, y: 120.0 },
        right: Point { x: 210.0, y: 120.0 },
    };

    fn frame_of(width: u32, height: u32, value: impl Fn(u32, u32) -> u8) -> FullFrame {
        let pixels = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| value(x, y))
            .collect();
        FullFrame::new(pixels, width, height, Duration::from_millis(5)).unwrap()
    }

    fn eyes(left: (f32, f32), right: (f32, f32)) -> EyePair {
        let point = |(x, y)| Point { x, y };
        EyePair {
            left: point(left),
            right: point(right),
        }
    }

    fn moved(from: (f32, f32), tilt_deg: f32, sideways: f32, down: f32) -> (f32, f32) {
        let (sin, cos) = tilt_deg.to_radians().sin_cos();
        (
            from.0 + sideways * cos - down * sin,
            from.1 + sideways * sin + down * cos,
        )
    }

    fn tilted_eyes(middle: (f32, f32), tilt_deg: f32, distance: f32) -> EyePair {
        eyes(
            moved(middle, tilt_deg, -distance / 2.0, 0.0),
            moved(middle, tilt_deg, distance / 2.0, 0.0),
        )
    }

    fn area(centre: (f32, f32), width: u32, height: u32) -> StripArea {
        StripArea {
            centre: Point {
                x: centre.0,
                y: centre.1,
            },
            width,
            height,
            gap: 0,
        }
    }

    fn error(eyes: EyePair, area: StripArea) -> Option<StripError> {
        let frame = frame_of(WIDTH, HEIGHT, |_, _| 0);
        frame.into_eye_strip(eyes, area).err()
    }

    fn all_tilts() -> impl Iterator<Item = f32> {
        (0..24).map(|step| step as f32 * 15.0)
    }

    #[test]
    fn level_strip_holds_the_camera_pixels_unchanged() {
        let value = |x: u32, y: u32| (x * 3 + y * 7) as u8;
        let wanted = area((158.0, 121.5), 180, 45);
        let strip = frame_of(WIDTH, HEIGHT, value)
            .into_eye_strip(LEVEL, wanted)
            .unwrap();
        let expected: Vec<u8> = (99..144)
            .flat_map(|y| (68..248).map(move |x| value(x, y)))
            .collect();
        assert_eq!(strip.pixels(), expected);
        assert_eq!(strip.area(), wanted);
        assert_eq!(strip.captured_at(), Duration::from_millis(5));
    }

    #[test]
    fn a_gap_stays_black_and_the_columns_beside_it_are_what_they_are_without_one() {
        let bright = |x: u32, y: u32| 100 + (x * 3 + y * 7) as u8 % 100;
        let cut = |area| frame_of(WIDTH, HEIGHT, bright).into_eye_strip(LEVEL, area);
        let whole = area((158.0, 121.5), 180, 45);
        let expected = cut(whole).unwrap();
        for gap in [1, 40, 179] {
            let strip = cut(StripArea { gap, ..whole }).unwrap();
            let first = (180 - gap as usize) / 2;
            let in_gap = first..first + gap as usize;
            let pixels = strip.pixels().iter().zip(expected.pixels()).enumerate();
            for (index, (&pixel, &without_gap)) in pixels {
                let is_black = in_gap.contains(&(index % 180));
                let expected = if is_black { 0 } else { without_gap };
                assert_eq!(pixel, expected, "pixel {index} with a gap of {gap}");
            }
        }
    }

    #[test]
    fn a_gap_as_wide_as_the_strip_is_refused() {
        for gap in [100, 101, u32::MAX] {
            let nothing_left = StripArea {
                gap,
                ..area((160.0, 120.0), 100, 30)
            };
            assert_eq!(error(LEVEL, nothing_left), Some(StripError::Empty));
        }
    }

    #[test]
    fn turned_strip_is_level_and_every_pixel_comes_from_the_picture_up_to_its_edges() {
        let slope = |x: u32, y: u32| (2 * x + y) as u8;
        let gaps_px = (0..72).map(|step| step as f32 * 0.25);
        let places = gaps_px.flat_map(|gap| {
            [
                (gap, (gap, 25.0)),
                (gap, (100.0 - gap, 25.0)),
                (gap, (50.0, gap)),
                (gap, (50.0, 50.0 - gap)),
            ]
        });
        let (mut accepted, mut refused) = (0, 0);
        for (gap, middle) in places {
            for tilt_deg in all_tilts() {
                let pair = tilted_eyes(middle, tilt_deg, 13.0);
                let strip = frame_of(100, 50, slope).into_eye_strip(pair, area(middle, 24, 6));
                let Ok(strip) = strip else {
                    assert!(gap < 14.0, "{middle:?} {tilt_deg}");
                    refused += 1;
                    continue;
                };
                accepted += 1;
                for (index, &pixel) in strip.pixels().iter().enumerate() {
                    let (sideways, down) = ((index % 24) as f32 - 11.5, (index / 24) as f32 - 2.5);
                    let (x, y) = moved(middle, tilt_deg, sideways, down);
                    let expected = 2.0 * (x - 0.5) + (y - 0.5);
                    assert!(
                        (f32::from(pixel) - expected).abs() < 0.51,
                        "{middle:?} {tilt_deg}"
                    );
                }
            }
        }
        assert!(accepted > 1000 && refused > 1000);
    }

    #[test]
    fn turning_does_not_blur_a_curve() {
        let bowl = |x: f32, y: f32| 4.0 * (x - 40.0).powi(2) + 3.0 * (y - 31.0).powi(2);
        for tilt_deg in all_tilts() {
            let middle = (40.8, 31.3);
            let strip = frame_of(80, 60, |x, y| bowl(x as f32, y as f32).min(255.0) as u8)
                .into_eye_strip(tilted_eyes(middle, tilt_deg, 16.0), area(middle, 8, 6))
                .unwrap();
            for (index, &pixel) in strip.pixels().iter().enumerate() {
                let (sideways, down) = ((index % 8) as f32 - 3.5, (index / 8) as f32 - 2.5);
                let (x, y) = moved(middle, tilt_deg, sideways, down);
                let expected = bowl(x - 0.5, y - 0.5);
                assert!((f32::from(pixel) - expected).abs() < 0.51, "{tilt_deg}");
            }
        }
    }

    #[test]
    fn half_a_pixel_aside_a_line_spreads_over_two_and_nothing_leaves_black_and_white() {
        let upright = eyes((160.0, 70.0), (160.0, 170.0));
        for line_at in [90, 116, 117, 118, 152] {
            for (background, line, spread) in [(0, 160, 90), (255, 95, 165)] {
                let value = |is_line| if is_line { line } else { background };
                let expected: Vec<u8> = (0..70)
                    .map(|place| match line_at - place {
                        85 | 86 => spread,
                        _ => background,
                    })
                    .collect();
                let across = frame_of(WIDTH, HEIGHT, |x, _| value(x == line_at + 40))
                    .into_eye_strip(LEVEL, area((160.5, 120.0), 70, 1))
                    .unwrap();
                assert_eq!(across.pixels(), expected, "{line_at}");
                let down = frame_of(WIDTH, HEIGHT, |_, y| value(y == line_at))
                    .into_eye_strip(upright, area((160.0, 120.5), 70, 1))
                    .unwrap();
                assert_eq!(down.pixels(), expected, "{line_at}");
            }
        }
    }

    #[test]
    fn whole_parts_are_exact_in_frames_of_up_to_eight_million_pixels_a_side() {
        for whole in [0.0, 1.0, 2.0, 4095.0, 4096.0, 8_388_606.0, 8_388_607.0_f32] {
            let next = whole + 1.0;
            for position in [whole, whole.next_up(), whole + 0.5, next.next_down()] {
                assert_eq!(whole_part(position), whole, "{position}");
            }
            assert_eq!(f64::from(whole_number(whole)), f64::from(whole));
        }
    }

    #[test]
    fn largest_strip_is_accepted_and_one_more_pixel_is_not() {
        let middle = (160.0, 120.0);
        assert_eq!(error(LEVEL, area(middle, 200, 50)), None);
        for (width, height) in [(201, 50), (200, 51), (50, 200), (u32::MAX, u32::MAX)] {
            let refused = error(LEVEL, area(middle, width, height));
            assert_eq!(refused, Some(StripError::TooLarge));
        }
    }

    #[test]
    fn size_limits_hold_at_any_tilt() {
        let middle = (160.0, 120.0);
        for tilt_deg in all_tilts() {
            let just_enough = tilted_eyes(middle, tilt_deg, 80.01);
            assert_eq!(error(just_enough, area(middle, 160, 40)), None);
            let just_too_close = tilted_eyes(middle, tilt_deg, 79.99);
            for (width, height) in [(160, 1), (1, 40)] {
                let refused = error(just_too_close, area(middle, width, height));
                assert_eq!(refused, Some(StripError::TooLarge), "{tilt_deg}");
            }
        }
    }

    #[test]
    fn centre_limits_follow_the_eyes_at_any_tilt() {
        let middle = (160.0, 120.0);
        for tilt_deg in all_tilts() {
            let pair = tilted_eyes(middle, tilt_deg, 80.0);
            let at = |sideways, down| area(moved(middle, tilt_deg, sideways, down), 150, 30);
            for (sideways, down) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                let accepted = at(sideways * 11.99, down * 3.99);
                assert_eq!(error(pair, accepted), None, "{tilt_deg}");
                for past in [
                    at(sideways * 12.01, down * 3.99),
                    at(sideways * 11.99, down * 4.01),
                ] {
                    assert_eq!(error(pair, past), Some(StripError::OffCentre), "{tilt_deg}");
                }
            }
        }
    }

    #[test]
    fn nothing_past_0_3_above_or_below_the_eyes_shows_at_any_tilt() {
        let (middle, distance, kernel_reach) = ((160.0, 120.0), 80.0, 2.0 * 2f32.sqrt());
        for tilt_deg in all_tilts() {
            let (sin, cos) = tilt_deg.to_radians().sin_cos();
            let brightest = |dark_px: f32, up_or_down: f32| {
                let frame = frame_of(WIDTH, HEIGHT, |x, y| {
                    let (x, y) = (x as f32 + 0.5 - middle.0, y as f32 + 0.5 - middle.1);
                    if (y * cos - x * sin).abs() > dark_px {
                        255
                    } else {
                        0
                    }
                });
                let centre = moved(middle, tilt_deg, 0.0, up_or_down * 3.99);
                let pair = tilted_eyes(middle, tilt_deg, distance + 0.01);
                let strip = frame.into_eye_strip(pair, area(centre, 160, 40)).unwrap();
                strip.pixels().iter().copied().max()
            };
            for up_or_down in [-1.0, 1.0] {
                let limit_px = 0.3 * distance;
                assert_eq!(brightest(limit_px + kernel_reach, up_or_down), Some(0));
                assert_eq!(brightest(limit_px - kernel_reach, up_or_down), Some(255));
            }
        }
    }

    #[test]
    fn no_eye_positions_let_more_than_a_low_strip_through() {
        let (width, height) = (32, 24);
        let grid = || {
            (0..height)
                .step_by(3)
                .flat_map(move |y| (0..width).step_by(3).map(move |x| (x as f32, y as f32)))
        };
        for left in grid() {
            for right in grid() {
                let middle = ((left.0 + right.0) / 2.0, (left.1 + right.1) / 2.0);
                for wanted in [
                    area(middle, height + 1, 1),
                    area(middle, 1, height / 4 + 1),
                    area(middle, width, height),
                    area(middle, height, width),
                ] {
                    let error = frame_of(width, height, |_, _| 0)
                        .into_eye_strip(eyes(left, right), wanted)
                        .err();
                    assert!(
                        matches!(error, Some(StripError::BadEyes | StripError::TooLarge)),
                        "{left:?} {right:?} {wanted:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn eyes_half_the_shorter_side_apart_are_accepted() {
        let widest = eyes((100.0, 120.0), (220.0, 120.0));
        assert_eq!(error(widest, area((160.0, 120.0), 240, 60)), None);
    }

    #[test]
    fn eyes_that_cannot_be_one_face_are_refused() {
        let two_people = eyes((20.0, 100.0), (300.0, 100.0));
        for bad in [
            two_people,
            eyes((99.9, 120.0), (220.0, 120.0)),
            eyes((160.0, 120.0), (160.0, 120.0)),
            eyes((160.0, 120.0), (3200.0, 120.0)),
            eyes((160.0, 120.0), (f32::MAX, 120.0)),
            eyes((160.0, 120.0), (f32::INFINITY, 120.0)),
            eyes((f32::NAN, 120.0), (200.0, 120.0)),
            eyes((160.0, f32::NAN), (200.0, f32::NAN)),
            eyes((-0.1, 120.0), (50.0, 120.0)),
            eyes((290.0, 120.0), (320.0, 120.0)),
            eyes((160.0, 30.0), (160.0, -0.1)),
            eyes((160.0, 240.0), (160.0, 210.0)),
        ] {
            let refused = error(bad, area((160.0, 120.0), 1, 1));
            assert_eq!(refused, Some(StripError::BadEyes), "{bad:?}");
        }
    }

    #[test]
    fn eyes_almost_on_the_same_spot_give_nothing() {
        let close = eyes((160.0, 120.0), (160.0, 121.99));
        let refused = error(close, area((160.0, 121.0), 1, 1));
        assert_eq!(refused, Some(StripError::TooLarge));
    }

    #[test]
    fn centre_that_is_not_a_place_is_refused() {
        for bad in [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::MAX,
            f32::MIN,
        ] {
            for centre in [(bad, 120.0), (160.0, bad), (bad, bad)] {
                let refused = error(LEVEL, area(centre, 100, 30));
                assert_eq!(refused, Some(StripError::OffCentre), "{centre:?}");
            }
        }
    }

    #[test]
    fn strip_without_width_or_height_is_refused() {
        for (width, height) in [(0, 30), (100, 0), (0, 0)] {
            let refused = error(LEVEL, area((160.0, 120.0), width, height));
            assert_eq!(refused, Some(StripError::Empty));
        }
    }

    #[test]
    fn two_looks_say_where_the_next_strip_is_cut() {
        let value = |x: u32, y: u32| (x * 3 + y * 7) as u8;
        let places = [(158.0, 121.0), (170.0, 90.0), (120.0, 150.0)].map(|middle| {
            let pair = tilted_eyes(middle, 0.0, 100.0);
            (pair, area(middle, 160, 40))
        });
        let mut next = places.into_iter();
        let (eyes, first) = next.next().unwrap();
        let mut seen = Vec::new();
        let last = frame_of(WIDTH, HEIGHT, value)
            .into_eye_strip_after_two_looks(eyes, first, |strip| {
                seen.push((strip.area(), strip.pixels().to_vec()));
                next.next().ok_or(StripError::Empty)
            })
            .unwrap();
        seen.push((last.area(), last.pixels().to_vec()));
        let expected = places.map(|(eyes, area)| {
            let strip = frame_of(WIDTH, HEIGHT, value).into_eye_strip(eyes, area);
            (area, strip.unwrap().pixels().to_vec())
        });
        assert_eq!(seen, expected);
    }

    #[test]
    fn limits_hold_for_each_of_the_three_strips() {
        let middle = (160.0, 120.0);
        let good = (LEVEL, area(middle, 160, 40));
        for (bad, expected) in [
            ((LEVEL, area(middle, 201, 40)), StripError::TooLarge),
            (
                (LEVEL, area((160.0, 125.1), 160, 40)),
                StripError::OffCentre,
            ),
            (
                (eyes((20.0, 9.0), (300.0, 9.0)), good.1),
                StripError::BadEyes,
            ),
        ] {
            for looks_before in 0..3 {
                let mut places = [good; 3];
                places[looks_before] = bad;
                let mut looks = 0;
                let refused = frame_of(WIDTH, HEIGHT, |_, _| 0)
                    .into_eye_strip_after_two_looks(places[0].0, places[0].1, |_| {
                        looks += 1;
                        Ok(places[looks])
                    })
                    .err();
                assert_eq!((refused, looks), (Some(expected), looks_before));
            }
        }
    }

    #[test]
    fn a_look_that_finds_nothing_ends_it() {
        let place = (LEVEL, area((160.0, 120.0), 160, 40));
        for looks_before in 0..2 {
            let mut looks = 0;
            let refused = frame_of(WIDTH, HEIGHT, |_, _| 0)
                .into_eye_strip_after_two_looks(place.0, place.1, |_| {
                    looks += 1;
                    let found = looks <= looks_before;
                    found.then_some(place).ok_or(StripError::BadEyes)
                })
                .err();
            assert_eq!(
                (refused, looks),
                (Some(StripError::BadEyes), looks_before + 1)
            );
        }
    }

    #[test]
    fn frame_and_strip_are_wiped_and_the_strip_buffer_never_grows() {
        fn is_wiped(_: &impl ZeroizeOnDrop) {}
        let frame = frame_of(WIDTH, HEIGHT, |_, _| 0);
        is_wiped(&frame.pixels);
        let strip = frame
            .into_eye_strip(LEVEL, area((160.0, 120.0), 200, 50))
            .unwrap();
        is_wiped(&strip.pixels);
        assert_eq!(strip.pixels.capacity(), 200 * 50);
    }

    #[test]
    fn wrong_size_is_refused() {
        let error = FullFrame::new(vec![0; 10], 4, 4, Duration::ZERO).err();
        assert_eq!(
            error,
            Some(FrameError::WrongSize {
                expected_bytes: 16,
                got_bytes: 10
            })
        );
    }

    #[test]
    fn size_that_overflows_32_bits_is_refused() {
        let error = FullFrame::new(Vec::new(), 1 << 16, 1 << 16, Duration::ZERO).err();
        assert_eq!(
            error,
            Some(FrameError::WrongSize {
                expected_bytes: 1 << 32,
                got_bytes: 0
            })
        );
    }

    #[test]
    fn frame_without_width_or_height_is_refused() {
        for (width, height) in [(0, 100), (100, 0), (0, 0)] {
            let error = FullFrame::new(Vec::new(), width, height, Duration::ZERO).err();
            assert_eq!(error, Some(FrameError::Empty));
        }
    }
}
