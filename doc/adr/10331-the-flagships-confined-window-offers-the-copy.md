# 10331 — `quorra-confined` offers the whole copy on its card

Status: accepted, 2026-12-26. ISO 32000-2 §7.5.6. Extends ADRs 2040 and 4219. Code: `Asked::FreshCopy` in
`crates/viewer-ui/src/bin/quorra-confined/asking.rs`, `write_fresh_copy` in `crates/viewer-ui/src/bin/quorra-confined/typing.rs`,
`FreshCopyQuestion::on_a_card` in `crates/viewer-host/src/saving.rs`. Test: `crates/viewer-ui/src/bin/quorra-confined/tests.rs`.

A save into a file that can take no update was refused in this window with a note that the other windows offer a copy. The edits are in this window's worker and
cannot be carried to another window, so they were lost at the close.

The offer goes on the window's question card, in the words and with the answer `quorra` uses, which are now written once. Enter has the worker write the copy under the document's
own protection, and this side writes it beside the document, under a free name. Escape writes nothing, and the changes stay unsaved. A copy is written only
where the person asked for one, as for a save. The card has no field to type in, so new passwords stay with the windows that have one, and the card says so.
