use std::array;

use openfovea_core::Wiped;

use super::{Convolution, EDGE, Map, length_with_edge};
use crate::network::{Weights, WeightsError};

pub const TILE: usize = 2;
const MIXTURES: usize = 4;

#[derive(Clone, Debug, PartialEq)]
pub struct ConvolutionInTiles {
    of_mixtures: [[Convolution; MIXTURES]; MIXTURES],
}

impl ConvolutionInTiles {
    pub fn read(from: &mut Weights, depth_in: usize, depth: usize) -> Result<Self, WeightsError> {
        let count = depth_in * depth;
        let kernel = from.take(3 * 3 * count)?;
        let bias = from.take(depth)?;
        let mixed_weight = |index: usize, down: usize, across: usize| {
            let lines = array::from_fn(|line| {
                let weights = array::from_fn(|column| kernel[(line * 3 + column) * count + index]);
                mix_kernel(weights)[across]
            });
            mix_kernel(lines)[down]
        };
        let of_mixture = |down: usize, across: usize| {
            let weights: Vec<f32> = (0..count)
                .map(|index| mixed_weight(index, down, across))
                .collect();
            let reaches_all_four_places = (down, across) == (1, 1);
            let share = if reaches_all_four_places { 1.0 } else { 0.0 };
            let bias = bias.iter().map(|bias| bias * share).collect();
            Convolution::new(1, 1, &weights, bias)
        };
        Ok(Self {
            of_mixtures: array::from_fn(|down| array::from_fn(|across| of_mixture(down, across))),
        })
    }

    pub fn run(&self, input: &Map) -> Map {
        let (depth_in, depth) = (input.depth, self.of_mixtures[0][0].depth);
        let columns = input.columns.div_ceil(TILE);
        let (width_in, width) = (columns * depth_in, columns * depth);
        let width_of_half = length_with_edge(input.columns) / TILE * depth_in;

        let halves = every_second_column(input);
        let mut mixed = [(); TILE].map(|()| zeros(width_of_half));
        let mut mixture = Map::zeros(1, columns, depth_in);
        let mut sums =
            [[(); MIXTURES]; MIXTURES].map(|down| down.map(|()| Map::zeros(1, columns, depth)));
        let mut unmixed = [[(); MIXTURES]; TILE].map(|side| side.map(|()| zeros(width)));
        let mut half = zeros(width);
        let mut map = Map::zeros(input.rows, input.columns, depth);
        for row in 0..input.rows.div_ceil(TILE) {
            for (down, (layers, sums)) in self.of_mixtures.iter().zip(&mut sums).enumerate() {
                for (mixed, half) in mixed.iter_mut().zip(&halves) {
                    mix(mixed, down, |line| {
                        &half[(row * TILE + line) * width_of_half..][..width_of_half]
                    });
                }
                for (across, (layer, sums)) in layers.iter().zip(sums).enumerate() {
                    mix(mixture.row_mut(0), across, |column| {
                        &mixed[column % TILE][column / TILE * depth_in..][..width_in]
                    });
                    layer.run_into(&mixture, sums);
                }
            }
            for (side, unmixed) in unmixed.iter_mut().enumerate() {
                for (unmixed, sums) in unmixed.iter_mut().zip(&sums) {
                    unmix(
                        unmixed,
                        side,
                        sums.each_ref().map(|sums| sums.near(EDGE, EDGE, columns)),
                    );
                }
                for line in row * TILE..input.rows.min((row + 1) * TILE) {
                    unmix(
                        &mut half,
                        line % TILE,
                        unmixed.each_ref().map(|unmixed| &unmixed[..]),
                    );
                    let places = map.row_mut(line).chunks_exact_mut(depth);
                    let of_side = places.skip(side).step_by(TILE);
                    for (place, sums) in of_side.zip(half.chunks_exact(depth)) {
                        place.copy_from_slice(sums);
                    }
                }
            }
        }
        map
    }
}

fn zeros(count: usize) -> Wiped<f32> {
    Wiped::new(vec![0.0; count])
}

fn every_second_column(input: &Map) -> [Wiped<f32>; TILE] {
    let values = &input.with_edge_of_zeros;
    array::from_fn(|side| {
        let mut half = Wiped::new(Vec::with_capacity(values.len() / TILE));
        let places = values.chunks_exact(input.depth);
        for place in places.skip(side).step_by(TILE) {
            half.extend_from_slice(place);
        }
        half
    })
}

fn mix_kernel([a, b, c]: [f32; 3]) -> [f32; MIXTURES] {
    [a, (a + b + c) / 2.0, (a - b + c) / 2.0, c]
}

fn mix<'a>(sums: &mut [f32], mixture: usize, near: impl Fn(usize) -> &'a [f32]) {
    let (first, second) = [(0, 2), (1, 2), (2, 1), (1, 3)][mixture];
    let pairs = sums.iter_mut().zip(near(first)).zip(near(second));
    if mixture == 1 {
        pairs.for_each(|((sum, first), second)| *sum = first + second);
    } else {
        pairs.for_each(|((sum, first), second)| *sum = first - second);
    }
}

fn unmix(places: &mut [f32], side: usize, [a, b, c, d]: [&[f32]; MIXTURES]) {
    let places = places.iter_mut().zip(b).zip(c);
    if side == 0 {
        let places = places.zip(a);
        places.for_each(|(((place, b), c), a)| *place = a + b + c);
    } else {
        let places = places.zip(d);
        places.for_each(|(((place, b), c), d)| *place = b - c - d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEPTH: usize = 12;

    fn made_up_numbers(count: usize) -> Vec<f32> {
        let numbers = (0..count).map(|index| (index * 7919 % 1009) as f32 / 1009.0 - 0.5);
        numbers.collect()
    }

    fn both_ways() -> (Convolution, ConvolutionInTiles) {
        let numbers = made_up_numbers(9 * DEPTH * DEPTH + DEPTH);
        let bytes: Vec<u8> = numbers.iter().flat_map(|n| n.to_le_bytes()).collect();
        let direct = Convolution::read(&mut Weights::new(&bytes), 3, 1, DEPTH, DEPTH);
        let in_tiles = ConvolutionInTiles::read(&mut Weights::new(&bytes), DEPTH, DEPTH);
        (direct.unwrap(), in_tiles.unwrap())
    }

    #[test]
    fn two_layers_in_tiles_give_what_two_direct_ones_give_for_even_and_odd_sizes() {
        let (direct, in_tiles) = both_ways();
        for (rows, columns) in [(1, 1), (4, 6), (5, 8), (4, 7), (5, 3)] {
            let numbers = made_up_numbers(rows * columns * DEPTH);
            let input = Map::new(rows, columns, DEPTH, &numbers);
            let expected = direct.run(&direct.run(&input)).values();
            let result = in_tiles.run(&in_tiles.run(&input)).values();
            assert_eq!(result.len(), expected.len());
            let largest = expected.iter().fold(0.0_f32, |most, n| most.max(n.abs()));
            for (value, expected) in result.iter().zip(expected.iter()) {
                let apart = (value - expected).abs();
                assert!(
                    apart < 1e-5 * largest,
                    "{rows} x {columns}: {value} {expected}"
                );
            }
        }
    }

    #[test]
    fn weights_that_end_too_early_are_refused() {
        let bytes = vec![0; 4 * (9 * DEPTH * DEPTH + DEPTH) - 1];
        let refused = ConvolutionInTiles::read(&mut Weights::new(&bytes), DEPTH, DEPTH);
        assert_eq!(refused.err(), Some(WeightsError::WrongLength));
    }
}
