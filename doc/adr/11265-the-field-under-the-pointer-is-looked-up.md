# 11265 — The field under the pointer is looked up, and no table is made for it

Status: accepted, 2026-12-29. Beside ADR [4458](4458-the-field-table-is-walked-once-per-document.md), which keeps the walk of `/Fields` beside the document. Code: `crates/pdf-model/src/view/field_tree.rs`.

## The question

A window asks which field is under the pointer at every click and key. The answer copied the walk of all fields, then the table of all fields, then made a map of all widgets, to look up one. On a form of
2000 fields that was 2.1 million instructions a question, and it grew with the form.

## Decision

1. **No widget under the pointer, no question.**
2. **A widget `/Fields` reaches is looked up** in an index made once beside that walk's table.
3. **Only a widget nothing listed reaches walks this page's omitted roots** (ADR 1653), and by themselves: the walk goes on from the listed one by asking what it entered, and copies nothing of it. Every other
   recovery goes on the same way.

The answer is the one the page's table holds, because no walk enters a node twice, so a widget has one name. A test holds the two together over listed, omitted, nameless and overlapping widgets.

It costs 4 thousand instructions a question whether the form has 500 fields or 2000. What is left on a crowded page is the test of each of the page's own annotations against the point.
