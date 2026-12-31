# 11589 — One small object no longer costs the pages: a packet, a media type, a clip

Status: accepted, 2026-12-31; built in `prepare.rs`, `prepare/metadata.rs`, `sites.rs`, `rewrite.rs` and
`decision.rs`. Extends ADRs 1245, 3357 and 3847. Tests: `tests/archive/smaller_answers.rs`.

Three faults outside every page ended in pictures of every page. Each now has the answer its neighbours had.

**A packet in RDF the XMP standard does not present** (ISO 19005-2 section 6.6.2.1, ISO 19005-4 section 6.7.2.1,
ISO 16684-1 clause 7). A reader of XMP need not understand it. Rewriting the packet in the presented syntax would keep
the most, and needs a reading of forms the standard leaves out, so of what it does not say they mean. The
answer is the one the three other packet rows have: a fresh packet, the producer's on an appended page or in
an attachment, or let go at `metadata-packet`, each as the profile says there.

**An associated file whose `/Subtype` is no media type** (ISO 19005-4 section 6.9, ISO 32000-2 §14.13.2). An
absent type is written `application/octet-stream`, losing nothing. A name that is none, `/plain`, is now
written over with the same value at `damaged-data-as-decoded`: what goes is a word no reader can act on. Taking
`plain` for `text/plain` would be a guess. The operator's own table of types comes first, as before.

**A clip written straight into the annotation that played it.** ISO 19005 section 6.3.1 takes the annotation off
the page, and section 6.8 or 6.9 asks what becomes of a file inside it. Where the file's specification had no
object number the second row had no answer, though the file was leaving with its holder. It is answered as any
other embedded file is where files become pages: a page carries it, or the report names it as gone.
