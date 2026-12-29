# 3451 — A print worker that falls silent does not hold the person

A job that is in the printer's queue is reported within a minute, whatever the process that read the document does, and the print system's own answer is the last word of the report.

2026-12-28, `pdf-viewer-lane3`, branch `round-3451b`, on review 3450. All eight findings held; each was mended with a test, except the half of C08 that is a commit's message. Seven
of the mends were taken out one after another, and each time the tests named for them went red.

- **C01**, ADR 10730: after the print system's answer the worker has one minute for its report, for reads and for writes, and is then ended. It may ask nothing more of the
  broker after its job was put. That closes a way the review did not name: a question put to the person after the job was sent.
- **C02**, ADR 10731: the broker writes the document's line, the confinement's and, last, the print system's answer. The escape of control characters on a terminal was there already
  (ADR 10413).
- **C03, C04, C06**, ADR 10732: a job that failed in its queue is not said to print twice; a job keeps the line of what confined its reading; the broker counts the bytes.
- **C05**, ADR 10733: a delivered job refuses a step out of order and stays delivered.
- **C07**: a test holds an honest worker to its report where the printer refused the job, where the person cancelled it in the queue, and where it still waits there.
- **C08**: the comment on `Confined::start` names `LOCALAPPDATA` and ADR 10690.
- **As the attacker**: a worker that answers a byte at a time, one that dies in the middle of its report, one that stops in the middle and stays, one that reads nothing, and a job
  cancelled in the queue. All are tests.
- **Left.** Before the print system has answered, a silent worker still holds the program (ADR 10730 says why). Ending `quorra-print` by hand under `--wait` leaves the job in the
  queue and says nothing of it, because the report is written at the end. The rule of ADR 10711 for `crates/print-windows/src/job/arrange.rs` was not begun: the broker has to ask the
  driver for the strips a printer cannot mark before the pages are arranged, which is a change of the frames between the two processes.

Stages 3 and 5 of [`doc/teaching/how-text-is-selected-and-copied.md`](../teaching/how-text-is-selected-and-copied.md) name `quorra.h`; both were re-read, nothing in them had to change, and they
are stamped.

**Gates.** On Linux, each under its memory bound: format, exit 0; clippy on `print-windows` and `viewer-ffi` with every target, exit 0; the Windows lint, exit 0; the tests of the
two crates, 441 passed, exit 0; the documentation of `print-windows`, exit 0; conformance whole, 610 passed and 2 red, exit 100, which were `records` for want of this paragraph and the
two stamps above. Both were run again afterwards, exit 0. No walk was run and no test on Windows.
