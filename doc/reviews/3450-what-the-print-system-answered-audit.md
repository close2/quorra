# Review 3450 — What the print system answered, read by somebody else

2026-12-27. A read-only audit of round 3435 (`54eac3054`), worked in `pdf-viewer-audit3450`. Nothing was built or run, and no Windows
machine was asked. The findings rest on the code read, and each names the test a fix round writes first.

Findings: [findings.json](3450-what-the-print-system-answered-audit/findings.json). **0 high, 2 medium, 6 low.**

**It may be gated as it stands.** No honest job was found that `Policy::settled` or `take_state` refuses, and no order of steps that sends
a second copy. Neither medium is a step back: both need a worker that a document has taken over, and both were there before.

| id | severity | what | group |
|---|---|---|---|
| 3450-C01 | medium | After the spool the broker waits for ever for a worker that says nothing | G1 |
| 3450-C02 | medium | A report is taken with lines beside the true one that say the opposite, and with the worker's own confinement line | G1 |
| 3450-C03 | low | A job the queue says failed is said to "print twice" if printed again, where its worker was lost | G1 |
| 3450-C04 | low | "Read in this process" is said of a job whose worker did not start, and of one whose worker was ended | G2 |
| 3450-C05 | low | A step out of order makes a delivered job a stopped one with status 2 | G2 |
| 3450-C06 | low | The bytes sent are the worker's word, though ADR 10687 says the broker's | G1 |
| 3450-C07 | low | No test has an honest, living worker with a job refused, failed or still queued | G2 |
| 3450-C08 | low | A comment and the commit's message are out of date about `LOCALAPPDATA` | G1 |

One lane is best for both groups: C01 and C06 add rows to the test file that G2 owns.

## The brief's questions

1. **Does an honest report always hold the spool's line?** By reading, yes. The broker does not word its own answer: it reads back the JSON it
   sends the worker (`spooled_from`, `error_from`) and calls the same two functions on it. So a Windows of another language, a long name, a
   line break or a quotation mark comes out the same on both sides, and lines are compared as elements of an array, never by splitting text.
   Each file has a policy of its own. The printer is the one the call named, which `record.printer` holds too, under `--choose` as well.
   A `--wait` is compared to the millisecond, and only whole seconds up to a day come from the command line. A stepped job's settings are sent
   with each step, and the package's length is held to the budget of the first. **The orders**: dead before the spool, status 3 and nothing
   sent; inside it or after it, the queue's word; after a yes, no second question; after a no, nothing. What is left is C01, C03 and C05.
2. **What a worker taken over can still make a person believe.** Status 0 for 1, a page left out, a question left out: ADRs 10687 and 10688
   say so. That it can add lines, write the confinement line and wait in silence, neither says (C02, C01).
3. **`DEVMODE`.** `from_dialog` reads only inside its `Vec`. A block that states more than it holds, or less than 220 bytes, is refused; a
   driver's extra bytes are kept and what lies past them is cut. After it the length is `dmSize + dmDriverExtra`, at least 220 and at most
   131 070, so the aligned copy, the `&DEVMODEW` made of it and what a driver reads by its address are inside the buffer. Nothing filed.
4. **`--install` and `icacls`.** Read and execute, on each named worker file and not on its folder, to `ALL APPLICATION PACKAGES`. A grant to
   the print's own container alone would be less, but the workers have several containers, and Program Files gives the same grant. The SID and
   the quotation marks are right in both `cmd` and PowerShell. Where other people can write to the folder they can replace the program itself,
   and the grant gives them no more. Nothing filed.
5. **`LOCALAPPDATA`.** It names a folder of the person's, and so the account's name. Nothing in this tree reads it but the start itself, and the container has no
   right to the folder. It does not matter beyond what ADR 10690's cost says. That Windows puts the container's folder in its place is said as
   a fact in `windows.rs` and as a report in the ADR; nothing here rests on it.
6. **`confinement()`.** Confirmed and wider: C04. The mend is `job/mod.rs` alone.
7. **Tests.** C06's null and C07's arm can be taken out with every test green. `settled`'s two checks of `stage` and `stopped` where a job was
   sent are held by no case of their own. The others go red with their fix out, by reading.

## The draft's doubts

1. **The comparison of sentences**: sound by reading, for the reason under question 1. C07 is the test it lacks on Linux.
2. **ADR 10690's evidence**: a red run and a green one that differ by this alone are enough for the need. `build (Windows)` was not seen.
3. **What a worker can leave out**: said in the ADRs. What it can add is not: C02.
4. **The false confinement line**: C04.

## What only CI can show

CI run 52178903092 is on this very commit. When this was written its `print-windows` and `build (Windows)` jobs were queued, so no log of
either was read. **The clerk should see `print-windows` green before the train lands**, by these: "The confined worker's tests" (the first
time this version of `the_job_in_a_worker` runs on Windows); "Print the fixtures to PDF and read them back" and "Print a job from C", without "its report is
not whole" anywhere, which is doubt 1 on a real queue; `processor-time-grown: held`; the second `--install`.

## Tried and not filed

- A report past the wire's 16 MiB of header: after the spool it is said as sent, status 1. Before it, a stepped job with some ten thousand
  losses stops in the worker and not in the process. That is older than this change, and nobody has met it.
- A worker that writes its states ahead of the steps: each is checked against the step it is read for, and one that claims a job is refused.
- A wait too long for the wire from a C caller: refused before anything is sent, status 3.
- The words of the question are the worker's. ADR 10611 says so.

## What the rounds beside it must know

- **3416** (`viewer-ffi`, `quorra.h`): C04 needs nothing there. If C05 is mended, a delivered job keeps its exit status after a step out of
  order, and the header's words on QUORRA_PRINT_USAGE can say so. The header should name `"incomplete"`, as the draft of 3435 says.
- **3443** (`viewer-host/src/print_route/`): nothing. It does not use `print-windows`' job.

## Read and not read

Read whole: `confined/policy.rs`, `stepped.rs`, `time.rs`, `job/carried.rs`, `job/report.rs`, `wait.rs`, `abi/dialog.rs`, `abi/confine.rs`, `bin/quorra-print/`
`confined.rs`, `install.rs`, `run.rs`, `worker.rs`, `tests/the_job_in_a_worker.rs`, ADRs 10610, 10613, 10614, 10687 to 10690, review 3433.
Read in part: `job/mod.rs` (355-1100), `confined/mod.rs` (340-1307), `confined/wire.rs` (40-560), `job/steps.rs` (60-135, 545-640, 1700-2080), `devmode.rs`
(1-430), `main.rs` from 60, `abi/mod.rs` (384-537), `abi/gdi.rs` (300-398), `abi/status.rs` from 60, `windows-sandbox/src/windows.rs` (60-110, 690-1340), `ci.yml`
(1130-1185, 1385-1400, 1745-1830), `viewer-ffi`'s `print_job.rs` (60-150) and `printing.rs` (1-60), `quorra.h` (2960-3025), and the rest of the change as
its diff.
Not read: `confined/band.rs`, `abi/ask.rs`, `job/arrange.rs`, `settings.rs`, `system.rs`, `print-job`, the rest of `steps.rs`, and the page work of `spool`
beyond its order of calls.
