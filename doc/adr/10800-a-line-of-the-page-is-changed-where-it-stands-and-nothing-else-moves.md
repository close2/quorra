# 10800 — A line of the page is changed where it stands, and nothing else moves

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3459. Clauses: ISO 32000-2 §7.5.6, §7.8.2, §9.4.3, §9.4.4, §14.9.4. Takes draft RFC 0005 further. Evidence:
`doc/products/editing-text.md`.

## Context

**In the window, elsewhere.** Acrobat: *Edit*, a click, a blue box with handles, a click outside keeps it, *Undo* takes it back [A-text]. Foxit,
PDF-XChange, Nitro and PDF Expert do the same with a paragraph as the unit; PDF Expert takes a single line with Option held [R-text]; Bluebeam changes
the content, does not wrap, and says it is for minor changes [B-text].

**How it goes wrong.** The box is set again from the font's own widths, so letters nobody touched move: replacing a letter by itself is enough
[U-same], a line drops [U-drop], letters pile up [U-kerning]. Inkscape keeps every position by its place in the string, and typing stacks letters
[U-inkedit].

**Better in a specialised tool.** The replace dialogue of Ashampoo's program asks how far a change may reach: paragraph, line, or the new text only
[S-reflow].

**Ours.** No window changes page text. The hard half is written: `crates/pdf-transform/src/redact/text.rs` places every code (`:608`, `:650`), takes
some out of a string and gives the gap back as a `TJ` number (`:381`, `:445`, `:546`), copies a form several pages share before changing it, and reads
the result again.

## Decision

1. **The unit is the line, and the rule is: a letter that stays keeps its place.** What a person types is placed after the letter before it, by the
   font's widths and the spacing in force there. Only what follows in the same line may move, and only by one of the three answers in 3.
2. **The way in.** *Edit page text* in the Edit heading, and a double click on text once the mode is on. The mode shows as a word in the title bar and
   a thin outline round the line under the pointer. The caret stands between letters as the page draws them. Escape leaves the line and keeps nothing;
   Enter or a click elsewhere keeps it; `Undo` takes back one visit to a line as one step, and typing within the visit letter by letter.
3. **When the text gets longer or shorter**, a small bar at the line offers what Ashampoo's dialogue offers, chosen beforehand by a guess that is
   shown: *Keep the rest of the line where it is* (a price in a column), *Move the rest of the line* (running text), *Set the paragraph again*
   (10803). The right edge of the line is drawn; past it the new letters turn red and keeping is refused until the person picks a way.
4. **The log.** `Edit::PageText` holds the page, the stream, the operator's place in it and the new codes: an entry beside the document like every
   other edit. `pdf_syntax::Document` stays as it is, and the interpreter is given the changed stream in place of the old one, so it stays a function
   of file, view and log.
5. **The file.** §7.5.6's update appends the one content stream that changed; every byte of it outside the changed operators is copied. A stream or a
   form that other pages show is copied first, and only this page points to the copy, unless the person says *on every page* (10815).
6. **What else says the same words** is changed with them or the edit is refused by name: `/ActualText` over the line (§14.9.4), and in a tagged file
   the marked content stays inside its marks, so the tags stay true. That is what the others break [U-tags].

**Systems.** None in the feature; on macOS and Windows a text caret must reach the system's input methods, as the free text field already does.

**Beneath.** The walk of `redact/` made into one that edits as well as deletes, in a crate both use. **Size:** about 8 rounds, 3 of them the shared
walk.

**Scope.** `CLAUDE.md`: "a page composed solely of content the document already holds" and the four other amendments do not cover it. The sentence
"What a *user* does to a document already open — an annotation added, a field filled — is not authoring" would have to name *a line of the page
changed*.

**Left to the owner.** That sentence. Whether one visit or one letter is the step of undo (RFC 0005 leaned to the letter).

## Not chosen

*Setting the paragraph again on every edit*, as Acrobat does: it is the cause of the commonest complaint. *Refusing at the edge of the line without a
way out*, RFC 0005's recommendation: a longer name is the commonest edit there is. *Turning the page into a text document first*, as Tungsten does: it
loses tags and layers and says so.
