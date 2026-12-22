//! Check source references and optionally pin all reviewed inputs, even uncited lines.
use crate::design;
use crate::domain::Specification;
use crate::infrastructure::{contents, create_atomic, digest, numbered_rows, rows};
use std::collections::{BTreeMap, HashMap};
use std::path::{Component, Path};

const HEADER: &str = "source\tanchor\tquote\tdisposition\ttarget";
const LOCK_HEADER: &str = "kind\tpath\tsha256";

pub enum SourceLock<'a> {
    Write(&'a Path),
    Check(&'a Path),
}

type Fingerprints<'a> = BTreeMap<(&'a str, &'a str), String>;

impl SourceLock<'_> {
    fn apply(self, current: Fingerprints<'_>) -> Result<(), String> {
        let path = match self {
            Self::Write(path) => {
                let mut output = format!("{LOCK_HEADER}\n");
                for ((kind, name), hash) in current {
                    output.push_str(&format!("{kind}\t{name}\t{hash}\n"));
                }
                return create_atomic(path, &output);
            }
            Self::Check(path) => path,
        };
        let text = contents(path)?;
        let mut previous = BTreeMap::new();
        rows(path, &text, Some(LOCK_HEADER), |[kind, name, hash]| {
            if previous.insert((kind, name), hash).is_some() {
                return Err(format!("duplicate source lock entry {kind} {name}"));
            }
            Ok(())
        })?;
        let mut changed = Vec::new();
        for ((kind, name), hash) in current {
            if previous.remove(&(kind, name)) != Some(hash.as_str()) {
                changed.push(format!("{kind} {name}"));
            }
        }
        changed.extend(
            previous
                .keys()
                .map(|(kind, name)| format!("{kind} {name} (removed)")),
        );
        if !changed.is_empty() {
            return Err(format!(
                "{}: reviewed inputs changed: {}",
                path.display(),
                changed.join(", ")
            ));
        }
        Ok(())
    }
}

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

pub fn check(
    specs: &[Specification],
    root: &Path,
    trace: &Path,
    lock: Option<SourceLock<'_>>,
) -> Result<usize, String> {
    let mut by_id: HashMap<_, _> = specs
        .iter()
        .map(|s| (s.id.as_str(), (s.pending(), false)))
        .collect();
    let mapping = contents(trace)?;
    let mut citations = Citations::default();
    let checked = numbered_rows(
        trace,
        &mapping,
        Some(HEADER),
        |line, [source, anchor, quote, disposition, target]| {
            match disposition {
                "confirmed" | "pending" => {
                    let (pending, cited) = by_id
                        .get_mut(target)
                        .ok_or_else(|| format!("unknown specification {target}"))?;
                    if *pending != (disposition == "pending") {
                        return Err(format!(
                            "{target}: disposition {disposition} disagrees with the design"
                        ));
                    }
                    *cited = true;
                }
                "excluded" => {} // The target contains the reviewer's reason for exclusion.
                _ => return Err(format!("unknown disposition {disposition:?}")),
            }
            citations.add(line, source, anchor, quote)
        },
    )?;
    let mut fingerprints = citations.validate(root, trace, lock.is_some())?;
    let mut missing: Vec<_> = by_id
        .into_iter()
        .filter_map(|(id, (_, cited))| (!cited).then_some(id))
        .collect();
    if !missing.is_empty() {
        missing.sort_unstable();
        return Err(format!(
            "{}: missing source reference for {}",
            trace.display(),
            missing.join(", ")
        ));
    }
    if let Some(lock) = lock {
        fingerprints.insert(
            ("design", "specs.tsv"),
            digest(design::export(specs)?.as_bytes()),
        );
        fingerprints.insert(("trace", "source-trace.tsv"), digest(mapping.as_bytes()));
        lock.apply(fingerprints)?;
    }
    Ok(checked.len())
}
