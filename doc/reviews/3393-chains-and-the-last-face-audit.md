# Review 3393 — Chains of references and the last face, read by somebody who did not write them

2026-12-27. A read-only audit of one commit, `2dcbb9053` (round 3364, ADRs 10388 to 10391), read at `f341d6c27`.
Worked in `pdf-viewer-audit3393`. Nothing was built and no test was run: every finding rests on the code read, and each names the test a
fix round writes first. No test named here has been seen red.

Findings: [findings.json](3393-chains-and-the-last-face-audit/findings.json). **0 high, 3 medium, 6 low.**

| id | severity | what | before the commit | group |
|---|---|---|---|---|
| 3393-C01 | medium | A font without a descriptor takes the pack's face before the machine's face the window drew | only the standard fourteen | G1 |
| 3393-C02 | medium | A file with a rebuilt cross-reference table and one link is refused over a real written `612.0` | converted | G2 |
| 3393-C03 | medium | A link still named by an object stream or the encryption dictionary is written as null | new | G2 |
| 3393-C04 | low | A name added beside a chain not read to its end stands over the producer's character | new | G3 |
| 3393-C05 | low | The text missing from a picture taken for a simple font is not named | new | G4 |
| 3393-C06 | low | A fault of a link's own definition is reported at another object | new | G5 |
| 3393-C07 | low | A chain past the 64 links read is no longer said in the conversion's report | new | G2 |
| 3393-C08 | low | What `archive_chains.rs` does not reach; the pack's half has only an ignored test | new | G2 |
| 3393-C09 | low | Fonts past the 256th are said to be refused and were not tried | new | G4 |

**The patch should not be gated as it stands: C01 and C02 go first, and C03 belongs with C02.** Each of the first two refuses, or gives
other letters to, a file that was converted before. All three are small. The low ones may follow.

## The questions of the brief

**1. Every reference rewritten.** What was looked for in each case:

| case | outcome |
|---|---|
| objects known by their identity (annotations, structure elements, optional content groups) | held: every name leads to the same object, and two links become one name, which is §7.3.10's equivalence |
| a ring, a chain to null or to nothing | held: written as null, which is how it is read |
| a link to a stream, a generation other than 0 | held: the value's own identifier is written |
| `/Root` and `/Info` through links | held: the value moves to the number the trailer names |
| an object stream or `/Encrypt` naming a link | C03 |
| a rebuilt table | C02 |
| more than 64 links | null, as read, but no longer said: C07 |
| a signed file | held: a conforming source is copied whole; another lost its signatures before too |
| the cost | linear in the references by reading; one more walk of the file for each source that does not conform. ADR 10388 gives no measured figure |

**2. The validator's one helper.** No row was found that now passes what the standard forbids. The rule that an object in an object stream is
not only a reference (§7.5.7) still fails, but is reported at the wrong object (C06). Validator and converter follow a chain by the same
function and to the same depth.

**3. The search to the end.** `refuse-any-loss` still refuses: a picture needs its loss authorised. A redrawn font is tried before a picture.
The order is wrong in one route (C01); in the route for a font with a descriptor it is right. Two losses are said less exactly than before
(C05, C09).

**4. The names of a removed encoding.** One way was found to write a character against the file: C04. The names are read back after they
are written, and a failure now refuses by name.

**5. The record and the tests.** The blockquotes the commit adds to the code are §7.3.10's NOTE, verbatim. One sentence of ADR 10390 is true
of one map and not of a chain (C04). What the tests do not reach is C08.

## The doubts of the draft

- **A form that invokes itself** (3364-N01) and **the structure tree that takes a link for its object** (3364-N02): both are open in the queue
  and stand as the round described them. Neither is filed again.

## Fix groups

| group | findings | source files |
|---|---|---|
| G1, the search for a face | C01 | `fonts.rs` |
| G2, the source written straight | C02, C03, C07, C08 | `numbered.rs`, `numbered/links.rs` |
| G3, names beside a map | C04 | `to_unicode.rs`, `to_unicode/added.rs` |
| G4, what a picture leaves out | C05, C09 | `fonts/photographed.rs`, `report.rs`, `as-shown.toml` |
| G5, where a link's own fault is | C06 | `pdf-archive/src/repairs.rs` |

No two groups share a source file. C09's sentence is a constant in `fonts.rs`; G4 can carry it without editing that file.

## Read and not read

Read: the commit's diff of both crates' sources and of `pdf-font`; `numbered.rs` and `links.rs`; the routes of `fonts.rs`, `described.rs`,
`photographed.rs` and `to_unicode/` that the diff touches; the parts of `pdf-syntax` that write, follow and decrypt; `archive_chains.rs`;
the changed tests; ADRs 10388 to 10391, A2746 and the opening of ADR 10018.

Not read: the fixtures; most of `chain-sites.md`; the ledger's changed notes beyond their openings; the text layer; `by_code.rs` whole; the
profiles other than `as-shown` beyond the lines searched for; the teaching page beyond its diff.
