//! Writing: what was not changed keeps its bytes.

use std::fmt;

use crate::report::Report;
use crate::tree::{Attribute, Id, ROOT, Space, State, Tree, declares_utf8, is_space};

/// Why a report was not written.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum WriteError {
    /// The report is signed and was changed, so the signature would be wrong. Remove `/Signature`
    /// first, and have the new report signed.
    Signed,
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "Der Bericht ist signiert und wurde geändert. Die Signatur wäre ungültig. \
             Zuerst /Signature entfernen und den neuen Bericht wieder signieren.",
        )
    }
}

impl std::error::Error for WriteError {}

impl Report {
    /// The message as XML. Not changed, it is the same as the input, byte for byte; changed, only the
    /// changed elements differ. It need not be complete: [`check`](crate::check) says what is missing.
    pub fn write(&self) -> Result<Vec<u8>, WriteError> {
        let tree = &self.tree;
        if !tree.node(ROOT).changed {
            return Ok(tree.source.clone().into_bytes());
        }
        if tree.child(ROOT, "Signature").is_some() {
            return Err(WriteError::Signed);
        }
        let mut writer = Writer { tree, out: String::with_capacity(tree.source.len() + 4096), ascii: false };
        match tree.node(ROOT).span() {
            Some(span) => {
                // A file that says it has another encoding is pure ASCII, and must stay so.
                writer.ascii = !declares_utf8(&tree.source);
                writer.out.push_str(tree.source.get(..span.start).unwrap_or_default());
                writer.element(ROOT);
                writer.out.push_str(tree.source.get(span.end..).unwrap_or_default());
            }
            None => {
                writer.out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
                writer.new_element(ROOT, "xwas", Space::None, "\n", "  ");
                writer.out.push('\n');
            }
        }
        Ok(writer.out.into_bytes())
    }
}

struct Writer<'a> {
    tree: &'a Tree,
    out: String,
    ascii: bool,
}

/// The start tag of an element in the source.
struct Tag<'a> {
    /// The name with its prefix.
    name: &'a str,
    /// Behind the last attribute.
    attributes_end: usize,
    /// Behind the `>`.
    end: usize,
    /// `<name/>`
    closed: bool,
}

impl<'a> Writer<'a> {
    fn source(&self, from: usize, to: usize) -> &'a str {
        self.tree.source.get(from..to).unwrap_or_default()
    }

    fn tag(&self, start: usize, end: usize) -> Tag<'a> {
        let text = self.source(start, end);
        let mut quote = None;
        let mut close = text.len();
        for (at, byte) in text.bytes().enumerate() {
            match (quote, byte) {
                (None, b'>') => {
                    close = at;
                    break;
                }
                (None, b'"' | b'\'') => quote = Some(byte),
                (Some(open), byte) if open == byte => quote = None,
                _ => {}
            }
        }
        let inner = text.get(..close).unwrap_or_default();
        let closed = inner.ends_with('/');
        let inner = inner.strip_suffix('/').unwrap_or(inner);
        let name = inner.get(1..).unwrap_or_default();
        let name = name.split([' ', '\t', '\r', '\n']).next().unwrap_or_default();
        Tag { name, attributes_end: start + inner.len(), end: start + close + 1, closed }
    }

    /// Writes an element that is in the source.
    fn element(&mut self, id: Id) {
        let node = self.tree.node(id);
        let Some(span) = node.span() else { return };
        if !node.changed {
            self.out.push_str(self.source(span.start, span.end));
            return;
        }
        let tag = self.tag(span.start, span.end);
        let empty = node.children.is_empty() && (!node.text_changed || self.tree.text(id).is_empty());
        self.start_tag(&node.attributes, span.start, tag.attributes_end);
        if tag.closed && empty {
            self.out.push_str(self.source(tag.attributes_end, tag.end));
            return;
        }
        self.out.push_str(if tag.closed { ">" } else { self.source(tag.attributes_end, tag.end) });
        let content_end = if tag.closed {
            tag.end
        } else {
            span.start + self.source(span.start, span.end).rfind("</").unwrap_or(0)
        };
        if node.text_changed {
            escape(&mut self.out, self.tree.text(id), false, self.ascii);
        } else {
            self.content(id, tag.end, content_end);
        }
        if tag.closed {
            self.out.push_str("</");
            self.out.push_str(tag.name);
            self.out.push('>');
        } else {
            self.out.push_str(self.source(content_end, span.end));
        }
    }

    /// Writes the children and what is between them in the source, without the removed ones.
    fn content(&mut self, id: Id, start: usize, end: usize) {
        let node = self.tree.node(id);
        let mut at = start;
        let mut any_new = false;
        // What stands before the children, such as a line end and spaces. A new child gets the same.
        let first =
            node.children.iter().filter_map(|child| self.tree.node(*child).span()).map(|span| span.start);
        let first = first.chain(node.removed.iter().map(|(start, _)| *start)).min();
        let own = self.space_before(id);
        let indent = match first {
            Some(first) => space_at_end(self.source(start, first)),
            None if own.contains('\n') => format!("{own}{}", self.unit(id)),
            None => String::new(),
        };
        let unit = self.unit(id);
        for &child in &node.children {
            if let Some(span) = self.tree.node(child).span() {
                self.between(id, at, span.start);
                self.element(child);
                at = span.end;
            } else {
                any_new = true;
                let parent_tag = node.span().map(|span| self.tag(span.start, span.end));
                let prefix =
                    parent_tag.and_then(|tag| tag.name.split_once(':')).map_or("", |(prefix, _)| prefix);
                self.out.push_str(&indent);
                self.new_element(child, prefix, node.default_space, &indent, &unit);
            }
        }
        self.between(id, at, end);
        if any_new
            && first.is_none()
            && is_space(self.source(start, end))
            && !self.source(start, end).contains('\n')
        {
            self.out.push_str(&own);
        }
    }

    /// Copies a part of the source between two children, without the elements that were removed and
    /// the space before them.
    fn between(&mut self, id: Id, mut from: usize, to: usize) {
        let removed = &self.tree.node(id).removed; // in the order of the source
        let next = removed.partition_point(|(start, _)| *start < from);
        for &(start, end) in removed.iter().skip(next).take_while(|(_, end)| *end <= to) {
            let kept = self.source(from, start);
            self.out.push_str(kept.trim_end_matches([' ', '\t', '\r', '\n']));
            from = end;
        }
        self.out.push_str(self.source(from, to));
    }

    /// The line end and the spaces before an element in the source; empty if it follows directly.
    fn space_before(&self, id: Id) -> String {
        let start = self.tree.node(id).span().map_or(0, |span| span.start);
        space_at_end(self.source(0, start))
    }

    /// How much deeper this element stands than the one around it.
    fn unit(&self, id: Id) -> String {
        let own = self.space_before(id);
        let above = self.space_before(self.tree.node(id).parent);
        match own.strip_prefix(above.as_str()) {
            Some(more) if !more.is_empty() && !more.contains('\n') => more.into(),
            _ if own.contains('\t') => "\t".into(),
            _ => "  ".into(),
        }
    }

    fn start_tag(&mut self, attributes: &[Attribute], start: usize, end: usize) {
        let mut at = start;
        for attribute in attributes {
            let Some((from, to)) = attribute.span.map(|(from, to)| (from as usize, to as usize)) else {
                continue;
            };
            match attribute.state {
                State::Kept => {}
                State::Changed => {
                    self.out.push_str(self.source(at, from));
                    self.attribute(attribute);
                    at = to;
                }
                State::Removed => {
                    self.out.push_str(self.source(at, from).trim_end_matches([' ', '\t', '\r', '\n']));
                    at = to;
                }
            }
        }
        self.out.push_str(self.source(at, end));
        for attribute in attributes.iter().filter(|a| a.span.is_none()) {
            self.out.push(' ');
            self.attribute(attribute);
        }
    }

    fn attribute(&mut self, attribute: &Attribute) {
        self.out.push_str(attribute.name.get(&self.tree.source));
        self.out.push_str("=\"");
        escape(&mut self.out, attribute.value.get(&self.tree.source), true, self.ascii);
        self.out.push('"');
    }

    /// Writes an element that is not in the source. `default` is the namespace of a name without a
    /// prefix, `indent` the line end and spaces before this element.
    fn new_element(&mut self, id: Id, prefix: &str, default: Space, indent: &str, unit: &str) {
        let node = self.tree.node(id);
        let prefixed = node.space == Space::XWasser && !prefix.is_empty();
        let start = self.out.len() + 1;
        self.out.push('<');
        if prefixed {
            self.out.push_str(prefix);
            self.out.push(':');
        }
        self.out.push_str(self.tree.name(id));
        let name = start..self.out.len();
        let mut inside = default;
        if id == ROOT {
            self.namespace(&format!("xmlns:{prefix}"), self.tree.version.namespace());
        } else if !prefixed && node.space != default {
            inside = node.space;
            self.namespace(
                "xmlns",
                if inside == Space::XWasser { self.tree.version.namespace() } else { "" },
            );
        }
        for attribute in &node.attributes {
            self.out.push(' ');
            self.attribute(attribute);
        }
        let text = self.tree.text(id);
        if node.children.is_empty() && text.is_empty() {
            self.out.push_str("/>");
            return;
        }
        self.out.push('>');
        escape(&mut self.out, text, false, self.ascii);
        if !node.children.is_empty() {
            let deeper = if indent.contains('\n') { format!("{indent}{unit}") } else { String::new() };
            for &child in &node.children {
                self.out.push_str(&deeper);
                self.new_element(child, prefix, inside, &deeper, unit);
            }
            if !deeper.is_empty() {
                self.out.push_str(indent);
            }
        }
        self.out.push_str("</");
        let name = self.out.get(name).unwrap_or_default().to_owned();
        self.out.push_str(&name);
        self.out.push('>');
    }

    fn namespace(&mut self, name: &str, uri: &str) {
        self.out.push(' ');
        self.out.push_str(name);
        self.out.push_str("=\"");
        self.out.push_str(uri);
        self.out.push('"');
    }
}

/// The space at the end of a text, from its last line end; nothing if there is no line end.
fn space_at_end(text: &str) -> String {
    let space = text.get(text.trim_end_matches([' ', '\t', '\r', '\n']).len()..).unwrap_or_default();
    match space.rfind('\n') {
        Some(at) => {
            let at = if space.get(..at).is_some_and(|before| before.ends_with('\r')) { at - 1 } else { at };
            space.get(at..).unwrap_or_default().into()
        }
        None => String::new(),
    }
}

fn escape(out: &mut String, text: &str, attribute: bool, ascii: bool) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            // A parser would turn these into something else.
            '\r' => out.push_str("&#13;"),
            '\n' | '\t' if attribute => out.push_str(if c == '\n' { "&#10;" } else { "&#9;" }),
            c if ascii && !c.is_ascii() => {
                out.push_str("&#");
                out.push_str(&u32::from(c).to_string());
                out.push(';');
            }
            c => out.push(c),
        }
    }
}
