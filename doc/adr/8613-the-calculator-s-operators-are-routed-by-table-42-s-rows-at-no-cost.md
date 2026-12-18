# 8613 — the calculator's operators are routed by Table 42's rows, at no cost

Session 3051. Status: **accepted, built**. Rows: §7.10.5 and §7.10.5.2 (`implemented`, unchanged;
they name `function.rs`, which is where the code still is). Context: `doc/todo/74` item 16, which
names `function.rs::apply_operator` among the long functions; ADRs 8574 and 8589, whose method this
is; habit 93 (a split proved by the multiset of its lines); CLAUDE.md's rule that an optimisation, and
so any change on a measured hot path, is justified by a benchmark and explained by a comment.

## What it was

`apply_operator` applied one of Table 42's operators to a type 4 function's operand stack in one
function of 352 lines under `#[expect(clippy::too_many_lines)]`, whose reason was that "one arm per
PostScript operator reads better as a single table". It runs once per operator of every evaluation,
and §8.7.4.5.2's type 1 shading evaluates once per device pixel (ADR 0339).

## What it is

The reason is right that the operators are a table and wrong about its shape: ISO 32000-2 §7.10.5.2's
Table 42 has rows, and Annex B summarises each row under a subclause of the same name. So the body
is that table — every operator routed to its row's function — and each row is a function of its own
citing §7.10.5.2 and its Annex B subclause:

- `arithmetic_operator` — the arithmetic row, §B.2, with `arithmetic2` and `arithmetic1`;
- `relational_boolean_or_bitwise_operator` — the relational, boolean and bitwise row, §B.3, with
  `logic`;
- `stack_operator` — the stack row, §B.5.

`pop`, `unary` and `binary`, which two rows share, moved from inside `apply_operator` to the module.
The conditional row, `if` and `ifelse`, never reached `apply_operator`: `compile_block` turns each
into a jump that `evaluate_postscript` takes, and the router's documentation says so. Each row
function ends in a `_ => {}` arm for the other rows' operators, which the router never sends it.

## What the routing costs, and why it is written as it is

Measured with callgrind, counting only the evaluation loop: every type 4 function of
`doc/corpora-own` and `doc/pdf.js/test/pdfs` (42 functions) evaluated over a grid of its domain
widened by a fifth on each side (30 244 points), five times, in a probe built under the workspace's
release profile once from `git archive` of `main` and once against this change. Instruction counts
are exact across repeats and do not depend on the machine's load.

| routing | instructions | against `main` |
|---|---|---|
| `main`: one `match` of every operator | 401 966 624 | |
| three or-patterns, one per row, passing `operator` on | 412 817 139 | +2.70% |
| one arm per operator naming its operator again | 406 883 549 | +1.22% |
| the same, with the row functions `#[inline(always)]` | **400 973 109** | **−0.25%** |

The first form was inlined whole and still cost 4.5 instructions an operator more (52.1 to 56.6 per
`apply_operator` call): the row's `match` ran after the router's, on the same value. The second let
each arm's argument be a constant, but `arithmetic_operator`, now called from 21 places, stopped
being inlined and paid a call and its own `match`. With all three row functions inlined into every
arm, each arm folds to its own operator's code and the router is the only `match`. Wall clock,
seven interleaved runs at a load near 70, agrees: medians 644.3 ms before and 635.3 ms after, inside
the noise. The `inline(always)` is what the count rests on, so `apply_operator`'s documentation
carries the figures and each row function points at them; clippy's `inline_always` fires on
`stack_operator` alone, which carries the `expect`.

## The proof that it is a move

**The text.** `apply_operator` before (`main` `fc4c65c98`, its doc comment to its closing brace)
against the new code from its doc comment to `stack_operator`'s closing brace, as multisets of code
tokens and comment words: the code tokens removed are the old expect's lint name and its reason
string and nothing else. Every arm, every helper and every comment moved unchanged; what was added
is the router's 40 arms, the three row functions' signatures and `_ => {}` arms, the attributes, and
the documentation above. The rest of the file is byte-identical.

**The behaviour.** A probe evaluated every type 4 function in `doc/corpora`, `doc/corpora-own`,
`doc/pdf.js/test/pdfs`, `doc/specs` and the SafeDocs and openpreserve caches over the same grid,
hashing every output bit and printing each function's recorded evaluation fault, built against
`main` and against this change: **4 498 functions from 2 097 documents, 840 447 points, every output
bit and every fault identical line for line**; none was refused at parse. Each parse also runs
`fold_constants`, which applies the same operators to every closed island of literals, so the
folding path is held by the same comparison.
