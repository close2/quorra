# 10538 — What a redaction keeps is always named, once and in few words

Status: accepted. Sessions 3399, 3406 and 3420. Review 3398's C01 to C06, review 3403's C01 to C04, C06 and C08, and review 3418's C05
to C08. Session 3431, review 3428's C08 and C10. Extended by ADRs 10635, 10636, 10678 and 10679. Clauses: ISO 32000-2 §12.5.6.23,
§7.8.2, §8.5.4, §8.7.3.1, §9.6.4, §12.5.5. Amends decision 3 of ADR 9964. Extends ADR 10450. Code: `redact/kept.rs`, `redact/undrawn.rs`.

## Context

An object that something else uses keeps for that use what the region covers here. §12.5.6.23 has "all traces of the specified content"
removed, so the person who marked it has to know. The report was silent where the reader was certain to see the object at its other
place. That was asked of a page's marks one way of hiding at a time, then by a closed list of what hides nothing. Each audit found a hole
in it: a mark of no width, an annotation outside its own box, a layer behind an operand too many. To prove that something is seen is to
draw the page.

## Decision

1. **Nothing is proved visible. An object that a region cut, and that stays in the file for another use, is named**, whole or with any of
   the marked samples, words or marks. There is silence only where what was marked is nowhere in the written file.
2. **What stays is read from what is written**, and not from why: the producer's object is among the objects written, or two copies of it
   differ, so that one holds what the other lost. A form that draws nothing, such as the empty look of a check box that is off, holds
   nothing and is not named. This holds for a page's content stream, a form, a picture and its variants, a shading, a
   pattern, and the appearance of an annotation that the region took, with all it draws through (ADR 10635). Copies are compared by all
   they hold, the data of an inline picture byte for byte; only the numbers of a `TJ` array are passed over.
3. **A tiling pattern's cell and a Type 3 glyph's description are named wherever a region covered their marks.** A removal changes
   neither, so both stay, whatever else shows them.
4. **A clipping path that a region crosses is named, unless it is one upright rectangle.** It stays whole (ADR 1248). It paints nothing,
   but a drawing program may write a signature as a clip with a fill behind it, and then the clip has its outline. A rectangle says where
   something was and not what, and nearly every page has one. Many rectangles can be a drawing, and are named (ADR 10636).
5. **One object is one line, however many pages cut it.** Objects of which the same is true share a line. The line says what stays, which
   pages use it, and what the reader can do. Lists of objects and pages, and the lines themselves, have bounds. A list says how many it leaves
   out and that they are of the same pages. The last line of a kind may join objects of different pages, and then says only what is true of
   each.
6. **These lines come before every other note of the report.** They are what a person who redacts must not miss.
   Among them the objects come first, then the places where the words stand again, then what has only the shape of a mark: glyph
   descriptions, clips, rectangles.

## Not chosen

Silence for a letterhead, which everybody sees anyway. Whether they do is what could not be decided, and one line is a small price.

Naming a gradient's colours, or any colour, that stays where its paint was cut. A colour is how a mark is painted and not the mark.

Comparing each object of the file with what was marked. Two pictures alike, written as two objects, are two objects: the second is content
that no region was laid on.

## What it costs

A picture on three hundred pages, marked on one, is one line. So is a font of drawn letters, at every redaction of a word in it. Numbers
between the strings of a shown text are not compared, so a copy that differs in spacing alone is not named.
