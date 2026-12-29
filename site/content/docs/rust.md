+++
title = "Rust"
description = "The crate: read, check and write reports from bytes, with one dependency."
weight = 70

[extra]
seo_title = "Read, check and write XWasser reports in Rust"
+++

```bash
cargo add xwasser
```

Rust 1.85 or later. The crate works on bytes: it opens no files, uses no network and no clock, and has no `unsafe`.
Its only dependency is the XML parser `roxmltree`.

```rust,no_run
use xwasser::Verdict;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut report = xwasser::read(&std::fs::read("bericht.xml")?)?;
    let result = xwasser::check(&report);

    for finding in &result.findings {
        println!("{} {} {finding}", finding.code, finding.path);
    }
    for judgement in result.results.iter().filter(|j| j.verdict == Verdict::NotChecked) {
        println!("{}: {}", judgement.path, judgement.reason.as_deref().unwrap_or_default());
    }

    report.set("probe[1]/kommentar", "Nachprobe folgt")?;
    std::fs::write("bericht-neu.xml", report.write()?)?;
    Ok(())
}
```

`check_with` takes the official parameter list as well, and then pesticides are judged too:

```rust,no_run
use xwasser::{Check, Parameters, Report, check_with};

fn with_pesticides(report: &Report) -> Result<Check, Box<dyn std::error::Error>> {
    let parameters = Parameters::read(&std::fs::read("shapth-parameter_5.xml")?)?;
    Ok(check_with(report, &parameters))
}
```

[A corrected report](@/docs/python.md#send-a-corrected-report) needs the same steps as in Python. The new UUID and the
time come from you, as the crate has neither clock nor chance:

```rust
use xwasser::{EditError, Report};

fn correct(report: &mut Report, version: i64, uuid: &str, now: &str, changed: &str) -> Result<(), EditError> {
    let header = "/nachrichtenkopf.g2g/identifikation.nachricht";
    report.set(&format!("{header}/nachrichtenUUID"), uuid)?;
    report.set(&format!("{header}/erstellungszeitpunkt"), now)?;
    report.set("versionsnummer", version)?;
    report.set("korrekturvermerk", "Blei in Probe 1 neu bestimmt.")?;
    report.set(&format!("{changed}/wurdeDerParameterKorrigiert"), true)
}
```

`get` gives `None` for what is not there. `report.knows(path)` tells an element that is only missing from a slip in the
path, and says which name may be meant.

Paths, records and the meaning of a check are the same as in [Python](@/docs/python.md), and the
[API documentation](https://docs.rs/xwasser) has the details. Its search also finds the German names of the
specification.
