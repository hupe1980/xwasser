//! The structure of the standard: one table for reading, checking and writing.

use std::collections::{BTreeSet, HashSet};

use crate::check::{Findings, Severity};
use crate::date;
use crate::parameters::Parameters;
use crate::report::Report;
use crate::tree::{Id, ROOT, Space, State, Tree, trim};

mod table;

pub(crate) struct Type {
    /// Anything may be in it, so nothing in it is checked.
    any: bool,
    /// Exactly one of the children, instead of all of them in order.
    choice: bool,
    pub(crate) attributes: &'static [Attribute],
    pub(crate) children: &'static [Particle],
}

pub(crate) struct Attribute {
    pub(crate) name: &'static str,
    required: bool,
    pub(crate) fixed: Option<&'static str>,
    simple: Simple,
}

pub(crate) struct Particle {
    pub(crate) name: &'static str,
    pub(crate) space: Space,
    min: u16,
    /// 0 is without a limit.
    pub(crate) max: u16,
    target: Target,
}

#[derive(Clone, Copy)]
pub(crate) enum Target {
    Simple(Simple),
    Type(u16),
    /// One type for 1.0.0 and one for 1.0.1.
    Versions(u16, u16),
}

#[derive(Clone, Copy)]
pub(crate) enum Simple {
    Text,
    Boolean,
    Integer,
    Decimal,
    Double,
    Date,
    DateTime,
    Year,
    Base64,
    Uuid,
    Id,
    IdRef,
    Din91379,
    Din91379Up(usize),
    Codes(&'static [&'static str]),
}

/// What an element holds: a value, or attributes and children.
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Simple(Simple),
    Complex(&'static Type),
}

const SOURCE: &str = "XWasser-Schema";

/// What the examples of the platform have where a real value belongs.
const PLACEHOLDER: &str = "DUMMY";

/// The page for makers of laboratory software, with its checklist before sending.
pub(crate) const GUIDE: &str = "SHAPTH Developer Guide, Prüfbericht erstellen";

impl Type {
    /// An element with `code`, `name` and the address of its list.
    pub(crate) fn is_code(&self) -> bool {
        self.children.first().is_some_and(|p| p.name == "code") && self.attribute("listVersionID").is_some()
    }

    pub(crate) fn attribute(&self, name: &str) -> Option<&'static Attribute> {
        self.attributes.iter().find(|a| a.name == name)
    }

    pub(crate) fn child(&self, name: &str) -> Option<(usize, &'static Particle)> {
        self.children.iter().enumerate().find(|(_, p)| p.name == name)
    }
}

fn kind(target: Target, tree: &Tree) -> Option<Kind> {
    let index = match target {
        Target::Simple(simple) => return Some(Kind::Simple(simple)),
        Target::Type(index) => index,
        Target::Versions(first, second) => match tree.version {
            crate::Version::V1_0_0 => first,
            crate::Version::V1_0_1 => second,
        },
    };
    table::TYPES.get(usize::from(index)).map(Kind::Complex)
}

pub(crate) fn kind_in(particle: &Particle, tree: &Tree) -> Option<Kind> {
    kind(particle.target, tree)
}

/// What an element of the tree is in the standard; `None` for an unknown one.
pub(crate) fn kind_of(tree: &Tree, id: Id) -> Option<Kind> {
    if id == ROOT {
        return kind(Target::Versions(0, 1), tree);
    }
    kind(particle_of(tree, id)?.target, tree)
}

fn particle_of(tree: &Tree, id: Id) -> Option<&'static Particle> {
    let Kind::Complex(parent) = kind_of(tree, tree.node(id).parent)? else { return None };
    let (_, particle) = parent.child(tree.name(id))?;
    (particle.space == tree.node(id).space).then_some(particle)
}

pub(crate) fn is_repeatable(tree: &Tree, id: Id) -> bool {
    id != ROOT && particle_of(tree, id).is_some_and(|p| p.max != 1)
}

struct Walk<'a, 'f, 'r> {
    tree: &'a Tree,
    body: Id,
    parameters: Option<&'a Parameters>,
    findings: &'f mut Findings<'r>,
    ids: HashSet<&'a str>,
    references: Vec<(Id, String)>,
    /// The code lists whose version the sender chooses.
    open_lists: BTreeSet<&'static str>,
    /// There is an `xsi:type`.
    typed: bool,
}

pub(crate) fn check(
    report: &Report,
    parameters: Option<&Parameters>,
    findings: &mut Findings<'_>,
    not_run: &mut Vec<String>,
) {
    let tree = &report.tree;
    let mut walk = Walk {
        tree,
        body: report.body,
        parameters,
        findings,
        ids: HashSet::new(),
        references: Vec::new(),
        open_lists: BTreeSet::new(),
        typed: false,
    };
    if let Some(Kind::Complex(message)) = kind_of(tree, ROOT) {
        walk.element(ROOT, message, "/");
    }
    let Walk { ids, references, open_lists, typed, findings, .. } = walk;
    let used: HashSet<&str> = references.iter().map(|(id, _)| trim(tree.text(*id))).collect();
    let attachments = tree.child(ROOT, "vorgang").into_iter().flat_map(|id| tree.named(id, "anlage"));
    for (number, id) in (1..).zip(attachments) {
        if tree.attribute(id, "dokumentID").is_some_and(|name| !used.contains(trim(name))) {
            let text = "Auf diese Anlage verweist nichts. Ein Element anhang im Bericht oder in einer Probe \
                        muss ihre dokumentID nennen, sonst gehört sie nicht in die Nachricht.";
            let at = (id, format!("/vorgang/anlage[{number}]"));
            findings.add("unused-attachment", Severity::Note, at, GUIDE, text.into());
        }
    }
    for (id, path) in references {
        if !ids.contains(trim(tree.text(id))) {
            let text =
                "Der Verweis führt zu keinem Element: Im Bericht gibt es kein Attribut id mit diesem Wert.";
            findings.add("unknown-reference", Severity::Reject, (id, path), SOURCE, text.into());
        }
    }
    if !open_lists.is_empty() {
        let names: Vec<_> = open_lists.iter().filter_map(|uri| uri.rsplit(':').next()).collect();
        not_run.push(format!(
            "Codes aus Listen, die nicht im Schema stehen, wurden nicht mit der Liste verglichen: {}.",
            names.join(", ")
        ));
    }
    if typed {
        not_run.push("Ob das Attribut xsi:type den richtigen Typ nennt, wurde nicht geprüft.".into());
    }
    if tree.child(ROOT, "Signature").is_some() {
        not_run.push("Die Signatur wurde nicht geprüft.".into());
    }
}

/// `probe[1]` and `titel` to `probe[1]/titel`; the message has the path `/` and the report an empty one.
pub(crate) fn join(path: &str, name: &str) -> String {
    let mut joined = String::with_capacity(path.len() + 1 + name.len());
    joined.push_str(path);
    if !path.is_empty() && path != "/" {
        joined.push('/');
    }
    joined.push_str(name);
    joined
}

impl<'a> Walk<'a, '_, '_> {
    fn reject(&mut self, code: &'static str, id: Id, path: String, text: String) {
        self.findings.add(code, Severity::Reject, (id, path), SOURCE, text);
    }

    fn element(&mut self, id: Id, of: &'static Type, path: &str) {
        self.attributes(id, of.attributes, path);
        if of.any {
            return;
        }
        let tree = self.tree;
        if !trim(tree.text(id)).is_empty() {
            self.reject(
                "text",
                id,
                path.into(),
                "Zwischen den Elementen steht Text. Er gehört in ein Element.".into(),
            );
        }
        if of.is_code() {
            self.code(id, of, path);
        }
        // How often each child occurs, and the last place in the order.
        let mut counts = vec![0u32; of.children.len()];
        let mut misplaced = counts.clone();
        let mut last: Option<(usize, &'static str)> = None;
        let mut order_said = false;
        for &child in &tree.node(id).children {
            let name = tree.name(child);
            let place = of.child(name);
            // Counted as a path counts: also one that has only the wrong namespace.
            let count = place.filter(|_| tree.node(child).space != Space::Other).and_then(|(index, _)| {
                let count = counts.get_mut(index)?;
                *count += 1;
                Some(*count)
            });
            let known = place.filter(|(_, p)| p.space == tree.node(child).space).zip(count);
            let Some(((index, particle), count)) = known else {
                if let Some(count) = place.zip(count).and_then(|((index, _), _)| misplaced.get_mut(index)) {
                    *count += 1;
                }
                self.unknown_element(child, path, place.is_some());
                continue;
            };
            let child_path = if child == self.body {
                String::new()
            } else if particle.max == 1 && count == 1 {
                join(path, name)
            } else {
                join(path, &format!("{name}[{count}]"))
            };
            if !of.choice {
                match last {
                    Some((before, before_name)) if index < before => {
                        if !order_said {
                            order_said = true;
                            let text = format!("Falsche Reihenfolge: {name} muss vor {before_name} stehen.");
                            self.reject("order", child, child_path.clone(), text);
                        }
                    }
                    _ => last = Some((index, particle.name)),
                }
                if particle.max > 0 && count == u32::from(particle.max) + 1 {
                    let text = format!("Zu oft angegeben: {name} darf hier nur {}-mal stehen.", particle.max);
                    self.reject("too-many", child, child_path.clone(), text);
                }
            }
            match kind(particle.target, tree) {
                Some(Kind::Complex(inner)) => self.element(child, inner, &child_path),
                Some(Kind::Simple(simple)) => self.simple(child, simple, child_path),
                None => {}
            }
        }
        for (count, wrong) in counts.iter_mut().zip(misplaced) {
            *count -= wrong;
        }
        if of.choice {
            if counts.iter().sum::<u32>() != 1 {
                let names: Vec<_> = of.children.iter().map(|p| p.name).collect();
                let text = format!("Hier muss genau eines dieser Elemente stehen: {}.", names.join(", "));
                self.reject("choice", id, path.into(), text);
            }
            return;
        }
        for (particle, count) in of.children.iter().zip(counts) {
            if count < particle.min.into() {
                let text = format!("Das Pflichtelement {} fehlt.", particle.name);
                self.reject("missing", id, join(path, particle.name), text);
            }
        }
    }

    fn unknown_element(&mut self, id: Id, parent: &str, wrong_space: bool) {
        let tree = self.tree;
        let name = tree.name(id);
        let (path, text) = if tree.node(id).space == Space::Other {
            // No path leads to it; that of its name would lead to another element.
            let text = format!("Das Element {name} hat hier einen fremden Namensraum.");
            (parent.to_owned(), text)
        } else {
            let text = if wrong_space {
                "Das Element hat den falschen Namensraum."
            } else {
                "Dieses Element gibt es hier im Standard nicht."
            };
            (join(parent, &tree.step(id)), text.to_owned())
        };
        self.reject("unknown-element", id, path, text);
    }

    fn attributes(&mut self, id: Id, known: &'static [Attribute], path: &str) {
        let tree = self.tree;
        for attribute in &tree.node(id).attributes {
            if attribute.state == State::Removed {
                continue;
            }
            let name = attribute.name.get(&tree.source);
            let value = attribute.value.get(&tree.source);
            if attribute.space != Space::None {
                match name {
                    // Notes for parsers, allowed everywhere.
                    "schemaLocation" | "noNamespaceSchemaLocation" => {}
                    // Allowed if it names the right type, which the table here does not know.
                    "type" => self.typed = true,
                    // No path leads to it: a path means the attributes without a namespace.
                    _ => {
                        let text = format!(
                            "Das Attribut {name} mit einem Namensraum gibt es hier im Standard nicht."
                        );
                        self.reject("unknown-attribute", id, path.into(), text);
                    }
                }
                continue;
            }
            let Some(rule) = known.iter().find(|a| a.name == name) else {
                let text = "Dieses Attribut gibt es hier im Standard nicht.";
                self.reject("unknown-attribute", id, join(path, &format!("@{name}")), text.into());
                continue;
            };
            if let Some(fixed) = rule.fixed {
                let same = match rule.simple {
                    Simple::Din91379 => value == fixed, // space counts in these texts
                    _ => trim(value) == fixed,
                };
                if !same {
                    let text = format!("Hier ist nur der Wert „{fixed}“ erlaubt.");
                    self.reject("fixed-value", id, join(path, &format!("@{name}")), text);
                }
            } else if let Some((code, text)) = fault(rule.simple, value) {
                self.reject(code, id, join(path, &format!("@{name}")), text);
            } else if matches!(rule.simple, Simple::Id) {
                self.identifier(id, value, join(path, &format!("@{name}")));
            } else if value.contains(PLACEHOLDER) {
                self.placeholder(id, join(path, &format!("@{name}")));
            }
        }
        for rule in known.iter().filter(|a| a.required && tree.attribute(id, a.name).is_none()) {
            let text = format!("Das Pflichtattribut {} fehlt.", rule.name);
            self.reject("missing-attribute", id, join(path, &format!("@{}", rule.name)), text);
        }
    }

    fn identifier(&mut self, id: Id, value: &'a str, path: String) {
        if !self.ids.insert(trim(value)) {
            let text = "Diese id kommt mehrmals vor. Jede id darf es im Bericht nur einmal geben.";
            self.reject("duplicate-id", id, path, text.into());
        }
    }

    fn placeholder(&mut self, id: Id, path: String) {
        let text = "Hier steht noch ein Platzhalter (DUMMY) aus einer Vorlage. Vor dem Versand gehört dort der \
                    richtige Wert hin.";
        self.findings.add("placeholder", Severity::MayReject, (id, path), GUIDE, text.into());
    }

    fn simple(&mut self, id: Id, simple: Simple, path: String) {
        self.attributes(id, &[], &path);
        let tree = self.tree;
        for &child in &tree.node(id).children {
            self.unknown_element(child, &path, false);
        }
        let value = tree.text(id);
        if let Some((code, text)) = fault(simple, value) {
            self.reject(code, id, path, text);
        } else if matches!(simple, Simple::Id) {
            self.identifier(id, value, path);
        } else if matches!(simple, Simple::IdRef) {
            self.references.push((id, path));
        } else if matches!(simple, Simple::Din91379 | Simple::Din91379Up(_)) && value.contains(PLACEHOLDER) {
            self.placeholder(id, path);
        }
    }

    fn code(&mut self, id: Id, of: &'static Type, path: &str) {
        let (Some(uri), Some(version)) = (of.attribute("listURI"), of.attribute("listVersionID")) else {
            return;
        };
        if version.fixed.is_some() {
            return;
        }
        match (uri.fixed, self.parameters) {
            (Some(uri), Some(parameters)) if uri.ends_with(":shapth-parameter") => {
                let code = self.tree.child(id, "code").map(|code| trim(self.tree.text(code)));
                if code.is_some_and(|code| !parameters.contains(code)) {
                    let text = "Diesen Parameter gibt es in der angegebenen Parameterliste nicht. \
                                Vielleicht hat sie eine andere Version als der Bericht (listVersionID).";
                    let at = (id, path.into());
                    self.findings.add(
                        "unknown-code",
                        Severity::MayReject,
                        at,
                        "Codeliste shapth-parameter",
                        text.into(),
                    );
                }
            }
            (Some(uri), _) => {
                self.open_lists.insert(uri);
            }
            // Header lists without a fixed address, such as the directory of the authorities.
            (None, _) => {}
        }
    }
}

/// What is wrong with a value: the code of the finding and a German sentence.
fn fault(simple: Simple, text: &str) -> Option<(&'static str, String)> {
    let expect = |ok: bool, what: &str| {
        (!ok).then(|| ("invalid-value", format!("Ungültiger Wert. Erwartet wird {what}.")))
    };
    let value = trim(text);
    match simple {
        Simple::Text => None,
        Simple::Boolean => expect(matches!(value, "true" | "false" | "1" | "0"), "true oder false"),
        Simple::Integer => {
            let digits = value.strip_prefix(['+', '-']).unwrap_or(value);
            expect(!digits.is_empty() && is_digits(digits), "eine ganze Zahl")
        }
        Simple::Decimal => expect(is_decimal(value), "eine Zahl mit Punkt, etwa 0.5"),
        Simple::Double => {
            let (mantissa, power) = value.split_once(['e', 'E']).unwrap_or((value, "0"));
            let power = power.strip_prefix(['+', '-']).unwrap_or(power);
            let number = is_decimal(mantissa) && !power.is_empty() && is_digits(power);
            expect(number || matches!(value, "INF" | "-INF" | "NaN"), "eine Zahl mit Punkt, etwa 0.012")
        }
        Simple::Date => expect(date::is_date(value), "ein Datum, etwa 2027-01-12"),
        Simple::DateTime => {
            expect(date::Moment::parse(value).is_some(), "Datum und Uhrzeit, etwa 2027-01-12T08:15:00")
        }
        Simple::Year => {
            expect(value.len() == 4 && is_digits(value) && value != "0000", "ein Jahr mit vier Ziffern")
        }
        Simple::Base64 => expect(is_base64(text), "der Inhalt einer Datei als Base64"),
        Simple::Uuid => expect(is_uuid(text), "eine UUID, etwa 5e08e073-4e06-438d-9444-1275f6cbf061"),
        Simple::Id | Simple::IdRef => expect(
            is_ncname(value),
            "eine Kennung, die mit einem Buchstaben oder _ beginnt und keine Leerzeichen und Doppelpunkte hat",
        ),
        Simple::Din91379 => characters(text),
        Simple::Din91379Up(max) => {
            expect(text.chars().count() <= max, &format!("ein Text mit höchstens {max} Zeichen"))
                .or_else(|| characters(text))
        }
        Simple::Codes(codes) => (!codes.contains(&value)).then(|| {
            let known =
                if codes.len() > 12 { String::new() } else { format!(" Erlaubt: {}.", codes.join(", ")) };
            ("unknown-code", format!("Diesen Code gibt es in der Codeliste nicht.{known}"))
        }),
    }
}

fn is_digits(text: &str) -> bool {
    text.bytes().all(|b| b.is_ascii_digit())
}

fn is_decimal(text: &str) -> bool {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    is_digits(whole) && is_digits(fraction) && whole.len() + fraction.len() > 0
}

fn is_uuid(text: &str) -> bool {
    text.len() == 36
        && text.bytes().enumerate().all(|(at, b)| match at {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

fn is_base64(text: &str) -> bool {
    let (mut count, mut padding, mut last) = (0usize, 0usize, b'A');
    for byte in text.bytes() {
        match byte {
            b' ' | b'\t' | b'\r' | b'\n' => {}
            b'=' => padding += 1,
            _ if padding > 0 => return false,
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'+' | b'/' => {
                count += 1;
                last = byte;
            }
            _ => return false,
        }
    }
    // The bits that the padding cuts off must be zero.
    let clean = match padding {
        0 => true,
        1 => b"AEIMQUYcgkosw048".contains(&last),
        2 => b"AQgw".contains(&last),
        _ => false,
    };
    clean && (count + padding) % 4 == 0
}

/// `NCName` of XML 1.0.
fn is_ncname(text: &str) -> bool {
    let start = |c: char| {
        matches!(c, 'A'..='Z' | 'a'..='z' | '_' | '\u{c0}'..='\u{d6}' | '\u{d8}'..='\u{f6}' | '\u{f8}'..='\u{2ff}'
            | '\u{370}'..='\u{37d}' | '\u{37f}'..='\u{1fff}' | '\u{200c}'..='\u{200d}' | '\u{2070}'..='\u{218f}'
            | '\u{2c00}'..='\u{2fef}' | '\u{3001}'..='\u{d7ff}' | '\u{f900}'..='\u{fdcf}' | '\u{fdf0}'..='\u{fffd}'
            | '\u{10000}'..='\u{effff}')
    };
    let rest = |c: char| {
        start(c)
            || matches!(c, '-' | '.' | '0'..='9' | '\u{b7}' | '\u{300}'..='\u{36f}' | '\u{203f}'..='\u{2040}')
    };
    let mut chars = text.chars();
    chars.next().is_some_and(start) && chars.all(rest)
}

/// The first character that DIN 91379 does not allow.
fn characters(text: &str) -> Option<(&'static str, String)> {
    if text.bytes().all(|b| matches!(b, b'\t' | b'\n' | b'\r' | b' '..=b'~')) {
        return None;
    }
    let allowed = |c: char| {
        let after = table::CHARACTERS.partition_point(|(first, _)| *first <= c);
        after.checked_sub(1).and_then(|at| table::CHARACTERS.get(at)).is_some_and(|(_, last)| c <= *last)
    };
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let tail = rest.get(c.len_utf8()..).unwrap_or_default();
        let sequences = table::SEQUENCES.binary_search_by_key(&c, |(first, _)| *first);
        let sequence = sequences.ok().and_then(|at| table::SEQUENCES.get(at));
        let taken = sequence.and_then(|(_, tails)| tails.iter().find(|t| tail.starts_with(**t)));
        if let Some(taken) = taken {
            rest = tail.get(taken.len()..).unwrap_or_default();
        } else if allowed(c) {
            rest = tail;
        } else {
            let position = text.chars().count() - rest.chars().count() + 1;
            let advice = match c {
                '\u{2010}'..='\u{2015}' | '\u{2212}' => {
                    "Stattdessen das Minuszeichen der Tastatur (-) schreiben."
                }
                '\u{201c}'..='\u{201f}' | '\u{2033}' => {
                    "Stattdessen gerade Anführungszeichen (\") schreiben."
                }
                '\u{2018}' | '\u{201a}' | '\u{201b}' | '\u{2032}' => {
                    "Stattdessen das gerade Zeichen (') schreiben."
                }
                '\u{2026}' => "Stattdessen drei Punkte (...) schreiben.",
                '\u{2264}' => "Stattdessen „höchstens“ oder <= schreiben.",
                '\u{2265}' => "Stattdessen „mindestens“ oder >= schreiben.",
                '\u{3bc}' => "Stattdessen das Zeichen µ der Tastatur (U+00B5) schreiben.",
                '\u{300}'..='\u{36f}' => {
                    "Buchstabe und Akzent als ein Zeichen schreiben (Unicode-Normalform C)."
                }
                _ => "Bitte anders schreiben.",
            };
            let shown = if c.is_control() || matches!(c, '\u{300}'..='\u{36f}') {
                String::new()
            } else {
                format!(" „{c}“")
            };
            let text = format!(
                "Zeichen {position}{shown} (U+{:04X}) ist nach DIN 91379 nicht erlaubt. {advice}",
                u32::from(c)
            );
            return Some(("character", text));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_types() {
        let ok = |simple, text| fault(simple, text).is_none();
        for text in ["1", " true ", "0", "false"] {
            assert!(ok(Simple::Boolean, text), "{text}");
        }
        for text in ["-1", "+007", "0"] {
            assert!(ok(Simple::Integer, text), "{text}");
        }
        for text in ["", "1.0", "+", "1e3", "ja"] {
            assert!(!ok(Simple::Integer, text), "{text}");
        }
        for text in ["1.", ".5", "-0.012", "1E-4", "INF", "NaN", "1e+999"] {
            assert!(ok(Simple::Double, text), "{text}");
        }
        for text in ["", ".", "0,012", "1e", "+INF", "<0.01", "1e1.5", "e5"] {
            assert!(!ok(Simple::Double, text), "{text}");
        }
        for text in ["", "QQ==", "QUI=", "QUJD", " QU\nJD "] {
            assert!(ok(Simple::Base64, text), "{text}");
        }
        for text in ["Q", "QQ=", "QR==", "QUJ=", "QQ==QQ==", "QQ===", "Q-==", "===="] {
            assert!(!ok(Simple::Base64, text), "{text}");
        }
        assert!(
            ok(Simple::Id, "_a.b-1")
                && !ok(Simple::Id, "1a")
                && !ok(Simple::Id, "a:b")
                && !ok(Simple::Id, "")
        );
        assert!(ok(Simple::Din91379Up(3), "äöü") && !ok(Simple::Din91379Up(3), "abcd"));
    }

    #[test]
    fn characters_of_german_texts() {
        for text in ["Prüfbericht Straße 5 °C, 3 m², µg/l, 20 €", "C\u{328}\u{306}", "K\u{35f}h", "\u{a0}"]
        {
            assert_eq!(characters(text), None, "{text}");
        }
        let position =
            |text: &str| characters(text).map(|(_, text)| text.split(' ').nth(1).map(str::to_owned));
        assert_eq!(position("Keller – Küche"), Some(Some("8".into())));
        assert_eq!(position("„Hahn“"), Some(Some("1".into())));
        // An umlaut in two characters, as some systems write it.
        assert_eq!(position("Pru\u{308}fbericht"), Some(Some("4".into())));
        assert_eq!(position("\u{3bc}g"), Some(Some("1".into())));
        assert_eq!(position("a\u{ad}b"), Some(Some("2".into())));
    }

    #[test]
    fn the_tables_are_sorted() {
        assert!(table::CHARACTERS.windows(2).all(|w| matches!(w, [a, b] if a.1 < b.0)));
        assert!(table::SEQUENCES.windows(2).all(|w| matches!(w, [a, b] if a.0 < b.0)));
    }
}
