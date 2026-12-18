# 8416 — One question at a time, and never one in another's place

Session 3026. Status: **accepted**, supersedes the replacement rule ADR 0814 stated on `Command::Answer`. Built in
`crates/viewer-core/src/viewer/editing.rs` (`ask`) and `crates/viewer-core/src/open.rs` (`Held::about`), at every site
that holds a question. Answers review 2470's V04. Test: `viewer-core`
`attachment_offers::a_second_question_while_one_waits_is_refused_and_the_yes_answers_the_first`.

## Context

`Open::asking` holds one question, and every ask assigned to it. ADR 0814 read a second question as a person who had
moved on. `Command::Answer` carries one bit, though, so the reader's `yes` to the second question released whatever was
held at that moment. A held save could be dropped by a later press or extraction, and its `postSave` (XFA 3.3 page 400)
then never fired. A C ABI caller and the owed-record window do not hold a dialogue modal, so the order is theirs.

## Decision

Every ask goes through `editing::ask`. Where a question already waits on the document, the second is refused with
`Event::Reported`, which names both ("Saving an embedded file was not done: a question about saving is waiting …"), and
the held question stays. The site undoes what it began: a refused save runs `not_written` (its `postSave`), and a
refused `postPrint`-owing print runs `not_printed`. The open sequence's question is held on a document just opened, which
can have none waiting.

## Consequences

- A host's question and its answer always name the same operation.
- A reader who wants the second operation answers the first, then asks again. The sentence says so.
