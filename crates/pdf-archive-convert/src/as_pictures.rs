//! A document no other answer brings to its target, written as a new file of one picture a page
//! (ADR 11577): the loss [`super::Loss::DocumentAsImages`].
//!
//! # Where it stands
//!
//! `doc/scope-ratifications.md`, *A page, or a document, archived as the picture this reader draws
//! of it*: the last step of a list, taken only by a profile that names it (`[profile]
//! document-as-images`). Everything else runs first, and this runs where it wrote no file: the
//! source's structure cannot be written again, the output does not stand, or a requirement has no
//! answer left. A document refused because the profile answers a failing site `stop` or leaves untaken
//! the key that lifts a refusal ([`Because::Declined`]), because its signatures are to be kept, or
//! because a tool it names has not run yet keeps its refusal: those are answers, and not the want of
//! one. A document whose pages are to be built from its form when it is opened (ISO 32000-2 Table 29's
//! `NeedsRendering`) is refused too, since the pages it holds are not the ones it shows.
//!
//! # What is written
//!
//! A file of this program's own objects: a catalog, one page tree node, and for each page the window
//! shows one page of the size it has there, with the picture the window draws, its annotations drawn
//! too, and under it the characters the file names, invisible
//! (`super::fonts::photographed::whole`). That file is then converted as any source is, so its
//! colours, its metadata, its history and its own verdict are the ordinary ones.
//!
//! Beside the pages it carries what says which document this is: the document information
//! dictionary, the metadata packet and the language. What one of them holds may be what defeated the
//! first conversion, so a file that does not stand with all of them is written with the information
//! dictionary alone, and then with none ([`Carried`]); which one it was is named.
//!
//! The bookmarks, the page labels and the links are written again for the new pages, each that still
//! leads somewhere ([`ways`], ADR 11590), and the files the document holds are filed in it, where the
//! second conversion answers for them as it does for any document's ([`files`], ADR 11614). What goes
//! is named by the loss: the text as text, tags, layers, form fields and scripts.

mod files;
mod ways;

use std::collections::BTreeMap;
use std::fmt::Write as _;

use pdf_archive::{Flavour, Target};
use pdf_model::Pages;
use pdf_model::attachment::Attachment;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::{Document, Limits};
use pdf_transform::{Declined, Refusal, Report, Sinks};

use super::decision::{Because, Decision};
use super::fonts::{Gate, PhotographedPage, every_page, recorded_pages};
use super::prepare::Spare;
use super::recovered::{NotHeld, count_the_reader_fell_short_of};
use super::sites::xfa_form_is_dynamic;
use super::to_unicode::unknown::UNICODE_REQUIREMENTS;
use super::{ArchivePlan, Conversion, Loss, Pass, Run};

pub use files::Files;
pub use ways::Ways;

/// The entries of ISO 32000-2 Table 349 that are text or a date, and so stand by themselves.
const INFORMATION: [&str; 8] = [
    "Title",
    "Author",
    "Subject",
    "Keywords",
    "Creator",
    "Producer",
    "CreationDate",
    "ModDate",
];

/// How many refused requirements a note names before it counts the rest.
const MOST_REASONS: usize = 8;

/// The most bytes of a reason a note repeats: it goes into the file's history.
const MOST_OF_A_REASON: usize = 2_000;

/// The most bytes of one refused row's cause a note repeats, so that several causes fit in a reason.
const MOST_OF_A_DETAIL: usize = 600;

/// What the new file carries of what says which document it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carried {
    /// The information dictionary, the metadata packet, the language, the ways through the
    /// document, and its attached files.
    Everything,
    /// The information dictionary's text and dates, the ways through the document, and its attached
    /// files.
    Information,
    /// The ways through the document, which are its bookmarks, page labels and links, and its attached
    /// files.
    Ways,
    /// All of it but the attached files.
    WithoutFiles,
    /// None of it.
    Nothing,
}

impl Carried {
    /// What is carried, for the report and the file's history.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Everything => {
                "with the document information, the metadata and the language the source states, where \
                 it states them"
            }
            Self::Information => {
                "with the document information the source states, and without its metadata packet and \
                 its language, because no file with them stood"
            }
            Self::Ways => {
                "without the document information, the metadata packet and the language of the source, \
                 because no file with them stood"
            }
            Self::WithoutFiles => {
                "with the document information, the metadata and the language the source states, where \
                 it states them, and without its attached files, because no file with them stood"
            }
            Self::Nothing => {
                "without the document information, the metadata packet, the language, the bookmarks, \
                 the page labels, the links and the attached files of the source, because no file with \
                 them stood"
            }
        }
    }
}

/// A document written as pictures, as the report and the file's own history name it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentAsPictures {
    /// Why no other answer made a file.
    pub because: String,
    /// How many pages were drawn, each a page of the archive.
    pub pages: usize,
    /// What was carried beside them.
    pub carried: Carried,
    /// The bookmarks, page labels and links written for the new pages, and those left out.
    pub ways: Ways,
    /// The attached files filed in the new file, and those left out.
    pub files: Files,
    /// The pages the source states and does not hold, where the caller authorised
    /// [`Loss::PageNotHeld`]; `None` where it states no more than were drawn.
    pub not_held: Option<NotHeld>,
}

impl DocumentAsPictures {
    /// What was done, as one sentence for the report and the file's history.
    #[must_use]
    pub fn sentence(&self) -> String {
        let mut out = format!(
            "document-as-images: the document is written as a new file of {} page(s), each one \
             picture of the page as this viewer drew it with its annotations, {}. Its text lies \
             invisible under the pictures; its tags, layers, form fields and scripts are \
             not in the archive.",
            self.pages,
            self.carried.words()
        );
        let ways = self.ways.sentence();
        if !ways.is_empty() {
            let _ = write!(out, " Of the ways through it, {ways}.");
        }
        let files = self.files.sentence();
        if !files.is_empty() {
            let _ = write!(out, " {files}.");
        }
        if let Some(held) = &self.not_held {
            // Writing into a `String` cannot fail.
            let _ = write!(
                out,
                " page-not-held: {} states {} pages and the archive holds {}.",
                held.stated_by, held.stated, held.carried
            );
        }
        let _ = write!(
            out,
            " Nothing that keeps more made a file: {}",
            self.because
        );
        out
    }
}

/// The new file, open, and what it holds.
pub(super) struct Pictured {
    /// The file, read as a source is.
    pub(super) document: Document,
    /// What it holds.
    pub(super) said: Said,
}

/// What a file of pictures holds, as the report, the history and the statement page say it.
#[derive(Debug)]
pub(super) struct Said {
    /// What was done.
    pub(super) note: DocumentAsPictures,
    /// Each page's picture.
    pub(super) pages: Vec<PhotographedPage>,
}

impl Said {
    /// [`DocumentAsPictures::sentence`], then each page, for the file's history.
    pub(super) fn history(&self) -> String {
        format!("{}. {}", self.note.sentence(), recorded_pages(&self.pages))
    }
}

/// `first`, or the document written as pictures where `first` made no file, the plan takes the loss
/// and the module comment's three exceptions do not hold.
///
/// `before` is what the report said before the first conversion.
///
/// # Errors
///
/// `first`'s own refusal, where no file is written in its place, and [`Refusal::Sink`].
pub(super) fn instead(
    run: Run<'_>,
    first: Result<Conversion, Refusal>,
    before: &Report,
    sinks: &dyn Sinks,
    report: &mut Report,
) -> Result<Conversion, Refusal> {
    let plan = run.plan;
    if !plan.authorised.grants(Loss::DocumentAsImages) || !offered(plan.target) {
        return first;
    }
    let Some(because) = nothing_else_left(plan, &first, before, report) else {
        return first;
    };
    let Some(source) = run.documents.get(run.at) else {
        return first;
    };
    // The pages such a file holds stand in for the ones its form is to be built into, a request to
    // open it elsewhere most often: a picture of them is no picture of the document.
    // Nor is one where the configuration wants the form's data on a page, which such a file does not hold.
    if xfa_form_is_dynamic(source)
        && (!plan.forms.remove_dynamic_xfa || plan.forms.dynamic_data_as_pages)
    {
        return first;
    }
    let files = files::of(source);
    if files.is_empty() && matches!(plan.target, Target::Four(Flavour::F)) {
        return first;
    }
    let mut why = None;
    for carried in [
        Carried::Everything,
        Carried::Information,
        Carried::Ways,
        Carried::WithoutFiles,
        Carried::Nothing,
    ] {
        if carried == Carried::WithoutFiles && files.is_empty() {
            continue;
        }
        let pictured = match drawn(run, source, (&because, carried, &files)) {
            Ok(pictured) => pictured,
            Err(not_drawn) => {
                why = Some(not_drawn);
                break;
            }
        };
        let mut second = before.clone();
        let converted = super::run_every_step(
            Run {
                pictured: Some(&pictured),
                ..run
            },
            sinks,
            &mut second,
            Pass::Source,
        );
        match converted {
            Err(refusal @ Refusal::Sink { .. }) => return Err(refusal),
            Ok(mut conversion) if second.outputs.len() > before.outputs.len() => {
                conversion.photographed = pictured.said.pages;
                *report = second;
                return Ok(conversion);
            }
            Ok(_) => {
                why = Some(refused_for(&second, before.refused.len()));
            }
            Err(refusal) => why = Some(refusal.to_string()),
        }
    }
    if let (Ok(_), Some(why)) = (&first, why) {
        report.refused.push(Declined {
            source: plan.source,
            page: None,
            subject: "the document as pictures (document-as-images)".to_owned(),
            detail: format!("tried last, and it made no file either: {why}"),
        });
    }
    first
}

/// Whether a file of pictures can meet `target`: Level A of ISO 19005-2 asks tags, which it has not.
/// ISO 19005-4 Annex A.2 asks an embedded file of its level F, which [`instead`] looks for.
const fn offered(target: Target) -> bool {
    Gate::admits(target)
}

/// Why the first conversion made no file, where it is for want of an answer; `None` where a file was
/// written or where what stopped it is an answer somebody gave.
fn nothing_else_left(
    plan: &ArchivePlan,
    first: &Result<Conversion, Refusal>,
    before: &Report,
    report: &Report,
) -> Option<String> {
    if !report.requested.is_empty() {
        return None;
    }
    match first {
        Err(refusal @ (Refusal::Reconstructed(_) | Refusal::Assembly(_))) => {
            Some(cut(refusal.to_string(), MOST_OF_A_REASON))
        }
        Err(_) => None,
        Ok(conversion) => {
            let signatures_stop = conversion
                .signatures
                .as_ref()
                .is_some_and(|signed| !signed.decision.proceeds());
            let stops = conversion
                .decided
                .iter()
                .filter(|decided| !decided.decision.proceeds())
                .map(|decided| decided.requirement)
                .chain(
                    conversion
                        .achieved
                        .iter()
                        .flat_map(|achieved| achieved.still_failing.iter().copied()),
                )
                .any(|row| plan.stopped.stops_at(row));
            let declined = conversion
                .decided
                .iter()
                .any(|decided| matches!(decided.decision, Decision::Refused(Because::Declined(_))));
            (report.outputs.len() == before.outputs.len()
                && !signatures_stop
                && !stops
                && !declined)
                .then(|| refused_for(report, before.refused.len()))
        }
    }
}

/// What `report` refused after its first `known` refusals: each subject and the cause given for it.
fn refused_for(report: &Report, known: usize) -> String {
    let refused: Vec<&Declined> = report.refused.iter().skip(known).collect();
    let more = match refused.len().saturating_sub(MOST_REASONS) {
        0 => String::new(),
        more => format!("; and {more} more"),
    };
    let named: Vec<String> = refused
        .into_iter()
        .take(MOST_REASONS)
        .map(|declined| {
            let detail = cut(declined.detail.clone(), MOST_OF_A_DETAIL);
            format!("{}, {detail}", declined.subject)
        })
        .collect();
    cut(format!("{}{more}", named.join("; ")), MOST_OF_A_REASON)
}

/// `reason` as far as `most` bytes.
fn cut(mut reason: String, most: usize) -> String {
    if reason.len() > most {
        let end = (0..=most)
            .rev()
            .find(|&at| reason.is_char_boundary(at))
            .unwrap_or(0);
        reason.truncate(end);
        reason.push('\u{2026}');
    }
    reason
}

/// The file the pages of `source` are drawn into, open; or why there is none.
fn drawn(
    run: Run<'_>,
    source: &Document,
    (because, carried, files): (&str, Carried, &[Attachment]),
) -> Result<Pictured, String> {
    let plan = run.plan;
    let empty = an_empty_file();
    let file = Document::open(empty).map_err(|error| error.to_string())?;
    let mut spare = Spare::of(&file);
    let fenced = super::fenced::Fenced::default();
    let gate = Gate::new(
        plan.target,
        (
            true,
            true,
            true,
            plan.authorised.grants(Loss::PictureIncomplete),
        ),
        &fenced,
        run.pictures,
    )
    .with_characters(plan.authorised_at_any(&UNICODE_REQUIREMENTS), plan.target);
    let said = |because: Because| because.sentence().to_owned();
    let every = every_page(source, gate, (&file, &mut spare, PAGE_TREE)).map_err(said)?;
    let naming_nothing = pdf_transform::page_tree::children_not_held(source).naming_nothing;
    let (not_held, _) = count_the_reader_fell_short_of(
        source,
        every.kids.len(),
        naming_nothing,
        plan.authorised.grants(Loss::PageNotHeld),
    )
    .map_err(|refusal| refusal.to_string())?;
    let mut written = every.written;
    let mut catalog = dictionary([
        ("Type", Object::Name(Name::new(&b"Catalog"[..]))),
        ("Pages", Object::Reference(PAGE_TREE)),
    ]);
    if matches!(carried, Carried::Everything | Carried::WithoutFiles) {
        packet_and_language(source, (&file, &mut spare), &mut written, &mut catalog)?;
    }
    let ways = if carried == Carried::Nothing {
        Ways::default()
    } else {
        let from: Vec<usize> = every
            .pages
            .iter()
            .map(|page| page.page.saturating_sub(1))
            .collect();
        ways::carry(
            source,
            (&every.kids, &from),
            (&file, &mut spare),
            &mut written,
            &mut catalog,
        )?
    };
    let files = if matches!(carried, Carried::WithoutFiles | Carried::Nothing) {
        Files::default()
    } else {
        files::carry(
            source,
            files,
            (&file, &mut spare),
            &mut written,
            &mut catalog,
        )?
    };
    written.insert(CATALOG, Object::Dictionary(catalog));
    let count = i64::try_from(every.kids.len()).unwrap_or(i64::MAX);
    let kids: Vec<Object> = every.kids.iter().copied().map(Object::Reference).collect();
    written.insert(
        PAGE_TREE,
        Object::Dictionary(dictionary([
            ("Type", Object::Name(Name::new(&b"Pages"[..]))),
            ("Kids", Object::Array(kids.into())),
            ("Count", Object::Integer(count)),
        ])),
    );
    let trailer = trailer_of(source, carried, (&file, &mut spare), &mut written)?;
    let bytes = pdf_syntax::write::incremental_update_extending(&file, &written, &[], &trailer)
        .map_err(|error| error.to_string())?;
    let document =
        Document::open_with_limits(bytes, Limits::DEFAULT).map_err(|error| error.to_string())?;
    if Pages::new(&document).len() != every.kids.len() {
        return Err(NOT_READ_BACK.to_owned());
    }
    Ok(Pictured {
        document,
        said: Said {
            note: DocumentAsPictures {
                because: because.to_owned(),
                pages: every.kids.len(),
                carried,
                ways,
                files,
                not_held,
            },
            pages: every.pages,
        },
    })
}

/// The new file's trailer entries: the document information the source states, where it is carried.
fn trailer_of(
    source: &Document,
    carried: Carried,
    (file, spare): (&Document, &mut Spare),
    written: &mut BTreeMap<ObjectId, Object>,
) -> Result<Dictionary, String> {
    let mut trailer = Dictionary::new();
    if matches!(carried, Carried::Ways | Carried::Nothing) {
        return Ok(trailer);
    }
    let information = information_of(source);
    if !information.is_empty() {
        let at = spare
            .take(file)
            .ok_or_else(|| super::attach::NO_SPARE_OBJECT.to_owned())?;
        written.insert(at, Object::Dictionary(information));
        trailer.insert(Name::new(&b"Info"[..]), Object::Reference(at));
    }
    Ok(trailer)
}

/// Puts the source's language and its metadata packet into the new file's `catalog`, where it states
/// them.
fn packet_and_language(
    source: &Document,
    (file, spare): (&Document, &mut Spare),
    written: &mut BTreeMap<ObjectId, Object>,
    catalog: &mut Dictionary,
) -> Result<(), String> {
    let stated = source.catalog().unwrap_or_default();
    if let Object::String(language) = source.get_key(&stated, "Lang") {
        catalog.insert(Name::new(&b"Lang"[..]), Object::String(language));
    }
    if let Object::Stream(packet) = source.get_key(&stated, "Metadata")
        && let Some(bytes) = source.decoded_stream_data(&packet)
    {
        let at = spare
            .take(file)
            .ok_or_else(|| super::attach::NO_SPARE_OBJECT.to_owned())?;
        written.insert(at, packet_of(bytes.to_vec()));
        catalog.insert(Name::new(&b"Metadata"[..]), Object::Reference(at));
    }
    Ok(())
}

/// Why the new file is not gone on with.
const NOT_READ_BACK: &str = "the file of pictures does not read back with every page it was given";

/// The information dictionary's entries of [`INFORMATION`] that are strings.
fn information_of(source: &Document) -> Dictionary {
    let mut out = Dictionary::new();
    let stated = source.get_key(source.trailer(), "Info");
    let Some(stated) = stated.as_dict() else {
        return out;
    };
    for key in INFORMATION {
        if let value @ Object::String(_) = source.get_key(stated, key) {
            out.insert(Name::new(key.as_bytes()), value);
        }
    }
    out
}

/// A metadata stream of `bytes` (ISO 32000-2 Table 347).
fn packet_of(bytes: Vec<u8>) -> Object {
    Object::Stream(std::sync::Arc::new(Stream {
        dict: dictionary([
            ("Type", Object::Name(Name::new(&b"Metadata"[..]))),
            ("Subtype", Object::Name(Name::new(&b"XML"[..]))),
        ]),
        data: bytes.into(),
        decryption_failed: false,
    }))
}

/// A dictionary of `entries`.
fn dictionary(entries: impl IntoIterator<Item = (&'static str, Object)>) -> Dictionary {
    let mut out = Dictionary::new();
    for (key, value) in entries {
        out.insert(Name::new(key.as_bytes()), value);
    }
    out
}

/// The new file's catalog.
const CATALOG: ObjectId = ObjectId {
    number: 1,
    generation: 0,
};

/// The new file's one page tree node.
const PAGE_TREE: ObjectId = ObjectId {
    number: 2,
    generation: 0,
};

/// A file of a catalog and a page tree of no page, for the pages to be written into: its numbers
/// are not the source's, so a source with no number left has room here.
fn an_empty_file() -> Vec<u8> {
    let objects = [
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n",
        "2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n",
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut table = String::from("xref\n0 3\n0000000000 65535 f\r\n");
    for object in objects {
        // Writing into a `String` cannot fail.
        let _ = write!(table, "{:010} 00000 n\r\n", out.len());
        out.push_str(object);
    }
    let at = out.len();
    let _ = write!(
        out,
        "{table}trailer\n<< /Size 3 /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
    );
    out.into_bytes()
}
