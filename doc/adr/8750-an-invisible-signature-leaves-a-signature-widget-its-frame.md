# 8750 — An invisible signature leaves a signature widget its frame

Session 3069. Status: **accepted**. Narrows the decline `pdf_model::xfa::generated::page_one` added for a signature widget
in a signed document.

## What the pages state

- XFA 3.3 page 496: on signing, "[t]he appearance of the signature widget changes to indicate that the document has been
  signed"; page 567: "each widget independently displays its own signed state", and the widget "never contains user
  data". Neither page states what the signed appearance looks like.
- ISO 32000-2 §12.7.5.5: the widget annotation's appearance dictionary "defines the field's visual appearance on the
  page". "Signature fields that are not intended to be visible shall have an annotation rectangle that has zero height
  and width. PDF processors shall treat such signatures as not visible. PDF processors shall also treat signatures as not
  visible if either the Hidden bit or the NoView bit of the F entry is true."

## What the census found

All eight documents the decline held back (`xfa_annual_expense_report`, `xfa_annual_voting_survey`,
`xfa_candidate_petitions`, `xfa_imm1295e`, `xfa_imm1344e`, `xfa_imm5257e`, `xfa_issue13855`, `xfa_issue14071`) sign with a
field whose `/Rect` is `[0 0 0 0]`, its normal appearance the 10-byte stream `% DSBlank`: an invisible signature, which
§12.7.5.5 says a processor "shall treat" as not visible.

## Decision

The signed state an XFA signature widget displays is the PDF widget's appearance, the only artwork either standard
names. A signed field that §12.7.5.5 makes not visible — its widget's rectangle of zero height and width, or `Hidden` or
`NoView` set — has no appearance for any widget to display, so the XFA widget is its frame, as an unsigned one is, and
nothing is declined. The widget is the field itself where they are merged, or its one kid (§12.7.5.5: "signature fields
shall never refer to more than one annotation"). A rectangle of zero width and some height is not the clause's "zero
height and width", and stays visible.

A visible signed signature is still declined by name (`SIGNED_VISIBLY`): its appearance stream is the signed state, and
the generated page does not draw a PDF appearance stream in an XFA widget's region. Drawing it — matching the XFA
widget to its AcroForm field by name, then mapping the stream's `/BBox` into the widget's region as §12.5.5 maps it into
`/Rect` — is the slice that lifts that decline. No document in either corpus needs it yet.
