# 9684 — A Qt print job ends at the first page that is not printed, and says what the printer keeps

Status: accepted. Review 3200 findings P10 and P15. Supersedes ADR 4045's sentence "the print job was sent, but …";
applies ADR 8269 to `quorra-qt`.

## Context

A page that could not be drawn left a blank sheet in the middle of a Qt job, and the job was sent without it. A page the
print system did not take was not noticed at all: `newPage`, `QPainter::end` and the printer's state were not read, and
the job was said to be sent. A cancel read between two pages aborted the job and was also said to be sent.

`QPrinter::abort` was called for a stopped job as if it took the job back. On Linux it does not. In the installed Qt 6.8.2
the CUPS engine's `abort` returns false and does nothing, and ending the painter then hands the spool to `cupsPrintFile`.
Both were read in the disassembly of `libcupsprintersupport.so`; no job was printed to see it.

## Decision

1. The job ends at the first page that does not draw or that the print system does not take, and at a cancel. The first
   of these is the reason its last word gives.
2. The painter is begun, and each further sheet asked for, only when there is a drawn page to put on it. A job whose first
   page does not draw has opened nothing, and no job leaves an empty sheet behind.
3. `abort`'s answer is read. Where it is true, or nothing was painted, the last word ends "nothing was sent to the
   printer". Where it is false, it says how many pages print unless the job is cancelled in its queue.
4. A job written to a file is spoken of as a file, by its name, in the Qt window and the GTK one: written whole, given so many pages of the job, or given
   none. No sentence about it names a printer or a queue.

## Alternatives

- **Every page drawn before the first is painted.** It would keep decision 3's second case from happening for a page that
  does not draw. It costs every page drawn twice, or all of them held, which is ADR 9678's fault again.
- **Making Qt's hand-over fail**, by removing its temporary file before the painter ends. It rests on the engine's
  internals, and on changing the process's environment while other threads read it.

## Consequences

On Linux, a job that ends at its seventh page still prints six, and says so. Qt also drops `cupsPrintFile`'s own answer, so
a queue that refuses a finished spool is still reported as sent; Qt offers no way to ask.
