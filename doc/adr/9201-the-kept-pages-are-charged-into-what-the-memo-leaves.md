# 9201 — The kept pages are charged into what the memo leaves

Session 3125. Status: **accepted, built** (`viewer-core`'s `open.rs`: `Open::kept_budget`;
`viewer/read_ahead.rs`; `viewer.rs`'s `Command::MemoBudget`; `open/kept.rs`'s module comment;
`viewer-ffi`'s header `quorra_document_memo`). Review 2470's V11. Context: ADRs 4171, 4227, 4228,
4245; `doc/questions/A1203`, `A1283`.

## The question

ADR 4228 charges the pages kept off the screen against the budget a host set for the document's memo
— "the one number a host already states for memory kept across pages". The charge counted only the
kept pages, and the memo enforced the same figure on its own, so a host stating B bytes could hold
up to 2B per document. Is the figure one budget or two?

## The decision

**One.** A host states one number, and the owner's A1283 answer is about memory the host spends, so
two of it is not what was stated. The kept pages are charged into `kept_budget`: the budget less what
the memo reports holding (`FontCache::memo_report`), at every keep, every read ahead and every change
of the budget. **The memo comes first**: what it holds serves every later page, a kept page one turn,
and the memo cannot be asked to evict for a page it does not know of. The kept pages yield; the memo
does not.

The header's sentence and `Command::MemoBudget`'s doc now say the figure covers both.

## What it costs

One lock of the memo per keep, read ahead or budget change, none on the launch path. Between two
checks the memo may grow while a page is kept; the next keep or read ahead fits the kept pages to the
room left, which is the same moment the kept pages were already re-fitted. Test:
`viewer.rs`'s `the_page_left_and_the_memo_keep_to_one_budget` — under the old charge the memo held
16 576 bytes and the page left 120 more over a budget of 16 636.
