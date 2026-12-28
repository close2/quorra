# 10525 — The space drawn in place of an `ICCBased` one is held by its name, and only a profile by its stream

Status: accepted. Session 3396. Finding 3394-C06. ISO 32000-2 §8.6.5.5 and §8.6.5.6. Amends
[ADR 10476](10476-what-was-said-of-a-space-is-kept-with-the-space.md).

Code: `Interpreter::set_colour_space` (`crates/pdf-model/src/content/colour.rs`), `ColourSpace::Icc`.

## Context

An `ICCBased` space is remembered by its stream, whatever dictionary names it, because the stream is all of it. That holds where the
profile is used. Where it is not, §8.6.5.5's alternate is drawn, and that is mostly a device space. What a device space means is the
resource dictionary's to say. A form with its own `/DefaultRGB` was given the space of the page's.

## Decision

**A space is remembered by its stream where the stream's profile is what it is.** Any other is remembered by its name and its dictionary,
like every other named space. The profile's reading is still kept for the document, with what was said of it, so nothing is decoded twice.

## What it costs

A document that names one damaged profile from many dictionaries builds the alternate once for each.
