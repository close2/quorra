# 7661 — The assembly suite has a fuzz target

Session 2932. Status: **accepted**.
Context: review 2366 (Z08); ADR 5773 (the validator's half); `CLAUDE.md` principle 3; `doc/verify.md`'s fuzz block.

## Context

Review 2366 found no fuzz target importing `pdf_transform`. ADR 5773 gave the validator its target
and left the assembly half to the lane that held the crate. The assembly verbs read a file no window
has open and write a file somebody else will read: a hostile input reaches the page-tree walk, the
object copy, the outline and form merges, the content filter of a redaction and the serializer, and
an output that does not re-open is a defect handed on rather than refused.

## Decision

1. **`fuzz/fuzz_targets/assembly.rs`** opens nothing itself but a probe: it gives the input twice
   as sources 0 and 1 to `pdf_transform::apply` under `Budget::default()` (`Limits::DEFAULT`, the
   limits a window opens with; review 2366's Z05) and `Policy::default()`, and runs every verb that
   writes a whole PDF: split three ways (a range extracted, each page, at the outline), merge with
   collation, one page-edit plan (rotate, move, insert, delete), optimise plain and linearised,
   redaction, and four §7.5.6 updates (insert, replace, delete, information).
2. **One input runs every verb**, rather than one chosen by a selector byte, so that the seeds are
   whole documents and a crasher replays as the file it is. The cost is a slow execution, as the
   `archive` target's is.
3. **The property is two-sided**: no verb panics or fails to return; and every file a verb reports
   writing re-opens under the same limits, has a catalog wherever its source had one, and the
   report names no more outputs than the sinks received. A source whose `/Root` names no dictionary
   is not one a writer can be asked to give a catalog: §7.5.6's update keeps its bytes and its
   `/Root` as they are, so its output is as enterable as it was and no more. `OptimizePlan::images` stays `None`, because recompression goes to the
   codec worker, which a fuzz process does not start.
4. **Seeded by `document`'s recipe** (`seed_page.py assembly`: the smallest file of each structure)
   over the population, plus `crates/pdf-syntax/tests/hostile/`.

5. **The update verb reads its output back** (`update::reads_back`). The first run found an
   insertion whose source reached its catalog only through a repair — the newest section's entry
   for it states neither `n` nor `f` (§7.5.4), and the reader took the object's own header — and
   whose written file, its section chained to that one by `/Prev`, re-opened with no catalog. An
   update that would hand on a file no reader can enter (§7.7.2) where its source could be entered
   is refused by name instead. The crashers are kept in `crates/pdf-transform/tests/fuzzed/`.

## Consequences

The run, its length and its crashers are in the session's record; each crasher becomes a test in
`crates/pdf-transform/tests/`. The parameters of the verbs (page grammars, patterns, angles) are
not fuzzed here; their parsers have unit tests, and a target for them would fuzz text, not files.

Left: why the reader answers an unread entry by the object's header in the source and not once a
newer section chains to it is `pdf-syntax`'s cross-reference merge (`XrefTable::declared_and_unread`)
to read; the guard stays whatever that reading finds, because another reader may repair less.
