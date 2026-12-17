# 8270 — An assistive technology's refused or unsupported requests are said in the window

Session 3008. Status: **accepted**, built in `crates/viewer-gtk/src/access.rs` (`not_carried_out`, `click_page`),
`crates/viewer-gtk/src/host/input.rs` (the aim at a field with no control) and `crates/viewer-gtk/src/confined/speaking.rs`.
Answers review 2393's H04 for both GTK windows. Test: `viewer-gtk` `access::tests::an_action_not_carried_out_is_said_by_name`.

## Decision

The three refusals an assistive technology's request meets — a click on a read-only or NoToggleToOff field, an action
this program does not carry out, a field with no control placed over it — go through the window's `say`, the status
line every other refusal uses, instead of standard error alone. The trace keeps its `Access` line. Standard error is
not a surface for a desktop launch, and the person asking is the one least able to read one.

## Consequences

What remains of H04 is the bridge: publishing the sentence as an AccessKit live announcement so that a screen reader
speaks it without moving to the status line, once, in `viewer-accessibility`, for both toolkits. viewer-qt's
`access.rs` keeps its standard-error shape until then.
