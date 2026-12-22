# 9670 — A page goes to the queue with its ticket, and a turned sheet is its paper in landscape

Session 3204. Status: **accepted**, built in `crates/print-windows/src/abi/` and `crates/print-job/src/ticket.rs`.
Context: review 3200's P01; ISO 32000-2 §12.2 Table 147; amends ADR 4870 point 3; ADRs 4705, 4806.

## Context

`IXpsOMPackageWriter::AddPage` copies one page, and takes the page's ticket as an argument of its own. The job passed
none, so the paper `--paper=auto` asks for and the profile ADR 4705 names stood in the package and never reached the
queue. A Letter page and an A5 page both came out on the queue's paper.

## Decision

1. Each page is added with the ticket its reference relates, and the document is started with its own. The empty ticket
   the package's parts share (ADR 4806) is passed as none: Microsoft's page for `AddPage` says an interleaving
   writer makes a blank one for pages given none, and it does not describe one part handed over for page after page. A ticket the call
   refuses fails the job, which is then cancelled (ADR 9673) and reported with the call's name.
2. A sheet states two things of its paper: its portrait size, and `PageOrientation`. ADR 4870 asked for a turned Letter
   page as a custom paper 11 by 8.5 inches, which no tray holds; it now asks for Letter in landscape, and a sheet of no
   named size for its shorter side by its longer. The orientation is stated for a standing sheet too, since the queue's
   default may be landscape. The GDI route writes the same pair into the `DEVMODE` it resets the context with.

## Consequences

`MediaSize::of_sheet` is `SheetMedia::of_sheet`. Whether a driver honours a page-scoped size is the driver's; CI prints a
Letter and an A5 page, and a turned one, and `printed_check` compares every page's size, not the first's alone. A source
test in `unsafe_position.rs` holds the argument off Windows.
