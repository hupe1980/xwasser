//! Changing a report and making a new one.

use std::fmt;

use crate::report::{Report, Version, split, steps};
use crate::schema::{self, Kind, Particle, Type, join};
use crate::tree::{Attribute, Id, MAX_DEPTH, Node, ROOT, Space, State, Str, Tree};

/// What to write: a text, a record with the names of the specification, or a list of them.
///
/// For an element with a code, a text is its code, and the address and version of the code list come
/// from the standard where it fixes them. In a record, `@name` is an attribute.
///
/// ```
/// use xwasser::Value;
///
/// let unit = Value::from("1310");
/// let parameter = Value::record([("code", "15015"), ("name", "Blei"), ("@listVersionID", "5")]);
/// let methods = Value::list(["1010", "3190"]);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// Text, a number or a code, as it is to be written.
    Text(String),
    /// Elements by name, in any order.
    Record(Vec<(String, Value)>),
    /// Several elements with the same name.
    List(Vec<Value>),
}

impl Value {
    /// A record from names and values.
    pub fn record<N: Into<String>, V: Into<Value>>(fields: impl IntoIterator<Item = (N, V)>) -> Self {
        Value::Record(fields.into_iter().map(|(name, value)| (name.into(), value.into())).collect())
    }

    /// A list of values.
    pub fn list<V: Into<Value>>(values: impl IntoIterator<Item = V>) -> Self {
        Value::List(values.into_iter().map(Into::into).collect())
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Value::Text(text.into())
    }
}

impl From<String> for Value {
    fn from(text: String) -> Self {
        Value::Text(text)
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Value::Text(value.to_string())
    }
}

macro_rules! from_number {
    ($($number:ty)*) => {$(
        impl From<$number> for Value {
            fn from(value: $number) -> Self {
                Value::Text(value.to_string())
            }
        }
    )*};
}

from_number!(i32 u32 i64 u64);

/// Why a change was refused. The report is as it was before.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum EditError {
    /// The path is not written as described at [`Report`].
    Path {
        /// The path given.
        path: String,
    },
    /// The standard has no such element or attribute there.
    Unknown {
        /// The path given, up to the unknown name.
        path: String,
        /// A name of the standard that is close to it.
        similar: Option<&'static str>,
    },
    /// There is nothing at this path.
    NotFound {
        /// The path given.
        path: String,
    },
    /// There are several; the path needs a number such as `[2]`.
    Ambiguous {
        /// The path given.
        path: String,
    },
    /// The standard allows it only once.
    TooMany {
        /// The path given.
        path: String,
    },
    /// The version of this code list is not fixed: `@listVersionID` must be given.
    ListVersion {
        /// The element with the code.
        path: String,
        /// The address of the list, if the standard names it.
        list: Option<&'static str>,
    },
    /// The value is a text where a record belongs, or the other way round.
    Shape {
        /// The element.
        path: String,
        /// Whether a record is expected.
        record: bool,
    },
    /// The standard fixes the value of this attribute.
    Fixed {
        /// The attribute.
        path: String,
        /// Its value.
        value: &'static str,
    },
    /// XML cannot hold this character.
    Character {
        /// The element or attribute.
        path: String,
        /// The code point.
        code: u32,
    },
    /// The test report itself, or an element around it, cannot be replaced or removed.
    Protected,
    /// More elements or a deeper nesting than a report can have.
    TooLarge,
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EditError::Path { path } => write!(f, "{path}: Kein gültiger Pfad, etwa probe[1]/titelProbe."),
            EditError::Unknown { path, similar } => {
                write!(f, "{path}: Das gibt es im Standard an dieser Stelle nicht.")?;
                similar.map_or(Ok(()), |name| write!(f, " Gemeint ist vielleicht {name}."))
            }
            EditError::NotFound { path } => write!(f, "{path}: Das gibt es im Bericht nicht."),
            EditError::Ambiguous { path } => {
                write!(f, "{path}: Das gibt es mehrmals. Der Pfad braucht eine Nummer, etwa [1].")
            }
            EditError::TooMany { path } => write!(f, "{path}: Das darf es hier nur einmal geben."),
            EditError::ListVersion { path, list } => {
                write!(f, "{path}: Hier fehlt die Version der Codeliste")?;
                list.map_or(Ok(()), |list| write!(f, " {list}"))?;
                f.write_str(". Statt nur des Codes: {\"code\": …, \"@listVersionID\": …}.")
            }
            EditError::Shape { path, record: true } => {
                write!(f, "{path}: Hier werden Unterelemente erwartet, kein Text.")
            }
            EditError::Shape { path, record: false } => write!(f, "{path}: Hier wird ein Text erwartet."),
            EditError::Fixed { path, value } => write!(f, "{path}: Hier ist nur „{value}“ erlaubt."),
            EditError::Character { path, code } => {
                write!(f, "{path}: Das Zeichen U+{code:04X} ist in XML nicht erlaubt.")
            }
            EditError::Protected => {
                f.write_str("Der Prüfbericht selbst kann nicht ersetzt oder entfernt werden.")
            }
            EditError::TooLarge => {
                f.write_str("Der Bericht hätte zu viele oder zu tief geschachtelte Elemente.")
            }
        }
    }
}

impl std::error::Error for EditError {}

type Edit<T> = Result<T, EditError>;

fn unknown<T>(path: String, names: impl Iterator<Item = &'static str>, name: &str) -> Edit<T> {
    let (distance, similar) = names.map(|n| (distance(n, name), n)).min().unwrap_or((usize::MAX, ""));
    let similar = (distance <= name.len() / 4 + 1).then_some(similar);
    Err(EditError::Unknown { path, similar })
}

/// How many letters differ, without regard to case.
fn distance(a: &str, b: &str) -> usize {
    if a.len().abs_diff(b.len()) > 16 {
        return usize::MAX;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.bytes().enumerate() {
        let mut before = i;
        let mut left = i + 1;
        for (cell, y) in row.iter_mut().skip(1).zip(b.bytes()) {
            let changed = before + usize::from(!x.eq_ignore_ascii_case(&y));
            before = *cell;
            left = changed.min(left + 1).min(before + 1);
            *cell = left;
        }
        if let Some(first) = row.first_mut() {
            *first = i + 1;
        }
    }
    row.last().copied().unwrap_or(usize::MAX)
}

fn allowed(text: &str, path: &str) -> Edit<()> {
    let forbidden = |c: &char| !matches!(c, '\t' | '\n' | '\r' | ' '..='\u{fffd}' | '\u{10000}'..);
    match text.chars().find(forbidden) {
        Some(c) => Err(EditError::Character { path: path.into(), code: c.into() }),
        None => Ok(()),
    }
}

/// Where the value of an edit goes.
enum Spot {
    /// An element that is there.
    There(Id),
    /// A new one, or a chain of them: the element that is there, the first new one, and the last.
    New { parent: Id, first: Id, last: Id },
}

impl Tree {
    fn complex(&self, id: Id, path: &str) -> Edit<&'static Type> {
        match schema::kind_of(self, id) {
            Some(Kind::Complex(of)) => Ok(of),
            _ => Err(EditError::Unknown { path: path.into(), similar: None }),
        }
    }

    /// The place of a child in the standard; an error if the standard has none.
    fn particle(&self, parent: Id, name: &str, path: &str) -> Edit<&'static Particle> {
        let Some(Kind::Complex(of)) = schema::kind_of(self, parent) else {
            return Err(EditError::Unknown { path: join(path, name), similar: None });
        };
        match of.child(name) {
            Some((_, particle)) => Ok(particle),
            None => unknown(join(path, name), of.children.iter().map(|p| p.name), name),
        }
    }

    /// A new element that its parent does not know yet.
    fn sprout(&mut self, parent: Id, particle: &'static Particle) -> Edit<Id> {
        let default_space = self.node(parent).default_space;
        self.push(Node::new(parent, particle.name, particle.space, default_space)).ok_or(EditError::TooLarge)
    }

    /// Puts a new element at its place in the order of the standard. It cannot fail. Whoever attaches
    /// it to an element of the report marks that one with `touch`.
    fn attach(&mut self, id: Id) {
        let parent = self.node(id).parent;
        let order = match schema::kind_of(self, parent) {
            Some(Kind::Complex(of)) => Some(of),
            _ => None,
        };
        let place =
            |tree: &Tree, id: Id| order.and_then(|of| of.child(tree.name(id))).map(|(index, _)| index);
        let own = place(self, id);
        // From the end, because elements are mostly added in their order.
        let children = &self.node(parent).children;
        let after =
            children.iter().rposition(|child| place(self, *child).is_some_and(|index| Some(index) <= own));
        self.node_mut(parent).children.insert(after.map_or(0, |at| at + 1), id);
    }

    fn detach(&mut self, id: Id) {
        self.detach_all(self.node(id).parent, &[id]);
    }

    /// Takes children out of an element, given in their order there, in one pass.
    fn detach_all(&mut self, parent: Id, ids: &[Id]) {
        let spans: Vec<_> = ids.iter().filter_map(|id| self.node(*id).span()).collect();
        let mut next = ids.iter().peekable();
        let owner = self.node_mut(parent);
        owner.children.retain(|child| next.next_if_eq(&child).is_none());
        owner.removed.extend(spans.into_iter().map(|span| (span.start, span.end)));
        owner.removed.sort_unstable();
        self.touch(parent);
    }

    fn touch(&mut self, mut id: Id) {
        loop {
            let node = self.node_mut(id);
            node.changed = true;
            if id == ROOT {
                return;
            }
            id = node.parent;
        }
    }

    fn write_text(&mut self, id: Id, text: &str) {
        if self.text(id) == text {
            return; // a signed report is not changed by what it already says
        }
        let node = self.node_mut(id);
        node.text = Str::Owned(text.into());
        node.text_changed = true;
        self.touch(id);
    }

    /// Whether the value is another one than before.
    fn write_attribute(
        &mut self,
        id: Id,
        of: &'static Type,
        name: &str,
        value: &Value,
        path: &str,
    ) -> Edit<bool> {
        let path = join(path, &format!("@{name}"));
        let Some(rule) = of.attribute(name) else {
            return unknown(path, of.attributes.iter().map(|a| a.name), name);
        };
        let Value::Text(text) = value else { return Err(EditError::Shape { path, record: false }) };
        if let Some(value) = rule.fixed.filter(|fixed| fixed != text) {
            return Err(EditError::Fixed { path, value });
        }
        allowed(text, &path)?;
        let changed = self.attribute(id, name) != Some(text);
        if changed {
            self.put_attribute(id, rule.name, Str::Owned(text.as_str().into()));
        }
        Ok(changed)
    }

    fn put_attribute(&mut self, id: Id, name: &'static str, value: Str) {
        let node = self.nodes_and_source(id);
        let (attributes, source) = node;
        match attributes.iter_mut().find(|a| a.space == Space::None && a.name.get(source) == name) {
            Some(attribute) => {
                attribute.value = value;
                attribute.state = State::Changed;
            }
            None => attributes.push(Attribute {
                name: Str::Static(name),
                space: Space::None,
                value,
                span: None,
                state: State::Changed,
            }),
        }
    }

    /// Fills a new element. Nothing that is in the report changes, so a failure leaves no trace.
    fn fill(&mut self, id: Id, value: &Value, path: &str) -> Edit<()> {
        self.fill_at(id, value, path, self.depth(id))
    }

    fn fill_at(&mut self, id: Id, value: &Value, path: &str, depth: usize) -> Edit<()> {
        if depth > MAX_DEPTH {
            return Err(EditError::TooLarge);
        }
        let of = match (schema::kind_of(self, id), value) {
            (Some(Kind::Simple(_)), Value::Text(text)) => {
                allowed(text, path)?;
                self.node_mut(id).text = Str::Owned(text.as_str().into());
                return Ok(());
            }
            (Some(Kind::Complex(of)), _) => of,
            (Some(Kind::Simple(_)), _) => return Err(EditError::Shape { path: path.into(), record: false }),
            (None, _) => return Err(EditError::Unknown { path: path.into(), similar: None }),
        };
        let code_only;
        let fields = match value {
            Value::Record(fields) => fields.as_slice(),
            Value::Text(_) if of.is_code() => {
                code_only = [("code".to_owned(), value.clone())];
                &code_only
            }
            _ => return Err(EditError::Shape { path: path.into(), record: true }),
        };
        if of.is_code() {
            for rule in of.attributes {
                if let Some(fixed) = rule.fixed {
                    self.put_attribute(id, rule.name, Str::Static(fixed));
                } else if rule.name == "listVersionID"
                    && !fields.iter().any(|(name, _)| name == "@listVersionID")
                {
                    let list = of.attribute("listURI").and_then(|uri| uri.fixed);
                    return Err(EditError::ListVersion { path: path.into(), list });
                }
            }
        }
        for (name, value) in fields {
            if let Some(name) = name.strip_prefix('@') {
                self.write_attribute(id, of, name, value, path)?;
                continue;
            }
            let particle = self.particle(id, name, path)?;
            let one;
            let values = match value {
                Value::List(values) => values.as_slice(),
                value => {
                    one = [value.clone()];
                    &one
                }
            };
            let before = self.named(id, particle.name).count();
            for (count, value) in (before..).zip(values) {
                if particle.max == 1 && count > 0 {
                    return Err(EditError::TooMany { path: join(path, name) });
                }
                let path = join(path, &step(particle, count));
                let child = self.sprout(id, particle)?;
                self.fill_at(child, value, &path, depth + 1)?;
                self.attach(child);
            }
        }
        Ok(())
    }
}

/// `probe[3]` for something that can come more than once, else the name.
fn step(particle: &Particle, before: usize) -> String {
    if particle.max == 1 { particle.name.into() } else { format!("{}[{}]", particle.name, before + 1) }
}

impl Report {
    /// A new report for a version of the standard, with the name and maker of the program that writes
    /// it (`produkt`, `produkthersteller`).
    ///
    /// It holds nothing else but what the version fixes. Identifiers and times are for the caller to
    /// give; [`check`](crate::check) says what is still missing.
    ///
    /// ```
    /// # fn main() -> Result<(), xwasser::EditError> {
    /// use xwasser::{Report, Value, Version};
    ///
    /// let mut report = Report::new(Version::V1_0_1, "Mein LIMS", "Mein Labor")?;
    /// report.set("titel", "Prüfbericht Rathaus, Küche")?;
    /// report.set("gesamtbewertung", "1030")?;
    /// let sample = report.add("probe", Value::record([("@id", "P1"), ("titelProbe", "Zapfhahn")]))?;
    /// assert_eq!(sample, "probe[1]");
    /// # Ok(())
    /// # }
    /// ```
    pub fn new(version: Version, product: &str, vendor: &str) -> Result<Self, EditError> {
        let mut tree = Tree::new(version);
        let message = tree.complex(ROOT, "/")?;
        for (name, value) in [("produkt", product), ("produkthersteller", vendor)] {
            tree.write_attribute(ROOT, message, name, &value.into(), "/")?;
        }
        for rule in message.attributes {
            if let Some(fixed) = rule.fixed {
                tree.put_attribute(ROOT, rule.name, Str::Static(fixed));
            }
        }
        let mut body = ROOT;
        for name in ["vorgang", "vorgangType", "pruefbericht"] {
            let particle = tree.particle(body, name, "/")?;
            body = tree.sprout(body, particle)?;
            tree.attach(body);
        }
        let mut report = Report { tree, body };
        report.set("/nachrichtenkopf.g2g/identifikation.nachricht/nachrichtentyp", "2010")?;
        Ok(report)
    }

    /// Finds the element for an edit, or makes it with whatever is missing above it.
    fn spot(&mut self, path: &str, elements: &str, from_message: bool, add: bool) -> Edit<(Spot, String)> {
        let mut at = if from_message { ROOT } else { self.body };
        let mut here = if from_message { "/".to_owned() } else { String::new() };
        let mut new: Option<(Id, Id)> = None;
        let count = elements.split('/').count();
        for (index, part) in steps(elements).enumerate() {
            let (name, number) = part.ok_or_else(|| EditError::Path { path: path.into() })?;
            let last = index + 1 == count;
            if index >= MAX_DEPTH {
                return Err(EditError::TooLarge);
            }
            let (there, second) = match number {
                Some(number) => (self.tree.named(at, name).nth(number - 1), None),
                None => {
                    let mut all = self.tree.named(at, name);
                    (all.next(), all.next())
                }
            };
            if add && last {
                if number.is_some() {
                    return Err(EditError::Path { path: path.into() });
                }
            } else if let Some(there) = there {
                if second.is_some() {
                    return Err(EditError::Ambiguous { path: join(&here, name) });
                }
                at = there;
                here = join(&here, &number.map_or(name.into(), |number| format!("{name}[{number}]")));
                continue;
            }
            let particle = self.tree.particle(at, name, &here)?;
            let before = self.tree.named(at, name).count();
            if number.is_some_and(|number| number != before + 1) {
                return Err(EditError::NotFound {
                    path: join(&here, &format!("{name}[{}]", number.unwrap_or(0))),
                });
            }
            if particle.max == 1 && before > 0 {
                return Err(EditError::TooMany { path: join(&here, name) });
            }
            here = join(&here, &step(particle, before));
            let id = self.tree.sprout(at, particle)?;
            // Only the first new element hangs on something that is in the report.
            match &mut new {
                None => new = Some((at, id)),
                Some(_) => self.tree.attach(id),
            }
            at = id;
        }
        let spot = match new {
            None => Spot::There(at),
            Some((parent, first)) => Spot::New { parent, first, last: at },
        };
        Ok((spot, here))
    }

    /// Whether the standard has a place for this path, in the report or not. The error names the first
    /// step that it does not have, and what may be meant.
    ///
    /// ```
    /// # fn main() -> Result<(), xwasser::EditError> {
    /// # let report = xwasser::Report::new(xwasser::Version::V1_0_1, "Mein LIMS", "Mein Labor")?;
    /// assert!(report.get("probe[1]/titelProbe").is_none()); // not there, or a slip?
    /// assert!(report.knows("probe[1]/titelProbe").is_ok());
    /// assert!(report.knows("probe[1]/titelprobe").is_err());
    /// # Ok(())
    /// # }
    /// ```
    pub fn knows(&self, path: &str) -> Result<(), EditError> {
        let (from_message, elements, attribute) = split(path);
        let mut here = if from_message { "/".to_owned() } else { String::new() };
        let mut at = schema::kind_of(&self.tree, if from_message { ROOT } else { self.body });
        if !elements.is_empty() {
            for part in steps(elements) {
                let (name, _) = part.ok_or_else(|| EditError::Path { path: path.into() })?;
                here = join(&here, name);
                let Some(Kind::Complex(of)) = at else {
                    return Err(EditError::Unknown { path: here, similar: None });
                };
                let Some((_, particle)) = of.child(name) else {
                    return unknown(here, of.children.iter().map(|p| p.name), name);
                };
                at = schema::kind_in(particle, &self.tree);
            }
        }
        match (attribute, at) {
            (None, _) => Ok(()),
            (Some(name), Some(Kind::Complex(of))) if of.attribute(name).is_none() => {
                unknown(join(&here, &format!("@{name}")), of.attributes.iter().map(|a| a.name), name)
            }
            (Some(_), Some(Kind::Complex(_))) => Ok(()),
            (Some(_), _) => Err(EditError::Unknown { path: path.into(), similar: None }),
        }
    }

    /// Whether the test report is this element or in it.
    fn holds_body(&self, id: Id) -> bool {
        let mut at = self.body;
        loop {
            if at == id {
                return true;
            }
            if at == ROOT {
                return false;
            }
            at = self.tree.node(at).parent;
        }
    }

    /// Runs an edit; if it fails, the elements it made are dropped again.
    fn attempt<T>(&mut self, edit: impl FnOnce(&mut Self) -> Edit<T>) -> Edit<T> {
        let length = self.tree.len();
        let done = edit(self);
        if done.is_err() {
            self.tree.truncate(length);
        }
        done
    }

    /// Writes a value at a path, such as the [`path`](crate::Finding::path) of a finding. What is
    /// missing is made, at its place in the order of the standard; what is there is replaced.
    ///
    /// Values are written as given; [`check`](crate::check) says whether they are right. If a code
    /// changes, its old `name` is removed, because it would name another thing.
    ///
    /// ```
    /// # fn correct(report: &mut xwasser::Report) -> Result<(), xwasser::EditError> {
    /// report.set("probe[1]/analyseergebnisParameter[4]/parameterauffaelligkeit", "Hausanschluss aus Blei")?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn set(&mut self, path: &str, value: impl Into<Value>) -> Result<(), EditError> {
        let value = value.into();
        self.attempt(|report| report.set_value(path, &value))
    }

    fn set_value(&mut self, path: &str, value: &Value) -> Edit<()> {
        let (from_message, elements, attribute) = split(path);
        if elements.is_empty() && attribute.is_none() {
            return Err(EditError::Protected);
        }
        if let (Value::List(values), None) = (value, attribute) {
            return self.set_list(path, values);
        }
        let (spot, here) = if elements.is_empty() {
            let id = if from_message { ROOT } else { self.body };
            (Spot::There(id), if from_message { "/".into() } else { String::new() })
        } else {
            self.spot(path, elements, from_message, false)?
        };
        if let Some(name) = attribute {
            let (Spot::There(id) | Spot::New { last: id, .. }) = spot;
            let of = self.tree.complex(id, &join(&here, &format!("@{name}")))?;
            let changed = self.tree.write_attribute(id, of, name, value, &here)?;
            if changed || matches!(spot, Spot::New { .. }) {
                self.finish(&spot);
            }
            return Ok(());
        }
        match spot {
            Spot::New { last, .. } => {
                self.tree.fill(last, value, &here)?;
                self.finish(&spot);
                Ok(())
            }
            Spot::There(id) => self.replace(id, value, &here),
        }
    }

    /// The edit has succeeded: what is new becomes part of the report.
    fn finish(&mut self, spot: &Spot) {
        match *spot {
            Spot::There(id) => self.tree.touch(id),
            Spot::New { parent, first, .. } => {
                self.tree.attach(first);
                self.tree.touch(parent);
            }
        }
    }

    fn replace(&mut self, id: Id, value: &Value, here: &str) -> Edit<()> {
        if self.holds_body(id) {
            return Err(EditError::Protected);
        }
        let kind = schema::kind_of(&self.tree, id);
        if let Value::Text(text) = value {
            match kind {
                Some(Kind::Simple(_)) if self.tree.node(id).children.is_empty() => {
                    allowed(text, here)?;
                    self.tree.write_text(id, text);
                    return Ok(());
                }
                Some(Kind::Complex(of)) if of.is_code() => {
                    if let Some(code) = self.tree.child(id, "code") {
                        allowed(text, here)?;
                        if self.tree.text(code) != text {
                            self.tree.write_text(code, text);
                            if let Some(name) = self.tree.child(id, "name") {
                                self.tree.detach(name);
                            }
                        }
                        return Ok(());
                    }
                }
                _ => {}
            }
        }
        // A new element takes the place of the old one.
        let parent = self.tree.node(id).parent;
        let name = self.tree.name(id).to_owned();
        let particle = self.tree.particle(parent, &name, here)?;
        let new = self.tree.sprout(parent, particle)?;
        self.tree.fill(new, value, here)?;
        if let Some(at) = self.tree.node(parent).children.iter().position(|child| *child == id) {
            self.tree.detach(id);
            self.tree.node_mut(parent).children.insert(at, new);
        }
        Ok(())
    }

    /// Puts these in the place of all elements with this name.
    fn set_list(&mut self, path: &str, values: &[Value]) -> Edit<()> {
        let (from_message, elements, _) = split(path);
        let (above, name) = elements.rsplit_once('/').unwrap_or(("", elements));
        // The number of a list would say nothing.
        if steps(elements).any(|step| step.is_none()) || name.ends_with(']') {
            return Err(EditError::Path { path: path.into() });
        }
        let (spot, here) = if above.is_empty() {
            let id = if from_message { ROOT } else { self.body };
            (Spot::There(id), if from_message { "/".into() } else { String::new() })
        } else {
            self.spot(path, above, from_message, false)?
        };
        let (Spot::There(parent) | Spot::New { last: parent, .. }) = spot;
        let particle = self.tree.particle(parent, name, &here)?;
        if particle.max == 1 && values.len() > 1 {
            return Err(EditError::TooMany { path: path.into() });
        }
        let old: Vec<Id> = self.tree.named(parent, name).collect();
        if old.iter().any(|id| self.holds_body(*id)) {
            return Err(EditError::Protected);
        }
        if old.is_empty() && values.is_empty() {
            return Ok(()); // nothing to do, and nothing to make for it
        }
        let mut new = Vec::with_capacity(values.len());
        for (index, value) in values.iter().enumerate() {
            let id = self.tree.sprout(parent, particle)?;
            self.tree.fill(id, value, &join(&here, &step(particle, index)))?;
            new.push(id);
        }
        self.tree.detach_all(parent, &old);
        for id in new {
            self.tree.attach(id);
        }
        self.finish(&spot);
        Ok(())
    }

    /// Adds one more element of a list and gives its path.
    ///
    /// ```
    /// # fn add(report: &mut xwasser::Report) -> Result<(), xwasser::EditError> {
    /// let path = report.add("probe[1]/anlassDerUntersuchung", xwasser::Value::record([
    ///     ("code", "1010"), ("@listVersionID", "3"),
    /// ]))?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn add(&mut self, path: &str, value: impl Into<Value>) -> Result<String, EditError> {
        let value = value.into();
        self.attempt(|report| {
            let (from_message, elements, attribute) = split(path);
            if elements.is_empty() || attribute.is_some() {
                return Err(EditError::Path { path: path.into() });
            }
            let (spot, here) = report.spot(path, elements, from_message, true)?;
            if let Spot::New { last, .. } = spot {
                report.tree.fill(last, &value, &here)?;
            }
            report.finish(&spot);
            Ok(here)
        })
    }

    /// Removes an element or an attribute. `/Signature` is the signature of the message.
    pub fn remove(&mut self, path: &str) -> Result<(), EditError> {
        let missing = || EditError::NotFound { path: path.into() };
        let Some((id, attribute)) = self.find(path) else {
            let several = self.find(&format!("{path}[2]")).is_some();
            return Err(if several { EditError::Ambiguous { path: path.into() } } else { missing() });
        };
        let Some(name) = attribute else {
            if self.holds_body(id) {
                return Err(EditError::Protected);
            }
            self.tree.detach(id);
            return Ok(());
        };
        let (attributes, source) = self.tree.nodes_and_source(id);
        let at = attributes
            .iter()
            .position(|a| a.space == Space::None && a.state != State::Removed && a.name.get(source) == name)
            .ok_or_else(missing)?;
        match attributes.get_mut(at) {
            Some(attribute) if attribute.span.is_some() => attribute.state = State::Removed,
            _ => drop(attributes.remove(at)),
        }
        self.tree.touch(id);
        Ok(())
    }
}
