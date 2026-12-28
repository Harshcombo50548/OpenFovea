use std::fmt;

use zeroize::Zeroizing;

use crate::eye_pictures::{COLUMNS, EyePictures, ROWS};
use crate::layers::{Block, Convolution, Linear, Map, remove_negatives};

const DEPTH: usize = 24;
const SQUEEZED_DEPTH: usize = 32;
const VALUES_AFTER_BLOCKS: usize = ROWS / 8 * COLUMNS / 8 * SQUEEZED_DEPTH;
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
}

#[derive(Clone, Debug, PartialEq)]
pub struct EyeNetwork {
    entry: Convolution,
    blocks: [Block; 4],
    squeeze: Convolution,
    eye: Linear,
    both: [Linear; 3],
}

impl EyeNetwork {
    pub const NUMBERS: usize = 64;

    pub fn from_weights(bytes: &[u8]) -> Result<Self, WeightsError> {
        let mut from = Weights::new(bytes);
        let network = Self {
            entry: Convolution::read(&mut from, 3, 1, 1, DEPTH)?,
            blocks: [
                Block::read(&mut from, 2, DEPTH, DEPTH)?,
                Block::read(&mut from, 2, DEPTH, 2 * DEPTH)?,
                Block::read(&mut from, 2, 2 * DEPTH, 4 * DEPTH)?,
                Block::read(&mut from, 1, 4 * DEPTH, 4 * DEPTH)?,
            ],
            squeeze: Convolution::read(&mut from, 1, 1, 4 * DEPTH, SQUEEZED_DEPTH)?,
            eye: Linear::read(&mut from, VALUES_AFTER_BLOCKS, NUMBERS_PER_EYE)?,
            both: [
                Linear::read(&mut from, 2 * NUMBERS_PER_EYE + 8, 128)?,
                Linear::read(&mut from, 128, 128)?,
                Linear::read(&mut from, 128, Self::NUMBERS)?,
            ],
        };
        let is_all = from.bytes.is_empty();
        is_all.then_some(network).ok_or(WeightsError::WrongLength)
    }

    pub fn numbers(&self, pictures: &EyePictures) -> [f32; Self::NUMBERS] {
        let mut values: Vec<f32> = pictures
            .eyes
            .iter()
            .flat_map(|eye| self.one_eye(eye))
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

    fn one_eye(&self, picture: &[f32]) -> Vec<f32> {
        let mut map = self.entry.run(&Map {
            rows: ROWS,
            columns: COLUMNS,
            values: Zeroizing::new(picture.to_vec()),
        });
        remove_negatives(&mut map.values);
        for block in &self.blocks {
            map = block.run(&map);
        }
        let mut squeezed = self.squeeze.run(&map);
        remove_negatives(&mut squeezed.values);
        let by_depth: Vec<f32> = (0..SQUEEZED_DEPTH)
            .flat_map(|depth| squeezed.values[depth..].iter().step_by(SQUEEZED_DEPTH))
            .copied()
            .collect();
        let mut numbers = self.eye.run(&by_depth);
        remove_negatives(&mut numbers);
        numbers
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COUNT: usize = 515_624;

    fn made_up_weights() -> Vec<u8> {
        let mut last: u64 = 1;
        (0..COUNT)
            .map(|_| {
                last = (last * 1_103_515_245 + 12_345) % (1 << 31);
                (last as f64 / f64::from(1_u32 << 31) - 0.5) * 0.3
            })
            .flat_map(|weight| (weight as f32).to_le_bytes())
            .collect()
    }

    fn made_up_pictures() -> EyePictures {
        let picture = |eye: usize| {
            let values = (0..ROWS).flat_map(|row| {
                (0..COLUMNS).map(move |column| (row * 7 + column * 13 + eye * 5) % 17)
            });
            values.map(|value| value as f32 / 8.0 - 1.0).collect()
        };
        EyePictures {
            eyes: Zeroizing::new([picture(0), picture(1)]),
            corners: [-0.5, -0.375, -0.25, -0.125, 0.0, 0.125, 0.25, 0.375],
        }
    }

    #[test]
    fn gives_the_numbers_pytorch_gives_for_the_same_weights() {
        let network = EyeNetwork::from_weights(&made_up_weights()).unwrap();
        let from_pytorch = [
            -0.03214, 0.0331, -0.01737, -0.2291, -0.07236, -0.12659, 0.02887, 0.03304,
        ];
        let numbers = network.numbers(&made_up_pictures());
        for (number, expected) in numbers.iter().zip(from_pytorch) {
            assert!((number - expected).abs() < 2e-5, "{numbers:?}");
        }
    }

    #[test]
    fn refuses_weights_of_another_size_or_with_gaps() {
        let mut bytes = made_up_weights();
        bytes.extend([0; 4]);
        let too_long = EyeNetwork::from_weights(&bytes);
        assert_eq!(too_long, Err(WeightsError::WrongLength));

        bytes.truncate(4 * COUNT - 1);
        let too_short = EyeNetwork::from_weights(&bytes);
        assert_eq!(too_short, Err(WeightsError::WrongLength));

        let mut broken = made_up_weights();
        broken[400..404].copy_from_slice(&f32::NAN.to_le_bytes());
        let not_finite = EyeNetwork::from_weights(&broken);
        assert_eq!(not_finite, Err(WeightsError::NotFinite));
    }
}
