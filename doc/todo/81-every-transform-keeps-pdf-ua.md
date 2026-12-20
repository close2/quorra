# 81 — Every operation of ours keeps a PDF/UA document PDF/UA, or says what it could not keep

Status: **step 3 done for every operation section 1 lists but one reading of archival conversion's** (section 4's last paragraph): each keeps the claim and meets the part, or removes the claim and names the loss, and section 4 says by operation which losses and refusals stay and why. Built: one settlement every writer asks in `pdf_model::pdfua` (ADR 4346); the rewriting verbs carry the packet and settle merge's languages, parts and headings (ADR 4357); an annotation the viewer's save or `attachments --to-page` adds is filed into the tree (ADRs 4358, 4765, 4821, 4888), and the save names an appearance font it did not embed (ADR 4689); the archive keeps the claim where its rewrites are neutral to the part, takes it by name for a photographed page and takes a removed annotation's structure out (ADRs 4369 to 4371, 4610); redaction writes what it emptied as an artifact, prunes what named it and takes the claim for a `Figure` cut in part (ADRs 4429 to 4431, the owner's A1767); `update` carries an inserted page's structure into the holder's tree and takes a deleted page's out (ADRs 4601, 4602, 4681); a title, a description, a note or a field value carries the language the person states (ADRs 4603, 4941, 4957, 5125, 5126, the owner's A2092); a filled field's `/DA` font is the shipped face or a named loss (ADRs 5118, 4989); and a link whose page a rewrite leaves behind loses its destination rather than name null (ADR 8918). The gate is `crates/pdf-transform/tests/pdf_ua_claim.rs`: hand-built part 1 and part 2 fixtures, and `every_operation_over_the_pdf_ua_corpus_keeps_the_claim_or_names_the_loss` over `tools/places.sh`'s `PDF_UA_SAMPLES`, each input and kept output read by `pdfua::check` and veraPDF (ADRs 4581, 4604; what it first found, ADRs 4577 to 4580 and 4582; `pdf-archive-convert`'s walk is the same code, ADR 5725). The check reads the parts' clauses through ADRs 4609, 4642, 4649 to 4651, 4685 to 4689, 4766, 4767, 4822 to 4824, 4861 to 4865 and 4885 to 4887; ADRs 4609, 4642, 4688 and 4866 say why each input the two readers disagree on stays, and `doc/questions/A2010` leaves the `Supplement` comparison unread until the PDF/UA working group answers pdf-issues #77. Asked by the owner on 2026-12-03: "verify that all our operations (file
merge, split,...) correctly handle pdf-ua".
Priority: the 30 band's capability work, taken by the next free building lane after the work owed
by owner answers; questions never block it.
Inputs: ISO 14289-1 (`doc/ISO-14289-1-2014-sponsored.pdf`) and ISO 14289-2
(`doc/ISO-14289-2-2024-sponsored.pdf`); ISO 32000-2 §14.7 (logical structure), §14.8 (tagged PDF),
§14.9 (accessibility support); `crates/pdf-transform/src/structure*` (the structure tree carried
into a derived document); RFC 0002 (the transform suite); veraPDF's PDF/UA profiles, under
`tools/places.sh`'s veraPDF root, as evidence about our reading, never as the definition.

## What is asked

A PDF/UA file carries a promise that a person relying on assistive technology can read it. Every
operation this program performs on a document either keeps that promise in its output or removes
the claim and states, by name, what it could not keep. It never writes a file that still claims
PDF/UA while no longer meeting it. That third outcome is the defect this item exists to rule out,
and it is the same rule PDF/A conversion follows: an elegant remedy first, else a stated loss.

## 1. The operations

Each one is read against both parts. "Operation" means every verb a host or `quorra-transform`
offers on an existing document, including at least:

- merge;
- split;
- page extraction, reordering, rotation and deletion;
- optimise, and the lossy image pass;
- redaction (A834: physical removal);
- the form subset;
- attachments added or removed;
- document information edits;
- the incremental update a reader's edit writes (annotations added, fields filled), and the fresh
  copy of ADR 4219 — a filled field whose `/DA` font is one of the fourteen named alone is given the
  shipped face as its program and keeps the claim (`doc/questions/A2096`, ADR 5118); any other
  unembedded `/DA` font the value is shown in removes it by name (ADR 4989);
- archival conversion (PDF/A) of a PDF/UA input;
- the Windows print tool's output where it writes a PDF (RFC 0017).

`crates/pdf-transform/src/tool.rs` is the list to start from. A verb missing from the list above is
added, not skipped.

## 2. What each is checked for

The requirement list comes from each part's own clauses, not from a checker's rule list. It
includes at least:

- **The identification:** XMP `pdfuaid:part` (and part 2's `pdfuaid:rev`) carried only while the
  output meets that part; otherwise removed, with the removal reported.
- **The tree:** `/MarkInfo /Marked`, `/StructTreeRoot` and the parent tree renumbered for the
  output (§14.7.5.4), `/StructParent(s)` on pages, annotations and XObjects; `/IDTree` entries kept
  unique across merged inputs; `/RoleMap` and, for part 2, the namespaces and their role maps.
- **Part 2's single root:** a merge yields one `Document` root, not two.
- **Headings:** heading order across the joined documents (part 1's numbered headings, part 2's
  rules).
- **Removal:** what a split or a redaction removes leaves no structure element pointing at
  content that is gone, and no orphaned content outside the tree that is not an artifact.
- **Alternate descriptions:** `/Alt`, `/ActualText` and `/E` survive the image pass and the
  optimiser.
- **Document-level entries:** `/Lang`, `dc:title` and `/ViewerPreferences /DisplayDocTitle`; when
  merge brings several titles and languages, which one the output takes is decided and argued.
- **Annotations and fields:** `/Tabs /S` on pages; annotations, links and widgets kept inside the
  tree with their `/Contents` or `/TU`.
- **Associated files:** `/AF`, which part 2 relies on.

## 3. How it is proven

- **A corpus of PDF/UA inputs.**
  - Sources: the PDF Association's PDF/UA reference suite and the Matterhorn Protocol's examples,
    where their licences allow. The owner is asked by a Q file for any that need buying.
  - Each input is first validated as PDF/UA by our own reading and by veraPDF.
- **A gate.** For every operation in section 1 and every input:
  - either the output keeps the identification and meets the part, read by our own check and
    confirmed by veraPDF;
  - or the output drops the identification and the operation reports the named loss.
  - A third outcome fails the gate.
- **Ledger rows.** Each clause this touches leaves its ledger row non-`unreviewed`.

## 4. Order, and what each operation does now

1. A read-only audit round: `doc/reviews/2505-pdf-ua-through-our-operations-audit.md`. Done; its
   fix groups G1 to G6 are built (the status line).
2. The gate and its corpus. Done (ADR 4581).
3. Fix rounds per operation. Done: what is left is losses and refusals the clauses or a decision
   require, listed below with their reasons.

`tools/state.sh writer` runs both walks and prints each operation's census, every refusal and
every named loss with one input it was given for; these are its reasons, not its counts.

| operation | what it does to a conforming input | the losses and refusals that stay, and why |
|---|---|---|
| `split` | keeps the claim; a link to a page outside the piece loses its destination (ADR 8918) | a piece starting below `H1` in a document that is not strongly structured: part 1 section 7.4.2, "If any heading tags are used, H1 shall be the first" — renaming the producer's headings would change what they say |
| `merge` | keeps the claim, one root, each source's language | two sources stating one `/ID` is refused: Table 355 makes it unique in one hierarchy and the set of things naming an identifier is open (ADR 0834) |
| `pages` | keeps the claim | a duplicated page takes the claim (ADR 4357, 2505-P14) |
| `optimize`, `optimize --images` | keeps the claim | none |
| `redact` | keeps the claim | a `Figure` cut in part takes it (ADR 4430) |
| `attachments` | keeps the claim; the file is described (ADR 4603) | text whose language nothing determines takes it where the catalog states no `/Lang` and the person stated none; removal of an attachment only an annotation carries is refused by name |
| `update` | keeps the claim through insert, replace, delete and information | a deleted only page is refused (§7.7.3.2); a page carrying a widget is refused (§12.7.4.2); incoming pages whose `/IDTree`, class or role collides arrive untagged and take the claim (ADR 4601); a removed title takes it (part 1 section 7.1, part 2 section 8.11.1); a title with no determinable language takes it, as above |
| the viewer's save and ADR 4219's copy | keeps the claim; added annotations are filed and asked what their part asks | an unembedded `/DA` font other than the fourteen takes it (ADR 4989) |
| archival conversion | keeps the claim where every rewrite is neutral to the part | a photographed page takes it (ADR 4370); a part 2 input to PDF/A-2 and a part 1 input to PDF/A-4 take it, because each target's header version is one the part does not admit (ISO/TS 32005 section 5.1, ISO 14289-1 section 6.1) |
| the Windows print tool | writes no PDF: it spools XPS and prints (RFC 0017) | — |

**What remains**: nothing of the archive's encoding removal. The 8 inputs per PDF/A-2 level that lost the claim to
`symbolic-truetype-encoding-removed` each remove the `/Encoding` of a face only the form's `/DR` names, and no page shows
a code in it. The `/ToUnicode` route never arises where the claim could cross: part 1 section 7.21.6 and part 2 section
8.4.5.7 forbid that entry on a symbolic TrueType font, and `pdfua::check` reads them over every font beneath a page, so a
document meeting its part shows no code in a font the removal reaches, and §9.10.2 has no code to map. The claim now
crosses there (ADR 8966); the walk's second outcome at PDF/A-2b, 2u and 2a is the header version alone.

One reading is left with its ADR rather than built: `update DeletePage` leaves a link's `/SD`
naming an element unlinked from the tree, which the check reads as a structure destination; ADR
7469 counts the referrer, and ADR 8918 says why it was not changed.
