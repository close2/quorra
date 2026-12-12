# 2853 — Associated files kept at PDF/A-2, and XMP value types named

Lane 4, `round-2853` on `main` (`c34601bfd`), two parts. ADRs 7029, 7030; `A2332` items 1 and 2.

**A2332 item 1 (ADR 7029).** A PDF 2.0 source written at part 2 keeps the catalog's and a structure
element's `/AF` and a file specification's `/AFRelationship` and `/Thumb` byte for byte, under the new
loss `associated-file-relationship`. The header row asks for it, the report and `xmpMM:History` name
it, `as-shown` and `as-if-printed` take it, and `append-statement` is a configuration error, since no
appended page states it. Over the census's 22 sources at 2b: by default, 22 refused before and after
(now `unauthorised` on the header); under `as-shown`, 22 refused before and 22 written after. veraPDF
on the final build's 22: 11 pass, and 11 fail only 6.8-5, where the embedded file is itself PDF/A-4,
which `pdf-archive` admits by design.

**A2332 item 2 (ADR 7030).** A structure no schema describes gets a value type named after its property
(`<Property>Item`, `<Property>Structure`). Its fields are the union of every instance's fields over
every metadata stream of the file, so one name is one shape throughout. A structure whose fields are
all those of a 2005 predefined type in that type's namespace takes that type's name
(`pdf_archive::predefined_structure_type`, so `Seq Colorant`). Over the 23 sources: by default, the
extension row refused 23 before and refuses 3 after, and 0 were written before against 3 after;
under `as-shown`, 21 were written before by cutting and 21 after by describing. Names given:
SwatchGroupsItem, ColorantsItem (fields past 2005's `Colorant`), ManifestItem, IngredientsItem,
HistoryItem, SlugItem, ArtworkOrObjectItem, and three `…Structure`s. veraPDF: 3/3 pass by default, 19/21 under `as-shown`. #8 failed
before too (6.2.11.5). #14 (`PDF-HUL-66/s41589-021-00892-6.pdf`) fails 6.6.2.3.1-2 at one stream's
`xmpMM:Ingredients`, where `pdf-archive` finds it conforming. Consistent descriptions, other values and
`Bag ResourceRef` were each tried and none cleared it; the question is written in ADR 7030.

**Tests.** `tests/archive/associated_files.rs`, `tests/archive/named_value_types.rs`, `named_types`'
units, and pdf-archive's structure table held to `STRUCTURE_TYPES`. **Ledger.** No row was `unreviewed` before or
after. §14.13.3 and §14.3.2 gained code and test paths. **Teaching.** Every stage of
`how-a-document-becomes-pdfa.md` was re-read whole and stamped. Stage 1 now names the `[profile]`
table's site-less loss keys; the rest was still true.

**Gates.** `final.sh`: fmt 0, clippy 0, bins 0, windows 0, doc 0, fuzz 0, archive_validator_corpus 0,
archive_corpus 0, corpus 0, raster_golden 0, drawn_while_read 0. Nextest 101: `viewer-qt` did not compile
when sccache's server died, so it was rerun without the wrapper: 100 (9 856 of 9 857 passed). The one
failure (not in the manifest), `a_property_whose_value_type_…_unless_the_operator_said`, now described
its structure; its fields went into two namespaces, then that test 0, clippy 0, conformance 0 on this record.

**Left, in order.** (1) A2328 (c): an empty `/AP << /N s >>` over `/Rect`, loss `unselected-appearance`,
for Q2328's three witnesses. (2) #14's veraPDF disagreement, read against section 6.6.2.3.3.
