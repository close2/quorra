//! The middle stage: what the converter decides about a requirement the document failed.
//!
//! **The spine of the verb.** [`REMEDIES`] is the decision table, [`Decision`] is what one row
//! becomes once the caller's authorisations and the document's own preparations are known, and
//! everything in the other four files hangs off that answer: [`super::prepare`] builds what a
//! decision needs, [`super::rewrite`] carries it out, [`super::report`] says what it was.
//!
//! Nothing here reads the standard and nothing here touches the document. `pdf_archive::check` is
//! the reading and [`super::prepare`] is the document; this file is a pure function from a failed
//! requirement's identifier to one of five answers, which is what makes the table reviewable by
//! somebody who is not reading Rust.
use super::ArchivePlan;
use super::prepare::{FlaglessAnnotations, Prepared};
use super::rewrite::Rewrite;
use super::to_unicode::unknown::losses_of;
use pdf_archive::Judgement;
use pdf_archive::survey::DeviceFamily;

// One module a requirement family, each holding that family's rows of the four tables below and
// the sentences those rows quote; this file keeps the shared types and the dispatch, and
// `doc/adr/2634` is the split.
mod annotations_and_attachments;
mod cause;
mod colour_and_graphics;
mod content_stream_fences;
mod files_and_structure;
pub(super) use files_and_structure::LIMITS_IN_A_CONTENT_STREAM;
mod fonts;
pub(super) use fonts::STANDARD_ENCODING;
mod metadata;

pub use cause::Cause;
use colour_and_graphics::{cmyk_answer_under_part_four, cmyk_answer_under_part_two, rgb_answer};
pub(super) use content_stream_fences::ODD_HEXADECIMAL_DIGITS;
pub(super) use content_stream_fences::odd_hexadecimal_digits_on_a_page;
use content_stream_fences::{SYNTAX_INSIDE_CONTENT, in_a_content_stream};
pub(super) use fonts::THE_GLYPH_IS_NOT_IN_THE_PROGRAM;
use fonts::embedded_faces;
use metadata::{CONTAINER_DISCARDED, discards_a_container};

/// Something a conversion can throw away, which a user has to authorise first.
///
/// section 3 of `doc/pdf-a-conversion-limits.md`: "Each of these can be done. Each throws something
/// away. None of them may happen silently." A batch tool has nobody to ask — the same wall
/// `pdf_transform::Refusal::Unanswered` meets for Table 22's restrictions — so the question is asked
/// *before* the run, on the command line, and a loss nobody authorised stops the conversion
/// instead of happening quietly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Loss {
    /// section 4.7: an image's `/Interpolate` turned off.
    ///
    /// The one row of that table marked *not quite mechanical*, and the reason is in the row:
    /// interpolation is image smoothing, so a low-resolution image that had it on will look
    /// blockier afterwards. Nothing is deleted and no mark moves; what changes is how a
    /// conforming reader is told to sample the image it already has.
    ImageSmoothing,
    /// section 3.9: a metadata property its own predefined schema does not define, removed.
    ///
    /// ISO 19005-2 section 6.6.2.3.1 requires every property to *use* the schema whose namespace
    /// it names, and a packet can name a predefined namespace without using it — a value of one
    /// type where the schema defines another. Three routes exist and two are closed: correcting
    /// the value invents content, because a schema says what shape a value has and not what this
    /// document meant, and describing a predefined schema in section 6.6.2.3.2's extension
    /// container would misrepresent it in the file itself. What is left is removing the property,
    /// which throws away what its producer wrote — so the report names every one, its namespace
    /// and the value that was there, and a user can restore it by hand or supply a corrected
    /// source.
    MetadataProperty,
    /// ISO 19005-2 section 6.6.2.1, ISO 19005-4 section 6.7.2.1: a metadata packet this tree
    /// cannot read, replaced by one this conversion composes.
    ///
    /// The three editors beside this one write into a producer's packet *by span* — a property
    /// cut, a prefix moved, the identification schema restated — and a packet that will not
    /// parse, states more than one `rdf:RDF` element or breaks the data model has no spans to
    /// write into. Two answers exist and `doc/questions/A48` closes one of them: repairing the
    /// packet is this converter deciding what a malformed one meant. What is left is replacing
    /// it, and everything the producer recorded in it stops being metadata.
    ///
    /// **What the replacement states is decided by where the stream is.** The catalog's carries
    /// the identification schema and the events this conversion recorded, which is the packet
    /// `pdf_model::xmp::packet` already writes for a document that had none; every other
    /// metadata stream carries a packet stating no property, because nothing in the file says
    /// what the unreadable one meant.
    ///
    /// **The producer's own packet is kept where the configuration asks for it.** `remedy =
    /// "preserve"` with `original = "page"` lays its bytes out on a page appended to the
    /// document (`doc/adr/1014`), so what stops being metadata is still in the archive for a
    /// person to read and a machine to re-parse. Authorising the loss without that keeps
    /// nothing, and the report names every stream whose packet went either way.
    MetadataPacket,
    /// section 3.7: an annotation that stated no flags is made printable.
    ///
    /// ISO 19005-2 section 6.3.2 and ISO 19005-4 section 6.3.2 require every annotation but a
    /// `Popup` to state an `/F`, and require its `Print` bit to be set. §12.5.2's Table 166 gives
    /// `/F` a default of 0, so an annotation stating none has every flag clear — and §12.5.3's
    /// Table 167 says what a clear `Print` bit means:
    ///
    /// > If clear, never print the annotation, regardless of whether it is rendered on the screen.
    ///
    /// So the file, read as the standard defines it, says this annotation is never printed, and
    /// the only `/F` that satisfies the requirement says the opposite. Nothing is deleted and no
    /// mark moves on screen; what is lost is the producer's statement about the printed page.
    ///
    /// **How much it costs depends on whether the annotation has an appearance**, and the same
    /// table says so: "If the annotation does not contain any appearance streams this flag shall
    /// be ignored." An annotation with no `/AP` therefore prints no differently for this; one
    /// with an `/AP` now appears on paper where it did not.
    AnnotationPrinting,
    /// ISO 19005-2 section 6.2.8.3, ISO 19005-4 section 6.2.7.3: the colour space specifications
    /// a JPEG 2000 image states beside the one it uses, removed.
    ///
    /// Both parts require exactly one specification to be marked as the best available where the
    /// data states several, and require the method a colour box states to be one of three. The
    /// route that restates nothing is **removal**, because the sentence after the method's says a
    /// conforming processor shall use only the selected colour space and shall ignore all the
    /// others — so what goes is what the target itself directs a processor to ignore.
    ///
    /// What it costs is one sentence of ISO 32000-2 §7.4.9:
    ///
    /// > If the colour space is given by an unsupported ICC profile, the next lower colour space,
    /// > in terms of precedence and approximation value, shall be used.
    ///
    /// The removed specifications are that fallback chain. A processor that can use the kept
    /// specification sees no difference at all; one that cannot now falls back to a device space
    /// rather than to the producer's second choice. Not one image sample is touched either way.
    Jpeg2000ColourFallback,
    /// section 3.6: the cryptographic assertion of every signature the source carries.
    ///
    /// A signature covers a byte range of one file — §12.8.1 — and a conversion rewrites every
    /// offset, so no output of this verb can carry the source's signatures as signatures; what
    /// it can do is carry the dictionary into bytes it no longer covers, which is a signature
    /// that lies and is what this verb wrote until ADR 1006. So the assertion is *removed*: each
    /// signature field loses its `/V` and keeps its widget and appearance (§12.7.5.5), the
    /// permissions dictionary loses the `DocMDP` and `UR3` entries that rested on the signature
    /// (Table 263, §12.8.2.3), and the form's `AppendOnly` flag is cleared (Table 225).
    /// `super::signatures` has the sentence deciding each.
    ///
    /// What is lost is exactly what a signature told a reader: who signed, when, and that the
    /// bytes had not changed since. **All three are written into the report before they go**,
    /// each signature named with its `/Name`, its `/M`, and what verifying it over the *source*
    /// found — so a reader of the output can still learn what the source asserted, from the
    /// report if not from the file. No mark on any page moves.
    ///
    /// Not a default and never mechanical, however invisible on the page: the assertion is the
    /// point of a signed document, and section 3.6 classes its loss *Ask, loudly*.
    SignatureAssertion,
    /// section 3.2: an annotation of a subtype ISO 19005 does not admit, taken off the page.
    ///
    /// ISO 19005-2 section 6.3.1 admits no annotation subtype ISO 32000-1 does not define, and
    /// strikes `3D`, `Sound`, `Screen` and `Movie` by name; ISO 19005-4 section 6.3.1 strikes the
    /// last three. Neither clause offers any way to keep such an annotation, so the only rewrite
    /// that meets the requirement removes it — section 3.2 of
    /// `doc/pdf-a-conversion-limits.md` classes that *Ask*, and re-badging it as a subtype the
    /// part admits is `doc/adr/0816`'s fence rather than a fix, because that invents an
    /// annotation the producer did not write.
    ///
    /// **What goes with it is everything the annotation carried except its marks.** A `Sound`
    /// annotation's sound, a `Movie`'s movie, a `Screen`'s rendition, a `3D`'s artwork, a
    /// `RichMedia`'s content, and each one's `/Contents` description: none of them is content any
    /// of the six targets holds, which is why the clause strikes the subtype at all.
    ///
    /// **Its marks are a separate question, and the configuration is where it is answered.** The
    /// normal appearance is a form `XObject` the producer wrote and §12.5.5 makes it what a
    /// reader draws for the annotation, so `remedy = "preserve"` keeps those marks on a page
    /// appended to the document rather than losing them with the rest (`doc/adr/1099`). Without
    /// it the page loses the mark, and the report names the page it was on.
    ForbiddenAnnotation,
    /// section 3.3: the behaviour an action carried, removed with the action.
    ///
    /// ISO 19005-2 section 6.5.1 and ISO 19005-4 section 6.6.1 forbid whole action *types*,
    /// sections 6.5.2 and 6.6.3 the additional-actions dictionary that triggers them, and both
    /// parts' section 6.4.1 a widget's or field's `/A`. None of the three offers anywhere to put
    /// what goes: a `Launch` action names a path on somebody's disk, and a `ResetForm`, an
    /// `ImportData` or a `Hide` has no representation at all outside a running reader.
    ///
    /// **What it costs is stated in one sentence and it is a large one: buttons stop doing
    /// things.** A form that computed its own fields stops computing them, and at a PDF/A-2
    /// target there is nowhere in the file to put what it computed — ISO 19005-4 section 6.4.1's
    /// XFDF route needs an embedded file, which ISO 19005-2 section 6.8 excludes outright.
    ///
    /// **What it does not cost is a mark.** Every content stream crosses this conversion byte for
    /// byte; what changes is what a reader does when a user clicks. And **the actions behind a
    /// removed one survive it**: §12.6.2's `/Next` chain is spliced rather than dropped, because
    /// a `GoTo` behind a `Launch` is failing no requirement (ADR 1175).
    ///
    /// Not mechanical, for `doc/pdf-a-conversion-limits.md` section 3.3's reason: it classes this
    /// *Ask*, and every removal is named in the report before it goes.
    InteractiveBehaviour,
    /// section 3.5: the document's encryption, and with it Table 22's permission flags.
    ///
    /// ISO 19005-2 section 6.1.3 and ISO 19005-4 section 6.1.3 forbid an `/Encrypt` key in the
    /// trailer outright, and sections 6.1.7.2 and 6.1.6.2 forbid a `Crypt` filter naming anything
    /// but `Identity`. Neither offers a conforming file any way to stay encrypted, so the one
    /// rewrite that meets them writes the document out with no encryption at all —
    /// [`Rewrite::EncryptionRemoved`].
    ///
    /// **No mark moves and no value changes.** §7.6.2 makes encryption a property of the file:
    /// every string and every stream this conversion carries was decrypted when the source was
    /// opened, so the output holds exactly what the source held. What is lost is the *file's*
    /// requirement of a key.
    ///
    /// **What goes with it is a statement, and the statement is kept.** §7.6.4.2's Table 22 flags
    /// say what the producer asserted a reader may do — print it, copy from it, change it — and an
    /// unencrypted file asserts none of them. Enforcement cannot survive; the assertion can, so
    /// every flag the source stated is written into the report and into the output's own
    /// `xmpMM:History` before it goes. `doc/adr/1187` is the argument, and it is
    /// `doc/pdf-a-mitigations.md` section 2's `preserve` beside the `discard`.
    ///
    /// Not mechanical, however invisible on the page: `doc/pdf-a-conversion-limits.md` section 3.5
    /// classes it *Ask* and never a default, because the archived copy becomes readable by anybody
    /// holding it.
    Encryption,
    /// ISO 19005-2 section 6.1.13: an out-of-range optional page boundary entry, removed, where
    /// its removal changes the region a reader computes.
    ///
    /// §7.7.3.3's Table 31 makes `/MediaBox` required and the crop, bleed, trim and art boxes
    /// optional, and §14.11.2.1 gives each optional one a default that is another box in the
    /// same file — the crop box's "default value is the page's media box", the other three's
    /// "the page's crop box". So removing an out-of-range entry is the page saying itself the
    /// way Table 31 admits rather than an edit to what it says, and `doc/adr/1210`'s predicate
    /// decides whether it is free: §14.11.2.1 requires that
    ///
    /// > If the bounds of the crop, trim, bleed or art box extends outside of the bounds of the
    /// > media box, a processor shall treat the box as its intersection with the media box.
    ///
    /// Where that intersection is what the default would give, no reader computes anything
    /// different and the removal is mechanical rather than this loss. **This is the other
    /// case**: a box too *small* to meet the limit, or an over-sized one a narrower crop box
    /// stands behind, where a reader would clip, trim or place the page's content differently
    /// afterwards.
    ///
    /// **No mark moves and no content is deleted.** What changes is the region a production
    /// process is told to clip or trim to, which is what the boxes are for; the report names
    /// every entry that went, the page it was on, and the rectangle a reader computed before
    /// and after. A failing **media box** is not this loss and never reaches it: it is the one
    /// boundary Table 31 requires, so there is nothing to fall back to and the requirement
    /// stays refused by name.
    PageBoundary,
    /// section 3.7: an annotation whose producer hid it, removed from the page it was on.
    ///
    /// ISO 19005-2 section 6.3.2 and ISO 19005-4 section 6.3.2 require an annotation's `/F` to
    /// set `Print` and to leave `Hidden`, `Invisible`, `NoView` and `ToggleNoView` clear, and
    /// they offer nothing to put in the place of one that does otherwise. So the document has two
    /// futures and no third — the annotation becomes visible and printable, or it goes — and
    /// `doc/pdf-a-conversion-limits.md` section 3.7 makes removal the default of the two, because
    /// an annotation somebody hid was hidden on purpose and showing it puts a mark on a page its
    /// producer kept off.
    ///
    /// **This is the half that states flags.** An annotation stating no `/F` at all is
    /// [`Self::AnnotationPrinting`] and is written rather than removed, because §12.5.2's Table
    /// 166 default of 0 is an absence rather than a decision.
    ///
    /// What is lost is the annotation and everything only it reached; the report names each one,
    /// its page, its subtype, the flags its producer wrote, and whether it drew a mark.
    HiddenAnnotation,
    /// section 3 of `doc/pdf-a-mitigations.md`'s annotation entry: a rollover or down appearance,
    /// dropped.
    ///
    /// ISO 19005-2 section 6.3.3 and ISO 19005-4 section 6.3.3 admit `/N` in an appearance
    /// dictionary and no other key. §12.5.5's Table 170 makes `/R` and `/D` optional and gives
    /// each the same default — the value of the `/N` entry — so a reader of the output draws the
    /// normal appearance where it drew the producer's rollover or down one, and the states the
    /// clause describes are the states it still has.
    ///
    /// What is lost is the artwork itself: the marks §12.5.5 has a reader draw while the pointer
    /// is over the annotation or the mouse button is held down are no longer in the file.
    AppearanceStates,
    /// section 3.8: an optional content configuration's automatic states, removed.
    ///
    /// ISO 19005-2 section 6.9 forbids the `/AS` entry. §8.11.4.3 makes it the array that has a
    /// processor set group states from external factors — the viewing magnification, the system
    /// language, whether the page is being printed — so removing it leaves the document in
    /// whatever state the configuration's own `/BaseState`, `/ON` and `/OFF` put it in, and
    /// nothing switches thereafter.
    ///
    /// **A PDF/A-4 target loses nothing here and the report says so**: ISO 19005-4 section 6.10
    /// keeps the key and requires a conforming processor to ignore it, which is the same document
    /// for a reader and the producer's array still in the file.
    AutomaticStates,
    /// ISO 19005-2 section 6.4.1, ISO 19005-4 section 6.4.1: a form whose appearances a reader
    /// was asked to build, left as the producer wrote it with the request removed.
    ///
    /// §12.7.3's Table 224 makes `/NeedAppearances` "\[a] flag specifying whether to construct
    /// appearance streams and appearance dictionaries for all widget annotations in the
    /// document", and both parts forbid the file to ask. Two answers follow and the operator
    /// chooses between them: the appearances are constructed first, which loses nothing and is
    /// the `Decision::Stated` this row takes by default, or the flag goes on its own — and then
    /// **a field whose appearance its producer never wrote is blank in the archive**, and one
    /// whose stored appearance shows another value than the field holds goes on showing it,
    /// because nothing is left to tell a reader to draw it.
    ///
    /// That is the loss, and it is the second answer only: an operator's choice, which no shipped
    /// profile makes. `construct = true` is what a caller who says nothing gets.
    FieldAppearances,
    /// ISO 19005-2 section 6.4.2, ISO 19005-4 section 6.4.2: the XFA resource, removed with the
    /// key that named it.
    ///
    /// Neither part offers anywhere to put it, and what goes is what the template carried beyond
    /// the fields themselves — the calculations, the validations and the formatting. **What does
    /// not go is the form**: ISO 32000-2 Annex K requires a file stating the key to keep its
    /// interactive form dictionary consistent with the resource, field for field and value for
    /// value, so the `AcroForm` this conversion writes is the form the XFA described.
    ///
    /// **Not a mark, and not a page.** Every content stream crosses this conversion byte for
    /// byte; what stops is a form engine recomputing fields as somebody fills them in. A document
    /// whose own `/NeedsRendering` says its pages are regenerated is the case where the
    /// `AcroForm`
    /// is *not* the document, and `doc/adr/1257` refuses that one by name rather than pricing it
    /// here.
    XfaForm,
    /// ISO 19005-2 section 6.8, ISO 19005-4 section 6.9: an embedded file the target does not
    /// admit, taken out of the document.
    ///
    /// Both clauses require an embedded file to conform to a part of ISO 19005 — part 2 to
    /// ISO 19005-1 or -2, plain PDF/A-4 to a part of its own — and neither offers anywhere to
    /// put one that does not. So the file specification and the bytes under it go, and what is
    /// lost is the attachment itself: a spreadsheet, an invoice's XML, a scanned original.
    ///
    /// **The other three answers are the configuration's and are better where they are open.**
    /// `doc/rfc/0007` section 4.6 ranks them: attach unchanged, which PDF/A-4f and -4e admit and
    /// this row does not bind at; derive a conforming PDF from the bytes with a declared tool,
    /// which `remedy = "derive"` reaches; and the owner's own XML departure, which keeps an
    /// attachment a part of ISO 19005 will not. This is the last of the four, and the report
    /// names every file that went.
    ///
    /// **No mark on any page moves.** The attachment was never drawn; what changes is that the
    /// archive no longer carries it.
    EmbeddedFile,
    /// ISO 19005-2 section 6.2.5, ISO 19005-4 section 6.2.5: a graphics state's transfer
    /// function other than the identity, removed.
    ///
    /// ISO 32000-2 §10.5's function is applied by this reader, so the colours drawn under the
    /// state move once it is gone. §8.4.1's Table 52 makes it a function "to compensate for
    /// nonlinear response in a particular output device", and §10.5 says a page description meant
    /// to be device-independent should not define one — but a file that does may depend on it for
    /// what its page shows on paper as on a screen: `issue6931_reduced.pdf`'s logo is a near-black
    /// negative without its function. So no shipped profile authorises it; an operator does.
    ///
    /// **What is not lost is the function itself**: each one is written into the output's own
    /// `xmpMM:History`, in clause 7's syntax and its data decoded, before it goes, and the report
    /// names every graphics state it went from (`doc/adr/1964`). A file whose every `/TR` is the
    /// name `Identity` costs nothing here and is not asked.
    TransferFunction,
    /// ISO 19005-2 section 6.2.5, ISO 19005-4 section 6.2.5: a halftone's `HalftoneName`,
    /// removed.
    ///
    /// ISO 32000-2 §10.6.5.1 makes the name a pointer into a marking device's own halftones, which
    /// such a device "may" use in place of the dictionary's parameters. **Nothing a screen shows
    /// moves** — §10.6.1 says halftoning is not required on a device that reproduces continuous
    /// tone, and this reader is one — so what is lost is the instruction to a press: one holding
    /// a halftone of that name screens with the dictionary's own parameters instead. A halftone
    /// that is only a name is refused rather than removed (`doc/adr/1965`).
    HalftoneName,
    /// ISO 19005-2 section 6.2.5, ISO 19005-4 section 6.2.5: a halftone of a type other than 1 or
    /// 5, replaced by the device's own, and part 4's halftone origin, removed.
    ///
    /// A threshold halftone is a whole screen, so the graphics states naming it set Table 57's
    /// `Default` — the halftone in effect at the start of the page — and the halftone leaves the
    /// file; `HTO` places a screen and is simply removed. **Nothing a screen shows moves**, for
    /// §10.6.1's reason as [`Self::HalftoneName`]; what is lost is the producer's screen on a press,
    /// which screens those marks with its own halftone, at its own origin (`doc/adr/2034`).
    Halftone,
    /// ISO 19005-2 section 6.2.4.2, ISO 19005-4 section 6.2.4.2: overprint mode 1, set to 0 in the
    /// graphics states that set it, where one of them also governs a `DeviceCMYK` mark.
    ///
    /// ISO 32000-2 §8.6.7 makes the mode act on `DeviceCMYK` marks painted with overprinting on: a
    /// zero component "shall leave the corresponding component of the previously painted colour
    /// unchanged". With the mode at 0 it paints that component out, so a press — or a reader
    /// simulating one — composites such a mark differently: black text stops overprinting the
    /// colour under it. **Nothing this reader's window draws moves**, because the mode acts here
    /// only where a group blends in four components, and a mark there is refused rather than
    /// offered (`doc/adr/1978`). Where the states govern only `ICCBased` marks, changing the mode
    /// moves nothing the standard defines and is not asked.
    OverprintMode,
    /// ISO 19005-2 section 6.7.4: a `/Lang` that is not a language identifier states that the
    /// language is unknown.
    ///
    /// §14.9.2.2 admits two values and no third: the empty text string, "to indicate that the
    /// language is unknown", or a BCP 47 tag. Correcting a malformed tag is this converter
    /// deciding what language the producer meant, which `doc/questions/A48` forbids, and removing
    /// the entry would let §14.9.2.3's inheritance assert a parent's language over the text. So
    /// the entry is kept and states the one thing that is known — that nothing is — and what goes
    /// is the producer's own spelling, which a lenient reader might have understood. Nothing on
    /// any page moves; the report names every entry with the value it held, and `remedy =
    /// "supply"` with `language` writes the operator's tag instead (`doc/adr/2066`).
    LanguageIdentifier,
    /// ISO 19005-2 section 6.2.11.4.1, ISO 19005-4 section 6.2.10.4.1: a font this viewer draws
    /// from a face of this machine's is embedded with the face this program ships instead.
    ///
    /// ADR 0270 lets the viewer take a machine's face of the same family where the document's
    /// encoding names characters the shipped face lacks, and that face is not this program's to
    /// embed: ISO 32000-2 §9.9.1 makes embeddability a fact about a licence. Where every code the
    /// page shows has a glyph in the shipped face, embedding it draws every mark the page makes, at
    /// the same widths — **what changes is the shapes**, from the machine's face to the one a
    /// reader without it already draws. §9.5's NOTE 5 leaves the face of a font the file does not
    /// carry to the processor, so nothing the file states is lost; what this viewer's window
    /// showed on this machine is (`doc/adr/2162`).
    MachineFace,
    /// ISO 19005-2 section 6.2.11.4.1, ISO 19005-4 section 6.2.10.4.1: a font this viewer draws
    /// from the face this program ships, narrowed to the file's widths, is embedded with that face
    /// as it is.
    ///
    /// ADR 0358 has the viewer draw a substitute's outlines at the horizontal scale that fits its
    /// advances to the file's `/Widths` (`pdf_font::LoadedFont::stretch`); an embedded program is
    /// drawn as its producer shipped it, at none. Embedding the unmodified face keeps every
    /// position the file states and every glyph the page selects, and draws each glyph at the
    /// face's own width instead of the fitted one. §9.5's NOTE 5 leaves the face of a font the
    /// file does not carry to the processor, so nothing the file states is lost; what this
    /// viewer's window showed is (`doc/questions/A566`, `doc/adr/2262`).
    SubstituteStretch,
    /// ISO 19005-2 section 6.2.11.4.1, ISO 19005-4 section 6.2.10.4.1: an `Adobe-Identity`
    /// composite font the file does not embed is given a shipped face's glyphs, each chosen by
    /// the character the font's `/ToUnicode` states for its code.
    ///
    /// ISO 32000-2 §9.7.5.2 forbids the identity `CMap`s with a non-embedded font, because such a
    /// CID indexes a program nobody supplied; the viewer draws these pages through the font's
    /// `/ToUnicode` all the same (ADR 0270), and the conversion writes that selection down. What
    /// is lost is the certainty that each mark is the glyph its producer drew: a `/ToUnicode` is
    /// §9.10's extraction aid, and a producer may have written it for searching rather than for
    /// drawing (`doc/questions/A570`, `doc/adr/2378`).
    GlyphsFromToUnicode,
    /// ISO 19005-2 section 6.2.11.7.2, Levels U and A: a code the pages show, of which the file
    /// states no character by any of ISO 32000-2 §9.10.2's methods nor in the program it embeds,
    /// is mapped to U+FFFD.
    ///
    /// The page is unchanged. What is lost is the level's promise for those codes: the clause's
    /// note asks for "useful values and not simply placeholders", and U+FFFD says that nobody
    /// knows the character (ADR 10021).
    ///
    /// ISO 19005-4 section 6.2.10.7 asks no character of a code, and one the file states none for is
    /// left out there and loses nothing. The loss is asked at part 4 where this reader counted on to a
    /// character past the last code a range defines and the map written cannot (ADR 10279).
    UnknownCharacter,
    /// ISO 32000-2 §9.10.3: a code past the last one a range of the font's `/ToUnicode` defines is
    /// written with the character this reader counts on to for it.
    ///
    /// The clause calls the mapping undefined and §9.10.2 lets a processor choose, so the archive
    /// reads as the source does here and the character is this reader's word, not the producer's: what
    /// is lost is that the file can no longer be told from one that states it (ADR 10626,
    /// `doc/questions/A2839`).
    CountedCharacter,
    /// ISO 19005-2 section 6.1.13 and section 6.1.8, ISO 19005-4 section 6.1.7: a name past the part's
    /// 127 bytes, or a bound name that is no UTF-8, has a new spelling wherever the file states it, and
    /// the file's history holds the old one whole (`super::limits`, ADR 10628).
    NameRenamed,
    /// ISO 19005-2 section 6.1.13: a name past 127 bytes is cut and the rest of it is kept nowhere. The
    /// plain cut of `doc/questions/A2586`'s principles, named as the loss it is (ADR 10628).
    NameCut,
    /// ISO 19005-2 section 6.1.13: a string past 32 767 bytes is cut where a reader looks for it, and the
    /// same dictionary holds the whole of it in a stream (ADR 10628).
    StringMoved,
    /// ISO 19005-2 section 6.1.13: a string past 32 767 bytes is cut and the rest of it is kept nowhere
    /// (ADR 10628).
    StringCut,
    /// ISO 19005-2 section 6.1.13: a number no form of which the part admits is written as the nearest one
    /// it does (ADR 10628).
    NumberClamped,
    /// ISO 19005-2 section 6.2.4.4 and ISO 19005-4 section 6.2.4.4: a second colourant under the name of
    /// another has a name of its own (`super::remedies`, ADR 10630).
    InkRenamed,
    /// ISO 32000-2 §9.6.2.1's Table 109, ISO 19005-2 section 6.2.11.4.1, ISO 19005-4 section
    /// 6.2.10.4.1: a simple font outside the standard 14 that states neither a descriptor nor
    /// `/Widths` is embedded with a shipped face and the widths this viewer lays it out by.
    ///
    /// Table 109 makes both required of every simple font but the fourteen, and Annex D publishes
    /// those fourteen's metrics; for any other name the standard states no layout. The viewer
    /// draws such a font from the face whose metrics its name resembles
    /// (`pdf_font::standard_metrics`), and the conversion writes that layout down as the font's
    /// `/Widths`, so the output states one reader's choice as the producer's. Another reader may
    /// have laid the same name out by the face it names (`doc/questions/A687`,
    /// `doc/adr/2504`).
    LayoutFromThisViewer,
    /// ISO 19005-4 section 6.2.4.3: a `DeviceCMYK` beside an RGB destination profile is licensed by
    /// a `DefaultCMYK` over the CMYK profile this program ships, a press nothing in the file names.
    ///
    /// Section 6.2.3 lets a file state one destination profile, so the licence left is a device
    /// independent `DefaultCMYK`, and an ICC CMYK profile states a press. ISO 32000-2 §8.6.4.1
    /// gives the device spaces no colorimetric meaning, so which press the four numbers were
    /// separated for is not in the file; the conversion states one, and what is lost is the
    /// certainty that it is the producer's. It is the press's mitigation, and the window's is the
    /// assumed inks (`doc/adr/2518`, `doc/adr/9846`). An operator's own press profile, supplied with
    /// `--output-intent-profile`, outranks it and costs nothing (`doc/adr/2130`).
    ///
    /// ISO 19005-2 section 6.2.4.3 takes it too: that part also admits a `DeviceN` default, but
    /// §8.6.5.6 has a default used, so that one draws every mark through §10.4.2.5's formula and
    /// is the loss [`Loss::CmykByFormula`] (`doc/adr/4065`).
    PressAssumed,
    /// ISO 32000-2 §7.5.5 Table 15, §7.7.2 Table 29, §7.7.3.2 Table 30: a document whose trailer,
    /// catalog or page tree node does not state the page tree is written out as the structure this
    /// viewer recovered.
    ///
    /// The standard makes `/Root` and `/Pages` required and defines no recovery when either fails;
    /// the viewer finds the pages by their own `/Type /Page` declarations all the same, and the
    /// conversion writes a catalog and a single page tree node listing them, each page the
    /// producer's with only the entries it owes its tree restated. What is lost is the
    /// producer's tree, which is not there to keep: another reader may find fewer pages, more
    /// pages or the same pages in another order (`doc/adr/2502`).
    RecoveredStructure,
    /// ISO 19005-2 section 6.2.11.4.1, ISO 19005-4 section 6.2.10.4.1: a page showing an
    /// `Adobe-Identity` composite font the file does not embed, whose codes no `/ToUnicode` names,
    /// is replaced by a photograph of itself as this viewer's window draws it.
    ///
    /// No face can be keyed to such a font, because the per-CID correspondence §9.7.4.2 makes the
    /// missing program's is what is missing; the window draws those marks blank (ADR 0270), and so
    /// does the photograph. What is lost is the page as content — its vector marks, its letters in
    /// every other font, its resolution independence — and **nothing a reader could extract**: the
    /// owner's gate admits only a page whose readback names no character (`doc/questions/A570`,
    /// `doc/adr/2394`), so both shipped profiles carry it.
    TextAsImage,
    /// ISO 19005-2 section 6.2.11.4.1, ISO 19005-4 section 6.2.10.4.1 and the content-stream rows
    /// the fence stops at: a page is replaced by a photograph of itself as this viewer's window
    /// draws it **whatever text it also shows**, where it shows an unembedded font no route of this
    /// program can carry or holds a fault of its content stream the target refuses.
    ///
    /// The wider gate of [`Self::TextAsImage`], and a loss of its own because what it takes is
    /// different in kind: the narrow gate admits only a page with nothing a reader could extract,
    /// and this one turns letters a reader could into pixels, with the text itself laid invisible
    /// under them (`doc/adr/9981`). It is the last resort of `doc/profiles/README.md`
    /// (`doc/questions/A694`, `doc/adr/2516`).
    PageAsImage,
    /// ISO 32000-2 section 14.7.5's content items: where a photographed page belongs to a document
    /// that states a structure tree, the tree's leaves that name the page — the marked-content
    /// sequences of its old content (section 14.7.5.2) and the objects only that content drew
    /// (section 14.7.5.3) — are taken out of the tree, and the rest of the tree is kept.
    ///
    /// A loss of its own, because what it takes is the tagging rather than the page: a reader
    /// that reads the document by its structure no longer finds the photographed page's text in
    /// it, while every other page reads as it did. The leaves go only where the photograph has
    /// already turned what they named into pixels, and Level A, which exists to keep the tagging,
    /// is offered no photograph at all (`doc/questions/A707`, `doc/adr/2516`). The number of
    /// leaves each page lost is named in the report and in the file's history.
    TaggingOfPhotographedPages,
    /// ISO 32000-2 section 8.11's optional content: where a photographed page belongs to a
    /// document that states optional content, the photograph is drawn in the configuration this
    /// viewer opens the document in — §8.11.4.3's default configuration `/D` as §8.11.4.5 applies
    /// it, its `View` usage included and §8.11.4.4's `Print` usage never — and each optional content group
    /// the page's content named is fixed in the state it was drawn in, its other state discarded.
    ///
    /// A loss of its own, because what it takes is the layers rather than the text: a reader that
    /// switches a group no longer changes what the photographed page shows, while every other page
    /// keeps its optional content and the document's `/OCProperties` stays. Level A and Level U are
    /// offered no photograph at all (`doc/questions/A717`). The groups each photographed page
    /// fixed, by `/Name` and by the state drawn, are named in the report and in the file's history.
    OptionalContentOfPhotographedPages,
    /// ISO 32000-2 §7.7.3.2 Table 30, §F.3.3 Table F.1: a page the page tree or the linearization
    /// parameter dictionary counts, and the file names a place for and does not hold there, is not
    /// in the archive; the count stated and the count carried are written into the report.
    ///
    /// A rebuilt structure ([`Self::RecoveredStructure`]) lists the pages this reader drew. Where
    /// the root's `/Count` or `/N` states more, and the difference is not a `/Kids` entry naming
    /// no object (§7.3.10's null, which is no page), the cross-reference information placed an
    /// object the reader could not read there: a page of the producer's whose bytes are not where
    /// the file says. Nothing is invented for it; what is lost is that page, and the report says
    /// how many the source stated and how many the archive holds (`doc/questions/A727`,
    /// `doc/adr/2596`).
    PageNotHeld,
    /// ISO 19005-2 section 6.2.2 and ISO 19005-4 section 6.2.2: a run of a content stream that
    /// ISO 32000-2 §7.3.3 spells as no number, and that this reader draws as the number it reads
    /// off the run's front (`33600.272.58` drawn as `33600.272`, ADR 1004), is written as that
    /// number.
    ///
    /// The page draws as the window drew it, and its text stays text: what is lost is the
    /// characters of each run after the number, which no reader of the source drew, and the
    /// run's own spelling, which the report and the statement page name with the number written
    /// (`doc/adr/2638`). It is answered ahead of the photograph, which the same profiles take for a
    /// page whose fault this does not reach.
    ContentAsDrawn,
    /// ISO 19005-2 section 6.1.7.2 and ISO 19005-4 section 6.1.6.2: a stream whose `/Filter`
    /// names a filter that is neither one of ISO 32000-2 §7.4's standard filters nor an
    /// abbreviation Table 92 gives one is written as this reader treated it — absent.
    ///
    /// §7.4 makes the filters a stream states the only route to its data (`doc/adr/2679`), so a
    /// filter this reader does not have leaves the data unread, and the window drew the page
    /// without it. An image or a form is written as a form that draws nothing, a page's content
    /// stream as one holding no operator, a font program is left out so the font is one with no
    /// program, and an object or cross-reference stream is not written, as the archive writes
    /// its own. The bytes are lost; the report, `xmpMM:History` and, where the profile asks, the
    /// statement page name each stream with its role, its filters and its length
    /// (`doc/adr/2689`).
    UndecodableStream,
    /// ISO 19005-2 section 6.2.11.4.1, ISO 19005-4 section 6.2.10.4.1: a font whose program this
    /// reader could not read — its data does not decode whole, or decodes to bytes that are not a
    /// program in the format they are filed under — and for which this viewer reaches no
    /// substitute face is embedded with a program whose every glyph the page shows draws nothing,
    /// at the widths the font dictionary states.
    ///
    /// ISO 32000-2 §9.9 counts such bytes as no program. This viewer draws such a font from a
    /// substitute face where the dictionary offers a route to one (`doc/adr/2870`), and the
    /// conversion then writes that face under the losses a font naming no program costs; this loss
    /// is the rest — a composite font with neither a `/ToUnicode` nor a known character collection
    /// (§9.7.4.2), or a program read whose encoding reaches none of its glyphs — which the viewer
    /// draws from the dictionary's metrics alone, marking nothing (`doc/adr/1094`); the program
    /// written keeps that page. What is lost is the front of the producer's program, which the conversion
    /// removes, and the substitute another reader may have drawn in its place from the font's
    /// descriptor, which §9.1 and §9.8.1 describe as what a font dictionary's information is for
    /// when the program is unavailable: the output states that the text draws nothing, where the
    /// source left that to the reader (`doc/adr/2830`).
    UnreadableProgram,
    /// ISO 19005-2 section 6.3.3, ISO 19005-4 section 6.3.3: an annotation whose `/DA` names a
    /// font the interactive form dictionary's `/DR` does not define is given the appearance this
    /// viewer draws for it, its text set in the stand-in ADR 0112 makes for that name.
    ///
    /// ISO 32000-2 §12.7.4.3 requires the name to "match a resource name in the Font entry of the
    /// default resource dictionary", and the file breaks that `shall`; the standard states no
    /// recovery, so the face is this viewer's choice and not the producer's. The appearance
    /// written names the stand-in under the `/DA`'s own name, and the fonts row embeds the face
    /// this viewer draws it in, which its own report names (`doc/adr/2858`).
    ///
    /// The same loss is a field whose `/DA` font the `/DR` does define, with no code for some of the
    /// value's characters: an archive may not hold part of a value, so the value is set whole in
    /// another face (`doc/adr/11156`).
    StandInFace,
    /// ISO 19005-4 section 6.2.10.8: an `/ActualText` entry holding a character of the Unicode
    /// Private Use Area is removed from the object that states it.
    ///
    /// ISO 32000-2 §14.9.4 makes the entry optional and its value "a character substitution for
    /// the content", "equivalent to what a person would see"; a Private Use value is one no
    /// reader knows the meaning of without the producer's private agreement, and part 4 forbids
    /// it outright. Taking out only the private characters would leave a substitution the
    /// producer did not write, which claims the content reads as less than it shows; removing the
    /// entry leaves the content's own text, with no replacement claimed. What is lost is the
    /// value, and the report names each object and the value it held (`doc/adr/2889`).
    ActualTextPrivateUse,
    /// ISO 19005-4 section 6.2.10.5: a Type 3 glyph procedure's `d0` or `d1` width is written as
    /// the font's `/Widths` states it.
    ///
    /// ISO 32000-2 §9.6.4's Table 111 requires the operand to "be consistent with the
    /// corresponding width in the font's Widths array", and §9.2.4 makes `/Widths` what advances
    /// the text position, so the page draws as it did; what is lost is the operand the producer
    /// wrote, which `xmpMM:History` keeps. A procedure two fonts reach at two widths is copied for
    /// the second (`doc/adr/2907`, `doc/questions/A865`).
    Type3WidthAsDrawn,
    /// ISO 19005-2 section 5.1, ISO 19005-4 section 5.1, through ISO 32000-2 §7.4.2 and §7.4.3: a
    /// stream whose `ASCIIHexDecode` or `ASCII85Decode` data stops before its end-of-data marker
    /// is written as the bytes this reader decoded, `FlateDecode`-encoded.
    ///
    /// The file states no bytes for the group the cut ended — §7.4.3 makes a partial group the
    /// encoding of the last bytes only where the `~>` marker follows it — so this reader decodes
    /// the complete groups and draws them (`doc/adr/3281`), and another reader may pad the
    /// partial group into bytes of its own. Writing what this reader decoded restates what the
    /// window drew rather than repairing the data; what is lost is the cut group's characters,
    /// and the report names each stream (`doc/adr/3462`).
    AsciiDataAsDecoded,
    /// ISO 32000-2 §14.8.2.2.2's last sentence: where a tagged document's annotation marks, or the pages
    /// of a file it attached (ADR 11617), are kept on a page this conversion appended, the marks stand outside the document's structure
    /// tree, enclosed in a marked-content sequence tagged `Artifact`, rather than in an element
    /// whose structure type this conversion would have chosen.
    ///
    /// A loss of its own, because what it takes is the marks' place in the document's logical
    /// structure and not the marks: the page draws what the window drew, and a reader that reads
    /// the document by its structure passes over it. What the annotation's appearance *was* —
    /// figure, text, decoration — was a fact only its producer held, and Table 355 makes the
    /// structure type required wherever an element is written (`doc/adr/1163`). Taken only at
    /// PDF/A-2b and the three PDF/A-4 flavours; Level A, whose subject is the logical structure,
    /// keeps the refusal (`doc/questions/A1011`, `doc/adr/3509`). Each page it is taken on is
    /// named in the report and in the file's history.
    TaggingOfPreservedMarks,
    /// ISO 19005-2 and ISO 19005-4 section 5.1 over the reader's log of repairs: a stream whose data
    /// a stage decoded only in part — data that runs out before its end-of-data, that breaks the
    /// filter's grammar part way, or whose check value disagrees — is written as the bytes this
    /// reader decoded through it, re-encoded as one `FlateDecode`.
    ///
    /// ISO 32000-2 §7.4 defines what each filter's data states, and damaged data states nothing
    /// past the damage, so another reader may recover more of it, or less, or other bytes. Writing
    /// what this reader decoded restates what the window drew rather than repairing the data; what
    /// is lost is the encoded bytes past the damage, and the report and the file's history name
    /// each stream (ADR 3522).
    DamagedDataAsDecoded,
    /// ISO 19005-2 and ISO 19005-4 section 5.1, through ISO 32000-2 §9.10.3 and §9.6.5.1: a font
    /// whose `/ToUnicode` is not a stream, whose `/Encoding` or `/BaseEncoding` names no
    /// predefined encoding, or whose `/Differences` holds an element out of its grammar is written
    /// as this reader read it — the entry removed, or the array written as the codes and names it
    /// assigned.
    ///
    /// The standard gives none of those values a meaning and this reader read past each, so the
    /// window drew what the restated font draws; what is lost is the producer's own words at those
    /// places, which a reader with a convention of its own may have read — a `/ToUnicode` naming
    /// `Identity-H` read as the identity map is the common one. The report names each font and
    /// entry (ADR 3570).
    FontMapsAsRead,
    /// ISO 19005-2 section 6.2.4.3's `DeviceN` `/DefaultCMYK` is written, whose tint transform is
    /// ISO 32000-2 §10.4.2.5's conversion, where the `ICCBased` default of the inks this reader
    /// drew the source through could not be (`doc/adr/4065`).
    ///
    /// §8.6.5.6 has the default "shall be used", so every `DeviceCMYK` mark of the output is drawn
    /// through that formula, which §10.4.2.1 calls a crude approximation and which is up to 115
    /// levels of 255 away from the assumed inks (`pdf_colour::colour::device_cmyk`); the colours
    /// the window showed are gone from the page, while the content stream keeps every value.
    CmykByFormula,
    /// ISO 19005 section 6.2.4.3's `DeviceGray` sentence is answered by the CMYK output intent
    /// this conversion adds alone, where the `/DefaultGray` of the grey the window drew is withheld
    /// (`doc/adr/4146`): a grey composited in four components, or content the survey could not
    /// walk to its end, beside a grey that is not (`doc/adr/4188`).
    ///
    /// Under that intent a conforming reader, and this one (ADR 2712), draws every `DeviceGray`
    /// colour as the press's black ink alone, so a grey or black the window showed outside a
    /// four-component group draws as that ink instead (`0 g` as the ink's dark grey); the content
    /// stream keeps every value.
    GreyAsThePressBlack,
    /// An image whose `/Alternates` this viewer drew one way in the window and another on paper —
    /// ISO 32000-2 §8.9.5.4's step c) `DefaultForPrinting` alternate, or a group a print event
    /// turned on — is written as the window drew it (`doc/adr/4187`).
    ///
    /// ISO 19005 removes the entry, so the archive holds one image at that object, and its
    /// section 6.9 has every reader draw the default configuration's state on screen and paper
    /// alike; what is lost is the image the source printed in its place.
    PrintedRendition,
    /// What the file states for a printer and no window shows is removed: a PostScript `XObject`, a
    /// form's `/PS` and its `/Subtype2` of `PS`, and the `/OPI` of a form or an image (ADR 9858).
    ///
    /// ISO 32000-1's 8.8.2 gives a PostScript fragment no effect on a screen, and its 14.11.7 has
    /// `/OPI` name the picture a prepress server puts in the place of the proxy the page holds. ISO
    /// 19005 forbids each, so every page keeps what the window drew and a PostScript printer or
    /// such a server no longer finds what it would have used instead.
    PostscriptForPrint,
    /// A structure element of a PDF 2.0 source written at PDF/A-2b or 2u whose namespace's type
    /// no mapping in the file brings to a standard type ISO 32000-1 defines — `MathML`'s `math`, or
    /// a PDF 2.0 type its namespace maps nowhere (ADR 4718's third decision, ADR 4815).
    ///
    /// The element, its `/S` and its `/NS` are kept, so a PDF 2.0 reader reads it as its producer
    /// stated; what is lost is that reading for a PDF 1.7 reader, which reads the element in the
    /// default namespace as no standard type. Neither level holds a structure's types to a
    /// requirement, and the meaning is the producer's to state, so nothing is chosen for it.
    UnmappedStructureType,
    /// A PDF 2.0 source's associated files written at PDF/A-2: `/AF` in the catalog or a structure
    /// element, and `/AFRelationship` and `/Thumb` in a file specification, ISO 32000-2's "(PDF
    /// 2.0)" keys (Q2332, ADR 7029).
    ///
    /// Every byte is kept, since ISO 32000-1 does not forbid a key it does not define and a PDF 1.7
    /// reader draws every page the same; what is lost is that reader's reading of the keys — which
    /// attached file is the document's source or data, and the attachment's thumbnail.
    AssociatedFileRelationship,
    /// A key PDF 2.0 added that no other answer reaches, kept in a file written at PDF/A-2 (ADR 11581).
    ///
    /// Every byte is kept, since ISO 32000-1 does not forbid a key it does not define, so this viewer
    /// and any other PDF 2.0 reader show the file as before; what is lost is a PDF 1.7 reader's
    /// reading of it, an annotation's blend mode or a page's own output intent among them.
    LaterConstruct,
    /// An annotation whose appearance dictionary selects no stream, written showing the nothing
    /// this reader draws for it (Q2328 option c, ADR 7093).
    ///
    /// ISO 32000-2 §12.5.2's Table 166 makes `/AS` what selects a state from a subdictionary and
    /// requires it there, and Table 170 requires `/N`; a file that breaks either states no
    /// appearance, and the window draws nothing. The annotation stays — its `/Contents`, its popup,
    /// its place in a structure tree — with `/AP << /N s >>`, `s` an empty form over its `/Rect`.
    /// What is lost is the producer's unselected streams (and, where `/N` was missing, the `/D`
    /// and `/R` beside it): a person who could have repaired the `/AS` by hand loses the material,
    /// and a reader that guesses a state shows something the archive no longer can.
    UnselectedAppearance,
    /// An embedded Type 2 `CIDFont` stating no `/CIDToGIDMap` in a file ISO 32000-2 describes,
    /// written with the `Identity` this reader drew it through (ADR 7157).
    ///
    /// ISO 32000-2's Table 115 makes the entry required for a Type 2 `CIDFont` with an embedded
    /// program and gives it no default, so the absence states no mapping; `pdf_font::composite`
    /// reads it as the identity, as it reads `Identity`, and the page draws as it drew. What is
    /// lost is the producer's silence: a reader with another reading of the absence — or one that
    /// refuses the font for it — no longer meets the absence, and meets this reader's choice
    /// instead. Where ISO 32000-1 describes the file the same write is its default restated and
    /// loses nothing (ADR 2246).
    CidToGidMapAsRead,
    /// A `Type0` font under `Identity-H` whose shown string ends one byte into the two-byte range,
    /// written with its encoding restated as an embedded `CMap` that splits that byte out of the
    /// codespace as a code of its own, sent to a fresh CID drawing what CID 0 drew (ADR 7381,
    /// `doc/questions/A2379`).
    ///
    /// Every mark stays the producer's and no string a page shows is split differently, which is
    /// proved string by string. What is lost is the meaning of the 256 two-byte codes each such
    /// byte began, which no page shows: they no longer select the CIDs `Identity-H` gave them, so a
    /// later fill or annotation in the font cannot reach them as the producer's encoding could.
    UnshownCodesReSplit,
    /// An embedded Type 2 `CIDFont` whose `/CIDToGIDMap` is a name other than `Identity`, which
    /// ISO 32000-2 Table 115 does not admit and this reader refuses the font over, written with a
    /// program whose every glyph the pages show draws the nothing the window drew, at the
    /// dictionary's widths, and a map stream reaching those glyphs (ADR 7382,
    /// `doc/questions/A2370`).
    ///
    /// No mark changes and no mapping is chosen for the producer. What is lost is the producer's
    /// program and their value: a reader that took the evident intent behind `/identity` drew
    /// the text, and the archive no longer can.
    RefusedMapAsDrawn,
    /// ISO 19005-2 section 6.2.11.2, ISO 19005-4 section 6.2.10.2, through ISO 32000-2 §9.9's
    /// Table 124 and Adobe Type 1 Font Format section 6.4: an embedded Type 1 program's `hstem3`
    /// or `vstem3` that breaks the restrictions the format states for it is written as the three
    /// `hstem` or `vstem` zones it declares (ADR 7445).
    ///
    /// Every zone keeps the producer's numbers and no command of the outline changes, so every
    /// glyph draws as it drew; this viewer draws Type 1 programs unhinted, so its window shows
    /// nothing different either. What is lost is the request the three-stem form makes that "the
    /// counters between them will all be controlled", which a hinting rasterizer reads at small
    /// sizes and which the producer stated with numbers the format does not let it state with.
    CounterControlHint,
    /// ISO 19005-2 section 6.2.11.2, ISO 19005-4 section 6.2.10.2, through ISO 32000-2 §9.9's
    /// Table 124 and the OpenType specification's `cmap` page: an embedded TrueType program's
    /// (1, 0) format 6 `cmap` subtable whose `entryCount` passes the bytes it holds is written with
    /// `entryCount` as the entries held, where only `CIDFontType2` fonts with a `/CIDToGIDMap`
    /// stream embed the program (ADR 8333, `doc/questions/A2501`).
    ///
    /// Table 115 has such a font reach every glyph through its map, so no PDF reader looks a
    /// glyph up through this subtable, and every page draws as it drew. What is lost is the
    /// producer's statement that the codes past the held entries have glyphs, a statement whose
    /// glyphs the bytes never held; a program reader outside a PDF that consulted the subtable now
    /// finds no glyph for them.
    UnheldCmapEntries,
    /// ISO 19005-2 sections 6.2.11.2 and 5.1, ISO 19005-4 sections 6.2.10.2 and 5.1: an embedded
    /// font program whose stream's data decodes only in part, of a font no page shows text with, is
    /// removed from its font descriptor (`doc/questions/A2637`, ADR 9815).
    ///
    /// The file holds the front of that program and not the program (ADR 2619), and the clause that
    /// asks for embedding asks it of the fonts used for rendering, which this font is not. No page
    /// draws otherwise; what is lost is the producer's bytes before the damage, and the glyphs a
    /// reader that adds text in the font might have drawn from them.
    UnshownDamagedProgram,
    /// ISO 19005-2 and ISO 19005-4 section 6.2.3: a destination profile this reader draws the
    /// page's device colour through, of a class or a colour space neither part admits, is replaced
    /// where it cannot be the page's default colour space too (`doc/questions/A2659`, ADR 9816).
    ///
    /// What is lost is the colour: a device colour drawn through the producer's profile is drawn
    /// through the one written in its place, and the page may look different by it.
    DestinationProfileReplaced,
    /// ISO 19005-2 section 6.2.11 and ISO 19005-4 section 6.2.10: a font no rewrite of its own
    /// program brings to them is written with a program built from the outlines this reader drew
    /// (ADR 9901).
    ///
    /// Nothing seen is lost: each code keeps its outline, its width and its text. What is lost is
    /// the producer's program itself and its hints, the instructions that fit an outline to a
    /// coarse pixel grid and never decide the outline, with every glyph no page shows.
    ProgramRedrawn,
    /// ISO 19005-2 section 6.2.11.4.1, ISO 19005-4 section 6.2.10.4.1: a font whose own program is
    /// absent or cannot be read is written from the outlines of the face this reader drew in its
    /// place (ADR 9922). Taken beside [`Self::ProgramRedrawn`], at the font row.
    ///
    /// The page shows what the window showed. What is lost is the producer's drawing: the shapes
    /// are another face's, and where the file held a program, damaged as it was, that goes too.
    StandInOutlines,
    /// A page kept as its picture asks for a mark this reader could not draw, so the picture does
    /// not show it (ADR 9980). Taken beside [`Self::PageAsImage`] or [`Self::TextAsImage`],
    /// whichever row asked for the picture.
    ///
    /// The window does not show it either. What is lost is what another reader may have drawn
    /// there: it goes with the page's content.
    PictureIncomplete,
    /// The whole document is written as a new file of one picture a page, because nothing that keeps
    /// more made a file (ADR 11577): the structure of the source cannot be written again, the output
    /// did not stand, or a requirement has no other answer.
    ///
    /// The pages look as the window shows them and their text lies invisible under the pictures. What
    /// is lost is everything else a document holds: tags, layers, form fields and
    /// scripts. Bookmarks, page labels and links are written again for the new pages, but for those
    /// that led to something the new file does not hold (ADR 11590).
    DocumentAsImages,
    /// ISO 32000-2 §12.5.2's Table 166 requires an appearance of an annotation whose subtype's own
    /// clause states no artwork for it, and the file gives none, so the window draws nothing: it is
    /// kept with an appearance that draws nothing (ADR 11579).
    ///
    /// The page looks as it did and the annotation keeps its text and its entries. What is lost is
    /// that another reader, which may draw a mark of its own for it, draws none any more.
    UndrawnAnnotation,
}

impl Loss {
    /// Every loss this converter knows how to ask about.
    pub const ALL: [Self; 70] = [
        Self::ImageSmoothing,
        Self::MetadataProperty,
        Self::MetadataPacket,
        Self::AnnotationPrinting,
        Self::Jpeg2000ColourFallback,
        Self::SignatureAssertion,
        Self::ForbiddenAnnotation,
        Self::InteractiveBehaviour,
        Self::Encryption,
        Self::PageBoundary,
        Self::HiddenAnnotation,
        Self::AppearanceStates,
        Self::AutomaticStates,
        Self::FieldAppearances,
        Self::XfaForm,
        Self::EmbeddedFile,
        Self::TransferFunction,
        Self::HalftoneName,
        Self::Halftone,
        Self::OverprintMode,
        Self::LanguageIdentifier,
        Self::MachineFace,
        Self::SubstituteStretch,
        Self::GlyphsFromToUnicode,
        Self::UnknownCharacter,
        Self::CountedCharacter,
        Self::NameRenamed,
        Self::NameCut,
        Self::StringMoved,
        Self::StringCut,
        Self::NumberClamped,
        Self::InkRenamed,
        Self::LayoutFromThisViewer,
        Self::PressAssumed,
        Self::RecoveredStructure,
        Self::TextAsImage,
        Self::PageAsImage,
        Self::TaggingOfPhotographedPages,
        Self::OptionalContentOfPhotographedPages,
        Self::PageNotHeld,
        Self::ContentAsDrawn,
        Self::UndecodableStream,
        Self::UnreadableProgram,
        Self::StandInFace,
        Self::ActualTextPrivateUse,
        Self::Type3WidthAsDrawn,
        Self::AsciiDataAsDecoded,
        Self::TaggingOfPreservedMarks,
        Self::DamagedDataAsDecoded,
        Self::FontMapsAsRead,
        Self::CmykByFormula,
        Self::GreyAsThePressBlack,
        Self::PrintedRendition,
        Self::PostscriptForPrint,
        Self::UnmappedStructureType,
        Self::AssociatedFileRelationship,
        Self::LaterConstruct,
        Self::UnselectedAppearance,
        Self::CidToGidMapAsRead,
        Self::UnshownCodesReSplit,
        Self::RefusedMapAsDrawn,
        Self::CounterControlHint,
        Self::UnheldCmapEntries,
        Self::UnshownDamagedProgram,
        Self::DestinationProfileReplaced,
        Self::ProgramRedrawn,
        Self::PictureIncomplete,
        Self::StandInOutlines,
        Self::DocumentAsImages,
        Self::UndrawnAnnotation,
    ];

    /// The word a caller authorises it by.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::ImageSmoothing => "image-smoothing",
            Self::MetadataProperty => "metadata-property",
            Self::MetadataPacket => "metadata-packet",
            Self::AnnotationPrinting => "annotation-printing",
            Self::Jpeg2000ColourFallback => "jpeg2000-colour-fallback",
            Self::SignatureAssertion => "signature-assertion",
            Self::ForbiddenAnnotation => "forbidden-annotation",
            Self::InteractiveBehaviour => "interactive-behaviour",
            Self::Encryption => "encryption",
            Self::PageBoundary => "page-boundary",
            Self::HiddenAnnotation => "hidden-annotation",
            Self::AppearanceStates => "appearance-states",
            Self::AutomaticStates => "automatic-states",
            Self::FieldAppearances => "field-appearances",
            Self::XfaForm => "xfa-form",
            Self::EmbeddedFile => "embedded-file",
            Self::TransferFunction => "transfer-function",
            Self::HalftoneName => "halftone-name",
            Self::Halftone => "halftone",
            Self::OverprintMode => "overprint-mode",
            Self::LanguageIdentifier => "language-identifier",
            Self::MachineFace => "machine-face",
            Self::SubstituteStretch => "substitute-stretch",
            Self::GlyphsFromToUnicode => "glyphs-from-to-unicode",
            Self::UnknownCharacter => "unknown-character",
            Self::CountedCharacter => "counted-character",
            Self::NameRenamed => "name-renamed",
            Self::NameCut => "name-cut",
            Self::StringMoved => "string-moved",
            Self::StringCut => "string-cut",
            Self::NumberClamped => "number-clamped",
            Self::InkRenamed => "ink-renamed",
            Self::LayoutFromThisViewer => "layout-from-this-viewer",
            Self::PressAssumed => "press-assumed",
            Self::RecoveredStructure => "recovered-structure",
            Self::TextAsImage => "text-as-image",
            Self::PageAsImage => "page-as-image",
            Self::TaggingOfPhotographedPages => "tagging-of-photographed-pages",
            Self::OptionalContentOfPhotographedPages => "optional-content-of-photographed-pages",
            Self::PageNotHeld => "page-not-held",
            Self::ContentAsDrawn => "content-as-drawn",
            Self::UndecodableStream => "undecodable-stream",
            Self::UnreadableProgram => "unreadable-program",
            Self::StandInFace => "stand-in-face",
            Self::ActualTextPrivateUse => "actual-text-private-use",
            Self::Type3WidthAsDrawn => "type3-width-as-drawn",
            Self::AsciiDataAsDecoded => "ascii-data-as-decoded",
            Self::TaggingOfPreservedMarks => "tagging-of-preserved-marks",
            Self::DamagedDataAsDecoded => "damaged-data-as-decoded",
            Self::FontMapsAsRead => "font-maps-as-read",
            Self::CmykByFormula => "cmyk-by-formula",
            Self::GreyAsThePressBlack => "grey-as-the-press-black",
            Self::PrintedRendition => "printed-rendition",
            Self::PostscriptForPrint => "postscript-for-print",
            Self::UnmappedStructureType => "unmapped-structure-type",
            Self::AssociatedFileRelationship => "associated-file-relationship",
            Self::LaterConstruct => "later-construct",
            Self::UnselectedAppearance => "unselected-appearance",
            Self::CidToGidMapAsRead => "cid-to-gid-map-as-read",
            Self::UnshownCodesReSplit => "unshown-codes-re-split",
            Self::RefusedMapAsDrawn => "refused-map-as-drawn",
            Self::CounterControlHint => "counter-control-hint",
            Self::UnheldCmapEntries => "unheld-cmap-entries",
            Self::UnshownDamagedProgram => "unshown-damaged-program",
            Self::DestinationProfileReplaced => "destination-profile-replaced",
            Self::ProgramRedrawn => "program-redrawn",
            Self::PictureIncomplete => "picture-incomplete",
            Self::DocumentAsImages => "document-as-images",
            Self::UndrawnAnnotation => "undrawn-annotation",
            Self::StandInOutlines => "stand-in-outlines",
        }
    }

    /// What is lost, in one sentence for a person.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per loss, and the arms are prose for a person rather than code. \
                  Splitting the match would need either a catch-all, which stops a new loss from \
                  failing to compile until somebody has written its sentence, or an unreachable arm"
    )]
    #[must_use]
    pub const fn describe(self) -> &'static str {
        match self {
            Self::ImageSmoothing => {
                "image smoothing is turned off, so a low-resolution image will look blockier"
            }
            Self::MetadataProperty => {
                "a metadata property whose predefined schema does not define the value it holds \
                 is removed from the packet, and what its producer wrote there is gone"
            }
            Self::MetadataPacket => {
                "a metadata stream whose packet this tree cannot read — it does not parse, it \
                 states more than one rdf:RDF element, or it breaks the XMP data model - carries \
                 a packet this conversion composed instead, and everything the producer recorded \
                 in it stops being metadata. The catalog's states the identification schema and \
                 what this conversion recorded; every other one states no property. Answer the \
                 site with remedy = \"preserve\" and original = \"page\" and the producer's own \
                 packet is laid out on a page appended to the document instead of being lost"
            }
            Self::AnnotationPrinting => {
                "an annotation that stated no flags is given the Print flag ISO 19005 requires, \
                 so one whose appearance never printed now prints"
            }
            Self::Jpeg2000ColourFallback => {
                "a JPEG 2000 image keeps only the colour space specification it uses, so a \
                 processor that cannot use that one falls back to a device space rather than to \
                 the producer's next specification. No image sample is touched"
            }
            Self::SignatureAssertion => {
                "every signature the source carries loses its cryptographic assertion — the \
                 conversion rewrites every byte the signature covered, so its value is removed \
                 rather than carried as a signature that no longer covers the bytes it sits in. \
                 Each field keeps its widget and appearance; the report names each signature, \
                 its signer, its time, and what verifying it over the source found"
            }
            Self::ForbiddenAnnotation => {
                "an annotation whose subtype ISO 19005 does not admit is removed from the page it \
                 was on, and with it everything that annotation carried \u{2014} a sound, a \
                 movie, a rendition, 3D artwork, and its own Contents description. A 3D or \
                 RichMedia annotation is admitted by PDF/A-4e, the target that keeps it whole. \
                 A FileAttachment annotation's file is kept: it is filed in the document's \
                 EmbeddedFiles tree, so only the marker on the page goes. \
                 Its normal appearance is the one part of it a target will hold: answer this \
                 site with remedy = \"preserve\" and those marks are kept on a page appended to \
                 the document"
            }
            Self::InteractiveBehaviour => {
                "an action of a type ISO 19005 does not admit is taken out of the file, an /AA \
                 the part does not admit goes with it, and a widget's or field's /A goes in both \
                 parts \u{2014} so buttons stop doing things and a form stops computing its own \
                 fields. The actions ISO 32000-2 \u{a7}12.6.2's Next entry performed after a \
                 removed one are kept and take its place; no mark on any page moves, and the \
                 report names every action that went"
            }
            Self::PageBoundary => {
                "an out-of-range bleed, trim or art box entry is removed from the page, and ISO \
                 32000-2 \u{a7}14.11.2.1's default for it, the crop box, names a different region \
                 from the one that entry named; or a crop box under 3 units is widened to them, \
                 because the limit admits no narrower one; or a media box no unit brings inside the \
                 range is written as the crop box, which is all a window shows of the page. No mark moves and nothing is deleted; what \
                 changes is the region a reader clips to or a production process trims to. The \
                 report names every entry that went, the page it was on, and the rectangle a \
                 conforming reader computed before and after"
            }
            Self::Encryption => {
                "the document's encryption is not carried into the output, so the archived copy \
                 is readable by anybody holding it and no password opens or withholds it. \
                 Nothing in the document changes \u{2014} every string and every stream was \
                 decrypted when the source was opened \u{2014} but ISO 32000-2 \u{a7}7.6.4.2's \
                 Table 22 permission flags stop being asserted with it, so a producer's \"no \
                 printing\" or \"no extraction\" is no longer in the file. The report names every \
                 flag the source stated, and the output's own xmpMM:History records them"
            }
            Self::HiddenAnnotation => {
                "an annotation whose F entry hides it, keeps it off the printed page or off the \
                 screen is removed from the page it was on, and everything only that annotation \
                 reached goes with it. The report names each one, the page it was on, its \
                 subtype, the flags its producer wrote and whether it drew a mark; the \
                 alternative is showing it, which puts a mark on a page its producer kept off"
            }
            Self::AppearanceStates => {
                "an annotation loses the rollover and down appearances beside its normal one, so \
                 the marks ISO 32000-2 \u{a7}12.5.5 has a reader draw while the pointer is over \
                 it or the mouse button is held down are no longer in the file. Table 170 makes \
                 the normal appearance what a reader draws in their place, and no page changes \
                 until somebody points at the annotation"
            }
            Self::AutomaticStates => {
                "an optional content configuration loses the AS array that had a reader switch \
                 layers by viewing magnification, by system language or by printing, so the \
                 archive shows the state the configuration itself sets and nothing switches \
                 afterwards. A PDF/A-4 target costs nothing here: ISO 19005-4 section 6.10 keeps \
                 the key and has a conforming processor ignore it"
            }
            Self::FieldAppearances => {
                "the interactive form dictionary's NeedAppearances is removed and no appearance \
                 is constructed in its place, so a field whose appearance its producer never \
                 wrote is blank in the archive, and one whose stored appearance shows an old \
                 value goes on showing it \u{2014} nothing in the file then tells a reader \
                 to draw it. Answer forms/need-appearances-absent-or-false with construct = true, \
                 which is the default, and every visible widget the file provides none for is \
                 given one, every stored one shows its field's value, and nothing is lost"
            }
            Self::XfaForm => {
                "the interactive form dictionary's XFA is removed, and with it the calculations, \
                 validations and formatting the XFA template carried; a form that computed its \
                 own fields stops computing them. The fields and their values stay, because ISO \
                 32000-2 Annex K requires a file stating the key to keep the interactive form \
                 dictionary consistent with the resource \u{2014} so for a static form the \
                 AcroForm is the form. No mark on any page moves"
            }
            Self::EmbeddedFile => {
                "an embedded file that is not itself a conforming PDF/A is taken out of the \
                 document, and the bytes go with it \u{2014} so the archive no longer carries \
                 the attachment. No mark on any page moves, because an attachment is not drawn. \
                 The report names every file that went; remedy = \"derive\" with a declared \
                 tool makes a conforming PDF of it instead, and a PDF/A-4f or -4e target keeps \
                 it unchanged because the rule does not bind there"
            }
            Self::TransferFunction => {
                "a graphics state's or a halftone's transfer function other than the identity is \
                 removed, so the colours ISO 32000-2 \u{a7}10.5 had it adjust for one output \
                 device are drawn without that adjustment. The function itself is written into \
                 the output's own xmpMM:History first, in the file's own syntax with its data \
                 decoded, and the report names every graphics state or halftone it went from"
            }
            Self::HalftoneName => {
                "a halftone's HalftoneName is removed and the screen its own entries define is \
                 kept, so a press holding a halftone of that name screens the page with the \
                 file's parameters instead of its own. Nothing on a screen moves: ISO 32000-2 \
                 \u{a7}10.6.1 needs no halftoning on a device that shows continuous tone"
            }
            Self::Halftone => {
                "a halftone of a type other than 1 or 5 is replaced by the device's own - the \
                 graphics states naming it set Default, the halftone in effect at the start of \
                 the page - and a graphics state's halftone origin is removed, so a press screens \
                 those marks its own way rather than with the producer's threshold screen or at \
                 the producer's origin. Nothing on a screen moves: ISO 32000-2 \u{a7}10.6.1 needs \
                 no halftoning on a device that shows continuous tone"
            }
            Self::OverprintMode => {
                "a DeviceCMYK mark painted with overprinting on under overprint mode 1 paints its \
                 zero components instead of leaving what was under them - its graphics state's \
                 mode is set to 0, or the mark is read through a DeviceN DefaultCMYK, to which \
                 ISO 32000-2 8.6.7 does not apply the mode: on a press, black text knocks out the \
                 colour beneath it where it overprinted. Nothing in this viewer's window moves, \
                 and the report names every object it was written in"
            }
            Self::LanguageIdentifier => {
                "a Lang entry that is not a language identifier - on the catalog, a structure \
                 element or a marked-content property list - states the empty identifier ISO \
                 32000-2 \u{a7}14.9.2.2 gives an unknown language, so a reader that understood \
                 the producer's malformed tag anyway now falls back on its own default. No mark \
                 on any page moves, and the report names every entry with the value it held; \
                 remedy = \"supply\" with language = \"<tag>\" writes the operator's tag instead"
            }
            Self::MachineFace => {
                "a font this viewer draws from a face of this machine's, because the document's \
                 encoding names characters the face this program ships lacks, is embedded with \
                 the shipped face where the machine's own may not be written: its licence or its \
                 file's form forbids it, and the report says which face and which bar. Every \
                 character the pages show is drawn, at the same widths, in the shipped face's \
                 shapes rather than the machine's - the page a reader without that face already \
                 shows. Name a face with --font, a statement that it may lawfully be embedded, to \
                 have its shapes instead"
            }
            Self::SubstituteStretch => {
                "a font this viewer draws from the face this program ships, narrowed to the \
                 widths the file states, is embedded with that face unmodified: every character \
                 sits where the file puts it and selects the glyph it selected, and each glyph is \
                 drawn at the face's own width rather than the fitted one. The report names every \
                 such font with the horizontal scale it was drawn at"
            }
            Self::GlyphsFromToUnicode => {
                "an Adobe-Identity composite font the file does not embed, whose codes index a \
                 program nobody supplied, is embedded with the glyphs a face draws for the \
                 characters its ToUnicode CMap states - the selection this viewer's window already \
                 makes, in a shipped face or in the machine's face the window drew. Every code keeps its position, and shows the character the map states for \
                 it; where the producer wrote the map for searching rather than to describe the \
                 glyphs, the page shows what the map says rather than what was drawn. Name the \
                 producer's program with --font to keep its own glyphs instead"
            }
            Self::UnknownCharacter => {
                "a code the pages show, for which no character was found in the file nor in the \
                 program it embeds, is mapped to U+FFFD, the character that says the value is unknown: \
                 no mark on any page moves, every character this reader read from the file is written, and \
                 searching, copying and reading aloud meet U+FFFD where the text has the others. \
                 The report names each font, how many of its codes these are, and whether this \
                 reader read the font's own map whole. PDF/A-2b asks \
                 nothing of text extraction and needs no such map. At PDF/A-4, which asks no \
                 character of a code, such a code is left out of the map instead, and is counted \
                 here only where this reader had read a character for it in the source"
            }
            Self::CountedCharacter => {
                "a code past the last one a range of the font's ToUnicode map defines is written with \
                 the character this reader counts on to for it: ISO 32000-2 9.10.3 leaves such a code \
                 undefined, so the character is this reader's and not the producer's word. No mark on \
                 any page moves, and searching, copying and reading aloud find in the archive what \
                 they find here in the source. The report and the file's own history name each font \
                 and how many of its codes these are. unknown-character without this loss writes \
                 U+FFFD for each of them instead"
            }
            Self::NameRenamed => {
                "a name longer than PDF/A-2 admits, or a font, colourant or structure type name that is \
                 no UTF-8, is written with another spelling at every place the file states it, in objects \
                 and in content alike. No two names become one, so every reference finds what it found and no \
                 mark moves. Whoever looks for the old name, a program for its private key or a press for \
                 its ink, does not find it. The file's own history and the report state each old name whole \
                 beside the new one"
            }
            Self::NameCut => {
                "a name longer than PDF/A-2 admits is cut to its first 127 bytes at every place the file \
                 states it, a number standing for its last bytes where two names would become one. Every \
                 reference finds what it found and no mark moves; the rest of the name is gone and nothing \
                 in the archive holds it. name-renamed instead keeps each name whole in the file's history"
            }
            Self::StringMoved => {
                "a string longer than the 32767 bytes PDF/A-2 admits is cut at that length, at a whole \
                 character, and the whole of it stands in a stream beside it, under an entry named XXWhole and \
                 the name of the entry it was cut at. Nothing leaves the file; a reader that does not know \
                 the private entry shows the first 32767 bytes. The report names each place"
            }
            Self::StringCut => {
                "a string longer than the 32767 bytes PDF/A-2 admits is cut at that length, at a whole \
                 character, and nothing in the archive holds the rest of it. The report names each place. \
                 string-moved instead keeps the whole of it in a stream beside the cut one"
            }
            Self::NumberClamped => {
                "a number PDF/A-2 admits in no form is written as the nearest one it admits: an integer past \
                 2147483647 where only an integer may stand, a real past 3.403e38, and a real nearer to zero \
                 than 1.175e-38, which becomes 0. The report names each place with the number it held. An \
                 integer where a real may stand is no loss and is written as the real of the same value"
            }
            Self::InkRenamed => {
                "two Separation colour spaces that give one ink's name two different appearances are told \
                 apart: the second has a name of its own, and both keep the alternate colour space and the \
                 tint transform a screen draws them with. No mark changes on a screen or on a printer without \
                 that ink. A press that has the ink prints the renamed one in its alternate colours or on a \
                 plate of its own, and a viewer asked to simulate a press shows the two as two plates. The report names each ink and the name it was given. The other answer is \
                 one definition for all, which repaints the marks of the others: supply, with winner = \
                 \"first\" or \"most-used\""
            }
            Self::LayoutFromThisViewer => {
                "a simple font outside the fourteen standard fonts that states no Widths, which \
                 the standard requires of it, is given the widths this viewer lays it out by as \
                 the font's own: the published metrics of the standard font its name resembles, \
                 else its MissingWidth. The file states \
                 no layout, so another reader may have set the same text at other advances. \
                 Every mark sits where this viewer's window put it. A font that states no \
                 FontDescriptor either is embedded with the shipped face this viewer draws it \
                 from, and one that names no BaseFont is given one equal to the descriptor's \
                 FontName"
            }
            Self::PressAssumed => {
                "a file that draws in DeviceCMYK beside an RGB destination profile is given a \
                 DefaultCMYK over the CMYK profile this program ships (named in the report and \
                 in the file's own xmpMM:History), because nothing in the file names the press its \
                 four numbers were made for and section 6.2.4.3 leaves a DefaultCMYK as the \
                 licence for DeviceCMYK there: ISO 19005-4 admits only a device independent one, \
                 and the DeviceN one ISO 19005-2 also admits would draw every such colour through \
                 ISO 32000-2 10.4.2.5's formula, the loss cmyk-by-formula. Every DeviceCMYK colour is now read as \
                 that press prints it, which may not be the press the producer used, and is \
                 not what this viewer's window showed; supply the producer's own press profile with --output-intent-profile to state \
                 it instead"
            }
            Self::RecoveredStructure => {
                "a document whose trailer, catalog or page tree node does not state the page tree \
                 is written out as the structure this viewer recovered: a catalog (the producer's dictionary \
                 where it has one) and a single page tree node listing the pages this viewer \
                 found, in the order it draws them. Every page, content stream and resource is the \
                 producer's; a page's /Parent is restated and the inheritable entries it stated \
                 no value for are copied from its old ancestors. The standard defines no \
                 recovery of a missing page tree, so another reader may find other pages or the \
                 same pages in another order"
            }
            Self::TextAsImage => {
                "a page showing a font the file does not embed and no route of this program can \
                 carry, whose codes nothing names, is replaced by a photograph of itself as this \
                 viewer's window draws it, a code the window draws no glyph for blank in it too: \
                 the graphics, the images and every other mark survive as pixels rather than as \
                 content. Only a page whose text no reader can extract is photographed, so no \
                 letter anybody could copy becomes a picture. Name the producer's program with --font to keep the \
                 page as content instead"
            }
            Self::PageAsImage => {
                "a page showing a font the file does not embed and no route of this program can \
                 carry, or holding a fault of its content stream that the target refuses, is \
                 replaced by a photograph of itself as this viewer's window draws it: the letters, \
                 the graphics and the images survive as pixels rather than as shapes. The page's \
                 text lies at its place under the photograph, invisible, to be searched, copied \
                 and read aloud, but for a character the file gives no Unicode value, which the \
                 report counts. The other pages are untouched"
            }
            Self::TaggingOfPhotographedPages => {
                "the structure tree's leaves that name a photographed page are taken out of the \
                 tree, so a reader that reads the document by its tags no longer finds that \
                 page's text in them; every other page keeps its tags, and the number of leaves \
                 each photographed page lost is named in the report"
            }
            Self::OptionalContentOfPhotographedPages => {
                "a photographed page of a document that states optional content is drawn in the \
                 configuration this viewer shows, so each optional content group its content \
                 named is fixed in the state it was drawn in and switching the group no longer \
                 changes that page; every other page keeps its optional content, and the groups \
                 each photographed page fixed are named in the report with the state drawn"
            }
            Self::PageNotHeld => {
                "a page the page tree counts and the file does not hold where its cross-reference \
                 information places it is not in the archive: nothing is drawn in its place, and \
                 the report states how many pages the source counted and how many the archive \
                 holds"
            }
            Self::ContentAsDrawn => {
                "a run of a content stream that spells no number and that this viewer draws as \
                 the number it reads off the run's front is written as that number, so the page \
                 draws as the window drew it and keeps its text; the characters after the number \
                 are gone, and the report names each run with the number written"
            }
            Self::UndecodableStream => {
                "a stream whose filter is one no reader of the standard decodes is written as \
                 this viewer drew it, absent: an image or a form draws nothing, a content stream \
                 holds no operator, a font program is left out and the font is drawn as one with \
                 no program; the stream's bytes are gone, and the report names each stream with \
                 its role, the filters it states and its length"
            }
            Self::UnreadableProgram => {
                "a font whose program this viewer could not read, its data not decoding whole or \
                 not being a program in its format, and for which it reached no substitute face, \
                 is embedded with a program whose every glyph \
                 the page shows draws nothing, at the widths the file states: the page shows \
                 what this viewer's window showed, which is no mark for that text. The front of \
                 the producer's program is gone, and so is the substitute face another reader \
                 may have drawn the text in; the text stays text, and the report names each font. A \
                 font written from the outlines this viewer drew takes this loss for each glyph \
                 of its program this viewer could not draw, which the archive does not show either"
            }
            Self::StandInFace => {
                "an annotation whose /DA names a font the form's /DR does not define, or defines \
                 without codes for every character of the text, is given \
                 the appearance this viewer draws for it, its text set in the face this viewer \
                 stands in for that name; which face the producer meant is unknown, and the \
                 archive fixes this viewer's choice, so another reader may have set the text in \
                 another face. The report names each annotation, its page and the font name, and \
                 the face embedded for it"
            }
            Self::ActualTextPrivateUse => {
                "an ActualText entry holding a character of the Unicode Private Use Area is \
                 removed, so the content it covered is read as its own text with no replacement \
                 claimed; the report names each object and the value it held"
            }
            Self::Type3WidthAsDrawn => {
                "a Type 3 glyph procedure's d0 or d1 width is written as the font's Widths states \
                 it, which is the width the page is already laid out by, so no mark moves; the \
                 operand the producer wrote is gone from the procedure, and the file's own \
                 history and the report keep it"
            }
            Self::AsciiDataAsDecoded => {
                "a stream whose ASCII-armoured data stops before its end-of-data marker is \
                 written as the bytes this viewer decoded from its complete groups; the \
                 characters of a group the cut ended are gone, which another reader may have \
                 padded into bytes, and the report names each stream"
            }
            Self::TaggingOfPreservedMarks => {
                "an annotation's marks, or an attached file's pages, kept on an appended page of a \
                 tagged document stand outside its structure tree, as an artifact, so a reader that reads the document \
                 by its structure passes over them; the page draws what the window drew, and the \
                 report and the file's history name each page"
            }
            Self::DamagedDataAsDecoded => {
                "a stream whose data decodes only in part is written as the bytes this viewer \
                 decoded from it; the encoded bytes past the damage are gone, which another reader \
                 may have recovered differently, and the report and the file's history name each \
                 stream; a text string holding a byte its encoding defines no character for is \
                 written without it, named in the same places; and an associated file whose \
                 Subtype is no media type states application/octet-stream instead"
            }
            Self::FontMapsAsRead => {
                "a font whose ToUnicode is not a stream, whose Encoding or BaseEncoding names no \
                 encoding the standard predefines, or whose Differences holds an element out of \
                 its grammar is written as this viewer read it, the entry removed or the array \
                 written as the codes and names it assigned, so every glyph draws as it drew; the \
                 producer's words at those places are gone, which another reader may have read by \
                 a convention of its own; the report names each font and entry, and the file's \
                 own xmpMM:History each object written"
            }
            Self::CmykByFormula => {
                "every DeviceCMYK colour is read through a DeviceN DefaultCMYK whose tint \
                 transform is ISO 32000-2 10.4.2.5's conversion into sRGB, because no ICC \
                 default of the inks this viewer drew them with could be written; the content \
                 stream keeps every value, and the page draws those colours as that formula's \
                 crude approximation, up to 115 levels of 255 from what the window showed"
            }
            Self::GreyAsThePressBlack => {
                "every DeviceGray colour is drawn through the CMYK output intent this conversion \
                 added as the press's black ink alone, because the DefaultGray of the neutral \
                 grey this viewer drew was withheld where grey composites in four components; \
                 the content stream keeps every value, and the grey and black drawn outside such \
                 a group draw as that ink rather than as the grey the window showed"
            }
            Self::PrintedRendition => {
                "an image this file drew one way on screen and another in print is written as \
                 the window drew it, because ISO 19005 keeps one image at that object and has \
                 every reader draw the default optional content state on screen and paper alike; \
                 the image the source printed in its place is gone"
            }
            Self::PostscriptForPrint => {
                "PostScript this file kept for a PostScript printer, or the entries naming the \
                 picture a prepress server puts in place of one on the page, are removed, because \
                 ISO 19005 forbids them; no window showed anything of them, and a printer or a \
                 server that would have used them draws what the window draws"
            }
            Self::UnmappedStructureType => {
                "a structure element whose PDF 2.0 namespace's type no mapping in the file brings \
                 to a standard type of ISO 32000-1 is kept with its namespace, and a PDF 1.7 \
                 reader reads it as no standard type; what the producer's type means, MathML's \
                 math among them, is read only by a reader of PDF 2.0's namespaces"
            }
            Self::AssociatedFileRelationship => {
                "a PDF 2.0 source's associated files - /AF in the catalog or a structure element, \
                 /AFRelationship and /Thumb in a file specification - are kept byte for byte under \
                 a PDF 1.7 header; a PDF 1.7 reader draws every page the same and does not read \
                 which attached file is the document's source or data, nor the attachment's \
                 thumbnail"
            }
            Self::LaterConstruct => {
                "a key PDF 2.0 added that no other answer reaches is kept as it is under a PDF 1.7 \
                 header; a PDF 2.0 reader shows the file as before, and a PDF 1.7 reader passes over \
                 the key: it paints an annotation's blend mode as Normal and reads no output intent \
                 of a page's own"
            }
            Self::UnselectedAppearance => {
                "an annotation whose appearance dictionary selects no stream - no AS where N is a \
                 subdictionary of states, an AS naming a state it does not hold, or no N at all - \
                 is written drawing the nothing this reader draws for it: its AP becomes one empty \
                 normal appearance over its Rect, and the streams nothing selected (and a D or R \
                 beside a missing N) leave the file. The annotation, its Contents and its popup \
                 stay, and no page changes; what goes is the material a person could have chosen \
                 a state from by hand"
            }
            Self::CidToGidMapAsRead => {
                "an embedded Type 2 CIDFont stating no CIDToGIDMap in a file ISO 32000-2 \
                 describes, where the entry is required and has no default, is written stating \
                 Identity, the mapping this viewer drew it through, so every glyph draws as it \
                 drew; the producer's silence is gone, which another reader may have read \
                 another way or refused; the report names the row, and the file's own \
                 xmpMM:History each font"
            }
            Self::UnshownCodesReSplit => {
                "a Type0 font under Identity-H whose shown string ends one byte into a two-byte \
                 code has its encoding restated as an embedded CMap that makes that byte a code \
                 of its own, drawing what CID 0 drew at CID 0's width, so every mark stays and no \
                 shown string is split differently; the 256 two-byte codes the byte began, which \
                 no page shows, no longer read as the producer's encoding read them, and the \
                 file's own xmpMM:History names them"
            }
            Self::RefusedMapAsDrawn => {
                "an embedded Type 2 CIDFont whose CIDToGIDMap is a name other than Identity, which \
                 this viewer refuses the font over and so draws its text as nothing at the file's \
                 widths, is written with a program drawing that nothing and a map reaching it: no \
                 mark changes, and the producer's program and value leave the file, so a reader \
                 that drew the text through the identity no longer can; the report and the file's \
                 own xmpMM:History name the value"
            }
            Self::CounterControlHint => {
                "an embedded Type 1 program whose hstem3 or vstem3 hints break the restrictions \
                 Adobe Type 1 Font Format states for them has each written as the three hstem or \
                 vstem hints it declares, by the producer's numbers, so every glyph's outline is \
                 unchanged; the request that the counters between the three stems be controlled \
                 is gone, which a hinting rasterizer reads at small sizes"
            }
            Self::UnheldCmapEntries => {
                "an embedded TrueType program whose Macintosh Roman format 6 cmap subtable states \
                 more entries than its bytes hold, embedded only by CIDFontType2 fonts that reach \
                 every glyph through a CIDToGIDMap stream, has the subtable's entryCount and \
                 length written as the entries it holds, so no page draws otherwise; the \
                 statement that the codes past them have glyphs, which the bytes never held, is \
                 gone, and a reader of the program outside a PDF finds no glyph for those codes"
            }
            Self::UnshownDamagedProgram => {
                "an embedded font program whose data decodes only in part, of a font no page shows \
                 text with, is removed from its font descriptor; the font dictionary, its widths and \
                 every page stay as they are, so no page draws otherwise. The bytes of the program \
                 before the damage are gone, and with them what a program that adds text in this font \
                 could have drawn from them; the report and the file's history name each program, its \
                 fonts and where its data stops"
            }
            Self::DestinationProfileReplaced => {
                "the output intent's destination profile, which the archive may not name and which \
                 cannot take the page's default colour space, is replaced by the profile named with \
                 --output-intent-profile or by one this program ships, so device colours are \
                 drawn through another profile than before, or through one where this program \
                 could not read the file's own, and may look different; the report \
                 and the file's history name the profile, and PDF/A-4f and PDF/A-4e keep the \
                 document's as a file where the document states when it was last modified, and a \
                 page's own not"
            }
            Self::ProgramRedrawn => {
                "a font whose embedded program no rewrite brings to the archive's rules is written \
                 with a program built from the outlines this viewer drew, at the widths and with \
                 the text the file states, so every page looks and reads as it did; the producer's \
                 program is gone, with its hinting - which fits a glyph to a coarse pixel grid and \
                 never decides its outline - and with every glyph no page shows, and the report \
                 and the file's history name each font"
            }
            Self::PictureIncomplete => {
                "a page kept as its picture asks for something this viewer could not draw - an \
                 image behind a filter it does not run, a drawing past a bound it sets - and the \
                 picture leaves it out as the window does; what is missing is gone from the page, \
                 and the report and the file's history name it"
            }
            Self::DocumentAsImages => {
                "the document cannot be brought to the target in any way that keeps more, so it is \
                 written as a new file of one picture a page, drawn with its annotations as this \
                 viewer draws them; its text lies invisible under the pictures, to be searched and \
                 copied, and its tags, layers, form fields and scripts are gone, with \
                 every bookmark and link that led to one of them"
            }
            Self::UndrawnAnnotation => {
                "an annotation that states no appearance, and whose kind the standard describes no \
                 artwork for - a redaction not applied, a stamp, a caret - is kept with an \
                 appearance that draws nothing, as this viewer drew it; its text and its other \
                 entries stay, and another reader that would have drawn a mark of its own for it \
                 draws none any more"
            }
            Self::StandInOutlines => {
                "a font whose own program is absent or cannot be read is written from the outlines \
                 of the face this viewer drew in its place, so every page looks and reads as it \
                 did in this viewer; the shapes are that face's and not the producer's, a damaged \
                 program the file held is gone, and the report and the file's history name each \
                 font"
            }
        }
    }

    /// The loss a caller's word names.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|loss| loss.word() == word)
    }
}

/// The losses one decision incurs: one for most rows, and every one a rewrite costs where it
/// costs more than one.
///
/// **One decision carries every loss it incurs** (`doc/questions/A566`, `doc/adr/2262`). A
/// document's fonts are embedded by one rewrite, and one font may be drawn from a machine's face
/// while another is drawn from the shipped face narrowed to its widths — two losses with two
/// names, each of which a caller may withhold. Reporting the first alone would let a caller
/// authorise half of what the conversion does, so the decision holds the set and proceeds only
/// where every member was authorised.
///
/// Indexed by a loss's position in [`Loss::ALL`], which is its declaration order; the set
/// iterates in that order, so the report names the losses the same way every time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Losses(u128);

// Room for every loss in the bits of one word, checked where the word is chosen.
const _: () = assert!(Loss::ALL.len() <= u128::BITS as usize);

impl Losses {
    /// The set holding one loss.
    #[must_use]
    pub const fn one(loss: Loss) -> Self {
        Self(1 << (loss as u64))
    }

    /// This set with one more loss in it.
    #[must_use]
    pub const fn with(self, loss: Loss) -> Self {
        Self(self.0 | (1 << (loss as u64)))
    }

    /// This set and `other` together.
    #[must_use]
    pub const fn and(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// The losses of this set that are not in `other`.
    #[must_use]
    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    /// Whether the set holds this loss.
    #[must_use]
    pub const fn contains(self, loss: Loss) -> bool {
        self.0 & (1 << (loss as u64)) != 0
    }

    /// Whether the set holds no loss.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The losses in the set, in [`Loss::ALL`]'s order.
    pub fn iter(self) -> impl Iterator<Item = Loss> {
        Loss::ALL
            .into_iter()
            .filter(move |loss| self.contains(*loss))
    }

    /// The words a caller authorises the set by, separated by commas.
    #[must_use]
    pub fn words(self) -> String {
        self.iter().map(Loss::word).collect::<Vec<_>>().join(", ")
    }

    /// What the set loses, one sentence per loss, separated by semicolons.
    #[must_use]
    pub fn describe(self) -> String {
        self.iter()
            .map(Loss::describe)
            .collect::<Vec<_>>()
            .join("; ")
    }
}

/// What the caller has authorised this conversion to lose.
///
/// One field per [`Loss`] rather than a set, so that adding a loss to the table is a compile
/// error everywhere it has to be answered rather than a word nobody matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the field-per-loss shape is the decision the comment above states, and the lint's \
              remedy — a set — is exactly what it declines: a caller could then hold a word no \
              arm of `grants` answers. Each flag is a separate question a person answered, not a \
              state machine's state"
)]
pub struct Authorisations {
    /// Whether [`Loss::ImageSmoothing`] was authorised.
    pub image_smoothing: bool,
    /// Whether [`Loss::MetadataProperty`] was authorised.
    pub metadata_property: bool,
    /// Whether [`Loss::MetadataPacket`] was authorised.
    pub metadata_packet: bool,
    /// Whether [`Loss::AnnotationPrinting`] was authorised.
    pub annotation_printing: bool,
    /// Whether [`Loss::Jpeg2000ColourFallback`] was authorised.
    pub jpeg2000_colour_fallback: bool,
    /// Whether [`Loss::SignatureAssertion`] was authorised.
    pub signature_assertion: bool,
    /// Whether [`Loss::ForbiddenAnnotation`] was authorised.
    pub forbidden_annotation: bool,
    /// Whether [`Loss::InteractiveBehaviour`] was authorised.
    pub interactive_behaviour: bool,
    /// Whether [`Loss::Encryption`] was authorised.
    pub encryption: bool,
    /// Whether [`Loss::PageBoundary`] was authorised.
    pub page_boundary: bool,
    /// Whether [`Loss::HiddenAnnotation`] was authorised.
    pub hidden_annotation: bool,
    /// Whether [`Loss::AppearanceStates`] was authorised.
    pub appearance_states: bool,
    /// Whether [`Loss::AutomaticStates`] was authorised.
    pub automatic_states: bool,
    /// Whether [`Loss::FieldAppearances`] was authorised.
    pub field_appearances: bool,
    /// Whether [`Loss::XfaForm`] was authorised.
    pub xfa_form: bool,
    /// Whether [`Loss::EmbeddedFile`] was authorised.
    pub embedded_file: bool,
    /// Whether [`Loss::TransferFunction`] was authorised.
    pub transfer_function: bool,
    /// Whether [`Loss::HalftoneName`] was authorised.
    pub halftone_name: bool,
    /// Whether [`Loss::Halftone`] was authorised.
    pub halftone: bool,
    /// Whether [`Loss::OverprintMode`] was authorised.
    pub overprint_mode: bool,
    /// Whether [`Loss::LanguageIdentifier`] was authorised.
    pub language_identifier: bool,
    /// Whether [`Loss::MachineFace`] was authorised.
    pub machine_face: bool,
    /// Whether [`Loss::SubstituteStretch`] was authorised.
    pub substitute_stretch: bool,
    /// Whether [`Loss::GlyphsFromToUnicode`] was authorised.
    pub glyphs_from_to_unicode: bool,
    /// Whether [`Loss::UnknownCharacter`] was authorised.
    pub unknown_character: bool,
    /// Whether [`Loss::CountedCharacter`] was authorised.
    pub counted_character: bool,
    /// Whether [`Loss::NameRenamed`] was authorised.
    pub name_renamed: bool,
    /// Whether [`Loss::NameCut`] was authorised.
    pub name_cut: bool,
    /// Whether [`Loss::StringMoved`] was authorised.
    pub string_moved: bool,
    /// Whether [`Loss::StringCut`] was authorised.
    pub string_cut: bool,
    /// Whether [`Loss::NumberClamped`] was authorised.
    pub number_clamped: bool,
    /// Whether [`Loss::InkRenamed`] was authorised.
    pub ink_renamed: bool,
    /// Whether [`Loss::LayoutFromThisViewer`] was authorised.
    pub layout_from_this_viewer: bool,
    /// Whether [`Loss::PressAssumed`] was authorised.
    pub press_assumed: bool,
    /// Whether [`Loss::RecoveredStructure`] was authorised.
    pub recovered_structure: bool,
    /// Whether [`Loss::RecoveredStructure`], where it is taken, is also stated on the appended
    /// page `append-statement` composes (`doc/adr/2669`). No loss of its own, as
    /// [`Self::page_not_held_stated`] is not.
    pub recovered_structure_stated: bool,
    /// Whether [`Loss::TextAsImage`] was authorised.
    pub text_as_image: bool,
    /// Whether [`Loss::PageAsImage`] was authorised.
    pub page_as_image: bool,
    /// Whether [`Loss::TaggingOfPhotographedPages`] was authorised.
    pub tagging_of_photographed_pages: bool,
    /// Whether [`Loss::OptionalContentOfPhotographedPages`] was authorised.
    pub optional_content_of_photographed_pages: bool,
    /// Whether [`Loss::PageNotHeld`] was authorised.
    pub page_not_held: bool,
    /// Whether [`Loss::PageNotHeld`], where it is taken, is also stated on the appended page
    /// `append-statement` composes (`doc/adr/2596`). No loss of its own: it answers *where* a
    /// taken loss is said, and `grants` reads [`Self::page_not_held`] alone.
    pub page_not_held_stated: bool,
    /// Whether [`Loss::ContentAsDrawn`] was authorised.
    pub content_as_drawn: bool,
    /// Whether [`Loss::UndecodableStream`] was authorised.
    pub undecodable_stream: bool,
    /// Whether [`Loss::UnreadableProgram`] was authorised.
    pub unreadable_program: bool,
    /// Whether [`Loss::StandInFace`] was authorised.
    pub stand_in_face: bool,
    /// Whether [`Loss::ActualTextPrivateUse`] was authorised.
    pub actual_text_private_use: bool,
    /// Whether [`Loss::Type3WidthAsDrawn`] was authorised.
    pub type3_width_as_drawn: bool,
    /// Whether [`Loss::AsciiDataAsDecoded`] was authorised.
    pub ascii_data_as_decoded: bool,
    /// Whether [`Loss::TaggingOfPreservedMarks`] was authorised.
    pub tagging_of_preserved_marks: bool,
    /// Whether [`Loss::TaggingOfPreservedMarks`], where it is taken, is also stated on the appended
    /// page `append-statement` composes, one entry an annotation (`doc/adr/3518`). No loss of its
    /// own, as [`Self::page_not_held_stated`] is not.
    pub tagging_of_preserved_marks_stated: bool,
    /// Whether [`Loss::DamagedDataAsDecoded`] was authorised.
    pub damaged_data_as_decoded: bool,
    /// Whether [`Loss::FontMapsAsRead`] was authorised.
    pub font_maps_as_read: bool,
    /// Whether [`Loss::CmykByFormula`] was authorised.
    pub cmyk_by_formula: bool,
    /// Whether [`Loss::GreyAsThePressBlack`] was authorised.
    pub grey_as_the_press_black: bool,
    /// Whether [`Loss::PrintedRendition`] was authorised.
    pub printed_rendition: bool,
    /// Whether [`Loss::PostscriptForPrint`] was authorised.
    pub postscript_for_print: bool,
    /// Whether [`Loss::UnmappedStructureType`] was authorised.
    pub unmapped_structure_type: bool,
    /// Whether [`Loss::UnmappedStructureType`], where it is taken, is also stated on the appended
    /// page `append-statement` composes, one entry a structure type (ADR 4942). No loss of its
    /// own, as [`Self::page_not_held_stated`] is not.
    pub unmapped_structure_type_stated: bool,
    /// Whether [`Loss::AssociatedFileRelationship`] was authorised.
    pub associated_file_relationship: bool,
    /// Whether [`Loss::LaterConstruct`] was authorised.
    pub later_construct: bool,
    /// Whether [`Loss::UnselectedAppearance`] was authorised.
    pub unselected_appearance: bool,
    /// Whether [`Loss::CidToGidMapAsRead`] was authorised.
    pub cid_to_gid_map_as_read: bool,
    /// Whether [`Loss::UnshownCodesReSplit`] was authorised.
    pub unshown_codes_re_split: bool,
    /// Whether [`Loss::RefusedMapAsDrawn`] was authorised.
    pub refused_map_as_drawn: bool,
    /// Whether [`Loss::CounterControlHint`] was authorised.
    pub counter_control_hint: bool,
    /// Whether [`Loss::UnheldCmapEntries`] was authorised.
    pub unheld_cmap_entries: bool,
    /// Whether [`Loss::UnshownDamagedProgram`] was authorised.
    pub unshown_damaged_program: bool,
    /// Whether [`Loss::DestinationProfileReplaced`] was authorised.
    pub destination_profile_replaced: bool,
    /// Whether [`Loss::PictureIncomplete`] was authorised.
    pub picture_incomplete: bool,
    /// Whether [`Loss::PictureIncomplete`], where it is taken, is also stated on the appended page
    /// (`[profile] picture-incomplete = "append-statement"`, ADR 9980).
    pub picture_incomplete_stated: bool,
    /// Whether [`Loss::DocumentAsImages`] was authorised.
    pub document_as_images: bool,
    /// Whether [`Loss::DocumentAsImages`], where it is taken, is also stated on the appended page
    /// (`[profile] document-as-images = "append-statement"`, ADR 11577).
    pub document_as_images_stated: bool,
    /// Whether [`Loss::UndrawnAnnotation`] was authorised.
    pub undrawn_annotation: bool,
    /// Whether [`Loss::ProgramRedrawn`] was authorised.
    pub program_redrawn: bool,
    /// Whether [`Loss::ProgramRedrawn`], where it is taken, is also stated on the appended page
    /// `append-statement` composes, one entry a font (ADR 9903). No loss of its own, as
    /// [`Self::page_not_held_stated`] is not.
    pub program_redrawn_stated: bool,
    /// Whether [`Loss::StandInOutlines`] was authorised.
    pub stand_in_outlines: bool,
}

impl Authorisations {
    /// Whether this loss was authorised.
    #[must_use]
    pub const fn grants(self, loss: Loss) -> bool {
        match loss {
            Loss::ImageSmoothing => self.image_smoothing,
            Loss::MetadataProperty => self.metadata_property,
            Loss::MetadataPacket => self.metadata_packet,
            Loss::AnnotationPrinting => self.annotation_printing,
            Loss::Jpeg2000ColourFallback => self.jpeg2000_colour_fallback,
            Loss::SignatureAssertion => self.signature_assertion,
            Loss::ForbiddenAnnotation => self.forbidden_annotation,
            Loss::InteractiveBehaviour => self.interactive_behaviour,
            Loss::Encryption => self.encryption,
            Loss::PageBoundary => self.page_boundary,
            Loss::HiddenAnnotation => self.hidden_annotation,
            Loss::AppearanceStates => self.appearance_states,
            Loss::AutomaticStates => self.automatic_states,
            Loss::FieldAppearances => self.field_appearances,
            Loss::XfaForm => self.xfa_form,
            Loss::EmbeddedFile => self.embedded_file,
            Loss::TransferFunction => self.transfer_function,
            Loss::HalftoneName => self.halftone_name,
            Loss::Halftone => self.halftone,
            Loss::OverprintMode => self.overprint_mode,
            Loss::LanguageIdentifier => self.language_identifier,
            Loss::MachineFace => self.machine_face,
            Loss::SubstituteStretch => self.substitute_stretch,
            Loss::GlyphsFromToUnicode => self.glyphs_from_to_unicode,
            Loss::UnknownCharacter => self.unknown_character,
            Loss::CountedCharacter => self.counted_character,
            Loss::NameRenamed => self.name_renamed,
            Loss::NameCut => self.name_cut,
            Loss::StringMoved => self.string_moved,
            Loss::StringCut => self.string_cut,
            Loss::NumberClamped => self.number_clamped,
            Loss::InkRenamed => self.ink_renamed,
            Loss::LayoutFromThisViewer => self.layout_from_this_viewer,
            Loss::PressAssumed => self.press_assumed,
            Loss::RecoveredStructure => self.recovered_structure,
            Loss::TextAsImage => self.text_as_image,
            Loss::PageAsImage => self.page_as_image,
            Loss::TaggingOfPhotographedPages => self.tagging_of_photographed_pages,
            Loss::OptionalContentOfPhotographedPages => self.optional_content_of_photographed_pages,
            Loss::PageNotHeld => self.page_not_held,
            Loss::ContentAsDrawn => self.content_as_drawn,
            Loss::UndecodableStream => self.undecodable_stream,
            Loss::UnreadableProgram => self.unreadable_program,
            Loss::StandInFace => self.stand_in_face,
            Loss::ActualTextPrivateUse => self.actual_text_private_use,
            Loss::Type3WidthAsDrawn => self.type3_width_as_drawn,
            Loss::AsciiDataAsDecoded => self.ascii_data_as_decoded,
            Loss::TaggingOfPreservedMarks => self.tagging_of_preserved_marks,
            Loss::DamagedDataAsDecoded => self.damaged_data_as_decoded,
            Loss::FontMapsAsRead => self.font_maps_as_read,
            Loss::CmykByFormula => self.cmyk_by_formula,
            Loss::GreyAsThePressBlack => self.grey_as_the_press_black,
            Loss::PrintedRendition => self.printed_rendition,
            Loss::PostscriptForPrint => self.postscript_for_print,
            Loss::UnmappedStructureType => self.unmapped_structure_type,
            Loss::AssociatedFileRelationship => self.associated_file_relationship,
            Loss::LaterConstruct => self.later_construct,
            Loss::UnselectedAppearance => self.unselected_appearance,
            Loss::CidToGidMapAsRead => self.cid_to_gid_map_as_read,
            Loss::UnshownCodesReSplit => self.unshown_codes_re_split,
            Loss::RefusedMapAsDrawn => self.refused_map_as_drawn,
            Loss::CounterControlHint => self.counter_control_hint,
            Loss::UnheldCmapEntries => self.unheld_cmap_entries,
            Loss::UnshownDamagedProgram => self.unshown_damaged_program,
            Loss::DestinationProfileReplaced => self.destination_profile_replaced,
            Loss::ProgramRedrawn => self.program_redrawn,
            Loss::PictureIncomplete => self.picture_incomplete,
            Loss::DocumentAsImages => self.document_as_images,
            Loss::UndrawnAnnotation => self.undrawn_annotation,
            Loss::StandInOutlines => self.stand_in_outlines,
        }
    }

    /// Whether every loss the decision table names at `site` is authorised, one at least.
    #[must_use]
    pub fn grants_the_losses_of(self, site: &str) -> bool {
        super::config::losses_at(site).is_some_and(|losses| self.grants_all(losses))
    }

    /// Whether every loss of the set was authorised.
    #[must_use]
    pub fn grants_all(self, losses: Losses) -> bool {
        losses.iter().all(|loss| self.grants(loss))
    }

    /// These authorisations with every loss of `losses` beside them.
    #[must_use]
    pub fn with(mut self, losses: Losses) -> Self {
        for loss in losses.iter() {
            self.authorise(loss);
        }
        self
    }

    /// Authorises one loss.
    pub const fn authorise(&mut self, loss: Loss) {
        match loss {
            Loss::ImageSmoothing => self.image_smoothing = true,
            Loss::MetadataProperty => self.metadata_property = true,
            Loss::MetadataPacket => self.metadata_packet = true,
            Loss::AnnotationPrinting => self.annotation_printing = true,
            Loss::Jpeg2000ColourFallback => self.jpeg2000_colour_fallback = true,
            Loss::SignatureAssertion => self.signature_assertion = true,
            Loss::ForbiddenAnnotation => self.forbidden_annotation = true,
            Loss::InteractiveBehaviour => self.interactive_behaviour = true,
            Loss::Encryption => self.encryption = true,
            Loss::PageBoundary => self.page_boundary = true,
            Loss::HiddenAnnotation => self.hidden_annotation = true,
            Loss::AppearanceStates => self.appearance_states = true,
            Loss::AutomaticStates => self.automatic_states = true,
            Loss::FieldAppearances => self.field_appearances = true,
            Loss::XfaForm => self.xfa_form = true,
            Loss::EmbeddedFile => self.embedded_file = true,
            Loss::TransferFunction => self.transfer_function = true,
            Loss::HalftoneName => self.halftone_name = true,
            Loss::Halftone => self.halftone = true,
            Loss::OverprintMode => self.overprint_mode = true,
            Loss::LanguageIdentifier => self.language_identifier = true,
            Loss::MachineFace => self.machine_face = true,
            Loss::SubstituteStretch => self.substitute_stretch = true,
            Loss::GlyphsFromToUnicode => self.glyphs_from_to_unicode = true,
            Loss::UnknownCharacter => self.unknown_character = true,
            Loss::CountedCharacter => self.counted_character = true,
            Loss::NameRenamed => self.name_renamed = true,
            Loss::NameCut => self.name_cut = true,
            Loss::StringMoved => self.string_moved = true,
            Loss::StringCut => self.string_cut = true,
            Loss::NumberClamped => self.number_clamped = true,
            Loss::InkRenamed => self.ink_renamed = true,
            Loss::LayoutFromThisViewer => self.layout_from_this_viewer = true,
            Loss::PressAssumed => self.press_assumed = true,
            Loss::RecoveredStructure => self.recovered_structure = true,
            Loss::TextAsImage => self.text_as_image = true,
            Loss::PageAsImage => self.page_as_image = true,
            Loss::TaggingOfPhotographedPages => self.tagging_of_photographed_pages = true,
            Loss::OptionalContentOfPhotographedPages => {
                self.optional_content_of_photographed_pages = true;
            }
            Loss::PageNotHeld => self.page_not_held = true,
            Loss::ContentAsDrawn => self.content_as_drawn = true,
            Loss::UndecodableStream => self.undecodable_stream = true,
            Loss::UnreadableProgram => self.unreadable_program = true,
            Loss::StandInFace => self.stand_in_face = true,
            Loss::ActualTextPrivateUse => self.actual_text_private_use = true,
            Loss::Type3WidthAsDrawn => self.type3_width_as_drawn = true,
            Loss::AsciiDataAsDecoded => self.ascii_data_as_decoded = true,
            Loss::TaggingOfPreservedMarks => self.tagging_of_preserved_marks = true,
            Loss::DamagedDataAsDecoded => self.damaged_data_as_decoded = true,
            Loss::FontMapsAsRead => self.font_maps_as_read = true,
            Loss::CmykByFormula => self.cmyk_by_formula = true,
            Loss::GreyAsThePressBlack => self.grey_as_the_press_black = true,
            Loss::PrintedRendition => self.printed_rendition = true,
            Loss::PostscriptForPrint => self.postscript_for_print = true,
            Loss::UnmappedStructureType => self.unmapped_structure_type = true,
            Loss::AssociatedFileRelationship => self.associated_file_relationship = true,
            Loss::LaterConstruct => self.later_construct = true,
            Loss::UnselectedAppearance => self.unselected_appearance = true,
            Loss::CidToGidMapAsRead => self.cid_to_gid_map_as_read = true,
            Loss::UnshownCodesReSplit => self.unshown_codes_re_split = true,
            Loss::RefusedMapAsDrawn => self.refused_map_as_drawn = true,
            Loss::CounterControlHint => self.counter_control_hint = true,
            Loss::UnheldCmapEntries => self.unheld_cmap_entries = true,
            Loss::UnshownDamagedProgram => self.unshown_damaged_program = true,
            Loss::DestinationProfileReplaced => self.destination_profile_replaced = true,
            Loss::ProgramRedrawn => self.program_redrawn = true,
            Loss::PictureIncomplete => self.picture_incomplete = true,
            Loss::DocumentAsImages => self.document_as_images = true,
            Loss::UndrawnAnnotation => self.undrawn_annotation = true,
            Loss::StandInOutlines => self.stand_in_outlines = true,
        }
    }
}

/// Why a requirement the document failed cannot be answered by this conversion.
///
/// Three reasons, and they are three different facts about the world rather than three shades
/// of *no*. section 2.0 of `doc/pdf-a-conversion-limits.md` is the argument for separating them: a
/// user who is told "not this target" has somewhere to go, and one who is told "not yet" knows
/// the answer will change.
#[derive(Debug, Clone, PartialEq)]
pub enum Because {
    /// The fix is on the far side of ADR 0816's fence: it would edit a content stream, invent a
    /// mark, or author content the source does not carry. Section 5.2 of
    /// `doc/pdf-a-conversion-limits.md` is the first of those and section 5.1 the third — the
    /// converter does not rewrite the producer's page to reach conformance, and it does not
    /// write down semantics nobody produced.
    ///
    /// **Not a gap.** Nothing later in this project's life closes one of these, which is what
    /// separates it from [`Self::NotBuiltYet`]: a user told this has been told the final
    /// answer, and `doc/pdf-a-conversion-limits.md` section 1.1's table is what they do next.
    TheFence(&'static str),
    /// This converter does not implement the fix yet, and the sentence names which slice owes
    /// it.
    ///
    /// Honest rather than a stub: `doc/pdf-a-conversion-limits.md` names the resource or the
    /// decision each of these waits on, and a converter that wrote the file anyway would be
    /// asserting a conformance it had not reached.
    NotBuiltYet(&'static str),
    /// [`Self::NotBuiltYet`], with the error the step that owed the fix stopped on.
    ///
    /// The sentence is the constant [`Self::NotBuiltYet`] would carry, and the kind of *no* is
    /// the same, so its word is the same; the [`Cause`] is what the font, syntax, XMP or PNG
    /// reader said, so that a report names which program failed and how rather than only that
    /// one did (ADR 6653).
    NotBuiltYetFrom(&'static str, Box<Cause>),
    /// No conforming file can be made from this document *for the target asked for*, whatever
    /// is implemented. Section 2.5's implementation limits and section 2.3's external data are the
    /// standing cases, and section 1.1's table is what a user does about it.
    NotThisTarget(&'static str),
    /// The conversion could have been carried out and the **caller asked that it not be**.
    ///
    /// The fourth kind of *no*, and the one that is not a fact about the document or about this
    /// program at all: `doc/pdf-a-conversion-limits.md` section 4.9 offers `--no-substitute` to
    /// the user who would rather a font be refused than replaced, and a report that said "not
    /// built yet" about a flag they had just typed would be wrong in the most confusing
    /// direction available. Unlike [`Self::NotBuiltYet`] the answer changes the moment the flag
    /// comes off, and unlike [`Self::NotThisTarget`] no other target helps.
    ///
    /// The same kind of *no* where a profile's own key, rather than a site's, has left the answer
    /// untaken: a source the verb declines for its structure is rebuilt the moment the profile
    /// takes `recovered-structure` (`doc/adr/2502`, ADR 7294).
    Declined(&'static str),
    /// The caller's configuration answers this requirement with an external program, and the
    /// program has not been run yet.
    ///
    /// **The fifth kind of *no*, and the only one that is about this pass rather than about the
    /// world.** `doc/questions/A54`: `apply` returns the invocation as data and never starts a
    /// process, so a conversion whose configuration names a tool is answered in two passes — the
    /// first returns [`pdf_transform::Report::requested`], the caller executes it through the shared
    /// executor, and the second is handed the results. A caller that applies once and stops sees
    /// this; a caller that does what `quorra-transform archive` does never does.
    AwaitingTool(&'static str),
}

/// A page tree the conversion cannot restate is reported in the variant of the same name:
/// `pdf_transform::page_tree` reads the tree for every verb that writes a whole file, and states its two
/// kinds of *no* without this vocabulary, which is the conversion's.
impl From<pdf_transform::page_tree::NotRestated> for Because {
    fn from(not: pdf_transform::page_tree::NotRestated) -> Self {
        match not {
            pdf_transform::page_tree::NotRestated::NotBuiltYet(why) => Self::NotBuiltYet(why),
            pdf_transform::page_tree::NotRestated::TheFence(why) => Self::TheFence(why),
        }
    }
}

impl Because {
    /// The reason, in one sentence.
    #[must_use]
    pub const fn sentence(&self) -> &'static str {
        match self {
            Self::TheFence(why)
            | Self::NotBuiltYet(why)
            | Self::NotBuiltYetFrom(why, _)
            | Self::NotThisTarget(why)
            | Self::Declined(why)
            | Self::AwaitingTool(why) => why,
        }
    }

    /// [`Self::NotBuiltYetFrom`]: the sentence `why`, and the error that stopped the step.
    #[must_use]
    pub fn not_built_yet_from(why: &'static str, cause: impl Into<Cause>) -> Self {
        Self::NotBuiltYetFrom(why, Box::new(cause.into()))
    }

    /// The error the step stopped on, where the refusal carries one.
    #[must_use]
    pub fn cause(&self) -> Option<&Cause> {
        match self {
            Self::NotBuiltYetFrom(_, cause) => Some(cause),
            _ => None,
        }
    }

    /// A stable word for the report's machine-readable form.
    #[must_use]
    pub const fn word(&self) -> &'static str {
        match self {
            Self::TheFence(_) => "the-fence",
            Self::NotBuiltYet(_) | Self::NotBuiltYetFrom(..) => "not-built-yet",
            Self::NotThisTarget(_) => "not-this-target",
            Self::Declined(_) => "declined",
            Self::AwaitingTool(_) => "awaiting-tool",
        }
    }
}

/// What the converter decided about one requirement the document did not meet.
///
/// **The middle stage's whole product.** section 2, section 3 and section 4 of
/// `doc/pdf-a-conversion-limits.md` are three different answers to a failed requirement — a
/// refusal, a loss somebody has to authorise, and a default that is right — and a converter
/// that ran them together would be unable to say which one a given file got.
#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    /// The *Mechanical* class: the requirement is met by a rewrite that loses nothing, every time.
    Mechanical(Rewrite),
    /// section 3: it can be done, it loses something, and the caller authorised every loss.
    Authorised {
        /// What is lost.
        losses: Losses,
        /// The rewrite that loses it.
        rewrite: Rewrite,
    },
    /// section 3: the same, and at least one of its losses nobody authorised. The conversion
    /// stops.
    Unauthorised {
        /// What would have been lost.
        losses: Losses,
        /// The rewrite that would have lost it.
        rewrite: Rewrite,
    },
    /// section 4: the requirement is met by writing down an interpretation the standard defines,
    /// which changes what the file *asserts* without changing what it holds.
    ///
    /// **The class `doc/adr/0927`'s four permissions belong to**, and the reason it is not
    /// [`Self::Mechanical`]: nothing is lost, and something all the same is different afterwards.
    /// `doc/questions/A48` draws the line these sit on — *state an interpretation the standard
    /// defines; never fill in an absence* — and each of the four is conditional on the same
    /// thing, that what was written is reported. So the sentence saying what a different reader
    /// may now do differently rides in the decision itself rather than being left to a caller to
    /// remember.
    Stated {
        /// The rewrite that states it.
        rewrite: Rewrite,
        /// What is now asserted that was not before, in one sentence for a person.
        reinterprets: &'static str,
    },
    /// section 2: no file is written, and the reason says which of three kinds of *no* this is.
    Refused(Because),
    /// `doc/rfc/0007` section 2: the **operator's** configuration answered this requirement, and the
    /// answer was carried out.
    ///
    /// **Not [`Self::Stated`]**, and the difference is the whole reason for a variant of its own.
    /// A `Stated` decision writes down an interpretation the *standard* defines, which is
    /// `doc/questions/A48`'s permitted half. These two do not:
    ///
    /// - `derive` makes a representation that was not in the document before, which stands on the
    ///   far side of `A48`'s line by construction — the owner allowed it in `A55` on terms rather
    ///   than by denying that it is what it is;
    /// - `supply` writes a fact **the operator** holds and the document does not, which `A48` does
    ///   not bind at all because it binds *this program's* guessing.
    ///
    /// Either way the file afterwards says something neither the producer nor the standard said,
    /// and `warns` is the sentence a person is owed about it.
    Configured {
        /// Which of `doc/rfc/0007` section 2's kinds.
        kind: super::RemedyKind,
        /// The rewrite that carries it out.
        rewrite: Rewrite,
        /// What the operator is agreeing to, in one sentence for a person.
        warns: &'static str,
    },
}

impl Decision {
    /// Whether this decision lets the conversion proceed.
    #[must_use]
    pub const fn proceeds(&self) -> bool {
        matches!(
            self,
            Self::Mechanical(_)
                | Self::Stated { .. }
                | Self::Authorised { .. }
                | Self::Configured { .. }
        )
    }

    /// The rewrite this decision performs, where it performs one.
    #[must_use]
    pub const fn rewrite(&self) -> Option<Rewrite> {
        match self {
            Self::Mechanical(rewrite)
            | Self::Stated { rewrite, .. }
            | Self::Authorised { rewrite, .. }
            | Self::Configured { rewrite, .. } => Some(*rewrite),
            Self::Unauthorised { .. } | Self::Refused(_) => None,
        }
    }

    /// A stable word for the report's machine-readable form.
    #[must_use]
    pub const fn word(&self) -> &'static str {
        match self {
            Self::Mechanical(_) => "mechanical",
            Self::Stated { .. } => "stated",
            Self::Authorised { .. } => "authorised",
            Self::Unauthorised { .. } => "unauthorised",
            Self::Refused(_) => "refused",
            Self::Configured { .. } => "configured",
        }
    }
}

/// What the converter knows how to do about one of the validator's requirements.
///
/// The answer half of [`Remedy`], before the caller's authorisations are known. `Decision` is
/// what it becomes once they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Answer {
    /// A rewrite that loses nothing.
    Mechanical(Rewrite),
    /// A rewrite that states an interpretation, with the sentence [`Decision::Stated`] carries.
    ///
    /// The `Option<DeviceFamily>` is the one thing a static table cannot answer about an output
    /// intent: ISO 19005 section 6.2.4.3 licenses `DeviceRGB` through an **RGB** destination
    /// profile and `DeviceCMYK` through a **CMYK** one, so which of those rows an intent answers
    /// depends on the profile in hand rather than on the requirement alone. `None` is a row any
    /// PDF/A output intent answers whatever its profile is.
    Stated(Option<DeviceFamily>, Rewrite, &'static str),
    /// A rewrite that loses something, which the caller must authorise.
    Loses(Loss, Rewrite),
    /// ISO 19005-2 section 6.2.4.3's `DeviceCMYK` sentence, which admits two licences this verb
    /// can reach and picks between them on the profile in hand.
    ///
    /// The only row of [`REMEDIES`] whose answer is not a rewrite, because the sentence itself
    /// offers two: a PDF/A output intent holding a **CMYK** destination profile, which is the
    /// right answer and needs a profile only the document's owner can supply, and a
    /// **`DeviceN`-based** `/DefaultCMYK`, which the subclause's NOTE 2 makes device independent
    /// and which needs nothing but the standard. [`decide`] takes the first where the profile in
    /// hand is a CMYK one and the second otherwise; `doc/pdf-a-conversion-limits.md` section 10.1
    /// is the reading, and `doc/questions/A48` the permission.
    ///
    /// **Part 4 states this sentence without the `DeviceN` half**, so its own row is an ordinary
    /// [`Self::Stated`] naming the output intent and a document whose only failure is
    /// `DeviceCMYK` under PDF/A-4 is refused unless a CMYK profile is supplied. That is the
    /// standard's difference rather than this converter's.
    CmykUnderPartTwo,
    /// ISO 19005 section 6.2.4.3's `DeviceGray` sentence, which admits a device independent
    /// `/DefaultGray` beside a PDF/A output intent of any family (`doc/adr/4066`).
    ///
    /// [`decide`] takes the `/DefaultGray` where the preparation built one — the intent is a CMYK
    /// one this conversion adds, under which a grey would draw as the press's black ink, and the
    /// document draws in `DeviceGray` — and the output intent otherwise.
    GreyUnderAnyIntent,
    /// ISO 19005-4 section 6.2.4.3's `DeviceCMYK` sentence, which admits a CMYK output intent or
    /// a device independent `/DefaultCMYK` and states no `DeviceN` half.
    ///
    /// [`decide`] takes the output intent where the profile in hand is a CMYK one, and otherwise
    /// the `/DefaultCMYK` over the press profile the operator supplied, where they supplied one
    /// (`doc/adr/2130`). With none supplied it writes the profile this program ships as an
    /// authorised [`Loss::PressAssumed`] where the caller grants that loss, and otherwise the
    /// requirement is refused with the sentence that says what the operator can do
    /// (`doc/adr/2518`).
    CmykUnderPartFour,
    /// ISO 19005 section 6.2.4.3's `DeviceRGB` sentence, and every row that sends a space to it,
    /// which admits a device independent `/DefaultRGB` beside an RGB output intent (`doc/adr/2114`).
    ///
    /// Both parts state the two licences, so one variant serves both. [`decide`] takes the
    /// `/DefaultRGB` where the preparation built one — the profile in hand is of another family
    /// and the document draws in `DeviceRGB` — and otherwise the row's answer is the output
    /// intent's, exactly as [`Self::Stated`] with this family would give it. `Some(Rgb)` for the
    /// two rows that are `DeviceRGB`'s own; `None` for the rows — a group's `CS`, a base, an
    /// alternate — whose family is the document's, which the output's own verdict settles.
    RgbUnderPartTwoOrFour(Option<DeviceFamily>),
    /// The requirement asks other requirements' rules again of a narrower population, and its
    /// answer is theirs.
    ///
    /// **Routing rather than a rewrite**, and `doc/pdf-a-mitigations.md` section 7 named the
    /// absence of it as a refusal the conversion would in fact have fixed: ISO 19005-2 section
    /// 6.4.3 and ISO 19005-4 section 6.5.1 say that a signature field's widget meets the
    /// annotation flag and appearance rules, which are three rows of this table already — so a
    /// decision taken per requirement identifier refused a document every one of whose actual
    /// failures had an answer.
    ///
    /// The rows named here are never themselves [`Self::AsUnderlying`]: a compound of a compound
    /// would need an order this table does not have, and [`decide_as_underlying`] passes over
    /// one rather than following it.
    AsUnderlying(&'static [&'static str]),
    /// The inner answer where this document can take it, and the stated rewrite, with its
    /// sentence, where it cannot and that rewrite's own proof holds.
    ///
    /// For the three rows that hold a rendered TrueType font's encoding to ISO 32000-2 §9.6.5.4's
    /// route, the second is the restated `cmap` ([`Rewrite::TrueTypeCmapRestated`]): each row has
    /// a narrow rewrite of the dictionary's `/Encoding` that proves itself only for the codes the
    /// pages showed, and the symbolic route states every code's glyph in the program without a
    /// name, so a font the narrow rewrite refuses meets the same row through it (`doc/adr/2520`).
    /// For the `.notdef` row it is the glyph given ([`Rewrite::NotdefGlyphGiven`]), where the
    /// inner answer is a Type 3 font's rename (`doc/adr/2543`). The inner answer is tried first
    /// because it changes less: a name in the dictionary rather than a program and a descriptor.
    OrStated(&'static Answer, Rewrite, &'static str),
}

impl Answer {
    /// Every rewrite this answer might perform, whatever the caller has authorised.
    ///
    /// Three rather than one because [`Self::CmykUnderPartTwo`] can be answered three ways and
    /// [`Prepared`] has to build whichever [`decide`] turns out to choose — which it cannot know
    /// before the constructions exist.
    pub(super) const fn rewrites(self) -> [Option<Rewrite>; 3] {
        match self {
            Self::Mechanical(rewrite) | Self::Stated(_, rewrite, _) | Self::Loses(_, rewrite) => {
                [Some(rewrite), None, None]
            }
            Self::CmykUnderPartTwo => [
                Some(Rewrite::OutputIntent),
                Some(Rewrite::SuppliedDefaultCmyk),
                Some(Rewrite::DefaultCmyk),
            ],
            Self::CmykUnderPartFour => [
                Some(Rewrite::OutputIntent),
                Some(Rewrite::SuppliedDefaultCmyk),
                None,
            ],
            Self::GreyUnderAnyIntent => [
                Some(Rewrite::OutputIntent),
                Some(Rewrite::DefaultGray),
                None,
            ],
            Self::RgbUnderPartTwoOrFour(Some(_)) => {
                [Some(Rewrite::OutputIntent), Some(Rewrite::DefaultRgb), None]
            }
            // A row whose family is the document's sends a group's `CS`, a base or an alternate
            // to section 6.2.4.3, and §11.6.6's Table 145 remaps a group's device space through
            // a `/DefaultCMYK` as it does through a `/DefaultRGB` (`doc/adr/2130`).
            Self::RgbUnderPartTwoOrFour(None) => [
                Some(Rewrite::OutputIntent),
                Some(Rewrite::DefaultRgb),
                Some(Rewrite::SuppliedDefaultCmyk),
            ],
            // None of its own: the rewrites are the underlying rows', and those rows are in this
            // same table, so a preparation asking "did any failed requirement want this rewrite"
            // has already been answered by them.
            Self::AsUnderlying(_) => [None, None, None],
            Self::OrStated(inner, rewrite, _) => {
                let [first, ..] = inner.rewrites();
                [first, Some(rewrite), None]
            }
        }
    }
}

/// One row of the converter's decision table: what to do about one of the validator's
/// requirements.
///
/// **Data for `pdf_archive::Requirement`'s reason.** The remedies are a few dozen, most are
/// one line, and every one has to be checkable against the requirement it answers by somebody
/// who is not reading Rust. A requirement absent from this table is not forgotten: it is
/// refused by name, with its own clause and its own sentence, by [`decide`].
#[derive(Debug, Clone, Copy)]
pub(super) struct Remedy {
    /// The `pdf_archive` requirement identifier this answers.
    pub(super) requirement: &'static str,
    /// What is done about it.
    pub(super) answer: Answer,
}

/// Why a colour requirement an output intent of another family answers is refused.
const WRONG_FAMILY: &str = "this requirement is licensed by a destination profile of its own \
     colour family, and the profile this conversion has is of another. Where the file states no \
     output intent of its own, supply the right one with --output-intent-profile";

/// [`REMEDIES`]'s rows, one slice a family.
const REMEDIES_BY_FAMILY: &[&[Remedy]] = &[
    fonts::REMEDIES,
    colour_and_graphics::REMEDIES,
    content_stream_fences::REMEDIES,
    files_and_structure::REMEDIES,
    annotations_and_attachments::REMEDIES,
    metadata::REMEDIES,
];

/// Every requirement this converter can answer, and how.
///
/// `doc/pdf-a-conversion-limits.md` section 4.7's table is the list this slice takes, less the rows
/// that need something shipped. Three of that table's rows are absent on purpose and each has
/// its reason written where it belongs rather than here:
///
/// - **The `Crypt` filter.** The row says its removal "follows from section 3.5" — encryption — and
///   the requirement itself permits an `Identity` `Crypt` filter to stay. So a filter chain
///   this converter re-encodes for the `LZWDecode` rewrite drops its `Crypt` stages, and a
///   conforming `Identity` one is left alone: **nothing is changed that no failed requirement
///   asked for**, which is the rule that makes "a document already conforming is not rewritten"
///   true by construction rather than by a special case.
/// - **Hexadecimal string padding, `endstream`/`endobj` whitespace, `/Length`, the indirect
///   object syntax and the cross-reference keyword's line endings.** The row's own note says
///   it: "the serializer emits this shape anyway". Every one of them is a property of
///   `pdf_syntax::write`, so the remedy is the writer and the rewrite is the whole-file
///   rewrite. They are answered by [`Answer::Mechanical`] with [`Rewrite::FileHeader`]'s
///   sibling — see [`WRITER_EMITS`], which is the list of requirements the writer satisfies by
///   construction and which therefore need no rewrite of their own.
/// - **Names that are not valid UTF-8.** The row calls it a **Refusal**, not a rewrite, and
///   says why: renaming a font or a colourant would break the references that use it.
pub(super) const REMEDIES: &[Remedy] =
    &concatenated::<Remedy, { rows(REMEDIES_BY_FAMILY) }>(REMEDIES_BY_FAMILY);

/// What a `REMEDIES` row's own answer does not settle by itself.
///
/// `doc/adr/1209`. Most rows are decided by the table: a `Mechanical` row is mechanical for every
/// document that fails the requirement, and a `Loses` row always costs the same thing. Two rows
/// are not, and both were invisible to the enumeration because of it — [`super::census::standing`]
/// read them as ordinary `Mechanical` rows and [`super::config::sites`] lists only the sites a
/// configuration has something to say about, so a site whose answer an operator still has to
/// supply something for had dropped off the listing while documents went on being refused at it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conditional {
    /// The rewrite is mechanical, and only over bytes the **caller** hands in.
    ///
    /// `doc/adr/1199`: a stream whose `/F` puts its data on somebody else's disk can be brought
    /// inside the file without changing anything a reader computes — but only once somebody has
    /// fetched it, which this program does not do and will not acquire.
    CallerSuppliesTheBytes,
    /// The rewrite is mechanical for some documents and costs [`Loss`] for others, and which is
    /// a property of the file rather than of the requirement.
    ///
    /// `doc/adr/1210`: removing an out-of-range optional page boundary moves no mark where
    /// §14.11.2.1 has already made the entry its intersection with the media box, and changes
    /// what a reader shows where it has not.
    PerDocument(Losses),
    /// The rewrite states an interpretation under one answer the site admits and costs [`Loss`]
    /// under the other, and which is the **operator's** to say rather than the file's.
    ///
    /// `doc/adr/1257`: §12.7.3's Table 224 makes clearing `/NeedAppearances` a claim that
    /// appearance streams have been provided, so `construct = true` builds them and loses
    /// nothing, and `construct = false` clears the flag alone and leaves a field its producer
    /// gave no stream blank, and a stale stream showing what it showed.
    PerConfiguration(Losses),
}

impl Conditional {
    /// What the answer waits on, in one clause for the enumeration a person reads.
    #[must_use]
    pub const fn describe(self) -> &'static str {
        match self {
            Self::CallerSuppliesTheBytes => {
                "mechanical, and only over bytes the caller resolved: the data is outside the \
                 file and nothing in the document supplies it"
            }
            Self::PerDocument(_) => {
                "mechanical for some documents and an authorised loss for others, decided per \
                 file against the clause rather than by the decision table"
            }
            Self::PerConfiguration(_) => {
                "lossless under one answer this site admits and an authorised loss under the \
                 other, decided by the configuration rather than by the file"
            }
        }
    }

    /// The losses this answer may cost where the document makes it costly: empty for a row
    /// waiting on bytes rather than on a document.
    #[must_use]
    pub const fn losses(self) -> Losses {
        match self {
            Self::CallerSuppliesTheBytes => Losses(0),
            Self::PerDocument(losses) | Self::PerConfiguration(losses) => losses,
        }
    }
}

/// [`CONDITIONAL`]'s rows, one slice a family.
const CONDITIONAL_BY_FAMILY: &[&[(&str, Conditional)]] = &[
    fonts::CONDITIONAL,
    colour_and_graphics::CONDITIONAL,
    content_stream_fences::CONDITIONAL,
    files_and_structure::CONDITIONAL,
    annotations_and_attachments::CONDITIONAL,
    metadata::CONDITIONAL,
];

/// The rows of [`REMEDIES`] whose answer the table alone does not settle.
///
/// Read by [`super::census::standing`], so that a site whose `Mechanical` answer is conditional
/// stays enumerable in `--remedy-sites` and countable in the census; and by
/// `super::config`'s loss table, so that a `discard` at a site whose condition is a per-document
/// loss authorises that loss exactly as a `discard` at an ordinary `Loses` row does.
pub(super) const CONDITIONAL: &[(&str, Conditional)] =
    &concatenated::<(&str, Conditional), { rows(CONDITIONAL_BY_FAMILY) }>(CONDITIONAL_BY_FAMILY);

/// What a row's answer waits on, for the two rows that wait on anything.
#[must_use]
pub fn conditional(requirement: &str) -> Option<Conditional> {
    CONDITIONAL
        .iter()
        .find(|(id, _)| *id == requirement)
        .map(|(_, held)| *held)
}

/// Whether this requirement's answer needs nothing authorised to be carried out.
///
/// The question `super::config::Configuration::unbuilt` asks of a `discard`. That word says *do
/// not stop the conversion here; I accept what it costs* — so at a row answered by a rewrite that
/// loses nothing, or by one that writes down an interpretation the standard defines, the
/// instruction is already carried out and the site never refuses. Reporting such an answer as one
/// this version does not carry out says the site stays refused, and it does not.
///
/// **Two rows are not these**, and each for its own reason. [`Answer::Loses`] is what a `discard`
/// authorises, and it is built exactly where the loss table names it. [`Answer::AsUnderlying`]
/// routes to rules whose answers are its own, so whether a `discard` here reaches them is a
/// question about the other rows rather than about this one, and it keeps its name in the
/// listing. A `Mechanical` answer waiting on bytes nobody in this program can fetch is not one
/// either (`doc/adr/1199`).
#[must_use]
pub(super) fn answered_without_authorisation(requirement: &str) -> bool {
    if matches!(
        conditional(requirement),
        Some(Conditional::CallerSuppliesTheBytes)
    ) {
        return false;
    }
    REMEDIES.iter().any(|remedy| {
        remedy.requirement == requirement
            && matches!(
                remedy.answer,
                Answer::Mechanical(_)
                    | Answer::Stated(..)
                    | Answer::OrStated(..)
                    | Answer::CmykUnderPartTwo
                    | Answer::CmykUnderPartFour
                    | Answer::GreyUnderAnyIntent
                    | Answer::RgbUnderPartTwoOrFour(_)
            )
    })
}

/// The requirements the *writer* satisfies, because every output of this verb is a new file.
///
/// `doc/pdf-a-conversion-limits.md` section 4.7's note for each of them is "the serializer emits
/// this shape anyway", and that is exactly what makes them a separate list from [`REMEDIES`]:
/// nothing decides anything about the document, and there is no rewrite to report per place. A
/// whole-file rewrite is the remedy, and the report says so once.
///
/// Each is still *reported*, because a requirement the input failed is a fact about the input
/// whether the fix cost anything or not.
pub(super) const WRITER_EMITS: &[&str] =
    &concatenated::<&str, { rows(WRITER_EMITS_BY_FAMILY) }>(WRITER_EMITS_BY_FAMILY);

/// [`WRITER_EMITS`]'s rows, one slice a family: the file structure's, kept here beside the
/// serializer they read, and the metadata family's.
const WRITER_EMITS_BY_FAMILY: &[&[&str]] = &[SERIALIZER_EMITS, metadata::WRITER_EMITS];

/// The rows of [`WRITER_EMITS`] that are properties of `pdf_syntax::serialize`'s output syntax.
const SERIALIZER_EMITS: &[&str] = &[
    // ISO 19005-2 section 6.1.6, ISO 19005-4 section 6.1.5: `pdf_syntax::write` writes every
    // string in §7.3.4.3's hexadecimal form, two digits a byte.
    "file-structure/hexadecimal-string-digits",
    "file-structure/hexadecimal-string-holds-only-digits",
    // ISO 19005-2 section 6.1.7.1 and section 6.1.9, ISO 19005-4 section 6.1.6.1 and section
    // 6.1.8: the keyword line endings and the object syntax the serializer emits.
    "file-structure/stream-keyword-line-endings",
    "file-structure/indirect-object-syntax",
    "file-structure/cross-reference-keyword-line-endings",
    // Both parts: `/Length` is re-derived as a direct integer from the bytes actually written.
    "file-structure/stream-length-matches-the-data",
    // ISO 19005-2 section 6.1.3, ISO 19005-4 section 6.1.3: nothing follows the last `%%EOF`
    // this writer emits.
    "file-structure/nothing-after-the-last-end-of-file-marker",
    // ISO 19005-2 section 6.1.3, ISO 19005-4 section 5.1: §14.4's pair of identifiers, which
    // `pdf_syntax::serialize` writes into the trailer of every file it emits — the source's own
    // permanent identifier where it had one, because the conversion names it
    // (`Assembly::set_permanent_identifier`, ADR 3971), and a digest of the bytes written for
    // the changing half — answered by reading the serializer rather than by building anything
    // (ADR 0955).
    "file-structure/file-identifier",
    // ISO 19005-2 section 6.1.13's object-count limit, and the one row of that subclause with a
    // remedy — `doc/pdf-a-mitigations.md` section 13.3. The serializer writes the objects the
    // *converted* document reaches and nothing else, so every object no reference reaches is
    // gone from the output before the count is taken. A file over the limit because it
    // accumulated orphans across twenty years of incremental updates is therefore converted with
    // nothing lost and nobody asked to authorise anything.
    //
    // **Where the objects are genuinely reachable this does not help**, and nothing would: the
    // count is then a fact about what the document holds, and `doc/adr/0947`'s third stage
    // refuses the file rather than writing one wearing a claim it has not earned.
    "implementation-limits/indirect-object-count",
];

/// The requirements a file states the PDF/A identification schema to meet.
///
/// `doc/rfc/0007` section 4.7.2: a departed conversion omits the identification by default, so the
/// output states no `pdfaid:*` and fails exactly these requirements — deliberately, because the
/// file does not claim to be PDF/A. Stage three tolerates them for a departed, non-claiming
/// conversion (and only then), which is `super::stands_as_departed`'s second clause. It is
/// `metadata/catalog-metadata-stream` and `metadata/identification-amendment-form`'s *absence*
/// that makes this the claim rather than the packet: the packet is still written, and an amendment
/// identifier is not a claim to conform.
pub(super) const IDENTIFICATION_CLAIM: &[&str] = &[
    "metadata/identification-schema-prefix",
    "metadata/identification-part-number",
    "metadata/identification-conformance-level",
    "metadata/identification-declares-level-a",
    "metadata/identification-part-number-four",
    "metadata/identification-revision-year",
    "metadata/identification-states-no-flavour",
    "metadata/identification-declares-flavour-e",
    "metadata/identification-declares-flavour-f",
];

/// One half of a requirement that splits into two, with the answer this converter has for it.
///
/// `doc/rfc/0007` section 5b.2 and `doc/pdf-a-mitigations.md` section 14's first finding: seven
/// requirements fail for two different reasons under one identifier, and the two reasons take
/// different answers. A configuration that could only key on the identifier would take an operator
/// who answered the safe half to have answered the dangerous one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Shape {
    /// The word a `[site."…".shape."<name>"]` header states.
    pub(super) name: &'static str,
    /// Whether [`REMEDIES`] answers this half. The other half keeps the refusal its requirement
    /// carries, which is what makes a row for it inert rather than a promise.
    pub(super) answered: bool,
}

/// [`SHAPES`]'s rows, one slice a family.
const SHAPES_BY_FAMILY: &[&[(&str, &[Shape])]] = &[
    colour_and_graphics::SHAPES,
    files_and_structure::SHAPES,
    annotations_and_attachments::SHAPES,
];

/// The requirements that split into two shapes, and which half this converter answers.
///
/// **Read beside [`REMEDIES`], because that is what decides each row's `answered`.** A requirement
/// here is one whose `REMEDIES` entry — or whose absence from it — is true of one half only:
/// `graphics/content-streams-have-an-explicit-resources-dictionary` has a `Mechanical` answer for a
/// page's inherited dictionary (§7.7.3.4 resolves it already, so copying it down changes nothing a
/// reader sees) and for a form `XObject`'s, which §7.8.3 ends at the page's resources
/// (`doc/adr/2500`).
///
/// `/CIDToGIDMap` is the finding's seventh distinction and is deliberately absent: it differs by
/// *base edition*, which is a property of the target, so `doc/rfc/0007` section 4.6's target
/// qualifier already states it and a second spelling would let one row disagree with the other.
///
/// ADR 1211 is the argument, and what `answered` decides is in `config::applies_to`.
pub(super) const SHAPES: &[(&str, &[Shape])] =
    &concatenated::<(&str, &[Shape]), { rows(SHAPES_BY_FAMILY) }>(SHAPES_BY_FAMILY);

/// The shapes a requirement splits into, or nothing where it does not split.
pub(super) fn shapes(requirement: &str) -> &'static [Shape] {
    SHAPES
        .iter()
        .find(|(id, _)| *id == requirement)
        .map_or(&[], |(_, shapes)| *shapes)
}

/// Every requirement identifier this converter answers, from both tables.
///
/// Public for one test — `tests/archive.rs` compares it with the identifiers `pdf_archive`
/// actually states — because a typo in a table key does not fail to compile. It quietly becomes
/// a requirement nobody answers, which this verb then refuses for a reason no reader could see.
#[must_use]
pub fn answered() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = REMEDIES.iter().map(|remedy| remedy.requirement).collect();
    out.extend_from_slice(WRITER_EMITS);
    out
}

/// Every requirement identifier this converter refuses with a sentence of its own.
///
/// Public for the same test and for the same reason as [`answered`]: a typo in one of these keys
/// does not fail to compile, it quietly demotes a refusal that had an argument behind it to
/// `NOT_BUILT_YET`'s "a later slice owes this" — which is the one sentence every row of
/// `refused_by_name_rows` exists to avoid saying.
#[must_use]
pub fn refused_by_name() -> Vec<&'static str> {
    refused_by_name_rows().map(|(id, _)| *id).collect()
}

/// The rows [`refused_by_name_rows`] reads, one slice a family.
const REFUSED_BY_NAME_BY_FAMILY: &[&[(&str, Because)]] = &[
    fonts::REFUSED_BY_NAME,
    colour_and_graphics::REFUSED_BY_NAME,
    content_stream_fences::REFUSED_BY_NAME,
    files_and_structure::REFUSED_BY_NAME,
    annotations_and_attachments::REFUSED_BY_NAME,
    metadata::REFUSED_BY_NAME,
];

/// Every requirement this converter refuses with a sentence written for that requirement.
///
/// **A third table beside [`REMEDIES`] and [`WRITER_EMITS`], and the reason it exists is that
/// [`NOT_BUILT_YET`]'s sentence tells a reader almost nothing.** Each row here says which of
/// four things the refusal is: ADR 0816's fence, which no slice of this converter will ever
/// cross; a target that conforms where the one asked for cannot; a caller's own `--no-substitute`;
/// or a rewrite this converter owes, *named*, so that "not yet" comes with what it is waiting on.
/// Telling a user "not yet" about a document that will never convert sends them back tomorrow
/// for the same answer, and telling them "not yet" without saying what for tells them nothing at
/// all.
///
/// A requirement in none of the three tables is still refused — by [`decide`], with
/// [`NOT_BUILT_YET`] — so nothing here is load-bearing for safety. What it is load-bearing for
/// is the report saying something true. `super::census` is what counts the requirements that
/// have reached none of the three, and `tests/archive_unconsidered.txt` holds that count where
/// it is.
///
/// Read through the families rather than concatenated into one array as the other tables are:
/// a [`Because`] can carry its cause and is therefore not `Copy`, which the const
/// concatenation needs (ADR 6653).
pub(super) fn refused_by_name_rows() -> impl Iterator<Item = &'static (&'static str, Because)> {
    REFUSED_BY_NAME_BY_FAMILY
        .iter()
        .flat_map(|family| family.iter())
}

/// The refusal [`refused_by_name_rows`] holds for `requirement`, or [`NOT_BUILT_YET`]'s.
fn refusal_by_name(requirement: &str) -> Because {
    refused_by_name_rows()
        .find(|(id, _)| *id == requirement)
        .map_or(Because::NotBuiltYet(NOT_BUILT_YET), |(_, because)| {
            because.clone()
        })
}

/// Why a compound row is refused where none of the rules it names failed.
///
/// The one case [`Answer::AsUnderlying`] cannot route: the compound's own predicate found
/// something at a population the rules it names did not reach. A signature field's widget that no
/// page's `/Annots` array holds is the standing shape — `pdf_archive` walks the annotation rules
/// over the pages and the signature rule over the form's field tree, and a widget in the second
/// and not the first is a document whose annotation this conversion never sees.
const NOTHING_UNDERLYING_FAILED: &str = "this requirement asks other rules of this same table \
     again, of a narrower population, and every one of those rules passed. So the failure is at \
     something the rules themselves did not reach — for a signature field's widget, an \
     annotation the interactive form names and no page's Annots array holds. This conversion \
     rewrites annotations the pages reach, and one reachable only through the field tree is not \
     among them";

/// The sentence a requirement absent from both tables is refused with.
///
/// Deliberately not per-requirement prose. The requirement's own `asks` and its clause are
/// already in the report beside this, and a second sentence restating them would be this
/// converter's paraphrase of a paraphrase. What this adds is the only thing the reader does not
/// already have: that the gap is *this program's*, not the document's.
const NOT_BUILT_YET: &str = "this converter does not yet meet this requirement; \
     doc/pdf-a-conversion-limits.md names the resource or the decision each remaining one waits \
     on, and no file is written rather than one wearing a claim it has not earned";

/// The rewrite the table answers one requirement with, where it answers it with exactly one.
///
/// **Read off [`REMEDIES`] rather than written down a second time**, so that a `preserve` remedy
/// cannot name a rewrite the table would not have taken for the site: what `preserve` changes is
/// where the content goes, never what makes the file conform. `None` for a requirement the table
/// does not answer, and for [`Answer::CmykUnderPartTwo`], [`Answer::CmykUnderPartFour`],
/// [`Answer::GreyUnderAnyIntent`] and [`Answer::RgbUnderPartTwoOrFour`], whose rewrites the
/// profile in hand picks between.
pub(super) fn rewrite_for(id: &str) -> Option<Rewrite> {
    let remedy = REMEDIES.iter().find(|remedy| remedy.requirement == id)?;
    match remedy.answer {
        Answer::Mechanical(rewrite) | Answer::Stated(_, rewrite, _) | Answer::Loses(_, rewrite) => {
            Some(rewrite)
        }
        Answer::CmykUnderPartTwo
        | Answer::CmykUnderPartFour
        | Answer::GreyUnderAnyIntent
        | Answer::RgbUnderPartTwoOrFour(_)
        | Answer::AsUnderlying(_) => None,
        Answer::OrStated(inner, ..) => match inner {
            Answer::Mechanical(rewrite) | Answer::Stated(_, rewrite, _) => Some(*rewrite),
            _ => None,
        },
    }
}

/// The two transparency group rows, ISO 19005-2 section 6.2.10's and ISO 19005-4's.
const PAGE_GROUP_ROWS: [&str; 2] = [
    "graphics/transparency-group-colour-spaces-obey-the-colour-rules",
    "graphics/transparency-group-colour-spaces-obey-the-colour-rules-of-part-four",
];

/// Whether the only failed requirements that could want a supplied or stand-in `/DefaultCMYK`
/// are page group rows the photographs answer ([`only_on_photographed_page_groups`]), so that the
/// preparation built one for a group that is gone and nothing will write it (ADR 2804).
pub(super) fn only_photographed_page_groups_want_a_supplied_default(
    input: &pdf_archive::Report,
    substitutes: &super::fonts::Substitutes,
) -> bool {
    let mut wanting = input.failures().filter(|judgement| {
        REMEDIES.iter().any(|remedy| {
            remedy.requirement == judgement.id
                && remedy
                    .answer
                    .rewrites()
                    .contains(&Some(Rewrite::SuppliedDefaultCmyk))
        })
    });
    let mut any = false;
    let all = wanting.all(|judgement| {
        any = true;
        PAGE_GROUP_ROWS.contains(&judgement.id)
            && only_on_photographed_page_groups(judgement, substitutes)
    });
    any && all
}

/// Whether every place `judgement` fails is a page's own `/Group` (a place naming a page and no
/// object) on a page this conversion photographs, with the list whole.
fn only_on_photographed_page_groups(
    judgement: &Judgement,
    substitutes: &super::fonts::Substitutes,
) -> bool {
    let pdf_archive::report::Outcome::Failed { places, total } = &judgement.outcome else {
        return false;
    };
    !places.is_empty()
        && places.len() == *total
        && places.iter().all(|finding| {
            finding.place.object.is_none()
                && finding.place.page.is_some_and(|page| {
                    substitutes
                        .photographed
                        .iter()
                        .any(|photographed| photographed.page == page.saturating_add(1))
                })
        })
}

/// The seven rows of ISO 19005-2 section 6.2.11.6 and ISO 19005-4 section 6.2.10.6 that the
/// restated `cmap` answers (`super::fonts::truetype_cmaps_restated`).
const TRUETYPE_ROUTE_ROWS: [&str; 7] = [
    super::fonts::TRUETYPE_CMAP_ROWS[0],
    super::fonts::TRUETYPE_CMAP_ROWS[1],
    super::fonts::TRUETYPE_CMAP_ROWS[2],
    super::fonts::TRUETYPE_ENCODING_ROWS[0],
    super::fonts::TRUETYPE_ENCODING_ROWS[1],
    super::fonts::TRUETYPE_ENCODING_ROWS[2],
    super::fonts::TRUETYPE_ENCODING_ROWS[3],
];

/// Whether every place `judgement` fails is a font object the photographs took out of the file,
/// with the list whole.
fn only_on_fonts_photographed_away(
    judgement: &Judgement,
    substitutes: &super::fonts::Substitutes,
) -> bool {
    let pdf_archive::report::Outcome::Failed { places, total } = &judgement.outcome else {
        return false;
    };
    !places.is_empty()
        && places.len() == *total
        && places.iter().all(|finding| {
            finding
                .place
                .object
                .is_some_and(|font| substitutes.photographed_away.contains(&font))
        })
}

/// The two rows asking an annotation for an appearance dictionary (ISO 19005-2 section 6.3.3,
/// ISO 19005-4 section 6.3.3).
pub(crate) const APPEARANCE_ROWS: [&str; 2] = [
    "annotations/appearance-dictionary-present",
    "annotations/appearance-dictionary-present-from-base-standard",
];

/// The two rows striking an annotation whose subtype the base standard does not define (ISO
/// 19005-2 section 6.3.1, ISO 19005-4 section 6.3.1).
const SUBTYPE_ROWS: [&str; 2] = [
    "annotations/subtype-defined-in-iso-32000-1",
    "annotations/subtype-defined-in-iso-32000-2",
];

/// The answer of an appearance row whose annotations no reader draws anything for (ADR 3359).
///
/// Where every place an appearance row failed at is an annotation the removal takes, and every
/// annotation it takes states no `/Subtype` and no normal appearance, the row is answered by what
/// the operator answered the subtype row with: the `preserve` that keeps the nothing it drew.
fn drew_nothing_answer(
    judgement: &Judgement,
    configured: &dyn Fn(&'static str) -> Option<Decision>,
    prepared: &Prepared,
) -> Option<Decision> {
    if !APPEARANCE_ROWS.contains(&judgement.id)
        || !prepared
            .forbidden_annotations
            .as_ref()
            .is_ok_and(|removals| removals.drew_nothing)
        || !prepared
            .appearances
            .as_ref()
            .is_ok_and(|appearances| appearances.at.is_empty() && appearances.removed > 0)
    {
        return None;
    }
    SUBTYPE_ROWS.iter().find_map(|row| {
        configured(row).filter(|decision| {
            decision.rewrite() == Some(Rewrite::ForbiddenAnnotationRemoved)
                && matches!(decision, Decision::Configured { .. })
        })
    })
}

/// ISO 19005-2 section 6.1.8's (ISO 19005-4 section 6.1.7's) answer where every place it failed at
/// leaves the output or is named anew: `None` where some place keeps `refused_by_name_rows`'s
/// sentence.
fn bound_names_answer(
    judgement: &Judgement,
    plan: &ArchivePlan,
    prepared: &Prepared,
) -> Option<Decision> {
    if judgement.id != super::fonts::UTF8_NAMES_ROW {
        return None;
    }
    // **A font name only an entry no content stream names reaches leaves with the entry** (ADR
    // 8437): where every place is an object only such entries reach, their removal answers the
    // row, losing nothing a page draws. Where some places are and some are fonts the embedding
    // names, the substitution's answer below counts both.
    if prepared
        .unreferenced
        .as_ref()
        .is_some_and(|removal| removal.answers_bound_names)
    {
        return Some(Decision::Mechanical(Rewrite::UnreferencedResourceRemoved));
    }
    // **A font name goes with the program this conversion embeds** (ADR 2846): where every place
    // is a font whose embedded program's own name the routes wrote, a Type 0 font named from its
    // descendant as ISO 32000-2 §9.7.6.1's Table 119 composes it, or an object the output no
    // longer reaches (a descriptor a route replaced, a font only a photographed page named), the
    // row is answered by the substitution, at the losses the font row asks for: a font no program
    // is embedded for fails that row too, and a page kept as a picture is its own site's.
    let substitutes = prepared.substitutes.as_ref().ok()?;
    substitutes.font_names_restated.then(|| {
        losing(
            substitutes.losses(),
            Rewrite::SubstituteFontProgram,
            plan.authorised_by_photographs()
                .with(plan.stopped.at(judgement.id))
                .with(plan.stopped.at(super::fonts::EMBEDDED_PROGRAMS)),
        )
    })
}

/// The decision the table takes about one requirement the document failed.
///
/// The middle stage, as a pure function of the validator's report and what `plan` accepts to lose
/// at each site ([`ArchivePlan::authorised_at`], ADR 9869). **A requirement absent from [`REMEDIES`] and [`WRITER_EMITS`] is refused by
/// name** — never passed over, and never answered by a rewrite invented here.
///
/// `answers` is the plan and `configured`, the operator's own answer to a row where the configuration gave one; the table asks it of each rule a compound row names
/// ([`decide_as_underlying`]), because the conversion answers that rule's places with it whatever
/// row they are reported under (ADR 2850).
pub(super) fn decide(
    input: &pdf_archive::Report,
    judgement: &Judgement,
    answers: (&ArchivePlan, &dyn Fn(&'static str) -> Option<Decision>),
    prepared: &Prepared,
) -> Decision {
    // A rewrite whose `xmpMM:History` entry the packet will not take is withdrawn however the row
    // reached it: several rows route on a preparation of their own rather than on
    // `Prepared::obstacle`, so the condition is put on the decision itself (ADR 9278).
    if_recorded(
        decide_by_the_table(input, judgement, answers, prepared),
        prepared,
    )
}

/// `decided`, refused where the rewrite it takes needs an entry the document's packet will not hold.
fn if_recorded(decided: Decision, prepared: &Prepared) -> Decision {
    match decided
        .rewrite()
        .and_then(|rewrite| prepared.unrecorded(rewrite))
    {
        Some(because) => Decision::Refused(because),
        None => decided,
    }
}

/// The answer of a row whose pages were kept as pictures: `None` where this preparation kept none
/// for it (ADR 9870).
///
/// **A page photographed answers a fault of its content or of what only its content draws with**,
/// where the row's own site names that step and every page the row fails on was photographed (A694
/// item 1, ADR 2516), with the tagging of those pages where the document states a structure tree
/// (A707). The losses are those of the pages this row asked for.
pub(super) fn kept_as_a_picture(
    judgement: &Judgement,
    plan: &ArchivePlan,
    prepared: &Prepared,
) -> Option<Decision> {
    // Every page that holds what fails the row only names it, so the names leave and no page is a
    // picture for it: no mark is lost (ADR 11609).
    if prepared
        .unreferenced
        .as_ref()
        .is_some_and(|removal| removal.answers.contains(judgement.id))
    {
        return Some(Decision::Mechanical(Rewrite::UnreferencedResourceRemoved));
    }
    // The `DeviceCMYK` row's photographed pages are half of its answer, and its own decision
    // carries them (`colour_and_graphics::cmyk_answer_under_part_four`, `doc/adr/3358`).
    let substitutes = prepared.substitutes.as_ref().ok()?;
    let of_the_marks = substitutes.of_the_marks.contains(judgement.id);
    // A forbidden annotation leaves its page whatever holds its marks, and its row's own answer
    // says where they are.
    if super::prepare::SUBTYPE_REQUIREMENTS.contains(&judgement.id)
        || super::fenced::BLENDED.contains(&judgement.id)
        || !substitutes.fenced.contains(judgement.id)
        || !(of_the_marks || plan.pictures_at(judgement.id))
    {
        return None;
    }
    // A fault in nothing but a forbidden annotation's marks leaves with them, as their own site
    // answered (ADR 9871).
    let authorised = if of_the_marks {
        plan.authorised_at_any(&super::prepare::SUBTYPE_REQUIREMENTS)
    } else {
        plan.authorised_at(judgement.id)
    };
    // The repairs that keep a page's text stand on every page no photograph took, and the row
    // costs both.
    let mut losses = prepared.losses_beside_photographs(
        judgement.id,
        substitutes.losses_of_pictures(&[judgement.id]),
        authorised,
    );
    // Section 5.1's row is answered by the photographs only for the repairs inside the
    // content they took; a damaged stream elsewhere is still restated at its own loss, or
    // refused by the sentence that says why it cannot be (`doc/adr/3557`).
    if judgement.id == pdf_archive::repairs::BASE_STANDARD {
        match base_standard_losses(prepared) {
            Ok(taken) => losses = losses.and(taken),
            Err(because) => return Some(Decision::Refused(because)),
        }
    }
    // Section 6.1.13's content-stream row is answered by the photographs only where they
    // took every stream no period answers, and the rest are written as reals; where that
    // rewrite could not settle, its sentence stands (A1176, ADR 7293).
    if judgement.id == super::fenced::VALUES
        && let Err(because) = &prepared.integer_reals
    {
        return Some(Decision::Refused(because.clone()));
    }
    Some(if_recorded(
        losing(losses, Rewrite::SubstituteFontProgram, authorised),
        prepared,
    ))
}

/// Whether every place `judgement` failed left the file with a page kept as a picture for a fault of
/// another row, which costs nothing past that picture.
///
/// **A page group a photograph takes off its page needs no default** (ADR 2804): ISO 19005-2
/// section 6.2.10 and ISO 19005-4 section 6.2.10 judge a transparency group's `CS`, and a
/// photographed page is written without its `/Group` (ISO 32000-2 §11.6.6's group attributes
/// describe how the content that went was composited). **A TrueType font a photograph takes out of
/// the file needs no route** (ADR 3193): ISO 19005-2 section 6.2.11.6 and ISO 19005-4 section
/// 6.2.10.6 judge the fonts a file holds, and a font whose every route ran through a photographed
/// page's resources is in no object of the output. **A digit missing in a stream only photographed
/// pages named** leaves no stream for the repair to write into
/// (`super::hexadecimal::Completed::leaving_out`, `doc/adr/2640`), as an inline image there leaves
/// none for its `/I` or its LZW data; and a font no face could be keyed to that only such pages show
/// goes with them.
fn gone_with_a_photograph(judgement: &Judgement, prepared: &Prepared) -> bool {
    let Ok(substitutes) = prepared.substitutes.as_ref() else {
        return false;
    };
    (PAGE_GROUP_ROWS.contains(&judgement.id)
        && only_on_photographed_page_groups(judgement, substitutes))
        || (TRUETYPE_ROUTE_ROWS.contains(&judgement.id)
            && only_on_fonts_photographed_away(judgement, substitutes))
        || prepared.owed.unshown_programs.all_gone(judgement)
        || prepared.only_on_photographed_pages(judgement.id)
        || ([
            super::fonts::EMBEDDED_PROGRAMS,
            super::fonts::DESCENDANT_ROW,
        ]
        .contains(&judgement.id)
            && substitutes.only_on_photographed_pages())
}

/// What the row `id` accepts to lose.
///
/// Two rows are answered by a rewrite another row asked for and answered: an embedded face reaches
/// the descendant row's fonts too, and where the font row failed as well its decision asks for
/// every face's loss; and an annotation taken out for its subtype leaves no appearance to state.
fn accepted_at(input: &pdf_archive::Report, id: &str, plan: &ArchivePlan) -> Authorisations {
    let own = plan.authorised_at(id);
    if id == super::fonts::DESCENDANT_ROW
        && input
            .failures()
            .any(|judgement| judgement.id == super::fonts::EMBEDDED_PROGRAMS)
    {
        own.with(plan.stopped.at(super::fonts::EMBEDDED_PROGRAMS))
    } else if APPEARANCE_ROWS.contains(&id) {
        let removed = super::prepare::SUBTYPE_REQUIREMENTS
            .iter()
            .any(|site| plan.stopped.at(site).contains(Loss::ForbiddenAnnotation));
        if removed {
            own.with(Losses::one(Loss::ForbiddenAnnotation))
        } else {
            own
        }
    } else {
        own
    }
}

/// [`decide`]'s answer before the condition every recorded rewrite carries is put on it.
fn decide_by_the_table(
    input: &pdf_archive::Report,
    judgement: &Judgement,
    (plan, configured): (&ArchivePlan, &dyn Fn(&'static str) -> Option<Decision>),
    prepared: &Prepared,
) -> Decision {
    // The picture of this row's own pages is asked before this table (`kept_as_a_picture`).
    let authorised = accepted_at(input, judgement.id, plan);
    // **An unrecognised intent is written as the one §8.6.5.8 draws** before its page is
    // photographed, the cleaner remedy the owner's answer A1176 asks for first (`doc/adr/3997`).
    let only_photographed = prepared.only_on_photographed_pages(judgement.id);
    if !only_photographed
        && let Some(written) =
            content_stream_fences::intents_written(judgement, authorised, prepared)
    {
        return written;
    }
    if gone_with_a_photograph(judgement, prepared)
        && let Ok(substitutes) = prepared.substitutes.as_ref()
    {
        return losing(
            substitutes.photograph_losses(),
            Rewrite::SubstituteFontProgram,
            plan.authorised_by_photographs(),
        );
    }
    if let Some(answered) = bound_names_answer(judgement, plan, prepared) {
        return answered;
    }
    if WRITER_EMITS.contains(&judgement.id) {
        // **Not unconditionally.** Some of these rules reach inside a content stream — ISO
        // 19005's hexadecimal string rule is stated of the file's syntax and a content stream
        // is syntax — and a content stream crosses this verb byte for byte. So a failure a
        // page names is one the whole-file rewrite does not reach, and saying otherwise would
        // be promising a fix that never arrives.
        if in_a_content_stream(judgement) {
            // **One of the two rows has a value the standard states, and the other does not.**
            // ISO 32000-2 §7.3.4.3 says the missing final digit "shall be assumed to be 0", so
            // writing it down transcribes a decision the standard already took and changes
            // nothing a reader computes; a byte that is neither a digit nor white space has no
            // value in that clause at all, so removing one is this reader's reading, at its loss
            // (ADR 3735). `doc/adr/1176` is the argument and `super::hexadecimal` the rewrite.
            if judgement.id == ODD_HEXADECIMAL_DIGITS {
                return answer_of(
                    Answer::Mechanical(Rewrite::HexadecimalDigitCompleted),
                    authorised,
                    prepared,
                );
            }
            return content_stream_fences::stray_bytes_written(judgement, authorised, prepared)
                .unwrap_or(Decision::Refused(Because::TheFence(SYNTAX_INSIDE_CONTENT)));
        }
        return Decision::Mechanical(Rewrite::WholeFileRewritten);
    }
    if only_the_trailer_is_past_a_limit(judgement) {
        return Decision::Mechanical(Rewrite::WholeFileRewritten);
    }
    if let Some(answered) = drew_nothing_answer(judgement, configured, prepared) {
        return answered;
    }
    if let Some(answered) = integer_reals_answer(judgement, (plan, authorised), prepared) {
        return answered;
    }
    if let Some(answered) = limits_answer(judgement.id, authorised, prepared) {
        return answered;
    }
    // No processor reads the definitions of `All` and `None`, and one for all loses nothing (ADR 10630).
    if judgement.id == super::inks::ROW
        && let Ok(inks) = &prepared.inks
        && !inks.renames()
    {
        return prepared
            .obstacle(Rewrite::InkRenamed)
            .map_or(Decision::Mechanical(Rewrite::InkRenamed), Decision::Refused);
    }
    let Some(remedy) = REMEDIES
        .iter()
        .find(|remedy| remedy.requirement == judgement.id)
    else {
        return Decision::Refused(refusal_by_name(judgement.id));
    };
    if let Answer::AsUnderlying(rules) = remedy.answer {
        return decide_as_underlying(input, rules, (plan, configured), prepared);
    }
    row_answer(judgement.id, remedy.answer, authorised, prepared)
}

/// [`answer_of`] for the row `requirement`, whose own reading of ISO 19005 section 6.2.4.2 is
/// asked first: two readings share the profile alternate route, and each is refused by its own
/// obstacle only (2391-Y18).
fn row_answer(
    requirement: &str,
    answer: Answer,
    authorised: Authorisations,
    prepared: &Prepared,
) -> Decision {
    prepared.profile_alternate_refused(requirement).map_or_else(
        || answer_of(answer, authorised, prepared),
        Decision::Refused,
    )
}

/// Whether a value past one of ISO 19005-2 section 6.1.13's limits stands in a trailer alone.
///
/// The rewrite writes a trailer of its own — ISO 32000-2 §7.5.5's Table 15 entries, with nothing
/// of the source's carried but the objects they name — so such a value is one the output does not
/// hold. The four rows read objects and trailers, and only a trailer is a place with neither an
/// object nor a page. A list cut at its bound says nothing of the places past it.
pub(super) fn only_the_trailer_is_past_a_limit(judgement: &Judgement) -> bool {
    const READ_IN_TRAILERS: [&str; 4] = [
        "implementation-limits/integer-values",
        "implementation-limits/name-lengths",
        "implementation-limits/real-values",
        "implementation-limits/string-lengths",
    ];
    let pdf_archive::report::Outcome::Failed { places, total } = &judgement.outcome else {
        return false;
    };
    READ_IN_TRAILERS.contains(&judgement.id)
        && places.len() == *total
        && places
            .iter()
            .all(|finding| finding.place.object.is_none() && finding.place.page.is_none())
}

/// ISO 19005-2 section 6.1.13's two rows where `super::integer_reals` answers them other than
/// through [`REMEDIES`]: by the photographs, or, for the objects' row, through the reader's log.
fn integer_reals_answer(
    judgement: &Judgement,
    (plan, authorised): (&ArchivePlan, Authorisations),
    prepared: &Prepared,
) -> Option<Decision> {
    // Where every stream stating a value past one of the row's bounds was taken off its page by a
    // photograph, the photograph answers both rows, at the losses it already takes (ADR 3535).
    let restated = prepared.integer_reals.as_ref().ok()?;
    let either_row =
        judgement.id == super::integer_reals::ROW || restated.answers_the_log(judgement);
    if either_row
        && restated.only_on_photographed_pages()
        && let Ok(substitutes) = prepared.substitutes.as_ref()
    {
        return Some(losing(
            substitutes.photograph_losses(),
            Rewrite::SubstituteFontProgram,
            plan.authorised_by_photographs(),
        ));
    }
    // **The objects' row, where the reader's log is all that fails it.** A content stream's
    // integer too wide for 64 bits is logged at the page whose content held it, so the row for the
    // file's objects fails beside the content-stream row. Where every place is that log at a page
    // whose content this rewrite answers, the same rewrite answers both, and the output holds no
    // such integer for either (ADR 3533). The content-stream row itself is [`REMEDIES`]'.
    restated.answers_the_log(judgement).then(|| {
        answer_of(
            Answer::Mechanical(Rewrite::IntegerWrittenAsReal),
            authorised,
            prepared,
        )
    })
}

/// The rows `super::limits` answers, each at the losses of this document's own values (ADR 10628).
///
/// The row for a content stream's values is among them where one of its streams holds more than integers
/// a period answers.
fn limits_answer(row: &str, authorised: Authorisations, prepared: &Prepared) -> Option<Decision> {
    use super::limits;
    let rewrite = Rewrite::WithinTheLimits;
    let losses = if limits::ROWS.contains(&row) {
        match &prepared.limits {
            Ok(limits) => limits.losses(row),
            Err(because) => return Some(Decision::Refused(because.clone())),
        }
    } else if row == super::integer_reals::ROW {
        let written = prepared.integer_reals.as_ref().ok()?.counted();
        if !written.past_the_periods() {
            return None;
        }
        let mut losses = Losses::default();
        if written.names > 0
            && let Ok(limits) = &prepared.limits
        {
            losses = losses.and(limits.name_losses());
        }
        if written.clamped > 0 {
            losses = losses.with(Loss::NumberClamped);
        }
        losses
    } else {
        return None;
    };
    Some(if let Some(because) = prepared.obstacle(rewrite) {
        Decision::Refused(because)
    } else if losses.is_empty() {
        Decision::Mechanical(rewrite)
    } else {
        losing(losses, rewrite, authorised)
    })
}

/// A compound requirement's decision, taken from the rules it names.
///
/// The answer is the **most constraining** of theirs, in the order a conversion is constrained: a
/// refusal stops the file, then an unauthorised loss, then one the caller authorised, then a
/// statement, then a rewrite that loses nothing. So a widget failing two rules, one of which this
/// converter refuses, is refused — which is what the conversion is going to do anyway, said in
/// the row a reader is looking at.
///
/// A rule the document did not fail contributes nothing, and where **none** of them failed the
/// compound is refused: its predicate found something at a population the rules did not reach,
/// and [`NOTHING_UNDERLYING_FAILED`] is what that is.
///
/// **A rule the operator answered is answered by that answer here too** (ADR 2850). ISO 19005-2
/// section 6.4.3 and ISO 19005-4 section 6.5.1 ask the annotation rules again of a signature
/// field's widget, and the widget is one of the annotations those rules' own rows rewrite: a
/// `preserve` at `annotations/flags-entry-present` gives it the Print flag with every other
/// annotation stating no `/F`. The table's default for the rule would refuse, for a loss the
/// operator has answered, a widget the conversion is rewriting under that same answer.
fn decide_as_underlying(
    input: &pdf_archive::Report,
    rules: &[&str],
    (plan, configured): (&ArchivePlan, &dyn Fn(&'static str) -> Option<Decision>),
    prepared: &Prepared,
) -> Decision {
    let mut best: Option<Decision> = None;
    for judgement in input.failures() {
        if !rules.contains(&judgement.id) {
            continue;
        }
        let Some(remedy) = REMEDIES
            .iter()
            .find(|remedy| remedy.requirement == judgement.id)
        else {
            return Decision::Refused(refusal_by_name(judgement.id));
        };
        // A compound naming a compound would need an order this table does not have; the rows
        // `Answer::AsUnderlying` names are ordinary ones, and one that were not is passed over
        // rather than followed.
        if matches!(remedy.answer, Answer::AsUnderlying(_)) {
            continue;
        }
        let decision = configured(judgement.id).unwrap_or_else(|| {
            let authorised = accepted_at(input, judgement.id, plan);
            answer_of(remedy.answer, authorised, prepared)
        });
        if best
            .as_ref()
            .is_none_or(|held| constraint(&decision) > constraint(held))
        {
            best = Some(decision);
        }
    }
    best.unwrap_or(Decision::Refused(Because::NotBuiltYet(
        NOTHING_UNDERLYING_FAILED,
    )))
}

/// How much one decision constrains the conversion, for [`decide_as_underlying`]'s ordering.
const fn constraint(decision: &Decision) -> u8 {
    match decision {
        Decision::Mechanical(_) => 0,
        Decision::Stated { .. } => 1,
        // Above a statement and below a loss: a configured remedy leaves the file conforming and
        // loses nothing, and all the same it is the one class where a person had to say yes.
        Decision::Configured { .. } => 2,
        Decision::Authorised { .. } => 3,
        Decision::Unauthorised { .. } => 4,
        Decision::Refused(_) => 5,
    }
}

/// One row's answer, once the caller's authorisations and the document's preparations are known.
/// A `Stated` row whose cost the preparation found to be a fact about the file: the statement
/// where the rewrite moves nothing, the row's loss where it does, and the preparation's own refusal
/// where it could not tell.
///
/// `rewrite` is one of the two rows [`answer_of`] sends here:
///
/// - ISO 19005-2 section 6.2.4.2's overprint mode: a state governing only `ICCBased` marks changes
///   nothing ISO 32000-2 §8.6.7 defines, and one governing a `DeviceCMYK` mark changes what a
///   press composites (`doc/adr/1978`).
/// - ISO 19005-2 section 6.2.5's transfer functions: removing `/TR /Identity` moves nothing on
///   this reader's device and is a statement, and removing any other function moves the colours
///   it adjusted (`doc/adr/1964`).
fn stated_where_free(
    rewrite: Rewrite,
    reinterprets: &'static str,
    authorised: Authorisations,
    prepared: &Prepared,
) -> Decision {
    let (free, loss) = if rewrite == Rewrite::OverprintModeRestated {
        (
            prepared
                .owed
                .overprint_modes
                .as_ref()
                .map(super::overprint::OverprintModes::costs_nothing),
            Answer::Loses(Loss::OverprintMode, Rewrite::OverprintModeZeroed),
        )
    } else {
        (
            prepared
                .owed
                .transfers
                .as_ref()
                .map(super::transfer::TransferFunctions::costs_nothing),
            Answer::Loses(Loss::TransferFunction, Rewrite::TransferFunctionRemoved),
        )
    };
    match free {
        Err(because) => Decision::Refused(because.clone()),
        Ok(true) => Decision::Stated {
            rewrite,
            reinterprets,
        },
        Ok(false) => answer_of(loss, authorised, prepared),
    }
}

/// The appearance rows' answer, which three facts about the prepared appearances route
/// (`doc/adr/1105`, `doc/adr/2858`): see [`answer_of`]'s arm.
fn appearance_answer(
    reinterprets: &'static str,
    authorised: Authorisations,
    prepared: &Prepared,
) -> Decision {
    match &prepared.appearances {
        Ok(appearances) if appearances.at.is_empty() && appearances.removed > 0 => answer_of(
            Answer::Loses(
                Loss::ForbiddenAnnotation,
                Rewrite::ForbiddenAnnotationRemoved,
            ),
            authorised,
            prepared,
        ),
        // Three appearances are not ones the clauses state, and each is its own loss, as
        // `CONDITIONAL` says: a toggle written with no mark of its state, whose producer never wrote
        // one (ADR 3340); a text set in ADR 0112's stand-in, which is the window's drawing
        // (`doc/adr/2858`); and an annotation nothing says a mark for, written drawing none (ADR
        // 11579).
        Ok(appearances)
            if !appearances.blank_toggles.is_empty()
                || appearances
                    .constructed
                    .iter()
                    .any(|written| written.stood_in.is_some() || written.undrawn.is_some()) =>
        {
            let taken = |loss: Loss, is: bool| is.then_some(loss);
            let any =
                |of: fn(&super::WrittenAppearance) -> bool| appearances.constructed.iter().any(of);
            let losses = [
                taken(
                    Loss::FieldAppearances,
                    !appearances.blank_toggles.is_empty(),
                ),
                taken(Loss::StandInFace, any(|written| written.stood_in.is_some())),
                taken(
                    Loss::UndrawnAnnotation,
                    any(|written| written.undrawn.is_some()),
                ),
            ]
            .into_iter()
            .flatten()
            .fold(Losses::default(), Losses::with);
            losing(losses, Rewrite::AppearanceDictionary, authorised)
        }
        _ => prepared.obstacle(Rewrite::AppearanceDictionary).map_or(
            Decision::Stated {
                rewrite: Rewrite::AppearanceDictionary,
                reinterprets,
            },
            Decision::Refused,
        ),
    }
}

/// The collapse's answer: a statement where every collapse selects a producer's stream, the loss
/// `field-appearances` where a button's states named none and are written drawing nothing
/// (ADR 3461), and the loss `unselected-appearance` where an appearance dictionary selected no
/// stream and is written showing the nothing the window draws (ADR 7093).
fn appearance_state_answer(
    reinterprets: &'static str,
    authorised: Authorisations,
    prepared: &Prepared,
) -> Decision {
    match (
        &prepared.owed.appearance_states,
        prepared.obstacle(Rewrite::NormalAppearanceFromState),
    ) {
        (_, Some(because)) => Decision::Refused(because),
        (Ok(states), None) if !states.blank.is_empty() || !states.unselected.is_empty() => {
            let mut losses = Losses::default();
            if !states.blank.is_empty() {
                losses = losses.with(Loss::FieldAppearances);
            }
            if !states.unselected.is_empty() {
                losses = losses.with(Loss::UnselectedAppearance);
            }
            losing(losses, Rewrite::NormalAppearanceFromState, authorised)
        }
        (_, None) => Decision::Stated {
            rewrite: Rewrite::NormalAppearanceFromState,
            reinterprets,
        },
    }
}

/// Section 6.3.3's appearance-dictionary row where some of the dictionaries it names belong to an
/// annotation whose normal appearance selects nothing (ADR 7093).
///
/// Those dictionaries are written `<< /N s >>` whole by the collapse, so their `/D` and `/R` go
/// at the loss `unselected-appearance` and the reduction never reaches them; the loss
/// `appearance-states` is the reduction's own, where it reduces a dictionary and what it removes
/// is not the normal appearance written again (ADR 6103).
fn extra_states_beside_nothing(authorised: Authorisations, prepared: &Prepared) -> Decision {
    let rewrite = Rewrite::ExtraAppearanceStatesRemoved;
    if let Some(because) = prepared.obstacle(rewrite) {
        return Decision::Refused(because);
    }
    let mut losses = Losses::one(Loss::UnselectedAppearance);
    if prepared
        .extra_appearance_states
        .as_ref()
        .is_ok_and(|states| !states.at.is_empty() && !states.only_the_normal_again)
    {
        losses = losses.with(Loss::AppearanceStates);
    }
    losing(losses, rewrite, authorised)
}

/// A rewrite that loses `losses`: authorised where every one of them was, and the question a
/// person has to answer otherwise.
pub(super) fn losing(losses: Losses, rewrite: Rewrite, authorised: Authorisations) -> Decision {
    if authorised.grants_all(losses) {
        Decision::Authorised { losses, rewrite }
    } else {
        Decision::Unauthorised { losses, rewrite }
    }
}

/// [`losing`], where the document can take the rewrite.
fn losing_together(
    losses: Losses,
    rewrite: Rewrite,
    authorised: Authorisations,
    prepared: &Prepared,
) -> Decision {
    prepared.obstacle(rewrite).map_or_else(
        || losing(losses, rewrite, authorised),
        |because| Decision::Refused(because.clone()),
    )
}

/// The blend-mode rows' answer where a `/BM` is a bare name the standard does not define: the
/// `Normal` this reader draws it as, at the loss `content-as-drawn`, as `CONDITIONAL` says
/// (`doc/adr/3643`).
const BARE_BLEND_MODE_AS_DRAWN: Answer =
    Answer::Loses(Loss::ContentAsDrawn, Rewrite::BlendModeNormal);

/// Whether ISO 19005-2 and ISO 19005-4 section 6.3.2's flags row is a mechanical rewrite in this
/// document: every annotation stating no `/F` marks nothing on any page — a `Link` with no `/AP`
/// whose border ISO 32000-2 Table 166 or Table 168 makes a width of 0, or whose `/C` is the empty
/// array (ADR 4853) — and the document can take [`Rewrite::AnnotationFlags`].
///
/// Table 167's `Print` is a statement about paper, and on such an annotation it prints nothing, so
/// writing it changes nothing a reader shows or prints and `doc/questions/A448`'s loss to
/// authorise costs nothing here; `doc/questions/A2079` lets the case decide itself, and keeps the
/// loss asked wherever one annotation may mark (ADR 5013). The same answer comes before a
/// configured one (`super::decided_by_the_file`): a profile answers refusals, and this is none.
pub(super) fn print_marks_nothing(prepared: &Prepared) -> bool {
    prepared.flagless_annotations == FlaglessAnnotations::MarkNothing
        && prepared.obstacle(Rewrite::AnnotationFlags).is_none()
}

/// Whether the same row is a mechanical rewrite because the flag it writes is ignored: at a part 4
/// target every annotation stating no `/F` states no appearance dictionary either, and ISO 32000-2
/// Table 167 says of the `Print` flag that "If the annotation does not contain any appearance
/// streams this flag shall be ignored". Writing it then changes nothing the base standard says
/// about the printed page, and `doc/questions/A2235` lets the case decide itself; at part 2 the
/// base standard's Table 165 has no such sentence and `doc/questions/A448`'s loss stays asked
/// (ADR 6198). It comes before a configured answer for [`print_marks_nothing`]'s reason.
pub(super) fn print_ignored(prepared: &Prepared) -> bool {
    prepared.flagless_annotations == FlaglessAnnotations::PrintIgnored
        && prepared.obstacle(Rewrite::AnnotationFlags).is_none()
}

#[expect(
    clippy::too_many_lines,
    reason = "one arm per row whose answer the preparation decides, each a guard and a call; \
              splitting the match would scatter the one place a row's answer is read off the file"
)]
fn answer_of(answer: Answer, authorised: Authorisations, prepared: &Prepared) -> Decision {
    match answer {
        // ISO 19005-2 section 6.1.13's page-boundary limit, whose answer the table cannot take:
        // §14.11.2.1 has already made an over-sized box its intersection with the media box, so
        // where that intersection is what the entry's own default would give, removing the entry
        // changes nothing a reader computes — and where it is not, a reader clips or trims a
        // different region and the caller has to authorise that. Which of the two it is is a
        // fact about the file, so the preparation decides it and this routes on the answer
        // (`doc/adr/1210`).
        Answer::Mechanical(Rewrite::PageBoundaryRemoved) => match &prepared.boundaries {
            Err(because) => Decision::Refused(because.clone()),
            Ok(removals) if removals.costs_nothing() => {
                Decision::Mechanical(Rewrite::PageBoundaryRemoved)
            }
            Ok(_) => answer_of(
                Answer::Loses(Loss::PageBoundary, Rewrite::PageBoundaryRemoved),
                authorised,
                prepared,
            ),
        },
        // ISO 19005-2 section 6.2.11.7.2: a map of the characters the file states loses nothing,
        // and one that holds U+FFFD for a code nothing is stated for loses that code's character;
        // which of the two a document's fonts take is what the derivation found (`doc/adr/10021`). A
        // character this reader counted on to is a loss of its own (`doc/adr/10626`).
        Answer::Mechanical(Rewrite::ToUnicode) => match &prepared.to_unicode {
            Err(because) => Decision::Refused(because.clone()),
            Ok(maps) if maps.unknown.is_empty() => Decision::Mechanical(Rewrite::ToUnicode),
            Ok(maps) => losing_together(
                losses_of(maps.unknown.values()),
                Rewrite::ToUnicode,
                authorised,
                prepared,
            ),
        },
        // ISO 19005-2 section 6.2.11.6, ISO 19005-4 section 6.2.10.6: the encoding costs a character
        // where it names a code this reader counted on to one for, and the preparation gave the font
        // another route where one keeps the character (ADR 10302).
        Answer::Mechanical(Rewrite::StandardTrueTypeEncoding)
            if prepared
                .owed
                .standard_encodings
                .as_ref()
                .is_ok_and(|encodings| !encodings.unknown.is_empty()) =>
        {
            let encodings = prepared.owed.standard_encodings.as_ref();
            losing_together(
                encodings.map_or_else(
                    |_| Losses::default(),
                    |given| losses_of(given.unknown.values()),
                ),
                Rewrite::StandardTrueTypeEncoding,
                authorised,
                prepared,
            )
        }
        // ISO 19005-2 section 6.2.11.4.1, ISO 19005-4 section 6.2.10.4.1: so does the encoding of the
        // `Type1` font a `TrueType` one over a CFF program is written as (ADR 10514).
        Answer::Mechanical(Rewrite::FontProgramRefiled)
            if prepared
                .owed
                .font_files
                .as_ref()
                .is_ok_and(|refiled| !refiled.unknown.is_empty()) =>
        {
            let refiled = prepared.owed.font_files.as_ref();
            losing_together(
                refiled.map_or_else(
                    |_| Losses::default(),
                    |refiled| losses_of(refiled.unknown.values()),
                ),
                Rewrite::FontProgramRefiled,
                authorised,
                prepared,
            )
        }
        // ISO 19005-2 section 6.6.2.3.3: a misspelled field is respelled, and a field the file
        // states nowhere costs the container and the properties it described, which the
        // preparation found per packet — so the row is the loss's where it did, as `CONDITIONAL`
        // says (`super::extension_container`).
        // ISO 19005-2 section 6.2.8.1, ISO 19005-4 section 6.2.7.1: removing `/Alternates` loses
        // nothing drawn where the base image is what this viewer drew, and where it drew an
        // alternate on screen and on paper alike that alternate takes the base's place, which the
        // decision says (`doc/adr/4143`); where screen and paper differ the window's rendition is
        // written and the printed one is the loss `printed-rendition`, as `CONDITIONAL` says
        // (`doc/adr/4187`). An `/OPI` beside it is the loss a form's is (ADR 9858).
        Answer::Mechanical(Rewrite::ImageAlternatesAndOpi) => match &prepared.shown_alternates {
            Err(because) => Decision::Refused(because.clone()),
            Ok(shown) if !shown.losses().is_empty() => {
                losing(shown.losses(), Rewrite::ImageAlternatesAndOpi, authorised)
            }
            Ok(shown) if shown.at.is_empty() => {
                Decision::Mechanical(Rewrite::ImageAlternatesAndOpi)
            }
            Ok(_) => Decision::Stated {
                rewrite: Rewrite::ImageAlternatesAndOpi,
                reinterprets: super::shown_alternates::ALTERNATE_IN_ITS_PLACE,
            },
        },
        Answer::Mechanical(Rewrite::ExtensionSchemaSpellings) if discards_a_container(prepared) => {
            answer_of(CONTAINER_DISCARDED, authorised, prepared)
        }
        // ISO 19005-2 section 6.6.2.1, ISO 19005-4 section 6.7.2.1: where the one fault of every
        // packet the rows failed at is a NUL as its header's `begin` value, each is carried with
        // U+FEFF there rather than replaced, which loses nothing, so no loss is asked (ADR 6429).
        Answer::Loses(Loss::MetadataPacket, Rewrite::FreshMetadataPacket)
            if prepared.begins_respelled() =>
        {
            answer_of(
                Answer::Mechanical(Rewrite::PacketHeaderBeginRespelled),
                authorised,
                prepared,
            )
        }
        // A rewrite is an answer only where the document can take it, and the reason it cannot
        // is the reason the requirement is refused with — never this converter's own paraphrase
        // of it. `Prepared::obstacle` is where that question is asked, once.
        Answer::Mechanical(Rewrite::RunWrittenAsDrawn) => {
            content_stream_fences::run_written_as_drawn(authorised, prepared)
        }
        // A `/Subtype` that is no media type names nothing a reader can use, so the value for a type
        // not known is written over it at the loss of the producer's own name (ADR 11589).
        Answer::Mechanical(Rewrite::AssociatedFileMediaType) if prepared.media_type_replaced() => {
            answer_of(
                Answer::Loses(Loss::DamagedDataAsDecoded, Rewrite::AssociatedFileMediaType),
                authorised,
                prepared,
            )
        }
        // A bare `/BM` name is restated as the `Normal` this reader draws (ADR 3643).
        Answer::Stated(_, Rewrite::BlendModeNormal, _) if prepared.bare_blend_modes() => {
            answer_of(BARE_BLEND_MODE_AS_DRAWN, authorised, prepared)
        }
        // A colour space, pattern or shading name nothing defines is written as what this reader
        // draws for it (ADR 8733, ADR 8773).
        Answer::Mechanical(Rewrite::EmptyResourceDefined) if prepared.defined_as_drawn() => {
            answer_of(
                Answer::Loses(Loss::ContentAsDrawn, Rewrite::EmptyResourceDefined),
                authorised,
                prepared,
            )
        }
        // A space that names no stream has no Table 65 alternate, so what is written is another
        // thing and is said in its own words (ADR 11649).
        Answer::Stated(family, rewrite @ Rewrite::ProfileAlternateWritten, reinterprets)
            if prepared.spaces_without_a_stream()
                && reinterprets != colour_and_graphics::SPACE_WITHOUT_A_STREAM =>
        {
            answer_of(
                Answer::Stated(family, rewrite, colour_and_graphics::SPACE_WITHOUT_A_STREAM),
                authorised,
                prepared,
            )
        }
        // A font outside §9.6.2.2's fourteen that stated no `/Widths` is given this viewer's
        // layout, the loss `layout-from-this-viewer`, as `CONDITIONAL` says (ADR 2898).
        Answer::Stated(_, Rewrite::FontWidthsStated, _) if prepared.widths_from_this_viewer() => {
            answer_of(
                Answer::Loses(Loss::LayoutFromThisViewer, Rewrite::FontWidthsStated),
                authorised,
                prepared,
            )
        }
        // A filter name that is no abbreviation is the loss `undecodable-stream` (`doc/adr/2689`).
        Answer::Stated(_, Rewrite::FilterNamesSpelledOut, _)
            if prepared.undecodable().is_some() =>
        {
            answer_of(files_and_structure::WRITTEN_ABSENT, authorised, prepared)
        }
        // An embedded Type 1 program whose three-stem hints break section 6.4's restrictions is
        // written with the zones they declare, which drops the counter control they asked for, at
        // the loss `counter-control-hint` (ADR 7445); one whose `BlueScale` is past section 5.6's
        // restriction is written with one within it, which this reader draws as it drew, at the
        // loss `content-as-drawn` (ADR 8805); every other restatement loses nothing.
        Answer::Mechanical(Rewrite::Type1FontFormatFollowed) => {
            let (mut losses, mut removes) = (Losses::default(), false);
            if let Ok(followed) = &prepared.owed.type1_format {
                if followed.drops_counter_control() {
                    losses = losses.with(Loss::CounterControlHint);
                }
                if followed.restates_blue_scale() {
                    losses = losses.with(Loss::ContentAsDrawn);
                }
                removes = followed.removes_an_unshown_program;
            }
            let rewrite = Rewrite::Type1FontFormatFollowed;
            format_followed(rewrite, losses, removes, prepared, authorised)
        }
        // An embedded TrueType program's format 6 subtable stating entries it does not hold is
        // written with the entries held where no reader consults it, at the loss
        // `unheld-cmap-entries` (ADR 8333); every other restatement loses nothing.
        Answer::Mechanical(Rewrite::SfntFontFormatFollowed) => {
            let (mut losses, mut removes) = (Losses::default(), false);
            if let Ok(followed) = &prepared.owed.sfnt_format {
                if followed.leaves_cmap_entries_unheld() {
                    losses = losses.with(Loss::UnheldCmapEntries);
                }
                removes = followed.removes_an_unshown_program;
            }
            let rewrite = Rewrite::SfntFontFormatFollowed;
            format_followed(rewrite, losses, removes, prepared, authorised)
        }
        // An embedded CFF program restated in its format's layout loses nothing.
        Answer::Mechanical(Rewrite::CompactFontLayoutFollowed) => {
            let removes = prepared
                .owed
                .compact_layout
                .as_ref()
                .is_ok_and(|followed| followed.removes_an_unshown_program);
            let rewrite = Rewrite::CompactFontLayoutFollowed;
            format_followed(rewrite, Losses::default(), removes, prepared, authorised)
        }
        // A page's destination profile no restatement answers is replaced, and the colours drawn
        // through it with it (ADR 10510).
        Answer::Mechanical(rewrite @ Rewrite::PageSharedDestinationProfile)
            if prepared
                .owed
                .page_profiles
                .as_ref()
                .is_ok_and(|profiles| !profiles.losses().is_empty()) =>
        {
            losing(
                Losses::one(Loss::DestinationProfileReplaced),
                rewrite,
                authorised,
            )
        }
        Answer::Mechanical(rewrite) => prepared
            .obstacle(rewrite)
            .map_or(Decision::Mechanical(rewrite), Decision::Refused),
        Answer::CmykUnderPartTwo => cmyk_answer_under_part_two(prepared, authorised),
        Answer::CmykUnderPartFour => cmyk_answer_under_part_four(prepared, authorised),
        Answer::RgbUnderPartTwoOrFour(family) => rgb_answer(family, authorised, prepared),
        Answer::GreyUnderAnyIntent => {
            if prepared.default_gray.is_ok() {
                return Decision::Stated {
                    rewrite: Rewrite::DefaultGray,
                    reinterprets: super::default_gray::REINTERPRETS,
                };
            }
            // Where none was built beside an intent that moves a grey this document draws, the
            // grey the window showed is gone from the page, which is the loss
            // `grey-as-the-press-black` (`doc/adr/4146`).
            match &prepared.intent {
                Ok(intent)
                    if super::default_gray::beside(intent)
                        && super::default_gray::moves_grey(&prepared.default_gray) =>
                {
                    losing(
                        Losses::one(Loss::GreyAsThePressBlack),
                        Rewrite::OutputIntent,
                        authorised,
                    )
                }
                _ => answer_of(
                    Answer::Stated(
                        None,
                        Rewrite::OutputIntent,
                        colour_and_graphics::OUTPUT_INTENT_REINTERPRETS,
                    ),
                    authorised,
                    prepared,
                ),
            }
        }
        Answer::Stated(family, Rewrite::OutputIntent, reinterprets) => match &prepared.intent {
            Err(because) => Decision::Refused(because.clone()),
            // ISO 19005 section 6.2.4.3 licenses a device colour space through a destination
            // profile **of its own family**, so a row naming one is answered by this intent only
            // where the profile in hand is that family's. A row naming none is answered by any
            // PDF/A output intent, and a row whose family is the *document's* rather than the
            // requirement's names none — the output's own verdict is what settles those.
            Ok(intent) if family.is_none_or(|wanted| wanted == intent.family) => Decision::Stated {
                rewrite: Rewrite::OutputIntent,
                reinterprets: colour_and_graphics::output_intent_sentence(intent, reinterprets),
            },
            Ok(_) => Decision::Refused(Because::NotBuiltYet(WRONG_FAMILY)),
        },
        // ISO 19005-2 section 6.3.3 and ISO 19005-4 section 6.3.3 ask an appearance dictionary of
        // every annotation a *conforming file* holds, and section 6.3.1 forbids some subtypes
        // outright — so where every place this row failed at is an annotation the removal takes
        // off the page, what answers the row is the removal and not a construction. The decision
        // is therefore the removal's, with the removal's loss and the removal's authorisation:
        // nothing is constructed, nothing is `Stated`, and a caller who authorised nothing is
        // refused here exactly as they are at the section 6.3.1 row itself (ADR 1105).
        Answer::Stated(_, Rewrite::AppearanceDictionary, reinterprets) => {
            appearance_answer(reinterprets, authorised, prepared)
        }
        // The two `Stated` rows whose cost is a fact about the file: `stated_where_free` says
        // which (`doc/adr/1964`, `doc/adr/1978`).
        Answer::Stated(
            _,
            rewrite @ (Rewrite::OverprintModeRestated | Rewrite::IdentityTransferFunctionRemoved),
            reinterprets,
        ) => stated_where_free(rewrite, reinterprets, authorised, prepared),
        // §12.7.3's Table 224 read as the two answers it admits (`doc/adr/1257`): the flag with
        // the appearances built is a statement, and the flag on its own is a loss. Which of the
        // two this conversion is taking is the operator's `construct`, which the preparation has
        // already read — an empty construction beside a flag that still has to go.
        Answer::Stated(_, Rewrite::NeedAppearancesCleared, reinterprets) => {
            if prepared.constructs_field_appearances {
                prepared.obstacle(Rewrite::NeedAppearancesCleared).map_or(
                    Decision::Stated {
                        rewrite: Rewrite::NeedAppearancesCleared,
                        reinterprets,
                    },
                    Decision::Refused,
                )
            } else {
                answer_of(
                    Answer::Loses(Loss::FieldAppearances, Rewrite::NeedAppearancesCleared),
                    authorised,
                    prepared,
                )
            }
        }
        // An absent `/CIDToGIDMap` written `Identity` restates ISO 32000-1's default where that
        // edition describes the file, and is this reader's reading of the silence where ISO
        // 32000-2 does, at the loss `cid-to-gid-map-as-read` (ADRs 2246, 7157). A name other than
        // `Identity` is answered by the substitution writing the nothing the window drew, at the
        // loss `refused-map-as-drawn` (ADR 7382).
        Answer::Stated(_, Rewrite::CidToGidIdentity, reinterprets) => {
            match (
                &prepared.owed.cid_to_gid,
                prepared.obstacle(Rewrite::CidToGidIdentity),
            ) {
                (_, Some(because)) => Decision::Refused(because),
                (Ok(sites), None) if !sites.losses().is_empty() => {
                    losing(sites.losses(), Rewrite::CidToGidIdentity, authorised)
                }
                (_, None) => Decision::Stated {
                    rewrite: Rewrite::CidToGidIdentity,
                    reinterprets,
                },
            }
        }
        // A button whose states name no stream is written drawing nothing in each of them: the
        // window drew nothing for it, and what another reader might have built for it is
        // `field-appearances`' own sentence, as a toggle with no `/AP` is (ADR 3461, ADR 3340).
        Answer::Stated(_, Rewrite::NormalAppearanceFromState, reinterprets) => {
            appearance_state_answer(reinterprets, authorised, prepared)
        }
        // A face embedded for a font this viewer draws from one of the machine's: the same rewrite,
        // and the shapes it changes are a loss the operator authorises (`doc/adr/2162`).
        Answer::Stated(_, Rewrite::SubstituteFontProgram, reinterprets) => {
            embedded_faces(reinterprets, authorised, prepared)
        }
        // A destination profile this reader draws through is moved to the default colour space, or
        // replaced at a loss; a header row failed by the same profile is answered with it, since the
        // profile leaves the intent (`doc/questions/A2659`, ADR 9816).
        Answer::Stated(
            _,
            Rewrite::DestinationProfileReplaced | Rewrite::DestinationProfileRestated,
            _,
        ) if rejected_destination(prepared).is_some() => {
            destination_drawn_through(prepared, authorised)
        }
        // Every other `Stated` row is decided by the requirement and the standard, and then by
        // whether *this* document can take the rewrite — an appearance whose subtype clause
        // states no artwork is the standing case, and the reason is the preparation's own.
        Answer::Stated(_, rewrite, reinterprets) => prepared.obstacle(rewrite).map_or(
            Decision::Stated {
                rewrite,
                reinterprets,
            },
            Decision::Refused,
        ),
        // ISO 19005-2 and ISO 19005-4 section 5.1 over the reader's log of repairs: where every
        // repair is one the whole-file rewrite leaves behind, the row loses nothing, as
        // `CONDITIONAL` says; a damaged stream restated is the loss, and a repair no rewrite
        // undoes is the refusal `Prepared::obstacle` names (`super::base_standard`, ADR 3521).
        Answer::Loses(_, Rewrite::DamagedDataAsDecoded)
            if prepared
                .base_standard
                .as_ref()
                .is_ok_and(super::base_standard::Answered::answers_alone) =>
        {
            base_standard_answered(prepared, authorised)
        }
        // A loss the document cannot take is refused rather than offered: telling a user that
        // `--authorise` would allow something this file cannot have is worse than saying why.
        // ISO 19005-2 and ISO 19005-4 section 6.3.2's Print bit, written where every annotation
        // given it marks nothing on any page: it then prints nothing, so A448's loss costs nothing
        // here and the rewrite decides itself (`doc/questions/A2079`, ADR 5013).
        Answer::Loses(Loss::AnnotationPrinting, Rewrite::AnnotationFlags)
            if print_marks_nothing(prepared) || print_ignored(prepared) =>
        {
            Decision::Mechanical(Rewrite::AnnotationFlags)
        }
        // A rollover or down appearance beside a normal appearance that selects nothing goes with
        // the empty normal appearance written in its place, at that rewrite's loss (ADR 7093).
        Answer::Loses(Loss::AppearanceStates, Rewrite::ExtraAppearanceStatesRemoved)
            if prepared
                .extra_appearance_states
                .as_ref()
                .is_ok_and(|states| !states.unselected.is_empty()) =>
        {
            extra_states_beside_nothing(authorised, prepared)
        }
        Answer::Loses(loss, rewrite) => match prepared.obstacle(rewrite) {
            Some(because) => Decision::Refused(because),
            None => losing(Losses::one(loss), rewrite, authorised),
        },
        // Resolved by `decide` before this function is reached, so that the routing is one place
        // rather than two. A row reaching here is one `decide_as_underlying` passed over.
        Answer::AsUnderlying(_) => Decision::Refused(Because::NotBuiltYet(NOT_BUILT_YET)),
        Answer::OrStated(inner, rewrite, reinterprets) => {
            narrower_or_stated(*inner, (rewrite, reinterprets), authorised, prepared)
        }
    }
}

/// The producer's destination profile the archive's intent stops naming.
fn rejected_destination(prepared: &Prepared) -> Option<&super::rejected_destination::Rejected> {
    prepared
        .replaced_destination
        .as_ref()
        .ok()
        .and_then(|replaced| replaced.rejected.as_ref())
}

/// The answer to a destination profile neither part admits: its place taken by a profile the
/// part admits, at no loss where every colour is still drawn as it was and at
/// `destination-profile-replaced` where one is not. The profile is named in the file's history and
/// filed where the target holds it (ADR 9816).
fn destination_drawn_through(prepared: &Prepared, authorised: Authorisations) -> Decision {
    let rewrite = Rewrite::DestinationProfileReplaced;
    if let Some(because) = prepared.obstacle(rewrite) {
        return Decision::Refused(because);
    }
    let Some(rejected) = rejected_destination(prepared) else {
        return Decision::Refused(Because::NotBuiltYet(NOT_BUILT_YET));
    };
    if rejected.filed
        && let Err(because) = &prepared.attached
    {
        return Decision::Refused(because.clone());
    }
    let losses = rejected.losses();
    if !losses.is_empty() {
        return losing(losses, rewrite, authorised);
    }
    Decision::Stated {
        rewrite,
        reinterprets: rejected.reinterprets(),
    }
}

/// The answer to a requirement that holds an embedded program to its format: the programs restated
/// at what the restatement `losses`, and, where the requirement `removes` a damaged program no page
/// shows text with, at the loss `unshown-damaged-program` beside them (`doc/questions/A2637`, ADR
/// 9815).
fn format_followed(
    rewrite: Rewrite,
    losses: Losses,
    removes: bool,
    prepared: &Prepared,
    authorised: Authorisations,
) -> Decision {
    if let Some(because) = prepared.obstacle(rewrite) {
        return Decision::Refused(because);
    }
    if !removes {
        return if losses.is_empty() {
            Decision::Mechanical(rewrite)
        } else {
            losing(losses, rewrite, authorised)
        };
    }
    prepared
        .obstacle(Rewrite::UnshownProgramRemoved)
        .map_or_else(
            || {
                losing(
                    losses.with(Loss::UnshownDamagedProgram),
                    rewrite,
                    authorised,
                )
            },
            Decision::Refused,
        )
}

/// Section 5.1's answer where its rewrites alone answer it: nothing lost where every repair is one
/// the whole-file rewrite leaves behind, and otherwise what the answer cost — `content-as-drawn`
/// for an operator written out where the page draws the same (`doc/adr/3558`), beside
/// `damaged-data-as-decoded` for a damaged stream restated and `unshown-damaged-program` for a
/// damaged font program no page shows text with (ADR 9815).
fn base_standard_answered(prepared: &Prepared, authorised: Authorisations) -> Decision {
    let losses = match base_standard_losses(prepared) {
        Ok(losses) if losses.is_empty() => {
            let integers = prepared
                .base_standard
                .as_ref()
                .is_ok_and(|answered| answered.integers_written_out);
            return Decision::Mechanical(if integers {
                Rewrite::IntegerWrittenAsReal
            } else {
                Rewrite::WholeFileRewritten
            });
        }
        Ok(losses) => losses,
        Err(because) => return Decision::Refused(because),
    };
    // The rewrite the row is named by; each of the losses asks for its own beside it.
    let rewrite = if losses.contains(Loss::ContentAsDrawn) {
        Rewrite::RunWrittenAsDrawn
    } else if losses.contains(Loss::DamagedDataAsDecoded) {
        Rewrite::DamagedDataAsDecoded
    } else {
        Rewrite::UnshownProgramRemoved
    };
    losing(losses, rewrite, authorised)
}

/// What section 5.1's rewrites cost, or why they cannot answer it.
fn base_standard_losses(prepared: &Prepared) -> Result<Losses, Because> {
    match &prepared.base_standard {
        Ok(answered) => prepared
            .obstacle(Rewrite::UnshownProgramRemoved)
            .filter(|_| answered.unshown_program_removed)
            .map_or_else(|| Ok(answered.losses()), Err),
        Err(because) => Err(because.clone()),
    }
}

/// [`Answer::OrStated`]: the narrower rewrite where the document can take it, the stated one
/// where it cannot and the stated one's proof holds.
///
/// Where neither can be proved, the refusal that stands is the narrower rewrite's own, unless that
/// one is the fence: a narrower rewrite fenced off has said only that it does not reach these
/// fonts — a Type 3 rename asked of a font with a program — and the stated rewrite is the one that
/// reached them, so its sentence is the reason (`doc/adr/2590`).
fn narrower_or_stated(
    inner: Answer,
    (rewrite, reinterprets): (Rewrite, &'static str),
    authorised: Authorisations,
    prepared: &Prepared,
) -> Decision {
    match answer_of(inner, authorised, prepared) {
        Decision::Refused(narrower) => match prepared.obstacle(rewrite) {
            // A `.notdef` code a string cut short is given its glyph by an encoding that reads
            // codes no page shows differently, at the loss that names them (ADR 7381).
            None if rewrite == Rewrite::NotdefGlyphGiven
                && matches!(&prepared.owed.cmap_restated, Ok(restated) if restated.re_split_any()) =>
            {
                losing(Losses::one(Loss::UnshownCodesReSplit), rewrite, authorised)
            }
            None => Decision::Stated {
                rewrite,
                reinterprets,
            },
            Some(stated) if matches!(narrower, Because::TheFence(_)) => Decision::Refused(stated),
            Some(_) => Decision::Refused(narrower),
        },
        taken => taken,
    }
}

/// How many rows a table's families hold together, which is the length of the table they make.
///
/// Evaluated only while compiling, in the four tables' constants. A sum that saturated would fail
/// [`concatenated`]'s assertion and so the build; no table comes near one.
const fn rows<T>(families: &[&[T]]) -> usize {
    let mut total = 0_usize;
    let mut rest = families;
    while let [family, others @ ..] = rest {
        total = total.saturating_add(family.len());
        rest = others;
    }
    total
}

/// One table out of its families' slices: the families in the order given, each family's rows in
/// its own order.
///
/// The order is no reader's: every requirement has one row in a table, and the dispatch, the
/// census and the configuration find, test or map a row by its requirement (`doc/adr/2634`).
///
/// A `const fn` cannot build an array element by element without `unsafe`, so the first family's
/// first row fills it before every slot is written over, and the closing assertion fails the build
/// if a slot was not. Like [`rows`], it is evaluated only while compiling.
const fn concatenated<T: Copy, const N: usize>(families: &[&[T]]) -> [T; N] {
    let mut table = [families[0][0]; N];
    let mut at = 0_usize;
    let mut rest = families;
    while let [family, others @ ..] = rest {
        let mut rows = *family;
        while let [row, later @ ..] = rows {
            table[at] = *row;
            at = at.saturating_add(1);
            rows = later;
        }
        rest = others;
    }
    assert!(at == N, "a table is as long as its families' rows together");
    table
}
