# Review 3332 — An added page everywhere, the draft read

2026-12-25. A read-only audit of the draft of round 3331, `3b9decfc0` on `cf313e8a9`, which mends review 3329's findings C01 to C07 and
has not met a compiler. It was worked in the worktree `pdf-viewer-audit3332`. Nothing was built or run: the findings rest on the code
read, and each names the test a fix round writes first.

Findings: [findings.json](3332-an-added-page-everywhere-draft-audit/findings.json). **0 high, 4 medium, 1 low.**

| id | severity | what | group |
|---|---|---|---|
| 3332-C01 | medium | The fuzz target `script` does not compile with the new field of `DocumentState` | G1 |
| 3332-C02 | medium | An own template's page is priced short of what the save writes: inherited entries, imported values | G2 |
| 3332-C03 | medium | An imported appearance is charged once and written for every widget; ADR 10226 says otherwise | G2 |
| 3332-C04 | medium | A page of several templates holds all their decoded content before anything is charged | G2 |
| 3332-C05 | low | An added page asks for the right to its fields and not to its other annotations | G3 |

## Whether it may be gated

It may go to a build round, which mends C01 first: one line, and the CI fuzz job is red without it. C02 and C03 belong in the same
round, because the draft writes down a bound (ADR 10226, and the comment on `Copied`) that the code does not hold. C04 is older than
the draft and stands in a function the draft changed. C05 can follow.

## 3329's findings, one by one

- **C01, C02** (Tab, events and moves on an added page): mended for every way in that was found. One type answers for the pages of
  what is open, and the walk of the stops, the page's events, the moves by a page's object and the script's page list ask it.
- **C03** (an undo that takes the page read): mended. Undo and redo go through the same step as a turn.
- **C04** (the submission): mended.
- **C05** (what a save writes): mended for a page a second file brings. Not whole for an own template (C02) and not for an
  appearance (C03).
- **C06** (the realm): mended.
- **C07** (usage rights): mended for the page and its fields. Not for its other annotations (C05).

## What was attacked and held

- **Types and borrows**, by reading. `open.pages()` borrows the document alone where `navigation.rs`, `editing.rs` and `interact.rs`
  hold it across a change. The `match (&every, &self.scripting.told)` in `events.rs` gives one type in both arms, and neither borrow
  is alive when `told` is written. `tab_order::order` takes both of its callers. No caller of the removed `appended_page` is left.
- **The guard test.** Its nine files and their counts are the tree's. It skips `NamesOnPages::new(`, comments without the bracket and
  modules of tests.
- **An import refused** takes back its objects, names, roots and pages. A brought page's objects all pass through `Supplying::keep`.
- **The new events.** Every consumer of `PageChanged` found sets a caption or a title; none scrolls, ends a typing or closes a panel.
  Opening and closing actions are raised once. A document behind another is announced when it comes to the front.
- **The realm.** An undo and a new import between two scripts, a redo, a worker lost, a script held on a question while its field goes,
  a queued run and a refused one: the names told are the ones there are, and a late answer to a field that is gone changes nothing.
  A host and a worker of different versions refuse each other at the first byte.

## The draft's own doubts

1. *Not compiled.* The three places it names hold by reading. The one that does not is C01, which it does not name.
2. *`Add` beside `SpawnTemplate`.* Table 258 says of neither that it includes the other. Read by the operation's name, `SpawnTemplate`
   would let a page with fields stand, so the draft may withdraw a signature a producer meant to keep. The sentence that binds is a
   `should`, the feature is deprecated, and the program's own reader grants a widget added by neither right. The choice is defensible
   and written down. It is applied to half of what a page brings (C05).
3. *No `/C` or `/PC` for the page an undo takes.* A choice. The page is no longer in the document when the turn is made.
4. *One allowance an import, an `/AP` for many widgets.* The first is stated in the ADR. The second is C03.
5. *An own template past the file's length and 64 MiB is refused.* Said by name, and no honest shape found that reaches it.
6. *A formatted text or a script's property outliving its page.* Not read to the end here either.
7. *A document too long for a message.* Real, and said to the person when it happens. Such a document was not told whole before either.
8. *Two pages of one own template share their annotations.* So it was before the draft.
9. *The guard reads a spelling.* True. No other spelling is in the three directories.

And its question about round 3324: `loading::turned` is asked for the commands that may turn a page. An import, an undo, a redo and an
answer are not among them, so the `PageChanged` they raise is handled whole. The doubt does not hold, by reading of 3324's worktree
as it stood.

## Doubts not filed

- The guard looks at `pdf-model/src/view` and not beside it. `action.rs` (a file attached to a page, Table 205) and
  `attachment/filing.rs` still ask the file's pages about the document open. Nothing wrong was found to follow for a page brought.
- The guard's reason for `field_tree.rs` holds for a brought page. A field of an own template that `/Fields` omits is found on its page
  and by no walk of the whole form.
- After the first import `tell` copies the whole field table at every event, whether or not it is needed. A cost, not measured.
- The comments on the page event in `quorra.h` do not say that it also comes with the page unmoved and another count.

## What was read, and what was not

Read: the whole diff of the draft in sources, tests and ADRs; `navigation.rs`, `history.rs`, `deferred.rs`, `added_pages.rs` and
`events.rs` whole; the parts of `outcomes.rs`, `editing.rs`, `scripts.rs`, `edits.rs`, `interact.rs`, `view/pages.rs`, `supplied.rs`, `page.rs`,
`forms_data.rs`, `writing.rs`, `template_widgets.rs`, `write.rs`, the wire, the realm's `begin`, the worker's client and `revision.rs` that the
draft touches or rests on; the hosts' handling of the event; ISO 32000-2 §12.8.2.3 with Table 258.

Not read: most of the draft's hunks in `doc/conformance/ledger.toml`; the tests that count events and were not changed
(`script_timers.rs`, `embedded_go_to.rs`, the confined windows'); `viewer.rs` but for its commands; the search beyond its page count; the
trees of rounds 3326 to 3328. The GTK and Qt windows were read at the event alone. No expected value of a new test was worked out by hand.

## Fix groups

No two share a source file.

- **G1, the fuzz target** (C01): `fuzz/fuzz_targets/script.rs`.
- **G2, what a save writes** (C02, C03, C04): `crates/pdf-model/src/view/pages.rs`, `crates/pdf-model/src/forms_data.rs`,
  `crates/pdf-model/src/view/fields.rs`, ADR 10226.
- **G3, usage rights** (C05): `crates/pdf-model/src/view/writing.rs`, ADR 10230.
