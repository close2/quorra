# Review 3414 — The Windows printing, hardened by another agent

2026-12-27. A read-only audit of five commits on `land-print` (`faa4f9285` to `655774bad`), worked in `pdf-viewer-audit3414`. Nothing
was built or run, and no Windows machine was asked: the findings rest on the code read, and each names the test a fix round writes first.

Findings: [findings.json](3414-windows-printing-hardened-audit/findings.json). **2 high, 5 medium, 5 low.**

**It may not go in as it stands.** C01 and C02 harm programs that do not print and must be mended first. C04 and C06 change what an
honest user gets and should go with them. The rest of the patch is sound and worth having.

| id | severity | what | group |
|---|---|---|---|
| 3414-C01 | high | Five minutes of processor time end every confined worker on Windows, not the print worker alone | G1 |
| 3414-C02 | high | `--install` grants the print worker alone, so the viewer's other workers get no AppContainer | G2 |
| 3414-C03 | medium | A long honest print is ended by the same limit, and the message speaks of memory | G1 |
| 3414-C04 | medium | A printer connected in the dialog is refused after the person chose it | G3 |
| 3414-C05 | medium | A taken-over worker may print after a cancel or a no, and to any installed queue | G3 |
| 3414-C06 | medium | One backwards pair now drops the whole `/PrintPageRange`, against ADR 9441 | G4 |
| 3414-C07 | medium | A job already in the queue is still reported as "not read" (3200-P16) | G3 |
| 3414-C08 | low | A driver's `DEVMODE` with a full name field stops every `--choose` print | G5 |
| 3414-C09 | low | A printer set after `prepare` ends the confined job alone | G3 |
| 3414-C10 | low | A thread Windows will not make is a panic in the host | G5 |
| 3414-C11 | low | Tests that pass without their fix, and comments and a todo left false | G6 |
| 3414-C12 | low | `--route=gdi` without `--raster` no longer writes its JSON report | G2 |

## The two that must be mended first

**3414-C01.** The limit is a constant in the crate that starts all Windows workers. The confined window's page worker, the decoder, a
film, a script, an archiving conversion and a PDF shown as a folder all run in that job object. Each is ended once it has used 300
seconds of processor time in its life, on all threads together. The time must be a value the starter gives, and only the print broker
gives one.

**3414-C02.** ADR 5197 made the grant on the folder, for the files there and those a later unpacking brings, and ADR 5309 rests
the other workers' containers on it. The new `--install` grants one file. The others then start without the container, with files and
network open, while the shipped README says they have it. CI grants its own build folder by `icacls`, so CI stays green.

## What stands in group 11

- **3200-P07**: mended for the most part. Names are checked against the installed queues, one job is sent, none in a dry run. C05 is the rest.
- **3200-P16**: not mended (C07).
- **3188-S2** and **3212-R01**: untouched. No commit changes `arrange.rs` or the GTK or Qt hosts.

## The brief's questions

- **Every layer or nothing.** The container was already required (ADR 5197). The other layers are asked at creation, so a
  worker that starts has them on every Windows that has AppContainers. No ordinary machine was found that is newly refused. A folder
  granted by an earlier version still passes. The job-object arm never fires: `installed()` reports the ceiling asked for.
- **The worker's file, environment and directory.** The worker decodes in itself (ADR 5289) and loads system libraries. No use of a
  variable or of the working directory was found in what it runs that the new block breaks; `HOME` is read for fonts off Windows.
- **`DOCUMENT_LIMIT`** is the old 2 GiB, now asked before the file is read.
- **Shared printers.** A queue the user is connected to is in the list and prints. An unconnected UNC name was refused before too.
- **`CHECKPNGFORMAT` answered no**: the job asks first and sends uncompressed strips, as before.
- **The honest paths** through the policy agree with it: silent, several copies, dry run, the C interface step by step, the dialog
  cancelled. The dialog opens once a job in-process too, so a second opening is not a new refusal. C04 and C09 are the two exceptions.
- **Table 147.** An odd count drops the entry, by the clause. A pair past the end is ended at the last page. For a
  backwards pair the clause says nothing; ADR 9441 leaves out the pair. Where no page is left the job prints every page and says so, which is a choice.
- **Threads and calls.** The scoped threads borrow only what outlives the join. `GetModuleHandleExW` takes an address and leaves the
  count alone, as its flags say. `ResetDCW` now starts each sheet from the job's own `DEVMODE`, which is what `read_papers`
  already asked. A driver that hangs still hangs the caller, as before; `trays` now waits with it, but takes `&self` on one job.
  `Drop` ends the process before it waits. Unsafe code stays in `abi/` and `windows-sandbox`.
- **The prediction** is right by reading for several pages a sheet, a landscape sheet and a scaled page: the reader takes only a scale
  and a place, and refuses any turn. Each value is escaped once.
- **The command line.** `--` is new and was a usage error. `--collate=yes` and `--route=gdi` without `--raster` were refused before too;
  the second no longer writes a JSON report (C12). No other script that works today was found to stop.
- **Answering the screen's frame without drawing** is sound: the print reads its pages by `Query::PrintPage`.

## Decisions that need an ADR

1. **A confined print's broker holds the worker to what the person asked.** The broker keeps the state of the job (dialog, question, one
   spool, the printer, the dialog's `DEVMODE`) and ends a worker that steps outside it. A queue chosen in the dialog needs no list.
2. **The print worker has a budget of processor time, stated by its starter.** No other worker gets one, and reaching it is said by
   name. The number is chosen from a measured 600 dpi page and grows with the job or can be set.
3. **`--install` grants each shipped worker by name.** This amends ADR 5197 and keeps ADR 5309 true: no other file in the folder is
   opened to containers. A later unpacking then needs `--install` again, and the refusal says so.
4. **A print worker without every layer does not run.** ADR 5159 said a missing layer in the report; the broker now ends the worker instead.
   The viewer's workers keep starting without a container, and say it.
5. **A worker is given a small environment and the system's directory.** It inherits none of the starter's variables. This holds for every Windows
   worker, so the decision belongs to `windows-sandbox`.
6. **A document range that names no page prints every page, and says it.** Table 147 defines no such case, so this is a choice. ADR 9441
   stands for a backwards pair.

## What only Windows can show

For CI's `print-windows` job or a person, after `quorra-print --install`:

- `cargo test --release -p print-windows --test confined_worker --test the_job_in_a_worker`, and `-p pdf-sandbox --test confinement_windows`.
- `target\release\examples\confinement_probe.exe`: the layers, with the new environment and directory.
- `icacls pdf-sandbox-worker.exe` in a newly unpacked folder after `--install` (C02).
- `quorra-print --raster --route gdi --dpi 600 --printer "Microsoft Print to PDF" long.pdf` over 300 pages (C03).
- `quorra-print --choose file.pdf`, and in the dialog connect a shared printer not used before (C04); then a queue name of over 31 characters (C08).
- A document of portrait and landscape pages with `--raster --route gdi --paper=auto`: `ResetDCW` between sheets.
- `quorra_print_job_run` from a window's own thread (a single-threaded apartment): the spool and `quorra_print_job_trays`.

## Read and not read

Read whole: the five diffs, `confined/stepped.rs`, `abi/gdi.rs` from line 60, `bin/quorra-print/confined.rs`, `unsafe_position.rs`, `pdf-sandbox/src/windows_start.rs`
to line 240. Read in part, the changed functions and those around them: `confined/mod.rs`, `job/mod.rs`, `job/steps.rs`, `abi/mod.rs`, `abi/dialog.rs`,
`windows-sandbox/src/windows.rs` (200-260, 640-870), `options.rs`, `main.rs`, `worker.rs`, `xgc.rs`, `xps/read.rs`, ADRs 5077, 5078, 5157, 5159, 5197,
5199, 5221, 5238, 5254, 5289, 5309, 9441, 9672 (the longer ones in their first part).

ADRs 4711 and 4745 were read in their decisions: 4745 is untouched, 4711 is met but for C12.

Not read: `confined/wire.rs`, `abi/status.rs`, `abi/ask.rs`, `print-job/src/gdi.rs` but for its reader's diff and the
spool count, the C header's own words on the print job, and `NOTICE`. No figure was measured.
