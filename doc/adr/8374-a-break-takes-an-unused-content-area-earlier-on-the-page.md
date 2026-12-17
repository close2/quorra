# 8374 — A break takes an unused content area earlier on the page; a line fits within a rounding

Session 3021. Status: **accepted**. Context: ADR 8373 turned `xfa_bug1717668_2` (HM Revenue &
Customs, "Request for CHIEF Access") generated, and the look found page one drew its banner alone.
Its page area holds five content areas in the order `Background`, `MainContentArea`,
`menuContentArea`, `Banner`, `FooterContentArea`; the root's first child breaks to `Banner`, the
next to `menuContentArea` and the next to `MainContentArea`, each by a SOM expression. The layout
took a break to a content area of the current page only when it came later in document order, so
both later breaks began new pages, and page one was empty under its banner.

## What the pages state

Page 270: a break to a content area places the subform "into the next available content area on
the current page. If there are no more content areas on the page, the layout processor moves on to
the next available page". Page 360: the processor "first checks whether the current container is
within a contentArea or pageArea that is an instance of the one specified. If it is not, the layout
processor breaks to the specified target", and a page area's target is entered at its "first unused
(empty) child contentArea". Neither states an order among a page's content areas for a named target.

## Decision

1. **A reading**: a content area of the current page that the layout has not yet entered is
   available, wherever it lies in document order, and a break naming it is taken there. One the
   layout has entered is used, and a break naming it goes to that content area of a new page, as
   before. The pager records each content area it enters.
2. **A rounding is not a decline to fit**: in the same form an `lr-tb` row of 3.3mm and 40.7mm in a
   44mm subform put each member on a line of its own, the two widths converted to points exceeding
   the line by 1.4e-14. A member now fits where it reaches past the line by no more than 1e-6
   points (`FIT_TOLERANCE`), far below anything a page shows — a choice of constant, as
   `paginate`'s `EPSILON` is for heights.

## Consequences

`xfa_bug1717668_2` draws its menu column and its main content on page one.
