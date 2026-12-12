# 7030 — A structure no schema describes is given a value type the converter names after the property

Session 2853. Status: **accepted**. Context: `doc/questions/Q2332` item 2 and the owner's answer
`A2332` (option b); ADRs 1245, 6301, 6854; `doc/questions/A48`. Clauses: ISO 19005-2 sections
6.6.2.3.2 and 6.6.2.3.3, Tables 2, 5 and 6 (paraphrased, ADR 0187). Code:
`crates/pdf-archive-convert/src/prepare/metadata/named_types.rs`, `crates/pdf-archive/src/table/
metadata.rs` (`predefined_structure_type`), `prepare/metadata.rs`
(`prepare_schema_descriptions`), `crates/pdf-model/src/xmp.rs` (`ValueTypeDescription`).

## Context

ADR 6854 left 22 sources at 2b (18 real) refused because a property in an undescribed schema holds a
structure: `xmpTPg:SwatchGroups` above all. The packet states every field's name and namespace, and
each field's serialisation shows its value type as ADR 1245 reads a property's. It states no type
**name**.

## Decision

The owner chose (b). The container's schema gains Table 2's `pdfaSchema:valueType`, and each
structure-valued property selects a type **named after it**: `<Property>Item` for the items of an
array (`Seq SwatchGroupsItem`), `<Property>Structure` for a single structure. Its fields are the
union of every instance's fields in the order first stated, each typed by its serialisation (`Text`,
`Seq Text`, `Bag Text`, `Lang Alt`). A field holding a structure is described the same way one level
down, named after the field. `pdfaType:description` and each
`pdfaField:description` are fixed sentences saying the shape is the producer's and the name the
converter's, as ADR 1245's sentences do.

**A structure whose fields are all a predefined type's is of that type.** Where every field is
one the September 2005 edition's value type in that namespace defines (`pdf_archive::
predefined_structure_type`, the validator's own table of ADRs 2295 and 2318), the property selects
that type and no custom type is written: the colorants of a swatch group, `xmpG:swatchName` and
`xmpG:mode`, are `Seq Colorant`. A structure stating other fields beside them — `xmpMM:Ingredients`
written with `stRef:documentID` and the later editions' `stRef:filePath` — is not a value of the
edition's type, and is given the converter's (`Bag IngredientsItem`).

**One name is one shape in the whole file.** The union of fields is taken over every metadata
stream the document holds, not one packet, so each stream describing `IngredientsItem` describes it
with the same fields. Section 6.6.2.3.2 scopes a description to its own stream and the catalog's,
and a per-packet union met that; a name this converter gives meaning one thing wherever a reader
meets it is the clearer construction whatever the scope.

**veraPDF disagrees on one witness, and the cause is not located.** On
`PDF-HUL-66/s41589-021-00892-6.pdf` under `as-shown` this validator finds the output conforming and
veraPDF fails its 6.6.2.3.1 test 2 at one stream's `xmpMM:Ingredients` ("does not correspond to type
Bag IngredientsItem"). Its descriptions are consistent across streams; replacing the `"0"` values of
`stRef:documentID` and `stRef:instanceID`, or typing the property `Bag ResourceRef`, still fails; a
stream of the same file whose items state only `stRef:filePath` passes. Whether veraPDF holds a
structure stating some of `ResourceRef`'s fields to the edition's type regardless of the
description, and what section 6.6.2.3.3 says to that, is the open question; the other converted
outputs pass.

Still undeterminable, refused or cut under `undeterminable = "discard"` as before: fields in more
than one namespace (a type has one); values or items of mixed form; two shapes that would share one
name in a schema; nesting past eight levels; and a property of a schema the producer already
describes, since no type is written into a producer's description.

The report's `described_extension_schemas` lists each type with `named_by`, and `xmpMM:History`
records the names as the converter's. Under a profile that answers `discard`, a structure that can be
named is now described rather than cut, which keeps the producer's metadata in the archive.

Tests: `named_types`' unit tests; `tests/archive/named_value_types.rs`.
