//! An object number for each dictionary a repair edits and the source wrote inside its parent.
//!
//! # The problem, for any PDF
//!
//! Every rewrite of this verb replaces *objects*: it finds the annotation, the field, the
//! structure element or the font a requirement failed at by its object number, and hands the
//! serializer another value for that number. ISO 32000-2 §7.3.10:
//!
//! > Any object in a PDF file may be labelled as an indirect object. This gives the object a unique
//! > object identifier by which other objects can refer to it
//!
//! "May": a dictionary written directly in the array or the entry that holds it says what the same
//! dictionary says as an object of its own, so a file may hold a forbidden thing at a place no
//! number names. Where a table asks for a reference there (Table 30's `/Kids`, Table 224's
//! `/Fields`), files written the other way exist and are read. Refusing such a file refuses it for
//! where a thing is written and not for what it is.
//!
//! So where the source fails a requirement, each such dictionary is given a number first, and the
//! conversion runs over the document that results. Nothing is lost and nothing is drawn otherwise:
//! the dictionary is the same dictionary, and the place that held it names it.
//!
//! # Which dictionaries
//!
//! The ones a repair has to find by number ([`Role`]): an annotation in `/Annots`, a field or a page
//! in `/Fields` or `/Kids`, an outline item in `/First` or `/Next`, an action in `/Next`, a
//! structure element in `/K`, the structure tree root, a font with its descendant and its
//! descriptor, a graphics state, a halftone and each component of a type 5 one, a file
//! specification, a property list, and the resource dictionary a page tree node holds for the pages
//! under it. An action in `/A`, `/AA` or
//! `/OpenAction` and an appearance dictionary in `/AP` are edited through the object that holds them,
//! whose number this pass gives where it had none, so they are left where they are: numbering
//! every link's action would rewrite most files for nothing.
//!
//! An annotation's flags written as a real, `/F 2.0`, are written as the integer they spell in the
//! same pass, wherever the annotation stands ([`flags_spelled_as_a_real`]).
//!
//! # References through a link
//!
//! The same section lets an object consist of a reference alone. A reference to such a link is
//! written to name the object that holds the value in the same pass ([`links`], ADR 10388), whatever
//! the source fails: no rewrite then meets a link.
//!
//! # Bounds
//!
//! Each object of the file is read once by its number and only the values written *inside* it are
//! walked, never a reference. A direct value has exactly one parent and is a tree, so no cycle is
//! entered and nothing shared is numbered twice. The walk stops at [`MAX_NESTING`] levels and at
//! [`MAX_NUMBERED`] dictionaries; past either no dictionary is numbered, and what then needs a number
//! is refused by name.

mod links;
mod read_back;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pdf_archive::report::Outcome;
use pdf_archive::{Report, Target};
use pdf_syntax::object::{Dictionary, Object, ObjectId, Stream};
use pdf_syntax::serialize::{
    Assembly, Edits, Form, ObjectStreams, Options, Streams, carried_stream_dictionary,
    copy_closure_with, place_edits,
};
use pdf_syntax::{Document, Site};

use self::links::Links;
use self::read_back::Numbers;
use super::Refusal;
use super::prepare::wanted_by;
use super::rewrite::Rewrite;

/// How deep the values written inside one object are walked: the parser's own nesting bound.
const MAX_NESTING: usize = pdf_syntax::serialize::MAX_CLOSURE_DEPTH;

/// How many dictionaries one document has numbered: past any form or outline this converter has
/// been given, and a bound on what a hostile array of small dictionaries costs.
const MAX_NUMBERED: usize = 1 << 18;

/// How far from the end of a file its last `startxref` is looked for to be written once more.
const MOST_END_REPEATED: usize = 1024;

/// The requirements whose repair writes the dictionary a page inherits, or an entry of it: a page
/// naming a resource nothing defines, and a page that names one and states no dictionary of its own.
const INHERITED_RESOURCES: [&str; 2] = [
    "graphics/named-resources-are-defined",
    super::sites::EXPLICIT_RESOURCES,
];

/// The rewrites that put a default colour space in the dictionary each page inherits.
const DEFAULT_SPACES: [Rewrite; 4] = [
    Rewrite::SuppliedDefaultCmyk,
    Rewrite::DefaultCmyk,
    Rewrite::DefaultGray,
    Rewrite::DefaultRgb,
];

/// The requirements whose repair edits a graphics state or the halftone it names.
const GRAPHICS_STATES: [&str; 10] = [
    "graphics/graphics-state-blend-modes-are-defined",
    "graphics/halftone-transfer-function-only-where-required",
    "graphics/halftone-type-is-one-or-five",
    "graphics/no-halftone-name",
    "graphics/no-halftone-origin-in-a-graphics-state",
    "graphics/no-halftone-phase-in-a-graphics-state",
    "graphics/no-overprint-mode-one-under-icc-cmyk",
    "graphics/no-transfer-function-in-a-graphics-state",
    "graphics/rendering-intent-entries-name-one-of-four",
    "graphics/second-transfer-function-is-default",
];

/// The requirement whose repair edits a property list's `/Lang`.
const PROPERTY_LISTS: &str = "logical-structure/element-and-property-list-language-identifiers";

/// What a key holds that a repair finds by number, where it is written directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Role {
    /// The dictionary itself, or each one of the array in its place: an annotation, a field, a
    /// page, an outline item, an action of a chain, a halftone, a file specification, an optional
    /// content configuration.
    Any,
    /// Each dictionary of an array and never a dictionary in its place: a name tree's values
    /// (§7.9.6), where the same key of the catalog holds the trees.
    Items,
    /// A structure element: `/K` also holds marked-content and object references (ISO 32000-2
    /// Tables 357 and 358), which no repair edits, and these are written directly as a rule.
    Element,
    /// Each dictionary of one category of a resource dictionary, whose entries are named by the
    /// producer (§7.8.3).
    Named,
    /// The resources of a page tree node, which the pages under it inherit (§7.7.3.4). With a
    /// number each page names the one dictionary, where without one each is written a copy.
    NodeResources,
}

/// A family of roles numbered only where a requirement whose repair needs the number failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Family {
    /// The structure tree's root and elements.
    Structure,
    /// Fonts, their descendants and their descriptors.
    Fonts,
    /// Graphics states and halftones.
    GraphicsStates,
    /// File specifications.
    Files,
    /// Property lists.
    PropertyLists,
    /// Optional content configurations.
    Configurations,
    /// The resources of a page tree node.
    NodeResources,
}

/// The families of roles this document's failures ask for.
///
/// An annotation, a field, a page, an outline item and a chained action are numbered whatever
/// failed: they are rare written directly and every family of repair reaches them. The rest are
/// numbered only where a requirement whose repair needs the number failed, so that a document
/// failing for its metadata alone is not written again for a graphics state in its resources,
/// where most producers write one.
#[derive(Debug, Clone)]
struct Asked {
    /// Whether anything is numbered at all: not where every requirement is met.
    numbers: bool,
    families: BTreeSet<Family>,
}

impl Asked {
    fn of(input: &Report) -> Self {
        let mut asked = BTreeSet::new();
        for judgement in input.failures() {
            let id = judgement.id;
            if id.starts_with("logical-structure/") || id.starts_with("fonts/") {
                asked.insert(Family::Structure);
            }
            if id.starts_with("fonts/") {
                asked.insert(Family::Fonts);
            }
            if GRAPHICS_STATES.contains(&id) {
                asked.insert(Family::GraphicsStates);
            }
            if id.starts_with("embedded-files/") {
                asked.insert(Family::Files);
            }
            if id.starts_with("optional-content/") {
                asked.insert(Family::Configurations);
            }
            if id == PROPERTY_LISTS {
                asked.insert(Family::PropertyLists);
            }
            if INHERITED_RESOURCES.contains(&id) {
                asked.insert(Family::NodeResources);
            }
        }
        let failed = input.failures().map(|judgement| judgement.id).collect();
        if DEFAULT_SPACES
            .into_iter()
            .any(|rewrite| wanted_by(&failed, rewrite))
        {
            asked.insert(Family::NodeResources);
        }
        Self {
            numbers: input.failures().next().is_some(),
            families: asked,
        }
    }

    /// Nothing numbered, references through a link alone written again.
    const fn nothing() -> Self {
        Self {
            numbers: false,
            families: BTreeSet::new(),
        }
    }

    /// [`flags_spelled_as_a_real`], where anything is written for a repair to find.
    fn flags(&self, key: &[u8], value: &Object) -> Option<i64> {
        self.numbers
            .then(|| flags_spelled_as_a_real(key, value))
            .flatten()
    }

    /// The role `key` gives the value under it in `holder`, where a repair may need its number.
    fn role(&self, holder: &Dictionary, key: &[u8]) -> Option<Role> {
        if !self.numbers {
            return None;
        }
        let (family, role) = match key {
            b"Annots" | b"Fields" | b"Kids" | b"First" | b"Next" => return Some(Role::Any),
            b"StructTreeRoot" => (Family::Structure, Role::Any),
            b"K" => (Family::Structure, Role::Element),
            b"Font" => (Family::Fonts, Role::Named),
            b"DescendantFonts" | b"FontDescriptor" => (Family::Fonts, Role::Any),
            b"ExtGState" => (Family::GraphicsStates, Role::Named),
            b"HT" => (Family::GraphicsStates, Role::Any),
            b"AF" | b"FS" => (Family::Files, Role::Any),
            b"Names" => (Family::Files, Role::Items),
            // The default configuration and the array of the others (§8.11.4.2, Table 98).
            b"D" | b"Configs" if holder.get("OCGs").is_some() => {
                (Family::Configurations, Role::Any)
            }
            b"Properties" => (Family::PropertyLists, Role::Named),
            b"Resources" if holder.get("Kids").is_some() => {
                (Family::NodeResources, Role::NodeResources)
            }
            // A type 5 halftone holds one halftone for each colourant, under the colourant's name
            // (§10.6.5.6).
            _ if holder.get("HalftoneType").and_then(Object::as_integral) == Some(5) => {
                (Family::GraphicsStates, Role::Any)
            }
            _ => return None,
        };
        self.families.contains(&family).then_some(role)
    }
}

/// The document with each such dictionary an object of its own and no reference through a link, and
/// what `target`'s check finds in it; `None` where the source holds neither or cannot be written with
/// the dictionaries numbered.
///
/// # Errors
///
/// [`Refusal::Assembly`] where the source holds a link and cannot be written without: a conversion
/// over it would pass over what the link leads to and say nothing of it.
///
/// The new objects are appended to the source, so every object the source numbers keeps its number
/// and its bytes: as an incremental update (§7.5.6), encrypted as the source is, and where the
/// cross-reference table was rebuilt by scanning, which no section can chain to, as objects a scan
/// finds too ([`appended`]). Either way the file is read as the source was and every fault of it is
/// met again. Only a source that opens with a password alone is written whole and unencrypted,
/// because the update would ask for the password again; the encryption and the signatures are read
/// from the source either way.
///
/// **A finding is not lost with the numbering, and the numbering is not lost with a finding.** An
/// object restated states what was read as though it were what was written, equal fonts of many
/// pages become one, and an update writes a file identifier and an end of file whatever the source
/// held. A requirement the source failed and this reading of it meets is therefore judged as it was
/// in the source ([`with_the_sources_findings`]), and decided and reported like any other.
///
/// `None` is never a verdict: the conversion then goes on over the source, and a repair that needs
/// a number refuses by name.
pub(super) fn numbered(
    document: &Document,
    input: &Report,
    target: Target,
) -> Result<Option<(Document, Report)>, Refusal> {
    let links = Links::of(document);
    let read = match Numbering::of(document, Asked::of(input), &links)
        .filter(|edits| !edits.is_empty())
        .and_then(|edits| written(document, &links, &edits, target))
    {
        Some(read) => Some(read),
        None => without(&links, document, target)?,
    };
    let Some(Read {
        document: read,
        as_numbered,
    }) = read
    else {
        return Ok(None);
    };
    let report = pdf_archive::check(&read, target);
    let decrypted = document.is_encrypted() && !read.is_encrypted();
    let judged = with_the_sources_findings(input, report, decrypted, as_numbered.as_ref());
    Ok(Some((read, judged)))
}

/// The document with no reference through a link and nothing numbered; `None` where it holds none that
/// an update writes again.
///
/// # Errors
///
/// As [`numbered`]'s.
pub(super) fn straightened(
    document: &Document,
    target: Target,
) -> Result<Option<Document>, Refusal> {
    Ok(without(&Links::of(document), document, target)?.map(|read| read.document))
}

fn without(links: &Links, document: &Document, target: Target) -> Result<Option<Read>, Refusal> {
    if links.is_empty() {
        return Ok(None);
    }
    let edits = Numbering::of(document, Asked::nothing(), links);
    // Each link is named by nothing but what an update leaves as it is, so no rewrite looks at one.
    if edits.as_ref().is_some_and(Edits::is_empty) {
        return Ok(None);
    }
    edits
        .and_then(|edits| written(document, links, &edits, target))
        .map(Some)
        .ok_or_else(|| {
            Refusal::Assembly(
                "an object of this file consists only of a reference to another (ISO 32000-2 \
                 \u{a7}7.3.10), and the file cannot be written with each reference naming the \
                 object that holds the value"
                    .to_owned(),
            )
        })
}

/// A source written again and opened.
struct Read {
    document: Document,
    /// The numbers its objects have there, where they are not the source's.
    as_numbered: Option<Numbers>,
}

/// The source with `edits`, opened: every object of it that `edits` does not hold is what it was,
/// and every one it holds is what was written ([`read_back::holds`]).
///
/// Where the bytes appended do not read back so, the source is written whole, from the values this
/// reader holds of it, and is read back too ([`read_back::copied`]): its objects have other numbers,
/// and what neither the catalog nor the information dictionary leads to is not in it. A rebuilt
/// source is written so only where it holds a link: what it is found by is then no longer met in the
/// copy, and a dictionary without a number is the smaller loss.
fn written(document: &Document, links: &Links, edits: &Edits, target: Target) -> Option<Read> {
    let rebuilt = document.was_recovered() && !document.is_encrypted();
    // An update that cannot be made, or that asks for the password the source was opened with,
    // leaves the copy.
    let bytes = if rebuilt {
        appended(document, edits)
    } else {
        pdf_syntax::write::incremental_update(document, edits).ok()
    };
    let updated = bytes
        .and_then(|bytes| Document::open_with_limits(bytes, document.limits()).ok())
        .filter(|read| read_back::holds(read, document, links.objects(), edits));
    if updated.is_some() || (rebuilt && links.is_empty()) {
        return updated.map(|document| Read {
            document,
            as_numbered: None,
        });
    }
    copied(document, edits, target)
}

/// The source with `edits` written whole and opened, with the numbers its objects have there;
/// `None` where it cannot be written or does not hold what was to be written.
fn copied(document: &Document, edits: &Edits, target: Target) -> Option<Read> {
    let edits = decrypted(document, edits);
    let bytes = written_whole(document, &edits, target)?;
    let copy = Document::open_with_limits(bytes, document.limits()).ok()?;
    let numbers = read_back::copied(&copy, document, &edits)?;
    Some(Read {
        document: copy,
        as_numbered: Some(numbers),
    })
}

/// `edits` for a file that is not encrypted: each stream of them without the stage that says how an
/// encrypted source is decrypted (§7.4.10), which the serializer takes from the objects it copies.
fn decrypted<'a>(document: &Document, edits: &'a Edits) -> Cow<'a, Edits> {
    if !document.is_encrypted() {
        return Cow::Borrowed(edits);
    }
    let carried = edits.iter().map(|(id, value)| {
        let value = match value {
            Object::Stream(stream) => Object::Stream(Arc::new(Stream {
                dict: carried_stream_dictionary(document, &stream.dict),
                ..Stream::clone(stream)
            })),
            other => other.clone(),
        };
        (*id, value)
    });
    Cow::Owned(carried.collect())
}

/// `read` with the source's own judgement of each requirement the source failed and it does not, and
/// with each chain of references the source's reading gave up.
///
/// The places a source's judgement names are named still, by the numbers `as_numbered` gives them
/// where the source was written whole ([`pdf_archive::Judgement::renumbered`]). An object the copy
/// does not hold is one nothing leads to, or a length the copy states in the stream itself, and writing
/// the copy is what met the requirement there.
///
/// What such a requirement is about, the bytes a value or the file was written in, is what the
/// numbering wrote again. One that fails in both is judged as read, by the numbers a repair needs; one
/// the source fails in its trailer alone keeps the source's count, since the update states the trailer
/// again. The encryption's own is raised from the source by [`super::raised_judgements`] where the
/// copy is in the clear.
fn with_the_sources_findings(
    source: &Report,
    mut read: Report,
    decrypted: bool,
    as_numbered: Option<&Numbers>,
) -> Report {
    for failed in source.failures() {
        if decrypted && failed.id == super::NO_ENCRYPTION {
            continue;
        }
        if let Some(judgement) = read
            .judgements
            .iter_mut()
            .find(|judgement| judgement.id == failed.id)
            .filter(|judgement| {
                !matches!(judgement.outcome, Outcome::Failed { .. })
                    || super::decision::only_the_trailer_is_past_a_limit(failed)
            })
        {
            *judgement = as_numbered.map_or_else(
                || failed.clone(),
                |numbers| failed.renumbered(|id| numbers.of(id)),
            );
        }
    }
    // A chain past this reader's bound is the null it was read as in what was written, so nothing
    // there says that a value was not read.
    for cut in &source.cuts {
        let mut cut = *cut;
        if let (Site::Object(at), Some(numbers)) = (cut.at, as_numbered) {
            cut.at = numbers.of(at).map_or(Site::WholeFile, Site::Object);
        }
        if cut.bound.name == pdf_syntax::repair::REFERENCE_CHAIN_DEPTH.name
            && !read.cuts.contains(&cut)
        {
            read.cuts.push(cut);
        }
    }
    read
}

/// The source's bytes with each object of `edits` after them, for a source whose table was rebuilt.
///
/// §7.3.10 lets an object be found by its `N G obj` header, which is how the reader found every
/// object of such a file, the last definition of a number standing. The end of the source, from its
/// last `startxref`, is written once more, so that the reader meets the same faulty table first.
fn appended(document: &Document, edits: &Edits) -> Option<Vec<u8>> {
    // A file the process cannot hold keeps the refusal it had.
    let source = document.bytes().whole().ok()?;
    let mut out = source.to_vec();
    for (id, value) in edits {
        out.extend_from_slice(format!("\n{} {} obj\n", id.number, id.generation).as_bytes());
        pdf_syntax::write::object(value, &mut out).ok()?;
        out.extend_from_slice(b"\nendobj\n");
    }
    let near_the_end = source.len().saturating_sub(MOST_END_REPEATED);
    let end = source.get(near_the_end..)?;
    let keyword = b"startxref";
    if let Some(at) = end
        .windows(keyword.len())
        .rposition(|window| window == keyword)
    {
        out.extend_from_slice(end.get(at..)?);
    }
    Some(out)
}

/// The source and `edits` as one unencrypted file, or `None` where it cannot be written.
fn written_whole(document: &Document, edits: &Edits, target: Target) -> Option<Vec<u8>> {
    let root = document.trailer().get("Root")?.as_reference()?;
    let mut assembly = Assembly::new(vec![document]);
    assembly.set_permanent_identifier(super::rewrite::kept_permanent_identifier(document));
    let catalog = copy_closure_with(&mut assembly, document, root, true, None, edits).ok()?;
    assembly.set_root(catalog);
    // Where the trailer names a link, `edits` has put the value at the number the trailer names.
    let named = document
        .trailer()
        .get("Info")
        .and_then(Object::as_reference);
    let information = pdf_transform::information::carry(document, |info| {
        // not a repair: a dictionary in the trailer itself has no number, and each object it names is
        // copied by its own.
        let start = named.unwrap_or(info);
        copy_closure_with(&mut assembly, document, start, true, None, edits).map(Some)
    })
    .and_then(|carried| carried.map(|info| info.place(&mut assembly)).transpose())
    .ok()?;
    assembly.set_info(information);
    place_edits(&mut assembly, edits).ok()?;
    let version = document
        .version()
        .unwrap_or_else(|| super::header::target_version(target));
    let options = Options {
        form: Form::of(document),
        object_streams: ObjectStreams::Disable,
        streams: Streams::Carry,
    };
    super::recovered::written(&assembly, version, options)
        .ok()?
        .ok()
}

/// The walk: the objects given a number, and the next number to give.
struct Numbering<'a> {
    asked: Asked,
    links: &'a Links,
    next: u32,
    placed: BTreeMap<ObjectId, Object>,
    /// The number each resource written so far was given, by its bytes.
    resources: BTreeMap<Vec<u8>, ObjectId>,
    /// Whether a bound was met or the numbers ran out.
    spent: bool,
}

impl<'a> Numbering<'a> {
    /// Every object that changes, and every one that is new; `None` where a bound was met.
    fn of(document: &Document, asked: Asked, links: &'a Links) -> Option<Edits> {
        let mut walk = Self {
            asked,
            links,
            next: document.next_object_number_searched(),
            placed: BTreeMap::new(),
            resources: BTreeMap::new(),
            spent: false,
        };
        // Read first without writing anything, so that a file holding no such dictionary costs one
        // walk of its values. An array or a dictionary of its own has its role from the entry that
        // names it, so those are settled once every entry has been read.
        let mut roles: BTreeMap<ObjectId, Role> = BTreeMap::new();
        let mut holding: BTreeSet<ObjectId> = BTreeSet::new();
        // What is not written again goes on naming the links it names: the trailer, whose other
        // entries an update carries over, the dictionary that says how the file is decrypted, which
        // is read before any object is, a stream that could not be decrypted, and the file's own
        // structure, the object streams and the cross-reference streams.
        let mut left_naming: BTreeSet<ObjectId> = BTreeSet::new();
        links::named_by(
            &Object::Dictionary(document.trailer().clone()),
            &mut left_naming,
        );
        let encryption = document
            .trailer()
            .get("Encrypt")
            .and_then(Object::as_reference)
            .map(|named| links.end(named));
        for id in links.values() {
            let object = document.get(id);
            if Some(id) == encryption
                || links.holds_objects(id)
                || object.as_stream().is_some_and(|stream| {
                    stream.decryption_failed || is_the_files_structure(&stream.dict)
                })
            {
                links::named_by(&object, &mut left_naming);
                continue;
            }
            if walk.asked.finds_one(&object, links, 0, &mut roles)
                || links.named_in(&object)
                || links.moved(id).is_some()
            {
                holding.insert(id);
            }
        }
        for (id, role) in &roles {
            if directly_held(&document.get(*id), *role) {
                holding.insert(*id);
            }
        }
        // A link nothing names any longer holds nothing, so no walk of the file's objects meets one.
        let kept = links.kept_for(document, left_naming);
        let mut edits: Edits = links
            .of_the_file()
            .filter(|link| !kept.contains(link))
            .map(|link| (link, Object::Null))
            .collect();
        for id in &holding {
            let object = document.get(*id);
            let restated = match roles.get(id) {
                // The object itself has its number; what it holds is what the entry's value holds.
                Some(role) => walk.held(&object, *role, 0),
                None => walk.within(&object, 0),
            };
            if walk.spent {
                return None;
            }
            if let Some(link) = links.moved(*id) {
                edits.insert(link, restated);
                let left = if kept.contains(id) {
                    Object::Reference(link)
                } else {
                    Object::Null
                };
                edits.insert(*id, left);
            } else {
                edits.insert(*id, restated);
            }
        }
        edits.append(&mut walk.placed);
        Some(edits)
    }

    /// `value` with every direct dictionary below it that a role covers replaced by a reference.
    fn within(&mut self, value: &Object, depth: usize) -> Object {
        if depth >= MAX_NESTING {
            self.spent = true;
            return value.clone();
        }
        let deeper = depth.saturating_add(1);
        match value {
            Object::Dictionary(dict) => Object::Dictionary(self.dictionary(dict, deeper)),
            Object::Stream(stream) => Object::Stream(Arc::new(Stream {
                dict: self.dictionary(&stream.dict, deeper),
                data: stream.data.clone(),
                decryption_failed: stream.decryption_failed,
            })),
            Object::Array(items) => Object::Array(
                items
                    .iter()
                    .map(|item| self.within(item, deeper))
                    .collect::<Vec<_>>()
                    .into(),
            ),
            Object::Reference(id) => Object::Reference(self.links.end(*id)),
            other => other.clone(),
        }
    }

    fn dictionary(&mut self, dict: &Dictionary, depth: usize) -> Dictionary {
        let mut out = Dictionary::new();
        for (key, value) in dict.iter() {
            let restated = match self.asked.role(dict, key.as_bytes()) {
                Some(role) => self.entry(value, role, depth),
                None => self
                    .asked
                    .flags(key.as_bytes(), value)
                    .map_or_else(|| self.within(value, depth), Object::Integer),
            };
            out.insert(key.clone(), restated);
        }
        out
    }

    /// The value of an entry with a role: the dictionary itself numbered, or what the array or the
    /// resource dictionary in its place holds.
    fn entry(&mut self, value: &Object, role: Role, depth: usize) -> Object {
        match (value, role) {
            (Object::Dictionary(dict), Role::Any | Role::NodeResources) => self.number(dict, depth),
            (Object::Dictionary(dict), Role::Element) if is_element(dict) => {
                self.number(dict, depth)
            }
            _ => self.held(value, role, depth),
        }
    }

    /// What the value of an entry with a role holds, the value itself left where it is.
    fn held(&mut self, value: &Object, role: Role, depth: usize) -> Object {
        if depth >= MAX_NESTING {
            self.spent = true;
            return value.clone();
        }
        let deeper = depth.saturating_add(1);
        match (value, role) {
            (Object::Array(items), Role::Any | Role::Items | Role::Element) => Object::Array(
                items
                    .iter()
                    .map(|item| match item {
                        Object::Dictionary(dict) if role != Role::Element || is_element(dict) => {
                            self.number(dict, deeper)
                        }
                        other => self.within(other, deeper),
                    })
                    .collect::<Vec<_>>()
                    .into(),
            ),
            (Object::Dictionary(entries), Role::Named) => {
                let mut out = Dictionary::new();
                for (name, entry) in entries.iter() {
                    let restated = match entry {
                        Object::Dictionary(dict) => self.resource(dict, deeper),
                        other => self.within(other, deeper),
                    };
                    out.insert(name.clone(), restated);
                }
                Object::Dictionary(out)
            }
            _ => self.within(value, deeper),
        }
    }

    /// `dict` numbered as [`Self::number`] does, one number for each value: a producer writes one font
    /// into the resources of every page that shows it, and a font repaired once for each of them
    /// would embed its program as often. An annotation or a field has an identity its value does not
    /// state, so those are never joined.
    fn resource(&mut self, dict: &Dictionary, depth: usize) -> Object {
        let mut bytes = Vec::new();
        // Two fonts that name one descriptor by two links to it are one value.
        let value = self.links.followed_in(&Object::Dictionary(dict.clone()));
        if pdf_syntax::write::object(&value, &mut bytes).is_err() {
            return self.number(dict, depth);
        }
        if let Some(id) = self.resources.get(&bytes) {
            return Object::Reference(*id);
        }
        let numbered = self.number(dict, depth);
        if let Object::Reference(id) = &numbered {
            self.resources.insert(bytes, *id);
        }
        numbered
    }

    /// `dict` as an object of its own, what is written inside it numbered first.
    fn number(&mut self, dict: &Dictionary, depth: usize) -> Object {
        let restated = self.within(&Object::Dictionary(dict.clone()), depth);
        let id = ObjectId::new(self.next, 0);
        match self.next.checked_add(1) {
            Some(next) if self.placed.len() < MAX_NUMBERED => self.next = next,
            _ => {
                self.spent = true;
                return restated;
            }
        }
        self.placed.insert(id, restated);
        Object::Reference(id)
    }
}

impl Asked {
    /// Whether a value written inside this object is one a role covers, filing in `roles` each
    /// object an entry with a role names: the array or the resource dictionary that holds the
    /// dictionaries the role is about.
    fn finds_one(
        &self,
        value: &Object,
        links: &Links,
        depth: usize,
        roles: &mut BTreeMap<ObjectId, Role>,
    ) -> bool {
        if depth >= MAX_NESTING {
            return false;
        }
        let deeper = depth.saturating_add(1);
        let mut found = false;
        if let Object::Array(items) = value {
            for item in items.iter() {
                found |= self.finds_one(item, links, deeper, roles);
            }
            return found;
        }
        let dict = match value {
            Object::Dictionary(dict) => dict,
            Object::Stream(stream) => &stream.dict,
            _ => return false,
        };
        for (key, entry) in dict.iter() {
            match entry {
                Object::Reference(id) => {
                    if let Some(role) = self.role(dict, key.as_bytes()) {
                        roles.entry(links.end(*id)).or_insert(role);
                    }
                }
                Object::Dictionary(_) | Object::Array(_) => {
                    found |= self.finds_one(entry, links, deeper, roles)
                        || self.role(dict, key.as_bytes()).is_some_and(|role| {
                            matches!(
                                (entry, role),
                                (Object::Dictionary(_), Role::Any | Role::NodeResources)
                            ) || matches!((entry, role), (Object::Dictionary(dict), Role::Element) if is_element(dict))
                                || directly_held(entry, role)
                        });
                }
                _ => found |= self.flags(key.as_bytes(), entry).is_some(),
            }
        }
        found
    }
}

/// Whether the array or the resource dictionary under an entry with a role holds a dictionary the
/// role covers, written directly.
fn directly_held(value: &Object, role: Role) -> bool {
    match (value, role) {
        (Object::Array(items), Role::Any | Role::Items | Role::Element) => items.iter().any(|item| {
            matches!(item, Object::Dictionary(dict) if role != Role::Element || is_element(dict))
        }),
        (Object::Dictionary(entries), Role::Named) => entries
            .iter()
            .any(|(_, entry)| matches!(entry, Object::Dictionary(_))),
        _ => false,
    }
}

/// The flags of an annotation that states them as a real of integral value, `/F 2.0`.
///
/// ISO 32000-2 §12.5.3 makes the entry "an integer interpreted as one-bit flags", and the reader
/// takes such a real for the integer it spells ([`Object::as_integral`]). The check fails the file
/// for the spelling and then asks no more of the flags, so they are written as the integer before
/// the conversion decides anything: a hidden annotation is then answered as one. No other table
/// gives an `/F` that is a number.
fn flags_spelled_as_a_real(key: &[u8], value: &Object) -> Option<i64> {
    (key == b"F" && matches!(value, Object::Real(_)))
        .then(|| value.as_integral())
        .flatten()
}

/// Whether a dictionary under `/K` is a structure element: ISO 32000-2 Table 355 makes `/S`
/// required of one, and Tables 357 and 358 give a marked-content or an object reference none.
fn is_element(dict: &Dictionary) -> bool {
    dict.get("S").is_some()
}

/// Whether a stream is the file's own structure, an object stream or a cross-reference stream
/// (§7.5.7, §7.5.8), which no update restates.
fn is_the_files_structure(dict: &Dictionary) -> bool {
    dict.get("Type")
        .and_then(Object::as_name)
        .is_some_and(|name| matches!(name.as_bytes(), b"ObjStm" | b"XRef"))
}

#[cfg(test)]
mod tests {
    use pdf_archive::{Findings, Where};
    use pdf_syntax::object::Name;

    use super::*;

    /// Every family asked for.
    fn all() -> Asked {
        Asked {
            numbers: true,
            families: BTreeSet::from([
                Family::Structure,
                Family::Fonts,
                Family::GraphicsStates,
                Family::Files,
                Family::PropertyLists,
                Family::NodeResources,
            ]),
        }
    }

    /// A file of `objects`, numbered from 1, the first the catalog.
    fn document(objects: &[&str]) -> Document {
        stating(objects, "")
    }

    /// [`document`], its trailer stating `entries` besides.
    fn stating(objects: &[&str], entries: &str) -> Document {
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(
                format!("{} 0 obj\n{body}\nendobj\n", index.saturating_add(1)).as_bytes(),
            );
        }
        let start = out.len();
        let size = objects.len().saturating_add(1);
        out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {size} /Root 1 0 R {entries} >>\nstartxref\n{start}\n%%EOF\n"
            )
            .as_bytes(),
        );
        Document::open(out).expect("the file opens")
    }

    const CATALOG: &str = "<< /Type /Catalog /Pages 2 0 R >>";
    const TREE: &str = "<< /Type /Pages /Count 1 /Kids [3 0 R] >>";

    /// The page's own number and every other the file states stay; what was inside takes the next
    /// ones, the innermost first.
    #[test]
    fn a_dictionary_inside_a_dictionary_is_numbered_before_the_one_that_holds_it() {
        let source = document(&[
            CATALOG,
            TREE,
            "<< /Type /Page /Parent 2 0 R /Annots [<< /Subtype /Link /A << /S /URI /URI (a) \
             /Next << /S /Launch >> >> >>] >>",
        ]);
        let edits = Numbering::of(&source, all(), &Links::of(&source)).expect("two are numbered");
        let numbers: Vec<u32> = edits.keys().map(|id| id.number).collect();
        assert_eq!(numbers, [3, 4, 5]);
        assert_eq!(
            document_key(&edits, 4, "S"),
            Some(Object::Name(Name::new(&b"Launch"[..])))
        );
        let written = pdf_syntax::write::incremental_update(&source, &edits).expect("an update");
        let read = Document::open(written).expect("it opens");
        let page = read.get(ObjectId::new(3, 0));
        let annotations = page.as_dict().and_then(|page| page.get("Annots").cloned());
        assert_eq!(
            annotations.as_ref().and_then(Object::as_array),
            Some(&[Object::Reference(ObjectId::new(5, 0))][..])
        );
    }

    fn document_key(edits: &Edits, number: u32, key: &str) -> Option<Object> {
        edits
            .get(&ObjectId::new(number, 0))?
            .as_dict()?
            .get(key)
            .cloned()
    }

    /// An array that a field written directly in it names as its own `/Kids`, two pages sharing one
    /// array, and an array that holds itself: each object is read once.
    #[test]
    fn an_array_two_objects_name_and_one_that_names_itself_are_numbered_once() {
        let source = document(&[
            CATALOG,
            "<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>",
            "<< /Type /Page /Parent 2 0 R /Annots 5 0 R >>",
            "<< /Type /Page /Parent 2 0 R /Annots 5 0 R >>",
            "[<< /Subtype /Widget /Kids 5 0 R >> 5 0 R]",
        ]);
        let edits = Numbering::of(&source, all(), &Links::of(&source)).expect("one is numbered");
        let numbers: Vec<u32> = edits.keys().map(|id| id.number).collect();
        assert_eq!(numbers, [5, 6]);
    }

    /// A marked-content reference is no element, and an action an annotation of its own holds is
    /// edited through the annotation: neither is a reason to write the file again.
    #[test]
    fn what_no_repair_finds_by_number_is_left_where_it_is() {
        let source = document(&[
            CATALOG,
            TREE,
            "<< /Type /Page /Parent 2 0 R /Annots [4 0 R] >>",
            "<< /Subtype /Link /A << /S /URI /URI (a) >> /AP << /N 6 0 R >> >>",
            "<< /S /P /K [<< /Type /MCR /MCID 1 >> 2] >>",
            "null",
        ]);
        let edits = Numbering::of(&source, all(), &Links::of(&source)).expect("no bound is met");
        assert!(edits.is_empty(), "{edits:?}");
    }

    /// The whole copy, for a source an update cannot follow: the same dictionaries, each an object.
    #[test]
    fn a_source_written_whole_holds_the_numbered_dictionaries() {
        let source = document(&[
            CATALOG,
            TREE,
            "<< /Type /Page /Parent 2 0 R /Annots [<< /Subtype /Movie >>] >>",
        ]);
        let edits = Numbering::of(&source, all(), &Links::of(&source)).expect("one is numbered");
        let bytes = written_whole(&source, &edits, Target::Two(pdf_archive::Level::B))
            .expect("it is written");
        let read = Document::open(bytes).expect("it opens");
        let page = pdf_model::Pages::new(&read).get(0).expect("the page").dict;
        let annotations = page.get("Annots").and_then(Object::as_array).expect("one");
        let annotation = annotations[0].as_reference().expect("an object of its own");
        assert_eq!(
            read.get(annotation)
                .as_dict()
                .and_then(|dict| dict.get("Subtype").and_then(Object::as_name).cloned()),
            Some(Name::new(&b"Movie"[..]))
        );
    }

    /// `source` encrypted, and opened with the user password it then asks for.
    fn asking_for_a_password(source: &Document) -> Document {
        let mut assembly = Assembly::new(vec![source]);
        let numbers = source.xref().object_numbers().collect::<BTreeSet<_>>();
        for number in numbers.into_iter().filter(|number| *number > 0) {
            assembly
                .copy(0, ObjectId::new(number, 0))
                .expect("it is taken");
        }
        assembly.set_root(ObjectId::new(1, 0));
        let mut out = Vec::new();
        pdf_syntax::serialize_encrypted(
            &assembly,
            pdf_syntax::Version { major: 2, minor: 0 },
            Options::new(Form::of(source)),
            &pdf_syntax::Protection {
                user_password: "user",
                ..pdf_syntax::Protection::owner_only("owner")
            },
            &mut pdf_syntax::SystemEntropy,
            &mut out,
        )
        .expect("it is encrypted");
        Document::open_with_password(out, pdf_syntax::Limits::DEFAULT, "user").expect("it opens")
    }

    /// The row a judgement is laid over, whichever it is: what matters is the objects it names.
    const HEXADECIMAL: &str = "file-structure/hexadecimal-string-digits";

    /// **What the source's judgement names is named by the copy's own numbers** (§7.3.10 finds an
    /// object by its number and nothing else), in the places a person reads and in the lists a repair
    /// reads. The source opens with a password alone, so it is written whole, and object 3, which
    /// nothing names, moves every number after it.
    #[test]
    fn a_judgement_of_the_source_names_the_objects_of_the_copy() {
        let target = Target::Four(pdf_archive::Flavour::Plain);
        let source = asking_for_a_password(&document(&[
            CATALOG,
            "<< /Type /Pages /Count 1 /Kids [4 0 R] >>",
            "<< /Unused true >>",
            "<< /Type /Page /Parent 2 0 R /Annots [<< /Subtype /Movie >>] >>",
        ]));
        let judged = |failed: &[Where]| {
            let mut input = pdf_archive::check(&source, target);
            let judgement = input
                .judgements
                .iter_mut()
                .find(|judgement| judgement.id == HEXADECIMAL)
                .expect("the row binds the target");
            let mut findings = Findings::default();
            for place in failed {
                findings.record(place.clone(), "an odd count");
            }
            judgement.named = findings.named().clone();
            judgement.outcome = Outcome::Failed {
                places: findings.kept().to_vec(),
                total: findings.seen(),
            };
            let (copy, judged) = numbered(&source, &input, target)
                .expect("no link is held")
                .expect("one is numbered");
            assert!(!copy.is_encrypted());
            let failed = judged
                .failures()
                .find(|judgement| judgement.id == HEXADECIMAL)
                .expect("the source's judgement stands")
                .clone();
            (copy, failed)
        };
        let id = |number| ObjectId::new(number, 0);
        let spoken = |number| Where::file().speaking_of("a font in ", id(number));
        let (copy, failed) = judged(&[Where::object(id(4)), Where::object(id(3)), spoken(4)]);
        let Outcome::Failed { places, total } = &failed.outcome else {
            panic!("it failed");
        };
        assert_eq!((places.len(), *total), (2, 2));
        let there = places[0].place.object.expect("the page is in the copy");
        assert_ne!(there, id(4));
        assert_eq!(
            copy.get(there)
                .as_dict()
                .and_then(|page| page.get("Type").and_then(Object::as_name).cloned()),
            Some(Name::new(&b"Page"[..]))
        );
        let stated: Vec<Where> = places.iter().map(|finding| finding.place.clone()).collect();
        assert_eq!(stated[1], Where::file().speaking_of("a font in ", there));
        assert_eq!(failed.named.places(), stated);
        assert_eq!(Vec::from_iter(failed.named.objects()), [&there]);
        assert_eq!(Vec::from_iter(failed.named.left_out()), [&id(3)]);
        assert!(failed.named.elsewhere(), "the font names no object");

        // Where the copy holds none of them, no place is listed, and none reads as the trailer's.
        let (_, failed) = judged(&[Where::object(id(3)), spoken(3)]);
        assert!(failed.is_left_out() && !failed.named.elsewhere());
        assert_eq!(
            failed.outcome,
            Outcome::Failed {
                places: Vec::new(),
                total: 2
            }
        );
        let (_, failed) = judged(&[Where::file()]);
        assert!(!failed.is_left_out() && failed.named.elsewhere());
    }

    /// The title is the document's however its trailer reaches it: through a link, whose number then
    /// holds the dictionary, and written in the trailer itself.
    #[test]
    fn a_source_written_whole_keeps_its_information() {
        let target = Target::Two(pdf_archive::Level::B);
        let page = "<< /Type /Page /Parent 2 0 R /Annots [<< /Subtype /Movie >>] >>";
        for (objects, entries) in [
            (vec!["5 0 R", "<< /Title 6 0 R >>", "(Kept)"], "/Info 4 0 R"),
            (vec!["null", "<< /Title 6 0 R >>", "(Kept)"], "/Info 5 0 R"),
            (vec!["null", "null", "(Kept)"], "/Info << /Title 6 0 R >>"),
        ] {
            let source = stating(&[&[CATALOG, TREE, page][..], &objects].concat(), entries);
            let edits = Numbering::of(&source, all(), &Links::of(&source)).expect("numbered");
            let read = copied(&source, &edits, target).expect("it reads back alike");
            let information = pdf_transform::information::stated(&read.document)
                .expect("the copy states it")
                .dictionary(&read.document);
            assert_eq!(
                read.document.get_key(&information, "Title"),
                Object::String(b"Kept"[..].into()),
                "{entries}"
            );
        }
    }

    /// A copy that lacks something the source holds is no copy of it, wherever that stands.
    #[test]
    fn a_copy_that_says_less_is_not_read_back_as_one() {
        let target = Target::Two(pdf_archive::Level::B);
        let page = "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots 5 0 R >>";
        let content = "<< /Length 5 >>\nstream\n0 0 m\nendstream";
        let whole = [CATALOG, TREE, page, content, "[<< /Subtype /Link >> null]"];
        let source = document(&whole);
        let bytes = written_whole(&source, &Edits::new(), target).expect("it is written");
        let copy = Document::open(bytes).expect("it opens");
        assert!(read_back::copied(&copy, &source, &Edits::new()).is_some());
        for (at, other) in [
            (0, "<< /Type /Catalog /Pages 2 0 R /Lang (en) >>"),
            (3, "<< /Length 5 >>\nstream\n0 1 m\nendstream"),
            (4, "[<< /Subtype /Link >> 4 0 R]"),
            (4, "[<< /Subtype /Link >>]"),
        ] {
            let mut objects = whole;
            objects[at] = other;
            let source = document(&objects);
            assert!(
                read_back::copied(&copy, &source, &Edits::new()).is_none(),
                "{other}"
            );
        }
    }
}
