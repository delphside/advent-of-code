use std::path::{Path, PathBuf};
use std::{env, fs};

/// Where a day's files are.
///
/// ```text
/// <root>/inputs/<year>/<day>.txt        the input: git-ignored
/// <root>/<year>/<day>/data/example-N.txt the examples: committed
/// <root>/<year>/<day>/data/answers.toml  the expected answers: committed
/// ```
///
/// The day's folder comes from the day crate's `CARGO_MANIFEST_DIR`, so the
/// paths work wherever the binary is run from. `AOC_ROOT` moves the
/// `inputs/` folder to another root (`./aoc` passes it on as an absolute path).
#[derive(Debug, Clone)]
pub struct DayFiles {
    pub root: PathBuf,
    pub day_dir: PathBuf,
    pub year: String,
    pub day: String,
}

/// One text to run the parts on.
#[derive(Debug, Clone)]
pub struct Source {
    /// `example-1`, `example-2`, ..., or `input`: the section in answers.toml.
    pub name: String,
    pub path: PathBuf,
}

impl DayFiles {
    /// From the day crate's manifest folder, `<root>/<year>/<day>`.
    pub fn from_manifest_dir(manifest_dir: &str) -> Self {
        let day_dir = PathBuf::from(manifest_dir);
        let name_of = |p: &Path| {
            p.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        let year_dir = day_dir.parent().unwrap_or(&day_dir).to_path_buf();
        let default_root = year_dir.parent().unwrap_or(&year_dir).to_path_buf();
        let root = env::var_os("AOC_ROOT")
            .map(PathBuf::from)
            .unwrap_or(default_root);
        DayFiles {
            root,
            year: name_of(&year_dir),
            day: name_of(&day_dir),
            day_dir,
        }
    }

    pub fn input(&self) -> PathBuf {
        self.root
            .join("inputs")
            .join(&self.year)
            .join(format!("{}.txt", self.day))
    }

    pub fn data_dir(&self) -> PathBuf {
        self.day_dir.join("data")
    }

    pub fn answers(&self) -> PathBuf {
        self.data_dir().join("answers.toml")
    }

    /// The day's examples, in number order: `example-1.txt`, `example-2.txt`, ...
    pub fn examples(&self) -> Vec<Source> {
        let mut found: Vec<(u32, Source)> = fs::read_dir(self.data_dir())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let file = entry.file_name().to_string_lossy().into_owned();
                let stem = file.strip_suffix(".txt")?;
                let number: u32 = stem.strip_prefix("example-")?.parse().ok()?;
                Some((
                    number,
                    Source {
                        name: stem.to_string(),
                        path: entry.path(),
                    },
                ))
            })
            .collect();
        found.sort_by_key(|(number, _)| *number);
        found.into_iter().map(|(_, source)| source).collect()
    }
}

/// Reads a source's text. Trailing line ends are kept as the file has them.
pub(crate) fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!("aoc-files-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("2026/day05/data")).unwrap();
        dir
    }

    #[test]
    fn paths_follow_the_layout() {
        let root = scratch("paths");
        let files = DayFiles::from_manifest_dir(root.join("2026/day05").to_str().unwrap());
        assert_eq!((files.year.as_str(), files.day.as_str()), ("2026", "day05"));
        assert_eq!(files.input(), files.root.join("inputs/2026/day05.txt"));
        assert_eq!(files.answers(), root.join("2026/day05/data/answers.toml"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn examples_come_in_number_order_and_others_are_left_out() {
        let root = scratch("examples");
        let data = root.join("2026/day05/data");
        for file in [
            "example-10.txt",
            "example-2.txt",
            "example-1.txt",
            "notes.txt",
            "example-x.txt",
        ] {
            fs::write(data.join(file), "x").unwrap();
        }
        let files = DayFiles::from_manifest_dir(root.join("2026/day05").to_str().unwrap());
        let names: Vec<_> = files.examples().into_iter().map(|s| s.name).collect();
        assert_eq!(names, ["example-1", "example-2", "example-10"]);
        let _ = fs::remove_dir_all(root);
    }
}
