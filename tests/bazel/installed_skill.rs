use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn coverage(skill: &Path, evidence: &str) -> Output {
    Command::new(skill.join("bin/qualityprobe-cli"))
        .current_dir(skill)
        .args(["coverage", "examples/specs.tsv", evidence])
        .output()
        .unwrap()
}

#[test]
fn archive_runs_outside_the_repository() {
    let temp = std::env::var_os("TEST_TMPDIR").unwrap();
    let root = Path::new(&temp).join("install");
    fs::create_dir(&root).unwrap();
    let unpack = Command::new("tar")
        .args(["-xzf", env!("QUALITYPROBE_ARCHIVE"), "-C"])
        .arg(&root)
        .status()
        .unwrap();
    assert!(unpack.success());
    assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
    let skill = root.join("qualityprobe-cli");
    assert!(skill.join("SKILL.md").is_file());
    assert!(skill.join("LICENSE").is_file());

    let partial = coverage(&skill, "examples/evidence.tsv");
    assert_eq!(partial.status.code(), Some(1));
    let report = String::from_utf8(partial.stdout).unwrap();
    assert_eq!(report.lines().next(), Some("Coverage: 1/2"));
    assert!(report.lines().any(|line| line.starts_with("PASS\tA\t")));
    assert!(report.lines().any(|line| line.starts_with("MISSING\tB\t")));
    assert!(
        report.contains("  pass\tchanging_evidence_order_and_multiplicity_preserves_the_report")
    );

    fs::write(skill.join("run.tsv"), "A\tone\tpass\r\nB\ttwo\tpass\r\n").unwrap();
    let complete = coverage(&skill, "run.tsv");
    assert_eq!(complete.status.code(), Some(0));
    assert!(complete.stdout.starts_with(b"Coverage: 2/2\n"));

    fs::write(
        skill.join("run.tsv"),
        "A\tone\tpass\nB\ttwo\tpass\nB\tthree\tfail\n",
    )
    .unwrap();
    let failed = coverage(&skill, "run.tsv");
    assert_eq!(failed.status.code(), Some(1));
    assert!(String::from_utf8(failed.stdout)
        .unwrap()
        .contains("FAIL\tB\t"));

    fs::write(skill.join("run.tsv"), "").unwrap();
    let empty = coverage(&skill, "run.tsv");
    assert_eq!(empty.status.code(), Some(1));
    assert!(empty.stdout.starts_with(b"Coverage: 0/2\n"));

    for invalid in ["C\tcheck\tpass", "A\tcheck", "A\t\tpass", "A\tcheck\tdone"] {
        fs::write(skill.join("run.tsv"), invalid).unwrap();
        let invalid = coverage(&skill, "run.tsv");
        assert_eq!(invalid.status.code(), Some(2));
        assert!(invalid.stdout.is_empty());
        assert!(!invalid.stderr.is_empty());
    }
}
