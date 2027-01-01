# 11624 — A shading pattern's graphics state is checked, and a space without a profile fails

Status: accepted. Session 3551. Findings 3171-G06 and 3171-G13. ISO 32000-2 §8.7.4.1 and §8.6.5.5.

Code: `what_ext_g_state_holds` and `profile_stream` (`crates/pdf-archive/src/table/graphics.rs`).

## Context

**One key, two meanings.** `ExtGState` in a resource dictionary is a table of graphics states by name (§7.8.3, Table 34). In a shading
pattern it is one graphics state (§8.7.4.1, Table 75). The check read both as the table, so a pattern's transfer function, rendering
intent or blend mode was taken for the name of a state, and passed.

**A space that leads to no stream.** §8.6.5.5: "An ICCBased colour space shall be an array: [/ICCBased stream ]". Where the second element
was missing, or named an object the file does not have, each of the ICC rows had no profile to judge and returned. The device rows were
silent as well, because the family is not a device's. The file passed with a colour nobody can define.

## Decision

**`PatternType` 2 tells the two apart.** The entry is required of a pattern, and a resource dictionary has none.

**The tag row of each part says that there is no stream**, and no other ICC row repeats it. ISO 19005-2 and ISO 19005-4, section 6.2.4.2,
ask that the profile which forms the stream conform to an edition of ICC.1; the tag rows are where a stream that is no profile is said
already (ADR 2295). A new row would have cut one requirement in two.

A stream that is there and does not decode is not part of this. What stops it may be a bound of this program, and that is no fault of the
file's.

## What it costs

Files that passed fail now. The converter needs no new answer for a pattern's state: under `state-every-loss` the page with a transfer
function becomes a picture, as one with that fault elsewhere does. It refuses a space without a profile, where it wrote a file before; its
sentence speaks of the depth of its own walk, which is not the reason.
