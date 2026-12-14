# 7286 — What a skipped form would have held: the argument decided, the construction narrowed

Session 2885. Status: **accepted** (built in session 2888; see *As built*): the argument ADR 7262 asked for is decided
here (build), and the construction is narrowed so that nothing `pdf-archive` reads changes. Supersedes ADR 7262's construction
and its first two reasons for waiting; replaces ADR 7213 §3's argument. Context: ISO 32000-2 §7.8.3, §8.10.1,
§8.11.3.1, Table 93, §14.7.5.2 (Table 357), §14.7.5.3; ADRs 7189, 7213, 7262. Code it would touch:
`crates/pdf-model/src/content/xobject.rs` (`draw_xobject`'s two hidden branches), `crates/pdf-model/src/content/report.rs`
(`Interpretation`), `crates/viewer-core/src/accessibility.rs` (`ContentItem::hidden_on`).

## The question

ADR 7213 §3 kept two elements in the accessibility tree over content a layer hides — a sequence whose `/Stm` names a
form invoked only from inside a form §8.11 skipped, and a sequence in a skipped form whose `/K` states no `/Stm` —
because naming what a skipped form would have drawn was "a guess about content the file says was not drawn". ADR 7262
planned the construction and asked a round to argue whether that sentence holds.

## The argument

1. **Nothing about visibility is inferred.** Table 93: "If it is determined to be invisible, the entire form shall be
   skipped, as if there were no Do operator to invoke it." Whatever the skipped form would have invoked is therefore
   not drawn through it, whatever its own `/OC` says; the only way such an object is shown is another meeting on the
   page, which `meet_object` already lets win.
2. **What a form names is stated, not interpreted.** A `Do` operand is a name resolved through the form's own resource
   dictionary (§7.8.3, §8.10.1), and a `BDC`'s `/MCID` is in its property list, inline or under `/Properties`. Neither
   depends on the graphics state, so lexing the form for them asks the bytes what they say and draws nothing. The
   `shall` of Table 93 is about drawing; it is kept.
3. **§14.7 names exactly that content.** §14.7.5.3 makes an `XObject` "directly or indirectly referenced by a page
   description" a possible content item, so a form two levels down is one the structure tree may name, and Table 357's
   `/Stm` names it by reference. What ADR 7189 owes such an element — withheld while what it holds is not shown — needs
   only the fact that the page skipped it, and point 1 makes that a fact.
4. **The recovery keeps its own condition.** For the sequence with no `/Stm`, `report::named_sequences` answers a
   broken §14.7.5.2 `shall` only where one stream carries the identifier. Counting a skipped form's identifiers as
   carried by that form, beside the interpreted streams, is the same rule over one more kind of stream; two candidates
   still answer nothing.

ADR 7213 §3's sentence therefore does not hold, and the two cases are owed.

## The construction, narrowed

ADR 7262 put the skipped form's identifiers into `Interpretation::marked` as empty hidden spans. `marked` is read by
extraction, redaction and `pdf-archive`'s PDF/A and PDF/UA checks, some of which count identifiers against the parent
tree; new spans there would change what those checks read. Neither case needs it:

- **Case one** needs only `Interpretation::hidden_objects`, which `viewer-core` alone reads (no crate under
  `crates/pdf-archive`, `crates/pdf-archive-convert` or `crates/pdf-transform` names it). Where a form is skipped on a
  tagged page, its content is lexed for `Do` operands; each object they name through the form's resources is met
  hidden, forms recursively, under a visited set and `MAX_FORM_DEPTH`.
- **Case two** needs a record of its own beside `hidden_objects` — the identifiers each skipped form's `BDC`s carry, by
  form — read by `ContentItem::hidden_on` with point 4's one-stream condition. `marked` is untouched.

## Why it is not built in this session

- The lex walk is not a call that exists. `Interpreter::run` builds operands inside its own loop, and an inline image's
  data (`BI` … `ID` … `EI`) must be stepped over by the same reader or every token after it is misread. A walk that
  shares that loop, or a lexing mode of it that draws nothing and reports nothing, is a change to the interpreter's
  token loop, the most heavily gated code in the tree, and wants a round that owns it.
- A skipped form's decode failures are not the page's to report: nothing of it was drawn. The walk needs a quiet decode
  under the existing budgets, which `Interpreter::content_stream` is not.
- It decodes streams a page never drew, on tagged pages only; that cost is to be measured over the corpus with the
  build, as principle 2 requires.

## Tests it owes

As ADR 7262 lists them, and one more: `pdf-archive`'s outcomes over the corpus are unchanged by the build, which the
narrowed construction predicts.

## As built (session 2888)

- **Case one.** `crates/pdf-model/src/content/skipped.rs::walk_skipped_form`, entered from `draw_xobject`'s two hidden
  branches on a page whose structure tree is kept. It decodes the skipped form with `NestedContent::of` and lexes it with
  the interpreter's own `next_step`, stepping over an inline image with the interpreter's own `inline_image`; looks a
  `Do` operand up with `resource_entry_unrecorded` (no ledger entry, no stream role told to the document); meets each
  object so named hidden; and reads each form among them in turn, once a page, no deeper than `MAX_FORM_DEPTH`. The
  decode's refusals, the lexer's repairs and an inline image's faults stay on a reader that is dropped. A form already
  met shown is not read: the page's own reading of it met what it invokes.
- **Case two.** The same walk keeps the identifiers each read form's `BDC`s carry (inline, or through `/Properties`).
  `MetObjects` holds them beside the presences, a divided page's pieces absorb into it, and `finished` states them as
  `Interpretation::hidden_identifiers`, for the forms in `hidden_objects` only. `viewer-core`'s `Sequence` reads them:
  `only_in_a_skipped_form` makes a sequence with no `/Stm` hidden where no interpreted stream carries its identifier and
  exactly one skipped form does, and `Sequence::of` answers nothing where the recovery found an interpreted stream and a
  skipped form carries the identifier too — point 4's "two candidates still answer nothing", which reaches the element's
  text as well as its withholding.
- **Not walked.** A form no indirect reference names: §7.3.8.1 makes every stream indirect, and only a referenced form
  can be a content item's `/Stm` or be held in the visited set. And an annotation's appearance stream skipped by §8.11.3.3
  or by its own `/OC`: `appearance_skipped` states it hidden, but a form it invokes is not read, so an element naming
  that form keeps its place. This ADR's two cases are about `Do`; the appearance stream's is left, and is the same walk
  entered from `appearance_skipped`.
- **Cost, measured** (`crates/pdf-model/examples/skipped_form_cost.rs`, least of five interpretations a page, two runs each
  of this source and of its base, release). Of the corpus's 1 682 files, 199 have a structure tree and their 5 937 tagged
  pages hold 2 that skip an object whole; every other page takes the path it took before. `pdf20-utf8-test.pdf` page 1:
  0.82 / 0.55 ms before, 0.90 / 0.84 ms after. `ISO_32000-2_sponsored_EC3.pdf` page 269, whose skipped form invokes one
  more: 6.82 / 4.46 ms before, 11.64 / 8.20 ms after — about 4 ms for its walk. So the walk is **deferred like §14.9's
  element reads** (ADR 3285): a reading wanted for its marks first — page one at launch, a page on the screen — leaves it
  and sets `structure_deferred`, and the reading the structure asks for walks. `launch_path` and `turn_path` therefore
  pay nothing; a text or accessibility query on such a page pays the walk once.

**Amended (session 2893).** The appearance stream's case is built: ADR 7349 enters the same walk from both hidden
appearance routes.
