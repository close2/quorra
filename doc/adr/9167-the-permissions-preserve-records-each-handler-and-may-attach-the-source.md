# 9167 — The permissions' `preserve` records each removed handler, and may attach the source

Status: accepted. Session 3121. Builds on ADR 1007 (the permissions removal is `Mechanical`), ADR 1233 (a `discard`
where nothing needs authorising), ADR 9166 (the source attached whole).
Clauses: ISO 32000-2 §12.8.6 (Table 263), §14.13.2; ISO 19005-2 section 6.1.12, ISO 19005-4 section 6.1.11.

## Context

`file-structure/permissions-dictionary-keys` is answered `Mechanical`: §12.8.6 makes each key the name of a permission
handler, Table 263 defines `DocMDP` and `UR3`, and a handler the standard does not define is one no conforming
processor can consult, so the key goes and no reader loses anything. Three shipped profiles answered the row
`preserve` with `record = ["report", "history", "page"]` and `attach-source = true`, and the `preserve` was named
unbuilt. `doc/pdf-a-mitigations.md` argues it per target.

## Decision

1. **`record`** takes `report` (always: the report names the removal as every `Mechanical` rewrite) and `history`: one
   `xmpMM:History` entry naming each removed key, written where the row failed — the removal is then carried out or
   the source refused. What the entry keeps is what the producer wrote, in the file.
2. **`page` is refused by name.** The statement page states the losses a conversion took (the first authoring
   amendment), and this removal takes none; an entry stating no loss would be a page saying nothing the page is for.
3. **`attach-source = true`** attaches the source whole at 4f and 4e as ADR 9166 does — `original.pdf`, or the one
   `signed-original.pdf` where the signatures' row asks too — and is refused naming the target elsewhere.
4. **The three profiles** (`keep-everything`, `no-data-loss`, `state-every-loss`) now state `record = ["report",
   "history"]` and no `attach-source`: a profile is read at all six targets (RFC 0014 section 6), and the key reads at
   two. A profile per flavour, or a key read per target, is the owner's to choose if wanted.

## Consequences

The row's `preserve` is built and no longer listed by `unbuilt`. Reopened if the owner wants the page to list kept
non-losses, or a target-conditional key in a profile read at all six.
