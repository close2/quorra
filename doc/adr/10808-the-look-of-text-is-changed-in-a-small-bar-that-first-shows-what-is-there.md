# 10808 — The look of text is changed in a small bar that first shows what is there

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §8.6.8, §9.3, §9.6, §9.8. Stands on 10800, 10801.

## Context

**Elsewhere.** A pane on the side with font, size, colour, bold, italic, underline, high and low, alignment, four kinds of spacing, width of letters,
lists [A-format]; the same in a ribbon tab [F-manual] [X-text] or a bar that floats at the text [N-text]. PDF-XChange copies the look from one place
to another [X-text], Bluebeam has a painter for marks [B-menu].

**How it goes wrong.** *Bold* silently means another font file, which is or is not there; the text then changes face and width [U-font]. A black
chosen on the screen replaces a black for print and prints in four inks.

**Better in a specialised tool.** Inkscape shows for each font of the file, before it opens it, what will be drawn instead [V-inkscape]. Nobody was
found who shows it at the line.

**Ours.** Nothing for page text. The text state at every letter is known to the interpreter. Rich text in fields has the attributes
(`crates/pdf-model/src/rich_text/`).

## Decision

1. **One bar at the line**, the bar of 10800: font, size, colour, bold, italic, *more*. It opens with what the marked letters have; mixed values show
   a dash. The font's name says *in the file* or *on this machine*.
2. **Bold and italic look for the face**: the file's bold of this family, then the machine's, then *not there*, greyed, with the reason. No false bold
   by thicker lines unless the page already does that.
3. **Colour**: first the colours this page uses, as patches, then a dropper, then the system's dialogue. **A colour stays in the colour space the text
   had**: grey stays grey, four inks stay four inks. A person who picks a screen colour for text in inks is told, and it is converted through the
   document's output intent.
4. **Only the marked letters change**, with a `q`/`Q`-free switch of state and back, so the letters after stay as they were (§9.3). A new size or face
   changes widths: 10800's three ways decide what moves.
5. **Copy the look**: Ctrl+Alt+C and Ctrl+Alt+V, for text as for marks (10831).
6. *More* holds spacing, high and low, underline. An underline is a line drawn, and is written as one that is moved with its text in this sitting; the
   panel says so.

**Systems.** The system's colour dialogue; font names as the system lists them.

**Beneath.** The writer of 10800 with operators for state; output intents for 3 (`pdf-colour`). **Size:** 3 rounds.

**Scope.** As 10800.

**Left to the owner.** Nothing.

## Not chosen

*A pane with everything*, always open: it takes a fifth of the window to say what the page is. *Named styles for page text*: the file has none, and a
set of them is a page layout program.
