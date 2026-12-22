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
