# 11250 — An empty list is dimmed in its place, and Enter in a list goes to the page

Status: accepted, 2026-12-29. Session 3487. Builds points 1, 2, 3 and 5 of ADR [10758](10758-everything-about-the-document-stands-in-one-panel-at-the-left.md) for the lists there are. Clauses: ISO 32000-2 §7.7.2 (`/PageMode`), §12.3.3, §8.11.4.3. Code: `viewer_host::panel::{why_empty, RowAction::goes_there}`, `viewer-gtk`'s `pages::by_enter` and `dim_the_empty`, `viewer-qt`'s `MainWindow::enterInAList`, `viewer_ui::chrome::Step`. Tests: `crates/viewer-ui/tests/panel.rs`, the panel tests of the GTK windows, the Qt window's own check.

## Context

The six lists already stood in the wanted order (`viewer_host::Tab::ALL`), one key opened and shut the panel at the list last used, and `/PageMode` chose one. An empty list looked like any other until it was opened, and the keyboard could go into a list but not back out by choosing.

## Decision

1. **Dimmed, and still to be chosen.** The name of an empty list is grey and its tip says why, *No layers in this document.* The list can be turned to and says the same sentence. A list that could not be chosen would keep its reason from a finger and from the keyboard, which get no tip. The own-drawn window has no tips, so there the list says it.
2. **A list is judged by what the window has asked for already**, never asked in order to be judged. While the outline is still being read it is not empty but says *Reading the outline.* The pages of the own-drawn window are counted only when shown, and are not judged; the confined GTK window asks for its lists when the panel is opened, and judges them then.
3. ***No files in this document or on this page.*** The list holds the files the page in sight carries as well, so the shorter sentence would be untrue two pages on.
4. **The lists that do not exist yet are not shown as empty places.** A grey *Comments* would say that the document has none.
5. **A click acts and leaves the keyboard in the list. Enter does the same and, where the row leads to a place, gives the keyboard to the page.** On a layer Enter moves the switch and on a file it saves it; both stay in the list, since the page is not where one goes on.
6. **Opening the panel by its key leaves the keyboard on the page**, as before. In the own-drawn window, which has no other way in without a pointer, choosing a list by its name puts the keyboard there; the arrows, Home, End and the page keys walk it, Left and Right close and open, Space acts, Escape goes back.

## Not chosen

*Dimming the entries of the menu* Panel ▸ *too.* They open the list, and the list says why.
