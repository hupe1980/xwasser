# xwasser

Reads, checks and writes XWasser test reports. XWasser is the German public-sector (XÖV) standard for
drinking-water test reports, which laboratories and water suppliers send to the health office through
the platform SHAPTH.

> Pre-1.0: the interface can change. The check helps you find problems before you send a report. It
> does not replace the assessment by the laboratory or the health office.

## On the command line

```console
$ uvx xwasser check bericht.xml
```

The same check [runs in the browser](https://hupe1980.github.io/xwasser/pruefen/), where nothing leaves the computer.

It names every result over a limit of the drinking water ordinance (TrinkwV), everything the platform
would reject, and what it could not check, in German and with line numbers. It takes a folder as well, and
`--json` is for programs.

## In Python

```python
import xwasser

report = xwasser.read("bericht.xml")  # a path or bytes
result = xwasser.check(report)

for finding in result.findings:  # what to act on, the most urgent first
    print(finding.severity, finding.path, finding)

for judgement in result.results:  # every result, none left out
    print(judgement.name, judgement.measured, judgement.verdict, judgement.reason)
```

Change a report by the names of the specification. What you do not touch keeps its bytes:

```python
report["probe[1]/analyseergebnisParameter[1]/parameterauffaelligkeit"] = "Hausanschluss aus Blei"
report.write("bericht-neu.xml")
```

Write a new one from records. Order, namespaces and fixed code lists are taken care of:

```python
from decimal import Decimal

new = xwasser.Report("1.0.1", product="Mein LIMS", vendor="Mein Labor")
new["titel"] = "Prüfbericht Rathaus"
new["probe[1]/titelProbe"] = "Zapfhahn Küche"
new["probe[1]/analyseergebnisParameter[1]/untersuchungswertParameter"] = Decimal("0.0100")
print(len(xwasser.check(new).findings), "things are still missing")
```

Python 3.11 or later; wheels for Linux, macOS and Windows; fully typed.
[Documentation](https://hupe1980.github.io/xwasser/docs/python/) ·
[Changes](https://github.com/hupe1980/xwasser/blob/main/CHANGELOG.md)

An independent project, not affiliated with the publishers of XWasser or the operators of SHAPTH.

The structure check uses a table made from the schemas of XWasser, an open standard published by the
Bayerisches Landesamt für Gesundheit und Lebensmittelsicherheit (LGL). The official files are not included.

Dual-licensed under MIT or Apache-2.0.
