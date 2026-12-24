# Review 3284 — One reader for the signed revision

2026-12-24. A read-only audit of round 3273's patch (`edf440701`, 44 files), which answers review 3272: how a signed file's two
states are compared, what a redaction leaves, and who may write a signature field. Worked in the worktree `pdf-viewer-audit3284`.
Nothing was built or run: every finding rests on the code read, and each names the test a fix round writes first.

Findings: [findings.json](3284-one-reader-for-the-signed-revision-audit/findings.json). **5 high, 4 medium, 2 low.**

| id | severity | what | new with |
|---|---|---|---|
| 3284-C01 | **high** | what an object reads as depends on what was read before it, so the comparison finds two states alike whose page shows something else | 3273 |
| 3284-C02 | **high** | a root `/Type /Pages` without `/Kids` counts as a page here and as none in the page reader, which then scans the file: an appended, unlisted page is shown and not seen | 3273 for the rule, the base's for the hole |
| 3284-C03 | **high** | a Type 3 font whose `/CharProcs` does not parse is drawn from the last damaged header in the file, which an unlisted append replaces | the base's |
| 3284-C04 | **high** | an annotation whose layer is off, or that a flag hides, stays in the redacted file though its marks lie in the region | the base's; the new rule leaves it out |
| 3284-C05 | **high** | the pattern seen through a removed Type 3 glyph is not asked in `1 Tr`, so its image stays in the file | the base's |
| 3284-C06 | medium | streams that lie inside one another are compared at a cost that grows with the square of the file | 3273 |
| 3284-C07 | medium | the bound on what the two readers hold does not count the object streams they expand | 3273 |
| 3284-C08 | medium | a locked field goes from view with its page or its layer, and the lock reads as untouched | the base's |
| 3284-C09 | medium | a text field and a signature of one name: typing in the first writes over the second | the base's |
| 3284-C10 | low | a stroke cut in a form loses the page's default colour space | the base's |
| 3284-C11 | low | each annotation is interpreted with a font cache of its own | 3273 |

**C01 to C03 come first**, since each has a certified file read as unchanged that is not. They have one root: the comparison is as good
as its reader, and `Document::get` is neither the only door (C02, C03) nor the same door twice (C01).

## The questions of the brief

1. **One reader.** The rule of ADR 9969 is right, and comparing what is read catches the moved `/Length`, the moved parameters of an
   object stream, bytes past the signed end and misfiled entries. It holds only where one question has one answer. C01 to C03 are
   the three ways found in which it has not.
2. **The closed lists.** What a timestamp's field may state (ADR 9970) was tried entry by entry and nothing was found that shows or
   acts. The honest files of the new tests pass by reading: a store, a hidden timestamp, both under a lock on every field.
3. **The lock.** The form's defaults (ADR 9971) are asked of the right fields. What is left is the field nobody can see: C08.
4. **Cost.** C06 and C07. Nothing was found that answers "unchanged" because a counted budget of the comparison ended. The document's
   own allowance for refused decodes is not such a budget, and it does: the second route of C01.
5. **Redaction.** Settling a pattern where it is selected holds through nested forms, cells and masks. Two marks are not asked: C05, and
   the annotation nobody sees now, C04.
6. **Signature fields.** Import, reset, script text, calculation and a repeated edit after a restart meet `has_no_value` for the
   widget they write. A person's or host's value, and a script's choice of an item, meet it for the first of the name only: C09.

## Attacks tried that hold

On the signed revision:

- a file opened with a password, whose signed prefix does not open alone: not comparable;
- the update's own cross-reference or object stream shown or named by something; its members are judged each for itself;
- a timestamp whose value is also an annotation, or whose field states `/Kids`, `/Parent`, `/A`, `/AA`, `/MK` or `/BG`;
- `/ID`, `/Info`, `/Encrypt`, a generation, a freed object, a hybrid `/XRefStm`, a `/Prev` that lies, entries nobody can read;
- cycles through `/First` or `/N`, which come to null in either order, and one through `/Length`, where the container itself reads
  otherwise.

On redaction:

- a pattern selected on the page and painted two forms down, in a form drawn at two places, or in a cell: answered in the stream that
  names it, before that stream settles its shadings;
- a stencil mask, inline or not, and a stroke that sets the clip;
- tiles past a million, a `/BBox` from its far corner. The place of a very far tile is rounded as the page reader rounds it, so the two
  agree on what is shown;
- a mesh with a `/Function`, and one in a colour space its own stream's resources name;
- an object restated as null, an indirect array, a value in an `/Opt` pair, XML character references, the packets of an XFA form,
  which are searched before they are written.

## Looked wrong, and is not filed

- **A push button's `/AP` changed at level 2 counts as a field filled in.** §12.7.5.2.2 gives a push button no value, which speaks
  against it. §12.7.6.2 has the submitted value of one be "that of the AP entry", and picture fields are filled in that way. The change
  is named, so nothing is hidden.
- The packet a redaction rewrites is no longer searched by `survivors`. `pdf_model::xfa` searches it and takes `/XFA` whole where a value
  is left.

## Tests that would pass without their fix

None was found whose every assertion would. Two see less than their name says: the test of a page tree without a page knows only
`/Kids []` (C02), and the cost tests count objects and not bytes (C06). In `a_host_sets_no_signature_field` the half about the push
button held before.

## Not settled

- C01 to C05 were followed through the code and not run. The premise of C01, one document that answers twice, is the first thing to
  write.
- The figures of C06 are arithmetic and not a measurement.

## Not read

- Of `redact.rs`, the image grids and codecs and the entry-by-entry writing past the page; of `redact/`, `images`, `paths`, `deep`,
  `forms`, `overlay` and `parent_tree` whole, and `located`, `mesh`, `undrawn` and `traces` beyond the parts the patch touches.
- The ledger rows the patch changes, and the policy code that turns a judgement into a verdict.
- The C interface itself: only the function it calls to set a field.

## Fix groups, in order

No two share a file, so they can run beside each other.

| group | findings | owns |
|---|---|---|
| G1-signed-reading | C01, C02, C03, C06, C07, C08 | `crates/pdf-signature/src/revision.rs`, `src/revision/reading.rs`, `src/revision/tests/{what_reads_otherwise,what_a_change_costs,what_a_lock_covers}.rs`, `crates/pdf-syntax/src/document/{objects,object_streams}.rs`, a new ADR |
| G2-redaction | C04, C05, C10, C11 | `crates/pdf-transform/src/redact/{annotations,text,painting,selected}.rs`, `tests/{redact,redaction_walk_state}.rs`, a new ADR |
| G3-signature-fields | C09 | `crates/pdf-model/src/view/fields.rs`, `src/view/scripts/edits.rs`, `tests/signature_field_value.rs` |
