# 3433 — The mended Windows printing, read by somebody else

2026-12-27, `pdf-viewer-audit3433`, `round-3433` at `16d74051e`. A read-only audit; no code changed.

- **Subject.** Round 3415 (`31c728fa5`), with ADRs 10610 to 10616.
- **Result.** [Review 3433](../reviews/3433-the-mended-windows-printing-audit.md), `3433-C01` to `C09`: 0 high, 1 medium, 8 low.
- **It may land as it stands.** Review 3414's twelve findings are answered in the code.
- **C01.** The broker knows what the queue took, and believes a living worker that says otherwise.
- **C02 to C04.** A failed spool lost with its worker, a second question after the host's yes, and a cost ADR 10611 does not state.
- **C05, C06.** Two mends no test holds: the call that makes the time grow, and the call that ends a full printer name.
- **C07, C08.** `--install` stops at the first worker it cannot grant, and the WinUI archive has a worker and no install.
- **C09.** The C header's words on a worker that ends.
- **The processor time.** Microsoft's pages say what the code takes them to say of a limit raised while the process runs.
- **Question.** None; Q2926 was not used.
- **Not covered.** What the review lists as not read, and all that only a Windows machine can show.
- Five fix groups; no two share a source file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
