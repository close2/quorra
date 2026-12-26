# 10328 — A page whose dictionary was read in part is saved with what was read

Status: accepted, 2026-12-26. ISO 32000-2 §7.7.3.3 (Table 31), §7.3.10. Code: `write_additions` in
`crates/pdf-model/src/view/writing.rs`, `Written::pages_in_part`. Tests: `crates/viewer-core/tests/fresh_copy.rs`.

A page object may stop part way: the file is cut, or a value in it cannot be read. Such a page is shown from the entries before the damage. An
annotation added to it was dropped at the save, because the object itself does not read as a dictionary.

The save now starts from the entries that were read, and so writes the page the window shows with the annotation on it. The report names the page and says that what stood
past the damage is not in the file written. Leaving the annotation out would lose work, and refusing the save would lose every other edit as well.

Where even that much cannot be read, the page counts as one that could not be written: an update says so, and a whole copy is refused (ADR 10327).
