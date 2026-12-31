//! `optimize` — one document rewritten smaller, RFC 0002 section 6.5.
//!
//! # Two schools, and why only one of them is here
//!
//! RFC 0002 section 6.5 surveys both. **Ghostscript re-distils**: `-sDEVICE=pdfwrite` interprets
//! the document down to marks and writes a new one, so what comes out is appearance-preserving
//! and structurally somebody else's — tagging, form structure and every object the distiller did
//! not understand are gone. **qpdf preserves structure**: object streams, cross-reference
//! streams, recompression, dead-object removal, each a decision about the *file* and none about
//! the page.
//!
//! This verb is the second school, and the choice is not a preference: `CLAUDE.md` asks of every
//! mark who gave it, and one of its three duties is that "**What nobody touched stays as it was**,
//! letter for letter". A person who asks for a smaller file has touched no page of it, and a
//! re-distiller's content streams are its own. So nothing here decodes a page unless a person asks
//! for a loss by name, and the one thing that decodes a *stream* — the recompressor in
//! [`pdf_syntax::serialize()`] — puts the identical bytes back under a different §7.4 filter.
//!
//! The loss that does decode a page is a plan of its own, [`SmallerPlan`]: a page whose painting is
//! what makes the file large, drawn as the picture this reader draws of it ([`crate::smaller`]).
//!
//! # The four lossless passes, and what each is derived from
//!
//! 1. **Reachability.** §7.5.5's Table 15 makes `/Root` "\[t]he catalog dictionary for the PDF
//!    file" and §7.7.2's Table 29 makes the catalog "the root of a document's object hierarchy".
//!    An object no path from that root reaches is an object no reader of the output can ask for,
//!    so it is not written. This is the pass ADR 0818 named and declined to invent inside
//!    `split`: a piece over-copies because a widget's field `/Parent` reaches the whole `AcroForm`
//!    tree, and the answer to that was always "run `optimize` on the piece" rather than a pruning
//!    policy in one verb.
//! 2. **Object streams**, §7.5.7, which is the producer half this tree owed from the day
//!    `pdf_syntax::serialize` landed (ADR 0817). Every object the clause permits goes into a
//!    `FlateDecode`-encoded carrier; the clause's own list decides which, and the serializer's
//!    `packable` states it sentence by sentence.
//! 3. **Cross-reference streams**, §7.5.8, which object streams force: Table 18's type 2 entry
//!    is the only way to say where a compressed object is, and only a cross-reference stream has
//!    entry types.
//! 4. **Recompression**, §7.4.4.1's `FlateDecode` on the way out, over the decoded bytes of
//!    whatever chain the producer used. A stream that fails to shrink keeps what its producer
//!    wrote — qpdf's rule for `--optimize-images`, and the right rule for every stream, because
//!    a verb called `optimize` that made a file larger would be a defect.
//!
//! Two smaller ones fall out of the first and are worth naming because they are §7.3.10's
//! answer rather than a policy:
//!
//! - **A reference to an object the document does not hold is not followed**, and the object is
//!   not written. "\[A]n indirect reference to an undefined object shall not be considered an
//!   error by a PDF processor; it shall be treated as a reference to the null object", so the
//!   output states `null` where the source stated a reference, and the two say the same thing to
//!   every reader. A source object whose *value* is `null` is the same case and gets the same
//!   answer, because §7.3.10 gives a reader no way to tell the two apart.
//! - **A stream's `/Length` is not followed either.** §7.3.8.2 makes it "\[t]he number of bytes
//!   from the beginning of the line following the keyword stream", which is a statement about
//!   the file being written; the serializer re-derives it as a direct integer, so a source that
//!   stated it indirectly leaves an object the output refers to from nowhere. Not following it
//!   is what keeps that object out.
//!
//! # The lossy pass, off unless asked for
//!
//! [`OptimizePlan::images`] re-encodes an image's samples as baseline JPEG where that is smaller
//! than what its producer wrote — RFC 0002 section 6.5's `--images quality=…`, through the DCT
//! encoder the owner chose (`doc/questions/A01`), which runs in `pdf-sandbox`'s confined worker.
//! It is the one pass here that changes a sample, so it is never a default: the owner's condition
//! is that nothing is re-encoded unless a format is explicitly requested. Which images it may
//! touch and why is [`crate::optimize_images`]'s subject (ADR 2138).
//!
//! What needs the pages read is a [`SmallerPlan`]'s: fewer dots for a picture that has more than its
//! place on the page can show, grey for colour ([`crate::smaller::dots`]), fewer digits for the
//! numbers of paths ([`crate::smaller::shorten`]), a file no larger than was asked
//! ([`crate::smaller::at_most`]), and a heavy page drawn ([`crate::smaller`]).
//!
//! # What is not here, and it is named rather than omitted
//!
//! - **Encryption inherited from the source.** A document decrypts on load and §7.6.4's revision
//!   6 keeps no password an output could reuse, so optimising an encrypted document without
//!   passwords produces an unencrypted one, and that is a warning rather than a silence; with
//!   them, [`Protect`] encrypts the output, linearised or not.
//!
//! # Linearisation, the fifth pass, off by default
//!
//! [`OptimizePlan::linearize`] writes the result as ISO 32000-2 Annex F's linearised file through
//! [`pdf_syntax::linearize`], which orders the objects and writes the hint tables and says why in
//! its own documentation. This verb's part is the two things that module leaves to its caller:
//! which objects are the pages, in §7.7.3.2's order, and which of them §F.3.7 makes the first. A
//! catalog `/OpenAction` naming a page other than page 0 makes "that page shall be considered the
//! first page", and which page it names is decided here by
//! [`pdf_model::destination::Destination::open_action`], this tree's one reading of Table 29's
//! entry.
//!
//! **Both of the other passes compose with it**, and so does encryption on the way out: §7.5.7's
//! object streams are packed part by part under §F.3.1's conditions ("Objects stored within object
//! streams shall be given the highest range of object numbers within the main and first-page
//! cross-reference sections"), and §7.6's handler runs over every object under its final number,
//! with the dictionary in part 4 where §F.3.5 puts it ("All values in the encryption dictionary
//! shall also be located here"). ADR 1309 is the design of both.
//!
//! # Idempotence
//!
//! RFC 0002 section 9's second property gate: "`optimize` is idempotent — its own output,
//! optimized again, is byte-identical". It holds because every decision above is a function of
//! the input's object graph and nothing else — the walk's order is `Dictionary`'s own key order,
//! which is sorted; the numbering is the walk's; the deflate level is fixed; §14.4's identifier
//! is a digest of the bytes; and the two entries the serializer rewrites (`/Length`) or may
//! rewrite (`/Filter` under recompression) are exactly the two the walk refuses to follow or the
//! recompressor refuses to touch. `tests/optimize.rs` and `tests/optimize_corpus.rs` are what
//! check it rather than this paragraph.

use std::collections::BTreeMap;

use pdf_model::Pages;
use pdf_syntax::Document;
use pdf_syntax::object::{Object, ObjectId};
use pdf_syntax::serialize::{
    Assembly, Edits, Form, ObjectStreams, Options, Streams, Unsigning, copy_closure_with,
    place_edits,
};
use std::io::Write as _;

use crate::optimize_images::{ImageRecompression, ImageRecompressor, ImageSavings};

use crate::pattern::{Fill, Pattern};
use crate::smaller::dots::PictureDone;
use crate::smaller::shorten::Shortened;
use crate::smaller::{HeavyPage, Losses, PictureLoss};
use crate::{Origin, Output, Protect, Refusal, Report, Sinks, Warning};
/// The closure walk is `pdf-syntax`'s, shared with the fresh copy a reader's save writes (ADR
/// 4219).
pub(crate) use pdf_syntax::serialize::copy_closure;

/// The deepest an object's value tree is walked for references.
///
/// One more than `pdf_syntax::Limits::DEFAULT`'s `max_depth`, so that every object the parser
/// admitted has its references reached; the serializer's own rewrite depth is the same number
/// for the same reason.
pub const MAX_WALK_DEPTH: usize = pdf_syntax::serialize::MAX_CLOSURE_DEPTH;

/// One document rewritten smaller.
#[derive(Debug, Clone, PartialEq)]
pub struct OptimizePlan {
    /// Which source.
    pub source: usize,
    /// How the one output is named.
    pub names: Pattern,
    /// Whether objects the catalog cannot reach are dropped.
    ///
    /// On by default and switchable off, because pruning is the one pass here that can change
    /// what a document *holds* rather than how it states it: it rests on this program's reading
    /// of what makes an object reachable, and a caller who does not want to rest on that has
    /// somewhere to stand.
    pub prune: bool,
    /// §7.5.7's object streams.
    pub object_streams: ObjectStreams,
    /// What happens to a stream's bytes.
    pub streams: Streams,
    /// Whether the output is written as Annex F's linearised file.
    ///
    /// Off by default: §F.1's own account is that a linearised file is "optimised for viewing of
    /// read-only PDF documents" and "intended to be generated once and read many times", which is
    /// a choice about how the file will be read, not a saving every caller wants.
    pub linearize: bool,
    /// Whether, and at what quality, images are re-encoded as baseline JPEG where smaller.
    ///
    /// `None` by default and in every profile: the one pass that changes a sample is asked for by
    /// name or not at all (`doc/questions/A01`, ADR 2138).
    pub images: Option<ImageRecompression>,
}

/// [`OptimizePlan`] with a loss a person chose by its own word (ADR 11056).
#[derive(Debug, Clone, PartialEq)]
pub struct SmallerPlan {
    /// The rewrite, which loses nothing by itself.
    pub rewrite: OptimizePlan,
    /// The dots an inch at which a page whose painting is what is large is drawn, where that takes
    /// less than half and looks the same ([`crate::smaller`]); `None` draws none.
    pub draw_heavy: Option<u16>,
    /// Whether the numbers of paths are written with fewer digits, no point moved by more than
    /// [`crate::smaller::shorten::MOST_MOVE`] on the page ([`crate::smaller::shorten`]).
    pub shorten_paths: bool,
    /// What may be lost of the pictures ([`crate::smaller::dots`]).
    pub pictures: PictureLoss,
}

/// What one run of the verb changed, for the report and for the walk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Savings {
    /// How many bytes the source was.
    pub before: u64,
    /// How many the output is.
    pub after: u64,
    /// How many objects the source's cross-reference structure declares, less the free head.
    pub objects_before: u32,
    /// How many the output holds, object streams and the cross-reference stream included.
    pub objects_after: u32,
    /// How many of the output's objects are inside a §7.5.7 object stream.
    pub compressed: u32,
    /// How many object streams carry them.
    pub object_streams: u32,
    /// How many streams were decoded and re-encoded because the result was smaller.
    pub recompressed: u64,
    /// How many bytes those re-encodings saved.
    pub recompression_saved: u64,
    /// What the lossy image pass did, all zero where it was not asked for.
    pub images: ImageSavings,
}

impl Savings {
    /// The per-category account RFC 0002 section 4.5 asks `optimize` for.
    pub(crate) fn to_json(self) -> Vec<(String, crate::json::Value)> {
        use crate::json::Value;
        vec![
            ("bytes_before".to_owned(), Value::bytes(self.before)),
            ("bytes_after".to_owned(), Value::bytes(self.after)),
            (
                "objects_before".to_owned(),
                Value::Integer(i64::from(self.objects_before)),
            ),
            (
                "objects_after".to_owned(),
                Value::Integer(i64::from(self.objects_after)),
            ),
            (
                "compressed_objects".to_owned(),
                Value::Integer(i64::from(self.compressed)),
            ),
            (
                "object_streams".to_owned(),
                Value::Integer(i64::from(self.object_streams)),
            ),
            (
                "recompressed_streams".to_owned(),
                Value::bytes(self.recompressed),
            ),
            (
                "recompression_saved".to_owned(),
                Value::bytes(self.recompression_saved),
            ),
            (
                "images_encoded".to_owned(),
                Value::bytes(self.images.encoded),
            ),
            (
                "images_replaced".to_owned(),
                Value::bytes(self.images.replaced),
            ),
            ("images_saved".to_owned(), Value::bytes(self.images.saved)),
            (
                "images_declined".to_owned(),
                Value::bytes(self.images.declined),
            ),
            (
                "images_refused".to_owned(),
                Value::bytes(self.images.refused),
            ),
        ]
    }
}

/// Rewrites one document smaller and writes it.
///
/// `losses` is what a person chose to lose besides; the plain rewrite is given none.
///
/// # Errors
///
/// [`Refusal::NoSuchSource`], [`Refusal::Reconstructed`] where the source states its structure
/// only through this reader's recovery, [`Refusal::Assembly`] where the document cannot be rewritten at
/// all, and [`Refusal::Sink`] where the output cannot be written.
pub(crate) fn run<'a>(
    plan: &OptimizePlan,
    losses: Option<&Losses<'a>>,
    documents: &'a [Document],
    sinks: &dyn Sinks,
    protect: Option<&Protect>,
    report: &mut Report,
) -> Result<(), Refusal> {
    let document = documents.first().ok_or(Refusal::NoSuchSource {
        at: plan.source,
        count: documents.len(),
    })?;

    let root = catalog_of(document)?;
    refuse_a_source_a_copy_would_carry_broken(document, root)?;

    let mut assembly = Assembly::new(vec![document]);
    // §14.4: the rewritten file is the same document updated, so its permanent identifier is
    // the source's (ADR 3971).
    assembly.set_permanent_identifier(pdf_syntax::serialize::permanent_identifier(document));
    let unsigning = Unsigning::of(document);
    let mut edits = unsigning.unsigned_objects(document, root, &Edits::new());
    without_the_security_store(document, root, &mut edits);
    let lost = losses.map_or_else(Lost::default, |losses| {
        lose(losses, document, plan.streams, &mut edits)
    });
    let mut images = plan
        .images
        .map(|asked| ImageRecompressor::new(asked, plan.streams));
    copy_document(
        &mut assembly,
        document,
        root,
        plan.prune,
        images.as_mut(),
        &edits,
    )?;
    report_unsigning(document, root, &unsigning, plan.source, report);
    let image_savings = place_images(images, &mut assembly, document, plan.source, report)?;

    if assembly.has_encrypted_source() && protect.is_none() {
        report.warnings.push(Warning {
            source: plan.source,
            page: None,
            detail: Protect::lost("the rewritten document"),
        });
    }

    let options = Options {
        form: Form::of(document),
        object_streams: plan.object_streams,
        streams: plan.streams,
    };
    let version = document
        .version()
        .unwrap_or(pdf_syntax::Version { major: 1, minor: 7 });
    let linearization = if plan.linearize {
        Some(linearization_plan(document, &assembly)?)
    } else {
        None
    };
    let expanded = plan.names.expand(&Fill {
        ordinal: 1,
        count: 1,
        page: None,
        label: None,
        title: None,
    });
    let mut writer = sinks.open(&expanded.name).map_err(|error| Refusal::Sink {
        name: expanded.name.clone(),
        error,
    })?;
    let written = match &linearization {
        Some(linear) => {
            write_linearized(protect, &assembly, version, options, linear, &mut writer)
                .map_err(|error| Refusal::Assembly(format!("{}: {error}", expanded.name)))?
                .written
        }
        None => Protect::write(protect, &assembly, version, options, &mut writer)
            .map_err(|error| Refusal::Assembly(format!("{}: {error}", expanded.name)))?,
    };
    writer.flush().map_err(|error| Refusal::Sink {
        name: expanded.name.clone(),
        error,
    })?;
    drop(writer);

    report_dangling(report, plan.source, written.dangling);
    // The reachability pass keeps everything the structure tree reaches, and the image pass
    // keeps every key of an image's dictionary but its filter and length, so a claim the
    // document makes crosses with nothing done to it that the part reads (review 2505).
    let settlement = pdf_model::pdfua::carried(document);
    report.settled(plan.source, &expanded.name, settlement);
    report.outputs.push(Output {
        name: expanded.name,
        bytes: written.bytes,
        sanitised: expanded.sanitised,
        origin: Origin::Optimized {
            source: plan.source,
            pages: Pages::new(document).len(),
            savings: Savings {
                before: u64::try_from(document.bytes().len()).unwrap_or(u64::MAX),
                after: written.bytes,
                objects_before: declared_objects(document),
                objects_after: written.objects,
                compressed: written.compressed,
                object_streams: written.object_streams,
                recompressed: written.recompressed,
                recompression_saved: written.saved,
                images: image_savings,
            },
            heavy: lost.heavy,
            pictures: lost.pictures,
            paths: lost.paths,
            tried: Vec::new(),
        },
    });
    Ok(())
}

/// What became of what a person chose to lose.
#[derive(Default)]
struct Lost {
    /// The heavy pages.
    heavy: Vec<HeavyPage>,
    /// The pictures.
    pictures: Vec<PictureDone>,
    /// The numbers of the paths, where they were to be shortened.
    paths: Option<Box<Shortened>>,
}

/// Adds to `edits` what a person chose to lose, and answers what became of it.
fn lose<'a>(
    losses: &Losses<'a>,
    document: &'a Document,
    streams: Streams,
    edits: &mut Edits,
) -> Lost {
    let heavy = losses.heavy(document, streams, edits);
    let paths = losses.shortened(document, streams, edits).cloned();
    edits.extend(heavy.edits);
    let paths = paths.map(|paths| {
        edits.extend(paths.edits);
        Box::new(paths.said)
    });
    let pictures = losses
        .pictures
        .map_or_default(|lost| losses.album(document, streams).make(lost));
    edits.extend(pictures.edits);
    Lost {
        heavy: heavy.pages,
        pictures: pictures.done,
        paths,
    }
}

/// §7.3.10's null written for a reference to an object the document does not hold, said.
fn report_dangling(report: &mut Report, source: usize, dangling: u64) {
    if dangling > 0 {
        report.warnings.push(Warning {
            source,
            page: None,
            detail: format!(
                "§7.3.10: {dangling} reference(s) named an object this document does not hold \
                 and were written as null"
            ),
        });
    }
}

/// Fills the slots the lossy image pass reserved, once the walk has numbered what their
/// dictionaries name, and reports each image the encoder refused as kept (ADR 2138).
///
/// # Errors
///
/// [`Refusal::Assembly`], where a slot cannot be filled.
fn place_images(
    images: Option<ImageRecompressor>,
    assembly: &mut Assembly<'_>,
    document: &Document,
    source: usize,
    report: &mut Report,
) -> Result<ImageSavings, Refusal> {
    let Some(images) = images else {
        return Ok(ImageSavings::default());
    };
    let (savings, refusals) = images
        .place(assembly, document)
        .map_err(|error| Refusal::Assembly(error.to_string()))?;
    for refusal in refusals {
        report.warnings.push(Warning {
            source,
            page: None,
            detail: format!("--images kept an image as its producer wrote it: {refusal}"),
        });
    }
    Ok(savings)
}

/// Writes the linearised file, encrypted where the caller supplied passwords.
///
/// The same choice [`Protect::write`] makes for the ordinary writer, and for its reason: whether
/// a derivative is protected is asked, never inherited, so `protect` is the whole of it. The
/// randomness §7.6.3.3 asks for comes from the platform, as it does there.
fn write_linearized<W: std::io::Write>(
    protect: Option<&Protect>,
    assembly: &Assembly<'_>,
    version: pdf_syntax::Version,
    options: Options,
    plan: &pdf_syntax::linearize::Plan,
    out: &mut W,
) -> Result<pdf_syntax::linearize::Linearized, pdf_syntax::linearize::LinearizeError> {
    let Some(protect) = protect else {
        return pdf_syntax::linearize::serialize_linearized(assembly, version, options, plan, out);
    };
    pdf_syntax::linearize::serialize_linearized_encrypted(
        assembly,
        version,
        options,
        plan,
        &protect.stated(),
        &mut pdf_syntax::SystemEntropy,
        out,
    )
}

/// What [`pdf_syntax::linearize`] is told: the pages in the output's numbering, and the first.
///
/// # Errors
///
/// [`Refusal::Linearization`], naming the clause: a page this document states in a way §F.3.1's
/// numbering cannot place.
fn linearization_plan(
    document: &Document,
    assembly: &Assembly<'_>,
) -> Result<pdf_syntax::linearize::Plan, Refusal> {
    let pages = Pages::new(document);
    let mut ordered: Vec<(usize, ObjectId)> = Vec::with_capacity(pages.len());
    let mut direct = 0usize;
    for index in 0..pages.len() {
        match pages.get(index).and_then(|page| page.id) {
            Some(id) => ordered.push((index, id)),
            None => direct = direct.saturating_add(1),
        }
    }
    if direct > 0 || ordered.is_empty() {
        return Err(Refusal::Linearization(format!(
            "F.3.1: every object of a linearised file is numbered in one of two groups, and {direct} \
             of this document's {} pages are not indirect objects its page tree names",
            pages.len()
        )));
    }
    let mut mapped = Vec::with_capacity(ordered.len());
    for (index, id) in &ordered {
        let Some(output) = assembly.copied(0, *id) else {
            return Err(Refusal::Linearization(format!(
                "F.3.7: page {} is not an object the rewrite carries",
                index.saturating_add(1)
            )));
        };
        mapped.push(output);
    }
    // §F.3.7: an `/OpenAction` naming another page makes that page the first. Where it names no
    // page this reader can find — a remote go-to, a destination that does not resolve — page 0
    // is the first, which is Table 29's own default: "If this entry is absent, the document shall
    // be opened to the top of the first page".
    let first_page = pdf_model::destination::Destination::open_action(document)
        .and_then(|destination| destination.page_index(document, &pages))
        .filter(|index| *index < mapped.len())
        .unwrap_or(0);
    Ok(pdf_syntax::linearize::Plan {
        pages: mapped,
        first_page,
    })
}

/// The object §7.5.5's `/Root` names, or a refusal saying the trailer does not name one.
///
/// > ( Required; shall be an indirect reference ) The catalog dictionary for the PDF file
///
/// A trailer stating it any other way is a file no verb of this crate can rewrite without
/// inventing the catalog's identity, so both of the verbs that rewrite a whole document —
/// `optimize` and `archive` — ask this rather than each reading Table 15 for itself.
///
/// # Errors
///
/// [`Refusal::Reconstructed`], which is RFC 0002 section 4.4's exit 4: this program *reads* such
/// a document, and it is the writer that declines.
pub fn catalog_of(document: &Document) -> Result<ObjectId, Refusal> {
    document
        .trailer()
        .get("Root")
        .and_then(Object::as_reference)
        .map(|root| document.place_of(root).0)
        .ok_or_else(|| {
            Refusal::Reconstructed(
                "§7.5.5's Table 15 makes /Root \"( Required; shall be an indirect reference ) The \
                 catalog dictionary for the PDF file\", and this document's trailer does not \
                 state one"
                    .to_owned(),
            )
        })
}

/// What a verb carrying the producer's objects as they stand refuses before it writes: a
/// structure only this reader's recovery reads, and a page tree §7.7.3.2's Table 30 makes unwalkable or
/// uncountable, which this verb's closure copy would carry into a file that does not open
/// (`doc/adr/2457`); and a page tree that agrees with itself and reaches none of the pages drawn,
/// whose copy would hold no page and say nothing (ADR 10327). `redact` asks the same.
///
/// # Errors
///
/// [`Refusal::Reconstructed`], from whichever refusal, naming the clause and the object.
pub(crate) fn refuse_a_source_a_copy_would_carry_broken(
    document: &Document,
    root: ObjectId,
) -> Result<(), Refusal> {
    refuse_a_document_only_recovery_reads(document, root)?;
    crate::page_tree::refuse_a_page_tree_no_reader_can_walk(document, root)?;
    crate::page_tree::refuse_a_page_tree_reaching_none_of_the_pages_drawn(document)
}

/// Refuses a document whose structure this program reaches only by this reader's recovery.
///
/// **The one refusal `optimize` has, and the corpus walk is why it exists**; `archive` asks it to
/// decide whether to rebuild the structure under the loss `recovered-structure` (ADR 2502), where
/// `optimize` only declines. Four documents
/// rewrote into files with no page at all, and every one of them was a file this tree opens by
/// *recovering* what its own trailer misstates: `poppler-742-0-fuzzed.pdf`, whose `/Root` names
/// an object that is not there; `issue9418.pdf`, whose every object is misfiled so that `/Root`
/// names a §14.3.3 information dictionary; and `issue19484_1.pdf` and `issue19484_2.pdf`, whose
/// catalog's `/Pages` names nothing. `pdf_model::Pages` finds their pages anyway, by looking for
/// what §7.7.3.3's Table 31 describes, and that is right for a *reader*.
///
/// **The standard defines no such recovery.** Its Annex C.4 (informative, "File Limits") advises
/// rebuilding a damaged cross-reference table by scanning, which is the table's reconstruction and
/// not the tree's; finding pages by their own declarations, and then declining to *write* a file
/// restating them, are this program's own choices, made here, not rules the standard imposes.
///
/// It is not right for a writer, and the two clauses say why. §7.5.5's Table 15: `/Root` is
/// "( Required; shall be an indirect reference ) The catalog dictionary for the PDF file".
/// §7.7.2's Table 29: `/Pages` is "( Required; shall be an indirect reference ) The page tree
/// node that shall be the root of the document's page tree". Where either is false, the document
/// this program displays is one it *reconstructed*, and a rewrite of it would be a file stating
/// a structure no producer wrote. `optimize` carries the producer's objects as they stand and
/// declines; the archive verb rewrites the catalog and the pages already and writes the structure
/// it recovered under a named loss (ADR 2502).
///
/// So it is refused by name (trap 5: unsupported input stays loud) rather than rewritten into a
/// document with nothing in it. A caller who wants such a file repaired is asking for a
/// different verb than this one.
///
/// # Errors
///
/// [`Refusal::Reconstructed`], naming which of the two clauses the document does not satisfy —
/// RFC 0002 section 4.4's exit 4 rather than its 2, because this tree reads and draws such a
/// document and it is the *writer* that declines.
pub fn refuse_a_document_only_recovery_reads(
    document: &Document,
    root: ObjectId,
) -> Result<(), Refusal> {
    let catalog = document.get(root);
    let Some(catalog) = catalog.as_dict() else {
        return Err(Refusal::Reconstructed(format!(
            "§7.5.5's Table 15 makes /Root \"( Required; shall be an indirect reference ) The \
             catalog dictionary for the PDF file\", and object {} is not a dictionary; this \
             document is one only this reader's recovery reads, and rewriting it would state a \
             structure no producer wrote",
            root.number
        )));
    };
    let pages = catalog
        .get("Pages")
        .map_or(Object::Null, |value| document.resolve(value));
    if pages.as_dict().is_none() {
        return Err(Refusal::Reconstructed(
            "§7.7.2's Table 29 makes /Pages \"( Required; shall be an indirect reference ) The \
             page tree node that shall be the root of the document's page tree\", and this \
             catalog's does not resolve to one; this document is one only this reader's recovery reads, \
             and rewriting it would state a structure no producer wrote"
                .to_owned(),
        ));
    }
    Ok(())
}

/// The source's catalog and its information dictionary, and everything they reach, copied into
/// the assembly with the edits in their slots.
///
/// # Errors
///
/// [`Refusal::Assembly`] where the output cannot number an object or an edit's slot is not the
/// one the walk reserved.
pub(crate) fn copy_document(
    assembly: &mut Assembly<'_>,
    document: &Document,
    root: ObjectId,
    prune: bool,
    mut images: Option<&mut ImageRecompressor>,
    edits: &BTreeMap<ObjectId, Object>,
) -> Result<(), Refusal> {
    let mapped = copy_closure_with(
        assembly,
        document,
        root,
        prune,
        images
            .as_deref_mut()
            .map(|pass| pass as &mut dyn pdf_syntax::serialize::Substitute),
        edits,
    )
    .map_err(|error| Refusal::Assembly(error.to_string()))?;
    assembly.set_root(mapped);
    // §14.3.3's document information dictionary is the trailer's second root: nothing in the
    // catalog reaches it, so a walk from `/Root` alone would drop a document's title and author.
    // Direct or indirect (`information`, ADR 3719).
    let carried = crate::information::carry(document, |info| {
        copy_closure_with(
            assembly,
            document,
            info,
            prune,
            images
                .as_deref_mut()
                .map(|pass| pass as &mut dyn pdf_syntax::serialize::Substitute),
            edits,
        )
        .map(Some)
    })
    .and_then(|carried| carried.map(|info| info.place(assembly)).transpose())
    .map_err(|error| Refusal::Assembly(error.to_string()))?;
    assembly.set_info(carried);
    place_edits(assembly, edits).map_err(|error| Refusal::Assembly(error.to_string()))?;
    Ok(())
}

/// Takes §12.8.4.3's `/DSS` out of the catalog a whole-file rewrite writes, as split and merge
/// leave it out (ADR 9319).
///
/// §12.8.4.2 gives the store one purpose: "\[t]o facilitate long term signature validation", it
/// holds the certificates, CRLs and OCSP responses that verify a signature "at a later time". A
/// rewrite states no signature of the source ([`Unsigning::unsigned_objects`]), so the store
/// validates nothing in the file it would be written into; [`report_unsigning`] names it.
pub(crate) fn without_the_security_store(document: &Document, root: ObjectId, edits: &mut Edits) {
    let catalog = edits
        .get(&root)
        .cloned()
        .unwrap_or_else(|| document.get(root));
    let Object::Dictionary(mut catalog) = catalog else {
        return;
    };
    if catalog.remove("DSS").is_some() {
        edits.insert(root, Object::Dictionary(catalog));
    }
}

/// The warnings for every signature the rewritten file no longer states
/// ([`Unsigning::unsigned_objects`]), and for the validation data it no longer carries
/// ([`without_the_security_store`]).
pub(crate) fn report_unsigning(
    document: &Document,
    root: ObjectId,
    unsigning: &Unsigning,
    source: usize,
    report: &mut Report,
) {
    report.warnings.extend(crate::signatures::warnings(
        unsigning,
        source,
        "the rewritten file",
    ));
    if document
        .get_key_of(root, "Perms")
        .is_some_and(|perms| !perms.is_null())
    {
        report.warnings.push(Warning {
            source,
            page: None,
            detail: "§12.8.2.2 and §12.8.2.3: the catalog's /Perms names signatures computed \
                     over this source's bytes, which the rewritten file is not, so it states no \
                     /Perms"
                .to_owned(),
        });
    }
    if document
        .get_key_of(root, "DSS")
        .is_some_and(|store| !store.is_null())
    {
        report.warnings.push(Warning {
            source,
            page: None,
            detail: "§12.8.4.3: the catalog's /DSS holds the validation data of this source's \
                     signatures, which the rewritten file does not state, so it states no /DSS"
                .to_owned(),
        });
    }
}

/// How many objects the source's trailer declares, less §7.5.4's free head.
///
/// Table 15's `/Size` is "\[t]he total number of entries in the PDF file's cross-reference
/// table", and entry 0 "shall always be free", so the count of objects a reader could ask for
/// is one less. A document whose `/Size` is absent or nonsense counts as none rather than as a
/// guess.
fn declared_objects(document: &Document) -> u32 {
    document
        .trailer()
        .get("Size")
        .and_then(Object::as_integer)
        .and_then(|size| u32::try_from(size).ok())
        .map_or(0, |size| size.saturating_sub(1))
}
