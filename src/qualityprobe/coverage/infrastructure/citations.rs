//! Verify literal text inside the cited lines, one source document at a time.
use super::{contents, digest};
use std::collections::BTreeMap;
use std::path::{Component, Path};

pub(crate) type Fingerprints<'a> = BTreeMap<(&'a str, &'a str), String>;

fn line_range(anchor: &str) -> Result<std::ops::Range<usize>, String> {
    let (first, last) = anchor.split_once('-').unwrap_or((anchor, anchor));
    let parse = |label: &str| {
        let digits = label.strip_prefix('L')?;
        if !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        digits.parse::<usize>().ok().filter(|n| *n > 0)
    };
    match (parse(first), parse(last)) {
        (Some(start), Some(end)) if start <= end => Ok(start - 1..end),
        _ => Err(format!("invalid anchor {anchor:?}, expected L3 or L3-L5")),
    }
}

struct Citation<'a> {
    line: usize,
    anchor: &'a str,
    range: std::ops::Range<usize>,
    quote: &'a str,
}

fn document(root: &Path, source: &str) -> Result<String, String> {
    let path = Path::new(source);
    if path
        .components()
        .any(|part| !matches!(part, Component::Normal(_) | Component::CurDir))
    {
        return Err(format!(
            "expected a relative source path within the source root: {source}"
        ));
    }
    let file = root
        .join(path)
        .canonicalize()
        .map_err(|e| format!("{source}: {e}"))?;
    if !file.starts_with(root) || !file.is_file() {
        return Err(format!(
            "{source}: expected a regular file within the source root"
        ));
    }
    contents(&file)
}

#[derive(Default)]
pub(crate) struct Citations<'a>(BTreeMap<&'a str, Vec<Citation<'a>>>);

impl<'a> Citations<'a> {
    pub(crate) fn add(
        &mut self,
        line: usize,
        source: &'a str,
        anchor: &'a str,
        quote: &'a str,
    ) -> Result<(), String> {
        self.0.entry(source).or_default().push(Citation {
            line,
            anchor,
            range: line_range(anchor)?,
            quote,
        });
        Ok(())
    }

    pub(crate) fn validate(
        self,
        root: &Path,
        trace: &Path,
        pin: bool,
    ) -> Result<Fingerprints<'a>, String> {
        let root = root
            .canonicalize()
            .map_err(|e| format!("{}: {e}", root.display()))?;
        if !root.is_dir() {
            return Err(format!("expected a source directory: {}", root.display()));
        }
        // Group even interleaved references by relative path. At most one full
        // document and its borrowed line index are retained at any time.
        let mut fingerprints = Fingerprints::new();
        for (source, refs) in self.0 {
            let text = document(&root, source)
                .map_err(|e| format!("{}:{}: {e}", trace.display(), refs[0].line))?;
            let last = refs.iter().map(|r| r.range.end).max().unwrap_or(0);
            let lines: Vec<_> = text.lines().take(last).collect();
            for citation in refs {
                let location = || {
                    format!(
                        "{}:{}: {source}:{}",
                        trace.display(),
                        citation.line,
                        citation.anchor
                    )
                };
                let selected = lines
                    .get(citation.range)
                    .ok_or_else(|| format!("{}: outside the source document", location()))?;
                if !selected.iter().any(|line| line.contains(citation.quote)) {
                    return Err(format!(
                        "{}: quoted text not found: {:?}",
                        location(),
                        citation.quote
                    ));
                }
            }
            if pin {
                fingerprints.insert(("source", source), digest(text.as_bytes()));
            }
        }
        Ok(fingerprints)
    }
}
