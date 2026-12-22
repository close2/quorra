# 3199 — The model's and the syntax layer's files that no December audit read are audited

2026-12-22, worked in the worktree `pdf-viewer-audit3199`, on main at `d836292e2`. This is a read-only
audit of the files of `pdf-syntax` and `pdf-model` that review 3170 listed as unread, and of what
changed in `pdf-model` since 2026-12-04 that neither 3170 nor 3174 read.

Review: `doc/reviews/3199-the-model-and-syntax-files-no-december-audit-read-audit.md`. Findings:
`doc/reviews/3199-the-model-and-syntax-files-no-december-audit-read-audit/findings.json` (`3199-D01`
to `D15`: 1 high, 7 medium, 7 low). The high one and the medium ones:

- a page inserted or replaced in place takes the destination tree's `/Rotate` and `/CropBox`;
- a page that a template action adds is saved turned, and one from another document loses `/UserUnit`;
- a certified document's pages are edited in place with no restriction raised;
- a linearised, encrypted output encrypts the metadata it says is in the clear;
- a field with an indirect `/T` or `/FT` keeps its signature through a whole-file write, unsaid;
- listing attachments reads every related-files array at open, with no total bound;
- a note added to a PDF/UA-2 file tagged in the producer's own namespace breaks the claim it keeps.

What holds: the object cache, the shared buffers, the lexer, the appended update and `/Count` and
`/Parent` after a page-tree edit.

The EPSG data table was sampled only, and the review lists what was read as changes and what was not
read. Findings already open were not filed again. No question was filed. No ledger row moved.

**Gates.** None ran. The brief makes this round read-only with no `cargo` command of any kind, and
it changed no code. No gate ran (0 of 0).
