# 3377 — What the confined worker costs a window is counted

2026-12-26, `pdf-viewer-audit3377`, `round-3377` at `19858092e`. A reading-and-fixing round, the third of the way to a window that reads
every file in the sandbox. ADRs 10426 to 10429.

- **What crosses is counted on the wire** ([ADR 10426](../adr/10426-what-crosses-to-a-confined-worker-is-counted-on-the-wire.md)): waits,
  frames and bytes, always, in a few additions a frame.
- **The worker is counted as a second program that runs its loop** ([ADR 10427](../adr/10427-the-confined-worker-is-counted-as-a-second-program.md)),
  because callgrind and the confinement exclude each other. The shipped worker has no way out of its confinement.
- **The gate is `viewer-ui --test confined_path`** ([ADR 10428](../adr/10428-what-a-window-asks-its-worker-is-held-gesture-by-gesture.md)),
  over the launch gate's documents and a form in a file of 300 MiB that the gate writes. Its bands come from three equal runs.
- **The clocks are printed and have no band** ([ADR 10429](../adr/10429-the-confined-windows-clocks-are-printed-and-not-yet-judged.md)).
- **The gate found a defect on its first run.** A page the reader turns back onto is dropped by the host as it is taken in. The worker then
  names it as the page last sent, and the host refuses the answer. This round changes no shipped program, so the mend is a patch of its own.
- **A field save sends its update and not the file.** The plan had it the other way; ADR 10158 had changed it.
- **Callgrind was asked for every thread and wrote one.** The threads beside the serving one read as nothing until the counting child let its
  worker end.
- **Question.** None. Q2873 and ADRs 10430 to 10433 are unused.

**Gates.** None of the build round's gates ran: a reading-and-fixing round has the shared check slot only. There, with the mend: `viewer-ui
--test confined_path` 7 documents, 0 failures; red with a question more in each exchange, with every page sent whole each time, and with a
copy of each answer kept on the host. Without the mend it is red on two documents, and so is the mend's own test. `confined-transport --lib` 29
passed; `conformance --test bounded`, `batch`, `state_sections`, `sandbox_gates` and `variables` passed.
