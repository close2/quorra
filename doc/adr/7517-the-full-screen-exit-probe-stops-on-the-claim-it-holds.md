# 7517 — The full-screen exit probe stops on the claim it holds

Session 2914. Status: **accepted**, built in `.github/workflows/ci.yml`, job "window (WinUI 3)", step "Run Table 147's
placement, full screen and window controls in the published window" (`Read-Probe`'s `$until`, the deck's `$left`).
Context: ADRs 2436 (the probe word), 2446 (a claim held at the line the window says last); ISO 32000-2 Table 29
(`/PageMode /FullScreen`) and Table 147 (`/NonFullScreenPageMode`). The host is unchanged.

## What failed, and why it was a race

CI run 49416564179 (`e945ffe4d`) failed the step with `WRONG: /NonFullScreenPageMode /UseOutlines ... -- after Escape:
probe: the pane is open on Contents`. The verdict needs two lines after the Escape line: the pane open on Contents
and a presenter that is not `FullScreen`. The window's log on that run ended at the pane line and the controls line;
on every green run before it (`662c479a7`, `136f6aa2b`, `5e638b473`, `c0f3a43f0`), `probe: the presenter is
Overlapped` follows them.

The host writes all three from one chrome record, one after another: `MainWindow.Act` runs `ApplyChrome` (the
pane line, then the controls line) and then `Present`, which calls `AppWindow.SetPresenter` before writing the
presenter line. The step read the log once a second and stopped as soon as it held a line matching `^probe: the pane
is open on `, then killed the window. A read that fell between the pane line and the presenter line, while
`SetPresenter` was still running, killed the window before it wrote the presenter line. A clock decided the claim,
not the window. The pane line itself was right: Table 147's `/UseOutlines`, "Document outline visible", is this
host's navigation pane open on Contents, as ADR 2436 states.

## The decision

`Read-Probe`'s `$until` may be a script block over the probe lines read so far. The deck passes the verdict's own
condition, `$left`: after the Escape line, the pane is open on Contents and some presenter line is not `FullScreen`.
The verdict is that same block applied to the final log. The window is therefore never stopped before the claim can
hold, and a window that never leaves full screen is still read until the step's 120 s deadline and then judged
WRONG. No sleep and no deadline changed. The other documents' stop lines are unchanged, because each claim made on
them is held at the line the read stops on (ADR 2446).

## Proof here, and what only CI proves

The step's script was extracted from the workflow and run under PowerShell 7.6 on Linux. A stand-in for
`Quorra.App.exe` wrote the host's lines in the host's order, with 2.5 s between the pane line and the presenter line.
The old step gave CI's exact `WRONG` line; the new step held all seven sentences. A stand-in that never leaves full
screen was judged WRONG after the deadline. Only the WinUI 3 job on Windows proves that the real window does the same.
