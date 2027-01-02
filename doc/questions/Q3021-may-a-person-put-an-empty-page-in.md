# Q3021 — May a person put an empty page into a document?

Source: round 3576.
Status: **open** — answered when `A3021-may-a-person-put-an-empty-page-in.md` exists beside this file.
The work goes on without it: pages from another file, or a picture as a page, can be put in already.

## The situation

*Insert* now takes pages from a file. Other programs also offer an empty page there, for notes or so that a chapter begins on the right-hand side. Our plan for the menu lists it too
(ADR 10823). `CLAUDE.md` keeps out "content from nothing" and "no document begun from an empty page", and the nearest thing it lets in is a page made of what the document already holds. An
empty page inside an open document is neither named nor excluded there, so the round left it out.

## The question

**May a person put an empty page, the size of the page beside it, into a document they have open?** Recommended: yes. The program puts no mark on it, and what stands on it later the person
writes. The sentence in `CLAUDE.md` would get a few words: an empty page a person asks for, in a document that is open, is theirs. A document begun from nothing stays out.
