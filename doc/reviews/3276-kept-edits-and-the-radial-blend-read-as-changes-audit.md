# Review 3276 — Kept edits, the confined GTK window and the radial blend, read as changes

2026-12-24. A read-only audit of two rounds before train U lands: 3264 (`95fad0dc3`, what a worker's replacement is told and sent,
scripts in the confined GTK window, the daily clock run; ADRs 9937 to 9944) and 3267 (`54110e7ce`, without its part 1: the converter's
pictures and the radial blend; ADRs 9946 and 9947). It was worked in the worktree `pdf-viewer-audit3276`, at `95fad0dc3`. Nothing was
built and nothing was run. Every finding rests on the code read, and each names the test a fix round writes first.

Findings: [findings.json](3276-kept-edits-and-the-radial-blend-read-as-changes-audit/findings.json). **0 high, 5 medium, 2 low.**

| id | severity | what | new with |
|---|---|---|---|
| 3276-C01 | medium | the first edit in an embedded document, waiting as the worker dies, is made in the file that holds it | 3264, left open by ADR 9938's rule |
| 3276-C02 | medium | the answer about an embedded document's scripts is given for the file that holds it, whose opening scripts then run unasked | 3264 |
| 3276-C03 | medium | the report on a document's signatures is never made if the worker dies making it, and nothing says so | 3264 |
| 3276-C04 | medium | where processing the document is at *ask*, its opening scripts never run after a restart | 3264 |
| 3276-C05 | low | `quorra-confined` asks again at each restart for what the document's own open actions ask for | older |
| 3276-C06 | low | a markup the dead worker never answered presses again, and what the press asks for goes out twice | 3264 |
| 3276-C07 | medium | a conversion to PDF/A-4 obeys a nesting limit that only part 2 has, and can turn a page of text into a picture | 3267 |

**Nothing holds train U.** Each of C01 to C06 needs a worker that dies at a certain moment, and C07 a page that nests 28 states.

## Round 3264: the questions, answered

- **Edits lost, doubled or made elsewhere.** The list itself holds. The one edit that goes elsewhere is C01: the flag that says
  "embedded" is dropped on the way where nothing had been kept yet.
- **The unsaved mark.** Followed through a save answered, unanswered and refused, a save of an empty list, an undo and a redo over the
  save, and a second death. It is right in each.
- **What leaves the document while the list is made again.** C05 and C06.
- **Scripts in the GTK window.** Not run at *off*, not before the answer, not twice, and not in a document they were not asked for,
  but for C02. `Presented` is sent only for a page with pixels of the file that is open.
- **The signed report.** Said once where the worker lives. C03 is where it is said never.
- **Tags 73 and 74.** Lengths, layouts and flags are read against what is there, and a malformed one is a typed error. Out of order,
  the core finds no document and does nothing, which is C04.
- **The daily script.** No row not judged is counted as judged. A walk that stops halfway, a document that is absent, a figure no child
  took, a tree that moves, and a start nobody can resolve each keep the range open or stop the run. All walks print their count
  behind the last row, and the names of the rows not taken are those the taken ones have.
- **The counted row.** The two children differ by one lookup and nothing else, the page before is found first in both, and the band
  is the six readings widened by one per cent, as ADR 9944 says.

## Round 3267: the questions, answered

- **The blend root.** Both lanes take the greater root §8.7.4.5.4 asks for, by the same formula, and it loses no digits where the
  circles touch.
- **The touch test.** Its bound is relative and covers the rounding of the four coordinates. Units of 1e-5, mirrored and scaled
  matrices, equal radii, one centre, and circles touching from outside were worked through on paper.
- **What a picture leaves out.** Counted by annotation, and right for two on one page, one of which the picture holds.
- **A page that converted before.** None is refused. C07 is one that keeps less than before.

## Tests and quotations

No test read would pass with its fix taken out. Three stop short of a case: the embedded document's (C01), the drag's (C06), and
`a_page_whose_marks_no_picture_holds_is_not_kept_as_one`, which asserts C07's picture for PDF/A-4. No clause quoted says something
other than the code does.

## Looked wrong, and holds

- Circles a hair apart make a cone, and that is the clause's own answer: the bound covers rounding, not intention.
- `Reopened` reaches a worker twice where one dies as it reopens. The second worker is a new one, so each hears it once.
- A collection raises two `Opened` events. The list goes once, to the container.
- A form's fetched import that arrives after a restart is dropped with the file it was for (ADR 9837).
- The starting shell's text no longer stops the daily run, and a walk behind `flock` or `bash -e` still does.
- A window figure with no band is never judged, so it would hold the range open for good. The daily run's machine has a band for each.

## Not settled

- One annotation in two pages' `/Annots`, which §12.5.2 forbids: the converter's new count is by annotation, so the later page replaces
  the earlier, and what the earlier page loses may go unreported. Not followed to the end.
- A save that waits in the window as the list is given up is still made. It writes the file without the edits, just after the
  window said that they are gone. ADR 9938 keeps everything that is no change, so this is not filed.
- In `quorra-confined`, a server's answer to a submission that has arrived and waits in the queue is no change by ADR 9938's list. After
  a restart over a changed file it would fill that file's fields. The moment is short and what a person sees was not followed.

## Fix groups, in order

| group | findings | owns |
|---|---|---|
| F1 | C01, C02, C06 | `crates/viewer-host/src/kept_edits.rs`, `crates/viewer-host/tests/edits_made_again.rs` |
| F2 | C03, C04, C05 | `crates/viewer-host/src/report.rs`, `crates/viewer-core/src/viewer/{opening,scripts}.rs`, `crates/viewer-gtk/src/confined.rs`, `crates/viewer-ui/src/bin/quorra-confined/{worker,exchange,frames}.rs` |
| F3 | C07 | `crates/pdf-archive-convert/src/preserve.rs`, `src/prepare/appended_pages.rs`, `tests/archive/marks_kept_as_shown.rs` |

F1 and F3 share no file. C05 may need `kept_edits.rs`, so F2 comes after F1. F3 is in the converter, where round 3258 builds.

## What was read, and what was not

Read whole: both rounds' diffs, but for the unchanged code between their hunks; their ADRs; `kept_edits.rs` without its unit tests;
`report.rs`; the core's `scripts.rs`; `quorra-confined`'s `worker.rs`; `shading.wgsl`; `tools/daily-clocks.sh`. Read in part, the
functions the changes reach: `confined.rs` and `confined/scripts.rs` of the GTK window, `exchange.rs`, `opening.rs`, `open_file.rs`,
`questions.rs`, the processor's and the device's shading, the converter's `lib.rs`, `fenced.rs`, `preserve.rs` and
`appended_pages.rs`, and the clock walks of `launch_path.rs`, `turn_path.rs` and `window_stages.rs`.

Not read: the unchanged unit tests of `kept_edits.rs`, the C interface beyond its changed lines, `tools/bounded.sh`, and the bands'
own readings. Nothing here was reproduced.
