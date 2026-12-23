# 3205 — The press's route prints within a budget, sends what was chosen and tells the truth about the job

2026-12-23, `pdf-viewer-lane4`, branch `round-3205`, on 7a3534cb2. ADRs 9677 to 9684; Q2706 unused. Reviews 3170 and 3200,
from a draft read beforehand, and the owner's `doc/questions/A2697`. No job went to a printer.

- **3170-C07** (ADR 9677): a page converted into its press is a page that drew; one the spool cannot take ends the job.
- **3200-P04** (ADR 9678): two drawn pages wait at most, counted. The finished spool is bounded too, at 2 GiB: a hundred pages
  at 600 dots an inch are about 200 MiB of text and 6.4 GiB of photographs, measured on a page of each.
- **3200-P14** (ADR 9680): the job states its paper, its tray and that nothing is scaled, or goes through the dialogue.
- **3170-C17, C18** (ADRs 9681, 9682): a stop during the submission cancels the job at the printer, a lost answer is said to be
  one, and what a printer changed is named.
- **3200-P10, P11, P12, P15** (ADRs 9680, 9683, 9684): Qt's loop reads every answer, ends at the first page not printed and
  says what the printer keeps; its even or odd pages and pages a sheet are refused by name; both routes print in one order.
- **A2697** (ADR 9679): a print start below its band is said and holds; no band moved.
- **Added to the draft**: a landscape page is turned to its paper in the spool, by `/Rotate`. RFC 8011's
  `orientation-requested` is one word for a whole job, and that section leaves it to formats that do not state their own
  orientation. `quorra` and `quorra-confined` ask before they send a job that can state no paper. A job to a file is
  spoken of as a file, in Qt and GTK. The spool's budget. A test of Qt's private key against the installed Qt.
- **Changed in the draft**: a window that closes during a submission no longer cancels the job unsaid; "the pages before it"
  became the pages the print system was given. Nothing was dropped.
- **The draft** compiled with no compiler error; clippy had seven lints, the first pass ending 135 s after the start.
- **Tests first**: 27 faults put back one at a time, each turning its tests red, 30 tests in all.
- **Seen working** under Xvfb: `quorra-qt` printing four pages reversed to a PDF, which reads 4, 3, 2, 1; the same to
  `/dev/full`, ending "page 2 was not written; /dev/full is not the whole job"; `quorra-gtk` printing to a file.
- **Not seen**: a real CUPS queue's answer to any of this, and the Qt dialogue's tray on one.
- **For the next round here**: `Panel::held` takes the pages' sizes; `Spool::finish` writes the page objects;
  `cpp/print_options.h` holds Qt's key.
- **Left, in the queue** as 3205-S01 to S06.
- Ledger: §12.2 and §14.11.5, code, tests and notes; no status moved.

**Gates.** Exit 0: fmt, clippy, bins, windows, nextest (1926 of 1926, the audit expecting no failure), doc and fuzz check, over
`print-windows`, `viewer-host` and the seven crates that use them. engine exits 101:
`a_som_expression_in_a_string_is_read_within_its_bounds` fails every time, in `pdf-script`, which this round does not
touch. Conformance exits 100, 575 of 577: `evidence`, on round 3239's record and review, and the teaching stamps, of whose 95 files
one is changed here, `window.cpp`, and only in its print loop, which no stamped stage describes; none was stamped. No
walk was run. `records` ran alone after this paragraph and exited 0.
