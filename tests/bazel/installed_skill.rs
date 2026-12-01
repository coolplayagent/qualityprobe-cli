use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn install(name: &str) -> PathBuf {
    let root = Path::new(&std::env::var_os("TEST_TMPDIR").unwrap()).join(name);
    fs::create_dir(&root).unwrap();
    let status = Command::new("tar")
        .args(["-xzf", env!("QUALITYPROBE_ARCHIVE"), "-C"])
        .arg(&root)
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
    let skill = root.join("qualityprobe-cli");
    assert!(skill.join("SKILL.md").is_file());
    assert!(skill.join("LICENSE").is_file());
    skill
}

fn cli(skill: &Path, args: &[&str], expected: i32) -> Output {
    let result = Command::new(skill.join("bin/qualityprobe-cli"))
        .current_dir(skill)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        result.status.code(),
        Some(expected),
        "{args:?}\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    if expected == 2 {
        assert!(!result.stderr.is_empty());
        assert!(result.stdout.is_empty());
    }
    result
}

#[test]
fn archive_runs_outside_the_repository() {
    let skill = install("install");
    let result = cli(
        &skill,
        &["coverage", "examples/specs.tsv", "examples/evidence.tsv"],
        1,
    );
    let report = String::from_utf8(result.stdout).unwrap();
    assert_eq!(report.lines().next(), Some("Coverage: 1/2"));
    assert!(report.contains("PASS\tA\t重复或重排证据应保留完整报告"));
    assert!(report.contains("MISSING\tB\t缺少证据时应列出对应规格"));
    assert!(
        report.contains("design/coverage.spec.md § 规格覆盖验收 / 1 证据计数\tmodule: coverage")
    );
    assert!(report.contains("pass\tproperty //src/qualityprobe/coverage:coverage_tests tests::changing_evidence_order_and_multiplicity_preserves_the_report [logs/0001.log]"));
    assert!(report.contains(
        "unrecorded\tintegration //:installed_skill_test archive_runs_outside_the_repository"
    ));
}

#[test]
fn legacy_coverage_handles_complete_failed_empty_and_invalid_runs() {
    let skill = install("legacy");
    let args = ["coverage", "specs.tsv", "run.tsv"];
    fs::write(skill.join("specs.tsv"), "A\tFirst\r\nB\tSecond\r\n").unwrap();
    for (evidence, code, count, status) in [
        ("A\tone\tpass\r\nB\ttwo\tpass\r\n", 0, "2/2", "PASS\tB"),
        (
            "B\ttwo\tfail\nA\tone\tpass\nB\ttwo\tpass\n",
            1,
            "1/2",
            "FAIL\tB",
        ),
        ("", 1, "0/2", "MISSING\tA"),
    ] {
        fs::write(skill.join("run.tsv"), evidence).unwrap();
        let report = String::from_utf8(cli(&skill, &args, code).stdout).unwrap();
        assert!(report.starts_with(&format!("Coverage: {count}\n")));
        assert!(report.contains(status));
    }
    for invalid in ["C\tcheck\tpass", "A\tcheck", "A\t\tpass", "A\tcheck\tdone"] {
        fs::write(skill.join("run.tsv"), invalid).unwrap();
        cli(&skill, &args, 2);
    }
    for specs in ["", "A\tFirst\nA\tSecond\n", "A\ttext\rhidden text\n"] {
        fs::write(skill.join("specs.tsv"), specs).unwrap();
        fs::write(skill.join("run.tsv"), "A\tone\tpass").unwrap();
        cli(&skill, &args, 2);
    }
}

#[test]
fn design_export_and_check_detect_drift_and_omitted_documents() {
    let skill = install("design");
    let specs = skill.join("examples/specs.tsv");
    let original = fs::read_to_string(&specs).unwrap();
    let args = ["specs", "check", "examples", "examples/specs.tsv"];
    let generated = cli(&skill, &["specs", "export", "examples"], 0);
    assert_eq!(generated.stdout, original.as_bytes());
    cli(&skill, &args, 0);
    for (from, to) in [
        ("design/coverage.spec.md", "other.md"),
        ("1 证据计数", "9 新章节"),
        ("\tcoverage\t", "\tfake\t"),
        ("应保留完整报告", "应生成空报告"),
        ("\nA\t", "\nEXTRA\t"),
    ] {
        fs::write(&specs, original.replace(from, to)).unwrap();
        cli(&skill, &args, 2);
        cli(
            &skill,
            &["coverage", "examples/specs.tsv", "examples/evidence.tsv"],
            2,
        );
    }
    fs::write(&specs, &original).unwrap();
    let doc = fs::read_to_string(skill.join("examples/design/coverage.spec.md")).unwrap();
    fs::write(
        skill.join("examples/design/extra.spec.md"),
        doc.replace("| A |", "| C |").replace("| B |", "| D |"),
    )
    .unwrap();
    let errors = String::from_utf8(cli(&skill, &args, 2).stderr).unwrap();
    assert!(errors.contains("C: missing") && errors.contains("D: missing"));
}

#[test]
fn coverage_checks_archived_evidence_against_the_plan_design_and_log() {
    let skill = install("evidence");
    let path = skill.join("examples/evidence.tsv");
    let original = fs::read_to_string(&path).unwrap();
    let args = ["coverage", "examples/specs.tsv", "examples/evidence.tsv"];
    for (from, to) in [
        ("\tpass\t", "\tfail\t"),
        ("\tcoverage\t", "\tfake\t"),
        ("\tproperty\t", "\texample\t"),
        ("logs/0001.log", "logs/absent.log"),
        ("tests::changing_evidence", "tests::another_case"),
    ] {
        fs::write(&path, original.replace(from, to)).unwrap();
        cli(&skill, &args, 2);
    }
    fs::write(&path, &original).unwrap();
    let plan = skill.join("examples/plan.tsv");
    let text = fs::read_to_string(&plan).unwrap();
    fs::write(&plan, format!("{text}A\texample\t//:suite\tmissing_case\n")).unwrap();
    let report = String::from_utf8(cli(&skill, &args, 1).stdout).unwrap();
    assert!(report.starts_with("Coverage: 0/2\n"));
    assert!(report.contains("unrecorded\texample //:suite missing_case"));
    fs::write(&plan, text.lines().next().unwrap()).unwrap();
    cli(&skill, &args, 2);
}
