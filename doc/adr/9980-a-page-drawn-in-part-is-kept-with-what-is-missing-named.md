# 9980 — A page drawn in part is kept, with what is missing named

Status: accepted, 2026-12-24; built in `fonts/photographed.rs` (`admitted`), `fenced/staying.rs`,
`statement/fonts.rs` and `decision.rs` (`Loss::PictureIncomplete`). Context: ADRs 2394, 9870, 9871, 9946.
Tests: `tests/archive/the_picture_is_always_had.rs`.

## The question

A page this reader could not draw whole was not kept as a picture, so an image behind a filter nobody decodes
cost the whole document. Three more pages had no picture: one written inside the page tree and not as an
object, one whose fault is inside an annotation's appearance, and one selecting more names than are recorded.

## Decision

1. **What can be drawn is drawn, and what is missing is named** in the report, the packet's history and the
   statement page, under a loss of its own, `picture-incomplete`.
2. **A profile answers it once, in its `[profile]` table**, because one page is drawn once whichever row
   failed. `at-least-a-scan` and `as-shown` accept it: the reader sees what the window shows, and a scan
   would hold no more. `state-every-loss` accepts it on a page of statements that lists what each picture
   lacks, and refuses where that page cannot be composed. `refuse-any-loss`, `no-data-loss`,
   `only-metadata-loss`, `keep-everything` and `derive-attachments` do not name it, so the document stops.
3. **A page that is no object is given one**, with what §7.7.3.4 has it inherit.
4. **An annotation that stays, with the fault inside its appearance, is drawn into the picture**, together
   with those painted under it, and keeps its place and its action with an appearance that draws nothing.
   ISO 19005 asks an appearance of it, and the marks would otherwise be painted twice.
5. **A page that selects more than a million names is taken to show every font a picture is asked for.** The
   record stops there. The picture is right whichever fonts the page shows.

## Cost

A page drawn in part looks complete to a person who reads neither the report nor the history. That is why the
loss has a name of its own and three places that state it.
