# 8417 — A fresh copy is made of the document the offer named

Session 3026. Status: **accepted**, built in `crates/viewer-core/src/command.rs` (`Command::SaveFreshCopy { document }`),
`crates/viewer-core/src/viewer/editing.rs` (`save_fresh_copy`, `save` by document),
`crates/viewer-host/src/native_window.rs` (`WindowState::fresh_copy_for`), `crates/viewer-ffi/src/session.rs`, and the
GTK confined window. Answers review 2470's V05. Test: `viewer-core` `fresh_copy::the_copy_is_of_the_document_the_offer_named`.

## Context

`Event::FreshCopyOffered` names its document, and `Command::SaveFreshCopy` carried none. The core made the copy of the
focused document, so a reader who turned to another tab before answering got a whole copy of that tab, re-encrypted
and with a new identifier, while the refused document stayed unsaved. `Command::Answer` is addressed by document for
exactly this reason.

## Decision

`SaveFreshCopy` carries the document, and the core saves that one, focused or not. Where it is no longer open, the
core says so and writes nothing. Each host keeps the document its last offer named. `NativeWindow`'s
`fresh_copy_chosen` reads it, so the GTK, Qt and C ABI windows' callers (Q049's 2473-W02 and W03) answer the right
document without a change. The C ABI session's `quorra_save_fresh_copy` keeps its signature and copies the document
the last offer named; with no offer standing it writes nothing. The GTK confined window carries the document in the
chooser's closures.

## Consequences

- One remembered offer per window: a second offer replaces the first, as its dialogue replaces the first's.
- 2473-W02 and W03 (Q049) remain about the GTK and quorra windows' own dialogues, which can now name
  `WindowState::fresh_copy_for`.
