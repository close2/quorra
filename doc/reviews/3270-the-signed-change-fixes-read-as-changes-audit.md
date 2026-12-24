# Review 3270 — The signed-change fixes, read as changes

2026-12-24. A read-only audit of round 3268's written fixes (`3c8875c9c`, 43 files), which answer review 3266 and had not been
compiled in a lane. Each hunk was read first and then the functions around it, from the attacker's side and from the honest file's.
The rules a signature policy states (`policy_rules.rs` and `policy_rules/`) were read as well, though the change does not touch them.
Worked in the worktree `pdf-viewer-audit3270`. Nothing was built or run: every finding rests on the code read, and each names the
test a fix round writes first.

Findings: [findings.json](3270-the-signed-change-fixes-read-as-changes-audit/findings.json). **2 high, 7 medium, 6 low.**

| id | severity | what | new with |
|---|---|---|---|
| 3270-C01 | **high** | at `/P 1`, an unverified timestamp whose widget shows the update's own cross-reference stream draws on the page and is disregarded | the base's; ADR 9951 closed two routes of this and not the third |
| 3270-C02 | medium | an honest timestamp or store is refused where `/Annots` or `/Fields` is an array object of its own, or where a second signature came between | 3268 for the array and the store, the base's for the rest |
| 3270-C03 | low | a verified timestamp with a visible seal is unclassified at every level, though ADR 9951 says it is still disregarded | the base's; the sentence is 3268's |
| 3270-C04 | medium | a locked field's appearance stream can be replaced and the lock reads as untouched, where a page shows a widget the form does not name back | the base's; ADR 9952 admits it |
| 3270-C05 | **high** | a redaction keeps the covered drawing of a tiling cell where the painted area only touches a second tile; no refusal, no warning | the base's (ADR 3946) |
| 3270-C06 | medium | a shading kept whole for a cell holds what the page's own draw lost, and nothing says so | 3268 for the cell |
| 3270-C07 | medium | what a refused queued run carried does not reach the triggers already queued behind it | ADR 9953 claims it; the loss is the base's |
| 3270-C08 | medium | a worker started after a loss runs the library over the person's own values | the base's |
| 3270-C09 | low | folding a layer's later switch into its earlier one gives another result in a radio-button group | 3268 (ADR 9954) |
| 3270-C10 | medium | the signing period and the timestamp delay are judged on a timestamp nobody checked | the base's |
| 3270-C11 | medium | a second signing-certificate rule is judged by the path found for the first one's trust points | the base's |
| 3270-C12 | low | the rule that the signature carry its whole path is met by the policy document's own certificates | the base's |
| 3270-C13 | low | a malformed unsigned policy store makes the signed identifier unreadable | the base's |
| 3270-C14 | low | the prohibition of signer attributes is met where the attributes were read only in part | the base's |
| 3270-C15 | low | of two answers about a certificate in one response, the first decides and not the newer | the base's |

**C01 and C05 come first.** The base has both, so the patch makes neither worse. C01 hides a changed page from the person reading it;
C05 leaves in the file what a person asked to have removed.

## The questions, answered

1. **Doubt 1: a `/K` or a vendor's key that names an annotation.** Table 257 lets level 3 permit "annotation creation, deletion, and
   modification" and says "other changes shall invalidate the signature". An object that is an annotation and also something else has
   changed as both, so the rule is right. The list of standard entries that only name an annotation was checked and none is missing.
   For a vendor's key the standard says nothing, and refusing is the side that hides no change. How many honest files it costs, only
   the census the author owes can say.
2. **Doubt 2: a timestamp whose widget has an `/MK`.** Table 257 disregards updates "which include only the data necessary to add"
   a timestamp, and §12.8.5.2 says that one "normally would not have any visual appearance". A border or a colour is not necessary.
   The refusal is sound.
3. **Doubt 3: what a timestamp shows and does.** The refusal of `/A` and `/AA` follows from the same words. The third part, the lock
   (§12.8.2.4), is C04. The rule has one hole, C01, and it refuses more than its ADR says, C03 and C02.
4. **The timestamp called PKCS#1, and the policy identifier.** ADR 9955 holds from both sides: a token is read as one whatever
   `/SubFilter` says, and an unsigned identifier no longer speaks for the signer. The commitment type, the signing time and the signer
   attributes are each filtered to the signed set. What is left is the store, C13, and the signature timestamp, C10, which is unsigned
   by its nature and has to be verified before it counts.
5. **Scripts.** An effect can be lost to a queued trigger (C07) and applied over a newer value (C08). Nothing was found that is
   applied after a stop, and the two sides read each wire message alike.
6. **Doubt 4: 3 MiB of text in one field.** No clause bounds a `/V`. The refusal names the bytes, which is what principle 3 asks of
   a budget. It is a defect only through C07.
7. **Doubt 5: the original shading a kept cell names.** The part under the region can be read from the file wherever the cell shows
   another part of the shading. §12.5.6.23 asks that a processor "remove all traces of the specified content". Images and forms left
   in the same way are at least named in a warning, and shadings are not: C06.
8. **Parser, XFA data, file writing, FormCalc.** No finding. The `eval.rs` change is a comment, and it is right.
9. **Is the draft's `revocation.rs` note a rule judged met unchecked?** Half of it. The first of two answers decides, against
   ETSI EN 319 102-1 clause 5.2.6.4 step 4, and a policy's revocation rule can be met by it: C15. For a critical extension in a
   response nothing held here says what a reader does; RFC 5280 speaks of certificates and lists. That half stays open.

## Tests that would pass without their fix

None was found. The tests of scripts, redaction, parsing, XFA data and signatures were read against the hunk each covers, and each
new assertion needs it. `a_timestamp_field_that_shows_or_does_something_is_not_disregarded` accepts "refused" and "not classified"
alike, so it would not notice C03.

## Looked wrong, and holds

- The padding around `stream` with a comment in it, and a `/Length` that is direct, indirect, wrong or cannot be resolved.
- A replaced file's mode, group and rename: the staged file is private to its owner until it has its final mode.
- An XFA picture tried before the descent, and the group flag of the last step.
- A script's budgets: an exceeded run leaves nothing half made, and the engine's bound on edits is below the wire's.
- An object met at another generation, the parts of a structure tree, and the reach of `/Names`, `/CO` and `/Data`.
- `is_a_pkcs1_value` for a document timestamp, and `PadesDeparture`, which reads both attribute sets on purpose.
- The canonical XML writer, the durations, attribute certificates, SAML assertions and attribute values: what is not decided is said
  as not evaluated in each.
- The caution period counted from the instant validated at where no timestamp is there. It is a documented choice.

## Not settled

- ADR 9952 cites "Audit 3266 finding C08" for the lock. Review 3266's C08 is about `/T` in other actions and no finding of it is this
  one. A new ADR should name the right source.
- ETSI TS 119 172-2, TS 119 172-3 and TR 102 272 are not in the tree. C11 and C12 rest on what the reader itself states of them.
- C01, C05 and C10 were followed through the code and not run. Their tests are the first thing to write.

## Not read

- In `pdf-script-worker`, `form_wire.rs`; in `pdf-script`, the engine's modules the patch leaves alone.
- The ledger's notes, beyond the rows the patch changes.

## Fix groups, in order

No two share a file, so they can run beside each other.

| group | findings | owns |
|---|---|---|
| G1-signatures | C01, C04, C02, C03 | `crates/pdf-signature/src/revision.rs`, `src/revision/{reach,form,signing}.rs`, `src/revision/tests/what_a_change_was.rs`, a new ADR |
| G3-redaction | C05, C06 | `crates/pdf-transform/src/redact.rs`, `src/redact/{tiling,undrawn}.rs`, `tests/redaction_walk_state.rs`, a new ADR |
| G2-scripts | C07, C08, C09 | `crates/pdf-script-worker/src/client.rs`, `tests/end_to_end.rs`; `crates/pdf-script/src/engine/mod.rs`, `tests/members.rs` |
| G4-policy | C10, C11, C12, C13, C14 | `crates/pdf-signature/src/policy.rs`, `src/policy_rules.rs`, `src/policy_rules/{ts_119_172_3,certification_path}.rs` and their tests, `crates/viewer-core/src/notes.rs`, a new ADR |
| G5-revocation | C15 | `crates/pdf-signature/src/revocation.rs` and its tests |
