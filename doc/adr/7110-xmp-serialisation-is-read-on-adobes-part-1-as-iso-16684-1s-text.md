# 7110 — XMP serialisation is read on Adobe's Part 1 as ISO 16684-1's text

Session 2863. Status: **accepted**, built in `crates/pdf-model/src/xmp/serialisation.rs` (`Xmp::rdf_serialisation`,
`RdfDeparture`, `RdfSerialisation`) and `crates/pdf-archive/src/table/metadata.rs`
(`metadata/xmp-packets-use-only-the-rdf-xmp-presents`, `metadata/xmp-packets-describe-one-resource`). Context:
`doc/questions/A2310` item 2 (the free stand-ins allowed, "each argued clause-by-clause before use"); ADR 6373 and the
module comment of `metadata.rs`, which split ISO 16684-1's serialisation into rows at the edge of the held preview.
Clauses: ISO 19005-2 section 6.6.2.1; ISO 19005-4 section 6.7.2.1; ISO 32000-2 §14.3.2; ISO 16684-1 sections 6.1 and
7.1 to 7.9, read in Adobe's *XMP Specification Part 1* (April 2012). ISO 19005 and Adobe's text are cited and
paraphrased, never quoted: the second's notice permits no reproduction.

## The question

Which of XMP Part 1's serialisation requirements do the PDF/A parts this validator judges import, may Adobe's
edition stand in for the ISO text the project holds only as a preview ending at section 7.2, and which of the
requirements does the validator check?

## Whether the stand-in is the text

Part 2 section 6.6.2.1 requires every metadata stream to conform to "the XMP Specification", undated, so its own
rule for an undated reference makes the latest edition govern; Adobe's Part 1 of 2012 is the latest edition of the
data model and serialisation that specification carried. Part 4 section 6.7.2.1 names ISO 16684-1, and ISO 32000-2
§14.3.2, which part 4 embeds packets under, defines the grammar "according to" ISO 16684-1 (the quoted words are
§14.3.2's). Adobe's Part 1 prints "ISO 16684-1:2011(E)" in every page header; its clause numbering is ISO's; and over
the overlap with the held ISO 16684-1:2012 preview (clause 1 to section 7.2) the two read word for word except
that Adobe's says "this document" where ISO's says "this International Standard". **So it is read as ISO 16684-1's
text, section by section, with one stated risk**: the 2011 draft and the 2012 publication may differ after section
7.2, where nothing can be compared. A difference found later reopens the rows below, not the reading of the rest.

## What each part imports

Part 2 imports the whole of Part 1's clause 7 through *conform*; part 4 imports it through §14.3.2's grammar, the route
`metadata.rs`'s one-`rdf:RDF` and character-data rows already take. Clause 7, section by section:

| section | requirement (paraphrased) | checkable from the spelling alone? | where |
|---|---|---|---|
| 7.1 | Unicode text; one packet is one `rdf:RDF`; well-formed XML and RDF | yes, and held before | `xmp-packets-state-one-rdf-element`, `xmp-packets-well-formed` |
| 7.2 | only the RDF syntax the document presents; character data only in simple leaves | **yes** | new row; `xmp-character-data-only-in-simple-values` |
| 7.3 | wrapper PIs in exact forms, `x:xmpmeta`'s namespace | — | a *may*: the wrapper is optional, and a malformed one is outer XML the packet scanner meets, not RDF; not judged |
| 7.4 | `rdf:RDF` holds only descriptions; top-level `rdf:about` all the AboutURI or all empty; none nested | **yes** for the first and third, **yes** for disagreeing subjects | new row; `xmp-packets-describe-one-resource` |
| 7.5 | simple value as text, URI as `rdf:resource`; no `parseType="Literal"` | the last **yes**; the first two need each value's form | new row; the umbrella |
| 7.6–7.7 | structure as nested description; array as exactly one container of `rdf:li` | needs each value's form | the umbrella |
| 7.8 | `xml:lang` placement; general qualifiers as `rdf:value` plus qualifiers | placement **yes**; the shape needs the form | new row; the umbrella |
| 7.9.2 | the allowed equivalents (attributes, `parseType="Resource"`, field attributes all-or-none, inner typed nodes) | top-level typed node **yes**; the rest needs the form | new row; the umbrella |
| 7.9.3 | arrays only as containers; no `rdf:_n` | `rdf:_n` **yes**; the first needs the form | new row; the umbrella |

## The decision

1. **`metadata/xmp-packets-use-only-the-rdf-xmp-presents`** (both parts, `Implemented`): an RDF-namespace term clause 7
   does not present (sections 7.2, 7.9.3.3), an `rdf:parseType` other than `Resource` (7.9.2.3, 7.5), a child of
   `rdf:RDF` other than a description (7.4, 7.9.2.5), a nested `rdf:about` (7.4), and `xml:lang` on a description,
   container or `rdf:value` (7.8). A second walk in `pdf_model::xmp` reads them; the reader the viewer uses is
   unchanged.
2. **`metadata/xmp-packets-describe-one-resource`** (part 2, `Unchecked` → `Implemented`): section 6.1's single resource,
   which section 7.4 spells as the top-level `rdf:about`; two distinct non-empty values in one packet are two resources.
3. **`metadata/xmp-packets-meet-the-xmp-serialisation`** stays `Unchecked`, and its reason changes from *no text* to *no
   reader*: what remains (sections 7.5 to 7.9's shapes) depends on each value's form, which the data model reader
   decides and does not report as spelled.
4. **Passed over, each named**: a top-level description without `rdf:about`, and a mix of empty and non-empty values.
   Both depart from section 7.4's writer rule, and the same section recommends readers accept both; reporting them
   waits on a corpus measurement of what it would accuse.

## Consequences for the converter (lane 4)

A packet failing the new row, or the single-resource row, meets `pdf-archive-convert`'s default refusal by name
(`NotBuiltYet`) until a remedy is chosen. The natural one is the converter's own rewrite of the packet into the
canonical form it already writes, which carries no `rdf:_n`, `rdf:ID`, typed node, nested `rdf:about` or misplaced
`xml:lang` by construction; whether to authorise it, and under which loss word, is lane 4's decision. Nothing in
`pdf-archive-convert`'s source is changed here: the two rows are named in `tests/archive_unconsidered.txt`, the ratchet's
list of requirements with no considered answer, to be struck in the commit that gives each one.
