//! Validate command inputs and finish all read-only checks before rendering any conclusions.
mod render;

use super::{option_value, usage, CliResult};
use coverage::domain::Specification;
use coverage::implementation::{self, Review};
use coverage::infrastructure::WORKSPACE;
use coverage::inspection::Target;
use coverage::{audit, design};
use std::ffi::OsString;
use std::io::Write;
use std::path::Path;

#[derive(Default)]
struct Options<'a> {
    evidence: Option<&'a Path>,
    decisions: Option<&'a Path>,
    case_plan: Option<&'a Path>,
    inventory: Option<&'a Path>,
    mapping: Option<&'a Path>,
    code_root: Option<&'a Path>,
    require_decisions: bool,
    problems_only: bool,
}

fn parse(flags: &[OsString]) -> CliResult<(&str, Options<'_>)> {
    let usage = usage("inspect");
    let mut revision = None;
    let mut opts = Options::default();
    let mut flags = flags.iter();
    while let Some(flag) = flags.next() {
        if flag == "--require-decisions" && !opts.require_decisions {
            opts.require_decisions = true;
            continue;
        }
        if flag == "--problems-only" && !opts.problems_only {
            opts.problems_only = true;
            continue;
        }
        let value = option_value(flag, &mut flags).map_err(|e| format!("{e}\n{usage}"))?;
        let path = Path::new(value);
        match flag.to_str() {
            Some("--revision") if revision.is_none() => {
                let id = value.to_str().ok_or("revision must be UTF-8")?;
                audit::validate_revision(id)?;
                revision = Some(id);
            }
            Some("--evidence") if opts.evidence.is_none() => opts.evidence = Some(path),
            Some("--case-plan") if opts.case_plan.is_none() => opts.case_plan = Some(path),
            Some("--implementation") if opts.inventory.is_none() => opts.inventory = Some(path),
            Some("--mapping") if opts.mapping.is_none() => opts.mapping = Some(path),
            Some("--code-root") if opts.code_root.is_none() => opts.code_root = Some(path),
            Some("--decisions") if opts.decisions.is_none() => opts.decisions = Some(path),
            _ => return Err(usage.into()),
        }
    }
    Ok((revision.ok_or(usage)?, opts))
}

impl Options<'_> {
    fn review<'a>(
        &self,
        current: &'a [Specification],
        revision: &str,
    ) -> CliResult<Option<Review<'a>>> {
        match (self.inventory, self.mapping, self.code_root) {
            (None, None, None) => Ok(None),
            (Some(inventory), Some(mapping), root) => Ok(Some(implementation::review(
                current,
                revision,
                root.unwrap_or(Path::new(".")),
                inventory,
                mapping,
            )?)),
            _ => Err(format!(
                "implementation review requires both --implementation and --mapping\n{}",
                usage("inspect")
            )
            .into()),
        }
    }
}

pub(super) fn run(args: &[OsString], out: &mut impl Write) -> CliResult<u8> {
    let [before_path, design_path, flags @ ..] = args else {
        return Err(usage("inspect").into());
    };
    let (revision, opts) = parse(flags)?;
    let current = design::load(Path::new(design_path))?;
    let review = opts.review(&current, revision)?;
    let previous = (before_path != design_path)
        .then(|| design::load(Path::new(before_path)))
        .transpose()?;
    let default_evidence = Path::new(WORKSPACE).join("evidence.tsv");
    let target = Target {
        revision,
        evidence: opts.evidence.unwrap_or(&default_evidence),
        decisions: opts.decisions,
        require_decisions: opts.require_decisions,
        case_plan: opts.case_plan,
    };
    let inspection = target.inspect(previous.as_deref().unwrap_or(&current), &current, review)?;
    let totals = render::show(
        out,
        &target,
        &inspection,
        &current,
        Path::new(design_path),
        opts.problems_only,
    )?;
    let complete = totals.is_some_and(|counts| counts.complete()) && inspection.reviews_complete();
    Ok(u8::from(!complete))
}
