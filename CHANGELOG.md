# Changelog

## 0.1.0 (2026-12-29)

The first release with functions, for the browser, the command line, Python and Rust.

- Reads test reports (message 2010) in the versions 1.0.0 and 1.0.1.
- Checks every result against the annexes 1 to 3 of the drinking water ordinance, with the changes up to
  2036, and says who must report it. What cannot be decided is "not checked", with the reason.
- Adds up sums that are not in the report: PFAS, THM, HAA-5, PAH, tri- and tetrachloroethene, pesticides, and nitrate
  with nitrite.
- Reports what the laboratory rates as over a limit, also if the value cannot be compared.
- Checks the structure of the standard, the characters of DIN 91379 and the Business Rules of SHAPTH as
  of 27 August 2026, and names all faults with line and path.
- Finds what is forgotten before sending: wrong addresses, placeholders of an example, impossible values, attachments
  that nothing refers to, and incomplete corrections.
- Changes reports and writes them back; what was not changed keeps its bytes. Writes new reports from
  records.
- Reads the official parameter list, for pesticides and for old TEIS and Octoware codes.
- A [page](https://hupe1980.github.io/xwasser/pruefen/) that checks reports in the browser, without sending them anywhere.
- The command `xwasser check` for files, folders and patterns, with text in German or JSON.

## 0.0.1 (2026-12-29)

- The name, reserved on crates.io and PyPI; no function yet.
