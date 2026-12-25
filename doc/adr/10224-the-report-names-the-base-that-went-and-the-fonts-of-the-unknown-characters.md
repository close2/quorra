# 10224 — The report names the base that went, and the page names the fonts of the unknown characters

Status: accepted, 2026-12-25. Context: ISO 32000-2 §9.10.3 (Table 118's `/UseCMap`), ISO 19005-2 section 5.1; ADRs 10021, 10099, 10100, 10174.
Code: `crates/pdf-archive-convert/src/to_unicode.rs`, `statement/fonts.rs`, `statement/requirements.rs`. Tests: `tests/archive.rs`,
`tests/archive/the_picture_is_always_had.rs`.

## Decision

1. **A `/ToUnicode` map written again without its base says so.** Where a font's map was based on a map this reader did not read (a name nobody
   publishes, a chain past its depth, data that does not decode), the map written in its place answers for the codes the pages show. What
   the unread map said of any other code is gone. The report says which font it was and why the base was not read. A map written as read said it
   already (ADR 10174); a map written for its placeholders did not.
2. **The page of statements names the fonts.** Under the loss `unknown-character` it lists each font with how many of its codes have no character
   and whose silence that is, in the report's own words. For pages kept as pictures it lists the fonts those codes are shown in, each with
   its count.
