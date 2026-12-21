# 9379 — A script's rewrite of the file's annotation is a modification

Session 3147. Status: **accepted**. Context: ISO 32000-2 §12.8.2.3, Table 258 (`/Annots`
`Modify`); ADRs 0159, 1700; review 2379 finding N08. Code:
`crates/pdf-model/src/view/writing.rs` (`annotation_operations`),
`crates/pdf-model/src/view/script_annotations.rs` (`scripts_modify_annotations`). Test:
`pdf-model` `script_annotations::a_script_s_hide_is_a_modification_a_usage_rights_signature_must_grant`.

## Context

A save that goes past the rights a usage rights signature grants withdraws `/UR3` (ADR 0159):
§12.8.2.3 says a processor "should remove that signature prior to writing the newly modified
PDF". The operations asked of the signature named `Modify` only where a person retyped or moved
an annotation the file states. A script that set Table 167's `Hidden` bit, or opened or closed a
popup, rewrote the producer's annotation too, and a signature withholding `Modify` was kept over
bytes it did not cover.

## Decision

`Modify` is asked wherever the save rewrites an annotation the file states, which now includes
every `Hidden` a script set on one and every window a script opened or closed. An annotation the
session added is new as a whole, which `Create` already covers.

## Consequences

A save whose only change is a script's hide drops a `/UR3` that withholds `Modify`, as a
person's retyping does.
