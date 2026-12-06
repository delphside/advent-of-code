#[derive(Clone, Copy, Debug)]
pub(crate) struct Counter<T, C> {
    pub(crate) item: T,
    pub(crate) count: C,
}
impl<T: Default, C: Default> Default for Counter<T, C> {
    fn default() -> Self {
        Self {
            item: Default::default(),
            count: Default::default(),
        }
    }
}
impl<T: Default, C: Default> Counter<T, C> {
    pub(crate) fn new(item: T, count: C) -> Self {
        Self { item, count }
    }
}

impl<T, C: Ord> Ord for Counter<T, C> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.count.cmp(&other.count)
    }
}

impl<T, C: Ord> PartialOrd for Counter<T, C> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl<T, C: Eq> PartialEq for Counter<T, C> {
    fn eq(&self, other: &Self) -> bool {
        self.count == other.count
    }
}

impl<T, C: Eq> Eq for Counter<T, C> {}
