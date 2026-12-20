# Q2608 — Should `keep-everything` keep an annotation's rollover and down appearances as attachments at PDF/A-4f and 4e?

Source: round 3108; ADRs 1234, 1285, 9062; `doc/profiles/keep-everything.toml`; `doc/pdf-a-mitigations.md`'s entry
for `annotations/appearance-dictionary-holds-only-normal`.
Status: **open** — answered when `A2608-should-keep-everything-attach-the-rollover-and-down-appearances-at-4f-and-4e.md`
exists beside this file.

## Recommendation

**Answer the row `stop` at 4f and 4e as everywhere else, and build nothing** (option 1 below). The catalogue entry
already says the attachment "is almost certainly not worth doing", and keeping the streams faithfully needs a file
format this tree would have to choose.

## What the round found

ISO 19005-2 and ISO 19005-4 section 6.3.3 let an appearance dictionary hold only `/N`. ADR 1234 built the `discard`:
`/R` and `/D` go, and §12.5.5's Table 170 makes the value of `/N` what a reader draws in those states. `keep-everything`
never discards, so it answers `stop` at four targets and, at 4f and 4e, `preserve` with `keep = ["attach"]`. That
`preserve` is not built. Of the unbuilt `preserve` and `supply` rows of `doc/todo/66`, it is the one reaching the most
documents: 46 pdf.js and `doc/corpora` documents and 6 of the veraPDF corpus fail the requirement
(`examples/archive_unbuilt --who`, this round).

Keeping a rollover or down appearance means keeping a form `XObject` together with the resources it names. An embedded
file is a byte string, so the round would have to choose one of these:

- a one-page PDF whose page draws the appearance at its `/BBox`: readable by any viewer, and a document this program
  assembles from the producer's objects, which is on the near side of the authoring line as extraction;
- the objects in ISO 32000-2 clause 7's syntax, as the transfer functions' history entry writes them (ADR 1964): no
  viewer draws it.

Neither is a rollover or a down state again. The interaction those appearances served is one no printed page carried
and no archive reader will trigger, which is the catalogue entry's reason for calling the `discard` the cheapest
authorised loss in the catalogue.

## The ask

What should `keep-everything` state at `annotations/appearance-dictionary-holds-only-normal` for 4f and 4e?

1. **`stop`, as at the other four targets** (recommended): the profile refuses a document with an interaction
   appearance rather than lose or reshape it, and nothing is built.
2. **Build the attachment as a one-page PDF per appearance**: the most readable keeping. It is the largest build: a
   document composed from the producer's form and its resources, held to ISO 19005-4 section 6.9's 4f rules.
3. **Build it as clause 7 text**: the smallest build, keeping data that no viewer draws.
