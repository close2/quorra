# 9598 — An array of fields or actions is read once

Status: accepted. Session 3184. Review 3186 finding M01. Clauses: ISO 32000-2 §7.3.10, §12.6.2, §12.7.4.1. Amends ADR 9558.

## Context

ADR 9558 took the depth bound off four walks and gave as the ground that each object is entered once. What is entered
was remembered by reference, and a dictionary written directly in an array has none. §7.3.10 lets any object be
labelled as an indirect one, so an array may be an object, and a field or an action written in it may name that same
array as its `/Kids` or its `/Next`:

```text
5 0 obj [<< /T (a) /Kids 5 0 R >>] endobj
```

The walk met the dictionary again at every turn. With one such entry it never ended; with two the waiting list grew
as well. The bound of 32 levels had ended it. For `/Next` the entry is not malformed: Table 196 asks for "either a
single action dictionary or an array of action dictionaries".

## Decision

**An array reached by reference is remembered beside the dictionaries, and read once.** A dictionary written
directly can only be met again through an object above it, which is a dictionary with a reference or an array with
one. Both are remembered now, so every cycle ends. There is no depth bound again: an honest tree is read whole at
any depth, and nothing is cut, so there is nothing to say. An array two fields share is read for the first of them;
its entries are the same entries.

**Only a dictionary is remembered as an entry.** An array met where one action is asked for (`/OpenAction` may name a
destination, which is an array) is not a reading of it, and it is still read where a `/Next` names it.

The four walks are the validator's `for_each_field` and `follow_actions`, and the converter's `Walk::form` and
`find_without_verifying`. Each crate has one `array_once`.

**The other walks of both crates were read for the same shape.** Those that carry a depth, a budget or a list of
references alone end, or refuse. One does not: `pdf-archive`'s `reach.rs`, where a page's lent names are followed
through resource dictionaries. A soft mask whose `/G` is a direct dictionary naming that mask again overflows the
stack, and a direct Type 3 font whose `/Resources` name the dictionary it stands in is queued for ever. It is older
than ADR 9558 and in another lane's file, so it is reported and not changed here.

Tests: three in `table/interaction.rs`, and
`deep_field_trees::an_array_of_fields_its_own_direct_fields_name_ends_the_conversion`.
