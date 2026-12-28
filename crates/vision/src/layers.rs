use zeroize::Zeroizing;

use crate::eye_pictures::{COLUMNS, ROWS};
use crate::network::{Weights, WeightsError};

pub struct Map {
    pub rows: usize,
    pub columns: usize,
    pub values: Zeroizing<Vec<f32>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Convolution {
    size: usize,
    step: usize,
    depth_in: usize,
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
        Ok(Self {
            size,
            step,
            depth_in,
            depth,
            weights: from.take(size * size * depth_in * depth)?,
            bias: from.take(depth)?,
        })
    }

    pub fn run(&self, input: &Map) -> Map {
        let (rows, columns) = (
            input.rows.div_ceil(self.step),
            input.columns.div_ceil(self.step),
        );
        let mut values = Zeroizing::new(self.bias.repeat(rows * columns));
        let reach = self.size / 2;
        for (index, sums) in values.chunks_exact_mut(self.depth).enumerate() {
            let (row, column) = (index / columns * self.step, index % columns * self.step);
            let first = column.saturating_sub(reach);
            let end = (column + reach + 1).min(input.columns);
            for kernel_row in 0..self.size {
                let row = (row + kernel_row).checked_sub(reach);
                if let Some(row) = row.filter(|row| *row < input.rows) {
                    let pixels = row * input.columns + first..row * input.columns + end;
                    let place = kernel_row * self.size + first + reach - column;
                    add_weighted(
                        sums,
                        &input.values[pixels.start * self.depth_in..pixels.end * self.depth_in],
                        &self.weights[place * self.depth_in * self.depth..],
                    );
                }
            }
        }
        Map {
            rows,
            columns,
            values,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Linear {
    weights: Vec<f32>,
    bias: Vec<f32>,
}

impl Linear {
    pub fn read(from: &mut Weights, count_in: usize, count: usize) -> Result<Self, WeightsError> {
        Ok(Self {
            weights: from.take(count_in * count)?,
            bias: from.take(count)?,
        })
    }

    pub fn with_the_depths_of_a_place_together(self, depth: usize) -> Self {
        let by_depth: Vec<&[f32]> = self.weights.chunks_exact(self.bias.len()).collect();
        let places = by_depth.len() / depth;
        let weights = (0..places)
            .flat_map(|place| by_depth[place..].iter().step_by(places))
            .flat_map(|weights| weights.iter().copied())
            .collect();
        Self { weights, ..self }
    }

    pub fn run(&self, input: &[f32]) -> Vec<f32> {
        let mut sums = self.bias.clone();
        add_weighted(&mut sums, input, &self.weights);
        sums
    }
}

fn add_weighted(sums: &mut [f32], input: &[f32], weights: &[f32]) {
    let done = add_in_groups_of::<24>(sums, 0, input, weights);
    let done = add_in_groups_of::<12>(sums, done, input, weights);
    add_in_groups_of::<1>(sums, done, input, weights);
}

fn add_in_groups_of<const COUNT: usize>(
    sums: &mut [f32],
    mut done: usize,
    input: &[f32],
    weights: &[f32],
) -> usize {
    let depth = sums.len();
    while let Some(sums) = sums[done..].first_chunk_mut::<COUNT>() {
        let mut total = *sums;
        for (value, weights) in input.iter().zip(weights.chunks_exact(depth)) {
            for (sum, weight) in total.iter_mut().zip(&weights[done..done + COUNT]) {
                *sum += value * weight;
            }
        }
        *sums = total;
        done += COUNT;
    }
    done
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    first: Convolution,
    second: Convolution,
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
            first: Convolution::read(from, 3, step, depth_in, depth)?,
            second: Convolution::read(from, 3, 1, depth, depth)?,
            shortcut: changes_size
                .then(|| Convolution::read(from, 1, step, depth_in, depth))
                .transpose()?,
        })
    }

    pub fn run(&self, input: &Map) -> Map {
        let mut first = self.first.run(input);
        remove_negatives(&mut first.values);
        let mut sum = self.second.run(&first);
        let shortcut = self.shortcut.as_ref().map(|shortcut| shortcut.run(input));
        let added = shortcut.as_ref().unwrap_or(input);
        for (value, more) in sum.values.iter_mut().zip(added.values.iter()) {
            *value += more;
        }
        remove_negatives(&mut sum.values);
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
            last: Linear::read(from, rows * columns * squeezed_depth, numbers)?
                .with_the_depths_of_a_place_together(squeezed_depth),
        })
    }

    pub fn run(&self, picture: &[f32]) -> Vec<f32> {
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
        let mut numbers = self.last.run(&squeezed.values);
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
        Map {
            rows: side,
            columns: side,
            values: Zeroizing::new(values.to_vec()),
        }
    }

    #[test]
    fn a_sum_of_nine_neighbours_sees_fewer_of_them_at_the_edge() {
        let sum = convolution(&[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5], 3, 1, 1);
        let result = sum.run(&square(3, &[1.0; 9]));
        assert_eq!(
            *result.values,
            [4.5, 6.5, 4.5, 6.5, 9.5, 6.5, 4.5, 6.5, 4.5]
        );
    }

    #[test]
    fn a_kernel_looks_to_the_right_and_down_in_its_own_order() {
        let below_right = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let input = square(3, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);
        let result = convolution(&below_right, 3, 1, 1).run(&input);
        assert_eq!(
            *result.values,
            [5.0, 6.0, 0.0, 8.0, 9.0, 0.0, 0.0, 0.0, 0.0]
        );
    }

    #[test]
    fn a_step_of_two_keeps_every_second_pixel() {
        let numbers: Vec<f32> = (0..16).map(|n| n as f32).collect();
        let result = convolution(&[1.0, 0.0], 1, 2, 1).run(&square(4, &numbers));
        assert_eq!((result.rows, result.columns), (2, 2));
        assert_eq!(*result.values, [0.0, 2.0, 8.0, 10.0]);
    }

    #[test]
    fn a_shortcut_is_added_before_negatives_are_removed() {
        let bytes = weights(&[&[0.0; 9][..], &[0.0], &[0.0; 9], &[-3.0]].concat());
        let block = Block::read(&mut Weights::new(&bytes), 1, 1, 1).unwrap();
        let result = block.run(&square(2, &[1.0, 2.0, 4.0, 7.0]));
        assert_eq!(*result.values, [0.0, 0.0, 1.0, 4.0]);
    }
}
