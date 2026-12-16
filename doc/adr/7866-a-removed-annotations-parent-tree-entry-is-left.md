# 7866 — A removed annotation's parent-tree entry is left as the producer wrote it

Session 2957, an audit round (review 2370, finding T05). Status: **accepted** (the module comment of
`crates/pdf-transform/src/redact/traces.rs`; the test
`an_object_reference_to_a_removed_annotation_leaves_its_element` in
`crates/pdf-transform/tests/redaction_leaves_no_trace.rs`).

## The question

Review 2370's T05 found a redaction keeping an `OBJR` to an annotation it removed (written as the
null object), and the parent-tree entry under that annotation's `/StructParent` still naming the
element. The first half no longer holds: ADR 4429's structure walk takes every content item naming
nothing the output holds out of its element's `/K`, the object reference to a removed annotation
among them (`gone_items`). The test pins it.

## Decision

The parent-tree entry stays. §14.7.5.4 asks the tree for "an entry for each object that is a content
item"; an entry under a key no remaining object states does not contradict that, and a reader
reaches an entry only from an object's key. Removing it would rewrite a producer's number-tree leaf
and the `/Limits` above it, which the redaction never does (ADR 3846 adds its keys after every
producer leaf for the same reason). The entry names the element, not the removed content.

## Cost

An unused key remains in the parent tree.
