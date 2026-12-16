# 7823 — A backward step clear of the last run is a word gap

Session 2952, an audit round (review 2368, finding X04). Status: **accepted and built**
(`Interpreter::separate_text`, `Interpreter::measured_gap` and `ShowRun` in
`crates/pdf-model/src/content/text/readback.rs`; `WordGaps::run_start`; the test
`content::text::tests::a_backward_step_clear_of_the_last_run_is_a_word_gap`). ADRs 1490, 1515,
5558.

## The question

`separate_text` wrote a separator for a step across the line or forward along it. A step backward
wrote nothing, and right-to-left text stored in reading order is exactly that: each word placed to
the left of the last. Every Hebrew or Arabic word on such a line ran into the next, in a copy and
for a phrase search.

## The reading

The standard states no word break for an untagged page: §14.8.2.6.2 makes a tagged document state
its white space precisely so that a processor need not rely on "heuristics based on information
such as glyph positioning on the page". §14.8.2.5.3 NOTE 1 says right-to-left text may be stored in
either order. So this is a choice, and it follows the forward rule's own measure.

## The decision

Where the pen steps back along the line, the gap is the distance from the end of the new run to
the start of the last one, in the same text space a forward step is read in: the last run's start
is remembered on the page (`WordGaps::run_start`), and the new run's reach is §9.4.4's
`(w0 × Tfs + Tc + Tw)` summed over its codes without `Th`, computed only on a backward step. A gap
is recorded as a forward step is, with the same provisional space and the same per-font threshold
at the page's end. Where the two runs overlap — text struck twice for bold, an overprint — nothing
is written. Vertical writing keeps the forward rule alone.

Two cases are left alone: a run that advances nothing (a mark of no width sits on its neighbour and has
no end to measure from), and anything inside a `/ReversedChars` sequence, whose strings state their own
breaks (§14.8.2.5.3's example writes them in).
