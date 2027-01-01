# 11585 — What a smaller file came to is told in lines

Status: accepted and built. Session 3543. Says for ADR 11056 how a window learns what the command line prints.
Clauses: none.

## Context

The window's process reads no document, so everything *Make Smaller…* shows comes from `quorra-transform-worker`, which runs the command line. That one prints sentences for people, or JSON. `viewer-host` has no reader of JSON,
and a reader of sentences would break with the next better sentence.

## Decision

**`optimize --report=facts` prints one fact on a line**, its parts parted by tabs: the file's size, each share, its largest with their page, the rest, that a page may be heavy, each heavy page with what drawing it gives or why it stays,
each page whose numbers stay, and with which loss a size was reached or came nearest. `pdf_transform::smaller::facts::Fact` writes the lines and reads them, in one file with a test that each comes back as it went.
A line that is no fact is no answer, and is not passed over.

**`--what --shares-only`** weighs and draws nothing: the shares of ISO 32000-2, 19 MB, are there in a second. It says that a page *may* be heavy by the measure the drawing itself starts from (more than 200 kB of paths as they are stored);
which pages are, and what drawing them gives, only the drawing says.

## Not chosen

- *JSON read in the window*: a reader more in five windows, for lines this program writes to itself.
- *Weighing in the window's process*: it would parse there what a fence was built for.
