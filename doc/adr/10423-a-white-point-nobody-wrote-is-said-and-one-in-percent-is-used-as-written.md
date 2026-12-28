# 10423 — A white point nobody wrote is said, and one in percent is used as written

Status: accepted. Session 3376. Finding 2333-K05. ISO 32000-2 §8.6.5.2 to §8.6.5.4, Tables 62 to 64.

Code: `white_point` (`crates/pdf-colour/src/colour/entries.rs`), classes `colour/white-point-unusable` and `colour/white-point-not-unit`.

## Context

The three tables require `/WhitePoint`, and have its X and Z positive and its Y equal to 1.0. A missing or unusable one was read as D50
without a word, and a Y other than 1.0 was used without one.

## Decision

**D50 stays the substitute, and is said.** It is the connection space's own white, so the adaptation does nothing and what the
dictionary does state is what is drawn. Refusing the space would lose a gamma and a matrix that are there.

**A white point whose Y is not 1.0 is used as it is written, and said.** It is a scale. The adaptation divides it out again, and a
`CalRGB` matrix is stated in the same units, so a producer that wrote both in percent wrote one consistent space. A Y within 0.00005 of
1.0 is a rounding and nothing is said of it.

## What it costs

Nothing moves on any page. A `CalRGB` whose white is in percent and whose matrix is not draws too dark, as it did, and is now said.
