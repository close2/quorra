# 10810 — A thing on the page is picked by pointing, and a list tells which of several was meant

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §7.8.2, §8.2, §8.3.4, §8.10, §14.6. The hand for 10811, 10814 and 10815; uses the walk of 10800.

## Context

**Elsewhere.** A separate tool: *Edit object* (Foxit, Tungsten), or *Edit objects* with *All, Text, Images, Shapes* below it (PDF-XChange) [F-manual]
[T-objects] [X-objects]. A click gives a frame: corners size it, a round point turns it, arrow keys nudge, X, Y, width, height and angle by number,
forward and back [X-objects].

**How it goes wrong.** The top thing is taken when the one below was meant; a drawing of four hundred strokes is four hundred things; a background is
picked up with every slip of the hand.

**Better in a specialised tool.** PDF-XChange's *Content* pane: a tree of all there is on the page, lit both ways [X-content]. FlexiPDF: hide a layer
and nothing on it can be hit [S-layers]; lock a thing [S-lock].

**Ours.** The key `e` holds one *annotation*, with four grips and an outline (`crates/viewer-host/src/annotating.rs:200`). Nothing on the page itself
can be named. The interpreter knows where every mark came from only while it draws.

## Decision

1. **The same key, the same grips.** *Hold a thing* takes annotations first, then what is on the page. A person need not know which it is; the bar
   says *Picture, on the page* or *Note, above the page*.
2. **What counts as one thing**: a line of text, a picture, a form, a path with its paint; strokes with the same look that touch or lie within one
   marked-content pair are taken together. A second click on the same place takes the next one below; a double click goes into the group; Escape comes
   out.
3. **A thing that covers more than nine tenths of the page** is not taken by a click on it, only from the list. That is the background, which nobody
   means.
4. **The Things panel**, an eighth tab, is the list for this page: kind, a small picture, the first words. Lit both ways. Keys move through it, so it
   is also the way for people who cannot point.
5. **Moving, sizing, turning** put a matrix before the operator inside `q` and `Q` (§8.3.4); nothing of the operator is changed. Delete takes the
   operator out, by the code that redaction uses.
6. **In the update** as 10800: one stream for each page.
7. The words *Delete* and *Redact* are told apart at the first deletion of a sitting: *Taken off the page. The file still holds it until a clean copy
   is saved* (10842).

**Systems.** None.

**Beneath.** An index of placed operators for a page, made when the mode starts, never before (the launch path is untouched). **Size:** 6 rounds.

**Scope.** Moving or deleting marks invents none; but `CLAUDE.md`'s list of near-side constructions has no such entry, so the sentence of 10800 would
name *a thing on the page moved, sized or taken away*.

**Left to the owner.** Whether deletion from the page is offered before a clean copy exists, given that people will take it for redaction.

## Not chosen

*One tool for each kind*: a person has to know what a thing is before touching it. *A tree of the file's operators*: right for us, wrong for a person.
