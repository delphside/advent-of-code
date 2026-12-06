//! `./aoc asm DAY [NAME]`: the day's optimised assembly, with the Rust line
//! each run of instructions came from.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{Day, root};

/// Builds the day's library as the release build does, and prints its
/// functions, or those whose name contains `name`.
pub fn show(day: &Day, name: Option<&str>) -> Result<(), String> {
    let target = root().join("target/asm");
    let mut cargo = Command::new("cargo");
    cargo
        .current_dir(root())
        .args(["rustc", "--quiet", "--release", "--lib", "--package"])
        .arg(day.package())
        .arg("--target-dir")
        .arg(&target)
        .args(["--", "--emit", "asm", "-C", "codegen-units=1"])
        .args(["-C", "debuginfo=line-tables-only"]);
    if cfg!(any(target_arch = "x86", target_arch = "x86_64")) {
        cargo.args(["-C", "llvm-args=-x86-asm-syntax=intel"]);
    }
    let status = cargo
        .status()
        .map_err(|e| format!("cannot run cargo: {e}"))?;
    if !status.success() {
        return Err(format!("the build of {} failed", day.package()));
    }
    let listing = newest_listing(&target.join("release/deps"), &day.package())?;
    let text = fs::read_to_string(&listing)
        .map_err(|e| format!("cannot read {}: {e}", listing.display()))?;
    let shown = annotate(&text, name, &mut SourceFiles::new(root()));
    if shown.is_empty() {
        return Err(match name {
            Some(name) => format!(
                "no function in {} has {name} in its name: rustc leaves a very small \
                 function, such as an unsolved part, to be compiled where it is called",
                day.package()
            ),
            None => format!("{} has no functions", day.package()),
        });
    }
    print!("{shown}");
    Ok(())
}

/// The `.s` file rustc wrote last for `package`.
fn newest_listing(deps: &Path, package: &str) -> Result<PathBuf, String> {
    let prefix = format!("{}-", package.replace('-', "_"));
    fs::read_dir(deps)
        .map_err(|e| format!("cannot read {}: {e}", deps.display()))?
        .filter_map(Result::ok)
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.starts_with(&prefix) && name.ends_with(".s")
        })
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
        .map(|e| e.path())
        .ok_or(format!("rustc wrote no assembly for {package}"))
}

/// Reads source lines, once per file, for the comments.
struct SourceFiles {
    root: PathBuf,
    files: HashMap<String, Option<Vec<String>>>,
}

impl SourceFiles {
    fn new(root: PathBuf) -> Self {
        SourceFiles {
            root,
            files: HashMap::new(),
        }
    }

    fn line(&mut self, path: &str, line: usize) -> Option<&str> {
        self.files
            .entry(path.to_string())
            .or_insert_with(|| {
                fs::read_to_string(path)
                    .ok()
                    .or_else(|| fs::read_to_string(rust_src(path)?).ok())
                    .map(|t| t.lines().map(str::to_string).collect())
            })
            .as_ref()?
            .get(line.checked_sub(1)?)
            .map(String::as_str)
    }

    /// The path as the reader knows it: from the workspace root, or from
    /// `library/` for the standard library.
    fn shown(&self, path: &str) -> String {
        let root = format!("{}/", self.root.display());
        if let Some(rest) = path.strip_prefix(&root) {
            return rest.to_string();
        }
        match path.find("/library/") {
            Some(i) => path[i + "/library/".len()..].to_string(),
            None => path.to_string(),
        }
    }
}

/// Where the `rust-src` component keeps a standard library file that rustc
/// names by the path it was built at, if the component is installed.
fn rust_src(path: &str) -> Option<PathBuf> {
    let rest = &path[path.find("/library/")? + 1..];
    let out = Command::new("rustc")
        .args(["--print", "sysroot"])
        .output()
        .ok()?;
    let sysroot = String::from_utf8(out.stdout).ok()?;
    Some(
        Path::new(sysroot.trim())
            .join("lib/rustlib/src/rust")
            .join(rest),
    )
}

/// The functions of an assembly listing, each instruction run headed by the
/// Rust line it came from, symbols demangled and directives dropped.
fn annotate(listing: &str, name: Option<&str>, sources: &mut SourceFiles) -> String {
    let mut files: HashMap<String, String> = HashMap::new();
    let mut functions: Vec<String> = Vec::new();
    let mut out = String::new();
    // The function being shown, its text, and the last line named in it.
    let mut current: Option<(String, String)> = None;
    let mut last: Option<(String, usize)> = None;
    let mut instructions = 0;
    for raw in listing.lines() {
        let line = raw.trim();
        if let Some(rest) = line.strip_prefix(".file") {
            if let Some((number, path)) = file_entry(rest) {
                files.insert(number, path);
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix(".type") {
            if let Some(symbol) = rest.trim().strip_suffix(",@function") {
                functions.push(symbol.trim().to_string());
            }
            continue;
        }
        if let Some(label) = line.strip_suffix(':')
            && functions.iter().any(|f| f == label)
        {
            let shown = format!("{:#}", rustc_demangle::demangle(label));
            if name.is_none_or(|n| shown.contains(n)) {
                current = Some((shown, String::new()));
                last = None;
                instructions = 0;
            }
            continue;
        }
        let Some((function, text)) = current.as_mut() else {
            continue;
        };
        if line.starts_with(".Lfunc_end") {
            out.push_str(&format!(
                "{function}  ({instructions} instructions)\n{text}\n"
            ));
            current = None;
            continue;
        }
        if let Some(rest) = line.strip_prefix(".loc") {
            let mut fields = rest.split_whitespace();
            let (Some(file), Some(Ok(number))) =
                (fields.next(), fields.next().map(str::parse::<usize>))
            else {
                continue;
            };
            let Some(path) = files.get(file) else {
                continue;
            };
            if number == 0 || last.as_ref() == Some(&(path.clone(), number)) {
                continue;
            }
            let source = sources.line(path, number).unwrap_or("").trim().to_string();
            let comment = format!("; {}:{number}  {source}", sources.shown(path));
            text.push_str(&format!("{:34}{}\n", "", comment.trim_end()));
            last = Some((path.clone(), number));
            continue;
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // Only jump targets are worth a label; rustc's others mark debug info.
        if line.ends_with(':') {
            if line.starts_with(".LBB") {
                text.push_str(&format!("{line}\n"));
            }
        } else if !line.starts_with('.') {
            text.push_str(&format!("        {}\n", demangle_symbols(line)));
            instructions += 1;
        }
    }
    out
}

/// A `.file` directive's number and path: `1 "/dir" "src/lib.rs" md5 ...`
/// or `1 "/dir/src/lib.rs"`.
fn file_entry(rest: &str) -> Option<(String, String)> {
    let (number, quoted) = rest.trim().split_once(char::is_whitespace)?;
    number.parse::<u32>().ok()?;
    let parts: Vec<&str> = quoted.split('"').skip(1).step_by(2).collect();
    let path = match parts.as_slice() {
        [dir, file, ..] if !file.starts_with('/') => format!("{dir}/{file}"),
        [_, file, ..] => file.to_string(),
        [file] => file.to_string(),
        [] => return None,
    };
    Some((number.to_string(), path))
}

/// The instruction with each mangled Rust symbol in it demangled.
fn demangle_symbols(instruction: &str) -> String {
    let symbol = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '$' || c == '.';
    let mut out = String::new();
    let mut rest = instruction;
    while let Some(start) = rest.find("_R").into_iter().chain(rest.find("_ZN")).min() {
        let starts_word = rest[..start].chars().last().is_none_or(|c| !symbol(c));
        let end = rest[start..]
            .find(|c: char| !symbol(c))
            .map_or(rest.len(), |e| start + e);
        out.push_str(&rest[..start]);
        match rustc_demangle::try_demangle(&rest[start..end]) {
            Ok(d) if starts_word => out.push_str(&format!("{d:#}")),
            _ => out.push_str(&rest[start..end]),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTING: &str = r#"	.file	"x-cgu.0"
	.section	.text._RNvCscRSkXOdgNBR_13aoc2026_day015part1,"ax",@progbits
	.globl	_RNvCscRSkXOdgNBR_13aoc2026_day015part1
	.p2align	4
	.type	_RNvCscRSkXOdgNBR_13aoc2026_day015part1,@function
_RNvCscRSkXOdgNBR_13aoc2026_day015part1:
.Lfunc_begin0:
	.file	1 "/ws" "2026/day01/src/lib.rs" md5 0x0
	.loc	1 2 0
	.cfi_startproc
	push	rbp
	.loc	1 0 4 is_stmt 0
	.loc	1 2 4 is_stmt 1
	mov	eax, 1
	.file	2 "/rustc/abc/library/core/src/num/mod.rs"
	.loc	2 9 1
.LBB0_2:
	call	qword ptr [rip + _RNvNtCscI6d9CVNmLh_4core9panicking5panic@GOTPCREL]
	ret
.Lfunc_end0:
	.size	_RNvCscRSkXOdgNBR_13aoc2026_day015part1, .Lfunc_end0-_RNvCscRSkXOdgNBR_13aoc2026_day015part1
	.type	_RNvCscRSkXOdgNBR_13aoc2026_day015part2,@function
_RNvCscRSkXOdgNBR_13aoc2026_day015part2:
	ret
.Lfunc_end1:
	.type	.Lanon.0,@object
.Lanon.0:
	.ascii	"text"
"#;

    fn sources() -> SourceFiles {
        let mut s = SourceFiles::new(PathBuf::from("/ws"));
        let lines = ["fn part1() {", "    let x = 1;"]
            .map(String::from)
            .to_vec();
        s.files
            .insert("/ws/2026/day01/src/lib.rs".into(), Some(lines));
        s
    }

    #[test]
    fn annotate_heads_each_run_with_its_rust_line_and_drops_directives() {
        let shown = annotate(LISTING, None, &mut sources());
        let expected = "\
aoc2026_day01::part1  (4 instructions)
                                  ; 2026/day01/src/lib.rs:2  let x = 1;
        push\trbp
        mov\teax, 1
                                  ; core/src/num/mod.rs:9
.LBB0_2:
        call\tqword ptr [rip + core::panicking::panic@GOTPCREL]
        ret

aoc2026_day01::part2  (1 instructions)
        ret

";
        assert_eq!(shown, expected);
    }

    #[test]
    fn annotate_shows_only_functions_whose_name_has_the_filter() {
        let shown = annotate(LISTING, Some("part2"), &mut sources());
        assert!(shown.starts_with("aoc2026_day01::part2"), "{shown}");
        assert!(!shown.contains("part1"), "{shown}");
        assert_eq!(annotate(LISTING, Some("part3"), &mut sources()), "");
    }

    #[test]
    fn file_entry_reads_both_forms() {
        assert_eq!(
            file_entry(r#" 1 "/ws" "src/lib.rs" md5 0x1"#),
            Some(("1".into(), "/ws/src/lib.rs".into()))
        );
        assert_eq!(
            file_entry(r#" 2 "/ws" "/abs/lib.rs""#),
            Some(("2".into(), "/abs/lib.rs".into()))
        );
        assert_eq!(
            file_entry(r#" 3 "/abs/lib.rs""#),
            Some(("3".into(), "/abs/lib.rs".into()))
        );
        assert_eq!(file_entry(r#" "x-cgu.0""#), None);
    }

    #[test]
    fn demangle_symbols_leaves_other_words_alone() {
        assert_eq!(
            demangle_symbols("call _ZN4core9panicking5panic17h0123456789abcdefE@PLT"),
            "call core::panicking::panic@PLT"
        );
        assert_eq!(demangle_symbols("mov eax, A_RNvX"), "mov eax, A_RNvX");
        assert_eq!(
            demangle_symbols("lea rdx, [rip + .L_Rx]"),
            "lea rdx, [rip + .L_Rx]"
        );
    }
}
