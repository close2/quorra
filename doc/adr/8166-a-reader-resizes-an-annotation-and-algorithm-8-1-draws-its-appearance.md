# 8166 — A reader resizes an annotation, and §12.5.5's Algorithm 8.1 draws the appearance it had

Session 2995. Status: **accepted and built** in `crates/pdf-model/src/view/comments.rs` (`Placement`,
`ViewState::resize_annotation`, `resizing`, `placed`), `view/writing.rs` and `viewer-core`'s `Edit::Resize`
(protocol byte 13). Context: ADR 8126 (move), ADR 8125 (`Locked`), `doc/todo/33` §4. Clauses: ISO 32000-2
§12.5.5 (Algorithm 8.1), §12.5.2 (Table 166), §12.5.3 (Table 167), Tables 168, 177 to 182, 195.

## The decision

1. **A resize is a map, as a move is.** `Placement { scale, by }` takes the annotation's shown `/Rect` onto
   the new rectangle (`Placement::between`), each scale positive; a move is the map whose scales are one, and
   the view composes every move and resize of an annotation into one (`Placement::then`). Every entry that
   places the annotation — Table 166's `/Rect`, `/QuadPoints`, `/CL`, `/L`, `/Vertices`, `/InkList`,
   `/Path` — goes through it, and Tables 177 and 180's `/RD`, distances between two rectangles, is scaled
   horizontally and vertically by the map's two scales. A rectangle with no width or no height, before or
   after, is `RearrangeRefusal::Degenerate`; one not finite is `NotFinite`.
2. **The appearance stream is kept, for every subtype.** §12.5.5's Algorithm 8.1 step 2: "A matrix A shall
   be computed that scales and translates the transformed appearance box to align with the edges of the
   annotation's rectangle". The clause already says what a reader does with an appearance whose rectangle is
   not its box's size, and it is a `shall`: the producer's marks, drawn by the stream's own `/Matrix` and
   `/BBox` into the new rectangle. Rebuilding would invent marks the producer did not specify, which
   CLAUDE.md's *Authoring content from nothing* forbids. So no subtype falls on the rebuilt side:
   - **with an `/AP`** (every subtype the file states one for): kept, scaled by Algorithm 8.1, its geometry
     entries mapped so they describe what is drawn;
   - **without one**: this reader's own construction draws it from the mapped entries, as it did before the
     resize — what is drawn is still the entries the producer wrote;
   - **a widget** is refused, its place being its form's (ADR 8126); a popup may be resized on its own, which
     is resizing its window.
   A stretched free text's glyphs are stretched: that is Algorithm 8.1's answer, and laying the text out again
   would be composing it.
3. **The command.** `Edit::Resize { annotation, from, to }`: two opposite corners of the new rectangle in
   device pixels, mapped through the page as a move's ends are; a drag across two pages, or one the model
   would decline for its rectangle, logs nothing. Table 167's bit 8 is asked as for a move (ADR 8125), at the
   reader's level for annotating. `Done::Resize { annotation, to }`, undone by replay; the save writes the
   annotation again under its own number with Table 166's `/M`, and Table 258's `Modify`.

## What it costs

Table 168's `/W` and `/BS` widths are not scaled: Algorithm 8.1 scales the stroke a stored appearance draws,
while a constructed one draws the stated width, so the two can differ after a non-uniform resize. A width is
not a place, and the clause states no rule that ties it to `/Rect`.
