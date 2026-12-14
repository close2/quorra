# 7166 — The strings every action reads share the walk's allowance

Session 2870. Status: **accepted** and **built**. Context: ADR 7133 (its consequences name this as the
next step), ADRs 6118 and 4455; ISO 32000-2 §12.6.2, Tables 203, 204, 207, 209, 210, 215, 239 and 243,
§7.11.1 Table 43. Code: `crates/pdf-model/src/action.rs` (`stated_string_bytes`),
`crates/pdf-model/src/file_spec.rs` (`FileSpec::stated_bytes`). Tests: `pdf-model` `syntax_suite`
`hostile_walks::a_shared_uri_*`, `a_thread_title_*`, `a_shared_file_specification_*`.

## Context

ADR 7133 charged the walk's `model/action-name-bytes` allowance for the field names of `/T` and
`/Fields`, and left uncharged the one string each of `URI`, `Thread`, `Named` and a file
specification reads. One string is still one copy per action, and `MAX_ACTIONS` actions naming one
indirect string of a mebibyte — or 254 occurrences of one action holding a direct one — copy it 255
times: a `URI` chain of that shape passed the test's 64 MiB counted ceiling.

## Decision

1. **The same allowance, the same figure** (`DISPLAYED_TEXT_BYTES`, 2^24). The walk is still one
   host-side read and these are still bytes it decodes into text it holds; a second allowance would
   split one read's text budget for no reason the clauses give.
2. **Charged what each reader copies, before the action is read**: Table 210's `/URI`, read through a
   reference; Table 209's `/D` when it is a direct title (a reference there is the thread, kept
   undecoded); and the `/F` of `GoToR`, `GoToE`, `Launch`, `Thread`, `ImportData` and `SubmitForm`,
   charged `FileSpec::stated_bytes` — the strings `FileSpec::from_dictionary` copies (`/F` or the
   first platform key, `/UF`, `/Desc`, `/ID`'s two), kept beside it so the two stay in step.
3. **`Named` is charged nothing**: its `/N` is a name matched against Table 215's four, and no byte of
   it is copied. A charge for bytes not decoded is not this allowance's unit.
4. The bound keeps its published name, `model/action-name-bytes` (listed in `pdf-archive`'s `CUTS`
   and in recorded cuts); its description now says strings.

## Consequences

- Still uncharged: `GoToE`'s `/T` target chain (Table 205's nested `/N`, `/P` and `/A` strings) and
  a `GoTo` or `GoToR` destination named by string, each one per action. The same charge would take
  them.
