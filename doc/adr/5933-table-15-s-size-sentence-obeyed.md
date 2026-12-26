# 5933 — Table 15's `/Size` sentence is obeyed

> **Amended by ADR 10241** (`doc/questions/A2805`): the consequence this ADR did not state — a document rebuilt because
> its `/Root` is past `/Size` could not be saved — ends: such a document is saved as a whole copy, whose table states
> every object it holds. The reading of Table 15 stands.

Status: **accepted**. ISO 32000-2 §7.5.5 (Table 15), §7.5.8.2, §7.3.10, §C.4; `CLAUDE.md`
principle 5; ADRs 2346, 2362, 5766; `doc/questions/A2196`. Supersedes ADR 5766's decision.

## Context

Table 15's `/Size` row ends:

> Any object in a cross-reference section whose number is greater than this value shall be
> ignored and defined to be missing by a PDF reader.

ADR 5766 re-argued ADR 2346's departure from it and found its ground gone, built the construction
that obeys it, and kept the departure only because an audit test of the owner's pinned it. The owner
answered Q2196: "unless there is a good reason to suspect that this is a spec but, obey it". No
such reason is known: the sentence is deliberate, and the documents it reaches are producers whose
`/Size` understates their own entries.

## Decision

- **`Section::ignoring_past_size`** takes out each in-use entry numbered past the `/Size` of the
  dictionary its section is read with: a classic table's trailer, and a cross-reference stream's
  own dictionary, which §7.5.8.2 gives the same entry. A free entry describes no object and stays;
  a `/Size` that is not a whole number states no value and takes nothing out.
- **Ignored is not unstated.** `XrefTable::highest_stated_number` still counts the number, so no
  writer gives it to a new object (ADR 2362), and `XrefTable::ignored_past_size` names the highest
  one; a table rebuilt by scanning carries both from the table it replaced, because the sections
  that stated them still stand in the file.
- **Where what is left names no catalogue, §C.4's rebuild reads the file**, as for any damaged
  table. That is the licensed answer for a table the sentence has emptied, not a way round it.
- **The owner's audit test is rewritten to assert the rule** as A2196 says:
  `an_explicit_current_entry_past_size_is_missing` reads object 5 under `/Size 6` and finds it
  missing under `/Size 4`, object 4 still read and nothing rebuilt. The audit's shard
  `doc/reviews/2038-specification-audit/shards/xref_dictionary_cells_current/features.json` names
  it by its old name; a review is a record and is not rewritten.
- **`update_numbering.rs`'s fixture states `/Size 8`, not 7.** Its subject is review 2363's W01 — an
  update must number past every stated entry, not from `/Size` — and under `/Size 7` the font it
  checks is now missing by this rule. Under `/Size 8` only object 9 is ignored, and 8 is exactly the
  number a writer numbering from `/Size` would overwrite, so the fixture still bites.
- **`size_census` asks the obeying reader what it ignored**, and prints each document's rebuild and
  page one beside it, which is what obeying costs.

## Consequences

Measured over `doc/pdf.js/test/pdfs` by `size_census`, built on main and on this change (record
2716). The documents whose sections state an in-use entry past their `/Size` are drawn by §C.4's
rebuild where their `/Root` is among the ignored numbers. `issue15716.pdf` has no page one: its
page is object 10 under `/Size 8`, so the standard defines it missing, and it moves from the
oracle's `CONTRADICTED_SUBSTITUTED_FONT` to `NO_RENDER_NO_PAGE_IN_THE_TREE` and joins the corpus
gate's `PAGELESS`. `prefilled_f1040.pdf`, whose last `/XRefStm` stream states `/Size 1` over its
own entry, loses only that entry, which nothing references. Over the affected documents the
display list, the reports, the raster and the oracle's verdicts are otherwise identical before and
after. A rebuild costs a whole-file scan on the documents it falls on, none of them in
`launch_path`'s set (ADR 2346 §3).
