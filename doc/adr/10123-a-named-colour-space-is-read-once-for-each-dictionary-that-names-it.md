# 10123 — A named colour space is read once for each dictionary that names it

Status: accepted. Session 3305. Builds 3303-P06 of [review 3303](../reviews/3303-performance-evaluated.md).
Code: `crates/pdf-model/src/content/named_spaces.rs` (`NamedSpaces`, `Under`); `set_colour_space` in
`crates/pdf-model/src/content/colour.rs`; `Dictionary::is_the_same_map` in `crates/pdf-syntax/src/object.rs`.
Clauses: ISO 32000-2 §7.8.3, §8.6.8.

## What was counted

A page of 4 000 marks, each after a `cs` of its own, over a `Separation`, a `DeviceN`, an `Indexed` and a `Lab` space:
308 512 thousand instructions before and 34 115 after. The page is written by
`crates/render-raster/tests/support/named_spaces.rs`, and `named_space_kinstructions` in
`doc/checks/turn-path.toml` holds the count. The other counted rows of that file moved by no more than their scatter.

## Decision

A space read by name is held for the rest of the interpretation and given again to the next `cs` or `CS` that asks the
same question. The question has three parts, because the answer is a function of three things:

- **the resource dictionary**, told by its own map and not by its content. A name is local to the content stream
  (§7.8.3), so two forms may give one name to two spaces. The object an entry states does not decide it either: an
  `Indexed` space's base may be a name, which is looked up in the same dictionary, and so is a `/DefaultRGB`;
- **the name**;
- **what it is read under**: the output intent, the CMYK group around it, the meaning of `DeviceGray`, and §10.8.3's
  simulation of separations.

The dictionary is held beside its answers. No other map can come to its address while it is, and a map with a second
handle on it is copied before it is written (ADR 4413).

An `ICCBased` space is not held here. ADR 1813's table holds it by its stream, whatever dictionary names it.

## The bounds

Thirty-two dictionaries, the oldest let go first; and 32 MiB, past which everything held is let go. What was let go is
read again when it is named, which is what every `cs` cost before.

A space whose reading refused something is not held, so its report is made where it was made.

## Why one interpretation and not the open document

`pdf_colour::function::watching` finds the faults of functions parsed inside its scope. A function kept for another page
would meet a fault there in silence. A page that names a space reads it once, and that is the cost that is left.

## What it costs

One more place a space can come from, and `set_colour_space` asks it before the table for `ICCBased` spaces. A new
input to `ColourSpace::parse_under` has to join `Under`, or a space would be given under the wrong one.

## What holds it

`crates/pdf-model/tests/named_colour_spaces.rs`: one name on a page and in two forms draws three colours, each the same
at every naming; a space named again starts at its initial colour; a form that states no such name does not find its
page's. With a key that leaves the dictionary out the first draws nine red marks.
