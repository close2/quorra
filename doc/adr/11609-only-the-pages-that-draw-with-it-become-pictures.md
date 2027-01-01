# 11609 — Only the pages that draw with a refused object become pictures

Status: accepted, 2027-01-01. Built in `fenced/held.rs`, `fenced.rs`, `base_standard.rs` and `unreferenced.rs`.
Extends ADR 9870 and ADR 3557. Clauses: ISO 32000-2 §§7.4, 7.8.3, 11.6.6 and 12.5.5; ISO 19005-2 and ISO 19005-4
section 5.1. Tests: `tests/archive/only_the_pages_that_need_it.rs`.

## The problem

A stream whose filter cannot decode its data fails section 5.1, and no rewrite can say what the data was. A picture of
the page that draws with it can: the window showed the page without it. But only repairs inside a page's own content chose pages. A
function under a shading on two pages of twenty-four left the row refused, and the whole document became pictures.

## What can be done, by what each costs

1. Refuse the document.
2. Picture every page (ADR 11577): every page loses its text as text, its tags and its fields.
3. Picture every page whose resources reach the object. A resource dictionary shared by all pages lists what one draws, so this is
   often the second again.
4. **Picture the pages that draw with it**, and take the name away where a page only lists it.
5. Write the object as one that draws nothing. Right for a form or an image, whose place in the page is its own; wrong for a
   function, whose absence changes how every mark of its shading is drawn.

## Decision

The fourth.

- **One walk says what a page holds** (`Holding`): everything its contents, its resources and its group lead to, by whatever kind of
  object, and the annotations that stay on it. Every row that takes pages asks it, so a function, a shading, a pattern, a form,
  an image and an appearance are one question.
- **A page draws with an object** where an operator of its content, or of a form, pattern or glyph procedure it draws, names the
  resource that leads there. That page is a picture.
- **A page that only lists it** keeps its content, its text and its tags. The entry leaves its resource dictionary, which
  §7.8.3 makes a list of names for operators to use: nobody uses this one.
- **An object no page draws with** makes no picture at all: every entry that names it leaves, which answers the row at no loss.
- **An object two pages share** is in the output while either holds it. Two pages that draw with it are two pictures, and neither
  names it any more.
- **An appearance that stays** is answered as ADR 9980 answers every fault in one: its marks go into the picture of its page and the
  annotation keeps an appearance that draws nothing.
- **Fonts are excepted.** A font has routes of its own that keep the text.
- **What a file still holds is asked of the file.** A stream is found to be undecodable when it is decoded, which for an
  image may be first when the output is checked. An output that still holds one is not written; the document is converted once more with those
  streams refused, and then only.

The report names each picture's page and the row that asked for it.

## Not built

The fifth for an image or a form. A page whose photograph alone is broken could keep its text beside an empty place, at the
loss `undecodable-stream` (ADR 2689), which today is taken only for a filter no standard defines.

## Cost

One walk of the page tree's objects, made only where a row asks for pages.
