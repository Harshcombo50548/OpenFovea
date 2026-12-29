mod frame;
mod screen;
mod wiped;

pub use frame::{EyePair, EyeStrip, FrameError, FullFrame, Point, StripArea, StripError};
pub use screen::FromScreenCentre;
pub use wiped::Wiped;

#[cfg(doctest)]
#[doc = include_str!("../tests/pixels_stay_private.md")]
struct PixelsStayPrivate;
