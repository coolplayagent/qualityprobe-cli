use super::application::assess;
use super::domain::{Evidence, Outcome, Specification, Status};
use proptest::prelude::*;

fn specs(ids: &[&str]) -> Vec<Specification> {
    ids.iter()
        .map(|id| Specification {
            id: id.to_string(),
            expectation: format!("Check {id}"),
            source: None,
        })
        .collect()
}

fn record(id: &str, assertion: &str, passed: bool) -> Evidence {
    Evidence {
        spec_id: id.into(),
        assertion: assertion.into(),
        outcome: if passed { Outcome::Pass } else { Outcome::Fail },
    }
}

#[test]
fn missing_and_conflicting_evidence_are_visible() {
    let evidence = vec![
        record("A", "a1", true),
        record("A", "a1", false),
        record("C", "c1", true),
    ];
    let report = assess(specs(&["C", "B", "A"]), evidence).unwrap();
    assert_eq!(report.covered(), 1);
    let states: Vec<_> = report
        .entries
        .iter()
        .map(|entry| (entry.spec.id.as_str(), entry.status()))
        .collect();
    assert_eq!(
        states,
        [
            ("C", Status::Pass),
            ("B", Status::Missing),
            ("A", Status::Fail)
        ]
    );
    assert_eq!(report.entries[2].assertions.len(), 2);
}

#[test]
fn reject_ambiguous_or_unbound_evidence() {
    assert!(assess(vec![], vec![]).is_err());
    assert!(assess(specs(&["A", "A"]), vec![]).is_err());
    assert!(assess(specs(&["A"]), vec![record("B", "a1", true)]).is_err());
}

proptest! {
    #[test]
    fn changing_evidence_order_and_multiplicity_preserves_the_report(
        ids in prop::collection::btree_set("[A-Z]{1,3}", 1..10),
        selections in prop::collection::vec((any::<usize>(), 0u8..6, any::<bool>(), any::<u16>()), 0..60)
    ) {
        let ids: Vec<_> = ids.iter().map(String::as_str).collect();
        let original: Vec<_> = selections.iter().map(|(i, name, pass, _)|
            record(ids[i % ids.len()], &format!("assert-{name}"), *pass)).collect();
        let expected = assess(specs(&ids), original.clone()).unwrap();
        let mut reordered: Vec<_> = selections.iter().zip(original).collect();
        reordered.sort_by_key(|(selection, _)| selection.3);
        let repeated = reordered.into_iter().flat_map(|(_, evidence)| [evidence.clone(), evidence]).collect();
        prop_assert_eq!(assess(specs(&ids), repeated).unwrap(), expected);
    }
}

#[qualityprobe::spec("RUN-02", example)]
fn verification_checks_all_bindings_and_runs_a_shared_test_once() {
    use super::audit::verify;
    use super::infrastructure::bazel::Execution;
    use super::plan::{Binding, Method, TestCase};
    let binding = |id: &str, name: &str| Binding {
        spec_id: id.into(),
        method: Method::Example,
        case: TestCase::new("//:tests", name).unwrap(),
    };
    let mut executed = Vec::new();
    let report = verify(
        specs(&["A", "B", "C", "D"]),
        vec![
            binding("A", "good"),
            binding("B", "good"),
            binding("B", "skip"),
            binding("C", "bad"),
        ],
        None,
        |case| {
            executed.push(case.name().to_owned());
            Ok(Execution {
                log: String::new(),
                outcome: match case.name() {
                    "good" => Outcome::Pass,
                    "skip" => Outcome::Ignored,
                    _ => Outcome::Fail,
                },
            })
        },
    )
    .unwrap();
    assert_eq!(executed, ["good", "skip", "bad"]);
    assert_eq!(report.covered(), 1);
    assert_eq!(
        report
            .entries
            .iter()
            .map(|e| e.status())
            .collect::<Vec<_>>(),
        [Status::Pass, Status::Missing, Status::Fail, Status::Missing]
    );
    assert!(verify(
        specs(&["A"]),
        vec![binding("A", "valid"), binding("UNKNOWN", "invalid")],
        None,
        |_| panic!("running before the entire plan is validated")
    )
    .is_err());
}
