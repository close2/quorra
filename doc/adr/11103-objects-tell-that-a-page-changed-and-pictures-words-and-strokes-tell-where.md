# 11103 — Objects tell that a page changed; pictures, words and strokes tell where

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3464. Clauses: ISO 32000-2 §7.5.6, §12.8.1, §12.8.2.2.
Built by ADRs 11394 to 11399, 11435 to 11438; what each leaves open stands in it.

Takes the place of ADR 10905, point 3.

## Context

**Elsewhere.** The EU service compares pictures, and objects in four classes [D-doc]. How Foxit finds its places: not found.

**How it goes wrong.** Each way alone is blind to something. That was tried on 38 made documents, version against version: pictures miss white text on white, scripts
and a field's value; words miss a layer switched on and a cover taken away; objects say of a changed price only that a stream is another.

**Ours.** `Comparison` (`crates/pdf-signature/src/revision.rs`) compares objects and names what it can. Nothing compares what is drawn.

## Decision

1. **Objects first, for the whole file.** They cost 1 to 4 ms in most of the files tried, 53 ms with a thousand pages. No difference in them ends the work.
2. **They choose the pages.** Only a page reached by a changed object is looked at closely, those in view first. The list of page objects finds pages added
   and taken out.
3. **On such a page three things are compared**: the strokes our interpreter hands to the renderer, the words with their boxes, and the drawn
   pictures, with comments and without. A place is what any of the three finds; places that touch become one, grown to the whole word.
4. **Dots count above a threshold and in groups.** A scan compressed again differed in 474 009 dots slightly, and in four lone ones above the threshold at
   double size. The threshold is written beside its reason, and held by that file.
5. **What only objects know is said as such** (script, attachment, title, a value under an old picture), and what no rule names is said as *something in
   the file that we cannot show*. Unnamed is never called harmless.
6. **Undrawable is not equal.** Where either version has a part we could not draw, the page is *cannot say*. Without the picture decoder two blank scans had been
   called the same.
7. **In the locked process, under its budget of time and memory**, after page one. Two versions of one page are held, then let go. Until all pages were seen
   the words say *at least*.

**Systems.** None. **Beneath.** `pdf-signature`, the display list, text extraction, the processor's renderer; one comparison for this and ADRs 10950 and 11054.
**Size:** 3 rounds, the first with the 38 documents remade as fixtures.

**Scope.** In scope. **Left to the owner.** Nothing.

## Not chosen

*Pictures only*: a machine reads the white text. *Objects only*: no place. *The graphics device*: another account shares it, two pictures of a page take some
0.07 s each on the processor, and equal input has to give equal dots.
