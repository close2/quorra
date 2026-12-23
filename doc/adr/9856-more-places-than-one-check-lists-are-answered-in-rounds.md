# 9856 — More places than one check lists are answered in rounds

Status: accepted, built in `crates/pdf-archive-convert/src/settle.rs` (`Rounds`), `lib.rs`
(`Pass`) and `pdf_archive::Report::as_far_as_named`.
Context: finding 3239-M16; ADRs 2534, 2616, 2795.

## The question

A requirement's failure lists at most 4096 places, so that a hostile file cannot make the list as
large as it likes. A remedy handed a list it knows to be cut refused the document: a file with 4097
of a fault that is answered at no loss was not converted, under every profile.

## The ways

- **Refuse**, as before. The 4097th place is no different from the first.
- **Raise the bound.** The same refusal at another number, and more memory for every check.
- **Check the source again with a list as long as it needs.** One more check and not many, but the
  bound is what the list is for, and a second number would have to be argued against the same file.
- **Answer what is listed, check the output, and answer what that lists**, until the output stands,
  chosen. Every round reads a bounded list, and the final check is the one every conversion has.

## Decision

1. Rounds are had only where a failed requirement's list was cut. Any other document is converted as
   it was, and pays one look at each failure's flag.
2. They end after 64 (a quarter of a million places of one requirement), after four gibibytes of
   outputs read again, or at the second round that leaves as many findings as it met. One such round
   is admitted, for writings judged for the first time. Past a bound the refusal names it.
3. A round whose places need a loss the profile does not grant is refused by that requirement's own
   sentence. So a place past the 4096th that is worse than those before it is not missed.
4. The rounds follow one another, and do not nest: at most two outputs are held at once.
5. A round's records are folded into the report as the second conversion's are, with one difference:
   the places a round answers were counted with the source's, so they are counted once.
6. A file a derivation converts on its own still refuses past the list: it is converted once by
   design (ADR 2534).

## Per profile

No answer differs between profiles. A document past the list is now decided by each profile's own
answers, where all of them refused it before.
