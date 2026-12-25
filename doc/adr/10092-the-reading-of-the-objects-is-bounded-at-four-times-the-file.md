# 10092 — The reading of the objects is bounded at four times the file

Status: accepted. 2026-12-25. Review 3295, as audited by review 3304 (findings C03, C06). Clauses:
ISO 32000-2 §7.3.4.2, §7.3.8.2 (and §12.8.2.2.2 by way of the comparison).

## Context

ADR 9958 parses the current file once and keeps one number for each object — the last byte its
reading looked at (`is_read_within`) — so a comparison against each of many signed states costs one
reading of the file and not one for each. But §7.3.8.2's recovery searches for `endstream` where a
`/Length` is wrong, and a file may write many objects over one another: twenty thousand stream
headers before the one `endstream` that ends them all, as many strings each inside the one before,
as many that no parenthesis closes and so are read to the end of the file. The pass
then reads the file once for each object, and neither it nor the readers a comparison opens had a
bound on that.

## Decision

1. **The pass ends at `TIMES_THE_FILE` — four times the file.** `read_extents` stops once it has
   read four times `bytes.len()`, and an object it did not come to is answered `false` by
   `is_read_within` rather than guessed at. What is counted is the furthest position the tokens came
   to, taken back or not (`Parser::bytes_read`, `Lexer::furthest`), the white space passed over
   before an object on disk, and what a length check or a refused stream read past the tokens. A
   look-ahead counts because `0 (` is an integer and then a string that may run to the end of the file,
   read to see that it begins no reference. A
   well-formed file is read about twice, because a file on disk is parsed through windows that grow:
   over the 212 documents of `doc/corpora` above 300 kB whose pass ran, opened from disk, the median
   was 2.0 times the file. One was above three: a damaged file of 23 MB that wanted 8.8, is stopped at
   4.1, and has its remaining objects read in each state instead.

2. **Each reader of a pair is held to the same figure.** In `read_otherwise`, a comparison ends with
   `NotComparable::NotReadOneWay` once either reader has `bytes_parsed()` past four times its file.
   One reading of each object is one reading of the file; an object found by its own header is read
   twice; what comes to more than that lies inside other objects, which is the shape the bound
   refuses.

## Not chosen

Counting every reading of a byte. A look-ahead is two tokens long and is read again when it is not
taken, so an honest array of integers would count three times over. Within one parse a byte counts
once and is read a few times at the most; what a growing window reads again is counted again.

## Consequences

Past the pass's bound an object is read in both states instead, which is the work the pass was there
to save. Past the pair's the comparison ends without an answer, and says so. Tests:
`extents.rs::objects_that_run_to_one_end_cost_the_file_once`, which builds four such files of twenty
thousand headers and holds the pass below six times the file; and
`what_reads_otherwise::objects_that_run_over_one_another_are_not_compared`.

Amends ADR 9958.

## Still open

The walk of the signed revision (`reach::ways`) and the ranking of the changed objects (`classify`)
have no bound on the bytes they parse (finding C06). `bytes_parsed` does not answer for the ranking:
the document at hand has counted a whole session by then. A bound for both is a question of its own.
