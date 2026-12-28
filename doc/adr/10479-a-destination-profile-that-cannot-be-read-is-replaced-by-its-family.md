# 10479 — A destination profile of a class PDF/A bars, and that cannot be read, is replaced by one of its family

Status: accepted. Session 3385. Finding 3384-C08. ISO 19005-2 and ISO 19005-4 section 6.2.3; ISO 32000-2 §14.11.5. Amends ADR 2007, which
answered an RGB slot alone.

Code: `replaced_destination` (`crates/pdf-archive-convert/src/prepare/colour_and_graphics.rs`), `Rejected::never_drawn_through`
(`crates/pdf-archive-convert/src/rejected_destination.rs`).

## Context

A scanner's profile over grey or CMYK, damaged in its curve, used to be read all the same, and the converter replaced it as one that this
reader draws through (ADR 9816). ADR 10420 refuses it, and the converter then refused the file: ADR 2007 replaced an unreadable profile
only where its stream states `/N 3`. The reasons it gave have gone since. This reader draws `DeviceCMYK` through its assumed inks, whose
profile is shipped (ADR 2701), and an RGB intent licenses `DeviceGray`.

## Decision

The family is the one the profile's header names, where the stream's `/N` does not contradict it; otherwise
[ADR 10528](10528-the-family-of-an-unread-destination-profile.md) says how it is found.

- **Grey** takes the shipped sRGB profile and loses nothing: this reader drew the greys as sRGB greys, and they are drawn so after.
- **RGB** takes the shipped sRGB profile and loses nothing, for the same reason.
- **CMYK** takes the profile of the assumed inks, or the operator's own. The `DeviceCMYK` colours stay under the first. A `DeviceGray`
  colour becomes the black ink alone and a transparent page may blend elsewhere, so a file with either is converted at the loss
  `destination-profile-replaced`, which the operator grants, and any other at none.

Under a profile the operator names, the colours of its family move, and that is the same loss
([ADR 10527](10527-a-supplied-profile-that-moves-a-colour-is-a-loss.md)).

The unread profile is never made a default colour space, since nobody can say what it means.

## What it costs

A CMYK file that paints a grey needs the loss granted. The `/DefaultGray` that keeps the greys of a file without an intent (ADR 4066) is
written for the row on `DeviceGray`, which a file with an intent does not fail.
