Status: complete
Given: 2026-12-18, in conversation — transcribed by the round
Owes: add the `ToggleNoView` (with `NoView` clear) flag shape and named loss in `crates/pdf-archive-convert`, answered `preserve` by both shipped profiles (`as-shown` and `as-if-printed`), clearing `ToggleNoView` and reporting the loss per annotation and in `xmpMM:History` (acting round)

> Q2551: i don't think a third profile is necessary. Just make it visible in the 2 profiles.

Reading: adopts Q2551's recommendation — *"yes, as a third flag shape that `as-shown` and `as-if-printed` both answer `preserve`, reported per annotation and in `xmpMM:History`."* Note that Q2551 proposes a third *flag shape* inside the flag plan rather than a third conversion profile: both existing shipped profiles (`as-shown` and `as-if-printed`) answer `ToggleNoView` (with `NoView` clear) as `preserve`, clearing the bit so the annotation remains visible at rest, on hover/selection, and in print, losing only the hover-hide behaviour.
