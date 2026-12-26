# 10397 — A file's name is its text, and one act takes one file

Status: accepted, 2026-12-26. ISO 32000-2 §7.9.2.2, §7.9.6, §7.11.4. Findings 3361-C02 and C03. Code: `Tree::key_reading_as` and `split` in
`crates/pdf-model/src/attachment/filing.rs`, `attachment::listed`, `ViewState::detach`, `files_still_in_the_tree` in
`crates/pdf-model/src/view/writing/unheld.rs`, `attach` and `remove` in `crates/pdf-transform/src/attachments.rs`.

## Context

A name tree is ordered by the bytes of its keys. A person sees the text, and §7.9.2.2 lets one text be written in `PDFDocEncoding` or in UTF-16BE. The
window encoded the name again and looked for those bytes, so a file whose key is UTF-16BE could not be taken out, and a second file of the same
name could be added. A damaged file that states one key twice lost one entry in the save and failed the guard that asks whether the key is gone.

## Decision

**A name is compared as text, and the file's own bytes are kept.** Taking a file out finds the first key that reads as the name and remembers the key as
the file spells it. Adding one is refused where any key reads as the name. Both writers do so.

**One act takes one entry.** Where two entries read alike, the first goes and the other stays, in the list and in the file. The guard counts entries for the
key instead of asking whether there is one. The person is told that a file of that name is still there, and may take it out as well.

**The list hides exactly what was taken.** A file that left the tree and that the catalog's `/AF` still names is listed, because it is in the document.

The window writes no other name tree. The other trees `pdf-transform` writes are merged by bytes, which is §7.9.6's own comparison for a key that something
looks up.

## Rejected

- **Taking every entry of the name**, as the review proposes. Two entries under one name can be two files, and the second would go unasked.
- **Carrying the key's bytes to the window and back.** The name crosses as text in every window and in the C interface. The one case it would serve is
  choosing between two rows that look the same.
