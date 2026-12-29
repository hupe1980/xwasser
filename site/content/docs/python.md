+++
title = "Python"
description = "Read an XWasser test report in Python, check it against the TrinkwV and the SHAPTH rules, correct it and save it."
weight = 50

[extra]
seo_title = "Read, check and correct XWasser reports in Python"
+++

```bash
pip install xwasser
```

Python 3.11 or later, with wheels for Linux, macOS and Windows. Everything is typed.

## Read and check

```python
import xwasser

report = xwasser.read("bericht.xml")  # a path or bytes
result = xwasser.check(report)

for finding in result.findings:  # the most urgent first
    print(finding.code, finding.severity, finding.path, finding.line)
    print(finding)  # the German sentence with its source

for judgement in result.results:  # every result, none left out
    print(judgement.name, judgement.measured, judgement.verdict, judgement.reason)

for text in result.not_run:  # what this check cannot see
    print(text)
```

`result.is_clean` means that there is nothing to act on, and `result.is_complete` that every result and every sum with a
limit was judged. Only both together mean that all is well.

`judgement.measured` and `judgement.limit` are texts for people, such as `< 0,010 mg/l`. For programs there are
`value`, `qualifier`, `unit` and `taken_at` as they are in the report. `result.to_dict()` gives everything as plain
values and `result.to_json()` as JSON, so a table takes a few lines:

```python
import csv

rows = result.to_dict()["results"]
with open("ergebnisse.csv", "w", newline="", encoding="utf-8-sig") as file:
    table = csv.DictWriter(file, rows[0].keys(), delimiter=";")  # as Excel likes it in German
    table.writeheader()
    table.writerows(rows)
```

`read` fails only if the input is not a test report. A report with faults reads, and `check` names them all.

## Look into a report

Every element has a path with the names of the specification, counted from 1:

```python
report["titel"]
report["probe[1]/medium"]  # the code, such as "1080"
report["probe[1]/@id"]  # an attribute
report["/nachrichtenkopf.g2g/leser"]["name"]  # with a leading / from the message
report.get("kommentar", "")

for sample in report.samples:
    for result in sample.results:
        print(sample.taken_at, result.parameter, result.value, result.unit)
    if sample.sampling_point:  # its path
        print(report[sample.sampling_point].get("nameProbennahmestelle"))
```

What is not there is a `KeyError`, and if the standard has no such name either, it says which one may be meant. `get`
gives the default for both.

What can come more than once is always a list, also if there is only one: `report["probe"]`. Texts and codes are
`str`, everything else is a `dict`. `report.to_dict()` gives the whole report. If an element
has text where the standard allows none, it is under `"#text"`.

## Change it

```python
from decimal import Decimal

report["probe[1]/kommentar"] = "Nachprobe folgt"
report["probe[1]/analyseergebnisParameter[1]/untersuchungswertParameter"] = Decimal("0.0100")
del report["probe[1]/kommentar"]
report.write("bericht-neu.xml")
```

- Only what you change differs in the file. If you change nothing, it is the same, byte for byte.
- A new element gets its place in the order of the standard, and its name is checked. A refused change
  raises `EditError` and leaves the report as it was.
- `write` puts a new file in the place of the old one, and only when it is complete. So it needs the right to write in
  the folder. For anything else, such as standard output, `report.to_bytes()` gives the content.
- `report["probe[1]/analyseergebnisParameter"] = results` with a list is much faster than thousands of calls of `add`.
- A `float` is refused, because it cannot keep `0.0100`. Use `str` or `Decimal`.
- A signed report that was changed is not written. Remove `/Signature`, and have it signed again.

## Send a corrected report

SHAPTH wants the same `pruefberichtUUID`, the next version, a new message, and what has changed:

```python
import datetime as dt
import uuid

header = "/nachrichtenkopf.g2g/identifikation.nachricht"
report[f"{header}/nachrichtenUUID"] = uuid.uuid4()
report[f"{header}/erstellungszeitpunkt"] = dt.datetime.now(dt.UTC)
report["versionsnummer"] = int(report["versionsnummer"]) + 1
report["korrekturvermerk"] = "Blei in Probe 1 neu bestimmt."
for sample in report.samples:
    for result in sample.results:
        corrected = sample.number == 1 and result.parameter == "15015"
        report[f"{result.path}/wurdeDerParameterKorrigiert"] = corrected
report.write("bericht-v2.xml")
```

`check` says if one of the steps is missing, except the new `nachrichtenUUID`: that takes the old message.

## Errors

All are an `XWasserError`: `ReadError`, `EditError` and `WriteError`. A missing file is a `FileNotFoundError`, as
everywhere in Python. No error repeats a text of the report.

## Pesticides and old codes

With the
[official parameter list](https://www.xrepository.de/details/urn:xoev-de:xwasser:codeliste:shapth-parameter) as a
genericode file, pesticides are judged too, and old codes can be translated:

```python
parameters = xwasser.Parameters.read("shapth-parameter_5.xml")
result = xwasser.check(report, parameters)

for parameter in parameters.find(teis="2000"):  # or octoware="..."
    print(parameter.code, parameter.name)
```

A few old codes stand for two new ones. Then `find` gives both, and only the laboratory knows which was meant.
