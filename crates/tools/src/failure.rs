//! Why a command stopped, and the exit status that says so, after the
//! programme's scheme (delphside/programme docs/1.10, "What a script's exit
//! status means").

use std::fmt;

/// A command's failure. A plain `String` error converts to `Permanent`, so
/// only the other kinds need naming where they arise.
#[derive(Debug, PartialEq)]
pub enum Failure {
    /// The input names something wrong or not there, or a rule refuses it;
    /// from `utils check`, the answer *no*. Exit 1.
    Business(String),
    /// A bad flag or a missing argument. Exit 64.
    Usage(String),
    /// A setting, a tool, a credential or a local file is missing or wrong.
    /// Exit 2.
    Permanent(String),
    /// The network or the site failed for now; a later try may work. Exit 75.
    Transient(String),
    /// Something that should not happen did: a build that broke, a failed
    /// test, a panic in a day or an answer from the site it should not
    /// give. Exit 70.
    Unexpected(String),
}

impl Failure {
    pub fn code(&self) -> u8 {
        match self {
            Failure::Business(_) => 1,
            Failure::Usage(_) => 64,
            Failure::Permanent(_) => 2,
            Failure::Transient(_) => 75,
            Failure::Unexpected(_) => 70,
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (Failure::Business(m)
        | Failure::Usage(m)
        | Failure::Permanent(m)
        | Failure::Transient(m)
        | Failure::Unexpected(m)) = self;
        f.write_str(m)
    }
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Failure::Permanent(message)
    }
}

impl From<&str> for Failure {
    fn from(message: &str) -> Self {
        Failure::Permanent(message.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_exits_with_the_programme_status() {
        assert_eq!(Failure::Business("x".into()).code(), 1);
        assert_eq!(Failure::Usage("x".into()).code(), 64);
        assert_eq!(Failure::Permanent("x".into()).code(), 2);
        assert_eq!(Failure::Transient("x".into()).code(), 75);
        assert_eq!(Failure::Unexpected("x".into()).code(), 70);
        assert_eq!(Failure::from("x"), Failure::Permanent("x".into()));
        assert_eq!(Failure::Usage("bad".into()).to_string(), "bad");
    }
}
