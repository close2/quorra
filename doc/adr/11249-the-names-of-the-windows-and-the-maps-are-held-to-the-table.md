# 11249 — The names in the windows and in the maps are held to the table

Status: accepted, 2026-12-29. Session 3487. Builds points 4 to 6 of ADR [10753](10753-one-command-has-one-name-and-turning-the-view-is-not-turning-the-page.md). Code: `viewer_host::menu::ENTRIES`. Test: `crates/viewer-host/tests/one_name.rs`.

## Context

Menus, lists, tips and the ribbon take their words from one table. Dialogue titles, sentences and the maps in `doc/products/` are written by hand, and a name changed in the table stayed behind in them.

## Decision

1. **A test reads both.** Every name of the table stands in each window's map; whatever a map says is *there* is in the table; and no string of a window writes a command's name in another way or uses a word point 5 retired.
2. **The table's search words keep the old names**, so that a person who types *Freeze* finds what it became.
3. **"…" stands only where something is still asked.** All entries that have it ask. *Details…* is the doubtful one: it opens the list *About* today. It keeps the dots because ADR 10837 makes it a dialogue with fields, and changing the name twice is worse.
4. **"Actual size" in the print dialogue is no command.** It says how large the paper's picture is, and is excepted by name in the test.

## Not chosen

*Names made by the build from the table into the maps.* The maps hold what is missing as well, which the table does not know.
