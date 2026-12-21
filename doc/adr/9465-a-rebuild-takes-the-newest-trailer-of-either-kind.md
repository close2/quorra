# 9465 — A rebuild takes the newest trailer of either kind

Status: accepted. Session 3158. Answers review 2326's F09. Clauses: ISO 32000-2 §7.5.5, §7.5.6,
§7.5.8.2.

## Context

A rebuilt table has no trailer, and two searches find one: the last `trailer` keyword outside stream
data, and the last cross-reference stream dictionary (§7.5.8.2 makes it a trailer). The second was
asked only where the first named no `/Root`. Table 17's `/Prev` lets a file whose original section is
a classic table carry updates written as streams; in such a file the rebuilt trailer was the original
revision's — its `/Root`, `/Info`, `/ID` and `/Encrypt` — not the newest.

## Decision

Both searches are asked, each answering with its offset, and the one furthest into the file is merged
first: §7.5.6 appends each update, so that one is the newest whichever kind states it. The other is
merged only where the newer names no `/Root`, which keeps the earlier fallback for a hybrid file whose
stream dictionary carries no `/Root`.

Test: `reader_review_2326.rs::a_rebuild_takes_the_newest_trailer_of_either_kind`.

## Cost

The stream search now runs on every rebuild, also where a `trailer` keyword was found: one more pass
over the bytes for `/XRef`. A rebuild has already read the whole file once for headers; an intact file
never reaches it.
