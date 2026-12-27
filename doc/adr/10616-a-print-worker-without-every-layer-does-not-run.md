# 10616 — A print worker without every layer does not run

Status: accepted, 2026-12-27. Amends ADRs 5079 and 5159. Context: review 3414. Code: `crates/print-windows/src/confined/mod.rs` (`verify_confinement`). Test:
`confined/tests.rs`, `verify_confinement_rejects_every_degraded_layer`.

## The question

The worker reads its own policy, token and container back, and the report named each layer that held and each that did not. A person
reads the report after the document has been read, which is after a missing layer could matter.

## Decision

**The broker ends a worker whose greeting, or whose job object, lacks a layer it was started with, before it sends the document.** The
refusal names the layer, and the status is 3. `--unconfined` stays the person's way to print without the worker, and says so.

A layer the broker did not ask for is not missed: off Windows it asks for none, and the report says what it says there.

## What it costs

A Windows on which one layer cannot be laid prints nothing by default, where it printed with a sentence before.
