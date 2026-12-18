# 8621 — The site-wide flag removal keeps a mark whose only failing bit means nothing

Session 3052. Status: **accepted**. Row: `annotations/printable-and-visible` (ISO 19005-2 and ISO
19005-4 section 6.3.2). Context: ISO 32000-2 §12.5.3 (Table 167), §12.5.6 (Table 171); ADRs 1234,
2851, 6200, 8605; `doc/profiles/as-if-printed.toml`.

## Context

ADR 8605 kept an annotation whose flags, read as Table 167 gives them meaning, already meet section
6.3.2, but only on the per-shape plan. The site-wide removal, `as-if-printed`'s answer to the row,
still took every annotation whose stated `/F` fails. veraPDF's part 4 `6-3-2-t02-fail-a` is one
`Line` stating `/F 5`, Invisible and Print. Table 167 says Invisible "[a]pplies only to annotations
which do not belong to one of the standard annotation types", and `Line` is one (Table 171), so the
line is on the screen and on paper. The profile's own reason for `discard` is "a hidden or
non-printing annotation is exactly what paper lost". Paper did not lose this one: removing it took a
printed mark out of a copy whose yardstick is what a printed copy shows.

The report filed it badly too. Every removal, for a subtype or for flags, was listed under "removed
for a subtype ISO 19005 does not admit".

## Decision

- **The split is made once, before any policy is asked.** `prepare_hidden_annotations` partitions the
  population with `in_place::already_permitted` into `HiddenAnnotations::permitted` and the rest.
  `permitted` is kept under all three policies (removal, show, shapes) and written with
  `flags_permitting`, which clears only the meaningless bit. A popup whose parent leaves still goes
  with it, whatever its own flags read as.
- **Where the removal then takes nothing, the row loses nothing.** `hidden_for_good::met_by_removing_nothing`
  turns an authorised or unauthorised `hidden-annotation-removed` decision into a mechanical one when
  `permitted` is all of the population. A loss nobody took is not reported as taken. The rewrite's
  description names the kept case.
- **Each removal is filed under its cause.** A removal for a subtype carries no flags. One for flags
  carries the `/F` its producer wrote and gets its own heading. A kept annotation whose only failing
  bit was that `Invisible` is listed apart from one its producer hid or kept off paper.

## Consequences

- `-a` converts under `as-if-printed` with its line kept, `/F 4`, and the row mechanical. veraPDF
  1.30 finds the output compliant at part 4, and this reader draws it exactly as it draws the source.
- `refuse-any-loss` converts it too: nothing is lost, so nothing needs authorising.
- No census count moves: `-a` already converted under `as-if-printed`, by the removal.
- Test: `a_printed_line_stays_under_the_site_wide_removal`, at 2b and 4.
