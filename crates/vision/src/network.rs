use std::fmt;
use std::panic::{catch_unwind, resume_unwind};
use std::sync::Arc;
use std::sync::mpsc::{RecvError, Sender, channel};
use std::thread;

use zeroize::Zeroizing;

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

struct SecondEye {
    picture: Zeroizing<Vec<f32>>,
    answer: Sender<thread::Result<Vec<f32>>>,
}

#[derive(Clone, Debug)]
pub struct EyeNetwork {
    eye: Arc<EyeLayers>,
    helper: Sender<SecondEye>,
    both: [Linear; 3],
}

impl EyeNetwork {
    pub const NUMBERS: usize = 64;

    pub fn from_weights(bytes: &[u8]) -> Result<Self, WeightsError> {
        let mut from = Weights::new(bytes);
        let eye = Arc::new(EyeLayers::read(
            &mut from,
            24,
            &[(2, 24), (2, 48), (2, 96), (1, 96)],
            32,
            NUMBERS_PER_EYE,
        )?);
        let both = [
            Linear::read(&mut from, 2 * NUMBERS_PER_EYE + 8, 128)?,
            Linear::read(&mut from, 128, 128)?,
            Linear::read(&mut from, 128, Self::NUMBERS)?,
        ];
        from.end()?;
        let helper = start_helper(Arc::clone(&eye));
        Ok(Self { eye, helper, both })
    }

    pub fn numbers(&self, pictures: &EyePictures) -> [f32; Self::NUMBERS] {
        let [first, second] = &*pictures.eyes;
        let (answer, answered) = channel();
        let sent = self.helper.send(SecondEye {
            picture: Zeroizing::new(second.clone()),
            answer,
        });
        let mut values = self.eye.run(first);
        let second = sent.map_err(|_| RecvError).and_then(|()| answered.recv());
        match second {
            Ok(Ok(second)) => values.extend(second),
            Ok(Err(panic)) => resume_unwind(panic),
            Err(helper_is_gone) => resume_unwind(Box::new(helper_is_gone)),
        }
        values.extend(pictures.corners.map(|corner| corner * CORNER_SCALE));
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

fn start_helper(eye: Arc<EyeLayers>) -> Sender<SecondEye> {
    let (helper, asked) = channel();
    thread::spawn(move || {
        for SecondEye { picture, answer } in asked {
            let _asker_may_be_gone = answer.send(catch_unwind(|| eye.run(&picture)));
        }
    });
    helper
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::eye_pictures::PIXELS;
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
        assert_eq!(too_long.err(), Some(WeightsError::WrongLength));

        bytes.truncate(4 * COUNT - 1);
        let too_short = EyeNetwork::from_weights(&bytes);
        assert_eq!(too_short.err(), Some(WeightsError::WrongLength));

        let mut broken = made_up::weights(COUNT);
        broken[400..404].copy_from_slice(&f32::NAN.to_le_bytes());
        let not_finite = EyeNetwork::from_weights(&broken);
        assert_eq!(not_finite.err(), Some(WeightsError::NotFinite));
    }

    #[test]
    fn a_panic_over_either_eye_reaches_the_caller_and_the_next_picture_is_right_again() {
        let network = EyeNetwork::from_weights(&made_up::weights(COUNT)).unwrap();
        let expected = network.numbers(&made_up::pictures());
        for broken in [0, 1] {
            let mut pictures = made_up::pictures();
            pictures.eyes[broken].truncate(PIXELS / 2);
            let panic = catch_unwind(|| network.numbers(&pictures)).unwrap_err();
            let message = panic.downcast_ref::<String>().unwrap();
            assert!(message.contains("out of range"), "{message}");
            assert_eq!(network.numbers(&made_up::pictures()), expected);
        }
    }

    #[test]
    fn a_helper_that_is_gone_gives_a_panic_and_no_numbers() {
        let mut network = EyeNetwork::from_weights(&made_up::weights(COUNT)).unwrap();
        network.helper = channel().0;
        let panic = catch_unwind(|| network.numbers(&made_up::pictures())).unwrap_err();
        assert!(panic.is::<RecvError>());
    }

    #[test]
    fn the_helper_ends_with_the_last_copy_of_the_network() {
        let network = EyeNetwork::from_weights(&made_up::weights(COUNT)).unwrap();
        let copy = network.clone();
        let layers = Arc::downgrade(&network.eye);
        drop(network);
        copy.numbers(&made_up::pictures());
        drop(copy);
        let ended = (0..1000).any(|_| {
            thread::sleep(Duration::from_millis(5));
            layers.strong_count() == 0
        });
        assert!(ended);
    }
}
