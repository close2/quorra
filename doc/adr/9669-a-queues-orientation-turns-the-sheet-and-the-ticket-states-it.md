# 9669 — A queue's orientation turns the sheet, and the job's ticket states it

Session 3204. Status: **accepted**, built in `crates/print-windows/src/devmode.rs`, `job/steps.rs` and
`crates/print-job/src/ticket.rs`. Context: review 3200's P02; RFC 0017 section 4.3; ADRs 4541, 4869, 5054.

## Context

A `DMPAPER_` number names a paper in portrait, and `dmOrientation` turns it. The job read the number and not the
orientation, so on a queue set to Landscape, or after a person chose it in the dialog, pages were placed on a sheet 8.5
by 11 inches and drawn on a device 11 by 8.5. By the GDI route the bottom of every page was cut, and the job said it had
printed.

## Decision

1. `Devmode` carries `dmOrientation`, and `Settings` states it where `dmFields` has `DM_ORIENTATION` and the value is one
   of `wingdi.h`'s two. The dialog opens on the queue's and answers with the person's; no option seeds it, since RFC 0017
   has none.
2. A job's one paper, whoever named it, is laid out as the dialog's `DEVMODE`, else the queue's, has it lie. `--paper
   Letter` on a landscape queue is therefore Letter in landscape: the option states a size, and section 4.3's order gives
   what no option states to the queue. Where no `DEVMODE` was read, the sheet stands.
3. The ticket states `PageOrientation` wherever the job laid its pages on one paper. This is the one queue setting
   written back rather than left to the ticket's silence: the placement was made for it, so the device must not be left
   to another default. The report says the sheet's size and which `DEVMODE` turned it.

## Consequences

The seeding the review asked for is the queue's own `DEVMODE`, which the dialog already opened on. A document's own page
orientation still turns no paper outside `--paper=auto`. Tests: `devmode.rs`'s `settings` tests, and `placement.rs`'
`a_landscape_queues_sheets_lie_on_their_long_side` and `landscape_chosen_in_the_dialog_turns_the_sheets`; CI prints a
turned page on a landscape queue by both routes.
