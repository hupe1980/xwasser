//! What a check says.

use std::fmt::{self, Write};

use crate::parameters::Parameters;
use crate::report::Report;
use crate::tree::Id;
use crate::{limits, rules, schema};

/// Checks a report: every result against the limits of the drinking water ordinance (TrinkwV), and
/// the message against the structure of the standard and the Business Rules of the platform SHAPTH.
///
/// Texts are in German, because their readers are; codes and names are for programs.
pub fn check(report: &Report) -> Check {
    run(report, None)
}

/// Like [`check`], with the official parameter list: pesticides are judged too, and parameters that
/// are not in the list are found.
pub fn check_with(report: &Report, parameters: &Parameters) -> Check {
    run(report, Some(parameters))
}

fn run(report: &Report, parameters: Option<&Parameters>) -> Check {
    let mut findings = Findings { report, line_starts: None, list: Vec::new() };
    let mut not_run = Vec::new();
    let limits = limits::check(report, parameters, &mut findings, &mut not_run);
    schema::check(report, parameters, &mut findings, &mut not_run);
    rules::check(report, &limits, &mut findings, &mut not_run);
    let mut findings = findings.list;
    findings.sort_by_key(|f| f.severity);
    Check { results: limits.results, findings, not_run, complete: limits.complete }
}

/// The outcome of [`check`].
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Check {
    /// One entry for each measured parameter, in the order of the report; none is left out.
    pub results: Vec<Judgement>,
    /// What to act on, the most urgent first.
    pub findings: Vec<Finding>,
    /// Checks that did not run or cannot, each said once.
    pub not_run: Vec<String>,
    complete: bool,
}

impl Check {
    /// Whether every limit was compared: there are results, none of them is
    /// [`NotChecked`](Verdict::NotChecked), and the sums with a limit were judged too. What no check of
    /// one report can see is in [`not_run`](Self::not_run) and does not count here.
    pub fn is_complete(&self) -> bool {
        self.complete
    }

    /// Whether there is nothing to act on: no finding but notes. See also
    /// [`is_complete`](Self::is_complete): not checked is not clean.
    pub fn is_clean(&self) -> bool {
        self.findings.iter().all(|f| f.severity == Severity::Note)
    }

    /// Everything as one JSON object, with the names used here. What is missing is `null`.
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        let _ = write!(out, "{{\"is_clean\":{},\"is_complete\":{}", self.is_clean(), self.is_complete());
        list(&mut out, "findings", &self.findings, |out, f| {
            let _ = write!(out, "{{\"line\":{}", f.line.map_or("null".into(), |line| line.to_string()));
            field(out, "code", Some(f.code));
            field(out, "severity", Some(f.severity.as_str()));
            field(out, "path", Some(&f.path));
            field(out, "source", Some(f.source));
            field(out, "text", Some(&f.text));
            out.push('}');
        });
        list(&mut out, "results", &self.results, |out, r| {
            let _ = write!(out, "{{\"sample\":{}", r.sample);
            field(out, "path", Some(&r.path));
            field(out, "taken_at", r.taken_at.as_deref());
            field(out, "parameter", r.parameter.as_deref());
            field(out, "name", r.name.as_deref());
            field(out, "value", r.value.as_deref());
            field(out, "qualifier", r.qualifier.as_deref());
            field(out, "unit", r.unit.as_deref());
            field(out, "measured", r.measured.as_deref());
            field(out, "verdict", Some(r.verdict.as_str()));
            field(out, "limit", r.limit.as_deref());
            field(out, "source", r.source);
            field(out, "reason", r.reason.as_deref());
            out.push('}');
        });
        list(&mut out, "not_run", &self.not_run, |out, reason| string(out, reason));
        out.push('}');
        out
    }
}

fn list<T>(out: &mut String, name: &str, items: &[T], one: impl Fn(&mut String, &T)) {
    let _ = write!(out, ",\"{name}\":[");
    for (number, item) in items.iter().enumerate() {
        if number > 0 {
            out.push(',');
        }
        one(out, item);
    }
    out.push(']');
}

fn field(out: &mut String, name: &str, value: Option<&str>) {
    let _ = write!(out, ",\"{name}\":");
    match value {
        Some(value) => string(out, value),
        None => out.push_str("null"),
    }
}

fn string(out: &mut String, value: &str) {
    out.push('"');
    for c in value.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            '\0'..='\x1f' => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            _ => out.push(c),
        }
    }
    out.push('"');
}

/// What the ordinance says about one result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Verdict {
    /// Within every limit that can apply.
    Within,
    /// Beyond every limit that can apply; for Legionella, the value is reached.
    Exceeded,
    /// The ordinance has no number for this but a requirement in words, such as "without abnormal change",
    /// and the laboratory rated it. If it is not met, there is a finding.
    ByLaboratory,
    /// The ordinance has no limit for this.
    NoLimit,
    /// Not judged; [`Judgement::reason`] says why. This is never "fine".
    NotChecked,
}

impl Verdict {
    /// `within`, `exceeded`, `by-laboratory`, `no-limit` or `not-checked`.
    pub fn as_str(self) -> &'static str {
        match self {
            Verdict::Within => "within",
            Verdict::Exceeded => "exceeded",
            Verdict::ByLaboratory => "by-laboratory",
            Verdict::NoLimit => "no-limit",
            Verdict::NotChecked => "not-checked",
        }
    }
}

/// The verdict on one result. It has no free text of the report.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Judgement {
    /// Where the result is, as in [`Report`].
    pub path: String,
    /// The number of the sample in the report, from 1.
    pub sample: usize,
    /// When the sample was taken, as written; `None` if the time is missing or no time.
    pub taken_at: Option<String>,
    /// The code of the parameter; `None` if it is missing or no code.
    pub parameter: Option<String>,
    /// The name from the ordinance or the parameter list.
    pub name: Option<String>,
    /// The number as written, such as `0.010`; `None` if it is missing or no number. What it means is
    /// in the qualifier.
    pub value: Option<String>,
    /// The code that says how to read the number, such as `1010` for "below the limit of quantification".
    pub qualifier: Option<String>,
    /// The code of the unit.
    pub unit: Option<String>,
    /// Number, sign and unit in German form, for people: `< 0,010 mg/l`.
    pub measured: Option<String>,
    /// The verdict.
    pub verdict: Verdict,
    /// The limit in German form, such as `höchstens 0,010 mg/l`.
    pub limit: Option<String>,
    /// Where the limit is written.
    pub source: Option<&'static str>,
    /// Why the result was not compared with a number.
    pub reason: Option<String>,
}

/// How urgent a finding is, the most urgent first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    /// Someone must act by law.
    Duty,
    /// The platform rejects the message.
    Reject,
    /// The platform can reject the message.
    MayReject,
    /// Good to know.
    Note,
}

impl Severity {
    /// `duty`, `reject`, `may-reject` or `note`.
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Duty => "duty",
            Severity::Reject => "reject",
            Severity::MayReject => "may-reject",
            Severity::Note => "note",
        }
    }
}

/// Something to act on. It names elements, codes and numbers, never free text of the report.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Finding {
    /// For programs, such as `limit-exceeded`. A code keeps its meaning and is never used again for
    /// another one.
    pub code: &'static str,
    /// How urgent it is.
    pub severity: Severity,
    /// The element or attribute to act on; [`Report::set`] takes it as it is, also if it is missing.
    pub path: String,
    /// The line in the source, from 1; for something missing, that of the element it belongs to.
    /// `None` for an element added since.
    pub line: Option<usize>,
    /// The law or document behind it.
    pub source: &'static str,
    /// What is wrong and what to do, in German.
    pub text: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.text, self.source)
    }
}

/// Collects findings and knows the lines.
pub(crate) struct Findings<'a> {
    report: &'a Report,
    line_starts: Option<Vec<usize>>,
    list: Vec<Finding>,
}

impl Findings<'_> {
    /// Whether someone must act by law.
    pub(crate) fn any_duty(&self) -> bool {
        self.list.iter().any(|f| f.severity == Severity::Duty)
    }

    pub(crate) fn add(
        &mut self,
        code: &'static str,
        severity: Severity,
        (id, path): (Id, String),
        source: &'static str,
        text: String,
    ) {
        let line = self.report.tree.node(id).span().map(|span| {
            let starts = self.line_starts.get_or_insert_with(|| {
                self.report.tree.source.match_indices('\n').map(|(at, _)| at).collect()
            });
            starts.partition_point(|at| *at < span.start) + 1
        });
        self.list.push(Finding { code, severity, path, line, source, text });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_text_is_a_json_string() {
        let mut out = String::new();
        super::string(&mut out, "\"a\\b\"\n\u{1}ü</script>");
        assert_eq!(out, r#""\"a\\b\"\u000a\u0001ü</script>""#);
    }
}
