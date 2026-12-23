//! Read complete, version-bound `JUnit` suites. Suite totals alone cannot establish a case result.
mod outcome;
mod property;

use crate::domain::plan::Reconciliation;
use crate::domain::{Assessment, Binding, Outcome, Property};
use outcome::{CaseOutcome, PytestDetails};
use roxmltree::{Document, Node};
use std::collections::HashSet;

fn named(node: Node, tag: &str) -> bool {
    node.is_element() && node.tag_name().name() == tag
}

fn properties<'a>(node: Node<'a, 'a>, key: &'a str) -> impl Iterator<Item = &'a str> {
    node.children()
        .filter(|n| named(*n, "properties"))
        .flat_map(|p| p.children())
        .filter(move |n| named(*n, "property") && n.attribute("name") == Some(key))
        .map(|n| {
            n.attribute("value")
                .or_else(|| n.text())
                .unwrap_or("")
                .trim()
        })
}

fn check_count(value: &str, observed: usize, field: &str) -> Result<(), String> {
    if value.parse::<usize>() == Ok(observed) {
        Ok(())
    } else {
        Err(format!("JUnit {field}: declared {value}, found {observed}"))
    }
}

#[derive(Default)]
struct Counts {
    tests: usize,
    failures: usize,
    errors: usize,
    skipped: usize,
}

impl Counts {
    fn validate(&self, suite: Node, expected: Option<&str>) -> Result<(), String> {
        if let Some(expected) = expected {
            check_count(expected, self.tests, "collected")?;
        }
        for (field, actual) in [
            ("tests", self.tests),
            ("failures", self.failures),
            ("errors", self.errors),
            ("skipped", self.skipped),
        ] {
            if let Some(value) = suite.attribute(field) {
                check_count(value, actual, field)?;
            }
        }
        Ok(())
    }
}

/// A nested suite can inherit a receipt. Any receipt it provides must match in full.
fn receipt<'a>(suite: Node<'a, 'a>, expected_revision: &str) -> Result<Option<&'a str>, String> {
    let mut revisions = properties(suite, "qualityprobe.revision");
    let mut collected = properties(suite, "qualityprobe.collected");
    match (revisions.next(), collected.next()) {
        (None, None) => Ok(None),
        (Some(revision), Some(count))
            if revision == expected_revision
                && revisions.next().is_none()
                && collected.next().is_none() =>
        {
            Ok(Some(count))
        }
        _ => Err("JUnit suite revision or collection receipt missing or mismatched".into()),
    }
}

struct BoundCase<'a> {
    identity: (&'a str, &'a str),
    id: &'a str,
    outcome: Outcome,
    pytest: PytestDetails,
}

fn display_name(class: &str, name: &str) -> String {
    if class.is_empty() {
        name.to_owned()
    } else {
        [class, "::", name].concat()
    }
}

struct Import<'a> {
    binding: Binding,
    revision: &'a str,
    source: &'a str,
    has_receipt: bool,
    // Reuse one buffer for all testcases and store only distinct bindings.
    case_ids: Vec<&'a str>,
    identities: HashSet<(&'a str, &'a str)>,
    bindings: Vec<BoundCase<'a>>,
    // Property diagnostics exist only in the embedded runner's report.
    properties: Vec<(&'a str, Property)>,
}

impl<'a> Import<'a> {
    fn suite(&mut self, suite: Node<'a, 'a>, inherited: bool) -> Result<Counts, String> {
        let expected = receipt(suite, self.revision)?;
        let stamped = expected.is_some();
        self.has_receipt |= stamped;
        let mut counts = Counts::default();
        for child in suite.children().filter(Node::is_element) {
            match child.tag_name().name() {
                "testsuite" => {
                    let sub = self.suite(child, inherited || stamped)?;
                    counts.tests += sub.tests;
                    counts.failures += sub.failures;
                    counts.errors += sub.errors;
                    counts.skipped += sub.skipped;
                }
                "testcase" if inherited || stamped => {
                    if !named(suite, "testsuite") {
                        return Err("testcase outside testsuite".into());
                    }
                    let outcome = self.case(child)?;
                    counts.tests += 1;
                    match outcome {
                        Outcome::Fail => counts.failures += 1,
                        Outcome::Ignored => counts.skipped += 1,
                        Outcome::Error => counts.errors += 1,
                        Outcome::Pass => {}
                    }
                }
                "testcase" => {
                    return Err("JUnit testcase missing version-bound collection receipt".into())
                }
                "properties" | "system-out" | "system-err" => {}
                other => return Err(format!("unsupported JUnit suite element {other}")),
            }
        }
        counts.validate(suite, expected)?;
        Ok(counts)
    }

    fn case(&mut self, case: Node<'a, 'a>) -> Result<Outcome, String> {
        let name = case
            .attribute("name")
            .filter(|v| !v.trim().is_empty())
            .ok_or("unnamed JUnit case")?;
        let class = case.attribute("classname").unwrap_or("");
        let result = CaseOutcome::read(case, name)?;
        let ids = &mut self.case_ids;
        ids.clear();
        ids.extend(properties(case, "spec_id"));
        ids.sort_unstable();
        ids.dedup();
        if self.binding == Binding::Single && ids.len() > 1 {
            return Err(format!("{name}: multiple spec IDs {ids:?} share one testcase result; use verify --binding shared for a shared result (see skill references/native-junit.md), or split into separately named cases"));
        }
        if ids.is_empty() {
            return Ok(result.declared);
        }
        let identity = (class, name);
        let pytest = if self.source == "pytest.xml" {
            if let Some(property) = property::read(case, name, result.declared)? {
                for &id in &ids[1..] {
                    self.properties.push((id, property.clone()));
                }
                self.properties.push((ids[0], property));
            }
            PytestDetails::read(case, name, result.declared)?
        } else {
            PytestDetails::default()
        };
        if class.chars().chain(name.chars()).any(char::is_control)
            || !self.identities.insert(identity)
        {
            return Err(format!(
                "invalid or duplicate named JUnit case {identity:?}"
            ));
        }
        for &id in ids.iter() {
            self.bindings.push(BoundCase {
                identity,
                id,
                outcome: result.evidence,
                pytest,
            });
        }
        Ok(result.declared)
    }

    fn record(
        self,
        cases: &mut Reconciliation<'_>,
        assessment: &mut Assessment,
    ) -> Result<(), String> {
        let runner = if self.source == "pytest.xml" {
            "pytest"
        } else {
            "junit"
        };
        let ambiguous = self.ambiguous_labels();
        drop(self.identities);
        // Assessment sorts each ID's outcomes at the end of the batch. Keep the
        // original diagnostic order (class, name, sorted ID) even in shuffled XML.
        let mut first_error = None;
        for case in self.bindings {
            if first_error
                .as_ref()
                .is_some_and(|(key, _)| *key <= case.identity)
            {
                continue;
            }
            let (class, name) = case.identity;
            let source = self.source;
            let label = if ambiguous {
                format!("{source} ({class:?}, {name:?})")
            } else if class.is_empty() {
                [source, " ", name].concat()
            } else {
                [source, " ", class, "::", name].concat()
            };
            cases.observe(case.id, runner, class, name);
            if let Err(error) = case.record(assessment, label) {
                first_error = Some((case.identity, error));
            }
        }
        if let Some((_, error)) = first_error {
            return Err(error);
        }
        for (id, property) in self.properties {
            assessment.record_property(id, property)?;
        }
        Ok(())
    }

    fn ambiguous_labels(&self) -> bool {
        // Cases with a common class have distinct labels, even if names contain "::".
        // Hash rendered labels only when two distinct pairs could collide.
        let Some(first) = self.bindings.first() else {
            return false;
        };
        let mut labels = HashSet::new();
        self.bindings
            .iter()
            .any(|c| c.identity.0 != first.identity.0)
            && self.bindings.iter().any(|c| {
                let (class, name) = c.identity;
                class.contains(':') || name.contains(':')
            })
            && self
                .identities
                .iter()
                .any(|(class, name)| !labels.insert(display_name(class, name)))
    }
}

impl BoundCase<'_> {
    fn record(&self, assessment: &mut Assessment, label: String) -> Result<(), String> {
        let id = self.id;
        self.pytest.record(assessment, id, &label)?;
        assessment.record(id, label, self.outcome)
    }
}

pub(crate) fn import(
    xml: &str,
    revision: &str,
    source: &str,
    binding: Binding,
    cases: &mut Reconciliation<'_>,
    assessment: &mut Assessment,
) -> Result<(), String> {
    let doc = Document::parse(xml).map_err(|e| format!("invalid JUnit XML: {e}"))?;
    let root = doc.root_element();
    if !named(root, "testsuite") && !named(root, "testsuites") {
        return Err("expected JUnit testsuite or testsuites".into());
    }
    let mut import = Import {
        binding,
        revision,
        source,
        has_receipt: false,
        case_ids: Vec::new(),
        bindings: Vec::new(),
        identities: HashSet::new(),
        properties: Vec::new(),
    };
    import.suite(root, false)?;
    if !import.has_receipt {
        return Err("JUnit report lacks a version-bound collection receipt".into());
    }
    import.record(cases, assessment)
}

#[cfg(test)]
mod tests;
