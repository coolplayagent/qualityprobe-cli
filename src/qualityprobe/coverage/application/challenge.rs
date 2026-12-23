//! Run one frozen acceptance test against two locally supplied implementations.
use super::audit::{capture, RunInputs};
use crate::domain::{Binding, Entry, Outcome, Report, Specification, Status};
use crate::infrastructure::{digest, file_digest};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub struct Comparison {
    before: Report,
    after: Report,
    target: usize,
    preserved: Vec<usize>,
    pub directory: PathBuf,
}

impl Comparison {
    fn entries(&self, index: usize) -> (&Entry, &Entry) {
        (&self.before.entries[index], &self.after.entries[index])
    }

    pub fn target(&self) -> (&Entry, &Entry) {
        self.entries(self.target)
    }

    pub fn preserved(&self) -> impl Iterator<Item = (&Entry, &Entry, bool)> {
        self.preserved.iter().map(|&index| {
            let (before, after) = self.entries(index);
            let passed = before.status() == Status::Pass && before.assertions == after.assertions;
            (before, after, passed)
        })
    }

    /// A passing node alone cannot show that a stochastic test tried an old failure.
    pub fn unverified_counterexamples(&self) -> impl Iterator<Item = (&str, &str)> {
        let (before, after) = self.target();
        before.properties.iter().flat_map(move |case| {
            let current = after
                .properties
                .binary_search_by_key(&case.name.as_str(), |p| p.name.as_str())
                .ok()
                .map(|index| &after.properties[index]);
            case.counterexamples.iter().filter_map(move |example| {
                let matched =
                    current
                        .zip(example.arguments.as_ref())
                        .is_some_and(|(property, input)| {
                            property.rechecked.contains(input)
                                || property
                                    .counterexamples
                                    .iter()
                                    .any(|other| other.arguments.as_ref() == Some(input))
                        });
                (!matched).then_some((case.name.as_str(), example.input.as_str()))
            })
        })
    }

    pub fn distinguished(&self) -> bool {
        let (before, after) = self.target();
        before.status() == Status::Fail
            && after.status() == Status::Pass
            && self.unverified_counterexamples().next().is_none()
            && before.assertions.len() == after.assertions.len()
            && before.assertions.iter().zip(&after.assertions).all(
                |((name, outcome), (new_name, _))| {
                    name == new_name && matches!(outcome, Outcome::Fail | Outcome::Pass)
                },
            )
    }
}

fn fingerprint(path: &Path) -> Result<String, String> {
    if !path.is_file() {
        return Err(format!("expected a target file: {}", path.display()));
    }
    file_digest(path)
}

fn select(
    specs: &[Specification],
    id: &str,
    preserve: &[&str],
) -> Result<(usize, Vec<usize>), String> {
    let positions: HashMap<_, _> = specs
        .iter()
        .enumerate()
        .map(|(index, spec)| (spec.id.as_str(), index))
        .collect();
    let confirmed = |id: &str| {
        let &index = positions
            .get(id)
            .ok_or_else(|| format!("unknown specification {id}"))?;
        if specs[index].pending() {
            return Err(format!("cannot challenge pending specification {id}"));
        }
        Ok(index)
    };
    let target = confirmed(id)?;
    // Validate and report retained IDs in command-line order, once each.
    let mut seen = HashSet::new();
    let mut preserved = Vec::new();
    for &keep in preserve {
        if keep == id {
            return Err(format!(
                "specification {id} cannot be both changed and preserved"
            ));
        }
        if seen.insert(keep) {
            preserved.push(confirmed(keep)?);
        }
    }
    Ok((target, preserved))
}

pub fn run(
    artifacts: &Path,
    specs: Vec<Specification>,
    id: &str,
    preserve: &[&str],
    test: &Path,
    before: &Path,
    after: &Path,
) -> Result<Comparison, String> {
    let (target, preserved) = select(&specs, id, preserve)?;
    let before = before
        .canonicalize()
        .map_err(|e| format!("{}: {e}", before.display()))?;
    let after = after
        .canonicalize()
        .map_err(|e| format!("{}: {e}", after.display()))?;
    let revisions = [fingerprint(&before)?, fingerprint(&after)?];
    if revisions[0] == revisions[1] {
        return Err("before and after target files have identical contents".into());
    }
    let source = fs::read(test).map_err(|e| format!("{}: {e}", test.display()))?;
    let test_digest = digest(&source);
    let parent = artifacts.join("challenges");
    fs::create_dir_all(&parent).map_err(|e| e.to_string())?;
    let experiment = tempfile::Builder::new()
        .prefix("challenge-")
        .tempdir_in(parent)
        .map_err(|e| e.to_string())?;
    let frozen = experiment.path().join("test_witness.py");
    fs::write(&frozen, &source).map_err(|e| e.to_string())?;
    let evaluate = |phase,
                    target: &Path,
                    revision: &str,
                    specs,
                    recheck: Option<&Entry>|
     -> Result<Report, String> {
        let dir = experiment.path().join(phase);
        fs::create_dir(&dir).map_err(|e| e.to_string())?;
        let inputs = RunInputs {
            artifacts,
            tests: Some(&frozen),
            native: &[],
            revision,
            binding: Binding::Single,
            target: Some(target),
            recheck,
            case_plan: None,
        };
        let (report, _) = capture(specs, &dir, &inputs)?;
        if fingerprint(target)? != revision || fingerprint(&frozen)? != test_digest {
            return Err(format!(
                "{phase}: target or frozen test changed during execution"
            ));
        }
        Ok(report)
    };
    // Both archives keep the entire design, including unrelated specifications.
    let before = evaluate("before", &before, &revisions[0], specs.clone(), None)?;
    let after = evaluate(
        "after",
        &after,
        &revisions[1],
        specs,
        Some(&before.entries[target]),
    )?;
    Ok(Comparison {
        before,
        after,
        target,
        preserved,
        directory: experiment.keep(),
    })
}
