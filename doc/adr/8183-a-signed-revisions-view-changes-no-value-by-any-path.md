# 8183 — A signed revision's view changes no value by any path

Session 2997. Status: **accepted**, built in `crates/viewer-core/src/interact.rs` (`unchanging`, applied in
`activate` and `perform`), `src/viewer/outcomes.rs` (`respond`), `src/viewer/scripts.rs` (`supply_scripts`) and
`src/viewer/signed_revision.rs`. Context: ADR 3992, `doc/questions/A1198`, ISO 32000-2 §12.8.1 NOTE 1, §12.7.6.3,
§12.7.6.4, §12.7.8. Answers review 2388's Y02. Tests: `viewer-core` `tests/signed_revision_read_only.rs`.

## Context

ADR 3992 opens a signature's signed revision read-only, "every edit and save on it is refused", but `read_only` was
asked only at `Command::Edit` and the saves. A `/ResetForm` button, an `/ImportData` action, the answer to a
submission and a script's field writes all still changed what the view shows under "as <signer> signed it".

## Decision

ADR 3992's reason reaches every path: a value or a page the view shows that the signer did not sign would be shown
under that signature's name. So, on the view only: §12.7.6.3's reset and §12.7.6.4's import become
`Action::Refused` before the chain is performed, and the chain's own reporting says so; a submission's answer is
refused as a typed value is (`Event::Refused`, `FillInForm`); and no script runner is handed to the document at any
level, so the page draws the appearances the signer signed. The note at open says what the view refuses. The edits
rounds 2983 and 2990 added (note, reply, state, delete, move, resize) are `Command::Edit`s and were already refused.

## Consequences

A layer's state (§12.6.4.13) and an annotation's Hidden flag (§12.6.4.11) still change on the view: they change
what it shows, not what the file states, as a person's own layer switch does. A submission from the view is still
sent; only its answer is refused. A script that would only have formatted a value does not run either; the signed
appearance stream is what shows the value.
