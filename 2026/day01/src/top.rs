use std::{fmt::Debug, mem, ops::Index};

#[derive(Debug)]
pub(crate) struct Top<const N: usize, T> {
    data: [T; N],
    no_free_slots: usize,
}

impl<const N: usize, T: Ord + Copy + Default + Debug> Top<N, T> {
    pub(crate) fn new() -> Self {
        Self {
            data: [T::default(); N],
            no_free_slots: N,
        }
    }

    #[inline(always)]
    pub(crate) fn add(&mut self, mut t: T) {
        match self.no_free_slots {
            1.. => {
                self.data[N - self.no_free_slots] = t;
                self.no_free_slots = self.no_free_slots.saturating_sub(1);
                if self.no_free_slots == 0 {
                    self.fill_slots();
                }
            }
            0 => {
                if t <= self.data[N - 1] {
                    return;
                };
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
    }

    #[inline(never)]
    fn fill_slots(&mut self) {
        self.data.sort_by(|a, b| b.cmp(a));
    }
}

impl<const N: usize, T> Index<usize> for Top<N, T> {
    type Output = T;

    fn index(&self, index: usize) -> &Self::Output {
        &self.data[index]
    }
}
