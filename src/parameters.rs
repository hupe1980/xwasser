//! The official parameter list, given by the user: it is not part of this crate.

use std::collections::HashMap;

use crate::tree::{before_parsing, trim};

/// Largest list in bytes: 50 MB. Version 5 has 2,020 parameters in about 5 MB.
const MAX_BYTES: usize = 50_000_000;

/// The official list of parameters (`urn:xoev-de:xwasser:codeliste:shapth-parameter`), read from the
/// genericode file on <https://www.xrepository.de>. With it [`check_with`](crate::check_with) judges
/// pesticides, and the codes of the old systems TEIS and Octoware lead to the new ones.
#[derive(Debug, Clone)]
pub struct Parameters {
    list: Vec<Parameter>,
    by_code: HashMap<String, usize>,
}

/// One entry of the list.
#[derive(Debug, Clone)]
pub struct Parameter {
    code: String,
    name: String,
    unit: String,
    teis: String,
    octoware: String,
    group: Group,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    Pesticide,
    PesticideSum,
    OtherMetabolite,
    Microbe,
    Radioactive,
    Other,
}

impl Parameter {
    /// The code, such as `15015`.
    pub fn code(&self) -> &str {
        &self.code
    }

    /// The name, such as `Blei`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The recommended unit as text, such as `mg/l`.
    pub fn unit(&self) -> &str {
        &self.unit
    }

    /// The code in TEIS; empty if there is none.
    pub fn teis(&self) -> &str {
        &self.teis
    }

    /// The key in Octoware; empty if there is none.
    pub fn octoware(&self) -> &str {
        &self.octoware
    }

    pub(crate) fn group(&self) -> Group {
        self.group
    }
}

/// Why a file is not a parameter list.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ParametersError {
    /// Over 50 MB.
    TooLarge,
    /// Not UTF-8, not XML, or with a document type declaration.
    NotXml,
    /// XML, but not the list with its columns.
    NotTheList,
}

impl std::fmt::Display for ParametersError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            ParametersError::TooLarge => "Die Parameterliste ist größer als 50 MB.",
            ParametersError::NotXml => "Die Parameterliste ist kein lesbares XML.",
            ParametersError::NotTheList => {
                "Das ist nicht die Codeliste shapth-parameter im Format Genericode (von www.xrepository.de)."
            }
        })
    }
}

impl std::error::Error for ParametersError {}

impl Parameters {
    /// Reads the list from a genericode file.
    pub fn read(xml: &[u8]) -> Result<Self, ParametersError> {
        if xml.len() > MAX_BYTES {
            return Err(ParametersError::TooLarge);
        }
        let text = std::str::from_utf8(xml).map_err(|_| ParametersError::NotXml)?;
        before_parsing(text).map_err(|_| ParametersError::NotTheList)?;
        let document = roxmltree::Document::parse(text).map_err(|_| ParametersError::NotXml)?;
        let mut list = Vec::new();
        let mut by_code = HashMap::new();
        for row in document.descendants().filter(|n| n.has_tag_name("Row")) {
            let column = |name: &str| {
                let value = row
                    .children()
                    .find(|v| v.has_tag_name("Value") && v.attribute("ColumnRef") == Some(name));
                let simple = value.and_then(|v| v.children().find(|s| s.has_tag_name("SimpleValue")));
                simple.and_then(|s| s.text()).map(trim).unwrap_or_default().to_owned()
            };
            let (code, name, kind) =
                (column("SHAPTH-Parameter-ID"), column("Parameter"), column("Stoffgruppe"));
            if code.is_empty() || name.is_empty() {
                return Err(ParametersError::NotTheList);
            }
            let group = if kind.starts_with("Pestizide") {
                // Some entries stand for several substances.
                if name.contains("Summe") || name.contains(" + ") {
                    Group::PesticideSum
                } else {
                    Group::Pesticide
                }
            } else if kind.starts_with("Nicht relevante Metabolite") {
                Group::OtherMetabolite
            } else if kind == "Mikrobiologie" {
                Group::Microbe
            } else if kind == "Radioaktivität" {
                Group::Radioactive
            } else {
                Group::Other
            };
            by_code.insert(code.clone(), list.len());
            list.push(Parameter {
                code,
                name,
                unit: column("Einheit"),
                teis: column("TEIS-Code"),
                octoware: column("Octoware-Schluessel"),
                group,
            });
        }
        if list.is_empty() {
            return Err(ParametersError::NotTheList);
        }
        Ok(Parameters { list, by_code })
    }

    /// The parameter with this code.
    pub fn get(&self, code: &str) -> Option<&Parameter> {
        self.by_code.get(code).and_then(|at| self.list.get(*at))
    }

    pub(crate) fn contains(&self, code: &str) -> bool {
        self.by_code.contains_key(code)
    }

    /// Every parameter, in the order of the list.
    pub fn iter(&self) -> impl Iterator<Item = &Parameter> {
        self.list.iter()
    }

    /// The parameters for a TEIS code. A few old codes stand for two new ones; then both are given,
    /// and only the laboratory knows which was meant.
    pub fn by_teis<'a>(&'a self, code: &'a str) -> impl Iterator<Item = &'a Parameter> {
        self.list.iter().filter(move |p| !code.is_empty() && p.teis == code)
    }

    /// The parameters for an Octoware key; like [`by_teis`](Self::by_teis).
    pub fn by_octoware<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a Parameter> {
        self.list.iter().filter(move |p| !key.is_empty() && p.octoware == key)
    }
}
