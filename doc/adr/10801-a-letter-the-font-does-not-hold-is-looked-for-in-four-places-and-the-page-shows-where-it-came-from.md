# 10801 — A letter the font does not hold is looked for in four places, and the page shows where it came from

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3459. Clauses: ISO 32000-2 §9.6.5, §9.7.4, §9.9.1, §9.9.2, §9.10.3. Differs from draft RFC 0005 §5.2.3. Stands on 10800.

## Context

**Elsewhere.** Acrobat needs the font installed, and with it only embedded lets a person change colour and size [A-text]; a fallback font is chosen in
the settings [A-font]. Nitro takes a similar font by itself and asks the person to check [N-text]. Bluebeam and Tungsten ask [B-text] [T-text]. The
user asks what to do with a file somebody else sent and is told to get the font from its maker [U-font].

**How often.** In ten documents, a page of running text shows about 25 of the 26 small letters in its body font, 17 of the capitals and 8 of the
digits; a heading of 50 letters shows 9 and 2 (`doc/products/editing.md`, *One measurement*). So the font in the file is mostly enough, and in
headings hardly ever.

**Ours.** Every embedded font is drawn, installed or not, so each letter it holds can be typed. `crates/pdf-font/src/embed.rs` cuts a face to the
glyphs used (`:287`), reads what its licence permits (`:101`), names the subset, and fields and free text already use it. RFC 0005 called this a new
capability to wait for; it is there.

## Decision

A letter is looked for in this order, and the first that has it is used.

1. **The font of the line itself**, embedded, by the code its own encoding gives. A glyph is used only if the font says which character it is
   (§9.10.2), or the page shows it as that one.
2. **The same face elsewhere in the file**: many files carry two or three subsets of one face, and another may hold the letter.
3. **The same face on this machine**, by its PostScript name, if its licence permits editing or installing. It goes into the file as a further subset.
4. **The nearest face**, by the descriptor's width, weight, slant and serifs. **Never by itself**: the letter stands on the page with a dotted line
   under it, and the bar says *This page's font has no "Q". Shown in Liberation Serif.* with *Use it*, *Another font…*, *Leave the letter out*.

Steps 1 to 3 say nothing in the way; step 3 says it in the line of the bar. The dotted line is the window's and never goes into the file. A person who
chose once for a font of the document is not asked again for it.

A new code is written with its width, and with a `/ToUnicode` entry, so the text can be found and read aloud. A font object other pages use is not
changed: the new letters go under a font name of their own in the page's resources.

**Systems.** The faces of the machine come from `viewer-host`'s broker on each system; a confined window asks through the port that already answers
for faces.

**Beneath.** Nothing new in the font writer; a choice of face by descriptor (ADR 1441) and the resource entry. **Size:** 3 rounds.

**Scope.** As 10800.

**Left to the owner.** Whether step 4 may be switched to *always ask nothing and take the nearest*, for people who mend many files.

## Not chosen

*Refusing every missing letter*: on the measurement above it refuses most dates and names in headings. *Taking the nearest silently*: found by the
reader of the letter, not its writer. *Putting the whole face into the file*: larger, and many licences allow only a subset. *Drawing the missing
letter from outlines of others*: that is inventing a glyph.
