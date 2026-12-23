# 9848 — Printed and kept off the screen is a flag shape of its own

Status: accepted, 2026-12-23; the built parts are `in_place.rs` (`hidden_on_screen`, `split_on_screen`,
`on_screen_history`), `lib.rs` (`prepared_after_the_stated_decisions`), `config.rs` (`AnnotationFlagAnswers`), `report.rs` and the two profiles.
Context: `doc/questions/A2683`, `doc/questions/A2551`, ADRs 2210, 2218, 2851, 8677.

## The question

ISO 32000-2 Table 167 lets an annotation be printed and kept off the screen: `NoView` and `Print` set,
`Hidden` clear. ISO 19005 section 6.3.2 admits neither `NoView` nor a clear `Print`, so the archive
either shows it or loses it. The converter had it in the shape `hidden-at-rest`, with annotations
neither the screen nor paper had, so a profile could not answer the two apart.

## Decision

1. **A fourth shape, `hidden-on-screen`**: `NoView` and `Print` set, `Hidden` and `Invisible` clear.
   `ToggleNoView` may be set: it inverts `NoView` for an event and is cleared with it. A profile that
   does not name the shape keeps the answer it had, `hidden-at-rest`'s.
2. **`as-shown` and `at-least-a-scan` answer it `preserve`**, by A2683. `NoView` is written clear and
   every bit section 6.3.2 leaves alone is the producer's. It is the loss `hidden-on-screen`, named
   per annotation in the report and in `xmpMM:History`. Where the packet will not take the entry the
   annotation is not shown in silence and the file is not refused for it: the document is prepared
   again with no row for the shape, so the annotation has the answer it had before the shape was named
   (removed, in both profiles) and the report names the removal. A fresh packet would keep the
   annotation and lose the producer's metadata, which no failed requirement asks for; that choice
   belongs to a rule of its own for a history that takes no entry.
3. **A popup goes where its annotation goes.** A popup of this shape whose annotation leaves leaves
   with it, and a popup of any discarded shape stays, its flags written conforming, where its
   annotation is kept at `hidden-on-screen`: the popup is the window that annotation opens. A popup
   the configuration answers with `stop` stops.
4. **A site's `discard` stands beside its shapes.** Naming a shape used to make every combination
   outside the shapes refuse. `at-least-a-scan` answers the site `discard`, and what no shape names -
   `Invisible`, or an `F` that is no flags - goes by that removal, as it went before the profile named
   a shape. `as-shown` states `stop` there and refuses as before; a site's `preserve` keeps what no
   shape names, as it keeps the rest.
5. **A shape answered `discard` is discarded whatever the site is answered.** `hidden-on-screen` or
   `hidden-on-hover` named alone beside a site that keeps or stops had the site's one remedy taken for
   every annotation, so the shape's own answer was read and not carried out; such a plan now answers
   each annotation by its shape (`AnnotationFlagAnswers::partitions`).
6. **`at-least-a-scan` names `visible-nonprinting` with `preserve`**: what the window drew stays.

## Consequences

`/F 0`, `/F 36` and their like stay in `at-least-a-scan`'s output where they left. `/F 36` stays in
`as-shown`'s.
