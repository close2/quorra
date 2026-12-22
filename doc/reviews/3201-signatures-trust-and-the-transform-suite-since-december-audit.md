# Review 3201 — signatures, certificates and the transform suite, audited as written since December

2026-12-22. A read-only audit of `pdf-signature`, `pdf-pki`, the signature half of `viewer-core`'s
notes, `pdf-transform` outside its converter, and the `quorra-transform` command line. It audits
`d836292e2` and was worked in the worktree `pdf-viewer-audit3201`. Nothing was built or run: every
finding is evidence from reading the code and the standards, none has been reproduced, and each
names the failing test a fix round writes first.

Findings: [`3201-signatures-trust-and-the-transform-suite-since-december-audit/findings.json`](3201-signatures-trust-and-the-transform-suite-since-december-audit/findings.json),
`3201-T01` to `T31`: **31 findings: 8 high, 11 medium, 12 low.**

## The questions, and the short answers

- **Can a signature, chain, timestamp or revocation answer read better than the file supports?**
  Yes, in three ways. An update can state for itself what kind of change it is (T01, T02) or leave
  a locked field's change unseen (T04). It can take the certification off by rewriting the
  signature's dictionary or its own cross-reference section (T07, T08). A later revocation of an
  authority hides an earlier one of the signer (T12).
- **Can a redaction leave what it was asked to remove, or take what it was not?** Both. A curve
  after `h` stays under a reported redaction (T20), and text kept on the page moves or loses its
  font where the text state crossed a `q` or a form (T15). The check of the written file cannot
  catch either, because it is the same walk.
- **Do merge, split, reorder or optimise lose or cross-wire anything unsaid?** Split, reorder and
  optimise: nothing found. Merge gives a later source an earlier one's defaults (T23) and misses an
  indirect destination string (T24). Attaching a file rewrites a cut name tree (T25).
- **Can an operation write over its input, or leave half an output?** No case was found.

## What the high findings share

T01, T02, T07 and T08 ask the bytes under suspicion what they are. The signed revision is in hand
in each case and answers the same question. A fix that reads it there closes all four, and the
order below puts them first.

T15 and T20 are the redaction's walk and the interpreter disagreeing on state that §8.4.2 and Table
58 define. The placed-code count that calibrates the walk compares how many codes were shown, not
where, so neither shows in it. A test that draws the page before and after with the interpreter
and compares the pixels outside the region would find both, and T17, T19, T22, T29 and T30.

## Fix groups, in order

Round 3197 changes `revision.rs`, `redact/` and the tree readers, so A, D and E follow it. Beyond
that no two groups own the same file and they can run beside each other.

| order | group | findings | owns |
|---|---|---|---|
| 1 | B, which dictionary was signed | T07, T08, T10 | `pdf-signature/src/signature.rs`, `viewer-core/src/notes.rs` |
| 2 | A, what an update changed | T01 to T06 | `pdf-signature/src/revision.rs` |
| 3 | C, one answer per certificate | T09, T12, T13, T14 | `pdf-signature/src/{trust,revocation,verdict}.rs`, `verdict/applicability.rs` |
| 4 | D, the redaction walk's state | T11, T15 to T22, T29 to T31 | `pdf-transform/src/redact.rs`, `redact/*` |
| 5 | E, merge's first-stated values | T23, T24 | `pdf-transform/src/merge.rs` |
| 6 | F, attachments and rotation | T25, T26 | `pdf-model/src/attachment/filing.rs`, `pdf-transform/src/{attachments,pages}.rs` |
| 7 | G, the command line's files | T27, T28 | `pdf-transform/src/executor.rs`, `quorra-transform`'s `files.rs` |

D is the largest. T15, T17 and T20 are its first half.

## What was found to hold

- **Certificates and times.** The latest-issued rule, partitioned reasons, the scope and indirect
  forms of a list, and freshness; a timestamp's imprint and coverage; the algorithm-suite tables;
  the security store's bounds and its matching by signature; the byte range's own binding.
- **Redaction.** The output is a whole rewrite, so no earlier revision survives in it. A refusal
  writes nothing by default. The output is built in memory and read back before the sink opens.
  Annotations, pop-ups, field values, XFA, scripts, structure descriptions, masks, alternates,
  metadata, thumbnails, private data and mesh data are handled.
- **Merge, split and pages.** A signature loses its value with a warning. Labels, output intents,
  outlines, role and class maps, identifier collisions, table headers and structure references are
  carried or named. Split discards a piece that failed.
- **Optimise** refuses a recovered structure and says when it removes the security store.
- **Update** reads its result back and names what it declined, and says freed bytes stay.
- **The command line.** Outputs are staged, synced and renamed, and taken back on a failure. An
  input is recognised by inode and replaced only on `--replace-input`; a name the document chose
  never replaces a file.

## What was read, and what was not

Read whole: `pdf-signature`'s `verdict.rs` and `verdict/`, `trust.rs`, `revocation.rs`,
`timestamp.rs` and `store_update.rs`; `revision.rs` 1 to 2655 and `signature.rs` 1 to 4558; the
changes since 2026-12-04 to `pdf-pki` and `pdf-signature`; `notes.rs` 2690 to 3590. In
`pdf-transform`: `redact.rs` and `redact/`, `merge.rs`, `merge/appearances.rs`, `split.rs`,
`optimize.rs`, `optimize_images.rs`, `structure.rs` with `hierarchy`, `write`, `reconcile` and
`keys`, `pages.rs`, `page_tree.rs` 1 to 1000, `form_subset.rs`, `update.rs`, `update/structure.rs`,
`update/referrers.rs`, `signatures.rs`, `information.rs`, `attachments.rs`, `lib.rs`, `confined.rs`
and `executor.rs`. The command line's four files and its worker.

Not read: `revocation/wanted.rs`, `ess.rs`, the parts of `pdf-pki` unchanged since 2026-12-04,
`structure/report.rs`, `structure/wrapper.rs`, `range.rs`, `pattern.rs`, `images.rs`, `render.rs`,
`tool.rs`, `page_tree.rs` from 1001, and the bodies of the tests in the files above.

RFC 5280, 6960 and 3161 are not held in the tree. T09, T13 and T14 rest on them from memory, say so,
and are filed low. T05 leaves open how `pdf-syntax` opens a file whose last trailer adds `/Encrypt`.

Not filed again: round 3197's items, and the findings of 2319, 2324, 2335, 2387, 2391, 2397, 2468,
2472, 2499, 2500, 3185, 3186 and 3194 that stand near these.

## The findings

### High (8)

#### `3201-T01` A redefined object is ranked by the /Type the update itself gives it

classify_one asks the update's own copy of a redefined object what kind of object it is. An update that redefines a page's content stream and writes /Type /DocTimeStamp in its dictionary is ranked Kind::ValidationMaterial, which is disregarded, so the change passes at /P 1. /Type /Sig passes it as signing at /P 2 and /P 3, and /Type /Annot as an annotation change at /P 3. A redefined content stream named in a new /DSS /Certs, and a redefined page given /FT /Sig and a /V naming a document timestamp, are disregarded the same way.

- **Where**: crates/pdf-signature/src/revision.rs:1634-1648 and 1676 (classify_one), 1736-1761 (timestamp_fields), 1840 (validation_material), 2485 (is_annotation)
- **Source**: ISO 32000-2 §12.8.2.2, Table 257, /P: "1 No changes to the document shall be permitted; any change to the document shall invalidate the signature." The exception is for updates "which include only the data necessary to add DSS's" and document timestamps; a page's content is neither.
- **Fails first**: A one-page file certified at /P 1, then one update redefining the page's content stream with /Type /DocTimeStamp added and other marks. Assert against(Modification::None) is NotPermitted. Today it answers that nothing outside the permission changed.
- **Change**: Rank a redefined object by what the signed revision had under that number; let the update's own /Type decide only for objects the update adds.
- **Group**: A-what-an-update-changed

#### `3201-T02` A redefined object becomes an appearance because a filled field's /AP names it

Objects a filled field's or an annotation's /AP names are raised to an appearance of the permitted kind even where they existed in the signed revision and were redefined. Filling one text field with /AP /N naming the page's content-stream object, and redefining that stream, ranks the page's new content as part of the filling at /P 2. A page called instantiated whose /Contents names a redefined existing stream passes the same way.

- **Where**: crates/pdf-signature/src/revision.rs:1409-1436 (appearances raised), 1449-1461 (instantiated pages)
- **Source**: ISO 32000-2 §12.8.2.2, Table 257, /P: "2 Permitted changes shall be filling in forms, instantiating page templates, and signing; other changes shall invalidate the signature."
- **Fails first**: A file certified at /P 2 with one text field. The update sets the field's /V, points its /AP /N at the page's content-stream object, and redefines that object. Assert against(Modification::FormFilling) is NotPermitted.
- **Change**: Raise only objects the update adds, or ones the signed revision already reached solely as that same field's or annotation's appearance.
- **Group**: A-what-an-update-changed

#### `3201-T04` FieldMDP does not see a locked field's indirect value, its indirect appearance dictionary, or its removal

The subjects FieldMDP compares are the field dictionaries and the direct references one level into /AP. A locked field whose /V is an indirect object, whose /AP or state subdictionary is an indirect object, or which the update dropped from /Fields, changes without any subject being touched, so the change is Excluded and the recipient's signature stays valid.

- **Where**: crates/pdf-signature/src/revision.rs:1186-1224 (against_field_mdp), 2004-2012 (walk_field_subjects), 2244-2264 (appearances)
- **Source**: ISO 32000-2 §12.8.2.4: the author can specify that after a recipient has signed "any modifications to specific form fields" invalidate that recipient's signature.
- **Fails first**: A field Total with /V 9 0 R and a signature whose FieldMDP is /Action /Include /Fields [(Total)]; the update redefines only object 9. Assert the ranking names Total. Two more: /AP 10 0 R with object 10 redefined, and /Fields without Total.
- **Change**: Record as a field's subjects every object reachable from its /V, /DV and /AP dictionaries in either revision, and compare the two field lists by name.
- **Group**: A-what-an-update-changed

#### `3201-T07` An update that rewrites the signature dictionary takes the certification off and the answer is Valid

The signature in the signed revision is found by comparing every member of Signature with the one read from the current file. An update that redefines the signature dictionary with the same /ByteRange and /Contents but without /Reference makes that comparison fail, so the signed revision's level, lock and usage rights are not found, and the current file states none. later() then has nothing to answer and the verdict is Valid on a /P 1 document with any changes at all. FieldMDP is read from the current file only. The name, reason and time shown are the update's as well.

- **Where**: crates/pdf-signature/src/signature.rs:144 (derived equality), 3744 (field_lock_of), 3912 (field_mdp_of), 3953 (certification), 4161 (usage_rights_of); crates/viewer-core/src/notes.rs:2871, 2885-2903
- **Source**: ISO 32000-2 §12.8.2.2, Table 257, /P: "1 No changes to the document shall be permitted; any change to the document shall invalidate the signature." §12.8.1: what the signature covers is the byte range, and the dictionary the signer wrote lies in it; an update's copy does not.
- **Fails first**: A file certified at /P 1; the update redefines the signature dictionary without /Reference and redefines the page's content stream. Assert the verdict is not Valid and that the note names the certification.
- **Change**: Find the signature in the signed revision by /ByteRange and /Contents, and read its transforms, name, reason and time from there. Say it where the two dictionaries differ.
- **Group**: B-which-dictionary-was-signed

#### `3201-T08` Where the revisions cannot be compared, the transforms are read from the current file, and dropping them answers Valid

When Comparison::of fails, because the current file was recovered by a scan or its /Prev chain is cut, the level, lock and FieldMDP come from the current file. An update that breaks its own cross-reference section and also drops /Perms and /Reference leaves no transform, so later() answers nothing. The byte-range binding asks about coverage, not recovery, so the verdict is Valid.

- **Where**: crates/viewer-core/src/notes.rs:2902, 2911, 2979-2990; crates/pdf-signature/src/verdict/binding.rs (Binding::of_range)
- **Source**: ISO 32000-2 §12.8.2.2, Table 257, /P: "1 No changes to the document shall be permitted; any change to the document shall invalidate the signature." The signature's own revision states the permission and can be read alone.
- **Fails first**: A file certified at /P 1; an update that redefines the catalog without /Perms, the signature dictionary without /Reference and the page's content, ending in a startxref that names no cross-reference section. Assert the verdict is not Valid.
- **Change**: Read the transforms from the signed prefix whether or not the comparison succeeds, and answer NotCompared wherever bytes follow the signed range and the comparison failed.
- **Group**: B-which-dictionary-was-signed

#### `3201-T12` A certification authority revoked later hides that the signer's own certificate was revoked before the signature

The path is walked from the anchor down and its revocation answers are folded with worst, which keeps the earlier answer unless the next ranks strictly higher. An authority's revocation is therefore kept over the end certificate's own. Where the authority's is dated after the proven signature time, the verdict judges that date alone and passes, though the signer's certificate was revoked before that time. An end certificate on hold or unknown is hidden the same way. reliable() repeats it for a timestamping authority.

- **Where**: crates/pdf-signature/src/revocation.rs:2145-2157 (worst); crates/pdf-signature/src/trust.rs:1530-1581; crates/pdf-signature/src/verdict.rs:702-729; crates/pdf-signature/src/verdict/applicability.rs:748-766 (reliable)
- **Source**: ETSI EN 319 102-1 clause 5.5.4 step 4) a), as verdict.rs cites it: a revocation is set aside only where it took effect after the proven existence, which has to be asked of each revoked certificate. ISO 32000-2 §12.8.4 supplies the material for each certificate of the chain.
- **Fails first**: Proven timestamp T; end certificate revoked at T minus one day, intermediate at T plus one day. Assert the verdict is not Valid. A second case with the end certificate on hold.
- **Change**: Judge each certificate's answer against the time first, then compose the judgements.
- **Group**: C-one-answer-per-certificate

#### `3201-T15` q, Q and Do do not save and restore the text state in the redaction's walk

The walk saves the transform and the graphics record at q and puts them back at Q, and leaves the font, size, codes, character and word spacing, scaling and rendering mode as the inner text set them. A form drawn by Do leaks its text state in the same way; only a mask group restores it. After such a pair the adjustment written for removed codes is computed from the wrong size, so the text that stays moves. The refusal for character spacing is missed. A font the page still uses outside the region is counted under another font's name, and fonts_only_the_region_used then strips its program, encoding and ToUnicode. The check of the written file runs the same walk and agrees. ADR 3963 states that the text state is saved.

- **Where**: crates/pdf-transform/src/redact.rs:2975-2986 (q and Q); crates/pdf-transform/src/redact/frames.rs:297-299
- **Source**: ISO 32000-2 §8.4.2: "The Q operator shall restore the entire graphics state to its former value". §9.1: "A subset of the graphics state parameters pertain to text". §8.10.1, of a form: "Restores the saved graphics state, as if by invoking the Q operator".
- **Fails first**: /F1 12 Tf q BT /F2 24 Tf (x) Tj ET Q BT 72 700 Td (AB) Tj ET, region over A. Assert B stands where it stood and that F1 keeps its font program. A second case with the inner text in a form.
- **Change**: Hold the text state in the record q pushes and in every frame a form opens.
- **Group**: D-the-redaction-walk-s-state

#### `3201-T20` A segment appended after h is not walked from the closed subpath's start, so a curve stays under a reported redaction

close ends the subpath and forgets the current point. A c, v or y that follows is dropped by the walk without marking the path as unread, and an l starts at its own end point. The interpreter draws both from the closed subpath's start. A region over such a curve alone finds nothing, the curve stays in the output, and the check of the written file runs the same walk and passes. Where the region meets the rest of the path, the curve is removed everywhere, unsaid.

- **Where**: crates/pdf-transform/src/redact.rs:2053-2065 (curve, rectangle), 2086-2092 (close); the interpreter: crates/pdf-model/src/content/run/graphics.rs (ClosePath)
- **Source**: ISO 32000-2 §8.5.2.1, Table 58, h: "Appending another segment to the current path shall begin a new subpath, even if the new segment begins at the endpoint reached by the h operation." ISO 32000-2 §12.5.6.23: the second phase "requires the PDF processor to remove all content identified by the redaction annotation, as well as the annotation itself", and processors "shall remove all traces of the specified content".
- **Fails first**: 0 0 m 10 0 l 10 10 l h 0 500 500 500 500 0 c f, region over the curve and clear of the triangle. Assert the output paints nothing in the region. Also with re before the curve, and with l.
- **Change**: Keep the subpath's start as the current point after h and re, and begin the next subpath there, as the interpreter does.
- **Group**: D-the-redaction-walk-s-state

### Medium (11)

#### `3201-T03` A removed signature, or an added unsigned signature field, is ranked as signing

Kind::Signing is given to every changed signature dictionary or signature field whatever happened to it. An update that deletes an earlier signature's value, or adds an empty signature field with an appearance of its own, is permitted at /P 2, and the note words it as a signature applied.

- **Where**: crates/pdf-signature/src/revision.rs:1643-1647, 1661-1665, 1699-1700, 2439-2458
- **Source**: ISO 32000-2 §12.8.2.2, Table 257, /P: "2 Permitted changes shall be filling in forms, instantiating page templates, and signing; other changes shall invalidate the signature." Removing a signature is not signing, and neither is drawing an unsigned field.
- **Fails first**: A file certified at /P 2 holding a second, approval signature; the update removes the approval field's /V. Assert NotPermitted. A second case: an update adding a signature field with no /V and an /AP that paints.
- **Change**: Give Kind::Signing only where the current revision holds a signature value the signed revision did not, and give a removal or an unsigned field a kind of its own.
- **Group**: A-what-an-update-changed

#### `3201-T10` A signature held by a kid that inherits /FT is never listed

The collector asks for /FT /Sig on the dictionary that holds /V. A terminal signature field that inherits /FT from its parent is passed over, so the document reads as having one signature fewer and nothing is verified or said.

- **Where**: crates/pdf-signature/src/signature.rs:3457-3465 (collect)
- **Source**: ISO 32000-2 §12.7.4.1, Table 226, /FT: "Required for terminal fields; inheritable".
- **Fails first**: A parent field << /FT /Sig /T (s) /Kids [5 0 R] >> with 5 0 R << /Parent /T (a) /V 6 0 R >>. Assert signatures() returns one.
- **Change**: Resolve /FT up the parent chain as the form's other readers do.
- **Group**: B-which-dictionary-was-signed

#### `3201-T11` A redacted image, form or page keeps its associated files, unsaid

The lists of entries a redaction drops from a page, a form and an image name /PieceInfo, /LastModified, /Thumb, /Metadata, /OPI and /PtData. None names /AF, and /AF is read nowhere in the redaction. An image whose associated file is its source picture, or a chart whose associated file is its data, keeps that file in the output after its marks are removed, and the report does not say so. The same holds of /AF on a page, a structure element and a marked-content property list.

- **Where**: crates/pdf-transform/src/redact.rs:312-329 (STALE_PAGE_ENTRIES, STALE_FORM_ENTRIES, STALE_IMAGE_ENTRIES)
- **Source**: ISO 32000-2 §12.5.6.23: the second phase "requires the PDF processor to remove all content identified by the redaction annotation, as well as the annotation itself", and processors "shall remove all traces of the specified content". §14.13.1: "Associated files provide a means to associate content in other formats with objects of a PDF file". Finding 2324-D12 is about annotation payloads and does not cover this.
- **Fails first**: An image XObject with /AF [7 0 R], a file specification embedding the bytes SECRET; region over the whole image. Assert the output does not hold the embedded file, or that the page is refused or warned by name.
- **Change**: Drop /AF from an image or form the region meets and warn naming the file; for a page or a structure element the region meets only in part, warn naming the file kept.
- **Group**: D-the-redaction-walk-s-state

#### `3201-T16` A redaction annotation whose region cannot be read is removed and its content stays

redactions skips a /Redact whose /Rect or /QuadPoints it cannot read. Where the page also has a readable one, every /Redact is stripped from the page, the unread one included, and its content stays with nothing said. Where it is the page's only one, the page is written as though it asked for nothing.

- **Where**: crates/pdf-transform/src/redact.rs:1459-1462 (redactions), 6109-6124 (surviving_annotations); crates/pdf-transform/src/redact/traces.rs (redactions)
- **Source**: ISO 32000-2 §12.5.6.23: the second phase "requires the PDF processor to remove all content identified by the redaction annotation, as well as the annotation itself", and processors "shall remove all traces of the specified content".
- **Fails first**: A page with two /Redact annotations, one good and one with /QuadPoints of seven numbers and no usable /Rect. Assert the run is refused naming the page and the annotation.
- **Change**: Refuse the page by name for a region that cannot be read, as for any other content the redaction cannot take.
- **Group**: D-the-redaction-walk-s-state

#### `3201-T17` The /Font entry of a graphics state dictionary is ignored by the walk

gs is read for alpha, soft mask, width and overprint. Its /Font entry sets the font and size as Tf does, and the walk keeps the earlier ones. The wrong advances and the font wrongly held unused follow as in T15.

- **Where**: crates/pdf-transform/src/redact/graphics_state.rs:89-140
- **Source**: ISO 32000-2 §8.4.5, Table 57, /Font: "These two objects correspond to the operands of the Tf operator".
- **Fails first**: /G1 gs BT 72 700 Td (AB) Tj ET with /G1 << /Font [8 0 R 24] >>, region over A. Assert B stands where it stood.
- **Change**: Set the walk's font and size from the entry by the route Tf takes, keyed by the object.
- **Group**: D-the-redaction-walk-s-state

#### `3201-T19` A filled path whose lobes cancel in signed area is removed whole

encloses_area sums the signed area of a subpath and treats zero as a path that paints nothing. A figure of eight has signed area zero and paints both lobes. Where the region touches one lobe, the other goes too, unsaid, and its structure element may be pruned as wholly taken.

- **Where**: crates/pdf-transform/src/redact/paths.rs:206, 214, 578-582 (encloses_area)
- **Source**: ISO 32000-2 §8.5.3.3.2: the nonzero winding rule paints a point whose winding number is not zero, whatever the total area. §12.5.6.23 identifies only the content in the region.
- **Fails first**: 0 0 m 100 100 l 100 0 l 0 100 l h f, region over one corner of one lobe. Assert the other lobe is still painted.
- **Change**: Ask whether the ring is degenerate, all its points on one line, rather than whether its area is zero.
- **Group**: D-the-redaction-walk-s-state

#### `3201-T21` A tiling pattern past its sixty-fifth tile is neither read nor refused

tiles_meeting returns the first 65 tiles, and enter_tiling_cell keeps those under the region. Where the region lies past them the list is empty, which reads as no tile under the region: the cell is not walked and the page is not refused. The findings 2324-D01, 2387-Y16 and 2500-W05 are other defects of the same code.

- **Where**: crates/pdf-transform/src/redact/tiling.rs:99-109 (enter_tiling_cell), 290-341 (tiles_meeting)
- **Source**: ISO 32000-2 §12.5.6.23: the second phase "requires the PDF processor to remove all content identified by the redaction annotation, as well as the annotation itself", and processors "shall remove all traces of the specified content".
- **Fails first**: A 10 by 10 cell holding text fills a 612 by 792 page; region at the corner the last tiles reach. Assert the same refusal as with the region at the first corner.
- **Change**: Enumerate tiles over the region's box rather than the painted area's, and refuse where the count is still past the bound.
- **Group**: D-the-redaction-walk-s-state

#### `3201-T22` A split soft mask's copy is restated from the graphics state its own content set

gs stores the state it named before the mask's group is walked, and a gs inside the group replaces that value for good. name_copy then writes the copy of the outer state from the inner one, so the written RedactMask state holds no /SMask. What the mask hid outside the region is painted, unsaid.

- **Where**: crates/pdf-transform/src/redact/graphics_state.rs:82; crates/pdf-transform/src/redact/forms.rs:189-197 (name_copy); crates/pdf-transform/src/redact.rs:5264 (mask_state)
- **Source**: ISO 32000-2 §11.6.5.1: the soft mask dictionary in force governs every object painted under it; §12.5.6.23 identifies only the content in the region.
- **Fails first**: A state /G1 with an /SMask whose group runs /G2 gs, set twice under different transforms, the region meeting one. Assert the written state still holds an /SMask.
- **Change**: Save and restore current_state with the frame that enters the group.
- **Group**: D-the-redaction-walk-s-state

#### `3201-T23` Merge's first-stated defaults reach later sources that state nothing

For the optional-content configuration, the form's /Q and /DA and the catalog's /URI, the first source to state a value wins, and a warning is given only where a later source states a different one. A source that states nothing had the standard's default and now has another file's value. A first source whose /D says /Intent /Design leaves a second source's hidden /View layers without effect, so they show. /Base makes a second file's relative links resolve elsewhere. /Lang is 2335-J11 and 2505-P12 and is not filed again.

- **Where**: crates/pdf-transform/src/merge.rs:341-348 (FIRST_WINS), 2764-2783 (read_layers), 2852-2871 (keep_first), 3112-3124 (read_form), 3497-3538 (carry_first_wins)
- **Source**: ISO 32000-2 §8.11.2.3: "If there is no match, the group shall have no effect on visibility." §12.6.4.8, /Base: "The base URI that shall be used in resolving relative URI references".
- **Fails first**: Source 1 with /D << /Intent /Design >>, source 2 with one group in /OFF. Assert the group is hidden in the merged file or that a warning names it.
- **Change**: Treat an absent value as the entry's default when comparing, and warn as for a stated difference; write /Q and /DA onto the later source's fields where they inherited nothing.
- **Group**: E-merge-first-wins

#### `3201-T25` Attaching or removing a file rewrites a cut name tree as though it were whole

Tree::read takes the pairs of the /EmbeddedFiles tree through name_entries, which stops at a count or a key-byte bound, and drops the fact that it stopped. attach and remove then write the whole tree from those pairs. Every attachment past the bound is gone from the output, unsaid. ADRs 5689 and 5957 fixed this in the structure update, merge and split only. The viewer's own attach goes through the same reader.

- **Where**: crates/pdf-model/src/attachment/filing.rs:401-436 (Tree::read); crates/pdf-transform/src/attachments.rs:620-646 (attach), 716-775 (remove)
- **Source**: ISO 32000-2 §7.9.6 defines the tree by all its leaves; §7.5.6 adds to a document and does not withdraw what it held.
- **Fails first**: A tree of 1 025 keys all naming one 64 KiB string, the last holding a file. Add one attachment. Assert the run is refused naming the bound, or that the last file is still listed.
- **Change**: Read with name_entries_within and refuse the edit on a cut.
- **Group**: F-attachments-and-rotation

#### `3201-T29` A shading painted in and outside the region from one stream is destroyed for both

A destroyed shading or pattern is replaced by name in the stream that painted it. Where that stream paints the same name again outside the region, under another transform, the second draw gets the replacement, and the holes land on a mark no annotation identified. drawn_unasked records just such a draw, and only override_fallen_back asks it, for a form that fell back to the page's resources. ADR 4038 states the harm and the rule for that case, and the module's own text says a placement elsewhere draws what the producer wrote. Where the entry is an indirect object nothing is recorded at all.

- **Where**: crates/pdf-transform/src/redact/located.rs:228-257 (request), 268-335 (drawn_unasked, override_fallen_back); crates/pdf-transform/src/redact/shading.rs:77; crates/pdf-transform/src/redact/painting.rs:195, 198; crates/pdf-transform/src/redact/text.rs:107, 112
- **Source**: ISO 32000-2 §12.5.6.23 identifies the content in the region. ADR 1363 (the module's rule) and ADR 4038.
- **Fails first**: q /Sh1 sh Q q 1 0 0 1 300 0 cm /Sh1 sh Q with a mesh shading, under its own clip each time, region over the first. Assert the second placement paints as the producer wrote it.
- **Change**: Where an entry has an unasked draw in the same stream, add the replacement under a new name and edit the operand of the draws in the region.
- **Group**: D-the-redaction-walk-s-state

### Low (12)

#### `3201-T05` A later trailer's /Encrypt, /ID and /Info are never compared

compare reads the two trailers for /Root alone. An update whose only change is a trailer that adds /Encrypt, points /Info at another object or changes /ID leaves nothing to rank, so nothing is said. How pdf-syntax reads a document whose last trailer adds /Encrypt was not followed to its end; the finding is the missing comparison, and /Info is the case that shows it.

- **Where**: crates/pdf-signature/src/revision.rs:1272-1278 (compare)
- **Source**: ISO 32000-2 §7.5.6: "The added trailer shall contain all the entries except the Prev entry (if present) from the previous trailer, whether modified or not." A modified trailer entry is therefore a change the update made. ISO 32000-2 §12.8.2.2, Table 257, /P: "1 No changes to the document shall be permitted; any change to the document shall invalidate the signature."
- **Fails first**: A file certified at /P 1 whose signed body already holds two information dictionaries; the update appends only a cross-reference section and a trailer naming the second as /Info. Assert NotPermitted.
- **Change**: Compare /Info, /ID and /Encrypt beside /Root and rank a difference as an unclassified change.
- **Group**: A-what-an-update-changed

#### `3201-T06` A page reorder passes beside a template instantiation

extended_by_instantiation checks that the signed /Kids are all still present and does not check their order or a kid named twice. An update that instantiates one template and also reverses the pages passes at /P 2.

- **Where**: crates/pdf-signature/src/revision.rs:2194-2201 (extended_by_instantiation)
- **Source**: ISO 32000-2 §12.8.2.2, Table 257, /P: "2 Permitted changes shall be filling in forms, instantiating page templates, and signing; other changes shall invalidate the signature."
- **Fails first**: A three-page file certified at /P 2 with one named template; the update instantiates it and writes /Kids with the signed pages in reverse order. Assert NotPermitted.
- **Change**: Require the signed kids to be an ordered subsequence of the new array, each once.
- **Group**: A-what-an-update-changed

#### `3201-T09` A signer's certificate whose extended key usage names only other purposes is accepted without a word

Purpose::DocumentSigning states no key purpose, so a non-critical extKeyUsage naming only timeStamping, OCSPSigning or serverAuth is not looked at for a document's signer. ADR 9335 records that §12.8 names no purpose; it does not weigh the certificate's own restriction. RFC 5280 is not held in the tree, so its §4.2.1.12 was not read here and the severity is low for that reason.

- **Where**: crates/pdf-signature/src/trust.rs:380-440, 1654-1684
- **Source**: RFC 5280 §4.2.1.12, from memory and not verified: a certificate stating the extension is to be used only for the purposes it names. ADR 9335.
- **Fails first**: A chain whose end certificate states extKeyUsage timeStamping alone, not critical, signing a document. Assert the answer carries a reservation naming the extension.
- **Change**: Report a reservation where a signer's extension names neither anyExtendedKeyUsage nor a purpose for signing documents; the fix round reads the RFC first.
- **Group**: C-one-answer-per-certificate

#### `3201-T13` Applicability reads revocation times from OCSP answers matched by serial number alone

revocation_times takes thisUpdate and revocationTime from any OCSP response whose serial number matches. It compares neither the issuer's name hash nor its key hash, and asks for no checked signature. A response for another authority's certificate of that serial moves the time the applicability rules are judged at.

- **Where**: crates/pdf-signature/src/verdict/applicability.rs:1026-1048 (revocation_times)
- **Source**: RFC 6960 §4.1.1 identifies a certificate by issuer hashes and serial number together (not held in the tree; the revocation reader in revocation.rs already compares all three).
- **Fails first**: A store with one OCSP response by another authority for the same serial. Assert its times are not used.
- **Change**: Take the times from the answers the revocation reader accepted.
- **Group**: C-one-answer-per-certificate

#### `3201-T14` A delegated OCSP responder's certificate is accepted outside its validity period

authorised checks the issuer, the key purpose and the signature of a delegated responder's certificate and not its validity period. An answer signed by a responder whose certificate had expired is taken as good, without a reservation.

- **Where**: crates/pdf-signature/src/revocation.rs:2675-2717 (authorised)
- **Source**: RFC 6960 §4.2.2.2 delegates by a certificate, and RFC 5280 §6.1.3 asks a certificate's validity period (neither held in the tree).
- **Fails first**: A delegated responder certificate expired one day before producedAt. Assert the answer is refused or carries a reservation.
- **Change**: Check the period at the response's producedAt and report a failure as its own reason.
- **Group**: C-one-answer-per-certificate

#### `3201-T18` A projecting cap's corner can lie in the region and be missed

stroke_reach widens a path's box by half the width times the larger of the miter limit and one. A projecting square cap's corner lies half the width times the square root of two from the endpoint. With a miter limit below that root, a diagonal stroke whose cap corner alone enters the region is left whole.

- **Where**: crates/pdf-transform/src/redact.rs:2322 (stroke_reach)
- **Source**: ISO 32000-2 §8.4.3.3, Table 53: "The stroke shall continue beyond the endpoint of the path for a distance equal to half the line width and shall be squared off." ISO 32000-2 §12.5.6.23: the second phase "requires the PDF processor to remove all content identified by the redaction annotation, as well as the annotation itself", and processors "shall remove all traces of the specified content".
- **Fails first**: 1 M 2 J 20 w 100 100 m 200 200 l S, and a region a unit wide at the end cap's farthest corner. Assert the operator is cut.
- **Change**: Take the larger of the miter reach and, under cap style 2, the square root of two.
- **Group**: D-the-redaction-walk-s-state

#### `3201-T24` A named destination held as an indirect string is not renamed

destination_key and states_a_destination read /Dest and /D only where the value is direct. A link in source 2 with /Dest 9 0 R and 9 0 obj (chap1) keeps the old name after source 2's chap1 was renamed for a collision, and goes to source 1's. The warning says every /Dest naming it was rewritten.

- **Where**: crates/pdf-transform/src/merge.rs:985-1006 (states_a_destination), 1009-1029 (destination_key)
- **Source**: ISO 32000-2 §7.3.10: any object value may be an indirect reference. §12.3.2.4 defines a named destination by the string alone.
- **Fails first**: Two sources each naming chap1, the second's link as above. Assert the second's link lands on its own page.
- **Change**: Resolve the value before asking its type, and write the new name directly in the entry.
- **Group**: E-merge-first-wins

#### `3201-T26` A page's unreadable /Rotate hides the rotation it is displayed with

effective_rotation answers 0 for a page whose own /Rotate is not an integer. The model's reader takes such a value as absent and uses the inherited one. A page with /Rotate 90.0 under a node with /Rotate 90 displays at 90; pages --rotate +90 writes 90 and the display does not change, though the usage text promises a quarter further than it is displayed now.

- **Where**: crates/pdf-transform/src/pages.rs:468-475 (effective_rotation); the model: crates/pdf-model/src/page.rs:383-392 (stated_rotation)
- **Source**: ISO 32000-2 §7.7.3.3, Table 31, /Rotate: an inheritable integer.
- **Fails first**: That file, rotated by +90. Assert the output displays at 180.
- **Change**: Use the model's reader, so that one rule decides.
- **Group**: F-attachments-and-rotation

#### `3201-T27` A tool's working directory is open to every local account

Workspace::make creates its directory in the shared temporary directory with the process's default mode. The document's attachment written there for the tool, and what the tool wrote, can be read by any local account while it runs.

- **Where**: crates/pdf-transform/src/executor.rs:345-361 (Workspace::make)
- **Source**: CLAUDE.md principle 3. The standard says nothing here.
- **Fails first**: Under a umask of 022, make a workspace and assert its mode is 0700.
- **Change**: Create it with DirBuilderExt::mode(0o700) on Unix.
- **Group**: G-the-command-line-s-files

#### `3201-T28` Replacing a file gives it the default mode

The staged file is created with the default mode and renamed over the target. A document its owner keeps at 0600 comes back from --replace-input at 0644, unsaid. Encrypted input written decrypted is the case that matters.

- **Where**: crates/quorra-transform/src/bin/quorra-transform/files.rs:48-59 (create_staged), 502 (the rename)
- **Source**: CLAUDE.md principle 3. The standard says nothing here.
- **Fails first**: An input at mode 0600, rotated with --replace-input under a umask of 022. Assert the mode is still 0600.
- **Change**: Create the staged file at 0600, then give it the replaced file's mode, or the default for a new one.
- **Group**: G-the-command-line-s-files

#### `3201-T30` A path filled and stroked together is cut into two objects, so a translucent one darkens along its edge

A B or b operator the region meets is written back as a fill of what is left of the interior and a second fill of what is left of the outline. The standard composites the two as one knockout group. With alpha below one, the inner half of the outline outside the region is now composited over the fill. ADR 1351 restates the stroke's own alpha and does not weigh this; no record names §11.7.4.4 for the redaction.

- **Where**: crates/pdf-transform/src/redact/painting.rs:214-248
- **Source**: ISO 32000-2 §11.7.4.4: "the combined fill and stroke shall be treated as a single graphics object, as if they were enclosed in a transparency group", and "In all other cases, a non-isolated knockout group shall be established."
- **Fails first**: /G1 gs 20 w 100 100 200 200 re B with ca and CA 0.5, region over one corner. Assert a pixel on the inner half of the far edge has the colour it had.
- **Change**: Where alpha is below one or the blend mode is not Normal, subtract the outline from the fill before writing it, or refuse by name.
- **Group**: D-the-redaction-walk-s-state

#### `3201-T31` A field value held as a text stream is not looked for in scripts

removed_values collects a removed field's /V and /DV where they are strings or arrays of strings. A text field's value may be a stream, and its /RV is not read. The search for scripts that spell the removed value then has nothing to look for, and no survivor is reported.

- **Where**: crates/pdf-transform/src/redact/traces.rs:711-728 (removed_values)
- **Source**: ISO 32000-2 §12.7.5.3: a text field's value is a text string or a text stream. ISO 32000-2 §12.5.6.23: the second phase "requires the PDF processor to remove all content identified by the redaction annotation, as well as the annotation itself", and processors "shall remove all traces of the specified content".
- **Fails first**: A text field with /V 9 0 R, a stream holding SECRET, and a document script spelling SECRET; region over the widget. Assert the report names the script, as it does for a string.
- **Change**: Read a stream's decoded text through the field reader's own route, and /RV's text beside it.
- **Group**: D-the-redaction-walk-s-state

