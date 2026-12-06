use std::{mem, ops::Index};

pub(crate) struct Top<const N: usize, T> {
    data: [T; N],
}

impl<const N: usize, T: Ord + Copy + Default> Top<N, T> {
    pub(crate) fn new() -> Self {
        Self {
            data: [T::default(); N],
        }
    }
    pub(crate) fn add(&mut self, mut t: T) {
        for i in 0..N {
            if t > self.data[i] {
                for j in i..N {
                    mem::swap(&mut self.data[j], &mut t)
                }
            }
        }
    }
}

impl<const N: usize, T> Index<usize> for Top<N, T> {
    type Output = T;

    fn index(&self, index: usize) -> &Self::Output {
        &self.data[index]
    }
}
