use std::collections::VecDeque;
use std::time::Duration;

const EYES_GONE: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, Default)]
pub struct LastSeen {
    taken_at: Duration,
}

impl LastSeen {
    pub fn was_long_before(&mut self, taken_at: Duration) -> bool {
        let before = std::mem::replace(&mut self.taken_at, taken_at);
        taken_at.saturating_sub(before) > EYES_GONE
    }
}

#[derive(Clone, Debug)]
pub struct Recent<T> {
    values: VecDeque<T>,
    most: usize,
}

impl<T: Copy> Recent<T> {
    pub fn new(most: usize) -> Self {
        Self {
            values: VecDeque::with_capacity(most),
            most,
        }
    }

    pub fn push(&mut self, value: T) {
        if self.values.len() == self.most {
            self.values.pop_front();
        }
        self.values.push_back(value);
    }

    pub fn clear(&mut self) {
        self.values.clear();
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn oldest_if_full(&self) -> Option<T> {
        self.values
            .front()
            .copied()
            .filter(|_| self.len() == self.most)
    }

    pub fn iter(&self) -> impl Iterator<Item = T> {
        self.values.iter().copied()
    }
}
