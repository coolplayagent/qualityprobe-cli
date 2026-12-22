//! Read and write the reviewed bindings without trimming significant identity fields.
use super::contents;
use crate::domain::plan::CasePlan;
use crate::domain::Specification;
use std::collections::HashSet;
use std::path::Path;

const HEADER: &str = "spec_id\trunner\tclassname\tname";
pub(crate) const FILE: &str = "case-plan.tsv";

pub(crate) fn canonical(path: &Path, specs: &[Specification]) -> Result<String, String> {
    let plan = parse(path, &contents(path)?, specs)?;
    export(&plan)
}

pub(crate) fn parse(path: &Path, text: &str, specs: &[Specification]) -> Result<CasePlan, String> {
    let confirmed: HashSet<_> = specs
        .iter()
        .filter(|s| !s.pending())
        .map(|s| s.id.as_str())
        .collect();
    let mut lines = text.lines();
    if lines.next() != Some(HEADER) {
        return Err(format!(
            "{}: expected TSV header {HEADER:?}",
            path.display()
        ));
    }
    let mut plan = CasePlan::default();
    for (index, line) in lines.enumerate() {
        let invalid =
            |reason: &str| format!("{}:{}: {reason}: {line:?}", path.display(), index + 2);
        let mut fields = line.split('\t');
        let [Some(id), Some(runner), Some(class), Some(name), None] =
            std::array::from_fn(|_| fields.next())
        else {
            return Err(invalid("expected four case plan fields"));
        };
        if !confirmed.contains(id) {
            return Err(invalid("unknown or pending specification"));
        }
        plan.require(id, runner, class, name).map_err(invalid)?;
    }
    if plan.bindings().is_empty() {
        return Err(format!("{}: empty case plan", path.display()));
    }
    Ok(plan)
}

pub(crate) fn export(plan: &CasePlan) -> Result<String, String> {
    if plan.bindings().is_empty() {
        return Err("no bound testcases in this archive".into());
    }
    let mut tsv = format!("{HEADER}\n");
    for row in plan.bindings() {
        tsv.push_str(row);
        tsv.push('\n');
    }
    Ok(tsv)
}
