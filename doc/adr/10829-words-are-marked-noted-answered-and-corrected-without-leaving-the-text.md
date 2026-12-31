# 10829 — Words are marked, noted, answered and corrected without leaving the text

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3459. Clauses: ISO 32000-2 §12.5.6.2, §12.5.6.3, §12.5.6.4, §12.5.6.10, §12.5.6.11, §12.5.6.14.
Built by ADRs 11354 to 11356; what each leaves open stands in it.

## Context

**Elsewhere.** Mark words, and a small bar has highlight, underline, strike out, comment [O-firefox] [O-sumatra]. Acrobat: *insert text here*,
*replace selected text* [A-instext] [A-reptext]; Bluebeam the same in a tool *Review text* [B-text]. PDF-XChange: with the correction tool on, one
marks words and **simply types**, and a mark with the new words appears; Delete strikes them out [X-correct]. Answers and a state (accepted, rejected)
hang on a comment [B-list].

**How it goes wrong.** Two programs, two dialects: SumatraPDF writes the state in an entry of its own that others may not read [O-sumatra], though the
clause has one.

**Better in a specialised tool.** Word processors with changes recorded: old struck, new coloured, a name at the side, *accept*. PDF-XChange's typing
is nearest.

**Ours.** Highlight (`h`) and strike out (`k`) in the windows; underline and squiggly in the core and the C interface
(`crates/viewer-ffi/src/kinds.rs:1015`). Note, answer and state are built and tested in the core (`crates/viewer-core/src/command.rs:1566`, `:1576`,
`:1591`) and **no window sends them**. `doc/todo/33` calls this part built, which is true below the windows only.

## Decision

1. **A bar at a selection**, after the button is let go: highlight with the last colour, underline, wave, strike out, note, link, copy. It fades as
   the pointer goes away. Keys as now, and `u`, `j`, `n`.
2. **Note**: a click on the page or on marked words, and one types at once in a box beside it. Enter with Ctrl keeps, Escape leaves. A box with
   nothing in it leaves no note.
3. **Answer and state** in the note's box and the list of 10832: *Answer*, and a tick for *done*; the other states of the clause in the menu. Written
   as §12.5.6.3 says.
4. ***Suggest changes*** in the Comment heading: while it is on, **typing on the page writes suggestions**: Delete strikes, typing puts a caret with the
   words, over a selection both, joined as one (`/IRT`, `/RT` *Group*), It is 10800's caret with another ending.
5. ***Take this suggestion*** on such a mark makes it an edit by 10800, and *Take all…* does it in 10802's list. Nobody found joins the two. It closes
   the circle between who reads and who mends.
6. A mark on words that were changed later keeps to the words left; with none left it is reported and stays.

**Systems.** On touch the bar replaces the system's own.

**Beneath.** 1 to 3 need windows only. 4 needs 10800's caret on page text, which finding and selecting nearly give. **Size:** 2 rounds for 1 to 3, 2
for 4, 1 for 5.

**Scope.** 1 to 4 in scope as it stands; 5 as 10800.

**Left to the owner.** Nothing. **1 to 3 are the cheapest gain in this study.**

## Not chosen

*Suggestions as the default when one types on a page*: the person who wants to mend would be surprised, and the other way round worse; so it is a
switch one sees.
