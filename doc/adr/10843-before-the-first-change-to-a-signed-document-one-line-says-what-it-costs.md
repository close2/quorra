# 10843 — Before the first change to a signed document, one line says what it costs

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3459. Clauses: ISO 32000-2 §12.8.1, §12.8.2.2 (Table 257), §12.8.2.4, §12.8.6, §7.5.6. What signatures *say* is round
3460's; this is only the moment before an edit.

## Context

**Elsewhere.** Acrobat: a signed document is closed to editing; whoever signed alone clears the signature, else one asks for the unsigned file
[A-signed]. Bluebeam: its text tool is not for signed or certified files [B-text]. Nobody's manual says what will be shown to the next reader.

**How it goes wrong.** A person fills in one more field, and the next reader sees red. Or a person cannot add a note to a contract and does not learn
why.

**Better in a specialised tool.** *Not found.*

**Ours.** A certification's level is read and asked about under the reader's own setting (`crates/pdf-model/src/restriction.rs:895`); field locks too.
For an ordinary signature nothing is said beforehand; the verdict afterwards is exact. Every save appends, so the signed bytes stay whole and can be
opened as signed.

## Decision

1. **Before the first edit of a sitting**, a line at the top, not a dialogue: *Anna Berg signed this on 3 May. After your change the signature still
   holds for what stood there then, and readers will show that something was added.* Buttons: *Go on*, *On a copy without signatures*. The first
   letter typed waits in the line.
2. **The words follow the kind of change**, as the standard's levels have it: a field or a signature after an ordinary signature is *allowed and shown
   as added*; a note likewise; **words, things or pages of the page**: *readers will say that the document was changed after signing*. Under a
   certification that forbids it, *the author allowed only …*, and the four levels of `CLAUDE.md` decide: off, on, ask, warn.
3. **Never closed for good.** It is the reader's document; the bytes signed stay in it.
4. ***On a copy without signatures*** writes the copy of ADR 10926, point 3, from which the signatures and their boxes are taken out.
5. **The panel keeps count**: *2 changes since the signature*, and *Show* marks them (10802).
6. **One's own signature** made in this sitting: *Undo* takes it off as any edit until the save.

**Systems.** None.

**Beneath.** What a change will do to a verdict is what 3460's reader works out after it; it is asked before with the edit's kind. **Size:** 1 round
after 3460's words are settled.

**Scope.** None.

**Left to the owner.** Whether *warn* is the level for ordinary signatures out of the box. RFC 0005 leaned to warn and allow, and so do we.

**In charge.** ADR 10926. This one stays for the words by kind of change (point 2) and for the count of changes (point 5).

## Not chosen

*Refusing*, as Bluebeam and Acrobat do: a second signer often has to add a date. *Saying nothing until the save*: the work is done by then. *Removing
the signature quietly to make editing possible*: it takes away the proof along with the obstacle.
