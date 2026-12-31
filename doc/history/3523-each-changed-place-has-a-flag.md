# 3523 — Each changed place has a flag

2026-12-31, `pdf-viewer-lane7`, `round-3523` on the join 99564f125, which brings round 3518's strip and round 3519's comparison together. The Qt, GTK and own-drawn windows show beside the page what was changed after a signature.

- **The flags** (ADR 11463). Once the signatures are checked, a window has the file compared with every signed version in the process of its own, the pages in view first, and again with what it saves. A changed sum has a flag at its height, *Not as signed*, *Signed was: "100"*, tied to a frame round the place. What nobody can see is dashed, what is on no page stands at the foot, many near one another are one, and a signature never loses its plate to a flag.
- **The quiet changes share one flag**, *Nothing unusual*, and are framed while its card is up. The brief asked for a flag each; ADR 11105 has them only where they are asked for.
- **The card** has the words then and now, after whose signature, and opens the signed version at the place. No picture of what was signed: the comparison sends none.
- **The line above the page** (ADR 11464) says the whole in one sentence, *at least* while pages are still looked at, and never that nothing was changed before the comparison ended.
- **Pages put in and not saved** hide the flags, and one flag says why.
- **A screen reader** is told of new flags once, and has them in the strip's list; F6 goes through them.
- **The typed name** (ADR 11466): the card of a signature says when `/Name` is not what the certificate has.
- **Found by looking at the pictures, not by a test**: Qt had the new sentence above the page and no flag, because a repaint there took only the page; and Qt's card hid its last line, *Now: "900"*, behind a scroll bar that stood only because it had taken the room itself.
- **Not built**: the small picture on a flag and on the card, the keys that hold up the signed page and go from place to place, the mark on the small pages. The confined windows, the C interface and the Windows window start no comparison; their commands stay dimmed.
- **The unasked sentence on a drawn signature stays out** (ADR 11465). Of 15830 files opened, 8 were told and 2 of them wrongly, sentences of running text; the bound was one in a hundred.

**Gates.** clippy with warnings as errors, rustdoc and the Windows lint are clean over the nine crates touched; their 4854 tests pass, and conformance 609 of 609. The drive's errands are green in the three windows, two of them new. The counted launch path is where round 3518 left it to a hundredth in every figure: the two rows of Q2949 lie under their bands as they did, 9460.449 and 3080.446. Its clocks were not run.
