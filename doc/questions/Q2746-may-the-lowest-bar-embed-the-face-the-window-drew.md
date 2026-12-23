# Q2746 — May `at-least-a-scan` embed the face the window drew, rather than the one this program ships?

Source: round 3245, 2026-12-23; finding 3245-C02, ADRs 2770, 2773, 2774, 9845.
Status: **open** — answered when `A2746-may-the-lowest-bar-embed-the-face-the-window-drew.md` exists beside this file. No merge
waits for it.

## The situation

A PDF may name a font and not carry it. The window then draws the text with a font of this machine, or with the one this program
ships. PDF/A requires the font to be in the file, so the converter puts one in.

- `as-shown` puts in the font the window used, where its licence permits. The archive looks as the screen did.
- `at-least-a-scan` and `state-every-loss` put in the shipped font, even where the window used another. The text stays text and
  the letters have other shapes. The report names the loss.

ADR 2774 chose the second answer when the profile was called `as-if-printed`, so that the result was the same on every machine,
and left any change to you. The definition of a profile now says that the archive shows what the screen shows, and that a
mitigation which keeps more at no other cost comes first.

## The question

1. **Use the window's font first under every profile that converts.** The shipped font goes in, with its loss named, only where
   the licence or the font's form does not permit the other. The cost: two machines with different fonts can write different
   archives of one file, as `as-shown` does today.
2. **Leave it.** The two profiles write the same letters on every machine, and the file and the README then say that this is why.

Recommended: 1. It follows your two sentences, and somebody who wants the same letters everywhere can still name the font.
