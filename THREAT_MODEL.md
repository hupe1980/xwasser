# Threat model

What can go wrong when this package reads a file from someone else, or when people rely on its verdict; what is done
about it; and which test shows it. The tests are in [`tests/`](tests) and [`python/tests/`](python/tests).

## What is protected

- **The verdict.** Someone may drink the water because of it.
- **The report.** It can name people and places, and it must not change by accident.
- **The computer** of whoever opens a file, and **the packages** that are published.

The sender of a report is not trusted. The person who runs the check is.

## Threats

| Threat | What is done | Shown by |
|---|---|---|
| A file is built to use up memory or time: huge, deeply nested, with entities that multiply | At most 100 MB, 5 million elements, 64 levels and 100 attributes in one element, the last two before parsing; no step looks at all siblings for each of them; document types are refused | `read.rs`: `input_made_to_hurt`; fuzzing |
| A record given in Python contains itself | Records have a limit for depth and size | `test_package.py`: `test_a_record_that_contains_itself` |
| A file makes the reader load other files or addresses | Document types are refused; the core has no access to files or the network | `read.rs`: `input_made_to_hurt` |
| An unclear result looks fine: a missing unit, a value below a bound that is itself too high, facts that contradict each other | Each result has a verdict; what cannot be decided is "not checked" and has its own exit code | `limits.rs`: `a_missing_fact_never_means_within`, `a_result_that_contradicts_itself` |
| The laboratory says "over the limit", and the check says "nothing found" | Each such rating is a finding unless the value was compared with a number; without a rating, a requirement in words is not checked | `limits.rs`: `the_rating_of_the_laboratory_counts`, `a_routine_report_can_be_fine` |
| A sum with a limit is left out of the report, or is less than its substances | It is added up; if a substance is missing it can be too high but never fine; a sum that is too small is a finding | `limits.rs`: `a_sum_that_is_not_in_the_report`, `a_sum_that_is_less_than_its_parts` |
| One fact more or less turns "exceeded" into "fine" | A missing fact widens what is possible and can only lead to "not checked" | `limits.rs`: `one_fact_more_never_turns_a_verdict` |
| A limit is wrong or out of date | Each limit has a test on both sides and on both sides of its date, written from the ordinance and not from the table | `limits.rs`: `both_sides_of_each_limit`, `each_date_of_change` |
| A slip of the keyboard looks like an exceeded limit, or is used to hide one | Only what cannot be is taken out, such as pH 74, and it has a finding of its own | `limits.rs`: `an_impossible_value_is_no_exceeded_limit` |
| A file in a folder is left out without a word | Each file is named with its outcome; a folder or pattern without a file is an error | `test_command.py`: `test_every_file_of_a_folder_is_named`, `test_nothing_to_check_is_no_success` |
| A similar element is taken for the real one, such as a second one or one from another namespace | Names count only with their namespace; a second one is a finding; structure is compared with the official schemas | `schema.rs`: `one_finding_for_one_fault`; `official_schemas.rs` |
| Numbers change by rounding | Exact decimals; in Python a `float` is refused | unit tests of `decimal.rs`; `test_package.py`: `test_values` |
| Writing changes something else, or breaks a signature | Only the changed place is written; a signed report that was changed is refused | `write.rs` |
| A value to write contains markup or control characters | It is escaped or refused | `write.rs`: `any_text_comes_back`, `a_refused_edit_changes_nothing` |
| Texts about people reach logs through errors or findings | They name elements, codes and numbers only; a report that is given as text instead of bytes is refused without repeating it | `privacy.rs`; `test_package.py`: `test_reading_errors` |
| A finding leads to the wrong element, and that one is corrected | Paths count elements in the same way everywhere; what no path can reach gets that of its parent | `schema.rs`: `paths_lead_to_the_element` |
| Texts in a file control the terminal, or look like others | Control and direction characters are replaced, also on the page | `test_command.py`: `test_control_characters_do_not_reach_the_terminal`, `test_every_file_of_a_folder_is_named` |
| Saving fails halfway and the report is lost | The new file takes the place of the old one only when it is complete | `test_package.py`: `test_a_failure_keeps_the_old_file` |
| A report leaves the computer when it is checked in the browser | The page makes no request after it is loaded, and its policy refuses other sites | `site/templates/check.html`: `Content-Security-Policy` |
| A file name or a report puts markup into that page | Every text is added as text; the policy refuses scripts in the page | `site/static/pruefen.js`: `make` |
| A dependency or action is replaced by something bad | One dependency in the core; lock file; actions pinned to commits; publishing without stored secrets | `deny.toml`, `.github/workflows` |

## What is left to you

- The check does not see everything. It lists what it did not see; please read this part.
- The output has no texts of the report, but it has results and dates. Treat it like the report.
- The parameter list you give is trusted for the names and kinds of parameters. Take it from the official site.
- Whether a signature is right is not checked.
- The page for the browser comes from the web site. Whoever controls that site could change it; if that matters to you,
  use the package.
