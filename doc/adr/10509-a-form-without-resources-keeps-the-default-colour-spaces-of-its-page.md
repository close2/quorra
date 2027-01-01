# 10509 — A form without resources keeps the default colour spaces of its page

> **Extended by ADR 11610** (to a font and a pattern without resources).

Status: accepted. Sessions 3392, 3422 and 3438. Findings 3168-R16, 3421-C02 to C04, 3436-C01, C03, C04, C08 and C11. Extends ADR 2523. Clauses: ISO 32000-2 §7.8.3, §8.6.5.6, §14.7.5.3; ISO 19005-2 and
ISO 19005-4 section 6.2.4.3.

## Context

A form that states no `/Resources` is read against the page's (§7.8.3), and §8.6.5.6 finds `DefaultRGB` there. Where the
output intent is of another family the converter writes a dictionary into the form with an sRGB `DefaultRGB`, because
ISO 19005 wants the default explicitly associated. A page that states a `DefaultRGB` of its own lost it for the form: an
orange the page's space draws as blue came out orange.

## Options for a form whose pages state different defaults

1. Write one of them, which recolours the form on the other pages. This is what happened.
2. Write none: the requirement stays failed and nothing is handed over, for any profile.
3. Write the form once for each page's resource dictionary, as a form that *names* a resource has been since ADR 2523. Three
   hundred pages of one colour then ask for three hundred copies, and it reaches only a form the page's own table names.
4. **Write the form once for each set of colours**, by whichever way the pages reach it. Chosen: it keeps everything.

## Decision

- The dictionary written into such a form begins with the page's own `DefaultGray`, `DefaultRGB` and `DefaultCMYK`, as the
  page states them; only a family the page states none for gets the converter's.
- **Which pages colour a form is one question, asked of the content streams** (`page_colours.rs`). A page that lists a form
  and never draws it has no say: ISO 19005 section 6.2.2 exempts a resource no content stream names.
- **Pages are one set where their defaults say the same**, every reference followed and a profile told by its bytes. Each object
  is read once and stands for what it came to wherever it is named again, so the cost is the size of what the defaults
  reach and not the number of ways there. An object inside itself, one deeper than twelve references and all past 2 097 152
  values stand for themselves alone: two sets may then count as two that are one, which costs a copy, and never the reverse.
- **A form drawn in several sets is written once for each.** The first keeps the source's object. For another, every object
  between its pages and the form is written again too — an outer form, a pattern, a graphics state's mask, a Type 3 font,
  an appearance dictionary — each naming the copies, and the pages and annotations of that set name them where they are.
- **The bound is on bytes, 32 MiB of copies, and not on their number.** A copy counts what it is as written, a table by its
  entries, and a form the colours it is given; 512 are added for each. The ways followed for all the sets are counted together.
- **An object reference follows the page's copy** (§14.7.5.3): a structure element's `/OBJR` on a page that reaches a copy names
  the copy, and so does an `/MCR`'s `/Stm`. This holds for ADR 2523's copies as well. §14.7.5.2 already forbids a form with content
  items of its own to be painted twice, so the second is met only in a file that breaks that clause. An item that states no `/Pg` is on
  the page of the element around it (Table 358), also where the item or the element's array is an object of its own. The copy keeps the
  form's `/StructParent`, whose parent-tree entry is one element, as the source's one object had.

What is left refused, the requirement named: an annotation listed by pages of two sets, a page written directly inside
its parent, a form a Type 3 font reaches through the one dictionary written for pages of two sets, more than 32 MiB of
copies, and a document of several sets whose content could not be read to the end.

## Consequences

No profile's choice changes. A form nested in another, or drawn by an annotation, is converted where it was refused.

Tests: `a_pages_own_colours_kept`; `page_colours.rs`'s own for the counts of values and of bytes.
