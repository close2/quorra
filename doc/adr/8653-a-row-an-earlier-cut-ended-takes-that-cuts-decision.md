# 8653 — A describing row an earlier cut ended takes that cut's decision

Session 3057. Status: **accepted**. Rows: `metadata/extension-schemas-embedded` (ISO 19005-2 section
6.6.2.3.2) and `metadata/extension-schema-structure-fields-are-described` (section 6.6.2.3.1's
structure half). Context: ADRs 1245, 2050, 2131, 2295, 2442, 7030.

## Context

veraPDF's `6-6-2-3-3-t02-fail-c` (part 2b) has one extension schema container whose one property
description states no `pdfaProperty:name`, and a property `fs:property1` in that schema's namespace.
Two rows fail in the source: section 6.6.2.3.3's container row (Table 4 requires the name) and
section 6.6.2.3.2's (a description naming no property describes none, so `fs:property1` is
undescribed). Both shipped profiles answer the container row with its `discard`, which takes the
container and every property in a namespace it described, `fs:property1` included.

The describing editor runs after that discard and reads the packet the discard left. Nothing in it
needs a description, so `prepare_schema_descriptions` returned `NOT_ASKED_FOR` — a placeholder whose
own comment says it is never reported — and the conversion was refused with it under both profiles.
The structure-field editor had the same shape.

## Decision

- **Each describing editor records the streams an earlier edit ended.** A stream the row failed at
  whose packet, as the earlier editors left it, needs nothing described is attributed to the latest
  edit before which it still needed something: the schema description (for the field row, ADR 7030
  names a structure's fields), the container's discard, or the property removal (`EndedBy`). A stream
  that needed nothing even in the producer's packet is the capped population's (ADR 2295) and is
  passed over.
- **The row takes the ending edit's decision** (`met_by_an_earlier_edit`), as a replaced packet's row
  takes the replacement's (ADR 2442): the same rewrite under the same authorisation where it
  proceeds, and the refusal that stops the conversion where it does not. It applies only where
  nothing was described or replaced; a stream described beside an ended one leaves the row's own
  decision standing.
- **Neither editor returns `NOT_ASKED_FOR` any more.** Where the row failed and neither a description,
  a replacement nor an ending edit is found, the two readings of one packet disagree, and the editor
  says so in a sentence of its own.

## Consequences

- `-c` converts at 2b under `as-shown` and `as-if-printed`, removing the container and `fs:property1`,
  each named in the report and in `xmpMM:History`; veraPDF 1.30 finds both outputs compliant.
- A file whose container is discarded under a profile that does not authorise the loss is refused once,
  by the discard's question, at both rows, rather than at one by a placeholder.
