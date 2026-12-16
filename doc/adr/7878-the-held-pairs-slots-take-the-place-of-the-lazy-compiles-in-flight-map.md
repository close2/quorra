# 7878 — The held pair's slots take the place of the lazy pipelines' in-flight map

Session 2959, a perf round. Status: **accepted** for the rebase; the merge of the pair stays with the
counts below. Rows: none (no clause; `raster-gpu`'s pipeline store). Context: ADR 6879 and ADR 6933 (the
held pair, rounds 2834 and 2841, on `round-2834-2841-held`), ADR 7493 (`bd7a39062`, the page lane's
lazy kinds compiled after page one), ADR 7061 and ADR 7397 (the load rows), review 2327's H05.

## The question

Both trees answer H05 — a frame that needs a built pipeline waits for an unrelated compile — and they
conflict in all four of `pipeline.rs`, `function.rs`, `tests.rs` and `warm.rs`. `main` keeps one store
lock and a map of the compiles in flight, each a `Mutex<()>` its compiler holds; the pair keeps one
`OnceLock` slot per `(Kind, format)` in a table locked only to find or add a slot, the layouts and the
modules in once-cells of their own, and the generated shaders of ADR 0053 under a lock of their own.
Which does the rebase keep?

## The decision

**The pair's slots, whole; `main`'s in-flight map goes.** `main`'s map takes the store lock off a
fixed-table compile only: the modules' parse and every generated compile still run under it, so a turn
that needs a built pipeline still waits behind either. That is the half of H05 `main` leaves, and the
pair's construction closes it with less code (no map to clear, no second look-up after the slot).

**The lazy compile meets the slots as any asker does.** ADR 7493's burst asks `PipelineStore::get` from
the warm-up thread after the first frame, like every caller (the module's rule: a change to what a device
warms cannot change what a frame compiles). A turn that needs the kind the burst is compiling waits in
that kind's slot, as on `main`; a turn that needs anything else waits for nothing. A device going between
two kinds stops the burst there, unchanged.

**`main`'s three tests, on the pair's hooks.** The page kinds after a frame reads `is_compiled`. The
in-flight test is the pair's two (an ask for another pipeline, a layout and a third compile return during
a stopped compile; a second ask for the stopped one waits and nothing compiles twice), which decide its
two claims by the stall hook rather than by a held mutex. The device-going test stops the first page
kind's compile with the stall hook and lets the device go only once that compile has begun, which a
held slot could not make sure of. `raster-gpu`'s 23 `pipeline::` tests pass on the RX 580.

The rebase is the pair's two commits on `main` `c36950895`, authorship kept, the conflicts resolved as
above and nothing else changed; the pair's second commit applies with no conflict.

## The held rows, read

The gate's child, release with line tables, `main`'s beside the rebase's, under `perf stat -e
instructions:u` and the walk lock, six children an arm alternated, loads 32 to 55 (thousand millions,
least / median / greatest); `commands` and `step_bytes` equal in every child:

| row | `main` | rebase | least, median ratio |
|---|---|---|---|
| ISO 32000-2 p101 | 10.007 / 10.479 / 11.903 | 10.399 / 11.080 / 11.517 | 1.039, 1.057 |
| `issue19802` p1 | 8.927 / 10.162 / 10.715 | 8.776 / 9.708 / 10.409 | 0.983, 0.955 |

A tenth's swing inside an arm, so each row was read by symbol: callgrind of one child an arm, the two
run together, differences summed by function.

| row | `main` | rebase | the pipeline store | the child's sampler | allocator | the rest |
|---|---|---|---|---|---|---|
| ISO p101 | 8 510 757 329 | 8 551 218 830 | −47 879 | +33 820 877 | +4 994 756 | +1 693 747 |
| `issue19802` | 7 244 034 859 | 7 330 485 849 | −48 431 | +54 663 063 | +24 148 718 | +7 687 640 |

**What each held count is made of.** The store's own code is about 48 thousand instructions a child
*cheaper* on the rebase (`get` without `finished`'s second look-up: 65 285 to 44 622 and 62 707 to 40 350,
the key's hash 73 980 to 44 820 and 69 660 to 40 500). Every count that rose is the harness's: the
device-clock sampler's sysfs reads (`device_clock::starred_in`, `read_to_string`, the string searches),
the allocations and parses they make, and `warm_the_cores`' spin, each a thread whose work grows with the
child's wall time rather than with its frames. The interpretation's, the encode's and the device's
symbols together moved by −15 748 and −21 998. The pair adds no work to a turn; its held counts are the
load's.
