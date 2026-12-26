# 10336 — A copy does not miss what it leaves out on purpose

Status: accepted, 2026-12-26. ISO 32000-2 §12.8.1, §12.8.2.3. Narrows ADR 10327. Code: `Unsigning::detached` in
`crates/pdf-syntax/src/serialize/unsigning.rs`, `fresh_copy` in `crates/pdf-syntax/src/write.rs`. Tests: `crates/viewer-core/tests/fresh_copy.rs`,
`crates/viewer-core/tests/every_edit_is_saved.rs`.

## Context

ADR 10327 refuses a copy that lacks an object an edit replaced. A save that goes past the rights a usage rights signature grants withdraws it, by writing the
permissions dictionary without `/UR3`. The copy then states no `/Perms`, since no signature covers a file written whole (ADR 4236). Where `/Perms` is an
object of its own, the copy lacked a replaced object, and a file of that kind with a rebuilt table could not be saved at all (3350-C02).

## Decision

**The rule asks nothing of the objects the unsigning detaches**: the one `/Perms` names, and each that a signed field's `/V` names. Everything else a copy leaves out
was looked at:

| left out | what the rule makes of it |
|---|---|
| the permissions dictionary, the signature dictionaries | excepted here |
| an object freed, or replaced by null | was excepted already |
| the source's encryption dictionary, cross-reference streams and object streams | no edit replaces one |
| the object a stream's `/Length` names | no edit replaces one; the length is written direct |
| an object nothing in the file leads to | an edit to it is a loss, and is refused |
| a new object nothing leads to | no loss (ADR 10327), and one the caller lists is asked for |

Withdrawing nothing in a save that copies was the other way. The rule would then have rested on the order of two decisions in two crates.
