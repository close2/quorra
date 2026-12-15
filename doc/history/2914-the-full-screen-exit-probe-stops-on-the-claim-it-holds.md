# 2914 — The full-screen exit probe stops on the claim it holds

2026-12-15, `pdf-viewer-lane7`, branch `round-2914` on `main` `10489ad52`. ADR 7517; ADRs 7518 to 7524 and Q2415
are unused.

- **The failure** (CI run 49416564179 on `e945ffe4d`, job "window (WinUI 3)"): `/NonFullScreenPageMode /UseOutlines`
  was judged WRONG after Escape, although the log said `the pane is open on Contents`. That log has no presenter line
  after Escape. On the four green runs before it, `the presenter is Overlapped` follows the pane line.
- **Case (a), a race.** One chrome record writes the pane line, then the controls line (`ApplyChrome`), then the
  presenter line (`Present`, after `AppWindow.SetPresenter`). The step polled the log every second, stopped at the
  first pane line and killed the window, so a poll between the lines lost the line the verdict needs. The host and
  the expected state are right: Table 147's `/UseOutlines` "Document outline visible" is the pane open on Contents.
- **The fix**, in `.github/workflows/ci.yml` alone: `Read-Probe` can stop on a script block over the probe lines.
  The deck stops on `$left`, which is the verdict's own condition, and the verdict applies the same block to the
  final log. No sleep or deadline changed, and the other documents' stop lines are unchanged.
- **Proof here**: the step was extracted from the workflow and run under PowerShell 7.6 (`dotnet tool install
  PowerShell --version 7.6.0`, out of the tree) against a stand-in window that writes the host's lines with 2.5 s inside the record. The
  old step gave CI's `WRONG` line; the new step held all seven sentences. A stand-in that never leaves full screen
  is still WRONG, after the 120 s deadline.
- **Only CI proves**: after the merge, read the job "window (WinUI 3)", step "Run Table 147's placement, full screen
  and window controls in the published window": `works: /NonFullScreenPageMode /UseOutlines`, with the deck's log
  ending at `the presenter is Overlapped`.
- No crate, ledger row or owner audit file is touched. §12.2's row is unchanged.

**Gates.** `final.sh` (stamps equal at its start and end): workflow YAML parse 0, fmt 0, worker bins 0, Windows lint 0,
conf 100, failing only on this record (its placeholder, and a path outside the tree that it named). No crate is touched,
so the `-p` set is empty and clippy, nextest, audit-diff and rustdoc have nothing to run. The record was then
corrected, and conf alone was rerun on the final source: 0.
