# Q2783 — Which other files nobody can open may an envelope hold?

Source: round 3282, 2026-12-24; `doc/questions/A2750`, ADR 10022.
Status: **open** — answered when `A2783-which-other-files-nobody-can-open-may-an-envelope-hold.md` exists beside this file. No merge
waits for it.

## The situation

You agreed that a profile may ask for an envelope: a one-page PDF/A-4f file that says what arrived, with the file inside. You agreed
to it for three kinds of file: one whose password nobody has, one that is no PDF, and one without a page. It is built for those.

Other files end the same way, and the converter refuses them:

1. A PDF encrypted for a person's certificate, where nobody here holds the key.
2. A PDF encrypted by a method this program does not know.
3. A PDF so damaged that no list of its pages can be read.

For a company they are the same case: the file arrived, and nobody can read it.

## Options

1. **All three may have an envelope**, with a sentence of their own for why. A profile that asks for envelopes gets one for every
   file that gave nothing to draw. The cost: the third kind can come from a fault of this program, and an envelope might hide it. The
   report still lists each as needing a person.
2. **The first two only.** The third stays a refusal, so that a damaged file is always looked at.
3. **None.** The three kinds you named are enough.

## Recommendation

**Option 1.** An envelope never takes a file off the list that needs a person, so nothing is hidden, and a company that asked for one
archive for each arrival gets it.
