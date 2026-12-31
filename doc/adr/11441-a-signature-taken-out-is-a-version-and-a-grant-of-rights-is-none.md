# 11441 — A signature taken out of a file is a version, and a grant of rights is none

Status: accepted, 2026-12-30. Clauses: ISO 32000-2 §7.5.6, §12.8.2.3, §12.8.5. Completes [11104](11104-every-signature-that-holds-is-a-baseline.md), point 1.
Code: `Baselines::of`; `every_signature` in `crates/pdf-signature/src/signature.rs`.

## Decision

1. **A signature that a later save took out of the form is a version to compare with.** §7.5.6 leaves its bytes in the file, and with them what was signed. Whoever changes a price after Anna signed gains
   nothing by removing her signature as well: both are told.
2. **A usage rights signature is none** (§12.8.2.3). A program makes it to switch on features; nobody agreed to a text by it. **Nor is a document time stamp** (§12.8.5).
3. **There is one order of a file's signatures**, `pdf_signature::signature::every_signature`: the form's, then those only `/Perms` names, then those of earlier revisions. The viewer's list, the command that opens a
   signed revision and a change's `differs_from` count by it, so that a number means one signature everywhere.
