# 10011 — The C interface attaches a file to the document it was chosen for

Status: accepted. Session 3280. Review 3278's L02. Extends ADRs 8430 and 9993. Clauses: ISO 32000-2 §7.11.4, §12.5.6.15. Code:
`quorra_window_document_shown`, `quorra_window_attach_chosen_for`, `Sitting::number`, `hosts/windows/Quorra.App/MainWindow.xaml.cs`.

## Context

`quorra_window_attach_chosen` takes a path and attaches it to the document in front. The Windows application awaits its file picker, and
the window goes on meanwhile: a tab can be turned to, or a file opened in this one's place. The file then went into that document.

## Decision

**The caller asks which file is in front as its chooser opens, and gives the number back with the path.** The number is the window's own
for one file's stay in it, so it tells two files that stood in one tab apart, which a document's name does not. Where another file is in
front, the chosen one is attached to neither and the window says so.

The first call stays for a caller whose chooser stops everything else. New functions, so `QUORRA_ABI_VERSION` did not move.
