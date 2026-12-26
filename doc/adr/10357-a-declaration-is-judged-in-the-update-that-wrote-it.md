# 10357 — A declaration is judged in the update that wrote it

Status: accepted. Session 3357. Finding 3356-C03; `doc/questions/A2772`. Clauses: ISO 32000-2 §7.5.6, §7.12.1 Table 48,
§12.8.2.2.2 Table 257. Carries out decision 5 of ADR 10343.

## Context

ADR 10343 judges an added extension by the update that wrote it. The comparison looked at the update that last wrote the
catalog. A store is added under its extension, and then a second person signs, which rewrites the catalog: the declaration was
counted as the signature's, which adds no store, and the file was refused at every level. That is the usual order in which a
document is signed and archived.

## Decision

1. Where the current catalog declares more than the signed one, the states between them are opened, from one update that wrote
   the catalog to the one before it. Each step at which the declaration moved must only gain entries (ADR 10343) and must be
   an update that adds validation material of its own.
2. The material of an earlier update is read in the state that update left, since a later store may have replaced it. An
   object the update wrote again as it stood is none it added.
3. The step that is the current catalog's own is held to the rule as it was: that update registers nothing else in the
   catalog.
4. The catalog is then what the rest of it is: a signature's where a field was registered, a store's where a store was.
5. At most 64 states are opened. Each costs its cross-reference table, and past that number the declaration stays a change.

## Not chosen

*Asking whether any update since the signature added a store.* An extension declared by an update of its own would pass because
of a store that came at another time.

## Consequences

Where the signature came last, the catalog is reported as signing, and the note does not also say that an extension was
declared. A store followed by an update that fills a field and writes the same catalog again is still not ranked: that is
finding 3357-N02 and has nothing to do with the declaration.

Test: `revision::tests::what_a_save_says_besides::a_signature_after_a_store_leaves_its_declaration_with_the_store`.
