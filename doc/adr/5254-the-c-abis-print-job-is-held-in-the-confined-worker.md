# 5254 — The C ABI's print job is held in the confined worker and driven a step at a time

> **Amended by ADR 10611**: each step may ask only what the table in `confined/policy.rs` gives it.
> **Amended by ADR 10613**: decision 5 stops where the queue has taken the job; that job is reported as sent.
> **Amended by ADR 10687**: a job that is delivered or stopped asks its worker nothing more.

Session 2631. Status: **accepted and built** (`print_windows::confined::stepped`,
`print_windows::job::carried`, `PrintJob::open_confined`, `quorra_print_job_open_in`,
`quorra_print_job_confinement`). RFC 0017 section 4.4's phase 4; `doc/todo/35`'s last printer item.
ADRs 5077, 5157, 5159, 5197, 5199, 5221, 5238.

## Context

`quorra-print` reads every document in `quorra-print-worker` on Windows (ADR 5199): the worker is
created suspended with win32k refused, in an `AppContainer` with no capability, under a restricted
token, held in a job object, and every call into the print system is its broker's. The C ABI's
job, `quorra_print_job_*`, still read the document in the caller's process. Principle 3 asks the
same of both: untrusted bytes are read where they can reach nothing.

The executable's protocol does not fit the C ABI as it stands. The executable sends the worker a
command line and waits for one report: the job runs whole. A C caller drives the job: it sets,
chooses, prepares, reads the losses and the question, answers, and delivers, and it reads the job
between every two of those calls.

## Decision

1. **The worker holds the whole job, and the broker drives it a step at a time.** A start with
   `steps: true` makes the worker open the document as `PrintJob::open_with` over its brokered
   print system and then take each step frame it is sent — `state`, `choose`, `prepare`,
   `answer`, `deliver`, `run` — answering each with a `state` frame, until the broker's end of the
   pipe closes. Each step's calls into the print system cross as they do for the executable: the
   dialog (ADR 5238) and the question are the broker's, so a C host's dialog and `TaskDialog`
   open in the host's process, as they did.
2. **The setters stay the broker's, and travel with every step.** The broker's `PrintJob` keeps its
   settings exactly as an in-process job does; each step frame carries them all, each by the word
   or number RFC 0017 section 4.2's option takes, and the worker's job takes them before the step.
   A setting changed between two steps is therefore read by the next step, as in-process.
3. **What a step leaves crosses back for the readers**: stage, status, report lines, losses,
   restrictions, the question, the stop, the spool's answer, the report object and the package. The
   package crosses once, with the first state that holds it. The readers are `PrintJob`'s own, so
   the C ABI and its header change by two entry points rather than forty.
4. **On Windows `quorra_print_job_open` is confined by default**, its worker looked for beside the
   host's program, as `quorra-print` looks beside itself (ADR 5199's default carried to the
   library). `quorra_print_job_open_in` names the worker's path, or, given null, reads the document
   in the caller's process. Off Windows the default reads in the caller's process, as the
   executable does there. `quorra_print_job_confinement` gives the line, layer by layer, or the
   sentence saying the document is read in this process.
5. **A worker that cannot start or that ends stops the job at status 3**, the reason the report's
   last line, and every later step answers that stop: the job has no worker after it.

## Consequences

- `tests/the_job_in_a_worker.rs` drives the same fixtures here and in the worker and holds every
  reader the C ABI reads to the same answer, package byte for byte, the question and its answer
  included; it runs on Linux and in CI's Windows job. The C program says where its jobs read the
  document, and CI's Windows job expects the default job's line to name a confined worker.
- A host ships `quorra-print-worker` (and `pdf-sandbox-worker`) beside its program, in a directory
  `quorra-print --install` has granted; CI's C program is built into the build directory for
  that reason. A host that does not finds its jobs stopped by name, never read unconfined in silence.
- Each step costs a frame each way and the settings' few hundred bytes; the package crosses once.
  The worker's start is ADR 5198's, paid at `quorra_print_job_open`.
