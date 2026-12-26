mod frame;

pub use frame::{CropError, EyeCrop, EyeCrops, EyePair, FrameError, FullFrame, Point, Rect};

#[cfg(doctest)]
#[doc = include_str!("../tests/pixels_stay_private.md")]
struct PixelsStayPrivate;
