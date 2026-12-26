# 10287 — The file inside an envelope is dated by its file system

Status: accepted, 2026-12-26. Context: ISO 32000-2 §7.11.4.1 (Table 45) and §14.13.2; ADRs 10022, 10225; `doc/questions/A2750`; finding 3340-C04.
Amends ADR 10022. Code: `crates/pdf-archive-convert/src/envelope.rs`. Test: `tests/envelope.rs`.

## The question

The file inside an envelope is an associated file, so Table 45 requires a `/ModDate` of its stream. It had none, because nobody knew one. The
conversion has since been handed what the file system says of the source (ADR 10225).

## Decision

The stream's `/ModDate` is that time. The embedded bytes are the source file whole, so the file system speaks of exactly what §14.13.2 dates, and the
file's own statements are not asked: most of these files cannot be read, and the module's rule is that nothing parses them.

**Where no file system was asked, the envelope is still written, without the entry**, and the report says that the date is not known. A date made up
would be false, and refusing would leave the file with neither an archive nor an envelope. The validator asks nothing of the entry.

**The page does not state the date.** `doc/scope-ratifications.md` bounds the page to the name, the size, the digest and which of three kinds the file
is, and reopens the exception where the page is to carry anything not computed from the bytes or their name. A date is such a thing, so whether the
page may state it is `doc/questions/Q2841`. Until then the entry, which every reader that lists attachments shows, and the report state it.
