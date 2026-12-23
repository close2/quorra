# Review 3242 — the last two commits of train Q and three of train R, read as changes

2026-12-23. A read-only audit of five rounds: 3238 (a question names its file) and 3229 (a gate that judged nothing does
not pass) of train Q, then `65c59b7ee` (round 3221, a clip, a mask or a worker cannot end the window), `0320fd1c7`
(3228, a converted form shows its value) and `d611f4837` (3224, a form control shows the value the document holds) of
train R. It was worked in the worktree `pdf-viewer-audit3242` at `d611f4837`. Nothing was built or run. Each finding is
evidence from reading the code, and each names the failing test a fix round writes first.

Findings: [`3242-trains-q-and-r-read-as-changes-audit/findings.json`](3242-trains-q-and-r-read-as-changes-audit/findings.json),
`3242-C01` to `C04`: **4 findings: 0 high, 2 medium, 2 low.**

**Nothing here holds either train.** C02 and C03 are new in train R and can follow it; C01 and C04 are what train Q left.

## The question

Can an answer reach a question it was not given to? Can typed text be lost, or land in another document, unsaid? Does a
clip, a mask or a worker's answer still end the window? Does the converter refuse where it could convert, or archive
another page than the reader draws? Is a cost still the square of a file's length? And where two rounds changed one
function, does the result mean what each meant?

## The findings

| id | severity | round | what |
|---|---|---|---|
| C01 | medium | 3238 | Nested `/ActualText` sections in a row still cost the square of their number. So they did before the round. |
| C02 | medium | 3228 | A default colour space on pages that inherit a direct dictionary is refused past 32 MiB of copies. One shared object needs no copies. |
| C03 | low | 3228 | A rebuilt page that two nodes hold inherits from the wrong one of them. |
| C04 | low | 3238 | In the confined GTK window a no to a dead worker's question can settle the new worker's. It fails closed. |

## Where 3238 and 3224 meet

- **The fields are left first, then the document changes.** `bring_forward` commits the fields of the document in front
  while the core and the window both have it there, and only then brings the asker's tab. The answer that called it
  names its question by number, and its file was looked up before; a commit in between moves neither.
- **The file goes first, then its fields.** A file put in a tab's place gets a new sitting, so the typing and the
  controls of the old one go with it, and a control that speaks later is not heard. Its questions go one event before, at the `Closed` that comes ahead of `Opened`.
- **Nested openings.** A commit can make an arrival due. Every window starts it from its loop, or in the C library from
  `settle`, and not inside the commit, so the second of two commits never names the arriving document's field.
- **The confined window.** The worker clears whether a file is open when it is started again, so a restart is not taken
  for another file, and what was typed meanwhile stays.

## What holds

- **3221.** A mask names only masks before it, on every route that adds one, and each backend asks before it draws. A
  request that would block is sent again whole. A worker's last words are read after it is waited for. `tgkill` reaches
  the worker's own thread group alone.
- **3228, forms.** The archive takes the window's own layout, and what stands outside the `/Tx` region stays. A save or a
  restore the region held is put back on its own side. A value that cannot be laid out is refused by the field's name,
  and `construct = false` still answers it.
- **3228, costs and order.** The statements of a shared program are read once, and the least and the greatest advance
  answer for those between. Each writer of a program or a packet is asked in the order it was made.
- **3224.** A choice in flight or held is not written over, and one held against a rewritten list is given up and said. A
  control made again takes the characters, the caret and the keyboard, and commits nothing.
- **3229.** Each gate that could pass without judging now says so. The round itself records that on a machine with 16
  processors one page's memory row can be red with no change of the program, and leaves that to the owner.
- **3224's own doubt.** `leaving_a_document_finishes…` calls a function the old code did not have, so it could not be
  red there. It would fail with `commit_all` emptied, and the window tests beside it hold the callers.

## Not filed again

3224's queue entries S01 to S08 cover what this reading met too: a page turned in Qt while a person types (S03), the
Windows page of one control (S04), an answer given while a print stands (S07) and an arrival behind a password (S08).

## What was read, and what was not

Read whole: the diffs of the five rounds, source, tests, ADRs and history, and around them the functions they change,
among them `open_the_next`, `bring_forward`, the open file of the confined window, `for_widget_in`,
`DefaultSites::inherited` and `pages_to_carry`.

**Not read whole.** The long notes and lists of the ledger rows, of which only the start of each changed line was read; the
teaching pages of 3221 and 3228. **Not asked**: whether the merges pass their gates, and rounds 3231, 3240, 3205 and 3239.
Whether another rewrite answers C02's rows was not traced.

## Fix groups

In order. They share no file and can run beside each other.

1. **G1, word gaps** (C01): `pdf-model`'s `content/text/word_gaps.rs`, tests in `content/marked.rs`.
2. **G2, inherited resources** (C02): `pdf-archive-convert`'s `sites.rs`, `rewrite.rs`, `prepare.rs`, `tests/archive/shared_copies.rs`.
3. **G3, rebuilt inheritance** (C03): `pdf-archive-convert`'s `recovered.rs`, `tests/archive/recovered.rs`.
4. **G4, confined answers** (C04): `viewer-gtk`'s `confined/scripts.rs`, `confined/files.rs`, `confined/asking.rs`.
