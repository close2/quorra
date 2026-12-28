# 10816 — Layers are made, named and filled in the panel that shows them

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §8.11.2, §8.11.3, §8.11.4, §12.5.2. Stands on 10810 for moving things on the page.

## Context

**Elsewhere.** PDF-XChange: a pane with *new, rename, delete*, a default layer for what is added, things dragged into a layer, a file brought in as
one [X-layers]. Acrobat: a file brought in as a layer; a layer's name, first state and what it does in print [A-layer]. Tungsten: one page onto one
page as a layer [T-layers]. FreePDF and Nitro: show, hide, rename at most [S-layers] [N-ocg].

**How it goes wrong.** Acrobat's merge and flatten *cannot be undone*, and flattening throws away what is hidden [A-flatten]. A layer that a person
hides on the screen still prints, or the other way round, and the panel does not show it.

**Better in a specialised tool.** PDF-XChange's default layer, into which new things fall, is the part worth taking; FreePDF lights up the layer of a
thing one clicks [S-layers].

**Ours.** The Layers panel shows and hides, keeps to locked groups and radio groups (`crates/pdf-model/src/view/optional_content.rs:82`). That is
state, not saved in the file.

## Decision

1. **In the same panel**: eye, a small printer, a lock, the name; a double click renames; *+* makes one. A dragged row changes the order. The printer
   shows and sets what the layer does on paper (§8.11.4.4).
2. **The layer in bold is where new things go**, annotations included (`/OC`). *None* is the default.
3. **A held thing goes to a layer** by a drag onto its row or *Put on layer* in its menu; the row lights up when a thing is held.
4. ***Keep this as the way the document opens*** writes the present eyes and printers into the default configuration. Until then eyes are the reader's
   own, as today, and nothing of them is saved.
5. **Merging two** puts the things of one on the other: one step, undone like any other. **Flattening** is only in *Save a clean copy* (10842) with a
   tick *without what is hidden*, so the document in the window never loses anything.
6. **A page as a layer** is 10826 with *on a layer of its own* ticked.

**Systems.** None.

**Beneath.** 1, 2 and 4 are objects beside the page: cheap. 3 wraps operators in marked content (§8.11.3.2). **Size:** 2 rounds for 1, 2, 4; 2 for the
rest.

**Scope.** 1, 2 and 4 change no mark; the sentence about what a user does to an open document would name *layers*.

**Left to the owner.** Nothing else.

## Not chosen

*Membership expressions in the window*: they are obeyed, and hardly anybody makes one by hand.
