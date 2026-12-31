# The signature layer: what was changed, and which signature is real

By round 3464, 2026-12-28, at the project owner's wish. The strip, the plates of signatures and of drawings, the flags of what was changed, the card and *Is This Signed?* are built (ADRs 11427, 11428, 11463, 11464; over the C interface and in the Windows window ADR 11471); so are the keys **D** and **V** (ADRs 11508, 11509) and the violet frame of an earlier version (ADR 11507); the small pictures and the two versions beside each other are not, and the unasked line on a drawn signature stays out by its own bound (ADR 11465). ADRs 11102 to 11108 hold the decisions, [`signature-ideas.md`](signature-ideas.md) the
ideas it was chosen from, [`signing.md`](signing.md) the study beneath. Words the program shows are in italics. All names are made up.

Two needs, one answer:

1. **Something was changed after signing**: show it on the page, at its place, without being asked.
2. **A frame says "digitally signed"**: show which frame is a signature and which is a drawing.

## The whole in one picture

```text
 ┌──────────────────────────────────────────────────────────────────────┐
 │ !  This is not what Anna Berg and Jonas Vale signed.                 │ ← the line (the window's)
 │    1 place on page 1 is different.   [Go there] [Show what was signed]│
 ├───────────────────────────────────────────────────┬──────────────────┤
 │   Rental agreement                                │                  │
 │   The rent is ┌─────┐ euro a month.               │ ! Signed was:    │ ← a flag (a change)
 │               │ 900 │─────────────────────────────┼─  [ 100 ]        │
 │               └─────┘                             │                  │
 │   ┌───────────────┐                               │ ✔ Anna Berg      │ ← a plate (a signature)
 │   │ Digitally     │───────────────────────────────┼─  signed; an     │
 │   │ signed by …   │                               │   earlier version│
 │   └───────────────┘                               │                  │
 │                    the page: the document's       │ the strip: ours  │
 └───────────────────────────────────────────────────┴──────────────────┘
```

**What stands in the strip is ours; what stands on the page is the document's.** That is the one sentence a person has to learn, and no document can
break it, because no document can draw outside its page.

- **The line** is ADR 10900's: who, what about this page, what to do.
- **The strip** is a column of the window, right of the page, beside the scroll bar. It is there only when there is something to stand in it. In a wide
  window it takes margin that was empty; in a narrow one it holds shapes without words.
- A **plate** is a signature, a **flag** is a change. A **leader** runs from it across the page's edge to a **frame** round the place. It passes beside
  the frames of others and beneath the words behind it (ADR 11504). Leader and frame keep one thickness at every zoom. The frame is never filled: nothing lies over the text.
- Shape, word and colour say the same thing: seal with tick (good), triangle with ! (look), octagon with × (do not rely on it), diamond with ?
  (signer not known), square with i (for information), dashed ring (no signature). Any one of the three may be missing to a person's eye.

**One click** on a flag or plate opens a card: two pictures, *Signed* and *Now*, and when it was changed, by which signatures. The rest of the page goes darker.
**Holding V** shows the page as it was signed, in place; letting go brings today's back. What blinks was changed. **D** goes to the next place, **Shift+D** to the one before.
The layer goes off and on in *View*; the line stays.

## What a person sees

| the document | line | in the strip |
|---|---|---|
| no signature, nothing that looks like one | none | no strip: the window is as it is today |
| signed, nothing since | ✔ *Signed by Anna Berg and Jonas Vale. You see what they signed.* | two plates |
| form filled in as its author allows | ✔ *Certified by Anna Berg, who allows filling in. 1 field was filled in, nothing else changed.* | plate; the field stands in its card |
| a harmless comment | i *Signed by Anna Berg and Jonas Vale. 1 comment was added afterwards; it covers nothing.* | plates, a small blue flag |
| page written anew, same look | i *Page 1 was written anew after Anna Berg and Jonas Vale signed. We found no difference in what it shows.* | plates, a blue flag at the foot |
| **100 became 900** | ! *This is not what Anna Berg and Jonas Vale signed. 1 place on page 1 is different.* | amber flag *Signed was:* and the picture *100* |
| **changed between two signatures** | ! *Jonas Vale signed what you see. Anna Berg signed another version: 1 place on page 1 is different.* | one plate good, one amber; the flag |
| a comment over the price | ! *A comment added after Anna Berg and Jonas Vale signed covers part of page 1.* | flag *Under the comment:* and what is there |
| hidden text comes to light | ! *This is not what … signed. 1 place on page 1 is different.* | flag *nothing to be seen here* |
| white text on white | ! *Text that cannot be seen was added to page 1 after … signed.* | flag with a dashed frame; the card reads out the words |
| a script added | ! *You see what … signed. A script was added to the file afterwards; it did not run.* | flag at the foot, *Not on the page* |
| a field that shows one thing and says another | ! *The field "IBAN" was changed after Anna Berg signed, and its picture on the page is still the old one.* | dashed frame, both values in the card |
| page added | ! *Page 1 is what … signed. Page 2 was added afterwards.* | the new page framed whole |
| page taken out | ! *A page that Anna Berg signed is missing: it stood after page 1.* | a flag at the gap, and a note there |
| **the signed bytes were altered** | × *Do not rely on this: what Anna Berg signed was altered or damaged. Nobody can tell where.* | red plate, no flag, and the reason for that |
| signer not known | ? *Unchanged since it was signed. Who signed is not confirmed; the certificate says "Anna Berg".* | plate with ? |
| **a drawn frame, no signature** | ◌ *This file holds no digital signature. What looks like one on page 1 is part of the page.* | dashed plate *No signature here* |
| **one real, one drawn** | ! *Signed by Anna Berg, and by nobody else. The frame with "Jonas Vale" on page 1 is part of the page.* | one plate, one dashed plate |
| a place to sign, drawn as signed | ◌ *This file holds no digital signature. The box on page 1 is a place for one, and nobody has signed there.* | dashed plate |
| real, but the box names somebody else | ! *Signed by Jonas Vale. The box on page 1 does not carry this name.* | amber plate; the card quotes the box |
| real, without a picture | ✔ *Signed by Anna Berg. You see what was signed. The signature has no place on the page.* | plate at the foot |

## The hard cases, judged

**Which version is the baseline?** Each signature whose sum is right and whose arithmetic holds is one, not only the last. That is the case found by trying:
in document 22 the price was changed *between* the two. Both signatures are good, and against the last one nothing differs. A program that compares
with the last signature alone is silent about it.

**Several signatures and changes mixed.** A flag belongs to an interval: *changed after Anna Berg signed and before Jonas Vale signed*. No colours per
person, which would say who did it; the file does not know. More than three plates at one height fold into one with a number.

**Allowed or forbidden.** Allowed and visible is quiet; allowed and *covering signed text* is amber (the published attacks use what is allowed); forbidden by
the author is red (ADR 10907).

**The sum does not fit.** Then the comparison has no trustworthy side. In document 40 it even reported *no differences*, for both versions are cut from the
same altered bytes. So no place is marked, and the strip says why. If an earlier signature is whole, that one stays a baseline and its flags are shown.

**Damage** and falsification look alike to a sum. The words name both and accuse nobody.

**Where our own reader fails.** The first run of the experiment had no picture decoder and called two blank scans equal. Where any part of a page could
not be drawn: *Part of page 1 could not be drawn here, so we cannot say whether it is as signed.*

**A scan.** The same scan stored anew differs in 474 009 dots by a hair and in none by much, but at double size four lone dots passed the threshold. Dots
count only in groups. One changed digit in a scan was found.

**A thousand pages.** Objects say which pages can have changed; only those are drawn, those in view first. Until it is through, the line says *at least 3
places*. Document 32 (one digit on page 734) took 53 ms to compare, 25 ms for the list of pages, and about 0.07 s for each version of the one page.

**Start.** The layer asks after page one is shown, in the locked process, and costs page one nothing. A file without a signature costs it one look.

**Blind, colour-blind, by keyboard.** The strip is a list with a heading; each entry is a full sentence with page and place; new entries are announced
politely, once. Everything a click does, *Enter* does.

**Phone or narrow window.** The strip keeps its shapes (44 dots wide), the card comes from below. *Hold* is a button.

**Full screen** takes line and strip away, and our program lets a document ask for full screen (`crates/viewer-host/src/presentation.rs:220`). Then a page can draw a
perfect false window. So a document that is signed, or looks it, does not get full screen by its own wish; a person can always ask for it (ADR 11106).

## Which signature is real?

### Do people trust the frame?

Yes. Heher, Pichler and More, *What You See Is (Not) What You Got* [H-human], November 2026: of 23 viewers 13 check by themselves, and nine of
these, every one on a desktop among them, hide the certificate's name. Five of six trials at a hospital and a town hall got through. 584 people online were shown three frauds:

| | deceived at first | after thinking |
|---|---|---|
| a real signature, and a second one that is drawn | 71.9 % | 57.3 % |
| a real signature whose box names somebody else | 61.6 % | 51.8 % |
| no signature, a drawn box | 35.0 % | 29.9 % |

People *very familiar* with signatures were deceived **more**. Those who saw through the third often did so because a banner was *missing*, or a click did nothing.
Seven of nineteen who used Chrome thought it had checked; it does not. The authors advise showing the certificate's name, and saying so where a viewer
checks nothing; nobody has tested yet whether that helps. Two programs got a published fault for showing the typed name instead of the certificate's
[H-edge, H-nitro]; **ours does the same today** (finding F2, ADR 10908).

### What we do today

The program as built says **nothing at all** about files with one or two drawn frames, an empty field drawn as signed, a frame that is a link, and a page that
imitates marks. Where one signature is real and one drawn, it says *signed by an unnamed signer* and not a word on the drawing. A click on any
signature does nothing. In files 21 and 22 it tells the changed page as unchanged (F1).

### What a page cannot imitate

Each means was tried against a page made to fake it.

| means | the best fake | result |
|---|---|---|
| a tick or colour in the box | draws the same | **worthless** |
| a mark half outside the box (ADR 10904's first form) | draws the same, box and all | worthless at rest: people do not see where the box ends |
| a mark of one size at every zoom | draws it | shows only while zooming |
| something over the page's edge | a page as wide as the window | good, unless the page fills the window |
| **leader into the strip** | draws strip, leader and plate on a wider page | **the best at rest**: our own strip still stands beside it |
| an answer to the pointer | a link gives a hand and an address | weak alone |
| **the page goes dark but for the signature** | a page cannot darken itself on a click without a script, and scripts are off | **the best on demand** |
| **the certificate's name in the line** | the page has no line | **decides**, even where all else is imitated |

So a real signature gets three things together: its name in the line, a plate tied over the edge to the frame, and an answer to a click. The hardest
fake (document 63) draws all of it and does look right at a careless glance; what contradicts it is the line above, so that line must be able to stand alone.

### What is said of a false one, and when

**Silence is not enough**: a third of the people were deceived by a box with no signature behind it. So:

- **A frame that reads like a signature is told, in the calm grey and never red**: *This file holds no digital signature. What looks like one on page 1 is part
  of the page.* The card: *This is part of the page. It may be the picture of a signature made in another file, for example before it was printed or
  put together with others. Whoever sent this can send you that file.*
- **How it is noticed**: a line of text that *begins* with the phrase the usual programs print (*Digitally signed by*, *Digital unterschrieben von* and so on, nine
  languages tried), where no signature's box stands; or a signature field, empty, that has a picture. In our files it caught every one of the frames
  and passed over the sentence that merely speaks of signing. **How often it is wrong on real files was not measured**; the building round does.
  Being wrong is mild, for the sentence stays true: the file does hold no signature.
- **What it cannot notice**: a frame that is a picture, or a language we do not know. So ***Is this signed?*** stands in the menu of every
  document and always answers.
- **A word is never** *fake*, *forged* or *false*. Most such files are honest prints.

### The box itself

ISO 32000-2 §12.7.5.5 settles it:

> A PDF processor shall not incorporate the validation status of a signature (e.g. a checkmark for passed or an X for failed) into the appearance of the signature field.

So the box of a broken signature **stays as drawn**, and our word stands beside it. The old layers in such boxes (background, unknown, name, invalid,
text; called n0 to n4) are drawn as the appearance says and never switched by us; a tick that old programs left there is told as the document's when a person
clicks: *The tick was drawn by the document.*

### On paper and in a screenshot

Paper carries the producer's page and nothing of ours; a printed signature proves nothing and we do not add a mark that would look as if. Before printing something
that is not what was signed, the dialogue says so and offers *Print what was signed*. A screenshot can be painted whole, strip and line included. Only the
window in front of one, touched, answers. The help says so in one sentence.

## What is never said

| never | because |
|---|---|
| who changed it | the file does not say |
| *nothing was changed*, *unchanged*, of a page, unless every comparison ran | it was finding F1 |
| *no difference* where something could not be drawn | two blanks are equal |
| *valid* in the line | it is about a version; people hear *this page* |
| *only these places* | a comparison finds what it looks for |
| *safe*, *genuine* | nobody checked the content |
| *fake*, *forged* | we do not know, and it accuses |
| that unmarked places are good, when a signature is broken | nobody can tell |
| the document's own words in our kind of card without *the document says* | it would speak with our voice |

## What the experiments showed

Thirty-eight made documents; each signed version against the present one. ● finds it, ○ does not.

| trick | objects | strokes | words | dots |
|---|---|---|---|---|
| 100 became 900 (21) | *something* | ● | ● the whole number | ● one digit |
| page set anew, same look (23) | *something* | ○ rightly | ○ rightly | ○ rightly |
| page set anew, one number changed (24) | *something* | ● | ● | ● |
| another font, same bytes (27) | *something* | ● | ● | ● |
| layer switched on (28), cover taken off (34) | *something* | ● | ○ | ● |
| white on white (39) | *something* | ● | ● | ○ |
| script, attachment, title (25, 26, 38) | ● | ○ | ○ | ○ |
| value under an old picture (29) | ●, but ranked as *permitted* | ○ | ○ | ○ |
| comment over the price (42), if comments are drawn; the page's own content is the same | *a comment* | ● | ● | ● |
| page added or taken out (30, 31) | ● by the list of pages | | | |
| a digit in a scan (36) | *something* | ● | ○ | ● |
| signed bytes altered (40) | ○ | ○ | ○ | ○, only the sum tells |

**No single way finds all.** Objects tell *that*, and which pages to look at; words, strokes and dots tell *where* (ADR 11103). *Strokes* are the marks our
renderer is told to draw.

## On each system

| | line | strip | leader and frame |
|---|---|---|---|
| Windows | information bar | a column of the window's grid beside the page | the window's overlay over the page |
| macOS | a bar under the toolbar | a view beside the scroll view | the same overlay; the plain window until there is a Mac to look at |
| GNOME | banner | a box beside the scrolled page | the same |
| KDE | message widget | a widget beside the scrolled page | the same |

The windows get data and never sentences; words live in one table for translation.

## Mock-ups

In `~/scratch/agent/products/r3464/mockups/`, opened from disk in a browser: `index.html` leads to `layer.html` (18 documents), `signatures.html` (12) and
`ideas.html` (four of the other ideas). The pages in them were drawn by our renderer from the made documents. **Nobody has been watched using them.**
Before the strip is built, five people who are not programmers should each get six of the documents and one question: *would you pay?*

## Runner-up

The **time line**: a row of versions under the line, each with its signer, to drag along while the page follows. It tells a contract with five signatures
and four fillings-in better than any layer. It lost because at rest it shows nothing. It fits later under the panel of ADR 10903, with no change to
this design.

## Effect on the plan

| stage | before | after | what |
|---|---|---|---|
| 0 | 14 | 15 | every good signature is a baseline, in words (11104) |
| 2 | 36 | 47 | strip and plates 4 (11102), finding places 3 (11103), loudness and words 1 (11105), the real one 1 (11106), the drawn one 2 (11107) |
| 8 | 40 | 38 | mark on the box (10904) and the pictures of 10905 are done by then; the box that names another, 1 (11108) |

Ten rounds more, none taken from another feature. It comes in stage 2, and not in 8, because a person who receives a signed file needs it long before one signs.
