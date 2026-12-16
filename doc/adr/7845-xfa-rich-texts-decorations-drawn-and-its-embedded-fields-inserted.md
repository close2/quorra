# 7845 — XFA rich text's decorations drawn, and its embedded fields inserted

Session 2955. Status: **accepted**. Context: ADR 7798 (rich text laid out), ADR 1634 (chapter 27's
subset and its decoration geometry), ADR 1660 (an embedded object in a PDF field's rich text). It
reads XFA 3.3 pages 221–222, 228, 549–550, 1208 and 1222, and moves no ISO 32000-2 ledger row.

## Underline and line through (page 1208)

- **What the clause states.** *Underline and Strikethrough*: "Underlining is rendered on the
  baseline in the same color as the associated text", by `text-decoration`'s `underline`, `word`,
  `double`, `double word` and `line-through`, alone or together. It states no offset from the
  baseline and no thickness, for an underline or a line through, and CSS2 section 16.3.1 leaves
  both to the user agent.
- **What is built.** `xfa_form::layout::TextRun` carries a `Decoration` (its underline and whether
  a line strikes it through); each rich run takes its span's. The host draws it:
  `pdf_model::xfa::generated` fills each line in the run's colour after its glyphs, the whole run's
  width, or each word's where the underline breaks at word boundaries (a word ends at white space).
- **The geometry is a choice, and it is the program's one choice** — the constants
  `pdf_model::rich_text`'s layout already draws a PDF field's chapter 27 decorations with (ADR
  1634), not a second set: an underline's top a tenth of an em below the baseline, a double
  underline's second a tenth of an em below the first, a line through 0.28 em above the baseline,
  each a twentieth of an em thick. The font's own `post` underline position and thickness were
  considered: `pdf_font` does not read them, and a face that had them would still leave the line
  through, which `post` does not state, to this choice. "On the baseline" is read as the line
  hanging from it rather than centred on it, where it would cross every glyph's foot.
- **A broken line ends at its last character.** The white space a line ends in is not drawn (CSS
  2.1 section 16.6.1), so a rich line's runs stop at its last unit, and no underline reaches past
  a word into the margin.

## An embedded object (pages 221, 1222)

- **What the clause states.** *Embedded Object Specifications*: a `span`'s `xfa:embed` names text
  that "the referenced data is inserted at the point where the external reference appears";
  `xfa:embedType` says whether it is a SOM expression or a URI; `xfa:embedMode` whether the
  imported text's styling is kept. Page 221 formats it "according to any relevant format picture
  clauses".
- **What the corpora state.** Every embed in the linked corpus is `embedType="uri"`,
  `embedMode="raw"`, and a fragment, `#floatingField000041` or `#<uuid>`: Designer's "floating
  fields", each a hidden field holding a page number or a total.
- **The reading.** Page 1222 defines neither kind further. A URI that is a fragment alone is a
  same-document reference (RFC 3986 section 4.4), and the template's own `#ID` form names the
  element whose `id` is `ID` (`usehref`, page 228: "When a URI is not supplied the prototype is in
  the referencing document"). So `#ID` inserts the value of the field with that `id`, displayed as
  the field displays it (its format picture, page 164's Rule 3) in the span's style. A plain value
  states no styling, so `raw` and `formatted` insert the same characters.
- **Declined by name**, inserting nothing: a SOM expression (this layout evaluates none), a URI
  outside the document (never fetched; pages 549–550 make it an automatic external reference,
  resolved only where trusted), an embed with neither type, an id no container states, an object
  that is not a field of plain text, a field of rich text, a field the merge made no instance of.
- **No script runs** (the reader's level `off`): a floating field whose value a `layout:ready`
  script would set inserts its value without the script, empty where the template and data give
  none, as every other such field is drawn.
- `xfa_form::rich_text::markup::Piece::Embed` keeps the reference where the span stands; a PDF
  field's readers (`pdf_model::rich_text`, the popup) still draw the span as what it holds and note
  the object (ADR 1660), since a field has no XFA form to resolve it in.

## Left

Tabs and tab stops (page 1205; 19 documents), then UAX #14 beyond LB18 (47), each in the census's
order; a number picture the layout's fixture did not apply (`zz,zz9.99`), not looked into here.
