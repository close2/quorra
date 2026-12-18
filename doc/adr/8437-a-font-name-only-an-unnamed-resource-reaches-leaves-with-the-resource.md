# 8437 — A font name only an unnamed resource reaches leaves with the resource

Session 3029, a PDF/A round in the `lane4` worktree. Status: **accepted** and built. Narrows the
fence `file-structure/bound-names-are-valid-utf8` keeps (ADRs 2846, 3127, 3210) by ADR 3410's
construction. In `pdf-archive-convert`: `unreferenced.rs` (`removal`, `with_removed`),
`fonts/names.rs` (`bound_name_objects`, `reached_by_the_output`, `reached`), the branch above ADR
2846's in `decision.rs`'s `decide`. Tests: `tests/archive/unreferenced_resources.rs`'s three
`…font…` tests. Clauses: ISO 19005-2 sections 6.1.8 and 6.2.2, ISO 19005-4 sections 6.1.7 and
6.2.2, TechNote 0010 A010; ISO 32000-2 §7.8.3.

## Context

The census ranked the row first among the fenced sites at every target: 6 documents of pdf.js and
`doc/corpora`, 8 of the veraPDF corpus. It counts documents whose source fails the row, and the
converter already answers four of the six: under `as-shown` only `issue3521` and `issue5010` stop
there. `issue3521`'s page draws `/F1`; `/F2`, `/F3` and `/F4`, each a Type 0 font with its
descendant and descriptor named in GBK's bytes, are in the page's `/Font` dictionary and no content
stream names them. ADR 2846 left them refused as "a font no page shows and so no route embeds".

Both parts' section 6.2.2 end with the sentence that a named resource whose name the associated
content stream does not reference "is not used for rendering and therefore shall be exempt from all
requirements of this part of ISO 19005", and TechNote 0010's A010, which the working group
resolved should be read as part of the specification, replaces it with "… except for clauses 6.1.2
to 6.1.13". Section 6.1.8 is among those, so the exemption keeps the three fonts' names held to
UTF-8, and ADR 3410's removal, which runs only where the exemption withdrew a finding, did not
take them out on this row's account.

## Decision

1. **The removal also runs where section 6.1.8 fails at an object only such entries reach.**
   `unreferenced::removal` lists the same entries as before (`Exempt::removable_entries`: a name no
   content stream in the file states), and keeps them where the exemption withdrew a finding or
   where a place of the row is an object the output reaches before the removal and not after it.
   The entry draws nothing — §7.8.3 makes a resource something a content stream selects by name,
   and no stream names it — so no mark moves, and the writer copies only what the converted
   document reaches, so the font goes with its entry.
2. **The row is answered by the removal where it took every place**: `Decision::Mechanical` with
   `UnreferencedResourceRemoved`, losing nothing. Where some places are fonts a route embeds a
   program for, ADR 2846's branch counts both, because its walk of what the output reaches now
   leaves out the removed entries.

## What stays fenced, and why

A colourant name (four veraPDF witnesses) and a structure type name (two): a press finds an ink by
its name and a role map keys a type by it. A font whose file embeds its program under the invalid
name: `issue5010`'s CFF program states the EUC-KR name in its Name INDEX, which Technical Note 5176
section 7 only *recommends* be printable ASCII, so renaming it would mean choosing a name; and the
two veraPDF `TMJTIB+FreeMonoBold` witnesses embed a TrueType program with no `name` table, where
§9.6.3 derives the name "from the name by which the font is known in the host operating system",
which the file does not record. Each keeps ADR 3127's photograph under `as-if-printed`.

## Consequences

`issue3521` converts under `as-shown` at 2b and 4. The census's count does not move, because it
counts sources failing the row; the converter's refusals over pdf.js and `doc/corpora` at the row
fall from two documents to one.
