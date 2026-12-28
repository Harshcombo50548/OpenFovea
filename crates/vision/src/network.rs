use std::fmt;

use crate::eye_pictures::EyePictures;
use crate::layers::{EyeLayers, Linear, remove_negatives};

const NUMBERS_PER_EYE: usize = 96;
const CORNER_SCALE: f32 = 2.0;
const OUTPUT_SCALE: f32 = 0.125;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeightsError {
    WrongLength,
    NotFinite,
}

impl fmt::Display for WeightsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::WrongLength => "the weights belong to a network of another size",
            Self::NotFinite => "the weights are not all usable numbers",
        })
    }
}

impl std::error::Error for WeightsError {}

pub struct Weights<'a> {
    bytes: &'a [u8],
}

impl<'a> Weights<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }

    pub fn take(&mut self, count: usize) -> Result<Vec<f32>, WeightsError> {
        let (these, rest) = self
            .bytes
            .split_at_checked(count * 4)
            .ok_or(WeightsError::WrongLength)?;
        self.bytes = rest;
        let numbers: Vec<f32> = these
            .as_chunks()
            .0
            .iter()
            .map(|&bytes| f32::from_le_bytes(bytes))
            .collect();
        let all_finite = numbers.iter().all(|number| number.is_finite());
        all_finite.then_some(numbers).ok_or(WeightsError::NotFinite)
    }

    pub fn end(self) -> Result<(), WeightsError> {
        let is_all = self.bytes.is_empty();
        is_all.then_some(()).ok_or(WeightsError::WrongLength)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EyeNetwork {
    eye: EyeLayers,
    both: [Linear; 3],
}

impl EyeNetwork {
    pub const NUMBERS: usize = 64;

    pub fn from_weights(bytes: &[u8]) -> Result<Self, WeightsError> {
        let mut from = Weights::new(bytes);
        let network = Self {
            eye: EyeLayers::read(
                &mut from,
                24,
                &[(2, 24), (2, 48), (2, 96), (1, 96)],
                32,
                NUMBERS_PER_EYE,
            )?,
            both: [
                Linear::read(&mut from, 2 * NUMBERS_PER_EYE + 8, 128)?,
                Linear::read(&mut from, 128, 128)?,
                Linear::read(&mut from, 128, Self::NUMBERS)?,
            ],
        };
        from.end()?;
        Ok(network)
    }

    pub fn numbers(&self, pictures: &EyePictures) -> [f32; Self::NUMBERS] {
        let mut values: Vec<f32> = pictures
            .eyes
            .iter()
            .flat_map(|eye| self.eye.run(eye))
            .chain(pictures.corners.map(|corner| corner * CORNER_SCALE))
            .collect();
        let [first, second, last] = &self.both;
        for layer in [first, second] {
            values = layer.run(&values);
            remove_negatives(&mut values);
        }
        let mut numbers = [0.0; Self::NUMBERS];
        for (number, value) in numbers.iter_mut().zip(last.run(&values)) {
            *number = value * OUTPUT_SCALE;
        }
        numbers
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::made_up;

    const COUNT: usize = 515_624;

    #[test]
    fn gives_the_numbers_pytorch_gives_for_the_same_weights() {
        let network = EyeNetwork::from_weights(&made_up::weights(COUNT)).unwrap();
        let from_pytorch = [
            -0.03214, 0.0331, -0.01737, -0.2291, -0.07236, -0.12659, 0.02887, 0.03304,
        ];
        let numbers = network.numbers(&made_up::pictures());
        for (number, expected) in numbers.iter().zip(from_pytorch) {
            assert!((number - expected).abs() < 2e-5, "{numbers:?}");
        }
    }

    #[test]
    fn refuses_weights_of_another_size_or_with_gaps() {
        let mut bytes = made_up::weights(COUNT);
        bytes.extend([0; 4]);
        let too_long = EyeNetwork::from_weights(&bytes);
        assert_eq!(too_long, Err(WeightsError::WrongLength));

        bytes.truncate(4 * COUNT - 1);
        let too_short = EyeNetwork::from_weights(&bytes);
        assert_eq!(too_short, Err(WeightsError::WrongLength));

        let mut broken = made_up::weights(COUNT);
        broken[400..404].copy_from_slice(&f32::NAN.to_le_bytes());
        let not_finite = EyeNetwork::from_weights(&broken);
        assert_eq!(not_finite, Err(WeightsError::NotFinite));
    }
}
