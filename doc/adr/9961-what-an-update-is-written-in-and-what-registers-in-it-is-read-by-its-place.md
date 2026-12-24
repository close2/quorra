# 9961 — What an update is written in, and what registers in it, is read by its place

Status: accepted. Session 3271. Audit 3270 findings C01 and C04. Clauses: ISO 32000-2 §7.5.7, §7.5.8, §12.8.2.2.2, §12.8.4.3.
Completes ADRs 3938 and 9797.

## Context

Some changed objects are left out of an update's account: the cross-reference stream it is found by, and an object it
wrote again as it stood. The first was recognised by `/Type /XRef` in its own dictionary. A page's content stream may
carry that key too, and nothing stops a page from drawing it, so a changed page could be left out as bookkeeping. In the
same way a catalog, a page or a form was recognised as registering a store or a field by the keys `/DSS`, `/Annots` and
`/Fields` wherever they stood. A resource may be named `/DSS` or `/Annots`, and a submit-form action has `/Fields`.

An update packed in object streams had the opposite fault: the object streams had no kind, so an honest store written that
way could be ranked at no level.

## Decision

1. **A stream is a cross-reference stream where the file's own chain of tables stands at its offset, and an object stream
   where the table places an object in it**, and in both cases only where nothing in the current revision names it. Its
   `/Type` is not asked.
2. **Neither says anything of the document**: every object an object stream holds is ranked by itself.
3. **A key registers something only in the dictionary the standard gives it to.** `/DSS` counts in the catalog, `/Fields`
   and `/SigFlags` in the form, `/Annots` in a page of the tree.

## Not chosen

Refusing a page's content that carries `/Type /XRef`: the key does not make it less a page's content, and what a changed
content stream is, is already answered.

## Consequences

A store or a timestamp written in object streams is disregarded at every level, as Table 257 has it. A cross-reference
stream some object names is unclassified; no producer has a reason to name one.
