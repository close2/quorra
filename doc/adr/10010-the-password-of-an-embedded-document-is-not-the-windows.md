# 10010 — The password of an embedded document is not the window's

Status: accepted. Session 3280. Draft 3278's doubt 2. Clauses: ISO 32000-2 §7.6.4.1, §12.6.4.4. Code: `OpenFile::{retried, declined}`.

## Context

A window keeps the password its file was opened with, so that a worker that replaces another can open it. A document embedded in that file
may have a password of its own. Its answer was written over the kept one, and closing its prompt cleared the kept one. After a restart
the window opened the container with the wrong password, or none, and asked the person for it again.

## Decision

**Where the window's document is open and no file was offered, the prompt is about an embedded document, and the window keeps its answer
nowhere.** A restart opens the container (ADR 9993), and the container's password is what it needs.

## Consequences

A person who goes back into the embedded document after a restart gives its password again.
