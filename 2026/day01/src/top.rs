use std::{cmp::Reverse, collections::BinaryHeap, fmt::Debug, hint::assert_unchecked, mem};

pub(crate) trait Top<const N: usize, T> {
    fn add(&mut self, t: T);
    fn drain(&mut self) -> [T; N];
}

impl<const N: usize, T: Ord + Copy + Default + Debug + 'static> dyn Top<N, T> {
    pub(crate) fn new() -> Box<dyn Top<N, T>> {
        match N {
            0 => Box::new(TopArr::<N, T>::new()),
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
    bh: BinaryHeap<Reverse<T>>,
}

impl<const N: usize, T: Ord + Copy + Default + Debug> Top<N, T> for TopBH<N, T> {
    #[inline(always)]
    fn add(&mut self, t: T) {
        // SAFETY: `bh` is private to this module, and within it only `add`
        // grows it. `add` pushes only when the length is not N, so with the
        // length at most N before a push it is at most N after; `new` starts
        // it empty and `drain` only pops.
        unsafe {
            assert_unchecked(self.bh.len() <= N);
        }
        match N - self.bh.len() {
            0 => {
                let mut guard = self.bh.peek_mut().expect("bh is not empty here");
                let Reverse(old) = *guard;
                if t > old {
                    *guard = Reverse(t);
                }
            }
            _ => self.bh.push(Reverse(t)),
        }
    }

    fn drain(&mut self) -> [T; N] {
        *(0..N)
            .map(|_| self.bh.pop().expect("bh has N items"))
            .map(|Reverse(t)| t)
            // .copied()
            .collect::<Vec<T>>()
            .as_array()
            .expect("bh contains at least N elements")
    }
}

impl<const N: usize, T: Ord + Copy + Default + Debug> TopBH<N, T> {
    pub(crate) fn new() -> Self {
        Self {
            bh: BinaryHeap::new(),
        }
    }
}
