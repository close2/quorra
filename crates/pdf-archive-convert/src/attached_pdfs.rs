//! A PDF attached to a document, converted by this same converter and kept as the file it is.
//!
//! ISO 19005-2 section 6.8 admits an embedded file that conforms to a part of ISO 19005, and
//! ISO 19005-4 section 6.9 says the same of a plain PDF/A-4 file. So an attached PDF that does not
//! conform has an answer that keeps more than its pages laid out in the archive: converted, it is
//! still a file a person can open and save, with its own text, outline and page sizes
//! (`doc/adr/11651`). The row asks for it with `attached-pdf = "convert"`, and what this file does
//! not convert is answered as the row answers any other file (`super::drawn`, `super::prepare`).
//!
//! # What bounds it
//!
//! - **Depth**: the inner conversion is [`super::derived::convert`]'s, whose plan converts no file
//!   attached to the file, so there is one level.
//! - **Number**: [`super::prepare::MOST_ATTACHMENTS_AS_PAGES`] PDFs are tried.
//! - **Work**: the PDFs tried hold together no more bytes than one stream may, the files written
//!   are charged to the budget the derived files share, and the decisions of every inner conversion
//!   come out of one count (`super::decisions`). No clock is asked, so a document converts to the
//!   same file on any machine.
//!
//! # Only a file the archive still names
//!
//! A file kept in a place the same conversion takes away would leave with no word said. So a file
//! is kept only where the name tree of ISO 32000-2 §7.7.4, the `/AF` of the catalog or of a page
//! (§14.13), or a file attachment annotation nothing hides (§12.5.6.15) names it.

use std::collections::{BTreeMap, BTreeSet};

use pdf_model::{Pages, page_annots};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object, ObjectId};

use super::config::Placement;
use super::decisions::Decisions;
use super::report::{AttachmentAnswer, AttachmentOutcome};
use super::sites;

/// §12.5.3's Table 167: the flags `Invisible`, `Hidden`, `NoView` and `ToggleNoView`, any of which
/// gives a row of ISO 19005 a reason to take the annotation away.
const HIDES: i64 = (1 << 0) | (1 << 1) | (1 << 5) | (1 << 8);

/// The attached PDFs one conversion keeps as files.
#[derive(Default)]
pub(super) struct AttachedPdfs {
    /// The whole stream written for each embedded file converted.
    pub(super) files: BTreeMap<ObjectId, Object>,
    /// What the report says of each.
    pub(super) outcomes: Vec<AttachmentOutcome>,
}

/// A specification that may keep its file: the object the report names, the name it gives and the
/// streams it embeds.
struct Candidate {
    at: ObjectId,
    name: String,
    streams: BTreeSet<ObjectId>,
}

/// What the archive names a file by, as the source states it.
struct Named {
    /// The specifications that are objects.
    specifications: BTreeSet<ObjectId>,
    /// The catalog and the pages, whose `/AF` may hold one written in place.
    associating: BTreeSet<ObjectId>,
    /// The file attachment annotations nothing hides, whose `/FS` may be one.
    annotations: BTreeSet<ObjectId>,
}

impl AttachedPdfs {
    /// Converts the PDFs that fail `site`, each to the part the target admits an attachment of.
    pub(super) fn of(
        document: &Document,
        input: &pdf_archive::Report,
        plan: &super::ArchivePlan,
        (budget, decisions): (&pdf_transform::Budget, Decisions<'_>),
        held: &mut usize,
        site: &'static str,
    ) -> Self {
        let mut out = Self::default();
        let mut read = 0_usize;
        let mut converted: BTreeMap<ObjectId, Option<super::derived::Converted>> = BTreeMap::new();
        for candidate in candidates(document, input, plan.target, site) {
            for at in &candidate.streams {
                if converted.contains_key(at) {
                    continue;
                }
                let bytes = document
                    .get(*at)
                    .as_stream()
                    .and_then(|stream| document.decoded_stream_data(stream));
                let Some(bytes) = bytes else { continue };
                read = read.saturating_add(bytes.len());
                if read > budget.limits.max_stream_len {
                    return out;
                }
                // not a repair: a file this refuses takes the row's next step, where the same
                // conversion is asked for its pages and its refusal is the sentence given.
                let made = super::derived::convert(
                    plan,
                    (budget, decisions),
                    held,
                    &bytes,
                    Placement::Attach,
                    "the PDF the embedded file holds",
                )
                .ok();
                converted.insert(*at, made);
            }
            let made: Option<Vec<_>> = candidate
                .streams
                .iter()
                .map(|at| {
                    converted
                        .get(at)
                        .and_then(Option::as_ref)
                        .map(|made| (*at, made))
                })
                .collect();
            let Some(made) = made.filter(|made| !made.is_empty()) else {
                continue;
            };
            let mut lost = super::Losses::default();
            let mut target = String::new();
            for (at, made) in made {
                if let Some(stream) = document.get(at).as_stream() {
                    let written = super::remedies::derived_stream(
                        &stream.dict,
                        "application/pdf",
                        &made.bytes,
                    );
                    out.files.insert(at, written);
                }
                lost = made
                    .conversion
                    .losses()
                    .iter()
                    .fold(lost, super::Losses::with);
                target = made.target.to_string();
            }
            out.outcomes.push(AttachmentOutcome {
                site,
                object: candidate.at,
                name: candidate.name,
                annotations: Vec::new(),
                answer: AttachmentAnswer::KeptConverted(target),
                stated_on: None,
                lost: lost.iter().collect(),
            });
        }
        out
    }
}

/// The specifications of `site`'s findings whose every file is a PDF and which the archive names.
fn candidates(
    document: &Document,
    input: &pdf_archive::Report,
    target: pdf_archive::Target,
    site: &'static str,
) -> Vec<Candidate> {
    let Ok((failing, _)) = sites::objects_named(input, &[site]) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    // Read only where a file is a PDF: it walks every page.
    let mut named: Option<Named> = None;
    for id in failing {
        let object = document.get(id);
        let Some(dict) = object.as_dict() else {
            continue;
        };
        let mut specifications: Vec<(Dictionary, bool)> = Vec::new();
        if document.get_key(dict, "EF").as_dict().is_some() {
            specifications.push((dict.clone(), true));
        } else {
            sites::failing_in_place(document, dict, target, &mut |specification| {
                specifications.push((specification.clone(), false));
            });
        }
        for (specification, is_object) in specifications {
            let Some(streams) = pdfs_of(document, &specification) else {
                continue;
            };
            if out.len() >= super::prepare::MOST_ATTACHMENTS_AS_PAGES {
                return out;
            }
            let named = named.get_or_insert_with(|| Named::of(document));
            let stays = if is_object {
                named.specifications.contains(&id)
            } else {
                named.holds(document, id, dict, &streams)
            };
            if stays {
                out.push(Candidate {
                    at: id,
                    name: sites::specification_file_name(document, &specification),
                    streams,
                });
            }
        }
    }
    out
}

/// The streams a specification embeds, where each of them is a PDF and it names no related files
/// (§7.11.4.2), which this file does not convert.
fn pdfs_of(document: &Document, specification: &Dictionary) -> Option<BTreeSet<ObjectId>> {
    let streams = sites::embedded_streams_of(document, specification)?;
    streams
        .iter()
        .all(|at| {
            document
                .get(*at)
                .as_stream()
                .and_then(|stream| document.decoded_stream_data(stream))
                .is_some_and(|bytes| {
                    super::drawn::shape_of(&bytes) == Some(super::drawn::Shape::Pdf)
                })
        })
        .then_some(streams)
}

impl Named {
    /// Reads the name tree, the catalog and every page.
    fn of(document: &Document) -> Self {
        let mut out = Self {
            specifications: super::cover_sheet::specifications(document),
            associating: BTreeSet::new(),
            annotations: BTreeSet::new(),
        };
        if let Ok(catalog) = document.catalog() {
            out.associated(document, &catalog);
        }
        if let Some(root) = document
            .trailer()
            .get("Root")
            .and_then(Object::as_reference)
        {
            out.associating.insert(root);
        }
        for page in Pages::new(document).every().into_iter().flatten() {
            out.associated(document, &page.dict);
            out.associating.extend(page.id);
            let Object::Array(annotations) = page_annots(document, &page.dict) else {
                continue;
            };
            for at in annotations.iter().filter_map(Object::as_reference) {
                let annotation = document.get(at);
                let Some(annotation) = annotation.as_dict().filter(|it| attaches(document, it))
                else {
                    continue;
                };
                out.annotations.insert(at);
                out.specifications
                    .extend(annotation.get("FS").and_then(Object::as_reference));
            }
        }
        out
    }

    /// Takes the specifications one object's `/AF` names.
    fn associated(&mut self, document: &Document, dict: &Dictionary) {
        if let Object::Array(files) = document.get_key(dict, "AF") {
            self.specifications
                .extend(files.iter().filter_map(Object::as_reference));
        }
    }

    /// Whether the specification embedding `streams`, written in place inside object `id`, stands
    /// where the archive keeps it: the annotation's `/FS`, an `/AF`, or a node of the name tree.
    fn holds(
        &self,
        document: &Document,
        id: ObjectId,
        dict: &Dictionary,
        streams: &BTreeSet<ObjectId>,
    ) -> bool {
        let keys: &[&str] = if self.annotations.contains(&id) {
            &["FS"]
        } else if self.associating.contains(&id) {
            &["AF", "Names"]
        } else if dict.get("Names").is_some() || dict.get("EmbeddedFiles").is_some() {
            &["Names", "EmbeddedFiles"]
        } else {
            &[]
        };
        keys.iter().filter_map(|key| dict.get(key)).any(|entry| {
            let mut found = false;
            sites::in_place_specifications(document, entry, 0, &mut |specification| {
                found |=
                    sites::embedded_streams_of(document, specification).as_ref() == Some(streams);
            });
            found
        })
    }
}

/// Whether an annotation is a file attachment no flag hides.
fn attaches(document: &Document, annotation: &Dictionary) -> bool {
    let subtype = document.get_key(annotation, "Subtype");
    let flags = document.get_key(annotation, "F").as_integer().unwrap_or(0);
    subtype
        .as_name()
        .is_some_and(|subtype| subtype.as_bytes() == b"FileAttachment")
        && flags & HIDES == 0
}
