# Review 3202 — the ledger rows rewritten since 2026-12-04, read against their clauses

2026-12-22. A read-only audit of `doc/conformance/ledger.toml` at `d836292e2`: every row whose status, code, tests or
note changed since `b4fb6627c`. It was worked in the worktree `pdf-viewer-audit3202`. Nothing was built or run.

Findings: [`3202-ledger-rows-rewritten-since-december-audit/findings.json`](3202-ledger-rows-rewritten-since-december-audit/findings.json),
`3202-L01` to `L21`: **21 findings: 0 high, 7 medium, 14 low.** Eight are about behaviour and thirteen about the record.

## The question

The checker proves that a row's code sites, tests and quotations exist. It cannot say whether the row is true. So of each
changed row this asks four things: is a `shall` passed over while the row says `implemented`; does the row say something
the code no longer does; is a silence claimed that a neighbouring clause fills; is an exclusion or a `partial` left
without its ratification or its remainder.

## Where the findings gather

- **A `shall` the program declines, in a row that says `implemented`** (L01, L02). A template of another file brings no
  fields, and a push-button named for an FDF brings no appearance. Both say so to the person, and both rows left
  `departed` or `partial` for `implemented` without the thing being built. The reason each ADR gave has since been removed
  by a later round's construction.
- **A sentence of the clause that no row mentions** (L04, L06, L08). Moving one annotation of a group moves it alone. A
  group composited in an ICC profile over Lab is excluded by Table 145 and is composited with nothing said. A predictor
  above 15 is refused.
- **An owner's answer that nobody holds** (L05). A39 orders that `/Rotate` read a real; the row says the accessor is owed,
  and no `doc/todo` item or queue line repeats it.
- **Two clauses that disagree, recorded as one that is met** (L03). §7.4.10 and Table 25 give a stream with its own crypt
  filter different keys. The code follows Table 25 and the row says it follows §7.4.10.
- **Sentences of absence that a later round made false** (L09 to L21). "Nothing here reads", "no caller", "the only place"
  were true when written. The round that added the reader rewrote its own clause's row and not the rows that had said
  there was none. The same fault makes four rows contradict themselves (L18 to L20): the new sentence was added and the
  retired one kept.

The last is the largest class, and a check could find part of it. A sentence that names an entry in backquotes and says
nothing reads it can be held against the source for that name. That is a proposal, not a finding.

## The findings

| id | severity | clause | what |
|---|---|---|---|
| L01 | medium | 12.7.8.3.3 | a template of another file: its `/Fields` are refused |
| L02 | medium | 12.7.6.2 | a push-button named for an FDF is left out |
| L03 | medium | 7.4.10 | "the key as is" is claimed and Algorithm 1 is run |
| L04 | medium | 12.5.6.2 | a grouped annotation is moved, resized or deleted alone |
| L05 | medium | 7.3.3 | the integer accessor A31 and A39 ordered is unbuilt |
| L06 | medium | 11.6.6 | an ICC profile over Lab is taken as a blending space |
| L07 | low | 14.8.4.5 | `H07` is read as a standard heading |
| L08 | low | 7.4.4.4 | `/Predictor` above 15 is refused |
| L09 | medium | 12.8.4.5, 12.8.5.3 | the row says no certification path is built |
| L10 | low | 7.11 | `/Ref` is said to have no reader |
| L11 | low | 7.7.3.3, 7.11.4.1, 14.13.2 | a page's guidelines and associated files are said to be unused |
| L12 | low | 12.3.6 | three layouts are said to be drawn of seven |
| L13 | low | 12.6 | action types are said to be refused that are read |
| L14 | low | 7.5.6, 7.5.7 | three sentences about the writers |
| L15 | low | 7.4.7, 7.4.9 | two pinned revisions that are not the pinned one |
| L16 | low | 8.9.5.1, 8.10.2, 8.11.4.3 | entries called unread that are read |
| L17 | low | 9.6.5, 9.6.5.1, 9.8.1, 9.9.1 | three claims of being the only reader or writer |
| L18 | low | 10.7.4, 12.5.6.23 | a retired sentence kept beside its correction |
| L19 | low | 11.7.4.3 | the same, about an overprinted element |
| L20 | low | 12.7.2, 12.7.3, 12.5.6.5 | `/Kids`, `/SigFlags` bit 2 and `/PA` |
| L21 | low | 7.4.2, 8.7.3.1, 12.4.3, 12.11.6, 13.4, 14.11.5 | one false sentence to a row |

## Tried and dropped

- **An explicit or colour key `/Mask` overriding the soft mask in the graphics state.** §11.6.4.3's "[e]ither form of
  mask in the image dictionary" follows a sentence naming the `/SMask` and the `/Mask`, and the code reads it so.
- **Equal `/Bounds` in a stitching function, and an `/OPM` of 2.** Each is a producer's error met by a tolerance. For the
  second, §8.4.1's clipping "into valid range" can be read to reach it and does not plainly do so.
- **§9.10.3's code lengths "from the codespace ranges".** The ranges can be read as the font's encoding's, which is where
  the length does come from.
- **`/Extensions` counted as read with no caller but tests.** §7.12's row says that nothing acts on it.
- **Page labels past 3999 and past 1664 in decimal.** A bound that is written down.
- **§12.10.2's `/GPTS` order.** The issue is not published, and the owner took it as published (ADR 8780).
- **§13.4's `partial`.** It names its remainder. The seven `departed` rows each name their sentence and an ADR.
- **§6.3.2.3 to §6.3.2.5, §K.1 and §O.2.2.** What is loose in them is wording.

## What was read, and what was not

883 rows, of which **481 changed**: 472 `implemented`, 7 `departed`, 1 `partial`, 1 `out-of-scope`. By clause: 96 in 7,
109 in 8, 60 in 9, 46 in 11, 81 in 12, 21 in 10, 39 in 14, 10 in 13, 4 in 6, and 15 in the annexes.

**Of all 481, every sentence added since the base was read here**, with every sentence of absence or uniqueness the notes
hold. Every code site and test they cite was resolved by script: none is missing. The notes whole, beside their clause's
text, were read by sweeps whose every hit filed here was then read again in the code and the clause; hits that did not
hold are above or were dropped. §10.7.4's note was read whole here.

**A second pass asked only for unmet requirements, and it is not complete.** It traced requirements into code for some
rows of each clause and read the rest beside their notes. Not traced requirement by requirement, and so remaining:

- **Clause 7**: 7.2, 7.4.6 to 7.4.9 (the image codecs' parameters), 7.6.5.2, 7.7.4, 7.10.5, 7.12.
- **Clause 8**: about two thirds of the rows, among them most of 8.6.6, 8.7.4.5 and 8.9.7.
- **Clause 9**: 9.2, 9.5, 9.7.5, 9.8, 9.9. **Clause 11**: 11.1 to 11.3.1, 11.3.6 to 11.4.4, 11.7.
- **Clause 12**: 12.3.4 to 12.3.6, 12.4.3, 12.4.4.1, about half of 12.5.6, 12.6.4, 12.7.4.3 and 12.8.4 to 12.8.5.
- **Clause 14 and the annexes**: 14.11.5, 14.13 and L.

For question (b), no test was run, so a test that would pass on wrong code was looked for only beside a finding. No corpus
was searched for witnesses. The 402 rows that did not change were not read.

## Fix groups

1. **G1-forms** (L01, L02): `pdf-model`'s `view/pages.rs`, `view/writing/template_widgets.rs` and `submission.rs`.
2. **G2-annotation-groups** (L04): `pdf-model`'s `view/comments.rs`.
3. **G4-page-and-structure** (L05, L07): `pdf-model`'s `page.rs`, `integer_entry.rs` and `structure.rs`.
4. **G5-blending-space** (L06): `pdf-model`'s `content/transparency/blending_space.rs`.
5. **G3-syntax** (L03, L08): `pdf-syntax`'s `crypt.rs` and `filter.rs`; an ADR comes first.
6. **G6-ledger** (L09 to L21): `doc/conformance/ledger.toml`, `pdf-model`'s `file_spec.rs` and `doc/todo/49`.

G1 to G5 share no source file. Each also corrects its own rows of the ledger, so G6 lands last.
