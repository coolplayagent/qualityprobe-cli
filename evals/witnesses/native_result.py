"""Challenge a CLI build through its public entry point, without inspecting its internals."""
import os
import subprocess

import pytest


DESIGN = """# Payment

<!-- qualityprobe:requirements -->

| ID | Module | Description |
|---|---|---|
| A | payment | Return the correct amount. |
"""


def invoke(root, *args):
    return subprocess.run([os.environ["QUALITYPROBE_TARGET"], *args], cwd=root, capture_output=True,
                          text=True, encoding="utf-8", timeout=15)


@pytest.fixture
def project(tmp_path):
    (tmp_path / "design.md").write_text(DESIGN, encoding="utf-8")
    invoke(tmp_path, "specs", "export", "design.md", "--output", ".ai/qualityprobe/specs.tsv").check_returncode()
    return tmp_path


def verify(project, result, revision="r1"):
    xml = f"""<testsuite tests="1"><properties>
      <property name="qualityprobe.revision" value="{revision}"/>
      <property name="qualityprobe.collected" value="1"/>
    </properties>
    <testcase name="receipt" status="run" result="{result}">
      <properties><property name="spec_id" value="A"/></properties>
    </testcase></testsuite>"""
    (project / "results.xml").write_text(xml, encoding="utf-8")
    return invoke(project, "verify", "--design", "design.md", "--revision", "r1", "--junit", "results.xml")


@pytest.mark.spec("NATIVE-03")
@pytest.mark.parametrize("result", ["skipped", "suppressed", "failed", "unknown"])
def test_ambiguous_result_cannot_be_a_pass(project, result):
    ambiguous = verify(project, result)
    assert ambiguous.returncode == 2 and "result" in ambiguous.stderr, ambiguous
    assert not (project / ".ai/qualityprobe/evidence.tsv").exists()


@pytest.mark.spec("RUN-02")
@pytest.mark.parametrize("result", ["completed", "PASS", "successful"])
def test_accept_completed_and_reject_stale_builds(project, result):
    valid = verify(project, result)
    assert valid.returncode == 0 and "PASS\tA\t" in valid.stdout, valid
    stale = verify(project, result, revision="r0")
    assert stale.returncode == 2 and "revision" in stale.stderr, stale
    replay = invoke(project, "coverage", "--design", "design.md")
    assert replay.returncode == 0 and replay.stdout == valid.stdout, replay
