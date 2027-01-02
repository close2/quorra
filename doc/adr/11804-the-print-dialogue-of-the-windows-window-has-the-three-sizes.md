# 11804 — The print dialogue of the Windows window has the three sizes

Status: accepted. Clauses: ISO 32000-2 §12.2 (Tables 147 and 148).

## Decision

*Actual size*, *Shrink to fit* and *Fit to page*, in the order and the words of the GTK and Qt windows. The list opens on what the document's
`/PrintScaling` asks for, and *Shrink to fit* is this program's own default there as in the other windows. Where `/Enforce` names the entry and the
person's level holds to it, the list is locked and the dialogue says why (ADR 2908).

`quorra_window_print_wishes` has the document's word for it as one value more. The job takes the choice by `quorra_print_job_set_scale`, which was
there.
