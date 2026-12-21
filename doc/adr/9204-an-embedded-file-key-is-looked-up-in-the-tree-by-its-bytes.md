# 9204 — An embedded file's key is looked up in the tree by its bytes

Session 3125. Status: **accepted, built** (`pdf-model`'s `attachment.rs`: `named`, `named_text`;
`action.rs`: `TargetStep::NamedChild`; `viewer-core`'s `interact.rs`: `initial_document`). Review
2471's M06. Context: ADR 4033; ISO 32000-2 §7.9.6, §12.6.4.4 (Table 205), §12.3.5 (Table 153).

## The question

`attachment::named` was documented as "the entry the `/EmbeddedFiles` tree files under `key`, and no
other file", and was built on the listing: every pair read, only the first 4096 kept
(`MAX_ATTACHMENTS`, which bounds a list a person scrolls), each key decoded and compared as text. A
`GoToE` whose child sorts past the 4096th entry of a valid tree was told there is no such child, and
two keys whose bytes differ but read alike resolved to whichever came first. The contract or the code?

## The decision

**The code, by §7.9.6**: a name tree's keys are strings ordered as bytes, and Table 205's `/N` and
Table 153's `/D` are strings that name one.

- `named(document, key: &[u8])` looks the key up as the file spells it, descending by `/Limits`
  (`pdf_syntax::tree::lookup`), with no cap: a lookup lists nothing. `TargetStep::NamedChild` keeps
  `/N`'s bytes rather than their text, so the `GoToE` path asks for exactly the key the action names.
- `named_text(document, key: &str)` serves the one caller that holds only text: §12.3.5's collection
  reads its keys and `/D` as text and they cross to a host as text, which this decision does not
  change. It reads every pair up to `MAX_TREE_PAIRS`, the bound on any walk of a tree, and answers
  the first in the tree's order whose key reads as `key` — a choice, documented as one, since text
  holds no more than that.

## What it costs

A public signature (`named` takes bytes) and a public variant's payload; their users were inside
`pdf-model` and one `viewer-core` test. Tests: `attachment.rs`'s
`a_key_past_the_listing_s_cap_is_found` and `two_keys_that_read_alike_name_their_own_files`.
