# 11347 — What page one does not need lies in a second file, and every open window hears a change

Status: accepted, 2026-12-30. Widens point 3 of [11288](11288-where-a-save-goes-is-asked-once.md); builds "seen at once" of
[10754](10754-a-setting-is-what-people-differ-in-and-it-is-kept.md) point 4. Code: `viewer_host::kept_settings::{Keeper, watch}`.

## The question

The dialogue sets a dozen things page one does without. Where do they lie, and how does another open window, which is another process, come to have them?

## Decision

1. **`settings-more.txt` holds everything page one does without**: where a save goes, the note about earlier text, the name on comments, the two languages,
   the folders of trust, what an issuer's silence means, the memory, and the substitute for letters without a typeface. The file of ADR 11240 holds what it held.
   The second is read once page one is up, or when a save or the dialogue comes sooner.
2. **The substitute for a missing typeface is among them although it can change page one.** It is off as delivered, `CLAUDE.md` names the five things the first file may
   hold, and this is none of them. A person who turned it on sees page one drawn, and drawn again where it had such words.
3. **It is not called `settings-saving.txt` any more.** No release had that name. A file of it is left alone and its two lines are asked anew.
4. **A window hears of a change by the file.** Once page one is up, a thread of its own waits on the folder (`inotify`; Qt has its own watcher) and wakes the
   window's loop, which reads both files again and takes in what differs. Nothing is asked on a clock. Where the system will not watch, the window says so once
   and has the change at its next start.
5. **What was typed at a window's start, and what was chosen in it and could not be kept, stays that window's.** A change made elsewhere does not take it away.
6. **Whom to believe is read again beside the window** in the toolkit and drawn windows, as a fetch of the lists does it: a folder of certificates can be large.

## Not chosen

*A message from window to window*: a protocol, for what the file already says. *Looking at the file each time a window comes to the front*: two windows side by side
would differ until one is touched.
