"""Replay a Go 1.24.6 / GoConvey v1.8.1 capture with timings and stack traces removed."""
import subprocess
import sys
from pathlib import Path
from xml.etree import ElementTree as ET

import pytest

from test_acceptance import design, run, skill_reference


@pytest.mark.spec("GO-01")
def test_go_blocks_and_native_results_match_the_collected_plan(tmp_path):
    fixture = Path(__file__).with_name("data") / "go-convey.jsonl"
    plan = tmp_path / "go-plan.tsv"
    plan.write_text("example.test/pause\tTestPause/暂停沙箱/保留超时\tTIMEOUT\n"
                    "example.test/pause\tTestPause/暂停沙箱/跨 owner\tOWNER\n"
                    "example.test/pause\tTestPause/暂停沙箱/等待环境\tENV\n"
                    "example.test/pause\tTestNative\n", encoding="utf-8")
    report = tmp_path / "result.xml"
    command = [sys.executable, skill_reference("go_test_junit.py"), fixture,
               "--revision", "sample", "--plan", plan, "--out", report]
    subprocess.run(command, check=True)
    suite = ET.parse(report)
    assert suite.find("properties/property[@name='qualityprobe.collected']").get("value") == "4"
    assert len(suite.findall("testcase")) == 4
    assert suite.find("testcase[@name='TestNative']") is not None
    path = design(tmp_path, "TIMEOUT", "OWNER", "ENV")
    live = run(tmp_path, "verify", "--junit", report, "--revision", "sample", "--design", path, code=1)
    assert "Coverage: 1/3\nReach: 2/3" in live
    assert "FAIL\tOWNER" in live and "fail\tnative-0.xml example.test/pause::TestPause/暂停沙箱/跨 owner" in live
    assert "PASS\tTIMEOUT" in live and "MISSING\tENV" in live
    assert run(tmp_path, "coverage", "--design", path, code=1) == live
    # A count-only receipt would silently accept this substitution.
    previous = report.read_bytes()
    plan.write_text(plan.read_text(encoding="utf-8").replace("TestNative", "TestAbsent"), encoding="utf-8")
    failed = subprocess.run(command, capture_output=True)
    assert failed.returncode == 2
    assert b"TestAbsent" in failed.stderr and b"TestNative" in failed.stderr
    assert report.read_bytes() == previous
