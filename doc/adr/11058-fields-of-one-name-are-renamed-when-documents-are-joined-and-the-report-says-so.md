# 11058 — Fields of one name are renamed when documents are joined, and the report says so

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3462.
Clauses: ISO 32000-2 §12.7.4.2, §12.7.4.3, §12.7.6. Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere, run here** with two forms that each have a field *name*, one holding *Ann*, one *Bob*: qpdf renames the second `name+1`, pdfcpu `1.name`;
cpdf and poppler write both under one name with two values, which the standard forbids; mutool and Ghostscript drop all fields. None says
so, and all end with 0. PDFsam asks: *discard*, *merge*, *merge renaming* (chosen), *flatten* [pdfsam]. Stirling: not found.

**How it goes wrong.** With one name kept, typing in one place fills both. With fields dropped, the form is a picture. With new names, a script or a
server that expects *name* finds nothing.

**Ours.** The clash is named with both inputs and nothing is written (`crates/pdf-transform/src/merge.rs:64`). Fields of one name, kind and value are
joined, which the standard allows. So two copies of a form filled differently, the most ordinary case, cannot be joined at all. It refuses the same
way over clashing `/ID`s of structure elements. A password can be given for one input only (`doc/todo/57` §1).

## Decision

1. **Renaming is what happens unless told otherwise**: all fields of the later file whose names clash go under one new parent named after the file, so
   *name* becomes *second.name*, and the parts of a name stay together.
2. References by name inside that file, in §12.7.6's actions and in the order of calculation, are changed with it. A script that names a field in its
   text is not changed; it is counted and said.
3. **Said**: *6 fields of second.pdf are now called second.…* and the status is 3, written with warnings.
4. **Command line**: `--fields rename|join|refuse`; `refuse` is today's. `join` keeps the first file's value and says which others are gone.
5. **Each input's password**: `--input a.pdf --pages 1-5 --password-fd 3 --input b.pdf`, the long form that `doc/todo/57` plans; the short form stays.
6. **Window**, in the field of ADR 10967: a file that needs a password asks on its tile. After joining, one line says what was renamed, with *Keep the names
   together instead*.
7. Elements' identifiers that clash get the same prefix, and the references to them.

**Systems.** None.

**Beneath.** A new parent field with a `/T` of its own (§12.7.4.2), which leaves the fields themselves as they are. `crates/pdf-transform/src/merge.rs`.

**Scope.** Merging is named as in scope.

**Size.** 2 rounds.

**Left to the owner.** Nothing. It changes the refusal `merge.rs:64` records into one of three choices; that refusal was a first answer, not a decision
against renaming.

**In charge.** This ADR wherever two documents meet: in ADRs 10967 and 10823 as well.

## Not chosen

- *Making the fields part of the page*: a filled form is then no form; possible as a step of its own.
- *Asking for each field*: a tax form has four hundred.
