+++
title = "Findings"
description = "Every finding code of the check with its meaning and severity, for programs that act on them."
weight = 40

[extra]
seo_title = "All finding codes of xwasser"
+++

A finding has a `code` for programs, a `severity`, the `path` and `line` of its place, the `source` behind it,
and a German `text` that says what to do. A code keeps its meaning and is never used again for something else; the texts
can change.

The `path` can be used as it is to correct the report, also if the element is missing.

## Severities

| Severity | Meaning |
|---|---|
| `duty` | Someone must act by law |
| `reject` | The platform rejects the report |
| `may-reject` | The platform can reject the report |
| `note` | Good to know |

## Limits and rules

| Code | Meaning |
|---|---|
| `limit-exceeded` | A result is over its limit, or a sum of several is |
| `reference-exceeded` | Chlorate, chlorite, HAA-5 or THM over the reference value at the waterworks or in the network: more tests at the tap (§ 48 (5) TrinkwV) |
| `laboratory-rating` | The laboratory found something that this check cannot see: a value that was not compared or has no limit, a requirement in words that is not met, or the overall rating |
| `rating-contradicts` | The rating of the laboratory does not fit the value |
| `sum-contradicts` | The substances together are more than their sum in the report, and rounding does not explain it |
| `quantification-limit` | The limit of quantification is above 30 percent of the limit, and `kommentar` does not say why |
| `missing-remark` | An exceeded limit without `parameterauffaelligkeit` |
| `missing-dependent` | Another element makes this one mandatory |
| `wrong-dependent` | Another element asks for another value here |
| `sign-missing` | Rated as below a limit of detection, but nothing at the value says so |
| `duplicate-parameter` | The same parameter twice in a sample |
| `time-order` | A step lies before the one before it |

## Ready to send

From the specification, and from the checklist and the known faults that SHAPTH publishes for makers of software.

| Code | Meaning |
|---|---|
| `address` | Sender or receiver has none of the prefixes of the specification (`lab:`, `ghb:`, `mlb:`, `olb:`, `wsp:`, `whp:`) with an ID, the ID of the laboratory is empty, or the sender is another laboratory |
| `placeholder` | A text still has the `DUMMY` of an example |
| `impossible-value` | A value that cannot be, such as pH 74 or a negative concentration. The result is not checked, and it is no exceeded limit |
| `version` | `versionsnummer` is below 1 |
| `correction` | A corrected report without the next version, the note or the mark at each result |
| `test-message` | The message has the attribute `test`: it must not be processed in production |
| `unused-attachment` | An `anlage` that nothing refers to |

## Structure

| Code | Meaning |
|---|---|
| `missing` | A mandatory element is missing |
| `unknown-element` | The standard has no such element here, or it has the wrong namespace |
| `order` | The elements are in the wrong order; said once for each parent |
| `too-many` | More of an element than allowed |
| `choice` | Exactly one of several elements must be there |
| `text` | Text between elements |
| `missing-attribute` | A mandatory attribute is missing |
| `unknown-attribute` | The standard has no such attribute here |
| `fixed-value` | The standard allows only one value for this attribute |
| `invalid-value` | Not a number, time, UUID or whatever is expected |
| `character` | A character that DIN 91379 does not allow |
| `unknown-code` | The code is not in its list |
| `duplicate-id` | An `id` that is already used |
| `unknown-reference` | A reference to an `id` that is not in the report |
