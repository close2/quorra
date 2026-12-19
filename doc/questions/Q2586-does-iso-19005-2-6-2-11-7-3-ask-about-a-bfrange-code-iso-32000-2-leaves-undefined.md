# Q2586 — Does ISO 19005-2 section 6.2.11.7.3 ask about a `bfrange` code that ISO 32000-2 §9.10.3 leaves undefined?

Source: round 3075 (audit 2331 finding N03), filed by round 3086; ADR 8799; `crates/pdf-font/src/tounicode.rs`
(`Span::defined_high`), `crates/pdf-archive/src/table/fonts.rs` (`private_use_codes`,
`fonts/actual-text-covers-private-use-characters`).
Status: **open** — answered when `A2586-does-iso-19005-2-6-2-11-7-3-ask-about-a-bfrange-code-iso-32000-2-leaves-undefined.md`
exists beside this file.

## What the round found

ISO 32000-2 §9.10.3 increments a `beginbfrange` string destination by its last byte, and that byte "shall not be
incremented past 255; otherwise, the result of mapping is undefined". Since ADR 8799 a scalar destination stops at
255 as a sequence destination already did: `<10> <20> <DB7FDFF8>` defines codes 0x10 to 0x17 (U+EFFF8 to U+EFFFF)
and leaves 0x18 to 0x20 unmapped, where the old arithmetic carried them into U+F0000 upward — the supplementary
Private Use Area.

ISO 19005-2 section 6.2.11.7.3 (part 2, Level A; cited, not quoted, since the standard is not in `doc/`) requires an
`ActualText` entry for a character a font maps into the Private Use Area. `private_use_codes` reads the font's map
through `ToUnicode::mappings`, so it no longer reports the carried codes: by §9.10.3 they map to no character at all.

## The reading

section 6.2.11.7.3 asks about a *mapping* into the area, and §9.10.3 says the carried codes have none — "undefined" is
the base standard's word for the result, not a value in the area. So a code past the last byte maps nothing, and
section 6.2.11.7.3 has nothing to ask of it. What such a code does raise, if a page shows it, is that it has no Unicode
value at all, which is section 6.2.11.7.2's question (`fonts/to-unicode-values-are-usable`, Level U upward), not this one's.

## What the tree does meanwhile

Option 1 below: the carried codes are not reported under section 6.2.11.7.3; `pdf-archive`'s
`the_private_use_codes_are_read_off_the_statements` holds that a carrying span reports nothing.

## The ask

Is a `bfrange` code past its destination's last byte 255 a Private Use Area character for section 6.2.11.7.3?

1. **No: it maps to nothing, and section 6.2.11.7.2 is where a shown one is answered** (recommended). It is ADR 8799's
   reading carried through: one answer to §9.10.3 in every reader of the map. The round that takes it confirms that
   `fonts/to-unicode-values-are-usable` reports a *shown* undefined code, and adds that case if it does not.
2. Yes, by the carry: the validator reads the arithmetic the producer most likely meant (U+F0000 upward) and reports
   it here. This answers a clause from a value the base standard calls undefined, which ADR 8799 removed elsewhere;
   a second reading of the same map would be kept for this one requirement.
3. Report it under both: section 6.2.11.7.3 for the probable intent and section 6.2.11.7.2 for the missing value. A file would
   fail twice for one cause, and option 2's objection applies to the first half.
