use std::{fmt::Debug, mem};

pub(crate) trait Top<const N: usize, T> {
    fn add(&mut self, t: T);
    fn drain(&mut self) -> [T; N];
}

impl<const N: usize, T: Ord + Copy + Default + Debug + 'static> dyn Top<N, T> {
    pub(crate) fn new() -> Box<dyn Top<N, T>> {
        match N {
            // 0..2 => TopArr::<N>::new(),
            0..2 => Box::new(TopArr::<N, T>::new()),
            _ => Box::new(TopBH::<N, T>::new()),
        }
    }
}

#[derive(Debug)]
pub(crate) struct TopArr<const N: usize, T> {
    data: [T; N],
    no_free_slots: usize,
}

impl<const N: usize, T: Ord + Copy + Default + Debug> Top<N, T> for TopArr<N, T> {
    #[inline(always)]
    fn add(&mut self, mut t: T) {
        match self.no_free_slots {
            1.. => {
                self.data[N - self.no_free_slots] = t;
                self.no_free_slots -= 1;
                if self.no_free_slots == 0 {
                    self.on_slots_full();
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

    fn drain(&mut self) -> [T; N] {
        let result = self.data;
        self.no_free_slots = N;
        result
    }
}

impl<const N: usize, T: Ord + Copy + Default + Debug> TopArr<N, T> {
    pub(crate) fn new() -> Self {
        Self {
            data: [T::default(); N],
            no_free_slots: N,
        }
    }

    #[inline(never)]
    fn on_slots_full(&mut self) {
        self.data.sort_by(|a, b| b.cmp(a));
    }
}

#[derive(Debug)]
pub(crate) struct TopBH<const N: usize, T> {
    data: [T; N],
    no_free_slots: usize,
}

impl<const N: usize, T: Ord + Copy + Default + Debug> Top<N, T> for TopBH<N, T> {
    #[inline(always)]
    fn add(&mut self, mut t: T) {
        match self.no_free_slots {
            1.. => {
                self.data[N - self.no_free_slots] = t;
                self.no_free_slots -= 1;
                if self.no_free_slots == 0 {
                    self.on_slots_full();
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

    fn drain(&mut self) -> [T; N] {
        let result = self.data;
        self.no_free_slots = N;
        result
    }
}

impl<const N: usize, T: Ord + Copy + Default + Debug> TopBH<N, T> {
    pub(crate) fn new() -> Self {
        Self {
            data: [T::default(); N],
            no_free_slots: N,
        }
    }

    #[inline(never)]
    fn on_slots_full(&mut self) {
        self.data.sort_by(|a, b| b.cmp(a));
    }
}
