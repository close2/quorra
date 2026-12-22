# Review 3200 — printing whole: the job, the sheet and the Windows spooler

2026-12-22. A read-only audit of the two printing crates and of every host's way into them. It
audits main at `d836292e2`, and was worked in the worktree `pdf-viewer-audit3200`. Nothing was
built, run or printed. Each finding is evidence from reading the code, and each names the failing
test a fix round writes first.

Findings:
[`3200-printing-whole-audit/findings.json`](3200-printing-whole-audit/findings.json),
`3200-P01` to `P16`: **16 findings: 4 high, 10 medium, 2 low.**

## The question

Does the paper hold what the page holds: every page of the range, in order, at the place and scale
promised, with the annotations and layers of the print state only? Can a page or a job be lost while
the program says it was printed? What may the confined worker ask of the half that is not confined?

## The answer

**What a page holds is right.** The core puts the document into the print intent once, at the grant,
and takes it out once, at the end. ISO 32000-2 §8.11.4.5 asks that the changes "persist only for the
duration of the print operation", and nothing that arrives on its own can change the document between
two sheets (ADR 4363). §12.5.3's Print flag, §12.5.6.22's media and Table 22's bits 3 and 12 are each
decided in one place that every host asks. No finding is about a wrong mark.

**What goes wrong is around the page**, in three ways:

- **A choice is made and does not arrive.** P01, P02, P11, P12 and P14 are settings that the job
  states, the dialogue offers or the report repeats, and that the last call to the print system
  leaves out. The tests read the package or the request the program writes. None reads what the last
  call was given, so the loss is past the point where they look.
- **A failure ends as a success, or a success as a failure.** P05, P06, P10 and P16; and P03, where a
  check meant to protect a form's text refuses a form that would print correctly.
- **A cost grows with the document and has no bound.** P04, P08 and P09.

P07 stands alone. The print worker is confined, but it names the printer, and the unconfined half
opens whatever name it is given.

## The findings

| id | severity | shape | one line |
|---|---|---|---|
| P01 | high | a setting written and never sent | The page tickets are written and never passed to the queue: `--paper=auto` asks for no paper, and no page names its press profile. |
| P02 | high | a setting never read | A Landscape queue or dialog choice is not read; the GDI route cuts the bottom of every page and reports the job done. |
| P03 | high | a check a self-chosen fallback fails | A form on a page sent as a raster is reported as having lost its text, so a silent job refuses to print it. |
| P04 | high | unbounded queue | The press route draws every page ahead of the spool and keeps them all: about 135 MB a Letter page at 600 dots an inch. |
| P05 | medium | a cut not said | The GDI route never compares the sheet with the device's paper; what is past the edge is cut unsaid. |
| P06 | medium | a failed job left in the queue | An XPS job that fails part way is not cancelled in the queue. |
| P07 | medium | a confined worker that names the host's targets | The broker opens and spools to any printer name the confined worker sends, a remote one included. |
| P08 | medium | a file's list multiplied by its pages | A document's print ranges are written out page by page before duplicates go: 100 000 pairs exhaust memory. |
| P09 | medium | cost in the square of the marks | Each small fallback region redraws the page's commands from the first: the square of the marks. |
| P10 | medium | a failed call read as success | The Qt loop ignores a failed new page and a failed end, and says the job was sent. |
| P11 | medium | a choice dropped on one route | Qt's press route drops the dialogue's odd or even pages and pages a sheet. |
| P12 | medium | two routes, two answers | Qt's ordinary route ignores last page first; its press route obeys it. |
| P13 | medium | pages laid over each other | Two pages a sheet at actual size lie over each other; a document's /PrintScaling /None is enough to cause it. |
| P14 | medium | a choice dropped | The press route drops the dialogue's paper, tray and scaling without a word. |
| P15 | low | a page left out of a job that goes on | Qt sends a job with a blank sheet where a page could not be drawn; GTK stops it. |
| P16 | low | a sent job reported as unread | A worker that dies after the spool has the sent job reported as a document that was not read. |

## Fix groups, in order

1. **P-A-windows-spool** (P01, P02, P05, P06, P08): crates/print-windows/src/{abi/mod.rs,abi/gdi.rs,devmode.rs,settings.rs,job/steps.rs,job/arrange.rs}, .github/workflows/ci.yml.
2. **P-D-press-route** (P04, P14): crates/viewer-host/src/{print_route.rs,print_submission.rs,spool.rs}, crates/viewer-gtk/src/host/printing.rs; beside 3170-C07, C17, C18.
3. **P-C-xps-writer** (P03, P09): crates/print-job/src/{check.rs,xps/write.rs,xps/read.rs}, crates/print-windows/src/job/steps.rs (package, text_lost); after P-A, which owns steps.rs too.
4. **P-B-print-broker** (P07, P16): crates/print-windows/src/confined/{mod.rs,stepped.rs,wire.rs}, crates/print-windows/src/bin/quorra-print/{confined.rs,main.rs}; beside 3170-C19.
5. **P-E-qt-print-loop** (P10, P11, P12, P15): crates/viewer-qt/cpp/window.cpp, crates/viewer-qt/src/host/printing.rs; after P-D, whose sentences it uses.
6. **P-F-placement** (P13): crates/print-job/src/sheet.rs, crates/viewer-host/src/printing.rs, and one sentence in each caller; last.

P-A and P-D share no file and can run beside each other, and P-B beside both. P-C and P-A both touch
`job/steps.rs`, so P-C follows P-A. P-E uses sentences P-D owns and follows it. P-F changes
an arrangement every route uses and comes last.

## Considered and not filed

- **3170-C07 stands**: a page that comes back only `converted` cancels a press job. Read again here;
  `PressPrint::drawn` is unchanged. So do C17, C18 and C19, and 3174-H05, H09, H10, H20, H21 and H22.
- **A soft mask's values passing through the page's transfer functions.** Refuted: the classification
  refuses that transfer for a masked mark, and the page is a raster.
- **A landscape page under `--paper=auto` asks for a custom size.** ADR 4870 point 3 decided it.
- **More copies than a job can carry.** GTK's press route clamps past 65 535 and Qt's sends one. No
  person meets it.
- **A page the spool cannot add is left out of a press job with a note.** The reasons it can fail for
  (a raster of the wrong shape, a sheet with no size) are met earlier and stop the job there.
- **Escape while a confined page is awaited** draws that one page before the job ends. Nothing is
  sent.
- **`JOB_STATUS_ERROR` ends the wait as a failure** though a person may yet clear the printer's
  fault. The report names the status, which is what was seen.

## What was read, and what was not

Read whole: `crates/print-job/src` and `crates/print-windows/src` (27 528 lines with their unit
tests), except the unit tests at the end of the larger files, which were skimmed, and
`quorra-print/install.rs`, read in part. In the hosts, whole: `viewer-host`'s `printing.rs`, `printing/`, `print_route.rs`,
`print_route/panel.rs`, `print_submission.rs` and `spool.rs`; `viewer-gtk`'s two `printing.rs`;
`viewer-qt`'s `host/printing.rs` and `runThePrintDialogue` in `cpp/window.cpp`; `viewer-ffi`'s
`printing.rs` and `abi/print_job.rs`; `viewer-ui`'s `printer.rs` and `quorra-confined/printing.rs`;
`viewer-confined`'s `printing.rs` and its decoder of a print page's answer; `viewer-core`'s `viewer/printing.rs` and `print_page`.

Not read: the integration tests, but for the places a finding names; the decoders of a display list
and its side tables; and `pdf_model::printed`, which review 2573 covers. The WinUI window has no
print path yet: its card shows the preview and says that no printer can be chosen. The commits since
2026-12-04 were not read as diffs: the files they left were read as they stand.

§14.11's marks and trapping, and §10.4 to §10.6 for a press, were checked only as far as the printing
crates decide them: page boundaries in the package, the output intent's profile, and transfer
functions on a press page. The conversions themselves are `pdf-model`'s and `pdf-colour`'s.

No measurement was made. P04 and P09 give sizes and counts worked out from the code, not times.
