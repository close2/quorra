# 9984 — Every row a picture answers ends in one under `state-every-loss`

Status: accepted, 2026-12-24; built in `doc/profiles/state-every-loss.toml`. Context: ADRs 9549, 9555, 9849,
9869, 9870. The rows this profile says nothing at are ADR 10017's.

## The question

ADR 9869 has a row answer for itself alone. `state-every-loss` promises to convert whatever the window can
show, and 33 rows whose steps can fail did not end in the picture, or stopped outright: the fonts, the images
in JPEG 2000, the halftones, a filter nobody decodes. A document failing there was refused though the window
showed it.

## Decision

1. **Each of those rows ends in `picture:page`**, after the steps it had. The picture is the last step, so no
   document that converted before is answered differently.
2. **Two rows that stopped take the picture alone.** An ink defined two ways stopped because settling on one
   definition repaints marks (ADR 9555); the picture holds each mark in the colour the window drew. Data the
   file names and does not hold is missing from the picture and named (ADR 9980).
3. **The rows a picture cannot answer keep what they had**: metadata, permissions, a structure tree. No page
   shows them.
4. **A step before the picture is no price against it.** Where pages are pictured and the outlines of a font
   could give their text back (ADR 9921), the redrawn document was left aside if it took a loss the pictured
   one had not. A row whose site ends in the picture may take what the site names before it: that step stands
   first because it keeps more. Without this, one held document of 19 pages went from three pictures
   to 19 (`redrawn.rs`, `carried`).

## Cost

More pages lose their letters as shapes under this profile. The appended page lists each of them, and names
the row that asked.
