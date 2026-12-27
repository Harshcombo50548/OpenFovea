mod frame;
mod screen;

pub use frame::{EyePair, EyeStrip, FrameError, FullFrame, Point, StripArea, StripError};
pub use screen::FromScreenCentre;

#[cfg(doctest)]
#[doc = include_str!("../tests/pixels_stay_private.md")]
struct PixelsStayPrivate;
