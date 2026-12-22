# 9776 — A loss a decision carries asks for its own rewrite

Status: accepted and **built**.
Context: `crates/pdf-archive-convert/src/lib.rs` (`rewrites_wanted`), `src/base_standard.rs`
(`losses`), `src/report.rs`; findings 3219-C08 and C07.
Clauses: ISO 19005-2 section 5.1; ISO 32000-2 §7.4.

## 1. What was wrong

The row for section 5.1, that the file adheres to the base standard, is one row with one rewrite and
may carry several losses. A document with an operator written out on one page and a cut image on
another was decided with both losses, and only the operator's rewrite was asked for. The first
output still held the damaged image. The second conversion that settles an output repaired it, so the
archive was right, but the report did not list the stream among what was restated: the loss was
authorised and the change it paid for was not named.

## 2. The decision

`DamagedDataAsDecoded` in any decision's losses asks for the rewrite of that name, as
`ContentAsDrawn`, `PageAsImage` and `RefusedMapAsDrawn` already ask for theirs. The settling
conversion is then left with nothing to do for this file, and the report names the stream.

## 3. A reading that stopped is said too

The validator's report names each place where a reading stopped at one of the reader's own bounds.
The conversion's report took the verdict and dropped the cuts, so a file read in part was reported
in the words of one read whole. The conversion now carries the cuts of its source's reading and of
its output's, printed and in JSON under `cuts`, in the validator's own words. A cut is not a failure
and does not move the verdict; it says what the verdict is about.
