import copy
import datetime as dt
import enum
import json
import os
import stat
import sys
from collections import deque
from decimal import Decimal
from importlib.metadata import version
from pathlib import Path
from types import MappingProxyType
from typing import Any

import pytest
from conftest import coded, complete, result

import xwasser
from xwasser import EditError, ReadError, Report, WriteError

RESULT = "probe[1]/analyseergebnisParameter[1]"


def test_version() -> None:
    assert xwasser.__version__ == version("xwasser")


@pytest.mark.parametrize("version", ["1.0.0", "1.0.1"])
def test_a_new_report_is_clean_and_reads_back(version: str) -> None:
    report = complete(version)  # type: ignore[arg-type]
    check = xwasser.check(report)
    assert [str(f) for f in check.findings] == []
    assert check.is_clean and check.is_complete and check.not_run
    again = xwasser.read(report.to_bytes())
    assert again.version == version
    assert again.to_bytes() == report.to_bytes()
    assert again.to_dict() == report.to_dict()


def test_a_report_from_its_own_record() -> None:
    report = complete()
    again = Report("1.0.1", product="Testprogramm", vendor="Testlabor", report=report.to_dict())
    assert again.to_dict() == report.to_dict()


def test_getting(report: Report) -> None:
    assert report["titel"] == "Prüfbericht zum Testen"
    assert report["probe[1]/medium"] == "1080"
    assert report["probe[1]/medium/@listVersionID"] == "3"
    assert report["/nachrichtenkopf.g2g/leser"]["name"] == "Teststelle"
    # A list is a list, also with one in it.
    assert [sample["titelProbe"] for sample in report["probe"]] == ["Kaltwasser"]
    assert report["probe[1]/anlassDerUntersuchung"] == ["1010"]
    assert report["probe[1]"]["medium"] == {
        "@listURI": report["probe[1]/medium/@listURI"],
        **coded("1080", "3"),
    }
    assert "titel" in report and "probe[1]/@id" in report and "/vorgang" in report
    assert "probe[2]" not in report and "kommentar" not in report
    assert report.get("kommentar") is None and report.get("kommentar", "") == ""
    with pytest.raises(KeyError, match="kommentar"):
        report["kommentar"]


def test_samples_and_results(report: Report) -> None:
    (sample,) = report.samples
    assert (sample.number, sample.path, sample.water, sample.place) == (
        1,
        "probe[1]",
        "1080",
        "1010",
    )
    (measured,) = sample.results
    assert (measured.path, measured.parameter) == (RESULT, "15015")
    assert (measured.value, measured.unit) == ("0.0020", "1310")
    assert (measured.qualifier, measured.rating, measured.remark) == (None, "1010", None)


def test_values(report: Report) -> None:
    value = f"{RESULT}/untersuchungswertParameter"
    values: list[tuple[Any, str]] = [
        (Decimal("0.0100"), "0.0100"),
        (Decimal("1E-7"), "0.0000001"),
        (7, "7"),
        (True, "true"),
        (dt.date(2026, 6, 15), "2026-06-15"),
        (dt.datetime(2026, 6, 15, 8, tzinfo=dt.UTC), "2026-06-15T08:00:00+00:00"),
    ]
    for new, text in values:
        report[value] = new
        assert report[value] == text
    with pytest.raises(TypeError, match="Decimal"):
        report[value] = 0.01  # type: ignore[assignment]
    with pytest.raises(TypeError, match="object"):
        report[value] = object()  # type: ignore[assignment]
    with pytest.raises(TypeError):
        report[value] = None  # type: ignore[assignment]


def test_from_finding_to_correction(report: Report) -> None:
    report[f"{RESULT}/untersuchungswertParameter"] = Decimal("0.012")
    check = xwasser.check(report)
    first = check.findings[0]
    assert (first.code, first.severity, first.path) == ("limit-exceeded", "duty", RESULT)
    assert str(first).startswith("Blei: 0,012 mg/l, zulässig ist höchstens 0,010 mg/l.")
    assert not check.is_clean
    missing = next(f for f in check.findings if f.code == "missing-remark")
    report[missing.path] = "Hausanschluss aus Blei"
    assert "missing-remark" not in [f.code for f in xwasser.check(report).findings]
    assert json.loads(check.to_json()) == check.to_dict()
    assert check.results is check.results, "made once"
    assert check.results == xwasser.check(report).results
    (judged,) = check.results
    assert (judged.name, judged.verdict, judged.sample) == ("Blei", "exceeded", 1)
    assert (judged.limit, judged.source) == ("höchstens 0,010 mg/l", "TrinkwV Anlage 2 Teil II")


def test_editing(report: Report) -> None:
    path = report.add(
        "probe[1]/analyseergebnisParameter", result(2, "15025", Decimal("0.3"), "1310")
    )
    assert path == "probe[1]/analyseergebnisParameter[2]"
    del report[path]
    assert path not in report
    with pytest.raises(KeyError):
        del report[path]
    before = report.to_bytes()
    with pytest.raises(EditError, match="Gemeint ist vielleicht titel"):
        report["titl"] = "a"
    with pytest.raises(EditError, match="@listVersionID"):
        report["probe[1]/medium"] = {"code": "1080"}
    with pytest.raises(EditError):
        report["probe[2]"] = {"titelProbe": "a", "neu": "b"}
    assert report.to_bytes() == before


def test_a_copy_is_its_own(report: Report) -> None:
    for other in (copy.copy(report), copy.deepcopy(report)):
        other["titel"] = "Neu"
        assert report["titel"] != "Neu"


def test_reading_errors(tmp_path: Path) -> None:
    with pytest.raises(ReadError, match="keine XML-Datei"):
        xwasser.read(b"%PDF-1.7")
    with pytest.raises(ReadError, match="Zeile 1"):
        xwasser.read(b"<a><b></a>")
    with pytest.raises(FileNotFoundError) as missing:
        xwasser.read(tmp_path / "fehlt.xml")
    assert missing.value.filename.endswith("fehlt.xml")
    with pytest.raises(TypeError):
        xwasser.read(1)  # type: ignore[arg-type]
    # A report given as text is no path, and does not get into the message.
    for text in ("<a>Geheim</a>", "\ufeff <a>Geheim</a>"):
        with pytest.raises(TypeError) as wrong:
            xwasser.read(text)
        assert "Geheim" not in str(wrong.value)
    with pytest.raises(ValueError, match=r"1\.0\.1"):
        Report("2.0.0", product="a", vendor="b")  # type: ignore[arg-type]


def test_files(tmp_path: Path, report: Report) -> None:
    file = tmp_path / "bericht.xml"
    report.write(file)
    assert file.read_bytes() == report.to_bytes()
    again = xwasser.read(str(file))
    again["titel"] = "Neu"
    if os.name == "posix":
        file.chmod(0o640)
        link = tmp_path / "link.xml"
        link.symlink_to(file)
        again.write(link)
        assert link.is_symlink() and stat.S_IMODE(file.stat().st_mode) == 0o640
    again.write(str(file))
    assert xwasser.read(file)["titel"] == "Neu"
    assert not list(tmp_path.glob(".*")), "no temporary file stays"


def test_a_failure_keeps_the_old_file(tmp_path: Path, report: Report) -> None:
    signature = b'<ds:Signature xmlns:ds="http://www.w3.org/2000/09/xmldsig#"/>'
    end = b"</xwas:vorgang.transportieren.2010>"
    file = tmp_path / "bericht.xml"
    file.write_bytes(report.to_bytes().replace(end, signature + end))
    signed = xwasser.read(file)
    signed["titel"] = "Neu"
    before = file.read_bytes()
    with pytest.raises(WriteError, match="signiert"):
        signed.write(file)
    assert file.read_bytes() == before
    del signed["/Signature"]
    folder = tmp_path / "ordner"
    folder.mkdir()
    with pytest.raises(OSError):
        signed.write(folder)
    with pytest.raises(FileNotFoundError):
        signed.write(tmp_path / "fehlt" / "bericht.xml")
    assert sorted(p.name for p in tmp_path.iterdir()) == ["bericht.xml", "ordner"]


ROW = (
    "<Row>"
    '<Value ColumnRef="SHAPTH-Parameter-ID"><SimpleValue>31000</SimpleValue></Value>'
    '<Value ColumnRef="Parameter"><SimpleValue>Testpestizid</SimpleValue></Value>'
    '<Value ColumnRef="Stoffgruppe"><SimpleValue>Pestizide</SimpleValue></Value>'
    '<Value ColumnRef="TEIS-Code"><SimpleValue>2000</SimpleValue></Value>'
    "</Row>"
)
LIST = f"<CodeList><SimpleCodeList>{ROW}</SimpleCodeList></CodeList>".encode()


def test_parameters(tmp_path: Path, report: Report) -> None:
    file = tmp_path / "liste.xml"
    file.write_bytes(LIST)
    parameters = xwasser.Parameters.read(file)
    assert len(parameters) == 1 and "31000" in parameters and "1" not in parameters
    assert parameters["31000"].name == "Testpestizid"
    assert [p.code for p in parameters.find(teis="2000")] == ["31000"]
    assert parameters.find(octoware="X") == []
    with pytest.raises(TypeError):
        parameters.find()  # type: ignore[call-overload]
    with pytest.raises(KeyError):
        parameters["1"]
    report[RESULT] = result(1, "31000", Decimal("0.0002"), "1310")
    assert xwasser.check(report).results[0].verdict == "not-checked"
    assert xwasser.check(report, parameters).results[0].verdict == "exceeded"


def test_representations_have_no_texts(report: Report) -> None:
    report[f"{RESULT}/untersuchungswertParameter"] = "Geheim"
    check = xwasser.check(report)
    shown = [
        report,
        *report.samples,
        *report.samples[0].results,
        check,
        *check.results,
        *check.findings,
    ]
    assert "Geheim" not in repr(shown) and "0x" not in repr(shown)


def test_a_record_that_contains_itself(report: Report) -> None:
    before = report.to_bytes()
    endless: list[object] = []
    endless.append(endless)
    record: dict[str, object] = {}
    record["probe"] = record
    with pytest.raises(EditError):
        report["probe"] = endless
    with pytest.raises(EditError):
        report.add("probe", record)
    with pytest.raises(EditError):
        Report("1.0.1", product="Test", vendor="Test", report=record)
    assert report.to_bytes() == before


def test_a_list_many_times_in_itself(report: Report) -> None:
    many: list[Any] = ["a"]
    for _ in range(40):
        many = [many, many]
    with pytest.raises(EditError):
        report["auffaelligkeiten"] = many


def test_none_and_iteration(report: Report) -> None:
    with pytest.raises(TypeError, match="use `del"):
        report["titel"] = None  # type: ignore[assignment]
    with pytest.raises(TypeError, match="not iterable"):
        list(report)  # type: ignore[call-overload]


def test_an_enum_is_its_number(report: Report) -> None:
    class Version(int, enum.Enum):
        SECOND = 2

    report["versionsnummer"] = Version.SECOND
    assert report["versionsnummer"] == "2"


def test_text_where_none_belongs_is_shown(report: Report) -> None:
    xml = report.to_bytes().replace(b"<xwas:titel>", b'<xwas:titel neu="1">')
    changed = xwasser.read(xml)
    assert changed["titel"] == {"@neu": "1", "#text": "Prüfbericht zum Testen"}
    assert changed.to_dict()["titel"] == changed["titel"]


@pytest.mark.skipif(sys.platform == "win32", reason="permissions and links of Unix")
def test_saving_keeps_permissions_and_links(tmp_path: Path, report: Report) -> None:
    file = tmp_path / ("b" * 240 + ".xml")
    file.touch(mode=0o600)
    report.write(file)
    assert file.stat().st_mode & 0o777 == 0o600
    link = tmp_path / "link.xml"
    link.symlink_to("neu.xml")
    report.write(link)
    assert link.is_symlink() and (tmp_path / "neu.xml").read_bytes() == report.to_bytes()
    assert not list(tmp_path.glob(".*"))


def test_bytes_of_any_kind(report: Report) -> None:
    xml = report.to_bytes()
    for same in (bytearray(xml), memoryview(xml)):
        assert xwasser.read(same).to_bytes() == xml


def test_a_slip_in_a_path(report: Report) -> None:
    with pytest.raises(KeyError, match="Gemeint ist vielleicht titelProbe"):
        report["probe[1]/titelprobe"]
    with pytest.raises(KeyError, match=r"^'kommentar'$"):
        report["kommentar"]


def test_the_sampling_point_of_a_sample(report: Report) -> None:
    (sample,) = report.samples
    assert sample.sampling_point == "probennahmestelle[1]"
    assert report[sample.sampling_point]["nameProbennahmestelle"] == "Zapfhahn"


def test_results_for_a_table(report: Report) -> None:
    (judged,) = xwasser.check(report).results
    assert (judged.value, judged.unit, judged.qualifier) == ("0.0020", "1310", None)
    assert judged.measured == "0,0020 mg/l"
    assert judged.taken_at == "2026-06-15T08:00:00+02:00"


def test_records_of_other_kinds(report: Report) -> None:
    report["probe[1]/medium"] = MappingProxyType(coded("1090", "3"))
    report["probe[1]/probennahmeverfahren"] = deque([coded("1010", "4"), coded("1020", "4")])
    assert report["probe[1]/medium"] == "1090" and len(report["probe[1]/probennahmeverfahren"]) == 2
    for value in (Decimal("NaN"), Decimal("Infinity")):
        with pytest.raises(ValueError, match="no measured"):
            report[f"{RESULT}/untersuchungswertParameter"] = value
    with pytest.raises(TypeError, match="base64"):
        report["titel"] = b"a"


def test_a_blank_record_stays_one(report: Report) -> None:
    whole = b"<xwas:organisation/>"
    xml = report.to_bytes()
    assert whole in xml
    again = xwasser.read(xml.replace(whole, b"<xwas:organisation>\n </xwas:organisation>"))
    assert again.to_dict() == report.to_dict()
