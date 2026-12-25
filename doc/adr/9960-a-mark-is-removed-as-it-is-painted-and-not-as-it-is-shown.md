# 9960 — A mark is removed as it is painted, and not as it is shown

> **Amended by ADR 10159**: decision 1's second view has no layers at all in place of every layer on, and the appearances the
> annotation does not show now are judged too.

Status: accepted. Session 3269. Review 3284 findings C04, C05, C09, C10 and C11.
Clauses: ISO 32000-2 §8.6.5.6, §8.11.3.3, §9.3.6, §12.5.3, §12.5.6.23, §12.7.4.2, §12.7.5.5. Amends ADRs 9973, 9974 and 9975.

## Context

ADR 9975 judges an annotation by where the reader draws it, and the reader draws nothing of one whose layer is off or whose
flags hide it. §12.5.6.23 has a redaction be "diligent in [its] consideration of all content that can exist in a PDF document", and
whoever turns the layer on sees the mark again. ADR 9974 asks a pattern wherever it is painted, and took the text rendering
mode's word for where that is.

## Decision

1. **An annotation is interpreted a second time as if shown**: without its `/OC`, without the flags that keep it from the
   screen, and with every layer on. It goes where either drawing meets a region. Both are asked because a membership may
   show what it names where a layer is off.
2. **One that could not be drawn at all, and stays, is named in a warning**: only its `/Rect` was judged.
3. **A Type 3 glyph is taken to show both colours in every mode but 3 and 7.** Its description fills and strokes as its own
   operators say, whatever `Tr` says.
4. **A device colour rests on the default colour space of the resources it was set in** (§8.6.5.6). A stroke cut in a form is
   restated there only where that is one and the same.
5. **A value goes into those fields of a name that hold one.** A signature that bears a text field's name keeps its own
   (§12.7.5.5), whichever is listed first.
6. The annotations of a page share one font cache.

## Not chosen

Asking the description of each Type 3 glyph which of the two it paints in: the answer to asking too much is a pattern cut
where nothing of it showed through, in a region everything is removed from.

## Consequences

An annotation with a layer, and every one in a document that has layers, is interpreted twice. A redaction of a page of a
thousand links outside its region costs 0.16 s, and it grows with their number.
