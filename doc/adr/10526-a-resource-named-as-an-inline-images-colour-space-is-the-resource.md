# 10526 — A resource named `/RGB`, `/G` or `/CMYK` is the resource

Status: accepted. Session 3396. Finding 3171-G05. ISO 32000-2 §8.6.8 and §8.9.7.

Code: `reserved` and `ColourSpace::by_name` (`crates/pdf-colour/src/colour/parsing.rs`), `crates/pdf-archive/src/survey.rs`, class
`colour/family-named-in-short`.

## Context

§8.6.8 has `cs` and `CS` take a name that the resources define, but for four that select a space by themselves: `DeviceGray`, `DeviceRGB`,
`DeviceCMYK` and `Pattern`. The short names `G`, `RGB`, `CMYK` and `I` are Table 92's, and §8.9.7 admits them in an inline image alone.
This reader read the short ones as the device spaces everywhere, and `CalGray` and `CalRGB` too. So a producer that called its own
`ICCBased` space `/RGB` had it drawn as `DeviceRGB`, and the archive check found a device colour where the file has none.

## Decision

**The four reserved names are themselves, and every other name is asked of the resources first.** The interpreter and the archive check
ask one function which names those are.

**A short name the resources do not define is read as before, and said.** It names nothing, and what it abbreviates is the nearest reading.
So is a family name in short at the head of a colour space array.

**An inline image is not touched.** Its reader writes the short names out before a space is read, and §8.9.7 lets it name a resource
too, by a name that is none of the short ones.

## What it costs

A file that defines a resource under such a name draws in that resource's colours, where it drew in the device's. No file that names none
is read otherwise: for the three device names the first question is still the only one.
