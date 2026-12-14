# 7301 — §12.5.2's departure read again, and two bare writes given their appearance dictionary

Session 2887, a clause round. Status: **accepted and built** (`pdf_model::view::writing`'s
`write_added_appearance` and `write_retyped_appearance`; `pdf_transform::attachments::with_its_appearance`).
Row: §12.5.2 (`departed`). Context: ADR 0304, which decided the departure; ADRs 2548 and 6093, which
narrowed it; the later ADRs that `cargo run -q -p conformance --bin departures` lists, read by four
Sonnet readers.

## The reading

Table 166's `/AP` row: "A PDF writer shall include an appearance dictionary when writing or updating
the PDF file except for the two cases listed below". The two cases are a `/Rect` whose opposite corners
coincide, and a `/Subtype` of `Popup`, `Projection` or `Link`. The departure is ADR 0304's. Where text a
person retyped or added can be set in no compiled-in face, and in no face of this machine's that this
program may embed, the annotation is written with its text and without `/AP`. `Written::unappeared`
names it. Table 177 makes `/AP` decisive over `/DA`, so a stale stream would draw words the file no
longer states.

## What the reading found

1. **The departure holds as argued.** None of the later ADRs weakens it, and no owner answer bears
   against it. ADRs 1425 and 2170 place the face whose licence forbids embedding under its reason, and
   ADR 2548 then took that case away. ADR 6093 met the `/DA`-names-no-face half. The note still called
   that half "owed" and "next", and that sentence is gone.
2. **Two writes were filed under no argument, and the departure's reason reaches neither.**
   - `write_retyped_appearance` removed `/AP` from a free text annotation a person emptied, returning
     "nothing owed". `write_added_appearance` left `/AP` off an added annotation whose construction
     drew nothing. A face covers the empty text, so the departure's case is not met. Drawing nothing is
     what the entries state, and `appearance::for_annotation` already writes an empty form XObject
     for exactly that. Both now write one.
   - `pdf-transform attachments --to-page` (ADR 0803) wrote its file attachment annotation with no
     `/AP`, because "a stream this crate drew would be a second artwork for the same clause". The
     stream `appearance::for_annotation` constructs is drawn from the same `pdf_model::icon` figures
     the viewer draws with, so it is the same artwork. It is now written as `/AP /N`, and only whole:
     `--icon` admits only the four §12.5.6.15 names, which draw whole. The builder
     `attachment::filing::file_attachment_annotation` still returns the dictionary alone, and the
     owner's audit test `trees_rectangles_audit.rs` reads it.

## Evidence

`pdf-model/tests/saving.rs`'s two new tests fail on the writer before this change and pass after it.
`pdf-transform/tests/writer.rs`'s page-attachment test asserted the bare dictionary and now asserts a
form XObject whose `/BBox` is the `/Rect`. Its icon is still drawn inside the rectangle and nowhere
else.

## Cost

The editor's change adds one empty stream object to an update, only where an annotation draws
nothing. `--to-page` adds one stream object per attached file. Neither is on the launch or the turn
path.
