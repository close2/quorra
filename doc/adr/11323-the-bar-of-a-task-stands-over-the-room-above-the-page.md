# 11323 — The bar of a task stands over the room above the page, on Windows too

Status: accepted, 2026-12-30. Gives the Windows window ADR [11296](11296-a-tasks-bar-lies-over-the-page-until-the-page-moves-anyway.md). Code: `quorra_window_bar_measured`, `viewer_host::native_window`,
`hosts/windows/Quorra.App/Tools.cs`.

## Decision

1. **The caller says how tall its bar is, as it does of the line for messages**, and the library answers how far down the page's area begins, as it already did. Whether the page moves is `viewer-host`'s: it stands
   still when a bar comes or goes, and the bar gets a row of its own when the page is moved anyway.
2. **The bar is over the page and the line for messages beneath the bar**, in one place of the window. Both take their room from the one answer.
3. **A caller that never says a height has its bar beside the page's area**, and nothing changes for it.
4. **The six tasks are the table's**, and F6 stops at the bar.
