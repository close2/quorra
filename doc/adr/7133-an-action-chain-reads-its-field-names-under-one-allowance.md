# 7133 — An action chain reads its field names under one allowance

Session 2866. Status: **accepted** and **built**. Context: ISO 32000-2 §12.6.2, Tables 214, 239
and 241; CLAUDE.md principle 3; review 2497 finding D07; ADRs 4415, 4455 and 6118. Code:
`crates/pdf-model/src/action.rs` (`Walk::name_bytes`, `stated_name_bytes`), `repair.rs`
(`ACTION_NAME_BYTES`). Test: `pdf-model` `syntax_suite`
`hostile_walks::a_shared_field_name_named_by_every_action_of_a_chain_is_read_under_one_allowance`.

## Context

ADR 6118 bounds the array entries a `/Next` walk's actions read, counted and never measured — the
review's own words for D07 are "items, not bytes". A `Hide`'s `/T` and a `ResetForm`'s or
`SubmitForm`'s `/Fields` name fields by text string, and each action decodes its strings
(`hide_target`, `field_targets`). One shared array holding one string of a mebibyte, named by the
255 actions `MAX_ACTIONS` admits, is one entry per action and 255 MiB of decoded names held from a
file of about a mebibyte. Plant on the walk without this allowance: the test's child aborted at its
64 MiB counted ceiling.

§12.6.2–§12.6.4 bound none of it: Table 196's `/Next` may be an array of any length, Table 214's
`/T` may be "an array of such dictionaries or text strings", and Tables 239 and 241's `/Fields` is
"an array identifying which fields". The bound is this program's, under principle 3.

## Decision

1. **The walk holds a second `Allowance`, of the field names' stored bytes**,
   `model/action-name-bytes`, of `DISPLAYED_TEXT_BYTES` (2^24). The figure is derived, not tuned:
   ADR 4455 sets it as the text one host-side read decodes, and the walk is one such read — it runs
   in the window's process on a page's open, where no worker can be killed.
2. **Each action is charged before it is read** (`stated_name_bytes`: the direct strings of `/T` or
   `/Fields`, the strings those readers decode; a reference is an identity they keep undecoded),
   after ADR 6118's entries charge, so the array counted through is one that charge carried.
3. **An action the allowance cannot carry is not performed and the walk ends there**, its cut
   recorded on the document — ADR 6118's rule, for the same reason.

## Consequences

- A new bound name, listed in `pdf-archive`'s `CUTS` (a cut reads as not fully read, ADR 4397).
- Not charged: the one string each of `URI`, `Thread`, `Named` and a file specification reads.
  Each is one per action, so the amplification is `MAX_ACTIONS` times a string the file holds; the
  walk's text allowance could take them through the same charge, and that is the next step.
