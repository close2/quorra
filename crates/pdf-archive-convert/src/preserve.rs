//! `preserve` — the document's own content, kept on a page this conversion composes.
//!
//! # What this is, and the permission it stands on
//!
//! `doc/rfc/0007` section 2 sorts a refusal's answers by what happens to the document's content,
//! and `preserve` is the kind where the content neither stays where it was nor is lost: it
//! **moves** somewhere the target admits. Section 4.6.1's finding is that what the six targets
//! differ about is what may be *attached*, not what may be a page — every one of them admits as
//! many pages as a document likes — so appending is available at all six and is an operator's
//! choice rather than a fallback.
//!
//! A page carrying content the document already holds is the one content stream this program
//! writes that no clause specifies, which is why it needed its own amendment to `CLAUDE.md`'s
//! authoring exclusion. `doc/adr/1014` is that amendment, on the owner's `A58`, and its bound is
//! exact: **nothing may be put on such a page whose content did not come from the file.** So the
//! text laid out here is the document's own bytes, and — the strongest reading of the same rule —
//! the *typeface* it is set in is one the document itself carries. Nothing about the page comes
//! from outside the file except where its marks sit on it, and section 4 of `doc/adr/1025` is
//! where each of those placements is written down as a choice.
//!
//! # What is composed, and what is refused
//!
//! Three kinds of remedy reach a page, and all three keep a producer's own bytes that the file
//! is about to stop carrying. The XMP packet of a document whose properties ISO 19005-2 section
//! 6.6.2.3.1 rejects: section 3.9 of `doc/pdf-a-conversion-limits.md` removes those properties,
//! which is a loss the caller has to authorise, and `remedy = "preserve"` lays the packet **as
//! the producer wrote it** on pages appended to the document. The XMP packet of a document
//! whose packet this tree cannot read at all, which section 6.6.2.1's three rows fail and
//! `doc/adr/1245` replaces rather than edits — `original = "page"` keeps the original here. And
//! the normal appearance of an annotation section 6.3.1 forbids, which `doc/adr/1099` keeps and
//! `doc/adr/1123` puts back onto the producer's own page where it can.
//!
//! Everything this cannot do losslessly refuses by name rather than half-doing it — the round's
//! rule, and `CLAUDE.md` principle 1's: *a promise nothing will keep is worse than a refusal with
//! a sentence*. The refusals are [`NO_FACE`], [`NO_OUTPUT_INTENT`], [`LABELS_NOT_A_TREE`],
//! [`LABELS_CYCLE`], [`LABELS_OUT_OF_ORDER`], [`LABELS_PAST_THE_PAGES`], [`LABELS_TOO_DEEP`],
//! [`NO_PAGE_TO_MEASURE`], [`NO_MEASURE`], [`NOT_TEXT`], [`TOO_MANY_PAGES`] and
//! [`NO_SPARE_OBJECT`], with [`super::tagged`]'s eight beside them, and each says what it waits
//! on.
//!
//! # A document that describes its content
//!
//! A page appended to a tagged document owes that document's structure tree a description of what
//! is on it, and [`super::tagged`] is where every §14.7 entry it owes is built: a marked-content
//! sequence per line here, and the elements, the `/StructParents` and the parent-tree entry there.
//! `doc/adr/1163`.

use std::collections::{BTreeMap, BTreeSet};

use pdf_font::LoadedFont;
use pdf_model::Pages;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::serialize::flate_encode;
use pdf_syntax::{Document, Lexer, Token};

use super::decision::Because;
use super::prepare::Spare;
use super::report::{Preserved, SetIn};
use super::tagged::{self, Described, Planned, Reference};
use super::{COMPRESSION_LEVEL, operand, widened_operand};

/// The type size the preserved text is set at, in text space units.
///
/// A documented choice, because ISO 32000-2 defines none: nine units of the twelve a line is
/// given, which puts roughly eighty characters of a text face across the measure an A4 or Letter
/// page leaves inside [`MARGIN`]. Smaller would fit more of a long packet on a page and read
/// worse; the content is meant to be read.
const SIZE: f32 = 9.0;

/// The distance between one line's baseline and the next, in text space units.
///
/// A third more than [`SIZE`], which is the conventional setting for a text face and leaves the
/// ascenders and descenders of adjacent lines clear of each other.
const LEADING: f32 = 12.0;

/// The blank border left on every side of an appended page, in text space units.
///
/// Seventy-two of them, which ISO 32000-2 section 8.3.2.3 makes one inch: the default user space
/// unit is 1/72 inch, so this is a margin stated in the only length the format itself defines.
/// **Except on a page too small for it to be a margin rather than the page** — see
/// [`the_margin_for`], which is the second half of the same choice.
const MARGIN: f32 = 72.0;

/// The largest share of a page's own width or height the margin may take.
///
/// An inch on a page of the sizes people print is a margin; an inch on each side of a page 200
/// units square is seven eighths of the page, and the preserved text would run to twenty times
/// the pages it needs. So the margin is the lesser of the inch and an eighth of each side, which
/// keeps the setting proportionate on a page of any size and is the same margin on every page
/// anybody actually prints.
const MOST_OF_A_SIDE: f32 = 8.0;

/// The margin an appended page of this size takes.
fn the_margin_for(width: f32, height: f32) -> f32 {
    MARGIN
        .min(width / MOST_OF_A_SIDE)
        .min(height / MOST_OF_A_SIDE)
}

/// How many pages one conversion may append before it refuses instead.
///
/// A budget rather than a limit anybody asked for: `CLAUDE.md` principle 3 is that memory safety
/// is not enough and pathological input needs an explicit bound, and an XMP packet is
/// attacker-supplied. Sixty-four pages is far past any packet a producer writes — the corpus's
/// largest is under two — and a document that needs more is refused by name rather than turned
/// into a thousand-page archive nobody wanted.
pub(super) const MOST_PAGES: usize = 64;

/// The most lines one appended page is set with, whatever its own height allows.
///
/// A companion to [`MOST_PAGES`] and the same argument: the page size comes from the document, so
/// the line count does too, and a bound that is a property of this code is worth more than one
/// that is a property of the corpus. Three hundred lines at [`LEADING`] is a page ten feet tall.
const MOST_LINES_TO_A_PAGE: usize = 300;

/// How many font objects are examined before the search gives up.
///
/// The same argument as [`MOST_PAGES`]: the walk is over a document's own resources, and a file
/// naming ten thousand fonts should cost a refusal rather than ten thousand font loads.
const MOST_FONTS: usize = 64;

/// Why a document that embeds no usable face gets no appended page.
///
/// The page is set in a typeface **the document itself carries**, which is `doc/adr/1014`'s rule
/// read strictly: nothing on the page came from outside the file. A file embedding no font that
/// can be addressed by character, or none whose `/ToUnicode` says what its codes mean, cannot
/// carry the text, and embedding one of this program's own faces would put something on the page
/// that the document did not hold.
pub(super) const NO_FACE: &str = "the page this remedy composes is set in a typeface the \
     document itself embeds where it has one — so that nothing on the page comes from outside the \
     file (doc/adr/1014) — and in a face this program ships where it has not (doc/questions/A47). \
     Neither answered here: no font of this document states a ToUnicode CMap, can be addressed by \
     character and has a glyph for every character to be preserved, and no shipped face has a \
     glyph for every one of them that WinAnsiEncoding, or a Differences array naming each by the \
     Adobe Glyph List, can reach either";

/// Why a conversion with no output intent gets no appended page.
///
/// ISO 32000-2 §8.4.1's Table 51 makes `DeviceGray` the initial value of the colour space
/// parameter:
///
/// > The current colour space in which colour values shall be interpreted (see 8.6, "Colour
/// > spaces"). There are two separate colour space parameters: one for stroking and one for all
/// > other painting operations. Initial value: DeviceGray .
///
/// So a page that shows text paints in a device colour space whether or not it names one, and
/// both parts of ISO 19005 admit a device colour space only where the file gives it a meaning.
/// The output intent this conversion adds is that meaning, and a conversion that will not carry
/// one cannot take the page.
pub(super) const NO_OUTPUT_INTENT: &str = "a page showing text paints in the colour space \
     ISO 32000-2 Table 51 makes the initial one, which is DeviceGray, and ISO 19005 admits a \
     device colour space only in a file that states an output intent. This conversion neither \
     finds one in the source nor adds one, so the appended page would make the output fail a \
     requirement its source met";

/// Why a page-label tree this converter cannot read stops the remedy.
///
/// `doc/adr/0954`: a page count that changes leaves ISO 32000-2 section 12.4.2's labels no longer
/// describing the document, and leaving them stale is wrong even where it conforms. The label the
/// appended pages take is a documented choice (`doc/adr/1025` section 4), and a tree whose shape
/// is not §7.9.7's leaves no honest place to put it, so the remedy is refused rather than the
/// labels left to say something false. This and the four after it are the only shapes refused
/// (`doc/adr/2671`).
pub(super) const LABELS_NOT_A_TREE: &str = "this document's /PageLabels is not a number tree \
     this converter can read: a node is not a dictionary, a /Kids or /Nums is not an array, a \
     /Nums holds a key without its value or a key that is not an integer, or the root holds both \
     /Kids and /Nums (ISO 32000-2 7.9.6 and 7.9.7, Table 37). Appending pages without a range \
     of their own would leave the producer's last range describing pages the producer never \
     numbered, which doc/adr/0954 rules out";

/// Why a page-label tree that reaches a node twice stops the remedy.
pub(super) const LABELS_CYCLE: &str = "this document's /PageLabels number tree names one of its \
     own nodes twice through /Kids, so it is not the tree ISO 32000-2 7.9.7 describes and its \
     last key cannot be known; extending it would be guessing where the producer's numbering ends";

/// Why a page-label tree whose keys are out of order stops the remedy.
pub(super) const LABELS_OUT_OF_ORDER: &str = "this document's /PageLabels number tree does not \
     hold its keys in ascending order, which ISO 32000-2 7.9.7 requires (\"shall be sorted in \
     ascending numerical order\"), so which range a page falls in is not something the tree \
     states and a range added after it would not be either";

/// Why a page-label tree with `/Kids` and a range at or past the first appended page stops the
/// remedy.
///
/// A root holding `/Nums` itself has such a range taken out instead (`doc/adr/2671`); in a tree
/// with `/Kids` it sits in a producer's leaf, and taking it out there would rewrite that leaf and
/// every `/Limits` above it, which this converter does not do.
pub(super) const LABELS_PAST_THE_PAGES: &str = "this document's /PageLabels number tree holds, in \
     a leaf under /Kids, a range beginning at a page index this document does not hold, at or \
     past the first page this conversion would append. A range for the appended pages after it \
     would break ISO 32000-2 7.9.7's ascending order, leaving it would number an appended page \
     as though the producer had (doc/adr/1025 section 4), and taking it out of the producer's \
     leaf, with every /Limits above it moved to match, is not built";

/// Why a page-label tree deeper than [`DEEPEST_NUMBER_TREE`] stops the remedy.
pub(super) const LABELS_TOO_DEEP: &str = "this document's /PageLabels number tree is nested more \
     than 64 nodes deep through /Kids. A tree holding one range per numbering style is a handful \
     of nodes, so this converter reads no further rather than walk a structure built to make a \
     reader walk";

/// Why a document whose first page states no usable box gets no appended page.
pub(super) const NO_PAGE_TO_MEASURE: &str = "an appended page is given the size of the page a \
     reader has been looking at, and this document's first page states no usable /MediaBox for it \
     to take (ISO 32000-2 Table 31 makes the entry required). Inventing a paper size would be \
     this converter choosing something the file does not state";

/// Why content that is not text cannot be laid out.
pub(super) const NOT_TEXT: &str = "the content to be preserved is not UTF-8 text, and the page \
     this remedy composes lays out text. ISO 16684-1 requires an XMP packet to be Unicode, so a \
     packet this cannot read is one that fails metadata/xmp-packets-well-formed as well";

/// Why a content long enough to need more than [`MOST_PAGES`] pages is refused.
pub(super) const TOO_MANY_PAGES: &str = "preserving this content would append more pages than \
     this conversion's budget allows, and a budget crossed is a refusal rather than a document \
     nobody asked for";

/// Why an object number could not be found for an appended page.
pub(super) const NO_SPARE_OBJECT: &str = "no unused object number could be found for the pages \
     this remedy would append";

/// Why a line of the content is too long to set even one character of.
pub(super) const NO_MEASURE: &str = "the page this remedy composes leaves no room for even one \
     character of the content at the size it is set in, which means the document's own page size \
     is smaller than its margins";

/// The pages a `preserve` remedy appends, and everything the page tree needs to hold them.
#[derive(Debug)]
pub(super) struct Composed {
    /// The objects this conversion adds, in the *source's* numbering.
    ///
    /// The page dictionaries and their content streams, ready for [`super::prepare::Prepared::added`]
    /// to hand to the walk exactly as it hands it an output intent's profile.
    pub(super) written: Vec<(ObjectId, Object)>,
    /// The page objects, in the order they are appended to the page tree's root node.
    pub(super) pages: Vec<ObjectId>,
    /// The `/PageLabels` number tree extended for the appended pages, where the document states one.
    ///
    /// `None` where the document labels no pages: the appended pages then carry no label because
    /// none of its pages does, which is `doc/adr/0954`'s obligation discharged by the document's
    /// own silence. The `ObjectId` is the object holding the tree where the catalog names it
    /// indirectly, and `None` where the catalog states the tree inline.
    pub(super) labels: Option<(Option<ObjectId>, Dictionary)>,
    /// What each appended page carries, for the report's sentence.
    pub(super) carried: Vec<Preserved>,
    /// The producer's own pages an appearance was relocated onto, keyed by the page object.
    ///
    /// **The construction `doc/adr/1123` builds, and the amendment `doc/adr/1120` put in scope.**
    /// Where a forbidden annotation's marks can be put back where §12.5.5 had them — on the
    /// producer's own page rather than on a page this conversion appends — this holds the two
    /// edits that page takes: the `/Contents` array with a `q`-prepend and a closing stream around
    /// the producer's own, and the `/Resources` naming the appearance the closing stream invokes.
    /// The prepend and closing streams themselves are in [`Self::written`]; a page reached by
    /// relocation appends no page at all, so it is absent from [`Self::pages`].
    pub(super) relocations: BTreeMap<ObjectId, RelocatedPage>,
    /// What a tagged document's structure tree gains, where the document describes its content.
    ///
    /// `None` for a document that states neither a `/StructTreeRoot` nor a `/MarkInfo` claim:
    /// §14.8.2.2 divides content into real content and artifacts only for a tagged file, so an
    /// untagged document's appended page owes §14.7 nothing at all. `doc/adr/1163`.
    pub(super) structure: Option<Described>,
    /// What became of each embedded file a `preserve` by page was asked to lay out, one entry per
    /// file: its pages, or the reason no page carries it (`doc/adr/2536`).
    pub(super) attachments: Vec<super::report::AttachmentOutcome>,
    /// Each file attachment annotation that named one of those files, and the appended page it
    /// now links to — `None` where its file was removed rather than laid out (`doc/adr/2537`).
    pub(super) linked_annotations: BTreeMap<ObjectId, Option<ObjectId>>,
    /// The page `append-statement` appended, where a row's loss was stated (`doc/rfc/0014`
    /// section 4). Its pages are among [`Self::pages`] and it has no row in [`Self::carried`],
    /// because what it carries is not the document's content.
    pub(super) statement: Option<super::report::StatementPage>,
    /// Each replaced packet a packet row's second step removed because no page could lay it out,
    /// listed on [`Self::statement`] where that step is `append-statement` (`doc/adr/2678`).
    pub(super) removed_packets: Vec<super::prepare::RemovedPacket>,
    /// Each document information dictionary entry an information row's second step removed
    /// because the packet had no form for its value, listed on [`Self::statement`] where that
    /// step is `append-statement` (`doc/adr/2681`).
    pub(super) removed_information: Vec<super::prepare::RemovedInformation>,
    /// Each C0 control character a packet row's second step left off the page keeping the packet,
    /// listed on [`Self::statement`] where that step is `append-statement` (`doc/adr/2682`).
    pub(super) omitted_characters: Vec<super::prepare::OmittedCharacter>,
    /// Each forbidden annotation whose marks a subtype row's second step took because no page
    /// could carry them, named with the sentence saying why (ADR 8942).
    pub(super) unkept_marks: Vec<UnkeptMarks>,
}

/// One forbidden annotation whose normal appearance no page could carry, which the row's
/// `on-failure = "discard"` removed with the annotation rather than refusing the conversion.
///
/// ADR 8942, the embedded-file rows' per-object outcome (`doc/adr/2536`) at the annotation rows:
/// the report names the annotation and the sentence of the condition that failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct UnkeptMarks {
    /// The annotation object.
    pub(super) at: ObjectId,
    /// Why no page carries its marks: the sentence the step would otherwise have refused with.
    pub(super) because: &'static str,
    /// Where the row's steps name the picture of the page too, why it leaves them out (ADR 9946).
    pub(super) left_out_of_the_picture: Option<&'static str>,
    /// Whether its flags are why: §12.5.3's Table 167 kept it from the screen, from paper or from
    /// both, and the configuration's answer to those flags removes such an annotation (ADR 9551).
    pub(super) by_its_flags: bool,
}

impl UnkeptMarks {
    /// The report's words for why no page of the output shows the marks: each step's own reason.
    pub(super) fn why(&self) -> String {
        match self.left_out_of_the_picture {
            Some(reason) => format!(
                "{}; nor does a picture of the page take them, because {reason}",
                self.because
            ),
            None => self.because.to_owned(),
        }
    }

    /// The annotation's part of the `xmpMM:History` entry.
    pub(super) fn sentence(&self) -> String {
        let why = if self.by_its_flags {
            "its flags kept from the screen, from paper or from both"
        } else {
            "no page could carry"
        };
        format!(
            "the marks of the annotation object {} {}, which {why}, removed with it",
            self.at.number, self.at.generation
        )
    }
}

/// What a relocation adds to the two entries it writes on the producer's own page.
///
/// `doc/adr/1123`: neither is a mark. `/Contents` gains a `q` before the page's operators and
/// a closing stream after them — §8.4.2's balance kept across the sequence — and `/Resources`
/// gains the appearance as a form `XObject`. What draws is §12.5.5's own placement of the
/// producer's own stream, so the page shows the marks where the producer had them.
///
/// **Held as what is added rather than as the entries**, because the page is another edit's to
/// change too: the rewrite puts these beside what its dictionary holds by then (`doc/adr/9592`).
#[derive(Debug, Clone)]
pub(super) struct RelocatedPage {
    /// The stream before the page's own content.
    prepend: ObjectId,
    /// The stream after it, which closes what is open and draws the appearances.
    closing: ObjectId,
    /// Each name the closing stream uses, under its resource category.
    names: Vec<(&'static str, Name, Object)>,
}

impl RelocatedPage {
    /// The `/Contents` array: the page's own `contents` between the two streams, an array's
    /// members listed whether it is written in the page or named by it (§7.7.3.3, Table 31).
    pub(super) fn around(&self, document: &Document, contents: Option<&Object>) -> Object {
        let mut parts = vec![Object::Reference(self.prepend)];
        match contents {
            Some(Object::Array(own)) => parts.extend(own.iter().cloned()),
            Some(Object::Reference(at)) => match document.get(*at) {
                Object::Array(own) => parts.extend(own.iter().cloned()),
                // A stream of the source's, or one this conversion adds under a number the source
                // does not hold.
                _ => parts.push(Object::Reference(*at)),
            },
            _ => {}
        }
        parts.push(Object::Reference(self.closing));
        Object::Array(parts.into())
    }

    /// `resources` with each name added to its category, `category` reading the one stated there.
    ///
    /// Each category added to is written in place, holding the entries of the one it was, so that
    /// no object the producer shares between pages is changed.
    pub(super) fn name_in(
        &self,
        mut resources: Dictionary,
        mut category: impl FnMut(&Object) -> Option<Dictionary>,
    ) -> Dictionary {
        let mut named: BTreeMap<&'static str, Dictionary> = BTreeMap::new();
        for (key, name, value) in &self.names {
            named
                .entry(key)
                .or_insert_with(|| {
                    // not a repair: a category the resources do not state holds no name yet.
                    resources
                        .get(key)
                        .and_then(&mut category)
                        .unwrap_or_default()
                })
                .insert(name.clone(), value.clone());
        }
        for (key, entries) in named {
            resources.insert(Name::new(key.as_bytes()), Object::Dictionary(entries));
        }
        resources
    }
}

/// One piece of content a `preserve` remedy is to keep, with what the report calls it.
pub(super) struct Keep<'a> {
    /// The requirement whose refusal this answers.
    pub(super) site: &'static str,
    /// What the content is, in the words the report uses — the document's own object, named.
    pub(super) subject: String,
    /// What is kept, and therefore what kind of page carries it.
    pub(super) content: Kept<'a>,
    /// Where marks reach an appended page because relocation was refused, the refusal's sentence.
    ///
    /// `None` for a text packet and for marks a caller did not try to relocate; `Some` for marks
    /// whose relocation onto the producer's own page `doc/adr/1123` declined by name.
    pub(super) declined: Option<&'static str>,
}

/// The two kinds of content this composes a page for.
///
/// **They are two kinds and not two sources**, and the difference is what a page has to do with
/// each. Text has no place of its own — an XMP packet is not *anywhere* on any page — so a page
/// for it is one this program lays out, and `doc/adr/1025` section 4 argues every choice in the
/// layout. Marks already have a place: §12.5.5 fixes where an annotation's normal appearance is
/// drawn, down to the matrix, so a page for them makes no layout choice at all and the only thing
/// composed is the page they sit on.
pub(super) enum Kept<'a> {
    /// Text laid out at [`SIZE`] on [`LEADING`] inside [`MARGIN`], in a face the document carries.
    Text(&'a [u8]),
    /// A form `XObject` the producer wrote, invoked where the producer's own entries put it.
    Marks(Marks),
}

/// One appearance stream, and everything §12.5.5 and §7.7.3.3 need to put it back where it was.
#[derive(Debug, Clone)]
pub(super) struct Marks {
    /// The form `XObject`, in the *source's* numbering.
    ///
    /// The producer's stream, referenced rather than rewritten: the whole point of this remedy is
    /// that not a byte of the marks changes.
    pub(super) appearance: ObjectId,
    /// §12.5.5's matrix `AA`, which maps the appearance's own space onto the annotation's `/Rect`.
    pub(super) placement: [f32; 6],
    /// The `/MediaBox` of the page the annotation was on, as `[x0, y0, x1, y1]`.
    pub(super) media_box: [f32; 4],
    /// The `/CropBox` of that page.
    pub(super) crop_box: [f32; 4],
    /// That page's `/Rotate`, after §7.7.3.3's inheritance.
    pub(super) rotate: i64,
    /// What decided whether and how the marks were painted, beside where.
    pub(super) painted: Painted,
}

/// What an annotation dictionary says of painting its appearance beside §12.5.5's placement
/// (ADRs 9551, 9552); empty for a form no annotation drew.
#[derive(Debug, Clone, Default)]
pub(super) struct Painted {
    /// The `/OC` value, where the document states the `/OCProperties` that give it a meaning.
    ///
    /// §8.11.3.3 makes it decide the annotation's visibility with the flags, and §8.11.3.2 gives a
    /// marked-content sequence tagged `OC` the same meaning, so the marks go on being optional.
    pub(super) optional_content: Option<Object>,
    /// Table 166's `/BM`, where it names a blend mode ISO 32000-2 defines other than `Normal`.
    pub(super) blend: Option<Name>,
    /// Whether the form is this viewer's own drawing of an annotation whose file states no
    /// appearance, which the report says of it (ADR 9871).
    pub(super) by_this_viewer: bool,
}

impl Painted {
    /// What `annotation` says, read as this viewer reads it.
    pub(super) fn by(document: &Document, annotation: &Dictionary) -> Self {
        let states_groups = document.catalog().is_ok_and(|catalog| {
            document
                .get_key(&catalog, "OCProperties")
                .as_dict()
                .is_some()
        });
        let optional_content = annotation
            .get("OC")
            .filter(|oc| states_groups && document.resolve(oc).as_dict().is_some())
            .cloned();
        // `Compatible` is ISO 32000-2 §11.3.5's other name for `Normal`.
        let blend = document
            .get_key(annotation, "BM")
            .as_name()
            .filter(|name| {
                !matches!(name.as_bytes(), b"Normal" | b"Compatible")
                    && pdf_archive::blend_mode_defined(name.as_bytes())
            })
            .cloned();
        Self {
            optional_content,
            blend,
            by_this_viewer: false,
        }
    }
}

/// Composes the pages one conversion appends, or the reason it will not.
///
/// **Nothing is composed for a document that asks for none**: the caller reaches here only where
/// the operator's configuration named a `preserve` remedy whose requirement this document failed,
/// which is `doc/adr/0947`'s first rule — nothing is changed that no failed requirement asked for
/// — applied to a remedy rather than to a decision.
///
/// `rebuilt` is the parent tree's rebuild where one was asked for: its entries ride in this
/// extension of the tree wherever a page is appended, ahead of the pages' own (`doc/adr/2674`).
pub(super) fn compose(
    document: &Document,
    keeps: &[Keep<'_>],
    has_output_intent: bool,
    rebuilt: Option<&super::parent_tree::Rebuilt>,
    marks_outside_the_tree: bool,
    spare: &mut Spare,
) -> Result<Composed, Because> {
    let sets_text = keeps
        .iter()
        .any(|keep| matches!(keep.content, Kept::Text(_)));
    // **The output-intent condition belongs to the text page and not to the marks one.** A page
    // that sets text paints in the colour space Table 51 makes the initial one, which is a device
    // space the file has to give a meaning. A page that invokes an appearance stream selects no
    // colour of its own, and the stream's own colours were already in this document's rendered
    // content — ISO 19005-2 section 6.2.2's NOTE 2 puts a page description and an annotation
    // appearance under the same restrictions — so moving it onto a page asks nothing of the file
    // that the file was not already asked.
    if sets_text && !has_output_intent {
        return Err(Because::NotBuiltYet(NO_OUTPUT_INTENT));
    }
    // **The marks are the shape this conversion will not describe**, and the refusal is
    // [`tagged::MARKS_IN_A_TAGGED_DOCUMENT`]'s rather than a shortfall: Table 355 makes a structure
    // element's `/S` required and what an annotation's appearance is semantically is a fact only
    // its producer held. Checked before the tree is read so that its own refusals cannot speak for
    // this one. Where the caller found [`tagged::marks_may_stand_outside`], the marks are the
    // other class instead: enclosed as an artifact, the loss named on each page (`doc/adr/3509`).
    let tagged = tagged::describes_its_content(document);
    if tagged
        && !marks_outside_the_tree
        && keeps
            .iter()
            .any(|keep| matches!(keep.content, Kept::Marks(_)))
    {
        return Err(Because::NotBuiltYet(tagged::MARKS_IN_A_TAGGED_DOCUMENT));
    }
    let mut planned = Planned::of(document)?;
    if let (Some(planned), Some(rebuilt)) = (planned.as_mut(), rebuilt) {
        planned.rebuilding(rebuilt);
    }
    let tree = Pages::new(document);
    // Every keep is laid out on pages of its own, so that the report can say which pages carry
    // which of the document's objects rather than "somewhere in the six pages appended".
    let mut composed = Composed {
        written: Vec::new(),
        pages: Vec::new(),
        labels: None,
        carried: Vec::new(),
        relocations: BTreeMap::new(),
        structure: None,
        attachments: Vec::new(),
        linked_annotations: BTreeMap::new(),
        removed_packets: Vec::new(),
        removed_information: Vec::new(),
        omitted_characters: Vec::new(),
        unkept_marks: Vec::new(),
        statement: None,
    };
    let first = tree.len();
    let face = sets_text
        .then(|| a_face_for(document, keeps, spare))
        .transpose()?;
    if let Some(face) = face.as_ref() {
        composed.written.extend(face.written.iter().cloned());
    }
    for keep in keeps {
        let began = first.saturating_add(composed.pages.len());
        match &keep.content {
            Kept::Text(bytes) => {
                let face = face.as_ref().ok_or(Because::NotBuiltYet(NO_FACE))?;
                set_the_text(
                    document,
                    bytes,
                    face,
                    &tree,
                    spare,
                    &mut planned,
                    &mut composed,
                )?;
            }
            Kept::Marks(marks) => {
                place_the_marks(document, marks, tagged, spare, &mut composed)?;
            }
        }
        composed.carried.push(Preserved {
            site: keep.site,
            subject: keep.subject.clone(),
            pages: (began..first.saturating_add(composed.pages.len())).collect(),
            placement: match keep.content {
                Kept::Text(_) => PLACEMENT,
                Kept::Marks(_) => PLACEMENT_OF_MARKS,
            },
            face: match keep.content {
                Kept::Text(_) => match face.as_ref().and_then(|face| face.embedded) {
                    Some(shipped) => SetIn::AFaceThisProgramShips(shipped.to_owned()),
                    None => SetIn::TheDocumentsOwnFace,
                },
                // Nothing is set on a page of marks, so no face was chosen for one.
                Kept::Marks(_) => SetIn::NoText,
            },
            // These are the pages this conversion appended; a mark that reached one did so because
            // relocating it onto the producer's page was refused, and the caller named that reason
            // on the keep. A text packet was never on a page to relocate onto and declines nothing.
            declined: keep.declined,
            outside_the_tree: tagged && matches!(keep.content, Kept::Marks(_)),
        });
    }
    // **Only where pages were appended.** A relocation-only preservation appends no page, so a
    // label range at [`first`] would name a page that does not exist; the producer's numbering is
    // then untouched because nothing changed the page count.
    if !composed.pages.is_empty() {
        composed.labels = labels_extended(document, first, spare, &mut composed.written)?;
    }
    // §14.7.2's elements and §14.7.5.4's keys, built once over every page that was laid out — the
    // hierarchy has to know which sequences fell on which page, and that is not decided until the
    // last keep has been set. `doc/adr/1163`.
    if let Some(planned) = planned {
        let carry = !composed.pages.is_empty();
        let (described, elements) = planned.finish(document, spare, carry)?;
        composed.written.extend(elements);
        composed.structure = Some(described);
    }
    Ok(composed)
}

/// The face every text keep is set in, chosen once over all of them.
///
/// A face the document itself embeds first, because a page set in one puts nothing on the
/// document that did not come from it; the face this program ships second, which `doc/adr/1014`
/// section 5 and `doc/questions/A47` permit and whose condition — that what was embedded is
/// reported — the report's row carries.
fn a_face_for(document: &Document, keeps: &[Keep<'_>], spare: &mut Spare) -> Result<Face, Because> {
    let mut text = String::new();
    for keep in keeps {
        let Kept::Text(bytes) = keep.content else {
            continue;
        };
        text.push_str(std::str::from_utf8(bytes).map_err(|_| Because::NotBuiltYet(NOT_TEXT))?);
        text.push('\n');
    }
    a_face_the_document_carries(document, &text)
        .or_else(|| a_face_this_program_ships(document, &text, spare))
        .ok_or(Because::NotBuiltYet(NO_FACE))
}

/// Lays one keep's text out on pages the size of the page a reader has been looking at.
///
/// `planned` is `Some` for a document that describes its content, and each line set on a page is
/// recorded there as the marked-content sequence it became — §14.7.5.2's identifier and the page
/// holding it — so that [`Planned::finish`] can build §14.7.2's elements over the whole layout.
fn set_the_text(
    document: &Document,
    bytes: &[u8],
    face: &Face,
    tree: &Pages<'_>,
    spare: &mut Spare,
    planned: &mut Option<Planned>,
    composed: &mut Composed,
) -> Result<(), Because> {
    let (width, height) = the_size_of_the_page_a_reader_has_been_looking_at(tree)?;
    let margin = the_margin_for(width, height);
    let measure = width - 2.0 * margin;
    let lines_to_a_page = ((height - 2.0 * margin) / LEADING).floor();
    if measure <= 0.0 || lines_to_a_page < 1.0 {
        return Err(Because::NotBuiltYet(NO_MEASURE));
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the floor of a positive finite number that a page's own height bounds, checked \
                  above to be at least one"
    )]
    // Bounded as well as floored: a page may be 14 400 units tall, and a line count taken from a
    // page's own height should not become a number this program allocates against.
    let lines_to_a_page = (lines_to_a_page as usize).min(MOST_LINES_TO_A_PAGE);
    let readable = std::str::from_utf8(bytes).map_err(|_| Because::NotBuiltYet(NOT_TEXT))?;
    let lines = wrapped(readable, face, measure)?;
    let sources = lines
        .iter()
        .map(|line| line.source)
        .max()
        .map_or(0, |last| last.saturating_add(1));
    let mut references: Vec<Vec<Reference>> = vec![Vec::new(); sources];
    // A form feed ends the page it is on, so it takes no blank line on a page already full and two
    // in a row leave no empty page.
    let pages = lines
        .chunk_by(|_, next| !next.begins_a_page)
        .filter(|page| page.iter().any(|line| !line.bytes.is_empty()))
        .flat_map(|page| page.chunks(lines_to_a_page));
    for page in pages {
        if composed.pages.len() >= MOST_PAGES {
            return Err(Because::NotBuiltYet(TOO_MANY_PAGES));
        }
        let content = spare
            .take(document)
            .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
        let at = spare
            .take(document)
            .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
        // §14.7.5.2's identifier "uniquely identifies the marked-content sequence within its
        // content stream", so the numbering begins again at zero on every page and its NOTE's
        // request — that the values "be as small as possible to conserve space in the array" — is
        // met by counting only the lines that put marks on the page.
        let mut set = Vec::with_capacity(page.len());
        let mut mcid: i64 = 0;
        for line in page {
            let identifier = (planned.is_some() && !line.bytes.is_empty()).then(|| {
                let identifier = mcid;
                mcid = mcid.saturating_add(1);
                if let Some(held) = references.get_mut(line.source) {
                    held.push(Reference {
                        page: at,
                        mcid: identifier,
                    });
                }
                identifier
            });
            set.push(SetLine {
                bytes: &line.bytes,
                mcid: identifier,
            });
        }
        let key = planned.as_mut().map(|planned| planned.key_for_a_page(at));
        composed.written.push((
            content,
            stream_of(&set, width, height)?.ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?,
        ));
        composed.written.push((
            at,
            page_dictionary(document, face, content, width, height, key)?,
        ));
        composed.pages.push(at);
    }
    if let Some(planned) = planned.as_mut() {
        planned.set(references);
    }
    Ok(())
}

/// Puts one appearance stream on a page of its own, exactly where its annotation had it.
///
/// **Nothing about this page is a layout choice.** ISO 32000-2 §12.5.5 fixes the map from the
/// appearance's own coordinate system onto the annotation's rectangle, and the rectangle is in
/// the page's default user space — so a page stating that page's own boxes, invoking the same
/// stream under the same matrix, shows the producer's marks at the producer's coordinates and at
/// the producer's size. The one sentence of the algorithm that decides it:
///
/// > A matrix A shall be computed that scales and translates the transformed appearance box to
/// > align with the edges of the annotation's rectangle (specified by the Rect entry).
///
/// `/Rotate` is the source page's rather than zero, which is where this departs from
/// `doc/adr/1025` section 4's second choice and for that choice's own reason: there the page was
/// composed upright in a box of its own and an inherited turn would have laid the text on its
/// side; here the turn is part of where the producer's marks are.
fn place_the_marks(
    document: &Document,
    marks: &Marks,
    as_an_artifact: bool,
    spare: &mut Spare,
    composed: &mut Composed,
) -> Result<(), Because> {
    if composed.pages.len() >= MOST_PAGES {
        return Err(Because::NotBuiltYet(TOO_MANY_PAGES));
    }
    let content = spare
        .take(document)
        .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
    let at = spare
        .take(document)
        .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
    composed.written.push((
        content,
        marks_stream(marks, as_an_artifact)?.ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?,
    ));
    composed
        .written
        .push((at, marks_page(document, marks, content)?));
    composed.pages.push(at);
    Ok(())
}

/// One appearance being relocated onto its producer's page, with §12.5.5's matrix and its names.
///
/// Each name is one the page's `/Resources` binds, chosen not to collide with anything the
/// effective resources already name in that category.
pub(super) struct OnPage {
    /// The form `XObject` the producer wrote, referenced rather than rewritten.
    appearance: ObjectId,
    /// §12.5.5's matrix `AA`, mapping the appearance's own space onto the annotation's `/Rect`.
    placement: [f32; 6],
    /// The resource name the closing stream's `Do` invokes.
    name: Vec<u8>,
    /// The `/Properties` name of the annotation's `/OC`, and that value.
    optional_content: Option<(Vec<u8>, Object)>,
    /// The `/ExtGState` name of the annotation's blend mode, and the mode.
    blend: Option<(Vec<u8>, Name)>,
    /// The annotation's normalised `/Rect`, which the appearance is fitted to.
    rect: [f32; 4],
}

impl OnPage {
    /// The appearance `marks` holds, fitted to `rect` on the page whose effective resources these
    /// are; `taken` holds the names the page's earlier appearances took.
    pub(super) fn of(
        document: &Document,
        effective: &Dictionary,
        marks: &Marks,
        rect: [f32; 4],
        taken: &mut BTreeSet<Vec<u8>>,
    ) -> Self {
        let mut free = |category, base| free_name(document, effective, category, base, taken);
        Self {
            appearance: marks.appearance,
            placement: marks.placement,
            name: free("XObject", PRESERVED_MARKS),
            optional_content: marks
                .painted
                .optional_content
                .clone()
                .map(|oc| (free("Properties", PRESERVED_LAYER), oc)),
            blend: marks
                .painted
                .blend
                .clone()
                .map(|mode| (free("ExtGState", PRESERVED_BLEND), mode)),
            rect,
        }
    }
}

/// The `/Properties` name a preserved appearance's optional content is bound to.
const PRESERVED_LAYER: &[u8] = b"PreservedLayer";

/// The `/ExtGState` name a relocated appearance's blend mode is bound to.
const PRESERVED_BLEND: &[u8] = b"PreservedBlend";

/// The graphics-state depth a page's own content leaves open, or why it cannot be relocated onto.
///
/// **The count §8.4.2 is about**, taken over the sequence of the page's content streams as one.
/// `q` pushes and `Q` pops; the running balance never going below zero is the balance the clause
/// requires, and a page that breaks it is [`UNBALANCED_PRODUCER`]. Inline-image data is not
/// operators, so a `BI` hands the scan to [`pdf_model::inline_image::scan`] and resumes past the
/// `EI` — otherwise a `q` byte inside a JPEG would be counted as a save (§8.9.7, and trap in
/// `pdf-model`'s `inline_image`). The depth left open is what the closing stream must close. The `q`
/// written before the content is one level under all of it, so the limit is asked of the deepest
/// state and not of the depth left open ([`bracket_depths`], ADR 9946).
pub(super) fn producer_open_depth(
    document: &Document,
    content: &[u8],
    resources: &Dictionary,
    target: pdf_archive::Target,
) -> Result<usize, Because> {
    let depths = if limits_bind(target) {
        bracket_depths(document, content, resources)?
    } else {
        content_depths(document, content, resources)?
    };
    Ok(depths.open)
}

/// Whether ISO 19005 holds a file of `target` to an architectural limit: the table's own rows of
/// section 6.1.13, which part 2 states and part 4 does not (ADR 9982).
pub(super) fn limits_bind(target: pdf_archive::Target) -> bool {
    pdf_archive::table::requirements()
        .find(|requirement| requirement.id == "implementation-limits/graphics-state-nesting")
        .is_some_and(|requirement| requirement.clauses.citation(target).is_some())
}

/// The graphics-state depths a content leaves open and reaches at its deepest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Depths {
    /// The `q` operators no `Q` closed by the end.
    pub(super) open: usize,
    /// The most states open at once.
    pub(super) deepest: usize,
}

/// [`producer_open_depth`]'s count, with the deepest nesting beside the depth left open, or
/// [`UNBALANCED_PRODUCER`] where a `Q` pops below zero; and, for a bracket that adds one level
/// under the whole content, [`PRODUCER_TOO_DEEP`] where `deepest + 1` passes the limit ISO
/// 19005-2 section 6.1.13 holds a file to. Asked for part 2 alone ([`limits_bind`]).
pub(super) fn bracket_depths(
    document: &Document,
    content: &[u8],
    resources: &Dictionary,
) -> Result<Depths, Because> {
    let depths = content_depths(document, content, resources)?;
    if depths.deepest.saturating_add(1) > NESTING_LIMIT {
        return Err(Because::NotBuiltYet(PRODUCER_TOO_DEEP));
    }
    Ok(depths)
}

/// The scan both depth questions share.
fn content_depths(
    document: &Document,
    content: &[u8],
    resources: &Dictionary,
) -> Result<Depths, Because> {
    let mut lexer = Lexer::new(content);
    let mut depth: i64 = 0;
    let mut deepest: i64 = 0;
    while let Some(token) = lexer.next_token() {
        match token {
            Token::Keyword(word) if word == b"q" => {
                depth = depth.saturating_add(1);
                deepest = deepest.max(depth);
            }
            Token::Keyword(word) if word == b"Q" => {
                depth = depth.saturating_sub(1);
                if depth < 0 {
                    return Err(Because::NotBuiltYet(UNBALANCED_PRODUCER));
                }
            }
            Token::Keyword(word) if word == b"BI" => {
                let scan = pdf_model::inline_image::scan(
                    document,
                    content,
                    lexer.position(),
                    resources,
                    true,
                );
                lexer.seek(scan.resume);
            }
            _ => {}
        }
    }
    // Neither count is negative here: a pop below zero returned above.
    Ok(Depths {
        open: usize::try_from(depth).unwrap_or(0),
        deepest: usize::try_from(deepest).unwrap_or(0),
    })
}

/// A rectangle with its corners ordered `[x_min, y_min, x_max, y_max]`.
///
/// §7.9.5: "the ordering of the four coordinate values is not significant", so a normalisation is
/// what makes two rectangles comparable — one may be stated corner-to-corner in either direction.
#[must_use]
pub(super) fn normalise_rect(rect: [f32; 4]) -> [f32; 4] {
    [
        rect[0].min(rect[2]),
        rect[1].min(rect[3]),
        rect[0].max(rect[2]),
        rect[1].max(rect[3]),
    ]
}

/// Whether two normalised rectangles share any area, edges excluded.
///
/// **Half-open**, so rectangles that only touch along an edge do not overlap: an appearance drawn
/// exactly up to another's edge does not draw over it. `doc/adr/1123`.
#[must_use]
pub(super) fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// The two new content streams a relocation adds to a page: the one before its content, and the
/// one after it.
///
/// `depth` is [`producer_open_depth`]'s answer. The prepend is one `q`; the closing stream issues
/// `depth + 1` `Q` operators — closing every state the producer left open and the prepended one,
/// which restores the page's default user space — then draws each appearance under §12.5.5's own
/// matrix. Every `q`/`Q` written is balanced against another, so §8.4.2 holds across the array.
///
/// Around an appearance whose annotation stated an `/OC` go §8.11.3.2's `/OC … BDC` and `EMC`, and
/// before one stating a blend mode a `gs` setting it, so the marks are shown where and painted how
/// the annotation was (ADRs 9551, 9552).
fn relocation_streams(
    document: &Document,
    depth: usize,
    on_page: &[OnPage],
    spare: &mut Spare,
) -> Result<[(ObjectId, Object); 2], Because> {
    let prepend_at = spare
        .take(document)
        .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
    let closing_at = spare
        .take(document)
        .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
    let prepend = content_stream(b"q\n").ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
    let mut closing = String::new();
    for _ in 0..depth.saturating_add(1) {
        closing.push_str("Q\n");
    }
    let written = |name: &[u8]| std::str::from_utf8(name).map(str::to_owned);
    for appearance in on_page {
        if let Some((name, _)) = &appearance.optional_content {
            closing.push_str("/OC /");
            closing.push_str(&written(name).map_err(|_| NAME_NOT_UTF8)?);
            closing.push_str(" BDC\n");
        }
        closing.push_str("q\n");
        if let Some((name, _)) = &appearance.blend {
            closing.push('/');
            closing.push_str(&written(name).map_err(|_| NAME_NOT_UTF8)?);
            closing.push_str(" gs\n");
        }
        closing.push_str(&placed(appearance.placement, &appearance.name)?);
        closing.push_str("Q\n");
        if appearance.optional_content.is_some() {
            closing.push_str("EMC\n");
        }
    }
    let closing =
        content_stream(closing.as_bytes()).ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
    Ok([(prepend_at, prepend), (closing_at, closing)])
}

/// Whether a page's `/Contents` states only references, which the array a relocation writes can
/// carry over.
///
/// §7.7.3.3's Table 31 admits a single stream or an array of them, and either may itself be an
/// object the entry refers to, so that the two new streams sit around the page's without a byte of
/// them moving ([`RelocatedPage::around`]). A page stating no `/Contents` drew nothing of its own.
pub(super) fn contents_are_references(document: &Document, original: &Object) -> bool {
    match (document.resolve(original), original) {
        (Object::Array(parts), _) => parts.iter().all(|part| part.as_reference().is_some()),
        (_, Object::Reference(_)) | (Object::Null, _) => true,
        _ => false,
    }
}

/// A page's content as this conversion writes it, or `None` where part of it does not decode.
///
/// §7.8.2 has the streams of a `/Contents` array read as one, and `as_drawn` balances a `q` the
/// last of them left open (ADR 9511): the depth a bracket closes is the depth of what is written.
pub(super) fn content_as_written(
    document: &Document,
    page: &pdf_model::Page,
    as_drawn: Option<&super::as_drawn::Drawn>,
) -> Option<Vec<u8>> {
    let parts = super::hexadecimal::contents_of(document, &page.dict);
    let Some(drawn) = as_drawn.filter(|drawn| parts.iter().any(|at| drawn.at.contains_key(at)))
    else {
        let (content, issues) = page.content_with_report(document);
        return issues.is_empty().then_some(content);
    };
    let mut content = Vec::new();
    for at in parts {
        let part = drawn
            .at
            .get(&at)
            .cloned()
            .unwrap_or_else(|| document.get(at));
        let data = document.decoded_stream_data(part.as_stream()?)?;
        // An array may name one stream any number of times, so the whole is bounded as the
        // reader that assembles a page's content bounds it.
        if content.len().saturating_add(data.len()) > document.limits().max_stream_len {
            return None;
        }
        content.extend_from_slice(&data);
        content.push(b'\n');
    }
    Some(content)
}

/// Why a chosen resource name is not valid UTF-8, which cannot happen for a name this program picks.
const NAME_NOT_UTF8: Because = Because::NotBuiltYet(
    "a resource name for a relocated appearance was not valid UTF-8, which a name this program \
     composes from ASCII cannot be",
);

/// A flate-encoded content stream holding exactly `data`.
pub(super) fn content_stream(data: &[u8]) -> Option<Object> {
    let encoded = flate_encode(data, COMPRESSION_LEVEL)?;
    let mut dict = Dictionary::new();
    dict.insert(
        Name::new(&b"Filter"[..]),
        Object::Name(Name::new(&b"FlateDecode"[..])),
    );
    dict.insert(
        Name::new(&b"Length"[..]),
        Object::Integer(i64::try_from(encoded.len()).ok()?),
    );
    Some(Object::Stream(std::sync::Arc::new(Stream {
        dict,
        data: encoded.into(),
        decryption_failed: false,
    })))
}

/// The names the closing stream uses, each under its resource category: every appearance under
/// `/XObject`, and its optional content and blend mode under `/Properties` and `/ExtGState`.
fn relocation_names(on_page: &[OnPage]) -> Vec<(&'static str, Name, Object)> {
    let mut names = Vec::new();
    for one in on_page {
        names.push((
            "XObject",
            Name::new(one.name.as_slice()),
            Object::Reference(one.appearance),
        ));
        if let Some((name, group)) = &one.optional_content {
            names.push(("Properties", Name::new(name.as_slice()), group.clone()));
        }
        if let Some((name, mode)) = &one.blend {
            names.push(("ExtGState", Name::new(name.as_slice()), blend_state(mode)));
        }
    }
    names
}

/// Table 57's graphics state parameter dictionary setting one blend mode and nothing else.
pub(super) fn blend_state(mode: &Name) -> Object {
    let mut dict = Dictionary::new();
    dict.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"ExtGState"[..])),
    );
    dict.insert(Name::new(&b"BM"[..]), Object::Name(mode.clone()));
    Object::Dictionary(dict)
}

/// A resource name nothing in the effective `category` already takes.
///
/// `base` first, then `base1`, `base2` and so on — so two appearances relocated onto one page get
/// names of their own. `taken` grows as each is chosen.
fn free_name(
    document: &Document,
    effective: &Dictionary,
    category: &str,
    base: &[u8],
    taken: &mut BTreeSet<Vec<u8>>,
) -> Vec<u8> {
    let existing = document.get_key(effective, category);
    let existing = existing.as_dict();
    let is_free = |name: &[u8], taken: &BTreeSet<Vec<u8>>| {
        !taken.contains(name)
            && existing
                .is_none_or(|dict| dict.get(std::str::from_utf8(name).unwrap_or("")).is_none())
    };
    if is_free(base, taken) {
        taken.insert(base.to_vec());
        return base.to_vec();
    }
    for suffix in 1..=u32::MAX {
        let mut candidate = base.to_vec();
        candidate.extend_from_slice(suffix.to_string().as_bytes());
        if is_free(&candidate, taken) {
            taken.insert(candidate.clone());
            return candidate;
        }
    }
    // Unreachable in practice: a page cannot name four billion resources. Fall back to the base name
    // rather than panicking, and a duplicate key the serializer would resolve to the last written.
    base.to_vec()
}

/// A form `XObject` drawing `appearance` as one transparency group, where its own dictionary states
/// no `/Group` that makes it one; `None` where it does.
///
/// ISO 32000-2 §12.5.5 composites every appearance as a group with the annotation's blend mode:
///
/// > If the appearance's stream dictionary does not contain a Group entry, it shall be treated as a
/// > non-isolated, non-knockout transparency group.
///
/// A form `Do` invokes is a group only where it says so (§11.6.6), and without one the mode would
/// apply to each of its objects in turn. So the group is written around the producer's stream
/// ([`group_around`]).
fn as_one_group(document: &Document, on_page: &OnPage) -> Result<Option<Object>, Because> {
    if is_a_group(document, on_page.appearance) {
        return Ok(None);
    }
    group_around(on_page.appearance, on_page.placement, on_page.rect).map(Some)
}

/// Whether the form `XObject` `form` states a `/Group` that makes it a transparency group.
pub(super) fn is_a_group(document: &Document, form: ObjectId) -> bool {
    document.get(form).as_stream().is_some_and(|form| {
        document
            .get_key(&form.dict, "Group")
            .as_dict()
            .is_some_and(|group| {
                document
                    .get_key(group, "S")
                    .as_name()
                    .is_some_and(|kind| kind.as_bytes() == b"Transparency")
            })
    })
}

/// A form `XObject` drawing the form `appearance`, placed by `placement`, as one transparency
/// group; the form is invoked and not copied.
///
/// The `/BBox` is the annotation's normalised `rect` widened by [`GROUP_MARGIN`]: the appearance's
/// own box is the clip, and this one cuts nothing it does not.
pub(super) fn group_around(
    appearance: ObjectId,
    placement: [f32; 6],
    rect: [f32; 4],
) -> Result<Object, Because> {
    let marks = placed(placement, PRESERVED_MARKS)?;
    let Some(Object::Stream(stream)) = compressed(&marks) else {
        return Err(Because::NotBuiltYet(NO_SPARE_OBJECT));
    };
    let mut dict = stream.dict.clone();
    let name = |value: &[u8]| Object::Name(Name::new(value));
    dict.insert(Name::new(&b"Type"[..]), name(b"XObject"));
    dict.insert(Name::new(&b"Subtype"[..]), name(b"Form"));
    let [left, bottom, right, top] = rect;
    dict.insert(
        Name::new(&b"BBox"[..]),
        Object::Array(
            [
                left - GROUP_MARGIN,
                bottom - GROUP_MARGIN,
                right + GROUP_MARGIN,
                top + GROUP_MARGIN,
            ]
            .into_iter()
            .map(|value| Object::Real(f64::from(value)))
            .collect(),
        ),
    );
    let mut group = Dictionary::new();
    group.insert(Name::new(&b"S"[..]), name(b"Transparency"));
    dict.insert(Name::new(&b"Group"[..]), Object::Dictionary(group));
    let mut xobjects = Dictionary::new();
    xobjects.insert(Name::new(PRESERVED_MARKS), Object::Reference(appearance));
    let mut resources = Dictionary::new();
    resources.insert(Name::new(&b"XObject"[..]), Object::Dictionary(xobjects));
    dict.insert(Name::new(&b"Resources"[..]), Object::Dictionary(resources));
    Ok(Object::Stream(std::sync::Arc::new(Stream {
        dict,
        data: stream.data.clone(),
        decryption_failed: false,
    })))
}

/// How far [`group_around`]'s box stands outside the annotation's rectangle, in default user space
/// units: enough that no rounding of either box brings the outer clip onto the inner one.
const GROUP_MARGIN: f32 = 1.0;

/// The matrix that moves nothing, for a form whose own content does the placing.
const IDENTITY: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// The four operators invoking the form `name` binds under `placement`: `q`, `cm`, `Do`, `Q`.
fn placed(placement: [f32; 6], name: &[u8]) -> Result<String, Because> {
    let mut content = String::from("q\n");
    for value in placement {
        content.push_str(&widened_operand(value)?);
        content.push(' ');
    }
    content.push_str("cm\n/");
    content.push_str(std::str::from_utf8(name).map_err(|_| NAME_NOT_UTF8)?);
    content.push_str(" Do\nQ\n");
    Ok(content)
}

/// Builds one page's relocation from the appearances that land on it.
///
/// `depth` is what the content the page keeps leaves open. This assembles the two streams and the
/// names they use, and hands back the [`RelocatedPage`] the rewrite applies plus the objects the
/// walk adds. `doc/adr/1123`.
pub(super) fn relocate_a_page(
    document: &Document,
    depth: usize,
    mut on_page: Vec<OnPage>,
    spare: &mut Spare,
) -> Result<(RelocatedPage, Vec<(ObjectId, Object)>), Because> {
    let mut groups = Vec::new();
    for one in on_page.iter_mut().filter(|one| one.blend.is_some()) {
        if let Some(group) = as_one_group(document, one)? {
            let at = spare
                .take(document)
                .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
            groups.push((at, group));
            // The group's own content places the producer's stream, in the page's own space.
            one.appearance = at;
            one.placement = IDENTITY;
        }
    }
    let streams = relocation_streams(document, depth, &on_page, spare)?;
    let [(prepend, _), (closing, _)] = &streams;
    let relocated = RelocatedPage {
        prepend: *prepend,
        closing: *closing,
        names: relocation_names(&on_page),
    };
    let mut written = Vec::from(streams);
    written.extend(groups);
    Ok((relocated, written))
}

/// How the appended pages are laid out, in the one sentence the report carries.
///
/// `doc/adr/1014` section 5's fourth bullet: *a page was appended, carrying this, from there,
/// placed so*. The first two are [`Preserved::subject`] and [`Preserved::pages`]; this is the
/// third, and `doc/adr/1025` section 4 is where each choice in it is argued.
pub(super) const PLACEMENT: &str = "set verbatim at 9 units on 12, inside a margin of one inch \
     (or an eighth of the page where the page is smaller than that makes sense) on a page the size \
     of this document's first page, in the order the source states it; long lines are broken at \
     the measure, and a byte-order mark and the whitespace-only lines at the end of the content \
     are not set";

/// How a page of preserved marks is laid out, which is to say: it is not laid out at all.
///
/// The other half of `doc/adr/1014` section 5's fourth bullet, for the content that already had a
/// place. Every number on such a page is the producer's or ISO 32000-2 §12.5.5's, which is what
/// makes this remedy the smallest one that keeps the marks.
pub const PLACEMENT_OF_MARKS: &str = "invoked as the form XObject it is, under the matrix \
     ISO 32000-2 §12.5.5 computes from the annotation's own Rect, BBox and Matrix, on a page \
     stating the MediaBox, CropBox and Rotate of the page the annotation was on — so the \
     marks are the producer's bytes at the producer's coordinates, and nothing about the page is \
     this program's choice";

/// What an operator agrees to when a `preserve` remedy keeps an annotation's marks.
///
/// **A second sentence and not a variant of the first**, because this site's `preserve` does not
/// keep everything: the annotation itself has to go, ISO 19005 having no place for its subtype,
/// and the sound, movie, rendition or 3D artwork it named goes with it. What is kept is the
/// *marks*, which is the part of it a reader was looking at. An operator told only the sentence
/// below would think nothing had been lost. `doc/adr/1099`, and `doc/adr/1123` for the two places
/// the marks may end up.
pub const PRESERVED_MARKS_AS_A_PAGE: &str = "the annotation itself is gone — ISO 19005 admits no \
     annotation of its subtype — and so is the sound, movie, rendition or 3D artwork it named. \
     What is kept is what it drew: the producer's own appearance stream, put back where \
     ISO 32000-2 §12.5.5 had it — onto the producer's own page where nothing forbids it and onto \
     a page this conversion appended otherwise — at the coordinates and the size the producer \
     gave it";

/// How marks drawn into the picture of their page are placed: the one step before a mark is lost
/// (ADR 9871).
pub const PLACEMENT_IN_A_PICTURE: &str = "drawn into the picture its page is kept as, where the \
     window had it, because the page could not keep it as content and no appended page could carry it";

/// How a page of the producer's own marks is placed, in the one sentence the report carries.
///
/// The relocation construction `doc/adr/1123` builds: no page is composed and no layout choice is
/// made. The producer's own operators keep their place; a `q` before them and a closing stream
/// after, §12.5.5's own matrix, and the appearance the closing stream invokes, are all that is
/// added — none of it a mark.
pub const PLACEMENT_ON_PAGE: &str = "invoked as the form XObject it is, under the matrix \
     ISO 32000-2 §12.5.5 computes from the annotation's own Rect, BBox and Matrix, on the \
     producer's own page — the producer's operators kept where they were, a q before them and a \
     closing stream after, so ISO 32000-2 §8.4.2's balance holds across the page's Contents and \
     the marks draw where they drew before";

/// Why a producer's content cannot take a `q` before it and a closing stream after.
///
/// **§8.4.2's balance, read as a refusal.** "Occurrences of the q and Q operators shall be
/// balanced within a given content stream (or within the sequence of streams specified in a page
/// dictionary's Contents array)." A producer that pops further than it pushes has a `Q` with no
/// matching `q`, and the prepended `q` would be what that `Q` restores — so every mark after it
/// would draw under a state this conversion introduced. The marks go onto an appended page instead.
pub(super) const UNBALANCED_PRODUCER: &str = "the producer's own content pops the graphics state \
     further than it pushes it (a Q with no matching q, which ISO 32000-2 §8.4.2 forbids), so a q \
     prepended to it would be what that Q restores and the marks after it would draw under a \
     state this conversion introduced";

/// Why a producer's content is too deeply nested for a `q` before it.
///
/// ISO 32000-1:2008 Annex C Table C.1 gives an implementation limit of 28 on `q`/`Q` nesting (ISO
/// 32000-2 prints no such table), and ISO 19005-2 section 6.1.13 holds a file to it. The `q` written
/// before the producer's operators is one level more under every state they save.
pub(super) const PRODUCER_TOO_DEEP: &str = "the producer's own content nests the graphics state \
     to ISO 32000-1:2008 Annex C Table C.1's implementation limit of 28, or past it, so the q this \
     conversion would write before it is one more than the limit";

/// Why a page whose `/Contents` is not referenced indirectly cannot be relocated onto.
///
/// §7.7.3.3's Table 31 requires `/Contents` to be an indirect reference or an array of them, so a
/// relocation flattens the one shape into the other and adds its two streams by reference without
/// touching a producer's byte. An array holding a part it does not refer to, or an entry that is
/// neither shape, is one this construction cannot wrap, so the marks go onto an appended page.
pub(super) const CONTENTS_NOT_REFERENCED: &str = "the producer's page states its own /Contents as \
     something other than the indirect reference or array of references ISO 32000-2 \
     §7.7.3.3's Table 31 requires, so this construction cannot wrap it without rewriting a \
     producer's bytes";

/// Why a page a remaining annotation covers cannot take the marks in its content.
///
/// §12.5.5 composites an appearance "with a backdrop consisting of the page content along with any
/// previously painted annotations", so marks moved into the content go under every annotation that
/// stays. An annotation painted before these marks was under them, and over them it would hide what
/// the screen showed, so the marks go onto an appended page. The standard states no painting order
/// among annotations; the order is this viewer's, the page's own list (ADR 9871).
pub(super) const REMAINING_ANNOTATION_OVER_THE_MARKS: &str = "a remaining, unhidden annotation's \
     rectangle overlaps where these marks would land, and the page lists it before the annotation \
     they are of, so it was painted under them — in the page's content they would come to lie \
     under it";

/// Why marks nobody compared with what stays on their page are not in its content.
///
/// Each is compared with every remaining annotation painted before it, which is a product a document
/// chooses; past the bound on it the marks are kept where nothing can lie over them.
pub(super) const TOO_MANY_ANNOTATIONS_TO_COMPARE: &str = "the document lists more pairs of a \
     removed and a remaining annotation than this conversion compares, so whether these marks \
     would come to lie under a remaining one is not known";

/// ISO 32000-1:2008 Annex C Table C.1's implementation limit on `q`/`Q` nesting.
///
/// ISO 32000-2 prints no such table, so the bound is the 2008 edition's and is cited as its, and it
/// binds a file only at a target whose part repeats it ([`limits_bind`]). The
/// closing stream issues `depth + 1` `Q` operators, and a `depth` past this is
/// [`PRODUCER_TOO_DEEP`].
const NESTING_LIMIT: usize = 28;

/// What an operator agrees to when a `preserve` remedy appends a page.
///
/// **The sentence a person is owed**, and it is deliberately not an apology: nothing is lost and
/// nothing is invented, and what changes is *where* the content is and what a reader has to do to
/// get at it (`doc/rfc/0007` section 2.1). A reader of the archive meets the packet as pages at
/// the end of the document rather than as metadata a tool reads.
pub const PRESERVED_AS_A_PAGE: &str = "this content is the document's own, kept on a page this \
     conversion composed because the target would not hold it where it was";

/// The `xmpMM:History` parameters recording every appended page, where any were appended.
///
/// `doc/adr/1014` section 5: the fact that part of an archive is a page this converter composed
/// belongs in the *file*, not only in a report somebody may not have kept. The sentence is
/// [`PRESERVED_AS_A_PAGE`] verbatim, followed by what was preserved and where it now is.
pub(super) fn preserved_history(rows: &[Preserved]) -> Option<String> {
    use std::fmt::Write as _;
    if rows.is_empty() {
        return None;
    }
    let mut out = format!("{PRESERVED_AS_A_PAGE}: ");
    for (index, row) in rows.iter().enumerate() {
        if index > 0 {
            out.push_str("; ");
        }
        let _ = write!(
            out,
            "{} is on page(s) {} of this document, answering {}, {}{}",
            row.subject,
            row.pages
                .iter()
                .map(|page| page.saturating_add(1).to_string())
                .collect::<Vec<_>>()
                .join(", "),
            row.site,
            row.placement,
            match &row.face {
                SetIn::NoText => String::new(),
                SetIn::TheDocumentsOwnFace => ", in a face this document itself embeds".to_owned(),
                SetIn::AFaceThisProgramShips(face) =>
                    format!(", in {face}, a face this program embedded for it"),
            }
        );
        // The loss is named where the page is, so the file itself says which of its pages a
        // reader by structure passes over (`doc/adr/3509`).
        if row.outside_the_tree {
            let _ = write!(
                out,
                ", standing outside the structure tree as an artifact (ISO 32000-2 \u{a7}14.8.2.2.2), \
                 losing {}",
                super::Loss::TaggingOfPreservedMarks.word()
            );
        }
    }
    Some(out)
}

/// The size an appended page takes, as a reader sees the document's first page.
///
/// **A documented choice** (`doc/adr/1025` section 4): the page a reader reaches by turning past
/// the last one should be the size of the page they were looking at, so the crop box of the
/// document's first page is taken, turned by that page's own `/Rotate` where it turns, and
/// reduced to a width and a height at the origin. The appended page states its own box rather
/// than inheriting one, which is why the origin can be dropped.
fn the_size_of_the_page_a_reader_has_been_looking_at(
    tree: &Pages<'_>,
) -> Result<(f32, f32), Because> {
    let first = tree
        .get(0)
        .ok_or(Because::NotBuiltYet(NO_PAGE_TO_MEASURE))?;
    if first.substituted_media_box.is_some() {
        return Err(Because::NotBuiltYet(NO_PAGE_TO_MEASURE));
    }
    let [x0, y0, x1, y1] = first.crop_box;
    let (width, height) = ((x1 - x0).abs(), (y1 - y0).abs());
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return Err(Because::NotBuiltYet(NO_PAGE_TO_MEASURE));
    }
    // §7.7.3.3's `/Rotate` is "the number of degrees by which the page shall be rotated clockwise
    // when displayed", so a quarter turn exchanges what a reader sees as width and height.
    if first.rotate % 180 == 90 {
        return Ok((height, width));
    }
    Ok((width, height))
}

/// A face the document itself embeds that can set every character of the text.
///
/// The population is every font object the document's own pages name in their resources, in
/// object order so that the answer is the document's rather than the walk's. Four conditions, and
/// each is a property a preserved page needs rather than a preference:
///
/// - the font **states a `/ToUnicode` `CMap`** that says what each code it is asked for means,
///   because text nobody can extract is not preserved text;
/// - the document **embeds its program** ([`LoadedFont::is_substituted`] is false), so that the
///   glyphs on the page are the file's own rather than this machine's;
/// - it **can be addressed by character** ([`LoadedFont::code_for`]), which is the inverse of the
///   mapping a page's own text already goes through;
/// - it has **a glyph and a positive advance for every character** the content holds — a font
///   without one would draw `.notdef`, which ISO 19005-2 section 6.2.11.8 forbids outright.
fn a_face_the_document_carries(document: &Document, text: &str) -> Option<Face> {
    let wanted: BTreeSet<char> = text.chars().filter_map(set_as).collect();
    for at in font_objects(document) {
        let Some(dict) = document.get(at).as_dict().cloned() else {
            continue;
        };
        if document
            .get_key(&dict, "Subtype")
            .as_name()
            .and_then(|name| name.as_str())
            == Some("Type3")
        {
            // A Type 3 font's glyphs are content streams with resources of their own, and the
            // page would have to carry those too. Out of scope rather than impossible.
            continue;
        }
        if document.get_key(&dict, "ToUnicode").as_stream().is_none() {
            continue;
        }
        let unicode = pdf_font::to_unicode(document, &dict);
        let Ok(font) = LoadedFont::load(document, &dict, "preserved") else {
            continue;
        };
        if font.is_substituted() || !font.addresses_characters() {
            continue;
        }
        let mut codes = BTreeMap::new();
        let complete = wanted.iter().all(|character| {
            let Some(code) = font.code_for(*character) else {
                return false;
            };
            if unicode.char_for(code.value()) != Some(*character) {
                return false;
            }
            // The map may stand on one of Adobe's (§9.10.3), which names far more characters than a
            // subset holds glyphs for.
            if font
                .glyph_index(code)
                .is_none_or(|glyph| glyph == pdf_font::NOTDEF_GLYPH)
            {
                return false;
            }
            let advance = font.advance(code);
            if !advance.is_finite() || advance <= 0.0 {
                return false;
            }
            codes.insert(*character, (code_bytes(code), advance));
            true
        });
        if complete {
            return Some(Face {
                at,
                written: Vec::new(),
                embedded: None,
                codes,
            });
        }
    }
    None
}

/// The character a face draws for one of the content, or `None` where it draws none.
///
/// The face search and the layout both ask this, so a face is asked for what the page sets and for
/// nothing else. A horizontal tab is set as a space: no text face has a glyph of its own for it.
///
/// Five are not drawn, and each for a reason rather than for convenience. **A line feed and a carriage
/// return are the break between two lines** and are set as one: §7.2.3's Table 1 makes both of
/// them white-space characters and says what a pair of them is: "\[t]he CARRIAGE RETURN (0Dh) and
/// LINE FEED (0Ah) characters, also called newline characters, shall be treated as end-of-line
/// (EOL) markers. The combination of a CARRIAGE RETURN followed immediately by a LINE FEED shall
/// be treated as one EOL marker." So a packet a producer wrote with CRLF states one break rather
/// than a break and a character. **A form feed is the break between two pages** and is set as one
/// (`doc/adr/11652`). A byte-order mark is what ISO 16684-1 puts at the head of
/// an XMP packet to say how the packet is encoded — every packet this remedy is asked about starts
/// with one — and it marks the bytes rather than saying anything in them; no text face has a glyph
/// for it, and setting it would put a `.notdef` on the page, which ISO 19005-2 section 6.2.11.8
/// forbids. Its reversal, U+FFFE, is the same fact read the other way round.
///
/// **The carriage return is the byte-order mark's argument, and the face search and the layout
/// have to agree about it.** [`wrapped`] trims the end of every line it splits, so a CRLF packet
/// never *sets* a carriage return — a face search that demanded a glyph for one would refuse a
/// document over a character no page was going to carry, which is what it did to both of the
/// corpus documents this remedy refused (`doc/adr/1163` section 8).
fn set_as(character: char) -> Option<char> {
    match character {
        '\n' | '\r' | '\u{c}' | '\u{feff}' | '\u{fffe}' => None,
        '\t' => Some(' '),
        other => Some(other),
    }
}

/// Every font object the document's pages name, in object order.
fn font_objects(document: &Document) -> Vec<ObjectId> {
    let tree = Pages::new(document);
    let mut out: BTreeSet<ObjectId> = BTreeSet::new();
    for page in tree.every().into_iter().flatten() {
        let Some(fonts) = document.get_key(&page.resources, "Font").as_dict().cloned() else {
            continue;
        };
        for (_, value) in fonts.iter() {
            if let Some(at) = value.as_reference() {
                out.insert(at);
            }
            if out.len() >= MOST_FONTS {
                return out.into_iter().collect();
            }
        }
    }
    out.into_iter().collect()
}

/// The bytes one code occupies in a string, most significant first (§9.7.6.2).
fn code_bytes(code: pdf_font::Code) -> Vec<u8> {
    let length = usize::from(code.length()).clamp(1, 4);
    code.value().to_be_bytes()[4_usize.saturating_sub(length)..].to_vec()
}

/// The face the preserved text is set in, and the bytes and advance each character takes.
///
/// **Two sources, in this order, and the order is the whole of the argument.** A face the
/// *document* embeds puts nothing on the page that did not come from the file, which is
/// `doc/adr/1014`'s rule read as strictly as it can be read; a face *this program* ships is what
/// ADR 1014 section 5 contemplates where the document has none — "for text, a face, which must be
/// embedded under every target, and which `A47`'s permission and condition already govern" — and
/// `A47`'s condition is that what was embedded is reported, which [`Preserved::face`] is.
struct Face {
    /// The font dictionary the appended page's resources name, in the source's numbering.
    at: ObjectId,
    /// The objects this conversion adds for it, where it is a face this program ships.
    written: Vec<(ObjectId, Object)>,
    /// The face embedded, for the report, where this conversion embedded one.
    embedded: Option<&'static str>,
    /// The string bytes and the advance in ems, by character.
    codes: BTreeMap<char, (Vec<u8>, f32)>,
}

impl Face {
    /// One line's bytes, where every character of it has a code.
    fn encode(&self, line: &[char]) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        for character in line {
            out.extend_from_slice(&self.codes.get(character)?.0);
        }
        Some(out)
    }

    /// What one character advances the text position at [`SIZE`].
    fn advance(&self, character: char) -> Option<f32> {
        Some(self.codes.get(&character)?.1 * SIZE)
    }
}

/// The face this program ships, embedded for a document that carries none this can set text in.
///
/// **`doc/adr/1014` section 5 and `doc/questions/A47`.** The amendment names a face as one of the
/// placement choices an appended page makes, and `A47` is the standing permission to embed one of
/// the faces this program ships — with its standing condition, that what was embedded is reported.
/// Nothing about the *content* comes from outside the file; what comes from outside is the shape
/// of the letters, which is the same thing the margin and the type size are: a choice this
/// program makes and writes down.
///
/// Four objects are written: §9.6.2's font dictionary, §9.8's descriptor, the program itself under
/// §9.9's Table 124 `/FontFile2`, and a `/ToUnicode` `CMap` so the preserved text can be extracted
/// as text — which is the point of preserving it.
fn a_face_this_program_ships(document: &Document, text: &str, spare: &mut Spare) -> Option<Face> {
    // The request is derived from a dictionary naming §9.6.2.2's `/Helvetica`, which is how this
    // program's own table answers *which shipped face* — and the dictionary written into the file
    // below names the face that answer produced, never Helvetica, because the file has to say what
    // its bytes are.
    let mut asked = Dictionary::new();
    asked.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Font"[..])),
    );
    asked.insert(
        Name::new(&b"Subtype"[..]),
        Object::Name(Name::new(&b"TrueType"[..])),
    );
    asked.insert(
        Name::new(&b"BaseFont"[..]),
        Object::Name(Name::new(&b"Helvetica"[..])),
    );
    let wanted: BTreeSet<char> = text.chars().filter_map(set_as).collect();
    let by_character = encoded_by_name(&wanted)?;
    asked.insert(Name::new(&b"Encoding"[..]), by_character.encoding.clone());
    let shipped = pdf_font::standard::shipped_face(document, &asked, "preserved").ok()?;
    if shipped.format != pdf_font::substitute::Format::Sfnt {
        // Table 124 admits a `glyf`-based sfnt under a `/TrueType` dictionary and nothing else,
        // and the descriptor written below is an sfnt's. A CFF face would need a `/Type1`
        // dictionary and its own reader, which no shipped sans-serif face needs today.
        return None;
    }
    let metrics = SfntMetrics::of(shipped.program)?;
    let mut codes = BTreeMap::new();
    let mut used = BTreeMap::new();
    for character in wanted {
        let code = *by_character.codes.get(&character)?;
        let glyph = shipped.glyph(code)?;
        if glyph == 0 {
            // §9.6.5.2 sends a code with no glyph to `.notdef`, and both parts' `.notdef` clause
            // forbids a conforming file from showing it.
            return None;
        }
        let advance = pdf_font::restate::advance(shipped.program, shipped.format, glyph)?;
        if !advance.is_finite() || advance <= 0.0 {
            return None;
        }
        codes.insert(character, (vec![code], advance));
        used.insert(code, (character, advance));
    }
    let (&first, _) = used.first_key_value()?;
    let (&last, _) = used.last_key_value()?;
    let descriptor = spare.take(document)?;
    let program = spare.take(document)?;
    let unicode = spare.take(document)?;
    let at = spare.take(document)?;
    let face = Face {
        at,
        written: vec![
            (
                at,
                font_dictionary(
                    &metrics,
                    (descriptor, unicode),
                    by_character.encoding,
                    (first, last),
                    &used,
                ),
            ),
            (descriptor, descriptor_dictionary(&metrics, program)),
            (program, program_stream(shipped.program)?),
            (unicode, unicode_map(&used)?),
        ],
        embedded: Some(shipped.describe()),
        codes,
    };
    Some(face)
}

/// The encoding the shipped face is set under, and the code it gives each character to be set.
struct EncodedByName {
    /// `/WinAnsiEncoding` by name, or an encoding dictionary over it with a `/Differences` array.
    encoding: Object,
    /// The code each character is shown with.
    codes: BTreeMap<char, u8>,
}

/// Codes for every character of `wanted`: the one `/WinAnsiEncoding` gives it where it gives one,
/// and otherwise a code no character of `wanted` takes, named in a `/Differences` array by the
/// glyph name the Adobe Glyph List gives the character (`doc/adr/2677`).
///
/// **The route is ISO 32000-2 §9.6.5.4's own, and ISO 19005 names it.** A nonsymbolic TrueType
/// font whose encoding is a dictionary has its codes mapped to glyph names through the
/// `/BaseEncoding` and the `/Differences`, each name to a Unicode value through the Adobe Glyph
/// List, and that value to a glyph through the program's (3,1) `cmap` subtable — so a character
/// the face draws and the encoding does not name is reachable by naming it. ISO 19005-2 section
/// 6.2.11.6 and ISO 19005-4 section 6.2.10.6 admit exactly this: `/WinAnsiEncoding` as the base,
/// and a `/Differences` array whose every name the Adobe Glyph List lists, over a program with a
/// (3,1) subtable. §9.6.5.4's guideline that a nonsymbolic font state no `/Differences` is a
/// *should*, and its NOTE 2's Type 0 route is the alternative ADR 2677 weighs.
///
/// `None` where a character has neither a `/WinAnsiEncoding` code nor a name the list holds — a `uniXXXX`
/// name is computed from the value rather than listed — or where the characters outnumber the
/// codes. Code 32 is never reassigned, because §9.3.3 applies word spacing to it alone.
fn encoded_by_name(wanted: &BTreeSet<char>) -> Option<EncodedByName> {
    let win_ansi = win_ansi_codes();
    let mut codes = BTreeMap::new();
    let mut named = Vec::new();
    for character in wanted {
        match win_ansi.get(character) {
            Some(code) => {
                codes.insert(*character, *code);
            }
            None => named.push((*character, listed_glyph_name(*character)?)),
        }
    }
    if named.is_empty() {
        return Some(EncodedByName {
            encoding: Object::Name(Name::new(&b"WinAnsiEncoding"[..])),
            codes,
        });
    }
    let taken: BTreeSet<u8> = codes.values().copied().collect();
    let mut free = (1..=u8::MAX).filter(|code| *code != b' ' && !taken.contains(code));
    let mut differences = Vec::new();
    for (character, name) in named {
        let code = free.next()?;
        differences.push(Object::Integer(code.into()));
        differences.push(Object::Name(Name::new(name.as_bytes())));
        codes.insert(character, code);
    }
    let mut encoding = Dictionary::new();
    encoding.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Encoding"[..])),
    );
    encoding.insert(
        Name::new(&b"BaseEncoding"[..]),
        Object::Name(Name::new(&b"WinAnsiEncoding"[..])),
    );
    encoding.insert(
        Name::new(&b"Differences"[..]),
        Object::Array(differences.into()),
    );
    Some(EncodedByName {
        encoding: Object::Dictionary(encoding),
        codes,
    })
}

/// The glyph name the Adobe Glyph List itself lists for a character, where it lists one.
///
/// `pdf_font::encoding::glyph_name` answers a character the list does not hold with the
/// `uniXXXX` form computed from its value, which ISO 19005-2 section 6.2.11.6 does not admit in a
/// `/Differences` array: the name has to be one the list holds, so it is read back through the
/// list and a computed form is refused.
fn listed_glyph_name(character: char) -> Option<String> {
    let name = pdf_font::encoding::glyph_name(character)?;
    let computed = name
        .strip_prefix("uni")
        .or_else(|| name.strip_prefix('u'))
        .is_some_and(|digits| {
            !digits.is_empty() && digits.chars().all(|digit| digit.is_ascii_hexdigit())
        });
    (!computed && pdf_font::encoding::character_for(&name) == Some(character)).then_some(name)
}

/// The character each `/WinAnsiEncoding` code selects, inverted.
///
/// Annex D.2's table, read backwards: §9.6.5's route from a code to a glyph goes through the
/// encoding's glyph *name*, and the Adobe Glyph List is what turns that name into a character. A
/// code is kept only where the round trip answers, so a character here is one this encoding can
/// actually address.
fn win_ansi_codes() -> BTreeMap<char, u8> {
    let mut out = BTreeMap::new();
    for code in 0..=u8::MAX {
        let name = pdf_font::encoding::BaseEncoding::WinAnsi.glyph_name(code);
        if name.is_empty() {
            continue;
        }
        if let Some(character) = pdf_font::encoding::character_for(name) {
            out.entry(character).or_insert(code);
        }
    }
    out
}

/// The numbers §9.8.1's Table 122 asks of a descriptor, read off the program's own tables.
struct SfntMetrics {
    /// The PostScript name the `name` table states, which `/BaseFont` and `/FontName` carry.
    name: String,
    /// The design units in one em, which every other number here is scaled by.
    units: f32,
    /// `head`'s glyph bounding box, in design units.
    bbox: [i16; 4],
    /// `hhea`'s ascender and descender, in design units.
    extent: (i16, i16),
    /// `OS/2`'s capital height, in design units.
    cap_height: i16,
    /// `post`'s italic angle, in degrees.
    italic_angle: f32,
}

impl SfntMetrics {
    /// Reads them, or `None` where the program states no table this needs.
    fn of(program: &[u8]) -> Option<Self> {
        let tables = sfnt_tables(program)?;
        let head = tables.get(&b"head"[..]).copied()?;
        let hhea = tables.get(&b"hhea"[..]).copied()?;
        let os2 = tables.get(&b"OS/2"[..]).copied()?;
        let post = tables.get(&b"post"[..]).copied()?;
        let units = f32::from(be_u16(program, head, 18)?);
        if units <= 0.0 {
            return None;
        }
        // `OS/2` states `sCapHeight` from version 2 onwards and this descriptor needs it; a face
        // whose table is older is one this cannot describe, and describing it by measuring a
        // glyph would be this program's estimate rather than the face's own statement.
        if be_u16(program, os2, 0)? < 2 {
            return None;
        }
        Some(Self {
            name: postscript_name(program, tables.get(&b"name"[..]).copied()?)?,
            units,
            bbox: [
                be_i16(program, head, 36)?,
                be_i16(program, head, 38)?,
                be_i16(program, head, 40)?,
                be_i16(program, head, 42)?,
            ],
            extent: (be_i16(program, hhea, 4)?, be_i16(program, hhea, 6)?),
            cap_height: be_i16(program, os2, 88)?,
            // `post`'s italic angle is a 16.16 fixed-point number of degrees.
            italic_angle: f32::from(be_i16(program, post, 4)?),
        })
    }

    /// One design-unit measurement in the thousandths of an em a descriptor states.
    fn thousandths(&self, units: i16) -> i64 {
        thousandths(f32::from(units) * 1000.0 / self.units)
    }
}

/// One measurement rounded to the whole number a font dictionary states it as.
///
/// Every value this rounds comes from a font program's own tables scaled by its em, so it is a
/// small number by construction; the clamp is what makes that a property of the code rather than
/// of the input, for a program whose tables say something absurd.
fn thousandths(value: f32) -> i64 {
    if !value.is_finite() {
        return 0;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "clamped to a range i64 holds exactly, one line above"
    )]
    let rounded = value.round().clamp(-1.0e6, 1.0e6) as i64;
    rounded
}

/// The sfnt table directory: each tag, and where its table starts and how long it is.
///
/// The format this reads is stated in the base standard's own §9.9 and in the sfnt specification
/// it points to: `numTables` at offset 4, then sixteen bytes a table — tag, checksum, offset,
/// length — from offset 12.
fn sfnt_tables(program: &[u8]) -> Option<BTreeMap<Vec<u8>, usize>> {
    let count = usize::from(be_u16(program, 0, 4)?);
    let mut out = BTreeMap::new();
    for index in 0..count {
        let at = 12_usize.checked_add(index.checked_mul(16)?)?;
        let tag = program.get(at..at.checked_add(4)?)?.to_vec();
        let offset = usize::try_from(be_u32(program, at, 8)?).ok()?;
        if offset >= program.len() {
            return None;
        }
        out.insert(tag, offset);
    }
    Some(out)
}

/// The PostScript name the `name` table states, which is name ID 6.
///
/// Two of the three storage formats a `name` table uses reach a Latin name: platform 3 (Windows)
/// stores it as UTF-16BE and platform 1 (Macintosh) as one byte a character, and the PostScript
/// name is ASCII in both. A name that is not ASCII is not one, and `None` leaves the face unused
/// rather than guessed at.
fn postscript_name(program: &[u8], table: usize) -> Option<String> {
    let count = usize::from(be_u16(program, table, 2)?);
    let strings = table.checked_add(usize::from(be_u16(program, table, 4)?))?;
    for index in 0..count {
        let at = table.checked_add(6)?.checked_add(index.checked_mul(12)?)?;
        if be_u16(program, at, 6)? != 6 {
            continue;
        }
        let platform = be_u16(program, at, 0)?;
        let length = usize::from(be_u16(program, at, 8)?);
        let offset = strings.checked_add(usize::from(be_u16(program, at, 10)?))?;
        let bytes = program.get(offset..offset.checked_add(length)?)?;
        let name: String = match platform {
            3 => bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| char::from(pair.get(1).copied().unwrap_or(0)))
                .collect(),
            1 => bytes.iter().map(|byte| char::from(*byte)).collect(),
            _ => continue,
        };
        if !name.is_empty() && name.is_ascii() && name.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Some(name);
        }
    }
    None
}

/// A big-endian `uint16` at a table's offset.
fn be_u16(bytes: &[u8], table: usize, at: usize) -> Option<u16> {
    let at = table.checked_add(at)?;
    let pair = bytes.get(at..at.checked_add(2)?)?;
    Some(u16::from_be_bytes([
        pair.first().copied()?,
        pair.get(1).copied()?,
    ]))
}

/// A big-endian `int16` at a table's offset.
fn be_i16(bytes: &[u8], table: usize, at: usize) -> Option<i16> {
    #[expect(
        clippy::cast_possible_wrap,
        reason = "the two readings are the same bytes; the sfnt format states which tables hold \
                  which, and this is the signed one"
    )]
    Some(be_u16(bytes, table, at)? as i16)
}

/// A big-endian `uint32` at a table's offset.
fn be_u32(bytes: &[u8], table: usize, at: usize) -> Option<u32> {
    let at = table.checked_add(at)?;
    let four = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes([
        four.first().copied()?,
        four.get(1).copied()?,
        four.get(2).copied()?,
        four.get(3).copied()?,
    ]))
}

/// §9.6.2's font dictionary for the face this conversion embeds.
fn font_dictionary(
    metrics: &SfntMetrics,
    (descriptor, unicode): (ObjectId, ObjectId),
    encoding: Object,
    (first, last): (u8, u8),
    used: &BTreeMap<u8, (char, f32)>,
) -> Object {
    let mut widths = Vec::new();
    for code in first..=last {
        // §9.6.2.1 indexes `/Widths` by code from `/FirstChar`, so a code between the two that
        // this page never shows still needs an entry. Its width is zero, which is what
        // `/MissingWidth`'s own default says about a code the font does not measure — and no mark
        // depends on it, because nothing on the page uses it.
        let advance = used
            .get(&code)
            .map_or(0.0, |(_, advance)| *advance * 1000.0);
        widths.push(Object::Integer(thousandths(advance)));
    }
    let mut dict = Dictionary::new();
    dict.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Font"[..])),
    );
    dict.insert(
        Name::new(&b"Subtype"[..]),
        Object::Name(Name::new(&b"TrueType"[..])),
    );
    dict.insert(
        Name::new(&b"BaseFont"[..]),
        Object::Name(Name::new(metrics.name.as_bytes())),
    );
    dict.insert(Name::new(&b"FirstChar"[..]), Object::Integer(first.into()));
    dict.insert(Name::new(&b"LastChar"[..]), Object::Integer(last.into()));
    dict.insert(Name::new(&b"Widths"[..]), Object::Array(widths.into()));
    dict.insert(
        Name::new(&b"FontDescriptor"[..]),
        Object::Reference(descriptor),
    );
    dict.insert(Name::new(&b"Encoding"[..]), encoding);
    dict.insert(Name::new(&b"ToUnicode"[..]), Object::Reference(unicode));
    Object::Dictionary(dict)
}

/// §9.8.1's Table 122 descriptor, every number of it read off the program.
///
/// **`/StemV` is stated as zero, and that is the standard's own word rather than a gap.** Table
/// 122 defines the entry as "\[t]he thickness measured horizontally, of the dominant vertical
/// stems of glyphs in the font", and then: "A value of 0 indicates an unknown stem thickness."
/// This program has not measured the face's stems, so nought is what is true of its knowledge;
/// any other number would be an invention. A face whose program states its stem — a Compact Font
/// Format Private DICT's `StdVW` — is described with that instead, which is what the descriptor
/// written for a standard font that stated none does (`doc/adr/2146`).
///
/// `/Flags` is 32, which §9.8.2's Table 123 makes bit position 6, *Nonsymbolic*: the face is set
/// with `/WinAnsiEncoding`, whose characters are the standard Latin set that bit is about, or with
/// a `/Differences` array over it, whose names §9.6.5.4 reads only for a font this bit marks
/// nonsymbolic (`doc/adr/2677`).
fn descriptor_dictionary(metrics: &SfntMetrics, program: ObjectId) -> Object {
    let mut dict = Dictionary::new();
    dict.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"FontDescriptor"[..])),
    );
    dict.insert(
        Name::new(&b"FontName"[..]),
        Object::Name(Name::new(metrics.name.as_bytes())),
    );
    dict.insert(Name::new(&b"Flags"[..]), Object::Integer(32));
    dict.insert(
        Name::new(&b"FontBBox"[..]),
        Object::Array(
            metrics
                .bbox
                .iter()
                .map(|side| Object::Integer(metrics.thousandths(*side)))
                .collect(),
        ),
    );
    dict.insert(
        Name::new(&b"ItalicAngle"[..]),
        Object::Real(f64::from(metrics.italic_angle)),
    );
    dict.insert(
        Name::new(&b"Ascent"[..]),
        Object::Integer(metrics.thousandths(metrics.extent.0)),
    );
    dict.insert(
        Name::new(&b"Descent"[..]),
        Object::Integer(metrics.thousandths(metrics.extent.1)),
    );
    dict.insert(
        Name::new(&b"CapHeight"[..]),
        Object::Integer(metrics.thousandths(metrics.cap_height)),
    );
    dict.insert(Name::new(&b"StemV"[..]), Object::Integer(0));
    dict.insert(Name::new(&b"FontFile2"[..]), Object::Reference(program));
    Object::Dictionary(dict)
}

/// The font program stream, with the `/Length1` §9.9's Table 125 makes an sfnt's uncompressed size.
fn program_stream(program: &[u8]) -> Option<Object> {
    let data = flate_encode(program, COMPRESSION_LEVEL)?;
    let mut dict = Dictionary::new();
    dict.insert(
        Name::new(&b"Filter"[..]),
        Object::Name(Name::new(&b"FlateDecode"[..])),
    );
    dict.insert(
        Name::new(&b"Length"[..]),
        Object::Integer(i64::try_from(data.len()).ok()?),
    );
    dict.insert(
        Name::new(&b"Length1"[..]),
        Object::Integer(i64::try_from(program.len()).ok()?),
    );
    Some(Object::Stream(std::sync::Arc::new(Stream {
        dict,
        data: data.into(),
        decryption_failed: false,
    })))
}

/// The `/ToUnicode` `CMap` for the codes the appended pages show.
///
/// §9.10.3's construction, written for the codes this page uses and no others: one `bfchar` each,
/// inside the single-byte codespace a simple font's codes live in (§9.7.1: "each byte of a string
/// to be shown selects one glyph").
fn unicode_map(used: &BTreeMap<u8, (char, f32)>) -> Option<Object> {
    use std::fmt::Write as _;
    let mut text = String::from(
        "/CIDInit /ProcSet findresource begin
12 dict begin
begincmap
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def
         /CMapName /Adobe-Identity-UCS def
/CMapType 2 def
         1 begincodespacerange
<00> <FF>
endcodespacerange
",
    );
    // §9.10.3 caps one `bfchar` section at 100 entries.
    for chunk in used.iter().collect::<Vec<_>>().chunks(100) {
        let _ = writeln!(text, "{} beginbfchar", chunk.len());
        for (code, (character, _)) in chunk {
            let mut encoded = [0_u16; 2];
            let units = character.encode_utf16(&mut encoded);
            let mut hex = String::new();
            for unit in units.iter() {
                let _ = write!(hex, "{unit:04X}");
            }
            let _ = writeln!(text, "<{code:02X}> <{hex}>");
        }
        text.push_str(
            "endbfchar
",
        );
    }
    text.push_str(
        "endcmap
CMapName currentdict /CMap defineresource pop
end
end
",
    );
    let data = flate_encode(text.as_bytes(), COMPRESSION_LEVEL)?;
    let mut dict = Dictionary::new();
    dict.insert(
        Name::new(&b"Filter"[..]),
        Object::Name(Name::new(&b"FlateDecode"[..])),
    );
    dict.insert(
        Name::new(&b"Length"[..]),
        Object::Integer(i64::try_from(data.len()).ok()?),
    );
    Some(Object::Stream(std::sync::Arc::new(Stream {
        dict,
        data: data.into(),
        decryption_failed: false,
    })))
}

/// The content, broken into lines that fit the measure.
///
/// **Four documented choices** (`doc/adr/1025` section 4, `doc/adr/11652`): the source's own line
/// breaks are kept; what follows a form feed begins a page; a line longer than the measure is broken at the character that would overrun it, with
/// nothing added to mark the break; and a horizontal tab is set as a space, because it is
/// whitespace with no glyph of its own in any text face. Whitespace-only lines at the end of the
/// content are dropped — an XMP packet carries kilobytes of them as the padding ISO 16684-1
/// recommends, and setting them would cost pages that preserve nothing.
fn wrapped(text: &str, face: &Face, measure: f32) -> Result<Vec<Line>, Because> {
    // §7.2.3's three spellings of one break, reduced to one before the split: "[t]he CARRIAGE
    // RETURN (0Dh) and LINE FEED (0Ah) characters, also called newline characters, shall be
    // treated as end-of-line (EOL) markers. The combination of a CARRIAGE RETURN followed
    // immediately by a LINE FEED shall be treated as one EOL marker."
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut out: Vec<(usize, bool, Vec<char>)> = Vec::new();
    let mut begins_a_page = false;
    for (at, source) in text.split('\n').enumerate() {
        for (piece, source) in source.split('\u{c}').enumerate() {
            begins_a_page |= piece > 0;
            let source = source.trim_end();
            let mut line: Vec<char> = Vec::new();
            let mut width = 0.0;
            for character in source.chars().filter_map(set_as) {
                let advance = face
                    .advance(character)
                    .ok_or(Because::NotBuiltYet(NO_FACE))?;
                if width + advance > measure {
                    if line.is_empty() {
                        return Err(Because::NotBuiltYet(NO_MEASURE));
                    }
                    let first = std::mem::take(&mut begins_a_page);
                    out.push((at, first, std::mem::take(&mut line)));
                    width = 0.0;
                }
                width += advance;
                line.push(character);
            }
            out.push((at, std::mem::take(&mut begins_a_page), line));
        }
    }
    while out.last().is_some_and(|(_, _, line)| line.is_empty()) {
        out.pop();
    }
    out.iter()
        .map(|(source, begins_a_page, line)| {
            Ok(Line {
                source: *source,
                begins_a_page: *begins_a_page,
                bytes: face.encode(line).ok_or(Because::NotBuiltYet(NO_FACE))?,
            })
        })
        .collect()
}

/// One line as it is set on a page, and which of the producer's own lines it came from.
///
/// The second half is what lets a line the measure broke become **one** structure element rather
/// than two: `doc/adr/1025` section 4's fifth choice adds nothing to mark a break, so the division
/// of content the producer wrote is the source line and not the piece of it that fitted.
struct Line {
    /// The producer's own line, counted from zero over the whole content.
    source: usize,
    /// Whether the producer wrote a form feed before it.
    begins_a_page: bool,
    /// The bytes a show operator takes, in the face the page is set in.
    bytes: Vec<u8>,
}

/// One line as a page's content stream carries it.
struct SetLine<'a> {
    /// The bytes a show operator takes.
    bytes: &'a [u8],
    /// §14.7.5.2's identifier, where the page is described in a structure tree.
    ///
    /// `None` for an untagged document, which needs no marked-content sequence at all, and for a
    /// blank line the producer wrote, which puts no marks on the page for a sequence to bracket.
    mcid: Option<i64>,
}

/// One page's content stream: the lines, set from the top margin down.
///
/// **No colour operator is written**, and that is deliberate rather than an omission: ISO 32000-2
/// Table 51 makes `DeviceGray` the initial colour space and section 8.6.4.2 makes 0.0 black in it,
/// so the text is black without this program stating a colour the document did not choose.
///
/// **One text object per line, and its position stated rather than stepped.** §9.4.2 makes `Td`
/// "\[m]ove to the start of the next line, offset from the start of the current line", so the
/// operand is relative *within* a text object and absolute after a `BT` — which resets the text
/// matrix. A line of its own is what lets §14.7.5.2's sequence bracket exactly one line's
/// operators on a tagged page, and it is written the same way on an untagged one so that the two
/// are one layout rather than two.
///
/// Where a line carries an identifier the sequence is written as the clause has it — "\[t]he
/// operators shall be bracketed as a marked-content sequence between BDC and EMC operators", with
/// a property list "containing an MCID entry" — and the tag is `P`, which §14.7.5.2 asks for:
/// "\[a]lthough the tag associated with a marked-content sequence is not directly related to the
/// document's logical structure, it should be the same as the structure type of the associated
/// structure element." The list is written inline, which §14.6.2 admits because its one value is
/// a direct object.
///
/// `None` where the stream does not encode; the refusal where a computed operand is not finite.
fn stream_of(lines: &[SetLine<'_>], width: f32, height: f32) -> Result<Option<Object>, Because> {
    use std::fmt::Write as _;
    let margin = the_margin_for(width, height);
    let mut content = String::new();
    for (index, line) in lines.iter().enumerate() {
        if line.bytes.is_empty() {
            continue;
        }
        if let Some(mcid) = line.mcid {
            let _ = writeln!(content, "/P <</MCID {mcid}>> BDC");
        }
        content.push_str("BT\n/PreservedText ");
        content.push_str(&operand(SIZE)?);
        content.push_str(" Tf\n");
        content.push_str(&operand(margin)?);
        content.push(' ');
        // The first baseline sits one line below the top margin, so that the tallest ascender of
        // the first line clears it.
        #[expect(
            clippy::cast_precision_loss,
            reason = "the index of a line on one page, which MOST_LINES_TO_A_PAGE bounds at 300"
        )]
        let baseline = height - margin - SIZE - (index as f32) * LEADING;
        content.push_str(&operand(baseline)?);
        content.push_str(" Td\n<");
        for byte in line.bytes {
            let _ = write!(content, "{byte:02X}");
        }
        content.push_str("> Tj\nET\n");
        if line.mcid.is_some() {
            content.push_str("EMC\n");
        }
    }
    Ok(compressed(&content))
}

/// The name the appended page's resource dictionary binds the preserved appearance to.
///
/// One name on a page this program composes, whose `/XObject` dictionary holds nothing else, so
/// there is nothing for it to collide with.
const PRESERVED_MARKS: &[u8] = b"PreservedMarks";

/// One page of marks: the producer's stream invoked under §12.5.5's own matrix.
///
/// **No colour, no clip and no state of this program's.** The three operators written are `q`,
/// `cm` and `Do` with the matching `Q` — the concatenation the algorithm computes and the
/// invocation §8.10.1 defines — and §8.10.2 makes the stream's own `/BBox` clip it, so the
/// appearance draws exactly what it drew inside the annotation.
///
/// **In a tagged document the four are enclosed as an artifact**, `/Artifact BMC` before and `EMC`
/// after — ISO 32000-2 §14.8.2.2.2's EXAMPLE 1, the form it requires for a generic artifact — so
/// that the class §14.8.2.2.2's last sentence would give the marks by their absence from the tree is
/// written on the page as well (`super::tagged::marks_may_stand_outside`, `doc/adr/3509`). The
/// sequence encloses whole operators and states no property list, so it changes nothing drawn.
///
/// **Marks whose annotation stated an `/OC` are enclosed in it**, §8.11.3.2's `/OC … BDC` and `EMC`,
/// so a page of them draws where the group shows them and nothing where it hides them (ADR 9551).
///
/// `None` where the stream does not encode; the refusal where an operand is not finite.
fn marks_stream(marks: &Marks, as_an_artifact: bool) -> Result<Option<Object>, Because> {
    let mut content = String::new();
    if as_an_artifact {
        content.push_str("/Artifact BMC\n");
    }
    if marks.painted.optional_content.is_some() {
        let name = std::str::from_utf8(PRESERVED_LAYER).map_err(|_| NAME_NOT_UTF8)?;
        content.push_str("/OC /");
        content.push_str(name);
        content.push_str(" BDC\n");
    }
    content.push_str(&placed(marks.placement, PRESERVED_MARKS)?);
    if marks.painted.optional_content.is_some() {
        content.push_str("EMC\n");
    }
    if as_an_artifact {
        content.push_str("EMC\n");
    }
    Ok(compressed(&content))
}

/// `content` compressed into a stream object; `None` where it does not encode.
fn compressed(content: &str) -> Option<Object> {
    let data = flate_encode(content.as_bytes(), COMPRESSION_LEVEL)?;
    let mut dict = Dictionary::new();
    dict.insert(
        Name::new(&b"Filter"[..]),
        Object::Name(Name::new(&b"FlateDecode"[..])),
    );
    dict.insert(
        Name::new(&b"Length"[..]),
        Object::Integer(i64::try_from(data.len()).ok()?),
    );
    Some(Object::Stream(std::sync::Arc::new(Stream {
        dict,
        data: data.into(),
        decryption_failed: false,
    })))
}

/// One page of marks' dictionary, stating the boxes and the turn its source page stated.
///
/// `/MediaBox` and `/CropBox` are both written, as they are on a page of text and for the same
/// reason: §7.7.3.3 makes both inheritable, and a page tree root stating either would otherwise
/// decide where these marks land.
fn marks_page(document: &Document, marks: &Marks, content: ObjectId) -> Result<Object, Because> {
    let root = document
        .catalog()
        .ok()
        .and_then(|catalog| catalog.get("Pages").and_then(Object::as_reference))
        .ok_or(Because::NotBuiltYet(NO_PAGE_TO_MEASURE))?;
    let box_of = |corners: [f32; 4]| {
        Object::Array(
            corners
                .into_iter()
                .map(|value| Object::Real(f64::from(value)))
                .collect(),
        )
    };
    let mut xobjects = Dictionary::new();
    xobjects.insert(
        Name::new(PRESERVED_MARKS),
        Object::Reference(marks.appearance),
    );
    let mut resources = Dictionary::new();
    resources.insert(Name::new(&b"XObject"[..]), Object::Dictionary(xobjects));
    if let Some(oc) = &marks.painted.optional_content {
        let mut properties = Dictionary::new();
        properties.insert(Name::new(PRESERVED_LAYER), oc.clone());
        resources.insert(
            Name::new(&b"Properties"[..]),
            Object::Dictionary(properties),
        );
    }
    let mut dict = Dictionary::new();
    dict.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Page"[..])),
    );
    dict.insert(Name::new(&b"Parent"[..]), Object::Reference(root));
    dict.insert(Name::new(&b"MediaBox"[..]), box_of(marks.media_box));
    dict.insert(Name::new(&b"CropBox"[..]), box_of(marks.crop_box));
    dict.insert(Name::new(&b"Rotate"[..]), Object::Integer(marks.rotate));
    dict.insert(Name::new(&b"Resources"[..]), Object::Dictionary(resources));
    dict.insert(Name::new(&b"Contents"[..]), Object::Reference(content));
    Ok(Object::Dictionary(dict))
}

/// One appended page's dictionary.
///
/// `/MediaBox` and `/CropBox` are both stated so that nothing the page tree's root node says about
/// either reaches this page, and `/Rotate 0` for the same reason: the page is composed upright in
/// its own box, and an inherited quarter turn would lay the text on its side.
///
/// `key` is §14.7.5.4's `/StructParents`, where the document describes its content: Table 359
/// makes it "\[r]equired for all content streams containing marked-content sequences that are
/// structural content items", which every page of a tagged document's preserved text is.
fn page_dictionary(
    document: &Document,
    face: &Face,
    content: ObjectId,
    width: f32,
    height: f32,
    key: Option<i64>,
) -> Result<Object, Because> {
    let root = document
        .catalog()
        .ok()
        .and_then(|catalog| catalog.get("Pages").and_then(Object::as_reference))
        .ok_or(Because::NotBuiltYet(NO_PAGE_TO_MEASURE))?;
    let box_of = || {
        Object::Array(
            vec![
                Object::Integer(0),
                Object::Integer(0),
                Object::Real(f64::from(width)),
                Object::Real(f64::from(height)),
            ]
            .into(),
        )
    };
    let mut fonts = Dictionary::new();
    fonts.insert(Name::new(&b"PreservedText"[..]), Object::Reference(face.at));
    let mut resources = Dictionary::new();
    resources.insert(Name::new(&b"Font"[..]), Object::Dictionary(fonts));
    let mut dict = Dictionary::new();
    dict.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Page"[..])),
    );
    dict.insert(Name::new(&b"Parent"[..]), Object::Reference(root));
    dict.insert(Name::new(&b"MediaBox"[..]), box_of());
    dict.insert(Name::new(&b"CropBox"[..]), box_of());
    dict.insert(Name::new(&b"Rotate"[..]), Object::Integer(0));
    dict.insert(Name::new(&b"Resources"[..]), Object::Dictionary(resources));
    dict.insert(Name::new(&b"Contents"[..]), Object::Reference(content));
    if let Some(key) = key {
        dict.insert(Name::new(&b"StructParents"[..]), Object::Integer(key));
    }
    Ok(Object::Dictionary(dict))
}

/// The page-label tree with a range for the appended pages, where the document states one.
///
/// **A documented choice** (`doc/adr/1025` section 4). The appended pages are not part of the
/// producer's numbering, and ISO 32000-2 Table 159 makes every entry of a page label dictionary
/// optional — so a range whose dictionary states none gives them no label at all, which is the
/// only thing this converter can say about them that is true. Letting the producer's last range
/// run on would number them as though the producer had, and a prefix would be this program
/// writing words into a document.
///
/// **Where the range goes** is [`NumberTree::extended`]'s answer, shared with the structural
/// parent tree (`doc/adr/2671`, `doc/adr/2672`).
fn labels_extended(
    document: &Document,
    first: usize,
    spare: &mut Spare,
    written: &mut Vec<(ObjectId, Object)>,
) -> Result<Option<(Option<ObjectId>, Dictionary)>, Because> {
    let Ok(catalog) = document.catalog() else {
        return Ok(None);
    };
    let Some(stated) = catalog.get("PageLabels") else {
        return Ok(None);
    };
    let at = stated.as_reference();
    let Some(root) = document.resolve(stated).as_dict().cloned() else {
        return Err(Because::NotBuiltYet(LABELS_NOT_A_TREE));
    };
    let appended = i64::try_from(first).map_err(|_| Because::NotBuiltYet(LABELS_PAST_THE_PAGES))?;
    let mut tree = NumberTree::read(document, root, at, LABEL_TREE)?;
    if tree.last.is_some_and(|last| last >= appended) {
        // **A range beginning at a page this document does not hold labels none of its pages**
        // (`doc/adr/2671`). §12.4.2 keys a range by page index, and an index at or past `first`
        // is one only an appended page will have — so the producer's range there is taken out of
        // a root's own `/Nums` rather than left to number the appended page, which `doc/adr/1025`
        // section 4 rules out. In a leaf under `/Kids` it would rewrite that leaf and every
        // `/Limits` above it, which this converter does not do.
        if !tree.takes_out_keys_from(document, appended) {
            return Err(Because::NotBuiltYet(LABELS_PAST_THE_PAGES));
        }
    }
    let pairs = vec![(appended, Object::Dictionary(Dictionary::new()))];
    Ok(Some((at, tree.extended(document, pairs, spare, written)?)))
}

/// What one number tree's reader calls each shape of §7.9.7 it cannot read.
///
/// The page-label tree and the structural parent tree are read by the one [`NumberTree`], and
/// each refuses in sentences naming its own tree and what an unreadable one costs it.
#[derive(Debug, Clone, Copy)]
pub(super) struct TreeRefusals {
    /// A node or kid that is not a dictionary, an entry that is not an array, an odd `/Nums`, a
    /// key that is not an integer, or a root of both `/Kids` and `/Nums`.
    pub(super) not_a_tree: &'static str,
    /// A node reached twice.
    pub(super) cycle: &'static str,
    /// Keys not ascending across the walk.
    pub(super) out_of_order: &'static str,
    /// More than [`DEEPEST_NUMBER_TREE`] levels.
    pub(super) too_deep: &'static str,
}

/// The page-label tree's refusals.
const LABEL_TREE: TreeRefusals = TreeRefusals {
    not_a_tree: LABELS_NOT_A_TREE,
    cycle: LABELS_CYCLE,
    out_of_order: LABELS_OUT_OF_ORDER,
    too_deep: LABELS_TOO_DEEP,
};

/// One reading of an ISO 32000-2 §7.9.7 number tree, and the one way this converter extends one.
///
/// Every node is read before anything is written, rather than the root's last path followed,
/// because a key out of order can sit in any leaf, and a tree whose keys are not "sorted in
/// ascending numerical order" states no place a new key could go. The page-label tree holds one
/// range per numbering style; the structural parent tree holds one entry per page and per
/// structural annotation or `XObject`, so a large document's is read once per conversion, which
/// is one dictionary per node and no more (`doc/adr/2672`).
#[derive(Debug)]
pub(super) struct NumberTree {
    /// The root as the document states it, resolved.
    root: Dictionary,
    /// The greatest key the tree holds, which every key added has to exceed.
    pub(super) last: Option<i64>,
    /// Every key the tree holds and its value as written, unresolved so that a reference's
    /// identity survives — what the parent tree's rebuild reads an entry back from
    /// (`doc/adr/2674`).
    pub(super) entries: BTreeMap<i64, Object>,
    /// The sentences this tree is refused in.
    refusals: TreeRefusals,
}

impl NumberTree {
    /// A tree of no keys, for a document that states none and is about to.
    pub(super) fn empty(refusals: TreeRefusals) -> Self {
        Self {
            root: Dictionary::new(),
            last: None,
            entries: BTreeMap::new(),
            refusals,
        }
    }

    /// Reads every node of the tree whose root is `root`, stated at `at` where it is an object.
    ///
    /// # Errors
    ///
    /// [`Because::NotBuiltYet`] with one of `refusals`' sentences, for the first shape of §7.9.7
    /// the walk cannot read.
    pub(super) fn read(
        document: &Document,
        root: Dictionary,
        at: Option<ObjectId>,
        refusals: TreeRefusals,
    ) -> Result<Self, Because> {
        // §7.9.6, which §7.9.7 defines number trees against: the root "shall contain a single
        // entry: either Kids or Names but not both", and a root holding both leaves which one is
        // the tree unstated.
        if root.get("Kids").is_some() && root.get("Nums").is_some() {
            return Err(Because::NotBuiltYet(refusals.not_a_tree));
        }
        let mut walk = Walk {
            visited: at.map(|id| id.number).into_iter().collect(),
            last: None,
            entries: BTreeMap::new(),
            refusals,
        };
        walk.read(document, &root, 0)?;
        Ok(Self {
            root,
            last: walk.last,
            entries: walk.entries,
            refusals,
        })
    }

    /// Takes every pair keyed `from` or past out of a root that holds `/Nums` itself.
    ///
    /// Answers `false`, taking nothing, for a root with `/Kids`: there the pairs are in a
    /// producer's leaf, and the leaf and every `/Limits` above it would be rewritten.
    pub(super) fn takes_out_keys_from(&mut self, document: &Document, from: i64) -> bool {
        if self.root.get("Kids").is_some() {
            return false;
        }
        let mut nums = document
            .get_key(&self.root, "Nums")
            .as_array()
            .map_or_default(<[Object]>::to_vec);
        // The walk read every key as an integer in ascending order, so these are the array's tail.
        let kept = nums
            .as_chunks::<2>()
            .0
            .iter()
            .take_while(|pair| {
                pair.first()
                    .and_then(|key| document.resolve(key).as_integral())
                    .is_some_and(|key| key < from)
            })
            .count();
        nums.truncate(kept.saturating_mul(2));
        self.root
            .insert(Name::new(&b"Nums"[..]), Object::Array(nums.into()));
        self.last = nums_last(document, &self.root);
        true
    }

    /// The root the tree becomes with `pairs` added after every key it holds.
    ///
    /// **A root that holds `/Nums` itself takes the pairs at the end of that array**, written
    /// into the root's own dictionary even where the producer stated the array through a
    /// reference of its own: the root is rewritten either way, and an array another object may
    /// also name is left as it was.
    ///
    /// **A root that holds `/Kids` takes one new leaf as its last kid** (`doc/adr/2671`), holding
    /// the pairs and `/Limits` of their least and greatest key, because ISO 32000-2 §7.9.7's
    /// Table 37 asks a `/Limits` only of the intermediate and leaf nodes: every key the new leaf
    /// holds is greater than every key before it, so no producer node's `/Limits` stops being
    /// true, and the root is the only producer object rewritten — one reference longer — however
    /// deep the tree is. Putting the keys into the right-most leaf instead would rewrite that leaf
    /// and every `/Limits` above it, more producer objects for the same tree. The leaf is pushed
    /// onto `written`, because Table 37 makes every kid "an array of indirect references".
    ///
    /// # Errors
    ///
    /// [`Because::NotBuiltYet`] with the tree's out-of-order sentence where `pairs` do not
    /// ascend from past [`Self::last`], which would leave the tree unsorted, and with
    /// [`NO_SPARE_OBJECT`] where no object number is left for the leaf.
    pub(super) fn extended(
        self,
        document: &Document,
        pairs: Vec<(i64, Object)>,
        spare: &mut Spare,
        written: &mut Vec<(ObjectId, Object)>,
    ) -> Result<Dictionary, Because> {
        let mut previous = self.last;
        for (key, _) in &pairs {
            if previous.is_some_and(|last| *key <= last) {
                return Err(Because::NotBuiltYet(self.refusals.out_of_order));
            }
            previous = Some(*key);
        }
        let (Some((least, _)), Some(greatest)) = (pairs.first(), previous) else {
            return Ok(self.root);
        };
        let least = *least;
        let flat: Vec<Object> = pairs
            .into_iter()
            .flat_map(|(key, value)| [Object::Integer(key), value])
            .collect();
        let mut out = self.root;
        let Some(kids) = document
            .get_key(&out, "Kids")
            .as_array()
            .map(<[Object]>::to_vec)
        else {
            // [`Self::read`] refused a root `/Nums` that is not an array, so a root without
            // `/Kids` holds an array here or holds neither entry, and a root of neither is a tree
            // of no keys.
            let mut nums = document
                .get_key(&out, "Nums")
                .as_array()
                .map_or_default(<[Object]>::to_vec);
            nums.extend(flat);
            out.insert(Name::new(&b"Nums"[..]), Object::Array(nums.into()));
            return Ok(out);
        };
        let leaf = spare
            .take(document)
            .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
        let mut node = Dictionary::new();
        node.insert(
            Name::new(&b"Limits"[..]),
            Object::Array(vec![Object::Integer(least), Object::Integer(greatest)].into()),
        );
        node.insert(Name::new(&b"Nums"[..]), Object::Array(flat.into()));
        written.push((leaf, Object::Dictionary(node)));
        let mut extended = kids;
        extended.push(Object::Reference(leaf));
        out.insert(Name::new(&b"Kids"[..]), Object::Array(extended.into()));
        // Table 37 does not permit a `/Limits` on the root; where a producer wrote one anyway it
        // is widened to the new greatest key rather than left saying the tree ends earlier.
        if let Some(first) = document
            .get_key(&out, "Limits")
            .as_array()
            .and_then(|limits| limits.first().cloned())
        {
            out.insert(
                Name::new(&b"Limits"[..]),
                Object::Array(vec![first, Object::Integer(greatest)].into()),
            );
        }
        Ok(out)
    }
}

/// The greatest key of a root's own `/Nums`, which [`NumberTree::read`] found ascending.
fn nums_last(document: &Document, root: &Dictionary) -> Option<i64> {
    document
        .get_key(root, "Nums")
        .as_array()?
        .iter()
        .step_by(2)
        .filter_map(|key| document.resolve(key).as_integral())
        .last()
}

/// How many `/Kids` levels below the root [`NumberTree::read`] reads.
///
/// The bound `pdf_syntax::tree` reads every name and number tree to, for its reason: a balanced
/// tree over any collection a file can hold is far shallower, and the visited set catches a cycle
/// directly, so this is the second line of defence. Each tree's too-deep sentence states the
/// number.
pub(super) const DEEPEST_NUMBER_TREE: usize = 64;

/// The state of one [`NumberTree::read`].
struct Walk {
    /// The object numbers of the nodes reached through a reference, so a cycle is met once.
    visited: BTreeSet<u32>,
    /// The greatest key read so far, which every later key has to exceed.
    last: Option<i64>,
    /// Every pair read so far.
    entries: BTreeMap<i64, Object>,
    /// The sentences the tree is refused in.
    refusals: TreeRefusals,
}

impl Walk {
    /// Reads one node and everything beneath it, in the order §7.9.7 holds the keys.
    fn read(
        &mut self,
        document: &Document,
        node: &Dictionary,
        depth: usize,
    ) -> Result<(), Because> {
        let refused = |reason| Err(Because::NotBuiltYet(reason));
        if depth > DEEPEST_NUMBER_TREE {
            return refused(self.refusals.too_deep);
        }
        if let Some(nums) = node.get("Nums") {
            let Some(nums) = document.resolve(nums).as_array().map(<[Object]>::to_vec) else {
                return refused(self.refusals.not_a_tree);
            };
            // Table 37's `[key 1 value 1 … key n value n]`: an odd length is a key whose value
            // the producer did not write, and a pair appended after it would pair the wrong way.
            if nums.len() % 2 != 0 {
                return refused(self.refusals.not_a_tree);
            }
            for [key, value] in nums.as_chunks::<2>().0 {
                let Some(key) = document.resolve(key).as_integral() else {
                    return refused(self.refusals.not_a_tree);
                };
                if self.last.is_some_and(|last| key <= last) {
                    return refused(self.refusals.out_of_order);
                }
                self.last = Some(key);
                self.entries.insert(key, value.clone());
            }
        }
        let Some(kids) = node.get("Kids") else {
            return Ok(());
        };
        let Some(kids) = document.resolve(kids).as_array().map(<[Object]>::to_vec) else {
            return refused(self.refusals.not_a_tree);
        };
        for kid in &kids {
            if let Object::Reference(id) = kid
                && !self.visited.insert(id.number)
            {
                return refused(self.refusals.cycle);
            }
            let Some(child) = document.resolve(kid).as_dict().cloned() else {
                return refused(self.refusals.not_a_tree);
            };
            self.read(document, &child, depth.saturating_add(1))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_written_without_a_trailing_point() {
        assert_eq!(operand(9.0).as_deref(), Ok("9"));
        assert_eq!(operand(841.89).as_deref(), Ok("841.89"));
        assert_eq!(operand(12.5).as_deref(), Ok("12.5"));
        assert!(operand(f32::INFINITY).is_err());
    }

    #[test]
    fn a_matrix_operand_reads_back_as_the_f32_it_was() {
        let matrix_operand = |value| widened_operand(value).expect("every value here is finite");
        assert!(widened_operand(f32::NAN).is_err());
        for value in [75.034_1_f32, 720.288, 1.0, 0.0, -0.1, 1.0e-7, 3.0e38] {
            let read = matrix_operand(value).parse::<f64>();
            #[expect(
                clippy::cast_possible_truncation,
                reason = "the narrowing the interpreter applies to every operand it composes"
            )]
            let narrowed = read.map(|read| read as f32);
            assert_eq!(narrowed, Ok(value), "{}", matrix_operand(value));
        }
        assert_eq!(matrix_operand(1.0), "1");
    }

    #[test]
    fn a_code_is_written_most_significant_byte_first() {
        assert_eq!(code_bytes(pdf_font::Code::single_byte(0x41)), vec![0x41]);
    }

    /// A document whose catalog states `/PageLabels` as `labels`, with `nodes` as objects 2 on.
    ///
    /// Nothing but the catalog is read by [`labels_extended`], so the fixture holds no page.
    fn labelled(labels: &str, nodes: &[&str]) -> Document {
        use std::fmt::Write as _;
        let catalog = format!("<< /Type /Catalog /PageLabels {labels} >>");
        let objects: Vec<&str> = std::iter::once(catalog.as_str())
            .chain(nodes.iter().copied())
            .collect();
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
        }
        let size = objects.len().saturating_add(1);
        let at = out.len();
        let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
        for offset in offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
        );
        Document::open(out.into_bytes()).expect("the fixture opens")
    }

    /// The extension of `document`'s labels for pages appended at index 12.
    fn extended(document: &Document) -> Result<(Dictionary, Vec<(ObjectId, Object)>), Because> {
        let mut spare = Spare { next: 100 };
        let mut written = Vec::new();
        let (_, root) = labels_extended(document, 12, &mut spare, &mut written)?
            .expect("the document states labels");
        Ok((root, written))
    }

    fn integers(object: &Object) -> Vec<i64> {
        object
            .as_array()
            .expect("an array")
            .iter()
            .filter_map(Object::as_integer)
            .collect()
    }

    #[test]
    fn a_flat_tree_takes_the_pair_at_the_end_of_its_nums() {
        let document = labelled("<< /Nums [0 << /S /r >> 4 << /S /D >>] >>", &[]);
        let (root, written) = extended(&document).expect("it extends");
        assert!(written.is_empty(), "no node is added to a flat tree");
        let nums = root.get("Nums").and_then(Object::as_array).expect("nums");
        assert_eq!(nums.len(), 6);
        assert_eq!(nums.get(4).and_then(Object::as_integer), Some(12));
        assert_eq!(
            nums.get(5).and_then(Object::as_dict).map(Dictionary::len),
            Some(0)
        );
    }

    #[test]
    fn a_flat_trees_range_at_a_page_not_held_is_taken_out() {
        // The shape of `A Defence of the New Tenseless Theory of Time`: a range for every one of
        // thirteen pages, of which twelve are held, so the thirteenth range labels nothing.
        let document = labelled(
            "<< /Nums [0 << /P (p. 26) >> 11 << /P (p. 37) >> 12 << /P (p. 38) >>] >>",
            &[],
        );
        let (root, _) = extended(&document).expect("it extends");
        let nums = root.get("Nums").and_then(Object::as_array).expect("nums");
        let keys: Vec<i64> = nums
            .iter()
            .step_by(2)
            .filter_map(Object::as_integer)
            .collect();
        assert_eq!(keys, [0, 11, 12]);
        assert_eq!(
            nums.get(5).and_then(Object::as_dict).map(Dictionary::len),
            Some(0)
        );
    }

    #[test]
    fn a_tree_with_kids_takes_a_new_leaf_as_its_roots_last_kid() {
        // Two levels: the root over an intermediate node over two leaves. No producer node's
        // `/Limits` changes, because every key the new leaf holds is past them all.
        let document = labelled(
            "2 0 R",
            &[
                "<< /Kids [3 0 R] >>",
                "<< /Limits [0 9] /Kids [4 0 R 5 0 R] >>",
                "<< /Limits [0 3] /Nums [0 << /S /r >> 3 << /S /D >>] >>",
                "<< /Limits [9 9] /Nums [9 << /S /A >>] >>",
            ],
        );
        let (root, written) = extended(&document).expect("it extends");
        let [(leaf, node)] = written.as_slice() else {
            panic!("one leaf is added: {written:?}");
        };
        let kids = root.get("Kids").and_then(Object::as_array).expect("kids");
        assert_eq!(
            kids,
            &[
                Object::Reference(ObjectId::new(3, 0)),
                Object::Reference(*leaf)
            ]
        );
        let node = node.as_dict().expect("a dictionary");
        assert_eq!(integers(node.get("Limits").expect("limits")), [12, 12]);
        assert_eq!(integers(node.get("Nums").expect("nums")), [12]);
        assert!(root.get("Limits").is_none(), "Table 37 gives the root none");
    }

    #[test]
    fn a_tree_that_cannot_be_read_is_refused_by_name() {
        let refused = |labels: &str, nodes: &[&str]| match extended(&labelled(labels, nodes)) {
            Err(Because::NotBuiltYet(reason)) => reason,
            other => panic!("{labels}: {other:?}"),
        };
        // A kid that is not a dictionary, a key without its value, a key that is not an
        // integer, and a root of both entries.
        for (labels, nodes) in [
            ("<< /Kids [2 0 R] >>", &["7"][..]),
            ("<< /Nums [0 << >> 4] >>", &[][..]),
            (
                "<< /Kids [2 0 R] >>",
                &["<< /Limits [0 0] /Nums [(0) << >>] >>"][..],
            ),
            (
                "<< /Kids [2 0 R] /Nums [0 << >>] >>",
                &["<< /Limits [1 1] /Nums [1 << >>] >>"][..],
            ),
        ] {
            assert_eq!(
                refused(labels, nodes),
                LABELS_NOT_A_TREE,
                "{labels} {nodes:?}"
            );
        }
        assert_eq!(
            refused(
                "<< /Kids [2 0 R] >>",
                &["<< /Limits [0 0] /Kids [2 0 R] >>"]
            ),
            LABELS_CYCLE
        );
        assert_eq!(
            refused(
                "<< /Kids [2 0 R 3 0 R] >>",
                &[
                    "<< /Limits [0 5] /Nums [0 << >> 5 << >>] >>",
                    "<< /Limits [3 3] /Nums [3 << >>] >>"
                ]
            ),
            LABELS_OUT_OF_ORDER
        );
        assert_eq!(
            refused(
                "<< /Kids [2 0 R] >>",
                &["<< /Limits [0 12] /Nums [0 << >> 12 << >>] >>"]
            ),
            LABELS_PAST_THE_PAGES
        );
        // A chain one node deeper than the bound.
        let deepest = DEEPEST_NUMBER_TREE.saturating_add(1);
        let mut chain: Vec<String> = (0..deepest)
            .map(|at| format!("<< /Limits [0 0] /Kids [{} 0 R] >>", at.saturating_add(3)))
            .collect();
        chain.push("<< /Limits [0 0] /Nums [0 << >>] >>".to_owned());
        let nodes: Vec<&str> = chain.iter().map(String::as_str).collect();
        assert_eq!(refused("2 0 R", &nodes), LABELS_TOO_DEEP);
        // And one node shallower is read.
        let nodes: Vec<&str> = chain.iter().skip(1).map(String::as_str).collect();
        let renumbered: Vec<String> = nodes
            .iter()
            .enumerate()
            .map(|(at, node)| {
                node.replace(
                    &format!("[{} 0 R]", at.saturating_add(4)),
                    &format!("[{} 0 R]", at.saturating_add(3)),
                )
            })
            .collect();
        let nodes: Vec<&str> = renumbered.iter().map(String::as_str).collect();
        assert!(extended(&labelled("2 0 R", &nodes)).is_ok());
    }
}
