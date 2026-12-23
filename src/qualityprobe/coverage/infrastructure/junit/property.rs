//! Read only the embedded collector's property evidence, never native properties.
use super::named;
use crate::domain::{Counterexample, Outcome, Property, RequiredExample, Status};
use roxmltree::Node;

fn field(node: Node, key: &str, name: &str) -> Result<String, String> {
    node.attribute(key)
        .filter(|s| !s.trim().is_empty() && !s.chars().any(char::is_control))
        .map(str::to_owned)
        .ok_or_else(|| format!("{name}: invalid property field {key}"))
}

pub(super) fn read(case: Node, name: &str, outcome: Outcome) -> Result<Option<Property>, String> {
    let mut summary = None;
    let mut examples = Vec::new();
    let mut counterexamples = Vec::new();
    let mut rechecked = Vec::new();
    for node in case
        .children()
        .filter(|n| named(*n, "properties"))
        .flat_map(|n| n.children())
        .filter(|n| named(*n, "property"))
    {
        match node.attribute("name") {
            Some("qualityprobe.property") => {
                if summary.replace(node).is_some() {
                    return Err(format!("{name}: duplicate property summary"));
                }
            }
            Some("qualityprobe.example") => {
                let status = match node.attribute("status") {
                    Some("pass") => Status::Pass,
                    Some("fail") if outcome == Outcome::Fail => Status::Fail,
                    Some("missing") if outcome != Outcome::Pass => Status::Missing,
                    _ => return Err(format!("{name}: invalid required example outcome")),
                };
                examples.push(RequiredExample {
                    label: field(node, "value", name)?,
                    input: field(node, "input", name)?,
                    status,
                });
            }
            Some("qualityprobe.counterexample") => {
                counterexamples.push(Counterexample {
                    input: field(node, "value", name)?,
                    assertion: field(node, "assertion", name)?,
                    arguments: node
                        .has_attribute("arguments")
                        .then(|| field(node, "arguments", name))
                        .transpose()?,
                });
            }
            Some("qualityprobe.rechecked") => rechecked.push(field(node, "value", name)?),
            _ => {}
        }
    }
    let Some(node) = summary else {
        if !examples.is_empty() || !counterexamples.is_empty() || !rechecked.is_empty() {
            return Err(format!("{name}: missing property summary"));
        }
        return Ok(None); // ordinary cases and old archives
    };
    let count = |key| {
        field(node, key, name)?
            .parse::<usize>()
            .map_err(|_| format!("{name}: invalid property count {key}"))
    };
    let checked = count("value")?;
    let unchecked = count("unchecked")?;
    let first_unchecked = node
        .has_attribute("first_unchecked")
        .then(|| field(node, "first_unchecked", name))
        .transpose()?;
    examples.sort_unstable_by(|a, b| a.label.cmp(&b.label));
    if (unchecked > 0) != first_unchecked.is_some()
        || (outcome == Outcome::Pass && (unchecked > 0 || checked == 0))
        || (outcome == Outcome::Fail) == counterexamples.is_empty()
        || rechecked.len() > checked
        || (checked == 0 && examples.iter().any(|e| e.status == Status::Pass))
        || examples
            .windows(2)
            .any(|pair| pair[0].label == pair[1].label)
    {
        return Err(format!("{name}: inconsistent property evidence"));
    }
    Ok(Some(Property {
        name: name.to_owned(),
        checked,
        unchecked,
        first_unchecked,
        examples,
        counterexamples,
        rechecked,
    }))
}
