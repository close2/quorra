# 10070 — An embedded file too large to keep is converted again to the same end

Status: accepted, 2026-12-24; built in `pdf-archive-convert` `decisions.rs`, `derived.rs`. Corrects ADR 10062 point 3 and its Cost.
Context: review 3292, finding C07. Test: `decisions.rs`
(`a_file_too_large_to_keep_is_converted_to_the_same_end_every_time`).

## The question

ADR 10062 says that an embedded PDF is converted once however often its document is decided, and that a conversion is let ask for at
most 448 decisions. Both hold only while the converted files come to 64 MiB. A file past that was converted again each time, out of
the same count. The trials that look for fonts come first and the conversion that writes the file last, so the last had
least: an embedded file that kept its pictures in a trial could lose them, and with them the document, when it was written.

## The ways considered

- **Keep every converted file.** The memory is then the document's to choose.
- **Keep a count back for the last conversion**, as the document's own is. The last could still differ from the trial that chose it.
- **Give each conversion of a file what the first had.** Then all of them agree, and what is left is to bound the work.

## Decision

1. **A file converted again is let ask for as many decisions as it took the first time**, neither more nor fewer: it is refused one
   where it was refused one before. It comes to the same file, whatever was converted between.
2. **Those decisions are counted by themselves.** Once 96 of them were taken in trials, the document is tried no further, and the
   conversion that writes the file has 96 of its own before it stops at the decisions it cannot do without.

## What bounds a conversion now

The document's 96. The embedded files' 352 for the first conversion of each. And past 64 MiB of converted files twice 96, with what the
decision that passes each count still takes, and one conversion of each such file for every decision of the document no conversion
does without. Beside each stands the one decision every file has in any case, so the number of files is part of it too:
448 is what is let be asked for, and not a bound on what is done.

## Cost

A document with more than 64 MiB of converted attachments and many fonts to redraw may keep some of them as they are, where it is
tried less often. The report says that the conversions were spent, as it does for any document.

**What embedded PDFs cost, as measured on 2026-12-24** at PDF/A-2b under `at-least-a-scan`, on a loaded machine. Of the 4485
documents held, 35 embed a PDF, and the one with the most embeds five (`digitally_signed_3D_Portfolio.pdf`): 38 seconds, 2
decisions of its own, 5 of its files and no file converted twice. A generated one that embeds 64, each of which needs a
picture: 69 seconds, 2 decisions, 316 of its files and none converted twice. The converted files kept came to 4.9 MB and 1.4 MB.
