# 10454 — A Type 3 glyph is measured once in a walk

Status: accepted. Session 3380. Review 2500's W15, the half that ADR 8830 left. Clause: ISO 32000-2 §9.6.4. Extends ADR 1363.
Code: `redact.rs` (`Type3Marks`).

## Context

A `d0` glyph of a font whose `/FontBBox` is all zero has its box measured by running its description. That was done at each occurrence.

## Decision

**A measured box is kept for the walk by code, line width and miter limit**, which is all that the answer depends on besides the font. A box
that the description or the font states is kept by code alone.

**The count**: 2 002 occurrences of one glyph at two line widths were 2 002 runs, and are 2.

## What it does not save

A stream that sets another line width before each glyph has each one measured. Each is charged to the walk's bound (ADR 10539).
