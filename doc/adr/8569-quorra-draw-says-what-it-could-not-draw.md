# 8569 — `quorra-draw` says what it could not draw, with exit 3

Session 3045. Status: **accepted**. Context: review 2482's I01, ADR 3314 (`quorra-draw`, the device
half of `quorra-transform render`), trap 5 (unsupported input stays loud), ISO 32000-2 §6.3.2.2.

`quorra-draw` kept only the interpretation's display list and dropped `unsupported`, so a page drawn
incompletely was written with exit 0 and nothing on standard error, and the portable suite's
`quorra-gpu` adapter could judge it a complete drawing. `quorra-transform render` carries each entry
out as `warning: page N: …` and exits 3, "written with warnings".

The command now does the same: each entry, in the transform's words (its `Debug` form, which
`pdf_transform`'s `describe` writes), is a `warning: page N:` line, the PNG is still written, and the
status is 3. The page is written because a partial drawing is still evidence about the device; the
status is what keeps it from reading as a whole one.

Test: `quorra-draw` `draws`'s `an_incomplete_page_is_said_on_standard_error_with_status_three` (a
shading of an undefined type painted by `sh`).
