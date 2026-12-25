# 10115 — An object that is no catalog is given no interactive form

Status: **accepted**. ISO 32000-2 §7.7.2 (Table 29), §12.7.4.3, §12.5.6.6 (Table 177), §7.5.6; ADRs 0860, 1533.

## Context

A free text annotation's `/DA` names a font, and §12.7.4.3 wants that name in the `/DR` of the interactive form. So a save that adds one
to a document with no form writes a form into the catalog (`Update::state_default_font`).

`issue9418.pdf`'s newest trailer names as `/Root` object 1, which in that file is the document information dictionary: a creator, a producer
and a date. Its page is found by scanning (ADR 1533). The save restated object 1 as that dictionary with an `/AcroForm` in it.
poppler 25.03 rebuilds the original and reads its page; from our save it rebuilt a file whose newest object 1 is the restated one and found no
page. With object 1 left out of the same update, it finds the page and the annotation where it was put. The save was at fault.

## Decision

The form is written only into a dictionary that is a catalog: one whose `/Type` is `Catalog`, or one that states `/Pages`. Table 29 requires
both, and a file that omits one of them still has a catalog. Where `/Root` names neither, nothing is written there. Table 29's `/AcroForm`
is an entry of the catalog, so such a file has no place for a form, and inventing a catalog is what ADR 0860 declined.
The annotation keeps its own appearance stream, which Table 177 puts before `/DA`.

## Consequences

In such a file the font name of the note's `/DA` matches no resource: §12.7.4.3's sentence cannot be met without a catalog. This reader and
any other draw the appearance; one that lays the text out again must find the font by its name, Helv.
`owe_appearances` was already limited to a form that exists. `tests/save_where_root_is_no_catalog.rs` holds both cases.
