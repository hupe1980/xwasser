//! XWasser, the German standard for drinking-water test reports: read, checked and written.
//!
//! Three verbs do the job: [`read`], [`check`] and [`Report::write`].
//!
//! ```
//! use xwasser::{Report, Severity, Value, Version, check, read};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! // A new report, here with only one result. `read` gives the same type from a file.
//! let mut report = Report::new(Version::V1_0_1, "Mein LIMS", "Mein Labor")?;
//! let code = |code, version| Value::record([("code", code), ("@listVersionID", version)]);
//! report.set("probe[1]/medium", code("1080", "3"))?; // cold drinking water
//! report.set("probe[1]/zeitpunktProbennahme", "2026-06-15T08:00:00+02:00")?;
//! let lead = report.add("probe[1]/analyseergebnisParameter", Value::record([
//!     ("untersuchterParameter", code("15015", "5")),
//!     ("untersuchungswertParameter", "0.012".into()),
//!     ("einheitDesUntersuchungswerts", code("1310", "2")), // mg/l
//! ]))?;
//!
//! let result = check(&report);
//! let first = &result.findings[0];
//! assert_eq!((first.code, first.severity), ("limit-exceeded", Severity::Duty));
//! assert_eq!(first.path, lead);
//! assert!(first.text.starts_with("Blei: 0,012 mg/l, zulässig ist höchstens 0,010 mg/l."));
//!
//! // The path of a finding is where to correct it.
//! let remark = result.findings.iter().find(|f| f.code == "missing-remark").ok_or("none")?;
//! report.set(&remark.path, "Hausanschluss aus Blei")?;
//!
//! let xml = report.write()?;
//! assert_eq!(read(&xml)?.get(&remark.path), Some("Hausanschluss aus Blei"));
//! # Ok(())
//! # }
//! ```
//!
//! # What is promised
//!
//! - [`read`] fails only if the input is no test report. A report with faults reads, and [`check`]
//!   names all of them.
//! - Each result gets a [`Verdict`] and none is left out. If a fact is missing, it is
//!   [`NotChecked`](Verdict::NotChecked), never "within".
//! - What was not changed is written back byte for byte.
//! - Errors and findings do not repeat texts of the report, which can be about people.
//! - No files, no network, no clock: the crate works on bytes.
//!
//! # Names
//!
//! Types and functions are English, and the search of this documentation finds them by the German
//! names of the specification. Paths use these names: see [`Report`]. Messages are in German, because
//! their readers work in German laboratories and waterworks.
#![forbid(unsafe_code)]

/// The examples of the published guides are tested too.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
#[doc = include_str!("../site/content/docs/rust.md")]
struct Guides;

mod check;
mod date;
mod decimal;
mod edit;
mod limits;
mod parameters;
mod report;
mod rules;
mod schema;
mod tree;
mod write;

use std::fmt;

pub use check::{Check, Finding, Judgement, Severity, Verdict, check, check_with};
pub use edit::{EditError, Value};
pub use parameters::{Parameter, Parameters, ParametersError};
pub use report::{Element, Measurement, Report, Sample, Version};
pub use write::WriteError;

/// Reads a test report from a message 2010 in version 1.0.0 or 1.0.1.
///
/// It fails only if the input is not such a message. A report with faults reads, and [`check`] names
/// them all.
pub fn read(xml: &[u8]) -> Result<Report, ReadError> {
    Report::from_tree(tree::Tree::read(xml)?)
}

/// Why the input is not a test report. It never repeats content of the input.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReadError {
    /// Over 100 MB, 5 million elements, or 100 attributes in one element.
    TooLarge,
    /// Nested deeper than 64 elements.
    TooDeep,
    /// Not in UTF-8, or declared as something else.
    NotUtf8,
    /// A document type declaration. It can load other files and is not allowed.
    Dtd,
    /// The end is missing, as after a download that stopped.
    CutOff,
    /// Not well-formed.
    NotXml {
        /// The line, from 1.
        line: u32,
        /// The column, from 1.
        column: u32,
    },
    /// XML, but not of this standard.
    NotXWasser,
    /// A version of the standard other than 1.0.0 and 1.0.1.
    OtherVersion,
    /// A message of the standard other than 2010.
    OtherMessage,
    /// A message 2010 without a test report, such as one with a sampling plan.
    NoReport,
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ReadError::TooLarge => "Die Datei ist zu groß (mehr als 100 MB, 5 Millionen Elemente oder 100 Attribute in einem Element).",
            ReadError::TooDeep => "Die Elemente sind tiefer als 64 Ebenen geschachtelt.",
            ReadError::NotUtf8 => "Die Datei ist nicht in UTF-8.",
            ReadError::Dtd => "Die Datei hat eine Dokumenttyp-Deklaration (DOCTYPE). Das ist nicht erlaubt.",
            ReadError::CutOff => "Die Datei ist nicht vollständig: Das Ende fehlt.",
            ReadError::NotXml { line: 1, column: 1 } => {
                "Das ist keine XML-Datei. Gebraucht wird der Prüfbericht als XWasser-XML, kein PDF."
            }
            ReadError::NotXml { line, column } => {
                return write!(
                    f,
                    "Die Datei ist kein gültiges XML: Fehler in Zeile {line}, Spalte {column}."
                );
            }
            ReadError::NotXWasser => "Die Datei ist keine XWasser-Nachricht.",
            ReadError::OtherVersion => {
                "Diese Version von XWasser wird nicht unterstützt, nur 1.0.0 und 1.0.1."
            }
            ReadError::OtherMessage => {
                "Diese XWasser-Nachricht wird nicht unterstützt, nur vorgang.transportieren.2010."
            }
            ReadError::NoReport => "Die Nachricht enthält keinen Prüfbericht.",
        })
    }
}

impl std::error::Error for ReadError {}
