"""A made-up report: no real laboratory, plant or person."""

import datetime as dt
from decimal import Decimal
from typing import Any, Literal
from uuid import UUID

import pytest

import xwasser

SUMMER = dt.timezone(dt.timedelta(hours=2))


def uuid(number: int) -> UUID:
    return UUID(f"00000000-0000-4000-8000-{number:012}")


def coded(code: str, version: str) -> dict[str, str]:
    return {"code": code, "@listVersionID": version}


def result(number: int, parameter: str, value: Decimal | None, unit: str) -> dict[str, Any]:
    return {
        "@id": f"E{number}",
        "analyseergebnisParameterID": uuid(number),
        "zugelasseneUntersuchungsstelle": "U1",
        "akkreditierteDurchfuehrungAnalyse": True,
        "zugelasseneDurchfuehrungAnalyse": True,
        "untersuchungsverfahren": coded("1010", "3"),
        "untersuchterParameter": coded(parameter, "5"),
        "parameterDurchBetreiberUntersucht": False,
        "untersuchungswertParameter": value,
        "einheitDesUntersuchungswerts": coded(unit, "2"),
        "bewertungUntersuchungswert": "1010",
    }


def complete(version: Literal["1.0.0", "1.0.1"] = "1.0.1") -> xwasser.Report:
    day = dt.datetime(2026, 6, 15, 8, tzinfo=SUMMER)
    office = {"verzeichnisdienst": coded("DVDV", "3"), "name": "Teststelle"}
    header = "nachrichtenkopf.g2g/"
    return xwasser.Report(
        version,
        product="Testprogramm",
        vendor="Testlabor",
        message={
            f"{header}identifikation.nachricht/nachrichtenUUID": uuid(901),
            f"{header}identifikation.nachricht/erstellungszeitpunkt": day,
            f"{header}leser": {**office, "kennung": "ghb:TEST-2"},
            f"{header}autor": {**office, "kennung": "lab:TEST-1"},
            "vorgang/identifikationVorgang/vorgangsID": uuid(902),
        },
        report={
            "@id": "B1",
            "pruefberichtUUID": uuid(903),
            "versionsnummer": 1,
            "auftragsnummer": "A-1",
            "pruefberichtGemVorgabenAkkredition": True,
            "titel": "Prüfbericht zum Testen",
            "gesamtbewertung": "1030",
            "zeitpunktValidierungPruefbericht": day,
            "pruefberichtIDLabor": "L-1",
            "swVersion": "1",
            "sprachePruefbericht": "DE",
            "rechtlicherDisclaimer": "Nur ein Test.",
            "gefahrInVerzug": False,
            "probennahmestelle": {
                "@id": "S1",
                "nameProbennahmestelle": "Zapfhahn",
                "kategorieProbennahmestelle": "1010",
            },
            "probennehmer": {"@id": "N1", "probennehmer": {"organisation": {}}},
            "fuerValidierungVerantwortlichePerson": {"@id": "V1"},
            "auftraggeber": {
                "auftraggeberart": "1010",
                "auftraggeber": {"organisation": {"@id": "O1"}},
            },
            "beauftragteUntersuchungsstelle": {"zugelasseneUntersuchungsstelleID": "TEST-1"},
            "zugelasseneUntersuchungsstelle": {
                "@id": "U1",
                "zugelasseneUntersuchungsstelleID": "TEST-1",
            },
            "ortDerLabortaetigkeiten": {"@id": "D1"},
            "probe": [
                {
                    "@id": "P1",
                    "probeID": uuid(904),
                    "probennahmestelle": "S1",
                    "titelProbe": "Kaltwasser",
                    "medium": coded("1080", "3"),
                    "anlassDerUntersuchung": coded("1010", "3"),
                    "akkreditierteDurchfuehrungDerProbennahme": True,
                    "zeitpunktProbennahme": day,
                    "probennahmeverfahren": coded("1010", "4"),
                    "eingangProbeBeiUntersuchungsstelle": day,
                    "beginnLabortaetigkeitAnalytik": day,
                    "abschlussLabortaetigkeitAnalytik": day,
                    "konformitaetsbewertungDerProbe": "1010",
                    "probeID_ausLabor": "L-1-1",
                    "kommentar": None,
                    "analyseergebnisParameter": [result(1, "15015", Decimal("0.0020"), "1310")],
                }
            ],
        },
    )


@pytest.fixture
def report() -> xwasser.Report:
    return complete()
