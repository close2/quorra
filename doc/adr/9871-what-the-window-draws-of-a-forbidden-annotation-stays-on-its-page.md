# 9871 — What the window draws of a forbidden annotation stays on its page

Status: accepted, 2026-12-23. Context: the owner's words of 2026-12-22 (the output shows what the screen
shows; refusing a document is the worst outcome); ADRs 1120, 1123, 3509, 8942, 9853; `doc/questions/A48`,
`A1011`, `A1023`. Code: `prepare/appended_pages.rs` (`marks_of`, `drawn_here`, `relocate_marks`),
`prepare/annotations_and_attachments.rs` (`in_the_order_painted`), `statement.rs` (`marks_entries`),
`tagged.rs`, `config/steps.rs`, `fenced.rs` (`TakenAlong`), `lib.rs` (`marks_to_take_along`). Tests: `tests/archive/marks_kept_as_shown.rs`,
`tests/archive/marks_no_page_carries.rs`, `tests/archive/tagging_of_preserved_marks.rs`.

## The question

Four rows take an annotation off its page: the two subtype rows, the 3D row and the file attachment row.
Its marks went into the page's content or onto an appended page, but some went nowhere, and then
`at-least-a-scan` dropped them and `as-shown` and `state-every-loss` refused the document:

- an annotation written directly in `/Annots`. ADR 9853 numbers it first, so this one is answered already;
- an annotation whose file states no appearance and for which this viewer draws an icon;
- an annotation on a page whose `/MediaBox` cannot be read, which the window shows on a stand-in box;
- a movie whose poster is a picture taken from the movie file;
- any mark in a tagged document at levels U and A.

## Decision

**The steps are: into the page's content, then onto an appended page, then into a picture of the page,
then the row's last step.**

- **A drawing this viewer makes is kept as any other mark is.** The report calls it the viewer's drawing
  and says the file states no appearance, so it is not passed off as the producer's, which is what `A48`
  is about. It is the drawing the appearance rows already write for an annotation ISO 19005 admits.
- **The page's box is the one the window showed it at**, where the file's cannot be read.
- **The order is the one the screen had.** This viewer paints annotations in the order `/Annots` lists
  them, over the content. So marks can go into the content where the annotation overlapping them is listed
  later, and go onto an appended page where it is listed earlier and would come to cover them. ISO 32000-2
  states no painting order among annotations, so this is this viewer's order and is said as that. Two
  removed annotations keep their order too, though two requirements name them.
- **Level U takes the marks outside the structure tree** as Level B does (`A1023`). Level A does not.
- **The last step may be `append-statement`**, which lists each annotation no page carries.

## Where the first two steps both fail, and what the picture does there

Each way was looked for in the code and tried on a file.

| why neither step keeps a mark the window shows | does the picture |
|---|---|
| the appearance's own content holds what the target forbids: an operator no standard defines, a filter, an interpolated inline image. The form would carry it into the page or the appended page | yes |
| no appended page can be written: `/PageLabels` is no tree this reader can read, or the pages or numbers a conversion may add are used up | yes, where a number is left for the image |
| the marks lie over an annotation that stays, and no page can be appended | no: the picture is under every annotation |
| the poster is inside a movie file, which this converter does not decode | no: no picture of this viewer's shows it |
| the page is no object of the file, or cannot be read | no: it is not drawn either |
| level A, in a tagged document | no: a picture holds no text, so levels U and A take none |

So `picture:page` is a step at these four rows. **It is taken only where the page needs it.** A document
is decided without pictures first. If a row is left unanswered, or marks had no page to go to, it is
decided again with the removed annotations' marks read as part of their page: a fault in them is then a
fault of that page, and the picture is drawn with them, in the order the page listed them. A page whose
marks the first two steps keep has none of them in its picture.

**What such a picture takes beside the page is asked of the annotation's rows too.** The structure and the
layers of a pictured page go with its text. The fault may be in a content row that says nothing of them,
but the picture is taken for the annotation, and its site names both the picture and those losses.

**The marks' own row answers a fault that is in the marks alone.** Where a content row stops, and no page's
content or resources reach the object at fault, the fault leaves with the marks. Where the page's own
content holds it too, the content row's answer stands (ADR 9869).

## Level A

`as-shown` promises what the screen shows. At 2a a tagged document's marks have nowhere to go: `A1011` keeps
the refusal of an artifact there, ISO 19005-2 section 6.7.1 advises against structure the source does not
state, and a picture holds no text. So `as-shown` refuses at 2a, by an answer for that target, and
`at-least-a-scan` and `state-every-loss` convert and name the annotation. One way is not built: where the
source's own structure tree already describes the annotation by an object reference (ISO 32000-2 §14.7.5.3), the
marks could take that element's place in the page.

## Cost

A page's list is read once, however many of its annotations go. Each that goes is then compared with those
that stay and are listed earlier, at most 67108864 pairs for one document; past that the marks go onto an appended
page, the reason said, and are not offered to a picture.

A document where an annotation without an appearance was dropped or refused now carries this viewer's icon
for it. An operator who wants the annotation gone writes `discard` as the row's first step.
