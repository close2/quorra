# Every problem, as the person who holds the file sees it

Round 3248, reading only. The problems are those of `doc/reviews/3239-every-conversion-problem-and-its-mitigations-audit/catalogue.md`: 233 requirements, then those no
requirement states. That table has every mitigation; this one says which a company takes. No count of files was used.

**How to read it.** Requirements that look the same to the holder form one family, in the first table. The second table gives every
requirement its family. *Record* is the machine-readable report of one file, *page* the appended page that states losses,
*beside* a file next to the archive, *needs a look* a file that was archived and that a person should still open. `M` numbers
are findings of this review, `3239-M` numbers those of review 3239. The choice is the one `received-documents` takes.

## The families

| | problem | what the holder sees | what they choose, and why | where places differ | what must be written down | what changes in the plan |
|---|---|---|---|---|---|---|
| A1 | **How the file is written** (49) | Nothing. Line ends, lengths, cross-references, a missing key, a stale version entry. | The rewrite. It changes no page and no value. | No. | Record: that the file was rewritten. No page. | none |
| A2 | **Rows nobody checks** (15) | Nothing: the program does not know whether the file fails. | Convert, and be told. | A public archive runs its own checker at the door and wants the list. | Record: the list of rows not checked, as today. | none |
| B1 | **Password or encryption** (2) | The file opens with a password, or opens freely but forbids printing or copying. | With the password: decrypt, and say so. Without it: ask the sender. A file nobody can open must never count as archived. | Personnel and medical: the archive copy is now readable by anyone who can reach it, so access rights take over from the password. | Page and record: that it was encrypted and which permissions it stated. Unopened: the reason code `password`, the original's digest, needs a person. | a list of passwords for a batch (M19); the envelope as an option (Q2750) |
| B2 | **A signature the conversion breaks** (9) | A signed contract, invoice or tender. After conversion the picture of the signature is there and the proof is not. | Keep the signed original beside the archive, unchanged, and put the result of the check on a page: who, by whose certificate, when, what was found, on which day, with which trust list. A signed file that already conforms is copied unchanged (built). | A house that admits 4f may put the original inside. Tender: also that the time stamp preceded the deadline. Clerk's post: the same, nobody reads it until there is a dispute. | Page and history: the above and the original's digest. | page in `received-documents`; date, certificate and trust on it (M03); original attached at 4f by a target row (M08) |
| B3 | **An attached file** (3) | A mail as PDF with its spreadsheet; an invoice with its XML; a drawing with its model. PDF/A-2 admits only attachments that are PDF/A. | A PDF attachment: converted, and still an attachment. Anything else: kept beside, unchanged, named in the archive with its digest. Raw XML set as text on twenty pages helps nobody. | Invoice: the XML is the invoice for the tax office. Public archive: often no foreign attachments at all, so beside is the only place. House that admits 4f: inside. | Page and record: name, type, size, digest, where it is now. An executable is named as one. | `beside` as a placement; a PDF attachment converted in its place without a tool (M04). Pages stay as the last step |
| B4 | **An attachment of a type nobody stated** (1) | Nothing. | Write the general type the standard gives for this. Stopping an invoice over a label is wrong. | No. | Record only. | `unlisted` may fall to the general type; the three profiles that stop take it (M07) |
| C1 | **A form whose pages build themselves (dynamic XFA)** (2) | One page asking for another program. The real form is not on the page. | The laid-out pages, with the data. Until then a person opens it. The placeholder page must not become the archive: it looks like success and holds nothing. | Tax, customs and grant forms come this way; the data alone may satisfy the clerk, never the court. | Reason code `form-not-laid-out`. The form's data beside, as XML. Later: that its scripts did not run. | data beside now; layout after `xfa-form` (M17) |
| C2 | **Scripts, calculated fields, buttons** (9) | A total that used to update itself. | The values as saved, which are what the sender sent and the window shows. Never recalculate: a new total is a new statement. The script goes. | Tender price sheets: script text beside, since the formula may be disputed. | Record: how many scripts went. Page only if a field's saved value and its drawn text differ. | script text beside as an option; the difference between value and drawing is flagged (M12) |
| C3 | **A field with no drawn value** (1) | An empty box where the sender typed. | Draw the saved value. | No. | Record: which fields this program drew. | none |
| D1 | **Notes, stamps, drawn marks** (7) | A comment, a stamp, a highlight. | Stay on the page where they are. A note is part of what was sent. | Contracts and drawings: a red mark can be the point of the file. | Record. A mark moved to a last page is stated there. | as 3246 builds it |
| D2 | **Hidden notes** (2) | Nothing on the screen. | Not made visible: that would show what the sender hid. Named, since the original has it. | Public archive and court: may ask for them, and the original answers. | Record: count, page and text of each. | hidden ones named with their text (M12) |
| D3 | **Sound, video, 3D** (2) | A still picture or an empty frame. | The still stays on the page. The media file is kept beside, unchanged. | Building and engineering: the model is the record and the page is its cover. 4e if the house admits it. | Page: name, type, size, digest, where. Needs a look when the page had no still. | media and model beside (M04) |
| E1 | **A font that is not in the file** (2) | The window shows a stand-in; the reader sees ordinary text. | Text stays text, in the stand-in at the same widths. A picture only when a character would be missing. | Contracts, medicines, sums: a wrong letter is worse than a picture, so a face that lacks a character is never used. | Record: font asked for, font written. Page: only if a page became a picture. | text under the picture (3239-M14) |
| E2 | **A damaged or odd font** (30) | Text looks right; or some letters are blank. | Repair it. Else write the letters as drawn. Else the picture with the text under it. | No. | Record. Needs a look when letters are blank in the window too: the original may show more elsewhere. | built outlines (3239-M18) |
| E3 | **Text that cannot be searched** (5) | The page looks right; searching finds nothing or copies nonsense. | 2u where every letter has a character, else 2b, and be told which pages cannot be searched. A guess is never written as fact. | Insurer and personnel files live from search; recognised text is worth having there and is a named tool's work, laid invisibly under the page. Court: the look is what counts. | Record: level written and why; pages without text. | 2u, else 2b in `received-documents`; pages without text counted (M09, M12) |
| E4 | **Tags, language, structure** (6) | Nothing. A screen reader does. | Keep what is there. Do not invent tags, and do not claim level A. | Public body: accessible copies matter and are its own work on the original. | Record. | none |
| F1 | **Colours and profiles** (28) | Nothing, if done right. | What the screen shows. Nobody here prints for a press. | Advertising or packaging proofs only: name the press in an own profile. | Record. | 3239-M17: a sampled profile for a bad one |
| F2 | **Press screens and transfer functions** (6) | A transfer function changes the page's look; a halftone changes nothing. | Look kept; the screen dropped. | No. | Record. Page only if a page became a picture. | functions in the colour spaces (3239-M17) |
| F3 | **Images** (9) | An image, perhaps smoother or coarser when enlarged. | As drawn, no new compression. The print version of an image, if there is one, beside. | Medical images and photographs as evidence: no resampling, ever. | Record: which image was decoded and written again. | alternates beside as an option (M04) |
| F4 | **Transparency** (6) | Watermarks, shadows, stamps over text. | Part 2, which admits it. Part 1 would paint over text, and is no target here; the archives read for this review that take part 1 take part 2 too. | No. | Nothing. | none |
| F5 | **Code meant for a printer, pointers to other files** (5) | Nothing on the screen, or a stand-in for a picture that is elsewhere. | The page as shown. The missing file is asked for, never fetched. | Drawings with linked plans: the link is the content, so a person looks. | Page: name of each file the document points at for its content. Needs a look. | reference stated, attention flag (M06) |
| F6 | **Content the standard does not define** (1) | What the window drew. | What the window drew. | No. | Record. | none beyond 3246 |
| G1 | **Damaged data, unknown filters** (5) | A page that stops halfway, a grey box, or nothing amiss. | Convert what can be drawn, and ask the sender for a sound copy while they still have it. | Contract or tender: do not wait, the deadline is recorded by the arrival of the original. | Page and record: which page, what is missing. Needs a look. | attention flag (M06); the document as pictures last (3239-M12) |
| G2 | **Pages missing** (2) | The file says ten pages and holds seven. | Archive the seven and say so at once. A file with no page at all: a person. | Court and auditor: a gap that is stated is a gap; one that is not is a suspicion. | Page 1 of what is stated: pages claimed, pages held. Needs a look; reason code `no-page` for none. | attention flag (M06); a tree of no pages refused (3239-M15) |
| H1 | **Names and strings too long or in no known alphabet** (3) | Nothing, except a long field value. | Shorten names everywhere, full names in the record. A long value moves to where its length is allowed, else to a last page. Cutting only by an operator's choice. | Forms: a long answer is content and is never cut. | Record: long and short name. Page: only for a value moved there. | renaming engine; page only for content (3239-M09, M10) |
| H2 | **Numbers and counts past a limit** (7) | Nothing. | Write them so that the page draws the same; else the page as picture. | No. | Record. | 3239-M09, M10 |
| H3 | **Huge pages** (1) | A site plan of several metres. | The page at its size in a larger unit (built). If it must be a picture: in tiles at full sharpness, never one coarse image. | Drawings and maps: a dimension that cannot be read is lost. | Record: the unit; the sharpness if a picture. | tiles (M13) |
| I1 | **Layers** (1) | One version of the page: with or without a stamp, a language, a plan's wiring. | What the window shows first; all layers stay in the file, since part 2 admits them. | Drawings and maps: every layer matters. Contract: the reader must know another version was in the file. | Record: each layer hidden at first, by name. Needs a look for contracts. | hidden layers named (M12); switching rules kept as named configurations (3239's catalogue) |
| J1 | **Author, dates, tool names and other data about the file** (14) | Nothing on the page. | Keep it. When it was made and by what is evidence. A value that does not fit is carried elsewhere. | Personnel and medical: another person's name in it may have to go; that is the house's rule and is done to a copy with a reason. | Record: what moved, what went. | removal of private data as an option no shipped profile takes |

## Problems no requirement states

| | problem | what the holder sees | what they choose, and why | where places differ | what must be written down | what changes in the plan |
|---|---|---|---|---|---|---|
| X1 | **Bytes that are no PDF, or an empty file** | It does not open. | The original kept as received; ask the sender the same day. | Tender: the time of arrival counts even so. | Reason code `not-a-pdf` or `empty-file`; digest; needs a person. | codes (M06); envelope option (Q2750) |
| X2 | **A file that already conforms** | Nothing. | Leave it untouched. Copied byte for byte (built), so a signature in it still holds. | No. | Record: conforms, copied, same digest. | record (M02) |
| X3 | **A file that claims PDF/A and fails its claim** | Its cover says PDF/A. | Convert it like any other. The claim was the sender's. | Public archive: wants to know which senders do this. | Record: what it claimed, what it failed. | claim named (M11) |
| X4 | **A file that claims part 1 or part 3** | An invoice with XML is usually part 3. | The original stays the record. The converted copy is for reading. This program cannot judge the claim and must say so. | Invoice: original and XML kept is what the tax office asks for. | Record: `claims part 3, not checked`. | claim named (M11); part 3 stays unbought (A60) |
| X5 | **A folder of files in one PDF (a portfolio)** | A cover sheet. The documents are inside. | Each inner document archived, the cover kept. The cover alone is not an archive. | Mail and case files come this way. | Record and page: each inner file and where it is now. Needs a look if any is only beside. | named as a portfolio (M16) |
| X6 | **A redaction marked and not carried out** | A box or outline, and the text under it still selectable. | Keep it as received: removing the text would change the record. Tell somebody now, since the file will be passed on. | Public archive: such marks are named by one of them as unsuitable. Personnel, medical: may be a data breach by the sender. | Needs a look: page and count. Never the text itself in the record. | flag (M12); carrying it out is an option no shipped profile takes |
| X7 | **Text no one can see** | White text, text under a picture, text outside the page. | Kept. Under a scan it is what makes it searchable. | Contract: hidden text that differs from the page matters in a dispute. | Record: pages with text that is not drawn. | flag (M12) |
| X8 | **A scan** | A picture of a page. | As it is. Recognised text only from a named tool, under the picture, the picture untouched. | As E3. | Record: pages without text. | count (M12); tool route offered |
| X9 | **Links to outside** | A blue line. In ten years it leads nowhere. | Kept, never followed. The address is in the file. | Contract or tender that says *the terms at this address*: the terms are not in the archive, so somebody fetches them. | Record: every address. | addresses in the record (M12) |
| X10 | **A blank page** | White. | Kept, counted. | No. | Record: pages with no mark. | count (M12) |
| X11 | **The conversion runs out of time or memory** | A very large file. | The other files go on. This one: again with more room, then as pictures, then a person. | Drawings. | Reason code `over-budget`. | batch (M05); 3239-M12 |
| X12 | **The output fails its own check** | Nothing: no file is written (built). | As X11. | No. | Reason code `output-does-not-conform`; the rows. | 3239-M12 |

## Every requirement and its family

Where the choice in the family has several steps, the catalogue row of the same name says which are built.

| requirement | family | taken by `received-documents` |
|---|---|---|
| `logical-structure/tagged-pdf` | E4 | kept; no level A claimed |
| `logical-structure/mark-info-marked` | A1 | the rewrite |
| `logical-structure/word-boundaries` | E4 | kept; no level A claimed |
| `logical-structure/structure-tree-root` | E4 | kept; no level A claimed |
| `logical-structure/role-map-terminates-at-a-standard-type` | E4 | level A only: write 2u |
| `logical-structure/catalog-language-identifier` | E4 | level A only; the operator's language, else written as unknown |
| `logical-structure/element-and-property-list-language-identifiers` | E4 | as above |
| `logical-structure/content-items-find-their-elements-through-the-parent-tree` | A1 | the rewrite |
| `embedded-files/file-and-unicode-names` | A1 | the rewrite |
| `embedded-files/associated-file-media-type` | B4 | the general type |
| `embedded-files/relationship-stated` | A1 | the rewrite |
| `embedded-files/embedded-file-is-itself-pdfa` | B3 | PDF converted in place; else beside; else pages |
| `embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile` | B3 | PDF converted in place; else beside; else pages |
| `embedded-files/pdfa-4f-carries-embedded-files` | B3 | only at 4f: the original inside, else plain 4 |
| `optional-content/configuration-names` | A1 | the rewrite |
| `optional-content/order-lists-every-group` | A1 | the rewrite |
| `optional-content/no-automatic-states` | I1 | layers kept; switching dropped and stated |
| `alternate-presentations/none-in-the-name-dictionary` | A1 | the rewrite |
| `alternate-presentations/no-presentation-steps` | A1 | the rewrite |
| `document-requirements/no-requirements-dictionary` | A1 | the rewrite |
| `file-structure/no-encryption` | B1 | decrypt and state; no password: a person |
| `file-structure/file-header` | A1 | the rewrite |
| `file-structure/nothing-after-the-last-end-of-file-marker` | A1 | the rewrite |
| `file-structure/file-identifier` | A1 | the rewrite |
| `file-structure/document-information-dictionary-needs-piece-info` | J1 | kept; moved; stated |
| `file-structure/document-information-dictionary-holds-only-a-modification-date` | J1 | kept; moved; stated |
| `file-structure/cross-reference-keyword-line-endings` | A1 | the rewrite |
| `file-structure/no-lzw-filter` | G1 | the same data in a permitted coding; nothing lost |
| `file-structure/stream-filters-are-standard` | G1 | what was drawn, stated |
| `file-structure/crypt-filter-is-identity` | B1 | decrypt and state; no password: a person |
| `file-structure/no-external-stream-data` | F5 | operator supplies it; else drawn without, named; needs a look |
| `file-structure/stream-length-matches-the-data` | A1 | the rewrite |
| `file-structure/stream-keyword-line-endings` | A1 | the rewrite |
| `file-structure/permissions-dictionary-keys` | B2 | state on a page; original beside |
| `file-structure/document-signature-states-no-digest` | B2 | state on a page; original beside |
| `file-structure/catalog-version-key` | A1 | the rewrite |
| `file-structure/hexadecimal-string-digits` | A1 | the rewrite |
| `file-structure/hexadecimal-string-holds-only-digits` | A1 | the rewrite |
| `file-structure/ascii-data-ends-at-its-end-of-data-marker` | G1 | what was drawn, stated |
| `file-structure/page-tree-node-kids-is-an-array` | G2 | the pages held, stated |
| `file-structure/page-tree-root-states-no-parent` | A1 | the rewrite |
| `file-structure/page-tree-kids-name-dictionaries` | A1 | the rewrite |
| `file-structure/page-tree-node-count-is-an-integer` | A1 | the rewrite |
| `file-structure/page-tree-node-count-counts-its-leaves` | A1 | the rewrite |
| `file-structure/page-object-states-type-page` | A1 | the rewrite |
| `file-structure/page-tree-holds-a-page-it-counts` | G2 | the pages held, stated |
| `file-structure/bound-names-are-valid-utf8` | H1 | renamed as UTF-8, bytes in the record; else picture |
| `file-structure/indirect-object-syntax` | A1 | the rewrite |
| `file-structure/inline-image-filters` | G1 | the same data in a permitted coding; else picture |
| `conformance/adheres-to-the-base-standard` | G1 | what was drawn, stated |
| `conformance/no-deprecated-features` | A2 | convert, listed as unchecked |
| `implementation-limits/integer-values` | H2 | same drawing; else picture |
| `implementation-limits/real-values` | H2 | same drawing; else picture |
| `implementation-limits/string-lengths` | H1 | to a stream; split; a last page for a field value; history for a private one |
| `implementation-limits/name-lengths` | H1 | private entry dropped; else renamed, full name in the record |
| `implementation-limits/indirect-object-count` | H2 | unreached objects left out; else the document as pictures |
| `implementation-limits/devicen-colourants` | H2 | unused inks out; alternate colour; picture |
| `implementation-limits/page-boundary-sizes` | H3 | larger unit; tiles |
| `implementation-limits/character-identifiers` | H2 | same drawing; else picture |
| `implementation-limits/graphics-state-nesting` | H2 | same drawing; else picture |
| `implementation-limits/values-written-in-content-streams` | H2 | same drawing; else picture |
| `fonts/font-programs-conform-to-their-own-specifications` | E2 | repair; outlines; picture with text |
| `fonts/font-dictionary-states-type-font` | A1 | the rewrite |
| `fonts/cidfonttype0-glyphs-selected-by-cid` | E2 | repair; outlines; picture with text |
| `fonts/cid-to-gid-map-only-on-embedded-type2` | E2 | repair; outlines; picture with text |
| `fonts/compact-font-reals-state-a-number` | E2 | repair; outlines; picture with text |
| `fonts/compact-font-programs-follow-their-format` | E2 | repair; outlines; picture with text |
| `fonts/type1-programs-follow-their-format` | E2 | repair; outlines; picture with text |
| `fonts/sfnt-programs-follow-their-format` | E2 | repair; outlines; picture with text |
| `fonts/font-dictionary-states-its-subtype` | A1 | the rewrite |
| `fonts/base-font-is-a-name` | A1 | the rewrite |
| `fonts/descendant-fonts-holds-one-cidfont` | E2 | repair; outlines; picture with text |
| `fonts/widths-array-covers-character-range` | E2 | repair; outlines; picture with text |
| `fonts/simple-font-states-its-widths` | E2 | repair; outlines; picture with text |
| `fonts/cid-system-info-agrees-with-the-cmap` | E2 | repair; outlines; picture with text |
| `fonts/cid-to-gid-map-present` | E2 | repair; outlines; picture with text |
| `fonts/cmap-embedded-or-predefined` | E2 | repair; outlines; picture with text |
| `fonts/embedded-cmap-states-its-own-write-mode` | E2 | repair; outlines; picture with text |
| `fonts/encoding-cmap-maps-codes-to-cids` | E2 | repair; outlines; picture with text |
| `fonts/cmap-uses-only-predefined-cmaps` | E2 | repair; outlines; picture with text |
| `fonts/font-programs-embedded` | E1 | stand-in face; else picture with text |
| `fonts/font-maps-read-as-written` | E2 | repair; outlines; picture with text |
| `fonts/font-programs-filed-by-their-format` | E2 | repair; outlines; picture with text |
| `fonts/font-programs-embeddable-without-permission` | E1 | convert; the font named as restricted |
| `fonts/embedded-programs-define-every-glyph-shown` | E2 | repair; outlines; picture with text |
| `fonts/charset-lists-every-glyph-in-the-program` | A1 | the rewrite |
| `fonts/cidset-lists-every-cid-in-the-program` | A1 | the rewrite |
| `fonts/widths-agree-with-the-program` | E2 | repair; outlines; picture with text |
| `fonts/type3-glyph-procedures-state-their-width` | E2 | repair; outlines; picture with text |
| `fonts/vertical-metrics-agree-with-the-program` | E2 | repair; outlines; picture with text |
| `fonts/non-symbolic-truetype-program-maps-every-code` | E2 | repair; outlines; picture with text |
| `fonts/non-symbolic-truetype-uses-a-standard-encoding` | E2 | repair; outlines; picture with text |
| `fonts/non-symbolic-truetype-differences-are-listed-names` | E2 | repair; outlines; picture with text |
| `fonts/non-symbolic-truetype-differences-need-the-unicode-cmap` | E2 | repair; outlines; picture with text |
| `fonts/symbolic-truetype-states-no-encoding` | E2 | repair; outlines; picture with text |
| `fonts/symbolic-truetype-program-has-a-usable-cmap` | E2 | repair; outlines; picture with text |
| `fonts/truetype-codes-reach-glyphs-by-the-standard-route` | E2 | repair; outlines; picture with text |
| `fonts/to-unicode-present` | E3 | 2u, else 2b |
| `fonts/to-unicode-maps-every-shown-code` | E3 | 2u, else 2b |
| `fonts/to-unicode-values-are-usable` | E3 | 2u, else 2b |
| `fonts/actual-text-covers-private-use-characters` | E3 | binds level A only, which is not asked for |
| `fonts/actual-text-states-no-private-use` | E3 | the entry removed, named |
| `fonts/no-notdef-glyph-shown` | E2 | repair; outlines; picture with text |
| `graphics/only-operators-the-base-standard-defines` | F6 | as the window drew it |
| `graphics/content-streams-have-an-explicit-resources-dictionary` | A1 | the rewrite |
| `graphics/named-resources-are-defined` | A1 | the rewrite |
| `graphics/pdfa-output-intent-states-a-destination-profile` | F1 | as the screen shows |
| `graphics/destination-profile-conforms-to-an-icc-edition` | A2 | convert, listed as unchecked |
| `graphics/destination-profile-states-a-correct-profile-id` | F1 | as the screen shows |
| `graphics/destination-profile-carries-the-tags-its-class-requires` | F1 | as the screen shows |
| `graphics/destination-profile-class-and-colour-space` | F1 | as the screen shows |
| `graphics/no-destination-profile-reference-in-a-pdfx-output-intent` | F1 | as the screen shows |
| `graphics/no-destination-profile-reference` | F1 | as the screen shows |
| `graphics/one-destination-profile-per-output-intents-array` | F1 | as the screen shows |
| `graphics/page-output-intents-have-the-same-shape` | F1 | as the screen shows |
| `graphics/a-device-dependent-page-carries-an-output-intent` | F1 | as the screen shows |
| `graphics/colour-is-specified-device-independently` | A2 | convert, listed as unchecked |
| `graphics/icc-profiles-conform-to-a-permitted-edition` | A2 | convert, listed as unchecked |
| `graphics/icc-profiles-carry-the-tags-a-permitted-edition-requires` | F1 | as the screen shows |
| `graphics/icc-profiles-claim-a-permitted-edition` | F1 | as the screen shows |
| `graphics/icc-profiles-conform-to-the-version-they-name` | A2 | convert, listed as unchecked |
| `graphics/icc-profiles-carry-the-tags-their-version-requires` | F1 | as the screen shows |
| `graphics/icc-profiles-conform-to-the-base-standard` | F1 | as the screen shows |
| `graphics/no-overprint-mode-one-under-icc-cmyk` | F1 | mode 0 where the screen shows no difference; else picture |
| `graphics/no-icc-space-duplicating-the-output-intent-profile` | A1 | the rewrite |
| `graphics/device-rgb-needs-a-default-or-an-rgb-output-intent` | F1 | as the screen shows |
| `graphics/device-rgb-needs-a-default-a-blending-space-or-an-rgb-output-intent` | F1 | as the screen shows |
| `graphics/device-cmyk-needs-a-default-or-a-cmyk-output-intent` | F1 | as the screen shows |
| `graphics/device-cmyk-needs-a-default-a-blending-space-or-a-cmyk-output-intent` | F1 | as the screen shows |
| `graphics/device-gray-needs-a-default-or-an-output-intent` | F1 | as the screen shows |
| `graphics/device-gray-needs-a-default-or-a-current-output-intent` | F1 | as the screen shows |
| `graphics/separation-alternate-spaces-obey-the-colour-rules` | F1 | as the screen shows |
| `graphics/separation-alternate-space-does-not-duplicate-a-current-profile` | A1 | the rewrite |
| `graphics/separation-alternate-spaces-obey-the-colour-rules-of-part-four` | F1 | as the screen shows |
| `graphics/spot-colourants-appear-in-the-colorants-dictionary` | F1 | as the screen shows |
| `graphics/separations-of-one-name-agree` | F1 | the second ink renamed; until built, the first definition, needs a look |
| `graphics/indexed-and-pattern-base-spaces-obey-the-colour-rules` | F1 | as the screen shows |
| `graphics/indexed-and-pattern-base-spaces-obey-the-colour-rules-of-part-four` | F1 | as the screen shows |
| `graphics/no-transfer-function-in-a-graphics-state` | F2 | function moved to the colour spaces; else picture; never removed |
| `graphics/no-halftone-phase-in-a-graphics-state` | A1 | the rewrite |
| `graphics/no-halftone-origin-in-a-graphics-state` | F2 | look kept; screen dropped |
| `graphics/second-transfer-function-is-default` | F2 | look kept; screen dropped |
| `graphics/halftone-transfer-function-only-where-required` | F2 | look kept; screen dropped |
| `graphics/halftone-type-is-one-or-five` | F2 | look kept; screen dropped |
| `graphics/no-halftone-name` | F2 | dropped, in the record |
| `graphics/rendering-intent-entries-name-one-of-four` | F1 | as the screen shows |
| `graphics/rendering-intent-operator-names-one-of-four` | F1 | as the screen shows |
| `graphics/no-image-alternates-or-opi` | F3 | base image; the print one beside on request |
| `graphics/image-interpolation-is-off` | F3 | as drawn |
| `graphics/inline-image-interpolation-is-off` | F3 | as drawn |
| `graphics/jpeg2000-uses-the-baseline-feature-set` | F3 | as drawn |
| `graphics/jpeg2000-channel-count` | F3 | as drawn |
| `graphics/jpeg2000-one-best-colour-space-specification` | F3 | as drawn |
| `graphics/jpeg2000-colour-specification-method` | F3 | as drawn |
| `graphics/jpeg2000-no-ciejab-colour-space` | F3 | as drawn |
| `graphics/jpeg2000-bit-depth` | F3 | as drawn |
| `graphics/jpeg2000-device-colour-the-image-dictionary-states` | A2 | convert, listed as unchecked |
| `graphics/jpeg2000-device-colour-the-codestream-defines` | A2 | convert, listed as unchecked |
| `graphics/no-form-xobject-opi` | F5 | page as shown; pointer stated |
| `graphics/no-postscript-passthrough-in-a-form-xobject` | F5 | page as shown; pointer stated |
| `graphics/no-reference-xobjects` | F5 | the stand-in as drawn; file and page named; needs a look |
| `graphics/no-postscript-xobjects` | F5 | page as shown; pointer stated |
| `graphics/a-transparent-page-has-a-blending-space` | F4 | kept |
| `graphics/a-transparent-page-has-a-blending-space-or-an-output-intent` | F4 | kept |
| `graphics/transparency-group-colour-spaces-obey-the-colour-rules` | F4 | kept |
| `graphics/transparency-group-colour-spaces-obey-the-colour-rules-of-part-four` | F4 | kept |
| `graphics/graphics-state-blend-modes-are-defined` | F4 | kept |
| `graphics/annotation-blend-modes-are-defined` | F4 | kept |
| `annotations/subtype-defined-in-iso-32000-1` | D1 | in place; else a last page |
| `annotations/subtype-defined-in-iso-32000-2` | D1 | in place; else a last page |
| `annotations/three-dimensional-only-in-engineering-files` | D3 | still kept; media beside |
| `annotations/file-attachment-only-in-embedded-file-files` | D1 | in place; else a last page |
| `annotations/three-dimensional-stream-format` | D3 | still kept; the model beside; today it stops |
| `annotations/flags-entry-present` | D2 | kept, the print flag written |
| `annotations/printable-and-visible` | D2 | visible kept; hidden dropped and named |
| `annotations/appearance-dictionary-present` | D1 | drawn as the window draws it; an empty one where it draws nothing |
| `annotations/appearance-dictionary-present-from-base-standard` | D1 | as above |
| `annotations/appearance-dictionary-holds-only-normal` | D1 | the state shown |
| `annotations/normal-appearance-shape` | D1 | the state shown; empty where none is |
| `annotations/appearance-graphics-conform` | A2 | convert, listed as unchecked |
| `forms/no-action-on-widget-or-field` | C2 | saved values; script dropped and counted |
| `forms/need-appearances-absent-or-false` | C3 | draw the saved value |
| `forms/removed-scripts-kept-as-xfdf` | A2 | only at 4f, unchecked, as today |
| `forms/no-xfa-key` | C1 | laid out when built; now a person, data beside |
| `forms/no-needs-rendering` | C1 | follows `forms/no-xfa-key` |
| `signatures/signature-widgets-meet-the-annotation-rules` | B2 | state on a page; original beside |
| `signatures/signatures-use-signature-fields` | B2 | state on a page; original beside |
| `signatures/pades-profile` | A2 | convert, listed as unchecked |
| `signatures/timestamped-signature-meets-a-pades-t-profile` | A2 | convert, listed as unchecked |
| `signatures/timestamped-file-follows-the-base-standard` | B2 | state on a page; original beside |
| `signatures/digest-covers-the-whole-file` | B2 | state on a page; original beside |
| `signatures/signature-is-a-single-signer-cms-object` | B2 | state on a page; original beside |
| `signatures/signature-object-conforms-to-pkcs7` | B2 | state on a page; original beside |
| `signatures/revocation-information-is-a-signed-attribute` | B2 | state on a page; original beside |
| `actions/no-launch-multimedia-or-form-actions` | C2 | saved values; script dropped and counted |
| `actions/no-deprecated-set-state-or-no-op-actions` | C2 | saved values; script dropped and counted |
| `actions/no-javascript-action` | C2 | dropped and counted; script text beside on request |
| `actions/no-optional-content-or-view-action` | C2 | saved values; script dropped and counted |
| `actions/optional-content-or-view-action-only-in-engineering-files` | C2 | saved values; script dropped and counted |
| `actions/named-action-is-page-navigation` | C2 | saved values; script dropped and counted |
| `actions/no-additional-actions-dictionary` | C2 | saved values; script dropped and counted |
| `actions/additional-actions-outside-widgets-hold-only-annotation-triggers` | C2 | saved values; script dropped and counted |
| `metadata/catalog-metadata-stream` | A1 | the rewrite |
| `metadata/metadata-streams-state-their-type` | A1 | the rewrite |
| `metadata/xmp-packets-well-formed` | J1 | kept; moved; stated |
| `metadata/xmp-packets-state-one-rdf-element` | J1 | kept; moved; stated |
| `metadata/xmp-packets-meet-the-xmp-data-model` | J1 | kept; moved; stated |
| `metadata/xmp-packets-describe-one-resource` | J1 | kept; moved; stated |
| `metadata/xmp-character-data-only-in-simple-values` | J1 | kept; moved; stated |
| `metadata/xmp-packets-use-only-the-rdf-xmp-presents` | J1 | kept; moved; stated |
| `metadata/xmp-packets-meet-the-xmp-serialisation` | A2 | convert, listed as unchecked |
| `metadata/xmp-packet-header-attributes` | A1 | the rewrite |
| `metadata/xmp-packets-encoded-as-utf-8` | A1 | the rewrite |
| `metadata/properties-use-known-schemas` | J1 | kept; moved; stated |
| `metadata/extension-schemas-embedded` | J1 | kept; moved; stated |
| `metadata/extension-schema-container-fields` | J1 | kept; moved; stated |
| `metadata/extension-schema-structure-fields-are-described` | J1 | kept; moved; stated |
| `metadata/extension-property-value-types-are-defined` | J1 | kept; moved; stated |
| `metadata/schema-associated-file` | A2 | convert, listed as unchecked |
| `metadata/identification-schema-prefix` | A1 | the rewrite |
| `metadata/identification-part-number` | A1 | the rewrite |
| `metadata/identification-conformance-level` | A1 | the rewrite |
| `metadata/identification-declares-level-a` | A1 | the rewrite |
| `metadata/identification-amendment-and-corrigendum` | A2 | convert, listed as unchecked |
| `metadata/identification-amendment-form` | A2 | convert, listed as unchecked |
| `metadata/identification-part-number-four` | A1 | the rewrite |
| `metadata/identification-revision-year` | A1 | the rewrite |
| `metadata/identification-states-no-flavour` | A1 | the rewrite |
| `metadata/identification-declares-flavour-e` | A1 | the rewrite |
| `metadata/identification-declares-flavour-f` | A1 | the rewrite |
| `metadata/file-identifier-changes-with-history` | A1 | the rewrite |
| `metadata/provenance-recorded-action-fields` | A1 | the rewrite |
| `metadata/provenance-recorded-action-fields-four` | J1 | the entry removed, named |
