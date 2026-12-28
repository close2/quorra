# 10655 — An opening that is tried takes no yes

Status: accepted. Session 3425. Finding 3423-C02. Builds on ADRs 9837, 10406 and 10554.

Code: `crates/viewer-confined/src/script_level.rs`.

## Context

At `ask` a yes to a document's scripts is that document's. The window took it back as it sent the command to open another file in the same
place, and kept a note that an opening was out. Where nothing opened (a wrong password, a file that cannot be read, unsaved edits that hold
the document) the old document stood there without its yes and its scripts stopped, unsaid. And the note stayed, so that the next document
that did open could inherit a yes given in between.

## Decision

**The window follows what opened, not what was sent.**

| what happens | the yes of the document in that place |
|---|---|
| an opening is sent | stays |
| wrong password, failed opening, declined for unsaved edits | stays |
| the file waits for ISO 32000-2 §12.11.6's question about its processing | stays; the file that waits has none |
| that question is answered no | stays |
| `Opened` | goes, whoever sent for it |
| `Closed`, or the window closes it | goes |

**A new worker is told the answer again** (`Reopened`). Where the file waits for its processing, that yes is the waiting file's: it stands from
the answer that lets the file go on, whose number must be the question's, through the opening that same exchange reports, and no further.
Its opening scripts run inside that exchange, before the window can read that it opened.

**No note outlives the exchange it is about.** A second opening for the place drops the file that waited.

## What a worker that was taken over gains

- It can keep silent about an opening and spend the old document's yes, as ADR 10554 already says of it.
- It can say that a document opened which did not. That takes a yes away and gives none.
- It can name documents that wait without end; past 64 none is noted.
