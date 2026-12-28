# ADR 10694 — A profile written in place of an output intent's is an object of its own

Status: accepted. Session 3438. Findings 3436-C02, 3436-C06 and 3436-C07. Amends ADR 9816 and ADR 10510. Clauses: ISO 19005-2 and
ISO 19005-4 section 6.2.3; ISO 32000-2 §8.6.5.5, §8.6.5.6, §14.11.5.

## Context

A destination profile the archive does not admit was replaced by writing another stream at the profile's own object. A
producer that embeds one profile commonly names it twice: from the output intent and from an `ICCBased` colour space.
§8.6.5.5's Table 67 admits a scanner's profile there. So every `ICCBased` mark over it was drawn through the replacement too.
The loss was asked where a page draws a device colour, which an `ICCBased` mark is not, and the file was written with its
colours moved and the report saying that nothing moved.

## Options

1. **Ask the loss of the `ICCBased` marks too.** It names what need not happen.
2. **Copy the producer's stream for the colour spaces.** Every place that names the object would have to be found: a space, an
   image, an alternate, an inline image's table.
3. **Write the replacement at an object of its own, and point the intents at it.** The intents are the few entries of the
   catalog's array and the pages'. Chosen.

## Decision

- The profile written is a new object, for the catalog's intents and for a page's alike. Each entry that named the
  producer's names it: at the intent's object, or in the array where the entry is written inside it.
- The producer's object is not touched. Where nothing else names it, it is not carried, as any object is not.
- For the pages, one profile is written for each colour family: the operator's (`--output-intent-profile`) where it is an output or a
  monitor profile of that family with the tags its edition requires, or an RGB one for a grey family, and otherwise the shipped one.
  The report names the profile written, and says so where the operator's was not taken.
- **The loss is asked of the pages the profile drew**: those whose first usable intent names it (§14.11.5 as this reader
  chooses), where the page draws the family's device colour with no default colour space standing for it, or, over CMYK, a
  `DeviceGray` colour or a transparent page (ADR 9816, item 4). A document the survey did not read to the end is taken to lose.

## Consequences

A file whose only colour is `ICCBased` over the rejected profile converts at no loss under every profile, and draws the same. A
page with such a profile and no colour, beside a page with a grey, converts under the strict profiles where it was refused.

Tests: `a_pages_own_colours_kept`, from `a_colour_space_over_the_replaced_profile_of_a_page_keeps_it` on.
