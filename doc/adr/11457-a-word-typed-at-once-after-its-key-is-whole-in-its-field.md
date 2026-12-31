# 11457 — A word typed at once after its key is whole in its field

Status: accepted. Session 3522.
Code: `crates/viewer-gtk/src/host/find.rs`, `crates/viewer-gtk/src/host/command_list.rs`, `crates/viewer-gtk/src/host/tools.rs`,
`crates/viewer-gtk/src/confined.rs`, `crates/viewer-qt/cpp/early_keys.h`, `crates/viewer-qt/cpp/early_keys.cpp`,
`crates/viewer-ui/src/bin/quorra/find.rs`.

## The fault

A person types Ctrl and F, a word and Enter without looking up. The drive's `errand-find-key` missed now and then, and the window was at
fault, in more places than that errand shows. Each was made plain by stopping the window, typing, and letting it go on: every key then
waits in its queue at once, as on a busy machine.

- **GTK, Enter searched for an older word.** `GtkSearchEntry` tells of a change 150 ms after the last key, and Enter does not wait. The
  field held "quince" and the search was for "quin".
- **GTK, the keyboard came to the find bar late**: from the idle queue, and to an entry not on the screen before the next frame of the
  bar's slide. GTK throws away a key for such an entry.
- **GTK, Ctrl and F with the bar already open moved no keyboard.** The word went to the page as shortcuts.
- **GTK, the page's field marked its number from the idle queue**, so a second digit took the place of the first.
- **GTK and Qt, the list of commands is a window of its own.** Until the desktop has moved the keyboard there, the keys come to the window
  beneath, which a modal window makes deaf.
- **Qt, the page's field and the list of commands were asked for from the event loop**, behind the keys that already waited.
- **The own window lost no key**, but Ctrl and F in an open bar put the new word behind the old one.

## Decision

**The keyboard moves inside the key's own handler wherever the toolkit allows it, and where it does not, the keys that come early are kept
in their order and given to the field.**

- The find bar is on the screen at once: it slides in no time. The words in it are read again when a search is asked for, by whatever key.
- Ctrl and F always comes back to the bar, with the old word marked in GTK as in Qt. The own window has no marked words, and empties the bar.
- In GTK the list of commands hands each key it gets before it is the active window to its field.
- In Qt an `EarlyKeys` stands from the chord until the field has the keyboard.

## What it costs

- The find bar no longer slides into view. The page is laid out once instead of at every step of the slide.
- The search reads the entry's words, which are normally those it has.

## Rejected

- **A slower drive.** The drive types more slowly than people do.
- **Taking `changed` in place of `search-changed`.** The pause saves a look through the page at every letter; only Enter has to be exact.
- **A transition of no kind for the bar.** `GtkRevealer` then gives the closed bar its whole row. The drive's pictures showed it.
