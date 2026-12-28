# 10528 — An unread destination profile is replaced for the family its header and `/N` agree on, or else for what the file paints

Status: accepted. Session 3396. Finding 3394-C05. ISO 32000-2 §8.6.5.5, Table 65; ISO 19005-2 and ISO 19005-4 sections 6.2.3 and 6.2.4.3.
Amends [ADR 10479](10479-a-destination-profile-that-cannot-be-read-is-replaced-by-its-family.md).

Code: `family_of_the_unread` (`crates/pdf-archive-convert/src/prepare/colour_and_graphics.rs`).

## Context

The converter needs to know which device colour the new profile is to license. It took the header's word, or `/N 3` for RGB, and refused
every other file, with a reason that had stopped being true. Table 65 gives `/N` one meaning for 1, 3 and 4. And a header that names CMYK
over a stream that states three components was given a CMYK intent, which licenses none of the file's `DeviceRGB`.

## Decision

1. The header's family, where `/N` states the same number of components or none.
2. Otherwise nothing the file states can be relied on, and **what it paints decides**: RGB or CMYK, whichever it paints in, and grey where
   it paints in neither. The profile is there for those marks, and no colour moves.
3. Where it paints in both, the family its header names. Where the header names none, the file is refused, and the reason says so: one
   output intent licenses one of the two.

Where the marks decided, the report says so beside the profile it names.

Grey is licensed under an intent of any family, so there any profile the operator names is taken.

## What it costs

The file's marks are looked through once more, in a file whose profile contradicts itself and in no other.
