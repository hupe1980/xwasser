import io
import json
import os
import subprocess
import sys
import time
from decimal import Decimal
from pathlib import Path

import pytest
from conftest import result
from test_package import LIST, RESULT

import xwasser
from xwasser import Report
from xwasser.__main__ import lines, main, printable


@pytest.fixture
def file(tmp_path: Path, report: Report) -> Path:
    path = tmp_path / "bericht.xml"
    report.write(path)
    return path


def test_clean(file: Path, capsys: pytest.CaptureFixture[str]) -> None:
    assert main(["check", str(file)]) == 0
    out = capsys.readouterr().out
    assert "Probe 1, 15.06.2026 08:00" in out
    assert "eingehalten     1 (--all zeigt sie)" in out
    assert "Registern von SHAPTH" in out
    assert out.endswith("1 eingehalten. Nichts gefunden.\n")
    assert main(["check", "--all", str(file)]) == 0
    assert "Blei (15015): 0,0020 mg/l, Grenzwert höchstens 0,010 mg/l" in capsys.readouterr().out


def test_findings(file: Path, report: Report, capsys: pytest.CaptureFixture[str]) -> None:
    report[f"{RESULT}/untersuchungswertParameter"] = Decimal("0.012")
    report.write(file)
    assert main(["check", str(file)]) == 1
    out = capsys.readouterr().out
    assert out.startswith("  HANDELN         Blei: 0,012 mg/l, zulässig ist höchstens 0,010 mg/l.")
    source = file.read_text(encoding="utf-8").splitlines()
    line = next(
        n for n, text in enumerate(source, 1) if '<xwas:analyseergebnisParameter id="E1"' in text
    )
    assert f"Zeile {line}, {RESULT}" in out
    assert "2 Befunde verlangen etwas." in out


def test_not_everything_checked(
    file: Path, report: Report, capsys: pytest.CaptureFixture[str]
) -> None:
    report[RESULT] = result(1, "10011", None, "9020")
    report.write(file)
    assert main(["check", "--all", str(file)]) == 0
    out = capsys.readouterr().out
    assert "laut Labor      Geruch (10011), Anforderung für den Verbraucher annehmbar" in out
    del report[f"{RESULT}/bewertungUntersuchungswert"]
    report.write(file)
    assert main(["check", str(file)]) == 1
    assert "nicht geprüft   Geruch (10011)" in capsys.readouterr().out
    report[RESULT] = result(1, "12005", Decimal("12"), "1310")
    report.write(file)
    assert main(["check", str(file)]) == 3
    assert "aber eine Summe nicht geprüft." in capsys.readouterr().out


def test_what_no_check_sees_is_said_once(
    folder: Path, report: Report, capsys: pytest.CaptureFixture[str]
) -> None:
    report["gefahrInVerzug"] = True
    report.write(folder / "d.xml")
    main(["check", str(folder)])
    shown = " ".join(capsys.readouterr().out.split())
    assert shown.count("Was diese Prüfung nicht sieht") == 1
    assert shown.count("in den Registern von SHAPTH") == 1
    assert "nur Hinweise. (1 von 3 Berichten)" in shown


def test_a_forgotten_command(capsys: pytest.CaptureFixture[str]) -> None:
    with pytest.raises(SystemExit) as end:
        main(["bericht.xml"])
    assert end.value.code == 2
    assert "Gemeint ist: xwasser check bericht.xml" in capsys.readouterr().err


def test_unknown_parameters_are_shown_everywhere(
    file: Path, report: Report, capsys: pytest.CaptureFixture[str]
) -> None:
    report[RESULT] = result(1, "31000", Decimal("0.00001"), "1310")
    report.write(file)
    check = xwasser.check(report)
    assert [r.verdict for r in check.results] == ["not-checked"]
    assert check.not_run and not check.is_complete
    assert main(["check", str(file)]) == 3
    text = " ".join(capsys.readouterr().out.split())
    assert "nicht geprüft" in text and "1 nicht geprüft" in text
    assert main(["check", "--json", str(file)]) == 3
    (shown,) = json.loads(capsys.readouterr().out)
    assert shown["results"][0]["verdict"] == "not-checked"
    assert shown["not_run"] == list(check.not_run)
    assert all(reason in text for reason in check.not_run)


def test_several_files(file: Path, tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    broken = tmp_path / "kaputt.xml"
    broken.write_text("x")
    assert main(["check", str(file), str(broken), str(tmp_path / "fehlt.xml")]) == 2
    captured = capsys.readouterr()
    assert "== " in captured.out and "Nichts gefunden." in captured.out
    assert "keine XML-Datei" in captured.err and "Die Datei gibt es nicht." in captured.err
    assert "Traceback" not in captured.err


def test_json(file: Path, tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    assert main(["check", "--json", str(file), str(tmp_path / "fehlt.xml")]) == 2
    captured = capsys.readouterr()
    assert captured.err == ""
    good, missing = json.loads(captured.out)
    assert good["is_clean"] and good["error"] is None and good["results"][0]["verdict"] == "within"
    assert missing == {"file": str(tmp_path / "fehlt.xml"), "error": "Die Datei gibt es nicht."}


def test_parameters(file: Path, report: Report, tmp_path: Path) -> None:
    listed = tmp_path / "liste.xml"
    listed.write_bytes(LIST)
    report[RESULT] = result(1, "31000", Decimal("0.0002"), "1310")
    report.write(file)
    assert main(["check", str(file)]) == 3
    assert main(["check", "--parameters", str(listed), str(file)]) == 1
    assert main(["check", "--parameters", str(file), str(file)]) == 2


def test_standard_input(report: Report, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(sys, "stdin", io.TextIOWrapper(io.BytesIO(report.to_bytes())))
    assert main(["check", "-"]) == 0


def test_control_characters_do_not_reach_the_terminal(
    file: Path, report: Report, capsys: pytest.CaptureFixture[str]
) -> None:
    report["probe[1]/titelProbe"] = "a\u009b31m\u202eb"
    report.write(file)
    main(["check", str(file), "\x1b[31mfehlt\u202e.xml"])
    captured = capsys.readouterr()
    shown = captured.out + captured.err
    # Windows does not allow such a name at all, and says that instead of "not found".
    assert " [31mfehlt .xml: Die Datei " in shown
    assert not any(c in shown for c in "\x1b\u009b\u202e")
    assert printable("a\x1b[31m\nb") == "a [31m b"


def test_texts_of_the_report_are_not_shown(
    file: Path, report: Report, capsys: pytest.CaptureFixture[str]
) -> None:
    report["probe[1]/titelProbe"] = "Geheim – Küche"
    report.write(file)
    assert main(["check", "--all", str(file)]) == 1
    assert main(["check", "--json", str(file)]) == 1
    assert "Geheim" not in capsys.readouterr().out


def test_as_a_program(file: Path) -> None:
    run = [sys.executable, "-m", "xwasser"]
    done = subprocess.run([*run, "check", str(file)], capture_output=True, check=False)
    assert (done.returncode, done.stderr) == (0, b"")
    assert subprocess.run(run, capture_output=True, check=False).returncode == 2


@pytest.fixture
def folder(tmp_path: Path, report: Report) -> Path:
    folder = tmp_path / "berichte"
    (folder / "2025.xml").mkdir(parents=True)
    report.write(folder / "2025.xml" / "alt.xml")
    report.write(folder / "a.xml")
    report[f"{RESULT}/untersuchungswertParameter"] = Decimal("0.012")
    report.write(folder / "b.XML")
    (folder / "c.xml").write_text("x")
    (folder / "liesmich.txt").write_text("x")
    (folder / "._a.xml").write_text("x")
    return folder


def overview(shown: str) -> list[tuple[str, str]]:
    lines = shown.split("Übersicht\n")[1].splitlines()
    return [(line[2:22].strip(), Path(line[22:]).name) for line in lines]


def test_a_folder(folder: Path, capsys: pytest.CaptureFixture[str]) -> None:
    assert main(["check", str(folder)]) == 2
    captured = capsys.readouterr()
    expected = [("nichts gefunden", "a.xml"), ("HANDELN", "b.XML"), ("nicht lesbar", "c.xml")]
    assert overview(captured.out) == expected
    assert "c.xml: " in captured.err
    # The same files by name, and as JSON.
    main(["check", *(str(folder / name) for _, name in expected)])
    assert overview(capsys.readouterr().out) == expected
    assert main(["check", "--json", str(folder)]) == 2
    documents = json.loads(capsys.readouterr().out)
    assert [Path(document["file"]).name for document in documents] == [n for _, n in expected]


def test_a_pattern(folder: Path, capsys: pytest.CaptureFixture[str]) -> None:
    (folder / "b.XML").unlink()
    (folder / "c.xml").unlink()
    (folder / "a.xml").rename(folder / "a[1].xml")
    # As the shell of Windows gives it.
    assert main(["check", str(folder / "*.xml")]) == 0
    assert overview(capsys.readouterr().out) == [("nichts gefunden", "a[1].xml")]
    assert main(["check", str(folder / "A[1].?ML")]) == 0
    capsys.readouterr()
    assert main(["check", str(folder / "a[1].xml")]) == 0
    assert "Übersicht" not in capsys.readouterr().out


def test_nothing_to_check_is_no_success(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    for name in (tmp_path, tmp_path / "*.xml"):
        assert main(["check", str(name)]) == 2
        captured = capsys.readouterr()
        assert captured.err == f"{name}: Hier gibt es keine passende Datei.\n"
    assert main(["check", "--json", str(tmp_path)]) == 2
    (document,) = json.loads(capsys.readouterr().out)
    assert document["error"] == "Hier gibt es keine passende Datei."


@pytest.mark.skipif(sys.platform == "win32", reason="Windows has no such names")
def test_every_file_of_a_folder_is_named(folder: Path, capsys: pytest.CaptureFixture[str]) -> None:
    (folder / "d.xml").symlink_to("fehlt")
    (folder / "\x1b[2Je.xml").write_text("x")
    assert main(["check", str(folder)]) == 2
    captured = capsys.readouterr()
    assert ("nicht lesbar", "d.xml") in overview(captured.out)
    assert ("nicht lesbar", " [2Je.xml") in overview(captured.out)
    assert "\x1b" not in captured.out + captured.err


def test_notes_are_not_nothing(
    file: Path, report: Report, capsys: pytest.CaptureFixture[str]
) -> None:
    report["versionsnummer"] = 2
    report.write(file)
    assert main(["check", str(file.parent)]) == 0
    shown = capsys.readouterr().out
    assert "eingehalten. Nur Hinweise.\n" in shown
    assert overview(shown) == [("nur Hinweise", "bericht.xml")]


def test_many_samples_take_no_long_time(
    file: Path, report: Report, capsys: pytest.CaptureFixture[str]
) -> None:
    sample = file.read_text(encoding="utf-8")
    start, end = sample.index("<xwas:probe "), sample.index("</xwas:probe>") + len("</xwas:probe>")
    file.write_text(sample[:end] + sample[start:end] * 5_000 + sample[end:], encoding="utf-8")
    result = xwasser.check(xwasser.read(file))
    begin = time.monotonic()
    shown = list(lines(5_001, result, 100, everything=False))
    assert time.monotonic() - begin < 10
    assert "Probe 5001, 15.06.2026 08:00" in shown


def test_json_survives_every_code_page(
    file: Path, report: Report, capsys: pytest.CaptureFixture[str]
) -> None:
    named = file.with_name("Łódź.xml")
    file.rename(named)
    main(["check", "--json", str(named)])
    shown = capsys.readouterr().out
    assert shown.isascii() and json.loads(shown)[0]["file"] == str(named)


def test_a_folder_that_is_not_there(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    assert main(["check", str(tmp_path / "fehlt" / "*.xml")]) == 2
    assert "Den Ordner gibt es nicht." in capsys.readouterr().err


def test_the_same_finding_is_said_once(
    file: Path, report: Report, capsys: pytest.CaptureFixture[str]
) -> None:
    for number in range(2, 8):
        path = report.add(
            "probe[1]/analyseergebnisParameter",
            result(number, f"1502{number}", Decimal("0.0001"), "1310"),
        )
        del report[f"{path}/untersuchungsverfahren"]
    report.write(file)
    main(["check", str(file)])
    shown = capsys.readouterr().out
    assert shown.count("Das Pflichtelement untersuchungsverfahren fehlt.") == 1
    assert "und an 3 weiteren Stellen (--all)" in shown
    main(["check", "--all", str(file)])
    assert capsys.readouterr().out.count("]/untersuchungsverfahren") == 6


@pytest.mark.skipif(os.name != "posix", reason="pipes as in a shell")
def test_a_reader_that_stops_early(file: Path) -> None:
    command = [sys.executable, "-m", "xwasser", "check", "--all", str(file)]
    reader, writer = os.pipe()
    os.close(reader)
    done = subprocess.run(command, stdout=writer, stderr=subprocess.PIPE, check=False)
    os.close(writer)
    assert (done.returncode, done.stderr) == (1, b"")
