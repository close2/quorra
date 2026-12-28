# 10811 — A picture is replaced, cropped and turned where it stands, here or wherever it is shown

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §8.9.5, §8.5.4, §8.9.6, §14.9.3. Stands on 10810.

## Context

**Elsewhere.** A click on the picture, then flip, turn, crop, replace, forward, back [A-image] [F-manual] [N-image]. PDF-XChange puts the new picture
at the old size and asks *this place only*, or every place where the same picture stands [X-images].

**How it goes wrong.** A new picture of another shape is squeezed. A crop is only a clip, and what was cut stays in the file. A logo changed on page 1
is the old one on the other forty.

**Better in a specialised tool.** Page layout programs keep a *frame* and the *picture in it* apart: one drags the picture behind the frame, or has it
fitted without squeezing [P-affcrop] [P-fit]. It answers crop and replace together.

**Ours.** The batch tool takes pictures out (`crates/pdf-transform/src/images.rs`); redaction cuts pictures sample by sample (`redact/images.rs`). A
window can copy no picture and change none.

## Decision

1. **Hold the picture; the bar has** *Replace…*, *Crop*, *Turn*, *Flip*, *Save picture…*, *Copy*. A file dropped on a held picture replaces it.
2. **A frame and what is in it.** A replacement fills the frame's width or height without squeezing; double click, and it is dragged behind the frame,
   corners size it. That mode *is* the crop, for old pictures too.
3. **Where else is it shown?** If the same object stands in more than one place, the bar says *also on 39 other pages* with *Here* and *Everywhere*;
   *Here* copies the reference, *Everywhere* changes the object once.
4. **The crop is a clip** (§8.5.4), so it can be widened again. The bar has *Throw away what is outside*, which cuts the samples as redaction does,
   and says it cannot be undone after a clean copy.
5. **What the picture was goes on being true**: its colour space where the file demands one (a file that says PDF/X or PDF/A is told what the new
   picture breaks), its mask, its place in the structure. Its alternate description is shown and asked for again, for it now describes another picture
   (§14.9.3).
6. **A JPEG goes in as it is**; other kinds without loss. Nothing is made smaller unasked (10813).

**Systems.** The clipboard's picture kinds of each system; drop from the file manager.

**Beneath.** 10810; the encoders exist. Decoding a file that a person chose happens in the confined worker. **Size:** 3 rounds.

**Scope.** A picture put in by a person is new marks: the sentence of 10800 would add *or replaced*.

**Left to the owner.** Nothing.

## Not chosen

*Filters, brightness, removing a background*: that is 10812's other program. *Making pictures from words*, as Acrobat's Express does: not what a page
editor is.
