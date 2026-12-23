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

#[test]
fn property_evidence_follows_shared_bindings_only_in_collector_reports() {
    let cases = r#"<testcase name="test_cap"><properties>
        <property name="spec_id" value="B"/>
        <property name="spec_id" value="A"/>
        <property name="qualityprobe.property" value="3" unchecked="1" first_unchecked="n=99"/>
        <property name="qualityprobe.example" value="limit" status="fail" input="n=100"/>
        <property name="qualityprobe.counterexample" value="n=100" assertion="100 != 99"
                  arguments="{&quot;n&quot;:100}"/>
        </properties><failure/></testcase><testcase name="unrelated"/>"#;
    let report = review("pytest.xml", cases).unwrap();
    for entry in report.entries {
        assert_eq!(entry.assertions.len(), 1);
        assert_eq!(entry.properties.len(), 1);
        let prop = &entry.properties[0];
        assert_eq!(prop.name, "test_cap");
        assert_eq!((prop.checked, prop.unchecked), (3, 1));
        assert_eq!(prop.first_unchecked.as_deref(), Some("n=99"));
        assert_eq!(prop.examples[0].label, "limit");
        assert_eq!(prop.counterexamples[0].input, "n=100");
        assert_eq!(
            prop.counterexamples[0].arguments.as_deref(),
            Some(r#"{"n":100}"#)
        );
    }
    let native = review("native-0.xml", cases).unwrap();
    assert!(native.entries.iter().all(|e| e.properties.is_empty()));
}

#[test]
fn optional_property_evidence_must_agree_with_the_verdict() {
    let cases = r#"<testcase name="one"><properties>
            <property name="spec_id" value="A"/>
            <!-- details -->
        </properties></testcase><testcase name="other"/>"#;
    let summary = r#"<property name="qualityprobe.property" value="1" unchecked="0"/>"#;
    let example =
        r#"<property name="qualityprobe.example" status="pass" value="min" input="n=1"/>"#;
    let old = review("pytest.xml", cases).unwrap();
    assert!(old.entries[0].properties.is_empty());
    let read = |details: &str| review("pytest.xml", &cases.replace("<!-- details -->", details));
    assert!(read(&format!("{summary}{example}")).is_ok());
    for invalid in [
        example.to_string(),
        summary.replace("value=\"1\"", "value=\"0\""),
        summary.replace("unchecked=\"0\"", "unchecked=\"1\""),
        summary.replace("unchecked=\"0\"", "unchecked=\"-1\""),
        format!("{summary}{summary}"),
        format!("{summary}{example}{example}"),
        format!("{summary}{}", example.replace("pass", "missing")),
        format!("{summary}{}", example.replace("pass", "fail")),
        format!("{summary}{}", example.replace("n=1", "n=1&#10;FAIL")),
        format!(
            r#"{summary}<property name="qualityprobe.counterexample" value="x" assertion="y"/>"#
        ),
    ] {
        assert!(read(&invalid).is_err(), "{invalid}");
    }
}

#[test]
fn inherited_receipt_does_not_excuse_a_stale_nested_suite() {
    let tests = r#"<testsuite tests="2" skipped="0">
        <testcase name="unbound"/>
        <testcase name="empty" assertions="0">
            <properties><property name="spec_id" value="A"/></properties>
        </testcase>
    </testsuite>"#;
    let report = review("native-0.xml", tests).unwrap();
    assert_eq!(
        report.entries[0].assertions,
        [("native-0.xml empty".into(), Outcome::Ignored)]
    );
    assert_eq!(report.totals().reached, 0);

    let stale = tests.replacen(
        "<testcase",
        r#"<properties>
        <property name="qualityprobe.revision" value="stale"/>
        <property name="qualityprobe.collected" value="2"/>
    </properties><testcase"#,
        1,
    );
    assert!(review("native-0.xml", &stale)
        .unwrap_err()
        .contains("revision"));
    assert_eq!(
        review("native-0.xml", &stale.replace("stale", "r")).unwrap(),
        report
    );
}
