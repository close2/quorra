# 11577 — A document nothing else answers is written as pictures

Superseded in part by ADR 11614 (attached files are carried, and PDF/A-4f is offered where one is).
Superseded in part by ADR 11590 (the third option is built).
Status: accepted, 2026-12-31; built in `as_pictures.rs`, `fonts/photographed/whole.rs` and
`decision.rs` (`Loss::DocumentAsImages`). Context: ADRs 2502, 2516, 9979, 9980, 9981, 10017.
Tests: `tests/archive/a_document_as_pictures.rs`, `tests/archive/whole_population.rs`.

## The question

The picture of a page answers a problem in that page's content. A problem that sits on no page had no last
answer: a structure no rebuilding restates, a file that does not open or conform once written, a budget
spent, more objects than can be numbered, a form field's value that cannot be laid out. The document was
refused, though the window shows every page of it.

`doc/scope-ratifications.md` puts a document archived as the picture this reader draws of it on the near side
of the authoring line, where nothing that keeps more meets the target.

## What can be done, by what each costs

1. **Refuse.** Nothing is archived.
2. **A new file of one picture a page, the text under each.** Tags, layers, links, form fields, outline, page
   labels, attached files and scripts are lost.
3. **The same with the outline, the page labels and the links carried over.** Less is lost. Each is read
   through the structure that was just found to defeat a conversion, and each names pages by the objects
   that are not carried, so a destination has to be resolved to a page and a place in the new page's space.
4. **The same with the source attached.** The converter adds nothing beside the conversion, so no.

## Decision

1. **The second is built.** The new file is made in memory and then converted as any source is, by the same
   rows, and checked again. No second road to a conforming file exists.
2. **It comes after everything.** It is tried only when the conversion made no file. It is never tried where a
   row the profile answers `stop` failed, where a signature the profile keeps stopped the document, or where
   the answer of a person's tool is awaited, or where the profile left untaken a key that lifts the refusal:
   those are answers, not the want of one. Nor is it tried where the catalog states `/NeedsRendering true`
   (ISO 32000-2 Table 29). The pages such a file holds stand in for the ones its form is to be built into,
   and their picture would archive a request to use another viewer.
3. **What says which document this is goes along**, in three steps: the information, the metadata packet and
   the language; the information alone; nothing. The first that stands is taken and the report says which.
   A metadata packet that is itself the problem costs the packet and not the pages.
4. **A page is drawn with its annotations**, each as the window shows it, because none of them is carried. What
   the window could not draw is named under `picture-incomplete`, whose setting governs it here too. A document
   no page of which shows a mark is refused: blank pages would say of it what is not so.
5. **At 2b, 2u, 4 and 4e.** Level A asks tags, and ISO 19005-4 Annex A.2 asks an embedded file of 4f. The new
   file has neither.
6. **`at-least-a-scan` alone takes it**, since a scan is what its name promises. `as-shown` refuses: a link
   followed and a field filled were on the screen. `state-every-loss` refuses: at an information site it keeps
   or stops, and one entry that cannot be kept would otherwise cost every link. A person's own profile may
   write `append-statement`, and the appended page then lists the loss and its reason. The other profiles
   lose less than this by their own terms.

## Cost

`at-least-a-scan` writes a file where it refused, and that file can be the answer to a small fault: an `/Info`
that is a number costs a document its links at PDF/A-4. The report's first words are the loss and the
requirement with its cause, so that a missing smaller answer is seen as one and can be built.

The third option is not built. It would cut the loss for a document whose outline is sound and whose fault is
elsewhere.
