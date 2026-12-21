# 9294 — A predefined property stays when the description of its namespace goes

Status: accepted. Session 3137. Context: ADRs 2131, 5854, 0931, 6126, 6389. Clauses: ISO 19005-2
sections 6.6.2.3.1 and 6.6.2.3.3, cited by section and paraphrased; the XMP Specification's Adobe PDF
schema.

## The question

`doc/todo/66`'s ranking (`archive_unbuilt --who`, this round) puts
`metadata/extension-schema-container-fields` first among the unbuilt answers no owner's word holds: 11
pdf.js documents and 35 of the veraPDF corpus fail it at 2b, 2u and 2a, and `state-every-loss`,
`no-data-loss` and `keep-everything` answer it with a `supply` nobody has built. Does the judge read
it right, and what does the converter take where it discards?

## What the round found

- **The judge reads the clause as this tree has ruled it.** All eleven pdf.js witnesses are TCPDF
  packets whose container describes Adobe's PDF schema with a namespace, a prefix and a name and no
  `pdfaSchema:property`, which Table 3 lists; ADR 0931 and ADR 6389 kept that reading against
  veraPDF's `6-6-2-3-3-t05-pass-a`, and TechNote 0010's A029 relieves `valueType` and `field` only.
  Each of the other veraPDF witnesses leaves a field out, spells it with another prefix or states a
  category in other letter case, and each is read right.
- **The discard took more than the clause asks.** Where the description of a namespace went, every
  property of that namespace went with it. For TCPDF that was `pdf:Producer` and `pdf:Keywords`,
  which section 6.6.2.3.1 admits through the XMP Specification's predefined schema whether or not a
  container names them; this tree's own judge says so (`needs_a_description`, ADR 5854). The packet
  lost two values no requirement asked to go, at `as-if-printed` and `as-shown`.

## Decision

1. A property goes with a cut description only where the packet with the descriptions gone leaves
   it undescribed, asked of the judge's own population, `pdf_archive::undescribed_schemas`, in both
   of `extension_container`'s cuts: the narrower one (ADR 2131) and the whole container's.
2. The description itself still goes, under `metadata-property`, at every profile that answers the
   row with `discard`. A description stating no property is the producer's text, and whether its
   removal is a loss nobody need authorise is not this round's to decide; nor is writing an empty
   `rdf:Seq`, which ADR 6126 declined.
3. The `supply` stays unbuilt. Every shipped profile that names it states `schemas = { }`, so it
   would convert no document here: it waits on an operator with a schema of their own.

## Consequences

- No verdict moves: the same documents convert, and the converted TCPDF packets keep `pdf:Producer`
  and `pdf:Keywords`. Two tests in `tests/archive.rs`, each failing on the unfixed source.
- The report's sentence for the rewrite says "every property no other schema describes".
