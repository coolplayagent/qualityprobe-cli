use crate::domain::Outcome;
use crate::plan::TestCase;
use std::ffi::OsStr;
use std::process::Command;

/// The saved stdout contains the selected test and the libtest counts.
pub struct Execution {
    pub outcome: Outcome,
    pub log: String,
}

pub fn replay(case: &TestCase, log: &str) -> Result<Outcome, String> {
    let (first, stdout) = log.split_once('\n').ok_or("incomplete Bazel log")?;
    let exit: i32 = first
        .strip_prefix("qualityprobe bazel-exit ")
        .ok_or("missing Bazel exit code")?
        .parse()
        .map_err(|_| "invalid Bazel exit code")?;
    let command = format!("test\t{}\t{}\n", case.target(), case.name());
    let stdout = stdout
        .strip_prefix(&command)
        .ok_or("run log is for a different target or named test")?;
    classify(case, Some(exit), stdout).map_err(str::to_owned)
}

pub fn run(executable: &OsStr, case: &TestCase) -> Result<Execution, String> {
    let result = Command::new(executable)
        .args([
            "test",
            "--test_output=all",
            "--test_summary=none",
            "--color=no",
            "--curses=no",
            "--nocache_test_results",
            "--runs_per_test=1",
            "--flaky_test_attempts=1",
            "--test_sharding_strategy=disabled",
            "--test_arg=--format=pretty",
            "--test_arg=--color=never",
            "--test_arg=--exact",
        ])
        .arg(format!("--test_arg={}", case.name()))
        .arg(case.target())
        .output()
        .map_err(|error| format!("could not start {}: {error}", executable.to_string_lossy()))?;
    let stdout = String::from_utf8_lossy(&result.stdout);
    let observed = classify(case, result.status.code(), &stdout).map_err(|reason| {
        format!(
            "{} {}: {reason} (Bazel {})\n{}\n{}",
            case.target(),
            case.name(),
            result.status,
            String::from_utf8_lossy(&result.stderr).trim_end(),
            stdout.trim_end()
        )
    })?;
    if observed == Outcome::Fail {
        eprint!("{stdout}");
    }
    let exit = result.status.code().ok_or("Bazel did not exit normally")?;
    Ok(Execution {
        outcome: observed,
        log: format!(
            "qualityprobe bazel-exit {exit}\ntest\t{}\t{}\n{stdout}",
            case.target(),
            case.name()
        ),
    })
}

// A successful Bazel invocation can select zero tests or only an ignored case.
// Require the named libtest result and its matching run summary.
pub(super) fn classify(
    case: &TestCase,
    exit: Option<i32>,
    stdout: &str,
) -> Result<Outcome, &'static str> {
    let heading = format!("==================== Test output for {}:", case.target());
    let mut log = stdout.lines();
    if !log.any(|line| line == heading) {
        return Err("no test output for the requested target");
    }
    let mut lines = log
        .take_while(|line| *line != "================================================================================")
        .filter(|line| !line.is_empty());
    let count = lines.next().ok_or("no Rust test harness output")?;
    if count == "running 0 tests"
        && exit == Some(0)
        && lines.next().is_some_and(|line| {
            line.starts_with("test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured;")
        })
    {
        return Ok(Outcome::NotFound);
    }
    if count != "running 1 test" {
        return Err("expected exactly one named Rust test");
    }
    let prefix = format!("test {} ... ", case.name());
    let status = lines
        .next()
        .and_then(|line| line.strip_prefix(&prefix))
        .ok_or("named case result missing")?;
    let summary = lines
        .filter_map(|line| line.strip_prefix("test result: "))
        .last()
        .ok_or("Rust test summary missing")?;
    match (exit, status) {
        (Some(0), "ok") if summary.starts_with("ok. 1 passed; 0 failed; 0 ignored;") => {
            Ok(Outcome::Pass)
        }
        (Some(3), "FAILED") if summary.starts_with("FAILED. 0 passed; 1 failed; 0 ignored;") => {
            Ok(Outcome::Fail)
        }
        (Some(0), ignored)
            if (ignored == "ignored" || ignored.starts_with("ignored, "))
                && summary.starts_with("ok. 0 passed; 0 failed; 1 ignored;") =>
        {
            Ok(Outcome::Ignored)
        }
        _ => Err("Rust test result and Bazel exit status do not establish a test outcome"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[qualityprobe::spec("RUN-01", example)]
    fn require_matching_harness_counts_name_and_exit_status() {
        let case = TestCase::new("//:suite", "a::case").unwrap();
        let log = |count: &str, result: &str, summary: &str| {
            format!(
            "==================== Test output for //:suite:\n\nrunning {count}\n{result}\n\ntest result: {summary}; 0 measured; 0 filtered out; finished in 0.00s\n"
        )
        };
        let pass = log(
            "1 test",
            "test a::case ... ok",
            "ok. 1 passed; 0 failed; 0 ignored",
        );
        let fail = log(
            "1 test",
            "test a::case ... FAILED",
            "FAILED. 0 passed; 1 failed; 0 ignored",
        );
        let ignored = log(
            "1 test",
            "test a::case ... ignored, needs device",
            "ok. 0 passed; 0 failed; 1 ignored",
        );
        let absent = log("0 tests", "", "ok. 0 passed; 0 failed; 0 ignored");
        assert_eq!(classify(&case, Some(0), &pass), Ok(Outcome::Pass));
        assert_eq!(classify(&case, Some(3), &fail), Ok(Outcome::Fail));
        assert_eq!(classify(&case, Some(0), &ignored), Ok(Outcome::Ignored));
        assert_eq!(classify(&case, Some(0), &absent), Ok(Outcome::NotFound));
        assert!(classify(&case, Some(1), &pass).is_err());
        assert!(classify(&case, Some(0), &fail).is_err());
        assert!(classify(&case, Some(0), &pass.replace("a::case", "unrelated")).is_err());
        assert!(classify(&case, Some(0), "BUILD OK").is_err());
    }
}
