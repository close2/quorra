# 11529 — What a line asks and says is whole, however narrow the window

Status: accepted, 2026-12-31. Mends what photographs of ADRs 11487 and 11491 showed. Code: `viewer-gtk/src/host/message_line.rs`, `restriction::Subject::answers`, `issuers::say`.

## Context

The issuer's line had been held by tests and seen by nobody. Seen against a server on this machine, it had these faults:

- In a GTK window 660 wide the question before printing was cut to *Nothing is printed yet: this is not wh…*, and the signature's line lost its end as well. Qt and the own window give both the lines they need.
- *The issuer is being asked* went away after eight seconds. A server that does not answer takes longer, and then the window looked as if nothing went on.
- The dialogue was called *Fetch the revocation status?* and its buttons *Go ahead* and *Do not*, round a question in plain words.
- The status line said *revocation: http://… answered 200 (application/pkix-crl, 396 byte(s))* beneath the line that said the same for a person.

## Decision

1. **GTK's line takes the lines its words need**, up to five. In a page's area under 900 wide a question has its buttons beneath its words. The line then lies over the top of the page until it is answered; the page
   does not move for it.
2. **That an issuer is being asked stands until the last answer is there**, and goes with it whatever the answer was.
3. **The question is called *Ask the issuer?*** and is answered by *Ask the Issuer* and *Do Not Ask* (ADR 11126, sentence 4).
4. **What each server sent goes to the terminal alone**, unless the reader's level is *warn*: that warning is still said where it is seen.
