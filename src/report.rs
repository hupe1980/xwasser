//! The test report: its paths, samples and results.

use std::collections::HashMap;
use std::fmt;

use crate::ReadError;
use crate::schema::{self, Kind};
use crate::tree::{Id, ROOT, Space, State, Tree, trim};

/// The version of the standard, taken from the file. There is no default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Version {
    /// 1.0.0
    V1_0_0,
    /// 1.0.1
    V1_0_1,
}

impl Version {
    /// `1.0.0` or `1.0.1`.
    pub fn as_str(self) -> &'static str {
        match self {
            Version::V1_0_0 => "1.0.0",
            Version::V1_0_1 => "1.0.1",
        }
    }

    pub(crate) fn namespace(self) -> &'static str {
        match self {
            Version::V1_0_0 => "https://gitlab.opencode.de/akdb/xoev/xwasser/-/raw/main/V1_0_0",
            Version::V1_0_1 => "https://gitlab.opencode.de/akdb/xoev/xwasser/-/raw/main/V1_0_1",
        }
    }

    pub(crate) fn from_namespace(namespace: &str) -> Result<Self, ReadError> {
        for version in [Version::V1_0_0, Version::V1_0_1] {
            if version.namespace() == namespace {
                return Ok(version);
            }
        }
        let known = Version::V1_0_0.namespace().trim_end_matches("V1_0_0");
        Err(if namespace.starts_with(known) { ReadError::OtherVersion } else { ReadError::NotXWasser })
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for Version {
    type Err = ReadError;

    fn from_str(text: &str) -> Result<Self, ReadError> {
        match text {
            "1.0.0" => Ok(Version::V1_0_0),
            "1.0.1" => Ok(Version::V1_0_1),
            _ => Err(ReadError::OtherVersion),
        }
    }
}

/// A test report (`Prüfbericht`) in a message 2010. It keeps its source: what is not changed is
/// written back byte for byte.
///
/// Every element has a path with the names of the specification, counted from 1:
/// `probe[1]/analyseergebnisParameter[4]/kommentar`. It starts at the test report; with a leading `/`
/// at the message: `/nachrichtenkopf.g2g/leser/name`. `@id` at the end is an attribute. The number may
/// be left out if there is only one.
#[derive(Debug, Clone)]
#[doc(alias = "Pruefbericht")]
pub struct Report {
    pub(crate) tree: Tree,
    pub(crate) body: Id,
}

/// Where a path leads: an element and maybe one of its attributes.
pub(crate) type Place<'p> = (Id, Option<&'p str>);

/// One step of a path: a name and its number.
pub(crate) fn steps(path: &str) -> impl Iterator<Item = Option<(&str, Option<usize>)>> {
    path.split('/').map(|step| match step.strip_suffix(']') {
        None if step.is_empty() || step.contains(['[', '@']) => None,
        None => Some((step, None)),
        Some(step) => {
            let (name, number) = step.split_once('[')?;
            let number = number.parse().ok().filter(|n| *n > 0)?;
            (!name.is_empty()).then_some((name, Some(number)))
        }
    })
}

/// Splits a path into its start, the elements and the attribute.
pub(crate) fn split(path: &str) -> (bool, &str, Option<&str>) {
    let (from_message, path) = path.strip_prefix('/').map_or((false, path), |rest| (true, rest));
    match path.rsplit_once('/') {
        Some((path, last)) if last.starts_with('@') => (from_message, path, last.strip_prefix('@')),
        _ => match path.strip_prefix('@') {
            Some(attribute) => (from_message, "", Some(attribute)),
            None => (from_message, path, None),
        },
    }
}

impl Report {
    pub(crate) fn from_tree(tree: Tree) -> Result<Self, ReadError> {
        let content = tree.child(ROOT, "vorgang").and_then(|id| tree.child(id, "vorgangType"));
        let body = content.and_then(|id| tree.child(id, "pruefbericht")).ok_or(ReadError::NoReport)?;
        Ok(Report { tree, body })
    }

    /// The version of the standard this report is written in.
    pub fn version(&self) -> Version {
        self.tree.version
    }

    pub(crate) fn find<'p>(&self, path: &'p str) -> Option<Place<'p>> {
        let (from_message, elements, attribute) = split(path);
        let mut at = if from_message { ROOT } else { self.body };
        if !elements.is_empty() {
            for step in steps(elements) {
                let (name, number) = step?;
                let mut found = self.tree.named(at, name);
                at = match number {
                    Some(number) => found.nth(number - 1)?,
                    None => found.next().filter(|_| found.next().is_none())?,
                };
            }
        }
        Some((at, attribute))
    }

    /// The text at a path, the code of an element with a code, or the value of an attribute.
    /// `None` if there is nothing, or if a number is missing in the path and there are several.
    ///
    /// ```
    /// # fn show(report: &xwasser::Report) {
    /// report.get("titel");
    /// report.get("probe[1]/medium"); // the code, such as "1080"
    /// report.get("probe[1]/@id");
    /// # }
    /// ```
    pub fn get(&self, path: &str) -> Option<&str> {
        match self.find(path)? {
            (id, None) => self.tree.value(id),
            (id, Some(attribute)) => self.tree.attribute(id, attribute),
        }
    }

    /// The element at a path; `""` is the test report and `"/"` the message.
    pub fn element(&self, path: &str) -> Option<Element<'_>> {
        match self.find(path)? {
            (id, None) => Some(Element { report: self, id }),
            _ => None,
        }
    }

    /// Every element a path leads to: without a number at its end, all with that name.
    pub fn elements(&self, path: &str) -> Vec<Element<'_>> {
        let (above, name) = path.rsplit_once('/').map_or(("", path), |(above, name)| (above, name));
        // `/vorgang` is in the message, not in the report.
        let above = if above.is_empty() && path.starts_with('/') { "/" } else { above };
        if name.is_empty() || name.contains(['[', '@']) {
            return self.element(path).into_iter().collect();
        }
        let Some((id, None)) = self.find(above) else { return Vec::new() };
        self.tree.named(id, name).map(|id| Element { report: self, id }).collect()
    }

    /// The samples in the order of the report.
    #[doc(alias = "Probe")]
    pub fn samples(&self) -> impl Iterator<Item = Sample<'_>> {
        let mut points: HashMap<&str, Option<Point<'_>>> = HashMap::new();
        for id in self.tree.named(self.body, "probennahmestelle") {
            if let Some(name) = self.tree.attribute(id, "id").map(trim) {
                // Two with the same id: nobody knows which one is meant.
                points.entry(name).and_modify(|point| *point = None).or_insert_with(|| Some(self.point(id)));
            }
        }
        self.tree.named(self.body, "probe").enumerate().map(move |(index, id)| {
            let name = self.tree.child(id, "probennahmestelle").map(|id| trim(self.tree.text(id)));
            let point = name.and_then(|name| points.get(name).copied().flatten());
            Sample { report: self, id, number: index + 1, point }
        })
    }

    fn point(&self, id: Id) -> Point<'_> {
        let mut all = self.tree.named(id, "mediumAnDerProbennahmestelle").map(|id| self.tree.coded(id));
        let water = all.next().filter(|first| all.all(|other| other == *first));
        let place = self.tree.child(id, "kategorieProbennahmestelle").map(|id| self.tree.coded(id));
        let place = place.filter(|_| self.tree.repeated(id, &["kategorieProbennahmestelle"]).is_none());
        Point { id, water, place }
    }
}

/// An element of the message, for whatever has no property of its own.
#[derive(Debug, Clone, Copy)]
pub struct Element<'a> {
    pub(crate) report: &'a Report,
    pub(crate) id: Id,
}

impl<'a> Element<'a> {
    /// The name without a prefix.
    pub fn name(&self) -> &'a str {
        self.report.tree.name(self.id)
    }

    /// The path that leads to it, as described at [`Report`].
    pub fn path(&self) -> String {
        let tree = &self.report.tree;
        let mut steps = Vec::new();
        let mut at = self.id;
        while at != ROOT && at != self.report.body {
            let step = tree.step(at);
            let bare = !step.ends_with(']') && schema::is_repeatable(tree, at);
            steps.push(if bare { format!("{step}[1]") } else { step });
            at = tree.node(at).parent;
        }
        steps.reverse();
        let path = steps.join("/");
        if at == self.report.body { path } else { format!("/{path}") }
    }

    /// The text directly in the element.
    pub fn text(&self) -> &'a str {
        self.report.tree.text(self.id)
    }

    /// The names and values of the attributes that have no namespace.
    pub fn attributes(&self) -> impl Iterator<Item = (&'a str, &'a str)> + use<'a> {
        let source = self.report.tree.source.as_str();
        let attributes = self.report.tree.node(self.id).attributes.iter();
        attributes
            .filter(|a| a.space == Space::None && a.state != State::Removed)
            .map(move |a| (a.name.get(source), a.value.get(source)))
    }

    /// The child elements in their order, also those the standard does not have.
    pub fn children(&self) -> impl Iterator<Item = Element<'a>> + use<'a> {
        let report = self.report;
        report.tree.node(self.id).children.iter().map(move |id| Element { report, id: *id })
    }

    /// Whether the standard allows this element more than once, so that it is one of a list.
    #[doc(hidden)]
    pub fn is_repeatable(&self) -> bool {
        schema::is_repeatable(&self.report.tree, self.id)
    }

    /// Whether the standard has attributes or elements in it, instead of a text.
    #[doc(hidden)]
    pub fn is_record(&self) -> bool {
        matches!(schema::kind_of(&self.report.tree, self.id), Some(Kind::Complex(_)))
    }

    /// The code, if this is an element with a code.
    pub fn code(&self) -> Option<&'a str> {
        let tree = &self.report.tree;
        match schema::kind_of(tree, self.id) {
            Some(Kind::Complex(of)) if of.is_code() => {
                tree.child(self.id, "code").map(|code| tree.text(code))
            }
            _ => None,
        }
    }
}

/// A sampling point, looked at once for all samples taken there.
#[derive(Debug, Clone, Copy)]
struct Point<'a> {
    id: Id,
    water: Option<&'a str>,
    place: Option<&'a str>,
}

/// A sample (`Probe`).
#[derive(Debug, Clone, Copy)]
#[doc(alias = "Probe")]
pub struct Sample<'a> {
    pub(crate) report: &'a Report,
    pub(crate) id: Id,
    number: usize,
    point: Option<Point<'a>>,
}

impl<'a> Sample<'a> {
    fn get(&self, name: &str) -> Option<&'a str> {
        self.report.tree.child(self.id, name).map(|id| self.report.tree.coded(id))
    }

    /// Its number in the report, from 1.
    pub fn number(&self) -> usize {
        self.number
    }

    /// `probe[1]`
    pub fn path(&self) -> String {
        format!("probe[{}]", self.number)
    }

    /// When it was taken, as written.
    #[doc(alias = "zeitpunktProbennahme")]
    pub fn taken_at(&self) -> Option<&'a str> {
        self.get("zeitpunktProbennahme")
    }

    /// The sampling point the sample refers to; `None` also if two have the same `id`.
    #[doc(alias = "probennahmestelle")]
    pub fn sampling_point(&self) -> Option<Element<'a>> {
        self.point.map(|point| Element { report: self.report, id: point.id })
    }

    /// The code of the kind of water: of the sample, or else of the sampling point if that names only one.
    #[doc(alias = "medium")]
    pub fn water(&self) -> Option<&'a str> {
        self.get("medium").or_else(|| self.point?.water)
    }

    /// The code of the kind of sampling point, such as `1050` for the outlet of the waterworks.
    #[doc(alias = "kategorieProbennahmestelle")]
    pub fn place(&self) -> Option<&'a str> {
        self.point?.place
    }

    /// The measured parameters in the order of the report.
    #[doc(alias = "analyseergebnisParameter")]
    pub fn results(&self) -> impl Iterator<Item = Measurement<'a>> + use<'a> {
        let (report, sample) = (self.report, self.number);
        let results = report.tree.named(self.id, "analyseergebnisParameter").enumerate();
        results.map(move |(index, id)| Measurement { report, id, sample, number: index + 1 })
    }
}

/// One measured parameter of a sample (`analyseergebnisParameter`). Codes and numbers are as written;
/// a code is empty if its element is there without one.
#[derive(Debug, Clone, Copy)]
#[doc(alias = "analyseergebnisParameter")]
pub struct Measurement<'a> {
    pub(crate) report: &'a Report,
    pub(crate) id: Id,
    sample: usize,
    number: usize,
}

impl<'a> Measurement<'a> {
    pub(crate) fn get(&self, name: &str) -> Option<&'a str> {
        self.report.tree.child(self.id, name).map(|id| self.report.tree.coded(id))
    }

    /// `probe[1]/analyseergebnisParameter[4]`
    pub fn path(&self) -> String {
        format!("probe[{}]/analyseergebnisParameter[{}]", self.sample, self.number)
    }

    /// The code of the parameter, such as `15015` for lead.
    #[doc(alias = "untersuchterParameter")]
    pub fn parameter(&self) -> Option<&'a str> {
        self.get("untersuchterParameter")
    }

    /// The number as written. "Below" is not in it but in [`qualifier`](Self::qualifier).
    #[doc(alias = "untersuchungswertParameter")]
    pub fn value(&self) -> Option<&'a str> {
        self.get("untersuchungswertParameter").filter(|value| !value.is_empty())
    }

    /// The code of the unit.
    #[doc(alias = "einheitDesUntersuchungswerts")]
    pub fn unit(&self) -> Option<&'a str> {
        self.get("einheitDesUntersuchungswerts")
    }

    /// The code that says how to read the value, such as `1010` for "below the limit of quantification".
    #[doc(alias = "ergaenzungZumUntersuchungswertParameter")]
    pub fn qualifier(&self) -> Option<&'a str> {
        self.get("ergaenzungZumUntersuchungswertParameter")
    }

    /// The code of the laboratory's own rating.
    #[doc(alias = "bewertungUntersuchungswert")]
    pub fn rating(&self) -> Option<&'a str> {
        self.get("bewertungUntersuchungswert")
    }

    /// The remark on an exceeded limit.
    #[doc(alias = "parameterauffaelligkeit")]
    pub fn remark(&self) -> Option<&'a str> {
        self.get("parameterauffaelligkeit")
    }
}
