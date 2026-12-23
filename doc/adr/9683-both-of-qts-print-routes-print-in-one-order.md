# 9683 — Both of Qt's print routes print in one order, and a reversed job turns its sheets

Status: accepted. Review 3200 finding P12.

## Context

Qt's dialogue has a box that prints the last page first. The press's route read it, and the loop that paints through
`QPrinter` ran from the first page to the last whatever it said.

## Decision

`viewer_host::printing::in_printing_order` turns the pages chosen into the order they print in, with each page's cell on
its sheet. The Qt window asks it once for each route and does no ordering of its own.

With several pages a sheet, a reversed job prints its last sheet first and leaves the pages on a sheet where they were. A
reversed job is one for a printer that stacks its sheets face up. What it promises is a stack that reads forwards, and
turning the pages on a sheet as well would make each sheet read backwards.

## Consequences

A last sheet that is not full is the first to print. A new sheet therefore starts where a page's cell is the first one,
not after a count of pages.
