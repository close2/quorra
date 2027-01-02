# 11451 — *Take Them Out…* says what will happen before it writes a new file

Status: accepted, 2026-12-30. Builds point 4 of ADR 10954 and takes back the pale button of ADR 11411. Its dialogue is the one of rows since ADR 11741, which makes the file before its place is asked for. Clauses: ISO 32000-2 §12.5.6.23. Code: `crates/viewer-host/src/blackout/taking_out.rs`,
`crates/viewer-host/src/clean/runner.rs`.

## Decision

1. **One dialogue, the one the clean copy has**, in every window that has it: how many places on which pages, and how many of them the file brought; that content is removed and not only covered; what else goes; that
   the same words elsewhere stay; that signatures will not hold, where there are any; that a password stays; that this document keeps everything; and the name proposed, `letter.blacked-out.pdf`. Enter goes on, Escape
   gives up, and a screen reader reads the sentences as the dialogue's description.
2. **It is always a new file.** The place may not be the open document's: the copy machinery refuses that, as it does for a clean copy. The open document is not changed, not saved and not marked as saved.
3. **The document as the person sees it is written out first**, with this session's marks, changes and pages brought in, in memory and never on the disk. The removal reads that.
4. **The removal runs in the locked worker the clean copy has**: no file and no network, its bounds on memory and time, and *Stop* on the line while it runs. A password goes to it by a descriptor, and the new file opens
   with the same password.
5. **Marks the file brought are carried out too.** A mark is a mark, the dialogue says how many there are, and a file in which some places are only framed would be the mistake this whole feature is against.
6. **The command is lit where any place is marked** on the pages seen so far, and says so otherwise. The dialogue then counts every page.

## Not chosen

- **Ticks in the dialogue for what else goes.** Each would be a way to leave a trace. A clean copy is one step further for whoever wants less in the file.
- **Overwriting the open file.** A person who marked one place too many would have nothing to go back to.
