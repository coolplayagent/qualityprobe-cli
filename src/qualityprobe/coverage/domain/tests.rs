use super::plan::{CasePlan, Reconciliation};
use super::*;

fn spec(id: &str) -> Specification {
    Specification {
        id: id.into(),
        expectation: format!("Check {id}"),
        source: Some(Source {
            document: "design.spec.md".into(),
            section: "Acceptance".into(),
            module: "example".into(),
        }),
    }
}

#[test]
fn property_details_are_ordered_without_creating_assertions() {
    let mut run = Assessment::new(vec![spec("A")]).unwrap();
    for name in ["test_z", "test_a"] {
        run.record("A", name.into(), Outcome::Pass).unwrap();
        run.record_property(
            "A",
            Property {
                name: name.into(),
                checked: 100,
                unchecked: 0,
                first_unchecked: None,
                examples: Vec::new(),
                counterexamples: Vec::new(),
                rechecked: Vec::new(),
            },
        )
        .unwrap();
    }
    let report = run.finish();
    let entry = &report.entries[0];
    assert_eq!(entry.properties[0].name, "test_a");
    assert_eq!(entry.properties[1].name, "test_z");
    assert_eq!(entry.assertions.len(), 2);
    assert_eq!(report.totals().covered, 1);
    assert_eq!(report.totals().reached, 1);
}

#[test]
fn failure_survives_incomplete_evidence_and_absent_obligations() {
    let mut required = CasePlan::default();
    for id in ["A", "B"] {
        required.require(id, "junit", "billing", "refund").unwrap();
    }
    let mut exported = CasePlan::default();
    let mut cases = Reconciliation::new(Some(required), Some(&mut exported));
    let mut run = Assessment::new(vec![spec("A"), spec("B"), spec("C-Q")]).unwrap();
    for (id, outcome) in [
        ("A", Outcome::Pass),
        ("B", Outcome::Error),
        ("B", Outcome::Fail),
    ] {
        cases.observe(id, "junit", "", "billing::refund");
        run.record(id, "billing::refund".into(), outcome).unwrap();
    }
    let mut report = run.finish();
    cases.finish(&mut report);

    // The same display label cannot discharge a different class/name pair.
    assert_eq!(report.required_bindings, Some((0, 2)));
    assert_eq!(exported.bindings().len(), 4);
    assert!(exported.bindings().contains("A\tjunit\tbilling\trefund"));
    assert!(exported.bindings().contains("A\tjunit\t\tbilling::refund"));
    assert_eq!(report.entries[0].status(), Status::Missing);
    assert_eq!(report.entries[1].status(), Status::Fail);
    assert_eq!(
        report.totals(),
        Totals {
            confirmed: 2,
            covered: 0,
            reached: 2
        }
    );
}

#[test]
fn exact_identity_wins_before_pending_suffixes_are_paired() {
    let before = [spec("A"), spec("A-Q"), spec("B"), spec("C-Q")];
    let after = [spec("C"), spec("B-Q"), spec("A-Q")];
    let changes = changes::compare(&before, &after);
    let decisions: Vec<_> = changes
        .iter()
        .map(|change| (change.id(), change.kind, change.needs_decision()))
        .collect();
    assert_eq!(
        decisions,
        [
            ("A", "REMOVED", true),
            ("B-Q", "TO_PENDING", true),
            ("C", "CONFIRMED", false),
        ]
    );
}
