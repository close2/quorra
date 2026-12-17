# 8189 — A FormCalc function is a built-in where chapter 25 heads it

Session 2998. Status: **accepted**. Finding 2480-F08. Context: ADR 2482 (the subset of built-ins this evaluator carries
out and the refusal of the rest by name), ADR 8153, `crates/pdf-formcalc/src/eval.rs`.

## What was wrong

`BUILT_INS` is "every built-in function chapter 25 documents, with the page it is on", and `call` refuses a name in it
before it looks at the script's own functions, because page 1076 says a built-in "take[s] precedence over user-defined
functions". Three rows were not that: `eval` at page 1146 (which holds `Put()`), `null` at 1147 (`Ref()` and `Exists()`)
and `messagebox` at 1076 (where it is `$host`'s method in Example 25.32). Chapter 25 has no heading for `Eval()`,
`Null()` or `MessageBox()`; `null` lexes as a keyword, so its row was never reached. A script's own `func Eval(x)` or
`func MessageBox(x)` was refused as "the built-in function … (page 1146)", a page that says nothing of it. The finding's
second claim, that `upper` stands twice, no longer holds: it stands once, at page 1140.

## Decision

The three rows are removed, and the table's comment says which names it holds and why those and no others. The
rule is page 1076's: where chapter 25 has a heading, the built-in wins whatever the script defines, and where it has
none the script's own function is the one called. A name with neither is the script's "function … is unknown", as for
any other.

## Tests

`chapter_25.rs`'s `a_user_function_may_take_a_name_no_built_in_has`: `Eval` and `MessageBox` are the script's, `Abs`
is still the chapter's.
