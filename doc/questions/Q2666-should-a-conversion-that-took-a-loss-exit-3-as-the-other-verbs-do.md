# Q2666 — Should a conversion that took a loss exit 3, as the other verbs do?

Source: round 3166, finding 3166-A14; RFC 0002 section 4.4; ADR 3969; `crates/pdf-transform/src/lib.rs`
(`Report::exit`).
Status: **open** — answered when `A2666-should-a-conversion-that-took-a-loss-exit-3-as-the-other-verbs-do.md`
exists beside this file.

## Recommendation

**Yes: exit 3 where the conversion took a named loss** (option 1). A script that reads only the status then
learns that the archive holds less than its source, `--quiet-warnings` still gives 0, and the converter
answers a removed signature as the four other verbs do.

## What the round found

RFC 0002 section 4.4 gives 3 the meaning "success with warnings", output written. ADR 3969 uses it for a loss:
`split`, `merge`, `pages` and `optimize` warn and exit 3 for every signature the output no longer states.
The PDF/A converter puts nothing in the report's warnings, so a conversion that removed signatures,
annotations or metadata exits 0, as one that lost nothing does. The loss is in the report and the JSON only.

## The options

1. **Exit 3 where a named loss was taken.** Cost: a profile that grants losses will exit 3 on many documents,
   and a script that treats any status but 0 as failure must pass `--quiet-warnings`.
2. **Exit 3 only for a loss the profile did not grant by name**, such as one a default takes. Quieter, but a
   script cannot tell a lossless archive from a lossy one.
3. **Leave 0**, and write into RFC 0002 that a granted loss is not a warning. Then ADR 3969's four verbs
   and the converter differ on purpose, and the RFC says why.
