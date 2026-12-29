//! The element tree: owned, and each element knows the bytes it came from.

use std::ops::Range;

use crate::{ReadError, Version};

pub(crate) type Id = u32;

/// The message itself.
pub(crate) const ROOT: Id = 0;

/// Largest input in bytes: 100 MB.
pub(crate) const MAX_BYTES: usize = 100_000_000;
/// Most elements, texts and comments.
const MAX_NODES: u32 = 5_000_000;
/// Deepest nesting; the standard needs less than 20.
pub(crate) const MAX_DEPTH: usize = 64;
/// No element of the standard has more than ten, but each can declare namespaces.
const MAX_ATTRIBUTES: usize = 100;

const SIGNATURE: &str = "http://www.w3.org/2000/09/xmldsig#";

/// The namespace of a name. The standard has elements with and without one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Space {
    None,
    XWasser,
    Signature,
    Other,
}

/// Text that is in the source, in the program, or new.
#[derive(Debug, Clone)]
pub(crate) enum Str {
    Source(u32, u32),
    Static(&'static str),
    Owned(Box<str>),
}

impl Str {
    pub(crate) const EMPTY: Str = Str::Static("");

    fn of(source: &str, text: &str) -> Str {
        // A part of the source is kept as its position. Comparing addresses is safe code.
        let start = (text.as_ptr() as usize).wrapping_sub(source.as_ptr() as usize);
        match start.checked_add(text.len()) {
            Some(end) if end <= source.len() => match (u32::try_from(start), u32::try_from(end)) {
                (Ok(start), Ok(end)) => Str::Source(start, end),
                _ => Str::Owned(text.into()),
            },
            _ => Str::Owned(text.into()),
        }
    }

    pub(crate) fn get<'a>(&'a self, source: &'a str) -> &'a str {
        match self {
            Str::Source(start, end) => source.get(*start as usize..*end as usize).unwrap_or_default(),
            Str::Static(text) => text,
            Str::Owned(text) => text,
        }
    }

    /// The same as comparing [`get`](Self::get), but most names differ in length already.
    fn is(&self, source: &str, text: &str) -> bool {
        match self {
            Str::Source(start, end) => {
                (end - start) as usize == text.len()
                    && source.as_bytes().get(*start as usize..*end as usize) == Some(text.as_bytes())
            }
            other => other.get(source) == text,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Attribute {
    pub(crate) name: Str,
    /// Only attributes without a namespace belong to the standard.
    pub(crate) space: Space,
    pub(crate) value: Str,
    /// `name="value"` in the source; `None` for a new one.
    pub(crate) span: Option<(u32, u32)>,
    pub(crate) state: State,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    Kept,
    Changed,
    Removed,
}

#[derive(Debug, Clone)]
pub(crate) struct Node {
    pub(crate) parent: Id,
    pub(crate) children: Vec<Id>,
    pub(crate) name: Str,
    pub(crate) space: Space,
    pub(crate) attributes: Vec<Attribute>,
    /// The text directly in the element, without the space between child elements.
    pub(crate) text: Str,
    /// The element in the source; empty for a new one.
    span: (u32, u32),
    /// The namespace of a child without a prefix.
    pub(crate) default_space: Space,
    /// This element, or one in it, differs from the source.
    pub(crate) changed: bool,
    /// The text differs from the source.
    pub(crate) text_changed: bool,
    /// Children of the source that are gone.
    pub(crate) removed: Vec<(usize, usize)>,
}

impl Node {
    pub(crate) fn new(parent: Id, name: &'static str, space: Space, default_space: Space) -> Self {
        Node {
            parent,
            children: Vec::new(),
            name: Str::Static(name),
            space,
            attributes: Vec::new(),
            text: Str::EMPTY,
            span: (0, 0),
            default_space,
            changed: true,
            text_changed: true,
            removed: Vec::new(),
        }
    }

    pub(crate) fn span(&self) -> Option<Range<usize>> {
        (self.span.1 > 0).then_some(self.span.0 as usize..self.span.1 as usize)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Tree {
    pub(crate) source: String,
    nodes: Vec<Node>,
    pub(crate) version: Version,
}

impl Tree {
    /// A new message without a source.
    pub(crate) fn new(version: Version) -> Self {
        let root = Node::new(ROOT, "vorgang.transportieren.2010", Space::XWasser, Space::None);
        Tree { source: String::new(), nodes: vec![root], version }
    }

    // Ids come only from this tree and nodes are never taken out of the list.
    #[allow(clippy::indexing_slicing)]
    pub(crate) fn node(&self, id: Id) -> &Node {
        &self.nodes[id as usize]
    }

    #[allow(clippy::indexing_slicing)]
    pub(crate) fn node_mut(&mut self, id: Id) -> &mut Node {
        &mut self.nodes[id as usize]
    }

    #[allow(clippy::indexing_slicing)]
    pub(crate) fn nodes_and_source(&mut self, id: Id) -> (&mut Vec<Attribute>, &str) {
        (&mut self.nodes[id as usize].attributes, &self.source)
    }

    /// Adds a node without telling its parent; `None` when the tree is full.
    pub(crate) fn push(&mut self, node: Node) -> Option<Id> {
        let id = u32::try_from(self.nodes.len()).ok().filter(|id| *id < MAX_NODES)?;
        self.nodes.push(node);
        Some(id)
    }

    pub(crate) fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Drops the nodes added after `len`; for an edit that failed.
    pub(crate) fn truncate(&mut self, len: usize) {
        self.nodes.truncate(len);
    }

    pub(crate) fn name(&self, id: Id) -> &str {
        self.node(id).name.get(&self.source)
    }

    pub(crate) fn text(&self, id: Id) -> &str {
        self.node(id).text.get(&self.source)
    }

    fn is_named(&self, id: Id, name: &str) -> bool {
        let node = self.node(id);
        node.space != Space::Other && node.name.is(&self.source, name)
    }

    /// The child elements with a name of the standard; one from another namespace is not taken for it.
    pub(crate) fn named<'a>(&'a self, id: Id, name: &'a str) -> impl DoubleEndedIterator<Item = Id> + 'a {
        let children = self.node(id).children.iter().copied();
        children.filter(move |c| self.is_named(*c, name))
    }

    pub(crate) fn child(&self, id: Id, name: &str) -> Option<Id> {
        self.node(id).children.iter().copied().find(|c| self.is_named(*c, name))
    }

    pub(crate) fn attribute(&self, id: Id, name: &str) -> Option<&str> {
        self.node(id)
            .attributes
            .iter()
            .find(|a| a.state != State::Removed && a.space == Space::None && a.name.is(&self.source, name))
            .map(|a| a.value.get(&self.source))
    }

    /// `probe[2]`: how a path names this element. Without a number if it is the only one.
    pub(crate) fn step(&self, id: Id) -> String {
        let name = self.name(id);
        let mut same = self.named(self.node(id).parent, name);
        let place = same.position(|other| other == id).unwrap_or(0);
        if place == 0 && same.next().is_none() { name.into() } else { format!("{name}[{}]", place + 1) }
    }

    /// How many elements this one is deep, the message being one.
    pub(crate) fn depth(&self, mut id: Id) -> usize {
        let mut depth = 1;
        while id != ROOT {
            id = self.node(id).parent;
            depth += 1;
        }
        depth
    }

    /// The text of the child `code`, or the text of an element without children.
    pub(crate) fn value(&self, id: Id) -> Option<&str> {
        if self.node(id).children.is_empty() {
            return Some(self.text(id));
        }
        self.child(id, "code").map(|code| self.text(code))
    }

    /// Like [`value`](Self::value), but an element without its code is not the same as no element.
    pub(crate) fn coded(&self, id: Id) -> &str {
        self.value(id).map(trim).unwrap_or_default()
    }

    /// The first of these children that is there twice, or has two codes. Then nobody knows which one counts.
    pub(crate) fn repeated(&self, id: Id, names: &[&'static str]) -> Option<&'static str> {
        let twice = |id: Id, name: &str| self.named(id, name).nth(1).is_some();
        let codes = |name: &str| self.child(id, name).is_some_and(|child| twice(child, "code"));
        names.iter().copied().find(|name| twice(id, name) || codes(name))
    }

    pub(crate) fn read(xml: &[u8]) -> Result<Self, ReadError> {
        if xml.len() > MAX_BYTES {
            return Err(ReadError::TooLarge);
        }
        // A PDF or a table. UTF-16 begins with FE or FF and is XML.
        let start = xml.strip_prefix(b"\xef\xbb\xbf").unwrap_or(xml).trim_ascii_start().first();
        if !matches!(start, Some(b'<' | 0xfe | 0xff)) {
            return Err(ReadError::NotXml { line: 1, column: 1 });
        }
        let source = std::str::from_utf8(xml)
            .map_err(
                |error| if error.error_len().is_none() { ReadError::CutOff } else { ReadError::NotUtf8 },
            )?
            .to_owned();
        if !source.is_ascii() && !declares_utf8(&source) {
            return Err(ReadError::NotUtf8);
        }
        before_parsing(&source)?;
        let options =
            roxmltree::ParsingOptions { allow_dtd: false, nodes_limit: MAX_NODES, ..Default::default() };
        let document =
            roxmltree::Document::parse_with_options(&source, options).map_err(|error| match error {
                roxmltree::Error::DtdDetected => ReadError::Dtd,
                roxmltree::Error::NodesLimitReached => ReadError::TooLarge,
                roxmltree::Error::UnexpectedEndOfStream | roxmltree::Error::UnclosedRootNode => {
                    ReadError::CutOff
                }
                other => {
                    let position = other.pos();
                    ReadError::NotXml { line: position.row, column: position.col }
                }
            })?;
        let root = document.root_element();
        let namespace = root.tag_name().namespace().unwrap_or_default();
        let version = Version::from_namespace(namespace)?;
        if root.tag_name().name() != "vorgang.transportieren.2010" {
            return Err(ReadError::OtherMessage);
        }
        let nodes = copy(&source, &document, version.namespace())?;
        drop(document);
        Ok(Tree { source, nodes, version })
    }
}

/// The declaration may name another encoding while the bytes happen to be valid UTF-8.
pub(crate) fn declares_utf8(source: &str) -> bool {
    let declaration = source.trim_start_matches('\u{feff}');
    let Some((declaration, _)) = declaration.strip_prefix("<?xml").and_then(|rest| rest.split_once("?>"))
    else {
        return true;
    };
    let Some((_, value)) = declaration.split_once("encoding") else { return true };
    let name = value.trim_start_matches([' ', '\t', '\r', '\n', '=', '"', '\'']);
    name.get(..5).is_some_and(|name| name.eq_ignore_ascii_case("utf-8"))
}

/// Refuses what the parser would need very long for: it compares each attribute of an element with the
/// others, and copies the namespaces in scope. It decides nothing else; the parser says what is no XML.
pub(crate) fn before_parsing(source: &str) -> Result<(), ReadError> {
    let mut rest = source;
    let mut depth = 0_usize;
    let after = |text: &str, end: &str| text.find(end).map(|at| at + end.len());
    while let Some(at) = rest.find('<') {
        rest = rest.get(at..).unwrap_or_default();
        let skip = [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>"), ("<!", ">"), ("</", ">")];
        if let Some((start, end)) = skip.into_iter().find(|(start, _)| rest.starts_with(start)) {
            if start == "</" {
                depth = depth.saturating_sub(1);
            }
            let inside = rest.get(start.len()..).unwrap_or_default();
            let Some(length) = after(inside, end) else { return Ok(()) };
            rest = inside.get(length..).unwrap_or_default();
            continue;
        }
        let mut quote = None;
        let mut attributes = 0;
        let mut last = b'<';
        let end = rest.bytes().position(|byte| {
            match quote {
                Some(open) if byte == open => quote = None,
                Some(_) => {}
                None if matches!(byte, b'"' | b'\'') => {
                    quote = Some(byte);
                    attributes += 1;
                }
                None if byte == b'>' => return true,
                None => last = byte,
            }
            false
        });
        if attributes > MAX_ATTRIBUTES {
            return Err(ReadError::TooLarge);
        }
        let Some(end) = end else { return Ok(()) };
        if last != b'/' {
            depth += 1;
            if depth > MAX_DEPTH {
                return Err(ReadError::TooDeep);
            }
        }
        rest = rest.get(end + 1..).unwrap_or_default();
    }
    Ok(())
}

/// An element whose end is still to come.
struct Open {
    /// In the document.
    node: roxmltree::NodeId,
    /// In the new tree.
    id: Id,
    /// Whether it has elements in it; then space between them is no text.
    has_elements: bool,
    /// The text, if it came in more than one piece.
    pieces: String,
}

impl Open {
    fn close(self, nodes: &mut [Node]) {
        if let Some(node) = nodes.get_mut(self.id as usize).filter(|_| !self.pieces.is_empty()) {
            node.text = Str::Owned(self.pieces.into());
        }
    }
}

fn copy(source: &str, document: &roxmltree::Document<'_>, xwasser: &str) -> Result<Vec<Node>, ReadError> {
    let space = |uri: Option<&str>| match uri {
        None | Some("") => Space::None,
        Some(uri) if uri == xwasser => Space::XWasser,
        Some(SIGNATURE) => Space::Signature,
        Some(_) => Space::Other,
    };
    let position = |range: Range<usize>| {
        // `MAX_BYTES` is far below `u32::MAX`.
        (u32::try_from(range.start).unwrap_or(0), u32::try_from(range.end).unwrap_or(0))
    };
    let mut nodes: Vec<Node> = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    for node in document.root_element().descendants() {
        let parent = node.parent().map(|p| p.id());
        while open.last().is_some_and(|above| Some(above.node) != parent) {
            if let Some(closed) = open.pop() {
                closed.close(&mut nodes);
            }
        }
        let above = open.last().map(|above| above.id);
        if node.is_text() {
            let text = node.text().unwrap_or_default();
            let Some(above) = open.last_mut() else { continue };
            if above.has_elements && is_space(text) {
                continue;
            }
            // A comment or a character reference can split a text; the parts belong together.
            match nodes.get_mut(above.id as usize).map(|owner| &mut owner.text) {
                Some(first @ Str::Static("")) => *first = Str::of(source, text),
                Some(first) => {
                    if above.pieces.is_empty() {
                        above.pieces.push_str(first.get(source));
                    }
                    above.pieces.push_str(text);
                }
                None => {}
            }
            continue;
        }
        if !node.is_element() {
            continue;
        }
        if open.len() >= MAX_DEPTH {
            return Err(ReadError::TooDeep);
        }
        let id = u32::try_from(nodes.len()).map_err(|_| ReadError::TooLarge)?;
        if let Some(owner) = above.and_then(|id| nodes.get_mut(id as usize)) {
            owner.children.push(id);
        }
        let attributes = node.attributes().map(|a| Attribute {
            name: Str::of(source, a.name()),
            space: space(a.namespace()),
            value: Str::of(source, a.value()),
            span: Some(position(a.range())),
            state: State::Kept,
        });
        nodes.push(Node {
            parent: above.unwrap_or(ROOT),
            children: Vec::new(),
            name: Str::of(source, node.tag_name().name()),
            space: space(node.tag_name().namespace()),
            attributes: attributes.collect(),
            text: Str::EMPTY,
            span: position(node.range()),
            default_space: space(node.default_namespace()),
            changed: false,
            text_changed: false,
            removed: Vec::new(),
        });
        let has_elements = node.first_element_child().is_some();
        open.push(Open { node: node.id(), id, has_elements, pieces: String::new() });
    }
    for closed in open {
        closed.close(&mut nodes);
    }
    Ok(nodes)
}

/// Space in the sense of XML; other white space is content.
pub(crate) fn is_space(text: &str) -> bool {
    text.bytes().all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
}

pub(crate) fn trim(text: &str) -> &str {
    text.trim_matches([' ', '\t', '\r', '\n'])
}
