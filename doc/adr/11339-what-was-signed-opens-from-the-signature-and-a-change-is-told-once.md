# 11339 — What was signed opens from the signature, and the first change is told once

Status: accepted, 2026-12-30. Builds points 1 and 2 of ADR [10906](10906-what-each-person-signed-opens-with-one-click-and-lies-beside-the-present-page.md) but for the frame, and point 1 and half of point 2 of ADR [10926](10926-before-a-signed-document-is-changed-the-person-learns-what-that-does-to-the-signatures.md). Clauses: ISO 32000-2 §12.8.1 NOTE 1, §12.7.5.5, §12.8.2.2,
§7.5.6. Code: `crates/viewer-core/src/viewer/signed_revision.rs`, `crates/viewer-host/src/context_menu.rs`, `crates/viewer-host/src/message_line/signed.rs`.

## Decision

1. **Two ways lead to what one person signed**: the button of the line, for the signature the line speaks of, and the menu of a signature on the page (`Viewer::signature`), for that one. Shift+O goes through all of them.
   All three end in `show_as_signed`.
2. **The tab opens at the page and the place one was at**, says whose version it is and when it was dated, and that it can be read and not changed.
3. **It says *what N signed* only where the signature fits.** NOTE 1 has the state recreated "if the signature is valid". Otherwise the tab says that it is the part of the file the signature is for, and that the two do
   not fit; the line does not offer it.
4. **The first change to a signed document is told once**, in the line, when it is made and before it is saved. What was signed stays whole and others will see the change. Under a certifying signature the line says what
   that allows, and that saving any other change ends it. The sentence holds for every change, so it does not judge the one that was made.
5. **Where no signature fits, nothing is said**: there is none to spoil.

ADR 10926 has the line before the change is made. Until a save nothing is in the file and *Undo* takes it back, so the person learns it in time, and is not stopped at their work.

## What is left

The frame in another colour, *Compare*, *Save this version*, *Work on a copy without signatures* and the way from an entry in *Notices*. A confined window has none of this: its worker does not say which signature stands
under a point.

## Not chosen

*A left click on the signature*: it opens a tab nobody asked for, and a click on a page is how a person puts the window in front.
