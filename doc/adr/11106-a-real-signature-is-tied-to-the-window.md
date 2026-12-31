# 11106 — A real signature is tied to the window and answers a click

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3464. Clauses: ISO 32000-2 §12.7.5.5, §12.5.5, §12.8.1.
Built by ADRs 11427, 11428, 11490, 11491; what each leaves open stands in it.

Takes the place of ADR 10904, points 2 and 3; the rest of 10904 stands.

**Built** (ADRs 11427, 11428, 11490, 11491): points 1, 2 and 4, of point 3 what the line said already, point 5 for a document that is signed, and point 6 but for
the sentence of the help.

## Context

**Elsewhere.** Nine of the thirteen viewers that check by themselves hide the certificate's name, every one on a desktop among them [H-human]. A viewer of the same authors lays the
name over the box; they write that this does nothing against a box that was only drawn.

**How it goes wrong.** A box is a picture. One real signature beside one drawn box deceived 71.9 % of the people asked at first sight, and people familiar with
signatures more than others [H-human].

**Better in a specialised tool.** Browsers keep what they say outside the page [H-line].

**Ours.** Nothing marks a real one. A click does nothing (`crates/viewer-host/src/form.rs:119`).

## Decision

1. **Each real signature has a plate in the strip**, with the name from the certificate (ADR 10908), tied by a leader over the page's edge to a frame round
   its box. One without a box has its plate at the foot: *signed; no place on the page*.
2. **A click on box or plate** opens its card and darkens the whole page but for that signature. A page cannot do this to itself.
3. **The line names every real signer**, so that it decides alone where a page imitates all else. A page made to draw line, strip and leader itself was the
   hardest of those tried; the line above contradicts it.
4. **The box stays as its producer drew it**, whatever became of the signature. §12.7.5.5:

   > A PDF processor shall not incorporate the validation status of a signature (e.g. a checkmark for passed or an X for failed) into the appearance of the signature field.

   The old layers in such boxes (n0 to n4 [Q-layers]) are drawn as the appearance says and never switched. The card says *The tick was drawn by the document.*
5. **No full screen by the document's own wish** where it is signed or looks signed: there the line and the strip are gone, and a page could draw a whole false
   window. Today a document gets it unasked (`crates/viewer-host/src/presentation.rs:220`). A person may always go there.
6. **Paper carries nothing of this.** Before printing what is not what was signed the dialogue says so and offers *Print what was signed*. The help says that a picture of a
   screen proves nothing.

**Systems.** As ADR 11102. **Beneath.** The field's widget, one at most by §12.7.5.5. **Size:** 1 round after 11102.

**Scope.** In scope. **Left to the owner.** Point 5.

## Not chosen

*A round mark half outside the box* (10904's first form): a page draws the same, and nobody sees where a box ends. *Any mark inside the box*: the clause forbids it as part of the
appearance, and it can be imitated. *A secret picture chosen by each person*: asks everybody to set something up.
