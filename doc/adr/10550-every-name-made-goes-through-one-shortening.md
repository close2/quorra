# 10550 — Every name this program makes goes through one shortening, and none writes over a file

Status: accepted. Session 3401. Review 3206's W08. Builds on ADRs 4031, 9049, 2140 and 3812.

Code: `crates/pdf-transform/src/pattern.rs` (`fitted`, `split_extension`, `Pattern::expand`);
`crates/viewer-host/src/saving.rs` (`named_after`, `write_after`, `create_new`), `archiving.rs` (`beside`, `write_beside`);
`crates/quorra-transform/src/bin/quorra-transform/files.rs` (`hidden_as`).

## Context

A directory takes a name of 255 bytes. A document whose name is that long could not be saved: `.edited.pdf` made the
update's name longer, the file system refused it, and no other name was offered. The same held for the whole copy, for a
conversion, for `name (2).pdf`, and for the hidden file the command line writes before it renames. Only an embedded
file's name was cut (ADR 9049).

## Decision

**`fitted(stem, ending)` makes every such name**: the stem is cut on a character so that stem and ending fit, and the
ending stays whole, since it is the extension, the ordinal, or what tells a hidden file from the next.

**Where a pattern takes a title or a label from the document, that text is cut** and nothing else: the ordinal and the
pattern's own words stay, so two outputs stay apart and the broker still admits the name (ADR 2140). A title that is a
file's name keeps its extension. The caller is told, as where a character was replaced. A pattern too long by itself is the
operator's own, and is left to the file system's refusal.

**A conversion writes over nothing.** It was written with a call that replaces what is there. With names cut, two
documents alike but for their ends have one name for their conversions, and the second would have taken the first's
file. It takes the next free name now, as a save does, and says which.

## What it costs

A second conversion of one document to one target no longer replaces the first; it is `name.pdfa-2b (2).pdf`.

A file system that takes less than 255 bytes (eCryptfs takes 143) still refuses a long name in its own words.

The mounted view's names (`crates/pdf-vfs/src/inventory.rs`, `safe_name`) are not cut: they are names in a listing this
program serves, not files it makes, and that file was in another round's hands.
