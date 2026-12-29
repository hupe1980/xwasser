"""What the guides show is what happens."""

import re
from decimal import Decimal
from pathlib import Path

import pytest
from conftest import complete
from test_package import LIST, RESULT

import xwasser
from xwasser.__main__ import main

ROOT = Path(__file__).resolve().parents[2]
GUIDES = [ROOT / "README.md", ROOT / "python/README.md", *ROOT.glob("site/content/**/*.md")]

# The source archive has the tests, but not the guides.
pytestmark = pytest.mark.skipif(not (ROOT / "site").exists(), reason="not in the repository")


@pytest.fixture
def folder(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    report = complete()
    report[f"{RESULT}/untersuchungswertParameter"] = Decimal("0.012")
    report.write(tmp_path / "bericht.xml")
    (tmp_path / "shapth-parameter_5.xml").write_bytes(LIST)
    monkeypatch.chdir(tmp_path)
    monkeypatch.setenv("COLUMNS", "100")
    return tmp_path


@pytest.mark.parametrize("guide", GUIDES, ids=lambda path: str(path.relative_to(ROOT)))
def test_examples_run(guide: Path, folder: Path) -> None:
    names: dict[str, object] = {}
    for block in re.findall(r"```python\n(.*?)```", guide.read_text(encoding="utf-8"), re.S):
        exec(compile(block, str(guide), "exec"), names)
    if guide.name == "writing.md":
        whole = xwasser.check(xwasser.read(folder / "bericht-neu.xml"))
        assert not whole.findings and whole.is_complete
    if guide.name == "python.md":
        sent, corrected = (xwasser.read(folder / f"bericht{v}.xml") for v in ("", "-v2"))
        assert corrected["pruefberichtUUID"] == sent["pruefberichtUUID"]
        assert (sent["versionsnummer"], corrected["versionsnummer"]) == ("1", "2")
        codes = {finding.code for finding in xwasser.check(corrected).findings}
        assert not codes & {"version", "correction"}


def test_the_sample_in_the_readme(folder: Path, capsys: pytest.CaptureFixture[str]) -> None:
    main(["check", "bericht.xml"])
    shown = capsys.readouterr().out
    readme = (ROOT / "README.md").read_text(encoding="utf-8")
    sample = re.search(r"\$ uvx xwasser check bericht.xml\n(.*?)```", readme, re.S)
    assert sample and shown.startswith(sample[1])


def test_every_code_is_explained() -> None:
    sources = "".join(path.read_text(encoding="utf-8") for path in ROOT.glob("src/**/*.rs"))
    sources = re.sub(r"^\s*//.*", "", sources, flags=re.M)
    used = set(re.findall(r'(?:add|reject)\(\s*"([a-z-]+)"', sources))
    used |= {
        a or b for a, b in re.findall(r'Some\(\("([a-z-]+)"|then\(\|\| \("([a-z-]+)"', sources)
    }
    guide = (ROOT / "site/content/docs/findings.md").read_text(encoding="utf-8")
    listed = set(re.findall(r"^\| `([a-z-]+)` \|", guide, re.M))
    assert used == listed - {"duty", "reject", "may-reject", "note"}
