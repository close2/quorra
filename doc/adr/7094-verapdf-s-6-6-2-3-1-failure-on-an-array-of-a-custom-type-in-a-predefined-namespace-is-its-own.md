# 7094 — veraPDF's 6.6.2.3.1 failure on an array of a custom type in a predefined namespace is its own

Session 2861. Status: **accepted**. Context: ADR 7030's open question (source #14,
`doc/corpora/format-corpus/jhove-errors/PDF-HUL-66/s41589-021-00892-6.pdf` at 2b under `as-shown`).
Clauses: ISO 19005-2 sections 6.6.2.3.1, 6.6.2.3.2 and 6.6.2.3.3 (paraphrased, ADR 0187). Evidence:
veraPDF 1.30.3's released command-line build, its classes named below; the experiments below are
reproduced from the source above by `quorra-transform archive <source> --to 2b --profile as-shown`.

## Context

veraPDF fails its 6.6.2.3.1 test 2 on one stream's `xmpMM:Ingredients` ("does not correspond to
type Bag IngredientsItem"), where this validator finds the output conforming. ADR 7030 recorded
that a second stream with the same declaration passes. That pass meant nothing: veraPDF's traversal
never reached that stream. When an edit moved the first failure aside, veraPDF reached the second
stream and failed it the same way.

## What the clause says

Section 6.6.2.3.1 lets a property use a predefined schema or an extension schema meeting 6.6.2.3.2.
`xmpMM:Ingredients` is not in the September 2005 XMP edition's `xmpMM` schema, so it needs an
extension schema. Section 6.6.2.3.3's container gives that description: a `pdfaSchema` for the
namespace, a `pdfaProperty` typed `Bag IngredientsItem`, and a `pdfaType` with its fields. Nothing in
6.6.2.3 limits an extension schema to a namespace no predefined schema uses, or keeps arrays of a
described type out of a property's value type. The output meets the clause.

## The cause, located in veraPDF

Each experiment edited object 631's packet by hand (`qpdf --qdf`, edit, `fix-qdf`) and changed one
thing at a time. These all still fail: changing or removing the items' fields, one item or two,
`Bag` to `Seq`, the type's case, the type's field namespace, hoisting namespace declarations. These
pass: the same type as **one struct** (value type `IngredientsItem`), and the same **`Bag`** with the
property's schema moved to a namespace nothing predefines.

veraPDF's bytecode shows why. `SchemasDefinitionCreator.registerAllPropertiesFromExtensionSchemaNode`
gives an extension schema for a namespace that already has a validator container (xmpMM does) a
copy of that container, `new ValidatorsContainer(existing)`, and registers the custom types in the
copy. The copy constructor copies `arrayValidators` shallowly, so each `ArrayTypeValidator` keeps its
`parentContainer`, the predefined container. An array's items are then looked up where
`ingredientsitem` was never registered, and the check returns false. A single struct goes through
the copy's own `validators` map and is found.

## Decision

**veraPDF is wrong here, and this validator and converter stay as they are.** The converter's
output for source #14 meets ISO 19005-2 section 6.6.2.3. The disagreement is a veraPDF defect
whenever an extension schema adds an array-valued property of a described structure to a predefined
namespace, and it is reported as such. No workaround is written into the file: renaming the
namespace or flattening the array would change what the producer stated to suit one validator,
which principle 5 forbids.
