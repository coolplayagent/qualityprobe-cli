//! Keep `JUnit` suite totals separate from the evidence that a named case establishes.
use super::properties;
use crate::domain::{Assessment, Outcome};
use roxmltree::Node;

pub(super) struct CaseOutcome {
    pub declared: Outcome,
    pub evidence: Outcome,
}

impl CaseOutcome {
    pub fn read(case: Node, name: &str) -> Result<Self, String> {
        let mut outcome = Outcome::Pass;
        for child in case.children().filter(Node::is_element) {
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
        let evidence = if outcome == Outcome::Pass && assertions == Some(0) {
            Outcome::Ignored
        } else {
            outcome
        };
        Ok(Self {
            declared: outcome,
            evidence,
        })
    }
}

/// A passed call can be followed by a failed teardown. A failing exception group
/// can also carry both error and skipped outcomes for the same named case.
#[derive(Clone, Copy, Default)]
pub(super) struct PytestDetails {
    call_passed: bool,
    incomplete_error: bool,
    incomplete_skip: bool,
}

impl PytestDetails {
    pub fn read(case: Node, name: &str, outcome: Outcome) -> Result<Self, String> {
        let call_passed =
            outcome != Outcome::Pass && properties(case, "qualityprobe.call").eq(["passed"]);
        let mut incomplete_error = false;
        let mut incomplete_skip = false;
        if outcome == Outcome::Fail {
            for value in properties(case, "qualityprobe.incomplete") {
                match value {
                    "error" => incomplete_error = true,
                    "skipped" => incomplete_skip = true,
                    _ => return Err(format!("{name}: invalid incomplete pytest outcome {value}")),
                }
            }
        }
        Ok(Self {
            call_passed,
            incomplete_error,
            incomplete_skip,
        })
    }

    pub fn record(self, assessment: &mut Assessment, id: &str, label: &str) -> Result<(), String> {
        if self.call_passed {
            assessment.record(id, format!("{label} [call]"), Outcome::Pass)?;
        }
        if self.incomplete_error {
            assessment.record(id, format!("{label} [incomplete]"), Outcome::Error)?;
        }
        if self.incomplete_skip {
            assessment.record(id, format!("{label} [incomplete]"), Outcome::Ignored)?;
        }
        Ok(())
    }
}
