# Review 3296 — The window's font and the envelope, read as changes

2026-12-24. A read-only audit of round 3282 (`4653d1e2d`, ADRs 10018 to 10023), which serves the owner's answers A2746 and A2750: an
unknown character is written as U+FFFD, every profile embeds first the font the window drew, a file nobody can open may be given an
envelope, and an unreadable TrueType glyph is said. It was worked in the worktree `pdf-viewer-audit3296`. Nothing was built or run.
The findings rest on the code read; each names the test a fix round writes first.

| id | severity | what | group |
|---|---|---|---|
| 3296-C01 | medium | A placeholder in `/ToUnicode` hides the character the font states elsewhere, and the code is written as unknown | G1 |
| 3296-C02 | medium | The producer's map is read without the map it is based on, and a Type 3 font loses the characters stated there | G1 |
| 3296-C03 | low | A map this reader did not read whole is reported as a file that states no character | G1 |
| 3296-C04 | medium | Under a page kept as its picture the loss is named wrongly, and neither the font nor its codes are named | G1 |
| 3296-C05 | low | A glyph named `uni0000` puts a forbidden value into the converter's own map, and the document is refused | G1 |
| 3296-C06 | medium | `--font` is promised as the way out for every font and is refused for one without a descriptor | G2 |
| 3296-C07 | medium | A face without `glyf` or `CFF ` outlines is reported as barred by its licence | G2 |
| 3296-C08 | medium | No gate judges the machine's face, now the first choice of every profile, over a real file | G2 |
| 3296-C09 | low | A file name past 255 bytes gets no envelope, though ordinary names on NTFS are longer | G3 |
| 3296-C10 | low | A file that states pages it does not hold is described as one with nothing in it | G3 |
| 3296-C11 | low | An unreadable glyph whose code reads as a space, or inside a Type 3 glyph, is said by nobody | G4 |

No high finding: no profile that promises the text accepts U+FFFD, no guess is written, and no document that opens is enveloped.

## The questions of the brief, answered

**Is U+FFFD written only where the file states no character?** No, in three cases. C01 is the one to expect in real files: a producer
that did not know a character writes `<0000>`, while the TrueType program inside the PDF still says in its `cmap` which character the
glyph is. The converter asks for that character through a method that stops at the `<0000>`. C02 and C03 are rarer.

**Is the loss named every time, with font and codes?** For a font that is given a map, yes: in the report and its JSON, with the
count out of the codes shown. ADR 10021 leaves the history out on purpose. For a page kept as its picture, no (C04).

**Does a profile that promises the text ever accept it?** No. The four that promise it stop, and name 2b. What a search and a screen
reader meet is U+FFFD itself, at the place of the letter. ISO 19005-2 section 6.2.11.7.2 forbids three values and U+FFFD is none of
them; the ADR names it a placeholder, against the clause's note, and that is why it is a loss.

**The window's font.** The bits of `fsType` are read as the OpenType table has them: the least restrictive usage wins, a missing
table is installable (ADR 1425), a face that forbids subsetting goes in whole, and one for bitmaps only does not go in. A face of a
collection is copied out before anything sees it. A variable font is drawn and embedded at its default instance, so the two agree. No
bold or slant is made up in the drawing, so none can be missing from the file. A face replaced on the disk during a run changes
nothing: its bytes are read once. A WOFF file is not in the catalogue. The reason given for a face left out can be false (C07), and
the way out that is offered does not always exist (C06).

**The envelope.** The code keeps to the ratified boundary: three kinds of file, 4f alone, no shipped profile, one page, and only facts
computed from the bytes or the name. Control characters, marks of direction and path separators in a name become `_`; the page spells
what is outside ASCII, so a character the page's font lacks cannot stop it. The file goes in byte for byte. A file past 256 MiB is
refused by name before it is read. The status is 5, and a password simply not given is one of the three kinds, as the answer has it.
A file with no header whose objects can still be found opens, and is converted and not enveloped.

**The glyph that cannot be read.** A component past the program's glyphs, an unreadable component and a glyph with too many points
are all refused by name now. What is left is C11. A glyph index past the program's count stays a code that reaches no glyph, which
ADR 10023 states as its choice.

## What was tried and not filed

- **The second run of a route** after the machine's face was refused does not take back what the first run wrote. Every proof of a
  machine's face read here stands before the first write, so no left-over object was found. The proofs of the symbolic and the empty
  glyph restatements stand after it, and whether such an object would reach the output was not settled.
- **The worker.** It has no fonts of its own, asks the host for each face, and gets the same bytes the window would draw from.
- **Hidden and replaced codes** (ADR 10020) hold: a hidden code is passed over, and one under a replacement text reads back as it.
- **Marks that advance by nothing** are laid under the picture and not counted as unnamed.
- **A `/ToUnicode` that does not decode at all** is passed over by the checker's rows, so it is not what brings a font to U+FFFD.
  Whether another row refuses such a stream at Level U was not followed.
- **The survey's bound on content** (3277-C06, open) also decides which codes the new map holds; it is not filed again.

## Fix groups, in order

| group | findings | files |
|---|---|---|
| G1 | C01 and C02 first, then C05, C04, C03 | `pdf-archive-convert/src/to_unicode.rs`, `to_unicode/{unknown,by_code}.rs`, `fonts/photographed.rs`, `fonts/photographed/text_layer.rs`, `statement/fonts.rs`, `report.rs`; `tests/archive.rs`, `tests/archive/the_picture_is_always_had.rs`; `pdf-font/src/loading/codes.rs`; `pdf-archive/src/table/fonts.rs` |
| G2 | C06, C07, C08 | `pdf-archive-convert/src/fonts.rs`, `fonts/{machine_bar,described}.rs`, `fonts/described/from_machine.rs`; `tests/{archive_machine_face_renamed,archive_corpus}.rs`; `pdf-font/src/embed.rs`; `doc/profiles/` |
| G3 | C10, C09 | `pdf-archive-convert/src/envelope.rs`, `tests/envelope.rs` |
| G4 | C11 | `pdf-model/src/content/text/show.rs`, a new test file |

No two groups share a file. Round 3293 is changing the text under a picture, so G1's part for C04 comes after it. Round 3294 changes which
carried face a `TimesNewRomanPS` is drawn from, in `substitute.rs`, which no group here holds.

## What was read, and what was not

Read whole: `to_unicode/unknown.rs`, `to_unicode/by_code.rs`, `to_unicode.rs`, `fonts/photographed/text_layer.rs`,
`fonts/machine_bar.rs`, `fonts/described/from_machine.rs`, `statement/fonts.rs`, `site_answers.rs`, `envelope.rs`, `tests/envelope.rs`,
`tests/archive_machine_face_renamed.rs`, `pdf-font/src/loading/codes.rs`; ADRs 10018 to 10023; the record of round 3282; A2746 and
A2750. Read as diffs: the rest of the converter's sources, the command line, `pdf-font`, `pdf-model`, the profiles, `CLAUDE.md`,
`doc/scope-ratifications.md`, the remedies and mitigations, `tests/archive.rs`, `archive_corpus`, `machine_cid` and `machine_face`.

Read in part: `fonts.rs`, `fonts/photographed.rs`, `embed.rs`, `substitute.rs`, `drawing.rs`, `loading.rs`, `show.rs`, `preserve.rs`,
the checker's rows on `/ToUnicode`, and the outline reader of `skrifa` 0.47.0 for composites.

Not read: `fonts/machine_cid.rs`, `fonts/pack.rs` and `fonts/composite.rs` beyond their diffs, so vertical metrics and symbolic composite
fonts were not followed through the writer; the tests under `tests/archive/` not named; the teaching documents; the ledger's rows. A
file of no bytes and one just under the envelope's bound were followed in the code only; no test holds either. No subagent was used.
