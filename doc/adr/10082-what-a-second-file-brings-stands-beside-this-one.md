# 10082 — What a second file brings stands beside this one, as the update not yet written

Session 3297. Status: **accepted**. Supersedes ADR 1239 §3's rule that a page of a second file
crosses without its annotations, and the part of ADR 6157 that names such a page as having none.
Context: ISO 32000-2 §12.7.8.3.3 (Tables 252, 253), §12.7.4.1, §12.7.4.3, Table 224, Table 166,
§7.5.6, §9.9.2; ADRs 1223, 1239, 6157, 6205, 9527, 9862, 10051; finding 3202-L01.
Code: `crates/pdf-syntax/src/document/supplement.rs`, `crates/pdf-model/src/view/added_pages.rs`,
`crates/pdf-model/src/view/pages/supplied.rs`, `crates/viewer-core/src/open/pages.rs` (`restand`).
Test: `crates/pdf-model/tests/supplied_form.rs`,
`crates/viewer-core/tests/named_pages_and_threads.rs`.

## The problem

Table 252's `/Fields` are "the root fields that shall be imported", and Table 253's `/F` lets the
template they are on be in another file. Such a page was added as a picture: its widgets were left
behind and its fields refused. A field is found by the number of its object, by every reader of a
form, and an object of another file has no number here.

Some hundred and fifty places ask `document.get(id)`: the field table, the appearance builder, the
calculation order, a script's `getField`, a submission, the save. All must find the brought field.
`pdf_syntax::Document` may not be changed to make them, because interpretation is a function of the
file, the view state and what the person did, and the oracle rests on it.

## The alternatives

- **An overlay in the view state**, asked before the document. Each of those places has to ask it,
  and one that forgets is a field that is drawn and not saved, or saved and not submitted. Nothing
  tells the author of the next one.
- **A real update, written to memory and opened again.** One answer, and correct by construction.
  It copies the whole file for one page, needs the password again, and a file whose
  cross-reference table was rebuilt takes no update.
- **Objects added inside `Document`** behind a lock. One answer, and the document is no longer
  immutable; whoever holds it sees it change.
- **Another document over the same bytes, that stands with the objects.** Taken.

## The decision

**A `Supplement` is §7.5.6's update, held and not yet written**: objects by the number they will be
written under. `Document::supplemented` answers another immutable `Document`: the same bytes, the
same key, caches of its own, and a cross-reference table that says of those numbers that they are
supplied. This is what `Document::as_of` already does for an earlier revision, in the other
direction. `Document::get` stays the one answer to "the object with this identity", so no walker
can forget to ask; and a reader of the *table* meets a new variant, `Location::Supplied`, which it
does not compile without.

- **The view state holds the supplement** with the pages it belongs to, as one value. An undo puts
  the earlier value back, and whoever holds the document asks `document_with_supplement` for the
  one that goes with it. In the viewer that is `Open::restand`, called after a supply and at each
  step of a replay. `ViewState::save` asks for itself, so a caller that did not restand saves the
  whole form all the same.
- **Numbers.** New objects continue the save's own count, so the number a brought widget has on the
  screen is the one it has in the file. A supply is a step of its own in the edit log, and cuts off
  what was undone before it: an edit redone after it would find its numbers taken.
- **A cache keyed by object number** holds `DocumentIdentity`, the bytes and the supplement, where
  it held the bytes: two documents over one file no longer read the same object under each number.
- **A document with no import pays nothing**: one empty field and one comparison where a cache is
  bound.

## What is copied, and as what

- **No reference to the other file crosses.** Each becomes a reference to a copy, or null where
  what it names did not come, which §7.3.7 makes the same as leaving the entry out. What does not
  come is said on `Imported::refused`: links to other places of that file, the annotations' places
  in its structure tree, a signature's value (it signs the other file's bytes), relations to
  annotations or fields that are not on the page, and the page's own additional actions.
- **What draws is copied once; what belongs to a page is copied for each page.** Streams,
  resources and fonts are shared by every page of a supply. Annotations, fields and their actions
  are not: Table 166's `/P` names one page.
- **Fields** come with every field above them, `/Kids` holding the widgets on the page. A root
  whose name is taken is renamed by ADR 6157's rule under `/Rename` true, and an action's list of
  field names follows. A script's own text is not rewritten: what names a renamed field in a
  program cannot be found by reading it. A script that must find its field needs `/Rename` false,
  which is the FDF file's to state.
- **The form's defaults.** A field inherits `/DA` and `/Q` from its form, so a root that states
  none is given those of the form it leaves. The resources a `/DA` names join this form's `/DR`,
  under their own names only where this form has neither that name nor any field that might mean it;
  otherwise under `<name>_<n>`, and the `/DA` says so. A name neither file defines stays undefined.
- **Table 224.** Root fields after this document's own in `/Fields`; the brought calculation order
  after this one's in `/CO`; `/NeedAppearances` where the other form asks it.
- **Fonts** are named by §9.9.2's rule for subsets of one file (ADR 2832) as they are copied.
- **The other form's document-level scripts and its optional content configuration do not come.**
  They are statements about a document, and this one has its own. A layer that file's configuration
  hides is shown here, as it was when the page was a picture.

## Bounds

The other file is untrusted. Every element is charged to the one allowance of a supply (ADR 9862)
before it is copied, every object a kibibyte beside, which bounds the count at some sixty thousand;
direct structures go no deeper than any entry that crosses; references are followed from a list, not
by recursion. A template that does not fit is refused whole, with every object it had added taken
back. A page is refused before anything of it is read where this document's page tree gives it no
place, since its fields would be in the form and on no page.

## Cost

A supply and its undo copy the cross-reference table once. The document then starts with cold
caches, so the page shown is read again; an import redraws it anyway.
