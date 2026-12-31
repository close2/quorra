# 11506 — A version somebody signed is saved as exactly that

Status: accepted, 2026-12-31. Carries out [10906](10906-what-each-person-signed-opens-with-one-click-and-lies-beside-the-present-page.md), point 6. Clauses: ISO 32000-2 §7.5.6, §12.8.1.
Code: `viewer_core::Viewer::as_it_was`, `crates/viewer-host/src/native_window/saves.rs`.

## The question

A tab that shows what somebody signed can be read and not changed, and refused every save, *Save a Copy…* among them. Yet its bytes are a whole
file, the producer's and the signer's, and a person who is asked what they signed wants to hand over just that.

## Decision

- **In such a tab *Save a Copy…* writes the signed bytes, exactly**, to where the person says, by the window's own dialogue. Nothing is made anew and nothing is appended.
- **It says so**: the line above the page has the button *Save This Version…*, the dialogue is called after it, and the name it starts with is *contract as
  Anna Berg signed it.pdf*.
- **The same for an earlier state of a file** (ADR 11332), which is the same kind of tab.
- ***Save* stays refused there.** It writes into the file or beside it, and neither is what was signed.
- **Where the signature does not fit its bytes the line offers no button**, for nobody can say that they are what was signed. The command still writes what is shown.

## Not chosen

*A command of its own in the menu.* It would stand beside *Save a Copy…* in every document and do something in few.
