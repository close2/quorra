# 10522 — An output intent's profile that reads whole is used, whatever its stream's check value says

Status: accepted. Session 3396. Finding 3394-C01. ISO 32000-2 §14.11.5, §8.6.5.5 and §7.4.1. Amends
[ADR 10477](10477-an-output-intents-profile-and-a-jpeg-2000-images-are-said-too.md).

Code: `ProfileRead::doubted` (`crates/pdf-colour/src/colour/profiles.rs`), `ColourSpace::read_profile`
(`crates/pdf-colour/src/colour/parsing.rs`), `first_usable` (`crates/pdf-model/src/output_intent.rs`), class
`model/output-intent-profile-doubted`.

## Context

Some streams decode to their end and carry an error all the same, most often a check value that is not that of the bytes. An `ICCBased`
space whose profile stream is one of these is drawn by its alternate: §8.6.5.5 states what to draw when the profile is not used, so
declining costs little. The same rule was then asked of an output intent. An intent states no alternate. Declining its profile leaves
every device colour of the page with no meaning but this program's own, because of four bytes that no colour is read from.

## Decision

**The profile is used where its bytes read as a profile, and the page is told of the doubt.** A stream that stops inside its data gives
no profile, as before: the bytes that are there are not all of them.

**The reading is one, the choice is the caller's.** `read_profile_stream` gives the profile with the doubt beside it. An `ICCBased` space
declines it, an output intent uses it, and the archive converter asks the same function what the page was drawn through. The doubt belongs
to the stream and not to the bytes, so a second stream of the same bytes under a right check value is not doubted.

## What it costs

A profile whose bytes really were damaged, and that still parses, colours the page. A curve or a table with a wrong number in it cannot
be told from a right one. The page says that the profile was doubted.
