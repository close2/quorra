# Q2558 — Which gesture attaches a file in `quorra`, and may the confined instrument drop its device across its waits?

Source: round 3058; ADRs 8662 and 8663; findings 2473-W04 and 2473-W10; `crates/viewer-host/src/menu.rs`, `crates/viewer-ui/examples/confined_against_in_process.rs`.
Status: **open** — answered when `A2558-which-gesture-attaches-a-file-in-quorra-and-may-the-confined-instrument-drop-its-device-across-its-waits.md` exists beside this file.

## What the round found

**1. `quorra` cannot attach or remove a file.** ADR 4147 put §7.11.4's three file commands (attach to the document, attach to a page,
remove one) in both toolkit windows' Edit menus. `quorra` has no menu, ADR 4141 refuses to add a `viewer_host::Key` for a setting
because `viewer-ui` would need a translation for it, and `viewer-ui` has no file chooser. So no input of the default window reaches
`Edit::Attach` or `Edit::Detach`, and unlike Preferences (`viewer_host::preferences::IN_WORDS_ONLY`, printed by `WindowAct::Preferences`)
nothing says so, because the sentence would itself need a gesture to be printed by.

**2. The confined instrument holds the card through waits that do not draw.** `confined_against_in_process`'s confined child keeps
its device from bring-up to drop (ADR 2675), through two 200 ms waits for the worker's preparation, the second worker's spawn and
`rest_until_read`'s 2 ms polls: about half a second of hold per child. A device dropped across a wait comes back cold, so the next
draw, the one a figure times, would carry a pipeline build the figure is not about.

## What the tree does meanwhile

1. `menu.rs`'s module comment states that `quorra` reaches none of the three commands. Nothing in the window says it.
2. The example's module comment states the hold and its reason. The figures are as they were.

## The ask

1. Which gesture should `quorra` give them: a chord (a new `Key` row, a translation in `viewer-ui`, and a typed-path line for the file,
   as the window's other typed lines are) or only a sentence naming where the toolkit windows offer it? **Recommended: the chord plus the
   typed-path line**, so that the three commands exist in all three windows; the sentence alone would say the gap without closing it.
2. May the instrument bring up a second device after each wait and warm it with one untimed draw, so that the card is held only while
   drawing? **Recommended: yes**, for the owner's rule (use the device, hold it briefly) outranks a half second of instrument wall time,
   provided the warm-up draw is untimed and the figures are compared against one run of the present instrument first.
