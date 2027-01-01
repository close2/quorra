//! `attachments` — §7.11.4's embedded files, listed or extracted, RFC 0002 section 6.6's read
//! direction.
//!
//! Plumbing over readers that already ship. `pdf_model::attachment::attachments` reads two of
//! the homes an embedded file has — the catalog's `/EmbeddedFiles` name tree (§7.7.4) and the
//! catalog's `/AF` associated files (§14.13) — deduplicated by stream, exactly as the viewer's
//! files panel lists them. The third home is §12.5.6.15's file attachment annotation, which
//! "contains a reference to a file, which typically shall be embedded in the PDF file", under
//! Table 187's required `/FS` and reachable from no tree: every page's `/Annots` is walked for
//! `/Subtype /FileAttachment` and `pdf_model::attachment::of_annotation` reads each — the
//! viewer's own reader, which is what makes the annotation's `/Contents` the description, as
//! that clause's one `shall` requires. A file the tree names *and* an annotation carries is one
//! file, deduplicated by stream as the first two homes already are, and listed once under the
//! home that came first: the tree's. An annotation's file is listed with its page.
//!
//! **Then the files §14.13 associates with parts of the document that are neither**: a page, an
//! annotation, a form or image `XObject`, a run of marked content, and a structure element, which
//! is where the producer of a formula puts its `MathML`. `pdf_model::attachment::linked` reads them
//! (ADR 11625). A file there is listed with the page that carries it, and an element's with the
//! page its `/Pg` names, where it names one.
//!
//! The order is the document's: the tree's files, then the catalog's and the document parts'
//! `/AF`; then page by page the file attachments in `/Annots` order and the associated files of
//! the page; then the structure tree's, in its order. So an ordinal names the same file on every
//! run.
//!
//! # The write direction, on §7.5.6 alone
//!
//! `--attach` (pdftk's `attach_files`) is RFC 0002 section 6.6's "smallest consumer of a
//! writer", and the writer it consumes is the one this tree already has: §7.5.6's incremental
//! update, `pdf_syntax::write::incremental_update`, the path the viewer saves a filled field
//! or an added annotation through (ADRs 0100, 0121). Nothing of the source is rewritten —
//! "changes shall be appended to the end of the file, leaving its original contents intact" —
//! so the output is the source's bytes, byte for byte, and then three new objects and one
//! replaced one:
//!
//! - §7.11.4's embedded file stream (Table 44's `/Type /EmbeddedFile`, Table 45's `/Params`
//!   with `/Size` and `/CheckSum` from the bytes, and the dates only where the caller stated
//!   one — RFC 0002 section 9: no clock);
//! - §7.11.3's file specification dictionary, indirect because Table 43 requires it where
//!   `/EF` is present, with `/F` and `/UF` both the name, `/EF` naming the stream under both
//!   keys, and `/Desc` where given;
//! - a new root for §7.7.4's `/EmbeddedFiles` name tree — every entry the old tree held, as
//!   the tree stated it, plus the new one, in one `/Names` node sorted as §7.9.6 requires;
//! - and whichever object held the tree, pointed at the new root: the old root's object where
//!   the tree was indirect, the name dictionary's where that was, and the catalog otherwise.
//!
//! **The whole tree is rewritten as one node rather than one leaf edited in place, and that is
//! a choice with a cost.** §7.9.6 permits it — "\[i]f the root node has a Names entry, it shall
//! be the only node in the tree" — and it makes the update the same three objects whatever
//! shape the producer chose; the cost is a document with thousands of embedded files paying
//! for all of them in one array, which no document in the corpus has. The values are kept as
//! the old leaves stated them, references included, so no file specification is copied.
//!
//! `pdf_syntax::Document` stays immutable: the update is a map of objects beside it, exactly
//! as `ViewState::save` builds one, and the document is read, never changed. The edit is
//! Table 22's bit 4 — see [`crate::Operation::Modify`]. ADR 0802.
//!
//! **The objects themselves are built by `pdf_model::attachment::filing`**, because the viewer's
//! edit log writes the same three and the same tree, and the crate graph runs this crate →
//! `viewer-core` (ADR 0800), so the one writer both can reach lives beside the reader in
//! `pdf-model`. What stays here is the verb: the object numbers, the refusals, the output and the
//! report. ADR 0814.
//!
//! # The third home, written: `--to-page`
//!
//! The same embedded file stream and file specification, filed by a §12.5.6.15 file attachment
//! annotation on a page instead of by the name tree — the home a table of data "can use … to
//! link to a spreadsheet file based on that data". Table 187's `/FS` is the specification, its
//! `/Name` one of the four the clause names ("PDF writers should include this entry"), and the
//! description goes in the annotation's `/Contents`, which the clause's one `shall` makes the
//! text a reader shows: "Interactive PDF processors shall use this entry rather than the
//! optional Desc entry". The page's `/Annots` is rewritten where it is — the array's own object
//! where the page references one, the page otherwise — for the reason `ViewState::save` gives:
//! inlining a referenced array would leave the old object in the file saying something else.
//! Its `/AP` is the one Table 166 asks a writer for — "\[a] PDF writer shall include an
//! appearance dictionary when writing or updating the PDF file except for the two cases listed
//! below" — and it is `pdf_model::appearance::for_annotation`'s, which draws the icon with the
//! same `pdf_model::icon` figures the viewer draws a file's own annotations with, so the file
//! carries this tree's one artwork rather than a second (ADR 7301). Where the annotation sits when
//! nobody says is a choice the standard leaves open, and [`OnPage::rect`] states it. ADR 0803.

use std::collections::{BTreeMap, HashSet};
use std::io::Write as _;
use std::sync::Arc;

use pdf_model::Pages;
use pdf_model::attachment::filing::{self, Holder, Tree};
use pdf_model::attachment::linked::{self, Carrier};
use pdf_model::attachment::{Attachment, attachments, of_annotation};
use pdf_model::pdfua::{self, Unshown};
use pdf_syntax::{
    Date, Document, FilterRefusal, MalformedChain, Object, ObjectId, Stream, StreamRefusal,
};

use crate::json::Value;
use crate::pattern::{Fill, Pattern};
use crate::{Declined, Listed, Origin, Output, Refusal, Report, Sinks, Warning};

/// §7.11.4's embedded files.
#[derive(Debug, Clone, PartialEq)]
pub struct AttachmentsPlan {
    /// Which source.
    pub source: usize,
    /// What to do with them.
    pub action: Action,
}

/// What an attachments plan does.
///
/// `PartialEq` without `Eq`, because [`OnPage`]'s rectangle is four reals.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Inventory only.
    List,
    /// Every embedded file, each named by the pattern — `%t` is the file's own name,
    /// sanitised, and `%d` its ordinal.
    SaveAll {
        /// How the outputs are named.
        names: Pattern,
    },
    /// One embedded file, by the name the document files it under or its own file name.
    Save {
        /// The name asked for.
        name: String,
        /// How the output is named; `%t` is the file's own name.
        names: Pattern,
    },
    /// One embedded file, by its place in [`Action::List`]'s inventory, counted from 1.
    ///
    /// **The place is the one identity two homes cannot share.** A name tree's key and an
    /// annotation's `/UF` may be one string, and two §12.5.6.15 annotations may each attach a
    /// file called `photo.jpg`, so [`Action::Save`]'s name finds the first of them and never the
    /// second (review 2395's F01). A caller that listed these same bytes and keeps the ordinal
    /// addresses exactly the file it listed.
    SaveAt {
        /// The place in the inventory, counted from 1.
        ordinal: usize,
        /// How the output is named; `%t` is the file's own name.
        names: Pattern,
    },
    /// A file written into the document as a new §7.11.4 embedded file, filed in §7.7.4's
    /// `/EmbeddedFiles` tree, by §7.5.6's incremental update. The one output is the whole
    /// updated document.
    Attach {
        /// The file's bytes.
        payload: Payload,
        /// The name it is filed under — Table 32's key, which "should match the value of F or
        /// UF", and so Table 43's `/F` and `/UF` as well.
        name: String,
        /// Table 43's `/Desc`, where the caller has one.
        description: Option<String>,
        /// Table 45's `/CreationDate` and `/ModDate`, both this, where the caller states one.
        /// None otherwise: this crate has no clock, and the same attachment is the same bytes
        /// on every run (RFC 0002 section 9).
        date: Option<Date>,
        /// How the output is named; `%t` is the attached file's name.
        names: Pattern,
        /// Filed by a §12.5.6.15 annotation on a page rather than by the name tree.
        on_page: Option<OnPage>,
    },
    /// An embedded file taken out of §7.7.4's `/EmbeddedFiles` tree by §7.5.6's incremental
    /// update: the tree rewritten without the entry, and the objects the entry alone reached
    /// marked free in the new cross-reference section. The one output is the whole updated
    /// document.
    Remove {
        /// The name the tree files it under.
        name: String,
        /// How the output is named; `%t` is the removed file's name.
        names: Pattern,
    },
    /// [`Action::Remove`] of the file at a place in [`Action::List`]'s inventory, counted from 1,
    /// for the reason [`Action::SaveAt`] gives.
    ///
    /// Only a file §7.7.4's tree files can be taken out of it, so the tree entry removed is the
    /// one whose key is the file's name **and** whose specification reaches the same embedded
    /// file stream — never another entry that happens to share the key's spelling. A file whose
    /// only home is an annotation or an `/AF` array is refused by name rather than answered with
    /// the removal of something else.
    RemoveAt {
        /// The place in the inventory, counted from 1.
        ordinal: usize,
        /// How the output is named; `%t` is the removed file's name.
        names: Pattern,
    },
}

/// Where a `--to-page` attachment's annotation goes.
#[derive(Debug, Clone, PartialEq)]
pub struct OnPage {
    /// The page, counted from 1 as a person counts.
    pub page: usize,
    /// Table 166's `/Rect`, `[x0 y0 x1 y1]` in the page's user space, where the caller stated
    /// one.
    ///
    /// **Where nobody states one, a 20-unit square 20 units in from the crop box's upper-left
    /// corner**, and that is a choice the standard leaves open: §12.5.6.15 says where the file
    /// goes and nothing about where the icon does. Twenty units is the side this tree draws a
    /// text annotation's icon at, and the upper-left is where a reader's eye starts on a page
    /// in a left-to-right script; a page rotated by `/Rotate` keeps the same user-space corner,
    /// which a caller who minds states a rectangle for.
    pub rect: Option<[f32; 4]>,
    /// Table 187's `/Name`, one of `Graph`, `PushPin`, `Paperclip` and `Tag`; `PushPin` — the
    /// table's default — where none is given, and written either way, because the table asks
    /// writers to include the entry.
    pub icon: Option<String>,
    /// The language the annotation's `/Contents` — the description, or the file's name — is
    /// written in, as a BCP 47 tag, where the person stated one (ADR 4603). It is stated as the
    /// `/Lang` of the element the annotation is filed under (ISO 32000-2 §14.9.2.2); nothing
    /// here guesses it.
    pub language: Option<String>,
}

impl OnPage {
    /// §12.5.6.15's four icon names, which are the only ones this tree draws.
    pub const ICONS: [&'static str; 4] = filing::ICONS;

    /// Table 187's default.
    pub const DEFAULT_ICON: &'static str = filing::DEFAULT_ICON;

    /// The side of the square placed where no rectangle is stated, in user-space units.
    pub const DEFAULT_SIDE: f32 = filing::DEFAULT_SIDE;
}

pub use pdf_model::attachment::filing::Payload;

/// One embedded file, as the inventory describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachmentEntry {
    /// Which source.
    pub source: usize,
    /// The name the document files it under — the name-tree key, or the file specification's
    /// name where it came by `/AF`.
    pub name: String,
    /// Table 43's `/UF` or `/F`, the file's own name.
    pub file_name: Option<String>,
    /// Table 43's `/Desc`.
    pub description: Option<String>,
    /// Table 45's `/Subtype`, the media type.
    pub media_type: Option<String>,
    /// Table 46's `/Size`, the uncompressed length the file states.
    pub size: Option<i64>,
    /// Table 46's `/CreationDate`, as the file spells it.
    pub created: Option<String>,
    /// Table 46's `/ModDate`.
    pub modified: Option<String>,
    /// Table 43's `/AFRelationship`.
    pub relationship: String,
    /// The page that carries it, counted from 1: by a §12.5.6.15 annotation, by §14.13's `/AF` of
    /// the page or of something on it, or by a structure element that names the page. `None`
    /// where the document carries it as a whole.
    pub page: Option<usize>,
}

impl AttachmentEntry {
    /// The entry from the reader's own record.
    fn of(source: usize, found: &Found) -> Self {
        let attachment = &found.attachment;
        Self {
            source,
            page: found.page,
            name: attachment.name.clone(),
            file_name: attachment.file_name.clone(),
            description: attachment.description.clone(),
            media_type: attachment.media_type.clone(),
            size: attachment.size,
            created: attachment.created.clone(),
            modified: attachment.modified.clone(),
            relationship: format!("{:?}", attachment.relationship),
        }
    }

    /// The entry as JSON.
    pub(crate) fn to_json(&self) -> Value {
        Value::Object(vec![
            ("kind".to_owned(), Value::text("attachment")),
            ("source".to_owned(), Value::count(self.source)),
            ("name".to_owned(), Value::text(self.name.clone())),
            (
                "file_name".to_owned(),
                Value::optional(self.file_name.clone()),
            ),
            (
                "description".to_owned(),
                Value::optional(self.description.clone()),
            ),
            (
                "media_type".to_owned(),
                Value::optional(self.media_type.clone()),
            ),
            (
                "size".to_owned(),
                self.size.map_or(Value::Null, Value::Integer),
            ),
            ("created".to_owned(), Value::optional(self.created.clone())),
            (
                "modified".to_owned(),
                Value::optional(self.modified.clone()),
            ),
            (
                "relationship".to_owned(),
                Value::text(self.relationship.clone()),
            ),
            ("page".to_owned(), Value::optional_count(self.page)),
        ])
    }
}

/// Runs the verb.
pub(crate) fn run(
    plan: &AttachmentsPlan,
    document: &Document,
    sinks: &dyn Sinks,
    report: &mut Report,
) -> Result<(), Refusal> {
    let (all, cut) = every_home(document);
    // Only the actions that answer from the inventory are short by the cut; `attach` and
    // `remove` by name read the tree and say nothing about the pages' files.
    let answers_from_the_inventory =
        !matches!(plan.action, Action::Attach { .. } | Action::Remove { .. });
    if let Some(cut) = cut.filter(|_| answers_from_the_inventory) {
        report.warnings.push(cut_warning(plan.source, cut));
    }
    match &plan.action {
        Action::List => {
            report.listed.extend(
                all.iter()
                    .map(|found| Listed::Attachment(AttachmentEntry::of(plan.source, found))),
            );
            Ok(())
        }
        Action::SaveAll { names } => {
            if !names.distinguishes(all.len()) && !names.names_a_title() {
                return Err(Refusal::Pattern(format!(
                    "{} files would be written and the output name {:?} has neither %d nor %t \
                     to tell them apart",
                    all.len(),
                    names.to_string()
                )));
            }
            let count = all.len();
            for (at, found) in all.iter().enumerate() {
                save(
                    plan,
                    document,
                    sinks,
                    names,
                    at.saturating_add(1),
                    count,
                    found,
                    report,
                )?;
            }
            Ok(())
        }
        Action::Save { name, names } => {
            let found = all
                .iter()
                .find(|Found { attachment, .. }| {
                    attachment.name == *name || attachment.file_name.as_deref() == Some(name)
                })
                .ok_or_else(|| Refusal::NoSuchAttachment {
                    at: plan.source,
                    name: name.clone(),
                })?;
            save(plan, document, sinks, names, 1, 1, found, report)
        }
        Action::SaveAt { ordinal, names } => {
            let found = at_ordinal(plan.source, &all, *ordinal)?;
            save(plan, document, sinks, names, 1, 1, found, report)
        }
        Action::Attach {
            payload,
            name,
            description,
            date,
            names,
            on_page,
        } => attach(
            plan,
            document,
            sinks,
            &Attaching {
                payload,
                name,
                description: description.as_deref(),
                date: *date,
                names,
                on_page: on_page.as_ref(),
            },
            report,
        ),
        Action::Remove { name, names } => {
            // The key as text rather than as bytes: §7.9.2.2 lets one string be written in
            // PDFDocEncoding or UTF-16BE, and a key spelled the other way is the same key.
            let by_key = |entries: &TreeEntries| {
                entries
                    .iter()
                    .position(|(existing, _)| pdf_syntax::text_string(existing) == *name)
                    .ok_or_else(|| Refusal::NoSuchAttachment {
                        at: plan.source,
                        name: name.clone(),
                    })
            };
            remove(plan, document, sinks, &by_key, name, names, report)
        }
        Action::RemoveAt { ordinal, names } => {
            remove_at(plan, document, sinks, &all, *ordinal, names, report)
        }
    }
}

/// [`Action::RemoveAt`]: the tree entry that files the inventory's file at `ordinal`, or a
/// refusal that names where the document carries it instead.
fn remove_at(
    plan: &AttachmentsPlan,
    document: &Document,
    sinks: &dyn Sinks,
    all: &[Found],
    ordinal: usize,
    names: &Pattern,
    report: &mut Report,
) -> Result<(), Refusal> {
    let found = at_ordinal(plan.source, all, ordinal)?;
    let attachment = &found.attachment;
    if let Some(home) = found.outside_the_catalog() {
        return Err(Refusal::NotInTheTree {
            at: plan.source,
            name: attachment.name.clone(),
            home,
        });
    }
    // The key alone is a spelling, and an `/AF` file's `/UF` can spell a key the tree
    // gives to a different file; the stream is the identity, shared by `Arc` because the
    // document caches resolved objects (the argument `every_home` already rests on).
    let this_file = |entries: &TreeEntries| {
        entries
            .iter()
            .position(|(existing, value)| {
                pdf_syntax::text_string(existing) == attachment.name
                    && document
                        .resolve(value)
                        .as_dict()
                        .is_some_and(|specification| {
                            pdf_model::attachment::read(
                                document,
                                specification,
                                attachment.name.clone(),
                            )
                            .is_some_and(|filed| Arc::ptr_eq(&filed.stream, &attachment.stream))
                        })
            })
            .ok_or_else(|| Refusal::NotInTheTree {
                at: plan.source,
                name: attachment.name.clone(),
                home: String::from("an associated-files (/AF) array"),
            })
    };
    remove(
        plan,
        document,
        sinks,
        &this_file,
        &attachment.name,
        names,
        report,
    )
}

/// The inventory's entry at `ordinal`, counted from 1.
fn at_ordinal(at: usize, all: &[Found], ordinal: usize) -> Result<&Found, Refusal> {
    ordinal
        .checked_sub(1)
        .and_then(|index| all.get(index))
        .ok_or_else(|| Refusal::NoSuchAttachment {
            at,
            name: format!("number {ordinal} of {}", all.len()),
        })
}

/// What one attach plan states, borrowed.
struct Attaching<'a> {
    /// The file.
    payload: &'a Payload,
    /// Its filing name.
    name: &'a str,
    /// Table 43's `/Desc`.
    description: Option<&'a str>,
    /// Table 45's dates.
    date: Option<Date>,
    /// The output's name.
    names: &'a Pattern,
    /// A page's annotation rather than the tree.
    on_page: Option<&'a OnPage>,
}

/// The `/Desc` the new file specification states.
///
/// ISO 32000-2 Table 43 requires `/Desc` of a file specification the `EmbeddedFiles` name tree
/// references, so a file filed in the tree takes the name where no description was given, as the
/// viewer's filing does (ADR 2812, 2505-P04). One filed on a page is named by its
/// annotation, which Table 187 gives `/Contents` for, and states what it was given.
fn specification_description<'a>(attaching: &Attaching<'a>) -> Option<&'a str> {
    if attaching.on_page.is_some() {
        attaching.description
    } else {
        Some(filing::tree_description(
            attaching.description,
            attaching.name,
        ))
    }
}

/// §7.11.3's file specification for the file being attached; one a page's annotation references
/// carries ISO 14289-2 section 8.9.2.4.10's `/AFRelationship`, through the one writer the viewer's
/// attach uses too (ADR 4821).
fn specification(attaching: &Attaching<'_>, key: &[u8], stream: ObjectId) -> Object {
    let description = specification_description(attaching);
    if attaching.on_page.is_some() {
        filing::annotated_file_specification(key, stream, description)
    } else {
        filing::file_specification(key, stream, description)
    }
}

/// The next free object number, taken.
fn take(next: &mut u32) -> ObjectId {
    let number = *next;
    *next = next.saturating_add(1);
    ObjectId {
        number,
        generation: 0,
    }
}

/// ISO 14289's annotations in the tree: where the document claims a part, the annotation is filed
/// into the structure tree in this same update (ADR 4358), and what could not be is answered.
///
/// `language` is the person's for the annotation's `/Contents`; where it is stated the filed
/// element states it as `/Lang` unless what the element inherits says it already
/// ([`pdfua::file_annotation`]), which ISO 32000-2 §14.9.2.2 makes the language of what the element
/// holds, and the text's language is then determined whatever the catalog states (ADR 4603).
fn file_in_tree(
    document: &Document,
    replacements: &mut BTreeMap<ObjectId, Object>,
    next: &mut u32,
    (page, annotation): (ObjectId, ObjectId),
    language: Option<&str>,
) -> Result<&'static [Unshown], Refusal> {
    if let Some(language) = language {
        pdf_model::metadata::stating::language_tag(language)?;
    }
    if pdfua::Claim::of(document).is_none() {
        return Ok(&[]);
    }
    if pdfua::file_annotation(document, replacements, next, page, annotation, language).is_err() {
        return Ok(&[Unshown::AnnotationsOutsideTree]);
    }
    if language.is_some() {
        return Ok(&[]);
    }
    if pdfua::language_undetermined(document) {
        // The annotation's `/Contents` is the description, or the file's name, in a language
        // nothing in the document determines (ISO 14289-1 section 7.2, ADR 4582).
        return Ok(&[Unshown::LanguageUndetermined]);
    }
    Ok(&[])
}

/// Appends §7.5.6's update carrying one new embedded file, and writes the whole file.
fn attach(
    plan: &AttachmentsPlan,
    document: &Document,
    sinks: &dyn Sinks,
    attaching: &Attaching<'_>,
    report: &mut Report,
) -> Result<(), Refusal> {
    let at = plan.source;
    let catalog = document
        .catalog()
        .map_err(|error| Refusal::Unopenable { at, error })?;
    // §7.5.5 makes `/Root` "an indirect reference", and the catalog is the fallback holder of
    // the tree, so an object number for it is needed before anything is built.
    let Some(Object::Reference(root_id)) = document.trailer().get("Root").cloned() else {
        return Err(Refusal::Update {
            at,
            error: pdf_syntax::write::UpdateError::NoRoot,
        });
    };

    // Table 32's key is a text string; §7.9.6 compares keys "on a simple byte-by-byte basis".
    let key = pdf_syntax::text_string::encode_text_string(attaching.name);

    let mut next = document.next_object_number_searched();
    let stream_id = take(&mut next);
    let specification_id = take(&mut next);

    let mut replacements: BTreeMap<ObjectId, Object> = BTreeMap::new();
    replacements.insert(
        stream_id,
        filing::embedded_file_stream(attaching.payload.bytes(), None, attaching.date),
    );
    replacements.insert(specification_id, specification(attaching, &key, stream_id));

    let because = if let Some(on_page) = attaching.on_page {
        let annotation_id = take(&mut next);
        let page_id = file_on_page(
            document,
            at,
            attaching,
            on_page,
            (annotation_id, specification_id),
            &mut next,
            &mut replacements,
        )?;
        file_in_tree(
            document,
            &mut replacements,
            &mut next,
            (page_id, annotation_id),
            on_page.language.as_deref(),
        )?
    } else {
        let Tree {
            names_entry,
            names_dict,
            tree_entry,
            mut entries,
            cut,
        } = Tree::read(document, &catalog, &|id| document.get(id));
        whole_tree(document, cut)?;
        // By text, as the inventory shows it and `--remove` takes it: §7.9.2.2 lets one name be
        // written in two encodings, and the two would be one name to every person (ADR 10397).
        if entries
            .iter()
            .any(|(existing, _)| pdf_syntax::text_string(existing) == attaching.name)
        {
            return Err(Refusal::AttachmentExists {
                at,
                name: attaching.name.to_owned(),
            });
        }
        // §7.9.6's order is `tree_root`'s to keep.
        entries.push((key, Object::Reference(specification_id)));
        let tree_id = take(&mut next);
        replacements.insert(tree_id, filing::tree_root(entries));
        filing::point_holder_at_tree(
            &mut replacements,
            tree_id,
            Holder {
                catalog,
                root_id: document.place_of(root_id).0,
                names_entry,
                names_dict,
                tree_entry,
            },
        );
        &[]
    };

    let settlement = pdfua::settle_update(document, because, &mut replacements);
    let bytes = pdf_syntax::write::incremental_update(document, &replacements)
        .map_err(|error| Refusal::Update { at, error })?;

    let expanded = attaching.names.expand(&Fill {
        ordinal: 1,
        count: 1,
        page: None,
        label: None,
        title: Some(attaching.name),
    });
    sinks
        .open(&expanded.name)
        .and_then(|mut sink| sink.write_all(&bytes).and_then(|()| sink.flush()))
        .map_err(|error| Refusal::Sink {
            name: expanded.name.clone(),
            error,
        })?;
    report.settled(at, &expanded.name, settlement);
    report.outputs.push(Output {
        name: expanded.name,
        bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        sanitised: expanded.sanitised,
        origin: Origin::Updated {
            source: at,
            attached: attaching.name.to_owned(),
        },
    });
    Ok(())
}

/// Refuses an edit of a tree whose walk was `cut`: the tree is written again whole from the
/// entries read, so every file filed past the cut would leave the document unsaid (ADR 9894).
fn whole_tree(document: &Document, cut: Option<pdf_syntax::repair::Cut>) -> Result<(), Refusal> {
    let Some(cut) = cut else {
        return Ok(());
    };
    document.record_cut(cut);
    Err(Refusal::Assembly(format!(
        "§7.9.6: /Names /EmbeddedFiles was read only as far as {} ({} of {}); the edit would write \
         the tree without the files past that point, and is refused",
        cut.bound.name, cut.spent, cut.limit
    )))
}

/// The entries of §7.7.4's tree, key and value, as `Tree::read` answers them.
type TreeEntries = [(Vec<u8>, Object)];

/// Appends §7.5.6's update that takes one entry out of the `/EmbeddedFiles` tree, and writes
/// the whole file.
///
/// The tree is rewritten as one node without the entry — the same shape [`attach`] writes, for
/// the same reason — and the objects the entry alone reached are marked free in the new
/// section: the file specification, where the tree held it by reference, and the embedded file
/// streams its `/EF` names. **Alone** is the condition: §7.11.4.1 gives an embedded file more
/// than one home, and an object anything in the document still names is not deleted by the tree
/// letting go of it, so it is left in use and the report says by what (ADR 10396). What is
/// freed stays in the file byte for byte — §7.5.6: "\[d]eleted objects shall be left unchanged
/// in the PDF file, but shall be marked as deleted by means of their cross-reference entries" —
/// and `pdf_syntax::write::incremental_update_freeing` says which of §7.5.4's two mechanisms an
/// update can use and why.
fn remove(
    plan: &AttachmentsPlan,
    document: &Document,
    sinks: &dyn Sinks,
    find: &dyn Fn(&TreeEntries) -> Result<usize, Refusal>,
    name: &str,
    names: &Pattern,
    report: &mut Report,
) -> Result<(), Refusal> {
    let at = plan.source;
    let catalog = document
        .catalog()
        .map_err(|error| Refusal::Unopenable { at, error })?;
    let Some(Object::Reference(root_id)) = document.trailer().get("Root").cloned() else {
        return Err(Refusal::Update {
            at,
            error: pdf_syntax::write::UpdateError::NoRoot,
        });
    };
    let Tree {
        names_entry,
        names_dict,
        tree_entry,
        entries,
        cut,
    } = Tree::read(document, &catalog, &|id| document.get(id));
    whole_tree(document, cut)?;
    let position = find(&entries)?;
    let mut entries = entries;
    let removed = [entries.remove(position)];

    let mut replacements: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let tree_id = ObjectId {
        number: document.next_object_number_searched(),
        generation: 0,
    };
    replacements.insert(tree_id, filing::tree_root(entries.clone()));
    filing::point_holder_at_tree(
        &mut replacements,
        tree_id,
        Holder {
            catalog,
            root_id: document.place_of(root_id).0,
            names_entry,
            names_dict,
            tree_entry,
        },
    );
    let stated = |id: ObjectId| {
        // not a repair: an object this update does not write is the file's.
        replacements
            .get(&id)
            .cloned()
            .unwrap_or_else(|| document.get(id))
    };
    let let_go = filing::let_go(document, &stated, &removed, &entries);
    // An object this update writes is in use: the old root, where the tree was indirect.
    let mut freed = let_go.freed;
    freed.retain(|id| !replacements.contains_key(id));

    report.warnings.extend(
        said_of_a_removal(name, let_go.still_named, &entries).map(|detail| Warning {
            source: at,
            page: None,
            detail,
        }),
    );

    // An entry leaves the tree and nothing the document still names is freed ([`filing::let_go`]),
    // so whatever a structure element or a page names is there as it was, and the claim stands.
    let settlement = pdfua::settle_update(document, &[], &mut replacements);
    let bytes = pdf_syntax::write::incremental_update_freeing(document, &replacements, &freed)
        .map_err(|error| Refusal::Update { at, error })?;

    let expanded = names.expand(&Fill {
        ordinal: 1,
        count: 1,
        page: None,
        label: None,
        title: Some(name),
    });
    sinks
        .open(&expanded.name)
        .and_then(|mut sink| sink.write_all(&bytes).and_then(|()| sink.flush()))
        .map_err(|error| Refusal::Sink {
            name: expanded.name.clone(),
            error,
        })?;
    report.settled(at, &expanded.name, settlement);
    report.outputs.push(Output {
        name: expanded.name,
        bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        sanitised: expanded.sanitised,
        origin: Origin::Updated {
            source: at,
            attached: name.to_owned(),
        },
    });
    Ok(())
}

/// What the report says of a file taken out of the tree under `name`: what in the document still
/// names it, or that its bytes stay; and that `left`, the tree's other entries, file another of the
/// name.
fn said_of_a_removal(
    name: &str,
    still_named: Vec<(String, String)>,
    left: &TreeEntries,
) -> impl Iterator<Item = String> + use<> {
    let mut said: Vec<String> = still_named
        .into_iter()
        .map(|(_, homes)| {
            format!(
                "{name}: the file is out of the /EmbeddedFiles tree and still in the document, \
                 because it is still named by {homes}"
            )
        })
        .collect();
    if said.is_empty() {
        // The same sentence `update::delete_page` says about a page, said about an embedded file,
        // because it is the same clause and the same surprise. RFC 0003 section 5.3 asks for it
        // exactly here — "[a]nyone deleting an attachment *to remove its content* needs a rewrite …
        // this RFC only insists the refusal/behaviour be stated where the user deletes" — so both
        // verbs say it, including to a face whose only channel for it is a log line (ADR 0861).
        said.push(format!(
            "{name}: §7.5.6 leaves a deleted object's bytes in the file — \"[d]eleted objects \
             shall be left unchanged in the PDF file, but shall be marked as deleted by means of \
             their cross-reference entries\" — so this file's content is still in the document, \
             unreferenced, and removing it needs a rewrite rather than an update"
        ));
    }
    if left
        .iter()
        .any(|(key, _)| pdf_syntax::text_string(key) == name)
    {
        said.push(format!(
            "{name}: the tree files another file under this name, which is left in it"
        ));
    }
    said.into_iter()
}

/// §12.5.6.15's annotation, and the page's `/Annots` rewritten to reach it.
///
/// Table 187's three entries — `/Subtype /FileAttachment`, the required `/FS`, and `/Name` —
/// with Table 166's `/Rect`, `/P` ("an indirect reference to the page object with which this
/// annotation is associated") and `/Contents`, the caller's description or the file's name.
/// `/Annots` is appended to, because §12.5.2 makes the array's order the drawing order and a file
/// added last belongs on top of what was there. Answers the page's object, for the structure
/// tree's filing.
///
/// The appearance stream takes the next number of `next` ([`with_its_appearance`]).
fn file_on_page(
    document: &Document,
    at: usize,
    attaching: &Attaching<'_>,
    on_page: &OnPage,
    (annotation_id, specification_id): (ObjectId, ObjectId),
    next: &mut u32,
    replacements: &mut BTreeMap<ObjectId, Object>,
) -> Result<ObjectId, Refusal> {
    let pages = Pages::new(document);
    let page = on_page
        .page
        .checked_sub(1)
        .and_then(|index| pages.get(index))
        .ok_or(Refusal::NoSuchPage {
            at,
            page: on_page.page,
            count: pages.len(),
        })?;
    // A page without an object number is one `Pages` recovered by scanning, and the writer
    // refuses such a document before this is reached; the `Recovered` reason is the true one.
    let page_id = page.id.ok_or(Refusal::Update {
        at,
        error: pdf_syntax::write::UpdateError::Recovered,
    })?;
    let icon = on_page.icon.as_deref().unwrap_or(OnPage::DEFAULT_ICON);
    if !OnPage::ICONS.contains(&icon) {
        return Err(Refusal::Pattern(format!(
            "--icon takes Graph, PushPin, Paperclip or Tag, not {icon:?}"
        )));
    }
    let rect = on_page
        .rect
        .unwrap_or_else(|| filing::default_rect(page.crop_box));
    // Table 187's `/Contents` is "an alternate description" where the annotation is not displayed
    // as text, and ISO 14289-1 section 7.18.1 asks one of every annotation in the tree: the
    // caller's description, else the file's name, as the tree's `/Desc` is chosen (2505-P03).
    let description = filing::tree_description(attaching.description, attaching.name);
    let annotation = filing::file_attachment_annotation(
        page_id,
        rect,
        specification_id,
        icon,
        Some(description),
    );
    let annotation = with_its_appearance(document, annotation, next, replacements);
    replacements.insert(annotation_id, Object::Dictionary(annotation));

    match page.dict.get("Annots").cloned() {
        Some(Object::Reference(array_id)) => {
            let (array_id, held) = document.place_of(array_id);
            let mut entries = match held {
                Object::Array(entries) => entries.to_vec(),
                _ => Vec::new(),
            };
            entries.push(Object::Reference(annotation_id));
            replacements.insert(array_id, Object::Array(entries.into()));
        }
        other => {
            let mut entries = match other {
                Some(Object::Array(entries)) => entries.to_vec(),
                _ => Vec::new(),
            };
            entries.push(Object::Reference(annotation_id));
            let mut dict = page.dict.clone();
            dict.insert(
                pdf_syntax::Name::new(&b"Annots"[..]),
                Object::Array(entries.into()),
            );
            replacements.insert(document.place_of(page_id).0, Object::Dictionary(dict));
        }
    }
    Ok(page_id)
}

/// `annotation` with the appearance dictionary ISO 32000-2 §12.5.2's Table 166 asks a writer for,
/// its `/N` the stream `pdf_model::appearance::for_annotation` constructs, under a new number.
///
/// > A PDF writer shall include an appearance dictionary when writing or updating the PDF file
/// > except for the two cases listed below.
///
/// A file attachment annotation is neither case unless its rectangle is a point, and that
/// exception frees a writer rather than forbidding it, so the stream is written there too. The
/// four names [`OnPage::ICONS`] admits are the four §12.5.6.15 names `pdf_model::icon` draws, and
/// [`file_on_page`] refuses any other before this is reached, so the construction draws whole and
/// owes nothing; the conditions below say so rather than write a partial drawing as if whole.
fn with_its_appearance(
    document: &Document,
    mut annotation: pdf_syntax::Dictionary,
    next: &mut u32,
    replacements: &mut BTreeMap<ObjectId, Object>,
) -> pdf_syntax::Dictionary {
    if let Some(written) = pdf_model::appearance::for_annotation(document, &annotation)
        && written.drawn
        && written.owed.is_none()
    {
        let stream_id = take(next);
        replacements.insert(stream_id, written.stream);
        let mut appearances = pdf_syntax::Dictionary::new();
        appearances.insert(
            pdf_syntax::Name::new(&b"N"[..]),
            Object::Reference(stream_id),
        );
        annotation.insert(
            pdf_syntax::Name::new(&b"AP"[..]),
            Object::Dictionary(appearances),
        );
    }
    annotation
}

/// Reads a date a caller typed, in ISO 8601's `YYYY-MM-DDTHH:MM:SS` with an optional `Z` or
/// `±HH:MM` — the form RFC 0002 section 9's `--date` names.
///
/// Only that form: a date this program writes into somebody's file should be one the caller
/// spelled in full, and a partial date would be this crate defaulting fields on their behalf.
#[must_use]
pub fn parse_iso_8601(text: &str) -> Option<Date> {
    let (stamp, zone) = match text.find(['Z', '+']) {
        Some(at) => (&text[..at], Some(&text[at..])),
        None => match text.rfind('-') {
            // The date's own hyphens sit before the `T`; a zone's sits after it.
            Some(at) if text.find('T').is_some_and(|t| at > t) => (&text[..at], Some(&text[at..])),
            _ => (text, None),
        },
    };
    let (date, time) = stamp.split_once('T')?;
    let mut date_fields = date.split('-');
    let year: i32 = date_fields.next()?.parse().ok()?;
    let month: u8 = date_fields.next()?.parse().ok()?;
    let day: u8 = date_fields.next()?.parse().ok()?;
    if date_fields.next().is_some() {
        return None;
    }
    let mut time_fields = time.split(':');
    let hour: u8 = time_fields.next()?.parse().ok()?;
    let minute: u8 = time_fields.next()?.parse().ok()?;
    let second: u8 = time_fields.next()?.parse().ok()?;
    if time_fields.next().is_some() {
        return None;
    }
    let offset = match zone {
        None => None,
        Some("Z") => Some(0),
        Some(zone) => {
            let (sign, rest) = zone.split_at(1);
            let (hours, minutes) = rest.split_once(':')?;
            let hours: i16 = hours.parse().ok()?;
            let minutes: i16 = minutes.parse().ok()?;
            let total = hours.checked_mul(60)?.checked_add(minutes)?;
            Some(if sign == "-" {
                total.checked_neg()?
            } else {
                total
            })
        }
    };
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }
    Some(Date {
        year,
        month,
        day,
        hour,
        minute,
        second,
        offset,
    })
}

/// Most files listed from one document's pages and structure elements, beside the reader's own
/// bound on the tree's: a page a producer fills with a thousand attachment icons is one making a
/// reader work.
const MAX_FILES_OUTSIDE_THE_CATALOG: usize = 4096;

/// What of the document carries a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Home {
    /// §7.7.4's tree, the catalog's `/AF` or a document part's.
    Document,
    /// §12.5.6.15's file attachment annotation, by its `/FS`.
    FileAttachment,
    /// The `/AF` of a page or of something on it.
    On(Carrier),
    /// The `/AF` of a structure element.
    StructureElement,
}

/// One embedded file, and where it was found.
#[derive(Debug)]
struct Found {
    attachment: Attachment,
    home: Home,
    /// The page of the home, counted from 1, where it has one.
    page: Option<usize>,
}

impl Found {
    /// What carries the file, in words, where that is no part of the catalog.
    fn outside_the_catalog(&self) -> Option<String> {
        let what = match self.home {
            Home::Document => return None,
            Home::FileAttachment => "a file attachment annotation",
            Home::On(Carrier::Page) => "the associated files (/AF) of the page",
            Home::On(Carrier::Annotation) => "the associated files (/AF) of an annotation",
            Home::On(Carrier::XObject) => "the associated files (/AF) of a form or image",
            Home::On(Carrier::MarkedContent) => "the associated files of a run of content",
            Home::StructureElement => "the associated files (/AF) of a structure element",
        };
        Some(match self.page {
            Some(page) => format!("{what} on page {page}"),
            None => what.to_owned(),
        })
    }
}

/// Every embedded file [`every_home`] found, each once, and why there may be more.
#[derive(Debug, Default)]
struct Inventory {
    all: Vec<Found>,
    /// The streams of `all`. It holds every one of them, so each pointer stays the address of a
    /// live stream for as long as the set is asked about it.
    seen: HashSet<*const Stream>,
    outside_the_catalog: usize,
    cut: Option<Cut>,
}

/// Where [`every_home`] stopped short.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cut {
    /// The pages and elements carry more than [`MAX_FILES_OUTSIDE_THE_CATALOG`] files; the first
    /// not listed is on this page, counted from 1, where it is on one.
    TooMany(Option<usize>),
    /// A part of the document was not looked through: content nested deeper than this program
    /// draws, or structure elements past the bound of the tree's walk.
    Unread(&'static str),
}

impl Inventory {
    /// Takes `attachment` in, unless its stream is listed already. `false` where it is one more
    /// than the bound, and nothing more is to be asked.
    ///
    /// The identities are kept in a set, so each candidate costs one lookup rather than a pass
    /// over every file found so far (review 2500-W17).
    fn take(&mut self, attachment: Attachment, home: Home, page: Option<usize>) -> bool {
        let stream = Arc::as_ptr(&attachment.stream);
        if self.seen.contains(&stream) {
            return true;
        }
        if home != Home::Document {
            if self.outside_the_catalog >= MAX_FILES_OUTSIDE_THE_CATALOG {
                self.cut = Some(Cut::TooMany(page));
                return false;
            }
            self.outside_the_catalog = self.outside_the_catalog.saturating_add(1);
        }
        self.seen.insert(stream);
        self.all.push(Found {
            attachment,
            home,
            page,
        });
        true
    }
}

/// Every embedded file in every home, each stream once, with the page where the home has one, and
/// where the search stopped if it did.
///
/// One payload filed in two homes is one file, and the home that comes first is the one kept: the
/// streams share an `Arc` because the document caches resolved objects by identity, the
/// argument `pdf_model::attachment::attachments` already rests on.
fn every_home(document: &Document) -> (Vec<Found>, Option<Cut>) {
    let mut inventory = Inventory::default();
    for attachment in attachments(document) {
        inventory.take(attachment, Home::Document, None);
    }
    gather(document, &mut inventory);
    (inventory.all, inventory.cut)
}

/// The files [`every_home`] finds outside the catalog.
fn gather(document: &Document, inventory: &mut Inventory) {
    let pages = Pages::new(document);
    let mut carried = linked::PageFiles::of(document);
    for index in 0..pages.len() {
        let Some(page) = pages.get(index) else {
            continue;
        };
        let number = Some(index.saturating_add(1));
        for annotation in pdf_model::retrieval::annotations(document, &page) {
            let subtype = document.get_key(&annotation, "Subtype");
            if subtype.as_name().and_then(|name| name.as_str()) != Some("FileAttachment") {
                continue;
            }
            if let Some(attachment) = of_annotation(document, &annotation)
                && !inventory.take(attachment, Home::FileAttachment, number)
            {
                return;
            }
        }
        for (attachment, carrier) in carried.on(&page) {
            if !inventory.take(attachment, Home::On(carrier), number) {
                return;
            }
        }
    }
    if carried.truncated() {
        inventory.cut = Some(Cut::Unread(
            "forms nested deeper than this program draws were not searched",
        ));
    }
    let structure = linked::of_the_structure(document);
    if structure.truncated {
        inventory.cut = Some(Cut::Unread(
            "the structure tree has more elements than this program reads",
        ));
    }
    // The page tree is walked for its indices only where an element names a page.
    let mut indices = None;
    for (attachment, page) in structure.files {
        let page = page.and_then(|page| {
            let indices = indices.get_or_insert_with(|| pages.indices());
            pdf_model::page::index_in(document, indices, page)
        });
        let page = page.map(|index| index.saturating_add(1));
        if !inventory.take(attachment, Home::StructureElement, page) {
            return;
        }
    }
}

/// The warning that says [`every_home`] stopped, so that `list` and `extract` never leave
/// files out without a word (review 2500-W17).
fn cut_warning(source: usize, cut: Cut) -> Warning {
    let (page, detail) = match cut {
        Cut::TooMany(page) => {
            let from = page.map_or_else(
                || "the structure tree's files".to_owned(),
                |page| format!("the files from page {page} on"),
            );
            (
                page,
                format!(
                    "the document's pages and structure elements carry more than \
                     {MAX_FILES_OUTSIDE_THE_CATALOG} embedded files; the first \
                     {MAX_FILES_OUTSIDE_THE_CATALOG} are the ones answered, and {from} beyond \
                     them are not"
                ),
            )
        }
        Cut::Unread(why) => (None, format!("there may be more embedded files: {why}")),
    };
    Warning {
        source,
        page,
        detail,
    }
}

/// Decodes and writes one embedded file, accounting for it in the report.
///
/// A stream this reader refuses, or a name the sinks decline to replace, is a per-file refusal
/// (exit 4, or 5 beside files written) and the next file is still written; a sink that fails
/// otherwise is the machine's and ends the run (exit 2).
#[expect(
    clippy::too_many_arguments,
    reason = "the two callers differ only in the ordinal and the count, and a struct for eight \
              things used once would name the same eight"
)]
fn save(
    plan: &AttachmentsPlan,
    document: &Document,
    sinks: &dyn Sinks,
    names: &Pattern,
    ordinal: usize,
    count: usize,
    found: &Found,
    report: &mut Report,
) -> Result<(), Refusal> {
    let Found {
        attachment, page, ..
    } = found;
    let page = *page;
    // `%t` is the file's own name where it has one and the filing name otherwise: what a person
    // saving "every attachment into a directory" expects to see.
    let title = attachment.file_name.as_deref().unwrap_or(&attachment.name);
    let expanded = names.expand(&Fill {
        ordinal,
        count,
        page: None,
        label: None,
        title: Some(title),
    });
    let declined = |detail: String| Declined {
        source: plan.source,
        page,
        subject: expanded.name.clone(),
        detail,
    };
    let decoded = match document.decoded_stream_data_reported(&attachment.stream) {
        Ok(decoded) => decoded,
        Err(refusal) => {
            report.refused.push(declined(undecodable(&refusal)));
            return Ok(());
        }
    };
    if let Some(damage) = &decoded.damage {
        report.warnings.push(Warning {
            source: plan.source,
            page,
            detail: format!(
                "{}: the embedded file's stream is damaged ({damage:?})",
                attachment.name
            ),
        });
    }
    if let Some(false) = attachment.checksum_matches(&decoded.data) {
        report.warnings.push(Warning {
            source: plan.source,
            page,
            detail: format!(
                "{}: the bytes do not match Table 46's /CheckSum",
                attachment.name
            ),
        });
    }
    let mut sink = match sinks.open(&expanded.name) {
        Ok(sink) => sink,
        // A name the sinks will not replace — the document chose it and a file holds it, or an
        // earlier file of this pass took it (A1413) — is this one file declined, and the next is
        // still written, as a stream this reader refuses is.
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            report.refused.push(declined(error.to_string()));
            return Ok(());
        }
        Err(error) => {
            return Err(Refusal::Sink {
                name: expanded.name.clone(),
                error,
            });
        }
    };
    sink.write_all(&decoded.data)
        .and_then(|()| sink.flush())
        .map_err(|error| Refusal::Sink {
            name: expanded.name.clone(),
            error,
        })?;
    report.outputs.push(Output {
        name: expanded.name.clone(),
        bytes: u64::try_from(decoded.data.len()).unwrap_or(u64::MAX),
        sanitised: expanded.sanitised,
        origin: Origin::Attachment {
            source: plan.source,
            name: attachment.name.clone(),
        },
    });
    Ok(())
}

/// Why an embedded file's stream was not saved, in a sentence that names the filter or the entry
/// and the clause (2397-C18, ADR 4134).
///
/// `pdf_syntax`'s [`StreamRefusal`] keeps its causes apart as values and gives them no sentence,
/// so the sentence is this verb's: a person reading `refused:` is told which of §7.4's filters,
/// or which of Table 5's entries, stopped the file, and never a Rust rendering of the value. The
/// match is exhaustive, so a cause added there is a sentence owed here.
fn undecodable(refusal: &StreamRefusal) -> String {
    match refusal {
        StreamRefusal::DecryptionFailed => {
            "the stream's §7.6 decryption produced no plaintext, so \
             none of its §7.4 filters could be applied"
                .to_owned()
        }
        StreamRefusal::External => "the stream's data is in an external file (§7.3.8.1's /F \
             entry), which this program does not open, so no §7.4 filter was applied"
            .to_owned(),
        StreamRefusal::Chain(chain) => format!(
            "the stream's {}, a form §7.3.8.2's Table 5 does not admit, so no §7.4 filter was run",
            malformed(*chain)
        ),
        StreamRefusal::Filter { name, why } => match why {
            FilterRefusal::Unsupported => {
                format!("the filter {name} is not one of §7.4's that this program decodes")
            }
            FilterRefusal::Corrupt => format!(
                "the data is not what the filter {name}'s grammar admits (§7.4), and nothing of \
                 it decoded"
            ),
            FilterRefusal::TooLarge { limit } => format!(
                "the filter {name} (§7.4) decoded past this program's bound of {limit} bytes for \
                 one stream, and the file is not saved short"
            ),
            FilterRefusal::Parameter { key } => format!(
                "the filter {name}'s parameter /{key} has a type or a value its table in §7.4 does \
                 not admit"
            ),
        },
        StreamRefusal::Cut(cut) => format!(
            "no §7.4 filter was run: this document's refused filter chains had already decoded \
             and thrown away {} bytes, and {}",
            cut.limit, cut.bound.not_read
        ),
    }
}

/// What is wrong with a stream's `/Filter` or `/DecodeParms`, as a clause of a sentence; an
/// array's element is counted from 1.
fn malformed(chain: MalformedChain) -> String {
    match chain {
        MalformedChain::Filter => "/Filter is neither a name nor an array".to_owned(),
        MalformedChain::FilterEntry { index } => {
            format!(
                "/Filter's element {} is not a name",
                index.saturating_add(1)
            )
        }
        MalformedChain::Parms => {
            "/DecodeParms is neither a dictionary, an array nor null".to_owned()
        }
        MalformedChain::ParmsEntry { index } => format!(
            "/DecodeParms's element {} is neither a dictionary nor null",
            index.saturating_add(1)
        ),
        MalformedChain::SharedParms => "/DecodeParms is one dictionary for a chain in which more \
             than one filter takes parameters"
            .to_owned(),
        MalformedChain::CryptNotFirst { index } => format!(
            "/Filter names /Crypt as its element {}, where §7.4.10 makes it the first",
            index.saturating_add(1)
        ),
    }
}
