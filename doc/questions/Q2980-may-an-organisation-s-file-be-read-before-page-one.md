# Q2980 — May an organisation's file of settings be read before page one?

Source: round 3504, ADR 11348.
Status: **open** — answered when `A2980-may-an-organisation-s-file-be-read-before-page-one.md` exists beside this file.
The work goes on without it, built as recommended.

## The situation

The principles allow one file of settings before page one: yours, with five things in it. An organisation's file, which you agreed to, says what a document may ask of
the machine: open a link, send a form, run a script. That has to stand before a document is opened, so the program looks for this file first.

Most machines have none. There it costs one question to the system. Where there is one, it is of a few lines, and the counted start stays inside its limits with it.

## The question

**May the program read this second file before page one, where a machine has it?** Recommended: yes, and the principle then says "one file of the person's and one of
their organisation's". If no, it is read right after page one, and a document could ask for a moment what the organisation has forbidden; such a request would have to wait.
