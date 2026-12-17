# 8182 — A go-to-embedded's root document is not asked as an import

Session 2997. Status: **accepted**, built in `crates/viewer-host/src/policy/document_acts.rs` (`importing` takes the
purpose), and its three callers: `native_window/requests.rs`, `viewer-gtk`'s `confined/files.rs`, `viewer-ui`'s
`quorra/dispatch.rs`. Context: ADRs 1227, 1239, 3991, `doc/questions/A1157`. Answers review 2388's Y01. Test:
`viewer-host` `policy::document_acts::tests::a_go_to_embeddeds_root_document_is_not_an_import_at_any_level`.

## Context

A1157's level is for §12.7.6.4's act: reading another file's values into the form. The windows asked
`importing(name, level)` for every purpose `under_remote_documents` does not route, which is `ImportData` and
`TargetRoot` both. `TargetRoot` is §12.6.4.4's root document of a `GoToE` (Table 204's `/F`): a go-to that reads
nothing into a form. At `ask` the reader was asked about an import that was not one, and at `refuse` every such
link stopped working under a sentence naming §12.7.6.4.

## Decision

`importing` takes the purpose and answers `Read(None)` for any purpose but `ImportData`, so the root document is
read under `read_import`'s path rule alone, where ADRs 1227 and 1239 left it. The decision is in the one policy
function every window asks, rather than in three windows' routing.

## Consequences

Whether a `GoToE`'s root should meet a level of its own (it parses a second PDF, as a remote go-to does) is still
the question `under_remote_documents`'s comment leaves for an argued change; this decision does not move it.
