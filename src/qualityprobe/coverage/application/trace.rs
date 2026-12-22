//! Check source references and optionally pin all reviewed inputs, even uncited lines.
use super::SpecLinks;
use crate::domain::Specification;
use crate::infrastructure::citations::{Citations, Fingerprints};
use crate::infrastructure::design;
use crate::infrastructure::{contents, create_atomic, digest, numbered_rows, push_row, rows};
use std::collections::BTreeMap;
use std::path::Path;

const HEADER: &str = "source\tanchor\tquote\tdisposition\ttarget";
const LOCK_HEADER: &str = "kind\tpath\tsha256";

pub enum SourceLock<'a> {
    Write(&'a Path),
    Check(&'a Path),
}

impl SourceLock<'_> {
    fn apply(self, current: Fingerprints<'_>) -> Result<(), String> {
        let path = match self {
            Self::Write(path) => {
                let mut output = format!("{LOCK_HEADER}\n");
                for ((kind, name), hash) in current {
                    push_row(&mut output, [kind, name, &hash]);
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

pub fn check(
    specs: &[Specification],
    root: &Path,
    trace: &Path,
    lock: Option<SourceLock<'_>>,
) -> Result<usize, String> {
    let mut links = SpecLinks::new(specs);
    let mapping = contents(trace)?;
    let mut citations = Citations::default();
    let checked = numbered_rows(
        trace,
        &mapping,
        Some(HEADER),
        |line, [source, anchor, quote, disposition, target]| {
            match disposition {
                "confirmed" | "pending" => {
                    links.link(target, disposition == "pending", || {
                        format!("{target}: disposition {disposition} disagrees with the design")
                    })?;
                }
                "excluded" => {} // The target contains the reviewer's reason for exclusion.
                _ => return Err(format!("unknown disposition {disposition:?}")),
            }
            citations.add(line, source, anchor, quote)
        },
    )?;
    let mut fingerprints = citations.validate(root, trace, lock.is_some())?;
    let mut missing: Vec<_> = links.missing().map(|spec| spec.id.as_str()).collect();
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
