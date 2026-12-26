use std::fmt;
use std::time::Duration;

use zeroize::Zeroizing;

const MAX_CROP_WIDTH_PER_EYE_DISTANCE: f32 = 0.6;
const MAX_CROP_HEIGHT_PER_EYE_DISTANCE: f32 = 0.4;
const MAX_CENTRE_OFFSET_PER_EYE_DISTANCE: f32 = 0.15;
const MAX_EYE_DISTANCE_PER_SHORTER_SIDE: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    fn distance(self, other: Self) -> f32 {
        (self.x - other.x).hypot(self.y - other.y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EyePair {
    pub left: Point,
    pub right: Point,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    fn centre(self) -> Point {
        Point {
            x: self.x as f32 + self.width as f32 / 2.0,
            y: self.y as f32 + self.height as f32 / 2.0,
        }
    }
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
pub enum CropError {
    BadEyes,
    Empty,
    OutsideFrame,
    TooLarge,
    NotOnItsEye,
}

impl fmt::Display for CropError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::BadEyes => "eye positions cannot belong to one face in the frame",
            Self::Empty => "crop is empty",
            Self::OutsideFrame => "crop reaches outside the frame",
            Self::TooLarge => "crop is larger than one eye",
            Self::NotOnItsEye => "crop is not centred on its eye",
        })
    }
}

impl std::error::Error for CropError {}

pub struct FullFrame {
    pixels: Zeroizing<Vec<u8>>,
    width: u32,
    height: u32,
    captured_at: Duration,
}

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
must_not_implement!(EyeCrop: Clone, fmt::Debug, fmt::Display);

impl FullFrame {
    pub fn new(
        pixels: Vec<u8>,
        width: u32,
        height: u32,
        captured_at: Duration,
    ) -> Result<Self, FrameError> {
        // WHY: wrapped before the checks, so a refused frame is wiped too.
        let pixels = Zeroizing::new(pixels);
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

    pub fn into_eyes(
        self,
        eyes: EyePair,
        left: Option<Rect>,
        right: Option<Rect>,
    ) -> Result<EyeCrops, CropError> {
        let eye_distance = self.distance_if_one_face(eyes)?;
        let crop = |rect: Option<Rect>, eye| {
            rect.map(|rect| self.crop(rect, eye, eye_distance))
                .transpose()
        };
        Ok(EyeCrops {
            left: crop(left, eyes.left)?,
            right: crop(right, eyes.right)?,
        })
    }

    fn distance_if_one_face(&self, eyes: EyePair) -> Result<f32, CropError> {
        let (width, height) = (self.width as f32, self.height as f32);
        let inside = |p: Point| (0.0..width).contains(&p.x) && (0.0..height).contains(&p.y);
        let distance = eyes.left.distance(eyes.right);
        if inside(eyes.left)
            && inside(eyes.right)
            && distance > 0.0
            && distance <= width.min(height) * MAX_EYE_DISTANCE_PER_SHORTER_SIDE
        {
            Ok(distance)
        } else {
            Err(CropError::BadEyes)
        }
    }

    fn crop(&self, rect: Rect, eye: Point, eye_distance: f32) -> Result<EyeCrop, CropError> {
        if rect.width == 0 || rect.height == 0 {
            return Err(CropError::Empty);
        }
        let fits = |start: u32, size: u32, limit: u32| {
            start.checked_add(size).is_some_and(|end| end <= limit)
        };
        if !fits(rect.x, rect.width, self.width) || !fits(rect.y, rect.height, self.height) {
            return Err(CropError::OutsideFrame);
        }
        if rect.width as f32 > eye_distance * MAX_CROP_WIDTH_PER_EYE_DISTANCE
            || rect.height as f32 > eye_distance * MAX_CROP_HEIGHT_PER_EYE_DISTANCE
        {
            return Err(CropError::TooLarge);
        }
        if rect.centre().distance(eye) > eye_distance * MAX_CENTRE_OFFSET_PER_EYE_DISTANCE {
            return Err(CropError::NotOnItsEye);
        }

        let (x, width) = (rect.x as usize, rect.width as usize);
        let mut pixels = Zeroizing::new(Vec::with_capacity(width * rect.height as usize));
        let rows = self.pixels.chunks_exact(self.width as usize);
        for row in rows.skip(rect.y as usize).take(rect.height as usize) {
            pixels.extend_from_slice(&row[x..x + width]);
        }
        Ok(EyeCrop {
            pixels,
            rect,
            captured_at: self.captured_at,
        })
    }
}

pub struct EyeCrops {
    pub left: Option<EyeCrop>,
    pub right: Option<EyeCrop>,
}

pub struct EyeCrop {
    pixels: Zeroizing<Vec<u8>>,
    rect: Rect,
    captured_at: Duration,
}

impl EyeCrop {
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn rect(&self) -> Rect {
        self.rect
    }

    pub fn captured_at(&self) -> Duration {
        self.captured_at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: u32 = 320;
    const HEIGHT: u32 = 240;
    const EYES: EyePair = EyePair {
        left: Point { x: 100.0, y: 100.0 },
        right: Point { x: 200.0, y: 100.0 },
    };

    fn value(x: u32, y: u32) -> u8 {
        (x * 3 + y * 7) as u8
    }

    fn frame() -> FullFrame {
        let pixels = (0..HEIGHT)
            .flat_map(|y| (0..WIDTH).map(move |x| value(x, y)))
            .collect();
        FullFrame::new(pixels, WIDTH, HEIGHT, Duration::from_millis(5)).unwrap()
    }

    fn rect(x: u32, y: u32, width: u32, height: u32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    fn eyes(left: (f32, f32), right: (f32, f32)) -> EyePair {
        EyePair {
            left: Point {
                x: left.0,
                y: left.1,
            },
            right: Point {
                x: right.0,
                y: right.1,
            },
        }
    }

    fn left_error(eyes: EyePair, rect: Rect) -> Option<CropError> {
        frame().into_eyes(eyes, Some(rect), None).err()
    }

    #[test]
    fn crops_hold_the_right_pixels() {
        let (l, r) = (rect(80, 85, 40, 30), rect(180, 85, 42, 28));
        let crops = frame().into_eyes(EYES, Some(l), Some(r)).unwrap();
        for (crop, rect) in [(crops.left.unwrap(), l), (crops.right.unwrap(), r)] {
            let expected: Vec<u8> = (rect.y..rect.y + rect.height)
                .flat_map(|y| (rect.x..rect.x + rect.width).map(move |x| value(x, y)))
                .collect();
            assert_eq!(crop.pixels(), expected);
            assert_eq!(crop.rect(), rect);
            assert_eq!(crop.captured_at(), Duration::from_millis(5));
        }
    }

    #[test]
    fn a_hidden_eye_is_left_out() {
        let crops = frame()
            .into_eyes(EYES, None, Some(rect(180, 85, 40, 30)))
            .unwrap();
        assert!(crops.left.is_none() && crops.right.is_some());
    }

    #[test]
    fn crop_buffer_never_grows() {
        let crops = frame()
            .into_eyes(EYES, Some(rect(70, 80, 60, 40)), None)
            .unwrap();
        assert_eq!(crops.left.unwrap().pixels.capacity(), 60 * 40);
    }

    #[test]
    fn largest_crop_is_accepted_and_one_more_pixel_is_not() {
        assert_eq!(left_error(EYES, rect(70, 80, 60, 40)), None);
        assert_eq!(
            left_error(EYES, rect(70, 80, 61, 40)),
            Some(CropError::TooLarge)
        );
        assert_eq!(
            left_error(EYES, rect(70, 80, 60, 41)),
            Some(CropError::TooLarge)
        );
    }

    #[test]
    fn crop_must_sit_on_its_own_eye() {
        for wrong in [rect(130, 85, 40, 30), rect(180, 85, 40, 30)] {
            assert_eq!(left_error(EYES, wrong), Some(CropError::NotOnItsEye));
        }
    }

    #[test]
    fn crop_outside_the_picture_is_refused() {
        assert_eq!(
            left_error(EYES, rect(300, 85, 40, 30)),
            Some(CropError::OutsideFrame)
        );
        assert_eq!(
            left_error(EYES, rect(u32::MAX, 85, 40, 30)),
            Some(CropError::OutsideFrame)
        );
        assert_eq!(
            left_error(EYES, rect(80, 85, 0, 30)),
            Some(CropError::Empty)
        );
    }

    #[test]
    fn eyes_that_cannot_be_one_face_are_refused() {
        let all = rect(0, 0, WIDTH, HEIGHT);
        let two_people = eyes((20.0, 100.0), (300.0, 100.0));
        for bad in [
            two_people,
            eyes((160.0, 120.0), (3200.0, 120.0)),
            eyes((160.0, 120.0), (f32::INFINITY, 120.0)),
            eyes((f32::NAN, 100.0), (200.0, 100.0)),
            eyes((-1.0, 100.0), (50.0, 100.0)),
        ] {
            assert_eq!(left_error(bad, all), Some(CropError::BadEyes));
        }
    }

    #[test]
    fn whole_picture_never_fits_whatever_the_eyes_are() {
        let all = rect(0, 0, WIDTH, HEIGHT);
        for x in (0..WIDTH).step_by(20) {
            for y in (0..HEIGHT).step_by(20) {
                let pair = eyes((160.0, 120.0), (x as f32, y as f32));
                assert!(left_error(pair, all).is_some());
            }
        }
    }

    #[test]
    fn eyes_on_the_same_spot_are_refused() {
        let same = eyes((100.0, 100.0), (100.0, 100.0));
        for left in [Some(rect(95, 95, 10, 10)), None] {
            let error = frame().into_eyes(same, left, None).err();
            assert_eq!(error, Some(CropError::BadEyes));
        }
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
