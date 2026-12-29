# 11256 — A deed is told as a value when it is done, and worded in the host

Status: accepted, 2026-12-29; the third row of its table is replaced by ADR [11284](11284-how-a-script-made-a-field-look-goes-with-the-act-that-ran-it.md). Builds points 1, 2 and 5 of ADR [10840](10840-the-past-is-a-list-in-plain-words-and-everything-is-in-it.md). Context: `doc/questions/A2948`.
Code: `crates/viewer-core/src/past.rs`, `crates/viewer-core/src/open/past.rs`, `crates/viewer-host/src/past.rs`. Clauses: ISO 32000-2 §12.4.2, §12.7.5.3, §14.9.3.

## The question

*Undo* is to say *Undo: note on page 2 deleted*. The log holds what a replay needs, a field's name and its new value; a person needs the page, what stood there before, and which words were marked. Where is
the sentence made, and when is what it needs found out?

## Decision

1. **`viewer-core` tells a deed, `viewer-host` words it.** A `Deed` has a case for every kind of edit, with the names and the words in it; `viewer_host::past::sentence` is a `match` with no arm for the
   rest. An edit added to the log does not compile without its deed, nor a deed without its words.
2. **It is noted when the edit is made.** What a field said before a typing began is gone at the next edit, and the page a thing is on costs a walk that the label of a menu may not. So it stands beside
   the entry. A document in which nothing was done has noted nothing, and nothing of this runs before page one.
3. **What one command did is one line.** Typing in a field until it is left is one, and so are a note or a text box and the words typed into it.
4. **What is somebody's stands in quotation marks; what this program says does not.** A field called *Delete* cannot be read as an act, and a sentence can go behind *Undo:* with a small letter without a
   name losing its capital. A value is cut after 28 characters, at a word where there is one.
5. **A field that hides what is typed is never spelled out** (§12.7.5.3, Table 231, bit 14): *"PIN" filled in on page 2*. The text does not enter the deed, so no window can show it by mistake.
6. **A page has the document's name for it** (§12.4.2) and a field the name meant for a person (§14.9.3's `/TU`).
7. **In a menu the name of the command says it, on a button the tip does**: *Takes back: …*. A button's own name stays *Undo*, which its picture, the letters of the ribbon and a screen reader's list of
   buttons go by. The tip is the button's description to a screen reader. In *Find a Command* the sentence stands beneath the name.
8. **With nothing to take back both are dimmed and say why.** GTK's menus dim nothing, there or elsewhere: an item of a `GMenu` has no tip, so chosen it says the reason.

## Every way an open document is changed

A test names each command and says what it can reach, with no arm for the rest: a new command does not compile until somebody has said it. Another makes one edit of each of the fifteen kinds and undoes it.

| what | in the log |
|---|---|
| a field, a box turned, a file chosen, a mark, a text box, a note, an answer, a state, a file put in or taken out, a thing moved, sized, deleted | an entry each |
| a button of the document that empties its form, form data taken in, the values a script sets | an entry each, as the document's act |
| how a script makes a field look, or that it shows or hides it (`Work`'s `scripting` and `annotations`) | **no**: an undo of the act before leaves it. Such an act is a state without an earlier one to go back to; the log would have to hold it |
| a layer switched, a note's window opened, what is marked with the pointer | no, and no save writes it: it is looking |
| material of a certificate added to a signature | no: it is a save |
| a clean copy, a redaction, an archive | no: a new file |

Taking out pages, giving a title and changing a layer for good are not edits of this program yet. Each needs its deed when it comes.

## Not chosen

*A sentence made in the core*: the core would speak English to every host, and the C interface with it. *Finding it out when the menu opens*: what stood before is gone by then.
