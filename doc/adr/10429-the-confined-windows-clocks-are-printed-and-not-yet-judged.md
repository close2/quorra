# 10429 — The confined path's clocks are printed and not yet judged

Status: accepted. Session 3377. On ADRs 9366 and 10428.

Code: `print_the_clocks` (`crates/viewer-ui/tests/confined_path.rs`), `examples/confined_against_in_process.rs`.

## Decision

**With `PDFVIEWER_CONFINED_CLOCKS` set, the gate runs `confined_against_in_process` over its documents after the counts and prints what it says.**
No merge sets it. Nothing it prints is judged, because no band was taken: a band needs a quiet machine, and the round that made the gate had none.

**`tools/daily-clocks.sh` is not given this walk yet.** It calls a day whose walk judged no clock row partly judged, and every day would be.

## What is owed

On a quiet day, on the processors no other account reaches (ADR 9805), after building the example:

```text
cargo build --release -p viewer-ui --example confined_against_in_process
PDFVIEWER_CONFINED_CLOCKS=1 cargo test --release -p viewer-ui --test confined_path -- --ignored --nocapture
```

Then bands per machine as ADR 2662 has them, the walk in `tools/daily-clocks.sh`, and the gate in `tools/batch.sh`'s `clock_gates` for `--clocks`.
