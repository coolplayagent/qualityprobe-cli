//! Extract declared requirements from their authoritative Markdown documents.
use crate::domain::{Source, Specification};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use std::collections::BTreeMap;
use std::fs;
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
        output.push_str(&fields(spec)?.join("\t"));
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
        specs.extend(parse_document(&name, &text).map_err(|e| format!("{name}: {e}"))?);
    }
    if specs.is_empty() {
        return Err(format!(
            "{}: no declared requirement tables",
            root.display()
        ));
    }
    index(&specs)?;
    Ok(specs)
}

fn index(specs: &[Specification]) -> Result<BTreeMap<&str, &Specification>, String> {
    let mut by_id = BTreeMap::new();
    for s in specs {
        if let Some(other) = by_id.insert(s.id.as_str(), s) {
            return Err(format!(
                "duplicate specification ID '{}' in {:?} and {:?}",
                s.id, other.source, s.source
            ));
        }
    }
    Ok(by_id)
}

pub fn check(expected: &[Specification], actual: &[Specification]) -> Result<(), String> {
    let expected = index(expected)?;
    let actual = index(actual)?;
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
fn cells(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut chars = line
        .trim()
        .strip_prefix('|')
        .unwrap_or(line.trim())
        .chars()
        .peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                chars.next();
                field.push('|');
            }
            '|' => {
                fields.push(field.trim().to_owned());
                field.clear();
            }
            _ => field.push(c),
        }
    }
    if !field.is_empty() || !line.trim_end().ends_with('|') {
        fields.push(field.trim().to_owned());
    }
    fields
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
    let mut lines = table.lines();
    let header = cells(lines.next().unwrap_or_default());
    if header != ["编号", "模块", "功能描述"] && header != ["ID", "Module", "Description"] {
        return Err(format!(
            "{section}: expected table columns 编号 | 模块 | 功能描述"
        ));
    }
    lines.next(); // Markdown separator, recognized by the GFM parser.
    let before = specs.len();
    for line in lines {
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
    let mut events = Parser::new_ext(text, Options::ENABLE_TABLES).into_offset_iter();
    let mut marked = false;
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
                    read_table(doc, &section, &text[range], &mut specs)?;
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
                        let line = text[..range.start].bytes().filter(|b| *b == b'\n').count() + 1;
                        let raw = text[range].trim_end_matches('\n');
                        if title.is_empty() {
                            eprintln!("{doc}:{line}: warning: skipped empty section title {raw:?}");
                            continue;
                        }
                        return Err(format!("line {line}: invalid section title {raw:?}"));
                    }
                    headings.retain(|(prior, _)| *prior < level as usize);
                    headings.push((level as usize, title.to_owned()));
                }
                Event::Html(t) if t.trim() == MARKER => marked = true,
                Event::Start(Tag::Table(_)) => {
                    let header = cells(text[range].lines().next().unwrap_or_default());
                    if header == ["编号", "模块", "功能描述"]
                        || header == ["ID", "Module", "Description"]
                    {
                        return Err(
                            "requirements table is missing its qualityprobe:requirements marker"
                                .into(),
                        );
                    }
                }
                _ => (),
            }
        }
    }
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
    fn reject_malformed_or_undeclared_requirements() {
        for text in [
            TABLE.to_owned(),
            format!("# Section\n{}", TABLE.replace(MARKER, "")),
            format!("# Section\n{}", TABLE.replace("Module", "Unknown")),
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
