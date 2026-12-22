# 9529 — A copied field's `/Kids` is an array of its own

Session 3175. Status: **accepted**, built in `crates/pdf-model/src/view/writing/template_widgets.rs` (`remapped`).
Answers review 3170's C09. Extends ADR 6157.

## Context

A template page's fields are copied onto the page a save appends, and a copy's `/Kids` names the copied kids. That was
done only where the array is direct. ISO 32000-2 §7.3.10 lets it be a reference, and the copy then kept the reference:
it named the original's widgets, and its own widgets named a parent that did not list them.

## Decision

`/Kids` is resolved, as the save has it, before it is filtered, and the copy always states a direct array. The array the
reference names is the original's and is not touched. Every other reference is still not followed: what it names stays
the producer's object, shared by both.
