# Review 3272 — The signed-change fixes, attacked

2026-12-24. A read-only audit of rounds 3268 and 3271's written fixes (`3c8875c9c`, `140dc45f6`) from the attacker's side: a changed
signed document that reads as unchanged, and a redacted file that still holds what was covered. Worked in the worktree
`pdf-viewer-audit3272`. Nothing was built or run: every finding was followed by hand through the code, and each names the test a fix
round writes first. Until that test is red, a finding is a reading.

Findings: [findings.json](3272-the-signed-change-fixes-attacked-audit/findings.json). **11 high, 6 medium, 3 low**,
C13 to C20 from a second pass (section 6).

| id | severity | what | new with |
|---|---|---|---|
| 3272-C01 | **high** | any object of any signed file can be given new content by filing it in an object stream whose stated place is the old object's; the comparison sees no change | 3271 makes it silent (ADR 9961); the key is the base's |
| 3272-C02 | **high** | an object the signed table places wrongly is found by its header, the newest in the file, which an update may supply without listing it | the base's |
| 3272-C03 | **high** | a signed stream whose `/Length` passes the signed end takes in the update's bytes | the base's |
| 3272-C04 | **high** | an object that a signed object stream's own dictionary refers to is rewritten as material of a store, and every member reads differently | the base's |
| 3272-C05 | **high** | a timestamp's widget with `/BG` on the annotation itself paints over the page and is disregarded | the base's |
| 3272-C06 | medium | a lock on fields does not see a change to the form's `/DA`, `/Q`, `/NeedAppearances` or `/DR` font | the base's |
| 3272-C07 | medium | a signature that locks every field is called broken by the document's own archive timestamp | the base's |
| 3272-C08 | **high** | a stencil mask painted in a pattern: the pattern under the region is never asked about, and its image stays | the base's |
| 3272-C09 | **high** | a pattern chosen on the page and painted inside a form is judged at the form's place | the base's |
| 3272-C10 | **high** | a stroke that also sets the clip is asked about its pattern under the new clip, which leaves half of it out | the base's |
| 3272-C11 | low | the search for tiles answers "none" for an index past a million, and for a `/BBox` given by its other corners | the base's |
| 3272-C12 | **high** | an imported form value, or a host's, takes the signature off a signed field | the base's; ADR 9965 closed the scripts |
| 3272-C13 | **high** | an annotation drawn outside its `/Rect` (a note on a turned page, ink, a line, a markup) stays under the region | the base's |
| 3272-C14 | **high** | what the removal restated is not searched for the removed words: a list box's `/Opt`, a field's `/TU`, a section's `/T` | the base's |
| 3272-C15 | medium | a header cell's `/Short` keeps the short form of covered text | the base's; ADR 9385 names two entries |
| 3272-C16 | medium | the words of a removed FreeText box or note are not looked for elsewhere, and nothing says so | the base's |
| 3272-C17 | medium | a mesh with extra `/Decode` pairs is cut at the wrong vertices | the base's |
| 3272-C18 | medium | a store whose `/VRI` entries share one array costs the comparison their product | the base's |
| 3272-C19 | low | three test cases pass with their fix taken out | two with 3271 |
| 3272-C20 | low | eight sentences of ADRs 9949 to 9952 and 9961 that no test holds | 3268 and 3271 |

**C01 comes first.** It needs nothing of the signed file, works at level 1, and is silent because of the patch. C02 to C04 need a
signed file with a certain fault or layout, which an attacker who prepares the document can provide.

## The smallest files

- **C01.** `signed_file` with the text field `6 0 obj`, then `80 0 obj << /Type /ObjStm /N 1 /First 4 … >>` holding
  `6 0 << … /V (900) >>`, then a cross-reference stream with `/W [1 4 4]`: 6 is `(2, 80, FFFFFFFF)`, 80 is `(1, the signed offset
  of 6, 0)`, 81 is the table itself.
- **C02.** A signed file whose entry for `4 0 obj` is off, and an update with a store and an unlisted `4 0 obj`.
- **C03.** A signed content stream with a `/Length` of L, and a certificate of an added store with `endstream` at L.
- **C04.** A signed object stream with `/First 90 0 R`, and an update with a new `90 0 obj` that is also a certificate's `/Length`.
- **C05.** A timestamp field with `/Rect [0 0 612 792] /BG [1 1 1]` and no `/MK`.

## 1. The rankings that end in "disregarded"

Each line of 3271's list was attacked. The object stream is refuted by C01, the store's material by C04, the timestamp's field by
C05. The table held.

Tried without success:

- a widget of no size with an `/AP`, no `/Rect`, or a malformed one; `/Border` and `/BS` without a colour;
- a generation raised in the table alone; a member named at another generation;
- a signed appearance shared with a timestamp nobody sees; one stream shown by two widgets;
- numbers the signed page, its content, `/DR` or an action was left waiting for;
- an entry that points back at an older revision's object; tables in an odd order;
- `/AcroForm` moved; `/Annots` and `/Fields` with nulls, direct members, repeats, another order, or a new array;
- an orphan annotation newly listed (an annotation, level 3 alone); a resource named `/DSS`;
- one dictionary that is the timestamp's value and its field; `/Info`, `/Encrypt` and `/Root` in a hidden trailer;
- under a lock: two fields of one name, and a field given another parent;
- a table's entry aimed at an older table; a member unlisted before; an OCSP response with two answers.

Honest layouts: C07 is the one found refused. A store in the same update as a second signature is mixed, and an `/AcroForm` moved out
of the catalog is unclassified; both are the safe side and are not filed.

## 2. Redaction

ADR 9964's measure held where it is asked: a rotated or skewed tile, a step smaller than the box, a negative step, a clip, a pattern
in a pattern, a form's box, an alpha of 0, a soft mask, more than 64 tiles, a tile of which only the edge shows, and a cell two pages
use (the page gets its own cell and image). What fails is beside it: marks that never ask (C08), ask at the wrong place (C09) or under
the wrong clip (C10). A later mark over the tile that counts, and a hidden layer, are the cost ADR 9964 states.

In the other direction, C08 also loses samples outside the region. 3271's own N3 (an image the page draws twice) stays open there.

## 3. Values that are not text

The scripts are closed: `value`, a calculation, a commit's rewrite, a format, a late answer and the XFA bridge end in one function that
asks the field's type; `setItems` and `currentValueIndices` refuse what is no choice field; `importTextData` is not offered. A check
box's text is written as the name it has to be. `resetForm` is 3271's N2b, still open. The import and the library's `set_field` are C12.
The chosen file goes with its pathname on every route, an import's and a reset's among them.

The worker's record of what is owed was followed through a refusal, a full queue, a lost worker and a message too long. Nothing is
told late or twice.

## 4. What is not evaluated

No finding. The signing period and the delay are judged only on a timestamp somebody checked, and are "not evaluated" without a clock,
an anchor or a list. The sentence of each constraint says so; the verdict is withheld by a broken constraint and never granted by
another. The count above the sentences names the broken ones and not those left unevaluated, which stand in the list below it.

## 5. Tests that would pass without their fix

Section 6 has the signature tests. None found among the others: the tiles, the kept form, the signature under a script, the chosen
file, and the queue. One wire has no test, as the author says: that the notes hand the checked timestamp to the policy's facts.

## 6. The second pass

**Redaction, the files left over.** C13 to C17. One question was asked of each: what covered content stays without a warning, and what
outside the region is lost. C13 and C14 need no malformed file: a scanned page turned by `/Rotate` with a note on it, and a form with a
list box, are ordinary. Tried without success:

- the arithmetic of a mesh's cut, split and encoding, and a path's cut lines and margins; a `cm` between a path's operators;
- an overlay whose form leads back to removed content; `q` and `Q` left open;
- `/ActualText`, `/Alt` and `/E` on every enclosing sequence, inline or in a named list; copies of the parent tree;
- the XFA packet; annotations written in `/Annots` itself; a cleared image's `/Alternates` and stale entries; a font two pages share;
- the image codecs that cannot be cut, which are refused; the guard put round a calculator function; the split of a structure element.

Four small things are not filed: a direct value nested past 64 levels is written as null where the comment says it is refused; the list
of annotations with a payload lacks the 3D kind; a walk stops at 64 objects without saying so; a stream that cannot be compressed is
written empty.

**Signatures, `revision.rs` and its neighbours.** C18. Deleting a signed field's widget is refused by the edit itself, and no other new
way was found in `fields.rs`, `writing.rs`, `calculation.rs` or `edits.rs`.

**The tests.** The files were read whole, and the cases of ADRs 9949 to 9952, 9961 and 9962 were followed by hand with the line that
holds them taken out; the older cases were only read. C19 has the three that pass anyway, C20 the sentences with no test. For ADR
9962 each decision has a case that fails without it.

**The first pass's findings.** C01 to C05, C08 to C10 and C12 were attacked again from the code. None was refuted; `refutation` in
each entry of `findings.json` says what was tried.

## Read, and not read

- **Whole:** `pdf-signature/src/revision/{reach,form,signing,allowance,steps}.rs`, `tests/{what_a_change_was,what_a_change_costs,what_an_update_adds}.rs`, and `revision.rs` but for the
  oldest of its own tests; `pdf-transform/src/redact/{certain,tiling,shading,forms,type3,regions,verify,graphics_state,undrawn,mesh,
  paths,paths_again,overlay,marked,parent_tree,traces,deep,xfa}.rs`, `traces/split.rs`, `located/guard.rs`; `pdf-script/src/told.rs`;
  `pdf-model/src/view/{form_import,fields}.rs`, `view/scripts/{commit,calculation,edits}.rs`; ADRs 3725, 3947, 9385, 9949 to 9956 and
  9961 to 9965.
- **All but short pieces:** `redact.rs`, `redact/{painting,text,frames,images,inline,located}.rs`, `view/writing.rs`.
- **In part:** `cms.rs` (the patch, which changes only fixtures), `policy_rules.rs` and `notes.rs` (the patch and the functions round
  it), `client.rs` and the script engine (the patch).
- **Not read:** the FormCalc and XFA data changes beyond the diff.

## Fix groups

1. **G1-signatures** (C01 to C07, C18): `pdf-signature/src/revision.rs` and `revision/`, with a question to `pdf-syntax/src/document/`.
2. **G2-widget-paint** (C05's other half): `pdf-model/src/appearance.rs`.
3. **G3-redaction-patterns** (C08 to C11): `pdf-transform/src/redact/`.
4. **G4-field-values** (C12): `pdf-model/src/view/`.
5. **G5-redaction-traces** (C13 to C17): `redact/{traces,mesh}.rs` and `redact.rs`.
6. **G6-signature-tests** (C19, C20): `pdf-signature/src/revision/tests/`.

G3 and G5 share `redact.rs`, and G1 and G6 the signature tests, so each pair is one lane or one after the other; no others share a
file. C01 to C04 are one rule: an object is unchanged only where both readings take the same bytes, inside the signed
revision, from the place the table states.
