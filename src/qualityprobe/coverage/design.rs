//! Extract declared requirements from their authoritative Markdown documents.
use crate::domain::{Source, Specification};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const SPEC_HEADER: &str = "spec_id\tsource_doc\tsection\tmodule\tdescription";
const MARKER: &str = "<!-- qualityprobe:requirements -->";

pub fn fields(spec: &Specification) -> Result<[&str; 5], String> {
    let source = spec
        .source
        .as_ref()
        .ok_or("expected a source-bound specification")?;
    Ok([
        &spec.id,
        &source.document,
        &source.section,
        &source.module,
        &spec.expectation,
    ])
}

pub fn from_fields([id, document, section, module, description]: [&str; 5]) -> Specification {
    Specification {
        id: id.into(),
        expectation: description.into(),
        source: Some(Source {
            document: document.into(),
            section: section.into(),
            module: module.into(),
        }),
    }
}

pub fn export(specs: &[Specification]) -> Result<String, String> {
    let mut output = format!("{SPEC_HEADER}\n");
    for spec in specs {
        let [id, document, section, module, description] = fields(spec)?;
        for field in [id, document, section, module] {
            output.push_str(field);
            output.push('\t');
        }
        output.push_str(description);
        output.push('\n');
    }
    Ok(output)
}

fn files_under(dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        if kind.is_dir() && entry.file_name() != ".git" && entry.file_name() != ".ai" {
            files_under(&path, files)?;
        } else if entry.file_name().to_string_lossy().ends_with(".spec.md") {
            if !kind.is_file() {
                return Err(format!(
                    "expected regular spec document: {}",
                    path.display()
                ));
            }
            files.push(path);
        }
    }
    Ok(())
}

pub fn load(root: &Path) -> Result<Vec<Specification>, String> {
    let mut files = Vec::new();
    let base = if root.is_file() {
        files.push(root.to_path_buf());
        root.parent().unwrap_or(Path::new("."))
    } else {
        files_under(root, &mut files)?;
        root
    };
    files.sort();
    if files.is_empty() {
        return Err(format!(
            "{}: no *.spec.md design documents found",
            root.display()
        ));
    }
    let mut specs = Vec::new();
    for path in files {
        let name = path
            .strip_prefix(base)
            .ok()
            .and_then(Path::to_str)
            .filter(|p| !p.chars().any(char::is_control))
            .ok_or("invalid source path")?
            .replace(std::path::MAIN_SEPARATOR, "/");
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let parsed = parse_document(&name, &text).map_err(|e| format!("{name}: {e}"))?;
        if specs.is_empty() {
            specs = parsed;
        } else {
            specs.extend(parsed);
        }
    }
    if specs.is_empty() {
        return Err(format!(
            "{}: no declared requirement tables",
            root.display()
        ));
    }
    unique(&specs)?;
    Ok(specs)
}

fn unique(specs: &[Specification]) -> Result<(), String> {
    let mut by_id = HashMap::with_capacity(specs.len());
    for s in specs {
        if let Some(other) = by_id.insert(s.id.as_str(), s) {
            return Err(format!(
                "duplicate specification ID '{}' in {:?} and {:?}",
                s.id, other.source, s.source
            ));
        }
    }
    Ok(())
}

pub fn check(expected: &[Specification], actual: &[Specification]) -> Result<(), String> {
    unique(expected)?;
    if expected == actual {
        return Ok(());
    }
    unique(actual)?;
    let expected: BTreeMap<_, _> = expected.iter().map(|s| (s.id.as_str(), s)).collect();
    let actual: BTreeMap<_, _> = actual.iter().map(|s| (s.id.as_str(), s)).collect();
    let mut differences = Vec::new();
    for (id, original) in &expected {
        match actual.get(id) {
            None => differences.push(format!("{id}: missing from specs.tsv")),
            Some(row) => {
                for ((key, want), got) in SPEC_HEADER
                    .split('\t')
                    .zip(fields(original)?)
                    .zip(fields(row)?)
                {
                    if want != got {
                        differences.push(format!("{id}: {key}: design={want:?}, TSV={got:?}"));
                    }
                }
            }
        }
    }
    for id in actual.keys().filter(|id| !expected.contains_key(*id)) {
        differences.push(format!("{id}: not declared in design"));
    }
    if differences.is_empty() {
        Ok(())
    } else {
        Err(differences.join("\n"))
    }
}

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

fn has_requirements_header(table: &str) -> bool {
    let header = cells(table.lines().next().unwrap_or_default());
    header == ["ID", "Module", "Description"] || header == ["编号", "模块", "功能描述"]
}

fn read_table(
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
fn table_prefix(text: &str) -> Option<&str> {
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

pub fn parse_document(doc: &str, text: &str) -> Result<Vec<Specification>, String> {
    let mut specs = Vec::new();
    // The Markdown parser can split a CRLF HTML marker into extra events.
    // Keep its offsets and the source slice used for each table on the same text.
    let normalized;
    let text = if text.contains("\r\n") {
        normalized = text.replace("\r\n", "\n");
        normalized.as_str()
    } else {
        text
    };
    let mut headings: Vec<(usize, String)> = Vec::new();
    let parsed = table_prefix(text).unwrap_or(text);
    let mut events = Parser::new_ext(parsed, Options::ENABLE_TABLES).into_offset_iter();
    let mut marked = false;
    // Count only the new prefix since the last diagnostic. Empty Wiki headings
    // can number in the thousands in a single exported document.
    let (mut offset, mut line) = (0, 1usize);
    let mut warnings = io::BufWriter::new(io::stderr());
    while let Some((event, range)) = events.next() {
        if marked {
            match event {
                Event::End(TagEnd::HtmlBlock) => continue,
                Event::Start(Tag::Table(_)) => {
                    let section = headings
                        .iter()
                        .map(|(_, s)| s.as_str())
                        .collect::<Vec<_>>()
                        .join(" / ");
                    let end = if range.end == parsed.len() {
                        text.len()
                    } else {
                        range.end
                    };
                    read_table(doc, &section, &text[range.start..end], &mut specs)?;
                    marked = false;
                }
                _ => return Err("requirements marker must be followed by a Markdown table".into()),
            }
        } else {
            match event {
                Event::Start(Tag::Heading { level, .. }) => {
                    let mut title = String::new();
                    for (part, _) in events.by_ref() {
                        match part {
                            Event::End(TagEnd::Heading(_)) => break,
                            Event::Text(t) | Event::Code(t) => title.push_str(&t),
                            Event::SoftBreak | Event::HardBreak => title.push(' '),
                            _ => (),
                        }
                    }
                    let title = title.trim();
                    if title.is_empty() || title.chars().any(char::is_control) {
                        line += text[offset..range.start]
                            .bytes()
                            .filter(|b| *b == b'\n')
                            .count();
                        offset = range.start;
                        let raw = text[range].trim_end_matches('\n');
                        if title.is_empty() {
                            writeln!(
                                warnings,
                                "{doc}:{line}: warning: skipped empty section title {raw:?}"
                            )
                            .map_err(|e| e.to_string())?;
                            continue;
                        }
                        return Err(format!("line {line}: invalid section title {raw:?}"));
                    }
                    headings.retain(|(prior, _)| *prior < level as usize);
                    headings.push((level as usize, title.to_owned()));
                }
                Event::Html(t) if t.trim() == MARKER => marked = true,
                Event::Start(Tag::Table(_)) if has_requirements_header(&text[range]) => {
                    return Err(
                        "requirements table is missing its qualityprobe:requirements marker".into(),
                    );
                }
                _ => (),
            }
        }
    }
    warnings.flush().map_err(|e| e.to_string())?;
    if marked {
        return Err("requirements marker has no table".into());
    }
    Ok(specs)
}

#[cfg(test)]
mod tests {
    use super::*;
    const TABLE: &str = "<!-- qualityprobe:requirements -->\n\n| ID | Module | Description |\n|---|---|---|\n| R1 | ledger | Retain a \\| character |\n";

    #[test]
    fn extract_only_declared_tables_with_their_own_heading_path() {
        let text =
            format!("# Product\n## First\n{TABLE}\n~~~markdown\n{TABLE}\n~~~\n## Second\n{TABLE}");
        let specs = parse_document("nested/spec.md", &text).unwrap();
        let windows_text = text.replace('\n', "\r\n");
        let windows_specs = parse_document("nested/spec.md", &windows_text).unwrap();
        assert_eq!(export(&specs).unwrap(), export(&windows_specs).unwrap());
        assert_eq!(specs.len(), 2);
        assert_eq!(
            fields(&specs[0]).unwrap(),
            [
                "R1",
                "nested/spec.md",
                "Product / First",
                "ledger",
                "Retain a | character"
            ]
        );
        assert_eq!(
            specs[1].source.as_ref().unwrap().section,
            "Product / Second"
        );
        assert!(check(&specs, &specs).unwrap_err().contains("duplicate"));
    }

    #[test]
    fn accept_both_header_languages_and_explain_invalid_headers_in_english() {
        let english = format!("# Export\n{TABLE}");
        let chinese = english.replace("ID | Module | Description", "编号 | 模块 | 功能描述");
        assert_eq!(
            parse_document("spec.md", &english).unwrap(),
            parse_document("spec.md", &chinese).unwrap()
        );
        assert!(parse_document("spec.md", &chinese.replace(MARKER, ""))
            .unwrap_err()
            .contains("missing its qualityprobe:requirements marker"));
        assert_eq!(
            parse_document("spec.md", &english.replace("Module", "Unknown")).unwrap_err(),
            "Export: expected table columns ID | Module | Description"
        );
    }

    #[test]
    fn dense_table_rows_match_full_markdown_with_gaps_and_examples() {
        let text = format!(
            "# API\n## Refunds\n{TABLE}{}",
            (0..500)
                .map(|i| format!("| T{i} | demo | `{i}` \\| 中 |\n"))
                .collect::<String>()
        );
        let parse = |s: &str| parse_document("contract.md", s);
        assert!(table_prefix(&text).is_some());
        let full = format!("{text}\nAfter the table.\n");
        assert!(table_prefix(&full).is_none());
        let expected = parse(&full).unwrap();
        assert_eq!(expected.len(), 501);
        assert_eq!(parse(&text).unwrap(), expected);
        assert_eq!(parse(&text.replace('\n', "\r\n")).unwrap(), expected);
        assert_eq!(parse(text.trim_end()).unwrap(), expected);
        for extra in [
            "| x | missing |",
            "| | m | no ID |",
            "| x | m | extra | cell |",
        ] {
            let bad = format!("{text}{extra}");
            assert!(parse(&bad).is_err());
            assert_eq!(parse(&bad), parse(&format!("{bad}\n\nAfter.")));
        }
        for prefix in ["~~~markdown\n", "<pre>\n", "<script>\n"] {
            let example = format!("{prefix}{text}");
            assert!(table_prefix(&example).is_none());
            assert_eq!(parse(&example), parse(&format!("{prefix}{full}")));
        }
    }

    #[test]
    fn reject_malformed_or_undeclared_requirements() {
        for text in [
            TABLE.to_owned(),
            format!("# Section\n{}", TABLE.replace(MARKER, "")),
            format!("# Section\n{}", TABLE.replace(" | ledger |", " |  |")),
            format!(
                "# Section\n{}",
                TABLE.replace("character |", "character | extra |")
            ),
            format!("# Section\n{MARKER}\n\nmissing table"),
            format!("# Section\n{MARKER}"),
        ] {
            assert!(parse_document("spec.md", &text).is_err(), "{text}");
        }
    }
}
