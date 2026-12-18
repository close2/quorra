# 8589 — `linearize`'s `lay_out` keeps the order the layout is fixed in as a sequence of calls

Session 3048. Status: **accepted, built**. Rows: Annex F's rows that cite `linearize.rs`
(`implemented`, unchanged; the file they name is the file the code is in). Context: `doc/todo/74`
item 16, which names `linearize.rs::lay_out` among the long functions; ADR 8574, which split `place`
the same way and is the method here; habit 93 (a split proved by the multiset of its lines).

## What it was

`lay_out` took the placement `place` answers and fixed everything about the file that does not
depend on where the variable parts end — the items, their numbers, every object rendered, and the
static half of the hint tables — in one function of 418 lines under
`#[expect(clippy::too_many_lines, clippy::too_many_arguments)]`, whose reason was that these "come
out of one pass over the placement, and each needs the positions the others fix".

## What it is

The reason is right about the dependence and wrong about where it has to live: each step needs the
positions the steps before it fixed, and nothing after it, so the pass is the sequence of calls in
`lay_out`'s body, each step a function of its own:

- `cut_parts` — §F.3's parts cut into the file's items, answering a `Cut`: the objects kept out of
  every object stream by §F.3.1, then `parts_four_and_six` (§F.3.5 and §F.3.7, the first group,
  written whole under ADR 1337), parts 7 and 8 (§F.3.8, §F.3.9, six lines left in place), and
  `part_nine_runs` (§F.3.10's order, with the thumbnails of §F.4.4 and the embedded file streams of
  §F.4.7 where they sit);
- `number_items` — §F.3.1's numbering of both groups and of each carrier's members, with §F.3.6's
  hint stream last, answering a `Numbering`;
- `render` — every item under its final number, §7.6.2 applied where the file is encrypted, and
  §14.4's changing identifier as the digest of what was written;
- `Entries::of` — §F.4.3's shared object identifiers, one per item, and `Entries::entry_of`;
- `page_entry` — §F.4.2's entry for one page, called for the first page and then each section;
- `extended_identifiers` — §F.4.6's identifiers for the form, structure and renditions groups.

`lay_out` keeps the steps that are a line or two each: the encryption dictionary's number, the
hint stream's initialisation vector drawn where it was (before any item is rendered), Table F.4's
loop over the pages, the identifier width of ADR 1293, the tally and the `Layout` itself. Its
`too_many_arguments` expect stays, with the half of the old reason that is still true: its nine
arguments are the pass's inputs, and a struct bundling them would have this function as its only
method. Every function is under clippy's line limit, and no `too_many_lines` expect is left on any.

## The proof that it is a move

**The text.** `lay_out` before (`main` `dd62f2eb5`, its doc comment to its closing brace) against
the new code from `Cut` to `extended_identifiers`, as multisets of code tokens and comment words.
Removed code tokens: four `|`, the two closures `entry_of` and `page_entry` that became a method and
a function; `clippy::too_many_lines` and the words of the old reason that went with it. Everything
else removed is comment text: `"[o]bjects` became `"\[o]bjects` because §F.3.1's sentence moved
from a line comment into a doc comment, and `Extended generic tables' identifiers:` became
`extended_identifiers`'s doc comment. The one computation written differently is the tally's
compressed count, which added `second_compressed`, the members of the second group's carriers, and
now adds the length of the list that loop pushes one entry per member into — the same number.
Nothing is computed twice, and nothing moved across a side effect: the initialisation vector is
still drawn before the first item is rendered, and the identifiers are read after.

**The behaviour.** The order of every `Packer::run`, every number, and every write to the tally is
the order the calls run, so the output is unchanged if the steps are; tests hold it, and a probe
linearised the corpus through `pdf_transform::apply` in both of F.3's shapes, built once from `git
archive` of `main` and once against this change, and compared the output's length and hash per
document and shape over `doc/corpora`, `doc/pdf.js/test/pdfs` and `doc/specs`: **3050 outputs
from 1525 documents, and 132 refusals, every line identical**.
