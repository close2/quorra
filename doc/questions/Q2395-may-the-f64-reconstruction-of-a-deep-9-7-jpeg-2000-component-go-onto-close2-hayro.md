# Q2395 — May the `f64` reconstruction of a deep 9-7 JPEG 2000 component go onto `close2/hayro`, and may a redaction guard a producer's two-input program?

Source: round 2894; ADRs 7357 and 7358; the owner's `doc/questions/A2357` and `A2246`.
Status: **open** — answered when `A2395-may-the-f64-reconstruction-of-a-deep-9-7-jpeg-2000-component-go-onto-close2-hayro.md` exists beside this file.

## 1. What is asked first

§12.5.6.23's refusal of an irreversible (9-7) `JPXDecode` component deeper than twenty-four bits
is the next one A2357 asks rounds to end. ISO/IEC 15444-1 states no integers for such a component
(E.1.1.2: the reconstruction parameter "can be arbitrarily chosen by the decoder"), so the test a
reader can meet is a reconstruction whose arithmetic adds less than a unit to one Formula E-6
admits. The decoder's `f32` misses that past 2^24; an `f64` path meets it. ADR 7357 has the reading.

It is built as one commit on the pinned fork revision `5184ea7b`, the way ADR 6165's exact decode
was: `doc/patches/hayro-jpeg2000-irreversible-f64-reconstruction.patch` (`git am` in a clone of
`close2/hayro` at `quorra/t88-patches`). It adds `Image::decode_reconstructed` beside
`decode_exact`, which is unchanged; the crate's 18 library tests pass, five of them new. A round
cannot push to the fork, so the tree cannot pin it.

Options:

1. **Push the commit to `close2/hayro` `quorra/t88-patches`** (and, if you wish, offer it upstream
   beside LaurenzV/hayro#1970). *Recommended*: the next round pins it and ends the refusal with a
   redaction test and the extraction proof, as ADR 6581 did after A2246.
2. **Keep the refusal**: a deep 9-7 component stays refused by name, and §12.5.6.23 keeps it among
   the reasons it is `departed`.

## 2. What is asked second

The other refusal A2357 leaves to rounds is a two-input calculator function under a function-based
shading the region meets (ADR 2528 serves one input with a stitching function; none divides two).
ADR 7358 (proposed) plans a Type 4 program with the producer's `/Domain` and `/Range` that tests the
point against the region's quadrilaterals and yields ADR 1124's constant inside them and, outside, runs
the producer's program body copied byte for byte. §7.10.5.1 gives a program "No procedures", so it
cannot call the producer's object as ADR 2528's stitching function does; the body must be copied. The
test invents no mark — it decides only whether the producer's marks are drawn — but ADR 1363 refused a
rewritten program as one "this build authored".

Options:

1. **The guard is on the near side of the authoring line**: a verbatim copy of the producer's program
   behind a test that invents no mark is structure, as ADR 2528's stitching dictionary is. *Recommended*:
   it removes every point of the region from what the function computes, which a clip alone does not.
2. **It is authoring**: the refusal stays, and §12.5.6.23 keeps it among the reasons it is `departed`.

Which does the owner want, for each?
