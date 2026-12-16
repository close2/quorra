# 8103 — A script's layer switch is asked under the reader's level for a locked layer

Session 2987. Status: **accepted**, built in `crates/pdf-model/src/view.rs` (`locked_layer_level`),
`src/view/optional_content.rs` (`ViewState::reach_locked_layers`), `src/view/scripts/edits.rs` (`switch_layer`) and
`crates/viewer-core/src/viewer.rs` (`reach_locked_layers`, called at `adopt` and at `Command::Restrict`). Context:
ADR 1626, RFC 0008 section 4.2, ADR 4007, ADR 4008, the owner's `doc/questions/A1156`. Answers review 2388's Y14.
Test: `pdf-model` `view::scripts::edits::tests::a_script_s_layer_switch_meets_the_reader_s_level_for_a_locked_group`.

## Context

ADR 1626 lets a script switch only what the person reading could switch by hand. ADR 4008 made the person's reach
past Table 99's `/Locked` the reader's level for `locked-layer` (`off` by default, A1156), but a script's
`OCG.state` still went through `ViewState::set_group`, which refuses every locked group, and said "a script switches
only what the person reading could switch by hand" at the three levels where the person could.

## Decision

The host tells the view state the level, as ADR 4007's `reach_read_only` tells it the read-only one, and
`switch_layer` asks `restriction::locked` under it: at `off` the switch is made; at `warn` it is made and said in the
script's report; at `on` it is refused as before; at `ask` it is left with that reason, because a script's
assignment returns at once and is not held for a person's answer — the person's own switch still asks. A view state
no host gave a level keeps the lock (`Option<Level>`, `None`), so this crate chooses no level for a host.

## Consequences

`getOCGs` already lists locked groups with their `locked` flag, so nothing changes there. Table 99's own text
permits more ("by means other than the user interface, such as ECMAScript"); the narrower reading of ADR 1626 stands.
