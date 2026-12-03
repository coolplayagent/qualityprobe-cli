//! Read complete, version-bound JUnit suites. Suite totals alone cannot establish a case result.
use crate::domain::{Binding, Evidence, Outcome};
use roxmltree::{Document, Node};
use std::collections::{BTreeSet, HashSet};

fn named(node: Node, tag: &str) -> bool {
    node.is_element() && node.tag_name().name() == tag
}

fn properties<'a>(node: Node<'a, 'a>, key: &str) -> Vec<&'a str> {
    node.children()
        .filter(|n| named(*n, "properties"))
        .flat_map(|p| p.children())
        .filter(|n| named(*n, "property") && n.attribute("name") == Some(key))
        .map(|n| {
            n.attribute("value")
                .or_else(|| n.text())
                .unwrap_or("")
                .trim()
        })
        .collect()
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

struct Import<'a> {
    binding: Binding,
    revision: &'a str,
    source: &'a str,
    names: HashSet<String>,
    has_receipt: bool,
    evidence: Vec<Evidence>,
}

impl Import<'_> {
    fn suite(&mut self, suite: Node, inherited: bool) -> Result<Counts, String> {
        let revisions = properties(suite, "qualityprobe.revision");
        let collected = properties(suite, "qualityprobe.collected");
        let stamped = !revisions.is_empty() || !collected.is_empty();
        if stamped && (revisions != [self.revision] || collected.len() != 1) {
            return Err("JUnit suite revision or collection receipt missing or mismatched".into());
        }
        self.has_receipt |= stamped;
        let mut counts = Counts::default();
        for child in suite.children().filter(|n| n.is_element()) {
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
        if let [expected] = collected.as_slice() {
            check_count(expected, counts.tests, "collected")?;
        }
        for (field, actual) in [
            ("tests", counts.tests),
            ("failures", counts.failures),
            ("errors", counts.errors),
            ("skipped", counts.skipped),
        ] {
            if let Some(value) = suite.attribute(field) {
                check_count(value, actual, field)?;
            }
        }
        Ok(counts)
    }

    fn case(&mut self, case: Node) -> Result<Outcome, String> {
        let name = case
            .attribute("name")
            .filter(|v| !v.trim().is_empty())
            .ok_or("unnamed JUnit case")?;
        let class = case.attribute("classname").unwrap_or("");
        let mut outcome = Outcome::Pass;
        for child in case.children().filter(|n| n.is_element()) {
            let status = match child.tag_name().name() {
                "failure" => Outcome::Fail,
                "error" => Outcome::Error,
                "skipped" => Outcome::Ignored,
                "properties" | "system-out" | "system-err" => continue,
                other => return Err(format!("{name}: unsupported JUnit result {other}")),
            };
            if outcome != Outcome::Pass {
                return Err(format!("{name}: conflicting JUnit outcomes"));
            }
            outcome = status;
        }
        if case
            .attribute("status")
            .is_some_and(|v| !matches!(v, "run" | "passed" | "completed"))
            && outcome == Outcome::Pass
        {
            return Err(format!("{name}: ambiguous JUnit status"));
        }
        let assertions = case
            .attribute("assertions")
            .map(str::parse::<usize>)
            .transpose()
            .map_err(|_| format!("{name}: invalid assertion count"))?;
        let observed = if outcome == Outcome::Pass && assertions == Some(0) {
            Outcome::Ignored
        } else {
            outcome
        };
        let ids: BTreeSet<_> = properties(case, "spec_id").into_iter().collect();
        if self.binding == Binding::Single && ids.len() > 1 {
            return Err(format!("{name}: multiple spec IDs {ids:?} share one testcase result; use verify --binding shared for a shared result (see skill references/native-junit.md), or split into separately named cases"));
        }
        if !ids.is_empty() {
            let full = if class.is_empty() {
                name.to_owned()
            } else {
                format!("{class}::{name}")
            };
            if full.chars().any(char::is_control) || !self.names.insert(full.clone()) {
                return Err(format!("invalid or duplicate named JUnit case {full:?}"));
            }
            for id in ids {
                // A passing call followed by a fixture teardown error is reached but incomplete.
                if self.source == "pytest.xml"
                    && outcome != Outcome::Pass
                    && properties(case, "qualityprobe.call") == ["passed"]
                {
                    self.evidence.push(Evidence {
                        spec_id: id.to_owned(),
                        outcome: Outcome::Pass,
                        assertion: format!("{} {full} [call]", self.source),
                    });
                }
                self.evidence.push(Evidence {
                    spec_id: id.to_owned(),
                    outcome: observed,
                    assertion: format!("{} {full}", self.source),
                });
            }
        }
        Ok(outcome)
    }
}

pub fn evidence(
    xml: &str,
    revision: &str,
    source: &str,
    binding: Binding,
) -> Result<Vec<Evidence>, String> {
    let doc = Document::parse(xml).map_err(|e| format!("invalid JUnit XML: {e}"))?;
    let root = doc.root_element();
    if !named(root, "testsuite") && !named(root, "testsuites") {
        return Err("expected JUnit testsuite or testsuites".into());
    }
    let mut import = Import {
        binding,
        revision,
        source,
        names: HashSet::new(),
        has_receipt: false,
        evidence: Vec::new(),
    };
    import.suite(root, false)?;
    if !import.has_receipt {
        return Err("JUnit report lacks a version-bound collection receipt".into());
    }
    Ok(import.evidence)
}
