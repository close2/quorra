# 9447 — A halftone's name is kept as a file of its own entry at 4f and 4e

> **Amended by ADR 9607**: a name stated by reference is kept with the object it reaches.

Status: accepted. Session 3156. A follow-on to ADR 1965, ADR 2693, ADR 1270 and ADR 9431. Clauses: ISO
19005-2 and ISO 19005-4 section 6.2.5 (paraphrased: a halftone states no `HalftoneName`), ISO 19005-2 section
6.8, ISO 19005-4 section 6.9 and Annexes A and B (paraphrased: only a PDF/A-4f or PDF/A-4e file holds an
embedded file of any type); ISO 32000-2 §10.6.5.1, §7.11.3 Table 43, §7.11.4.1 Table 45, §14.13.2.

## Context

`doc/todo/66`'s ranking (`archive_unbuilt --who` over both corpora, then each witness converted under the
profile) puts `graphics/no-halftone-name` first among the answers no owner's question holds: seven documents
fail it and stay refused at it under `keep-everything`, which answers it `preserve` with `keep = "attach"`.
Nothing read `keep` at that row, so it fell to the table's loss `halftone-name`, which that profile does not
authorise. The next, `graphics/destination-profile-class-and-colour-space`, holds three.

## What the held texts say

**None of them defines a file format for a halftone's name.** ISO 32000-2 §10.6.5.1 defines `HalftoneName`
only as an optional entry of a halftone dictionary, a byte string that names a halftone a device may hold,
and Tables 128 to 132 give it the same row; §14.13.2 asks of an embedded file only a valid MIME type, with
`application/octet-stream` where the type is not known. ISO 19005-4 is not held as text; as this tree reads
it (ADR 1285), Annexes A and B admit a file of any type at 4f and 4e, and part 2's section 6.8 admits only a
PDF/A file, so the answer binds no other target.

## Decision

**The format is a choice, ADR 9431's, and this is it: the entry in clause 7's own syntax, beside the halftone
it stood in.** `halftone-names.txt` holds one line for each halftone whose name the removal took, `halftone 7
0 R: /HalftoneName <44656661756C74>`, the value written by `pdf_syntax::write` (a string in hexadecimal), so
every byte is ASCII. The rest of the halftone is not in it: the removal keeps every parameter the halftone
defines in the archive (ADR 1965), so the name is all that leaves. The media type is §14.13.2's
`application/octet-stream` and the relationship Table 43's `Source`, for ADR 9431's reasons.

**The name still goes, and the decision says so.** The decision is `Configured` with the loss's rewrite,
`HalftoneNameRemoved`, and the sentence `PRESERVED_HALFTONE_NAME` states that a press holding a halftone of
that name now screens with the dictionary's own parameters. The `xmpMM:History` entry stays a condition of the
removal (ADR 2693). A halftone the removal cannot reach refuses the file and the removal together, and a
document with no `/ModDate` is refused by Table 45, as for every attachment (ADR 2820).

**`keep` is read at this row alone.** The other two halftone rows' `keep = "attach"` would file a whole
threshold screen or a graphics state's origin, neither of which is built, so they stay among
`Configuration::unbuilt`'s answers. `keep-everything` states the row's answer at 4f and 4e and `stop`
elsewhere, as it does for the transfer rows: an attachment is refused at a target that holds no such file.

## Consequences

The loss is stated, not removed: the archive no longer points a press at its own halftone. Of the seven
witnesses, `endchar.pdf` converts at 4f and 4e under `keep-everything` (veraPDF passes both), its file also
answering Annex A's embedded-file requirement; Isartor `6-5-3-t04-fail-b` and `-c` are answered at this row
and stay refused at the annotation rows A2608 holds; `reserve3.pdf`, `ESUjulyaugust2002.pdf` and veraPDF
`6-2-5-t04-fail-a` (both copies) state no `/ModDate` and are refused by Table 45. At 2b, 2u and 2a every
witness is refused at the row, by `stop` where the unbuilt `preserve` refused before.
