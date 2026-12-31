# 11102 — What was changed after signing stands on the page by itself, in a layer of the window

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3464. Clauses: ISO 32000-2 §12.8.1, §7.5.6.
Built by ADR 11427; what each leaves open stands in it.

Takes the place of ADR 10904, points 2 and 4. Fills the line of ADR 10900.

**Built** (ADRs 11427, 11463): points 1, 2, 3, 4, 7 and 9, point 8 but for the corner mark, and point 5 with words for pictures. The small picture of point 2, the gap's note of point 3 and the keys of point 6 are not.

## Context

**Elsewhere.** No viewer was found that marks the changes on the open page by itself. Foxit lists them in a panel and marks them in a new document [F-version,
F-compare]; Acrobat has a command in a menu of its panel [A-xi]; Okular opens the signed version [O-view]; PDF-XChange tells them as text [X-pane].

**How it goes wrong.** A person reads *there are 3 other changes* and asks a forum which [A-forum3].

**Better in a specialised tool.** Programs that compare two files highlight on the page [T-draft]; they know nothing of signatures.

**Ours.** Notes in words, cut off in a status line; nothing on the page.

## Decision

1. **A strip stands beside the page**, a real part of the window between page and scroll bar. It appears only when there is a signature, a change or a drawn
   frame to speak of. Wide with words where there is room, narrow with shapes where not.
2. **Each changed place has a flag in the strip**, with a small picture of what was signed there: *Signed was:* and the picture. A leader runs over the page's edge
   to a frame round the place. The frame is never filled. Leader and frame have one thickness at every zoom.
3. **What has no place on the page** stands at the strip's foot under *Not on the page*: a script, an attachment, a title. Hidden text gets a dashed frame.
   A new page is framed whole; a page taken out leaves a note in the gap.
4. **It is on as delivered.** *View > Signature Layer* turns it off; the line over the page stays.
5. **A click opens a card**: the pictures *Signed* and *Now*, between which signatures it was changed, and the rest of the page darker.
6. **Keys**: holding **S** shows the page as signed, in its place; **D** and **Shift+D** go to the next and the previous place; all of them are entries of the menu, too.
   F7 belongs to spelling (ADR 10807), N to the note (ADR 10829).
7. **It is quiet**: with nothing changed the strip holds plates and no flag; without a signature there is no strip.
8. **Neither printed, nor copied, nor exported.** The small pages of the panel carry a corner mark, drawn by the window.
9. **For a screen reader the strip is a list** of whole sentences, each with its page; a new entry is announced once, politely.

**Systems.** A column beside the page in each toolkit, and the overlay the windows already draw for a selection. **Beneath.** Places and kinds as data from
`viewer-core` (ADRs 11103 to 11105); windows hold no sentence. **Size:** 4 rounds over four windows. **Cost:** nothing before page one is shown.

**Scope.** In scope: the program's own layer, no mark in the document. **Answered** (`doc/questions/A2948`). Yes, on as delivered.

## Not chosen

*A time line of versions*, the runner-up: it shows nothing until somebody drags it. *A lens*: one must know where to hold it. *Shading what nobody signed*:
the whole page goes grey. *Colours per person*: a file does not say who changed it. The full list is `doc/products/signature-ideas.md`.
