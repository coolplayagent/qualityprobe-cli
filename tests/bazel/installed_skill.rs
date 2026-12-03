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
    let entrypoint = fs::read_to_string(skill.join("SKILL.md")).unwrap();
    for guide in [
        "agents/design-spec-locator.md",
        "agents/functional-acceptance.md",
    ] {
        assert!(entrypoint.contains(&format!("]({guide})")));
        assert!(skill.join(guide).is_file());
    }
    assert!(skill.join("LICENSE").is_file());
    assert!(!skill.join("examples").exists());
    assert!(!skill.join("bin").exists());
    let project = root.join("consumer");
    fs::create_dir_all(project.join("design")).unwrap();

    let fixture = Path::new("tests/fixtures/coverage");
    fs::copy(
        fixture.join("design/coverage.spec.md"),
        project.join("design/coverage.spec.md"),
    )
    .unwrap();
    fs::copy(fixture.join("native.xml"), project.join("native.xml")).unwrap();
    cli(
        &project,
        &["specs", "export", ".", "--output", ".ai/qualityprobe/specs.tsv"],
        0,
    );
    project
}

fn cli(project: &Path, args: &[&str], expected: i32) -> Output {
    let result = Command::new(
        project
            .parent()
            .unwrap()
            .join("qualityprobe-cli/assets/linux-x86_64/qualityprobe-cli"),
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

#[test]
fn archive_runs_outside_the_repository() {
    let project = install("install");
    let result = cli(
        &project,
        &[
            "verify",
            "--design",
            ".",
            "--junit",
            "native.xml",
            "--revision",
            "fixture-v1",
        ],
        1,
    );
    assert_eq!(
        cli(&project, &["coverage", "--design", "."], 1).stdout,
        result.stdout
    );
    let report = String::from_utf8(result.stdout).unwrap();
    assert!(report.starts_with("Coverage: 1/2\nReach: 1/2\n"));
    assert!(report.contains("PASS\tA\t重复或重排证据应保留完整报告"));
    assert!(report.contains("MISSING\tB\t缺少证据时应列出对应规格"));
    assert!(report.contains("native-0.xml receipt::count"));
}

#[test]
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

#[test]
fn design_export_and_check_detect_drift_and_omitted_documents() {
    let project = install("design");
    let specs = project.join(".ai/qualityprobe/specs.tsv");
    let original = fs::read_to_string(&specs).unwrap();
    let args = ["specs", "check", ".", ".ai/qualityprobe/specs.tsv"];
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

#[test]
fn incomplete_or_stale_import_preserves_previous_run() {
    let project = install("integrity");
    let import = [
        "verify",
        "--design",
        ".",
        "--junit",
        "native.xml",
        "--revision",
        "fixture-v1",
    ];
    cli(&project, &import, 1);
    let pointer = fs::read_to_string(project.join(".ai/qualityprobe/evidence.tsv")).unwrap();
    let xml = fs::read_to_string(project.join("native.xml")).unwrap();
    for (from, to) in [
        ("fixture-v1", "old-build"),
        ("value=\"1\"", "value=\"2\""),
        ("value=\"A\"", "value=\"UNKNOWN\""),
    ] {
        fs::write(project.join("native.xml"), xml.replace(from, to)).unwrap();
        cli(&project, &import, 2);
        assert_eq!(
            fs::read_to_string(project.join(".ai/qualityprobe/evidence.tsv")).unwrap(),
            pointer
        );
    }
    let run = pointer.lines().nth(1).unwrap().split_once('\t').unwrap().0;
    fs::write(project.join(".ai/qualityprobe").join(run).join("native-0.xml"), "").unwrap();
    cli(&project, &["coverage", "--design", "."], 2);
}
