# Which tool gets a face, and where

By round 3462, 2026-12-28. The menus themselves are round 3458's to order; *Document* stands here for the heading that will hold work on the whole document.
Beside each: the command line that does the same.

**One rule.** A tool gets its place inside the viewer, on the document that is open; no tool becomes a program with a window of its own. PDFsam shows the price of
the other way: eight tools, a page for each, and nowhere a page of the document. What needs many files gets a list in the same window.

| Task | In the window | On the command line | ADR |
|---|---|---|---|
| Order, turn, delete, take in pages | the Pages panel, widened to a grid | `pages` | 10822, 10823, 11060 |
| Combine files | *Document > Combine…*, files dropped on the grid | `merge`, `--fields` | 10967, 11058 |
| Split | *Document > Split…*, cuts between the pages, the files to come at the side | `split` | 11057, 11059 |
| Make smaller | *Document > Make smaller…*, shares first, sizes measured | `optimize --what`, `--images` | 11056 |
| Archive | *Document > Make an archive copy…*, three steps | `archive --profile`, `--config` | 11053, 11054 |
| Check | *Document > Check…* | `check` | 10970, 11055 |
| Password | *File > Save a copy with a password…* | `protect` | 10974, 11063 |
| Details | *File > Details…*, each line a field | `details` | 11062 |
| Repair | a line on top of a damaged document | `repair` | 11065 |
| Take out words | *Edit > Black Out…* marks, *Take Out What Is Marked…* writes the new file | `redact` | 10954, 11410, 11451 |
| As a folder | *Document > Open as a folder* | `mount` | 11070, 11071 |
| Earlier states | *Document > Earlier states…* | `states` | 11071 |
| Print several | *File > Print several…* | `quorra print` | 11067 to 11069 |
| Booklet, poster | the print dialogue | `--booklet`, `--poster` | 11061 |
| The same to other files | foot of each dialogue | several files, a folder | 10969, 11051, 11052 |
| From the file manager | one entry with a small menu | `--window` | 11072, 11073 |
| Pictures, text | *Save pages as pictures…*, *Save the text as…* | `render`, `images`, `text` | 10964, 10963, 11075 |

## What every dialogue has

1. **The result before the change.** Files to be made are listed, sizes are measured, pages that will look different are shown (11054, 11056, 11057).
2. **The loss in a sentence** with a number and a way to the page: *6 fields of second.pdf are now called second.…*. The clause stands in the report.
3. **A stop**, always, that leaves nothing half written.
4. **At its foot**: *Keep these settings…*, *Copy as a command*, *Do the same to other files…* (11050, 10969).
5. **A new file beside the old**, never over it.

The dialogues are one description from which each window builds its own widgets, as the archive chooser is today (`crates/viewer-host/src/archiving.rs:223`).
The confined window draws no dialogues and keeps the options at its start.

## What gets no face

`quorra-draw` (a measuring tool), `quorra-retrieve` (for programs), `--remedy-sites` and departures from the standard (an operator's), `--in-process`,
descriptors, spool limits. Each stays in the help of its verb.

## Systems

| | Linux | Windows | macOS |
|---|---|---|---|
| Grid, dialogues | GTK, Qt, plain window | WinUI | plain window |
| Print without a window | 11069 | there | 11069 |
| Open as a folder | there; KDE's address besides | there, a system feature to turn on once | not studied |
| Small pictures, preview | desktop's own way | two libraries | an extension |
| Timer for a folder | systemd | Task Scheduler | launch agent |
