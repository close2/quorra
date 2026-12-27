# 10506 — A stream that invokes itself as it was begun is cut where it closes

Status: accepted. Session 3392. Finding 3364-N01. Amends ADR 0793 and extends ADR 1792 from glyphs to every content
stream. Clauses: ISO 32000-2 §8.10.1, §8.7.3.1, §9.6.4, §11.6.5.1, §12.5.5.

## Context

A form of 758 bytes whose content is `/F Do /F Do`, naming itself, was read down to `MAX_FORM_DEPTH` along every path:
2 to the 64th readings. ADR 4167 reads a form once at each depth where it only sets state or marks nothing; one that
sets a colour, fills a pattern or states a group was not covered. Measured before this record on small files, on a loaded
machine: the window's reading did not end within 20 s, `quorra-transform render` and `redact` timed out at 25 s or
refused after 6 to 24 s at the million streams of ADR 6709, and a conversion that needs a picture of the page did not end
within 40 s; round 3364 watched one for 80 minutes.

§8.10.1 says a form "may be painted multiple times … and produces the same results each time, subject only to the graphics
state at the time it is invoked". A form that contains itself in the same state therefore has a result that contains
itself: no finite one. ADR 0793 declined to refuse by identity alone, rightly: a form entered again in *another* state can
end, and does in the files it names.

## Options

1. **A count or a budget that ends the wait.** The person stops an interactive page (ADR 1809), and a count refuses honest
   fan-outs with the same number. It says nothing about the file.
2. **Refuse any re-entry by identity**, as ADR 1792 does for a glyph. Loses the finite re-entries of ADR 0793.
3. **Cut a stream that is already running and was begun alike.** Chosen.

## Decision

`content/closed_chain.rs`. The interpreter keeps, for each stream it is inside, which stream it is and the part of the
state it was begun in that decides **which streams it goes on to invoke**: the tiling patterns of the two current colours
with the patterns their cells begin with, the Type 3 font, whether text shown paints, whether colour operators are ignored,
and whether optional content hides it. A stream met again under the same is not entered; it is named, as
`Unsupported::NestingCycle`. The one door is `Interpreter::run`, so a form, a tiling cell, a glyph description, a soft
mask's group and an appearance are held to it alike and through one another.

- **What is left out is what cannot end a chain**: matrix, clip, line parameters, plain colours, alpha. They change what the
  marks look like, not which streams run. A chain that shrinks itself by a matrix at every level is cut
  where it closes, where it was drawn sixty-four levels deep before, and is reported. `issue19800.pdf` is the one tracked
  document it moves: two forms drawing each other at half the size show *Hello world* at three sizes, where a fourth and a
  smudge of the smaller ones stood above them.
- **Two levels of pattern memory and no more**: every `scn` in a cell makes a pattern that remembers the one before, so
  a comparison that followed it down would never find a chain closed.
- `MAX_FORM_DEPTH` stays, as the bound on the stack it is, for chains of different streams and for a stream that comes back
  in another state each time.
- A form cut this way is never one that ADRs 4103 and 4204 leave unread: each label its `Do`s use is reported (ADR 4104).

## Consequences

Every one of the files above is read in 0.1 to 0.4 s and its cycle is named. Sixty forms nested one in the next, and one
form placed 10 000 times, draw every mark as before.

- **Not covered**: a fan-out of *different* forms, forty each drawing the next twice, closes on nothing and ends after 2 to
  the 40th readings. Nobody watching: ADR 10507. In the window the person stops it, which is the owner's ruling (ADR 1809).
- **Not covered**: a stream this program makes has no identity, so two supplied documents importing each other through a
  reference XObject still go to the depth bound.
- Cost: one comparison for each stream already running, at each nested stream; the state compared is a few words.

Tests: `pdf-model`'s `closed_chains` (eight), `hostile_budgets::a_form_that_draws_itself_under_two_names_is_refused_under_each`.
`hostile_budgets::marking_tiling_cells_nested_deep_stay_inside_the_list_budget` and
`::forms_and_tiling_cells_nested_deep_are_refused_by_their_list_bytes` ask the list's bound with distinct streams, because
the cycles that asked it before reach no budget now.
