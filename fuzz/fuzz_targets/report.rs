//! Input: a path, a value and a report, each on its own line; without a report a new one is used.
//!
//! ```sh
//! cargo +nightly fuzz run report -- -max_total_time=300
//! ```
#![no_main]

use libfuzzer_sys::fuzz_target;
use xwasser::{Parameters, Report, Version, check, read};

fuzz_target!(|data: &[u8]| {
    let _ = Parameters::read(data);
    let mut parts = data.splitn(3, |b| *b == b'\n');
    let mut text = || std::str::from_utf8(parts.next().unwrap_or_default()).unwrap_or_default();
    let (path, value) = (text(), text());
    let mut report = match parts.next() {
        Some(xml) if !xml.is_empty() => {
            let Ok(report) = read(xml) else { return };
            assert_eq!(report.write().as_deref(), Ok(xml), "not changed is the same");
            report
        }
        _ => Report::new(Version::V1_0_1, "Test", "Test").unwrap(),
    };
    let findings = check(&report).findings;
    let before = report.write();
    if report.set(path, value).is_err() && report.add(path, value).is_err() && report.remove(path).is_err() {
        assert_eq!(report.write(), before, "a refused edit changes nothing");
    } else if let Some(text) = report.get(path).map(str::to_owned) {
        if let Ok(xml) = report.write() {
            let again = read(&xml).expect("what is written reads");
            assert_eq!(again.get(path), Some(text.as_str()), "an edit comes back");
        }
    }
    // The path of a finding works for an edit, and leaves the report readable.
    for finding in findings.iter().take(8) {
        let _ = report.set(&finding.path, value);
    }
    let _ = check(&report);
    if let Ok(xml) = report.write() {
        read(&xml).expect("what is written reads");
    }
});
