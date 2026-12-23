# Review 3262 — An answer at its own site, and the picture last, read as changes

2026-12-23. A read-only audit of round 3246 (`38f94611f`, ADRs 9869 to 9874) before train T lands: an answer belongs to the site it
is written at, `picture:page` is a site's last step, and a forbidden annotation's marks stay on their page. It was worked in the
worktree `pdf-viewer-audit3262`. Nothing was built or run; every finding rests on the code read, and each names the test a fix round
writes first.

Findings: [findings.json](3262-answers-and-pictures-read-as-changes-audit/findings.json). **1 high, 5 medium, 9 low.**

| id | severity | what | group |
|---|---|---|---|
| 3262-C01 | high | `as-shown`: a drawn forbidden annotation in the file makes a font fault elsewhere take whole pages' text, at a site that names no picture | G1 |
| 3262-C02 | medium | `as-shown`: a tagged document whose only fault is in a forbidden annotation's marks is refused though a picture is allowed | G1 |
| 3262-C03 | medium | `at-least-a-scan`: a blended `DeviceCMYK` page and another page needing a picture are refused together, each converts alone | G1 |
| 3262-C04 | medium | With a forbidden annotation's marks in a picture, no page gets its text back | G1 |
| 3262-C05 | medium | One font failing two rows keeps all its pages as pictures though neither row needs them | G1 |
| 3262-C06 | medium | Many forbidden annotations on one page cost removed times listed, with no bound | G2 |
| 3262-C07 | low | The ADR says fewer than fifty rows; 74 are in one list alone, and no count of decisions is bounded | G1 |
| 3262-C08 | low | A refused row is told its page was kept as a picture | G1 |
| 3262-C09 | low | `preserve` with `placement = "append"` before the picture is refused where `preserve:append` is read | G3 |
| 3262-C10 | low | A layer fixed by an annotation's marks in the picture is not named | G1 |
| 3262-C11 | low | Three profiles say Level U keeps a refusal it no longer keeps | G4 |
| 3262-C12 | low | `at-least-a-scan` says a shared object stops the document; every page using it becomes a picture | G4 |
| 3262-C13 | low | `state-every-loss` says only the font row's pictures are listed on the appended page; all are | G4 |
| 3262-C14 | low | The test that each picture answer is explained cannot fail after the first comment of a file | G3 |
| 3262-C15 | low | `doc/pdfa-remedies.md` lacks the picture in nine rows of `at-least-a-scan` | G4 |

## The one that holds the train

**3262-C01.** ADR 9870 promises that a picture is taken only at a site that names it. When a document holds a drawn forbidden
annotation, the pages are looked for a second time with the annotations' marks added. A row that the page's own content also fails is
then taken out of each page's set. The set may be left empty, and the page is still pictured, because the code asks whether the page
has an entry and not whether the entry holds a row. A `TrueType` row is answered when its font leaves with a pictured page, so it
counts as answered. Under `as-shown` the reader gets pages without text, and the report names no reason. A page whose set is empty
has to be passed over.

## What was tried and not filed

- The bounds of 32 pages and of pixels, huge pages, partly drawn pages, text under a picture and `/UserUnit` on a page of marks are
  filed already (3239-M13, 3239-M14, 3168-R22) or were settled before this round.
- A page the search for faults misses makes a refusal and no wrong file: the output is checked against the target.
- No output was found that claims a level it does not meet.
- `as-shown` giving up a page's text for a mark is Q2748, and the words of the scope file are Q2747. What round 3246's record leaves
  is not filed again.
- The five groups of changed expectations each rest on the owner's words or on A1023. One of them, the case of a
  movie's poster, tests a plan with the annotation's removal granted by hand.

## Fix groups, in order

| group | findings | files |
|---|---|---|
| G1 | C01 first, then C02, C03, C04, C05, C07, C08, C10 | `pdf-archive-convert/src/{fenced,lib,prepare}.rs`, `prepare/font_rewrites.rs`, `fonts/photographed.rs` and their tests |
| G2 | C06 | `pdf-archive-convert/src/prepare/appended_pages.rs` |
| G3 | C09, C14 | `pdf-archive-convert/src/config/steps.rs`, `pdf-archive-convert/tests/profiles.rs` |
| G4 | C11, C12, C13, C15 | `doc/profiles/{at-least-a-scan,as-shown,state-every-loss}.toml`, `doc/pdfa-remedies.md` |

C11 and C12 ask for a test in `tests/profiles.rs`, which G3 owns: run G4 after G3, or put the two in one round. C01 is a small change and
can land alone before the rest of G1.

## What was read, and what was not

Read whole: every source diff of the converter and of the command line, the window and the C interface; ADRs 9869 to 9873; the
record; Q2748; A1023; `at-least-a-scan.toml`. Read as diffs: the other changed profiles named above, `no-data-loss`,
`keep-everything`, the profiles' README, `CLAUDE.md`, the scope file, the mitigations and the teaching walk.

Read in part: ADR 9874, Q2747, `doc/pdfa-remedies.md`, and the test changes, where the removed and changed assertions of the
photographs, annotations, press statements and profiles were read and the mechanical moves to a new helper were only looked over.

Not read: the diffs of `derive-attachments`, `factur-x`, `only-metadata-loss` and the ledger. The costs in C06 and C07 are counted
from the code and were not measured. No subagent was used.
