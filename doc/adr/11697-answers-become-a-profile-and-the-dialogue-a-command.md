# 11697 — Answers become a profile of the person's own, and the dialogue a command

Status: accepted and built. Session 3559. Carries out what point 4 of ADR 11053 says of a profile, and its point 5.
Code: `crates/viewer-host/src/archiving/own.rs`, `crates/viewer-host/src/archiving/steps.rs`, `crates/pdf-archive-convert/src/facts.rs`.

## Decision

**A tick in the third step keeps the answers**, and the profile is written when the archive is saved, and not before. It is the profile that was chosen with the answers
in it, called after it: `as-shown-with-answers`, and with a number where that name is taken. What it says of itself is that it holds answers, since its first sentence may
not be true any more.

**It lies in `archive-profiles` beside the person's settings** and is offered in the second step after those of `--archive-profiles`. The folder is read when profiles are
offered or a conversion starts; a launch reads nothing. No file is written over, and the same answers a second time are the same file. The bounds are those of an
operator's folder.

**_Copy as a command_ puts one line on the clipboard** that writes the same bytes beside the document: `--profile` for a profile this program ships, `--config` for a
file. Where there are answers their profile is kept for it, and the row says so before it is pressed: a line that names no file could not hold them. A test runs the line
in a shell and holds its file against the dialogue's.

**A name is one word of the line.** It stands in quotation marks where it holds more than letters, digits and a few signs. No line is made of a name with a control
character, on which a terminal acts as it is pasted, nor on Windows of one with a sign that is read within quotation marks.

**A password is never in the line.** The program asks for it where it is run.

**A press that a profile names relative to itself is named from the root** in the kept one, which lies elsewhere.

## Not chosen

- *A name to type*: one more question at the moment of saving. The file can be renamed, and its name is a line in it.
- *The answers as switches of the line*: the command line has one place for them already, which is the file.
