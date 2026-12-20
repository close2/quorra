# 8950 — A change of language inside an element reaches the person, run by run

Session 3094. Status: **accepted, built** (`viewer-core`'s `accessibility.rs` `spoken`, `stated_language`,
`language_changes`, `AccessibilityNode::name_languages`, `TextLine::languages`; `viewer/geometry.rs`
`device_lines`; `viewer-confined`'s `protocol/panels.rs`; `viewer-ffi`'s `quorra_structure_language_run`
and `quorra_structure_line_language_run`; `viewer-accessibility`'s `tree.rs` `chunked`). Review 2325
finding Y09; ADR 3633 (the `(offset, tag)` shape outline titles carry their escapes in), ADR 2976
(§14.9.2.2's empty identifier is a statement).

## The decision

ISO 32000-2 §14.9.2.3:

> A language identifier attached to a marked-content sequence with the Span tag specifies the language
> for all text in the sequence except for nested marked-content that is contained in the structure
> hierarchy (in which case the structure element's language applies) and except where overridden by
> language specifications for other nested marked-content.

`pdf_model::accessibility::speech` already answered an element's text as runs, each with its language;
the node kept the element's language alone and joined the runs' text. Now the node and its lines carry
where the language leaves the element's, and every hop to the person carries it on:

- **The node**: `name_languages`, a byte offset into the name and the tag from there, the first at 0,
  over the spoken name. **Each line**: `languages`, the same shape over the line's text, each code's
  language the innermost sequence stating one around its first byte, else the element's. An untagged
  page's lines are told against the catalog's `/Lang`.
- **Empty is the ordinary case**: where every run is in the node's language nothing is carried, so a
  page in one language costs one empty vector per node and line.
- **The unknown language is the empty tag**, §14.9.2.2's "empty text string": a run after a stated one
  where nothing around the element states a language is said to be unknown rather than left to inherit.
- **The confined protocol** writes both after the fields they describe and refuses, on the host's side,
  an offset that does not rise from 0 or falls inside a character, because a host slices by them.
- **The C ABI** gains two functions in the outline's `language_run` idiom. They are new symbols, so
  `QUORRA_ABI_VERSION` stays where it is and a host built against the old header is unaffected.
- **The AccessKit publisher** cuts a line's runs where its language changes and sets the run's language,
  which `accesskit_atspi_common` publishes as AT-SPI's `language` text attribute; a run in the element's
  language states nothing and inherits.

## What the platform cannot be told

A node's name reaches AT-SPI as one label, and a label has one language: the platform has no way to
state a change of language partway through a name. The change reaches the person through the page's
text interface, whose runs are where a screen reader asks for a language, and reaches a host reading
the ABI or the protocol through `name_languages`. A name taken from the element's `/T`, its field or an
annotation's `/Contents` carries no runs: those are text strings outside the content, and their own
§7.9.2.2.2 escapes are not read here.

## Cost

Two vectors on two public types, empty in the ordinary case; one scan of the page's `Described` list
per drawn character code, which a tagged page keeps short because the interpreter records a sequence
only where it states one of §14.9's entries.
