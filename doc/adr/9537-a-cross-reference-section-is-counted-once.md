# 9537 — A cross-reference section's in-use entries are counted once

Session 3176. Status: **accepted** and **built**. Amends ADR 7485. Context: ISO 32000-2 §7.5.8.2; review
3170's C11. Code: `crates/pdf-syntax/src/xref.rs` (`Budget::settle`). Test: that module's
`a_section_is_counted_once_however_many_follow_it`.

## Context

ADR 7485 charges a stream section its records, a bound on its in-use entries, and counts the entries
themselves only when a later section is refused against the bound. That count was of every section read so
far and was thrown away, so a stream of 2^25 free records with a thousand one-entry sections behind it
was counted a thousand times at open, from a file under 300 KB.

## Decision

The exact count is kept with the number of sections it covers, and the remainder it gives replaces the
bound. A later refusal counts only the sections read since. So a chain's counting is one pass over its
records however long the chain is, the budget refuses exactly what it refused, and a chain that never
comes near it still never counts a record.

Measured by the test in records decoded over a stream of 2^23 free ones: eight more one-entry sections
behind it cost 67 million more decodes before, and none after. `launch_path`'s counted open rows are in the round's record.
