+++
title = "Getting started"
description = "Check your first report, in the browser, on the command line, in Python or in Rust."
weight = 10

[extra]
seo_title = "Check an XWasser test report: browser, command line, Python, Rust"
+++

New to the subject? [XWasser and SHAPTH](@/docs/background.md) explains the standard, the platform and the duties.

## In the browser

[Choose a report on this page](@/pruefen.md). There is nothing to install, and the file stays on your computer. The page is
in German.

## On the command line

With [uv](https://docs.astral.sh/uv/) there is nothing to install:

```bash
uvx xwasser check bericht.xml
```

The answer is in German, because the people who act on it work in German laboratories and waterworks. It has
three parts:

1. **What to act on**, the most urgent first. Each finding says what is wrong, what to do, which law or
   document is behind it, and the line in the file.
2. **Each sample**, with how many results are within their limit. Results that were not checked are shown
   one by one, with the reason.
3. **What this check cannot see**, such as the registers of the platform.

| Word | Meaning |
|---|---|
| `HANDELN` | Someone must act by law, for example report an exceeded limit. The text says who. |
| `ABGELEHNT` | The platform rejects the report. |
| `ABLEHNBAR` | The platform can reject the report. |
| `HINWEIS` | Good to know. |

Options: `--all` lists every result and every place of a finding. `--json` is for programs. `--parameters DATEI` reads the
[official parameter list](https://www.xrepository.de/details/urn:xoev-de:xwasser:codeliste:shapth-parameter), and
then pesticides are judged too.

Instead of a file you can give several, a folder or a pattern such as `berichte/*.xml`, also on Windows. The output
then ends with an overview that says for each file what to do. `-` reads from standard input.

| Exit code | Meaning |
|---|---|
| 0 | Nothing found, and every result was compared with its limit |
| 1 | Something found |
| 2 | A file could not be read, or the command is wrong |
| 3 | Nothing found, but not everything could be checked |

With several files the most important one counts, in the order 2, 1, 3, 0.

## In Python

```bash
pip install xwasser
```

```python
import xwasser

report = xwasser.read("bericht.xml")
for finding in xwasser.check(report).findings:
    print(finding)
```

Continue with [Python](@/docs/python.md).

## In Rust

```bash
cargo add xwasser
```

Continue with [Rust](@/docs/rust.md).
