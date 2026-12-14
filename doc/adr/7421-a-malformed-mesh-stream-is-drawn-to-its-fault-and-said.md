# 7421 — A malformed mesh stream is drawn to its fault, and said

Session 2902, an audit round. Status: **accepted**. Rows: §8.7.4.5.5 to §8.7.4.5.8 (`implemented`,
unchanged). Context: review 2333's K02; ADRs 0359, 1217 and 3477.

## What held

`pdf_colour::mesh`'s three readers ended a malformed stream with a bare `break`: a type 4 vertex
carrying edge flag 3, a continuation flag with no triangle or patch before it, a type 4 stream ending
inside a triangle, a type 5 stream ending inside a row, a type 6 or 7 stream ending inside a patch.
Each drew what it had read and the page reported itself complete. `Mesh::truncated` named only the
two bounds of this program's.

## What the standard says

§8.7.4.5.5: "The stream shall provide vertex data for a whole number of triangles with appropriate
edge flags; otherwise, an error occurs." Table 81 admits the flags 0, 1 and 2, read from the two low
bits. Table 82 fixes the vertices of every row, and Table 84 the values each patch flag is followed
by. The standard says what the error is, and not what a reader draws after it.

## The decision

1. **Draw the prefix, say the fault.** Every triangle or patch before the fault is whole and placed
   where its producer put it; nothing after it can be placed, since a misread flag or a missing value
   leaves every later vertex without its triangle. That is ADR 0359's reading of a damaged content
   stream, one object over. A reader stops once, so `mesh::Stop` is one answer — the end, a bound, or
   a `MeshFault` — and `Mesh::malformed` carries the fault beside `truncated` to `Shaded::malformed`.
2. **The report is the interpreter's, a variant of its own.** `Unsupported::MalformedMesh` names the
   shading and the fault, and the corpus gate classes it `TheFile`. Not `Unsupported::Shading`, which
   the gate classes as this reader's gap, and not a class on ADR 3477's repair channel: that channel
   records a reading made *instead of* the file's, and a page that draws less than the file states is
   not complete, which only `Unsupported` says. The converter's photograph gate reads it as a page not
   drawn whole, its default.
3. **A fault before the first whole triangle or patch** leaves no mesh; the shading is refused as
   before (`ShadingError::Malformed`), now by the fault's own sentence.
4. **Where a stream ends whole.** A type 4 or 5 vertex is padded to a whole byte, so any byte after
   the last whole triangle or row begins one the stream does not finish. A patch is not padded
   (§8.7.4.5.7's reading in `mesh.rs`), so fewer than eight bits left at a patch's start are the last
   byte's padding, and eight or more begin a patch.

## Cost

A stream whose `/Length` counts a stray end-of-line in an unfiltered mesh is now reported, where it
was drawn in silence. That is the clause's error, and the report costs the page its completeness and
nothing else: the same triangles are drawn.
