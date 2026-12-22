# 9604 — The events of one command share one byte budget

Status: accepted. Session 3188. Amends ADR 9600, decision 1 and its last consequence. Answers round 3187's S1, S2
and S3. Clauses: ISO 32000-2 §7.11.4, §12.6.2, §13.4, §14.13.9. Code: `crates/viewer-core/src/viewer/allowance.rs`.

## Context

ADR 9600 bounded what one extraction hands a host. Three other loops put files into the same kind of list, each
stream bounded and the entries naming it not:

- a click on an annotation hands over every file of its `/AF` and every rich media asset;
- a chain of actions (`/Next`) plays a clip for each, and many may name one clip;
- a page that comes onto the screen raises a poster for each movie annotation with `/Poster true`, each with a
  copy of the movie, and nobody has clicked anything.

A host receives the events of a command as one list, so all of them stand in memory at once.

## Decision

1. **The budget is the command's, and one per document**: `Allowance`, the document's own `max_stream_len`,
   renewed when the command's events are complete. Extractions, related files, clips and posters all draw on it,
   and a stream decoded once under a command is not decoded again.
2. **The first file that would pass it ends the command's files**, for ADR 9600's reason: a search for smaller
   ones decodes up to the remainder once for each.
3. **Each list says its cut once**: how many of how many, from which name on, and the bound. A stream past the
   whole budget by itself is refused in its own words and ends nothing.
4. **A poster kept back is not marked as raised**, so the next time its page arrives it is raised. A file of an
   extraction or a clip is asked for again by the person who asked.
5. **The files a password releases are one command's too.** They were held by one click, and the list of what
   the annotation carries is read once for all of them rather than once for each.

## Consequences

A person who clicks an annotation whose files total more than a gibibyte receives the first of them and is told
how many are left; the attachments panel hands each over alone. The copies an event makes of a decode (a sound's
samples are carried raw and as a WAVE file) are a small constant on top of the budget. The submissions of an
action chain are composed rather than decoded, and are not under it: that is in the queue.
