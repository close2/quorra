# 11274 — An empty list says why across the C interface

Status: accepted, 2026-12-29. Session 3490. Brings ADR [11250](11250-an-empty-list-is-dimmed-and-enter-goes-to-the-page.md) to the Windows window.
Code: `quorra_window_panel_empty`, `hosts/windows/Quorra.App/Panels.cs`. Test: `tools/check-winui-window.ps1`.

## Decision

1. **One call answers why a list is empty**, or that it is not, or is not known to be yet while the outline is still read. The sentence is `viewer_host::panel`'s, so the four windows say the same.
2. **In WinUI the list's name is drawn paler and can still be chosen.** An entry that is switched off shows no tip and takes no keyboard, so nobody would learn why. The sentence is its tip, its help for a screen reader, and what stands in the list's own room.
3. **Whether a row leads to a place is read from its action**, which already crosses: `QUORRA_ROW_ACTIVATE`, and every row of *Pages*. A second call would be a second answer.
4. **Enter gives the page the keyboard and a click does not.** WinUI has one event for both, so the window remembers which key is down when it comes.
5. **A row is named for a screen reader by its words**, a page as *Page iv*. A document that states no labels (ISO 32000-2 §12.4.2) has its pages' numbers there. WinUI read the row's place in the list, counted from nought.
