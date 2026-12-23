# 3224 — A form control shows the value the document holds

2026-12-22, `pdf-viewer-lane5`, branch `round-3224`, on 5317707a8. ADRs 9749 to 9754 (9755 and 9756 unused); no question.
Reviews 3206, 3212 and 3215: twelve findings, from a draft read beforehand.

- **3215-A01, 3206-W22** (ADR 9749): GTK's drop-downs and lists follow the field after they are built.
- **3215-A02, 3206-W21** (ADR 9749): Qt's drop-down of a field with no value shows no option, and its first can be chosen.
  GTK had the same fault: its drop-down cannot show "none", so an empty row stands above the options until one is chosen.
- **3215-A06, 3206-W23** (ADR 9750): what a control was made from is compared in `viewer-host/src/form/built.rs`, once for
  every host, and only the control whose options, flags or limit changed is made again, the keyboard staying in it.
- **3206-W24, W25** (ADR 9751): Qt's multi-line control keeps its caret, commits when left, and gives up on Escape.
- **3212-R02, R03** (ADR 9752): fields are left, so committed, before the window changes document, whoever asks for the
  change; an embedded file shown in place is a new sitting with controls of its own.
- **3215-A13, A15** (ADR 9753): the Windows comb is bounded; `/MaxLen 0` is a limit and crosses the C ABI as one.
- **Found on the walk and fixed** (ADR 9754): in the GTK window a page's picture lay over its controls and took their clicks.
- **The draft** compiled with no error. Changed: the GTK empty row; commits run before the swap, where the draft queued them
  in each host after it; a control does not commit when its own list opens. Nothing dropped.
- **Tests first**: with the fixes mutated out, 23 tests failed, each new one among them; two more were shown red alone, and
  the Windows text limits by their own mutation. One in `viewer-host` is of a function the old code did not have.
- **Seen working**: both windows under Xvfb, typing, choosing, changing tab, Escape. **Windows**: the app built with the
  real XAML compiler and `Quorra.Chrome.Tests` passed on the notebook; its window was not run, there being no desktop.
- **For the next round here**: `controls::signature`, Qt's `Placement::key` and C#'s `Length` are gone; `stale` returns
  `Remake`; C++ `makeControl` is split out of `rebuildControls`; new `NativeWindow::leave_the_fields`,
  `Arrivals::next_takes_the_front`, `Owed::Controls(Vec<bool>)` and `quorra_owed_control_remade`.
- **Left, in the queue** as 3224-S01 to S08.
- Ledger: §12.7.5.3 and §12.7.5.4, notes; no status moved. Teaching: Stage 2 of the form walk corrected, not stamped.

**Gates.** Exit 0: fmt, clippy, bins, windows, doc, programs, fuzz check and `dotnet-check`, over the four window crates and
their reverse dependencies. nextest exits 100, 1758 of 1759: `page_one_s_marks_are_drawn_on_the_graphics_device` waited two
minutes for the card, which another user's program held for ten; alone on the free card it passed in one second. The audit
expects no failure and none was one of its tests. Conformance exits 100: a name in the form walk was misspelt, was corrected
after the run, and conformance again has 576 of 577, the teaching stamps alone, stale on the base too. `turn_path` 0 (12
witnesses, none outside) and `launch_path` 0 (49 figures, none outside), as on the base in round 3225. `records` ran alone
after this paragraph and exited 0.
