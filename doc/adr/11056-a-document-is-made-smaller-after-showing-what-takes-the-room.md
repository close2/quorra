# 11056 — A document is made smaller after showing what takes the room

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3462.
Clauses: ISO 32000-2 §8.9.5.1, §7.4.9, §8.3.3. Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** Acrobat: *Menu > Save as Other > Optimized PDF*, a dialogue with a page each for pictures, fonts, transparency, objects thrown away and
clean-up, and *Audit space usage*, a table of kinds and shares [adobe-opt] [a-space]. SumatraPDF: one dialogue with the same shares above and three
settings below, *same quality*, 150 dots an inch, 75 [su-xcomp]. Stirling: a slider from 1 to 9, or a size to aim at [st-compress].

**How it goes wrong.** Nobody knows what 5 of 9 will do to a scan until it is done. A file gets larger, which SumatraPDF saves with a warning. Acrobat's
dialogue asks things that few can answer.

**Better in a specialised tool.** mutool for choice, by kind of picture and only where smaller [mutool-clean]; cpdf lists pictures below a resolution [cpdf].

**Ours.** Lossless rewriting: 19.2 MB became 18.2 MB in the run here (qpdf 18.0, cpdf 17.0). Pictures can be written again with less quality;
**lowering their resolution is refused by name** (`crates/quorra-transform/src/bin/quorra-transform.rs:2522`), since the size a picture has on the page is
needed for it. No account of what takes the room.

## Decision

1. ***Document > Make smaller…*** shows first a bar with the shares: pictures, fonts, page contents, attached files, the rest; a click on a part lists the
   largest ten with the page they are on.
2. **Three choices**: *Lose nothing* (chosen); *Good for the screen and the office printer* (pictures above 225 dots an inch become 150); *As small as
   can be read* (110). Under *More*, the figures by kind.
3. **The size is measured, not guessed**: it is made in memory with a stop, and each choice shows its size as soon as known. Under it the worst picture of
   the document, old and new one over the other (ADR 11054).
4. A picture is only replaced where the new one is smaller. If the whole is not smaller, there is nothing to save and the dialogue says so.
5. A picture used at several sizes is counted at its largest. A mask is reduced with its picture. One-bit scans stay as they are.
6. **Command line**: `optimize --images downsample=150,above=225,quality=80`; `optimize --what` prints the shares and writes nothing, also as JSON.
7. A signed document says that the copy will carry no valid signature.

**Systems.** None.

**Beneath.** The drawing walk gives each picture's matrix at each place (§8.3.3), hence its resolution; then `crates/pdf-transform/src/optimize_images.rs`.

**Scope.** Optimising is named as in scope. The lossy pass is off unless chosen, as today.

**Size.** 4 rounds: the walk and the shares 2, the window 2.

**Left to the owner.** Nothing.

**In charge.** This ADR for a whole document; ADR 10813 for one picture on the page. Both use one walk that finds the size a picture is shown at.

## Not chosen

- *A size to aim at*: it hides the only question, what the pictures look like. The three sizes are there to choose from.
- *Leaving out fonts*: the page then depends on the reader's machine.
