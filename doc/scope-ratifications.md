# Scope ratifications

`CLAUDE.md` states the principles and, for each exclusion and each amendment to the authoring line,
the rule and the reason in a sentence. This document holds the rest of what ratified them: the date,
the question and the owner's answer, the ADRs and RFCs that argue and build it, the trigger that
reopens an exclusion, and the construction behind each amendment. It is written as what is. An
entry is a *claim about the specification or about the owner's word*, and it decays the way a
ledger row's does, so a round that touches scope opens the entry before it relies on the sentence
in `CLAUDE.md`.

An entry below is the full ratification of what `CLAUDE.md` states in a sentence (`doc/questions/A680`;
ADR 2492 is the arrangement and its proof). `CLAUDE.md` holds the rule, the reason and the closed
list; **revisiting an exclusion is by argument, never by attrition**, and the argument is written
where the exclusion is ratified, in the question and the ADR the entry names. A new exclusion, a new
amendment or a new reopening trigger is added here in the same commit as the sentence in
`CLAUDE.md` that states its rule.

## The exclusions

### Clause 13, the playing of video and the rendering of 3D artwork

**Clause 13, the playing of video and the rendering of 3D artwork** — a media engine, not a
rendering question. **In scope**: what a still page shows of a media object — a movie's
stream-form poster, every producer-supplied appearance, §13.2.2's viability computed and reported
in the clause's own terms — the media file saved or handed to this machine's own player under *A
document's restrictions are the reader's to set*, `ask` by default, and **audio decoded and
presented by this program**: one object's bytes, already unfiltered, decoded in `pdf-media-worker`
under `pdf_sandbox::lockdown::Profile::Media` (no filesystem, no network, no descriptor, no
executable memory, an address-space ceiling and a processor-time budget per request), started on
first play and never at open, the host given samples and never the document's bytes; built in RFC
0015 section 5's order, §13.3's own sample formats first, and the window's audio sink on the output
side (ADR 3297); and **video decoded and presented by this program**, in the same worker under the
same profile, built in RFC 0015 section 6's order — the streaming arm in `confined-transport` first
(ADR 3501), then the shared-memory ring and `Profile::Media`'s narrowed `mmap`, then H.264 through
`rusty_h264-decoder`'s scalar build (ADR 2428), the frames synchronised on audio's clock — with
**interlaced H.264** left on the hand-off to this machine's own player and said by name, because no
decoder this tree admits decodes it. A ledger row video unblocks leaves `out-of-scope` when the
round that builds it lands, and not before. **Excluded still**, each with the trigger that reopens
it:

- **rendering U3D artwork** — a U3D reader in Rust that reads ECMA-363's **third** edition whole and
  is fuzzed, or the owner's decision to write one in-tree (ADR 2400; ISO 32000-2 cites the third
  edition and says it does not cite the fourth, RFC 0015 section 7);
- **rendering PRC artwork** — the project holds ISO 14739-1, and a PRC reader in Rust reads it whole
  and is fuzzed, or the owner's decision to write one in-tree (RFC 0015 section 8).

Rich media (§13.7) and §12.6.4.16's Go-To-3D-View follow the parts they are made of and carry no
trigger of their own; §12.6.4.18's Rich-Media-Execute and §13.7's run time stay with the script
exclusion's ISO 21757-1 clause; §13.5's alternate presentations are planned by no part, on the
clause's own release of the reader.

Ratified on 2026-10-08 (`doc/questions/Q254`, `A254`: RFC 0009 section 11's question 2 adopted as
written); RFC 0009 section 3 is the argument, ADR 1946 the ledger's reading. Amended on 2026-11-20
(`doc/questions/Q946`, `A946`: RFC 0015 section 12's six recommendations adopted) — audio opened
alone, video kept closed behind audio, U3D's trigger restated to the edition the standard cites,
PRC's trigger written; RFC 0015 is the argument and ADR 3297 the first build. Amended on
2026-11-23 (`doc/questions/Q1006`, `A1006`: audio's two focused rounds done and re-measured, ADRs
3457 to 3468) — video's trigger, the owner's decision after audio was measured in use, is met, and
video opened in RFC 0015 section 6's order; ADR 3501 is its first round.

### JavaScript and script-driven form behaviour beyond this document and this viewer

**JavaScript and script-driven form behaviour beyond this document and this viewer** — a script
runs in scope as far as it reaches *this document's* field values and appearance properties and
*this viewer's* state, evaluated in a confined worker of its own under a memory and a wall-clock
budget, and only at the level the reader sets under *A document's restrictions are the reader's
to set* — `off` by default, and pinned `off` in a window that cannot supply a runner. Acrobat's
`AF*` form library is in scope as a documented choice with no engine. **Excluded still**: every
call that leaves the process — the network, the filesystem, mail, printing, other documents, the
application's chrome, persistence across documents, privileged functions — each refused by a
named exception the script can see; any effect that would mutate `pdf_syntax::Document`; ISO
21757-1's 3D API under clause 13; XFA under Annex K. Ratified on 2026-10-08
(`doc/questions/Q286`, `A286`); ADR 1904 names what is built under each half.

### Authoring content from nothing, and what stays on the near side

**Authoring content from nothing** — we do not compose pages: no page layout, no
chart drawing, no "HTML to PDF", no document begun from an empty page, and no words of this program's own. No clause whose subject is deciding what
marks a page should contain falls on this project.

**Assembling documents from existing documents is in scope** (RFC 0002 §11.1, ratified on
2026-09-03). Splitting, merging, reordering, rotating, cropping, resizing, extracting and optimising, one page
laid over another, several pages on one sheet, and a picture file as a page operate on
content some producer already specified; every content stream in their output is a producer's,
carried byte for byte or recompressed without reinterpretation. A page that holds a picture file holds it whole
and at its own size, with its bytes unchanged where a filter of the standard carries them, and nothing beside it; a sheet of
several pages holds those pages and, where a person asked for them, lines to cut along
(widened 2026-12-28, `doc/questions/Q2948` item 3, `A2948`). The writer this requires is
§10 of RFC 0002's serializer: it emits structure (object table, streams containers,
cross-reference, trailer, identifiers), never content. §7.5.6's incremental update remains the
only writing that touches a file a user is *editing in place*; the serializer is how a *new*
file is derived from old ones. Generator obligations come into scope only where the serializer
actually emits the construct:
§7.5.4/§7.5.5/§7.5.7/§7.5.8 on the way out, §14.4, §7.6 encryption on the way out, and Annex
F, which `optimize --linearize` emits (`doc/questions/A03`). The ledger's `writer-side` status
narrows accordingly.

## The eight amendments to the authoring line

The boundary line they sit on is in `CLAUDE.md`: **who gives the marks?** Until 2026-12-28 it asked whether the operation invents
marks, which fits a program that writes with nobody watching; an editor puts a person's marks on a page, and the danger the line
guards against is that the *program* decides what a page says (`doc/questions/Q2948` item 3, `A2948`). The first five amendments were ratified under the older
wording and hold under this one.

### A page composed solely of content the document already holds

**A page composed solely of content the document already holds.** An archival conversion
may *append a page* to carry what its target will not otherwise admit — an embedded image
the target may not attach, a metadata packet whose properties the target's schemas do not
define, the statement a signature made to its reader (who signed, when, and whether it
verified) — where the alternative is losing that content outright. Nothing may be put on it
whose content did not come from the file, and under a Level A target the structure-tree
entries such a page owes (ISO 19005-2 section 6.7) are inside the same permission, because
refusing to describe a page this program appended would make the output non-conforming
rather than more honest. It and the photographed page below are the content streams this
program writes that no clause specifies. Ratified 2026-09-12 (`doc/questions/Q58`, `A58`:
"Q58 agree with recommendation"); ADR 1014 is the argument and names what an appended page
owes — page labels, the outline, the structure tree, and the report's sentence saying a page
was appended.

**A page may also state what an archival conversion removed**, in facts computed from the file
and a fixed vocabulary naming the requirement and the loss; it carries no other text. Ratified
2026-10-28 (`doc/questions/Q706` item 2, `A706`: "agree on all"); RFC 0014 section 4 is the
design, and ADR 2536's section on the statement page is the construction — the facts each listed
object carries, the vocabulary fixed in `crates/pdf-archive-convert/src/statement.rs`, and the
bounds it is refused by name past. It is reopened if a statement is asked to carry anything but
facts computed from the source and that vocabulary.

### A producer's own marks written onto a page the producer wrote

**A producer's own marks written onto a page the producer wrote** — **clause-driven
relocation of producer-written appearance streams**, on a two-part test: a clause requires
the move, and that clause fixes the position (§12.5.5 computes an appearance's matrix from
the annotation's own `/Rect`, `/BBox` and `/Matrix`), so the operators that place it decide
nothing a reader sees, and an appearance whose annotation a target will not admit goes back
onto its own page under §12.5.5's own matrix. It takes in later sites of the same shape, a
flattened form field among them, and **stops where the marks become this program's
invention**: the watermark
nobody at a window gave stays on the far side, and so does the redaction's overlay text — §12.5.6.23's
`/OverlayText` (`doc/questions/A64`). ADR 1123 is the construction — a `q` before
the producer's operators and a closing stream after them, §8.4.2's balance kept across the
`/Contents` array — with ADR 1099's appended page as the fallback for its two refusals, each
stated in a sentence: a producer whose content stream pops further than it pushes, and a
moved appearance a remaining, unhidden annotation would be drawn over. Ratified 2026-09-14
(`doc/questions/Q65`, `A65`: "Rule provenance."); ADR 1120 is the argument.

**A redaction's `/RO` is on the near side; its `/OverlayText` is not, and of `/IC` only the fill below.** Table 195's
`/RO` is "a form XObject specifying the overlay appearance for this redaction annotation", and
"\[a]fter this redaction is applied and the affected content has been removed, the overlay
appearance should be drawn such that its origin lines up with the lower-left corner of the
annotation rectangle": the marks are the producer's own stream, and the clause both asks for
the move and fixes the position, which is the two-part test above. `/OverlayText` is a string
this program would set in type under `/DA` and `/Q`, and `/IC` a fill this program would paint
— marks it composes, so "the redaction's overlay" the line excludes is read as those two. The
owner declined drawing anything over content that is not gone (`doc/questions/A834`, item 3:
"If a redaction only places something over someting else, it will lead to sensitive
information exposure"), and agreed to draw `/RO` strictly after the removal
(`doc/questions/Q842`, `A842`, 2026-11-13: "agreed"). So the form is appended after the content
the removal wrote and is never walked by it, and a page whose removal is refused draws no
overlay. **A plain fill of one colour, without words, may be drawn over the place after the content is gone and only there, where the person
asks for it**; it is never drawn where a removal was refused, and `/OverlayText` stays on the far side (2026-12-28, `Q2948`, `A2948`; it answers `A834` item 3 rather than setting it aside).
ADR 2868 is the construction and ADR 2869 the reading of the line; this is reopened if
a `/RO` is ever asked to be drawn where the removal did not run first.

### A page, or a document, archived as the picture this reader draws of it

**A page, or a document, archived as the picture this reader draws of it.** Where a requirement of the target cannot be met by a
mitigation that keeps more, an archival conversion may write a page's content as one image of the window's own rendering, or
the whole document as one such image a page. Every mark is the producer's as this reader draws it; the conversion adds none.
The characters the file itself names for the page may be laid over the image in text rendering mode 3, which marks nothing.
What the picture loses is named in the report and in the file's history: text, tags, layers, form fields, and any content
this reader did not draw. It is the last step of a list, taken only by a profile that names it. It is never written
where no page can be drawn, and never at level U without that text. Ratified 2026-10-26 (A570), widened by A694, A707, A717
and A1176, and on 2026-12-22 by the project owner: "IMO there are very few cases, where there shouldn't be a possible
mitigation.  (but all well documented in the profile config files)".

### A page that says what arrived, where the file cannot be opened

**One page that states facts about a file nobody could open, in the archive that holds that file.** Six kinds of file give a
conversion nothing to draw: one encrypted under a password nobody gave, one encrypted for a certificate whose key nobody gave, one
encrypted by a method this program does not know, one that is no PDF, one whose list of pages cannot be read, and one that holds no
page. A profile may ask, by `[profile] unopenable-source = "envelope"`, for a PDF/A-4f file of one page with the file inside unchanged.

This program composes that page, so the exception is bounded. It says the file's name, its size, its SHA-256 and which of the
six it is, in fixed words, and nothing else; no profile and no document can add to it. It is written for those six kinds of
file and at 4f alone. No shipped profile asks for it. The report says that the document needs a person, and the exit status is not
that of a converted document. What stays on the far side: a cover page for a document that did open, a text a user supplies, and
any page that says something of what the file contains.

Ratified 2026-12-24 (`doc/questions/Q2750`, `A2750`: "agreed", option 2), and widened from three kinds of file to six by `Q2783`,
`A2783`; ADRs 10022 and 10627 are the construction. It is reopened if the page is asked to carry anything not computed from the
arriving bytes or their name, if a shipped profile is to take it, or if it is wanted for a seventh kind of file.

### A page laid out by a producer's own XFA template

**A page laid out by a producer's own XFA template.** Where a document's interactive form carries
an XFA resource whose template is not XFAF — Table 29's `/NeedsRendering` is `true`, or the
template states an `occur` whose bounds differ, a `subformSet` or other grammar XFA 3.3 excludes
from XFAF (pages 272–273) — the pages that template generates, laid out by XFA 3.3's own layout
and binding rules from the template and the document's own data, are on the near side. Every mark
on such a page is one the template names; what this program decides is only what XFA 3.3's
algorithm decides. Nothing may be placed on it that the template and its data do not state, and a
page so laid out is said to be generated, in the window's title or report, as an appended page is.

**The argument, and the test it fails.** It passes ADR 1120's provenance test — every mark is the
producer's: a `draw`'s text, a field's value and caption, a border, a barcode the template types
and the data fills — and it fails ADR 1123's second part, because no clause of ISO 32000-2 fixes
the positions: XFA 3.3, the text §K.2 names as the format of the resource, fixes them instead. The
sentence the owner accepted is that **a normative reference's layout algorithm may stand where a
clause's position would**. The case for it is the target: "every PDF that exists renders as its
producer specified", and the producer of a `/NeedsRendering` file specified its pages in the
template, not in the wrapper page. What stays on the far side: a watermark, a stamp, text this
program composes, HTML to PDF, and any layout whose source is not the document's own template.
§K.1's permission ("a PDF processor may choose to not implement this feature") is taken until the
build lands, and said, as it was.

**When, and the first requirement.** It is built after the ISO 32000-2 ledger rows reach their
final states, in the order `doc/todo/78` section 4 lists — the merge and page one's launch cost
first. Its first requirement is the owner's: at the reader's script level `off`, which is the
default, page one is laid out from the template and the data alone, and the window says that the
form's scripts did not run. Until it is built, a `/NeedsRendering` document shows the page its
producer wrote for processors that decline, and every window says it is an XFA form and what is
shown instead (ADR 1932).

**Barcodes.** A template's `<barcode>` is one of the marks the template names. Its symbologies are
built from public sources where that is reasonable, the edge cases a missing ISO text leaves open
written down under principle 5, and an ISO text is bought only where it is not (`doc/questions/A840`
item 3); ADR 2877 places the encoders and says what is built.

Ratified 2026-11-13 (`doc/questions/Q840`, `A840`: "agree on 1 and 2"); RFC 0011 section 7 is the
construction as asked, `doc/todo/78` the price (ADR 2837), ADR 2876 the amendment. It replaces the
exclusion `doc/questions/A639` kept until that price was measured. It is reopened if a page is
asked to carry anything the template and its data do not state, or to be laid out by any algorithm
but XFA 3.3's.

### Text recognised in a producer's picture

**Text recognised in a producer's picture**, laid over that picture in text rendering mode 3, which marks nothing. It is written only when a person saves it or a command asks
for it, the picture is not replaced, a page that has text already is left alone, and what was recognised is marked as recognised wherever it is shown or copied. On the
far side: a word corrected by what is probable, and a scan redrawn in type. Ratified 2026-12-28 (`doc/questions/Q2948` item 3, `A2948`: "otherwise please start the plan"); ADR 10952 is the construction.

### The box of a signature

**A signature's appearance, made of the certificate's name, the time, and the reason and place the person typed**, in fixed words, with a picture the person chose. It says nothing
this program has not from one of them, and it does not say *valid*. Ratified 2026-12-28 (`doc/questions/Q2948` items 3 and 7, `A2948`: "otherwise please start the plan"); ADRs 10917 and 10919 are the construction.

### A page drawn as a picture because its painting is what makes the file large

**A page of an open or named document, or the heavy part of that page, drawn as the picture this reader draws of it, because the instructions that paint it are what makes the file large, where a person
chose it.** Every mark is the producer's as this reader draws it; the program adds none. What binds it:

- **It is measured, not guessed.** The page's painting and its picture at the chosen resolution are both weighed, compressed as they would be written, and the picture is taken only where it is
  smaller. What loses nothing is tried first.
- **Only what is heavy is drawn.** Where a run of paths alone can become a picture in its own place in the painting order, letters and photographs stay what they were. Only where that cannot be shown to
  look the same is the whole page drawn, and then the characters the file itself names are laid over it in text rendering mode 3.
- **Links, fields, notes, bookmarks and tags stay**, since they are not painting. A tag whose marks went into the picture keeps its place and its words.
- **The loss is said before the file is written**, with the pages by number and the resolution: the lines no longer stay sharp when enlarged, and they cannot be taken out and edited.
- **It is chosen**, in the window by its own tick, on a command line by its own word; no *make smaller* does it by default, and no profile of the archive converter gains it from here.
- **The result is a new file.** The opened one is not touched.

On the far side: drawing a page to hide what is on it, which is a redaction; a page this reader could not draw whole, or drew with a report that something is missing; a page drawn so that it looks better.
Ratified 2026-12-28, the project owner's own words (`doc/questions/A2948`): "it was the only tool which realized that the only way to resize a file with an extreme number of paint instructions must be rendered".
ADR 11056 is the construction. It is reopened if a page is to be drawn with nobody choosing it.

### XFA's static half, which needed no amendment

**XFA's static half is in scope** (RFC 0011, cut where XFA 3.3 cuts static from dynamic by ADR
2380; `doc/questions/A633`, `A639`): a hybrid form's template behaviours — its `datasets` packet
kept consistent on save, formatting, validations, calculations and events — at one round per
batch, every mark still the AcroForm widget's. Annex K is normative and in ISO 32000-2; what is
documented separately is the XFA template architecture. Annex K also says why the static half
needs no layout: in a conforming hybrid file "[t]he other entries in the interactive form
dictionary shall be consistent with the information in the XFA resource", so the AcroForm this
tree reads *is* the form.

## What a person does to a document already open

What a person does to a document they have open is not authoring. The marks are theirs. In scope: an annotation; a field filled or added, its order, and a sum over fields
written in the forms every reader knows; a line of the page changed or added, its look with it; a thing on the page moved, sized, replaced or taken away; the same thing put
on many pages, with page numbers, dates and Bates numbers counted by this program from the pattern the person gave; layers, bookmarks, page labels, title and the
other document information; tags, and the words for a picture. **The test is who gives the marks**, and three duties bind it: what nobody touched stays where it was; what
this program had to choose is shown before it is kept; what it guessed is written only after a person took it.

It is written back by §7.5.6's incremental update: the new objects and a new cross-reference section appended, and the producer's bytes stay in the file. This tree already reads that
construction (ADR 0100). `pdf_syntax::Document` is not changed by an edit: a content edit is an entry in the
log beside it, and the interpreter is given the changed stream in place of the old one. A redaction and a clean copy are new files.

On the far side: a document begun from an empty page; a page whose arrangement this program chooses; **a paragraph set again**, where this program would choose the line breaks, which the owner is asked
about when it comes near (stage 11 of `doc/products/plan.md`); words, pictures or drawings made by this program, or by
an agent and taken by nobody; a guess written with nobody asked; a change to a file made by a tool to which nobody stated it.

Ratified 2026-12-28 (`doc/questions/Q2948` item 3, `A2948`: "otherwise please start the plan"); ADRs 10800, 10805, 10810, 10820 and 10834 are the constructions. It is reopened if an edit is
asked to move what nobody touched, or to write what nobody saw.

## Two rules of the principles that the same answer changed

- **One file of settings before page one** (principle 2). Ratified 2026-12-28 (`doc/questions/Q2948` item 11, `A2948`), on the condition that the counted start stays inside its present bands. It holds the window's
  size, the form of its tools, the page colours, the layout, and a restriction's level the person changed; ADRs 10754 and 10988 are the construction. It is reopened if a sixth thing is to stand in it, or if a band would have to move.
- **Tesseract and a card's driver** (principle 3). Ratified 2026-12-28 (`Q2948` items 8 and 9, `A2948`). Tesseract runs in a locked worker of its own, given pixels and giving back characters with their places, after a look at
  what there is in Rust (ADR 10952). The PKCS#11 driver runs in a process of its own, given a digest and a PIN and never the document (ADR 10918). Enchant was refused in the same answer: spelling waits for a
  checker in Rust.
