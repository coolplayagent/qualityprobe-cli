//! Check the source references supplied by a design reviewer.
use crate::domain::Specification;
use crate::infrastructure::{contents, rows};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

const HEADER: &str = "source\tanchor\tquote\tdisposition\ttarget";

fn line_range(anchor: &str) -> Result<std::ops::Range<usize>, String> {
    let (first, last) = anchor.split_once('-').unwrap_or((anchor, anchor));
    let parse = |label: &str| {
        label
            .strip_prefix('L')?
            .parse::<usize>()
            .ok()
            .filter(|n| *n > 0)
    };
    match (parse(first), parse(last)) {
        (Some(start), Some(end)) if start <= end => Ok(start - 1..end),
        _ => Err(format!("invalid anchor {anchor:?}, expected L3 or L3-L5")),
    }
}

pub fn check(specs: &[Specification], root: &Path, trace: &Path) -> Result<usize, String> {
    let root = root
        .canonicalize()
        .map_err(|e| format!("{}: {e}", root.display()))?;
    if !root.is_dir() {
        return Err(format!("expected a source directory: {}", root.display()));
    }
    let by_id: BTreeMap<_, _> = specs.iter().map(|spec| (spec.id.as_str(), spec)).collect();
    let mut cited = BTreeSet::new();
    let mut documents = BTreeMap::new();
    let checked = rows(
        trace,
        &contents(trace)?,
        Some(HEADER),
        |[source, anchor, quote, disposition, target]| {
            let path = Path::new(source);
            if path
                .components()
                .any(|part| !matches!(part, Component::Normal(_) | Component::CurDir))
            {
                return Err(format!(
                    "expected a relative source path within the source root: {source}"
                ));
            }
            if !documents.contains_key(source) {
                let file = root
                    .join(path)
                    .canonicalize()
                    .map_err(|e| format!("{source}: {e}"))?;
                if !file.starts_with(&root) || !file.is_file() {
                    return Err(format!(
                        "{source}: expected a regular file within the source root"
                    ));
                }
                let lines = contents(&file)?
                    .lines()
                    .map(str::to_owned)
                    .collect::<Vec<_>>();
                documents.insert(source.to_owned(), lines);
            }
            let lines = documents[source]
                .get(line_range(anchor)?)
                .ok_or_else(|| format!("{source}:{anchor}: outside the source document"))?;
            if !lines.iter().any(|line| line.contains(quote)) {
                return Err(format!(
                    "{source}:{anchor}: quoted text not found: {quote:?}"
                ));
            }
            match disposition {
                "confirmed" | "pending" => {
                    let spec = by_id
                        .get(target)
                        .ok_or_else(|| format!("unknown specification {target}"))?;
                    if spec.pending() != (disposition == "pending") {
                        return Err(format!(
                            "{target}: disposition {disposition} disagrees with the design"
                        ));
                    }
                    cited.insert(spec.id.as_str());
                }
                "excluded" => {} // The target contains the reviewer's reason for exclusion.
                _ => return Err(format!("unknown disposition {disposition:?}")),
            }
            Ok(())
        },
    )?;
    let missing: Vec<_> = by_id
        .keys()
        .copied()
        .filter(|id| !cited.contains(id))
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "{}: missing source reference for {}",
            trace.display(),
            missing.join(", ")
        ));
    }
    Ok(checked.len())
}
