# 8672 — A page label a writer emits restates the producer's range, never this reader's spelling of it

Session 3059. Status: **accepted**. Finding 2387-Y10. Context: ISO 32000-2 §12.4.2 Table 161; ADR 3967 (a page label's numeric
portion is bounded); `CLAUDE.md`'s writer "emits structure, never content".

`merge`, `split` (through `merge::page_labels`) and `update` wrote one `/PageLabels` entry per output page as `/P (label)`, the label
`PageLabels::label` spells. That spelling is bounded by this reader (ADR 3967): `/S /R /St 4000` is spelled `4000` in decimal, so the
written file said `/P (4000)` for good, the producer's Roman style gone and this reader's bound frozen into every later reader's file.

**Decision.** `PageLabels::entry` answers what the page's range states of it — `/S` by name, `/P` decoded, and `/St` the range's start
plus the page's offset, in full — and `merge::label_entry` writes that as a range of one page: `/S` and `/St` where the range states a
style, `/P` where it states a prefix (or no style, where §12.4.2's prefix-only label applies). "Pages within a range shall be numbered
sequentially in ascending order", so a one-page range starting at the page's own value numbers it as the source did. The unlabelled
page's `/S /D /St n` choice is unchanged.

**Tests.** `merge`'s `a_label_past_this_reader_s_bound_is_merged_as_its_producer_stated_it` (`/St 4000` and the twin `/St 4`) and
`update`'s `a_label_past_this_reader_s_bound_is_rebuilt_as_its_producer_stated_it` (`/S /r /St 4000 /P (p-)`, a page deleted); the merge
test was seen to fail with the change reverted.
