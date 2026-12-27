//! The resources the reader used, written where ISO 19005 section 6.2.2 looks for them.
//!
//! ISO 19005-2 and ISO 19005-4 section 6.2.2 ask two things of a content stream's resources: the
//! dictionary associated with a stream shall be explicit, and shall define every name the stream
//! uses (the second sentence is part 4's, which `TechNote 0010` A002 reads into part 2). The
//! producer's file fails them in two ways this module answers without touching a content-stream
//! byte (`doc/adr/0816`):
//!
//! - **A form or an annotation appearance that states no `/Resources`.** ISO 32000-2 §7.8.3
//!   hands such a stream the resources of the page it is drawn on, and this reader draws it so
//!   (`doc/adr/0255`). [`assign`] writes that dictionary into the stream's own dictionary: the
//!   reference where the page's is an object, a copy where it is direct. A form reached from
//!   pages whose dictionaries differ is written again for each such dictionary, and the
//!   dictionary's `XObject` table names the copy (`doc/adr/2523`), whether the page names that
//!   dictionary as an object, writes it in its own page dictionary (`doc/adr/8310`), or inherits
//!   it from the page tree and is written its own copy of it (`doc/adr/8381`).
//! - **A tiling pattern that states no `/Resources`.** §7.8.3's fallback names forms and Type 3
//!   fonts and not patterns, so this reader reads such a cell against nothing (`doc/adr/1059`).
//!   [`assign`] writes that: an empty dictionary, which [`supply`] then fills with an empty
//!   resource for each name the cell used, so the cell paints the nothing it painted before
//!   (`doc/adr/2820`).
//! - **A Type 3 font that states no `/Resources`.** ISO 32000-2 §9.6.4 reads its glyph procedures
//!   against the resources of the page that shows it; [`assign`] writes into the font the object
//!   every such page states, or one dictionary holding the bindings of all of them where that
//!   reproduces what each page drew (`doc/adr/2746`).
//! - **A name no dictionary defines.** The reader draws nothing for it and says so, except that a
//!   name of one of §9.6.2.2's fourteen standard fonts is drawn with that font. [`supply`] defines
//!   the name as an empty resource of its category — a form with no marks, a graphics state with
//!   no parameters — which draws the nothing the reader drew (`doc/adr/2500`), and a standard
//!   font name as an object of its own that the embedding route then gives the face it drew
//!   with (`doc/adr/2522`). A colour space name is drawn by this reader in `DeviceGray`, so it is
//!   defined as that family (ADR 8733); a pattern name leaves §8.6.8's pattern that paints nothing,
//!   and a shading name paints nothing, so they are defined as a tiling pattern whose cell marks
//!   nothing and a mesh of no triangles (ADR 8773). Those three are this reader's drawing of a
//!   name the producer left undefined, so they cost `content-as-drawn`.
//!
//! Both read the content-stream survey's own record of which stream looked up which name, so the
//! population is the one the validator judged. **A shape neither can carry out is a refusal**
//! naming it, never a partial fix (`doc/adr/0947`).

use std::collections::{BTreeMap, BTreeSet};

use pdf_archive::survey::{
    GlyphsShown, MissingInStream, OpenedStream, Survey, standard_font_definition,
};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};

use super::decision::Because;
use super::every_page::EveryPage;
use super::prepare::Spare;
use super::sites::{PageResources, inherited_resources};

/// What the survey calls the walk of a page's own `/Contents`.
const PAGE_CONTENT: &str = "the page content";

/// Why a Type 3 font's glyph procedures are not given resources: the font is not one object.
const GLYPH_PROCEDURE: &str = "a Type 3 glyph procedure states no Resources of its own, and \
     ISO 32000-2 \u{a7}9.6.4 hands it the resources of the page that shows its font; the \
     dictionary that would receive them is the font's, and this font is written directly inside \
     another dictionary, or the procedure belongs to more than one font, so there is no one \
     object to give them to";

/// Why a Type 3 font shown on pages whose resources differ is not given one dictionary.
const GLYPH_PAGES_DIFFER: &str = "a Type 3 font that states no Resources is shown on pages whose \
     resource dictionaries bind a name to different objects, or define a name on one page that \
     a glyph shown on another page looks up and finds missing there; no one dictionary in the \
     font reproduces what each page drew, and the remedy would be a copy of the font per page";

/// Why a form reached from pages with different resources is not given a copy for each.
const PAGES_DIFFER: &str = "a form XObject, tiling pattern or appearance that states no \
     Resources is reached from pages whose resource dictionaries differ, so each page resolves \
     its names to other objects and no one dictionary answers for all of them; the remedy is a \
     copy of the form for each of those dictionaries, and it needs the form to be named only in \
     an XObject table written directly in the page's resources, where the page names them as an \
     object no other stream states, writes them in its own page dictionary, or inherits them from \
     the page tree and is given its own copy of them under ISO 19005-2 section 6.2.2, and this \
     page inherits them without such a copy, or names the form only through another route or \
     another table";

/// Why the copies of forms stopped: more than the bound, or more bytes than the budget.
const TOO_MANY_COPIES: &str = "a form XObject that states no Resources is reached from pages \
     whose resource dictionaries differ, and giving each its own copy would write more copies, or \
     more bytes of them, than a conversion makes of the producer's forms";

/// How many copies of forms one conversion writes.
///
/// A copy is an object of its own in the output, so the count is what a document of many pages
/// with one dictionary each, all sharing a form, can multiply the output by.
pub(super) const MAX_FORM_COPIES: usize = 256;

/// How many bytes of form streams one conversion copies, in the stream's stored (encoded) form.
///
/// The count alone would let a large form be written [`MAX_FORM_COPIES`] times.
pub(super) const MAX_COPIED_BYTES: usize = 32 << 20;

/// Why a page whose resources are inherited as a direct dictionary is not edited.
const INHERITED_DIRECT: &str = "a page names a resource its resources do not define, and the \
     dictionary it inherits is written directly inside an ancestor of the page tree, shared by \
     every page beneath it and not an object of its own to add the entry to";

/// Why a font name is not defined where the text shown under it was more than glyphs.
const FONT_MOVES: &str = "a text-showing operator ran with a font name no resource dictionary \
     defines under a character or word spacing, and a glyph of a defined font was then placed \
     from the position it left before the text matrix was set again, or it added its glyphs to \
     the clipping path. This reader drew none of that text and did not advance past it, which a \
     font that draws nothing would not reproduce, since ISO 32000-2 \u{a7}9.4.4 advances each of \
     its glyphs by the spacing; the loss can be stated on an appended page under the profile";

/// Why a font was not defined: the survey stopped before it had read every text-showing operator.
const SURVEY_STOPPED: &str = "the content walk stopped at one of its bounds, so the names it \
     found missing and the streams that state no resources are not all of them";

/// Why a name in a category this conversion writes no definition for is not defined.
const NO_EMPTY_RESOURCE: &str = "a content stream names a resource that no resource dictionary \
     defines, in a category for which this conversion has no definition that draws what this \
     reader drew for the name, so nothing is defined for it";

/// Why a colour space name is not defined where the dictionary it is read in states a
/// `/DefaultGray`.
const DEFAULT_GRAY_IN_FORCE: &str = "a content stream selects a colour space by a name no resource \
     dictionary defines, which this reader draws in DeviceGray as it stands; the dictionary the \
     name would be defined in states a DefaultGray, and ISO 32000-2 8.6.5.6 has a DeviceGray \
     selected there drawn in that space instead, so defining the name as DeviceGray would draw \
     what this reader did not";

/// Why a name looked up by a stream this conversion cannot follow is not defined.
const UNFOLLOWED_STREAM: &str = "a content stream that is neither a page's contents nor an \
     object of its own (a soft mask's group) names a resource its resources do not define, and \
     the dictionary that would receive the entry is not one this conversion can address";

/// Why a form's resources were not found among the objects `assign` wrote.
const NO_SHARED_DICTIONARY: &str = "a form XObject, tiling pattern or appearance that states no \
     Resources names a resource its page's direct resource dictionary does not define, and the \
     object that dictionary would be written as for it was not written";

/// Why no object number was left for the empty form or the empty font.
const NO_SPARE_OBJECT: &str = "no object number was free for the empty form XObject or the \
     empty font that stands for a name nothing defines";

/// Where an entry goes inside the object being rewritten.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Place {
    /// The object's own direct `/Resources` dictionary, which an assignment may have just written.
    OwnResources,
    /// The object is the resources dictionary.
    Itself,
    /// The object is the category's table of names.
    Table,
}

/// One name defined as an empty resource.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Addition {
    /// The resource category: `XObject` or `ExtGState`.
    pub(super) category: &'static str,
    /// The name the content stream used.
    pub(super) name: Vec<u8>,
    /// The empty resource.
    pub(super) value: Object,
}

/// What one object is given.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Edit {
    /// The object states no `/Resources`; this is the dictionary the reader read it against.
    Assign(Object),
    /// A name defined as an empty resource, in the place [`Place`] says.
    Define(Place, Addition),
    /// The entry of the `XObject` table at [`Place`] that names `from` is made to name `to`, the
    /// copy of the form that is given these resources: [`Place::Itself`] for a resources object,
    /// [`Place::OwnResources`] for a page writing its resources in its own dictionary.
    Retarget {
        /// Where the table is: in the object, or in its direct `/Resources`.
        place: Place,
        /// The name in the table.
        name: Vec<u8>,
        /// The form the entry named.
        from: ObjectId,
        /// The copy it names after.
        to: ObjectId,
    },
}

/// A form written again, to be read against the resources of the pages it was copied for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FormCopy {
    /// The form it is a copy of, whose own rewrites the copy receives.
    pub(super) of: ObjectId,
    /// The resources object it states.
    pub(super) resources: ObjectId,
}

/// The edits one rewrite makes, per object, and the objects it adds.
#[derive(Debug, Default)]
pub(super) struct ReaderResources {
    /// The edits per object, in the source's numbering.
    pub(super) at: BTreeMap<ObjectId, Vec<Edit>>,
    /// The empty form and the empty font, where a name in `XObject` or `Font` is defined.
    pub(super) written: Vec<(ObjectId, Object)>,
    /// The font object written for each of §9.6.2.2's fourteen that a name defined here stands for,
    /// by the name: the objects whose faces the embedding route may embed.
    pub(super) standard_fonts: BTreeMap<Vec<u8>, ObjectId>,
    /// The forms copied for a page's resources, by the copy's number.
    pub(super) copies: BTreeMap<ObjectId, FormCopy>,
    /// The copy made of each form for each resources object, so that pages sharing one object
    /// share one copy.
    copied_for: BTreeMap<(ObjectId, ObjectId), ObjectId>,
    /// The holders whose table is made to name a copy of each form, so that one is filed once.
    retargeted: BTreeSet<(ObjectId, ObjectId)>,
    /// The stored bytes of the forms copied so far.
    copied_bytes: usize,
    /// The objects an [`Edit::Assign`] was filed against, so that one is filed once.
    assigned: BTreeSet<ObjectId>,
    /// The object written for each distinct direct resource dictionary a form is given, by the
    /// dictionary's text, so that pages stating equal dictionaries share one object.
    shared_by_content: BTreeMap<String, ObjectId>,
    /// The object a page's direct dictionary was written as, by page index.
    shared_by_page: BTreeMap<usize, ObjectId>,
    /// Whether a colour space, pattern or shading name was defined as what this reader drew for
    /// it, and not as anything its producer stated, so the row costs `content-as-drawn` (ADR 8733,
    /// ADR 8773).
    pub(super) defined_as_drawn: bool,
    /// Whether a form is given a dictionary here for its colours alone, which is made whether or
    /// not a requirement about resource dictionaries failed ([`torn_forms`], ADR 10509).
    pub(super) keeps_defaults: bool,
    /// Where each glyph procedure of a Type 3 font that was given resources now reads its names,
    /// by the procedure's object (`doc/adr/2746`).
    pub(super) glyph_resources: BTreeMap<ObjectId, GlyphResources>,
}

/// The dictionary a Type 3 font stating no `/Resources` is given.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum GlyphResources {
    /// The resources object every page showing the font states.
    Object(ObjectId),
    /// A dictionary written for the font, the union of the pages' bindings, with its category
    /// tables written directly in it.
    Written(ObjectId, Dictionary),
}

impl ReaderResources {
    /// The standard-font objects written here whose name text was drawn with, by name.
    ///
    /// A font nothing drew with owes no program (ISO 19005-2 section 6.2.11.4.1 binds the fonts a
    /// page uses), so it stays the plain definition and the embedding route is not asked for it.
    pub(super) fn rendered_standard_fonts(&self, survey: &Survey) -> BTreeMap<Vec<u8>, ObjectId> {
        survey
            .undefined_standard_fonts()
            .filter(|font| font.rendered)
            .filter_map(|font| {
                let name = font.name.as_bytes();
                self.standard_fonts.get(name).map(|id| (name.to_vec(), *id))
            })
            .collect()
    }

    /// Files an edit against an object.
    ///
    /// **No search of the edits already filed**: a hostile stream can name tens of thousands of
    /// missing resources, and a search per name would make the filing quadratic. The rewrite
    /// writes a name that is already there once and no more, so a name filed twice costs a
    /// comparison and nothing else.
    fn file(&mut self, id: ObjectId, edit: Edit) {
        if matches!(edit, Edit::Assign(_)) && !self.assigned.insert(id) {
            return;
        }
        self.at.entry(id).or_default().push(edit);
    }
}

/// The dictionary the reader read a page's content against, and where it lives.
enum Location {
    /// An object of its own.
    Object(ObjectId),
    /// Written directly in the page dictionary of this object.
    InPage(ObjectId, Dictionary),
    /// Written directly in an ancestor of the page.
    Inherited(Dictionary),
    /// Written directly on the page and given an object of its own for the forms that state none
    /// (the dictionary is that object's content as `assign` wrote it).
    Shared(ObjectId, Dictionary),
}

impl ReaderResources {
    /// The object a direct resource dictionary is written as for the forms of page `page`, once
    /// for each distinct dictionary.
    ///
    /// ISO 32000-2 §7.8.3 lets a resource dictionary be an indirect object any number of streams
    /// refer to. A copy of the dictionary in each form would make the output as large as the
    /// dictionary times the forms (`doc/adr/2500`).
    fn share(
        &mut self,
        document: &Document,
        spare: &mut Spare,
        page: usize,
        dict: &Dictionary,
    ) -> Result<ObjectId, Because> {
        if let Some(id) = self.shared_by_page.get(&page) {
            return Ok(*id);
        }
        let text = format!("{dict:?}");
        let id = if let Some(id) = self.shared_by_content.get(&text) {
            *id
        } else {
            let id = spare
                .take(document)
                .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
            self.written.push((id, Object::Dictionary(dict.clone())));
            self.shared_by_content.insert(text, id);
            id
        };
        self.shared_by_page.insert(page, id);
        Ok(id)
    }
}

/// Where the `XObject` table that names a form copied for a page is, and what the copy states.
enum CopyHolder<'d> {
    /// The resources object the page names, which the copy states as well.
    Object(ObjectId),
    /// The page's own direct `/Resources`, and the object [`ReaderResources::share`] wrote for
    /// the page's dictionary, which the copy states.
    InPage {
        /// The page object.
        page: ObjectId,
        /// The page's direct dictionary.
        dict: &'d Dictionary,
        /// The object written for it.
        shared: ObjectId,
    },
}

impl ReaderResources {
    /// Gives `form` a copy to be read against the resources a page states, and makes the
    /// `XObject` table of those resources name the copy.
    ///
    /// ISO 32000-2 §7.8.3 hands a form stating no `/Resources` the page's, so two pages with
    /// different dictionaries resolve one form's names to different objects. The copy states the
    /// dictionary of the pages it is for, and the `XObject` table of that dictionary is the only
    /// place the pages name the form (`through_page_table`, which the survey clears for any other
    /// route to it), so the original keeps serving the pages it was assigned for and no content
    /// stream changes (`doc/adr/2523`).
    ///
    /// A page writing its resources in its own dictionary holds the table there, so that page's
    /// entry is retargeted, and the copy states the object [`Self::share`] wrote for the
    /// dictionary, which holds the same bindings; pages whose dictionaries are equal share that
    /// object, so they share one copy too, and each page's own table is made to name it
    /// (`doc/adr/8310`).
    fn copy_for_page(
        &mut self,
        document: &Document,
        spare: &mut Spare,
        opened: &OpenedStream,
        form: ObjectId,
        holder: &CopyHolder<'_>,
        stated_by_streams: &BTreeSet<ObjectId>,
    ) -> Result<(), Because> {
        let (resources, at, place, dict) = match holder {
            // A stream stating the very object as its own resources reads its names against it
            // whichever page reaches it, so a table changed for a page would change that stream
            // too.
            CopyHolder::Object(id) if stated_by_streams.contains(id) => {
                return Err(Because::NotBuiltYet(PAGES_DIFFER));
            }
            CopyHolder::Object(id) => (
                *id,
                *id,
                Place::Itself,
                document
                    .get(*id)
                    .as_dict()
                    .cloned()
                    .ok_or(Because::NotBuiltYet(PAGES_DIFFER))?,
            ),
            CopyHolder::InPage { page, dict, shared } => {
                (*shared, *page, Place::OwnResources, (*dict).clone())
            }
        };
        if !opened.through_page_table {
            return Err(Because::NotBuiltYet(PAGES_DIFFER));
        }
        if self.retargeted.contains(&(at, form)) {
            return Ok(());
        }
        let Some(Object::Dictionary(table)) = dict.get("XObject") else {
            return Err(Because::NotBuiltYet(PAGES_DIFFER));
        };
        let names: Vec<Vec<u8>> = table
            .iter()
            .filter(|(_, value)| value.as_reference() == Some(form))
            .map(|(name, _)| name.as_bytes().to_vec())
            .collect();
        if names.is_empty() {
            return Err(Because::NotBuiltYet(PAGES_DIFFER));
        }
        let copy = if let Some(copy) = self.copied_for.get(&(form, resources)) {
            *copy
        } else {
            let Object::Stream(stream) = document.get(form) else {
                return Err(Because::NotBuiltYet(PAGES_DIFFER));
            };
            let bytes = self.copied_bytes.saturating_add(stream.data.len());
            if self.copies.len() >= MAX_FORM_COPIES || bytes > MAX_COPIED_BYTES {
                return Err(Because::NotBuiltYet(TOO_MANY_COPIES));
            }
            let copy = spare
                .take(document)
                .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
            self.copied_bytes = bytes;
            self.copied_for.insert((form, resources), copy);
            self.copies.insert(
                copy,
                FormCopy {
                    of: form,
                    resources,
                },
            );
            // Added so that the object exists in the numbering; the rewriter builds its
            // value.
            self.written.push((copy, Object::Null));
            copy
        };
        self.retargeted.insert((at, form));
        for name in names {
            self.file(
                at,
                Edit::Retarget {
                    place: place.clone(),
                    name,
                    from: form,
                    to: copy,
                },
            );
        }
        Ok(())
    }
}

/// Where page `index`'s resources live, `None` where the page states a value that is not a
/// dictionary or names an object that is not one.
fn location_of(document: &Document, pages: &EveryPage<'_>, index: usize) -> Option<Location> {
    let page = pages.get(index)?;
    match page.dict.get("Resources") {
        Some(Object::Reference(id)) => document.get(*id).as_dict().map(|_| Location::Object(*id)),
        Some(Object::Dictionary(dict)) => Some(Location::InPage(page.id?, dict.clone())),
        _ => match inherited_resources(document, &page.dict) {
            Object::Reference(id) => document.get(id).as_dict().map(|_| Location::Object(id)),
            Object::Dictionary(dict) => Some(Location::Inherited(dict)),
            _ => None,
        },
    }
}

/// Every form, pattern and appearance that names resources and states none, given the dictionary
/// the reader read it against.
///
/// ISO 19005-2 section 6.2.2 and ISO 19005-4 section 6.2.2 require the association to be explicit.
/// For a form and an appearance ISO 32000-2 §7.8.3 is where the reader's own search ends, at the
/// page's resources, so writing that dictionary changes no name's resolution (`doc/adr/0255`,
/// `doc/adr/2500`). A tiling pattern is given an empty dictionary instead, because §7.8.3's
/// fallback does not reach one:
///
/// > All resources that are referenced from those forms and fonts shall be inherited from the
/// > resource dictionary of the page on which they are used.
///
/// so the page's dictionary would resolve names the reader left unresolved and paint marks it
/// never drew (`doc/adr/1059`, `doc/adr/2820`).
///
/// `inherited_copies` is the plan that writes on a page the dictionary it inherits from the page
/// tree (`super::sites::page_resources`), where one was made: a form reached from such a page is
/// given its copy in that page's copy (`doc/adr/8381`).
///
/// `asked` is which streams: those that name resources, those whose pages colour them differently,
/// or both.
pub(super) fn assign(
    document: &Document,
    survey: &Survey,
    spare: &mut Spare,
    inherited_copies: Option<&PageResources>,
    asked: AssignedStreams,
) -> Result<ReaderResources, Because> {
    if survey.stopped_short() {
        return Err(Because::NotBuiltYet(SURVEY_STOPPED));
    }
    let pages = EveryPage::of(document);
    let torn = if asked.torn {
        torn_forms(document, &pages, survey)
    } else {
        BTreeSet::new()
    };
    let mut found = ReaderResources {
        keeps_defaults: !torn.is_empty(),
        ..ReaderResources::default()
    };
    let mut given: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let stated_by_streams: BTreeSet<ObjectId> = survey
        .opened_streams()
        .iter()
        .filter(|opened| opened.own_resources)
        .filter_map(|opened| opened.object)
        .filter_map(|id| match document.get(id) {
            Object::Stream(stream) => stream.dict.get("Resources").and_then(Object::as_reference),
            _ => None,
        })
        .collect();
    let mut glyphs: BTreeMap<ObjectId, BTreeSet<usize>> = BTreeMap::new();
    for opened in survey.opened_streams() {
        if opened.own_resources {
            continue;
        }
        let Some(object) = opened.object else {
            // A page's own contents are the page rewrite's; a soft mask's group is held resolved.
            continue;
        };
        if !(asked.naming && opened.referenced || torn.contains(&object)) {
            continue;
        }
        if opened.what == GLYPH {
            glyphs.entry(object).or_default().insert(opened.page);
            continue;
        }
        let value = if opened.what == TILING_PATTERN {
            Object::Dictionary(Dictionary::new())
        } else if let Some(id) = found.shared_by_page.get(&opened.page) {
            Object::Reference(*id)
        } else {
            match location_of(document, &pages, opened.page) {
                None => return Err(Because::NotBuiltYet(INHERITED_DIRECT)),
                Some(Location::Object(id) | Location::Shared(id, _)) => Object::Reference(id),
                Some(Location::InPage(_, dict) | Location::Inherited(dict)) => {
                    Object::Reference(found.share(document, spare, opened.page, &dict)?)
                }
            }
        };
        match given.get(&object) {
            Some(earlier) if *earlier != value => {
                // A page naming its resources as an object is given the copy by an edit of that
                // object, and a page writing them in its own dictionary by an edit of the page.
                // A page inheriting a direct dictionary from the page tree is given the copy by an
                // edit of the page too, where the page is written that dictionary: ISO 19005-2
                // section 6.2.2 has it written there (`super::sites::page_resources`), §7.7.3.4
                // makes the copy the one in force, and its table is the page's alone. The node's
                // own dictionary is every page's beneath it and is left as it is (`doc/adr/8381`).
                let location = location_of(document, &pages, opened.page);
                let holder = match (&location, &value) {
                    (Some(Location::Object(resources)), _) => CopyHolder::Object(*resources),
                    (Some(Location::InPage(page, dict)), Object::Reference(shared)) => {
                        CopyHolder::InPage {
                            page: *page,
                            dict,
                            shared: *shared,
                        }
                    }
                    (Some(Location::Inherited(dict)), Object::Reference(shared)) => {
                        let page = written_on_page(&pages, opened.page, dict, inherited_copies)
                            .ok_or(Because::NotBuiltYet(PAGES_DIFFER))?;
                        CopyHolder::InPage {
                            page,
                            dict,
                            shared: *shared,
                        }
                    }
                    _ => return Err(Because::NotBuiltYet(PAGES_DIFFER)),
                };
                found.copy_for_page(
                    document,
                    spare,
                    opened,
                    object,
                    &holder,
                    &stated_by_streams,
                )?;
            }
            Some(_) => {}
            None => {
                given.insert(object, value.clone());
                found.file(object, Edit::Assign(value));
            }
        }
    }
    if !glyphs.is_empty() {
        give_type3_fonts(document, &pages, survey, spare, &glyphs, &mut found)?;
    }
    Ok(found)
}

/// Which streams stating no `/Resources` [`assign`] is asked about.
#[derive(Debug, Clone, Copy)]
pub(super) struct AssignedStreams {
    /// Those that name a resource, which ISO 19005 section 6.2.2 asks an explicit dictionary of.
    pub(super) naming: bool,
    /// Forms that name none and that two of their pages colour differently ([`torn_forms`]).
    pub(super) torn: bool,
}

/// The forms that state no `/Resources`, name none, and are drawn on pages whose default colour
/// spaces differ.
///
/// ISO 32000-2 §8.6.5.6 finds `DefaultRGB` in the page's dictionary for such a form, so one form
/// is two colours, and a dictionary of its own could state one of them. It is written once for
/// each page's dictionary, as a form naming a resource two pages bind differently is (ADR 2523,
/// ADR 10509). Only a form every page reaches through its own `XObject` table, in a dictionary
/// that is the page's, is taken: that table is what is made to name the copy.
fn torn_forms(document: &Document, pages: &EveryPage<'_>, survey: &Survey) -> BTreeSet<ObjectId> {
    let mut first: BTreeMap<ObjectId, Dictionary> = BTreeMap::new();
    let mut torn = BTreeSet::new();
    let mut unreachable = BTreeSet::new();
    let mut held: BTreeMap<usize, Option<Dictionary>> = BTreeMap::new();
    for opened in survey.opened_streams() {
        let Some(form) = opened.object else { continue };
        if opened.own_resources || opened.referenced || opened.what == GLYPH {
            continue;
        }
        let defaults = held.entry(opened.page).or_insert_with(|| {
            match location_of(document, pages, opened.page)? {
                Location::Object(_) | Location::InPage(..) => pages
                    .get(opened.page)
                    .map(|page| super::rewrite::defaults_of(document, page)),
                Location::Inherited(_) | Location::Shared(..) => None,
            }
        });
        let Some(defaults) = defaults.as_ref().filter(|_| opened.through_page_table) else {
            unreachable.insert(form);
            continue;
        };
        match first.get(&form) {
            Some(stated) if stated != defaults => {
                torn.insert(form);
            }
            Some(_) => {}
            None => {
                first.insert(form, defaults.clone());
            }
        }
    }
    torn.retain(|form| !unreachable.contains(form));
    torn
}

/// The page object of page `index`, where the plan writes on it the very dictionary it inherits.
///
/// ISO 32000-2 §7.7.3.4: "When the first Resources dictionary is found the search shall be
/// stopped and that Resources dictionary shall be used in its entirety", so a copy written on the
/// page is the dictionary the page's names resolve through, and an edit of the copy is an edit of
/// that page alone.
fn written_on_page(
    pages: &EveryPage<'_>,
    index: usize,
    inherited: &Dictionary,
    plan: Option<&PageResources>,
) -> Option<ObjectId> {
    let page = pages.get(index)?.id?;
    match plan?.at.get(&page)? {
        Object::Dictionary(written) if written == inherited => Some(page),
        _ => None,
    }
}

/// What the survey calls a Type 3 glyph procedure.
const GLYPH: &str = "a Type 3 glyph procedure";

/// What the survey calls a tiling pattern's cell.
const TILING_PATTERN: &str = "a tiling pattern";

/// Gives each Type 3 font stating no `/Resources` the dictionary its glyph procedures were read
/// against (`doc/adr/2746`).
///
/// ISO 32000-2 §9.6.4 (Table 110, `Resources`) reads such a font's glyph procedures against the
/// resources of the page that shows the font, and §7.8.3 ends the search there, so the reader drew
/// each glyph against its page's dictionary. Where every page showing the font states one
/// resources object, the font is given that object. Otherwise it is given one dictionary written
/// for it, the union of the pages' bindings, which reproduces each page only where no two pages
/// bind a name differently and no name a glyph looked up and missed on one page is defined by
/// another while that page showed the glyph; anything else is refused by name.
fn give_type3_fonts(
    document: &Document,
    pages: &EveryPage<'_>,
    survey: &Survey,
    spare: &mut Spare,
    glyphs: &BTreeMap<ObjectId, BTreeSet<usize>>,
    found: &mut ReaderResources,
) -> Result<(), Because> {
    // Each procedure's one font: a procedure two fonts share is read against whichever page
    // shows either, and the two fonts' dictionaries could not both be its.
    let mut owner: BTreeMap<ObjectId, ObjectId> = BTreeMap::new();
    let mut fonts: BTreeMap<ObjectId, BTreeSet<ObjectId>> = BTreeMap::new();
    for font in survey.fonts() {
        let Some(id) = font.id else { continue };
        if !is_type3_without_resources(document, &font.dict) {
            continue;
        }
        let procedures = document.get_key(&font.dict, "CharProcs");
        let Some(procedures) = procedures.as_dict() else {
            continue;
        };
        for (_, procedure) in procedures.iter() {
            let Some(procedure) = procedure.as_reference() else {
                continue;
            };
            if !glyphs.contains_key(&procedure) {
                continue;
            }
            if owner.insert(procedure, id).is_some_and(|other| other != id) {
                return Err(Because::NotBuiltYet(GLYPH_PROCEDURE));
            }
            fonts.entry(id).or_default().insert(procedure);
        }
    }
    if glyphs
        .keys()
        .any(|procedure| !owner.contains_key(procedure))
    {
        return Err(Because::NotBuiltYet(GLYPH_PROCEDURE));
    }
    for (font, procedures) in &fonts {
        let shown_on: BTreeSet<usize> = procedures
            .iter()
            .filter_map(|procedure| glyphs.get(procedure))
            .flatten()
            .copied()
            .collect();
        let mut locations = Vec::new();
        for page in &shown_on {
            locations.push(
                location_of(document, pages, *page)
                    .ok_or(Because::NotBuiltYet(INHERITED_DIRECT))?,
            );
        }
        let one_object = match locations.first() {
            Some(Location::Object(first)) => locations
                .iter()
                .all(|location| matches!(location, Location::Object(id) if id == first))
                .then_some(*first),
            _ => None,
        };
        let resources = if let Some(object) = one_object {
            found.file(*font, Edit::Assign(Object::Reference(object)));
            GlyphResources::Object(object)
        } else {
            let union = union_of(document, &locations)?;
            reproduces_each_page(document, survey, *font, procedures, &union)?;
            let id = spare
                .take(document)
                .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
            found.written.push((id, Object::Dictionary(union.clone())));
            found.file(*font, Edit::Assign(Object::Reference(id)));
            GlyphResources::Written(id, union)
        };
        for procedure in procedures {
            found.glyph_resources.insert(*procedure, resources.clone());
        }
    }
    Ok(())
}

/// Whether a font is a Type 3 font stating no `/Resources` (ISO 32000-2 §9.6.4, Table 110).
fn is_type3_without_resources(document: &Document, font: &Dictionary) -> bool {
    document
        .get_key(font, "Subtype")
        .as_name()
        .is_some_and(|name| name.as_bytes() == b"Type3")
        && document.get_key(font, "Resources").as_dict().is_none()
}

/// The resource categories of ISO 32000-2 §7.8.3's Table 34 whose values are tables of names.
const CATEGORIES: [&str; 7] = [
    "ExtGState",
    "ColorSpace",
    "Pattern",
    "Shading",
    "XObject",
    "Font",
    "Properties",
];

/// One dictionary holding every page's bindings, each category's table written directly in it.
///
/// A name two pages bind to different objects has no one value, and is refused. A value is
/// compared as the file writes it: two references to one object are one binding.
fn union_of(document: &Document, locations: &[Location]) -> Result<Dictionary, Because> {
    let mut tables: BTreeMap<&str, Dictionary> = BTreeMap::new();
    let mut proc_set: Option<Object> = None;
    for location in locations {
        let dict = match location {
            Location::Object(id) | Location::Shared(id, _) => document
                .get(*id)
                .as_dict()
                .cloned()
                .ok_or(Because::NotBuiltYet(INHERITED_DIRECT))?,
            Location::InPage(_, dict) | Location::Inherited(dict) => dict.clone(),
        };
        for category in CATEGORIES {
            let table = document.get_key(&dict, category);
            if table.is_null() {
                continue;
            }
            let Some(table) = table.as_dict() else {
                return Err(Because::NotBuiltYet(GLYPH_PAGES_DIFFER));
            };
            let union = tables.entry(category).or_default();
            for (name, value) in table.iter() {
                if document.resolve(value).is_null() {
                    continue;
                }
                match union.get_by_name(name) {
                    Some(earlier) if earlier != value => {
                        return Err(Because::NotBuiltYet(GLYPH_PAGES_DIFFER));
                    }
                    Some(_) => {}
                    None => {
                        union.insert(name.clone(), value.clone());
                    }
                }
            }
        }
        // §14.2's procedure sets are obsolete and read by no PDF processor; the first page's is
        // kept so the dictionary says what the producer wrote for it.
        if proc_set.is_none() {
            proc_set = dict.get("ProcSet").cloned();
        }
    }
    let mut union = Dictionary::new();
    for (category, table) in tables {
        union.insert(
            Name::new(category.as_bytes().to_vec()),
            Object::Dictionary(table),
        );
    }
    if let Some(proc_set) = proc_set {
        union.insert(Name::new(&b"ProcSet"[..]), proc_set);
    }
    Ok(union)
}

/// Whether the union draws on each page what the reader drew there.
///
/// A glyph procedure looked a name up on a page and found it missing, so the reader drew nothing
/// for it there. Where the union defines the name, the same procedure would draw it on that page,
/// unless that page never showed the glyph: the survey walks every procedure of a font it shows,
/// and the reader runs only the ones its codes select (§9.6.4).
fn reproduces_each_page(
    document: &Document,
    survey: &Survey,
    font: ObjectId,
    procedures: &BTreeSet<ObjectId>,
    union: &Dictionary,
) -> Result<(), Because> {
    for miss in survey.missing_in_streams() {
        let Some(procedure) = miss.object.filter(|object| procedures.contains(object)) else {
            continue;
        };
        if miss.own_resources || !defines(document, union, miss.category, &miss.name) {
            continue;
        }
        match survey.type3_glyphs_shown(miss.page, font) {
            None => {}
            Some(GlyphsShown::These(shown)) if !shown.contains(&procedure) => {}
            Some(_) => return Err(Because::NotBuiltYet(GLYPH_PAGES_DIFFER)),
        }
    }
    Ok(())
}

/// Whether a dictionary written with direct category tables defines a name in a category.
fn defines(document: &Document, dict: &Dictionary, category: &str, name: &[u8]) -> bool {
    dict.get(category)
        .and_then(Object::as_dict)
        .and_then(|table| table.get_by_name(&Name::new(name.to_vec())))
        .is_some_and(|value| !document.resolve(value).is_null())
}

/// The shared empty objects a run has written so far.
#[derive(Default)]
struct Empties {
    /// The form that stands for a name in `XObject`.
    form: Option<ObjectId>,
    /// The font that stands for a name in `Font`.
    font: Option<ObjectId>,
    /// The membership dictionary that stands for a name in `Properties`.
    membership: Option<ObjectId>,
    /// The tiling pattern that stands for a name in `Pattern`.
    pattern: Option<ObjectId>,
    /// The shading that stands for a name in `Shading`.
    shading: Option<ObjectId>,
    /// The font written for each of §9.6.2.2's fourteen a content stream named and nothing defined.
    /// At most fourteen entries, however many streams name them.
    standards: BTreeMap<Vec<u8>, ObjectId>,
}

impl Empties {
    /// The empty form, written on first use.
    fn form(
        &mut self,
        document: &Document,
        spare: &mut Spare,
        written: &mut Vec<(ObjectId, Object)>,
    ) -> Result<ObjectId, Because> {
        if let Some(id) = self.form {
            return Ok(id);
        }
        let id = spare
            .take(document)
            .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
        written.push((id, empty_form()));
        self.form = Some(id);
        Ok(id)
    }

    /// The empty membership dictionary, written on first use.
    fn membership(
        &mut self,
        document: &Document,
        spare: &mut Spare,
        written: &mut Vec<(ObjectId, Object)>,
    ) -> Result<ObjectId, Because> {
        if let Some(id) = self.membership {
            return Ok(id);
        }
        let id = spare
            .take(document)
            .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
        written.push((id, empty_membership()));
        self.membership = Some(id);
        Ok(id)
    }

    /// The tiling pattern whose cell marks nothing, written on first use.
    fn pattern(
        &mut self,
        document: &Document,
        spare: &mut Spare,
        written: &mut Vec<(ObjectId, Object)>,
    ) -> Result<ObjectId, Because> {
        if let Some(id) = self.pattern {
            return Ok(id);
        }
        let id = spare
            .take(document)
            .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
        written.push((id, empty_pattern()));
        self.pattern = Some(id);
        Ok(id)
    }

    /// The mesh shading of no triangles, written on first use.
    fn shading(
        &mut self,
        document: &Document,
        spare: &mut Spare,
        written: &mut Vec<(ObjectId, Object)>,
    ) -> Result<ObjectId, Because> {
        if let Some(id) = self.shading {
            return Ok(id);
        }
        let id = spare
            .take(document)
            .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
        written.push((id, empty_shading()));
        self.shading = Some(id);
        Ok(id)
    }

    /// The font written for a standard name, an object of its own written on first use and
    /// referenced from every place that names it (ISO 32000-2 §7.3.10: a direct and an indirect
    /// value are one value).
    ///
    /// An object rather than a dictionary written where the name is defined, so that the
    /// embedding of its face is made once for the name and every definition names the one font.
    fn standard(
        &mut self,
        document: &Document,
        spare: &mut Spare,
        name: &[u8],
        written: &mut Vec<(ObjectId, Object)>,
    ) -> Result<ObjectId, Because> {
        if let Some(id) = self.standards.get(name) {
            return Ok(*id);
        }
        let definition =
            standard_font_definition(name).ok_or(Because::NotBuiltYet(NO_EMPTY_RESOURCE))?;
        let id = spare
            .take(document)
            .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
        written.push((id, Object::Dictionary(definition)));
        self.standards.insert(name.to_vec(), id);
        Ok(id)
    }

    /// The empty font and its one glyph procedure, written on first use.
    fn font(
        &mut self,
        document: &Document,
        spare: &mut Spare,
        written: &mut Vec<(ObjectId, Object)>,
    ) -> Result<ObjectId, Because> {
        if let Some(id) = self.font {
            return Ok(id);
        }
        let procedure = spare
            .take(document)
            .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
        let id = spare
            .take(document)
            .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
        written.push((procedure, empty_glyph_procedure()));
        written.push((id, empty_font(procedure)));
        self.font = Some(id);
        Ok(id)
    }
}

/// The empty value of a category, for the ones that have one, and the `DeviceGray` a colour space
/// name is drawn in.
///
/// ISO 32000-2 §8.4.5 Table 57 lists every entry of a graphics state parameter dictionary as
/// optional, so an empty one sets no parameter, which is what a `gs` naming nothing set. A form
/// `XObject` is clipped to its `/BBox` (§8.10.2, Table 93), so one whose box has no area marks
/// nothing wherever it is invoked. A Type 3 font (§9.6.4) whose one glyph procedure paints
/// nothing and states a width of zero draws nothing and, with the character and word spacing
/// zero, moves nothing (see [`FONT_MOVES`] for where it would). A tiling pattern whose cell
/// paints nothing and a mesh shading of no triangles are [`empty_pattern`] and [`empty_shading`].
fn empty_resource(
    document: &Document,
    category: &'static str,
    name: &[u8],
    spare: &mut Spare,
    empties: &mut Empties,
    written: &mut Vec<(ObjectId, Object)>,
) -> Result<Object, Because> {
    match category {
        "ExtGState" => Ok(Object::Dictionary(Dictionary::new())),
        "XObject" => Ok(Object::Reference(empties.form(document, spare, written)?)),
        // One of §9.6.2.2's fourteen is drawn by this reader from its own faces without a
        // resource, so what it drew is a font of that name and not an empty one.
        "Font" if is_standard(name) => Ok(Object::Reference(
            empties.standard(document, spare, name, written)?,
        )),
        "Font" => Ok(Object::Reference(empties.font(document, spare, written)?)),
        // A `BDC` or `DP` naming a property list nothing defines: the reader read no list, so
        // the section was optional content of no group and stayed visible, and it carried no
        // `/MCID`, `/ActualText` or `/Lang` (`doc/adr/2684`).
        "Properties" => Ok(Object::Reference(
            empties.membership(document, spare, written)?,
        )),
        // A `cs` or `CS` naming nothing: the reader selects `DeviceGray` and its initial colour
        // in its place, and reads the `sc` operands after it in that space. ISO 32000-2 §8.6.3
        // lets the subdictionary's value be a family name (ADR 8733).
        "ColorSpace" => Ok(Object::Name(Name::new(&b"DeviceGray"[..]))),
        // A `scn` or `SCN` naming nothing in a `Pattern` space: the reader leaves the paint at
        // §8.6.8's initial value for that space, "a pattern object that causes nothing to be
        // painted", and a tiling pattern whose cell marks nothing is such an object (ADR 8773).
        "Pattern" => Ok(Object::Reference(
            empties.pattern(document, spare, written)?,
        )),
        // An `sh` naming nothing: the reader paints nothing, and a mesh of no triangles covers
        // no point of the clip it is painted in (ADR 8773).
        "Shading" => Ok(Object::Reference(
            empties.shading(document, spare, written)?,
        )),
        _ => Err(Because::NotBuiltYet(NO_EMPTY_RESOURCE)),
    }
}

/// Whether `name` is one of ISO 32000-2 §9.6.2.2's fourteen, which the reader draws unaided.
fn is_standard(name: &[u8]) -> bool {
    std::str::from_utf8(name).is_ok_and(pdf_font::standard::is_standard_name)
}

/// The glyph name every code of the empty font selects.
const EMPTY_GLYPH: &[u8] = b"empty";

/// The one glyph procedure of the empty font: width zero, nothing painted.
///
/// ISO 32000-2 §9.6.4's Table 111 permits `d0` only as the first operator of a glyph description,
/// and its width has to agree with the font's `/Widths`; `0 0 d0` names zero on both axes.
fn empty_glyph_procedure() -> Object {
    let data = b"0 0 d0\n".to_vec();
    let mut dict = Dictionary::new();
    dict.insert(Name::new(&b"Length"[..]), Object::Integer(7));
    Object::Stream(std::sync::Arc::new(Stream {
        dict,
        data: data.into(),
        decryption_failed: false,
    }))
}

/// A Type 3 font whose every code selects [`empty_glyph_procedure`] at width zero.
///
/// ISO 32000-2 §9.6.4's Table 110 asks a Type 3 font for `/FontBBox`, `/FontMatrix`,
/// `/CharProcs`, `/Encoding`, `/FirstChar`, `/LastChar` and `/Widths`; all 256 codes are given a
/// width so that none depends on a default.
fn empty_font(procedure: ObjectId) -> Object {
    let name = |text: &[u8]| Name::new(text);
    let mut dict = Dictionary::new();
    dict.insert(name(b"Type"), Object::Name(name(b"Font")));
    dict.insert(name(b"Subtype"), Object::Name(name(b"Type3")));
    dict.insert(
        name(b"FontBBox"),
        Object::Array(vec![Object::Integer(0); 4].into()),
    );
    dict.insert(
        name(b"FontMatrix"),
        Object::Array(
            vec![
                Object::Real(0.001),
                Object::Integer(0),
                Object::Integer(0),
                Object::Real(0.001),
                Object::Integer(0),
                Object::Integer(0),
            ]
            .into(),
        ),
    );
    let mut procedures = Dictionary::new();
    procedures.insert(name(EMPTY_GLYPH), Object::Reference(procedure));
    dict.insert(name(b"CharProcs"), Object::Dictionary(procedures));
    let mut encoding = Dictionary::new();
    encoding.insert(name(b"Type"), Object::Name(name(b"Encoding")));
    let mut differences = vec![Object::Integer(0)];
    differences.extend(std::iter::repeat_n(Object::Name(name(EMPTY_GLYPH)), 256));
    encoding.insert(name(b"Differences"), Object::Array(differences.into()));
    dict.insert(name(b"Encoding"), Object::Dictionary(encoding));
    dict.insert(name(b"FirstChar"), Object::Integer(0));
    dict.insert(name(b"LastChar"), Object::Integer(255));
    dict.insert(
        name(b"Widths"),
        Object::Array(vec![Object::Integer(0); 256].into()),
    );
    Object::Dictionary(dict)
}

/// An optional content membership dictionary that names no group, so hides nothing.
///
/// ISO 32000-2 §8.11.3.2 requires the property list of an `OC` section to be an optional content
/// group or a membership dictionary, and a group would be listed in `/OCProperties` and shown to
/// the reader as a layer the producer never made. §8.11.2.2's Table 97 makes `/Type` a membership
/// dictionary's only required entry, and says of `/OCGs`:
///
/// > If this entry is not present, is an empty array, or contains references only to null or
/// > deleted objects, the P entry shall have no effect on the visibility of any content.
///
/// So the section stays visible, as the reader drew it. Under any other tag §8.11.3.2 makes the
/// list no optional content, and a list whose only entry is `/Type` carries none of §14.9's
/// entries or an `/MCID`, which is what the reader read from a list it could not find.
fn empty_membership() -> Object {
    let mut dict = Dictionary::new();
    dict.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"OCMD"[..])),
    );
    Object::Dictionary(dict)
}

/// A form `XObject` that marks nothing.
fn empty_form() -> Object {
    let mut dict = Dictionary::new();
    dict.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"XObject"[..])),
    );
    dict.insert(
        Name::new(&b"Subtype"[..]),
        Object::Name(Name::new(&b"Form"[..])),
    );
    dict.insert(
        Name::new(&b"BBox"[..]),
        Object::Array(vec![Object::Integer(0); 4].into()),
    );
    dict.insert(
        Name::new(&b"Resources"[..]),
        Object::Dictionary(Dictionary::new()),
    );
    dict.insert(Name::new(&b"Length"[..]), Object::Integer(0));
    Object::Stream(std::sync::Arc::new(Stream {
        dict,
        data: Vec::new().into(),
        decryption_failed: false,
    }))
}

/// A tiling pattern whose cell marks nothing: §8.6.8's "pattern object that causes nothing to be
/// painted".
///
/// ISO 32000-2 §8.7.3.1 Table 74 requires `/PaintType`, `/TilingType`, `/BBox`, `/XStep`,
/// `/YStep` and `/Resources`; the box has an area and the steps are not zero, because this reader
/// refuses a pattern stating no nonzero step (ADR 3451) and paints a pixel for a box of no area
/// (§10.7.4). A coloured cell (`/PaintType 1`) takes no colour from the `scn` that selects it, and
/// an empty content stream marks nothing in any cell.
fn empty_pattern() -> Object {
    let mut dict = Dictionary::new();
    for (key, value) in [
        ("Type", Object::Name(Name::new(&b"Pattern"[..]))),
        ("PatternType", Object::Integer(1)),
        ("PaintType", Object::Integer(1)),
        ("TilingType", Object::Integer(1)),
        (
            "BBox",
            Object::Array(
                vec![
                    Object::Integer(0),
                    Object::Integer(0),
                    Object::Integer(1),
                    Object::Integer(1),
                ]
                .into(),
            ),
        ),
        ("XStep", Object::Integer(1)),
        ("YStep", Object::Integer(1)),
        ("Resources", Object::Dictionary(Dictionary::new())),
        ("Length", Object::Integer(0)),
    ] {
        dict.insert(Name::new(key.as_bytes()), value);
    }
    Object::Stream(std::sync::Arc::new(Stream {
        dict,
        data: Vec::new().into(),
        decryption_failed: false,
    }))
}

/// A free-form triangle mesh shading (ISO 32000-2 §8.7.4.5.5, type 4) whose stream holds no
/// vertex, so it forms no triangle and paints no point.
///
/// Its space is a `CalGray` (§8.6.5.2) rather than `DeviceGray`, because ISO 19005-2 section
/// 6.2.4.3 admits a device space only under an output intent or a default space, which a document
/// painting no device colour would otherwise not be given; no colour of it is ever painted.
/// `/Decode` gives the two coordinates' ranges and the one component's (Table 84).
fn empty_shading() -> Object {
    let mut gray = Dictionary::new();
    gray.insert(
        Name::new(&b"WhitePoint"[..]),
        Object::Array(
            vec![
                Object::Real(0.9505),
                Object::Integer(1),
                Object::Real(1.089),
            ]
            .into(),
        ),
    );
    let mut dict = Dictionary::new();
    for (key, value) in [
        ("ShadingType", Object::Integer(4)),
        (
            "ColorSpace",
            Object::Array(
                vec![
                    Object::Name(Name::new(&b"CalGray"[..])),
                    Object::Dictionary(gray),
                ]
                .into(),
            ),
        ),
        ("BitsPerCoordinate", Object::Integer(8)),
        ("BitsPerComponent", Object::Integer(8)),
        ("BitsPerFlag", Object::Integer(8)),
        (
            "Decode",
            Object::Array(
                vec![
                    Object::Integer(0),
                    Object::Integer(1),
                    Object::Integer(0),
                    Object::Integer(1),
                    Object::Integer(0),
                    Object::Integer(1),
                ]
                .into(),
            ),
        ),
        ("Length", Object::Integer(0)),
    ] {
        dict.insert(Name::new(key.as_bytes()), value);
    }
    Object::Stream(std::sync::Arc::new(Stream {
        dict,
        data: Vec::new().into(),
        decryption_failed: false,
    }))
}

/// Every name a content stream used that its resources did not define, defined as an empty
/// resource of its category.
///
/// ISO 19005-4 section 6.2.2 (and part 2's by `TechNote 0010` A002) asks the dictionary to define
/// every name; the reader drew nothing for the name, and an empty resource draws the same
/// (`doc/adr/2500`).
pub(super) fn supply(
    document: &Document,
    survey: &Survey,
    spare: &mut Spare,
    assigned: Option<&ReaderResources>,
) -> Result<ReaderResources, Because> {
    if survey.stopped_short() {
        return Err(Because::NotBuiltYet(SURVEY_STOPPED));
    }
    let pages = EveryPage::of(document);
    let mut found = ReaderResources::default();
    let mut empties = Empties::default();
    let shared = assigned.map(|assigned| &assigned.shared_by_page);
    let moving: BTreeSet<(usize, &[u8], Option<ObjectId>)> = survey
        .moving_shows()
        .iter()
        .map(|show| (show.page, show.name.as_slice(), show.object))
        .collect();
    // Where each (page, stream, category) is defined, worked out once: the survey holds at most
    // `MAX_OBSERVATIONS` misses, and a dictionary read and copied for each would make a stream
    // naming many of them quadratic in its size.
    let mut targets: BTreeMap<Holder, (ObjectId, Place)> = BTreeMap::new();
    for miss in survey.missing_in_streams() {
        if miss.category == "Font"
            && !is_standard(&miss.name)
            && moving.contains(&(miss.page, miss.name.as_slice(), miss.object))
        {
            return Err(Because::NotBuiltYet(FONT_MOVES));
        }
        // A glyph procedure's name goes into the dictionary `assign` gave its font, and a name
        // that dictionary defines is not missing once it is the font's (`doc/adr/2746`).
        let glyph_target = if miss.what == GLYPH {
            let given = miss
                .object
                .and_then(|object| assigned?.glyph_resources.get(&object))
                .ok_or(Because::NotBuiltYet(GLYPH_PROCEDURE))?;
            match given {
                GlyphResources::Written(_, dict)
                    if defines(document, dict, miss.category, &miss.name) =>
                {
                    continue;
                }
                GlyphResources::Written(id, _) => Some((*id, Place::Itself)),
                GlyphResources::Object(id) => {
                    Some(page_in(document, &Location::Object(*id), miss.category)?)
                }
            }
        } else {
            None
        };
        if miss.category == "ColorSpace"
            && read_against(document, &pages, miss, assigned)
                .is_some_and(|dict| states_default_gray(document, &dict))
        {
            return Err(Because::NotBuiltYet(DEFAULT_GRAY_IN_FORCE));
        }
        if matches!(miss.category, "ColorSpace" | "Pattern" | "Shading") {
            found.defined_as_drawn = true;
        }
        let value = empty_resource(
            document,
            miss.category,
            &miss.name,
            spare,
            &mut empties,
            &mut found.written,
        )?;
        if let Some((holder, place)) = glyph_target {
            let addition = Addition {
                category: miss.category,
                name: miss.name.clone(),
                value,
            };
            found.file(holder, Edit::Define(place, addition));
            continue;
        }
        // A cell that stated no resources was read against nothing, and `assign` gives it the
        // empty dictionary it was read against; the name goes into that dictionary, never into
        // the page's, where it would replace what the page's own content draws.
        if miss.what == TILING_PATTERN && !miss.own_resources {
            let holder = miss.object.ok_or(Because::NotBuiltYet(UNFOLLOWED_STREAM))?;
            found.file(holder, Edit::Assign(Object::Dictionary(Dictionary::new())));
            let addition = Addition {
                category: miss.category,
                name: miss.name.clone(),
                value,
            };
            found.file(holder, Edit::Define(Place::OwnResources, addition));
            continue;
        }
        let key = (miss.page, miss.object, miss.own_resources, miss.category);
        let (holder, place) = if let Some(target) = targets.get(&key) {
            target.clone()
        } else {
            let target = target_of(document, &pages, miss, shared, &mut found)?;
            targets.insert(key, target.clone());
            target
        };
        let addition = Addition {
            category: miss.category,
            name: miss.name.clone(),
            value,
        };
        found.file(holder, Edit::Define(place, addition));
    }
    found.standard_fonts = empties.standards;
    Ok(found)
}

/// The resource dictionary the stream that missed `miss` was read against, as the source states
/// it; `None` where no dictionary can be found, which [`target_of`] refuses on its own account.
fn read_against(
    document: &Document,
    pages: &EveryPage<'_>,
    miss: &MissingInStream,
    assigned: Option<&ReaderResources>,
) -> Option<Dictionary> {
    if miss.what == GLYPH {
        return match assigned?.glyph_resources.get(&miss.object?)? {
            GlyphResources::Written(_, dict) => Some(dict.clone()),
            GlyphResources::Object(id) => document.get(*id).as_dict().cloned(),
        };
    }
    if miss.what == TILING_PATTERN && !miss.own_resources {
        return Some(Dictionary::new());
    }
    let location = if miss.own_resources {
        own_location(document, pages, miss.object, miss.page).ok()?
    } else {
        location_of(document, pages, miss.page)?
    };
    match location {
        Location::Object(id) => document.get(id).as_dict().cloned(),
        Location::InPage(_, dict) | Location::Inherited(dict) | Location::Shared(_, dict) => {
            Some(dict)
        }
    }
}

/// Whether `resources` states a `/DefaultGray`, which ISO 32000-2 §8.6.5.6 puts in place of a
/// `DeviceGray` selected under it, and which the reader's `DeviceGray` for a name nothing defines
/// does not go through.
fn states_default_gray(document: &Document, resources: &Dictionary) -> bool {
    document
        .get_key(resources, "ColorSpace")
        .as_dict()
        .and_then(|table| table.get("DefaultGray"))
        .is_some_and(|value| !document.resolve(value).is_null())
}

/// Which page, stream, whether its own resources, and category a definition is made for.
type Holder = (usize, Option<ObjectId>, bool, &'static str);

/// The object a miss's definition is filed against, and where inside it the name goes.
///
/// A page given a copy of an inherited dictionary is filed an [`Edit::Assign`] on the way.
fn target_of(
    document: &Document,
    pages: &EveryPage<'_>,
    miss: &MissingInStream,
    shared: Option<&BTreeMap<usize, ObjectId>>,
    found: &mut ReaderResources,
) -> Result<(ObjectId, Place), Because> {
    let page_content = miss.object.is_none() && miss.what == PAGE_CONTENT;
    if miss.object.is_none() && !page_content {
        return Err(Because::NotBuiltYet(UNFOLLOWED_STREAM));
    }
    let location = if miss.own_resources {
        own_location(document, pages, miss.object, miss.page)?
    } else {
        let location = location_of(document, pages, miss.page)
            .ok_or(Because::NotBuiltYet(INHERITED_DIRECT))?;
        match (location, miss.object) {
            (Location::Object(id), _) => Location::Object(id),
            // The stream is given the object `assign` wrote for the page's dictionary, and the
            // entry goes into that object.
            (Location::InPage(_, dict) | Location::Inherited(dict), Some(_)) => {
                let object = shared
                    .and_then(|shared| shared.get(&miss.page))
                    .ok_or(Because::NotBuiltYet(NO_SHARED_DICTIONARY))?;
                Location::Shared(*object, dict)
            }
            (Location::Shared(..), _) => return Err(Because::NotBuiltYet(INHERITED_DIRECT)),
            (location @ Location::InPage(..), None) => location,
            // The page states none and inherits a dictionary written in an ancestor, shared by
            // every page beneath it. The page is given its own copy (§7.7.3.4 puts that
            // dictionary in force for it already) and the entry goes into the copy.
            (Location::Inherited(dict), None) => {
                let page = pages
                    .get(miss.page)
                    .and_then(|page| page.id)
                    .ok_or(Because::NotBuiltYet(INHERITED_DIRECT))?;
                found.file(page, Edit::Assign(Object::Dictionary(dict.clone())));
                Location::InPage(page, dict)
            }
        }
    };
    page_in(document, &location, miss.category)
}

/// The holder and the dictionary a stream that states its own resources was read against.
fn own_location(
    document: &Document,
    pages: &EveryPage<'_>,
    object: Option<ObjectId>,
    page: usize,
) -> Result<Location, Because> {
    let (holder, dict) = if let Some(id) = object {
        let dict = match document.get(id) {
            Object::Stream(stream) => stream.dict.clone(),
            Object::Dictionary(dict) => dict,
            _ => return Err(Because::NotBuiltYet(UNFOLLOWED_STREAM)),
        };
        (id, dict)
    } else {
        let page = pages
            .get(page)
            .ok_or(Because::NotBuiltYet(UNFOLLOWED_STREAM))?;
        let id = page.id.ok_or(Because::NotBuiltYet(UNFOLLOWED_STREAM))?;
        (id, page.dict.clone())
    };
    match dict.get("Resources") {
        Some(Object::Reference(id)) => Ok(Location::Object(*id)),
        Some(Object::Dictionary(resources)) => Ok(Location::InPage(holder, resources.clone())),
        _ => Err(Because::NotBuiltYet(UNFOLLOWED_STREAM)),
    }
}

/// The object that holds a category's table of names, and the place in it.
fn page_in(
    document: &Document,
    location: &Location,
    category: &str,
) -> Result<(ObjectId, Place), Because> {
    match location {
        Location::Object(resources) => {
            let table = document
                .get(*resources)
                .as_dict()
                .and_then(|dict| dict.get(category).cloned());
            match table {
                Some(Object::Reference(table)) => {
                    require_dictionary(document, table)?;
                    Ok((table, Place::Table))
                }
                _ => Ok((*resources, Place::Itself)),
            }
        }
        Location::InPage(owner, dict) => match dict.get(category) {
            Some(Object::Reference(table)) => {
                require_dictionary(document, *table)?;
                Ok((*table, Place::Table))
            }
            _ => Ok((*owner, Place::OwnResources)),
        },
        Location::Shared(owner, dict) => match dict.get(category) {
            Some(Object::Reference(table)) => {
                require_dictionary(document, *table)?;
                Ok((*table, Place::Table))
            }
            _ => Ok((*owner, Place::Itself)),
        },
        Location::Inherited(_) => Err(Because::NotBuiltYet(INHERITED_DIRECT)),
    }
}

/// A table object has to be a dictionary for an entry to be added to it.
fn require_dictionary(document: &Document, id: ObjectId) -> Result<(), Because> {
    if document.get(id).as_dict().is_some() {
        Ok(())
    } else {
        Err(Because::NotBuiltYet(UNFOLLOWED_STREAM))
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use pdf_archive::survey::Survey;
    use pdf_syntax::{Document, Limits};

    use super::super::prepare::Spare;
    use crate::counted::{Work, during};

    /// `count` pages in one `/Kids` array, each drawing a form of its own that states no
    /// `/Resources` and names one of the page's.
    fn a_form_on_every_page(count: usize) -> Document {
        let page = |index: usize| index.saturating_mul(3).saturating_add(3);
        let kids = (0..count).fold(String::new(), |mut kids, index| {
            let _ = write!(kids, "{} 0 R ", page(index));
            kids
        });
        let stream = |dict: &str, data: &str| {
            format!(
                "<< {dict} /Length {} >>\nstream\n{data}\nendstream",
                data.len()
            )
        };
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            format!("<< /Type /Pages /Kids [{kids}] /Count {count} >>"),
        ];
        for index in 0..count {
            let at = page(index);
            objects.push(format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents {} 0 R \
                 /Resources << /XObject << /X0 {} 0 R >> /ExtGState << /G0 << /LW 1 >> >> >> >>",
                at.saturating_add(1),
                at.saturating_add(2)
            ));
            objects.push(stream("", "/X0 Do"));
            objects.push(stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 9 9]",
                "/G0 gs 0 0 9 9 re f",
            ));
        }
        let mut out = "%PDF-1.7\n".to_owned();
        let mut table = format!(
            "xref\n0 {}\n0000000000 65535 f \n",
            objects.len().saturating_add(1)
        );
        for (index, object) in objects.iter().enumerate() {
            let _ = writeln!(table, "{:010} 00000 n ", out.len());
            let _ = write!(out, "{} 0 obj\n{object}\nendobj\n", index.saturating_add(1));
        }
        let at = out.len();
        let _ = write!(
            out,
            "{table}trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n",
            objects.len().saturating_add(1)
        );
        Document::open_with_limits(out.into_bytes(), Limits::DEFAULT).expect("it opens")
    }

    /// ISO 32000-2 §7.7.3.2's flat `/Kids` array is walked past every earlier page to reach one, so
    /// the tree is read once for all the forms and not once a form.
    #[test]
    fn the_page_tree_is_walked_once_however_many_forms_need_their_pages_resources() {
        let document = a_form_on_every_page(200);
        let survey = Survey::of(&document);
        let mut spare = Spare { next: 1_000 };
        let (assigned, walked) = during(Work::TreeWalked, || {
            let asked = super::AssignedStreams {
                naming: true,
                torn: false,
            };
            super::assign(&document, &survey, &mut spare, None, asked)
        });
        assert_eq!(
            assigned
                .expect("each form is given its page's")
                .written
                .len(),
            200
        );
        assert_eq!(walked, 1);
    }
}
