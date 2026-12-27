# 3414 — The Windows printing, hardened by another agent, read by somebody else

2026-12-27, `pdf-viewer-audit3414`, `land-print` at `655774bad`. A read-only audit; no code changed.

- **Subject.** Five commits, `faa4f9285` to `655774bad`: an audit of the Windows printing by another agent, with its fixes.
- **Result.** [Review 3414](../reviews/3414-windows-printing-hardened-audit.md), `3414-C01` to `C12`: 2 high, 5 medium, 5 low.
  It may not go in as it stands.
- **C01.** The new limit of five minutes of processor time ends every confined worker on Windows, not the print worker alone.
- **C02.** `--install` grants the print worker alone, and the viewer's other workers lose their AppContainer in a new folder.
- **C03.** A long honest print is ended by the same limit, and its message speaks of memory.
- **C04, C05.** A printer connected in the dialog is refused, and a taken-over worker may print after a cancel or a no.
- **C06.** One backwards pair drops the whole `/PrintPageRange`, against ADR 9441; Table 147 says nothing of such a pair.
- **C07.** 3200-P16 stands. 3200-P07 is mended but for C05. 3188-S2 and 3212-R01 are untouched.
- **C08 to C12.** A driver's full name field, a printer set late, a thread that is not made, tests and comments that do not hold,
  and a JSON report no longer written.
- **Decisions.** Six need an ADR; the review gives a title and its sentences for each.
- **Question.** None. Q2909 was not used.
- **Not covered.** What the review lists as not read, and all that only a Windows machine can show, listed there as commands.
- Six fix groups. G3 and G4 are apart; G2 and G3 both touch `print-windows`, in different files.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
