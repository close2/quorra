# 5238 — The print dialog is the broker's, and its answer is carried into the worker

> **Amended by ADR 10611**: the broker remembers what the dialog answered, and holds the worker to it.

Session 2629. Status: **accepted and built** (`Brokered::choose`, the broker's `choose` call,
`wire::request_to`/`request_from`/`answer_to`/`answer_from`, `Options::confined`). RFC 0017
sections 4.3 and 4.4; `doc/todo/35`'s printer item 1; supersedes ADR 5199's decision 3. ADRs 4541,
4974, 5077, 5157.

## Context

ADR 5199 made the confined worker the default on Windows but read `--choose` in this process, said,
because the dialog is win32k's and the worker has win32k refused from its creation (ADR 5157):
`PrintDlgExW` needs a window, and the worker can make none. `--choose --confined` was status 9. So
every interactive print — the one a person starts by hand — read its document unconfined.

The worker already puts every other call into the print system to the broker (ADR 5077), and the
dialog is one more: its request (the printer, the seed, the tray's ticket, the pages and the ranges
to offer) is built from what the job read, and its answer (the printer, the `DEVMODE`'s bytes and
members, the reader's ranges, the queue's resolutions) is plain data the job then takes whole
(ADR 4541).

## Decision

1. **The worker never opens a window; the broker opens the dialog.** `Brokered::choose` puts a
   `choose` call carrying the request, and the broker answers it with its own print system's
   `choose` — `PrintDlgExW` on its hidden owner window — and the answer, cancelled or the choice.
   An error is carried as every call's is. The job's steps are unchanged: they ask their
   `PrintSystem` for the dialog, and in the worker that system is the broker.
2. **The page count is the worker's reading.** The broker never reads the document, so it cannot
   check the count; it holds the request to the dialog's own bounds instead: at least one page, at
   most `MAX_RANGES` ranges, each from page 1, none backwards and none past the count. A request
   outside them does not read, and the broker ends the job before a dialog opens. A worker that
   lies about the count can offer a person page numbers the document has not got, which the
   person sees and the job's range check then refuses; nothing of the broker's depends on it.
3. **The tray's ticket is markup the worker wrote**, as a spool's ticket already is (ADR 5077):
   the broker hands it to the driver's conversion (ADR 4974) as it hands a spool's to the queue.
4. **`--choose` is confined as any job is.** `Options::confined` no longer exempts it, `--choose
   --confined` is a job, and on Windows only `--unconfined` reads in this process; the report's
   in-process line says so.
5. **No CI step opens the dialog.** On the runner the dialog would open (the `print-windows` job's
   own comment, which runs `--route=ipp` in its place) and wait for an answer no one gives; the call is tested in one process over real pipes
   (`confined::tests`), on every system, and the job through the worker by `confined_worker.rs`.

## Consequences

- A print a person starts by hand reads its document under the worker's job object, win32k
  refusal, restricted token and AppContainer, as a silent one does.
- The dialog's answer crosses the pipe as JSON, the `DEVMODE` as numbers, as a spool's already does:
  a few kilobytes once a job.
