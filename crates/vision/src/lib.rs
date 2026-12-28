mod eye_pictures;
mod follower;
mod layers;
#[cfg(test)]
mod made_up;
mod network;

pub use eye_pictures::{EyeCorners, EyePictures};
pub use follower::{EyeFollower, FollowError, FollowedEyes};
pub use network::{EyeNetwork, WeightsError};
