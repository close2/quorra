# 9946 — A page is kept as a picture for marks the picture holds

Status: accepted, 2026-12-24; built in `lib.rs` (`marks_to_take_along`), `fenced.rs` (`TakenAlong`),
`prepare/appended_pages.rs` (`shown_beside`, `Unplaced`) and `preserve.rs` (`UnkeptMarks::why`,
`producer_open_depth`). Context: ADRs 1123, 8942, 9871; review 3265, finding C03. Tests:
`tests/archive/marks_kept_as_shown.rs`.

## The question

ADR 9871 puts a forbidden annotation's marks into the page's content, then onto an appended page, then into a
picture of the page. The picture leaves some out: marks painted over an annotation that stays, because the
picture lies under every annotation. A page was still kept as a picture for such marks, where another page
of the same document had marks its picture did hold. The page lost its text and the marks went all the same.

## Decision

1. **What had no page to go to is counted by annotation, not by page**, and only an annotation the picture
   is drawn with asks for the picture of its page. Counted by page, a page with one mark in its content and
   another that nothing holds would have asked for a picture that saves neither.
2. **A page with two such annotations, one of which the picture holds, is kept as a picture.** The steps put
   the picture before the loss of a mark, and that mark is kept.
3. **The report says why the picture left the marks out.** It said only why no page could be appended. It now
   adds the picture's reason where the row names a picture: an annotation that stays was painted under the
   marks, or the document lists more pairs than are compared (ADR 9871's bound).
4. **A `q` before a page's content is asked of the deepest state in it.** It was asked of the depth the content
   leaves open, so a page whose balanced content nests 28 states took marks into its content, and the output
   was then refused for 29 (ISO 19005-2 section 6.1.13). Those marks now take the next step. This was found by
   the test for point 1.

## Cost

Where marks end up on no page and the row names a picture, the annotations of the document are compared once
more, within the same bound.
