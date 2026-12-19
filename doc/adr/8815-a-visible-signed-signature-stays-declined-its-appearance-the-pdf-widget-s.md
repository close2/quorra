# 8815 — A visible signed signature stays declined: its appearance is the PDF widget's, which the generated page does not draw

Session 3077. Status: **accepted**. Follows ADR 8750 (an invisible signature leaves the widget its frame). Code:
`crates/pdf-model/src/xfa/generated.rs` (`SIGNED_VISIBLY`).

## What the pages state

- XFA 3.3 page 499: "The fact that the document has been signed is indicated in some implementation-defined way in the
  visual representation of the signature widget." Page 496: the appearance "changes to indicate that the document has
  been signed", and the same page: "When the form is printed signature widgets are not rendered."
- ISO 32000-2 §12.7.5.5: the widget annotation's appearance dictionary "defines the field's visual appearance on the
  page"; a signature not intended to be visible has a rectangle of zero height and width, or `Hidden` or `NoView` set.

So XFA leaves the signed look to the implementation, and the one artwork either standard names for it is the PDF
widget annotation's appearance stream, which the signer's software wrote at signing.

## Decision

**Declined by name, as ADR 8750 left it**, and not built now:

1. Drawing it means matching the XFA signature widget to its AcroForm field by its name, then interpreting the widget's
   normal appearance stream into the generated page's display list, its `/BBox` and `/Matrix` mapped into the XFA
   widget's region as §12.5.5 maps them into `/Rect`. The generated page has no path that interprets a PDF content
   stream today; that path is the slice.
2. **Whether the slice is needed at all depends on the switch** (`xfa::generated::switch`), which nothing calls yet: a
   widget annotation is an annotation of the page, and if the viewer draws the page's annotations over a generated page
   as over a producer's, the signature's own appearance is drawn at its `/Rect` by §12.5.5's ordinary path and the XFA
   widget needs only its frame. That is decided where the switch is wired, not here.
3. **No document in either corpus has a visible signed signature** (the census's eight signed documents are all
   `% DSBlank` and `/Rect [0 0 0 0]`, ADR 8750), so no page waits on it.

## Consequences

`SIGNED_VISIBLY` keeps its words; its doc comment cites page 499. Reopened by the round that wires the switch (question 2)
or by a census document that holds a visible signed signature.
