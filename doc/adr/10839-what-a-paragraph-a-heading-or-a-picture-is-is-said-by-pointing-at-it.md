# 10839 — What a paragraph, a heading or a picture is, is said by pointing at it

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §14.7.2, §14.7.5.2, §14.8.2.2, §14.8.2.5, §14.8.4, §14.9.3. Stands on 10810; touches ISO 14289.

## Context

**Elsewhere.** PDF-XChange: a tree of tags, *new, delete, properties*, drag to order, content without a tag given one; and an *Order* pane [X-tags].
Foxit: the same tree and a tool to draw a box and say *heading 1* [F-manual].

**How it goes wrong.** The tree holds thousands of nodes with the clause's names. Moving an entry in Acrobat's order pane moved the *marks*: a column
stood on its head and huge [U-order]. Editing text spoils tags far away [U-tags]. People who must make files accessible do it by hand for hours.

**Better in a specialised tool.** *Not found* among the pages read. The drawn box is the nearest to how a person thinks.

**Ours.** The tree is read, the reading order is used for selection and for the reader aloud, the rules are audited (`crates/pdf-model/src/pdfua/`),
and redaction keeps the tree true to the marks (`crates/pdf-transform/src/redact/parent_tree.rs`).

## Decision

1. ***Show how it is read*** in the View heading lays numbered frames over the page in the order a reader aloud takes, each with a plain word:
   *Heading 1*, *Text*, *Picture without words*, *not read*.
2. **Point and say**: a click on a frame, a list of ten words. A box drawn over untagged things makes one of them. **To order**: click the frames in
   the order wanted, as 10835 does with fields, or drag in the list beside it.
3. **Nothing on the page moves by it.** The tree alone is changed; the order of marks in the stream is left, since the clause keeps the two apart
   (§14.8.2.5).
4. **A picture's words**: the frame opens a field; *only decoration* is a tick beside it.
5. ***Listen***: from any frame on, by the system's voice.
6. **What is owed** is a list from the audit, *7 pictures without words, 1 table without heads*, each row leads there. That is where most people
   begin.
7. An untagged file: *Propose* makes tags for this page by 10803's reading, pale, to be ticked.

**Systems.** The system's voice on each. The accessibility tree we already give follows the change at once.

**Beneath.** A writer of the tree as edits; marked content in streams by 10800's writer for what has none. **Size:** 6 rounds, 2 for 7.

**Scope.** No marks; says of the producer's marks what they are. Would be named with *layers* in 10816's sentence.

**Left to the owner.** Its place in the order: for the few it is the reason to have the program at all.

**In charge.** This ADR for changing the tags; ADR 10971 for the check; ADR 10972 for title, language and descriptions, which come first.

## Not chosen

*The tree as the way in*: it stays in *more*. *Tagging a whole file unasked*: a wrong tag is worse than none for the one who listens.
