# 10280 — A map that did not decode is not called a base

Status: accepted, 2026-12-26. Context: ISO 32000-2 §9.10.3; ADRs 10100, 10224; review 3340, finding C06. Code:
`crates/pdf-archive-convert/src/to_unicode.rs`, `font_maps.rs`. Test:
`a_map_whose_own_data_did_not_decode_is_not_said_to_have_lost_a_base` in `tests/archive.rs`.

## The question

The report says when a map written again is without the map it was based on, because that map was not read (ADR 10224). It said the same where
the font's own data did not decode and there was no base. A person who looks for the base finds none.

## Decision

The report says which of the two was not read. A chain that ends for want of data at a base has that base in it, and the base says so of
itself; where no base does, the data is the font's own. Then the line reads "without what was not read of it", with the reason. The line of a
damaged map written as it was read makes the same distinction.
