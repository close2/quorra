# 6189 — `/HideMenubar` takes the command menus and leaves the levels

Session 2748. Status: **accepted and built** (`quorra-gtk`'s `Ui::commands`, `quorra-qt`'s
`applyChrome`, `viewer_host::restriction::NOT_THE_DOCUMENTS_TO_HIDE`).
Amended by ADR 11297: `quorra` has a tool bar, and `/HideToolbar` hides it.
Context: `doc/questions/A2234` (option 1); ADRs 1145, 4140, 6069; ISO 32000-2 §12.2, Table 147.

## Context

Table 147's `/HideMenubar` is "[a] flag specifying whether to hide the interactive PDF processor's
menu bar when the document is active". ADR 1145 kept the bar whole because it held nothing but the
reader's restriction levels. Since ADR 4140 both native bars open with the key table's command
menus, so ADR 6069 found the premise gone and put the choice to the owner as Q2234, who chose 1.

## Decision

1. **A document asking for `/HideMenubar` hides the command menus** in `quorra-gtk` (the
   `GtkPopoverMenuBar` the header bar packs first) and in `quorra-qt` (each command `QMenu`'s
   action on the bar). Every command stays on its key, because the key table is the window's
   controller and the menus only show it (ADR 4140).
2. **The levels' menus stay**, whatever a document asks: principle 3's "it shall always be possible
   to turn them off" protects those, not the commands. That is what is left of §12.2's departure,
   and `NOT_THE_DOCUMENTS_TO_HIDE` now says both halves: what was hidden and what was kept.
3. **Table 29's full screen still takes the whole bar** in `quorra-qt` and the titlebar in
   `quorra-gtk`: that is the reader's own slide show, not the document's request (ADR 1145).

## Consequences

- The cost Q2234 named: on a document asking, a command is reached by its key alone, and on a
  layout writing another script only by the keycode route ADR 4139 gave.
- Tested on a display: `viewer-gtk`'s `chrome_tests` under `xvfb-run -a`, and `viewer-qt`'s
  `menu_bar_shown`, a window built on Qt's offscreen platform.
- §12.2 stays `departed`, its note narrowed to the levels' menu and GTK's `/CenterWindow`.
