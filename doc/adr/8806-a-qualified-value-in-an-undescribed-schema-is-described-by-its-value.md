# 8806 — A qualified value in an undescribed schema is described by the value it qualifies

Status: accepted. Session 3076. Extends ADR 8581's reading to the converter's extension-schema writer
(ADR 7030). Built in `crates/pdf-archive-convert/src/prepare/metadata/named_types.rs` (`form`), through
`pdf_archive::unqualified`, now public. Clauses: ISO 19005-2 sections 6.6.2.3.2 and 6.6.2.3.3, ISO 16684-1
sections 6.4 and 7.8 (cited and paraphrased, ADR 7110).

## Context

`metadata/extension-schemas-embedded` refused 13 files across the corpora with `FIELDS_IN_MANY_NAMESPACES`.
Adobe LiveCycle Designer writes `desc:version` as a value with a qualifier: `rdf:value` holds the text and
`desc:ref` sits beside it, ISO 16684-1 section 7.8's form for a value with qualifiers other than
`xml:lang`. Section 6.4 says a qualifier does not change the form of the value it qualifies. ADR 8581 made
the rows read such a value as the value `rdf:value` holds; the converter's type namer still read it as a
structure with fields in the RDF namespace and the producer's, and found no one namespace for a type.

## Decision

`named_types::form` reads every value, and every array item, through `pdf_archive::unqualified` before it
types it, so a qualified text is `Text` and its qualifiers are no fields of a type: the description the
converter writes is the one the rows judge by. A structure whose fields really are in two namespaces stays
undeterminable, as ADR 7030 has it.

## Consequences

- Test: `named_types::tests::a_qualified_text_is_text` (a text, an array of texts, alternatives of text,
  each qualified); it fails with any of the three reads planted out.
- All 13 files lose the extension-schema refusal under `as-shown` and `as-if-printed`, and 9 convert at 2b
  and 4. The other four stop on `forms/no-xfa-key`'s `NeedsRendering`. Under `state-every-loss` and
  `no-data-loss` at 2b, `UMURF-Issue04_2007` and `carp2010-2` keep it for a structure whose fields really
  are in two namespaces. veraPDF 1.30.3 passes all 63 outputs.
