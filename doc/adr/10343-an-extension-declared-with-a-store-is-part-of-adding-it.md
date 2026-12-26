# 10343 — An extension declared with a store is part of adding it

Status: accepted. Session 3352. `doc/questions/A2772`. Clauses: ISO 32000-2 §7.12.1 Table 48, §7.12.3 Table 49, §12.8.2.2.2
Table 257, §12.8.4.3. Supersedes the last bullet of ADR 9797's decision.

## Context

The document security store came to PDF 1.7 as a developer extension, so a program that adds one to such a file also declares
the extension in the catalog's `/Extensions`. ADR 9797 read that entry as something besides "only the data necessary to add
DSS's", and the update was ranked at no level. The owner's answer: `/Extensions` alone is admitted where it gains entries and
loses none.

## Decision

1. **`Kind::ExtensionDeclared`** is a catalog that gained a declaration, in an update that adds a store or a document
   timestamp. It is disregarded with the rest of that update, at every level.
2. **Gained means that everything declared before stands as it stood.** An entry taken away, one whose value differs, and a
   second extension under a prefix already there are changes.
3. **What is gained has the shape of Tables 48 and 49 and holds nothing else**: a prefix, and under it a developer extensions
   dictionary or an array of them, each entry of the type the table gives it. A dictionary with a further key would be a
   place to put something under a name nobody looks at.
4. **The dictionary is a direct object**, as §7.12.1 requires. An indirect one is reported, whatever it says, so one object
   cannot be the declaration and serve as something else.
5. **The declaration is judged by the update that wrote it.** Without validation material of its own in that update, an added
   extension stays a change.

## Not chosen

Holding the entry to the prefixes the store is known by. No clause gives a closed list, and the answer speaks of entries
gained, not of whose they are.

## Consequences

The person is told that the update also declares an extension. A new date in the same update stays reported (ADR 10342).

Tests: `revision::tests::what_a_save_says_besides`, the three that name a declaration or a store.
