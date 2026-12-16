# 8126 — A reader moves an annotation, by a translation that keeps its appearance

Session 2990. Status: **accepted and built** in `crates/pdf-model/src/view/comments.rs`
(`ViewState::move_annotation`, `move_refused`, `translated`), `view/writing.rs` (`write_rearrangements`) and
`viewer-core`'s `Edit::Move`. Context: ADR 8125 (the `Locked` restriction it shares), ADR 7991.
Clauses: ISO 32000-2 §12.5.2 (Table 166), §12.5.3 (Table 167), §12.5.5, Tables 168, 177 to 179, 181, 182, 195.

## The decision

1. **A move is a translation**, `[dx, dy]` in the page's default user space, and the host sends a drag's two
   ends in device pixels, each mapped through the page as a free text's corners are; a drag that leaves its
   page moves nothing. A translation keeps the rectangle's size, so §12.5.5's Algorithm 8.1 maps the stored
   appearance onto it at the scale it had and the annotation looks as it did: the `/AP` is kept, not built
   again. A resize is the plan's other half and is left: it is where an appearance must be constructed anew.
2. **Every entry that places the annotation moves with it**: Table 166's `/Rect`, `/QuadPoints` (Tables 168,
   179, 195), `/CL` (177), `/L` (178), `/Vertices` (181), `/InkList` and `/Path` (182), resolved and written
   direct. `/RD` is a difference between two rectangles and stays. A markup annotation's popup does not
   follow: moving the popup on its own is moving the window, which the verb allows.
3. **The log** holds `Done::Move { annotation, by }`; the view keeps a summed offset per annotation the file
   states (`moved`) and translates an added one in place. Drawing, hit-testing and the popup list read the page
   through `ViewState::as_shown`, which drops a deleted annotation and translates a moved one. The save writes
   the annotation again under its own number, after every other annotation writer, with Table 166's `/M`.
   Table 167's bit 8 gates it as it gates a deletion (ADR 8125); a widget is refused, its place being its
   form's.
