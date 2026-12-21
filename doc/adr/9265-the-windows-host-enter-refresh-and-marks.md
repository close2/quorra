# 9265 — The Windows host: Enter answers the typed cards, the refresh is the window's monitor's, and each marks handle is freed before the next

Session 3133. Status: **accepted, built, compiled off Windows only** (`hosts/windows/Quorra.App`'s
`Dialogs.cs`, `DisplayRefresh.cs`, `MainWindow.xaml.cs`, `QuorraWindow.cs`). Context: ADR 2510; review
2396, I05, I06, I07.

## The decision

- **I05.** The password card and a script's `app.response` card make the primary button the default,
  so Enter sends what was typed; the QUESTION card keeps Close, where declining is the safe answer.
- **I06.** `DisplayRefresh.Millihertz(window)` asks `MonitorFromWindow` (nearest) for the window's
  monitor, `GetMonitorInfoW` for its device name and `EnumDisplaySettingsW` for the current mode's
  frequency, in place of the primary display's `GetDeviceCaps`. 0 and 1 still mean no rate.
- **I07.** `Marks` reads and frees the selection's quads, then the highlight's, each through
  `Shapes`, before any later check can throw; `Shapes` checks the status inside its `try`, so a
  handle answered beside a refusal is freed too (`quorra_quads_free` takes null).

## What was not done

`ssh win-build` refused this account (its host key is not in `known_hosts`, and accepting an unknown
key is not this round's to do), so nothing ran on Windows: `tools/dotnet-check.sh` compiled both
projects against the real SDK references and ran `Quorra.Chrome.Tests`. The review's probe for I05
and its two-monitor measurement for I06 are owed to the Windows CI job and a person at the notebook.
