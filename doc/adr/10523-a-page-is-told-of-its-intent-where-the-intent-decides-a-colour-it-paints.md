# 10523 — A page is told of its output intent where the intent decides a colour the page paints

Status: accepted. Session 3396. Finding 3394-C02. ISO 32000-2 §14.11.5, §8.6.5.6, §11.4.7. Amends
[ADR 10477](10477-an-output-intents-profile-and-a-jpeg-2000-images-are-said-too.md).

Code: `News` (`crates/pdf-model/src/output_intent.rs`), `Interpreter::hear_the_intent` (`crates/pdf-model/src/content/colour.rs`),
`ColourSpace::an_intent_decides` (`crates/pdf-colour/src/colour/queries.rs`).

## Context

A page whose output intent was not used was reported before its first operator, whatever it painted. Where a limit of this reader's was
the reason, the page counted as incomplete. A page of nothing but `ICCBased` colour had lost nothing, and was incomplete all the same: a
redaction refused to measure a glyph on it, and the converter would not take a picture of it.

## Decision

**What there is to say of an intent is held until a mark is painted whose colour the intent would have decided.** That is a device colour
no default space and no CMYK group answers for, of the profile's number of components; and a grey beside a profile of four, which is the
press's black ink. Where neither the profile nor its stream's `/N` states the number, any device colour is one. Setting a colour paints
nothing and is not asked.

**Every mark is asked for the space it is painted in**: a path's, a glyph's, an image's, a shading's, an uncoloured pattern's. A page or
an isolated group that states `/DeviceCMYK` as its own space is composited in the press, and is told so.

**An alternate is not counted.** A device space drawn because an `ICCBased` space's profile was not used is that space's news, and it is
said.

**The report itself keeps its kind.** A page that paints a colour the intent decides, under an intent a limit refused, is incomplete: the
colours it shows are not what the file states. So the converter still declines to file its picture as what the file shows.

## What it costs

- One test of an empty list at each painting operator. Nothing else is done for a file whose intent has nothing to say, which is every
  sound file.
- In a file whose intent has something to say, an image's and a shading's space is read once more, and what the intent decides of
  it is remembered beside the space (`named_spaces.rs`): an image drawn a thousand times reads it once. The sentence is kept once.
