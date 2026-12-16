# 8153 — A FormCalc host's errors are typed by kind

Session 2993. Status: **accepted**. Finding 2480-F09. Context: ADR 2482 (the interpreter is a crate with no
dependencies that a host adapts), ADR 6565 and ADR 6806 (a form's refusal is typed and crosses the wire as its variant),
`crates/pdf-formcalc/src/eval.rs`, `crates/pdf-script-worker/src/worker/form.rs`.

## What was wrong

`Host::resolve` and `Host::assign` returned `String`, and the evaluator made every one `Stop::Unsupported`, whose sentence
is "… is not evaluated by this program". A run that passed the host's 10 000 questions, a read-only field and a name
past the wire's bound were all told to the reader as features this program lacks.

## Decision

`Host` returns `HostError`, of three kinds, each the host's sentence:

| `HostError` | becomes | for |
|---|---|---|
| `Unsupported` | `Stop::Unsupported` | `..`, `.#`, a qualified reference other than `$`, `parent` |
| `Exceeded` | `Stop::HostLimit` ("the script passed a limit of its host: …") | a path or a name past the wire's bound, the activation's text |
| `Refused` | `Stop::Refused` ("the script's question was refused: …") | the form's refusals, and the host's own words (`FormError::Unasked`) |

`FormError::Unasked` stays a refusal because its sentence is the host's whatever it is: the trusted side's bounds
(`MAX_QUESTIONS`, `MAX_NODES`, `MAX_VALUE_BYTES`) and, over another channel, that channel's failure. Its words name the
bound, so the reader is told it. `pdf-formcalc` still depends on nothing; the worker and the test host each classify
`FormError` in their adapter.

## Tests

`chapter_25.rs`'s `a_host_s_error_stops_the_script_as_its_kind`; `form_script.rs`'s
`a_script_that_puts_too_many_questions_is_ended_with_a_sentence` and
`a_script_that_assigns_megabytes_is_held_to_the_activations_text_limit` now also assert the outcome is not "is not
evaluated by this program".
