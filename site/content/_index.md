+++
title = "xwasser: check XWasser test reports for SHAPTH and the TrinkwV"
description = "Reads, checks and writes XWasser drinking-water test reports: limits of the TrinkwV, structure and SHAPTH rules. In the browser, on the command line, in Python and Rust."
template = "index.html"

[[extra.faq]]
question = "What is XWasser?"
answer = "The German public-sector (XÖV) standard for drinking-water test reports. Laboratories and water suppliers send them to the health office through the platform SHAPTH."
link = "docs/background.md"
link_text = "XWasser and SHAPTH"

[[extra.faq]]
question = "Since when is XWasser mandatory?"
answer = "Each German state decides. Eight require it from 1 January 2027: Baden-Württemberg, Brandenburg, Bremen, Hamburg, Mecklenburg-Vorpommern, Lower Saxony, North Rhine-Westphalia and Saxony. Bavaria, Berlin and Schleswig-Holstein follow on 1 July 2027. The others had published no order by 18 December 2026."
link = "docs/background.md"
link_text = "Since when it is mandatory"

[[extra.faq]]
question = "Does a clean check mean that the platform takes the report?"
answer = "No. Only SHAPTH knows its registers of authorities, laboratories, plants and sampling points, and it rejects reports with unknown ones. The check says so each time, together with everything else it cannot see."
link = "docs/checks.md"
link_text = "What is checked"

[[extra.faq]]
question = "Which limits does it know?"
answer = "The annexes 1 to 3 of the TrinkwV, with every change they already contain, such as lead in 2028 and chromium in 2030. Pesticides need the official parameter list. Sums such as PFAS-20 are added up if they are missing. Annex 4 (radioactivity) is not judged."
link = "docs/checks.md"
link_text = "What is checked"

[[extra.faq]]
question = "Does it send my report anywhere?"
answer = "No, also not the page that checks in the browser. It works on your computer and uses no network. Findings and errors do not repeat texts from the report, because these can be about people."
link = "docs/getting-started.md"
link_text = "Getting started"

[[extra.faq]]
question = "Can my laboratory software write reports with it?"
answer = "Yes. Give it records with the names of the specification. Order, namespaces and fixed code lists follow from the version, and the check says what is still missing."
link = "docs/writing.md"
link_text = "Writing reports"

[[extra.faq]]
question = "What does it cost?"
answer = "Nothing. It is open source under the MIT or Apache-2.0 licence, and it is not affiliated with the publishers of XWasser or the operators of SHAPTH."
link = "docs/getting-started.md"
link_text = "Getting started"
+++

```python
import xwasser

report = xwasser.read("bericht.xml")

for finding in xwasser.check(report).findings:
    if finding.code == "missing-remark":
        report[finding.path] = "Hausanschluss aus Blei"

report.write("bericht-neu.xml")
```
