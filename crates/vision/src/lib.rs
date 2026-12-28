mod eye_pictures;
mod layers;
#[cfg(test)]
mod made_up;
mod network;

pub use eye_pictures::{EyeCorners, EyePictures};
pub use network::{EyeNetwork, WeightsError};
