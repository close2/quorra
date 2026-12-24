# 9940 — An edit made again reaches nothing outside the document

Status: accepted. Session 3264. Review 3263 finding C11 and the first of its two open notes. Amends ADR 9825 rule 2. Clauses:
ISO 32000-2 §12.6.4.3, §12.6.4.14, §12.7.6.4. Code: `KeptEdits::withholds`, `quorra-confined`'s `exchange.rs`.

## Context

A markup is made again as the drag that chose its text, so the press at the drag's start runs again, with the reader's levels off.
Only a link and a form submission were stopped. An action there could also import a file, open another document, extract an attached
file or play a clip.

## Decision

1. **While the list is sent, no event that would take the window outside the document is passed on**: opening an address, submitting,
   a wanted file, media and what operates it, an extracted file. The sentence at the end says that such things were not done again.
2. **A file supplied while the list is sent goes in an exchange of its own, and the window counts it as sent.** It answers what the
   dead worker asked, so the new one opens nothing with it. The winit window did not count it, so it kept the offer, and the next
   file that did open was read as this one: the wrong name on the window, and saves beside the wrong file. The GTK window was right
   already.
