use std::array;

use openfovea_core::Wiped;

use crate::eye_pictures::{COLUMNS, ROWS};
use crate::network::{Weights, WeightsError};

mod in_tiles;

use in_tiles::{ConvolutionInTiles, TILE};

const MOST_SUMS_AT_ONCE: usize = 16;
const FEWEST_SUMS_AT_ONCE: usize = 8;
const PLACES_AT_ONCE: usize = 2;
const EDGE: usize = 1;
const FEWEST_NUMBERS_WORTH_TILES: usize = 48;

pub struct Map {
    rows: usize,
    columns: usize,
    depth: usize,
    with_edge_of_zeros: Wiped<f32>,
}

impl Map {
    fn zeros(rows: usize, columns: usize, depth: usize) -> Self {
        let places = length_with_edge(rows) * length_with_edge(columns);
        Self {
            rows,
            columns,
            depth,
            with_edge_of_zeros: Wiped::new(vec![0.0; places * depth]),
        }
    }

    pub fn new(rows: usize, columns: usize, depth: usize, values: &[f32]) -> Self {
        let mut map = Self::zeros(rows, columns, depth);
        let width = columns * depth;
        for row in 0..rows {
            let values = &values[row * width..][..width];
            map.row_mut(row).copy_from_slice(values);
        }
        map
    }

    pub fn values(&self) -> Wiped<f32> {
        let rows = (0..self.rows).map(|row| self.near(row + EDGE, EDGE, self.columns));
        Wiped::new(rows.collect::<Vec<_>>().concat())
    }

    fn row_mut(&mut self, row: usize) -> &mut [f32] {
        let first = (row + EDGE) * length_with_edge(self.columns) + EDGE;
        &mut self.with_edge_of_zeros[first * self.depth..][..self.columns * self.depth]
    }

    fn near(&self, row_from_edge: usize, column_from_edge: usize, columns: usize) -> &[f32] {
        let first = row_from_edge * length_with_edge(self.columns) + column_from_edge;
        &self.with_edge_of_zeros[first * self.depth..][..columns * self.depth]
    }

    pub fn remove_negatives(&mut self) {
        remove_negatives(&mut self.with_edge_of_zeros);
    }
}

fn length_with_edge(length: usize) -> usize {
    length.next_multiple_of(TILE) + 2 * EDGE
}

#[derive(Clone, Debug, PartialEq)]
pub struct Convolution {
    size: usize,
    step: usize,
    inputs: usize,
    depth: usize,
    weights: Vec<f32>,
    bias: Vec<f32>,
}

impl Convolution {
    pub fn read(
        from: &mut Weights,
        size: usize,
        step: usize,
        depth_in: usize,
        depth: usize,
    ) -> Result<Self, WeightsError> {
        let by_input = from.take(size * size * depth_in * depth)?;
        Ok(Self::new(size, step, &by_input, from.take(depth)?))
    }

    fn new(size: usize, step: usize, by_input: &[f32], mut bias: Vec<f32>) -> Self {
        let depth = bias.len();
        let inputs = by_input.len() / depth;
        bias.resize(depth.next_multiple_of(FEWEST_SUMS_AT_ONCE), 0.0);
        let mut weights = Vec::with_capacity(inputs * bias.len());
        let mut first = 0;
        while first < bias.len() {
            let end = first + sums_at_once(bias.len() - first);
            for weights_of_input in by_input.chunks_exact(depth) {
                let used = &weights_of_input[first..end.min(depth)];
                weights.extend(used);
                weights.extend((first + used.len()..end).map(|_| 0.0));
            }
            first = end;
        }
        Self {
            size,
            step,
            inputs,
            depth,
            weights,
            bias,
        }
    }

    pub fn run(&self, input: &Map) -> Map {
        let mut map = Map::zeros(
            input.rows.div_ceil(self.step),
            input.columns.div_ceil(self.step),
            self.depth,
        );
        self.run_into(input, &mut map);
        map
    }

    fn run_into(&self, input: &Map, map: &mut Map) {
        let mut first = 0;
        while first < self.bias.len() {
            let count = sums_at_once(self.bias.len() - first);
            match count {
                MOST_SUMS_AT_ONCE => self.add_up::<MOST_SUMS_AT_ONCE>(first, input, map),
                _ => self.add_up::<FEWEST_SUMS_AT_ONCE>(first, input, map),
            }
            first += count;
        }
    }

    fn add_up<const SUMS: usize>(&self, first: usize, input: &Map, map: &mut Map) {
        let weights = &self.weights[first * self.inputs..][..SUMS * self.inputs];
        let weights = weights.as_chunks::<SUMS>().0;
        let bias = array::from_fn(|sum| self.bias[first + sum]);
        let from_edge = EDGE - self.size / 2;
        for row in 0..map.rows {
            let near = |line: usize, column: usize| {
                let row = row * self.step + from_edge + line;
                input.near(row, column * self.step + from_edge, self.size)
            };
            let mut blocks = map
                .row_mut(row)
                .chunks_exact_mut(PLACES_AT_ONCE * self.depth);
            let mut column = 0;
            for sums in &mut blocks {
                let lines = (0..self.size).map(|line| {
                    array::from_fn::<_, PLACES_AT_ONCE, _>(|place| near(line, column + place))
                });
                put(&add_weighted(bias, lines, weights), first, self.depth, sums);
                column += PLACES_AT_ONCE;
            }
            for sums in blocks.into_remainder().chunks_exact_mut(self.depth) {
                let lines = (0..self.size).map(|line| [near(line, column)]);
                put(&add_weighted(bias, lines, weights), first, self.depth, sums);
                column += 1;
            }
        }
    }
}

fn sums_at_once(left: usize) -> usize {
    if left < MOST_SUMS_AT_ONCE {
        FEWEST_SUMS_AT_ONCE
    } else {
        MOST_SUMS_AT_ONCE
    }
}

fn add_weighted<'a, const PLACES: usize, const SUMS: usize>(
    bias: [f32; SUMS],
    lines: impl Iterator<Item = [&'a [f32]; PLACES]>,
    mut weights: &[[f32; SUMS]],
) -> [[f32; SUMS]; PLACES] {
    let mut totals = [bias; PLACES];
    for values in lines {
        let (of_line, later) = weights.split_at(values[0].len());
        weights = later;
        let values = values.map(|values| &values[..of_line.len()]);
        for (index, weights) in of_line.iter().enumerate() {
            for (total, values) in totals.iter_mut().zip(values) {
                let value = values[index];
                for (sum, weight) in total.iter_mut().zip(weights) {
                    *sum += value * weight;
                }
            }
        }
    }
    totals
}

fn put<const SUMS: usize>(totals: &[[f32; SUMS]], first: usize, depth: usize, sums: &mut [f32]) {
    for (sums, total) in sums.chunks_exact_mut(depth).zip(totals) {
        let sums = &mut sums[first..];
        match sums.first_chunk_mut() {
            Some(sums) => *sums = *total,
            None => sums.copy_from_slice(&total[..sums.len()]),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Linear(Convolution);

impl Linear {
    pub fn read(from: &mut Weights, count_in: usize, count: usize) -> Result<Self, WeightsError> {
        Convolution::read(from, 1, 1, count_in, count).map(Self)
    }

    pub fn read_after_map(
        from: &mut Weights,
        places: usize,
        depth: usize,
        count: usize,
    ) -> Result<Self, WeightsError> {
        let numbers = from.take(places * depth * count)?;
        let by_depth: Vec<&[f32]> = numbers.chunks_exact(count).collect();
        let by_place: Vec<&[f32]> = (0..places)
            .flat_map(|place| by_depth[place..].iter().step_by(places).copied())
            .collect();
        let bias = from.take(count)?;
        Ok(Self(Convolution::new(1, 1, &by_place.concat(), bias)))
    }

    pub fn run(&self, input: &[f32]) -> Vec<f32> {
        self.0
            .run(&Map::new(1, 1, input.len(), input))
            .values()
            .to_vec()
    }
}

#[derive(Clone, Debug, PartialEq)]
enum ThreeByThree {
    Direct(Convolution),
    InTiles(Box<ConvolutionInTiles>),
}

impl ThreeByThree {
    fn read(
        from: &mut Weights,
        step: usize,
        depth_in: usize,
        depth: usize,
    ) -> Result<Self, WeightsError> {
        if step == 1 && depth_in >= FEWEST_NUMBERS_WORTH_TILES {
            ConvolutionInTiles::read(from, depth_in, depth)
                .map(|tiles| Self::InTiles(Box::new(tiles)))
        } else {
            Convolution::read(from, 3, step, depth_in, depth).map(Self::Direct)
        }
    }

    fn run(&self, input: &Map) -> Map {
        match self {
            Self::Direct(convolution) => convolution.run(input),
            Self::InTiles(convolution) => convolution.run(input),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    first: ThreeByThree,
    second: ThreeByThree,
    shortcut: Option<Convolution>,
}

impl Block {
    pub fn read(
        from: &mut Weights,
        step: usize,
        depth_in: usize,
        depth: usize,
    ) -> Result<Self, WeightsError> {
        let changes_size = step != 1 || depth_in != depth;
        Ok(Self {
            first: ThreeByThree::read(from, step, depth_in, depth)?,
            second: ThreeByThree::read(from, 1, depth, depth)?,
            shortcut: changes_size
                .then(|| Convolution::read(from, 1, step, depth_in, depth))
                .transpose()?,
        })
    }

    pub fn run(&self, input: &Map) -> Map {
        let mut first = self.first.run(input);
        first.remove_negatives();
        let mut sum = self.second.run(&first);
        let shortcut = self.shortcut.as_ref().map(|shortcut| shortcut.run(input));
        let added = shortcut.as_ref().unwrap_or(input);
        let values = sum.with_edge_of_zeros.iter_mut();
        for (value, more) in values.zip(added.with_edge_of_zeros.iter()) {
            *value += more;
        }
        sum.remove_negatives();
        sum
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EyeLayers {
    entry: Convolution,
    blocks: Vec<Block>,
    squeeze: Convolution,
    last: Linear,
}

impl EyeLayers {
    pub fn read(
        from: &mut Weights,
        entry_depth: usize,
        steps_and_depths: &[(usize, usize)],
        squeezed_depth: usize,
        numbers: usize,
    ) -> Result<Self, WeightsError> {
        let entry = Convolution::read(from, 3, 1, 1, entry_depth)?;
        let mut blocks = Vec::with_capacity(steps_and_depths.len());
        let (mut depth_in, mut rows, mut columns) = (entry_depth, ROWS, COLUMNS);
        for &(step, depth) in steps_and_depths {
            blocks.push(Block::read(from, step, depth_in, depth)?);
            (depth_in, rows, columns) = (depth, rows.div_ceil(step), columns.div_ceil(step));
        }
        Ok(Self {
            entry,
            blocks,
            squeeze: Convolution::read(from, 1, 1, depth_in, squeezed_depth)?,
            last: Linear::read_after_map(from, rows * columns, squeezed_depth, numbers)?,
        })
    }

    pub fn run(&self, picture: &[f32]) -> Vec<f32> {
        let mut map = self.entry.run(&Map::new(ROWS, COLUMNS, 1, picture));
        map.remove_negatives();
        for block in &self.blocks {
            map = block.run(&map);
        }
        let mut squeezed = self.squeeze.run(&map);
        squeezed.remove_negatives();
        let mut numbers = self.last.run(&squeezed.values());
        remove_negatives(&mut numbers);
        numbers
    }
}

pub fn remove_negatives(values: &mut [f32]) {
    for value in values {
        *value = value.max(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn weights(numbers: &[f32]) -> Vec<u8> {
        numbers.iter().flat_map(|n| n.to_le_bytes()).collect()
    }

    fn convolution(numbers: &[f32], size: usize, step: usize, depth_in: usize) -> Convolution {
        let bytes = weights(numbers);
        let mut from = Weights::new(&bytes);
        Convolution::read(&mut from, size, step, depth_in, 1).unwrap()
    }

    fn square(side: usize, values: &[f32]) -> Map {
        Map::new(side, side, 1, values)
    }

    #[test]
    fn a_sum_of_nine_neighbours_sees_fewer_of_them_at_the_edge() {
        let sum = convolution(&[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5], 3, 1, 1);
        let result = sum.run(&square(3, &[1.0; 9]));
        assert_eq!(
            *result.values(),
            [4.5, 6.5, 4.5, 6.5, 9.5, 6.5, 4.5, 6.5, 4.5]
        );
    }

    #[test]
    fn a_kernel_looks_to_the_right_and_down_in_its_own_order() {
        let below_right = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let input = square(3, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);
        let result = convolution(&below_right, 3, 1, 1).run(&input);
        assert_eq!(
            *result.values(),
            [5.0, 6.0, 0.0, 8.0, 9.0, 0.0, 0.0, 0.0, 0.0]
        );
    }

    #[test]
    fn a_step_of_two_keeps_every_second_pixel() {
        let numbers: Vec<f32> = (0..16).map(|n| n as f32).collect();
        let result = convolution(&[1.0, 0.0], 1, 2, 1).run(&square(4, &numbers));
        assert_eq!((result.rows, result.columns), (2, 2));
        assert_eq!(*result.values(), [0.0, 2.0, 8.0, 10.0]);
    }

    #[test]
    fn a_shortcut_is_added_before_negatives_are_removed() {
        let bytes = weights(&[&[0.0; 9][..], &[0.0], &[0.0; 9], &[-3.0]].concat());
        let block = Block::read(&mut Weights::new(&bytes), 1, 1, 1).unwrap();
        let result = block.run(&square(2, &[1.0, 2.0, 4.0, 7.0]));
        assert_eq!(*result.values(), [0.0, 0.0, 1.0, 4.0]);
    }
}
