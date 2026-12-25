# 10174 — A map written again keeps the way to a base nobody read

Status: accepted, 2026-12-25. Context: ISO 32000-2 §9.10.3 and Table 118 (`/UseCMap`); ISO 19005-2 section 5.1; ADRs 9717, 10099 and 10100. Code:
`crates/pdf-archive-convert/src/font_maps.rs` (`based_on`), `font_maps/to_unicode.rs`, `to_unicode.rs` (`restated`). Test:
`tests/archive.rs`, `a_map_written_again_keeps_the_way_to_a_base_nobody_read`.

## The question

The converter writes a `/ToUnicode` and the maps it is based on as one map, and drops the `/UseCMap`, because the new map holds
the base. A base this reader did not read is not in the new map. It may be past the depth of the chain that is followed, not
decoded, or of a name this program does not carry. The way to it was gone from the archive, and nothing said so.

## Decision

**Where the chain goes on past the depth, the new map holds the maps that were read, and its `/UseCMap` is that of the last of
them.** What that base states is the file's, and another reader may follow it.

**A base that does not decode, or of a name nobody publishes, goes.** Neither is a map §9.10.3 can read, and section 5.1 of ISO
19005-2 refuses a file that names one.

**The loss `font-maps-as-read` says beside the entries that the base was not read**, why, and whether the map still names it.

## What it costs

A placeholder taken out of the map can uncover a value of the unread base, which the placeholder had replaced (ADR 10099). At part
2 a shown code does not meet it: it is given U+FFFD in the new map. It is left to a code no page is known to show and to part 4,
where the mapping is a recommendation. Dropping every character of the base for that one is the greater loss.

A map rewritten for a placeholder, where no code a page shows is left without a character, loses such a name without a line in the
report: the rewrite has none to put it on.

A new map begins its chain anew, so a base that stood past the depth can be read the next time, and its characters are then found.
