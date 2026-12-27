# Review 3448 — What a document says, written within the bounds

2026-12-27. A read-only audit of round 3417 (`4e5a59907`, 110 files, ADRs 10626 to 10631) by a reader who did not write it: names,
strings and numbers past PDF/A-2's bounds, deep nesting, inks of two definitions, counted characters, the envelope, and the tests that
changed. It was worked in the worktree `pdf-viewer-audit3448` at that commit. Nothing was built and no test was run: the findings rest on
the code read, and each names the test a fix round writes first. Times and sizes in them are estimates.

Findings: [findings.json](3448-within-the-bounds-audit/findings.json). **1 high, 5 medium, 4 low.**

| id | severity | what | group |
|---|---|---|---|
| 3448-C01 | high | A gradient or a tiling in a part moved into a form is drawn in another place, and every profile says that nothing was lost | G1 |
| 3448-C02 | medium | An integer in a number tree, or one that is an object of its own, becomes a real and is called lossless; a page loses its structure | G2 |
| 3448-C03 | medium | A number changed in a page's content is not in the file's history, and the report gives neither its place nor its value | G2 |
| 3448-C04 | medium | Past 256 KB of old names the whole document is refused, for a loss nobody chose and with no word of the bound | G2 |
| 3448-C05 | medium | Each form states the page's whole resources again, up to 4096 times | G1 |
| 3448-C06 | medium | 100 000 arrays of one ink ask for some 25 million comparisons from nothing | G3 |
| 3448-C07 | low | A button's icon and a default appearance held as an object keep the old name | G2 |
| 3448-C08 | low | A page with its content in several streams is refused for a marked sequence it does not have | G1 |
| 3448-C09 | low | Two whole strings kept under one key: one of them goes | G2 |
| 3448-C10 | low | With the simulation of a press on, a renamed ink can change what a screen shows | G3 |

**The patch should not be gated before C01 is mended.** It changes what a page shows, under `refuse-any-loss` too, and nothing says so.
The smallest mend is a few lines: a deep part that selects a pattern after a `cm` is left as one that does not stand by itself. C02
and C03 are small and belong in the same pass, because each makes a file say something untrue about itself. C04 to C10 can follow.

## The findings that matter most

**3448-C01.** ADR 10629 moves `q … Q` past level 28 into a form and argues that `Do` does what the pair did. That holds for the graphics
state. It does not hold for patterns: ISO 32000-2 §8.7.2 places a pattern in the default space of the content stream it is used in, and
"if a pattern is used within a form XObject [...] the pattern matrix maps pattern space to the form's default user space". On the page the `cm`
operators above had no effect on the gradient; in the form they all have. This reader follows the clause, so the difference
shows in its own window. The new test nests under sixty `cm` and paints plain greys.

**3448-C02.** The profile that takes no loss writes `5000000000.` where a number tree's key has to be an integer, and calls that nothing.
Where a loss is accepted, the page's key is clamped and the tree's is not, so the two no longer meet.

## The seven questions of the brief

1. **Shown or stated, and nothing said.** C01, C02, C03, C09. Two long names stay two, by reading: one map serves objects and content, and
   every new spelling is held against the names the file has. Role maps, class maps, name destinations and appearance states follow. Not
   followed: C07's two places. Scripts and XFA packets hold strings and not names, so nothing there breaks by a renamed name.
2. **The profiles** (doubt 1). The choices are the owner's words as I read them: the names, strings and inks that lose only a label are
   taken by six profiles, a changed number by the three that promise the window's picture, the plain cuts by none and offered in every
   file. The costs stand in each file. Three sentences are not true: "neither loses anything" of an integer (C02), "the report
   naming what each was" of a number in content (C03), and no file mentions C04's bound.
3. **Nesting.** Colour, line, clip, font and the other text state, marked content, optional content, a soft mask set inside, and transparency
   hold: a form without a `/Group` is no group, so its objects are composited one by one. Resources hold. Patterns do not (C01).
   Time is bounded, size is not (C05).
4. **Inks.** `Colorants` and `MixingHints` follow, and shared dictionaries are written into each space. `All` and `None` are right by
   §8.6.6.4. An image's or a shading's space is an array like any other and follows. The halftone keyed by an ink (doubt 2) loses its
   entry for the renamed ink, on a press alone, and the ADR says so; accepted. The work is C06, the simulated press C10.
5. **Counted characters and identifiers.** One function answers for the map written again, the map beside an encoding, the font drawn again
   and the text under a picture. Each states the loss with the font and the number of codes, in the report and in the history. Where the
   count itself can be kept, nothing is written as the file's. No finding. The identifier past 65 535 goes with a route that existed.
6. **The envelope.** The kinds follow the error of opening, and a bound has an error of its own that gets none. A certificate that was given
   and cannot be used gets none. "It opens in another program" is allowed for in the words. No finding. One thing to know: an error
   `pdf-syntax` gains later counts as a damaged file until it is named (`Unopened::of`), so a new bound with a new error would get an envelope.
7. **The tests that changed** (doubt 4). `archive.rs` turns `Refused` into `Unauthorised` at three places and still finds that nobody
   chose. The census of widths compares by value, which is what it is for. The nesting fixtures got half a marked sequence and still hold
   the picture. `profiles.rs` lost two rows that are no difference any more. One thing is gone: no test of a shipped profile holds
   any longer that a `supply` with a `winner` warns of the changed colour.

New tests that pass with the fix taken out, by reading: in `a_deep_part_that_ends_a_marked_sequence_is_left_to_the_picture` both halves do,
as they should. The others would be red. What no test holds: a pattern in a deep part, a number tree, the history of a number changed in
content, more old names than the bound, and content in several streams.

## Seen and not filed

- A string cut in a name tree and told apart by `~2` can stand out of the order §7.9.6 asks for. It takes two keys of more than 32 767 bytes
  with one beginning.
- An ink that is no UTF-8 and is defined twice can be given the name that another such ink becomes in UTF-8, if that ink is
  already called like the first with ` (2)`.

## What was read

Whole: `limits.rs`, `nesting.rs`, `inks.rs`, `integer_reals.rs` but for its older unit tests, `to_unicode/unknown.rs`, the walk in
`hexadecimal.rs`, the ADRs, the new tests of values and inks, and the commit's changes in `prepare.rs`, `lib.rs`, `rewrite.rs`, `envelope.rs`,
`fenced.rs`, `decision.rs`, `redrawn.rs`, `pdf-syntax`, `pdf-model` and `pdf-font`. In part: the profile files (every changed answer,
the comments of five files), `report.rs`, `statement/`, `sites.rs`, `by_code.rs`, the pattern and form code of `pdf-model`, `colourants.rs`.

Not read: `counted_characters.rs` beyond its list of tests, `remedies.rs` beyond the winner, the ledger rows, the teaching stages, `doc/pdf-a-mitigations.md`
beyond the lines that cite the new ADRs, and the merge onto train AB, which is round 3449's.
