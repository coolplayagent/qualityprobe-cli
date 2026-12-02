//! Discover `#[qualityprobe::spec("ID", method)]` bindings by scanning source text.
//!
//! The CLI never compiles the consumer's tests to learn their names. It reads the
//! attribute as written and resolves the test target from the file's BUILD label.
use crate::plan::{Binding, Method, TestCase};
use std::fs;
use std::path::{Path, PathBuf};

/// Directories that only ever hold build output or VCS metadata, by language
/// family. Hidden directories are skipped separately.
pub const EXCLUDED_DIRS: &[&str] = &[
    // VCS
    ".git", ".hg", ".svn",
    // Rust
    "target",
    // Bazel
    // (bazel-* matched by prefix below)
    // Python
    "__pycache__", "venv", ".venv", ".tox", ".mypy_cache", ".pytest_cache", ".ruff_cache",
    "build", "dist", "eggs", "wheels",
    // Node.js
    "node_modules", ".next", ".nuxt", ".turbo", ".pnpm-store", ".cache", ".parcel-cache",
    // Java / Kotlin
    "out", ".gradle", "bin",
    // C / C++
    "cmake-build-debug", "cmake-build-release", "Debug", "Release", "x64", "Win32", "CMakeFiles", "_deps",
];

fn is_excluded(name: &str) -> bool {
    name.starts_with('.')
        || name.starts_with("bazel-")
        || EXCLUDED_DIRS.contains(&name)
        || name.ends_with(".egg-info")
}

/// One `#[qualityprobe::spec(...)]` occurrence with its enclosing test function.
#[derive(Debug, PartialEq, Eq)]
pub struct Discovered {
    pub spec_id: String,
    pub method: Method,
    pub function: String,
    pub file: PathBuf,
    pub line: usize,
    /// `target = "//pkg:target"` when the attribute states it explicitly.
    pub target: Option<String>,
}

/// Recover the Bazel label of the file that declares `path`.
///
/// Consumers declare one `rust_test` per directory that globs its sources. The
/// label is therefore `<workspace>//<dir>:<dir>`. Consumers with a different
/// layout pass `--target <label>` to override.
pub fn label_for(path: &Path, override_label: Option<&str>) -> Result<String, String> {
    if let Some(label) = override_label {
        return TestCase::new(label, "x").map(|_| label.to_owned());
    }
    // Drop the leading `.` that a scan rooted at `.` leaves on every path.
    // Absolute paths and parent references cannot name a workspace package.
    if path.is_absolute()
        || path.components().any(|c| {
            matches!(
                c,
                std::path::Component::RootDir | std::path::Component::Prefix(_)
            )
        })
    {
        return Err(format!(
            "{}: cannot derive a Bazel label from an absolute path; pass --sources DIR",
            path.display()
        ));
    }
    let mut parts: Vec<String> = path
        .components()
        .filter_map(|c| match c {
            std::path::Component::Normal(p) => Some(p.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    // The last component is the file name; what precedes it is the package.
    parts.pop().ok_or_else(|| format!("{}: cannot determine a Bazel label", path.display()))?;
    if parts.is_empty() || parts.iter().any(|p| p.contains(':') || p.contains("..")) {
        return Err(format!(
            "{}: tests at the workspace root need target = \"//pkg:target\" or --target",
            path.display()
        ));
    }
    let package = parts.join("/");
    let name = parts[parts.len() - 1].clone();
    Ok(format!("//{package}:{name}"))
}

/// Scan `root` recursively for `.rs` files outside excluded directories.
pub fn scan(root: &Path, label: Option<&str>) -> Result<Vec<Discovered>, String> {
    let mut found = Vec::new();
    walk(root, root, label, &mut found)?;
    found.sort_by(|a, b| a.file.cmp(&b.file).then(a.line.cmp(&b.line)));
    Ok(found)
}

fn walk(
    root: &Path,
    dir: &Path,
    label: Option<&str>,
    found: &mut Vec<Discovered>,
) -> Result<(), String> {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .collect::<Result<_, _>>()
        .map_err(|e| e.to_string())?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        if kind.is_dir() {
            if !is_excluded(&name) {
                walk(root, &path, label, found)?;
            }
        } else if name.ends_with(".rs") {
            let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            found.extend(parse_file(&text, &path)?);
        }
    }
    Ok(())
}

/// Parse the attribute occurrences in one file. Line numbers are 1-based.
pub fn parse_file(text: &str, file: &Path) -> Result<Vec<Discovered>, String> {
    let mut found = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if let Some(attr) = attribute_on(line) {
            let (spec_id, method, target) = attr?;
            // The attribute may be followed by other attributes (`#[allow]`,
            // `#[cfg]`) before the `fn` itself.
            let mut j = i + 1;
            let mut matched = false;
            while j < lines.len() {
                let next = lines[j].trim_start();
                if next.starts_with("#[") {
                    j += 1;
                } else if let Some(name) = fn_name_on(next) {
                    found.push(Discovered {
                        spec_id,
                        method,
                        function: name.to_owned(),
                        file: file.to_owned(),
                        line: i + 1,
                        target,
                    });
                    matched = true;
                    break;
                } else {
                    return Err(format!(
                        "{}:{}: #[qualityprobe::spec] must be followed by fn",
                        file.display(),
                        i + 1
                    ));
                }
            }
            if !matched {
                return Err(format!(
                    "{}:{}: #[qualityprobe::spec] is not followed by a function",
                    file.display(),
                    i + 1
                ));
            }
        }
        i += 1;
    }
    Ok(found)
}

/// Recognize `#[qualityprobe::spec("ID", method)]` or
/// `#[qualityprobe::spec("ID", method, target = "//pkg:target")]` at the start of a line.
fn attribute_on(line: &str) -> Option<Result<(String, Method, Option<String>), String>> {
    let rest = line.trim_start().strip_prefix("#[qualityprobe::spec(")?;
    let (args, _) = rest.split_once(']')?;
    let args = args.trim_end().strip_suffix(')')?;
    let invalid = || format!("expected `#[qualityprobe::spec(\"ID\", method)]`, got {line:?}");
    let mut parts = args.split(',');
    let id = parts.next().unwrap_or("").trim();
    let Some(method) = parts.next() else {
        return Some(Err(invalid()));
    };
    let method = method.trim();
    let third = parts.next();
    if parts.next().is_some() {
        return Some(Err(invalid()));
    }
    let Some(id) = id.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
        return Some(Err(format!("specification ID must be a string literal, got {id:?}")));
    };
    let method = match Method::parse(method) {
        Ok(method) => method,
        Err(_) => return Some(Err(invalid())),
    };
    let target = match third {
        None => None,
        Some(raw) => {
            let raw = raw.trim();
            let Some(value) = raw.strip_prefix("target").map(str::trim_start) else {
                return Some(Err(invalid()));
            };
            let Some(value) = value.strip_prefix('=').map(str::trim_start) else {
                return Some(Err(invalid()));
            };
            let Some(value) = value.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
                return Some(Err(invalid()));
            };
            if value.is_empty() {
                return Some(Err(invalid()));
            }
            Some(value.to_owned())
        }
    };
    Some(Ok((id.to_owned(), method, target)))
}

/// Extract the function name from a line that starts with `fn` or `pub fn`.
fn fn_name_on(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("pub ").unwrap_or(line).strip_prefix("fn ")?;
    let rest = rest.trim_start();
    let end = rest
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    (end > 0).then(|| &rest[..end])
}

/// Convert discoveries into bindings the verifier already understands.
/// An explicit `target = "..."` in the attribute wins over `--target` and the
/// directory heuristic.
pub fn bindings(found: &[Discovered], label: Option<&str>) -> Result<Vec<Binding>, String> {
    let mut out = Vec::with_capacity(found.len());
    for d in found {
        let target = match (&d.target, label) {
            (Some(explicit), _) => explicit.clone(),
            (None, Some(override_label)) => override_label.to_owned(),
            (None, None) => label_for(&d.file, None)?,
        };
        let case = TestCase::new(&target, &d.function)
            .map_err(|e| format!("{}:{}: {e}", d.file.display(), d.line))?;
        out.push(Binding {
            spec_id: d.spec_id.clone(),
            method: d.method,
            case,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_each_method_and_skips_other_attributes() {
        let text = "#[qualityprobe::spec(\"A-1\", example)]\nfn a() {}\n\n\
                    #[allow(unused)]\n#[qualityprobe::spec(\"B-2\", property)]\n#[cfg(unix)]\npub fn b() {}\n\n\
                    #[qualityprobe::spec(\"C-3\", integration, target = \"//:suite\")]\nfn c() {}\n";
        let found = parse_file(text, Path::new("src/t.rs")).unwrap();
        assert_eq!(
            found
                .iter()
                .map(|d| (&*d.spec_id, d.method, &*d.function, d.target.as_deref()))
                .collect::<Vec<_>>(),
            [
                ("A-1", Method::Example, "a", None),
                ("B-2", Method::Property, "b", None),
                ("C-3", Method::Integration, "c", Some("//:suite")),
            ]
        );
        assert_eq!(found[1].line, 5);
    }

    #[test]
    fn rejects_malformed_attributes_and_dangling_ones() {
        for text in [
            "#[qualityprobe::spec(\"A\")]fn a(){}",
            "#[qualityprobe::spec(\"A\", bogus)]fn a(){}",
            "#[qualityprobe::spec(A, example)]fn a(){}",
            "#[qualityprobe::spec(\"A\", example, bogus = \"x\")]fn a(){}",
            "#[qualityprobe::spec(\"A\", example, target = \"\")]fn a(){}",
            "#[qualityprobe::spec(\"A\", example)]\nstruct S;",
            "#[qualityprobe::spec(\"A\", example)]\n",
        ] {
            assert!(parse_file(text, Path::new("t.rs")).is_err(), "{text}");
        }
    }

    #[test]
    fn derives_label_from_directory_and_honors_override() {
        assert_eq!(
            label_for(Path::new("src/qualityprobe/coverage/tests.rs"), None).unwrap(),
            "//src/qualityprobe/coverage:coverage"
        );
        assert_eq!(
            label_for(Path::new("tests/x.rs"), Some("//:tests")).unwrap(),
            "//:tests"
        );
        assert!(label_for(Path::new("/abs/x.rs"), None).is_err());
        assert!(label_for(Path::new("../x.rs"), None).is_err());
        // A scan rooted at `.` produces `./src/...`; the label must not keep the dot.
        assert_eq!(
            label_for(Path::new("./src/x.rs"), None).unwrap(),
            "//src:src"
        );
        assert!(label_for(Path::new("./x.rs"), None).is_err(), "root needs an explicit target");
    }

    #[test]
    fn explicit_target_in_attribute_wins_over_everything() {
        let found = parse_file(
            "#[qualityprobe::spec(\"A\", example, target = \"//:explicit\")]\nfn a() {}\n\
             #[qualityprobe::spec(\"B\", example)]\nfn b() {}\n",
            Path::new("src/x.rs"),
        )
        .unwrap();
        let labels = bindings(&found, Some("//:override"))
            .unwrap()
            .into_iter()
            .map(|b| b.case.target().to_owned())
            .collect::<Vec<_>>();
        assert_eq!(labels, ["//:explicit", "//:override"]);
    }

    #[test]
    fn excluded_directory_names_cover_each_language_family() {
        for name in [".git", "target", "bazel-out", "node_modules", "__pycache__", "out", "CMakeFiles", "Debug", "x64"] {
            assert!(is_excluded(name), "{name}");
        }
        for name in ["src", "tests", "crates", "pkg", "cmd", "lib", "include"] {
            assert!(!is_excluded(name), "{name}");
        }
    }
}
