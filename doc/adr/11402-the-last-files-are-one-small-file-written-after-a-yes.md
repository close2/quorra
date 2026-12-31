# 11402 — The last files are one small file, written after a yes and after page one

Status: accepted, 2026-12-30. Builds ADR 10978 points 1, 3 and 4 in the Qt, GTK and own-drawn windows. The pictures: ADR [11536](11536-the-last-files-each-with-a-small-picture-of-its-first-page.md).
Code: `viewer_host::remembered`, `viewer_host::native_window::remembering`, `viewer_host::kept_settings`.

## Decision

1. **One file, `files.txt`, in the program's directory of the system's state directory**, beside the lists of what was not saved (ADR 11291). A line for each document: the page, the day and hour, a sum over the two strings of the
   file's identifier, the window it was open in, and its path. At most 50 documents and 256 KiB; the oldest goes first. It is written whole under another name and put in place, under a lock, and what another window wrote meanwhile is
   read before it, so that several windows lose nothing of each other's. Only its owner can read it.
2. **A document is known by its path, and by the sum where the path is new and the old one is gone**: a renamed file keeps its page. A file without an identifier is known by its path alone.
3. **A broken or huge file is an empty list**, said once on the terminal; one wrong line costs that line.
4. **Nothing of it before page one.** The viewer is answered for a page before a toolkit has put it up, so the list waits for the first frame itself, `first_frame_shown`, and not for the answer. Reading and writing are on a thread of
   their own. The drive's step `files_after_page_one` runs each window under `strace` and is red where the list or its directory is named before the line that says the first frame is up.
5. **The question stands on the line above the page**, *Remember the files you open, and the page you stopped at in each?*, with *Remember* and *Do Not Remember*. It is put once in a window, and in the next one again until it is answered; hiding the line answers nothing. Before the yes there is neither a
   file nor a directory. The yes takes in what is open.
6. **The answer is the setting `remember-files = ask | on | off`** in the file of settings that is read after page one (ADR 11288), so that a dialogue over the settings shows it as it shows the others. *Remember Files* in the File menu is
   the same switch. Turning it off stops the writing and leaves what is there for *Forget All Files*, which removes the file itself.
7. ***Open Recent…* is a dialogue and not a menu that grows**: the one list dialogue (ADR 11375), with name, time and folder for each, *Open* and *Forget This File*. A menu made at each opening would be built three times and could not hold the second button.
   A file that is gone is dimmed, and can be forgotten.
8. **Not remembered**: what came out of another file, an earlier state, a file as somebody signed it. A document with a password is remembered by name and page like any other; nothing of its content is in the list.

## The windows that are not here

- **The confined windows** dim the entries with their reason: their protocol hands over neither the identifier nor a list.
- **Behind the C interface** the question, the switch, the offer, *Reopen Closed Tab*, *Open What Was Open Last Time* and the forgetting work without a call of their own. *Open Recent…* has its own calls ([11442](11442-the-last-files-cross-the-c-interface-as-a-list-with-a-second-button.md)), and so has the window without a document ([11443](11443-behind-the-c-interface-the-window-without-a-document-opens-in-place.md)).

## Not chosen

*A database*: fifty lines need none. *The list in the file of settings*: that one is read before page one. *Asking at the start*: a person who was never there cannot know yet what for.
