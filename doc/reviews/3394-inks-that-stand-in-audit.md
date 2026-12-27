# Review 3394 — Inks that stand in, and profiles that are shared, read by somebody who did not write it

2026-12-27. A read-only audit of one commit, `a51d8a92b` (round 3385, ADRs 10474 to 10479), in `pdf-viewer-audit3394` at `05c8b43e7`. Nothing
was built and no test was run: every finding rests on the code and the clause, and each names the test a fix round writes first. No test
named here has been seen red.

Findings: [findings.json](3394-inks-that-stand-in-audit/findings.json). **0 high, 4 medium, 3 low.**

| id | severity | what | at the base | group |
|---|---|---|---|---|
| 3394-C01 | medium | An intent's profile in a stream with a wrong check value is dropped; device colours move, and no record lists it | new | G1 |
| 3394-C02 | medium | A sound intent this reader does not read makes every page incomplete; a redaction and the converter then refuse | new | G1 |
| 3394-C03 | medium | A refused `/DefaultCMYK` is dropped in silence at `k`, `rg` and `g`; ADR 10474 says the page is told | older; the claim is new | G2 |
| 3394-C04 | medium | The converter moves greys through a supplied profile and states that nothing moved | new for grey | G3 |
| 3394-C05 | low | A destination with an unreadable header is refused at `/N 1` and `/N 4`, for a reason that is no longer true | the reason is stale since | G3 |
| 3394-C06 | low | A form is drawn in, and told of, the page's reading of a damaged `ICCBased` space | older | G2 |
| 3394-C07 | low | Parts of the commit have no test that fails without them | new | G2 |

**The patch should not be gated as it stands.** C01 moves colours that the raster gate has not been told of, so the gate would meet them
unexplained. C02 and C04 are new wrong answers and small. C03 is one function. C05 to C07 can follow. No sound file was found whose colour
moves.

## The questions of the brief

**1. Refused inks.** Nothing sound was found refused. `All` and `None` are answered before either parameter is read, as §8.6.6.4 and
§8.6.6.5 ask. An alternate named in the resources is resolved. A `DeviceN` naming no colourant is still no space. The stand-in is called a
choice in the ADR, the code and the page's sentence. It is bounded: an ink of a refused space does not look into another's attributes.
Askers without a report: redaction takes the count of components, which is the file's own, and refuses where the data disagrees; the
converter's transcoding takes the count and the range; an inline image takes the count. None paints or writes the stand-in's colour.

**2. Shared profiles.** The bytes are compared, not a digest, and so is `/Range`. An intent's profile and an `ICCBased` space's have
allocations of their own over one set of tables, so §11.7.2's redefinition reaches the right one. The charge is made once and passes to
another holder. The lock is not held while a profile is decoded or parsed, only while bytes are compared. Two threads that read two copies
at the same moment keep two, which costs memory within the bound and no colour.

**3. What was said.** It is kept with the space and said again to each page; the report is a set. A picture kept by the document carries what
its codec said. Nothing passes from one document to another. Between two resource dictionaries it does: C06. A refused default: C03.

**4. Intents.** C01 and C02.

**5. The converter.** The CMYK case is right: the loss is asked for where a grey or a transparent page can move, and named. C04 and C05.

**6. Cost.** For a sound file: at the first reading of a profile, arithmetic over the sizes of at most five tables; at each page, one more
look-up for a page group's `/CS` array, and one for each isolated group and soft mask. A page turn decodes and parses no intent's profile
again, where two of its readers did. By reading alone; the counted rows have to confirm it.

**7. The record.** The quotations of ISO 32000-2 in the ADRs, and those looked up from the code, are in `doc/md/` word for word; the ledger's
long rows were not compared. ADR 10474 has one sentence that is not true (C03). ADR 10477 does not say what C01 found. C07.

The new table check (`body_of`) was compared with `parse_lut` line by line. It refuses nothing that `parse_lut` reads.

## The draft's doubts

1. *A page told of an intent it does not use.* Upheld, and worse than stated: C02. For a damaged intent the page is whole, which is right.
2. *Callers without a report.* Refuted as a danger, by question 1. A `cs`-less operator is another matter: C03.
3. *A CMYK file with a grey needs the loss.* Right as it is: the grey does move, and it is named. A `/DefaultGray` would keep more.
4. *More than 64 MiB of different profiles.* True, stated in ADR 10475, and accepted.
5. *The memo's charge has no test.* Upheld: C07. The code is right as read. A press charging a profile whole errs on the safe side.
6. *Inks past the thirty-second.* Accepted: a refused space, a stated choice, and the page is incomplete.

The seventh, a space told of twice, is harmless: both sentences are true.

## Read, and not read

Read whole: the commit's change to `pdf-colour`, `pdf-model/src`, `viewer-core`, the converter, its tests, ADRs 10474 to 10479, its history and
the draft; `parsing.rs`, `profiles.rs`, `entries.rs`, `refusal.rs`.

Read in part: `separation.rs` (18 to 577), `icc.rs` (1045 to 1240, 1455 to 1740, 2385 to 2995), `queries.rs`, `spots.rs`, `to_rgb.rs`, `shading.rs`,
`content/colour.rs`, `document_memo.rs`, `named_spaces.rs`, `blending_space.rs`, `press.rs`, `soft_mask.rs`, `jpx.rs`, `rejected_destination.rs` (125 to
360), `prepare/colour_and_graphics.rs`, `decision.rs`, `photographed.rs`; the callers of `ColourSpace::parse` in `pdf-transform` and the converter.

Not read: the ICC texts against `body_of`'s layouts; the ledger's rows in full; the overprint callers beyond their entry; the fuzz targets;
`survey.rs`, whose answers C04 and question 5 trust.

## Fix groups

- **G1, the intent**: C01, C02. `colour/parsing.rs`, `output_intent.rs`, tests in `tests/damaged_colour_spaces.rs`, one new ADR.
- **G2, the operators**: C03, C06, C07. `content/colour.rs`, `document_memo.rs` (its tests), `tests/damaged_colour_spaces.rs`.
- **G3, the converter**: C04, C05. `prepare/colour_and_graphics.rs`, `rejected_destination.rs`, `decision/colour_and_graphics.rs`,
  `tests/archive_damaged_destination.rs`.

No two share a source file; G1 and G2 both add tests to `damaged_colour_spaces.rs`. After G1, the converter should ask `ColourSpace::read_profile_stream` whether the window drew through a profile: today it
decodes for itself, and says "draws each colour as before" of one that C01 has the window drop. That line is in G3's file.
