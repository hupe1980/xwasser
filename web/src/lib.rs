//! The check for the page `site/content/pruefen.md`. `site/static/pruefen.js` is the other half.
//!
//! The page asks for room with [`input`], puts a file there, and calls [`parameters`] or [`check`]. The
//! answer is JSON at [`output`]. There is no `unsafe` block: the only unsafe thing is that the names of
//! the functions must not clash.

use std::cell::RefCell;
use std::fmt::Write;

use xwasser::Parameters;

#[derive(Default)]
struct State {
    file: Vec<u8>,
    parameters: Option<Parameters>,
    answer: String,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

/// Room for a file of this length.
#[unsafe(no_mangle)]
pub extern "C" fn input(length: usize) -> *mut u8 {
    STATE.with_borrow_mut(|state| {
        state.file = Vec::new(); // two large files need not be in memory at once
        state.file = vec![0; length];
        state.file.as_mut_ptr()
    })
}

/// Whether the file is the official parameter list. Then the next checks use it.
#[unsafe(no_mangle)]
pub extern "C" fn parameters() -> bool {
    STATE.with_borrow_mut(|state| {
        let list = Parameters::read(&state.file).ok();
        let found = list.is_some();
        state.parameters = list.or(state.parameters.take());
        found
    })
}

/// Checks the file; the length of the answer.
#[unsafe(no_mangle)]
pub extern "C" fn check() -> usize {
    STATE.with_borrow_mut(|state| {
        state.answer = answer(&state.file, state.parameters.as_ref());
        state.answer.len()
    })
}

/// Where the answer is.
#[unsafe(no_mangle)]
pub extern "C" fn output() -> *const u8 {
    STATE.with_borrow(|state| state.answer.as_ptr())
}

fn answer(file: &[u8], parameters: Option<&Parameters>) -> String {
    let mut out = String::new();
    match xwasser::read(file) {
        Err(error) => {
            // A sentence of ours, without quotation marks.
            let _ = write!(out, "{{\"error\":\"{error}\"}}");
        }
        Ok(report) => {
            let check =
                parameters.map_or_else(|| xwasser::check(&report), |p| xwasser::check_with(&report, p));
            // The JSON of the core, and in front how many samples there are.
            let _ = write!(out, "{{\"samples\":{},", report.samples().count());
            out.push_str(check.to_json().trim_start_matches('{'));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::answer;

    #[test]
    fn a_report_and_no_report() {
        assert!(answer(b"%PDF-1.7", None).starts_with("{\"error\":\"Das ist keine XML-Datei."));
        let report = xwasser::Report::new(xwasser::Version::V1_0_1, "Test", "Test");
        let xml = report.ok().and_then(|report| report.write().ok()).unwrap_or_default();
        let said = answer(&xml, None);
        assert!(said.starts_with("{\"samples\":0,\"is_clean\":false,\"is_complete\":false,\"findings\":[{"));
        assert!(said.contains("\"results\":[],\"not_run\":[\"") && said.ends_with("\"]}"));
    }
}
