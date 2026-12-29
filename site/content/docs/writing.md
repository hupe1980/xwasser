+++
title = "Writing reports"
description = "Make a valid XWasser test report from the records of a laboratory system, with a complete example."
weight = 60

[extra]
seo_title = "Write XWasser test reports for SHAPTH from laboratory software"
+++

A new report needs a version, and the name and maker of your program. Everything else is records with the names of
the specification. You do not need to know namespaces, the order of the elements or the versions of fixed code
lists.

This is a whole report with one result. Its check finds nothing:

```python
import datetime as dt
import uuid
from decimal import Decimal

import xwasser


def coded(code: str, version: str) -> dict[str, str]:
    """A code from a list with an open version: say which one you use."""
    return {"code": code, "@listVersionID": version}


taken = dt.datetime.fromisoformat("2026-06-15T08:00+02:00")
directory = coded("DVDV", "3")
header = "nachrichtenkopf.g2g"

report = xwasser.Report(
    "1.0.1",
    product="Mein LIMS",
    vendor="Mein Labor",
    message={
        f"{header}/identifikation.nachricht/nachrichtenUUID": uuid.uuid4(),
        f"{header}/identifikation.nachricht/erstellungszeitpunkt": dt.datetime.now(dt.UTC),
        f"{header}/leser": {"verzeichnisdienst": directory, "kennung": "whp:shapth", "name": "SHAPTH"},
        f"{header}/autor": {"verzeichnisdienst": directory, "kennung": "lab:123", "name": "Mein Labor"},
        "vorgang/identifikationVorgang/vorgangsID": uuid.uuid4(),
    },
    report={
        "@id": "bericht",
        "pruefberichtUUID": uuid.uuid4(),
        "pruefberichtIDLabor": "2026-0815",
        "versionsnummer": 1,
        "auftragsnummer": "A-1",
        "titel": "Prüfbericht Rathaus",
        "gesamtbewertung": "1030",  # a code; the standard fixes the version of its list
        "gefahrInVerzug": False,
        "pruefberichtGemVorgabenAkkredition": True,
        "zeitpunktValidierungPruefbericht": taken + dt.timedelta(days=3),
        "swVersion": "1.0",
        "sprachePruefbericht": "DE",
        "rechtlicherDisclaimer": "Nur gültig für die untersuchten Proben.",
        "kommentar": None,  # left out
        "auftraggeber": {
            "auftraggeberart": "1010",
            "auftraggeber": {"organisation": {"@id": "auftraggeber"}},
        },
        "beauftragteUntersuchungsstelle": {"zugelasseneUntersuchungsstelleID": "123"},
        # Parts that others refer to by their @id.
        "zugelasseneUntersuchungsstelle": {
            "@id": "labor",
            "zugelasseneUntersuchungsstelleID": "123",
        },
        "probennahmestelle": {
            "@id": "hahn",
            "nameProbennahmestelle": "Zapfhahn Küche",
            "kategorieProbennahmestelle": "1010",
        },
        "probennehmer": {"@id": "probennehmer", "probennehmer": {"organisation": {}}},
        "fuerValidierungVerantwortlichePerson": {"@id": "leitung"},
        "ortDerLabortaetigkeiten": {"@id": "ort"},
    },
)

sample = report.add(
    "probe",
    {
        "@id": "probe-1",
        "probeID": uuid.uuid4(),
        "probeID_ausLabor": "2026-0815-1",
        "titelProbe": "Kaltwasser Küche",
        "probennahmestelle": "hahn",
        "medium": coded("1080", "3"),  # cold drinking water
        "anlassDerUntersuchung": coded("1010", "3"),
        "probennahmeverfahren": coded("1010", "4"),
        "akkreditierteDurchfuehrungDerProbennahme": True,
        "zeitpunktProbennahme": taken,
        "eingangProbeBeiUntersuchungsstelle": taken + dt.timedelta(hours=4),
        "beginnLabortaetigkeitAnalytik": taken + dt.timedelta(hours=5),
        "abschlussLabortaetigkeitAnalytik": taken + dt.timedelta(days=2),
        "konformitaetsbewertungDerProbe": "1010",
    },
)

report.add(
    f"{sample}/analyseergebnisParameter",
    {
        "@id": "ergebnis-1",
        "analyseergebnisParameterID": uuid.uuid4(),
        "zugelasseneUntersuchungsstelle": "labor",
        "akkreditierteDurchfuehrungAnalyse": True,
        "zugelasseneDurchfuehrungAnalyse": True,
        "parameterDurchBetreiberUntersucht": False,
        "untersuchungsverfahren": coded("1010", "3"),
        "untersuchterParameter": coded("15015", "5"),  # lead
        "untersuchungswertParameter": Decimal("0.0020"),
        "einheitDesUntersuchungswerts": coded("1310", "2"),  # mg/l
        "bewertungUntersuchungswert": "1010",
    },
)

for finding in xwasser.check(report).findings:
    print(finding.path, finding.text)  # what is still missing: here nothing

report.write("bericht-neu.xml")
```

The codes are in the [specification](https://www.xrepository.de/details/urn:xoev-de:lgl:standard:xwasser) and in the
lists it names. Use the newest version of a list: SHAPTH can refuse older ones.

`write` does not check, so that you can save a draft. In a test of your software, ask `check` for `is_clean`.

## Values

| Python | In the report |
|---|---|
| `str` | as it is |
| `Decimal`, `int` | the digits as they are |
| `bool` | `true` or `false` |
| `date`, `datetime` | ISO 8601; give a time zone |
| `UUID` | as text |
| `dict` or another mapping | elements by name, attributes with `@`; `None` leaves a field out |
| `list`, `tuple` | the same element several times |

## Rules that are easy to miss

- **A value below the limit of quantification** needs `ergaenzungZumUntersuchungswertParameter` (`1010`) and
  `bestimmungsgrenzeLoQ`. Without them, the number looks like a measured value.
- **A sum** such as PFAS-20 can be left out only if every substance in it is there. Then it can be added up.
- **References** such as `probennahmestelle` in a sample hold the `@id` of an element in the same report.
- **An exceeded limit** needs an explanation in `parameterauffaelligkeit`.
- **Dashes and quotation marks** from a word processor are not allowed in most texts. The finding names the character
  and what to write instead.
- **An accreditation that does not cover a step** needs a `kommentar`, at the result or at the sample.
- **Identifiers and times are yours to give.** Nothing is filled in silently.

In Rust, `Report::new`, `set`, `add` and `Value` do the same.
