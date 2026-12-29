# xwasser

Reads, checks and writes XWasser test reports: in the browser, on the command line, in Python and in Rust.

**[Prüfbericht im Browser prüfen](https://hupe1980.github.io/xwasser/pruefen/)**: ohne Installation, und die Datei bleibt auf Ihrem
Rechner.

XWasser is the German public-sector (XÖV) standard for drinking-water test reports. Laboratories and water suppliers send
them to the health office through the platform SHAPTH. Eight German states require it from 1 January 2027 and three more
from 1 July 2027. [More about XWasser and SHAPTH](https://hupe1980.github.io/xwasser/docs/background/)

> Pre-1.0: the interface can change. The check helps you find problems before you send a report. It
> does not replace the assessment by the laboratory or the health office.

## Check a report

[In the browser](https://hupe1980.github.io/xwasser/pruefen/), or on the command line with only [uv](https://docs.astral.sh/uv/):

```console
$ uvx xwasser check bericht.xml
  HANDELN         Blei: 0,012 mg/l, zulässig ist höchstens 0,010 mg/l. Der Betreiber muss das
                  unverzüglich dem Gesundheitsamt anzeigen (§ 47 Abs. 1 Nr. 5 TrinkwV). (TrinkwV
                  Anlage 2 Teil II)
                  Zeile 45, probe[1]/analyseergebnisParameter[1]
  ABLEHNBAR       parameterauffaelligkeit fehlt. Bei einem überschrittenen Grenzwert muss dort eine
                  Erklärung stehen. (SHAPTH Business Rules 5.1, Stand 27.08.2026)
                  Zeile 45, probe[1]/analyseergebnisParameter[1]/parameterauffaelligkeit
```

It finds:

- **Results over a limit** of the [drinking water ordinance](https://www.gesetze-im-internet.de/trinkwv_2023/)
  (TrinkwV, annexes 1 to 3), with the source and who must report it. The limit depends on the day of the sample, the kind
  of water and the sampling point. Sums such as PFAS-20 are added up if they are not in the report.
- **What the platform rejects**: faults against the structure of the standard, and against the Business
  Rules. All of them at once, each with its line.
- **What was forgotten before sending**: a wrong address, a `DUMMY` from an example, half of a correction, or a
  pH of 74.
- **What the laboratory found**, also where the ordinance has no number, such as for smell.
- **What it could not check.** A missing unit or a value that proves nothing is never "fine".

Give it a folder, `uvx xwasser check berichte`, and it ends with an overview of all files. `--json` is for programs.
The exit code is 0 for nothing found, 1 for findings, 2 for a file that cannot
be read, and 3 if nothing was found but not everything could be checked.

## Python

```console
$ pip install xwasser
```

```python
import xwasser

report = xwasser.read("bericht.xml")

for finding in xwasser.check(report).findings:  # the most urgent first
    print(finding.code, finding.path, finding)

# Correct it. Only this place in the file changes.
report["probe[1]/analyseergebnisParameter[1]/parameterauffaelligkeit"] = "Hausanschluss aus Blei"
report.write("bericht-neu.xml")
```

## Rust

```console
$ cargo add xwasser
```

```rust,no_run
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut report = xwasser::read(&std::fs::read("bericht.xml")?)?;

    for finding in xwasser::check(&report).findings {
        println!("{} {} {finding}", finding.code, finding.path);
    }

    report.set("probe[1]/analyseergebnisParameter[1]/parameterauffaelligkeit", "Hausanschluss aus Blei")?;
    std::fs::write("bericht-neu.xml", report.write()?)?;
    Ok(())
}
```

## What to expect

- **Versions 1.0.0 and 1.0.1**, message 2010 with a test report. The file says which version it is.
- **Nothing is lost.** What you do not change is written back byte for byte. Numbers stay as written: `0.0100` does
  not become `0.01`. A signed report is not changed unless you remove the signature.
- **New reports** come from plain records with the names of the specification. The order of the elements,
  the namespaces and the fixed code lists are taken care of.
- **Fast**: a report with 50 results is read and checked in well under a millisecond.
- **Made for files from others**: no `unsafe`, no document types, no network, limits on size and depth.
  Messages and errors do not repeat texts of a report, because these can be about people.

It does not send reports, does not check signatures, and does not know the registers of SHAPTH.
Pesticides are only recognised with the official parameter list, which you can
[download](https://www.xrepository.de/details/urn:xoev-de:xwasser:codeliste:shapth-parameter) and
give to the check. Radioactivity (annex 4) is not judged.

[Documentation](https://hupe1980.github.io/xwasser/) ·
[Rust API](https://docs.rs/xwasser) ·
[Changes](https://github.com/hupe1980/xwasser/blob/main/CHANGELOG.md) ·
[Security](https://github.com/hupe1980/xwasser/blob/main/SECURITY.md)

An independent project, not affiliated with the publishers of XWasser or the operators of SHAPTH.

The structure check uses a table made from the schemas of XWasser, an open standard published by the
Bayerisches Landesamt für Gesundheit und Lebensmittelsicherheit (LGL). The official files are not included.

Dual-licensed under MIT or Apache-2.0.
