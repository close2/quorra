# Q2460 — Does a corpus walk's slow document with `main`'s instruction count hold a merge?

Source: round 2959; ADR 7877.
Status: **open** — answered when `A2460-does-a-slow-corpus-document-with-mains-count-hold-a-merge.md` exists beside this file.

## What the round found

`ContentStreamNoCycleType3insideType3.pdf` took 45.8 s in `pdf-model`'s corpus walk at loads of 35 to 74,
past the walk's 30 s per-document detector, and passed alone. Its open and first draw count
31.42 G user instructions on `main` and 31.42 G nine commits earlier (equal to 0.05 %), 6.2 s of wall
alone: the page is this expensive (ADR 7877), and the walk times it by the wall clock beside every
other document on the same cores. Your rule of 2026-12-12 (ADR 7061) releases this page's `turn_path`
misses on equal counts; it says nothing about the corpus walk.

## The ask

**May a corpus walk's `slow` entry be released the way ADR 7061 releases a `turn_path` miss?** Proposed:
it does not hold a merge when the walk read it at a load over ten, the document is under 30 s alone, and
`examples/open_one`'s user instructions for it, two runs an arm alternated, are within 0.5 % of
`main`'s; any other `slow` entry holds, as now. *Recommendation: yes.* No list of documents: the
counts decide each entry, so a new slow page is a regression until its count says otherwise.

## Meanwhile

Nothing waits. A `slow` entry is read and reported by the round whose run shows it, as round 2953's
was, and the 30 s detector is unchanged.
