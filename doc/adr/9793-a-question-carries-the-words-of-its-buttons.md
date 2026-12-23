# 9793 — A question carries the words of its buttons

Status: accepted. Session 3230. Review 3226 finding J06. Code: `crates/viewer-ffi/src/window/owed.rs`,
`crates/viewer-ffi/src/abi/window_calls.rs`, `crates/viewer-ffi/include/quorra.h`,
`hosts/windows/Quorra.App/Dialogs.cs`.

## Context

A question at the *ask* level explains its two answers by name: "Go ahead" and "Do not". The Windows
window's buttons said "Allow" and "Decline", under one title for every question. The C interface gave a
host no way to know better: the title stood as the first line of the text, and the two words were nowhere.

## Decision

`quorra_owed_question_label` answers a `QUESTION` record's title and its two buttons' words, one part a
call. `quorra_owed_text` of a question is the question alone. The words are the library's, as they are in
the GTK and Qt windows, so the sentence and the buttons cannot drift apart.

## What this costs

A host written before this shows the question without its title line. The interface has no released version
to keep, and leaving the title in both places would have printed it twice in every host that asks.

## Tests

`a_question_carries_its_own_title_and_the_words_of_its_two_answers`. The C# half is compiled, not run.
