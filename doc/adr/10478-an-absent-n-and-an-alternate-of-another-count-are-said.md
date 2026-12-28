# 10478 — An ICC profile stream without `/N`, and an `/Alternate` of another count, are said and drawn as they were

Status: accepted. Session 3385. Finding 3376-N03. ISO 32000-2 §8.6.5.5, Table 65. Beside
[ADR 10421](10421-a-profile-is-used-whatever-n-says-and-the-difference-is-said.md).

Code: `ColourSpace::parse_icc_based` (`crates/pdf-colour/src/colour/parsing.rs`), classes `colour/icc-components-unusable` and
`colour/icc-alternate-mismatched`.

## Context

Table 65 requires `/N` and gives the alternate "the number of components specified by N". An absent `/N` was filled in from the profile, or
with three, and an alternate of another count was drawn, both in silence.

## Decision

Both are departures and both are said. What is drawn stays: the profile where it is read; the alternate by its own count, since it is the
space the producer named for a reader without the profile; and `DeviceRGB` where nothing states a count. An `/N` of 2, or past 4, is
said the same way where the device space of `/N` is what is drawn and there is none.

The alternate is compared only where it stands in for the profile. Where the profile is used the alternate is not read, and reading it to
find fault with it would cost every sound page.

## What it costs

An output intent's stream without `/N` is not said: its profile states the count, and nothing else there is read by one.
