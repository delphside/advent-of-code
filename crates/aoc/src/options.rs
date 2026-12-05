use std::path::PathBuf;

/// What a day's run covers, from its command line. With no options it runs
/// both parts on every example and then on the input, once each.
///
/// ```text
/// --part N        run only part N (1 or 2)
/// --example N     run only example N
/// --input [PATH]  run only the input, from PATH if given
/// --runs N        time each part over N runs and report the median (default 1)
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    pub part: Option<u8>,
    pub example: Option<u32>,
    pub input_only: bool,
    pub input_path: Option<PathBuf>,
    pub runs: usize,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            part: None,
            example: None,
            input_only: false,
            input_path: None,
            runs: 1,
        }
    }
}

pub const USAGE: &str = "options: --part N, --example N, --input [PATH], --runs N";

impl Options {
    pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Self, String> {
        let mut options = Options::default();
        let mut args = args.into_iter().peekable();
        while let Some(arg) = args.next() {
            let mut number = |name: &str| -> Result<u64, String> {
                args.next()
                    .and_then(|v| v.parse().ok())
                    .ok_or(format!("{name} needs a number"))
            };
            match arg.as_str() {
                "--part" => match number("--part")? {
                    p @ (1 | 2) => options.part = Some(p as u8),
                    _ => return Err("--part is 1 or 2".into()),
                },
                "--example" => options.example = Some(number("--example")? as u32),
                "--runs" => match number("--runs")? {
                    0 => return Err("--runs is at least 1".into()),
                    n => options.runs = n as usize,
                },
                "--input" => {
                    options.input_only = true;
                    if let Some(path) = args.next_if(|next| !next.starts_with("--")) {
                        options.input_path = Some(PathBuf::from(path));
                    }
                }
                "--help" | "-h" => return Err(USAGE.into()),
                other => return Err(format!("unknown option {other}; {USAGE}")),
            }
        }
        if options.input_only && options.example.is_some() {
            return Err("--input and --example cannot be used together".into());
        }
        Ok(options)
    }

    pub fn runs_part(&self, part: u8) -> bool {
        self.part.is_none_or(|p| p == part)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Options, String> {
        Options::parse(args.iter().map(|a| a.to_string()))
    }

    #[test]
    fn no_options_runs_everything_once() {
        assert_eq!(parse(&[]).unwrap(), Options::default());
    }

    #[test]
    fn each_option_is_read() {
        let o = parse(&["--part", "2", "--example", "3", "--runs", "11"]).unwrap();
        assert_eq!((o.part, o.example, o.runs), (Some(2), Some(3), 11));
    }

    #[test]
    fn input_takes_an_optional_path() {
        let bare = parse(&["--input", "--part", "1"]).unwrap();
        assert!(bare.input_only && bare.input_path.is_none() && bare.part == Some(1));
        let with = parse(&["--input", "/tmp/x.txt"]).unwrap();
        assert_eq!(with.input_path, Some(PathBuf::from("/tmp/x.txt")));
    }

    #[test]
    fn bad_values_are_refused() {
        assert!(parse(&["--part", "3"]).is_err());
        assert!(parse(&["--runs", "0"]).is_err());
        assert!(parse(&["--part"]).is_err());
        assert!(parse(&["--input", "--example", "1"]).is_err());
        assert!(parse(&["--frobnicate"]).is_err());
    }
}
