# 9484 — A soft mask stating no colour space is read as its values

Status: accepted. Session 3160. Answers review 2369's G03. Clauses: ISO 32000-2 §11.6.5.2
(Table 143, `/ColorSpace`); ADR 1268 is the argument extended.

## Context

ADR 1268 applies a soft mask naming another one-component space, because the mask supplies one
number per sample and §11.6.5.2 reads that number as opacity, and reports the departure from
Table 143. A mask stating no `/ColorSpace` breaks the same row the same way but was refused, and
the image drawn opaque.

## Decision

An absent entry is read as the one-component departure is: through `as_device_grey`, with the
departure named ("states no colour space where Table 143 requires DeviceGray"). A `JPXDecode` mask
is the exception and is still refused, because Table 87 lets its codestream state the space and a
codestream of several colour channels supplies more than one number per sample.

## Consequences

Test `image::tests::a_soft_mask_stating_no_colour_space_is_read_as_its_values`, failing first.
