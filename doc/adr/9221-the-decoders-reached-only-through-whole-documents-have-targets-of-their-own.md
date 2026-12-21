# 9221 — The decoders reached only through whole documents have targets of their own

Session 3127. Status: **accepted, built** (`fuzz/fuzz_targets/`: `filters.rs`, `icc.rs`,
`type1_program.rs`, `font_collection.rs`, `iso_8601.rs`, `geospatial_wkt.rs`; their `fuzz/seeds.sh`
arms and `fuzz/seed_decoders.py`; their `doc/verify.md` lines). Review 2307's S13. Context:
`CLAUDE.md` principle 3; ADR 1439; ISO 32000-2 §7.4, §8.6.5.5, §9.6.2, §7.9.4.

## The question

Decoders of document bytes were fuzzed only through the whole-document targets, which spend most of
their inputs on syntax before a filter, a profile or a font program sees a byte: the §7.4 filters
(Flate, LZW, ASCIIHex, ASCII85, RunLength and the predictors), ICC profile parsing, the Type 1
program reader, TTC face extraction, the ISO 8601 date reader and the geospatial WKT parser. Two
network decoders had no target at all: IPP replies and `viewer_host::submit`'s answer handling.

## The decision

**A target for each document decoder, driving its public entry points directly, with what the
decoder promises asserted** — a filter's output within its budget and the whole and pumped routes
equal where both finish, a parsed profile's colours finite and in range, a collection's face never a
`ttcf`, each answer the same on a second read. Each is seeded by its own recipe and has its
`verify.md` line, which `fuzz_workspace` holds it to.

**The two network decoders are not given targets here.** `submit`'s answer handling is a private
function over a `ureq` response, and the IPP reply is parsed by the `ipp` crate inside private code
that needs a live client; neither has an entry point that takes bytes. A target needs a public
function in `viewer-host` that takes the reply's bytes, which is a change to that crate's surface
and left as the remaining half of S13.

## Consequences

- `skrifa` and `pdf-colour` join the fuzz workspace's dependencies, for the Type 1 target's pen and
  the ICC target.
- Five targets ran sixty seconds each from their seeds with no finding; `type1_program` is built and
  linted, and its seeds come from walking the document census, which is long.
