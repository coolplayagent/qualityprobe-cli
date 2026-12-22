use super::table::table_prefix;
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
fn reordered_rows_are_valid_and_diagnostics_follow_id_order() {
    let row = |id: &str| from_fields([id, "doc", "section", "module", "description"]);
    let expected = [row("Z"), row("A"), row("M")];
    assert_eq!(check_rows(&expected, expected.iter().rev()), Ok(()));
    let mut modified = row("M");
    modified.expectation = "changed".into();
    let actual = [row("Y"), modified, row("B")];
    assert_eq!(
        check(&expected, &actual).unwrap_err(),
        concat!(
            "A: missing from specs.tsv\n",
            "M: description: design=\"description\", TSV=\"changed\"\n",
            "Z: missing from specs.tsv\n",
            "B: not declared in design\n",
            "Y: not declared in design"
        )
    );
    assert!(check(&expected, &[row("M"), row("M")])
        .unwrap_err()
        .contains("duplicate"));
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
