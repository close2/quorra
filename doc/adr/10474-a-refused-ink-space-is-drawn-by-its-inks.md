# 10474 — A `Separation` or `DeviceN` space whose alternate or tint transform cannot be used is drawn by its inks

Status: accepted. Session 3385. Findings 3384-C05, C06 and 3376-N01. ISO 32000-2 §8.6.6.4, §8.6.6.5, §10.8.3 and §11.7.4.2. Extends
[ADR 10422](10422-a-tint-transform-that-does-not-fit-its-alternate-is-refused.md).

Code: `ColourSpace::drawn_by_its_inks` (`crates/pdf-colour/src/colour/separation.rs`), `Refused::AlternateSpace` and `Fallback::Inks`
(`crates/pdf-colour/src/refusal.rs`).

## Context

A display always reverts to the alternate space, through the tint transform (§8.6.6.4). The standard says nothing of a space that has
neither. This reader drew a refused `Separation` as a grey for an operator, did not draw an image or a shading in one at all, and told
the page a grey was drawn for all three. It drew a refused `DeviceN` in `DeviceGray`, so its first tint was a grey value: full ink was
white. The space then took one number where the file gives one a colourant, and the page was told that the file's operands were wrong.

## Decision

**The space is drawn by its inks, each on its own.** What the file still says of an ink is kept, and only the rest is chosen:

1. An ink that is one of the process colourants is itself. §8.6.6.5 reserves `Cyan`, `Magenta`, `Yellow` and `Black` for them, and an
   attributes dictionary's `/Process` names the components of its own space.
2. An ink that Table 70's `/Colorants` holds a `Separation` space for is drawn through that.
3. Any other ink is the grey `1 − tint`. A tint is subtractive and 1.0 is the darkest, which is the clause's; that the ink is grey is ours.

Several inks are multiplied, as §10.8.3 has a simulated press do. So more ink is never lighter and full ink of an unknown colourant is
black. The space takes as many numbers as it names colourants.

**It is done where the space is read**, so an operator, an image, a shading and an `Indexed` table draw the same colours, and the page's
sentence is one that is true of all of them.

**It displaces nothing the file says better.** A `/DefaultCMYK` or another default space that is refused so leaves the device space it was
to replace (§8.6.5.6). An `NChannel` space whose attributes dictionary gives a refused space for its process colours or for one of its
inks is read without that, by its tint transform (§8.6.6.5). The page is told either (`ColourSpace::parse_or_else`,
`Refused::DefaultSpace` and `Refused::InkDescription`), at `g`, `rg` and `k` as at `cs`
([ADR 10524](10524-a-default-space-that-is-refused-is-said-at-every-operator.md)).

**A press is not told the choice.** A colourant whose space was refused still has no plane of its own (ADR 1329).

## Which files drew a colour and are now refused

ADR 10420 and ADR 10422 refuse these, which drew before:

- a tint transform of more, or of fewer, outputs than the alternate has components;
- an alternate that is `ICCBased` over a profile ADR 10420 or 10419 refuses, where what stands in for the profile (`/Alternate`, or the
  device space of `/N`, or `DeviceRGB` with no `/N`) has another number of components than the profile had;
- an alternate that is `ICCBased` with an `/N` that is not its profile's count, where the transform was written for the `/N`.

In each the values of the transform are of a space that nobody can name, so they are not drawn. A process ink or an ink of `/Colorants`
keeps its colour.

## What it costs

- A coloured spot ink is grey. The page is incomplete and says which part of the space it was.
- Inks past the thirty-second of one space are counted and not drawn, the bound §10.8.3's simulation has here.
- A `DeviceN` array that names no colourant is still no space, and its number is read as `DeviceGray`. A `Separation` that does not
  name its colourant is a space of one ink.
- A caller that parses a space without a place for reports is given the inks where it was given nothing. The converter's and the
  redaction's are of these; the count of components they read is the file's.
