# 9847 — The lowest bar takes what no window draws

Status: accepted, 2026-12-23; the built part is `doc/profiles/at-least-a-scan.toml`.
Context: ADRs 1210, 2034, 2693, 4187; `doc/profiles/README.md`.

## The question

`at-least-a-scan` refused documents `as-shown` converted, each time by an argument about paper: a
halftone screens a print, an alternate image is the one a print carries. It is the profile with the
lowest bar, so it may refuse nothing the other converts.

## Decision

`at-least-a-scan` takes, with `discard`:

- `halftone`, at `graphics/halftone-type-is-one-or-five` and
  `graphics/no-halftone-origin-in-a-graphics-state`: the window halftones nothing, so nothing moves;
- `printed-rendition`, at `graphics/no-image-alternates-or-opi`: the image the window drew stays;
- `page-boundary`, at `implementation-limits/page-boundary-sizes`: a trim, bleed or art box is
  production's (ISO 32000-2 section 14.11.2.1). A crop box is written as the window has it (ADR 9852);
- `jpeg2000-colour-fallback`, at the two colour-specification rows: the raster stays, and is read by
  the specification that remains.

The last two are new in `as-shown` as well (ADR 9849).

## Consequences

No row converts under `as-shown` and refuses under `at-least-a-scan`. ADR 9851's list shows it: in
each difference the lowest bar is the one that goes on.
