+++
title = "What is checked"
description = "How a result gets its verdict, which rules are checked, and what no check of one report can see."
weight = 30

[extra]
seo_title = "What xwasser checks: TrinkwV limits, XWasser structure, SHAPTH rules"
+++

## The five verdicts

Every result gets exactly one. None is left out.

| Verdict | Meaning |
|---|---|
| `within` | Within every limit that can apply |
| `exceeded` | Beyond every limit that can apply |
| `by-laboratory` | The ordinance has no number but asks for something in words, and the laboratory rated it |
| `no-limit` | The ordinance has no limit for it, and the reason says why |
| `not-checked` | It cannot be decided, and the reason says why |

A result is a range, not only a number. "Below 0.02" is anything from 0 to 0.02: with a limit of 0.03 it is
within, with a limit of 0.01 it is not checked. The numbers are compared as decimals, exactly as they are
written and without rounding: with a limit of 0.010, a value of 0.0104 is over it. The limits already allow for the
uncertainty of the measurement, so nothing is taken off a value.

A number without a sign that is smaller than its own limit of quantification counts as "below" that limit. "Not
detectable" is zero for a count of organisms. For everything else it needs the limit of quantification.

If the report does not say which of several limits applies, the value must keep all of them to be within, and
break all of them to be exceeded. For example, arsenic has a stricter limit from 2028 for new plants, but a
report does not say when a plant started.

## The limits

They come from the annexes 1 to 3 of the [drinking water ordinance](https://www.gesetze-im-internet.de/trinkwv_2023/)
(TrinkwV 2023), and depend on:

- **The day of the sample**, as it is in Germany. Lead changes on 12 January 2028 from 0.010 to
  0.0050 mg/l, chromium in 2030, arsenic in 2028 and 2036. PFAS-4 has a limit from 2028. Samples from before
  24 June 2023, when the ordinance came into force, are not checked.
- **The kind of water** (`medium`). The limits are for drinking water: treated, cold, warm or mixed. If it is missing with the sample, that of
  the sampling point counts, if there is only one. Ground, surface or raw water has no limit at the waterworks.
  Anywhere else it is not checked, because water from a private well can be drinking water without treatment.
- **The sampling point** (`kategorieProbennahmestelle`). Bottled water has limits for 250 ml. Nitrite has a
  stricter one at the waterworks. Chlorate, chlorite, HAA-5 and THM have reference values at the waterworks and in the
  network (§ 41 (3)). Over them, the operator must test again at the tap. If the sampling point is missing or unknown, the
  limits of all of them can apply.
- **The unit.** Values are not converted. Another unit than that of the limit means "not checked".

Counts of organisms are compared by their volume: 1 in 1 ml is 100 in 100 ml, but 0 in 1 ml proves nothing about
100 ml. Results that only say "found" or "not found" are compared in the same way. For Legionella, reaching 100 per
100 ml is already too much.

A value that is there twice, a sign without its code, a parameter that the laboratory rated as not determined, or a
result that contradicts itself ("found" and "not detectable") is not checked either.

A value that cannot be, such as pH 74 or a negative concentration, is most likely a slip of the keyboard. It is not
checked, and a finding asks to correct it. Nobody is sent to the health office because of a lost decimal point.

## The laboratory's word

For smell, taste, TOC and the usual colony counts, the ordinance asks for something in words, such as "without abnormal
change". Colour has a number only if it was measured, but every visible change must be reported (§ 47 (1) No. 2). Only the
laboratory can judge that, so its rating (`bewertungUntersuchungswert`) decides. If it is not in order, that is a
finding with the severity `duty`.

A rating counts only if there was something to rate: a colony count or TOC without a usable value is not checked.

The same holds for every value that could not be compared: if the laboratory rates it as over a limit, the report is
not clean. That includes parameters without a limit in the annexes, because a health office can set one, and raw water
(§ 47 (2) No. 2). If the numbers say something else than the rating, a note tells you.

## Sums and similar names

PFAS, THM, HAA-5, PAH, tri- and tetrachloroethene, and pesticides have a limit for their sum, and so have nitrate and
nitrite (nitrate/50 + nitrite/3). If the sum is in the sample, it is compared. If not, it is added up:

- As the annexes say, only what was measured counts. A value below the limit of quantification adds nothing, unless
  this limit alone is more than the sum may be. For nitrate and nitrite the ordinance has no such rule, so there the
  whole range counts.
- If a substance is missing, the sum can only be too high, never fine.
- If the substances are more than the sum in the report, a note says so, and the substances decide. Ten percent are
  allowed for rounding, but never across a limit.

A single substance is `no-limit` once its sum is judged. Otherwise it is not checked.

Parameters that only sound like one with a limit, such as nitrite as nitrogen, are not compared with it. With the official
list, every parameter that the annexes do not name is `no-limit`. Without the list, this is only known for the most
common ones.

Some germs have no limit, such as Salmonella, or *Pseudomonas aeruginosa* outside of bottles. But the ordinance forbids
harmful amounts of any germ (§ 6 (1)), and no number says what that is. If some were found, they are not checked. If none
were found, the verdict is `no-limit`.

## What the platform would reject

- **The structure of the standard**: elements, their order and number, attributes, types, the codes in the schema,
  identifiers and references, and the characters of DIN 91379. A text copied from a word processor often has
  dashes or quotation marks that are not allowed.
- **The [Business Rules](https://www.xrepository.de/details/urn:xoev-de:lgl:standard:xwasser) of SHAPTH**, as of 27 August 2026: elements that others make mandatory, a remark for each
  exceeded limit, the same parameter twice in a sample, and times that are out of order.
- **What is easily forgotten before sending**, from the specification and the
  [SHAPTH developer guide](https://shapth.info/docs): the addresses of sender and receiver, placeholders from an example, attachments that nothing refers to, and the version of a corrected report.

With `gefahrInVerzug` the platform suspends its rules. Then they are only notes here. The limits stay, and so do
wrong addresses and placeholders.

Two notes are about good practice: a limit of quantification above 30 percent of the limit without a word about the reason
(annex 7), and a message marked as a test.

SHAPTH enforces its rules step by step; its
[release plan](https://shapth.info/software-hersteller/release-planung) says from when. SHAPTH compares limits too, but only after a report has been sent, and it shows the result in its web interface.

## What it cannot see

Each check lists what applies to the report at hand (`not_run`):

- whether SHAPTH knows the identifiers of the authority, laboratory, operator, plant and sampling point,
- values that a health office allowed for an area,
- codes from lists that are not part of the schema,
- whether a signature is right.

Radioactivity (annex 4) is not judged. Most of its values are about averages or a yearly dose, which one report does not
show.
