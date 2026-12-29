#!/usr/bin/env python3
"""Make src/schema/table.rs from the official XWasser schemas.

The schemas are not in this repository (their licence is not known). Download them from
xrepository.de and xoev.de and pass the folder: it has `1.0.0/`, `1.0.1/` and `external/`.

    python3 -I scripts/schema_table.py FOLDER > src/schema/table.rs

The table has names, order, numbers and codes, and no text of the publisher. The script stops at
any construct the table cannot hold, so that a new version cannot lose a rule in silence.
"""

import glob
import sys
import xml.etree.ElementTree as ET

X = "{http://www.w3.org/2001/XMLSchema}"
DS = "http://www.w3.org/2000/09/xmldsig#"
VERSIONS = ("1.0.0", "1.0.1")
BUILTIN = {
    "string": "Text",
    "normalizedString": "Text",
    "token": "Text",
    "anyURI": "Text",
    "boolean": "Boolean",
    "integer": "Integer",
    "decimal": "Decimal",
    "double": "Double",
    "date": "Date",
    "dateTime": "DateTime",
    "gYear": "Year",
    "base64Binary": "Base64",
    "ID": "Id",
    "IDREF": "IdRef",
}


def stop(message):
    sys.exit(f"schema_table: the table cannot hold this: {message}")


class Schemas:
    """All global types and elements of one version, by (namespace, name)."""

    def __init__(self, folder, version):
        self.types, self.elements = {}, {}
        files = glob.glob(f"{folder}/{version}/*.xsd") + glob.glob(f"{folder}/external/*.xsd")
        for path in sorted(files):
            prefixes = {p: u for _, (p, u) in ET.iterparse(path, events=["start-ns"])}
            root = ET.parse(path).getroot()
            qualified = root.get("elementFormDefault") == "qualified"
            scope = (prefixes, root.get("targetNamespace"), qualified)
            for node in root:
                if node.tag in (X + "complexType", X + "simpleType"):
                    self.types[(scope[1], node.get("name"))] = (node, scope)
                elif node.tag == X + "element":
                    self.elements[(scope[1], node.get("name"))] = (node, scope)


def tag(node):
    return node.tag.removeprefix(X)


def parts(node):
    return [c for c in node if tag(c) != "annotation"]


def name_of(text, scope):
    prefix, _, local = text.rpartition(":")
    return scope[0].get(prefix, scope[1]), local


class Table:
    """The types of one version: name -> (attributes, particles, any)."""

    def __init__(self, folder, version):
        self.schemas = Schemas(folder, version)
        ((node, scope),) = [
            e for (_, n), e in self.schemas.elements.items() if n == "vorgang.transportieren.2010"
        ]
        self.types = {}
        self.types["Message"] = self.complex(parts(node)[0], scope)

    def reference(self, text, scope):
        key = name_of(text, scope)
        if key[0] == X[1:-1]:
            return ("simple", BUILTIN.get(key[1]) or stop(f"type {key[1]}"))
        if key[1] == "datatypeC":
            return ("simple", "Din91379")
        node, inner = self.schemas.types[key]
        if tag(node) == "simpleType":
            return ("simple", self.simple(node, inner))
        # The header has types of the same name as the report.
        label = key[1] if "xwasser" in key[0] else "G2g." + key[1]
        if label not in self.types:
            self.types[label] = None
            self.types[label] = self.complex(node, inner)
        return ("type", label)

    def simple(self, node, scope):
        (restriction,) = parts(node)
        if tag(restriction) != "restriction":
            stop(tag(restriction))
        base = self.reference(restriction.get("base"), scope)[1]
        facets = [(tag(f), f.get("value")) for f in parts(restriction)]
        kinds = {k for k, _ in facets}
        if kinds == {"enumeration"} and base == "Text":
            return "Codes(&[" + ", ".join(f'"{v}"' for _, v in facets) + "])"
        if len(facets) == 1:
            kind, value = facets[0]
            if kind == "pattern" and value.startswith("[0-9a-fA-F]{8}-"):
                return "Uuid"
            if (kind, value, base) == ("pattern", "[0-9]{4}", "Year"):
                return "Year"
            if kind == "maxLength" and base == "Din91379":
                return f"Din91379Up({value})"
        return stop(f"{node.get('name')}: {facets}")

    def complex(self, node, scope):
        attributes, particles, anything = {}, [], False
        for part in parts(node):
            kind = tag(part)
            if kind == "complexContent":
                (inner,) = parts(part)
                if tag(inner) == "extension":
                    base, base_scope = self.schemas.types[name_of(inner.get("base"), scope)]
                    attributes, particles, anything = self.complex(base, base_scope)
                elif tag(inner) != "restriction":
                    stop(tag(inner))
                more = self.complex(inner, scope)
                attributes = {**attributes, **more[0]}
                particles = particles + more[1]
                anything = anything or more[2]
            elif kind in ("sequence", "choice"):
                if part.attrib:
                    stop(f"{kind} {part.attrib}")
                for child in parts(part):
                    if tag(child) == "any":
                        anything = True
                    elif tag(child) == "element":
                        particles.append(self.particle(child, scope, kind == "choice"))
                    else:
                        stop(f"{tag(child)} in {kind}")
            elif kind == "attribute":
                self.attribute(part, scope, attributes)
            else:
                stop(kind)
        choices = [p[-1] for p in particles]
        if any(choices) and not all(choices):
            stop("a choice beside other elements")
        names = [p[0] for p in particles]
        if len(set(names)) != len(names):
            stop(f"an element twice: {names}")
        return attributes, particles, anything

    def particle(self, node, scope, choice):
        low, high = node.get("minOccurs", "1"), node.get("maxOccurs", "1")
        high = "0" if high == "unbounded" else high
        if node.get("ref"):
            space, name = name_of(node.get("ref"), scope)
            if (space, name) != (DS, "Signature"):
                stop(f"reference to {name}")
            return name, "Signature", low, high, ("type", "Signature"), choice
        form = node.get("form", "qualified" if scope[2] else "unqualified")
        if form == "qualified" and "xwasser" not in scope[1]:
            stop(f"namespace {scope[1]}")
        space = "XWasser" if form == "qualified" else "None"
        if node.get("type"):
            kind = self.reference(node.get("type"), scope)
        else:
            (inner,) = parts(node)
            label = "Inline." + node.get("name")
            if tag(inner) != "complexType" or label in self.types:
                stop(f"{node.get('name')} without a type")
            self.types[label] = self.complex(inner, scope)
            kind = ("type", label)
        return node.get("name"), space, low, high, kind, choice

    def attribute(self, node, scope, into):
        kind, simple = self.reference(node.get("type"), scope)
        if kind != "simple" or node.get("default"):
            stop(f"attribute {node.get('name')}")
        into[node.get("name")] = (node.get("use") == "required", node.get("fixed"), simple)


def characters(folder):
    """The ranges and the sequences of datatypeC."""
    root = ET.parse(f"{folder}/external/din-norm-91379-datatypes.xsd").getroot()
    (node,) = [n for n in root.iter(X + "simpleType") if n.get("name") == "datatypeC"]
    pattern = next(node.iter(X + "pattern")).get("value")
    if not (pattern.startswith("(") and pattern.endswith(")*")):
        stop("datatypeC")
    # The alternatives at the top level: split at `|` outside of parentheses.
    alternatives, depth, item = [], 0, ""
    for c in pattern[1:-2]:
        depth += (c == "(") - (c == ")")
        if c == "|" and depth == 0:
            alternatives.append(item)
            item = ""
        else:
            item += c
    alternatives.append(item)
    ranges, sequences = [], {}
    for item in alternatives:
        plain = item.replace("\\", "")
        if len(plain) == 1:
            ranges.append((plain, plain))
        elif len(plain) == 5 and plain[0] + plain[2] + plain[4] == "[-]":
            ranges.append((plain[1], plain[3]))
        elif plain[1:2] == "(" and plain.endswith(")"):
            sequences.setdefault(plain[0], []).extend(plain[2:-1].split("|"))
        elif len(plain) == 2:
            sequences.setdefault(plain[0], []).append(plain[1])
        else:
            stop(f"datatypeC: {item!r}")
    longest = {k: sorted(v, key=lambda s: (-len(s), s)) for k, v in sorted(sequences.items())}
    return sorted(ranges), longest


def quoted(text, mark):
    plain = all(c.isascii() and c.isalnum() for c in text)
    return mark + (text if plain else "".join(f"\\u{{{ord(c):x}}}" for c in text)) + mark


def main(folder):
    tables = [Table(folder, v).types for v in VERSIONS]
    names = [n for n in sorted(set(tables[0]) | set(tables[1])) if n != "Message"]
    # A type that differs between the versions has one entry for each.
    entries, index = [], [{}, {}]
    for name in ["Message", *names]:
        found = [t.get(name) for t in tables]
        if None in found or found[0] == found[1]:
            index[0][name] = index[1][name] = len(entries)
            entries.append((name, found[0] or found[1]))
        else:
            for version in (0, 1):
                index[version][name] = len(entries)
                entries.append((name, found[version]))
    if index[0]["Message"] != 0 or index[1]["Message"] != 1:
        stop("the message is expected to differ between the versions")
    signature = len(entries)
    entries.append(("Signature", ({}, [], True)))
    index[0]["Signature"] = index[1]["Signature"] = signature

    def target(kind):
        if kind[0] == "simple":
            return f"T::Simple(S::{kind[1]})"
        a, b = index[0][kind[1]], index[1][kind[1]]
        return f"T::Type({a})" if a == b else f"T::Versions({a}, {b})"

    out = [
        "// Generated by scripts/schema_table.py from the XWasser schemas 1.0.0 and 1.0.1. Do not edit.",
        "",
        "use super::{Attribute as A, Particle as P, Simple as S, Space as N, Target as T, Type};",
        "",
        "/// Every type of message 2010; the first two are the message in 1.0.0 and in 1.0.1.",
        "#[rustfmt::skip]",
        "pub(crate) static TYPES: &[Type] = &[",
    ]
    flag = {True: "true", False: "false"}
    for name, (attributes, particles, anything) in entries:
        choice = any(p[-1] for p in particles)
        out.append(f"    // {name}")
        out.append(f"    Type {{ any: {flag[anything]}, choice: {flag[choice]}, attributes: &[")
        for attribute, (required, fixed, simple) in attributes.items():
            value = f'Some("{fixed}")' if fixed is not None else "None"
            out.append(
                f'        A {{ name: "{attribute}", required: {flag[required]}, '
                f"fixed: {value}, simple: S::{simple} }},"
            )
        out.append("    ], children: &[")
        for child, space, low, high, kind, _ in particles:
            out.append(
                f'        P {{ name: "{child}", space: N::{space}, '
                f"min: {low}, max: {high}, target: {target(kind)} }},"
            )
        out.append("    ] },")
    ranges, sequences = characters(folder)
    out += [
        "];",
        "",
        "/// Characters that DIN 91379 type C allows alone, as ranges.",
        "#[rustfmt::skip]",
        "pub(crate) static CHARACTERS: &[(char, char)] = &[",
        *(f"    ({quoted(a, chr(39))}, {quoted(b, chr(39))})," for a, b in ranges),
        "];",
        "",
        "/// What may follow a character so that both are allowed together; the longest first.",
        "#[rustfmt::skip]",
        "pub(crate) static SEQUENCES: &[(char, &[&str])] = &[",
        *(
            f"    ({quoted(k, chr(39))}, &[{', '.join(quoted(t, chr(34)) for t in v)}]),"
            for k, v in sequences.items()
        ),
        "];",
    ]
    print("\n".join(out))


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
