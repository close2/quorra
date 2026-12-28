# 10453 — Type 3 text in a clipping mode is cut

Status: accepted. Session 3380. Review 3185's L05. Clause: ISO 32000-2 §9.3.6. Narrows ADR 9424. Code: `redact/text.rs`.

## Context

ADR 9424 refuses a page where text in modes 4 to 7 meets the region: removing the glyphs would change the clip that `ET` sets. The refusal
asked for the mode and not for the font. §9.3.6 says of a Type 3 font: "If text rendering mode is set to a value of 4, 5, 6 or 7, nothing
shall be added to the clipping path."

## Decision

**Text in a Type 3 font is cut in every mode.** For the same reason it does not narrow what a page is certain to show after its `ET`.
