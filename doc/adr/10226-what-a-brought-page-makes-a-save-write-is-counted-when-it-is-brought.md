# 10226 — What a brought page makes a save write is counted when it is brought

Sessions 3331 and 3333. Status: **accepted**. Amends ADR 9862, whose allowance counts what is held.
Context: ISO 32000-2 §12.7.8.3.3 (Tables 251 to 253), §7.5.6, §7.3.4; ADRs 6110, 9862, 10082;
findings 3329-C05, 3332-C02, 3332-C03 and 3332-C04.
Code: `crates/pdf-model/src/forms_data.rs` (`Copied`, `Copies`), `crates/pdf-model/src/view/pages.rs`,
`crates/pdf-model/src/view/pages/supplied.rs` (`Supplying::keep`),
`crates/pdf-model/src/view/form_import.rs` (`FormImport::may_write`),
`crates/pdf-model/src/view/writing.rs` (`promote_streams`),
`crates/pdf-syntax/src/write.rs` (`written_length`).
Test: `crates/pdf-model/tests/supplied_form.rs`, `crates/pdf-syntax/tests/written_length.rs`.

## The problem

An import copies out of a file nobody has vouched for, and ADR 9862 bounds what it may hold. A
string is held once and shared by every place that names it. The save writes it out in each: one
string of a mebibyte named by a thousand places is a mebibyte here and a gibibyte in the file. The
import passed, the page was drawn, the person went on working, and the save, asked for later, ended
the process on an allocation it could not have. What was lost was the person's own work.

## The alternatives

- **Refuse at the save.** The bytes are known there. So is the work that would be lost: the page is
  part of the document by then, and the person can only undo back past it.
- **Write what is shared once**, as an object of its own. The file would be small. It is the save
  re-authoring a producer's object, for every value that happens to be shared, and it bounds only
  the shapes it was written for.
- **Count the bytes as the page is brought**, before anything of it is added. Taken.

## The decision

**An import has two allowances and one name for them.** `Copied` holds what may be kept in memory,
as before, and what may be written: as many bytes as the file itself has, and 64 MiB. Whichever is
passed is one cut, `model/fdf-copied-bytes`, since a person can do the same thing about either.

- **`written_length` counts as the writer writes**: every place a value stands, a string at the
  longest form the writer has for it with what a cipher may add. It stops counting once past the
  bound it was given, so the count costs no more than the bound allows. A test holds it to be no
  less than the writer's own output.
- **Every object is charged in one place as it is brought**, `Supplying::keep`, before it is put in
  the supplement. A page refused there takes back what it had begun (ADR 10082), and the import
  names it. A value for a field is charged with its field, and an appearance for each widget it
  becomes the appearance of.
- **A page of this document's own templates is charged too**, as the save writes it: the page
  object, what it inherits from the nodes above it (§7.7.3.4), and its annotations and their fields
  with what an earlier import gave them.
- **What an import gives a field is charged once for each widget that takes it**, on every page the
  widget is copied to. The whole list of values is counted before any is taken, and past the
  allowance none is: half a form filled in is worse than one that says it was not.
- **One stream is one object of the file**, however many widgets show it, and is charged once. The
  save knows it by its address, held for as long as the update is being built. That is what an
  appearance given to a field with a thousand widgets is. It re-authors nothing: the stream was a
  direct value here, and a stream in a file is always an object of its own.
- **A template drawn into a page is decoded once and charged as it is decoded**, not after the last
  of them. A page that names one template many times draws one form as often.

## Consequences

- A save that follows an import writes at most the allowance more than it would have, and some
  bytes for each object, such as its number and the name a field is given, which are not counted.
  Values typed or set by a script afterwards are not the import's. It has no
  refusal of its own for this, and needs none.
- The allowance is an import's. Many imports one after another add up to more than one of them.
- An honest file is refused where its page writes more than the document's length and 64 MiB. It is
  said by name, with the page.
