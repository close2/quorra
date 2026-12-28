# Review 3433 — The mended Windows printing, read by somebody else

2026-12-27. A read-only audit of round 3415 (`31c728fa5`), worked in `pdf-viewer-audit3433` at `16d74051e`. Nothing was built or run,
and no Windows machine was asked. The findings rest on the code read, and each names the test a fix round writes first.

Findings: [findings.json](3433-the-mended-windows-printing-audit/findings.json). **0 high, 1 medium, 8 low.**

**It may be gated and landed as it stands.** The twelve findings of review 3414 are answered in the code. No order of steps was found
that prints twice, or that prints after a cancel or a no. C01 is a hole in the new rule and not a step back.

| id | severity | what | group |
|---|---|---|---|
| 3433-C01 | medium | A living worker's report is believed over what the queue answered | G1 |
| 3433-C02 | low | A spool that fails while its worker dies is reported as a document not read | G1 |
| 3433-C03 | low | After the host's yes, `Run` lets the worker put a second question | G1 |
| 3433-C04 | low | ADR 10611 does not say that a question may never be put; the job's name is not held | G1 |
| 3433-C05 | low | No test holds the call that makes the budget grow, and the probe claims what it does not show | G2 |
| 3433-C06 | low | No test holds the call that ends a full printer name | G3 |
| 3433-C07 | low | `--install` stops at the first worker it cannot grant, before the print's own | G4 |
| 3433-C08 | low | The WinUI archive ships a worker and no way to grant it | G4 |
| 3433-C09 | low | The C header still says that a worker's end is always status 3 | G5 |

## The brief's questions

- **The processor time.** Microsoft's pages on `JOBOBJECT_BASIC_LIMIT_INFORMATION` and `SetInformationJobObject` say that the limit is of
  user time per process, that the system checks it from time to time against all the time the process has used, that the flag sets it
  for each process now active and each later one, and that in nested jobs the strictest limit holds. They tell a caller to
  change a limit by setting the record again, which `limited` does with every limit in it. So a raised limit counts from the
  process's start, as the code takes it. Kernel time is not counted, and ADR 10610 says user time.
- **When an honest job is ended.** Where opening the document takes 600 s of user time, or the pages together take more than their sum. A
  job of over 500 A4 pages at 600 dpi reaches the day. An outer job's stricter limit would end it too, and is then said as an exit
  code with the memory's figures. **Overflow**: none found. The pixels are clamped before the product, the sum saturates and is cut
  at a day, and a day or a week in ticks fits an `i64`.
- **The table.** C01, C03 and C04 are what was found. The levels still come from the host's settings, at one place.
- **A job the queue took.** Dead before the spool: status 3, nothing sent. Inside it: C02, or sent. After it, or by a broken rule or a
  frame that does not read: status 1, or the queue's own under `--wait`. The broker's own death leaves the job in the queue and no
  report, which nothing here can mend.
- **The grant.** A file of a listed name put there by somebody else gains only that containers may read and run it, and whoever can
  write there can replace the program itself. Deleting the folder removes the grants; the containers' profiles stay, as before.
- **`DEVMODE`.** `end_names` writes only inside the block's copy, on this side of the pipe. A driver that states more than it gave is cut to
  the buffer and then refused by `whole`; one that states less is refused. No new `unsafe` block reads past a length it was given.
- **Threads.** The three starts answer an error, and the borrowed values outlive the join. A worker whose words nobody reads is ended by `Drop`.
- **`/PrintPageRange`.** Table 147: "The array shall contain an even number of integers to be interpreted in pairs, with each pair
  specifying the first and last pages in a sub-range of pages to be printed. The first page of the PDF file shall be denoted by 1."
  An odd count states nothing. A pair past the end gives no page, and one that runs over it ends at the last. A backwards pair
  is a choice, and ADR 10615 and the ledger's §12.2 row call it one. The quotations in that row about this entry are the clause's words.
- **CI.** The `ungranted` step, the regular expression over the SDDL, the packaging check and the new worker in `bins` read as right. A copied
  file does not bring its grant with it, so the step does test `--install`. A list checked out with CRLF is read right in both places.
- **Tests.** C05 and C06 are the two mends no test holds. The others would go red with their fix taken out, by reading.

## Tried and not filed

- A GDI stream larger than its counted spool: a strip's record in the spool is larger than in the stream, so only a job of white
  sheets under a budget of some bytes meets it.
- A page too large for an `f32` once scaled is a frame that does not read, status 3. It does not print in the process either.
- A backwards pair is dropped with no word in the report. ADR 10615 states that cost.

## What the rounds beside it must know

- **3416** (`pdf-sandbox`, `viewer-confined`, and the header): `windows_sandbox::start` takes `Ceilings` where it took a number, and a worker of the
  viewer's gives `processor_time: None`. A new worker program goes into `shipped-workers.txt` and the Windows `bins`, or a conformance test
  fails. C09's two comments in `quorra.h` are best changed there.
- **3421, 3422** (`pdf-model`): only `page_range` in `viewer_preferences.rs` changed. The ledger's §12.2 row changed too.

## Read and not read

Read whole: `confined/policy.rs`, `time.rs`, `stepped.rs`, `tests.rs`, `mod.rs` from line 28, `job/mod.rs` from 30, `job/report.rs`, `abi/dialog.rs`, `abi/mod.rs`
from 60, `bin/quorra-print/` `confined.rs`, `install.rs`, `run.rs`, `main.rs` from 60, `tests/the_job_in_a_worker.rs` from 60, ADRs 10610 to 10616, review 3414.
Read in part: `windows-sandbox/src/windows.rs` (1-1100, 1292-1340), `job/steps.rs` (1-1150, 1320-1420, 1430-1760, `deliver`, `conclude`), `job/carried.rs` (1-420,
573-596), `print-job/src/gdi.rs` (its writer), the two probes, `ci.yml` (836-905, 1115-1410, 1425-1530, 1580-1900), and the rest of the change as its diff.
Not read: `confined/wire.rs` but for the spool's answer, `abi/gdi.rs` but for the spool, `abi/status.rs` past its head, `abi/ask.rs`, `confined/band.rs`,
`print-job/src/xps`, and `quorra-transform-worker`'s own Windows build.
