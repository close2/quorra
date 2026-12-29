# 11240 — What a person chose is kept, in one small file

Status: accepted, 2026-12-29. Builds [10754](10754-a-setting-is-what-people-differ-in-and-it-is-kept.md) points 3 and 5 and
[10988](10988-settings-are-kept-and-a-company-can-fix-some.md) points 1 and 5, and keeps the form of the tools for
[11127](11127-the-tools-come-in-two-forms-large-with-words-or-small-in-a-row.md) and
[11204](11204-the-ribbon-crosses-the-c-interface-and-stands-first-on-windows.md). Not built here: the dialogue's six pages, the
company's file. Context: `doc/questions/A2948`, `CLAUDE.md` principle 2's one exception. Code: `crates/viewer-host/src/kept_settings.rs` and its
directory, `crates/viewer-ui/src/window_size.rs`.

## The question

A window forgot everything a person chose. What is kept, where, how is it written so that nothing is lost, and what may it cost a launch?

## Decision

1. **One text file**, `settings.txt`, one `name = value` a line and `#` before a remark. The names are the command line's words without their
   dashes, so there is one vocabulary: `window-size`, `tools`, `page-layout`, the ten acts (`links`, `scripts`, …) and `restrictions.<operation>`.
   **Nothing about a document can be in it**: the names are a closed list and every value is a number, or a word of a closed list. A test writes
   every value of every name and reads the file for anything else.
2. **Place.** `quorra` in `$XDG_CONFIG_HOME`, or in the home directory's `.config` where that is unset; `%LOCALAPPDATA%\quorra` on Windows, since a window's size belongs to one machine and
   does not roam; the person's *Application Support* on macOS.
3. **It holds what the person changed.** A value put back to what this window is delivered with takes its line out, so that a later delivery's better
   value reaches everybody who never chose. A word typed on the command line is for that start and is not kept.
4. **Order**: the command line, then the file, then as delivered. A document's own arrangement of its pages stands before the person's (ADR 11241).
5. **Read once, before page one**, at most 4096 bytes in one open. A longer file, a link, a directory, a pipe and a closed file each have their own
   sentence, and the window opens as delivered. A file this program did not read it does not write over either: the change holds in the window, and
   the window says why it is forgotten afterwards. A line that is not understood costs itself alone, stays as it stands through every later write,
   and is told once with the window's other notes.
6. **Written whole beside itself and put in place in one step**, with the bytes on the disk before the name moves: a power cut leaves the old file
   or the new one. The write holds a lock and changes only its own line in what is there *now*, so two windows that changed two things both keep
   them; of two that changed one thing the later stands. A lock another program holds is waited for half a second and then said.
7. **At once, not at the end.** A level, the form of the tools and the layout are written as they are chosen, on the window's own thread. That costs
   one flush to the disk under a menu the person has just closed; a write at the end would lose it all with a crash. The size is written when the
   window closes.
8. **The size is kept only where the person made it.** The size a window comes up with, one the window manager gave it before page one, and one a
   document asked for (Table 147's `/FitWindow`) are nobody's choice. A maximised or full-screen window has the screen's size: the toolkit windows
   keep the size beneath it, and the window this program draws itself keeps none then. All windows share one size; a kept size is held to the
   screen there is now.
9. **`--as-delivered`** reads and writes none, for a report of a fault and for a machine that is not one's own. **`--settings`** prints each value and
   where it is from.
10. **The confined windows** read it in the host, before the worker starts. The worker never sees the file, its place or its text; it gets the same
    commands a typed word gives it. A kept `scripts` level does not reach a confined window, which pins it off (ADR 1616).
11. **The C interface** keeps nothing yet, so its settings handle takes `--page-layout=`, which is a command, and none of the other words of this file:
    a word that was taken and changed nothing would be a promise.

## What a document may ask of this machine is kept too

ADR 10754 names "a level the person has changed" among the few early values. The acts are levels in the same menu, under the same heading in the
settings' map (*What a Document May Do*), and ADR 10988 point 3 lets a company fix the same ones. Keeping half of one menu would be a trap: the
person would see *Links: Open* forgotten and *Copy: Ask* kept. All of them hold what page one may do (a link in an open action, a script), so they are
read with the rest.

## What is left out

**The page colours.** No window can show a page in other colours yet (ADR 10979 is not built beneath), so there is no value to keep. A name that does
nothing would be a promise; the line comes with the colours.

The three entries of the old dialogue (the name on comments, the memory for pictures, the language typed in) wait for the new one: page one does not
need them, and they are read after it.

## What it costs

`launch_path` counts it: reading a file in which every setting is changed, as the difference from a start that finds none (`settings_kinstructions`).
The band and what it was read from are in `doc/checks/launch-path.toml`; beside the opening of that table's five-page document it is about a fiftieth.
