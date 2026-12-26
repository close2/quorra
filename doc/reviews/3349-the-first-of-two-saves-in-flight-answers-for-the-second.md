# 3349 — The first of two saves in flight answers for the second

2026-12-26, at `c57bab522`. Found by reading while round 3349 mended review 3348; it was not run.

## 3349-F01 — With two saves in flight, the first one's word marks the second one's work as saved (low)

`Open::handing` in `crates/viewer-core/src/open/edits.rs` keeps the work of one save, the last handed over. `Command::Written` names a document and not a save. In a confined
window or through the C interface: save, edit, save again before the first is on disk. The first `Written` takes the second save's work as saved and the mark comes off.
If the second write then fails, a full disk for example, the mark is off for work no file holds, and closing does not ask.

A queue of works alone does not mend it: a write that fails sends nothing, so the queue would then be one behind. The save needs a number that `Event::Saved`,
`Event::Appended` and `Event::FreshCopy` carry and `Command::Written` gives back, which changes the confined protocol and the C interface. The test to write first: two saves,
one `Written` for the first, and the unsaved mark still on.
