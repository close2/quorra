# 10100 — A `/ToUnicode` not read whole is this reader's limit, and is said as that

Status: accepted, 2026-12-25. Context: ISO 19005-2 section 6.2.11.7.2; ADRs 2294, 4435, 9717 and 10021.
Code: `crates/pdf-archive/src/table/fonts.rs`, `crates/pdf-archive-convert/src/to_unicode/unknown.rs`, `report.rs`.

## The question

This reader does not read every map whole. The report says of a code without a character that "the file states no
character". Of a map this reader did not read, that is not known: the file may state every one.

There are three ways to stop, beside an entry that cannot be read: the map is larger than the bound on its entries; it stands
on a chain of maps longer than this reader follows; or one of the maps of the chain could not be decoded whole, or is named
and not among those this program carries.

## Decision

- **The checker calls no code unmapped by a map that a bound of ours cut**, in its entries or in its chain. The report lists the
  cut, as it lists every other.
- **A map that did not decode, and one named and not carried, leave a code unmapped.** No bound of ours is in the way there: the
  file gives this code no value that a reader can have. The finding stands and says why the map was not read.
- **The converter goes on**, at the loss `unknown-character` where the profile accepts it. It cannot copy what it did not read, and
  a document refused for our bound would be the worse answer.
- **The report names what was not read**: the bound (`map_cut_by`), how many entries were left (`map_entries_unread`), and why a map
  of the chain was not read (`map_unread`). It says "for which the file states no character" only of a map read whole. The
  sentence of the loss promises the characters this reader read, and no more.

## What it costs

The checker can pass a file whose map leaves a code out past the bound. The cut beside the verdict says that the map was not read whole.
