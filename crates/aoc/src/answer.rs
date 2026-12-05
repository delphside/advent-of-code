use std::fmt::Display;

/// What a part returns: an answer, or `unsolved` while the part is not yet
/// written. The runner skips an unsolved part, so nothing is commented out.
///
/// Build one from anything printable: `Answer::from(total)` or `total.into()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer(Option<String>);

impl Answer {
    /// The part is not written yet.
    pub fn unsolved() -> Self {
        Answer(None)
    }

    /// The answer as text, or `None` while unsolved.
    pub fn text(&self) -> Option<&str> {
        self.0.as_deref()
    }

    pub fn is_unsolved(&self) -> bool {
        self.0.is_none()
    }

    /// The answer for printing. `Answer` is not `Display` itself, because that
    /// would clash with building one from anything `Display`.
    pub fn shown(&self) -> &str {
        self.0.as_deref().unwrap_or("(not yet)")
    }
}

impl<T: Display> From<T> for Answer {
    fn from(value: T) -> Self {
        Answer(Some(value.to_string()))
    }
}
