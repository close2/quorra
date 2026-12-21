# 9548 — A record's line breaks and characters are classified once

Session 3177. Status: **accepted**, built in `crates/xfa-form/src/layout/text.rs` (`Places`) and `layout/rich.rs`.
Context:
review 3169's X05; XFA 3.3 pages 56–58; UAX #14; ADR 7581.

Each line measured the whole of what was left of its record and then classified it by UAX #14, though it ended a few
characters on. A record of 8 192 lines measured 134 million bytes; one of 16 384, 537 million.

A record is now classified once, its break opportunities and the places page 58 lets a word be broken at held by
offset. How many characters fit is found by doubling a prefix until one does not and halving between the last two, and
the line ends at the last opportunity within them. The widths measured are a few times the lines' own length, however
long the record is.

**The assumption**, taken and not proved: a longer prefix is no narrower than a shorter one, a pair's kerning taking
back less than the character it belongs to. Where a face broke it, a line would end at an earlier opportunity than the
last that fits, and would still fit.

In rich text the spans a line crosses are found by halving for the same reason.
