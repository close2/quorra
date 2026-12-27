# 10509 — A form without resources keeps the default colour spaces of its page

Status: accepted. Session 3392. Finding 3168-R16. Extends ADR 2523. Clauses: ISO 32000-2 §7.8.3, §8.6.5.6; ISO 19005-2 and
ISO 19005-4 section 6.2.4.3.

## Context

A form that states no `/Resources` is read against the page's (§7.8.3), and §8.6.5.6 finds `DefaultRGB` there. Where the
output intent is of another family the converter writes a dictionary into the form with an sRGB `DefaultRGB`, because
ISO 19005 wants the default explicitly associated. A page that states a `DefaultRGB` of its own lost it for the form: an
orange the page's space draws as blue came out orange.

## Options for a form whose pages state different defaults

1. Write one of them, which recolours the form on the other pages. This is what happened.
2. Write none: the requirement stays failed and nothing is handed over, for any profile.
3. **Write the form once for each page's dictionary**, as a form that *names* a resource two pages bind differently has been
   since ADR 2523. Chosen: it keeps everything.

## Decision

- The dictionary written into such a form begins with the page's own `DefaultGray`, `DefaultRGB` and `DefaultCMYK`, as the
  page states them; only a family the page states none for gets the converter's.
- A form drawn on pages whose defaults differ is written once for each page's dictionary, by `reader_resources::assign`.
- That needs the page's own `XObject` table to be what names the form. Where the form is reached another way, or the page
  inherits a dictionary written directly in the page tree, option 2 is what is left, and the refusal names the requirement.

## Consequences

No profile's choice changes. A form nested in another form, on pages with different defaults, is refused where one page was
recoloured in silence before.

Tests: `a_pages_own_colours_kept::a_form_without_resources_keeps_the_default_rgb_of_its_page` and
`::a_form_two_pages_colour_differently_is_written_once_for_each`.
