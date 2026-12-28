# 3406 — A redaction names what stays

2026-12-27, `pdf-viewer-audit3406`, `round-3406` at `6d030f9d8`. A reading-and-fixing round on review 3403, for a build round to gate.

- **C01 to C04, C06, held, and mended by one rule.** An object that a region cut and that stays in the file for another use is named, always
  ([ADR 10538](../adr/10538-what-a-redaction-keeps-is-named-unless-it-is-certain-to-be-seen.md), decided again). The closed list of what
  hides nothing is gone, with the walk of later marks. What stays is read from what the writer carried. No reason against the rule was found.
- **C08, held.** One line for an object however many pages cut it, one for objects of which the same is true, and these before every other
  note.
- **C05 and C07, held.** Each region is tested on its own block of samples, and an inline picture is charged
  ([ADR 10539](../adr/10539-what-a-redaction-decodes-and-measures-is-charged.md), with its limits for A4 and A0 at 600 dpi).
- **C09, held.** An action that lost both its `/SD` and the page of its `/D` is counted apart and said to go nowhere
  ([ADR 10452](../adr/10452-an-insertion-stops-at-a-page-nobody-chose.md)).
- **C10, answered by the rule.** The conditions it asked tests for are gone; each way of hiding is a row of a table that has every one named.
- **The attack** drew a picture, a word, a drawing and a form in thirteen ways and asked the written file for each. One stayed unsaid: a
  drawing written as a clipping path with a fill behind it. The fill goes and the outline stays (ADR 1248). It is named now; to cut it is a
  finding for a round of its own. A content stream that two pages name and an appearance that two annotations show were silent on the base.
- **Corrected in place**: ADRs 10450, 10452, 10456, 10538 and 10539, which had not landed.
- **Question.** None; Q2901 and ADRs 10570 to 10577 are unused.

**Gates.** None ran: a build round gates this draft. In the shared compile slot the unit tests of `pdf-transform` and eight of its test files
passed, but for six tests of `update` that open `PDF20_AN001-BPC.pdf`, which the slot does not hold. The new tests failed on the base first,
but for the limits at 600 dpi, which ask a function the base does not have, and for the one that holds the report silent where nothing stays.
