# 8470 — A removed annotation the window draws nothing for owes no page, whatever its subtype

Session 3033. Status: **accepted**.
Context: ISO 19005-2 sections 6.3.1 and 6.3.3; ISO 32000-2 §12.5.2 (Table 166), §12.5.6.16,
§12.5.6.17 (Table 306), §12.5.6.18 (Table 190), §12.5.6.25; ADR 3359 (no `/Subtype`); ADR 3609
(a movie's poster drawn by the window); `doc/questions/A48`; `doc/todo/72` §4 item 1.

## Context

`the_shipped_profiles_list_every_refusal_by_site_and_reason` ranks
`annotations/subtype-defined-in-iso-32000-1` under `as-shown` at 2b as the largest `not-built-yet`
group (4): veraPDF's `6-3-3-t01-fail-q`, `-r`, `-t`, `-x` hold a `Sound`, a `Movie`, a `Screen` and a
`3D` annotation, each with no `/AP`. `as-shown`'s `preserve` keeps what the window drew on an
appended page, and refused each with "states no normal appearance stream". ADR 3359 passed over an
annotation with no `/Subtype` because no reader draws it, and kept the refusal for one with a type,
since "this viewer may construct one for it".

## Decision

Ask the construction this viewer draws. An annotation with no `/AP` is drawn from
`pdf_model::appearance::for_annotation`, so `appended_pages::drew_nothing` now also holds where that
construction's stream is empty: a `Screen` (§12.5.6.18 and Table 190 state no artwork), `3D` and
`RichMedia` at rest (their artwork is clause 13's), a `Movie` whose movie dictionary states no
`/Poster`. Such an annotation is removed with no page, and the appearance row it fails takes the
subtype row's answer, as ADR 3359 set up.

Two keep the refusal. A `Sound`'s §12.5.6.16 icon is a mark this program draws, and preserving it
would call this program's picture the producer's (A48). A movie whose Table 306 `/Poster` is `true`
leaves the page renderer's stream empty, but a window that shows video draws the movie's first
picture over `/Rect` (ADR 3609), so the window drew something: it is checked by name ahead of the
construction.

## Consequences

- `-r`, `-t` and `-x` convert under `as-shown` at 2b, one page each, veraPDF 2b compliant; `-q`
  keeps its refusal. Tests (`tests/archive/drew_nothing_subtypes.rs`): the three shapes convert with
  no page appended and both rows answered (the first fails on the source before this change); a
  `/Poster true` movie stays refused. The fixtures' outputs pass veraPDF.
- What is lost is what `forbidden-annotation` already names under `as-if-printed`: the annotation,
  and its media, none of it drawn.
