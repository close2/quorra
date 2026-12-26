# 10329 — A save the writer refuses still ends with `postSave`

Status: accepted, 2026-12-26. ISO 32000-2 Annex K, §12.6.3 (Table 200). Extends ADR 2763. Code: `written_with_scripts` in
`crates/viewer-core/src/viewer/editing.rs`. Test: `crates/viewer-core/tests/script_form.rs`.

A form may change the page in `preSave`, by hiding its buttons for example, and change it back in `postSave`. ADR 2763 runs the second event for a save a script cancels.
A save that the writer refused, or that ended in the offer of a copy, ran the first event only. The form stayed as the first had left it, in a window the person goes on using.

Every save that ran `preSave` now runs `postSave`, whether or not a file was made. Table 200's document action `/DS` is not run: it is what happens after a save, and there was none.
The copy a person then accepts is a save of its own and runs both events again.
