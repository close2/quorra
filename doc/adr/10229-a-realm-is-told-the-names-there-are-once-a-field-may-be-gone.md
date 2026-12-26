# 10229 — A realm is told the names there are, once a field may be gone

Session 3331. Status: **accepted**. Context: ISO 32000-2 §12.6.4.17, §12.7.8.3.3; ADRs 1602, 1626,
1653, 9953, 10082; finding 3329-C06.
Code: `crates/pdf-model/src/view/scripts/events.rs` (`tell`),
`crates/pdf-model/src/view/script_model.rs` (`DocumentState::fields`),
`crates/pdf-script/src/engine/mod.rs` (`State::begin`), `crates/pdf-script/src/wire.rs`,
`crates/pdf-script-worker/src/client.rs`.
Test: `crates/pdf-model/tests/supplied_form.rs`, `crates/pdf-script/tests/realm.rs`,
`crates/pdf-script/tests/wire.rs`, `crates/pdf-script-worker/tests/end_to_end.rs`.

## The problem

A document's realm keeps the fields and is told of those that changed (ADR 1602). Until an import
could bring fields and an undo take them back, no field ever left an open document, and nothing
could say that one had. A calculation went on adding in a field that was gone. A field of the same
name brought by another file counted as told, and was read with the first one's value.

## The alternatives

- **The names that are gone**, with the fields that changed. A message that does not reach the realm
  loses them, and a runner keeps the last document it was told and tells a new worker that one
  (ADR 9953): it would have to keep every name that ever went, and forget one that came back.
- **A new realm.** What the document's scripts defined in the old one is lost, and what a person
  has open is still the same document.
- **The names there are.** Taken: true however often it is told, and to whom.

## The decision

- **`DocumentState::fields` is the name of every field**, or `None` where none can have gone. The
  realm drops a field it does not name, and so does the runner's own record, from which a new
  worker is told.
- **Pages that moved are a document told anew.** `Told` holds the pages it was told with, and where
  they are others the next event tells every field, every page and every name, from the whole form
  and not from the one page's fields the event came with (ADR 1653): a page's table lacks fields
  that are there. This is also what tells the second file's field with its own value.
- **From then on the names go with the document each time.** A runner keeps one document, the last.
- **The wire is version 17.** The names are read as every list is: a count held to the most a list
  may have, and each a string held to the bytes that remain. The worker takes from its host nothing
  it does not check, and the host nothing from a name: it is only ever compared.

## Consequences

- A document no import touched is told what it was told before, and one byte.
- One event after each import and each undo of one reads the whole form, and the pages' words again
  where a script reads words.
