# 9593 — The parent tree is edited in one order

Status: accepted. Session 3184. Review 3168 findings R03, R06. Clauses: ISO 32000-2 §7.9.7, §14.7.5.4. Builds on ADRs 2674, 7866, 9592.

## Context

The parent tree gains entries (an appended page, or a rebuild for a row that asks one) and loses them (a removed
annotation's). The removal was prepared as whole dictionaries read from the source, so written last it dropped the
appended page's entry, and with a rebuilt tree the rebuild put back the entry of an annotation the archive no longer
holds. The walk that prepared it also read a node once for each path to it.

## Decision

**First the entries gained, then the entries lost.** The removal is an edit, not a dictionary: the keys to take out
and the least and greatest key that stay, applied to the node as the edits before it left it.

**A node of the parent tree is read once, and met twice it is a refusal by name.** §7.9.7 describes a tree. Every
element, `/K` item, node and entry read counts against one budget, because one array may be named by many elements.

**An entry that is an array stays.** §14.7.5.4 gives an object "an indirect reference to the parent structure
element" and a page an array of them. An array under a removed annotation's key is a page's entry whose key the
annotation states by mistake.

Tests: `the_last_writer::` (three), and three in `removed_structure`.
