# The copy of the standard this project checks itself against is lossy

Status: **census run, step 2 built, all 120 known passages read, items 1 to 3 closed (ADR
0375), step 4's sweep built and read (ADR 9286), and step 5 measured and proposed (ADR 9342)** — on ADRs 0252, 0253 and 0254. The census answered the question the item turned on and answered it the bad way: the
annotations are the **errata**, and `doc/md/` presents struck-out passages as the standard's
current text. Reading all of them found **four clauses this tree implemented differently** —
§12.5.2's `/BM`, §14.13.5's `/MCAF`, §7.8.3's Type 3 glyph resources and §8.9.5.4, the last of
which is implemented as the erratum states it (ADR 0375).
**What is left is step 5 below, measured and waiting on `doc/questions/Q2643`.** Step 3b was the 27 struck passages the
repair of the comparison made visible (ADR 0426), all read: three findings, one owed behaviour,
and an unread remainder of nineteen.
**That nineteen was step 3b's count and is spent; it is not the number a round sent to "the
remainder" needs.** The remainder that is still being read is the *issue* population of
`doc/todo/01`'s recipe — every erratum carrying a strike or a caret that no file in this tree
names — and its count is printed by that recipe's step 2 and recorded only in
`doc/errata-read.md`'s latest section, never here. That field is read whole to a verdict each, which found the **sixth** clause implemented against struck text,
§7.5.8.3's Table 18 offset default (ADR 1004); the field is small enough now that a round reads it
whole rather than ranking it.
Priority: 48 — kept, by the convention that the `40`–`49` band is *the project's own instruments*.
**Its real weight is higher than the number**: this is a list of known-wrong passages in the file
principle 5 rests on.
Corpus: —, the subject is `doc/md/` and the fourteen documents under `doc/`
Code: `tools/spec-errata` (built), `conformance::prose` and its `quotations` binary (the sixth
population, ADR 0309), `tools/pdf-retrieve/examples/disagreement_sweep.rs` (step 4, ADR 9286),
`crates/pdf-model/examples/spec_annotation_census.rs` (the census)
Read: `doc/errata-read.md` — every passage `check` names, its verdict, and what is owed; its last
section is step 4's sweep, by shape, with the owed sites

## What the census found

ISO 32000-2 holds 882 `/Annots` *arrays* and **11 462 annotations** in them — the item's own rule,
census before building, is what counts them.

| | annotations | what they are |
|---|---|---|
| `ISO_32000-2_sponsored_EC3.pdf` | **11 462** | Link 6031, Popup 2553, **Text 1876, Caret 522, StrikeOut 435**, Widget 38, FileAttachment 6, Highlight 1 |
| `ISO_TS_32002-2022_sponsored_EC3.pdf` | 75 | Link 62, Text 8, StrikeOut 5 |
| `ISO_TS_32001-2022_sponsored_EC3.pdf` | 69 | Link 48, Popup 9, Text 8, StrikeOut 3, Caret 1 |
| the other eleven | 6 to 210 each | **Link, and nothing else** |

The three `_EC3` and `-2022` files record their errata as review markup and apply them to nothing:
**360 distinct `Issue #NNN` subjects**, **434 strikeouts over 4038 words** across **252 sections**,
each with a `Caret` carrying the replacement, and 1752 §12.5.6.4 state annotations whose `/State`
says how far the change got. The body text underneath is unamended.

`/StructTreeRoot` in all fourteen, `/MarkInfo /Marked` in twelve. ISO 32000-2's structure tree is
**129 389** items; `Tree::walk`'s bound is 2²⁰, reported through `Reading::truncated`, and the walk
is linear — **151 ms** (ADR 0257). So `logical_order` and everything on it see the whole document, and a substrate built on this need not go page by page; 1021 of its 1023
pages state `/StructParents`, so `ParentTree::for_page` remains the cheaper route where only one
page is wanted.

## What is built

`tools/spec-errata`, with `census`, `emit`, `check`, `moved` and `applied`, which asks whether a place that *records* an erratum has
applied it (ADR 0426, `doc/todo/01`'s seventeenth sweep). Seven seconds over all fourteen documents.
Not a gate and not a test, and `conformance` does not know it exists — the gate must keep checking
quotations against a conversion this project did not make, or a defect in our extractor becomes a
defect in the standard. ADR 0252 has the argument.

`check` reports two things, and **neither list contains the other**:

- **151 struck passages of four words or more that `doc/md/` still carries as current text**, 120
  of them distinct, over 92 sections. All 120 are read, in `doc/errata-read.md`. The comparison
  drops every space before comparing, because both sides are extractions of the same glyphs by
  different programs (ADR 0253); so the count is 151 rather than 79. **One class of false
  positive is known and cannot be removed**: where the standard prints a sentence twice and the
  erratum deletes one copy, the survivor is current text and this reports it as retired — §7.5.4's
  Issue #113 is the witness.
- **Quotations in this tree that overlap struck text.** Three populations (ADR 0254),
  because only one of them has a gate: rustdoc **blockquotes**,
  which `cargo test -p conformance` verifies; rustdoc **prose**, a pair of quotation marks inside a
  doc comment, which nothing reads; and **`ledger.toml` notes**, ADR 0249's spans, which
  `--bin quotations` reads against the standard (ADR 0375) and which nothing gates. 25 land in the clause they cite and every one is now a *correction* quoting the
  wording it retired; 51 more match a phrase struck out of another clause and all of them have been
  looked at. **A fifth and a sixth beside them** — a `"` in an ordinary `//` comment (ADR 0255)
  and every quotation in this project's own Markdown
  documents (`spec_errata::document_landings`, ADR 0309). The sixth's landings are almost all
  correct writing by construction, because `doc/errata-read.md`'s whole subject is the struck text;
  two were not, and both are corrected.

## What is still owed

1. ~~**§8.9.5.4**~~ — **implemented as the erratum states it** (ADR 0375). ADR 0253 had said the amended step a) "reads as terminal and would leave the
   amended d) unreachable". It is terminal and d) is unreachable *for a hidden base image*, which is
   the amendment rather than a defect in it: a) and b) dispose of every base image that states an
   `/OC`, and c) and d) open at "Otherwise", so they belong to one that states none. `doc/md/` was
   checked against the PDF here and is faithful — the conversion is not the problem in this clause,
   the tree's reading of the carets was. ADR 0375.
2. ~~**§14.8.6.3's enclosure requirement**~~ — **reported** (ADR 0786), the declining having been the
   ledger's fifth decay shape. The reading of *whose*
   `shall` it is stands: the amended sentence opens "[w]hen including mathematics structured as
   MathML", so both halves are a producer's. What does not follow from there is a refusal to report —
   `CLAUDE.md`'s exclusion says this tree does not *write* such a tagging and says nothing about
   reading one, and §14.8.6.2's own file-addressed `shall` is answered by a report (ADR 0785).
   So the enclosure is a report (ADR 0786): `Tree::mathml_outside_a_formula`
   counts the elements ending at the lowercase `math` type in the MathML namespace with no `Formula`
   above them, `viewer_core::notes` says it once when the document opens, and no document in
   `doc/pdf.js`, `doc/corpora/`, this project's fixtures or the `CC-MAIN-2021-31` crawl is a witness.
   **The erratum's second half stays unimplemented as a *reading***: all MathML types and their
   attributes having the namespace explicitly defined quantifies over MathML's own vocabulary, which
   ISO 32000-2 states nowhere. `structure::Namespace::is_standard` has its caller anyway: §14.8.6.2's rule decides whether a type *name* is §14.8.4's word or a
   foreign vocabulary's homonym, so `Tree::standard_role` refuses a name that ends outside a
   standard structure namespace. **And the clause carries a finding about `doc/md/`**, which is the
   next entry's: `doc/md/` writes its namespace name in single quotes with spaces inside them where
   the PDF sets one double quotation mark.
3. ~~**The ledger's single-quoted spans.**~~ **Read** (ADR 0375), and there are 106 of them. `conformance::quote::quoted_spans` is the shared rule — an opening `'` needs a
   space or a bracket before it, a closing one needs a space or ordinary punctuation after it, and a
   double quotation mark ends the search — and the ledger's notes are a population of
   `--bin quotations` rather than a script somebody retypes. Its first committed run found three
   misquotations. ADR 0375.
3a. ~~**Quotations of the standard in Markdown**~~ — **built and run, and the induction held.**
   `conformance::prose` and `cargo run -p conformance --bin quotations` read every
   Markdown document this project wrote under `doc/` against all fourteen specifications, with ADR
   0249's discriminator and the standard's own continuation printed under each divergence. Thirteen
   corrections on the first run, three of them sentences ISO 32000-2 does not contain, two of them
   spread across four files and two files where the gate could not see them, and one a wrong *table*
   number. Two of the suspects turned out to be `doc/md/` truncating a row and shifting a table's
   columns — the caveat above, now with witnesses. ADR 0309. **A gate is still refused for ADR
   0249's reason** and the price has gone up: the syntax it needs would have to be migrated onto
   1401 spans rather than 417.
3b. ~~**The 27 struck passages the repaired comparison made visible**~~ — **read** (ADR 0426). The repair: `squeezed` kept square brackets and dash shapes, so it could not find a
   passage quoted in `CLAUDE.md`'s own `"[e]ncloses"` spelling of an altered first letter, nor one
   carrying a table caption `doc/md/` writes with a hyphen where the standard sets an em dash; it is
   `conformance::prose::folded`, and `check`'s struck-passage list is **178** lines (ADR 0426). Three of the new lines are in Annex A and
   **five** in clause 13, so the unread remainder is **nineteen**, over
   exactly the seventeen clauses `doc/errata-read.md` named. The count is re-derived rather than
   read off the tables: the pre-repair `squeezed` is four lines in the commit
   that replaced it, so a copy of the tree with those four lines back prints exactly 151 and `diff`
   names the 27 with nothing inferred. **Three findings**, which is the highest rate this file's
   history records and is explained rather than celebrated in `doc/errata-read.md`: §9.8.3.3's
   self-contradiction is a defect in the 2020 printing that Issue #5 repairs; §12.3.2.4's named
   destination has an `/SD` whose definition Issue #162 and #288 make reachable, which
   `Destination::read_within` does not read while `Destination::of_go_to` does; and Issue #384's
   bulleted list of the standard 14 font names spells the fourteenth `Courier-BoldOblique`, where
   `doc/md/` loses the hyphen across a line break and `pdf_font::standard::STANDARD_NAMES` built an
   argument on the loss. **One behaviour is owed and it is small**: the dictionary arm of
   `pdf_model::destination::Destination::read_within` needs `of_go_to`'s `/SD`-then-`/D` order with
   the same fallback argument, a test only the new step can answer, a corpus count, and §12.3.2.4's
   row moved from `implemented` to `partial` until it lands. The other two findings are annotations
   — one comment in `crates/pdf-font/src/standard.rs` and the ledger notes already written.
4. ~~**The disagreement sweep**~~ — **built and read** (ADR 9286). `disagreement_sweep` cuts this
   tree's extraction and `doc/md/` at the numbered headings both share, compares each pair of pieces
   word by word, and gives every differing span one shape; its standard output is clauses, shapes
   and counts, and `--spans` writes the words to a file outside the repository. It re-finds all three
   witnesses this file records without being pointed at them. A hyphen at a line break is judged by how the
   extraction spells the word inside a line elsewhere — a compound's, a typesetter's, or undecided —
   because the glyphs do not say. **The finding that changed the tree was about the gate rather than
   the standard**: `conformance::quote::occurs_in`'s space-free comparison kept hyphens, so a
   quotation corrected to the PDF's `cross-reference` failed and the conversion's `crossreference`
   passed. It now takes out a hyphen between two letters and keeps one beside a digit. The ledger's
   nine spans quoting a lost compound are corrected, and so are the 28 doc comments in `crates/` that
   quoted one; `content-hints` under §12.8.3.4.3 (i), set across a line break with no spelling inside
   a line to witness it, is a stated choice in `pdf-signature`. The sweep's `doc/md/` findings (minus signs lost
   inside a line, the `Goto errata` link text set inline, running heads kept) are recorded there and
   not edited.
5. **The substrate question — measured, and the choice is the owner's** (ADR 9342, proposed;
   `doc/questions/Q2643`). `tools/pdf-retrieve/examples/substitution_cost.rs` now asks the gate's
   question exactly — its population, its exemptions, `quote::occurs_in` over normalised text, every
   heading or outline item carrying the number — of `doc/md/` and of this reader's extraction, as the
   page reads and with §14.8.2.2's artifacts dropped, and sorts what only `doc/md/` holds by which of
   the conversion's markup accounts for it; it prints the figures, and ADR 9342 records them. Clause
   existence needs one rule beside the outline (clause 3 prints its terms as lines, not outline
   items). The quotation half's residue is mostly the conversion's markup copied into quotations,
   and **two of it are misquotations the gate as it stands cannot let anyone correct**: §7.4.5's
   run-length rule in `pdf-syntax`'s `filter.rs` and §12.3.5.2's EXAMPLE 2 in `pdf-model`'s
   `collection.rs` lack a minus sign the PDF prints and `doc/md/` lost, and that test's fixture copies
   the unsigned date. They are owed the moment the gate reads the PDF, and not before, because the
   correction fails today's gate. The recommendation is the PDF first and `doc/md/` second under a
   falling ceiling; nothing that changes a verdict is built until Q2643 is answered.

## What would make this item wrong

It was written with the closing condition "if the annotations are links and bookmarks, steps 2 to 4
buy nothing". Eleven of the fourteen documents met it and the three that matter did not, so the
condition was spent, and this one replaced it: **if reading the remaining passages turns up no
clause this tree implements differently, the errata are a documentation concern and not a
correctness one, and this item drops into the notes.**

**That test has been run three times and the item passes it every time.** Three clauses were
implemented differently — §12.5.2's `/BM`, §14.13.5's `/MCAF` and §7.8.3's Type 3 glyph resources —
and a fourth, §8.9.5.4, still is. So the item stays where it is. **A fifth and a sixth came
from the recipe's issue population rather than from `check`'s struck passages**: §7.4.3's base-85
bound, and §7.5.8.3's type 1 offset default (ADR 1004), both under `implemented` rows that quoted the printed text as the
clause's. **A fourth run passed too**
(ADR 0255), from the other direction: reading §7.8.3 for
an unrelated clause found `content.rs` quoting the struck fourth bullet, which found two holes in
the instrument — a `"` inside an ordinary `//` comment and a quotation with an ellipsis in it — and
six more stale quotations behind them (ADR 0255). One of the six, §8.9.7's NOTE 3, is a clause whose
*code* was already right and whose comment was two years behind it.

**A fifth run, over the population item 3a named, passed** (ADR 0309) — three sentences quoted as ISO 32000-2's that ISO 32000-2 does not contain, two of
them also standing in `crates/` where the gate exists and could not see them because neither was a
blockquote. It also produced the first *evidence* for this file's own warning about the
conversion rather than more advice: two suspects were `doc/md/` truncating Table 29's `/OpenAction`
row and shifting Table 179's columns, both acquitted by `pdftotext -layout` over the PDF.

**A sixth run, over items 1 to 3, passed** (ADR 0375) — the
last clause this tree knowingly implemented a retired version of is implemented as the erratum
states it, and the reason it had been declined turned out to be a misreading of the amended steps'
own ordering rather than a defect in them.

**A seventh run, over step 3b, passed** (ADR 0426) —
and from the direction step 4 exists for. Reading Issue #384 found the standard's own
`Courier-BoldOblique` written `CourierBoldOblique` by the conversion, because the name is set broken
across a line and the converter drops the hyphen of a word it breaks; `pdf_font::standard` carries a
fifteenth entry for the fourteen names and a doc comment arguing that the missing hyphen "reads as
the standard's own typography rather than as a distinct name". It reads as the conversion's. That is
the third witness for step 4 after the truncated `/OpenAction` row and shifted Table 179 (ADR 0309), and the first that cost an argument rather than a suspect.

**An eighth run, over step 4, passed** (ADR 9286), and it is the first whose finding was in the
instrument this file exists to distrust: the gate that checks quotations against `doc/md/` could
not accept the standard's own spelling of a compound the conversion had joined, so every
quotation of one in the tree carried the conversion's spelling — nine ledger spans and 28 doc
comments.

The replacement condition, for whoever picks it up: **the reading half is done for every passage the
instrument can see, the correctness question it was asked to answer is answered, items 1 to 4 are
closed, and step 4's comments are corrected.** What is left is step 5, the substrate
question, which is *work* rather than documentation debt: measured and proposed (ADR 9342), and
built only on Q2643's answer. When it is built, what remains is one API question and this file
should become a paragraph in `doc/todo/01` rather than a file; until then it is not one question
but a migration waiting on one. The rates
are worth carrying: 66 passages gave two findings, the next 54 gave one, and the *quotation* sweep —
a different question over the same errata — gave nine in one round, six in the next, three in the
one that read the Markdown documents and three more in the one that read the ledger's notes, over
three populations nobody had counted.
