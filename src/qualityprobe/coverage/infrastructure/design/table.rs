//! Read original table cells without losing inline Markdown syntax.
use super::{from_fields, MARKER};
use crate::domain::Specification;
use pulldown_cmark::{Event, Options, Parser, TagEnd};
use std::borrow::Cow;

// Preserve source wording and inline Markdown. Only a pipe escaped as \|
// changes representation when converting a GFM table cell to TSV.
fn cells(line: &str) -> Vec<Cow<'_, str>> {
    let line = line.trim();
    let body = line.strip_prefix('|').unwrap_or(line);
    if !body.contains("\\|") {
        return body
            .split_terminator('|')
            .map(|s| Cow::Borrowed(s.trim()))
            .collect();
    }
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                chars.next();
                field.push('|');
            }
            '|' => {
                fields.push(Cow::Owned(field.trim().to_owned()));
                field.clear();
            }
            _ => field.push(c),
        }
    }
    if !field.is_empty() || !line.trim_end().ends_with('|') {
        fields.push(Cow::Owned(field.trim().to_owned()));
    }
    fields
}

pub(super) fn has_requirements_header(table: &str) -> bool {
    let header = cells(table.lines().next().unwrap_or_default());
    header == ["ID", "Module", "Description"] || header == ["编号", "模块", "功能描述"]
}

pub(super) fn read_table(
    doc: &str,
    section: &str,
    table: &str,
    specs: &mut Vec<Specification>,
) -> Result<(), String> {
    if section.is_empty() {
        return Err("requirements table needs a Markdown section heading".into());
    }
    if !has_requirements_header(table) {
        return Err(format!(
            "{section}: expected table columns ID | Module | Description"
        ));
    }
    let before = specs.len();
    for line in table.lines().skip(2) {
        let row = cells(line);
        let [id, module, description] = row.as_slice() else {
            return Err(format!("{section}: expected three cells in {line:?}"));
        };
        if row
            .iter()
            .any(|s| s.is_empty() || s.chars().any(char::is_control))
        {
            return Err(format!(
                "{section}: empty field or control character in {line:?}"
            ));
        }
        specs.push(from_fields([id, doc, section, module, description]));
    }
    if before == specs.len() {
        return Err(format!("{section}: empty requirements table"));
    }
    Ok(())
}

// Large generated baselines often end with one contiguous, pipe-delimited
// table. The Markdown parser builds a tree for every inline span, but we
// already read the original cells ourselves. Keep the first row in the tree
// and only elide unambiguous continuations of a verified top-level table.
pub(super) fn table_prefix(text: &str) -> Option<&str> {
    let (_, tail) = text.rsplit_once(MARKER)?;
    let table = tail.strip_prefix("\n\n")?;
    let rest = table.splitn(4, '\n').nth(3)?;
    let prefix = &text[..text.len() - rest.len()];
    if rest.len() < prefix.len()
        || !table.starts_with('|')
        || rest.contains('\r')
        || !rest
            .lines()
            .all(|line| line.starts_with('|') && line.ends_with('|') && line.len() > 1)
    {
        return None;
    }
    // Fences, HTML blocks, containers and malformed tables must still take
    // the regular parser path. Bound the extra parse to a small prefix.
    match Parser::new_ext(prefix, Options::ENABLE_TABLES)
        .into_offset_iter()
        .last()?
    {
        (Event::End(TagEnd::Table), range)
            if range.start == text.len() - table.len() && range.end == prefix.len() =>
        {
            Some(prefix)
        }
        _ => None,
    }
}
