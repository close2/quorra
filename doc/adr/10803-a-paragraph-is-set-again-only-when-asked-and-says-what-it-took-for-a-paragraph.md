# 10803 — A paragraph is set again only when asked, and says what it took for a paragraph

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §9.3, §9.4.2, §14.8.2.5, §14.8.4. Stands on 10800, 10801, 10802.

## Context

**Elsewhere.** Setting again is the only way in Acrobat, Foxit, Nitro and PDFelement's paragraph mode; the box's width decides the lines [A-box]
[N-text] [W-guide]. FlexiPDF shows spaces and breaks in pink while it edits, and has merge and split for when its guess was wrong [S-edit] [S-merge]
[S-split]; PDF-XChange has hyphenation and paragraph settings [X-text]. Acrobat makes bulleted and numbered lists, Enter for an entry and Tab for a
level [A-lists].

**How it goes wrong.** A paragraph taken as three boxes sets wrongly [S-merge]. Text round a picture loses its shape [S-spell]. The spacing never
matches the program that made the page [U-spacing].

**Better in a specialised tool.** A page layout program has the producer's own rules, which we never will know. LibreOffice joins fragments into one
text where a fragment does not end a sentence, and tells people to mend the rest by hand [V-draw].

**Ours.** Lines are broken, aligned and turned into lists in fields and free text (`crates/pdf-model/src/variable_text.rs`). In a tagged file the
producer *says* which lines are one paragraph.

## Decision

1. **Reached from the bar of 10800** as *Set the paragraph again*, and by dragging the right edge of its frame. Never on its own.
2. **The frame is shown first**: the lines taken for the paragraph, the edge they are set to, and the first line's indent. A drag of the frame's top
   or bottom takes in or leaves out a line; that replaces FlexiPDF's merge and split. Tags decide where they are there (§14.8.4's `P`, `LI`, `Lbl`);
   otherwise equal font, equal line distance and equal left edge do, and the bar says *guessed*.
3. **What is kept from the producer:** the line distance, the edges, the alignment, and every line above the change, letter for letter. Lines are set
   again **from the changed line down**, and setting stops as soon as a line ends where it ended before. So a small change moves two lines, not
   twelve.
4. **Spacing** within a set line is the average the producer used in that paragraph, not nought.
5. **A list** is a paragraph whose first piece is a label. Enter makes a new entry with the next number in the same style, Tab moves it to the edge of
   the next level *that this page already has*.
6. **When it gets longer** the frame grows downwards; what it would cover is outlined red and the bar offers *move what is below down* (as far as the
   bottom margin), *smaller* (by at most one point), or *run on into another frame* (10804). It is never cut and never lies over anything unasked.

**Systems.** None.

**Beneath.** Recognising a paragraph (new; the archive's and the selection's reading of lines helps), breaking lines (there). **Size:** 7 rounds, 2 of
them lists.

**Scope.** `CLAUDE.md`: "no layout engine, no text-setting" stands against this. The amendment would have to say *except a paragraph a person changes
in a document already open*.

**Left to the owner.** That sentence; and whether hyphens are put in, which needs a dictionary for each language (10807).

## Not chosen

*Setting the whole paragraph from its first line*: it moves what nobody touched. *Hiding what does not fit*, FlexiPDF's small square: a page that
hides words is false.
