use std::ops::{Deref, DerefMut};

use zeroize::{DefaultIsZeroes, Zeroize, ZeroizeOnDrop};

pub struct Wiped<T: DefaultIsZeroes>(Vec<T>);

impl<T: DefaultIsZeroes> Wiped<T> {
    pub fn new(values: Vec<T>) -> Self {
        Self(values)
    }

    fn wipe_all_at_once(&mut self) {
        self.0.resize(self.0.capacity(), T::default());
        self.0.as_mut_slice().zeroize();
    }
}

impl<T: DefaultIsZeroes> Drop for Wiped<T> {
    fn drop(&mut self) {
        self.wipe_all_at_once();
    }
}

impl<T: DefaultIsZeroes> ZeroizeOnDrop for Wiped<T> {}

impl<T: DefaultIsZeroes> Deref for Wiped<T> {
    type Target = Vec<T>;

    fn deref(&self) -> &Vec<T> {
        &self.0
    }
}

impl<T: DefaultIsZeroes> DerefMut for Wiped<T> {
    fn deref_mut(&mut self) -> &mut Vec<T> {
        &mut self.0
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    thread_local! {
        static ZEROS_MADE: Cell<usize> = const { Cell::new(0) };
    }

    #[derive(Clone, Copy)]
    enum Counted {
        Zero,
        One,
    }

    impl Default for Counted {
        fn default() -> Self {
            ZEROS_MADE.set(ZEROS_MADE.get() + 1);
            Self::Zero
        }
    }

    impl DefaultIsZeroes for Counted {}

    #[test]
    fn wiping_reaches_every_value_and_the_unused_room_behind_them() {
        let mut values = Wiped::new((1..=255_u8).collect());
        values.truncate(100);
        let room = values.capacity();
        values.wipe_all_at_once();
        assert_eq!(*values, vec![0; room]);
    }

    #[test]
    fn values_that_are_dropped_are_wiped() {
        let values = Wiped::new(vec![Counted::One; 3]);
        assert_eq!(ZEROS_MADE.get(), 0);
        drop(values);
        assert_ne!(ZEROS_MADE.get(), 0);
    }
}
