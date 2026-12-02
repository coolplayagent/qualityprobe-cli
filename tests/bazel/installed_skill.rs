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
    assert!(!skill.join("examples").exists());
    let project = root.join("consumer");
    fs::create_dir_all(project.join("design")).unwrap();
    fs::create_dir_all(project.join("src")).unwrap();
    fs::create_dir_all(project.join(".ai/logs")).unwrap();
    let fixture = Path::new("tests/fixtures/coverage");
    fs::copy(
        fixture.join("design/coverage.spec.md"),
        project.join("design/coverage.spec.md"),
    )
    .unwrap();
    for name in ["evidence.tsv", "logs/0001.log"] {
        fs::copy(fixture.join(name), project.join(".ai").join(name)).unwrap();
    }
    // The consumer declares its test with the attribute the CLI scans for.
    fs::write(
        project.join("src/lib.rs"),
        "#[qualityprobe::spec(\"A\", property)]\nfn keeps_report() {}\n",
    )
    .unwrap();
    cli(
        &project,
        &["specs", "export", ".", "--output", ".ai/specs.tsv"],
        0,
    );
    project
}

fn cli(project: &Path, args: &[&str], expected: i32) -> Output {
    let result = Command::new(
        project
            .parent()
            .unwrap()
            .join("qualityprobe-cli/bin/qualityprobe-cli"),
    )
    .current_dir(project)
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

#[qualityprobe::spec("DIST-01", integration, target = "//:installed_skill_test")]
fn archive_runs_outside_the_repository() {
    let project = install("install");
    let result = cli(&project, &["coverage", "--design", "."], 1);
    let report = String::from_utf8(result.stdout).unwrap();
    assert_eq!(report.lines().next(), Some("Coverage: 1/2"));
    assert!(report.contains("PASS\tA\t重复或重排证据应保留完整报告"));
    assert!(report.contains("MISSING\tB\t缺少证据时应列出对应规格"));
    assert!(
        report.contains("design/coverage.spec.md § 规格覆盖验收 / 1 证据计数\tmodule: coverage")
    );
    assert!(report.contains("pass\tproperty //src/qualityprobe/coverage:coverage_tests tests::changing_evidence_order_and_multiplicity_preserves_the_report [logs/0001.log]"));
    assert!(
        report.contains("unrecorded\tintegration //:installed_skill_test archive_runs_outside_the_repository")
    );
}

#[qualityprobe::spec("AUD-01", integration, target = "//:installed_skill_test")]
fn coverage_checks_archived_evidence_against_the_plan_design_and_log() {
    let project = install("evidence");
    let path = project.join(".ai/evidence.tsv");
    let original = fs::read_to_string(&path).unwrap();
    let args = ["coverage", "--design", "."];
    for (from, to) in [
        ("\tpass\t", "\tfail\t"),
        ("\tcoverage\t", "\tfake\t"),
        ("\tproperty\t", "\texample\t"),
        ("logs/0001.log", "logs/absent.log"),
        ("tests::changing_evidence", "tests::another_case"),
    ] {
        fs::write(&path, original.replace(from, to)).unwrap();
        cli(&project, &args, 2);
    }
    fs::write(&path, &original).unwrap();
    // Evidence that names a test the log does not contain is rejected.
    fs::write(&path, original.replace(
        "tests::changing_evidence_order_and_multiplicity_preserves_the_report\tpass",
        "tests::changing_evidence_order_and_multiplicity_preserves_the_report\tfail",
    ))
    .unwrap();
    cli(&project, &args, 2);
    fs::write(&path, &original).unwrap();
    let report = String::from_utf8(cli(&project, &args, 1).stdout).unwrap();
    assert!(report.starts_with("Coverage: 1/2\n"));
    assert!(report.contains("PASS\tA\t"));
    assert!(report.contains("MISSING\tB\t"));
}

#[qualityprobe::spec("COV-03", integration, target = "//:installed_skill_test")]
fn legacy_coverage_handles_complete_failed_empty_and_invalid_runs() {
    let project = install("legacy");
    let args = ["coverage", "specs.tsv", "run.tsv"];
    fs::write(project.join("specs.tsv"), "A\tFirst\r\nB\tSecond\r\n").unwrap();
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
        fs::write(project.join("run.tsv"), evidence).unwrap();
        let report = String::from_utf8(cli(&project, &args, code).stdout).unwrap();
        assert!(report.starts_with(&format!("Coverage: {count}\n")));
        assert!(report.contains(status));
    }
    for invalid in ["C\tcheck\tpass", "A\tcheck", "A\t\tpass", "A\tcheck\tdone"] {
        fs::write(project.join("run.tsv"), invalid).unwrap();
        cli(&project, &args, 2);
    }
    for specs in ["", "A\tFirst\nA\tSecond\n", "A\ttext\rhidden text\n"] {
        fs::write(project.join("specs.tsv"), specs).unwrap();
        fs::write(project.join("run.tsv"), "A\tone\tpass").unwrap();
        cli(&project, &args, 2);
    }
}

#[qualityprobe::spec("SPEC-02", integration, target = "//:installed_skill_test")]
fn design_export_and_check_detect_drift_and_omitted_documents() {
    let project = install("design");
    let specs = project.join(".ai/specs.tsv");
    let original = fs::read_to_string(&specs).unwrap();
    let args = ["specs", "check", ".", ".ai/specs.tsv"];
    let generated = cli(&project, &["specs", "export", "."], 0);
    assert_eq!(generated.stdout, original.as_bytes());
    cli(&project, &args, 0);
    for (from, to) in [
        ("design/coverage.spec.md", "other.md"),
        ("1 证据计数", "9 新章节"),
        ("\tcoverage\t", "\tfake\t"),
        ("应保留完整报告", "应生成空报告"),
        ("\nA\t", "\nEXTRA\t"),
    ] {
        fs::write(&specs, original.replace(from, to)).unwrap();
        cli(&project, &args, 2);
        cli(&project, &["coverage", "--design", "."], 2);
    }
    fs::write(&specs, &original).unwrap();
    let doc = fs::read_to_string(project.join("design/coverage.spec.md")).unwrap();
    fs::write(
        project.join("design/extra.spec.md"),
        doc.replace("| A |", "| C |").replace("| B |", "| D |"),
    )
    .unwrap();
    let errors = String::from_utf8(cli(&project, &args, 2).stderr).unwrap();
    assert!(errors.contains("C: missing") && errors.contains("D: missing"));
}

#[qualityprobe::spec("WORK-01", integration, target = "//:installed_skill_test")]
fn project_run_publishes_evidence_and_preserves_completed_history() {
    let project = install("project-run");
    let evidence = project.join(".ai/evidence.tsv");
    fs::remove_file(&evidence).unwrap();
    fs::remove_file(project.join("src/lib.rs")).unwrap();
    // A consumer without the attribute has nothing to run; the CLI refuses
    // rather than reporting an empty plan as complete.
    let errors = String::from_utf8(cli(&project, &["verify", "--design", "."], 2).stderr).unwrap();
    assert!(errors.contains("no #[qualityprobe::spec"), "{errors}");
    fs::write(
        project.join("src/lib.rs"),
        "#[qualityprobe::spec(\"A\", property)]\nfn keeps_report() {}\n",
    )
    .unwrap();
    // With a binding but no Bazel workspace the run cannot start, and no
    // evidence is published.
    let args = ["verify", "--design", "."];
    let stderr = String::from_utf8(cli(&project, &args, 2).stderr).unwrap();
    assert!(stderr.contains("could not start"), "{stderr}");
    assert!(!evidence.exists());
}

#[qualityprobe::spec("COV-02", integration, target = "//:installed_skill_test")]
fn discovery_rejects_unknown_spec_ids_and_malformed_attributes() {
    let project = install("discover");
    let write = |text: &str| fs::write(project.join("src/lib.rs"), text).unwrap();
    // Discovery validates the attribute syntax and the spec IDs before
    // anything runs, so a broken consumer never reaches Bazel.
    write("#[qualityprobe::spec(\"UNKNOWN\", property)]\nfn x() {}\n");
    let stderr = String::from_utf8(cli(&project, &["verify", "--design", "."], 2).stderr).unwrap();
    assert!(stderr.contains("unknown specification"), "{stderr}");
    write("#[qualityprobe::spec(\"A\", bogus)]\nfn x() {}\n");
    cli(&project, &["verify", "--design", "."], 2);
    write("#[qualityprobe::spec(\"A\", property)]\nstruct NotATest;\n");
    cli(&project, &["verify", "--design", "."], 2);
}
