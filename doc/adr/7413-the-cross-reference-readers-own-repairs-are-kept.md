# 7413 — The cross-reference reader's own repairs are kept

Session 2901, an audit round. Status: **accepted**. Rows: §7.5.5 and §7.5.8.2 (`implemented`).
Context: review 2326's F02 (group G3); ADR 3477, which puts every repair on one channel.

## The finding

Reading the cross-reference information parses bytes no other reader parses again: a classic
table's entries, its trailer dictionary, a cross-reference stream's dictionary and extent, and the
trailer a rebuild finds by scanning. `xref.rs` built a `Lexer` or a `Parser` for each and never
read its `repairs()`. A cross-reference stream whose `/Length` was wrong was read to its
`endstream` in silence, and a trailer that wrote `/Root` twice opened the first catalog without a
word. The stream's dictionary is §7.5.8.2's trailer, so the same held there.

## The decision

1. **The sink is the one that already exists**: `XrefTable::repair_log`, which `Document` copies
   into its own log when it is built. No new channel and no new class.
2. **A section carries its parsed repairs at file offsets** (`Section::parsed`). The lexer of a
   classic table, the parser of its trailer (by keyword or found by `find_trailer_from`) and the
   parser of a cross-reference stream each hand theirs over. `read_section` moves them from
   offsets into its window to file offsets, because the window begins at the section's offset.
   `note_section` records them.
3. **A rebuild's trailers keep theirs too**: `find_trailer_by_scan` and
   `find_xref_stream_trailer_by_scan` return the parser's repairs beside the dictionary. Their
   input is the whole file, so the offsets are file offsets already.
4. **Each repair keeps its own class, and the class names the clause.** A wrong `/Length` is
   `syntax/stream-extent-from-endstream` (§7.3.8.2), a repeated key `syntax/duplicate-key`
   (§7.3.7). The section's own departures from §7.5.4 and §7.5.8 keep the `xref/*` classes they had.
5. **A stream section read again as an object is one repair, not two.** `parse_at` places the same
   repair at the same file offset, and the log records a site once.

## What is not kept

A header the realignment check reads (`header_number_at`) is another object's header. Its repairs
are that object's, and they are recorded when that object is read. `find_catalog_by_scan` is the
same: the catalog it finds is read again through `Document`.

## The cost

A file whose cross-reference information needed a lexer or parser repair now reports it, so a
validator or a converter reading the log sees more sites of classes it already maps. A well-formed
file's log is unchanged, and each parser's repairs are an empty slice there.

The tests are `reader_review_2326.rs`'s `a_cross_reference_stream_with_a_wrong_length_is_a_repair`
and `a_classic_trailer_with_root_twice_is_a_repair`. Both failed before the change. Their files
seed the `document` fuzz target from `crates/pdf-syntax/tests/hostile/`.
