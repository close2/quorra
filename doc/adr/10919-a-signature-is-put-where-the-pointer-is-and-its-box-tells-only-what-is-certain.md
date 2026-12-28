# 10919 — A signature is put where the pointer is, and its box tells only what is certain

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3460. Clauses: ISO 32000-2 §12.7.5.5, §12.5.5; ETSI EN 319
142-1.

## Context

**Elsewhere.** Draw a rectangle first [A-sign]; PDF-XChange: click, a blue rectangle hangs on the pointer [X-opts]. Appearances with names: text,
picture, one's name large, the full certificate name, a logo [A-look, X-opts].

**How it goes wrong.** A box of six lines in a gap for one. The full name of a certificate is a line of codes. A box drawn over a sentence.

**Better in a specialised tool.** None found.

**Ours.** None made; what others made is drawn.

## Decision

1. **The box hangs on the pointer at a size its words need**; a click puts it down, handles change it, the arrows move it by a point. It snaps to
   a ruled line, and to other boxes. Until *Sign* it is only a sketch.
2. **It is one of three**: *Words*: *Anna Berg, Example Ltd / signed digitally on 3 May 2027, 14:02 +02:00*. *Words and a picture*: a logo or
   one's drawn name at the left. *Picture only.*
3. **Only what is certain stands in it**: the certificate's name, the time, and what the person typed as a reason. No tick, no *valid*, no seal of
   ours (10904).
4. ***This covers text*** appears while it lies over something drawn, and the box turns amber. It is not forbidden.
5. ***Not on the page*** signs without a box; the line over the page still says it. For documents others fill in later it is the better choice,
   and is said to be.
6. **A look is kept by itself** after its first use, and offered next time as a small picture; *Forget* by its menu.
7. Fonts are embedded and the box keeps PDF/A where the document is one (`pdf-archive`).

**Systems.** None. **Beneath.** An appearance stream from words with 3459's text setting for comments (10829, 10830); the certificate's name.
**Size:** 2 rounds.

**Scope.** CLAUDE.md: what a user does to a document already open is not authoring. A signature fills a field and is appended by §7.5.6. If its
box shows words, those are marks we set; `doc/scope-ratifications.md` would need a line beside the variable-text fields for *a signature's
appearance, made of the certificate's name and the time*.

**Left to the owner.** The plain look.

## Not chosen

*Drawing the rectangle first.* *Forty ways to arrange it.* *Our program's name in the box.*
