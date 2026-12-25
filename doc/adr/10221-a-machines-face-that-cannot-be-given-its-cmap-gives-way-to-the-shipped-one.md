# 10221 — A machine's face that cannot be given its cmap gives way to the shipped one

Status: accepted, 2026-12-25. Context: ISO 19005-2 section 6.2.11.6, ISO 32000-2 §9.6.5.4; ADRs 6685, 10175; review 3330, finding C02.
Amends ADR 10175. Code: `crates/pdf-archive-convert/src/fonts.rs`, `fonts/truetype_cmap.rs`, `fonts/machine_bar.rs`. Tests:
`tests/archive_machine_face_renamed.rs`, `tests/archive_held_face_corpus.rs`.

## The question

The face the window drew a font from is embedded first, because the page then keeps its shapes; the face this program ships is second, at
the loss `machine-face`. A symbolic TrueType font needs a `cmap` of one subtable, and the machine's face is restated for it. Where that
cannot be written the font was refused, though the shipped face would have answered and the profile accepted its loss.

## Decision

A font whose machine's face ends in that refusal is asked again without that face. The routes after it, the shipped face among them, then
answer with their own losses, and the report says why the machine's face was passed over. A profile that does not accept `machine-face`
still stops, with the first reason. The walk over the held faces now fails for a file that is written without the machine's face and refused
for a font's requirement with it when every loss is accepted.
