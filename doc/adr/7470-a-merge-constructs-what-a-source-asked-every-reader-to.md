# 7470 — A merge constructs what a source asked every reader to

Session 2908, an audit round. Status: **accepted**. Rows: §12.7.3 and §12.7.4.3 (`implemented`,
unchanged). Context: review 2335's J04; ADR 3972 (the warning half); the variable-text amendment in
`CLAUDE.md`'s authoring line.

## What held

`merge` wrote `/NeedAppearances true` whenever a source stated it. Only ADR 3972's warning to the
other sources was built. It held on main.

## What §12.7.3 owes a merge

Table 224 makes the flag one entry for the whole document, "A flag specifying whether to construct
appearance streams and appearance dictionaries for all widget annotations in the document". So it
cannot be scoped to one source's widgets. Its writer obligation is "A PDF writer shall include this
key, with a value of true , if it has not provided appearance streams for all visible widget
annotations present in the document". That sentence can be met in two ways: write the flag, or
provide the appearances. The first asks every reader to redraw every other source's fields over
their producers' drawings. The second is §12.7.4.3's construction, which `variable_text.rs` already
performs under the authoring line's sanction. The second is taken.

## The decision

`pdf_transform::merge::appearances` plans, once the pages are numbered, a construction for every
crossing **text and choice** widget of a source stating the flag (`pdf_model::appearance::for_widget_in`,
one `SubsetNames` for the whole merge). That includes such widgets with an `/AP`, since under the flag
a stored stream beside them is one that source's readers redrew. It excludes buttons and signatures:
§12.7.4.3's subject is text "not known until viewing time", and this tree's reader sets aside no
other stored appearance under the flag (`pdf_model::appearance::regenerates`). Their stored `/AP`
crosses as drawn. Constructing signatures as well was the first build: `merge_corpus` caught it on
`bug1669099.pdf` and `bug1883609.pdf`, whose merged pages then drew differently. **What is constructed is what that source's reader draws.** Under the flag the reader keeps a widget's stored
stream — background, border, every mark the producer drew — and lays the value out again inside its own `/Tx` region
(`regenerates`). `for_widget_in` writes exactly that where the widget holds a stream (the saving path's
`regenerated_for_saving`), and constructs the whole appearance from `/MK` only where it holds none
(`for_annotation_in`). The second build constructed every text widget whole; `merge_corpus` caught it again on the same two
documents, whose empty field has a stored white stream and a grey `/MK /BG`, so the construction drew a grey box the
source's reader never did. A stored stream whose value cannot be laid out again is refused, and the flag stays. The widget
crosses rebuilt (`Merge::changes`), its stored `/AP` unreached, its `/AP /N` naming the constructed
stream. Each stream the construction left direct, including font programs, becomes an object of its
own (§7.3.8.1). One warning per source says how many appearances it constructed.

**A refusal keeps the flag.** A button or signature widget with no normal appearance (states are
artwork, not built here, as the archive conversion does not build them), a construction that owes
part of its drawing, and a widget written straight into `/Annots` each leave a widget unprovided. Table 224 then still requires the flag, so it is
written, the fields are named by source, and ADR 3972's warning tells the sources whose producers
drew their appearances.

**Cost.** A constructed appearance is this program's §12.7.4.3 layout frozen into the file where
the source's readers would each have laid it out. That is the same trade the archive conversion's
`need-appearances-cleared` makes, and it is said in the report.
