# 10314 — Two censuses expect what the clause leaves out

Status: accepted, 2026-12-26. Context: ISO 32000-2 §7.5.5, §8.11.3.1; ADRs 5933, 7125, 7149, 9759, 9764, 10055. Tests: `crates/viewer-core/tests/selection_census.rs`,
`crates/viewer-core/tests/accessibility_census.rs`.

## The question

Both censuses were red over changes that were right, and neither expectation had followed.

- **The selection.** ADR 7125 (commit `37bd836e1`) leaves text that optional content hides out of a copy. The census still asked that selecting all
  gives the page's whole text, byte for byte. Four documents hide some.
- **The accessibility tree.** ADR 5933 (commit `83bec5871`) follows Table 15: an object numbered at or above the trailer's `Size` is missing.
  `issue15716.pdf` states 8 and its only page is object 10. So it has no page, and the census asked for one.
- **The nodes that are not form fields.** ADR 10055 (commit `1147239d5`) publishes a page's links and notes. The census compared every node with the
  widgets, so 401 nodes of untagged pages and 4160 of tagged ones had no counterpart.
- **Lines.** ADR 9764 (commit `481d7b7c4`) lets a line run in any direction. Text turned on the page was a line a letter and is now one line:
  2502 lines are 2326, and 348 214 over the whole population are 343 504. The characters and the elements are the same.
- **One page of text in drawing order.** ADR 7149 (commit `5599aae60`) leaves text on a layer that is off out of what a screen reader is given, as
  §8.11.3.1 permits. All the text of `issue11144_reduced.pdf` is such text, so 598 pages are 597.
- **Nine form fields.** ADR 9759 (commit `481d7b7c4`) makes a node of every widget an element names. The three `issue9972` files have nine more.

## Decision

Each expectation names its documents and its figures exactly:

| Document | bytes selected | bytes read |
|---|---|---|
| `issue11144_reduced.pdf` | 0 | 41 |
| `issue18823.pdf` | 69 | 77 |
| `issue269_2.pdf` | 1 | 223 |
| `visibility_expressions.pdf` | 76 | 95 |

For every other document a selection of all is still the whole text, byte for byte. A fifth document that hides text fails the census, and so does
one of the four that shows it again. The accessibility census names `issue15716.pdf` as the one document without a page.

The accessibility census compares the form fields alone with the widgets, as before, and counts links and notes by themselves, 401 and 4160. The
nine fields raise each of its floors that counts them by nine: elements from 4059 to 4068, form elements from 272 to 281, and fields with a value
from 548 to 557.

Two floors of the accessibility census are lower, each by exactly what those decisions take away. No bound was made wider. A count of documents that may differ would let one regression hide another.
