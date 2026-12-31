# 11488 — The window without a document comes back, and its list is searched, mended and stopped

Status: accepted, 2026-12-31. Builds what ADR 11405 left of ADR 10760 points 2, 3 and 5.
Code: `viewer_host::start`, and `start` in `viewer-gtk`, `viewer-qt` and `quorra`.

## Decision

1. **Closing the last tab of a window that was begun without a document leads back to where it began.** One that was opened with a file goes with it, as ADR 10760
   has it, and so does every window that is closed as a window. The program starts again in its own place with the words of the beginning, as on the way in (ADR
   11405). What tells the two apart is a word this program writes on its own command line between what was typed and what was chosen, `--chosen`: a variable
   of the environment would be inherited by every program this one starts, and a file would be one more thing written.
2. ***Do Not Remember Files*** stands beneath the list, and is the switch of ADR 11402. What was remembered before is no longer shown, and stays until *Forget All
   Files*, which therefore stands as long as anything is kept. Where an organisation has settled it (ADR 11347) the button is not there.
3. ***Look for It…*** stands with a file that is gone. It asks for the file from the nearest folder that is still there, and what is found is known again by its sum,
   with its page (ADR 11402). Nothing is searched for by the program: that would read a person's folders.
4. **A list of more than eight has a line to search in**, over names and folders, every word of it, in any letters. Enter in it opens nothing, and Escape empties it.
5. **The own-drawn window has one line for both**: what begins as a place is a place, and any other word searches the list. A file that is gone puts the folder
   into that line. What the card says is published to an assistive technology, the name typed as an entry.

## What is left

The pictures (ADR 10760 point 1, ADR 11405 point 4) and the confined windows, which remember nothing yet.
