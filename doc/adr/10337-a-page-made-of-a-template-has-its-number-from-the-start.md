# 10337 — A page made of a template has its number from the start

Status: accepted, 2026-12-26. ISO 32000-2 §12.7.8.3.3, §12.5.2, §7.7.3.2. Extends ADRs 6157, 10082 and 10227. Code:
`crates/pdf-model/src/view/added_pages.rs`, `pages.rs`, `comments.rs`, `writing.rs` and `writing/template_widgets.rs` beside it,
`Open::unwritable` in `crates/viewer-core/src/open/edits.rs`. Tests: `crates/viewer-core/tests/every_edit_is_saved.rs`.

## Context

An import may add a page made of one of the document's own templates. The page got its object at the save, so until then it had none, and an annotation
names its page by object. A note, a text box, a markup or a file dropped there was discarded in the window without a word (3350-C04). An
annotation in the form data itself, on the page the same data adds, was refused with "this document has not got" the page.

## Decision

**The page is given the number it will be written under when it is added.** Everything that asks for a page by object then finds it: a mark is drawn on it, moved,
resized, retyped, answered, deleted and undone as on any page. The save writes the page after the copies of the template's annotations are made, and lists the
marks after them. The numbers are held while the pages are, so an undo and a redo give each object the number it had. An import puts its pages back
before its annotations.

**A mark that no save could write is refused before it is made, and the refusal is said.** That is so of a page written into the `/Kids` array itself, which is no
object, and of an added page where the page tree has no place for one.

**The template's own annotations are not the page's to change.** The page shows them, the save writes copies, and a move or a deletion logged against one would be written
onto the template and not onto the page. It is refused by name, as before; the sentence says why. A copy is of what the page shows: where the template is a page of
the tree as well, an annotation deleted there has no copy, and one moved is copied where it is.

## Rejected

- Refusing every mark on such a page. It is a page like the others in every window (ADR 10227).
- Making the page an object beside the file, as one from a second file is (ADR 10082). Its fields would be new fields, and Table 252's `/Rename` of `false` makes them the
  document's own.
