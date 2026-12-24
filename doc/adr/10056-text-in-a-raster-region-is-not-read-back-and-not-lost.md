# 10056 — Text in a raster region is not read back, and not lost

Status: accepted. Session 3289. Review 3200's P03. Extends ADRs 4481 and 4975.
Code: `crates/print-windows/src/job/steps.rs` (`text_lost`, `drawn_in`).

## Context

Before a job is sent, each text field's characters are looked for among the package's glyph runs. A page or a region that XPS cannot state
is sent as the picture our own rasterizer draws, and a picture has no glyph run. So a filled form whose page group names `DeviceCMYK` was refused
as having lost every field, while every character was on the paper.

## Decision

**A field the runs do not hold whole, and whose box meets such a picture on its page, is counted and said, and is no loss.** A field that is
in the runs whole is not counted, wherever it stands. A field away from every picture is held to its characters as before.

**The alternative was a run that marks nothing over each glyph in the picture**, as ADR 5061 has for strokes. It would keep the package's text
searchable, and it changes what is sent. Nothing asks for it: a print job's package goes to a printer. It stays open for a package kept as
a file.

A field half in a picture and half out that lost a character of its outer half is not found. The picture's edge is where a construct ended,
and no such field is known.

## What shows it

`crates/print-windows/tests/placement.rs`: `a_form_drawn_as_the_oracles_raster_has_lost_no_text`.
