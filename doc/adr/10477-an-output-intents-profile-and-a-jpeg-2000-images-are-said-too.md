# 10477 — A damaged profile of an output intent, or in a JPEG 2000 image, is said on the page

Status: accepted. Session 3385. Finding 3384-C04. ISO 32000-2 §14.11.5 and §7.4.9. Extends
[ADR 10418](10418-what-was-put-in-place-of-a-damaged-colour-space-is-said-on-the-page.md) and
[ADR 10420](10420-a-profile-is-read-where-the-transform-a-colour-takes-is-whole.md) to the two other places a profile is read.

Code: `first_usable` (`crates/pdf-model/src/output_intent.rs`), `tell_of_the_profiles` (`crates/pdf-model/src/image/jpx.rs`),
`Parts::told` (`crates/pdf-model/src/image.rs`), `Profile::parse_stated` (`crates/pdf-colour/src/icc.rs`), classes
`model/output-intent-profile-unusable` and `model/jpx-profile-unusable`.

## Context

ADR 10420 refuses profiles that were drawn. For an `ICCBased` space the page is told. An output intent whose profile was refused was passed
over, and the page's device colours were drawn as though the file stated no intent. A JPEG 2000 image's profile gave way to the next
colour specification. Neither was said, and both change every colour they reach.

## Decision

**A damaged profile is one that is no profile, or whose stream stops inside its data.** One that decodes to its end under a wrong check
value is used by an output intent, and that is said
([ADR 10522](10522-an-intents-profile-under-a-wrong-check-value-is-used.md)).

**A damaged profile is a repair, and the page is whole.** §14.11.5 leaves a processor "free to disregard" an output intent, and §7.4.9 names
what follows an unsupported profile, so in both the page is drawn as the clause allows and the reader is told. Each has a class of its
own, because the class of an `ICCBased` space says that the `/Alternate` was drawn.

**A profile this reader's own limits refused is a refusal, and a page that paints a colour it decides is incomplete.** So is a sound output intent profile of a later
version than this reader reads: the standard has a later profile replaced in an `ICCBased` space, and says nothing of the kind here. In
a JPEG 2000 image it does, so there it is not said.

**An intent passed over is said even where a later entry of the array is used**, if it is damaged. A limit is said only where no entry is
used.

**A `/DestOutputProfile` that is no stream is damaged.** One that is absent or null is not: the entry is optional.

## What it costs

- What an output intent has to say waits for the first mark whose colour it decides, and a page that paints none is not told
  ([ADR 10523](10523-a-page-is-told-of-its-intent-where-the-intent-decides-a-colour-it-paints.md)).
- The image's class is recorded at the whole file, as its other repairs are: the decoder is handed the image's dictionary and not its
  number.
