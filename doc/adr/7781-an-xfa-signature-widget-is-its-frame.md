# 7781 — An XFA signature widget is its frame, and its signed state is the document's

Session 2947. Status: **accepted**. Context: ADRs 7717 and 7742, `doc/todo/78` section 4b. It reads
XFA 3.3 pages 54, 496, 566–567, 832–833 and 1517, and ISO 32000-2 §12.7.4.1 and §12.7.5.5, and
moves no ledger row.

- **Its content is none.** Page 1517 gives a field containing a signature an "Implementation-defined"
  layout strategy and container, and page 567 says the field "never contains user data". This layout
  gives it no content: its natural size is its caption and its widget's margins, and data bound to it
  is not set. That is a choice where the standard defines nothing, not a reading.
- **Its frame is drawn.** Page 832's `signature` holds a `border` and a `margin`, and page 54 counts a
  signature among the text widgets, so a `margin` stating no inset inside a border takes twice the
  border's thickness a side and the font's descent on top. The widget's border is drawn about its
  region as ADR 7717 draws every widget's.
- **Its state is the document's.** Pages 496 and 567 say the widget displays whether the document is
  signed and state no artwork for either state. The layout names each signature widget in
  `Layout::signatures`; `page_one` reads the AcroForm's field tree, the field type inherited
  (§12.7.4.1), and where a `/Sig` field holds a `/V` (§12.7.5.5) it declines each signature widget by
  name, because what it would display is not drawn. An unsigned document's widget shows its frame
  alone: no page asks an unsigned widget for more than the frame the template states. Which XFA field
  a PDF signature field belongs to is not matched (a signed document declines every signature widget),
  which can hold back a page that would have been whole and never shows one that is not.
- `type`, `filter` and `manifest` select a signature's algorithm, its certificates and the nodes it
  covers (pages 832–833): signing, not drawing, and outside the drawing slice.
