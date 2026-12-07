use std::{fmt::Debug, mem, ops::Index};

#[derive(Debug)]
pub(crate) struct Top<const N: usize, T> {
    data: [T; N],
    no_free_slots: Option<usize>,
}

impl<const N: usize, T: Ord + Copy + Default + Debug> Top<N, T> {
    pub(crate) fn new() -> Self {
        Self {
            data: [T::default(); N],
            no_free_slots: Some(N),
        }
    }

    #[inline(always)]
    pub(crate) fn add(&mut self, mut t: T) {
        match self.no_free_slots {
            Some(n) => {
                self.data[N - n] = t;
                let m = n - 1;
                self.no_free_slots = if m == 0 { self.fill_slots() } else { Some(m) };
            }
            None => {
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
    fn fill_slots(&mut self) -> Option<usize> {
        self.data.sort_by(|a, b| b.cmp(a));
        None
    }
}

impl<const N: usize, T> Index<usize> for Top<N, T> {
    type Output = T;

    fn index(&self, index: usize) -> &Self::Output {
        &self.data[index]
    }
}
