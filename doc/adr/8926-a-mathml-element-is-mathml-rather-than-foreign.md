# 8926 — A `MathML` element is `MathML`'s, not a foreign namespace's

Session 3091. Status: **accepted** and **built** in `crates/pdf-model/src/structure.rs` (`Nonstandard::MathMl`),
`crates/pdf-model/src/structure/roles.rs` (`Tree::mapped_role`), `crates/pdf-model/src/pdfua/namespaces.rs`,
`crates/viewer-accessibility/src/role.rs` (`map`) and `tree.rs` (`unmapped`), and the confined wire
(`protocol/panels.rs`'s `standard_kind`, greeting `PDFVCF26`). Context: ADR 2028, which split
`Nonstandard` into four reasons; ADR 0254 (the namespace without its version). Finding: review 2325,
Y12. Tests: `structure/tests.rs`'s `a_mathml_element_is_mathml_rather_than_foreign`;
`viewer-accessibility`'s `a_mathml_formula_crosses_as_mathematics_rather_than_as_a_defect`; the
confined protocol's accessibility round trip, which now carries one `MathMl` node.

## 1. What the clause decides

ISO 32000-2 §14.8.6.2 permits an element to end in "at least one of the standard structure
namespaces or in a namespace identified in 14.8.6.3", and §14.8.6.3 identifies one, `MathML`, at
`http://www.w3.org/1998/Math/MathML`, saying of it:

> Namespaces identified in this subclause do not require a RoleMapNS entry in their respective
> namespace dictionary.

So an element whose role map ends in that namespace is **not a defect**: it is in a vocabulary the
standard admits, read by `MathML`'s definition rather than by §14.8.4's. `Tree::mapped_role`
answered `Nonstandard::Foreign` for it, because `Namespace::standard` knows only §14.8.6.1's two,
and `viewer-accessibility` then told a person that a conforming file's `mi` was in a namespace "which
this document's role map does not map into one".

## 2. What was built, and the choice in it

`Nonstandard` gains a fifth answer, `MathMl`, and `mapped_role` gives it wherever the name ends in a
namespace dictionary whose `/NS` is §14.8.6.3's. **It stays an `Err`, by choice**: the `Ok` arm is
§14.8.4's `StandardType`, and `math` is not one of §14.8.4's types — the clause exempts the namespace
from role mapping, it does not make its elements standard structure types. A third arm beside
`Ok`/`Err` was the alternative; it would change every consumer's type for one namespace, where a fifth
reason changes only those that match on the reason, and the variant's documentation says it is the
one reason that is no defect.

What the clause does not decide is what a screen reader is told, and that is a **choice**:
`viewer-accessibility` maps `MathML`'s `math` (`MATHML_MATH_TYPE`, §14.8.6.3's "math structure
element type") to `accesskit::Role::Math`, the platform's role for a formula, and gives every other
`MathML` element `Role::Group` with a description naming it as a `MathML` element under §14.8.6.3,
because the platform has no role for `mi` or `mo` and the person is still owed the word. PDF/UA's
namespace check (`pdfua/namespaces.rs`) and the accessibility census treat `MathMl` as permitted, as
they already did by comparing the namespace string.

The confined wire carries it as the next value of the existing byte, 5; an older build could not
read it, so the greeting moves, `PDFVCF25` to `PDFVCF26`.
