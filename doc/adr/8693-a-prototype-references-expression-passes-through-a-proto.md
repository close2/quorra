# 8693 — A prototype reference's SOM expression passes through a `proto`

Session 3062. Status: **accepted** — a **reading** where XFA 3.3 is silent, adopted by the owner (`doc/questions/A2533`,
answering Q2533). Supersedes ADR 8461's sentence that a `proto` is opaque to a prototype reference; the rest of 8461
stands.

## Context

Designer writes a form's styles as prototypes inside a `proto` of the root subform and names each by an expression that
steps over it: `usehref=".#som($template.#subform.designer__stylesheet.a_Para_Bold)"`, `use="designer__defaultHyphenation.
para.hyphenation"` where the field sits in a `proto`. ADR 8461 read page 96 as written — the `proto` opaque — so every
such reference was said as not followed, and ADR 8447 held the page back. The census held `xfa_bug1716816`,
`xfa_bug1721600` and `xfa_issue13633` by this alone.

## What the pages state, and what they do not

- Page 96: "Transparency is limited to nameable objects in the Form and Template DOMs." A `proto` states no attribute
  (page 809), so it is not nameable; page 97 reaches it by its tag.
- Page 225: an element is enclosed in a `proto` "purely for use as a prototype", and then it "plays no part in the form
  except when it is referenced by a use or usehref attribute on some other element".
- Pages 226–227 and 360 give the expression its context and nothing more. No page says how a prototype reference's
  expression meets a `proto`: page 96's sentence is chapter 3's, about the DOMs a script walks, and chapter 6 never
  mentions it. This is a silence on `proto` and SOM together, and the decision below is **not derived from page 96**.

## Decision

`prototype::by_som` resolves an expression as written (page 96's reading); where that names **nothing**, it resolves it
again with every `proto` transparent — its members taken as its parent's children, as a nameless subform's are (page
94) — and the element found there is the reference's. A construction declined on the second reading is declined by
name as on the first; through the `proto` page 226's "single element" still holds, so an unqualified name matching two
members is declined, never chosen between. What the first reading resolves is unchanged, so a form whose expression names
an element outside the `proto` keeps it. Layout targets (page 360) and scripts are untouched: they resolve over the
template's containers (`template::som`), which hold no `proto`'s members at all, and a `#proto` step stays declined there.

Why this reading: page 225 puts prototypes in a `proto` to be referenced, and an opaque `proto` would make a member
reachable only through the tag step `proto[n]`, an index into the `proto`s of one subform that the form's author does
not write. Designer — the producer of most forms that use prototypes — writes every such expression over the `proto`;
that is evidence about what these forms mean, never the definition of the reading (principle 5).

## Known issue and upstream

Checked by the owner's answer (A2533, 2026-12-18), not re-investigated here: no issue on `pdf-association/pdf-issues`
concerns `proto` transparency or `usehref` SOM resolution, and none is posted. XFA 3.3 is Adobe's specification, not an
ISO standard, XFA is deprecated in ISO 32000-2, and there is no active tracker for it (precedent: A2010, A2080, A2083,
A691, A1264, `doc/upstream/README.md`). The reading is recorded here alone.

## Consequences

The `THROUGH_PROTO` reason is gone; a reference resolved through a `proto` is followed and declines nothing. Tests:
`by_som::tests::a_proto_is_reached_by_its_tag_and_passed_through` (fails on the old reading),
`a_proto_is_passed_through_only_where_nothing_is_named_as_written` and
`a_layout_target_or_a_script_does_not_pass_through_a_proto`. Reopened if Adobe publishes a later XFA edition stating how
a `proto` meets a SOM expression.
