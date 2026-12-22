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
    assert_eq!(report.totals().covered, 1);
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

// An independent model uses integer identities and set operations. In particular,
// seeing a skipped binding discharges its receipt but never establishes reach.
proptest! {
    #[test]
    fn reconcile_required_cases_against_a_set_model(
        required in prop::collection::btree_set((0usize..3, 0usize..6), 1..12),
        observed in prop::collection::vec((0usize..3, 0usize..6, 0usize..4), 0..32),
    ) {
        use super::domain::plan::{CasePlan, Reconciliation};
        use super::infrastructure::plan;
        use std::collections::BTreeSet;
        let ids = ["A", "B", "C"];
        // Include distinct raw identities with the same display label.
        let cases = [
            ("pytest", "", "x::y"), ("junit", "", "x::y"), ("junit", "x", "y"),
            ("junit", "x::y", "z"), ("junit", "x", "y::z"), ("junit", "", " y "),
        ];
        let format_case = |key: usize| {
            let (runner, class, name) = cases[key];
            format!("{runner}\t{class}\t{name}")
        };
        let row = |&(i, key): &(usize, usize)| format!("{}\t{}", ids[i], format_case(key));
        let specs = specs(&ids);
        let source = format!("spec_id\trunner\tclassname\tname\n{}\n",
            required.iter().map(row).collect::<Vec<_>>().join("\n"));
        let plan = plan::parse("plan.tsv".as_ref(), &source, &specs).unwrap();
        let mut exported = CasePlan::default();
        let mut check = Reconciliation::new(Some(plan), Some(&mut exported));
        let mut evidence = Vec::new();
        for &(i, key, kind) in &observed {
            let (runner, class, name) = cases[key];
            check.observe(ids[i], runner, class, name);
            evidence.push(Evidence {
                spec_id: ids[i].into(), assertion: format_case(key),
                outcome: [Outcome::Pass, Outcome::Fail, Outcome::Ignored, Outcome::Error][kind],
            });
        }
        let mut report = assess(specs, evidence).unwrap();
        check.finish(&mut report);
        let seen: BTreeSet<_> = observed.iter().map(|&(i, key, _)| (i, key)).collect();
        prop_assert_eq!(report.required_bindings, Some((required.intersection(&seen).count(), required.len())));
        let exported = plan::export(&exported).unwrap();
        prop_assert_eq!(exported.lines().skip(1).map(String::from).collect::<BTreeSet<_>>(),
            required.union(&seen).map(row).collect());
        let mut passes = 0;
        let mut reached = 0;
        for (i, entry) in report.entries.iter().enumerate() {
            let missing: BTreeSet<_> = required.difference(&seen)
                .filter(|&&(id, _)| id == i).map(|&(_, key)| format_case(key)).collect();
            prop_assert_eq!(entry.absent.as_slice(), missing.iter().cloned().collect::<Vec<_>>());
            let outcomes: BTreeSet<_> = observed.iter().filter(|&&(id, _, _)| id == i)
                .map(|&(_, _, kind)| kind).collect();
            let expected = if outcomes.contains(&1) {
                Status::Fail
            } else if missing.is_empty() && outcomes == BTreeSet::from([0]) {
                Status::Pass
            } else {
                Status::Missing
            };
            prop_assert_eq!(entry.status(), expected);
            passes += usize::from(expected == Status::Pass);
            reached += usize::from(outcomes.iter().any(|kind| *kind < 2));
        }
        let totals = report.totals();
        prop_assert_eq!((totals.confirmed, totals.covered, totals.reached), (3, passes, reached));
        prop_assert_eq!(totals.complete(), passes == 3);
    }
}
