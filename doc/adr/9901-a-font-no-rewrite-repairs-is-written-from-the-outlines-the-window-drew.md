# 9901 — A font no rewrite repairs is written from the outlines the window drew

> **Amended by ADR 10001**: point 5's "guesses" include a `StandardEncoding` name nothing states and what a stand-in's program says; the font's naming gap does not tell them from a statement.

> **Amended by ADR 10002**: "a survey that stopped at a bound" is every bound that leaves content unread, not the budget of kept strings alone.

> **Amended by ADR 10004**: the codes a document shows include those of the field appearances the conversion constructs.

> **Amended by ADR 10005**: point 3's proof is made once a font before the trials, and one font that fails it no longer ends the others'.

Status: accepted, 2026-12-23; built in `crates/pdf-archive-convert/src/redrawn.rs`,
`redrawn/written.rs` and `crates/pdf-font/src/drawn_program.rs`.
Context: ADRs 0816, 2394, 2516, 2807, 5493, 9870; ADR 9902 (the font's shape), ADR 9903 (the loss),
ADR 9921 (where a profile answers it and the order of the steps), ADR 9922 (a stand-in face).

## The question

ISO 19005-2 section 6.2.11 and ISO 19005-4 section 6.2.10 hold a font to four things: its program is
embedded, follows its own format, defines every glyph shown at the width the dictionary states, and
says what each code is. The converter meets a font that breaks one of them by editing the producer's
program or dictionary. Some fonts cannot be mended that way, and until this ADR such a document was
refused, or the page showing the font was photographed and lost its text.

The window draws most of those fonts without trouble. What it draws is a set of outlines at stated
widths, and that is all a font program is owed to hold.

## The shapes, and whether outlines answer them

Read from the converter's refusal sites, for any PDF.

| what stands in the way of the producer's program | outlines answer it |
|---|---|
| one glyph shown at two widths, or at two vertical displacements, from two codes | yes: each code gets a glyph of its own |
| a program this converter does not restate, shares with another font at other widths, or restates and cannot prove unchanged | yes |
| an sfnt, Type 1 or CFF program that departs from its format where no repair is known, or is read only in part | yes, for what the window drew of it |
| a program filed under a key its format does not have and that no key admits, or a font collection | yes |
| a `cmap`, an `/Encoding` or a `/CIDToGIDMap` no conforming statement of which reaches the same glyphs | yes: the new font's map is the identity |
| `.notdef` shown as text | yes: the marks it drew, or none, become an ordinary glyph; the new `.notdef` is not shown |
| a `CMap` or a character collection the target does not admit | yes: the new font carries its own of each |
| `/Widths`, `/W`, `/BaseFont`, `/Subtype` or `/FirstChar` that no rewrite settles | yes, at the widths the page was laid out by |
| no program embedded, drawn from a face whose licence permits embedding and which no route embeds as it stands | yes, under a name of this converter's own |
| a font the window drew no outline for: unreadable, with no stand-in | **no**: there is nothing to write. `unreadable-program` and the picture stay its answers |
| a survey that stopped at a bound before every code was seen | **no**: a code left out would show nothing. The document keeps its first answer |
| a shown string ending inside a code | **no**: §9.7.6 gives its last bytes no code, so no `CMap` reads the string as the window did |
| a code whose character neither the file nor its program states, at Level U or A | **no**: ISO 19005-2 section 6.2.11.7.2 asks for the character, and a shape does not say it. Next step: the operator's `/ToUnicode`, or level B |
| a Type 3 font, whose glyphs are content streams and may be images | **no**: it has no program to replace, and its own rows restate it. A procedure that paints with paths alone could be written as an outline; no row asks for it |
| a face of this machine whose licence forbids embedding | **no**: its outlines are the licensed work. The shipped face or the picture |
| a source opened by a password | **not built**: the second file below is written in the clear and the conversion that follows would not know the source was protected |

## Decision

1. **The first conversion is made as it always was.** The redrawing is asked only where that
   conversion refuses the document for font rows alone, where its output fails font rows, or where it
   would keep a page as a picture for a font row; and only under the loss `program-redrawn`. A page
   that is a picture for another row as well stays one, and its fonts are left as they are. A document that
   needs none pays the comparison of one flag. No page is walked for it.
2. **The named fonts are written into a second file over the source's objects, and that file is
   converted in the source's place.** What a replaced font alone named, its descendant, descriptor,
   program and `CMap`, is not in that file: a row over a file's objects would fail at a program nobody
   shows. Every other rule of the conversion, its verdict on its own
   output included, then holds the redrawn font as it holds a producer's.
3. **Each redrawn font is proved before it is used**: every code shown is looked up through the new
   font as the window looks one up, and must give the outline, the width and the displacement the
   source's font gave.
4. **A producer's program that can stay, stays.** Where more than one font was redrawn, halves of the
   set are put back and the conversion tried again; a font whose return still conforms keeps its own
   program. None is put back at the price of a page kept as a picture.
5. **The text is the file's.** A character is written where §9.10.2's methods give one, or the
   program names its glyph. Where this reader only guesses, taking the code for the character, nothing
   is written: a guess in the file would read as the producer's statement.

## Bounds

At most 256 fonts, 65 534 glyphs a font (a CFF's glyph count is two bytes, and glyph 0 is
`.notdef`), 64 MiB of programs together, 18 conversions of one document, 32 levels of nesting where
a font stands inside a resource dictionary and 64 objects for one font. Past any of them the document
keeps the first conversion's answer, and the report says which bound.

## Cost

A document that reaches this pays one more walk of its text and up to 18 conversions. It would
otherwise have been refused, or have lost a page's text. The archive holds only the codes the
document shows: a form field filled later in such a font finds only those glyphs.
