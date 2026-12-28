# 10527 — A supplied profile written for one that could not be read is a loss where it moves a colour

Status: accepted. Session 3396. Finding 3394-C04. ISO 32000-2 §14.11.5; ISO 19005-2 and ISO 19005-4 section 6.2.3. Amends ADR 2007 and
[ADR 10479](10479-a-destination-profile-that-cannot-be-read-is-replaced-by-its-family.md).

Code: `Rejected::never_drawn_through`, `Rejected::reinterprets` (`crates/pdf-archive-convert/src/rejected_destination.rs`),
`replaced_destination` (`crates/pdf-archive-convert/src/prepare/colour_and_graphics.rs`).

## Context

A page whose output intent cannot be read is drawn as though the file stated none. The profiles this program writes in its place state
those same colours, so nothing moves. The operator may name another profile. Its greys, its reds are its own, and the page's then move.
For CMYK that was a loss the operator is asked for. For grey and for RGB the converter said that the colours are stated as they were shown.

## Decision

**What moves is asked in one place for all three families.** Under a profile of this program's, no colour of its family moves. Under the
operator's own, those of its family do, wherever the file paints one that no default space answers for: that is the loss
`destination-profile-replaced`. A CMYK profile of either kind moves the greys and the transparent pages beside it, as before.

**The report names the rejected profile in every case**, and PDF/A-4f and PDF/A-4e keep it as a file where its stream decodes at all.
Of the operator's profile it says that no page paints a colour it decides, and not that it states the colours as they were shown.

**Whether the page was drawn through the profile is asked of the function the page asked**
([ADR 10522](10522-an-intents-profile-under-a-wrong-check-value-is-used.md)). The converter decoded the stream for itself and took a
profile the page had not used: it wrote that as the page's default space, and said that every colour stayed as it was.

## What it costs

An operator who names a grey or an RGB profile for such a file has to grant the loss, where the file was converted without a word before.
