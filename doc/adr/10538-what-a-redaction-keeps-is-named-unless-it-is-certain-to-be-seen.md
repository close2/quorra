# 10538 — What a redaction keeps is named unless it is certain to be seen

Status: accepted. Session 3399. Review 3398's C01 to C06. Clauses: ISO 32000-2 §12.5.6.23, §8.6.5.6, §8.7.3.1, §9.6.4, §12.5.5.
Amends decision 3 of ADR 9964. Extends ADR 10450 and ADR 10456. Code: `redact/kept.rs`.

## Context

An object that a page draws twice, marked once, keeps for the other placement what the region covers at this one. That is content the
reader sees anyway, or it is what somebody marked and nobody sees again. The report has to say the second. It asked whether a placement was
hidden, one way of hiding at a time, and each audit found another: no alpha, a hidden group, a mask's own group, a later mark, a layer
inside the kept form.

## Decision

1. **The question is turned round. What is kept is named unless every line of one closed list holds.** The list is in `kept.rs`, and a way
   of hiding that nobody thought of is named by it.
2. **A form kept for another placement is always named.** What its stream draws can hide in as many ways as there are operators.
3. **A picture passes in silence only where** it is plain `DeviceGray` or `DeviceRGB` samples with nothing beside them, is painted opaque
   and upright, lies whole on the page and in its clip, is no smaller than where it was cut, and has no later mark or annotation near it.
4. **A copy is named where it holds what another copy lost** and its own placement does not pass the list. Two copies that each lost the same
   samples are not named: the samples went.
5. **A cell kept for another tile is named unless that tile passes the list.** It is still kept, as ADR 9964 decides.
6. **A Type 3 glyph's description is named where only removed codes showed it.** The code goes, and the font keeps the drawing.

## Not chosen

Silence for a form that hides nothing. Review 3398 expected it. It would need a second reader of every operator, and a gap in that reader is
marked content left without a word.

Following a picture's colours through a profile, a palette or a tint transform. Each may give two samples one colour.

## What it costs

The report names more than has to be named: a logo in a form, drawn on a page twice and marked once, is one line. Where a glyph of text ends
is not measured: its box is taken three times as wide and as high, which is a choice. Whether the glyph of a remaining Type 3 code is itself
hidden is not asked.
