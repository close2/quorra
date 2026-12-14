# 7286 — What a skipped form would have held: the argument decided, the construction narrowed

Session 2885. Status: **deferred**: the argument ADR 7262 asked for is decided here (build), and the construction is
narrowed so that nothing `pdf-archive` reads changes; it is not built in this session. Supersedes ADR 7262's construction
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
