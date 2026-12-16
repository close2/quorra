# 8010 — A `contentArea` without its `w` or `h` is noted as a repair

Session 2975. Status: **accepted**. Finding 2489-Z10. Context: ADR 3621 (a template's readings recorded at the
packet stream), ADR 3738. Clause: XFA 3.3 pages 264–265, through ISO 32000-2 §12.7.3.

## Decision

Page 264 makes a `contentArea`'s `w` and `h` mandatory; page 265 lets a processor that meets one absent infer it
from context or take zero so that processing continues. The reader inferred it (the area's own minimum, then
zero) under a "not a repair" comment and noted nothing, although it is a recovery from a template that breaks
a "mandatory". It is now `xfa_form::template::Noted::ContentAreaSizeAbsent`, recorded by `pdf_model::xfa` as the
repair class `model/xfa-content-area-size-absent` at the packet stream, and mapped in `pdf-archive`'s
`repairs.rs` as its sibling `model/xfa-template-attribute-unusable` is (`base`).

`Noted::AttributeUnusable`'s documentation and its class's sentence named only `occur`, `fracDigits` and
`leadDigits`; both now say what the class covers — every template attribute read as absent because it does not
read as its grammar's value (measurements, anchors, rotations, font sizes, colours among them).

Test: `a_content_area_without_a_size_is_noted` (`crates/xfa-form/src/template/geometry.rs`).
