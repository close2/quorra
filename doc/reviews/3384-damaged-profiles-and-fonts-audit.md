# Review 3384 — Damaged profiles and fonts, read by somebody who did not write it

2026-12-26. A read-only audit of one commit, `bde74c35b` (round 3376, ADRs 10418 to 10425). Worked in `pdf-viewer-audit3384`. Nothing was
built and no test was run: every finding rests on the code read, and each names the test a fix round writes first. No test named here has
been seen red.

Findings: [findings.json](3384-damaged-profiles-and-fonts-audit/findings.json). **0 high, 5 medium, 4 low.**

| id | severity | what | at the base | group |
|---|---|---|---|---|
| 3384-C01 | medium | The ledger names a test that does not exist; the conformance check is red | new | G1 |
| 3384-C02 | medium | A named space read with a repair is read again at every `cs` | new | G2 |
| 3384-C03 | medium | Past 64 MiB of profiles the later ones are read at each use, and far fewer fit now | made worse | G3 |
| 3384-C04 | medium | A damaged profile in an output intent or a JPEG 2000 image is refused without a word | new | G2 |
| 3384-C05 | medium | A refused `DeviceN` draws full ink white, and new files are refused | made worse | G3 |
| 3384-C06 | low | The report says a grey was drawn where an image or a shading was left out | made worse | G2 |
| 3384-C07 | low | A damaged profile a group's `/CS` read first is not said for the page | new | G2 |
| 3384-C08 | low | The converter refuses a damaged grey or CMYK destination of a class PDF/A bars; it was replaced before | new | G4 |
| 3384-C09 | low | Parts of the commit have no test that fails without them | new | G2 |

**The patch should not be gated as it stands.** C01 fails a gate and is one name. C02 is one condition and belongs with it.
`repairs-mapping.patch` of round 3376 has to be applied with the commit, or the repair classes' own test is red. C03 to C05 should be next;
none of them harms a sound file. No sound file was found that draws wrongly.

## The questions of the brief

**1. Colour profiles.** No sound profile was found refused. Still read: tone curves that share one offset, version 2 and version 4 classes, a
grey profile with `kTRC`, tables with no way back, curves of no entries and of one. A profile whose `/N` is wrong is drawn as before, and
that is now said. A table whose tag points outside the file now refuses a profile whose matrix is whole; ADR 10420 decides that and says why.

**2. The converter.** Better in most places. A profile without its curves behind an `/Alternate` now converts through the alternate, where it
was refused. A default colour space without one was refused and still is. The one step back is C08. The new repair classes are answered by
the whole-file rewrite. A wrong `/N` beside a table that does not fit is newly refused; both faults have to meet in one profile.

**3. Lab, Cal, Indexed, Separation.** A missing `/WhitePoint` is a fault, since the tables call it required. A longer `Indexed` table is not
said, rightly. A table the budget cut is not called short. The grey `1 - tint` is right for a `Separation`; see C05 and C06.

**4. The fonts' walk.** No sound charstring was found that it calls damaged. Checked: widths, hint masks, subroutines that use their caller's
operands, accents by `seac` and by `endchar`, the four flexes, Type 1's flex and hint replacement, `div`, and each font dictionary's own
subroutines in a CID font. A glyph is walked once, where its outline is first built, within 1,000,000 operators. A stand-in face is never
walked. For page one's glyphs this is on the launch path, and **its cost was not measured**: the counted rows of `launch_path` and
`turn_path` have to answer it.

**5. Memory.** The new charge is right and the bound holds. What is missing is a way out for an old profile: C03.

**6. The sentences.** C04, C06 and C07. The others are true.

**7. The record.** Every quotation of ISO 32000-2 the commit adds was compared by a script with `doc/md/` and is exact. C01 and C09. Two
sentences of the ADRs are not true: 10420 on the decoding budget (C03), 10422 on every refusal of a `Separation` (C06).

## The draft's doubts

1. *The cost of the walk.* Open, and bounded. To be measured before landing.
2. *The converter against the stricter reader.* Mostly refuted. One narrow case is true: C08.
3. *`DeviceN`.* True, and worse than stated. "Both were so before" holds for the older refusals; this commit sends new files there: C05.
4. *`div`, and accents by `endchar`, not followed.* True and harmless: such a glyph is drawn as before. A `CharstringType` that is no integer
   falls to its default, 2, as an absent one does.
5. *64 MiB.* The size is fair. Keeping the first and never a later one is not: C03.

## Read, and not read

Read whole: the commit's change to `pdf-colour`, `pdf-model/src`, `viewer-core` and `pdf-font`, its tests, its ledger rows, its ADRs and its
history; the draft; `upstream_defect.rs`, `type1.rs` (the walk), `named_spaces.rs`, `icc_spaces.rs`.

Read in part: `icc.rs`, `parsing.rs`, `separation.rs`, `profiles.rs`, `content/colour.rs`, `content/image.rs`, `document_memo.rs`,
`output_intent.rs`, `jpx.rs`, `image/space.rs`, `cff.rs`, `embed/reach.rs`, `loading/drawing.rs`; the charstring evaluator of `read-fonts`; in the
converter `component_counts.rs`, `icc.rs`, `page_contexts.rs`, `colour_and_graphics.rs`, `rejected_destination.rs`, `destination.rs`,
`base_standard.rs`.

Not read: the ICC and Adobe font texts, which are not in `doc/md/`, so what the commit quotes of them is unchecked; the rest of the converter;
the overprint callers; the shading and pattern callers in full; the fuzz targets. No held file was opened.

## Fix groups

- **G1, the record**: C01, and one new ADR for the two sentences. `doc/conformance/ledger.toml`.
- **G2, the page**: C02 first, then C04, C06, C07, with C09's tests. `content/colour.rs`, `output_intent.rs`, `image/jpx.rs`,
  `viewer-core/src/report.rs`, `tests/damaged_colour_spaces.rs`.
- **G3, the colour crate**: C03, C05. `colour/profiles.rs`, `colour/separation.rs`.
- **G4, the converter**: C08. `prepare/colour_and_graphics.rs`, `rejected_destination.rs`.

No two share a file.
