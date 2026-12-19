# 8685 — a `BDC` looks its property list up once

Session 3061. Status: **accepted, built**. Rows: §8.11.3.2 names `content/run/marked_ops.rs`, and
§14.8.2.3, §14.9, §14.9.2.3, §14.9.5 and §14.13.5 name `content/marked.rs`, where the code still is;
all are `implemented`, unchanged. Context: `doc/todo/74` item 16; ADRs 8613 and 8645, whose method
this is; ISO 32000-2 §14.6.2; CLAUDE.md's rule that a change on a measured hot path is justified by
a benchmark.

## What was wrong

`begin_marked_properties` said that "one property list is read for all of them", and read it up to
four times: `accessibility`, the `Artifact` branch, `associated_files` and the `/MCID` each resolved
the operand through `property_list` again — a `/Properties` lookup and a clone of the dictionary per
reading, two on every tagged `BDC`, three for an artifact, four for `AF`.

## What it is

§14.6.2 gives the operand two forms — a dictionary written inline, or a name under the resources'
`/Properties` — and every entry the section records is an entry of the one dictionary that resolves
to. So the function resolves it once and hands it on:

- `hides_optional_content` — §8.11.3.2. The one lookup that stays its own, because a group's state
  is decided by *which object* it is, so it resolves the name to its reference and not to a value;
- `read_property_list` — what the tag and that dictionary say of the section: §14.9's four entries
  (`accessibility` now takes the resolved list), §14.8.2.2.2's artifact, §14.13.5's files
  (`associated_files` takes it too, and reads §14.13.10's EXAMPLE 2 — a named resource that is the
  array itself — only where the operand resolved to no dictionary, since a resource is one or the
  other) and §14.7.5.2's `/MCID`;
- `begin_marked_properties` keeps the order of what it says and does: the depth bound, the
  readings, §14.6.2's unresolved-list repair, the opening of the `/MCID`'s extent, the push.

A repeated lookup was not observable in the resource ledger (`ledger.rs::select` keeps the first
occurrence of a selection), so removing the repeats changes nothing it records.

## What it costs

callgrind over `interpret` of ISO 32000-2's pages 101 to 110 (a tagged file: a `BDC` with an
`/MCID` per run), three times, in a probe under the release profile built from `git archive` of the
branch with only the two files reverted, against the change; five runs an arm.

| arm | median instructions | against the base |
|---|---|---|
| base | 913 967 684 (912.86M to 914.82M) | |
| the section built over `..Marked::default()` | 914 262 034 (913.35M to 914.32M) | +0.03% |
| every field of the section written once | **913 701 163** (912.98M to 914.61M) | **−0.03%** |

Identical runs differ by up to 0.2%, so the whole-run figures say only that nothing was lost. The
function's own inclusive count says more: the first form spent 82 000 instructions more than the base
in `run_marked_content_op` (32.91M against 32.83M), on a `drop_glue::<Marked>` call per `BDC` that
dropped the default fields the struct update replaced — more than the 28 665 the base's repeated
`property_list` calls cost on these pages, whose lists are mostly inline `/MCID` dictionaries. Written
field by field, the section costs what the base's did (32.83M and 32.85M against 32.83M and 32.81M).

## The proof that it is a move

**The text.** The two files before and after as multisets of code tokens: the code tokens removed
are three `property_list(resources, operands.get(1))` calls and the `map_or_default` that cloned a
list for the artifact, with the `mcid` binding that is now the field's initialiser; nothing else of
the base's logic is removed, and what is added is the two new functions' signatures, the one
`property_list` call, `associated_files`'s early return for the resolved list, and `section`.

**The behaviour.** A probe hashing the whole `Interpretation` of each of the first twenty pages,
over the in-tree corpora, the openpreserve cache and every fortieth SafeDocs file, built from both
arms and given one sandbox worker through `PDF_SANDBOX_WORKER`: 3 438 documents, 16 628 pages and
28 400 957 commands identical but for two lines, both moved by the load of the gate run beside the
change's arm: `bug1771477.pdf`'s first page, whose hash was the base's in three runs of each arm run
alone, and SafeDocs `4974648.pdf`, which passed the probe's 120-second ceiling under that load and
whose twenty pages are identical in both arms run alone.

## Not changed here

An `AF` section naming §14.13.10's EXAMPLE 2 form — a `/Properties` entry that is the array of file
specifications — reads its files and is also told `model/property-list-unresolved`, because the
repair asks only whether a *dictionary* resolved. The move keeps that sentence; whether §14.6.2's
"property list" covers the array form is a reading for its own change.
