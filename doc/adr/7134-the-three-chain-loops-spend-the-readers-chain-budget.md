# 7134 — The three chain loops spend the reader's chain budget

Session 2866. Status: **accepted** and **built**. Context: ADR 3949 (its cost section names these
loops as the first things left); review 2307 S05, review 2387 Y03; ISO 32000-2 §7.3.8.2 Table 5.

**The decision.** `pdf-archive`'s `ascii_stage_cut_short`, `pdf-archive-convert`'s
`each_stage_in_front_of_the_codec` and `pdf-transform`'s `lossless_chain` each run a `/Filter`
chain stage by stage, and each gave every stage the whole `document.limits()`, so a chain of n
stages could spend n budgets. Each now holds one `pdf_syntax::filter::ChainBudget`, the reader's
own construction (reused, not rebuilt), and runs every stage through `decode_stage`. A stage past
what is left is `FilterRefusal::TooLarge` naming the chain's bound: the converter's walk returns
it, and the other two answer "not judged" and "not decoded" as they answer every refusal.

**Tests**, one per site, each a chain whose stages each fit the bound and whose sum does not, with
a control under a bound that holds them all; each failed with the budget built per stage.

**What it does not reach.** `ASCIIHexDecode` checks no length bound (its output is at most half its
input), so `ChainBudget::decode_stage` charges its output without refusing it, and a chain's total
can pass the bound by that stage. The test plants its overrun in front of the ASCII stage for that
reason. Closing it is a check in `pdf-syntax`, beside the stage, not in these loops.
