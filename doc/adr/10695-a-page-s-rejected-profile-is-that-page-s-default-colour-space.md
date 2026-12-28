# ADR 10695 — A page's rejected destination profile becomes that page's default colour space

Status: accepted. Session 3438. Finding 3436-C05. Extends ADR 9816 to a page's own output intent, and retires the bullet of ADR 10510
that declined it. Clauses: ISO 19005-4 section 6.2.3, section 6.2.4.2; ISO 32000-2 §7.8.3, §8.6.5.5, §8.6.5.6.

## Context

A document's profile that is valid and of a class section 6.2.3 does not admit, a scanner's for one, is written as the default
colour space of every page, and no colour moves (ADR 9816). The same profile named by a page's own intent was replaced and
the page's colours moved, or the file refused. What keeps more at no other cost is preferred.

A page's default has a difficulty the document's has not: it belongs in the resource dictionaries of that page and of no
other, and a dictionary is an object pages share.

## Decision

- Where the profile drew a device colour of its family and §8.6.5.5 admits it in an `ICCBased` space, it is written as
  `DefaultGray`, `DefaultRGB` or `DefaultCMYK` in every resource dictionary the pages it drew are drawn from: their own, their
  forms', patterns', Type 3 fonts', masks' and appearances'. That is ADR 9816's walk over those pages alone. A default the
  producer states stays. Copies of one profile are one default.
- **It is written only where it colours no other page.** The dictionaries are collected for the pages of each such profile and
  for all other pages, and where two collections meet the profile is replaced at the loss `destination-profile-replaced`.
- The same answer is given where a default would not answer for every mark of the page: a pattern or a Type 3 font that states
  no resources; a form that states none, where this conversion writes one into it; an annotation that states no
  appearance; a `DeviceCMYK` mark under overprint mode 1, which section 6.2.4.2 forbids beside such a default; and a survey or
  a walk that did not reach the end.
- Over CMYK the page's `DeviceGray` and its transparency are drawn through the intent and not through the default, so a page
  that has either takes the loss as well, and keeps its `DeviceCMYK`.

## Not chosen

- **Copying the shared dictionaries for those pages**, as ADR 10509 copies a form. It would keep more: pages that share a dictionary and
  state different intents. No such file is known, and the copies' plan is made of resource-less forms alone today.
- **Writing overprint mode 0** beside the page's `DefaultCMYK`, as ADR 9816 does for the document. The graphics state that sets the
  mode is shared as the dictionaries are; the replacement names its loss.

## Consequences

`refuse-any-loss`, `no-data-loss` and `keep-everything` convert a file they refused. A processor that reads the page's intent is told
of a device the producer did not name, which the report says.

Tests: `a_scanners_profile_of_a_page_becomes_that_pages_default_colour_space`,
`a_page_that_shares_its_resources_is_given_no_default_of_its_own`,
`pages_that_share_their_resources_and_their_profile_share_the_default`.
