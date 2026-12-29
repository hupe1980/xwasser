//! The native module of the Python package. It converts values and opens files; what is right and
//! what is wrong, the crate `xwasser` says.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use pyo3::exceptions::{PyException, PyKeyError, PyOSError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{
    PyBool, PyByteArray, PyBytes, PyDict, PyFloat, PyInt, PyList, PyMapping, PyMemoryView, PySequence,
    PyString, PyTuple,
};
use xwasser::{Element, Value, Version};

pyo3::create_exception!(xwasser, XWasserError, PyException, "Every error of this package.");
pyo3::create_exception!(
    xwasser,
    ReadError,
    XWasserError,
    "The input is not a test report or not a parameter list."
);
pyo3::create_exception!(
    xwasser,
    EditError,
    XWasserError,
    "A change was refused; the report is as it was before."
);
pyo3::create_exception!(xwasser, WriteError, XWasserError, "The report cannot be written as it is.");

fn edit_error(error: xwasser::EditError) -> PyErr {
    EditError::new_err(error.to_string())
}

/// Reads at most this much of a file; the crate refuses the same size.
const MAX_BYTES: u64 = 100_000_000;

/// An `OSError` of the fitting kind, such as `FileNotFoundError`, with the name of the file.
fn os_error(error: &io::Error, path: &Path) -> PyErr {
    let name = path.to_string_lossy().into_owned();
    match error.raw_os_error() {
        #[cfg(windows)]
        Some(code) => PyOSError::new_err((0, error.to_string(), name, code)),
        #[cfg(not(windows))]
        Some(code) => PyOSError::new_err((code, error.to_string(), name)),
        None => PyOSError::new_err(format!("{error}: {name}")),
    }
}

/// The bytes of something like `bytes`, or of the file at a path.
fn load(source: &Bound<'_, PyAny>) -> PyResult<Vec<u8>> {
    let wrong = || PyTypeError::new_err("expected a path or bytes; for text, use text.encode()");
    if let Ok(bytes) = source.cast::<PyBytes>() {
        return Ok(bytes.as_bytes().to_vec());
    }
    if let Ok(bytes) = source.cast::<PyByteArray>() {
        return Ok(bytes.to_vec());
    }
    if source.is_instance_of::<PyMemoryView>() {
        return source.call_method0("tobytes")?.extract();
    }
    if let Ok(text) = source.cast::<PyString>() {
        // A report given as text is no path, and must not get into the message of an error.
        if text.to_str()?.trim_start_matches(['\u{feff}', ' ', '\t', '\r', '\n']).starts_with('<') {
            return Err(wrong());
        }
    }
    let path: PathBuf = source.extract().map_err(|_| wrong())?;
    source.py().detach(|| {
        let read = || {
            let mut bytes = Vec::new();
            File::open(&path)?.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
            Ok(bytes)
        };
        read().map_err(|error| os_error(&error, &path))
    })
}

/// Writes a file next to the old one and then takes its place, so that a failure leaves the old one.
fn save(path: &Path, bytes: &[u8]) -> io::Result<()> {
    // Through a link: the file it leads to is replaced, not the link.
    let target = fs::canonicalize(path)
        .or_else(|_| fs::read_link(path).map(|to| path.parent().unwrap_or(Path::new("")).join(to)))
        .unwrap_or_else(|_| path.to_path_buf());
    if target.file_name().is_none() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let folder = target.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut number = 0;
    let (temporary, mut file) = loop {
        let temporary = folder.join(format!(".xwasser-{}-{number}.tmp", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&temporary) {
            Ok(file) => break (temporary, file),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists && number < 100 => number += 1,
            Err(error) => return Err(error),
        }
    };
    // Before there is anything in it to read. On Windows the only permission would be "read only".
    let allow = || match fs::metadata(&target) {
        Ok(old) if cfg!(unix) => file.set_permissions(old.permissions()),
        _ => Ok(()),
    };
    let done = allow().and_then(|()| file.write_all(bytes)).and_then(|()| file.sync_all()).and_then(|()| {
        drop(file);
        fs::rename(&temporary, &target)
    });
    if done.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    done
}

/// A Python value as one to write.
fn value(from: &Bound<'_, PyAny>) -> PyResult<Value> {
    value_in(from, 0, &mut 0)
}

/// The standard is less than 20 deep. A record that contains itself has no end.
const MAX_DEPTH: usize = 64;

/// As many as a report can have; the same list many times in itself makes more in no time.
const MAX_VALUES: usize = 5_000_000;

fn value_in(from: &Bound<'_, PyAny>, depth: usize, count: &mut usize) -> PyResult<Value> {
    *count += 1;
    if depth > MAX_DEPTH || *count > MAX_VALUES {
        return Err(edit_error(xwasser::EditError::TooLarge));
    }
    if let Ok(text) = from.cast::<PyString>() {
        return Ok(Value::Text(text.to_str()?.to_owned()));
    }
    if let Ok(flag) = from.cast::<PyBool>() {
        return Ok(Value::from(flag.is_true()));
    }
    if from.is_instance_of::<PyInt>() {
        // Not `str`, which gives the name of an enum.
        let digits = from.py().get_type::<PyInt>().call_method1("__repr__", (from,))?;
        return Ok(Value::Text(digits.extract()?));
    }
    if from.is_instance_of::<PyBytes>() || from.is_instance_of::<PyByteArray>() {
        return Err(PyTypeError::new_err("bytes are no text; a file is written as base64, as a str"));
    }
    if let Ok(record) = from.cast::<PyMapping>() {
        // A copy, because converting can run code that changes the record.
        let items = record.items()?;
        let mut fields = Vec::with_capacity(items.len());
        for item in items {
            let (name, field): (Bound<'_, PyAny>, Bound<'_, PyAny>) = item.extract()?;
            let name =
                name.cast::<PyString>().map_err(|_| PyTypeError::new_err("the names of a record are str"))?;
            // A field without a value is left out, as in a row of a database.
            if !field.is_none() {
                fields.push((name.to_str()?.to_owned(), value_in(&field, depth + 1, count)?));
            }
        }
        return Ok(Value::Record(fields));
    }
    if from.cast::<PySequence>().is_ok() {
        return Ok(Value::List(
            from.try_iter()?.map(|item| value_in(&item?, depth + 1, count)).collect::<PyResult<_>>()?,
        ));
    }
    if from.is_none() {
        return Err(PyTypeError::new_err("None is no value; use `del report[path]` to remove an element"));
    }
    if from.is_instance_of::<PyFloat>() {
        return Err(PyTypeError::new_err(
            "a float cannot keep digits such as in 0.0100; give a str or a Decimal",
        ));
    }
    let py = from.py();
    let is = |module: &str, class: &str| from.is_instance(&py.import(module)?.getattr(class)?);
    if is("decimal", "Decimal")? {
        if !from.call_method0("is_finite")?.is_truthy()? {
            return Err(PyValueError::new_err("NaN and Infinity are no measured values"));
        }
        // Never as 1E-5, which is allowed but hard to read.
        return Ok(Value::Text(from.call_method1("__format__", ("f",))?.extract()?));
    }
    if is("datetime", "date")? {
        return Ok(Value::Text(from.call_method0("isoformat")?.extract()?));
    }
    if is("uuid", "UUID")? {
        return Ok(Value::Text(from.str()?.extract()?));
    }
    let kind = from.get_type().name()?;
    Err(PyTypeError::new_err(format!(
        "cannot write {kind}; use str, int, bool, Decimal, date, datetime, UUID, dict or list"
    )))
}

fn record<'py>(py: Python<'py>, element: &Element<'_>) -> PyResult<Bound<'py, PyAny>> {
    let mut children = element.children().peekable();
    let mut attributes = element.attributes().peekable();
    let text = element.text();
    if !element.is_record() && children.peek().is_none() && attributes.peek().is_none() {
        return Ok(PyString::new(py, text).into_any());
    }
    let fields = PyDict::new(py);
    for (name, value) in attributes {
        fields.set_item(format!("@{name}"), value)?;
    }
    for child in children {
        let (name, inner) = (child.name(), record(py, &child)?);
        match fields.get_item(name)? {
            Some(list) if list.is_instance_of::<PyList>() => list.cast::<PyList>()?.append(inner)?,
            Some(first) => fields.set_item(name, PyList::new(py, [first, inner])?)?,
            None if child.is_repeatable() => fields.set_item(name, PyList::new(py, [inner])?)?,
            None => fields.set_item(name, inner)?,
        }
    }
    if !text.trim().is_empty() {
        // Against the standard, but in the file.
        fields.set_item("#text", text)?;
    }
    Ok(fields.into_any())
}

/// A test report (Prüfbericht) in a message 2010.
#[pyclass(module = "xwasser")]
struct Report {
    inner: xwasser::Report,
}

impl Report {
    /// An element as it is given back: a code or text as `str`, everything else as a `dict`.
    fn give<'py>(py: Python<'py>, element: &Element<'_>) -> PyResult<Bound<'py, PyAny>> {
        match element.code() {
            Some(code) => Ok(PyString::new(py, code).into_any()),
            None => record(py, element),
        }
    }

    fn look_up<'py>(&self, py: Python<'py>, path: &str) -> PyResult<Option<Bound<'py, PyAny>>> {
        // Without a number, something that can come more than once is always a list.
        let all = self.inner.elements(path);
        let one = all.first().is_some_and(|first| !first.is_repeatable() || path.ends_with(']'));
        if let (Some(first), true) = (all.first(), one) {
            return Self::give(py, first).map(Some);
        }
        if !all.is_empty() {
            let all = all.iter().map(|element| Self::give(py, element)).collect::<PyResult<Vec<_>>>()?;
            return Ok(Some(PyList::new(py, all)?.into_any()));
        }
        Ok(self.inner.get(path).map(|text| PyString::new(py, text).into_any()))
    }
}

#[pymethods]
impl Report {
    #[new]
    #[pyo3(signature = (version, *, product, vendor, message = None, report = None))]
    fn new(
        version: &str,
        product: &str,
        vendor: &str,
        message: Option<&Bound<'_, PyMapping>>,
        report: Option<&Bound<'_, PyMapping>>,
    ) -> PyResult<Self> {
        let version = match version {
            "1.0.0" => Version::V1_0_0,
            "1.0.1" => Version::V1_0_1,
            _ => return Err(PyValueError::new_err("version is \"1.0.0\" or \"1.0.1\"")),
        };
        let mut inner = xwasser::Report::new(version, product, vendor).map_err(edit_error)?;
        for (fields, start) in [(message, "/"), (report, "")] {
            for item in fields.map(|fields| fields.items()).transpose()?.into_iter().flatten() {
                let (path, field): (Bound<'_, PyAny>, Bound<'_, PyAny>) = item.extract()?;
                if !field.is_none() {
                    let path = path
                        .cast::<PyString>()
                        .map_err(|_| PyTypeError::new_err("the names of a record are str"))?;
                    inner.set(&format!("{start}{}", path.to_str()?), value(&field)?).map_err(edit_error)?;
                }
            }
        }
        Ok(Report { inner })
    }

    /// The version of the standard: "1.0.0" or "1.0.1".
    #[getter]
    fn version(&self) -> &'static str {
        self.inner.version().as_str()
    }

    /// The samples in the order of the report, as they are now.
    #[getter]
    fn samples(&self, py: Python<'_>) -> PyResult<Vec<Sample>> {
        self.inner.samples().map(|sample| Sample::new(py, &sample)).collect()
    }

    fn __getitem__<'py>(&self, py: Python<'py>, path: &str) -> PyResult<Bound<'py, PyAny>> {
        self.look_up(py, path)?.ok_or_else(|| match self.inner.knows(path) {
            // Not in this report, or a slip: then the message says what may be meant.
            Ok(()) => PyKeyError::new_err(path.to_owned()),
            Err(error) => PyKeyError::new_err(error.to_string()),
        })
    }

    #[pyo3(signature = (path, default = None))]
    fn get<'py>(
        &self,
        py: Python<'py>,
        path: &str,
        default: Option<Bound<'py, PyAny>>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        Ok(self.look_up(py, path)?.or(default))
    }

    fn __contains__(&self, path: &str) -> bool {
        !self.inner.elements(path).is_empty() || self.inner.get(path).is_some()
    }

    fn __setitem__(&mut self, path: &str, new: &Bound<'_, PyAny>) -> PyResult<()> {
        self.inner.set(path, value(new)?).map_err(edit_error)
    }

    fn __delitem__(&mut self, path: &str) -> PyResult<()> {
        self.inner.remove(path).map_err(|error| match error {
            xwasser::EditError::NotFound { path } => PyKeyError::new_err(path),
            error => edit_error(error),
        })
    }

    // Without it, Python would try report[0], report[1] and so on.
    #[classattr]
    #[pyo3(name = "__iter__")]
    const ITER: Option<i32> = None;

    /// Adds one more element of a list and gives its path, such as "probe[2]".
    fn add(&mut self, path: &str, value: &Bound<'_, PyAny>) -> PyResult<String> {
        self.inner.add(path, self::value(value)?).map_err(edit_error)
    }

    /// The test report as a record; `Report(..., report=...)` takes it as it is.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        match self.inner.element("") {
            Some(body) => record(py, &body),
            None => Ok(PyDict::new(py).into_any()),
        }
    }

    /// The message as XML; not changed, it is the same as the input, byte for byte.
    fn to_bytes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyBytes>> {
        let bytes =
            py.detach(|| self.inner.write()).map_err(|error| WriteError::new_err(error.to_string()))?;
        Ok(PyBytes::new(py, &bytes))
    }

    /// Writes the message to a file. An old one is replaced only when the new one is complete.
    fn write(&self, py: Python<'_>, path: PathBuf) -> PyResult<()> {
        let bytes =
            py.detach(|| self.inner.write()).map_err(|error| WriteError::new_err(error.to_string()))?;
        py.detach(|| save(&path, &bytes)).map_err(|error| os_error(&error, &path))
    }

    fn __copy__(&self) -> Self {
        Report { inner: self.inner.clone() }
    }

    fn __deepcopy__(&self, _memo: &Bound<'_, PyAny>) -> Self {
        self.__copy__()
    }

    fn __repr__(&self) -> String {
        let results: usize = self.inner.samples().map(|sample| sample.results().count()).sum();
        let samples = self.inner.samples().count();
        format!("<xwasser.Report {}: samples={samples}, results={results}>", self.inner.version().as_str())
    }
}

/// A sample (Probe) and its results.
#[pyclass(module = "xwasser", frozen, get_all)]
struct Sample {
    number: usize,
    path: String,
    taken_at: Option<String>,
    water: Option<String>,
    place: Option<String>,
    sampling_point: Option<String>,
    results: Py<PyTuple>,
}

impl Sample {
    fn new(py: Python<'_>, sample: &xwasser::Sample<'_>) -> PyResult<Self> {
        let results: Vec<_> = sample.results().map(|result| Measurement::new(&result)).collect();
        Ok(Sample {
            number: sample.number(),
            path: sample.path(),
            taken_at: sample.taken_at().map(Into::into),
            water: sample.water().map(Into::into),
            place: sample.place().map(Into::into),
            sampling_point: sample.sampling_point().map(|point| point.path()),
            results: PyTuple::new(py, results)?.unbind(),
        })
    }
}

#[pymethods]
impl Sample {
    fn __repr__(&self, py: Python<'_>) -> String {
        format!("<xwasser.Sample {}: results={}>", self.path, self.results.bind(py).len())
    }
}

/// One measured parameter of a sample (analyseergebnisParameter); codes and numbers as written.
#[pyclass(module = "xwasser", frozen, get_all, eq)]
#[derive(PartialEq)]
struct Measurement {
    path: String,
    parameter: Option<String>,
    value: Option<String>,
    unit: Option<String>,
    qualifier: Option<String>,
    rating: Option<String>,
    remark: Option<String>,
}

impl Measurement {
    fn new(result: &xwasser::Measurement<'_>) -> Self {
        Measurement {
            path: result.path(),
            parameter: result.parameter().map(Into::into),
            value: result.value().map(Into::into),
            unit: result.unit().map(Into::into),
            qualifier: result.qualifier().map(Into::into),
            rating: result.rating().map(Into::into),
            remark: result.remark().map(Into::into),
        }
    }
}

#[pymethods]
impl Measurement {
    fn __repr__(&self) -> String {
        format!("<xwasser.Measurement {}>", self.path)
    }
}

/// The verdict on one result.
#[pyclass(module = "xwasser", frozen, eq)]
#[derive(PartialEq)]
struct Judgement(xwasser::Judgement);

#[pymethods]
impl Judgement {
    #[getter]
    fn path(&self) -> &str {
        &self.0.path
    }
    #[getter]
    fn sample(&self) -> usize {
        self.0.sample
    }
    #[getter]
    fn taken_at(&self) -> Option<&str> {
        self.0.taken_at.as_deref()
    }
    #[getter]
    fn parameter(&self) -> Option<&str> {
        self.0.parameter.as_deref()
    }
    #[getter]
    fn name(&self) -> Option<&str> {
        self.0.name.as_deref()
    }
    #[getter]
    fn value(&self) -> Option<&str> {
        self.0.value.as_deref()
    }
    #[getter]
    fn qualifier(&self) -> Option<&str> {
        self.0.qualifier.as_deref()
    }
    #[getter]
    fn unit(&self) -> Option<&str> {
        self.0.unit.as_deref()
    }
    #[getter]
    fn measured(&self) -> Option<&str> {
        self.0.measured.as_deref()
    }
    #[getter]
    fn verdict(&self) -> &'static str {
        self.0.verdict.as_str()
    }
    #[getter]
    fn limit(&self) -> Option<&str> {
        self.0.limit.as_deref()
    }
    #[getter]
    fn source(&self) -> Option<&'static str> {
        self.0.source
    }
    #[getter]
    fn reason(&self) -> Option<&str> {
        self.0.reason.as_deref()
    }

    fn __repr__(&self) -> String {
        format!("<xwasser.Judgement {} {}>", self.verdict(), self.0.path)
    }
}

/// Something to act on; `str(finding)` is the sentence with its source.
#[pyclass(module = "xwasser", frozen, eq)]
#[derive(PartialEq)]
struct Finding(xwasser::Finding);

#[pymethods]
impl Finding {
    #[getter]
    fn code(&self) -> &'static str {
        self.0.code
    }
    #[getter]
    fn severity(&self) -> &'static str {
        self.0.severity.as_str()
    }
    #[getter]
    fn path(&self) -> &str {
        &self.0.path
    }
    #[getter]
    fn line(&self) -> Option<usize> {
        self.0.line
    }
    #[getter]
    fn source(&self) -> &'static str {
        self.0.source
    }
    #[getter]
    fn text(&self) -> &str {
        &self.0.text
    }

    fn __str__(&self) -> String {
        self.0.to_string()
    }

    fn __repr__(&self) -> String {
        format!("<xwasser.Finding {} {}>", self.0.code, self.0.path)
    }
}

/// The outcome of `check`.
#[pyclass(module = "xwasser", frozen)]
struct Check {
    inner: xwasser::Check,
    #[pyo3(get)]
    results: Py<PyTuple>,
    #[pyo3(get)]
    findings: Py<PyTuple>,
    #[pyo3(get)]
    not_run: Py<PyTuple>,
}

#[pymethods]
impl Check {
    #[getter]
    fn is_clean(&self) -> bool {
        self.inner.is_clean()
    }

    #[getter]
    fn is_complete(&self) -> bool {
        self.inner.is_complete()
    }

    /// Everything as one JSON object.
    fn to_json(&self) -> String {
        self.inner.to_json()
    }

    /// Everything as plain values.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        py.import("json")?.call_method1("loads", (self.inner.to_json(),))
    }

    fn __repr__(&self) -> String {
        format!(
            "<xwasser.Check findings={}, results={}>",
            self.inner.findings.len(),
            self.inner.results.len()
        )
    }
}

/// One parameter of the official list.
#[pyclass(module = "xwasser", frozen, get_all)]
struct Parameter {
    code: String,
    name: String,
    unit: String,
    teis: String,
    octoware: String,
}

impl From<&xwasser::Parameter> for Parameter {
    fn from(from: &xwasser::Parameter) -> Self {
        Parameter {
            code: from.code().into(),
            name: from.name().into(),
            unit: from.unit().into(),
            teis: from.teis().into(),
            octoware: from.octoware().into(),
        }
    }
}

#[pymethods]
impl Parameter {
    fn __repr__(&self) -> String {
        format!("<xwasser.Parameter {} {}>", self.code, self.name)
    }
}

/// The official parameter list (`shapth-parameter`), read from a genericode file.
#[pyclass(module = "xwasser", frozen)]
struct Parameters {
    inner: xwasser::Parameters,
}

#[pymethods]
impl Parameters {
    /// Reads the list from a path or bytes.
    #[staticmethod]
    fn read(py: Python<'_>, source: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = load(source)?;
        let inner =
            py.detach(|| xwasser::Parameters::read(&xml)).map_err(|e| ReadError::new_err(e.to_string()))?;
        Ok(Parameters { inner })
    }

    /// The parameters for an old code; more than one if only the laboratory knows which was meant.
    #[pyo3(signature = (*, teis = None, octoware = None))]
    fn find(&self, teis: Option<&str>, octoware: Option<&str>) -> PyResult<Vec<Parameter>> {
        match (teis, octoware) {
            (Some(code), None) => Ok(self.inner.by_teis(code).map(Into::into).collect()),
            (None, Some(key)) => Ok(self.inner.by_octoware(key).map(Into::into).collect()),
            _ => Err(PyTypeError::new_err("give either teis or octoware")),
        }
    }

    fn __getitem__(&self, code: &str) -> PyResult<Parameter> {
        self.inner.get(code).map(Into::into).ok_or_else(|| PyKeyError::new_err(code.to_owned()))
    }

    fn __contains__(&self, code: &str) -> bool {
        self.inner.get(code).is_some()
    }

    fn __len__(&self) -> usize {
        self.inner.iter().count()
    }

    fn __repr__(&self) -> String {
        format!("<xwasser.Parameters {}>", self.__len__())
    }
}

/// Reads a test report from a path or bytes.
#[pyfunction]
fn read(py: Python<'_>, source: &Bound<'_, PyAny>) -> PyResult<Report> {
    let xml = load(source)?;
    let inner = py.detach(|| xwasser::read(&xml)).map_err(|error| ReadError::new_err(error.to_string()))?;
    Ok(Report { inner })
}

/// Checks a report against the limits of the ordinance, the standard and the rules of the platform.
#[pyfunction]
#[pyo3(signature = (report, parameters = None))]
fn check(py: Python<'_>, report: &Report, parameters: Option<&Parameters>) -> PyResult<Check> {
    let inner = py.detach(|| match parameters {
        Some(parameters) => xwasser::check_with(&report.inner, &parameters.inner),
        None => xwasser::check(&report.inner),
    });
    // Made once: to read them again and again costs nothing.
    Ok(Check {
        results: PyTuple::new(py, inner.results.iter().cloned().map(Judgement).collect::<Vec<_>>())?.unbind(),
        findings: PyTuple::new(py, inner.findings.iter().cloned().map(Finding).collect::<Vec<_>>())?.unbind(),
        not_run: PyTuple::new(py, &inner.not_run)?.unbind(),
        inner,
    })
}

#[pymodule]
fn _native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add("XWasserError", py.get_type::<XWasserError>())?;
    m.add("ReadError", py.get_type::<ReadError>())?;
    m.add("EditError", py.get_type::<EditError>())?;
    m.add("WriteError", py.get_type::<WriteError>())?;
    m.add_class::<Report>()?;
    m.add_class::<Sample>()?;
    m.add_class::<Measurement>()?;
    m.add_class::<Check>()?;
    m.add_class::<Judgement>()?;
    m.add_class::<Finding>()?;
    m.add_class::<Parameters>()?;
    m.add_class::<Parameter>()?;
    m.add_function(wrap_pyfunction!(read, m)?)?;
    m.add_function(wrap_pyfunction!(check, m)?)?;
    Ok(())
}
