# 9556 — `no-data-loss` keeps an annotation's words

Status: accepted. Session 3178. Review 3166 finding A08. Clauses: ISO 32000-2
§12.5.2, §12.5.3; ISO 19005-2 and ISO 19005-4 section 6.3.2. Builds on `doc/rfc/0014` section 7, ADRs 1285, 1942.

## Context

`no-data-loss` answered `annotations/printable-and-visible` with `append-statement`, which `doc/rfc/0014`
section 4 makes a removal stated on an appended page. `doc/pdfa-remedies.md` classes that loss as information,
kept or else a stop. What the converter did was neither: `kept_where_it_is` took any row at the site for a
`preserve`, so the note its producer hid was shown and printed while the appended page said it had been removed.
`state-every-loss` names the same step and did the same.

## Decision

**`append-statement` at a site that can also keep its object in place takes the removal it states.**
`kept_where_it_is` answers `preserve` rows alone. `state-every-loss` now removes the hidden annotation and says so.

**`no-data-loss` answers the row `preserve`**, as `keep-everything` does: a statement that a note went does not hold
its `/Contents`. `annotations/flags-entry-present` stays `append-statement`: its remedy gives the annotation the
`Print` flag and takes nothing out, and the page states that it now prints.

**Cost.** Under `no-data-loss` a hidden annotation becomes visible and prints, as it did; the report names each one.

Tests: `what_a_profile_answers::a_profile_that_loses_no_information_keeps_a_hidden_notes_words` (what the row
promises, true before by the defect above) and `::a_profile_that_states_a_removal_makes_it`.
