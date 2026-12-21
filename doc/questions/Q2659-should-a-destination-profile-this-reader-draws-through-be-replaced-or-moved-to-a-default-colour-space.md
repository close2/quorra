# Q2659 — Should a destination profile this reader draws through be replaced, or moved to a default colour space?

Source: round 3159; ADR 2007; `doc/profiles/keep-everything.toml`; `doc/pdf-a-mitigations.md` section 4.1
(`graphics/destination-profile-class-and-colour-space`); ISO 32000-2 §14.11.5 Table 401, §8.6.5.5, §8.6.5.6.
Status: **open** — answered when `A2659-should-a-destination-profile-this-reader-draws-through-be-replaced-or-moved-to-a-default-colour-space.md`
exists beside this file.

## Recommendation

**Move the producer's profile to a `DefaultRGB`, `DefaultGray` or `DefaultCMYK` space and give the intent the
replacement** (option 2 below), where the profile's class is one ICC.1 defines. On the witnesses nothing this
reader draws moves, and the producer's profile stays in the file as the one its colours are drawn through.

## What the round found

`keep-everything` answers this row `preserve` with `replacement = "supplied"` and `keep-rejected = "attach"`.
ADR 2007 builds the row only where this reader does not draw through the profile, so the replacement moves
nothing there. Three veraPDF documents stay refused: `6-2-3-t03-fail-a` (its `PDF_A-2b` and `PDF_A-4` copies)
carries Adobe RGB (1998) with class `scnr`, an input-device profile, and `PDF_A-1b`'s `6-2-2-t03-fail-a` carries
an sRGB profile whose class is `xxxx`, which ICC.1 does not define. Each page draws `DeviceRGB` through it.

The round drew each page at 72 dpi as it stands and with the change, by hand-edited copies:

| change | `6-2-3-t03-fail-a` (both copies) | `6-2-2-t03-fail-a` |
|---|---|---|
| intent's profile replaced by the shipped sRGB | 4 600 pixels move: (0,197,173) becomes (48,195,173) | none move |
| that, and the producer's profile as `DefaultRGB` on the page | none move | not built: an `ICCBased` space states a profile of a class ICC.1 defines |

ISO 32000-2 §14.11.5 makes the intent describe an output device: Table 401's `DestOutputProfile` is "the
transformation from the PDF document's source colours to output device colourants". A scanner's profile is not
that, which is why ISO 19005 refuses it there. §8.6.5.6 has a default colour space stand in for a device
space wherever the page draws one, and §8.6.5.5 admits an input profile in an `ICCBased` space. The copy above
fails veraPDF only at 6.1.7.1, where the hand edit broke a stream's syntax.

## The ask

What should `preserve` do at this row where this reader draws through the producer's profile?

1. **Replace it, as the catalogue says.** The intent takes the supplied or shipped profile, the producer's is
   kept as a file at 4f and 4e and named in the report and history everywhere, and the decision states that
   every device colour drawn through it moves. On the witness a teal moves 48 levels in red.
2. **Move it to the default colour space** (recommended). The producer's profile becomes `DefaultRGB` (or Gray,
   or CMYK, by its `/N`) in every resource dictionary the page's content uses, and the intent takes the supplied
   or shipped profile. What the screen draws stays; what a press is told its destination is changes, and the
   decision says so. A profile of a class ICC.1 does not define falls to option 1 or 3.
3. **Keep the row refused.** The profiles answer it `stop` where this reader draws through the profile.
