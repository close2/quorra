# 10506 — A stream inside itself is cut where it closes, and a page has a number of rounds for those that never close

Status: accepted. Sessions 3392, 3422 and 3438. Findings 3364-N01, 3421-C01, 3421-C05, 3421-C09 and 3436-C09. Amends ADR 0793 and extends ADR 1792 from glyphs to every content
stream. Clauses: ISO 32000-2 §8.10.1, §8.5.4, §8.6.6.3, §8.6.8, §8.7.3.1, §9.6.4, §11.6.5.1, §12.5.5.

## Context

A form of 758 bytes whose content is `/F Do /F Do`, naming itself, was read down to `MAX_FORM_DEPTH` along every path:
2 to the 64th readings. ADR 4167 reads a form once at each depth where it only sets state or marks nothing; one that
sets a colour, fills a pattern or states a group was not covered. Measured before this record on small files, on a loaded
machine: the window's reading did not end within 20 s, `quorra-transform render` and `redact` timed out at 25 s or
refused after 6 to 24 s at the million streams of ADR 6709, and a conversion that needs a picture of the page did not end
within 40 s; round 3364 watched one for 80 minutes.

§8.10.1 says a form "may be painted multiple times … and produces the same results each time, subject only to the graphics
state at the time it is invoked". A form that contains itself in the same state therefore has a result that contains
itself: no finite one. ADR 0793 declined to refuse by identity alone, rightly: a form entered again in *another* state is
another picture, which the clause gives and no clause forbids.

## Options

1. **A count of forms that ends the wait**, for every page. The person stops an interactive page (ADR 1809), and a count
   refuses honest fan-outs with the same number.
2. **Refuse any re-entry by identity**, as ADR 1792 does for a glyph. Loses the finite re-entries of ADR 0793.
3. **Compare the part of the state that decides which streams run**, leaving matrix, clip and colours out. It ends every
   chain soon, and it loses marks: a form that draws a square and itself a step to the right draws one square of ten.
4. **Compare the whole state, and count the rounds of chains that never close.** Chosen.

## Decision

`content/closed_chain.rs`. The interpreter keeps, for each stream it is inside, which stream it is and the graphics state
it was begun in. The one door is `Interpreter::run`, so a form, a tiling cell, a glyph description, a soft mask's group and
an appearance are held to it alike and through one another.

- **A stream met again begun alike is not entered**, and is named `Unsupported::NestingCycle`. *Alike* is every parameter a
  mark or an invocation can read: matrix, clip, colours, alphas, blend mode, line, text, overprint, transfer and the
  others, with whether colour operators are ignored and whether optional content hides the stream. Patterns are compared as
  deep as they remember one another, clips as sets of paths, soft masks by their content.
- **A colour is its space and its tints as well as what it comes to.** `sc` reads its operands in the current space (§8.6.8), and
  two spaces can begin at one colour: `DeviceGray` at black and an `Indexed` one whose entry 0 is black (§8.6.6.3). Two spaces are
  one where they say the same; a tint transform is one with itself and with no other.
- **What cannot be told alike is another state.** A wrong *alike* loses marks; a wrong *another* costs a round that is counted.
- **A round whose clip admits nothing is not entered and not named.** Its `/BBox` or `W` has closed (§8.5.4), and nothing in
  it could mark. This is how an honest repetition ends.
  **Inside a tiling cell only the clips the cell made itself are asked**: a cell is read once, at one site of its lattice,
  and copied to the rest (ADR 0430), so what the painted area leaves of that site says nothing about the others. The same
  question decides whether a form is left unread for its clip (ADR 4076), and a form there was lost from every tile where
  the first one showed none of it.
- **A tiling cell is compared as a figure on its lattice**: at another site of the same one it is the same cell, whatever the
  painted area leaves of it (§8.7.3.1), so a pattern painted with itself closes at its second round.
- **The rest is a count per page.** A *round* is a stream run inside itself. A page may ask for **8 192 rounds, and 64 more
  for each stream it begins outside any round**; 64 is `MAX_FORM_DEPTH`, all that one chain can have. A chain that invokes
  itself once a round therefore never reaches the count, however many a page places, and ten thousand of them are drawn
  whole. What reaches it forks at every round, in ever new states: two to the power of its depth, which nobody has seen
  finished. A page that forks and is drawn has a box or a depth that ends it within a few thousand rounds.
- **Past the count, no further round is entered and `NestingCycle` says so.** The page shows what was drawn until then, in the
  order the content asks for it, depth first, and everything outside the chain. The window's sentence says that this
  program stopped it and part of what it asked for is not there.
- A large page read in pieces counts its rounds over all of them, and is read whole where the count could have ended it, so
  the picture does not depend on the number of pieces.
- `MAX_FORM_DEPTH` stays, as the bound on the stack it is.
- A form cut either way is never one that ADRs 4103 and 4204 leave unread: each label its `Do`s use is reported (ADR 4104).

## Consequences

`issue19800.pdf`, two forms drawing each other at half the size, draws every size it holds, as before option 3 was tried.

- **Nobody waits longer than before for a file that closes**, and the count ends the ones that fork under a matrix, six
  patterns, a glyph or a mask.
- **Not covered**: a fan-out of *different* forms, forty each drawing the next twice, closes on nothing and ends after 2 to
  the 40th readings. Nobody watching: ADR 10507. In the window the person stops it, which is the owner's ruling (ADR 1809).
- **Not covered**: a stream this program makes has no identity, so two supplied documents importing each other through a
  reference XObject still go to the depth bound.
- **Text in a round whose clip is empty is not in the readback**, as text in a form outside the clip already is not (ADR 4076).
- Cost: one comparison for each running round of the same stream, at each re-entry; a page with none pays nothing.

Tests: `pdf-model`'s `closed_chains`, `hostile_budgets::a_form_that_draws_itself_under_two_names_is_refused_under_each`.
`hostile_budgets::marking_tiling_cells_nested_deep_stay_inside_the_list_budget` and
`::forms_and_tiling_cells_nested_deep_are_refused_by_their_list_bytes` ask the list's bound with distinct streams.
