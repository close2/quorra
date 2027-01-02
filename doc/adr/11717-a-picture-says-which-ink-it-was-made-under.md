# 11717 — A picture that crosses says which ink it was made under

Status: accepted and built. The greeting of the protocol is `PDFVCF57`. Session 3562.
Clauses: none.

## Context

A window shows the old picture of a page while the new one is made, and must not do so once an edit has changed what is on the page: the old picture then shows what is gone. In one process a request says under
which ink the page is made (`RenderRequest::ink`), and a picture of another ink is no stand-in. A picture out of a worker said nothing of the kind, so a window over workers showed a stand-in that was wrong after an edit, or none.

## Decision

**Each frame that crosses says its ink**, and the seat gives each ink of a worker a number of its own. Another worker of the same document counts from the beginning, so its numbers are new ones here. The seat
also tells the window of every picture that came without the window's asking, and which part of the page it is, so that the window can keep it as a stand-in in the way it keeps one it drew.

## Cost

Eight bytes for each page a frame carries, which the byte rows of `doc/checks/confined-path.toml` show. The shape of the frame has changed, and so has the greeting: a window and a worker of two builds refuse each other by name.
