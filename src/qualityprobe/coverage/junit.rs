//! Read complete, version-bound JUnit suites. Suite totals alone cannot establish a case result.
use crate::application::Assessment;
use crate::domain::{Binding, Outcome};
use crate::plan::Reconciliation;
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

struct BoundCase<'a> {
    identity: (&'a str, &'a str),
    id: &'a str,
    outcome: Outcome,
    call_passed: bool,
    incomplete_error: bool,
    incomplete_skip: bool,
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
}

impl<'a> Import<'a> {
    fn suite(&mut self, suite: Node<'a, 'a>, inherited: bool) -> Result<Counts, String> {
        let mut revisions = properties(suite, "qualityprobe.revision");
        let mut collected = properties(suite, "qualityprobe.collected");
        let expected = match (revisions.next(), collected.next()) {
            (None, None) => None,
            (Some(revision), Some(count))
                if revision == self.revision
                    && revisions.next().is_none()
                    && collected.next().is_none() =>
            {
                Some(count)
            }
            _ => {
                return Err(
                    "JUnit suite revision or collection receipt missing or mismatched".into(),
                )
            }
        };
        let stamped = expected.is_some();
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
        if let Some(expected) = expected {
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

    fn case(&mut self, case: Node<'a, 'a>) -> Result<Outcome, String> {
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
        // A missing child cannot turn a skipped, disabled or failed case green.
        // In GoogleTest, "completed" describes execution even for a <failure/>.
        if let Some(result) = case.attribute("result") {
            if outcome == Outcome::Pass
                && !["completed", "pass", "passed", "success", "successful"]
                    .iter()
                    .any(|value| value.eq_ignore_ascii_case(result))
            {
                return Err(format!(
                    "{name}: ambiguous JUnit result {result:?} without a result element"
                ));
            }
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
        let ids = &mut self.case_ids;
        ids.clear();
        ids.extend(properties(case, "spec_id"));
        ids.sort_unstable();
        ids.dedup();
        if self.binding == Binding::Single && ids.len() > 1 {
            return Err(format!("{name}: multiple spec IDs {ids:?} share one testcase result; use verify --binding shared for a shared result (see skill references/native-junit.md), or split into separately named cases"));
        }
        if ids.is_empty() {
            return Ok(outcome);
        }
        let identity = (class, name);
        let call_passed = self.source == "pytest.xml"
            && outcome != Outcome::Pass
            && properties(case, "qualityprobe.call").eq(["passed"]);
        let mut incomplete_error = false;
        let mut incomplete_skip = false;
        if self.source == "pytest.xml" && outcome == Outcome::Fail {
            for value in properties(case, "qualityprobe.incomplete") {
                match value {
                    "error" => incomplete_error = true,
                    "skipped" => incomplete_skip = true,
                    _ => return Err(format!("{name}: invalid incomplete pytest outcome {value}")),
                }
            }
        }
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
                outcome: observed,
                call_passed,
                incomplete_error,
                incomplete_skip,
            });
        }
        Ok(outcome)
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
        first_error.map_or(Ok(()), |(_, error)| Err(error))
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
        if self.call_passed {
            assessment.record(id, format!("{label} [call]"), Outcome::Pass)?;
        }
        if self.incomplete_error {
            assessment.record(id, format!("{label} [incomplete]"), Outcome::Error)?;
        }
        if self.incomplete_skip {
            assessment.record(id, format!("{label} [incomplete]"), Outcome::Ignored)?;
        }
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
    };
    import.suite(root, false)?;
    if !import.has_receipt {
        return Err("JUnit report lacks a version-bound collection receipt".into());
    }
    import.record(cases, assessment)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Report, Specification};

    fn review(source: &str, cases: &str) -> Result<Report, String> {
        let xml = format!(
            r#"<testsuite><properties>
            <property name="qualityprobe.revision" value="r"/>
            <property name="qualityprobe.collected" value="2"/>
            </properties>{cases}</testsuite>"#
        );
        let specs = ["A", "B"].map(|id| Specification {
            id: id.into(),
            source: None,
            expectation: id.into(),
        });
        let mut results = Assessment::new(specs.into())?;
        import(
            &xml,
            "r",
            source,
            Binding::Shared,
            &mut Reconciliation::new(None, None),
            &mut results,
        )?;
        Ok(results.finish())
    }

    #[test]
    fn diagnostics_follow_case_identity_and_id_order() {
        let cases = r#"<testcase name="z"><properties>
                <property name="spec_id" value="C"/>
            </properties></testcase>
            <testcase name="a"><properties>
                <property name="spec_id" value="F"/>
                <property name="spec_id" value="A"/>
                <property name="spec_id" value="D"/>
            </properties></testcase>"#;
        let error = review("native-0.xml", cases).unwrap_err();
        assert_eq!(error, "evidence references unknown specification 'D'");
        let duplicate = cases.replace(r#"name="z""#, r#"name="a""#);
        assert!(review("native-0.xml", &duplicate)
            .unwrap_err()
            .contains("duplicate named JUnit case"));
    }

    #[test]
    fn each_shared_id_retains_both_incomplete_outcomes() {
        let cases = r#"<testcase name="a::b"><properties>
                <property name="spec_id" value="B"/>
                <property name="spec_id" value="A"/>
                <property name="spec_id" value="B"/>
                <property name="qualityprobe.incomplete" value="error"/>
                <property name="qualityprobe.incomplete" value="skipped"/>
            </properties><failure/></testcase>
            <testcase name="unrelated"/>"#;
        let report = review("pytest.xml", cases).unwrap();
        for entry in report.entries {
            assert_eq!(
                entry.assertions,
                [
                    ("pytest.xml a::b".into(), Outcome::Fail),
                    ("pytest.xml a::b [incomplete]".into(), Outcome::Ignored),
                    ("pytest.xml a::b [incomplete]".into(), Outcome::Error),
                ]
            );
        }
    }
}
