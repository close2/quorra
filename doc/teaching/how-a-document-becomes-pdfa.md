# How a document becomes PDF/A

Status: **standing** — a walk, not a reference. Read by: a student, or a new contributor, who has
followed [how a page lands on the screen](how-a-page-lands-on-the-screen.md) and now wants to follow
what the program does when a person asks for a document *archived*: the profile that answers its
refusals in advance, the validator's verdict, the decision taken at each requirement the document
fails, the remedy that carries the decision out, the second look at the output, and the report that
says what was done. `doc/crate-map.md` says what each crate is responsible for; this says what
happens **in order**.

**It describes the converter as `pdf-archive-convert` and `pdf-archive` hold it now**, RFC 0014
(`doc/rfc/0014-a-profile-answers-each-site-in-order-and-states-what-it-could-not-keep.md`,
adopted in the owner's answer A706) included: an ordered `try` list per site, a page appended to
state what a loss took, a profile that names a shipped one as its `base`, and the operator's own
profiles offered beside the shipped ones. Stage 1 and stage 3 are where those stand.

**This document is checked and it is also allowed to be wrong, and those two facts are the reason
for its last section.** `tools/conformance/tests/teaching.rs` holds every path and every
`file::name` pair it writes to a file that exists and a name the file contains, and every ADR it
cites to a record. It cannot hold a *sentence* true: when a round moves a stage, the sentence about
the stage is the round's to redraw. Each diagram below ends with a **Maintenance note** that says
which files and records it depends on, so the round that changes one knows which diagram it has
made stale.

**One rule about quotation runs through all of it.** ISO 19005-2 and ISO 19005-4 are licensed to a
single reader, so nothing in this tree quotes them — not the code, not the profiles, not this walk.
A requirement is named by the identifier `pdf-archive` gives it (`fonts/font-programs-embedded`)
and cited by section; the owner's copies of the text are kept outside the tree, where a reader opens them. ISO 32000-2 is cited the usual
way, with a `§`.

## The running example

A one-page invoice, the least a document needs to exercise every stage: a filled rectangle and a
line of text in `DeviceRGB`, the text set in `Helvetica` with no font program embedded, a 2×1 image
with `/Interpolate true`, and a free-text annotation saying *Paid in full* whose producer wrote its
default appearance string (Table 177 makes `/DA` required) but no appearance stream. There is no
output intent and no XMP packet.

```text
1 0 obj  << /Type /Catalog /Pages 2 0 R >>
3 0 obj  << /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Annots [7 0 R]
            /Resources << /Font << /F1 5 0 R >> /XObject << /Im1 6 0 R >> >> >>
4 0 obj  stream
           q 0.8 0.2 0.2 rg 72 640 200 30 re f Q
           BT /F1 18 Tf 0 0 1 rg 72 700 Td (Invoice 2026-10) Tj ET
           q 40 0 0 40 300 640 cm /Im1 Do Q
5 0 obj  << /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>
6 0 obj  << /Type /XObject /Subtype /Image /Width 2 /Height 1 /ColorSpace /DeviceRGB
            /BitsPerComponent 8 /Interpolate true … >>
7 0 obj  << /Type /Annot /Subtype /FreeText /Rect [72 560 300 600] /F 4
            /Contents (Paid in full) /DA (/Helv 12 Tf 0 g) >>
```

The request is one command line, and the walk follows it:

```text
quorra-transform archive invoice.pdf --to 2b --profile at-least-a-scan -o invoice-2b.pdf
```

Every string quoted from the report below was read off that run; the output it wrote, held to
PDF/A-2b by veraPDF as well as by this tree's own validator, passes. The same file converted with no
profile is **refused**, with exit status 4 and the line

```text
refused: graphics/image-interpolation-is-off (ISO 19005-2 section 6.2.8.1): not done, because it
loses something nobody authorised: … --authorise image-smoothing allows it
```

— which is the whole design in one sentence: the converter knew the remedy, the remedy loses
something, and nobody had said that loss was acceptable.

## The whole walk

Five stages. The first is *asking*: a profile is a refusal answered in advance, read by the caller
and handed in as data. The second is *judging*: the validator holds the document to the target, and
every requirement it fails gets one decision. The third is *doing*: the decisions become rewrites of
the document's objects, a removal, a fact the operator supplied, or a page appended. The fourth is
*checking*: the output is validated again, and where the conversion built content no earlier pass
saw it is converted once more, or in rounds where a requirement fails at more places than one check
lists; where only its fonts stop it, it is converted with those fonts written from the outlines the
window drew; and where the file still fails a row whose site may keep its page as a picture, it is
written again with that picture; and where all of that made no file, and the profile takes it, the
document is written as a new file of one picture a page. The fifth is *telling*: the report, for a person and for a program,
and the file's own history.

```mermaid
flowchart TD
    ASK["quorra-transform archive --to 2b --profile at-least-a-scan<br/>or a window's archive command"]
    PROFILE["stage 1: the profile, read and checked<br/>pdf-archive-convert/src/profiles.rs, pdf-archive-convert/src/config.rs, pdf-archive-convert/src/toml.rs<br/>ADR 1942, ADR 1954"]
    PLAN["ArchivePlan: target, each site's own answer, remedies, tools<br/>pdf-archive-convert/src/lib.rs"]
    CHECK["stage 2: the verdict, then one decision per failure<br/>pdf-archive/src/lib.rs, pdf-archive-convert/src/decision.rs, pdf-archive-convert/src/prepare.rs<br/>ADR 0947"]
    COPY["conforms, structure as written, nothing to cut, no unmet claim: copied byte for byte"]
    REFUSE["a decision that does not proceed: refused by name, nothing written"]
    NOSOURCE["a source with none of its pages, a declined structure, an unstatable loss,<br/>a source asked attached whole and not attached:<br/>Err(Refusal::HoldsNoPage) for no page, else Reconstructed; exit 4, nothing written<br/>ADR 2670, ADR 2502, ADR 2596, ADR 9166"]
    APPLY["stage 3: the remedy<br/>pdf-archive-convert/src/rewrite.rs and the remedy modules<br/>ADR 0927, ADR 1014"]
    SETTLE["stage 4: the output held to the target, and settled<br/>pdf-archive-convert/src/settle.rs, pdf-archive-convert/src/redrawn.rs, pdf-archive-convert/src/as_pictures.rs<br/>ADR 2534, ADR 9856, ADR 9870, ADR 9901, ADR 11577"]
    REPORT["stage 5: the report and the file's history<br/>pdf-archive-convert/src/report.rs, pdf-model/src/xmp.rs"]
    TOOLS["a pass that needs an external program returns the request; the caller runs it and converts again<br/>pdf-transform/src/executor.rs"]

    ASK --> PROFILE
    PROFILE -->|"Contribution::read"| PLAN
    PLAN -->|"pdf_archive_convert::convert"| CHECK
    PLAN -->|"before or beside the decisions"| NOSOURCE
    PLAN -->|"a rebuilt structure would carry a stream §7.6's decryption refused<br/>ADR 9135"| REFUSE
    CHECK -->|"Verdict::Conforms and nothing to cut"| COPY
    CHECK -->|"conversion.proceeds() is false"| REFUSE
    CHECK -->|"every decision proceeds"| APPLY
    APPLY --> SETTLE
    APPLY -->|"a stream §7.6's decryption refused would be written"| REFUSE
    SETTLE -->|"does not stand"| REFUSE
    SETTLE -->|"stands: written to the sink"| REPORT
    COPY --> REPORT
    REFUSE --> REPORT
    REPORT -->|"report.requested not empty"| TOOLS
    TOOLS -->|"the next pass, with the results"| CHECK
```

**Maintenance note.** Depends on: `crates/pdf-archive-convert/src/profiles.rs`,
`crates/pdf-archive-convert/src/config.rs`, `crates/pdf-archive-convert/src/lib.rs`,
`crates/pdf-archive/src/lib.rs`, `crates/pdf-archive-convert/src/decision.rs`,
`crates/pdf-archive-convert/src/prepare.rs`, `crates/pdf-archive-convert/src/rewrite.rs`,
`crates/pdf-archive-convert/src/settle.rs`, `crates/pdf-archive-convert/src/report.rs`,
`crates/quorra-transform/src/bin/quorra-transform.rs`, `crates/pdf-archive-convert/src/toml.rs`,
`crates/pdf-transform/src/executor.rs`, `crates/pdf-model/src/xmp.rs`, ADR 0927, ADR 0947, ADR
1014, ADR 1942, ADR 1954, ADR 2502, ADR 2534, ADR 2596, ADR 2670, ADR 5725, ADR 9102, ADR 9135, ADR 9166, ADR 9856, ADR 9869, ADR 9870, ADR 9901 and ADR 11577.
Redraw it when a stage is added
or two merge, when an output is written without
being validated again, or when `convert` starts a process of its own. The rule it draws — **nothing is
changed that no failed requirement asked for, and no file is written that does not conform** — is
ADR 0947's, and it is the one to keep true above all.

## Stage 1 — the profile, read and checked (`pdf-archive-convert`)

**Question answered:** how does a person say, before the run, what the conversion may lose — and
who reads what they said?

A conversion runs unattended — in a batch, in a window that should not stop to ask — and a refusal
would mean somebody has to come back. RFC 0007's reframe is that **a refusal is a question the
converter asks, so its answer can be written down in advance**, in a file. That file is a *profile*.

1. **Where the text comes from.** `at-least-a-scan` is one of the profiles this program ships:
   `crates/pdf-archive-convert/src/profiles.rs::SHIPPED` holds each one's name and its text, compiled in
   from `doc/profiles/` by `include_str!`, so a profile named by its name works wherever the program
   is installed, and the command line and a window offer the same list (ADR 1954;
   `crates/viewer-host/src/archiving.rs` is the window's side). A name a profile had before goes on
   naming it: `profiles.rs::current_name` resolves it wherever a name is read, and the caller says
   the present name once (ADR 9845). `--config <file>` names the
   operator's own instead; `crates/quorra-transform/src/bin/quorra-transform.rs::configuration_text`
   reads one or the other and refuses both at once. A window offers the operator's own profiles
   beside the shipped ones from a directory a host names (`archiving.rs::offer_profiles_from`):
   `crates/pdf-archive-convert/src/profiles.rs::operators_profiles` reads its `.toml` files when the
   archive's steps open, never at launch, under a bound on how many and how long, and offers only those
   that read at all six targets and state a name no other profile states. After them stand the person's
   own, out of a folder beside their settings: each is a profile with the answers they gave in that
   dialogue and asked to keep (`crates/viewer-host/src/archiving/own.rs`, ADR 11697). An operator's file may
   name a shipped profile as its `[profile] base` and state only the sites it answers
   differently: `crates/pdf-archive-convert/src/base.rs` merges the two files' tables before
   either is checked, a site the file names being wholly the file's, one level deep only. **The file is read by the caller**, never by
   the library: `convert` opens no path, reads no clock and starts no process, so the configuration
   reaches it as data, exactly as the document's own restrictions' `Policy` does.
2. **The text becomes rows.** `crates/pdf-archive-convert/src/toml.rs::parse` reads the small
   fixed subset of TOML a configuration is written in, and
   `crates/pdf-archive-convert/src/config.rs::Configuration` is what `Configuration::read` makes
   of it, against the one target the run asks for. A `[profile]` table names the profile and its
   one sentence, and its `default` may only be `stop` — a default of anything else would authorise
   a loss at every site at once. A loss no one site takes, such as `unmapped-structure-type` or
   `associated-file-relationship`, which a PDF 2.0 source written at part 2 pays under its new
   header, or `later-construct`, which it pays for any other key PDF 2.0 added that nothing restates (ADR
   11581), or `program-redrawn`, one act answering whichever row of a font's failed (ADR 9921), is a
   key of that table too, and so is `or-else-to`, the target to try where the one
   asked for refuses: `Configuration::fallback`, which the command line reads as it reads its own
   `--or-else-to` flag, the flag outranking it, while the plan still names one target (ADR 9016).
   `unopenable-source` is the one key there about no loss: `envelope` asks for a page of facts with the file
   inside where the source gives nothing to convert, and no shipped profile writes it (ADR 10022).
   `document-as-images` is the key of the last step of all, a whole document written as pictures where no
   answer made a file, and of the shipped profiles `at-least-a-scan` alone writes it (ADR 11577).
   Each `[site."<requirement>"]` table is one row:
   `site_identifier` holds the name to a requirement `pdf_archive`'s tables define, `site_remedy`
   to the words of `crates/pdf-archive-convert/src/config.rs::Kind` (`stop`, `discard`,
   `preserve`, `derive`, `supply`) or to `append-statement`, a step word of
   `crates/pdf-archive-convert/src/config/steps.rs`, and `check_rows` to the keys and tools the
   remedy needs. **A row answers in order**: `try = [...]` lists the steps
   (`crates/pdf-archive-convert/src/config/steps.rs`), and `remedy` with `on-failure` is the
   two-step list written the older way. Each step is resolved against the target when the file is
   read: one the target refuses by name is passed over and listed with its sentence, which is what
   lets one line serve six targets, and a list no step of which the target admits is an error
   then and there. What is carried out is two steps per object — a keeping step, then `stop`,
   `discard` or `append-statement` for each object it could not keep — at the rows whose keeping
   step reports per object; a second step anywhere else is refused by name. **After those comes the
   picture**: `picture:page`, the last step of any row a page of its own can answer, keeps the page as
   the image the window drew, and is asked only where every step before it failed. Its text lies under it,
   so PDF/A-2u takes it too; at PDF/A-2a a page without its tags does not conform, and the step is passed
   over there (ADRs 9870, 9981). At the
   four rows that forbid an annotation's subtype it stands after the marks' own page and before the
   annotation is dropped (ADR 9871). A row
   qualified `.target."4f"` wins its site over the unqualified one whatever order the file wrote
   them in. A site the target does not bind is not an error — the refusal never arises there —
   which is why one profile serves all six targets. The exception is a `preserve` that keeps
   something of the producer's as an embedded file, which only PDF/A-4f and PDF/A-4e hold: it is
   an error at the four other targets. `attach-source = true`, at the signatures' or the
   permissions' `preserve`, asks the source attached whole, and `config.rs::check_source_row`
   refuses it by name at 2a, 2b, 2u and 4 (ADR 9166, ADR 9167); a file asking it reads at two
   targets only, which is why no shipped profile asks it and the command line, reading a file at
   all six first, cannot carry it out. The packets, the XFA resource, the XFDF values, the
   transfer functions and the halftone entries kept as files are refused the same way
   (`config.rs::attaches_the_producers_own`, ADRs 9407, 9431, 9447, 9471), which is why
   `keep-everything` states its transfer-function and halftone rows qualified `.target."4f"`
   and `.target."4e"`, and `stop` unqualified.
3. **The rows become the plan's inputs.**
   `crates/pdf-archive-convert/src/profiles.rs::Contribution` splits the configuration into what a
   conversion consumes: `stopped`, a `crates/pdf-archive-convert/src/site_answers.rs::SiteAnswers`
   holding for each site the losses its own row admits and the sites answered `stop`. **An answer
   belongs to the site it is written at** (ADR 9869): a `discard` admits what
   `config.rs::loss_sites` says that site costs, there and nowhere else, so a row accepting a loss
   answers no other row that costs the same one. Two losses are asked of a row of their own whichever site
   needs them: `overprint-mode`, and `unknown-character`, a code the file names no character for (ADR 10021). A forbidden-annotation row's `discard` takes the
   annotation where no page carries its marks (ADR 8942); the encryption row's `preserve` is the
   same removal with its claim kept where its `record` names (ADR 9062); and the signature row's
   takes `signature-assertion` at every target, as its loss is asked there, and keeps what each
   signature stated where its `record` names (ADR 9134). `authorised` holds the few losses that
   belong to no site. `elsewhere` names each site the file leaves unanswered for a loss it takes at
   another, and the command line and the window print the line to add, once. A site left out of a file is a
   refusal nobody wrote, so a shipped profile that pictures a page answers every site a picture answers,
   and a test in `config.rs` finds one that does not (ADR 10017). Beside them stand the departures,
   the form answers, the per-object `annotation_flags` answers, the `derive`, `supply` and
   `preserve` rows (among them the permissions row's, which takes nothing a reader saw — no
   processor can consult a handler §12.8.6 does not define — and names each removed handler where
   its `record` asks, ADR 9167), the `resolutions` (the `preserve` rows that fetch what a stream keeps outside
   the file), the tools they declare, the `press` the profile names by path (which
   takes the loss `press-assumed` by being named, ADR 9846), and `unbuilt` — the
   sites the profile answers with a remedy this version does not carry out, which
   the command line names on its error stream so an operator sees the intent was read. A
   transfer-function row's `preserve` keeps the function as a file (ADR 9431), and its `evidence`
   key has `drawn_twice.rs` draw each page the function reached with it and without it first; beside
   any other remedy the key is refused by name (ADR 9817).
   `crates/quorra-transform/src/bin/quorra-transform.rs::archive_plan` folds them, and each
   `--authorise` flag, into one `crates/pdf-archive-convert/src/lib.rs::ArchivePlan`. A loss a flag
   names is accepted at every site, the stopped ones too, since the flag is a person speaking after
   the file.

The example's profile answers three of the invoice's sites, each with `discard` first. Two of them
are these:

```toml
[site."graphics/image-interpolation-is-off"]
try = ["discard", "picture:page"]

[site."fonts/font-programs-embedded"]
try = ["discard", "picture:page"]
```

The first admits `image-smoothing` at its site. The second admits every loss the font row can incur,
among them `machine-face`: a font the window drew from a face of this machine's is embedded from that face
under every profile, and only where its licence or its form bars it does the one this program ships go in,
at that loss (ADR 10018). Where
neither `discard` answers, the page is kept as its picture (ADR 2516, ADR 9870). The invoice needs no
picture, and its font row incurs no loss: its `Helvetica` is embedded from the face this program ships, a statement rather than a loss. **A profile
is a lower bound on what a conversion may lose, never an instruction to lose it** (ADR 1942): a
`discard` at a site the document meets does nothing. The third is `annotations/appearance-dictionary-present`, which with
`forms/need-appearances-absent-or-false` authorises `stand-in-face` and `field-appearances`, losses
a decision takes only where a constructed appearance is set in a stand-in face, for a font the form
does not define or one with no codes for some of the value (ADR 11156), or a field's toggle
is left without its state's mark. Those two sites authorise `undrawn-annotation` beside them, for an
annotation nothing says a mark for (ADR 11579). The invoice's free text names `/Helv`, a face the second conversion embeds, so its
appearance is `Stated` and takes neither loss.

```mermaid
flowchart TD
    SHIPPED["profiles.rs::SHIPPED<br/>doc/profiles/at-least-a-scan.toml, compiled in"]
    OWN["--config file: the operator's own"]
    TEXT["configuration_text: one or the other, read by the caller"]
    PARSE["toml.rs::parse: the fixed subset"]
    BASE["base.rs: a shipped profile under the operator's file, one level"]
    READ["Configuration::read against one target<br/>site_identifier, site_remedy, check_rows; qualified rows win<br/>try = [...] resolved per target, the picture last, pdf-archive-convert/src/config/steps.rs"]
    CONTRIB["Contribution::read<br/>stopped (each site's own losses and stops), authorised, elsewhere, departures, forms, annotation_flags, derivations, supplies, preservations, resolutions, unbuilt, tools, press"]
    FLAGS["--authorise, --font, --output-intent-profile, --no-substitute"]
    PLAN["archive_plan: one ArchivePlan, data only"]

    SHIPPED --> TEXT
    OWN --> TEXT
    TEXT --> PARSE --> BASE --> READ --> CONTRIB --> PLAN
    FLAGS --> PLAN
```

**Maintenance note.** Depends on: `crates/pdf-archive-convert/src/profiles.rs`,
`crates/pdf-archive-convert/src/config.rs`, `crates/pdf-archive-convert/src/toml.rs`,
`crates/quorra-transform/src/bin/quorra-transform.rs`, `crates/viewer-host/src/archiving.rs`,
`crates/pdf-archive-convert/src/config/steps.rs`, `crates/pdf-archive-convert/src/base.rs`,
`crates/pdf-archive-convert/src/lib.rs`, `crates/pdf-archive-convert/src/decision/fonts.rs`,
`doc/profiles/at-least-a-scan.toml`, `doc/profiles/`, ADR 1942, ADR 1954, ADR 9016, ADR 9062, ADR 9134, ADR 9166,
ADR 9167, ADR 9407, ADR 9431, ADR 9447, ADR 9471, ADR 9554, ADR 9817, ADR 9845, ADR 9846, ADR 9869, ADR 9870, ADR 9871, ADR 9921, ADR 10017, ADR 11577 and ADR 11697, `crates/pdf-archive-convert/src/site_answers.rs`, `crates/viewer-host/src/archiving/own.rs`. Redraw it when a row carries out more than two steps per
object, when a profile can state a `default` other than `stop`, when a remedy word joins `Kind`,
when a base may name a base, when a step may follow the picture anywhere but at the four
forbidden-annotation rows, or when the library starts reading the file itself.

## Stage 2 — the verdict, and one decision per failure (`pdf-archive`, `pdf-archive-convert`)

**Question answered:** which requirements does the document fail, and what does the converter do
about each one?

`crates/pdf-archive-convert/src/lib.rs::convert` is the converter's own entry (ADR 5725): it
opens the source and asks the policy through `crates/pdf-transform/src/lib.rs::open_and_consult`,
as every verb of the seam is asked, and runs `run_pass` as `Pass::Source`. Before
anything is judged, `refuse_a_document_holding_none_of_its_pages` refuses a source whose page tree
counts pages and holds none (ADR 2670), and `refuse_a_document_of_no_page` one whose tree counts none; `rebuild_a_declined_structure`, between the two, asks whether the
source states its catalog and page tree at all; one that does not is refused unless the profile
authorised `recovered-structure`, and then the conversion goes on over the structure this reader
recovered (ADR 2502). A file with nothing to convert, by one of these or because its password or its certificate's key is missing, its
encryption is by no method this program knows or it is no PDF, stays refused; where the profile asks and the target is 4f, `crates/pdf-archive-convert/src/envelope.rs`
writes beside that refusal a one-page file that says what arrived and holds it, never opening it again (ADRs 10022 and 10627). A rebuild whose file would carry a stream the source's §7.6 decryption
refused is the document's refusal by name, as stage 3's is: the `Declined` goes into the report's
`refused` list, nothing is written, and the conversion returned decides nothing, since there is no
rebuilt document to decide over (ADR 9135).

1. **The validator is the reading.** `crates/pdf-archive/src/lib.rs::check` holds the document to
   the target: one `crates/pdf-archive/src/examination.rs::Examination` walks the content once for
   every requirement that needs it, and every requirement `table::binding` yields for the target
   becomes a `crates/pdf-archive/src/report.rs::Judgement` whose `Outcome` is `Met`, `Failed` (with
   its places), or one of three ways of *not* being checked — and those are named in the verdict,
   never dropped. That walk has bounds of its own, and one that stopped it is a cut the report
   prints as "not fully read" beside the verdict, since what lies past it was judged by no
   requirement (ADR 9583); a bound of the content reader's own on one stream is such a cut (ADR 10273). A failed place may carry the ecosystem's tolerance of it (`Finding::tolerated`:
   a later edition of the base standard admits it, or another validator passes it, ADR 7509). That
   is evidence about other readers and not about the standard, so neither the verdict nor `decide`
   reads it, and a tolerated failure is decided like any other; the decision carries it into the
   report as it was found (`report.rs::Tolerated`, `Decided::tolerated`, ADR 7789). PDF/UA's
   reading is held the same way: a source that does not meet the part it claims has the claim cut
   over `pdf_model::pdfua::Unshown::PartNotMet`, which carries the findings and their tolerances
   (`pdfua::Shortfall`, ADR 7853) and cuts a tolerated one as any other. **Nothing in the converter re-reads ISO 19005**; a requirement the validator
   cannot see is one the converter cannot answer. The invoice fails eight of the requirements
   PDF/A-2b binds and meets 154. **What a repair edits then has a number.** Every rewrite of stage 3
   finds its object by number, and ISO 32000-2 §7.3.10 lets a file write the same dictionary inside
   the array or entry that holds it. So where the source fails,
   `crates/pdf-archive-convert/src/numbered.rs::numbered` gives a number to each such dictionary a
   failed requirement's repair has to find (an annotation, a field, a chained action, a structure
   element, a font, a graphics state, a file specification), writes an annotation's `/F 2.0` as the
   integer it spells, and everything below reads the document
   that results, judged again (ADR 9853). §7.3.10 also lets an object hold nothing but a reference to
   another, so the same step makes every reference name the object that holds the value, and a repair
   takes one step wherever the file took several (`crates/pdf-archive-convert/src/numbered/links.rs`, ADR 10388); a requirement the numbering itself met on its way, a missing
   file identifier for one, keeps the source's judgement (ADR 9924). The invoice has none, and is read as it is.
   Before that, content that nests `q` past the 28 levels PDF/A-2 admits has its deep part put into form
   XObjects (`crates/pdf-archive-convert/src/nesting.rs::unnested`, ADR 10629), which draw the same, and the document is judged again.
   Two more such steps follow. A transfer function is written into the grey and RGB colours it decides
   (`crates/pdf-archive-convert/src/carried_transfer.rs`, ADR 11618), and at part 2 the data of an XFA form that goes is filed where
   Annex D puts it (`crates/pdf-archive-convert/src/form_data.rs`, ADR 11619).
2. **A source that already conforms is copied, not rewritten** — where its verdict is `Conforms`,
   its structure was read as written (no `recovered-structure`), `copied_whole` finds nothing in
   its trailer the archive may not carry, and it claims no PDF/UA conformance it does not meet
   (`accessibility::unshown`). `copy_the_source` then writes its bytes unchanged: a rewrite of a file that needs nothing can only lose, and the first thing it would
   lose is the byte range a signature covers. A conforming source that fails one of those
   conditions goes through the decisions like any other.
3. **What every decision needs is worked out once.**
   `crates/pdf-archive-convert/src/prepare.rs::Prepared` holds one `Result<_, Because>` per
   construction the decisions may call for — the output intent and which shipped profile it embeds
   (`shipped_for`), the XMP packet, the substitute faces, the appearance streams, the pages
   preserved — so that **a decision that cannot be carried out is a refusal rather than a plan**.
   What it is asked for is worked out first, by `FailedRows::of`: the failed rows, with the device
   row an output intent is prepared as wherever the conversion writes device colour the input did
   not use, and whether an appended page needs that intent (ADR 8768). `Prepared::of` then calls
   the phases the rest read from, in the order each reads the one before (ADR 8789):
   `Destinations` (the destination profiles, the intent and the press), `Surveyed` (the one walk
   of the content streams, where anything asks for it), `Definitions` (the resources defined, and
   the font row a definition raises), `StreamRepairs` (the
   repairs of content streams, each made over what the ones before it left in one
   `crates/pdf-archive-convert/src/content_edits.rs::ContentEdits`, ADR 9855), `ColourDefaults`,
   `PacketEdits` (the XMP packet's editors), and
   `AnnotationReads` (the section 6.3 removals and what reads them, none taking an object number,
   so all prepared ahead of the additions that do, ADR 8847); and, where they always stood among the
   additions, `NamedLosses` (the losses the packet's history names, each but ADR 9818's a condition of its rewrite)
   and `SettledRepairs` (the damaged data and the reals, settled once the photographs are known),
   both reading one `Reads` (ADR 8871); and four more reading the same `Reads`, none taking an
   object number either: `FormReads` (the form's `/NeedAppearances` and `/XFA`, and the reference
   `XObject`s kept), `HistoryReads` (the packet's incomplete history entries cut, the information
   rows read against what that leaves, and the parent tree rebuilt), `FontRestatements` (the
   identity `CIDToGIDMap` and the font maps as read) and `NumberlessReads` (the structure tree's fence,
   the action trees, the external data and the `/ActualText` entries), where the first and the last
   each take in one read from beside an addition, which moves no number (ADR 8879).
   Where a construction was held back only by a loss nobody authorised, `Prepared` says so beside
   its refusal, and the row is that loss unauthorised rather than a refusal: the `/DefaultCMYK`
   that would have its overprint mode written 0 is the case (`cmyk_modes_unauthorised`, ADR 6774).
   A construction states what it costs as well: the part 2 `DeviceN` `/DefaultCMYK` built in its
   place says whether a mark it answers is painted under overprint mode 1, which §8.6.7 does not
   apply to that space, and its row then names `overprint-mode` beside `cmyk-by-formula`, one
   decision authorised whole or not at all (`DefaultCmyk::modes_lost`, ADR 6798). So does a Type 1
   program restated to follow its format: where it wrote a three-stem hint as the three zones it
   declares, its row, mechanical otherwise, takes `counter-control-hint`
   (`type1_format::Followed::drops_counter_control`, ADR 7445), and where it wrote a `BlueScale`
   past the format's limit within the limit, its row takes `content-as-drawn`, since only a
   rasterizer that hints reads the value and this reader draws the program without its hints
   (`type1_format::Followed::restates_blue_scale`, ADR 8805); and so does an sfnt program's:
   where it wrote a Macintosh Roman format 6 `cmap` subtable with the entries its bytes hold, in a
   program only fonts reaching their glyphs through a `/CIDToGIDMap` stream embed, its row takes
   `unheld-cmap-entries` (`sfnt_format::Followed::leaves_cmap_entries_unheld`, ADR 8333). Where such a row failed at a
   damaged program no page shows text with, the program leaves its descriptor and the row takes
   `unshown-damaged-program` (`unshown_programs::found`, ADR 9815), unless every page naming the font
   is kept as a picture and the font leaves with them, which is no loss of its own
   (`unshown_programs::all_gone`, ADR 9874). So does
   the resources row's: where it defined a colour space, pattern or shading name nothing defines
   as what this reader drew for it (the `DeviceGray` it drew the colours in, a pattern whose cell
   marks nothing, a mesh of no triangles), its row, mechanical otherwise, takes `content-as-drawn`
   (`reader_resources::ReaderResources::defined_as_drawn`, ADRs 8733 and 8773). A format
   row's restatement is made
   from the program as written, wherever it is written: the metrics route's copies, and the
   programs the notdef-glyph route writes at numbers of their own, are restated too, and written
   over that route's at the same number last (ADRs 7621 and 7725).
   Each is made for its own rows whatever another row decides: a refusal elsewhere neither
   withholds a row's construction nor answers for it, so a row's decision is the same under every
   target that binds it the same way (ADR 6597). The substitute faces are prepared from a survey
   that also reads the appearance streams the conversion will construct, built once ahead of them
   by `constructed_ahead` wherever they name a font the document holds, so a glyph only a
   field's value shows is in the subset cut for its `/DR` font (ADR 6629). A font the construction
   writes itself into such a stream, a face of this machine's beside the `/DR` font among them, is
   read there as no font, since no rewrite of the document's objects reaches it (ADR 6686).
   The substitution is also the construction of a row other than the font row's: a `CIDFont`
   whose `/CIDToGIDMap` is a name other than `Identity` is written by it as the nothing the window
   drew, so `fonts/cid-to-gid-map-present` asks for it, and that row's sites are worked out after it
   from the fonts it wrote, its refusal being the row's (`sites::cid_to_gid_maps`, ADR 7382).
   `crates/pdf-archive-convert/src/remedies.rs::Remedies` does the same for the `derive`,
   `supply` and fetched `preserve` rows, and a row whose program has not run yet is a request
   returned to the caller rather than a process started here.
4. **One decision per failed requirement.** `decide_every_failure` walks the failed judgements,
   and the requirements the source met that the file to be written would fail
   (`raised_judgements`), and skips a requirement the caller departed from. Each is answered from
   the first of four places that has an answer: what the file itself settles
   (`decided_by_the_file`), the pages a `derive` row appended (`appended_pages`), the operator's
   answer to a requirement the table would refuse (`configured`), and last
   `crates/pdf-archive-convert/src/decision.rs::decide`, one chain (`decision_for`). A row whose
   loss each document decides, at a site whose profile asked that loss stated, is decided by the
   same chain before the rest: where its decision takes the loss, `Prepared` is made again with the
   loss known, so the page it composes lists the row, and the walk then decides every requirement
   over that preparation (`losses_decided_per_document`, ADR 6973). A page listing every loss lists
   none of the rows the passes below meet at no cost: `Prepared` asks their predicates before it
   composes the page (`rows_met_at_no_cost`, ADR 9553). `decide` takes the validator's
   report, the failed judgement, the plan with the operator's answers, of which it reads what the
   failing row's own site admits (`ArchivePlan::authorised_at`, ADR 9869), and
   `Prepared`, so its answer depends on this document and not on the identifier alone. It first
   answers the rows a page photograph or a written repair settles, from what `Prepared` built;
   then a requirement the serializer meets by construction (`WRITER_EMITS`) is a whole-file
   rewrite, except where the failure is inside a content stream; then a row in `REMEDIES` takes
   that row's `Answer`, a compound requirement taking the most constraining of its parts'
   answers (`decide_as_underlying`); only a requirement with no `REMEDIES` row is looked up in
   the refused-by-name rows (`refused_by_name_rows`), and one in neither is refused as not built
   yet. Whatever the table answered, `decide` then asks `Prepared::unrecorded` of the rewrite the
   answer names: a rewrite that `crates/pdf-archive-convert/src/prepare/named_rewrites.rs::NAMED_HERE` lists, and whose
   `xmpMM:History` entry this document's packet will not take, is `Refused` with that reason however
   the row reached it, because several rows route on a preparation of their own rather than through
   `Prepared::obstacle` (ADR 9278). Six rewrites stand without the entry, named in the report as
   absent from it, because the refusal would cost the document's holder more than the entry does:
   a language tag kept, a damaged program no page shows, a destination profile, a transfer function
   kept as a file, an annotation hidden only under the pointer, and a font's map written again that leaves a character out (`Prepared::absent_from_the_history`,
   ADR 9818). Before a document is refused for that want, `with_a_packet_that_takes_the_history` asks
   for a packet that can take the entry: a history that says nothing is replaced by a sequence, and
   otherwise every decision is taken again with a fresh packet in the producer's place, which stands
   only where the profile's own answer for a packet that cannot be kept lets it (ADR 9854). And where the profile answered the row's own site `stop`, a loss accepted for the
   whole document is unauthorised here (`as_the_site_was_answered`, ADR 9554). **Then the pictures**:
   `with_the_pictures_last` takes the decisions with no picture first. Where a row does not proceed and
   its own site ends in `picture:page`, `pictured_until_answered` takes them again with that row's pages
   photographed, and again for each row those pictures leave unanswered, and `with_the_fewest_pictures`
   gives back each picture another row's made needless, the row on the most pages asked first. Each asking
   is a preparation of its own, so both are bounded, and the report names the rows that kept their pictures
   unasked (`MOST_GIVEN_BACK`, `MOST_TURNS`, ADR 9923). Which pages hold an object is asked in one place
   for every kind of object, a shading's function or a form or an image: the pages that draw with it
   become pictures, and a page that only names it keeps its content and loses the name
   (`crates/pdf-archive-convert/src/fenced/held.rs`, ADR 11609). Each page
   is drawn once for the whole conversion and kept compressed
   (`crates/pdf-archive-convert/src/fonts/photographed/kept.rs`, ADR 10059), a large one in several pictures
   that meet (`crates/pdf-archive-convert/src/fonts/photographed/pictures.rs`, ADR 9978), and its text is laid
   under it, invisible, in the pieces the page shows
   (`crates/pdf-archive-convert/src/fonts/photographed/pieces.rs` and `text_layer.rs`, ADRs 9981, 10061), each code as the
character the file states for it (ADR 10173). All
   these decisions, and those of the search for fonts, draw on one count
   (`crates/pdf-archive-convert/src/decisions.rs`, ADR 9983), with one beside it for the PDFs embedded in the
   document (ADRs 10062, 10070). A picture draws the marks of a forbidden
   annotation too where the page could not be kept without them, or where no appended page could be
   written to carry them (`marks_to_take_along`, ADR 9871). What was tried and why it did not answer
   goes into the report (`report.rs::Tried`, ADR 9870). A document no
   row of which wants a picture takes its decisions once. The three tables are per-family slices under `crates/pdf-archive-convert/src/decision/`;
   `REMEDIES` and `WRITER_EMITS` are concatenated into one array each, and the refused-by-name rows
   are read through the slices, because a `Because` can carry the error behind it and so is not
   `Copy`, which the concatenation needs (ADR 6653). A
   sequence of passes then rewrites the decided rows whose requirement another row's remedy
   already meets, or that the file meets at no cost: `met_by_the_replacement`,
   `met_by_an_earlier_edit` (a describing row whose every property an earlier cut of the same
   packet took out, such as a discarded container's, takes that cut's decision, ADR 8653),
   `met_by_the_restatement`, `met_by_the_retyping` and `met_by_the_normal_again` in `lib.rs`,
   three in `crates/pdf-archive-convert/src/actions.rs` (`met_by_the_removal`,
   `met_by_resetting_nothing`, `met_by_triggers_that_never_fire`),
   `crates/pdf-archive-convert/src/relocated_by_default.rs::met_by_the_relocation`, and two in
   `crates/pdf-archive-convert/src/hidden_for_good.rs` (`met_by_removing_nothing_shown`, and
   `met_by_removing_nothing` where every annotation the flag row names keeps its marks, ADR 8621).

The answer is a `crates/pdf-archive-convert/src/decision.rs::Decision`, and its six variants are
six different things rather than six degrees of one:

| variant | what it means | the invoice |
|---|---|---|
| `Mechanical` | a rewrite that loses nothing | the file identifier, the identification schema in a new XMP packet |
| `Stated` | a rewrite that writes down an interpretation the standard defines, with the sentence a person is owed | the sRGB output intent; Liberation Sans for `Helvetica`; the free text's appearance stream |
| `Authorised` | a rewrite that loses a named `Loss`, authorised before the run | `/Interpolate false`, the loss `image-smoothing` |
| `Unauthorised` | the same, with a loss nobody authorised — the conversion stops | the same row, with no profile |
| `Configured` | the operator's `derive`, `supply` or `preserve` carried out; its sentence says what it kept, and what went where a `preserve` keeps only part, as the XFDF one, the transfer functions' one and the three halftone rows' ones do (ADRs 9407, 9431, 9447, 9471) | — |
| `Refused` | no file; the `Because` says which kind of *no* | — |

`Because` keeps the kinds of *no* apart, because a person told each has somewhere different to go:
`TheFence` (the fix would edit a producer's content stream or invent a mark, ADR 0816 — no remedy
crosses it, but where the row's site ends in `picture:page` and every page the row fails on was
photographed, the photograph answers the row instead of the fence, ADRs 2516 and 9870, and where every place
it fails at leaves the output with a resource entry no content stream names, the removal does,
ADR 8437; the fence's own exceptions are a closed list of edits under which no mark moves, the
latest an inline image's LZW data written as Flate inside its `BI` … `EI`, ADR 8453),
`NotBuiltYet` (the converter owes it; `NotBuiltYetFrom` is the same *no* carrying the `Cause` —
the font, syntax, XMP or PNG reader's own error the step stopped on, or the refusal of an embedded
file a `preserve` row tried to draw, ADR 8863 — which the report names on a line under the sentence,
ADR 6653), `NotThisTarget` (no conforming file exists for this target: a Level U font showing a code the
file states no character for is one where its row does not accept `unknown-character`, since Level B asks nothing
of extraction, ADRs 8485 and 10021),
`Declined` (the caller asked for the refusal, as `--no-substitute` does, or left untaken the profile
key that lifts it: the census row of a page tree node stating no `/Kids`, declined until the profile
takes `recovered-structure`, ADR 7294) and `AwaitingTool` (this
pass is waiting for a program's result). A `Loss` is one of the named things a conversion can throw
away, each with the word `--authorise` and a profile's `discard` take; `Authorisations` is the set
the plan carries.

Where a font row is all that stops the document, or a page would be photographed for a font, the fonts
are redrawn before that answer is taken: stage 4 says how. If any decision does not proceed after that
(`Conversion::proceeds`), every refused requirement goes into the
report's `refused` list with `describe_decision`'s sentence and nothing is written.

That is the refusal a requirement earns, and not the only one. Four refusals come before or beside
the decision list, as errors from `crates/pdf-archive-convert/src/lib.rs::run_pass`, with a sentence
of their own and the same exit status 4: a source with no page to archive, as `Err(Refusal::HoldsNoPage)`,
whether its page tree counts pages and holds none of them (under every profile and before anything
else is asked, `refuse_a_document_holding_none_of_its_pages`, ADR 2670) or counts none; and three as
`Err(Refusal::Reconstructed)`: a source
whose structure is read only through this reader's recovery, refused unless the loss
`recovered-structure` is authorised and the rebuild accepts it (`rebuild_a_declined_structure`, ADR
2502); and a `recovered-structure`, `page-not-held`, `document-as-images`, `unmapped-structure-type` or `program-redrawn` loss the
profile asked to be stated, or a `signature-assertion` whose `record` names the page where every decision
proceeds, whose statement page cannot be composed, refused with the composition's reason rather than
taken and stated nowhere (ADR 2596, ADR 9134); and a conversion whose every decision proceeds while
a `preserve` asked the source attached whole and the attachments were filed without it
(`Prepared::source_kept` names the site), refused with the attachment's reason rather than carrying
out a removal with the source kept nowhere (ADR 9166, ADR 9167). Where the profile takes `document-as-images`, a refusal of the list, a source whose structure is
declined and a document that cannot be rewritten each lead to stage 4's last step before they stand (ADR 11577). A document that cannot be rewritten at all, or an output that cannot be
written, is `Refusal::Assembly` or `Refusal::Sink`, the error statuses rather than a refusal by name.
A source that does not open at all stops earlier still, in `open_and_consult`, as
`Refusal::PasswordRequired` at status 8, a password wanted (ADR 11065), or `Refusal::Unopenable` at the
error status 2: the file, not the converter, stopped the run, and `Refusal::unopened` names the cause for the report (ADR 6269). A caller
holding several passwords hands them over as a list (`crates/pdf-transform/src/passwords.rs`): each is tried
in its order after the empty one, and a refusal then says how many were tried, never which (ADR 10238). Before any of this,
a person at a terminal has been asked for it, three times at most, and a script never is (ADR 11374).

```mermaid
flowchart TD
    RUN["pdf-archive-convert/src/lib.rs::run_pass"]
    REBUILD["rebuild_a_declined_structure<br/>ADR 2502, loss recovered-structure"]
    CHECK["pdf_archive::check: Examination, table::binding, one Judgement per requirement<br/>pdf-archive/src/lib.rs, pdf-archive/src/report.rs"]
    NUMBERED["numbered.rs::numbered: a number for each direct dictionary a failed row's repair edits,<br/>and every reference made to name the object that holds the value<br/>ADRs 9853, 10388"]
    CONFORMS["Verdict::Conforms, structure as written, copied_whole, no unmet PDF/UA claim: copy_the_source"]
    PREPARED["Prepared::of: one Result per construction, the XMP packet among them<br/>(pdf-archive-convert/src/prepare/metadata.rs::the_packet: one xmpMM:History entry per recorded action;<br/>unless_recorded withdraws a remedy the packet cannot record)<br/>pdf-archive-convert/src/prepare.rs; Remedies::of for derive, supply, fetch"]
    EACH["decide_every_failure: for each Failed or raised judgement, departures skipped"]
    FILE["decided_by_the_file, then appended_pages"]
    CONFIGURED["configured: the operator's answer"]
    DECIDE["decision.rs::decide(input, judgement, authorised and configured, prepared)<br/>photograph and repair answers, WRITER_EMITS, REMEDIES (refused_by_name_rows on a miss), decide_as_underlying;<br/>then Prepared::unrecorded: a NAMED_HERE rewrite whose history entry has no place is Refused, ADR 9278, but for ADR 9818's"]
    MET["met_by_the_replacement, an_earlier_edit, restatement, retyping, normal_again; actions.rs removal, resetting_nothing, triggers;<br/>relocation; removing_nothing_shown, removing_nothing: rewrite rows another remedy meets, or the file at no cost"]
    DECISION["Decision: Mechanical, Stated, Authorised, Unauthorised, Configured, Refused(Because)"]
    REFUSED["report.refused, nothing written"]
    NOPAGE["refuse_a_document_holding_none_of_its_pages<br/>Err(Refusal::HoldsNoPage), ADR 2670"]
    UNSTATED["a stated loss whose page cannot be composed, or a source asked attached that is not<br/>Err(Refusal::Reconstructed), ADR 2596, ADR 9166"]

    RUN --> NOPAGE -->|"holds a page"| REBUILD --> CHECK
    REBUILD -->|"declined, loss not authorised"| DECLINED["Err(Refusal::Reconstructed)"]
    REBUILD -->|"the rebuilt file would carry a stream §7.6's decryption refused<br/>ADR 9135"| REFUSED
    CHECK --> CONFORMS
    RESTATED["losses_decided_per_document: a stated per-document loss taken, Prepared::of again<br/>ADR 6973"]
    CHECK -->|"fails"| NUMBERED --> PREPARED --> RESTATED --> EACH
    EACH --> FILE
    PICTURES["with_the_pictures_last: a row that does not proceed and whose site ends in picture:page<br/>has its pages photographed, and the decisions are taken again<br/>ADR 9870, ADR 9871"]
    DECISION -->|"a row whose site names the picture does not proceed"| PICTURES --> PREPARED
    FILE -->|"None"| CONFIGURED
    FILE -->|"Some"| MET
    CONFIGURED -->|"None"| DECIDE
    CONFIGURED -->|"Some"| MET
    DECIDE --> MET --> DECISION
    DECISION -->|"a stated loss, or the source asked attached"| UNSTATED
    DECISION -->|"any does not proceed, and no picture answers it"| REFUSED
    DECISION -->|"all proceed"| STAGE3["stage 3"]
```

**Maintenance note.** Depends on: `crates/pdf-archive-convert/src/lib.rs`,
`crates/pdf-archive-convert/src/decision.rs`, `crates/pdf-archive-convert/src/decision/`,
`crates/pdf-archive-convert/src/prepare.rs`, `crates/pdf-archive-convert/src/prepare/metadata.rs`,
`crates/pdf-archive-convert/src/prepare/named_rewrites.rs`,
`crates/pdf-archive-convert/src/remedies.rs`, `crates/pdf-archive-convert/src/recovered.rs`,
`crates/pdf-archive/src/lib.rs`, `crates/pdf-archive/src/report.rs`,
`crates/pdf-archive/src/examination.rs`, `crates/pdf-archive/src/table.rs`,
`crates/pdf-transform/src/lib.rs`, `crates/pdf-archive-convert/src/report.rs`,
`crates/pdf-archive-convert/src/accessibility.rs`,
`crates/pdf-archive-convert/src/prepare/colour_and_graphics.rs`,
`crates/pdf-archive-convert/src/actions.rs`, `crates/pdf-archive-convert/src/relocated_by_default.rs`,
`crates/pdf-archive-convert/src/hidden_for_good.rs`,
`crates/pdf-archive-convert/src/prepare/annotations_and_attachments.rs`,
`crates/pdf-archive/src/survey.rs`, ADR 0947, ADR 0816, ADR 2502, ADR 2516, ADR
2596, ADR 2670, ADR 5725, ADR 6269, ADR 6597, ADR 6629, ADR 6653, ADR 6686, ADR 6774, ADR 6798
ADR 6973, ADR 7294, ADR 7382, ADR 7445, ADR 7509, ADR 7621, ADR 7725, ADR 7789, ADR 7853, ADR
8333, ADR 8437, ADR 8453, ADR 8485, ADR 8621, ADR 8653, ADR 8733, ADR 8768, ADR 8773, ADR 8789, ADR
8805, ADR 8847, ADR 8863, ADR 8871, ADR 8879, ADR 9134, ADR 9135, ADR 9166, ADR 9167, ADR 9278, ADR 9407, ADR 9431, ADR 9447, ADR 9471, ADR 9553, ADR 9554, ADR 9583, ADR 9815, ADR 9818, ADR 9853, ADR 9854, ADR 9855, ADR 9869, ADR 9870, ADR 9871, ADR 9874, ADR 9923, ADR 9924, ADR 10388,
`crates/pdf-archive-convert/src/site_answers.rs`, `crates/pdf-archive-convert/src/unshown_programs.rs`,
`crates/pdf-archive-convert/src/numbered.rs`, `crates/pdf-archive-convert/src/content_edits.rs`,
`crates/pdf-archive-convert/src/fonts/photographed/kept.rs`, `crates/pdf-archive-convert/src/fonts/photographed/pieces.rs`,
`crates/pdf-archive-convert/src/decisions.rs`, `crates/pdf-transform/src/passwords.rs`, ADR 10059, ADR 10061, ADR 10062, ADR 10070, ADR 10238 and ADR 11065.
Redraw it when a refusal joins or leaves the routes outside the decision list, when the
decision table stops being one answer per requirement, when a sixth kind of *no* joins `Because`,
when the configured answer stops coming before the table's, when a fifth place answers a
requirement before `decide`, or when the conditions on copying a conforming source change.

## Stage 3 — the remedy (`pdf-archive-convert`)

**Question answered:** how does a decision change the file, and what may it change?

`apply_the_decisions` collects every rewrite the proceeding decisions name (`rewrites_wanted`), and
`crates/pdf-archive-convert/src/rewrite.rs::convert` walks the document through `pdf_syntax`'s
serializer with one `Rewriter` deciding, object by object, what is replaced: the same closure walk
`optimize` uses, except that a changed object is *replaced* so every reference lands on the new one.
Each `Rewrite` variant reaches every place its requirement is about and nothing else — every place
that failed, not the sample of them a judgement carries for the report (ADR 9597) — and its count
of places done becomes the `changed` the report prints as *(1 done)*, with the objects it was
written in (ADR 9594). Nothing in `rewrite.rs`
decides anything; the objects it inserts were built in stage 2. Where several rewrites change one
object, each starts from what the last one wrote and never from the source again: a page tree root
is repaired before appended pages join its `/Kids`, relocated marks go around whatever `/Contents`
the page holds by then, a photograph included (ADR 9592), the parent tree gains its entries
before it loses a removed annotation's (ADR 9593), and a font program written CID-keyed or a
metadata stream written again as decoded carries the other edits made to it (ADR 9775). What it writes into the trailer is
the serializer's: §14.4's `/ID`, keeping the source's permanent identifier where the source states
one that ISO 32000-2 Table 15 would call one, sixteen bytes or more, and otherwise both halves the
digest of the bytes written (`kept_permanent_identifier`, ADR 7229). The serializer is also the
one reader that knows which objects the output reaches, so where it would reach a stream the
source's §7.6 decryption refused, which the reader holds empty, `convert` hands that back as
`Serialized::Undecrypted` and `apply_the_decisions` refuses the document by name, naming the source's
object and, for §7.6.6's `EFOpen`, the password that would decrypt it — no file is written with the
stream empty (ADR 9102).

The remedies come in five shapes, and they differ by what happens to the document's content:

1. **A rewrite that loses nothing, or states what the standard defines.** The invoice's output
   intent embeds the sRGB profile this program ships, because its device colours are RGB
   (`crates/pdf-archive-convert/src/prepare/colour_and_graphics.rs::shipped_for`); the identification schema goes into
   a new XMP packet; `Helvetica`, embedded nowhere, gains Liberation Sans Regular under
   `crates/pdf-archive-convert/src/fonts.rs`, with the widths the dictionary states left
   untouched so no glyph moves. The font is then read back as it will be written and held to the
   window's drawing code by code, because the file's own encoding and flags now choose the glyphs
   in a program they were never written for; where that route reaches another glyph in a
   `TrueType` font, the face, shipped or the machine's, is written only beside the restated `cmap` that
   sends each code back (ADRs 6685 and 10175; a machine's face that cannot be given one gives way to the shipped face, ADR 10221), and in a `Type1` font stating no `/Encoding` over a face with none of its own, only
   beside an `/Encoding` naming the glyph the window drew each shown code from (ADR 6773). An encoding
   written for a font names a character for each code as well, so where the file states other ones, or
   none, a `/ToUnicode` map saying what the file states goes beside it (ADR 10272). A
   producer's appearance can move the same way: a check box's single normal appearance stream
   becomes the one entry of the subdictionary ISO 19005 asks of a button, under the state the
   widget's own `/AS` names, which §12.5.5 draws as it drew the stream (ADR 6797). And where a form
   sets `/NeedAppearances true`, which asks every reader to build its fields' appearances again, a
   text or choice field's stored stream is written with the field's value laid out in it, by the
   function the window draws it with, before the flag goes (ADR 9773). Even a
   producer's content stream moves where no mark can: an inline image's LZW data is written as one
   `FlateDecode` inside its own `BI` … `EI`, every decoded byte the same and nothing outside the
   image touched (`crates/pdf-archive-convert/src/inline_filters.rs`, ADR 8453). One stream may need
   several such repairs, so all of them write through one editor, in a fixed order, each reading the
   bytes the last one left; what no repair answers is left to a photograph of the page, so a page
   keeps its text wherever a repair suffices (`crates/pdf-archive-convert/src/content_edits.rs`,
   ADR 9855). At part 4 the information dictionary's strings move into the packet, where a string's
   trailing zero bytes, a program's own terminator, are left off and counted, and any other byte its
   encoding gives no character is named (`crates/pdf-archive-convert/src/prepare/text_bytes.rs`,
   ADR 9857). The
   `Stated` ones carry ADR 0927's condition: what was written is reported.
2. **A removal**, authorised as a `Loss`. The image's `/Interpolate` is written false
   (`crates/pdf-archive-convert/src/smoothing.rs` records it); transfer functions, page
   boundaries, actions and annotations a target forbids leave by the same route, each in its own
   module (`crates/pdf-archive-convert/src/transfer.rs`,
   `crates/pdf-archive-convert/src/boundaries.rs`, `crates/pdf-archive-convert/src/actions.rs`).
   What a file states only for a printer, PostScript or an `/OPI` entry, leaves under the loss
   `postscript-for-print`: no page looks different on a screen, and whoever prints the source would
   have had something else (`decision.rs::PostscriptForPrint`, ADR 9858).
   The actions a removed one was followed by take its place, and an action object that two holders
   would then need followed by different ones stops the conversion (ADR 9777).
   A removal takes only what its reason is about: an annotation whose flags fail only by an
   `Invisible` ISO 32000-2 Table 167 gives no meaning on its subtype is neither hidden nor kept off
   paper, so it stays with that bit clear (`crates/pdf-archive-convert/src/in_place.rs::already_permitted`,
   ADR 8621). One drawn at rest but hidden under the pointer, ToggleNoView beside a clear NoView,
   is the flag shape `hidden-on-hover` the shipped profiles that answer the row keep, whether it
   prints or not (ADR 9872): the bit is cleared,
   and the hiding is the loss its `xmpMM:History` entry names (`in_place.rs::hidden_on_hover`,
   ADR 8677).
   An embedded font program whose data stops part way leaves its descriptor where no page shows text
   with the font and no field may be drawn in it, and the font dictionary stays as it is
   (`crates/pdf-archive-convert/src/unshown_programs.rs`, ADR 9815). A destination profile ISO 19005
   does not admit and this reader draws through leaves the output intent for the page's default
   colour space, where no colour moves, and only a profile no such space may name is lost
   (`crates/pdf-archive-convert/src/rejected_destination.rs`, ADR 9816).
   A widget's or a field's `/A` leaves by `actions.rs` too, and where a profile answers its row at
   PDF/A-4f with `as = "xfdf"` the form's field names and values go beside it into `form-data.xfdf`,
   filed by the attachment machinery with ISO 19005-4 section 6.4.1's relationship `FormData`. The
   file holds the values only: the held XFDF text has no element for an action on a widget or a
   field, so the actions are still the loss, and the decision's sentence says so
   (`crates/pdf-archive-convert/src/xfdf.rs`, ADR 9407). One inherited value is written under every
   field below it, so the file is held to one byte budget and refused by name past it, and a value
   that cannot be read as text is counted in the file's description (ADR 9601).
   A transfer function leaves by `transfer.rs` the same way where a profile answers its row at
   PDF/A-4f or PDF/A-4e with `preserve` and `keep = "attach"`: the function's own objects, in
   clause 7's syntax, go beside it into `transfer-functions.txt` (or `second-transfer-functions.txt`
   for a `TR2`), filed with the relationship `Source`. No held text defines a file format for a
   function, so that format is a choice, and the function no longer applies, which the decision's
   sentence says (ADR 9431).
   A halftone's `HalftoneName` leaves by `crates/pdf-archive-convert/src/halftones.rs` the same way
   where a profile answers its row at those two targets with `preserve` and `keep = "attach"`: the
   entry each halftone stated goes beside it into `halftone-names.txt`, by the same choice of
   format, and a press holding a halftone of that name now screens with the dictionary's own
   parameters, which the decision's sentence says (ADR 9447). The other two halftone rows go the
   same way at those targets: a graphics state's halftone of a type other than 1 or 5, written
   `Default`, goes into `threshold-screens.txt` with every object it reaches and its thresholds
   decoded, and a graphics state's `HTO` into `halftone-origins.txt`; a press screens with its own
   halftone, or at its own origin, which each decision's sentence says (ADR 9471).
   A recorded action of the catalog's `xmpMM:History` stating no action or no time leaves the
   packet too, under the loss `metadata-property`, before the conversion appends its own entries,
   and the entry it appends names what went (`crates/pdf-archive-convert/src/prepare/history_entries.rs`,
   ADR 8501): completing the entry would write down a provenance nobody has.
   An annotation whose appearance dictionary selects no stream, which the window draws as nothing,
   is written as that nothing: one empty normal appearance over its `/Rect`, its unselected states
   gone under the loss `unselected-appearance` (`crates/pdf-archive-convert/src/sites.rs`, ADR 7093).
   One that states no appearance at all, of a kind the standard describes no artwork for (a redaction not
   applied, a stamp, a caret), is given an appearance that draws nothing under the loss
   `undrawn-annotation`, its text and entries kept; a form field's widget never is, since its value would
   be shown nowhere (`prepare_appearances`, ADR 11579).
   So is a composite font whose `/CIDToGIDMap` is a name other than `Identity`, which the window
   refuses and draws from its widths alone: its program is replaced by one whose every shown glyph
   draws no mark, reached by a map stream, under the loss `refused-map-as-drawn`, the producer's
   value named (`crates/pdf-archive-convert/src/fonts.rs::refused_map`, ADR 7382). And a colour
   space name a `cs` selects and nothing defines, which the window draws in `DeviceGray`, is defined
   as that family under the loss `content-as-drawn`, every byte of the content stream kept
   (`crates/pdf-archive-convert/src/reader_resources.rs`, ADR 8733); a pattern name an `scn`
   selects, and a shading name an `sh` paints, which the window paints as nothing, are defined as
   a tiling pattern whose cell marks nothing and a mesh of no triangles under the same loss (ADR 8773).
   A bookmark's title, a comment or a label is written without the bytes its encoding gives no character:
   zero bytes at its end at no loss, any other under `damaged-data-as-decoded`
   (`crates/pdf-archive-convert/src/base_standard/text_strings.rs`, ADR 11584).
   An `ICCBased` space that names no stream is written as the device family its operands name, which is what the window
   draws, where every use of it in the document agrees (`crates/pdf-archive-convert/src/icc.rs`, ADR 11649). And an attached
   PDF the target does not admit is converted by this same converter, one level deep, and stays an attached file where the row
   says `attached-pdf = "convert"` (`crates/pdf-archive-convert/src/attached_pdfs.rs`, ADR 11651).
   A PDF 2.0 source written at part 2 goes the other way: what PDF 1.7 can say is restated, a destination
   naming a structure element as its page's among it (`crates/pdf-archive-convert/src/structure_destinations.rs`,
   ADR 11583), an annotation's blend mode inside its appearance where that shows the same marks
   (`crates/pdf-archive-convert/src/annotation_blends.rs`, ADR 11613), and any other key PDF 2.0 added stays under `later-construct`
   (`crates/pdf-archive-convert/src/lowering.rs`, ADR 11581).
3. **A fact supplied** — by the operator, never guessed: a font program named with `--font`, a press
   profile (`crates/pdf-archive-convert/src/supplied_cmyk.rs`, ADR 2130; with none supplied,
   the profile of this reader's own assumed inks stands in, which is no loss, so a press is always in
   hand, ADRs 2747 and 8878; a configuration may take the shipped press instead under the loss
   `press-assumed`, ADRs 2518 and 9846), a CJK
   pack, an attachment's media type through a `supply` row (with none, the value ISO 32000-2 §14.13.2 names
   for a type not known, over a stated name that is no media type too, at a loss, ADR 11589).
4. **A page.** `preserve` with `placement = "append"` lays the document's own content on a page
   appended to it — the one content stream this program writes that no clause specifies, and so the
   one that needed an amendment to the authoring exclusion (ADR 1014): nothing may be on it that did
   not come from the file. `crates/pdf-archive-convert/src/preserve.rs::compose` builds it. Three
   relatives: a producer's appearance put back on its own page where §12.5.5 draws it
   (`crates/pdf-archive-convert/src/preserve.rs`, `crates/pdf-archive-convert/src/rewrite/annotations.rs`,
   ADR 1123; an annotation whose marks no page can carry goes with them where the row's last
   step is `discard`, named on its line of the report, ADR 8942, and only after the picture of its
   page was asked where the row names one, ADR 9871; so do marks its flags kept from the
   people the profile answers for, while marks in a layer stay in that layer and marks painted in a
   blend mode keep it, ADRs 9551 and 9552), an annotation kept where it is
   with the flags the target asks for
   (`crates/pdf-archive-convert/src/in_place.rs`, ADR 1285), and a page *photographed*
   as the window draws it where no face can carry its text, where the fence keeps a fault of its
   content stream, where a `DeviceCMYK` mark under overprint mode 1 is blended in four components, or
   where any other row's own steps left the page unanswered and its site ends in `picture:page`
   (`crates/pdf-archive-convert/src/fonts/photographed.rs::photograph`, ADR 2394, ADR 2516, ADR
   3358, ADR 6821, ADR 9870).
5. **A page stating a loss.** A row whose step is `append-statement` removes what its site
   refuses and appends a page saying so, composed by `crates/pdf-archive-convert/src/statement.rs`
   under the second half of the same amendment (owner's answer A706): its text is only facts
   computed from the file — the object's number and name, its length and media type, the SHA-256
   of its bytes, the target and the clause — and a closed vocabulary fixed in the program, the
   requirement's identifier, the loss word and the sentences the earlier steps were refused with.
   No profile key can put text on it. A row whose loss each document decides is on it only where
   this document's decision took that loss (ADR 6973). A profile may have each font redrawn stated there
   too, an entry a font (ADR 9903). Where the signature row's `preserve` names
   the page, each signature the conversion removes is an entry of its own after the others, naming
   no requirement since the loss is asked at every target: what holds it, its kind, the signer its
   certificate names and the time its value states (ADR 11111), who issued that certificate and what an
   embedded timestamp states, each as not verified here (`crates/pdf-archive-convert/src/signatures/stated.rs`, ADR 11653), the reason the source gives, and what verifying it over the source found (ADR 9134),
   and, where the row's `attach-source` asks, the file that still carries it. That file is the
   source itself, filed whole by the attachment machinery `original = "attach"` uses
   (`crates/pdf-archive-convert/src/attach.rs`, ADR 1270): the bytes every signature was made over,
   as `signed-original.pdf`, `application/pdf`, with §14.13's relationship `Source` and named from
   the catalog's `/AF` — at PDF/A-4f and PDF/A-4e only, the targets holding an embedded file
   unchanged (ADR 9166). The permissions row's `attach-source` files the same source where its row
   failed, under its own site, and one file serves both rows where both ask (ADR 9167). Every file
   that machinery files is associated with the catalog, so its stream carries Table 45's `/ModDate`,
   the source's own: its document information dictionary's, or where that has none that can be read
   its packet's `xmp:ModifyDate`, which Table 349's NOTE 8 names as the same date, each as far as the
   entry holds it; for a source stating neither, the time the file system keeps for the file it was
   read from, which its caller hands over in `ArchivePlan::source_modified`. The file's history says
   what a date leaves behind, and whose it is where it is not the source's. With none of
   the three nothing is attached, and the row is refused (ADRs 2820, 9487, 10225, 10286).
   The statement page is bounded in objects, bytes and pages,
   and where it cannot be composed the row's objects pass to the next step; the report names it as
   `Conversion.statement` (ADRs 2562, 2600).

The invoice's free-text annotation is the case that needs the next stage. ISO 19005-2 section 6.3.3
asks for an appearance dictionary, and the conversion constructs one: `pdf_model::appearance` builds
a form XObject from the annotation's own `/DA`, as Table 177 says the text is formatted (by
§12.7.4.3's variable text rules). That stream names `/Helv` — a face nothing in the file embeds,
written by the construction itself because no `/DR` defines it — and **no pass over the source saw
it**: stage 2's fonts read a constructed stream only for the fonts it names that are objects the
document holds (ADR 6629, ADR 6686), and a dictionary only the inserted stream holds is one no
rewrite of the document's objects reaches. A form is clipped to its `/BBox` (§8.10.2), and a line, a mark drawn by hand or a highlight may
state marks past its annotation's `/Rect`; the box and the `/Rect` are then both written large enough to
hold them, since §12.5.5 maps the one onto the other (`crates/pdf-model/src/appearance/reach.rs`, ADR
11696).

**A remedy whose permission asks for a record is carried out only where the file says so.** The
packet that says so is composed in stage 2: `Prepared::of` calls
`crates/pdf-archive-convert/src/prepare/metadata.rs::the_packet`, which builds the XMP packet with one
`xmpMM:History` entry per action the conversion records, from a `Recording` that names each — the
faces substituted, the images unsmoothed, the default colour spaces written, the pages preserved,
the facts supplied — at the instant the plan's `Clock` gives (ADR 2306). Where the packet will not
take the entry, `unless_recorded` turns the remedy back into a refusal: the permission and its
condition are one thing. ADR 9818's rule excepts six rewrites, which are made and named in the report as absent from the history. The font restatements are among them, prepared before the packet so
that their entries are in it: an absent `/CIDToGIDMap` written `Identity`, whose entry says whether
the value is ISO 32000-1's default or this reader's reading of Table 115's silence (ADRs 2246, 7157
and 7197) and names the value of each one stating a name the window refused (ADR 7382), and a font's maps written as this reader read them (ADRs 3570 and 7197), one map holding every map of a chain that was read
(ADRs 10099 and 10174). A map written again keeps the count a range of the producer's goes on
with past the last code the clause defines (ADR 10278). Where it cannot, PDF/A-4, which asks no
character of a code, leaves the character out, under the loss `unknown-character`, and the history
names it (ADR 10279). An encoding given to a font or taken from it, and a font redrawn, follow the same
rule, and one module, `crates/pdf-archive-convert/src/to_unicode/said.rs`, says for all of them what a code means (ADR 10302). The rewrites that alter
what a page shows, a press prints or a signature asserts, and whose own module writes no entry —
an annotation's flags, a halftone replaced or moved to its origin, an `/OPI` or `/Alternates`
entry taken out, a blend mode or a rendering intent
restated, a language restated, a signature value removed — share one construction,
`crates/pdf-archive-convert/src/prepare/named_rewrites.rs::NAMED_HERE` and `entries`: one entry for each that is taken, naming the
clause the requirement cites, what the rewrite does, the loss the decision table names and the
objects the validator found the requirement failing at, handed to the packet by
`Recording::named_rewrites` after the table's rows, and a rewrite whose entry the packet will not
take is turned back into a refusal by `Prepared::unrecorded`, as `unless_recorded` does for the
rest (ADR 9278). Stage 3's
`Rewriter` writes the packet `Prepared` holds wherever a rewrite that records an entry is wanted
(`wants_metadata`). An entry whose action is no rewrite of its own, such as the structure this program
rebuilt, the fonts it redrew (ADR 9901), what a removed encryption asserted, the data a tool fetched, a file kept as an attachment,
each signature removed where the signature row's `record` names the history (ADR 9134), each
permission handler removed where the permissions row's does (ADR 9167), or
each run written as the number this reader draws, or any rewrite `NAMED_HERE` lists, makes
`IdentificationSchema` wanted in `rewrites_wanted`, so that a source already claiming its target, which asks for no identification,
still carries the entry its report names (ADR 8701). The report names each action by its own fields and losses; the `Conversion`'s
`recorded` field repeats three of the entries word for word: the header, the default CMYK and the
substituted faces.

```mermaid
flowchart TD
    DECISIONS["the proceeding decisions"]
    WANTED["apply_the_decisions: rewrites_wanted"]
    CONVERT["rewrite.rs::convert: the serializer's closure walk, Rewriter replacing objects<br/>pdf-archive-convert/src/rewrite.rs and its concern modules"]
    STATE["rewrite or statement<br/>output intent, XMP packet, shipped face, each built in stage 2's Prepared: prepare.rs, pdf-archive-convert/src/prepare/metadata.rs, fonts.rs"]
    REMOVE["removal under a Loss<br/>smoothing.rs, transfer.rs, boundaries.rs, actions.rs"]
    SUPPLY["a fact the operator supplied<br/>--font, supplied_cmyk.rs, a supply row<br/>ADR 2130, ADR 2518"]
    PAGE["a page: preserve.rs::compose, in_place.rs, pdf-archive-convert/src/fonts/photographed.rs<br/>ADR 1014, ADR 1123, ADR 2394"]
    STATEMENT["a page stating a loss: append-statement<br/>pdf-archive-convert/src/statement.rs, ADRs 2562, 2600"]
    BYTES["the converted bytes, and per-rewrite counts"]
    UNDECRYPTED["report.refused: a stream §7.6's decryption refused would be written<br/>ADR 9102"]

    DECISIONS --> WANTED --> CONVERT
    STATE --> CONVERT
    REMOVE --> CONVERT
    SUPPLY --> CONVERT
    PAGE --> CONVERT
    STATEMENT --> CONVERT
    CONVERT --> BYTES
    CONVERT -->|"Serialized::Undecrypted"| UNDECRYPTED
```

**Maintenance note.** Depends on: `crates/pdf-archive-convert/src/lib.rs`,
`crates/pdf-archive-convert/src/rewrite.rs`, `crates/pdf-archive-convert/src/rewrite/`,
`crates/pdf-archive-convert/src/prepare.rs`, `crates/pdf-archive-convert/src/fonts.rs`,
`crates/pdf-archive-convert/src/fonts/photographed.rs`,
`crates/pdf-archive-convert/src/preserve.rs`, `crates/pdf-archive-convert/src/in_place.rs`,
`crates/pdf-archive-convert/src/smoothing.rs`, `crates/pdf-archive-convert/src/supplied_cmyk.rs`,
`crates/pdf-archive-convert/src/statement.rs`,
`crates/pdf-archive-convert/src/prepare/colour_and_graphics.rs`,
`crates/pdf-archive-convert/src/prepare/metadata.rs`,
`crates/pdf-archive-convert/src/prepare/named_rewrites.rs`, `crates/pdf-archive-convert/src/transfer.rs`,
`crates/pdf-archive-convert/src/boundaries.rs`, `crates/pdf-archive-convert/src/actions.rs`,
`crates/pdf-archive-convert/src/report.rs`,
`crates/pdf-archive-convert/src/prepare/annotations_and_attachments.rs`,
`crates/pdf-archive-convert/src/sites.rs`, `crates/pdf-archive-convert/src/font_maps.rs`,
`crates/pdf-model/src/appearance.rs`, `crates/pdf-archive-convert/src/inline_filters.rs`,
`crates/pdf-archive-convert/src/prepare/history_entries.rs`, `crates/pdf-archive-convert/src/xfdf.rs`, ADR 0927, ADR 1014, ADR
1123, ADR 1285, ADR 2130, ADR 2306, ADR 2394, ADR 2516, ADR 2518, ADR 2562, ADR 2600, ADR 2747, ADR 3358, ADR 4065, ADR 6629,
ADR 6685, ADR 6686, ADR 6773, ADR 6797, ADR 6821, ADR 6973, ADR 7093, ADR 7157, ADR 7197, ADR 7229, ADR 7382, ADR 8453, ADR 8501, ADR 8621, ADR 8677, ADR 8701, ADR 8733, ADR 8773, ADR 8878, ADR 9102, ADR 9134, ADR 9166, ADR 9167, ADR 9278, ADR 9407, ADR 9431, ADR 9447, ADR 9601, ADR 9471, ADR 2820, ADR 9487, ADR 9551, ADR 9552, ADR 9592, ADR 9593, ADR 9594, ADR 9597, ADR 9773, ADR 9775, ADR 9777, ADR 9815, ADR 9816, ADR 9818, ADR 9855, ADR 9857, ADR 9858, ADR 9870, ADR 9871, ADR 9872, ADR 9901, ADR 9903, ADR 11579, ADR 11649, ADR 11651, ADR 11653 and ADR 11696, `crates/pdf-model/src/appearance/reach.rs`, `crates/pdf-archive-convert/src/attach.rs`,
`crates/pdf-archive-convert/src/attached_pdfs.rs`, `crates/pdf-archive-convert/src/icc.rs`, `crates/pdf-archive-convert/src/signatures/stated.rs`,
`crates/pdf-archive-convert/src/content_edits.rs`, `crates/pdf-archive-convert/src/prepare/text_bytes.rs`,
`crates/pdf-archive-convert/src/decision.rs`,
`crates/pdf-archive-convert/src/halftones.rs`, `crates/pdf-archive-convert/src/unshown_programs.rs`,
`crates/pdf-archive-convert/src/rejected_destination.rs`, ADR 1270, ADR 10225. Redraw it when a page stating a loss may carry text that
is neither a fact computed from the file nor the fixed vocabulary, when a remedy other than
the six that rule excepts is carried out without an `xmpMM:History` entry, or when `rewrite.rs` starts deciding.

## Stage 4 — the output held to the target, and settled (`pdf-archive-convert`, `pdf-archive`)

**Question answered:** how does the converter know the file it is about to write conforms?

It does not trust stage 3. `crates/pdf-archive-convert/src/lib.rs::hold_the_output_to_the_target`
re-opens the converted bytes as a document and runs `pdf_archive::check` over them at the same
target. Its `Achieved` says whether the output conforms, which requirements it `still_failing`,
and which of those are `regressions` — requirements the *source* met. That second verdict is what
makes the report's claim about the output a measurement rather than a promise, and it catches what
the decision table cannot see.

The invoice's first output fails it: the constructed appearance names an unembedded `/Helv`, so
`fonts/font-programs-embedded` fails again, at a font the first pass never surveyed. ADR 2534's
answer is the converter's own: **the output is converted once more, as a source of its own, under
the same plan.** `crates/pdf-archive-convert/src/settle.rs::converted_again` opens the first
output and runs `run_pass` over it as `Pass::Once` — one extra pass and no more, so no input
can deepen it — writing to memory sinks only; the constructed stream is now ordinary content, and
the font pass embeds Liberation Sans for `Helv` without a second implementation. The second output
is taken only where the conversion is the one asked for (`Pass::Source`), the first output does not stand, and one of three things
is true — the conversion constructed appearances, the output fails a requirement the source met (a
regression), or a requirement this pass changed something for still fails — and the second output
stands. `settle::fold` adds everything the second pass decided, wrote and took away
to the first pass's report, a requirement both passes decided keeping both decisions because either
may cost a loss the other does not (`Decided::again`, ADR 9595), and the `Conversion`'s `settled`
field names each requirement it answered.

**A source failing one requirement at more places than one check lists is answered in rounds.** The
list stops at `pdf_archive::MAX_NAMED` places, so that a hostile file cannot make it as long as it
likes. A conversion answers the places listed, the check of its output lists the next ones, and
`converted_again` runs as `Pass::Round` until the output stands. `settle::Rounds` bounds how many
rounds there are and how many bytes they read, and ends them where they stop reducing what fails;
past a bound the document is refused and the sentence names the bound (ADR 9856). A round's output
may still fail, so it goes only to the next round and never to the caller's sink.

**A font no rewrite brought to the target is written anew before a page becomes a picture for it.**
Where the pass wrote no file for its fonts alone, or took a picture for one, and the profile's head
says `program-redrawn`, `crates/pdf-archive-convert/src/redrawn.rs::instead` writes each such font from
the outlines the window drew, one glyph for each code the pages and the constructed appearances show.
It states the characters the file states and none this viewer assumed. At a level that asks a character
of every code, a font showing one the file does not name is therefore left out, by its own name, unless
the profile accepts `unknown-character`: the code then reads as U+FFFD (ADR 10021). A code this
reader only counted on to past the end of a `/ToUnicode` range is one the file does not name (ADR 10302).
A glyph
this viewer could not draw is a loss of its own; one whose description holds no outline to draw, a
composite made of itself for one, is written empty and named, and costs nothing (ADR 10222). A font read back differently from the source's is left out, and the
conversion runs over the file that holds the others. Halves of the redrawn fonts are put back while the output
still conforms, so a producer's program that can stay stays, and none is put back at the price of a
picture. A row whose site says `stop` keeps its refusal, and a document that needs none of this pays
for no walk (ADR 9901, ADR 9921, ADR 10001, ADR 10003, ADR 10004, ADR 10005, ADR 10026).

**A file refused for a row whose site ends in the picture is made once more with it.** A step can
answer a row in stage 2 and leave it failing in the file, and then it has not answered it. So
`lib.rs::run_every_step` runs the pass, and where no file was written and what still fails names a
site with `picture:page` (`left_for_a_picture`), runs it again with those pages photographed, and with
each stream that file still held and no filter decodes refused, which picks the pages that draw with it
(ADR 11609). The
second report is taken only where it wrote a file; otherwise the first one's refusal stands
(ADR 9870).

**A document none of that wrote is written as pictures.** `crates/pdf-archive-convert/src/as_pictures.rs::instead`
stands after every step. Where the conversion made no file, the profile takes `document-as-images`, no
row the profile answered `stop` or declined failed, no signature it keeps stopped it, no tool is awaited and
the pages are not to be built anew from an XFA form, and no such form's data is wanted on a page, it makes a
new document in memory: each page upright, as large as the window shows it, holding its picture with its
annotations and its text invisible under that
(`crates/pdf-archive-convert/src/fonts/photographed/whole.rs::every_page`). That document goes through
`run_every_step` as a source does, so it is judged, decided and checked by everything above. It carries the
document information, the packet and the language, and the ways through the document, its bookmarks, page
labels and links, written anew for the new pages where each still leads somewhere
(`crates/pdf-archive-convert/src/as_pictures/ways.rs::carry`, ADR 11590), and the attached files, which the rows for
attached files then judge as they judge a source's (`crates/pdf-archive-convert/src/as_pictures/files.rs::carry`,
ADR 11614); where no file with all of them stands it is made again with a part of them left out, and at last with none (`Carried`).
PDF/A-2a is not offered it, for want of tags, nor PDF/A-4f where no file is attached (ADR 11577).

Then the last two checks. `stands_as_departed` is `conforms`, which is the strict verdict (a failure
the ecosystem tolerates still fails it, ADR 7509), narrowed only by a departure the
operator named — a departed file is written when the departed requirements, and the identification
the departure omits, are all it still fails. `a_signature_remains` refuses an output that would
still carry a signature value the conversion invalidated. Only then is the file opened on the sink
and written.

```mermaid
flowchart TD
    BYTES["the converted bytes"]
    HOLD["hold_the_output_to_the_target<br/>Document::open, pdf_archive::check at the same target"]
    ACHIEVED["Achieved: conforms, still_failing, regressions"]
    SETTLE{"Pass::Source, the first output does not stand, and<br/>appearances constructed, a regression, or a changed row still failing?"}
    LISTED{"did the source fail at more places than one check lists?"}
    ROUNDS["settle.rs::Rounds: converted_again as Pass::Round, until the output stands or a bound is met<br/>ADR 9856"]
    SECOND["settle.rs::converted_again: run_pass over the output as Pass::Once<br/>ADR 2534"]
    FOLD["settle::fold: Conversion.settled, and every record of the second pass<br/>ADR 9595"]
    STANDS{"stands_as_departed and no signature remains?"}
    WRITE["the sink: the one file"]
    REDRAWN["redrawn.rs::instead: the fonts written from the outlines the window drew,<br/>and the conversion run over the file holding them<br/>ADR 9901"]
    REFUSED["report.refused: declined_output names what still fails"]

    BYTES --> HOLD --> ACHIEVED --> LISTED
    LISTED -->|"no"| SETTLE
    LISTED -->|"yes"| ROUNDS --> FOLD
    SETTLE -->|"yes, and the second stands"| SECOND --> FOLD --> STANDS
    SETTLE -->|"no"| STANDS
    STANDS -->|"yes"| WRITE
    STANDS -->|"no, for fonts alone, and the profile takes program-redrawn"| REDRAWN
    REDRAWN -->|"a file stands"| WRITE
    REDRAWN -->|"none does"| PICTURE
    STANDS -->|"no, and a row still failing has a site ending in picture:page"| PICTURE["run_every_step: the pass once more with those pages photographed<br/>ADR 9870"]
    PICTURE -->|"a file stands"| WRITE
    PICTURE -->|"none does"| REFUSED
    STANDS -->|"no"| REFUSED
    REFUSED -->|"the profile takes document-as-images, and no answer of its own stopped the document"| WHOLE["as_pictures.rs::instead: a new document of one picture a page, converted as a source is<br/>ADR 11577"]
    WHOLE -->|"it stands"| WRITE
```

**Maintenance note.** Depends on: `crates/pdf-archive-convert/src/lib.rs`,
`crates/pdf-archive-convert/src/settle.rs`, `crates/pdf-archive-convert/src/redrawn.rs`,
`crates/pdf-archive-convert/src/report.rs`, `crates/pdf-archive/src/lib.rs`, ADR 0947, ADR 2534,
ADR 2795, ADR 2803, ADR 9595, ADR 9856, ADR 9870, ADR 9901, ADR 9921, ADR 10001,
ADR 10003, ADR 10004, ADR 10005, ADR 10021, ADR 10026, ADR 10222, ADR 11577 and ADR 11609, `crates/pdf-archive-convert/src/as_pictures.rs`,
`crates/pdf-archive-convert/src/fonts/photographed/whole.rs`. Redraw it when a
second pass may run for a
reason other than those three, a list cut short, a font to redraw or a picture still to be asked, when settling may nest, or when a file can be written
whose output verdict was not taken.

## Stage 5 — the report, and the file's own history (`pdf-archive-convert`, `pdf-model`)

**Question answered:** what does a person, a program and a later reader of the archive each learn
about what was done?

Four readers, four forms, one source. `crates/pdf-archive-convert/src/report.rs::Conversion` is
what one conversion did — what conformed already, each requirement decided under its clause with
its places and what changed, what was refused and why, what was lost with authorisation, every
appearance constructed, every face substituted, and the output's own verdict — and it reaches the
caller through `crates/pdf-archive-convert/src/lib.rs::Converted`'s `conversion` field, beside the seam's `Report`, whether or not a file was written.

- **For a person**, `Conversion::render` on the error stream. The invoice's opens
  *PDF/A-2b: 154 of the requirements this file was held to were already met*, gives each decided
  requirement two lines — `graphics/image-interpolation-is-off (ISO 19005-2 section 6.2.8.1) — 1
  place(s)` and *changed with your authorisation: an image's /Interpolate is set false …* — and one
  naming the objects it was written in, prints every list of what was removed, kept or restated
  (`crates/pdf-archive-convert/src/report/records.rs`, which a list added to `Conversion` does not
  compile without, ADR 9594), says
  *settled by a second conversion over this one's own output, because that output held what no
  pass over the source judged: fonts/font-programs-embedded*, names both
  substituted fonts, and ends *the output was held to PDF/A-2b again and conforms, over 162
  requirements* and the ten requirements **not checked**, a list that is never omitted so a
  reader can see it is empty rather than absent. Where the reading of the source or of the output
  stopped at one of the reader's bounds, the report says so with the place, in the validator's own
  words, and the verdict does not move (`render_cuts`, ADR 9776). A refused requirement's line is *refused:* and
  its sentence, and where the font, syntax, XMP or PNG reader's error stopped the step, a line
  under it says *stopped on* and which program failed, and how (ADR 6653). A decided row whose
  places the validator found tolerated elsewhere says so under its decision, with the validator's
  evidence, as evidence about the ecosystem beside a decision it did not move (ADR 7789). A refused
  role map lists each structure type it waits on, with the elements ending there, because which
  types a producer wrote is in the file and not in the sentence (`unmapped_types`, ADR 9367), and
  under each the standard types a role map could name for it, narrowed only where ISO 32000-1
  section 14.8.4.2 narrows them: an element holding content directly is no grouping element (ADR 9391).
  A file kept as an attachment is named with its relationship and its description, and where what
  it keeps is only part of what went, the decision's sentence names the rest as lost: the XFDF file
  of a form's values beside the actions it could not hold (`PRESERVED_AS_XFDF`, ADR 9407), and the
  transfer functions' file beside the function the archive no longer applies
  (`PRESERVED_TRANSFER_FUNCTION`, ADR 9431), and the halftone names' file beside the name the
  archive no longer points a press at (`PRESERVED_HALFTONE_NAME`, ADR 9447), and the threshold
  screens' and the origins' files beside the halftone a press no longer screens with and the origin
  it no longer places it at (`PRESERVED_THRESHOLD_SCREEN`, `PRESERVED_HALFTONE_ORIGIN`, ADR 9471).
  Each font holding codes the file names no character for is counted with them (`unknown_characters`, ADR 10021), with whether the map written leaves them out, as at PDF/A-4, or holds U+FFFD (ADR 10279), or the character this reader counted on to past the end of a range (ADR 10626), and named in the statement page's entry with the pages it is shown on (ADR 10224), a page kept as a picture names the fonts of such codes and says whether some of its text was not read
  (`PhotographedPage`, ADR 10173), and an envelope says first that the document was not converted and needs a person (ADR 10022).
  Each name, string and number written within a bound is listed with its place (`within_the_limits`, ADR 10628), and each
  ink of two definitions with the names they were given (`inks_renamed`, ADR 10630).
  The transfer functions carried in colours stand there whole (`carried_transfers`, ADR 11618), with where an XFA form's
  data went (`form_data`, ADR 11619) and, of a document that is a folder of files, what became of each (`collection`,
  ADR 11617).
  Each ICC profile whose data its own filter refuses is named with the space written in its place
  (`undecodable_profiles`, ADR 11649).
  Each signature removed is named with what its value stated of the certificate's issuer and the time,
  under words saying nobody verified it here (`stated_and_not_verified` in the JSON, ADR 11653).
  A document written as pictures says so before its pages, with how many there are, what they carry, how many
  bookmarks and links lead on and how many were left out, which attached files were, and what stopped every other answer
  (`document_as_pictures`, ADRs 11577, 11590 and 11614); each text string written without a byte is named
  (`text_strings_restated`, ADR 11584); an annotation kept drawing nothing
  is named with why (`undrawn`, ADR 11579).
  Each named loss the archive took is also a warning on the same stream (`warn_of_the_losses_taken`,
  ADR 9813), each step a site tried before the one that answered it is a line *tried first* with why
  it did not (`Conversion::tried`, ADR 9870), each font redrawn is named with what of it was kept and lost,
  each that could not be with why, and what ended the redrawing in a sentence (`Conversion::redrawn`,
  ADR 10005), and a rewrite the packet would take no entry for is said to be absent from the file's
  own history (ADR 9818). A document one of a list of passwords opened is said first to have been, by the line's
  number and never the password (`Conversion::opened_by_line`, ADR 10238).
- **For a program**, `Conversion::to_json` under `--report=json`: the same report as RFC 0002
  section 4.5's JSON, one key per field — `decided` with each row's `decision` word and `rewrite`, the `objects` it was written in and, where the second pass decided the row too, its
  answer as `second_conversion` (ADRs 9594, 9595)
  (a refused row's `because` word and `reason` instead, and its `cause` where a reader's own error
  stopped the step, ADR 6653; a `tolerated` object where the validator found a tolerance, ADR
  7789), `achieved`, `substituted_fonts`, `constructed_appearances`, `recorded_in_xmp_history`, `settled`,
  `document_as_pictures`, `text_strings_restated`, `form_data`, `carried_transfer_functions`, `collection`, `unmapped_structure_types`, `unknown_characters`, `within_the_limits`, `inks_renamed`, `undecodable_profiles`, `enveloped`, `opened_by_password_list_line`, `tried`, `redrawn_fonts`, and `cuts`, of the source beside them and of the output inside `achieved`.
  Beside it, the seam's `Report` says what became of a PDF/UA claim: `accessibility`, each entry's
  `loss` the sentence the error stream prints after *accessibility:*, and where the claim was cut
  because the source did not meet its part, `unmet` with each finding and `tolerated` with what
  the PDF world tolerates of them, or `null` (`pdf-transform/src/lib.rs::shortfall_json`, ADR 7853).
- **For a window's dialogue**, `crates/pdf-archive-convert/src/facts.rs::Fact` under `--report=facts`: one thing a
  line with tabs between its words, and only what a person is asked about or told before anything is kept — what
  was lost and on which pages, or what stands in the way, grouped by the answer that would let it pass. The
  pages are found from the places the validator kept (`Decided::at`), and the window's own words are made from
  these lines rather than cut out of the sentences above (ADR 11666, ADR 11667). Beside them each page of the
  archive is drawn and held against the source's, and a page that looks different where no loss announced it is
  marked as such; `--show-changes` says the same on the error stream once the file is written, and moves no exit status
  (`crates/quorra-transform/src/bin/quorra-transform/changes.rs`, ADRs 11693 to 11695).
- **For the archive's later reader**, the file itself: the `xmpMM:History` entries stage 2 composed
  and stage 3 inserted
  (`pdf-model/src/xmp.rs` writes them into the packet). The invoice's output carries three, each an
  action `converted` with its parameters — the font substituted for `F1` by the first pass, the
  image unsmoothed, and the font substituted for `Helv` by the second. A signed source converted
  under a profile whose signature row's `record` names the history carries one more, the report's
  sentence for each signature removed (ADR 9134); one whose permissions dictionary named a handler
  §12.8.6 does not define, converted under a profile whose permissions row's `record` names the
  history, carries one naming each handler the conversion removed (ADR 9167).

**The caller's loop closes the walk.** `crates/quorra-transform/src/bin/quorra-transform.rs::convert`
applies the plan, and where `report.requested` names an external program a `derive` row declared,
`carry_out_the_requests` runs each through `crates/pdf-transform/src/executor.rs::execute` — the one
shared executor, also the window's — puts the results in the plan and converts again; where nothing is requested and the caller passed
`--resolve-external-data`, `resolve_the_external_data` fetches the streams a pass named as kept
outside the file and converts again. Each extra pass counts against `MOST_TOOL_PASSES` (4): a tool
request still outstanding past it is `Failure::CouldNotRun`, exit status 6, because a
configuration whose requests never settle is a defect here rather than the operator's mistake.
The exit statuses are `crates/pdf-transform/src/lib.rs::Exit`'s: 0 written, 1 a usage error, 2 an
error, 3 written with warnings, 4 refused with nothing written, 5 refused with some output written,
6 could not run, 7 no such file or none that can be read, 8 a password wanted; 10, a size nothing reached, is `optimize`'s and never a conversion's (ADR 11143). A named loss the archive took is such a warning, so the invoice ends at 3 for its
`image-smoothing`, and `--quiet-warnings` makes that 0 (ADR 9813); so is each kind of mending the source needed
where a file was written (`crates/pdf-transform/src/mend.rs::warnings`, ADR 11065). So `convert` never starts a process, and a pass handed a full set of
recorded results is a pure function of its inputs. `--or-else-to`, or a profile's `[profile]
or-else-to` where the flag is absent (ADR 9016), is the same caller asking for a second target only
where the first refused. The binary itself runs the program confined, in
`crates/quorra-transform/src/bin/quorra-transform-worker.rs`, with the plan crossing as its command
line (ADR 2140).
A run that ends at 2 or 8 because its source did not open still answers
`--report=json`, and `Report::failure_to_json` names the cause there, in `error.unopened`:
a password, a certificate, bytes that are not a PDF, no cross-reference (ADR 6269).

```mermaid
flowchart TD
    CONV["report.rs::Conversion<br/>decided, achieved, substituted, appearances, settled"]
    TEXT["Conversion::render: stderr, for a person"]
    JSON["Conversion::to_json: --report=json, for a program"]
    FACTS["facts.rs::Fact: --report=facts, for a window's dialogue<br/>ADR 11666"]
    XMP["the file's xmpMM:History: one converted entry per recorded action<br/>pdf-model/src/xmp.rs"]
    REQ{"report.requested empty?"}
    EXEC["carry_out_the_requests: executor.rs::execute, results into the plan"]
    AGAIN["convert again, at most MOST_TOOL_PASSES;<br/>a tool request past it: exit 6"]
    RESOLVE{"--resolve-external-data, and a stream resolved?"}
    DONE["exit status: 0 written, 3 warnings, 4 refused, 5 refused in part, 6 could not run,<br/>7 no such file, 8 a password wanted"]

    CONV --> TEXT
    CONV --> JSON
    CONV --> FACTS
    CONV --> REQ
    XMP -. "composed in stage 2, inserted in stage 3, read by any later reader" .- CONV
    REQ -->|"no"| EXEC --> AGAIN
    REQ -->|"yes"| RESOLVE
    RESOLVE -->|"yes: resolve_the_external_data"| AGAIN
    RESOLVE -->|"no"| DONE
```

**Maintenance note.** Depends on: `crates/pdf-archive-convert/src/report.rs`,
`crates/pdf-archive-convert/src/lib.rs`, `crates/pdf-archive-convert/src/settle.rs`,
`crates/pdf-archive-convert/src/prepare.rs`, `crates/pdf-archive-convert/src/prepare/metadata.rs`,
`crates/pdf-model/src/xmp.rs`,
`crates/quorra-transform/src/bin/quorra-transform.rs`, `crates/pdf-transform/src/executor.rs`,
`crates/quorra-transform/src/bin/quorra-transform-worker.rs`, `crates/pdf-transform/src/lib.rs`
(`Exit`, `Report::exit`, `Report::failure_to_json`, `Unopened`, `shortfall_json`), `crates/pdf-transform/src/mend.rs`, ADR 11065, `crates/pdf-archive-convert/src/profiles.rs`, ADR 0927, ADR 2140, ADR 6269, ADR 6653, ADR 7789, ADR 7853, ADR 9134, ADR 9167, ADR 9367, ADR 9391, ADR 9407, ADR 9431, ADR 9447, ADR 9471, ADR 9594, ADR 9595, ADR 9776, ADR 9813, ADR 9818, ADR 9870, ADR 10005, ADR 10224, ADR 10238, ADR 11577, ADR 11579, ADR 11649, ADR 11653, ADR 11666, ADR 11667, ADR 11693 and ADR 11694, `crates/quorra-transform/src/bin/quorra-transform/changes.rs`,
`crates/pdf-archive-convert/src/report/records.rs`, `crates/pdf-archive-convert/src/facts.rs`. Redraw it
when an exit status joins or leaves, when a
field joins the report without joining both its forms, when the statement page
(`Conversion.statement`) stops being named in the report, or when the tool loop leaves the caller.

## What the walk leaves out

The walk follows one small document through one target and one shipped profile. It does not
follow: the other five targets and what each adds — level U's `/ToUnicode` maps, level A's
structure, part 4's embedded files (`crates/pdf-archive-convert/src/to_unicode.rs`,
`crates/pdf-archive-convert/src/tagged.rs`, `crates/pdf-archive-convert/src/attach.rs`); a
signed source, whose signatures lose their values under the loss `signature-assertion` and are each
named with what verifying them found (`crates/pdf-archive-convert/src/signatures.rs`); a
departure from the standard, which only `--config` with `--depart-from-the-standard` can make
(`doc/profiles/factur-x.toml` is the one written); a stream whose data is outside the file, fetched
by the caller under ADR 1199; the window's archive command and its three steps (`crates/viewer-host/src/archiving.rs`,
`crates/viewer-host/src/archiving/steps.rs`, ADRs 1966 and 11667); and the validator's own reading of each requirement, which is `pdf-archive`'s tables
under `crates/pdf-archive/src/table/`. `doc/pdfa-remedies.md` joins every problem the converter
knows to every remedy for it (ADR 2514), `doc/pdf-a-conversion-limits.md` is the converter's
specification of behaviour, and `doc/pdf-a-mitigations.md` argues each remedy; they are the next
documents to open.

## Keeping this document true

Written for the round that changes the code, not for the one that reads this.

1. **The test is the floor.** `tools/conformance/tests/teaching.rs` reads this file and holds every
   `crates/…`, `raster/…`, `doc/…` and `tools/…` path to a file or directory that exists, every
   `path::name` pair to a file that contains `name`, every `ADR NNNN` to a record in `doc/adr/`,
   every diagram to its **Maintenance note**, and `doc/HANDOVER.md` and `doc/crate-map.md` to a
   pointer to this file. Run it with `cargo test -p conformance --test teaching`.
2. **The test cannot read a sentence.** A round that moves a remedy between modules, adds a remedy
   word, changes the order in which an operator's answer and the table's are asked, or lets a file
   leave without its second verdict reads the Maintenance notes above for the files it touched,
   redraws the diagram and rewrites the sentence beside it **in the present tense, as what is** (ADR
   1023), not as what changed.

   **The stamp holds the re-read** (A2193, ADR 5966). Every stage of this walk is stamped in
   `doc/teaching/stamps.tsv`, so a change to any file a stage's Maintenance note names fails `cargo test -p conformance --test teaching` until that whole stage, not the
   sentences near the diff, is read again, corrected and stamped with
   `TEACHING_STAMP='how-a-document-becomes-pdfa.md#Stage n'`.
3. **The running example's strings were read off the tree.** A round that changes stage 2, 3 or 5
   runs the commands of [Run it](#run-it) with `--report=json` and without, holds the output to
   PDF/A-2b with veraPDF,
   and corrects every string above that moved — the requirement counts, the report's lines, the
   history's three entries. A string reasoned out rather than read off is the kind of sentence this
   section exists to catch.
4. **A new stage is a new section** with a diagram and a Maintenance note, in the order the walk
   takes it, and the count in `WALKS` rises with it.
5. **A claim that stops being true is deleted or corrected, not annotated.** The record of why is
   `doc/adr/` and `doc/history/`.
6. **A bug found while drawing a diagram is reported, not fixed in the same change**: the diagram
   says what the code does, and a bug is a gap between that and what the standard says.

## Run it

The running example is `doc/teaching/fixtures/invoice.pdf`, the objects above with the page tree,
the image's six bytes and the cross-reference table a file needs. Convert it, and convert it again
with no profile:

```sh
cargo run -p quorra-transform --bin quorra-transform -- archive doc/teaching/fixtures/invoice.pdf --to 2b --profile at-least-a-scan -o invoice-2b.pdf
cargo run -p quorra-transform --bin quorra-transform -- archive doc/teaching/fixtures/invoice.pdf --to 2b -o invoice-refused.pdf
cargo run -p quorra-transform --bin quorra-transform -- archive doc/teaching/fixtures/invoice.pdf --to 2b --profile at-least-a-scan -o invoice-2b.pdf --report=json
```

The first exits 3, for its `image-smoothing`, writes `invoice-2b.pdf` and prints stage 5's report on the error stream, from
*PDF/A-2b: 154 of the requirements this file was held to were already met* to *the output was held
to PDF/A-2b again and conforms, over 162 requirements* and the ten not checked; veraPDF's
`--flavour 2b` finds the output compliant. The second exits 4, writes nothing, and prints the
`refused: graphics/image-interpolation-is-off` line [The running example](#the-running-example)
quotes. The third is the first with `--report=json`: the same report as stage 5's JSON on the
output stream. The binary is `crates/quorra-transform/src/bin/quorra-transform.rs`.
