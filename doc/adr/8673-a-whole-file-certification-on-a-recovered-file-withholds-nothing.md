# 8673 — A certification covering the whole file is not withheld because the file's table was recovered

Session 3059. Status: **accepted**. Finding 2387-Y32. Context: ISO 32000-2 §12.8.1, §12.8.2.2.2; ADR 3937 (the word binds what was
permitted after it); ADR 2526 section 6 (a recovered table is not compared).

`Compared::of` runs the revision comparison for every certification, whole-file ones included, so that a transform "is owed an answer
whether or not anything did" change. On a file whose cross-reference table this reader rebuilt by scanning, `Comparison::of` refuses
(`NotComparable::RecoveredByScan`), and `later()` then answered `NotCompared`, withholding the word — although §12.8.1 ends a signed
range at the `%%EOF` "terminating the incremental update that adds the digital signature dictionary", so a range covering the whole
file has no update after it and nothing for the second step to rank.

**Decision.** `Compared` keeps `covers_everything`; where the range covers the whole file and the refusal is `RecoveredByScan`,
`later()` answers `None` and the report says nothing was appended after the signature and why the object-by-object comparison was not
taken. Every other refusal still withholds the word: a range that is not this file's, a hole holding more than the value, or a prefix
that is not a revision boundary is a statement about the signature, not about this reader's table.

**Test.** `notes::tests::a_whole_file_certification_on_a_recovered_file_withholds_nothing`, over `Compared` directly: a genuinely
signed fixture whose own signed bytes need a scan cannot be made here without the signer's key. Its twin, a range stopping short,
still answers `NotCompared` (seen to fail with the change disabled).
