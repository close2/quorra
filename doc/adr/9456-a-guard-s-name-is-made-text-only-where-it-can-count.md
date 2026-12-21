# 9456 — A guard's name is made text only where it can count, and the script row is back in band

Session 3157. Status: **accepted, built** (`crates/pdf-script/src/engine/guard.rs`, `nests`). Answers
`opt_demo.pdf`'s `script_first_run_kinstructions` row of `doc/checks/launch-path.toml`. Amends
nothing in ADR 9218's guards; moves no band.

## The question

Main's counted launch walk read `opt_demo.pdf`'s script stage at 1474.3 thousand instructions
against a band of 1434 to 1464, where round 3115's base, `6d0ed4587`, read 1452.7. Which commit added
the 21.6 thousand, and are they the price of something or a mistake?

## Where it moved

Each commit built in release from a checkout, its `script_first_run` example counted the walk's way
(callgrind collecting inside `the_script_stage_s_first_run`, the example's own object):

| commit | count |
|---|---|
| `6d0ed4587` (round 3115's base, its launch walk's reading) | 1452.7 |
| `552df04f5`, `d20a1501d`, `a15b2412a`, `3ef8c4ec5` | 1452.693 |
| `b38a5b068` (round 3127) | 1474.291 |
| `344fdcd0f` (the merge clerk's profile), `81b06b9bf` (main, this round's launch walk) | 1474.291 |

**The commit is `b38a5b068`, ADR 9218's nesting guards.** Its profile against `d20a1501d`'s (which
counts as its parent does), by function: `String`'s `write_char` +7.8 thousand,
`JsStrDisplayLossy`'s `fmt` +3.3, and the allocator's `malloc`, `free`, `realloc` and `finish_grow`
+7.0 between them — a `JsString` made a Rust `String` once for every guard the realm installs,
because `guard` passed `&name.to_std_string_lossy()` to `nests`, which reads the name only when the
measure is `Joined`: three of the forty-odd. The rest is the two new guards' own installation
(`guard_json_stringify`, `guard_flat`, `Array.isArray`'s lookup), which is what ADR 9218 bought.

## The decision

`nests` takes the `JsString` and makes the text behind its test of the measure. Main with the change:
**1459.674**, three runs alike, 4.3 thousand under the ceiling; the remaining 7.0 above the base is
the guards ADR 9218 added, and stays. The comparison stays a Rust string's: Boa 0.22's
`PartialEq<str>` for a two-byte `JsStr` zips the two without comparing lengths, so `"join"` would
equal a two-byte `"jo"`; three conversions cost less than a second reading of that rule.

## What it costs

Nothing a reader sees: one function's argument type. The band does not move.
