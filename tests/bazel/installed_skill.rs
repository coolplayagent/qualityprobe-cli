use pulldown_cmark::{Event, Options, Parser, Tag};
use std::collections::HashSet;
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
        &[
            "specs",
            "export",
            ".",
            "--output",
            ".ai/qualityprobe/specs.tsv",
        ],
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
fn installed_guides_resolve_inside_the_package() {
    let project = install("links");
    let skill = project
        .parent()
        .unwrap()
        .join("qualityprobe-cli")
        .canonicalize()
        .unwrap();
    let mut stack = vec![skill.join("SKILL.md")];
    let mut seen = HashSet::new();
    while let Some(path) = stack.pop() {
        if !seen.insert(path.clone()) || path.extension().is_none_or(|ext| ext != "md") {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        for event in Parser::new_ext(&text, Options::ENABLE_TABLES) {
            let url = match event {
                Event::Start(Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. }) => dest_url,
                _ => continue,
            };
            let file = url.split('#').next().unwrap();
            if file.is_empty() || file.contains("://") || file.starts_with("mailto:") {
                continue;
            }
            let target = path
                .parent()
                .unwrap()
                .join(file)
                .canonicalize()
                .unwrap_or_else(|error| panic!("{} -> {url}: {error}", path.display()));
            assert!(
                target.starts_with(&skill) && target.is_file(),
                "{} -> {url}",
                path.display()
            );
            stack.push(target);
        }
    }
    for required in [
        "agents/design-spec-locator.md",
        "agents/design-constraint-reviewer.md",
        "agents/functional-acceptance.md",
        "agents/implementation-reviewer.md",
        "references/implementation-review.md",
        "references/property-testing.md",
        "references/property-example/refund.spec.md",
        "references/property-example/properties.py",
        "references/property-example/before.py",
        "references/property-example/after.py",
        "agents/source-reviewer.md",
        "references/case-plan.md",
        "references/source-review.md",
        "references/go_test_junit.py",
        "references/bind_junit.py",
    ] {
        assert!(
            seen.contains(&skill.join(required)),
            "unreachable from SKILL.md: {required}"
        );
    }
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
#[cfg(unix)]
fn design_export_checks_resolved_paths_and_only_protects_scanned_files() {
    use std::os::unix::fs::symlink;

    let project = install("export");
    let source = project.join("design/coverage.spec.md");
    let original = fs::read(&source).unwrap();
    symlink(&source, project.join("alias.tsv")).unwrap();
    symlink(project.join("design"), project.join("alias")).unwrap();
    for target in ["alias.tsv", "alias/coverage.spec.md", "design", "alias"] {
        let output = cli(
            &project,
            &["specs", "export", "design", "--output", target],
            2,
        );
        assert!(String::from_utf8_lossy(&output.stderr).contains("overwrite"));
        assert_eq!(fs::read(&source).unwrap(), original);
    }
    assert!(project.join("alias.tsv").is_symlink());
    assert!(project.join("alias").is_symlink());

    let ignored = ".ai/qualityprobe/generated.spec.md";
    fs::write(project.join(ignored), "not a source").unwrap();
    cli(&project, &["specs", "export", ".", "--output", ignored], 0);
    assert_eq!(
        fs::read(project.join(ignored)).unwrap(),
        cli(&project, &["specs", "export", "."], 0).stdout
    );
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
    fs::write(
        project
            .join(".ai/qualityprobe")
            .join(run)
            .join("native-0.xml"),
        "",
    )
    .unwrap();
    cli(&project, &["coverage", "--design", "."], 2);
}

#[test]
fn installed_skill_pins_sources_and_checks_omitted_cases_offline() {
    let project = install("planned");
    let artifacts = project.join(".ai/qualityprobe");
    fs::write(
        artifacts.join("trace.tsv"),
        concat!(
            "source\tanchor\tquote\tdisposition\ttarget\n",
            "design/coverage.spec.md\tL9\t重复或重排证据\tconfirmed\tA\n",
            "design/coverage.spec.md\tL17\t缺少证据时\tconfirmed\tB\n"
        ),
    )
    .unwrap();
    let mut trace = [
        "specs",
        "trace",
        ".",
        ".",
        ".ai/qualityprobe/trace.tsv",
        "--write-lock",
        ".ai/qualityprobe/lock.tsv",
    ];
    cli(&project, &trace, 0);
    cli(&project, &trace, 2);
    trace[5] = "--check-lock";
    cli(&project, &trace, 0);
    let path = project.join("design/coverage.spec.md");
    let updated = fs::read_to_string(&path).unwrap() + "\nNew source text.\n";
    fs::write(path, updated).unwrap();
    let diagnostic = cli(&project, &trace, 2);
    assert!(String::from_utf8_lossy(&diagnostic.stderr).contains("design/coverage.spec.md"));

    let plan = ".ai/qualityprobe/plan.tsv";
    let verify = [
        "verify",
        "--design",
        ".",
        "--junit",
        "native.xml",
        "--revision",
        "fixture-v1",
    ];
    cli(&project, &verify, 1);
    cli(
        &project,
        &[
            "cases",
            "export",
            ".ai/qualityprobe/evidence.tsv",
            "--output",
            plan,
        ],
        0,
    );
    let tsv = fs::read_to_string(project.join(plan)).unwrap();
    assert_eq!(
        tsv,
        "spec_id\trunner\tclassname\tname\nA\tjunit\treceipt\tcount\n"
    );
    fs::write(project.join(plan), tsv + "A\tjunit\treceipt\tretry\n").unwrap();
    let mut guarded = verify.to_vec();
    guarded.extend(["--case-plan", plan, "--problems-only"]);
    let live = cli(&project, &guarded, 1).stdout;
    assert_eq!(
        cli(
            &project,
            &["coverage", "--design", ".", "--problems-only"],
            1
        )
        .stdout,
        live
    );
    let report = String::from_utf8(live).unwrap();
    assert!(report.starts_with("Coverage: 0/2\nReach: 1/2\n"));
    assert!(report.contains("Required bindings present: 1/2"));
    assert!(report.contains("absent\tjunit\treceipt\tretry"));
    let inspect = cli(
        &project,
        &[
            "inspect",
            ".",
            ".",
            "--revision",
            "fixture-v1",
            "--case-plan",
            plan,
            "--require-decisions",
            "--problems-only",
        ],
        1,
    );
    assert!(String::from_utf8_lossy(&inspect.stdout).ends_with(&report));
}

#[test]
fn help_respects_command_boundaries_and_lists_both_replay_forms() {
    let project = install("help");
    let help = String::from_utf8(cli(&project, &["--help"], 0).stdout).unwrap();
    let forms: Vec<_> = help
        .lines()
        .filter(|line| line.starts_with("qualityprobe-cli coverage "))
        .collect();
    assert_eq!(forms.len(), 2);
    for flag in ["-h", "--help"] {
        let replay = cli(&project, &["coverage", flag], 0);
        assert_eq!(replay.stdout, format!("{}\n", forms.join("\n")).as_bytes());
        let export = cli(&project, &["specs", "export", flag], 0);
        assert_eq!(
            export.stdout,
            b"qualityprobe-cli specs export DESIGN [--output FILE]\n"
        );
        cli(&project, &["specs export", flag], 2);
        cli(&project, &["cases", "check", flag], 2);
    }
}
