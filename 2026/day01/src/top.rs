use std::{mem, ops::Index};

#[derive(Debug)]
pub(crate) struct Top<const N: usize, T> {
    data: [T; N],
}

impl<const N: usize, T: Ord + Copy + Default> Top<N, T> {
    pub(crate) fn new(initial: T) -> Self {
        Self { data: [initial; N] }
    }
    pub(crate) fn add(&mut self, mut t: T) {
        for i in 0..N {
            if t > self.data[i] {
                for item in self.data.iter_mut().take(N).skip(i) {
                    mem::swap(item, &mut t)
                }
                break;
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
