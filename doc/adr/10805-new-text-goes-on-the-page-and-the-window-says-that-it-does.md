# 10805 — New text goes on the page, and the window says that it does

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3459. Clauses: ISO 32000-2 §7.8.2, §7.8.3, §9.4.2, §12.5.6.6, §14.8.2.2. Stands on 10801.

## Context

**Elsewhere.** Acrobat's *Edit > Text* writes into the page, its comment text lies above it [A-text]. Nitro's *Type text* writes above the page, and
into it with Ctrl held; it is the only one that explains the difference [N-text] [N-layers]. Firefox and Preview only have the layer above
[O-firefox]. Tungsten has a text box (a comment) and a typewriter (page content) side by side [T-box].

**How it goes wrong.** People send a file with a text box over a form and are surprised that the next person can move it, or that it does not print
with comments off. Arabic letters typed in Acrobat stand apart [U-rtl].

**Ours.** Key `t` puts a free text annotation (`crates/viewer-host/src/annotating.rs:134`); it wraps, is moved, is changed again, joins letters and
goes right to left.

## Decision

1. **One gesture, one question asked by its result.** *Add text* as today: a click, one types. The bar of the text shows *Lies above the page* with a
   switch *Put into the page*. The first is what it is today and stays the default, because it can be taken out again by anybody.
2. **Put into the page** writes the same lines, as they stand, as a content stream of the page's own after the others (§7.8.2), wrapped in `q` and
   `Q`, with its fonts in the page's resources. Nothing moves when one switches, because the same setter made both.
3. **It takes its look from the page**: the first click reads the font, size and colour of the nearest line and offers them; a missing letter goes
   10801's way.
4. **It lands on the line**: near an existing baseline or left edge the text snaps to it, with a guide drawn; Alt lets go.
5. **In a tagged file** the person is asked once what it is: *part of the text* (a paragraph after the nearest one) or *decoration* (an artifact,
   §14.8.2.2). Unasked text in a tagged file would be unread by a screen reader.

**Systems.** None.

**Beneath.** The appearance writer of free text gives the operators already. **Size:** 2 rounds, 1 more for tags.

**Scope.** Text above the page is in scope today. Text in the page is "authoring content" only if it is nobody's; here a user types it into a document
already open. The sentence of 10800 covers it if it also says *or added*.

**Left to the owner.** Which of the two is the default.

## Not chosen

*Two tools with two names*, as Tungsten: nobody knows beforehand which they need. *Always into the page*: it cannot be handed back clean.
