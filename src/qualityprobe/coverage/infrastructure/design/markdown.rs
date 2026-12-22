//! Locate marked tables, preserving the most recent nonempty Markdown heading path.
use super::table::{has_requirements_header, read_table, table_prefix};
use super::MARKER;
use crate::domain::Specification;
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use std::io::{self, Write};
use std::ops::Range;

fn heading_title<'a>(events: &mut impl Iterator<Item = (Event<'a>, Range<usize>)>) -> String {
    let mut title = String::new();
    for (part, _) in events {
        match part {
            Event::End(TagEnd::Heading(_)) => break,
            Event::Text(t) | Event::Code(t) => title.push_str(&t),
            Event::SoftBreak | Event::HardBreak => title.push(' '),
            _ => (),
        }
    }
    title
}

#[derive(Default)]
struct Sections {
    headings: Vec<(HeadingLevel, String)>,
    offset: usize,
    newlines: usize,
}

impl Sections {
    fn path(&self) -> String {
        self.headings
            .iter()
            .map(|(_, title)| title.as_str())
            .collect::<Vec<_>>()
            .join(" / ")
    }

    fn push(&mut self, level: HeadingLevel, title: &str) {
        self.headings.retain(|(prior, _)| *prior < level);
        self.headings.push((level, title.to_owned()));
    }

    /// Exported Wiki pages can contain thousands of empty headings. Scan each byte at most once.
    fn line_at(&mut self, text: &str, offset: usize) -> usize {
        self.newlines += text[self.offset..offset]
            .bytes()
            .filter(|b| *b == b'\n')
            .count();
        self.offset = offset;
        self.newlines + 1
    }
}

pub fn parse_document(doc: &str, text: &str) -> Result<Vec<Specification>, String> {
    // Keep parser offsets and table slices on the same normalized text.
    let normalized = text.contains("\r\n").then(|| text.replace("\r\n", "\n"));
    let text = normalized.as_deref().unwrap_or(text);
    let parsed = table_prefix(text).unwrap_or(text);
    let mut events = Parser::new_ext(parsed, Options::ENABLE_TABLES).into_offset_iter();
    let mut specs = Vec::new();
    let mut sections = Sections::default();
    let mut warnings = io::BufWriter::new(io::stderr());
    let mut marked = false;
    while let Some((event, range)) = events.next() {
        match event {
            Event::End(TagEnd::HtmlBlock) if marked => {}
            Event::Start(Tag::Table(_)) if marked => {
                // The dense-table shortcut parses only the start of the final table.
                let end = if range.end == parsed.len() {
                    text.len()
                } else {
                    range.end
                };
                read_table(doc, &sections.path(), &text[range.start..end], &mut specs)?;
                marked = false;
            }
            _ if marked => {
                return Err("requirements marker must be followed by a Markdown table".into())
            }
            Event::Html(t) if t.trim() == MARKER => marked = true,
            Event::Start(Tag::Table(_)) if has_requirements_header(&text[range.clone()]) => {
                return Err(
                    "requirements table is missing its qualityprobe:requirements marker".into(),
                );
            }
            Event::Start(Tag::Heading { level, .. }) => {
                let title = heading_title(&mut events);
                let title = title.trim();
                if !title.is_empty() && !title.chars().any(char::is_control) {
                    sections.push(level, title);
                    continue;
                }
                let line = sections.line_at(text, range.start);
                let raw = text[range].trim_end_matches('\n');
                if !title.is_empty() {
                    return Err(format!("line {line}: invalid section title {raw:?}"));
                }
                writeln!(
                    warnings,
                    "{doc}:{line}: warning: skipped empty section title {raw:?}"
                )
                .map_err(|e| e.to_string())?;
            }
            _ => (),
        }
    }
    warnings.flush().map_err(|e| e.to_string())?;
    if marked {
        return Err("requirements marker has no table".into());
    }
    Ok(specs)
}
