mod frame;

pub use frame::{EyePair, EyeStrip, FrameError, FullFrame, Point, StripArea, StripError};

#[cfg(doctest)]
#[doc = include_str!("../tests/pixels_stay_private.md")]
struct PixelsStayPrivate;
