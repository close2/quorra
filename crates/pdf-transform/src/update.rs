//! The document **edited in place**, by ISO 32000-2 §7.5.6's incremental update.
//!
//! # Why this is a different verb from `pages`, and not a flag on it
//!
//! `pages` and `merge` write a *new* file: every object renumbered, one page-tree node, the
//! document-level constructs reconciled. That is the right shape for a command line, whose
//! output is a path the caller named. It is the wrong shape for the one thing `CLAUDE.md`
//! permits to be done to the file a person already has open: its amended authoring exclusion
//! says that what a *user* does to a document already open — an annotation added, a field
//! filled — is not authoring, and that it is written back by §7.5.6's incremental update, the
//! new objects and a new cross-reference section appended, never a rewrite of what was there.
//!
//! RFC 0003's file-system faces write into the mounted document, so every one of their verbs is
//! that kind of writing and none of them may be a rewrite. §7.5.6 states the mechanism:
//!
//! > The contents of a PDF file can be updated incrementally without rewriting the entire file.
//! > When updating a PDF file incrementally, changes shall be appended to the end of the file,
//! > leaving its original contents intact.
//!
//! So this module edits **§7.7.3.2's page tree** and **§14.3.3's information dictionary** by
//! replacing the few objects that now read differently, and everything else in the file stays
//! where the producer put it, byte for byte. The output of every edit here is the whole file:
//! the source's own bytes and then the update.
//!
//! # The four edits, and what each rests on
//!
//! ## `DeletePage` — one leaf out of the tree
//!
//! §7.7.3.2's Table 30 is the whole definition of what has to change:
//!
//! > ( Required ) An array of indirect references to the immediate children of this node. The
//! > children shall only be page objects or other page tree nodes.
//!
//! > ( Required ) The number of leaf nodes (page objects) that are descendants of this node
//! > within the page tree.
//!
//! One `/Kids` entry goes, and every ancestor's `/Count` falls by one — that is all the tree
//! itself needs. The page object is then reached by nothing, and §7.5.6 says what an update
//! does with such an object:
//!
//! > Deleted objects shall be left unchanged in the PDF file, but shall be marked as deleted by
//! > means of their cross-reference entries.
//!
//! It is marked free, and everything *below* it — its content stream, its resources, its fonts —
//! is left in use, because nothing here can prove another page does not share it. **A deletion
//! therefore does not destroy bytes**, which RFC 0003 section 5.3 insists be said where a person
//! deletes: the page's content is still in the file under the append, unreferenced. Its
//! structure is not: the elements that held only its content leave the tree, and the parent tree
//! loses its entries, in the same update (`structure`, ADR 4602).
//!
//! Freeing the page object is also what makes every reference to it correct rather than
//! dangling. §7.3.10:
//!
//! > An indirect reference to an undefined object shall not be considered an error by a PDF
//! > processor; it shall be treated as a reference to the null object.
//!
//! and §12.3.2.2 makes a destination "an indirect reference to a page object", so an outline
//! item, an `/OpenAction` or a link pointing at the deleted page resolves to null — which is
//! what `pages --delete` produces in its rewritten file, by the same clause. Each such referrer
//! is counted by kind and said, a link whose Table 176 `/PA` kept the URI action it had before is
//! given that action back, and a field whose every widget was on the page is named
//! (`referrers`, ADR 7469).
//!
//! ## `InsertPages` — another document's pages carried in
//!
//! The incoming document's pages are copied into *this* document's numbering, appended as new
//! objects, and spliced into the `/Kids` array at the position the caller names. §7.7.3.3's
//! Table 31 is why each carried page's `/Parent` is rewritten and nothing else about it moves:
//!
//! > ( Required; shall be an indirect reference ) The page tree node that is the immediate
//! > parent of this page object
//!
//! and §7.7.3.4 is why the four inheritable attributes are flattened onto the carried page
//! rather than left to be inherited:
//!
//! > If such an attribute is omitted from a page object, its value shall be inherited from an
//! > ancestor node in the page tree.
//!
//! The ancestors it would inherit from are the *incoming* document's and are not coming with it,
//! so the value is written onto the page — the same flattening `merge::build_page` does, for the
//! same clause. The ancestors it *gains* are this document's, so where the incoming tree stated
//! nothing and this one states a value, the default the page had is written too
//! ([`pdf_model::page_tree_edit::state_defaults`], ADR 9693).
//!
//! **What an in-place insertion cannot carry, it refuses or names.** A rewrite reconciles the
//! document-level constructs because it is building a catalog; an update is not, so:
//!
//! - a page carrying a §12.7 widget annotation is **refused** by name, because §12.7.4.2 makes a
//!   field's fully qualified name its identity and a widget whose field did not come with it is
//!   a form this program would have invented;
//! - §14.7's structure tree comes with the pages where the two trees can be made one
//!   (`structure`, ADR 4601): the incoming elements join the holder's tree and each carried
//!   `/StructParents` moves past the holder's keys. Where they cannot — an identifier, a class or
//!   a role both state differently — `/StructParents` is stripped from each carried page and the
//!   loss is warned, because §14.7.5.4's key is an index into *this* document's parent tree and
//!   a carried page's key would name somebody else's elements — a wrong answer given silently,
//!   which is worse than a page that is untagged;
//! - a page the incoming tree does not list, which a link may still name, is **left out** with the
//!   tree it hangs from: the link is carried without its destination and the page it is on is named
//!   (ADR 10452). A go-to action's `/SD` is left out in the same way where the structure tree is not
//!   carried, and the action goes by its `/D`;
//! - an `/OCProperties`, an `/AcroForm`, an `/Outlines` or a `/Names` in the incoming document,
//!   and a `/StructTreeRoot` that was not carried, is warned about by name, because what those
//!   state about the carried pages is not coming with them (trap 5).
//!
//! §12.4.2's labels are positional:
//!
//! > the indices shall be fixed, running consecutively through the document starting from 0 for
//! > the first page, but the labels may be specified in any way that is appropriate for the
//! > particular document
//!
//! so any insertion or deletion moves every later index and no range of the source's tree
//! survives it. Where the document states one, it is rebuilt with one entry
//! per page of the new list, so a surviving page keeps the label it had; `merge` writes the same
//! shape for the same clause.
//!
//! ## `ReplacePage` — one leaf out, another document's pages in its place
//!
//! The two edits above, made to one node in one update: the carried block takes the victim's
//! entry in its parent's `/Kids`, every ancestor's `/Count` moves by the number of pages carried
//! less the one taken out, and the victim is freed exactly as a deletion frees it, with the same
//! warning that its bytes stay in the file. One update rather than a deletion and then an
//! insertion, because RFC 0003 section 5.2 (as A1532 amended it) makes an overwrite of an
//! existing page one verb, and §7.5.6 writes one verb as one appended section. Everything an
//! insertion refuses or names, this refuses or names for the same clause.
//!
//! ## `SetInformation` — §14.3.3's entries
//!
//! One object replaced, or one created and named by the update's own trailer (§7.5.5's Table 15
//! makes `/Info` a trailer entry). Table 349's nine keys and their types are what is accepted;
//! everything else the dictionary states is left exactly as the document states it, because this
//! edit is about the entries the table defines and a key it does not define is not this edit's
//! business.
//!
//! **And §14.3.2's packet says the same thing.** §14.3.1 deprecates every entry but the two dates
//! in a PDF 2.0 file, so there the others go into the packet alone — created, and named by a
//! rewritten catalog, where the document has none — and in an earlier file a packet the document
//! already holds is restated beside the dictionary, each entry under the property Table 349's
//! NOTE names (`TABLE_349`, ADR 1473).
//!
//! # Determinism
//!
//! The output is a function of the sources and the plan, RFC 0002 section 9's first layer:
//! nothing here reads a clock, and the object numbers a carry allocates are handed out in the
//! walk's own order.

use std::collections::BTreeMap;

use pdf_model::Pages;
use pdf_model::page_label::PageLabels;
use pdf_model::page_tree_edit::{
    Splice, SpliceError, ancestry, count_of, inheritance, kids_of, node_with, slot_of,
    splice_into_tree, state_defaults,
};
use pdf_model::pdfua::{self, Unshown};
use pdf_model::xmp;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::{Document, Version, text_string};

use crate::pattern::{Fill, Pattern};
use crate::{Origin, Output, Refusal, Report, Sinks, Warning};

mod referrers;
mod structure;

/// One document edited in place.
#[derive(Debug, Clone, PartialEq)]
pub struct UpdatePlan {
    /// Which source is being edited.
    pub source: usize,
    /// What the edit is.
    pub edit: Edit,
    /// How the one output is named.
    pub names: Pattern,
}

/// One in-place edit.
#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    /// Every page of another source inserted before `at`, counted from 1; one past the end
    /// appends.
    InsertPages {
        /// Which source the pages come from.
        from: usize,
        /// Where they go, counted from 1.
        at: usize,
    },
    /// The page at this position, counted from 1, taken out of §7.7.3.2's tree.
    DeletePage {
        /// Which page.
        page: usize,
    },
    /// The page at this position, counted from 1, taken out of §7.7.3.2's tree and every page of
    /// another source put where it was, as one update.
    ReplacePage {
        /// Which source the pages come from.
        from: usize,
        /// Which page they replace, counted from 1.
        page: usize,
    },
    /// §14.3.3's entries set to what these state.
    SetInformation {
        /// One per Table 349 key the caller states; `None` removes the entry.
        entries: Vec<InfoEntry>,
    },
    /// [`Edit::SetInformation`], with the language the person wrote the values in.
    ///
    /// The language is the person's, passed by whoever took the text from them — the command
    /// line's `--lang`, or a host that knows the language its text field was typed in — and
    /// nothing here guesses it: not from the document's own text, and not from this machine's
    /// locale, which says what the person reads menus in and nothing about what they typed
    /// (ADR 4603). It is written where the part reads the title's language: as the packet's
    /// alternative beside `x-default` (ISO 16684-1 section 8.2.2.4).
    SetInformationIn {
        /// One per Table 349 key the caller states; `None` removes the entry.
        entries: Vec<InfoEntry>,
        /// §14.9.2.2's language identifier: a BCP 47 language tag, such as `en-US`.
        language: String,
    },
}

/// One entry of §14.3.3's document information dictionary, as a caller states it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfoEntry {
    /// Table 349's key: `Title`, `Author`, `Subject`, `Keywords`, `Creator`, `Producer`,
    /// `CreationDate`, `ModDate` or `Trapped`.
    pub key: String,
    /// The value, or `None` for an entry the document shall no longer state.
    pub value: Option<String>,
}

/// Table 349's keys, in the table's own order.
///
/// The closed list this edit accepts: a key the table does not define is refused rather than
/// written, because §14.3.3 permits such a key and says nothing about what it would mean here,
/// and a file-system face that let a typo become an entry would be inventing metadata.
pub const INFORMATION_KEYS: [&str; 9] = [
    "Title",
    "Author",
    "Subject",
    "Keywords",
    "Creator",
    "Producer",
    "CreationDate",
    "ModDate",
    "Trapped",
];

/// Table 349's three names for `/Trapped`, which §14.3.3's row states are names and not
/// booleans: "This shall be the name True , not the boolean value true ."
const TRAPPED: [&str; 3] = ["True", "False", "Unknown"];

/// How deep one carried object's direct nesting of arrays and dictionaries is rewritten before
/// its tail is dropped.
///
/// The parser's own `max_depth` is 256 and counts nesting inside one object, so nothing it
/// admitted is deeper — `merge.rs`'s constant and its reason. A reference is not nesting: the
/// object it names is carried from the [`Carry`]'s queue at depth 0, so a chain of references
/// (article beads by `/N`, replies by `/IRT`, actions by `/Next`) is carried whole however long
/// it is, and the map of carried objects is what ends a cycle (review 2500's W13, ADR 8831).
const MAX_NESTING: usize = 257;

/// Runs the verb.
///
/// `sources` is the plan's source index for each opened document, in the order [`crate::apply`]
/// opened them.
pub(crate) fn run(
    plan: &UpdatePlan,
    sources: &[usize],
    documents: &[Document],
    sinks: &dyn Sinks,
    report: &mut Report,
) -> Result<(), Refusal> {
    let at = plan.source;
    let document = opened(plan.source, sources, documents)?;
    let (bytes, pages, detail, settlement) = match &plan.edit {
        Edit::DeletePage { page } => delete_page(document, at, *page, report)?,
        Edit::InsertPages { from, at: position } => {
            let incoming = opened(*from, sources, documents)?;
            insert_pages(document, incoming, at, *from, *position, report)?
        }
        Edit::ReplacePage { from, page } => {
            let incoming = opened(*from, sources, documents)?;
            replace_page(document, incoming, at, *from, *page, report)?
        }
        Edit::SetInformation { entries } => set_information(document, at, entries, None, report)?,
        Edit::SetInformationIn { entries, language } => {
            set_information(document, at, entries, Some(language), report)?
        }
    };

    let expanded = plan.names.expand(&Fill {
        ordinal: 1,
        count: 1,
        page: None,
        label: None,
        title: None,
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
        origin: Origin::Amended {
            source: at,
            pages,
            edit: detail,
        },
    });
    Ok(())
}

/// What a replaced page does that it cannot show keeps a PDF/UA claim where the trees could not
/// be made one ([`structure`]): the carried pages' marked content is outside the holder's tree
/// (2505-P06), and the replaced page's elements stay (2370-T06).
const REPLACED: [Unshown; 2] = [
    Unshown::PagesCarriedUntagged,
    Unshown::DeletedContentStillTagged,
];

/// The structure an edit carries in from `incoming` and takes out with `victim`, or `None`
/// where the trees cannot be made one; the reason is a warning wherever a tree was there to
/// carry.
fn graft(
    document: &Document,
    incoming: Option<(&Document, usize)>,
    victim: Option<ObjectId>,
    at: usize,
    report: &mut Report,
) -> Option<structure::Graft> {
    match structure::plan(document, incoming.map(|(incoming, _)| incoming), victim) {
        Ok(graft) => Some(graft),
        Err(why) => {
            let tree = |document: &Document| {
                document
                    .catalog()
                    .is_ok_and(|catalog| catalog.get("StructTreeRoot").is_some())
            };
            let (source, stated) = match incoming {
                Some((incoming, from)) => (from, tree(incoming)),
                None => (at, tree(document)),
            };
            if stated {
                report.warnings.push(Warning {
                    source,
                    page: None,
                    detail: format!("§14.7's structure tree is not carried by this update: {why}"),
                });
            }
            None
        }
    }
}

/// What an edit did that it cannot show keeps the holder's PDF/UA claim.
///
/// Where the structure was not carried that is `untagged`, the edit's own list. Where it was,
/// it is what a merge asks of the documents it joins (ADR 4357): an incoming document that does
/// not make the holder's claim brings content nothing says is tagged for that part, and one using
/// the generic heading beside one using numbered headings alone makes a document ISO 14289-1
/// section 7.4.4 forbids, in its words "All documents shall be either strongly or weakly
/// structured, but not both".
fn unshown(
    document: &Document,
    incoming: Option<&Document>,
    grafted: bool,
    untagged: &[Unshown],
) -> Vec<Unshown> {
    if !grafted {
        return untagged.to_vec();
    }
    let mut because = Vec::new();
    if let Some(incoming) = incoming {
        if pdfua::Claim::of(incoming) != pdfua::Claim::of(document) {
            because.push(Unshown::SourcesClaimDifferently);
        }
        if pdfua::Headings::mixed(&[pdfua::Headings::of(document), pdfua::Headings::of(incoming)]) {
            because.push(Unshown::HeadingsMixed);
        }
    }
    because
}

/// The update written with the claim settled, and the settlement, refused where it would not read
/// back ([`reads_back`]).
fn written(
    document: &Document,
    replacements: BTreeMap<ObjectId, Object>,
    because: Vec<Unshown>,
    freed: &[ObjectId],
    at: usize,
) -> Result<(Vec<u8>, pdfua::Settlement), Refusal> {
    let (bytes, settlement) = settled(document, replacements, because, freed, at)?;
    reads_back(document, &bytes)?;
    Ok((bytes, settlement))
}

/// Refuses an update whose written file no longer reaches the catalog its source reached.
///
/// §7.5.6's update keeps the source's bytes and chains its own section to the source's newest one
/// by `/Prev`, so every object the update does not replace is read through the sections the source
/// already had. Where those sections needed repair to read — an entry that does not parse, an
/// offset that is not its object's header — the source and the updated file can be read apart, and
/// a file whose `/Root` then names no dictionary is one no reader can enter (§7.7.2). Handing it
/// on would fail the person silently, so the update is refused by name instead (ADR 7661).
fn reads_back(document: &Document, bytes: &[u8]) -> Result<(), Refusal> {
    if document.catalog().is_err() {
        return Ok(());
    }
    // not a repair: the file this writer just wrote is opened only to ask whether it is enterable.
    let enterable = Document::open_with_limits(bytes.to_vec(), document.limits())
        .is_ok_and(|output| output.catalog().is_ok());
    if enterable {
        return Ok(());
    }
    Err(Refusal::Assembly(
        "the update chains (§7.5.6's /Prev) to cross-reference sections this file needed \
         repaired to read, and the file written through them reaches no catalog (§7.7.2); \
         nothing was written"
            .to_owned(),
    ))
}

/// The update written with the claim settled, and the settlement.
///
/// A claim the edit keeps is asked once more of the written file. For part 1, section 7.4.2's
/// numbered headings, read in the output's logical order, where the output is not strongly
/// structured ([`pdfua::numbered_sequence_met`], ADR 4577) — pages put before a chapter's `H1`,
/// or a page taken out of one, can leave a sequence that starts or descends where the clause
/// forbids, which only the joined order shows. For both parts, the tables' grids ([`table_cut`],
/// ADR 4681).
fn settled(
    document: &Document,
    replacements: BTreeMap<ObjectId, Object>,
    because: Vec<Unshown>,
    freed: &[ObjectId],
    at: usize,
) -> Result<(Vec<u8>, pdfua::Settlement), Refusal> {
    let write = |mut replacements: BTreeMap<ObjectId, Object>, because: &[Unshown]| {
        let settlement = pdfua::settle_update(document, because, &mut replacements);
        pdf_syntax::write::incremental_update_freeing(document, &replacements, freed)
            .map(|bytes| (bytes, settlement))
            .map_err(|error| Refusal::Update { at, error })
    };
    let (bytes, settlement) = write(replacements.clone(), &because)?;
    let pdfua::Settlement::Kept(claim) = &settlement else {
        return Ok((bytes, settlement));
    };
    let Some(part) = claim.part_number() else {
        return Ok((bytes, settlement));
    };
    // not a repair: a file this writer just wrote that does not open has nothing to ask.
    let Ok(output) = Document::open(bytes.clone()) else {
        return Ok((bytes, settlement));
    };
    let mut because = because;
    let asked = because.len();
    if part == 1
        && !pdfua::Headings::of(&output).generic
        && !pdfua::numbered_sequence_met(&pdfua::Headings::numbered_levels(&output))
    {
        because.push(Unshown::HeadingSequence);
    }
    if table_cut(document, &output, part) {
        because.push(Unshown::TableCut);
    }
    if because.len() == asked {
        return Ok((bytes, settlement));
    }
    write(replacements, &because)
}

/// Whether `output`'s tables breach their grid in a way `document`'s did not (ADR 4681).
///
/// A page taken out that held some of a table's rows leaves the rest, and a row span can then
/// reach a row that went, or a row that stays can lose a cell an earlier row's span gave it. The
/// structure walk takes out what a page drew and nothing else, so whether the rows left still lay
/// out as a table is asked of the written file, with [`pdfua::table_breaches`]'s reading. A breach
/// the source already had is the source's, and is not this edit's to answer for here.
fn table_cut(document: &Document, output: &Document, part: u32) -> bool {
    let before = pdfua::table_breaches(document, part);
    pdfua::table_breaches(output, part)
        .iter()
        .any(|breach| !before.contains(breach))
}

/// What one edit wrote: the file, its page count, the sentence naming the edit, and what became
/// of the document's PDF/UA claim.
type Amended = (Vec<u8>, usize, String, pdfua::Settlement);

/// The opened document a plan's source index names.
fn opened<'a>(
    source: usize,
    sources: &[usize],
    documents: &'a [Document],
) -> Result<&'a Document, Refusal> {
    sources
        .iter()
        .position(|at| *at == source)
        .and_then(|position| documents.get(position))
        .ok_or(Refusal::NoSuchSource {
            at: source,
            count: documents.len(),
        })
}

/// §7.5.5's `/Root`, which every update needs an object number for.
///
/// The object that holds the catalog, where the trailer's reference leads to it through others
/// ([`Document::place_of`], ADR 10362).
fn root_of(document: &Document, at: usize) -> Result<(ObjectId, Dictionary), Refusal> {
    let catalog = document
        .catalog()
        .map_err(|error| Refusal::Unopenable { at, error })?;
    let Some(Object::Reference(root_id)) = document.trailer().get("Root").cloned() else {
        return Err(Refusal::Update {
            at,
            error: pdf_syntax::write::UpdateError::NoRoot,
        });
    };
    Ok((document.place_of(root_id).0, catalog))
}

/// One page's object number, refused where the document has no such page or the page is not an
/// indirect object.
fn page_id(document: &Document, at: usize, page: usize) -> Result<ObjectId, Refusal> {
    let pages = Pages::new(document);
    let count = pages.len();
    let found = page
        .checked_sub(1)
        .filter(|index| *index < count)
        .and_then(|index| pages.get(index))
        .ok_or(Refusal::NoSuchPage { at, page, count })?;
    // A page with no object number is one `Pages` recovered by scanning, and §7.5.6 has nothing
    // to chain an update to in such a file; `Recovered` is the true reason.
    found.id.ok_or(Refusal::Update {
        at,
        error: pdf_syntax::write::UpdateError::Recovered,
    })
}

/// Refuses where the page an edit is about is not one the catalog's own tree reaches.
///
/// ISO 32000-2 §7.7.2's Table 29 makes the catalog's entry the tree a reader enters by:
///
/// > ( Required; shall be an indirect reference ) The page tree node that shall be the root of
/// > the document's page tree (see 7.7.3, "Page tree").
///
/// So a page whose `/Parent` chain does not pass through that object is a page the catalog does
/// not reach, and an update that edits its chain writes a perfectly correct `/Kids` into a tree
/// nobody enters. `pdf_model::Pages` reads such a file by scanning §7.7.3.2's own declarations
/// instead — a recovery that has no *positions* in it, only object numbers — so an insertion
/// "before page 1" lands after page 1, which is `issue9418.pdf`, and a splice into an orphan node
/// changes nothing at all, which is `issue21436.pdf` (ADR 0860). Both are trap 5: an input this
/// verb cannot honestly serve is refused by name rather than served wrongly.
fn the_catalog_reaches(
    document: &Document,
    catalog: &Dictionary,
    chain: &[ObjectId],
    page: usize,
) -> Result<(), Refusal> {
    let Some(root) = catalog.get("Pages").and_then(Object::as_reference) else {
        return Err(Refusal::Assembly(format!(
            "this document's catalog states no /Pages, and §7.7.2 makes it \"( Required; shall \
             be an indirect reference ) The page tree node that shall be the root of the \
             document's page tree\"; page {page} was found by scanning the file's own /Type \
             /Page declarations, and a scan has no positions for an update to insert at"
        )));
    };
    let place = |id: ObjectId| document.place_of(id).0;
    if chain.iter().any(|node| place(*node) == place(root)) {
        return Ok(());
    }
    Err(Refusal::Assembly(format!(
        "page {page} is not under object {}, which is the page tree root this document's catalog \
         states, so editing its /Parent chain would change a tree no reader enters",
        root.number
    )))
}

/// Refuses an in-place edit of the page list that would make §14.12's hierarchy false.
///
/// §14.12.2: "Each page object defined in the PDF file shall be included in the page range
/// defined by one and only one `DPart` dictionary." An update appends rather than rewrites, so the
/// document's own hierarchy stays — and a page carried in is then in no leaf's range, or inside
/// one without the `/DPart` key §14.12.3 requires of it; a page taken out that a leaf names as its
/// `/Start` or `/End` leaves that range naming nothing. Rebuilding the hierarchy is not built, so
/// both are refused by name (trap 5). Deleting a page from the middle of a range keeps every
/// range true, since a range is counted in the page tree's own order, and is allowed. ADR 1461.
fn the_document_parts_survive(
    document: &Document,
    catalog: &Dictionary,
    victim: Option<ObjectId>,
    page: usize,
) -> Result<(), Refusal> {
    if catalog.get("DPartRoot").is_none() {
        return Ok(());
    }
    let Some(victim) = victim else {
        return Err(Refusal::Assembly(format!(
            "this document states §14.12's /DPartRoot, and \"[e]ach page object defined in the \
             PDF file shall be included in the page range defined by one and only one DPart \
             dictionary\"; pages inserted at {page} would be in no leaf's range or in one without \
             the /DPart key §14.12.3 requires, and an update does not rebuild the hierarchy"
        )));
    };
    let leaf = document
        .value_of(victim)
        .as_dict()
        .map(|dict| document.get_key(dict, "DPart"));
    let names_it = leaf.as_ref().and_then(Object::as_dict).is_some_and(|leaf| {
        ["Start", "End"]
            .iter()
            .filter_map(|bound| leaf.get(bound).and_then(Object::as_reference))
            .any(|bound| document.same_object(bound, victim))
    });
    if names_it {
        return Err(Refusal::Assembly(format!(
            "page {page} is the /Start or /End of a §14.12 document part, so taking it out would \
             leave that part's range naming a page the document no longer holds, and an update \
             does not rebuild the hierarchy"
        )));
    }
    Ok(())
}

/// The nodes of the page tree rewritten without the entry at `at` of the nearest one's `/Kids`.
///
/// The nearest node loses the entry; every node above it loses one leaf. A node emptied by
/// the removal leaves *its* own parent too, because §7.7.3.2's `/Kids` is "an array of
/// indirect references to the immediate children of this node" and a node with no children
/// is not one of them; the root is the one node that may be left holding nothing, and this
/// verb refuses a document down to its last page before it can be.
fn take_out(
    document: &Document,
    chain: &[ObjectId],
    victim: ObjectId,
    at: usize,
    tree_root: Option<ObjectId>,
    replacements: &mut BTreeMap<ObjectId, Object>,
    freed: &mut Vec<ObjectId>,
) {
    let mut removing = Some(victim);
    for (height, node) in chain.iter().enumerate() {
        let mut kids = kids_of(document, *node);
        if let Some(gone) = removing {
            // By the object it leads to: a child's `/Parent` and its parent's `/Kids` may name one
            // node by two objects (§7.3.10, ADR 10398).
            let position = if height == 0 {
                Some(at)
            } else {
                kids.iter().position(|kid| {
                    kid.as_reference()
                        .is_some_and(|kid| document.same_object(kid, gone))
                })
            };
            if let Some(position) = position.filter(|position| *position < kids.len()) {
                let named = kids.remove(position).as_reference();
                // A page the tree lists elsewhere too is not the caller's to free, nor this one's.
                let goes = height > 0 || freed.contains(&gone);
                for id in named
                    .into_iter()
                    .chain([gone, document.place_of(gone).0])
                    .filter(|_| goes)
                {
                    if !freed.contains(&id) {
                        freed.push(id);
                    }
                }
            }
        }
        let leaves = count_of(document, *node).saturating_sub(1);
        let (place, _) = document.place_of(*node);
        if kids.is_empty() && Some(place) != tree_root {
            removing = Some(*node);
            continue;
        }
        replacements.insert(place, node_with(document, *node, kids, leaves));
        removing = None;
    }
}

/// One page taken out of §7.7.3.2's tree, as §7.5.6's update.
fn delete_page(
    document: &Document,
    at: usize,
    page: usize,
    report: &mut Report,
) -> Result<Amended, Refusal> {
    let (root_id, catalog) = root_of(document, at)?;
    let count = Pages::new(document).len();
    if count <= 1 {
        return Err(Refusal::Assembly(
            "this document has one page, and §7.7.3.2 makes /Kids \"an array of indirect \
             references to the immediate children\" of a node that has some"
                .to_owned(),
        ));
    }
    let victim = page_id(document, at, page)?;
    let chain = ancestry(document, victim);
    the_catalog_reaches(document, &catalog, &chain, page)?;
    the_document_parts_survive(document, &catalog, Some(victim), page)?;
    let slot = match chain.first() {
        Some(parent) => {
            slot_of(document, *parent, victim, page.saturating_sub(1)).map_err(unplaced(page))?
        }
        None => return Err(unparented(page, "take it out of")),
    };

    let tree_root = catalog
        .get("Pages")
        .and_then(Object::as_reference)
        .map(|root| document.place_of(root).0);

    let mut replacements: BTreeMap<ObjectId, Object> = BTreeMap::new();
    // A page the tree still lists elsewhere keeps its object, so its structure and everything that
    // names it stay true (ADR 9917).
    let graft = if slot.elsewhere {
        None
    } else {
        graft(document, None, Some(victim), at, report)
    };
    let grafted = slot.elsewhere || graft.is_some();
    // The carry carries nothing here: it is the numbering the rebuilt parent tree is given.
    let mut carry = Carry::new(document, document.next_object_number_searched());
    if let Some(graft) = graft {
        graft.write(
            document,
            &mut carry,
            page.saturating_sub(1),
            &mut replacements,
        )?;
    }
    let mut next = carry.finish(&mut replacements);
    let mut fresh = move || {
        let id = ObjectId {
            number: next,
            generation: 0,
        };
        next = next.saturating_add(1);
        id
    };
    let mut freed: Vec<ObjectId> = Vec::new();
    if !slot.elsewhere {
        freed.push(victim);
    }

    take_out(
        document,
        &chain,
        victim,
        slot.at,
        tree_root,
        &mut replacements,
        &mut freed,
    );
    if !chain
        .iter()
        .any(|node| replacements.contains_key(&document.place_of(*node).0))
    {
        return Err(Refusal::Assembly(format!(
            "taking page {page} out would leave §7.7.3.2's tree with no node holding a page"
        )));
    }

    let after = count.saturating_sub(1);
    let kept: Vec<Placed> = (0..count)
        .filter(|index| *index != page.saturating_sub(1))
        .map(Placed::Own)
        .collect();
    rebuild_labels(
        document,
        None,
        &catalog,
        root_id,
        &kept,
        &mut fresh,
        &mut replacements,
    );
    if slot.elsewhere {
        report.warnings.push(still_listed(at, page, victim));
    } else {
        answer_the_freed_page(document, victim, at, page, &mut replacements, report);
    }
    let because = unshown(
        document,
        None,
        grafted,
        &[Unshown::DeletedContentStillTagged],
    );
    let (bytes, settlement) = written(document, replacements, because, &freed, at)?;
    Ok((bytes, after, format!("page {page} deleted"), settlement))
}

/// Where one page of the edited list gets its §12.4.2 label from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Placed {
    /// A page this document already held, by its old zero-based index.
    Own(usize),
    /// A page carried in, by its zero-based index in the incoming document.
    Carried(usize),
}

/// §12.4.2's number tree rebuilt with one entry per page of the edited list.
///
/// > A document's labelling ranges shall be defined by the PageLabels entry in the document
/// > catalog dictionary
///
/// and the indices that tree is keyed by "shall be fixed, running consecutively through the
/// document starting from 0 for the first page", so a page taken out or put in moves every later
/// index and no range of the document's own tree survives the edit. One entry per page, each a
/// range of that page alone restating what its range stated of it — the same `/S` and `/P`, and
/// `/St` the value the page had — which is `merge`'s construction for the same clause
/// (`merge::label_entry`, ADR 8672), and keeps every surviving page called what it was called in
/// the producer's style rather than in this reader's bounded spelling of it.
///
/// A document that states no `/PageLabels` gets none: it labelled nothing before the edit and
/// labels nothing after it.
fn rebuild_labels(
    document: &Document,
    incoming: Option<&Document>,
    catalog: &Dictionary,
    root_id: ObjectId,
    order: &[Placed],
    fresh: &mut impl FnMut() -> ObjectId,
    replacements: &mut BTreeMap<ObjectId, Object>,
) {
    let Some(stated) = catalog.get("PageLabels") else {
        return;
    };
    let own = PageLabels::read(document);
    let theirs = incoming.map(PageLabels::read);
    let mut nums = Vec::with_capacity(order.len().saturating_mul(2));
    for (position, place) in order.iter().enumerate() {
        let stated = match place {
            Placed::Own(index) => own.entry(*index),
            Placed::Carried(index) => theirs.as_ref().and_then(|labels| labels.entry(*index)),
        };
        let entry = if let Some(stated) = stated {
            crate::merge::label_entry(&stated)
        } else {
            let mut entry = Dictionary::new();
            // A page out of a document that labelled it nothing. The clause says what such a
            // page's *index* is and nothing about what it is called, so this writes the decimal
            // number of the position it now holds — a documented choice, and the one that keeps
            // it out of a neighbouring range's numbering.
            entry.insert(Name::new(&b"S"[..]), Object::Name(Name::new(&b"D"[..])));
            entry.insert(
                Name::new(&b"St"[..]),
                Object::Integer(i64::try_from(position.saturating_add(1)).unwrap_or(1)),
            );
            entry
        };
        nums.push(Object::Integer(i64::try_from(position).unwrap_or(i64::MAX)));
        nums.push(Object::Dictionary(entry));
    }
    let mut tree = Dictionary::new();
    tree.insert(Name::new(&b"Nums"[..]), Object::Array(nums.into()));
    // Where the tree is its own object, that object now reads differently and nothing else
    // moves. Where the catalog holds it inline, the *catalog* is what now reads differently, and
    // the tree is given a number of its own so that the next edit finds a reference here rather
    // than repeating this.
    if let Some(id) = stated.as_reference() {
        replacements.insert(document.place_of(id).0, Object::Dictionary(tree));
    } else {
        let id = fresh();
        replacements.insert(id, Object::Dictionary(tree));
        let mut root = catalog.clone();
        root.insert(Name::new(&b"PageLabels"[..]), Object::Reference(id));
        replacements.insert(root_id, Object::Dictionary(root));
    }
}

/// §7.9.2.2's text string, in the encoding that carries the characters `value` holds.
fn text(value: &str) -> Object {
    Object::String(text_string::encode_text_string(value).into())
}

/// Another document's pages carried into this one, as §7.5.6's update.
fn insert_pages(
    document: &Document,
    incoming: &Document,
    at: usize,
    from: usize,
    position: usize,
    report: &mut Report,
) -> Result<Amended, Refusal> {
    let (root_id, catalog) = root_of(document, at)?;
    let here = Pages::new(document);
    let there = Pages::new(incoming);
    let count = here.len();
    let carried_count = there.len();
    if carried_count == 0 {
        return Err(Refusal::Assembly(format!(
            "source {from} has no pages to insert"
        )));
    }
    if position == 0 || position > count.saturating_add(1) {
        return Err(Refusal::Position {
            at,
            position,
            count,
        });
    }
    the_document_parts_survive(document, &catalog, None, position)?;

    // Which existing page the carried block sits beside, and on which side. Its `/Parent` is the
    // node the carried pages join, which is correct for any tree shape: Table 31 requires one
    // `/Parent` per page, and a page's siblings are exactly the node's `/Kids`.
    let (neighbour, before) = if position <= count {
        (position, true)
    } else {
        (count, false)
    };
    let anchor = page_id(document, at, neighbour)?;
    let chain = ancestry(document, anchor);
    let Some(parent) = chain.first().copied() else {
        return Err(Refusal::Assembly(format!(
            "page {neighbour} states no /Parent, and Table 31 makes it \"( Required; shall be an \
             indirect reference )\", so this update cannot say which node to put the pages in"
        )));
    };
    the_catalog_reaches(document, &catalog, &chain, neighbour)?;

    let ids = carried_ids(incoming, &there, from, carried_count)?;

    let next = document.next_object_number_searched();
    let Carried {
        placed,
        mut replacements,
        stripped,
        grafted,
        mut next,
    } = carry_pages(
        document,
        (incoming, from),
        (&ids, parent),
        None,
        (position.saturating_sub(1), next),
        report,
    )?;
    let mut fresh = move || {
        let id = ObjectId {
            number: next,
            generation: 0,
        };
        next = next.saturating_add(1);
        id
    };

    splice_into_tree(
        document,
        &chain,
        Splice {
            anchor,
            index: neighbour.saturating_sub(1),
            before,
            placed: &placed,
        },
        &mut replacements,
    )
    .map_err(unplaced(neighbour))?;

    let mut order: Vec<Placed> = (0..count).map(Placed::Own).collect();
    let block: Vec<Placed> = (0..carried_count).map(Placed::Carried).collect();
    let cut = position.saturating_sub(1).min(order.len());
    order.splice(cut..cut, block);
    rebuild_labels(
        document,
        Some(incoming),
        &catalog,
        root_id,
        &order,
        &mut fresh,
        &mut replacements,
    );

    raise_version(document, incoming, root_id, &catalog, &mut replacements);

    report_losses(incoming, from, &stripped, grafted, report);
    // A document whose cross-reference table this reader rebuilt by scanning is a document
    // somebody's copy may have been cut short in the middle of — and it is *also* what a
    // genuinely damaged file the caller meant to insert looks like, which is why this is a
    // sentence rather than a refusal (trap 5: unsupported input stays loud, and a reader that
    // declined a file it can read would be deciding for the person holding it).
    report_recovered(incoming, from, carried_count, report);

    let because = unshown(
        document,
        Some(incoming),
        grafted,
        &[Unshown::PagesCarriedUntagged],
    );
    let (bytes, settlement) = written(document, replacements, because, &[], at)?;
    Ok((
        bytes,
        count.saturating_add(carried_count),
        format!("{carried_count} page(s) of source {from} inserted at position {position}"),
        settlement,
    ))
}

/// What [`carry_pages`] wrote: the carried pages' numbers, the update so far, the carried pages
/// (counted from 1) whose `/StructParents` was stripped, whether the structure came with them, and
/// the next free number.
struct Carried {
    placed: Vec<ObjectId>,
    replacements: BTreeMap<ObjectId, Object>,
    stripped: Vec<usize>,
    grafted: bool,
    next: u32,
}

/// The incoming pages `ids` carried under `parent`, numbered from `next`, with the incoming
/// structure joined to the holder's and `victim`'s taken out where the two trees can be made one
/// ([`structure`]); `position` is the holder's page index, from 0, the pages go before.
fn carry_pages(
    document: &Document,
    (incoming, from): (&Document, usize),
    (ids, parent): (&[ObjectId], ObjectId),
    victim: Option<ObjectId>,
    (position, next): (usize, u32),
    report: &mut Report,
) -> Result<Carried, Refusal> {
    let graft = graft(document, Some((incoming, from)), victim, from, report);
    let mut carry = Carry::new(incoming, next);
    if let Some(graft) = &graft {
        graft.prepare(document, &mut carry);
    }
    // Every carried page is numbered before any of them is walked, so that a reference from one
    // page's annotation to another page of the incoming block maps to the copy rather than to
    // §7.3.10's null. `merge::reserve_pages` takes the numbering first for the same reason.
    let placed: Vec<ObjectId> = ids.iter().map(|id| carry.reserve(*id)).collect();
    for (source, target) in ids.iter().zip(&placed) {
        carry.pages.insert(incoming.place_of(*source).0, *target);
    }
    let mut replacements: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut stripped = Vec::new();
    for (index, (source, target)) in ids.iter().zip(&placed).enumerate() {
        carry.page = index.saturating_add(1);
        let (built, unstructured) = build_page(document, incoming, &mut carry, *source, parent)?;
        if unstructured {
            stripped.push(index.saturating_add(1));
        }
        replacements.insert(*target, built);
    }
    let grafted = graft.is_some();
    if let Some(graft) = graft {
        graft.write(document, &mut carry, position, &mut replacements)?;
    }
    carry.say_what_was_left_out(from, report);
    let next = carry.finish(&mut replacements);
    Ok(Carried {
        placed,
        replacements,
        stripped,
        grafted,
        next,
    })
}

/// What a page an update frees leaves behind, said: its bytes, kept by §7.5.6, and everything
/// that named it, with the links Table 176's `/PA` changes back written into the update
/// ([`referrers`], ADR 7469).
fn answer_the_freed_page(
    document: &Document,
    victim: ObjectId,
    at: usize,
    page: usize,
    replacements: &mut BTreeMap<ObjectId, Object>,
    report: &mut Report,
) {
    report.warnings.push(left_in_the_file(at, page));
    let referrers = referrers::Referrers::of(document, victim);
    for (id, restored) in referrers.restored() {
        replacements.entry(*id).or_insert_with(|| restored.clone());
    }
    report.warnings.extend(referrers.warnings(at, page));
}

/// The refusal of a page that states no `/Parent`, for an edit that would `edit` a node.
fn unparented(page: usize, edit: &str) -> Refusal {
    Refusal::Assembly(format!(
        "page {page} states no /Parent, and Table 31 makes it \"( Required; shall be an indirect \
         reference )\", so this update cannot say which node to {edit}"
    ))
}

/// The warning where a page taken out is an object the tree lists again: one of the two pages the
/// file shows of it is gone, and the object stays for the other (ADR 9917).
fn still_listed(at: usize, page: usize, victim: ObjectId) -> Warning {
    Warning {
        source: at,
        page: Some(page),
        detail: format!(
            "this document's page tree lists page {page}'s object, {}, more than once, where \
             §7.7.3.3 says \"[a] page tree shall not contain multiple indirect references to the \
             same page object\": the one reference that is this page was taken out, and the object \
             stays in the document for the others",
            victim.number
        ),
    }
}

/// The warning a page taken out of the tree is given: §7.5.6 frees the object and keeps its bytes.
fn left_in_the_file(at: usize, page: usize) -> Warning {
    Warning {
        source: at,
        page: Some(page),
        detail: String::from(
            "§7.5.6 leaves a deleted object's bytes in the file — \"[d]eleted objects shall be \
             left unchanged in the PDF file, but shall be marked as deleted by means of their \
             cross-reference entries\" — so this page's content is still in the document, \
             unreferenced, and removing it needs a rewrite rather than an update",
        ),
    }
}

/// The sentence an incoming document whose cross-reference table was rebuilt by scanning is
/// carried with.
fn report_recovered(incoming: &Document, from: usize, carried_count: usize, report: &mut Report) {
    if incoming.was_recovered() {
        report.warnings.push(Warning {
            source: from,
            page: None,
            detail: format!(
                "source {from}: §7.5.5's cross-reference table could not be read and was rebuilt \
                 by scanning, so the {carried_count} page(s) carried in are the pages that \
                 scan found; a copy that was cut short looks exactly like this"
            ),
        });
    }
}

/// One page replaced by every page of another source, as one §7.5.6 update.
///
/// The carried block takes the victim's own entry in its parent's `/Kids`, which is the one place
/// §7.7.3.2 lets a page's position be stated, and every node from that parent up has Table 30's
/// `/Count` moved by the pages carried less the one taken out. The parent therefore never empties
/// — it gains at least the one page it lost — so no node leaves the tree, unlike a deletion. The
/// victim is freed as [`delete_page`] frees it, for the same clause and with the same warning.
fn replace_page(
    document: &Document,
    incoming: &Document,
    at: usize,
    from: usize,
    page: usize,
    report: &mut Report,
) -> Result<Amended, Refusal> {
    let (root_id, catalog) = root_of(document, at)?;
    let count = Pages::new(document).len();
    let there = Pages::new(incoming);
    let carried_count = there.len();
    if carried_count == 0 {
        return Err(Refusal::Assembly(format!(
            "source {from} has no pages to put in page {page}'s place"
        )));
    }
    let victim = page_id(document, at, page)?;
    // The carried pages would be in no §14.12 range, which is an insertion's refusal.
    the_document_parts_survive(document, &catalog, None, page)?;
    let chain = ancestry(document, victim);
    let Some(parent) = chain.first().copied() else {
        return Err(unparented(page, "replace it in"));
    };
    the_catalog_reaches(document, &catalog, &chain, page)?;
    let slot = slot_of(document, parent, victim, page.saturating_sub(1)).map_err(unplaced(page))?;

    let Carried {
        placed,
        mut replacements,
        stripped,
        grafted,
        mut next,
    } = carry_pages(
        document,
        (incoming, from),
        (&carried_ids(incoming, &there, from, carried_count)?, parent),
        // A page the tree still lists elsewhere keeps its structure (ADR 9917).
        (!slot.elsewhere).then_some(victim),
        (
            page.saturating_sub(1),
            document.next_object_number_searched(),
        ),
        report,
    )?;
    let mut fresh = move || {
        let id = ObjectId {
            number: next,
            generation: 0,
        };
        next = next.saturating_add(1);
        id
    };

    let mut kids = kids_of(document, parent);
    kids.splice(
        slot.at..=slot.at,
        placed.iter().map(|id| Object::Reference(*id)),
    );
    let moved = i64::try_from(carried_count)
        .unwrap_or(i64::MAX)
        .saturating_sub(1);
    replacements.insert(
        document.place_of(parent).0,
        node_with(
            document,
            parent,
            kids,
            count_of(document, parent).saturating_add(moved),
        ),
    );
    for above in chain.iter().skip(1) {
        replacements.insert(
            document.place_of(*above).0,
            node_with(
                document,
                *above,
                kids_of(document, *above),
                count_of(document, *above).saturating_add(moved),
            ),
        );
    }

    let mut order: Vec<Placed> = (0..count).map(Placed::Own).collect();
    let cut = page.saturating_sub(1);
    order.splice(cut..=cut, (0..carried_count).map(Placed::Carried));
    rebuild_labels(
        document,
        Some(incoming),
        &catalog,
        root_id,
        &order,
        &mut fresh,
        &mut replacements,
    );
    raise_version(document, incoming, root_id, &catalog, &mut replacements);

    report_losses(incoming, from, &stripped, grafted, report);
    report_recovered(incoming, from, carried_count, report);
    let (freed, untagged): (&[ObjectId], &[Unshown]) = if slot.elsewhere {
        report.warnings.push(still_listed(at, page, victim));
        (&[], &[Unshown::PagesCarriedUntagged])
    } else {
        answer_the_freed_page(document, victim, at, page, &mut replacements, report);
        (&[victim], &REPLACED)
    };
    let because = unshown(document, Some(incoming), grafted, untagged);
    let (bytes, settlement) = written(document, replacements, because, freed, at)?;
    Ok((
        bytes,
        count.saturating_sub(1).saturating_add(carried_count),
        format!("page {page} replaced by the {carried_count} page(s) of source {from}"),
        settlement,
    ))
}

/// Table 29's `/Version` raised to the inserted document's, where that one is the newer.
///
/// ISO 32000-2 §I.2:
///
/// > If a document is modified by inserting the contents of another PDF file into it, the saved
/// > document's version should be the most recent of the original PDF file's version, and the
/// > inserted PDF file's version.
///
/// An update cannot rewrite §7.5.2's header, which stands at the start of the original bytes, so
/// the catalog carries the newer version: §7.7.2 has a catalog `/Version` later than the header's
/// take its place. Where the original is the newer or the two are equal nothing is written,
/// because the same paragraph has a writer never move a file's version to an older one, and the
/// catalog the update already rewrites keeps whatever `/Version` it stated.
fn raise_version(
    document: &Document,
    incoming: &Document,
    root_id: ObjectId,
    catalog: &Dictionary,
    replacements: &mut BTreeMap<ObjectId, Object>,
) {
    let Some(inserted) = incoming.version() else {
        return;
    };
    if document
        .version()
        .is_some_and(|original| original >= inserted)
    {
        return;
    }
    let mut root = match replacements.get(&root_id) {
        Some(Object::Dictionary(rewritten)) => rewritten.clone(),
        _ => catalog.clone(),
    };
    root.insert(
        Name::new(&b"Version"[..]),
        Object::Name(Name::new(inserted.to_string().as_bytes())),
    );
    replacements.insert(root_id, Object::Dictionary(root));
}

/// The catalog entries an in-place insertion leaves behind, each named where a source has one.
///
/// A rewrite reconciles these because it is building a catalog (`merge`'s construction, ADR
/// 0821's clause-by-clause derivation). An update is not building one, so what the incoming
/// document says about its pages at the document level does not come with them — and trap 5's
/// rule is that this is said out loud rather than discovered.
///
/// §12.3.2.4 gives named destinations two homes, the catalog's `/Dests` dictionary and the
/// `/Dests` tree in `/Names`, and either one is a namespace a carried link or action keeps
/// pointing into by name. Once the page is in this document that name is looked up among *this*
/// document's destinations, so it may lead to one of this document's pages or to nothing, and
/// the third column says so for both homes alike.
const NOT_CARRIED: [(&str, &str, &str); 6] = [
    ("AcroForm", "§12.7's interactive form", ""),
    ("OCProperties", "§8.11's optional content configuration", ""),
    ("Outlines", "§12.3.3's outline", ""),
    (
        "Names",
        "§7.9.6's name trees, including its named destinations",
        NAMES_RESOLVE_HERE,
    ),
    (
        "Dests",
        "§12.3.2.4's dictionary of named destinations",
        NAMES_RESOLVE_HERE,
    ),
    ("StructTreeRoot", "§14.7's structure tree", ""),
];

/// What becomes of a carried link or action that names a destination, for either of §12.3.2.4's
/// homes of names.
const NAMES_RESOLVE_HERE: &str = "; a carried link or action that names a destination is \
                                  resolved among this document's names, which may name another \
                                  page or none";

/// Refuses a page whose `/Annots` holds a §12.7 widget.
///
/// §12.7.4.2 makes a field's fully qualified name its identity, and a widget is a field's
/// representation on a page. Carrying the page without its field would leave an annotation
/// naming a field this document does not have; carrying the field would be writing into
/// §12.7.2's form dictionary, which an in-place insertion does not touch. Both are a form edited
/// rather than a page inserted, so the operation is declined by name — `pages --insert` declines
/// the same construct for the same clause.
fn refuse_widget(document: &Document, at: usize, page: usize, id: ObjectId) -> Result<(), Refusal> {
    let dict = document.value_of(id);
    let annots = dict
        .as_dict()
        .map(|dict| pdf_model::page_annots(document, dict));
    let Some(array) = annots.as_ref().and_then(Object::as_array) else {
        return Ok(());
    };
    for entry in array {
        let annotation = document.resolve(entry);
        let Some(dict) = annotation.as_dict() else {
            continue;
        };
        if document
            .get_key(dict, "Subtype")
            .as_name()
            .is_some_and(|name| name.as_bytes() == b"Widget")
        {
            return Err(Refusal::DuplicateWidget { at, page });
        }
    }
    Ok(())
}

/// One carried page: the source's dictionary, `/Parent` renamed, §7.7.3.4's inheritance
/// flattened onto it and kept from being answered by `document`'s own tree, §14.7.5.4's key
/// stripped, and every reference in it carried.
///
/// The second half of the answer says whether a `/StructParents` was stripped, so that the loss
/// is counted rather than assumed.
fn build_page(
    document: &Document,
    incoming: &Document,
    carry: &mut Carry<'_>,
    source: ObjectId,
    parent: ObjectId,
) -> Result<(Object, bool), Refusal> {
    let object = incoming.value_of(source);
    let Some(dict) = object.as_dict() else {
        return Err(Refusal::Assembly(format!(
            "the page at object {} is not a dictionary",
            source.number
        )));
    };
    let mut out = Dictionary::new();
    let mut stripped = false;
    for (key, value) in dict.iter() {
        match key.as_bytes() {
            // Table 31's `/Parent` is this document's to state, and its `/DPart` is permitted
            // only on a page "within the range of a DPart": the incoming hierarchy is not
            // carried, and `the_document_parts_survive` has refused a holder that states one.
            b"Parent" | b"DPart" => {}
            // §14.7.5.4's key indexes the *holder's* parent tree. Where the incoming tree is
            // carried with the page the key moves with it; where it is not, a key left here
            // would name elements of this document that belong to another page.
            b"StructParents" => match carry.shifted(key, value) {
                Some(shifted) => {
                    out.insert(key.clone(), shifted);
                }
                None => stripped = true,
            },
            _ => {
                out.insert(key.clone(), carry.value(value)?);
            }
        }
    }
    // §7.7.3.4's inheritance, flattened: the ancestors these would be inherited from are the
    // incoming document's page tree, which is not coming with the page.
    let inherits = inheritance(incoming, dict);
    for (key, value) in &inherits.taken {
        out.insert(Name::new(key.as_bytes()), carry.value(value)?);
    }
    state_defaults(document, parent, &inherits.unstated, &mut out);
    out.insert(Name::new(&b"Parent"[..]), Object::Reference(parent));
    Ok((Object::Dictionary(out), stripped))
}

/// §7.6's decryption refused this stream, and the reader holds it empty: carried, it would be
/// written empty, the page's content replaced by nothing in silence. `write::incremental_update`
/// refuses the same object in its own document for the same reason.
fn refuse_an_undecrypted_stream(source: ObjectId, resolved: &Object) -> Result<(), Refusal> {
    match resolved {
        Object::Stream(stream) if stream.decryption_failed => Err(Refusal::Assembly(format!(
            "object {} {} of the document carried in is a stream §7.6's decryption \
             refused, so its data cannot be written into this one",
            source.number, source.generation
        ))),
        _ => Ok(()),
    }
}

/// The walk that copies one document's objects into another's numbering.
#[derive(Debug)]
struct Carry<'a> {
    /// Where the objects come from.
    incoming: &'a Document,
    /// The source object number each carried object took here.
    map: BTreeMap<ObjectId, ObjectId>,
    /// What has been carried, by its new number.
    out: BTreeMap<ObjectId, Object>,
    /// The next free number in the *target*.
    next: u32,
    /// What every carried §14.7.5.4 key is moved by, where the incoming structure tree is
    /// carried with the pages ([`structure`]); `None` where it is not.
    shift: Option<i64>,
    /// Objects numbered but not yet carried: a reference is answered with its new number at
    /// once and its object carried from here, so following references costs no stack.
    queued: Vec<(ObjectId, Object)>,
    /// Which carried page, counted from 1, is being built; the last once all are.
    page: usize,
    /// The pages carried, by the object that holds each and not by a reference to it.
    pages: BTreeMap<ObjectId, ObjectId>,
    /// How many annotations of each carried page went to a page left out, and were carried
    /// without the entry that said so.
    cut_links: BTreeMap<usize, usize>,
    /// The same of the go-to actions carried without their `/SD`.
    cut_structure: BTreeMap<usize, usize>,
    /// The same of those whose `/D` names a page left out besides.
    cut_places: BTreeMap<usize, usize>,
    /// How many other references named an object left out, and became null.
    cut_references: usize,
}

/// What a reference met by a [`Carry`] is carried as.
enum Met {
    /// An object already numbered here.
    Known(ObjectId),
    /// A page or a page-tree node of the incoming document that is not one of the pages carried,
    /// or a part of a structure tree that is not carried with them.
    LeftOut,
    /// An object still to be numbered.
    New,
}

/// What a dictionary is carried without.
enum Lost {
    /// An annotation's `/Dest` or `/A`.
    Destination,
    /// A go-to action's `/SD`, whose `/D` names its page still.
    Structure,
    /// A go-to action's `/SD`, whose `/D` names a page left out as well.
    Place,
}

impl<'a> Carry<'a> {
    /// A walk numbering from `next`.
    fn new(incoming: &'a Document, next: u32) -> Self {
        Self {
            incoming,
            map: BTreeMap::new(),
            out: BTreeMap::new(),
            next,
            shift: None,
            queued: Vec::new(),
            page: 0,
            pages: BTreeMap::new(),
            cut_links: BTreeMap::new(),
            cut_structure: BTreeMap::new(),
            cut_places: BTreeMap::new(),
            cut_references: 0,
        }
    }

    /// What a reference to `source` is carried as.
    ///
    /// Every page carried was numbered before the first was walked, so an unnumbered object that
    /// says it is a page, or a node of the page tree, is one the caller did not choose: a page the
    /// incoming file's tree does not list, or the tree itself, reached from one. Carried, it would
    /// lie in this document reached by nothing its page tree holds, and bring what it names. The
    /// carry stops there, as `merge` does (ADR 0821).
    fn met(&self, source: ObjectId) -> Met {
        if let Some(known) = self.map.get(&source) {
            return Met::Known(*known);
        }
        let of_the_tree = self
            .incoming
            .get_key_of(source, "Type")
            .as_ref()
            .and_then(Object::as_name)
            .is_some_and(|name| matches!(name.as_bytes(), b"Page" | b"Pages"));
        if !of_the_tree {
            return if self.shift.is_none() && self.is_of_the_structure(source) {
                Met::LeftOut
            } else {
                Met::New
            };
        }
        // §7.3.10: an object may be a reference in its turn, and names the page all the same.
        let end = self.incoming.place_of(source).0;
        self.pages
            .get(&end)
            .map_or(Met::LeftOut, |known| Met::Known(*known))
    }

    /// Whether `source` is the incoming structure tree's root or an element of it: by its `/Type`,
    /// or where it states none, which Table 355 allows of an element, by the root its `/P` leads to.
    fn is_of_the_structure(&self, source: ObjectId) -> bool {
        let mut node = source;
        for _ in 0..MAX_NESTING {
            if let Some(kind) = self.incoming.get_key_of(node, "Type")
                && let Some(kind) = kind.as_name()
            {
                return matches!(kind.as_bytes(), b"StructTreeRoot" | b"StructElem");
            }
            // Table 355 requires both of an element.
            let kind = self.incoming.get_key_of(node, "S");
            if kind.as_ref().and_then(Object::as_name).is_none() {
                return false;
            }
            let object = self.incoming.get(node);
            let parent = object.as_dict().and_then(|element| element.get("P"));
            let Some(parent) = parent.and_then(Object::as_reference) else {
                return false;
            };
            node = parent;
        }
        false
    }

    /// `dict` without the entry by which it would name what the carry leaves out, or `None` where it
    /// states none: an annotation's lost destination ([`Self::without_a_lost_destination`]), or
    /// Table 202's `/SD` of a go-to action where the structure tree is not carried.
    ///
    /// A structure destination names an element, or the identifier of one, in the tree of its own
    /// document. Carried without that tree it would bring the tree in behind one link, or name an
    /// element of this document that is another page's. The table makes it optional beside a required
    /// `/D`, which it does not ask to name the same place: the `/SD` is only the one it prefers. So
    /// what is left goes by its `/D`, or nowhere where that names a page left out (ADR 10452).
    fn without_what_is_left_out(&self, dict: &Dictionary) -> Option<(Dictionary, Lost)> {
        if let Some(kept) = self.without_a_lost_destination(dict) {
            return Some((kept, Lost::Destination));
        }
        if self.shift.is_some() {
            return None;
        }
        dict.get("SD")?;
        let kind = self.incoming.get_key(dict, "S");
        if kind.as_name()?.as_bytes() != b"GoTo" {
            return None;
        }
        let mut kept = dict.clone();
        kept.remove("SD");
        let lost = if self.is_left_out(&self.incoming.get_key(dict, "D")) {
            Lost::Place
        } else {
            Lost::Structure
        };
        Some((kept, lost))
    }

    /// An annotation whose destination is a page left out, without the entry that states it, or
    /// `None` for every other dictionary. A go-to action goes by its `/D`, which Table 202 requires:
    /// one whose `/D` is lost is no action any more, whatever its `/SD` names.
    ///
    /// Table 149 states no destination whose page is null, and Table 176 makes `/A` and `/Dest`
    /// both optional, so the entry goes rather than its page
    /// ([`crate::merge::annotation_destination_page`] has the argument).
    fn without_a_lost_destination(&self, dict: &Dictionary) -> Option<Dictionary> {
        dict.get("Rect")?;
        dict.get("Subtype")?;
        let destination = if dict.get("Dest").is_some() {
            self.incoming.get_key(dict, "Dest")
        } else {
            let action = self.incoming.get_key(dict, "A");
            let action = action.as_dict()?;
            let kind = self.incoming.get_key(action, "S");
            if kind.as_name()?.as_bytes() != b"GoTo" {
                return None;
            }
            self.incoming.get_key(action, "D")
        };
        if !self.is_left_out(&destination) {
            return None;
        }
        let mut kept = dict.clone();
        crate::merge::remove_destination(&mut kept);
        Some(kept)
    }

    /// Whether `destination` names a page the carry leaves out (Table 149).
    fn is_left_out(&self, destination: &Object) -> bool {
        let page = destination.as_array().and_then(|place| place.first());
        let page = page.and_then(Object::as_reference);
        page.is_some_and(|page| matches!(self.met(page), Met::LeftOut))
    }

    /// Says which carried pages' links lost their target, and what else named a page left out.
    fn say_what_was_left_out(&self, from: usize, report: &mut Report) {
        for (page, links) in &self.cut_links {
            report.warnings.push(Warning {
                source: from,
                page: Some(*page),
                detail: format!(
                    "{links} link(s) on page {page} of source {from} went to a page that is not \
                     among the pages carried, because that document's page tree does not list it; \
                     each is carried without its /Dest or /A (Table 176 makes both optional)"
                ),
            });
        }
        for (page, links) in &self.cut_structure {
            report.warnings.push(Warning {
                source: from,
                page: Some(*page),
                detail: format!(
                    "{links} go-to action(s) on page {page} of source {from} named an element of \
                     that document's structure tree, which is not carried; each is carried without \
                     its /SD and goes by its /D (§12.6.4.2)"
                ),
            });
        }
        for (page, links) in &self.cut_places {
            report.warnings.push(Warning {
                source: from,
                page: Some(*page),
                detail: format!(
                    "{links} go-to action(s) on page {page} of source {from} go nowhere here: the \
                     /D of each names a page that is not among the pages carried, and its /SD an \
                     element of that document's structure tree, which is not carried (§12.6.4.2)"
                ),
            });
        }
        if self.cut_references > 0 {
            report.warnings.push(Warning {
                source: from,
                page: None,
                detail: format!(
                    "{} other reference(s) from the carried pages named a page, a page-tree node \
                     or a structure element of source {from} that is not carried, and are null here \
                     (§7.3.10)",
                    self.cut_references
                ),
            });
        }
    }

    /// Makes every reference to `source` carry as `target`, an object the target already holds.
    fn alias(&mut self, source: ObjectId, target: ObjectId) {
        self.map.insert(source, target);
    }

    /// A number for an object the caller will build itself.
    fn reserve(&mut self, source: ObjectId) -> ObjectId {
        let id = self.allocate();
        self.map.insert(source, id);
        id
    }

    /// The next number, generation 0 — a number nothing in the target has used.
    fn allocate(&mut self) -> ObjectId {
        let id = ObjectId {
            number: self.next,
            generation: 0,
        };
        self.next = self.next.saturating_add(1);
        id
    }

    /// One value, with every reference in it carried, and every object those reach.
    ///
    /// The objects are carried from a work list rather than by recursion, the map of what has
    /// been numbered being the visited set; each object's own nesting is bounded by
    /// [`MAX_NESTING`] from 0. A reference therefore costs neither depth nor stack.
    fn value(&mut self, value: &Object) -> Result<Object, Refusal> {
        self.number_depth_first(value)?;
        let carried = self.nested(value, 0)?;
        while let Some((id, resolved)) = self.queued.pop() {
            let object = self.nested(&resolved, 0)?;
            self.out.insert(id, object);
        }
        Ok(carried)
    }

    /// Numbers every object `value` reaches that is not yet numbered, in the order a depth-first
    /// walk first meets them, and queues each for [`Self::value`] to carry.
    ///
    /// The order is a choice with a reason: the numbers are written into the update, and the
    /// depth-first order is the one this carry has always given, so an update carrying a chain
    /// short enough to have been carried before is written byte for byte as it was. The walk
    /// keeps its own stack of reference lists, one per object, so its depth is a heap
    /// allocation and not the thread's stack.
    fn number_depth_first(&mut self, value: &Object) -> Result<(), Refusal> {
        let mut first = Vec::new();
        self.references_in(value, 0, &mut first);
        let mut stack: Vec<std::vec::IntoIter<ObjectId>> = vec![first.into_iter()];
        while let Some(references) = stack.last_mut() {
            let Some(source) = references.next() else {
                stack.pop();
                continue;
            };
            if !matches!(self.met(source), Met::New) {
                continue;
            }
            let resolved = self.incoming.get(source);
            refuse_an_undecrypted_stream(source, &resolved)?;
            let id = self.reserve(source);
            let mut inner = Vec::new();
            self.references_in(&resolved, 0, &mut inner);
            self.queued.push((id, resolved));
            stack.push(inner.into_iter());
        }
        Ok(())
    }

    /// The references [`Self::nested`] meets in `value`, in the order it meets them.
    fn references_in(&self, value: &Object, depth: usize, out: &mut Vec<ObjectId>) {
        if depth >= MAX_NESTING {
            return;
        }
        match value {
            Object::Reference(source) => out.push(*source),
            Object::Array(items) => {
                for item in items.iter() {
                    self.references_in(item, depth.saturating_add(1), out);
                }
            }
            Object::Dictionary(dict) => self.references_in_dictionary(dict, depth, out),
            Object::Stream(stream) => {
                let dict =
                    pdf_syntax::serialize::carried_stream_dictionary(self.incoming, &stream.dict);
                self.references_in_dictionary(&dict, depth, out);
            }
            _ => {}
        }
    }

    /// [`Self::references_in`] over a dictionary's entries, as [`Self::dictionary`] carries them.
    fn references_in_dictionary(&self, dict: &Dictionary, depth: usize, out: &mut Vec<ObjectId>) {
        let kept = self.without_what_is_left_out(dict);
        let dict = kept.as_ref().map_or(dict, |(kept, _)| kept);
        for (key, value) in dict.iter() {
            if self.shifted(key, value).is_none() {
                self.references_in(value, depth.saturating_add(1), out);
            }
        }
    }

    /// [`Self::value`]'s rewrite of one object's direct content, `depth` levels into it; a
    /// reference [`Self::number_depth_first`] did not reach is numbered and queued here.
    fn nested(&mut self, value: &Object, depth: usize) -> Result<Object, Refusal> {
        if depth >= MAX_NESTING {
            // The parser admitted nothing deeper, so this is a value no document can state; a
            // null rather than a refusal, because §7.3.10 makes it a legible answer.
            return Ok(Object::Null);
        }
        Ok(match value {
            Object::Reference(source) => {
                match self.met(*source) {
                    Met::Known(known) => return Ok(Object::Reference(known)),
                    Met::LeftOut => {
                        self.cut_references = self.cut_references.saturating_add(1);
                        return Ok(Object::Null);
                    }
                    Met::New => {}
                }
                let resolved = self.incoming.get(*source);
                refuse_an_undecrypted_stream(*source, &resolved)?;
                let id = self.reserve(*source);
                self.queued.push((id, resolved));
                Object::Reference(id)
            }
            Object::Array(items) => Object::Array(
                (items
                    .iter()
                    .map(|item| self.nested(item, depth.saturating_add(1)))
                    .collect::<Result<Vec<_>, _>>()?)
                .into(),
            ),
            Object::Dictionary(dict) => Object::Dictionary(self.dictionary(dict, depth)?),
            Object::Stream(stream) => {
                // The stream's own bytes, as the file holds them — still under §7.4's filters,
                // and already out of §7.6's encryption, because that is the form this reader
                // holds and `incremental_update` is what puts the target's own encryption back
                // on the way out. A `/Crypt` stage naming the incoming document's crypt filter
                // is that encryption, spent, and goes with it (ADR 3682).
                let dict =
                    pdf_syntax::serialize::carried_stream_dictionary(self.incoming, &stream.dict);
                Object::Stream(std::sync::Arc::new(Stream {
                    dict: self.dictionary(&dict, depth)?,
                    data: stream.data.clone(),
                    decryption_failed: stream.decryption_failed,
                }))
            }
            other => other.clone(),
        })
    }

    /// One dictionary's entries, carried.
    fn dictionary(&mut self, dict: &Dictionary, depth: usize) -> Result<Dictionary, Refusal> {
        let kept = self.without_what_is_left_out(dict);
        if let Some((_, lost)) = &kept {
            let counts = match lost {
                Lost::Destination => &mut self.cut_links,
                Lost::Structure => &mut self.cut_structure,
                Lost::Place => &mut self.cut_places,
            };
            let links = counts.entry(self.page).or_default();
            *links = links.saturating_add(1);
        }
        let dict = kept.as_ref().map_or(dict, |(kept, _)| kept);
        let mut out = Dictionary::new();
        for (key, value) in dict.iter() {
            let value = match (self.shifted(key, value), value) {
                (Some(shifted), _) => shifted,
                (None, value) => self.nested(value, depth.saturating_add(1))?,
            };
            out.insert(key.clone(), value);
        }
        Ok(out)
    }

    /// A §14.7.5.4 key — a page's or a form `XObject`'s `/StructParents`, an annotation's
    /// `/StructParent` — moved past the target's keys, where the incoming tree is carried.
    fn shifted(&self, key: &Name, value: &Object) -> Option<Object> {
        let shift = self.shift?;
        if !matches!(key.as_bytes(), b"StructParents" | b"StructParent") {
            return None;
        }
        crate::structure::resolved_kid(self.incoming, value)
            .as_integer()
            .map(|key| Object::Integer(key.saturating_add(shift)))
    }

    /// Hands everything carried to the update, and answers the next free number.
    fn finish(self, replacements: &mut BTreeMap<ObjectId, Object>) -> u32 {
        for (id, value) in self.out {
            replacements.insert(id, value);
        }
        self.next
    }
}

/// §14.3.3's entries set to what the caller states, as §7.5.6's update — and §14.3.2's packet
/// kept saying the same thing.
///
/// Where each entry goes is [`deprecated_in`]'s answer: in a PDF 2.0 file everything but the two
/// dates goes into the packet alone and leaves the dictionary, and in an earlier one both state
/// it. §14.3.4 is why a packet the document already holds is restated whatever the version: "\[w]hen
/// writing the time and date of the most recent modification, typically when an existing document
/// has been modified, a PDF processor shall ensure that the data in the document information
/// dictionary and the document level metadata stream -if both are written -are fully equivalent",
/// and a packet still naming the old title beside a dictionary naming the new one is the same
/// disagreement about another entry (ADR 1473).
fn set_information(
    document: &Document,
    at: usize,
    entries: &[InfoEntry],
    language: Option<&str>,
    report: &mut Report,
) -> Result<Amended, Refusal> {
    for entry in entries {
        validate(entry)?;
    }
    if let Some(language) = language {
        language_tag(language)?;
    }
    keeps_the_required_date(document, entries)?;
    let version = document.version();
    let mut next = document.next_object_number_searched();
    let mut replacements: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut additions = Dictionary::new();
    let stated = crate::information::stated(document);
    let existing = stated
        .as_ref()
        .map(|information| information.dictionary(document));

    // Only an entry that changes what the document states is an edit, read the way
    // [`stated_information`] reads it. A value equal to what is stated, or a removal of an entry
    // stated nowhere, touches neither source — so a caller that restates every entry it read
    // (`pdf-vfs`'s `meta/info.json`, written whole) changes nothing.
    let now = stated_information(document);
    let changes: Vec<InfoEntry> = entries
        .iter()
        .filter(|entry| {
            let held = now
                .iter()
                .find(|stated| stated.key == entry.key)
                .and_then(|stated| stated.value.as_deref());
            // Table 349 gives `/Trapped` a "Default value: Unknown", so an absent entry and an
            // `Unknown` one say the same thing and moving between them is no edit.
            let trapped = entry.key == "Trapped";
            let wanted = entry.value.as_deref().or(trapped.then_some("Unknown"));
            wanted != held.or(trapped.then_some("Unknown"))
        })
        .cloned()
        .collect();

    let packet_written = restate_metadata(
        document,
        at,
        (&changes, language),
        &mut next,
        &mut replacements,
        report,
    )?;

    // An entry PDF 2.0 deprecates leaves the dictionary where the packet now states it; where the
    // packet could not be written it stays, because a deprecated home is still a home and the
    // operator's value is not to be lost (the warning above says which).
    let mut dictionary_entries: Vec<InfoEntry> = Vec::with_capacity(changes.len());
    for entry in &changes {
        if packet_written && deprecated_in(version, &entry.key) {
            if entry.value.is_some() {
                report.warnings.push(Warning {
                    source: at,
                    page: None,
                    detail: format!(
                        "§14.3.1 deprecates /{} in a PDF 2.0 file's document information \
                         dictionary, so it is written into §14.3.2's metadata packet alone",
                        entry.key
                    ),
                });
            }
            dictionary_entries.push(InfoEntry {
                key: entry.key.clone(),
                value: None,
            });
        } else {
            dictionary_entries.push(entry.clone());
        }
    }
    let had_dictionary = existing.is_some();
    let dict = information_dictionary(existing.unwrap_or_default(), &dictionary_entries);

    // An indirect dictionary is replaced in its own object. A direct one, which Table 15 allows
    // (Errata Collection 3's Issue #106 struck its "; shall be an indirect reference"), and a
    // dictionary the document did not have, become an object of their own named by the update's
    // own trailer: §7.5.6's update adds objects and a trailer, and that is the shape it has for a
    // changed dictionary that had no number (ADR 3719). A document that had none and whose entries
    // all went into the packet gets none.
    if let Some(crate::information::Information::Indirect(id)) = stated {
        replacements.insert(id, Object::Dictionary(dict));
    } else if had_dictionary || !dict.is_empty() {
        let id = ObjectId {
            number: next,
            generation: 0,
        };
        replacements.insert(id, Object::Dictionary(dict));
        additions.insert(Name::new(&b"Info"[..]), Object::Reference(id));
    }

    // ISO 14289-1 section 7.1 and ISO 14289-2 section 8.11.1 require `dc:title`, and an entry
    // that states no title, or an empty one, removes it from the packet (`restated_packet`). The
    // title stays the person's to remove; the claim that needs it goes with it (2505-P05).
    let title_removed = packet_written
        && changes.iter().any(|entry| {
            entry.key == "Title"
                && entry
                    .value
                    .as_deref()
                    .is_none_or(|title| title.trim().is_empty())
        });
    // A title set where the catalog states no `/Lang` is text whose language nothing determines:
    // the packet writes it as `x-default`, and the person's words are in a language this program
    // cannot name (ISO 14289-1 section 7.2, ADR 4582) — unless the person named it, and then the
    // packet states it beside `x-default` (ADR 4603).
    let title_set =
        packet_written && !title_removed && changes.iter().any(|entry| entry.key == "Title");
    let because: &[Unshown] = if title_removed {
        &[Unshown::TitleRemoved]
    } else if title_set && language.is_none() && pdfua::language_undetermined(document) {
        &[Unshown::LanguageUndetermined]
    } else {
        &[]
    };
    let settlement = pdfua::settle_update(document, because, &mut replacements);
    let bytes =
        pdf_syntax::write::incremental_update_extending(document, &replacements, &[], &additions)
            .map_err(|error| Refusal::Update { at, error })?;
    reads_back(document, &bytes)?;
    let pages = Pages::new(document).len();
    Ok((
        bytes,
        pages,
        format!("{} §14.3.3 entr(y|ies) set", changes.len()),
        settlement,
    ))
}

/// Refuses to remove `/ModDate` from a document whose catalog states `/PieceInfo`.
///
/// ISO 32000-2 §14.3.3's Table 349 makes the entry conditional on the catalog:
///
/// > ( Required if PieceInfo is present in the document catalog dictionary; otherwise optional;
/// > PDF 1.1 )
///
/// and §14.5 is why: a page-piece dictionary's `/LastModified` is compared with it to tell
/// whether the private data is still current. A removal would publish a file that breaks the
/// `shall`, so it is declined by name; setting the date to another valid one stays an edit.
fn keeps_the_required_date(document: &Document, entries: &[InfoEntry]) -> Result<(), Refusal> {
    let removes = entries
        .iter()
        .any(|entry| entry.key == "ModDate" && entry.value.is_none());
    if !removes {
        return Ok(());
    }
    // §7.3.7 makes an entry whose value is null the same as an absent one.
    let pieces = document
        .catalog()
        .is_ok_and(|catalog| document.get_key(&catalog, "PieceInfo") != Object::Null);
    if pieces {
        return Err(Refusal::Pattern(String::from(
            "§14.3.3's Table 349 makes /ModDate \"( Required if PieceInfo is present in the \
             document catalog dictionary; otherwise optional; PDF 1.1 )\", and this document's \
             catalog states /PieceInfo, so the date is not removed",
        )));
    }
    Ok(())
}

/// Table 349's nine entries as the document states them, in [`INFORMATION_KEYS`]' order.
///
/// Each from the dictionary where the file keeps it there, and otherwise — for every key but the
/// two dates — from its counterpart in §14.3.2's packet, under the property `TABLE_349` names.
/// §14.3.1 is why the second source is needed: in a PDF 2.0 file every entry but the dates belongs
/// in the packet, so a reading of the dictionary alone would report a title the file states as
/// absent. §14.3.4 is why the dictionary is asked first: where both sources speak, "it is at the
/// discretion of the PDF processor how to use this data", and this writer keeps what both sources
/// say the same, so the order matters only for a producer's file whose sources disagree. The dates
/// are the dictionary's in every version and their packet spelling is ISO 8601's rather than
/// §7.9.4's, so a date the dictionary does not state is reported as not stated (ADR 1473).
///
/// `None` is an entry stated nowhere; `/Trapped` is spelled as its name, and only a name states it.
#[must_use]
pub fn stated_information(document: &Document) -> Vec<InfoEntry> {
    let info = document.get_key(document.trailer(), "Info");
    let dictionary = info.as_dict();
    let packet = xmp::Xmp::document(document).and_then(Result::ok);
    INFORMATION_KEYS
        .iter()
        .map(|key| {
            let held = dictionary.and_then(|dict| match document.get_key(dict, key) {
                // Table 349 makes `/Trapped` "a name object" and says so twice — "This shall be
                // the name True , not the boolean value true ." — so a string there states nothing.
                Object::String(bytes) if *key != "Trapped" => Some(text_string(&bytes)),
                Object::Name(name) if *key == "Trapped" => {
                    Some(String::from_utf8_lossy(name.as_bytes()).into_owned())
                }
                _ => None,
            });
            let value = held.or_else(|| {
                if *key == "CreationDate" || *key == "ModDate" {
                    return None;
                }
                let (_, namespace, _, local, _) =
                    TABLE_349.iter().find(|(name, ..)| name == key)?;
                packet
                    .as_ref()
                    .and_then(|packet| packet.text(namespace, local))
                    .map(str::to_owned)
            });
            InfoEntry {
                key: (*key).to_owned(),
                value,
            }
        })
        .collect()
}

/// §14.3.2's document-level packet restated for `entries`, answering whether it was written.
///
/// A packet the catalog already names is edited in place, as the object it is. Where there is
/// none, one is created only if the file needs it — a PDF 2.0 file stating an entry its
/// dictionary may no longer carry — and the catalog is rewritten to name it. Anything that stops
/// the packet being written is a warning naming why, and the caller then keeps the entries in the
/// dictionary.
///
/// # Errors
///
/// [`Refusal::Assembly`] where the packet is longer than a PDF integer.
fn restate_metadata(
    document: &Document,
    at: usize,
    (entries, language): (&[InfoEntry], Option<&str>),
    next: &mut u32,
    replacements: &mut BTreeMap<ObjectId, Object>,
    report: &mut Report,
) -> Result<bool, Refusal> {
    let mut warn = |detail: String| {
        report.warnings.push(Warning {
            source: at,
            page: None,
            detail,
        });
    };
    let needed = entries
        .iter()
        .any(|entry| deprecated_in(document.version(), &entry.key));
    let root = document
        .trailer()
        .get("Root")
        .and_then(Object::as_reference)
        .map(|root| document.place_of(root).0);
    let Ok(catalog) = document.catalog() else {
        return Ok(false);
    };
    let held = catalog.get("Metadata").and_then(Object::as_reference);
    if let Some(id) = held {
        let (id, resolved) = document.place_of(id);
        let Some(stream) = resolved.as_stream() else {
            warn(format!(
                "the catalog's /Metadata names object {}, which is not §14.3.2's stream, so \
                 §14.3.3's entries are written into the dictionary alone",
                id.number
            ));
            return Ok(false);
        };
        let Some(packet) = document.decoded_stream_data(stream) else {
            warn(
                "§14.3.2's metadata stream could not be decoded, so §14.3.3's entries are \
                 written into the dictionary alone and the two may now disagree"
                    .to_owned(),
            );
            return Ok(false);
        };
        return match restated_packet(&packet, entries, language) {
            Ok(restated) => {
                replacements.insert(id, metadata_stream(&stream.dict, restated)?);
                Ok(true)
            }
            Err(error) => {
                warn(format!(
                    "§14.3.2's metadata packet could not be edited in place ({error}), so \
                     §14.3.3's entries are written into the dictionary alone and the two may now \
                     disagree"
                ));
                Ok(false)
            }
        };
    }
    if !needed {
        return Ok(false);
    }
    let Some(root) = root else {
        warn(
            "the trailer's /Root is not an indirect reference, so the catalog cannot be given \
             §14.3.2's metadata stream and §14.3.3's entries are written into the dictionary, \
             which §14.3.1 deprecates in PDF 2.0"
                .to_owned(),
        );
        return Ok(false);
    };
    let packet = restated_packet(&xmp::empty_packet(), entries, language)
        .map_err(|error| Refusal::Assembly(format!("a fresh XMP packet: {error}")))?;
    let id = ObjectId {
        number: *next,
        generation: 0,
    };
    *next = next.saturating_add(1);
    replacements.insert(id, metadata_stream(&Dictionary::new(), packet)?);
    let mut catalog = catalog;
    catalog.insert(Name::new(&b"Metadata"[..]), Object::Reference(id));
    replacements.insert(root, Object::Dictionary(catalog));
    Ok(true)
}

/// `base` with Table 349's entries set to what `entries` state, and its other keys untouched.
///
/// **The one reading of Table 349's types**, shared with `merge`, which states a merged
/// document's entries rather than editing a document's own (ADR 1212). Table 349's `/Trapped`
/// is "a name object", and the table says so twice over: "This shall be the name True , not the
/// boolean value true ." Everything else in the table is a text string, which §14.3.3 states as
/// a `shall` for every key but the two dates — "the value associated with any such key shall be
/// a text string" — and which §7.9.4 states for those two as well ("A date shall be a text
/// string value"). A key the caller gives no value is an entry the document no longer states.
pub(crate) fn information_dictionary(mut base: Dictionary, entries: &[InfoEntry]) -> Dictionary {
    for entry in entries {
        let key = Name::new(entry.key.as_bytes());
        match &entry.value {
            Some(value) if entry.key == "Trapped" => {
                base.insert(key, Object::Name(Name::new(value.as_bytes())));
            }
            Some(value) => {
                base.insert(key, text(value));
            }
            None => {
                base.remove(entry.key.as_str());
            }
        }
    }
    base
}

/// §14.3.3's Table 349, key by key, with the XMP property its own NOTE names and the shape the
/// XMP Specification's schema gives that property.
///
/// The property is the standard's: NOTE 1 names `dc:title` for `/Title`, NOTE 2 `dc:creator` for
/// `/Author`, NOTE 3 `dc:description` for `/Subject`, NOTE 4 `pdf:Keywords`, NOTE 5
/// `xmp:CreatorTool`, NOTE 6 `pdf:Producer`, NOTE 7 `xmp:CreateDate`, NOTE 8 `xmp:ModifyDate` and
/// NOTE 10 `pdf:Trapped`. **The shape is not a choice either**: ISO 19005-2 section 6.6.2.3.1
/// requires a property to use its predefined schema *as defined*, so a `dc:title` written as a
/// simple value would fail `metadata/properties-use-known-schemas` on the archive converter's
/// output — which is what `pdf_archive`'s predefined-schema table records and what its fixture
/// proves. §14.3.3's own EXAMPLE prints both container shapes. One table for the three writers
/// that state these entries — `archive`, `update` and `merge` — so that none of them can name an
/// entry's counterpart differently from the others.
pub const TABLE_349: &[(&str, &str, &str, &str, xmp::Form)] = &[
    ("Title", xmp::DC, "dc", "title", xmp::Form::Alternative),
    ("Author", xmp::DC, "dc", "creator", xmp::Form::Ordered),
    (
        "Subject",
        xmp::DC,
        "dc",
        "description",
        xmp::Form::Alternative,
    ),
    ("Keywords", xmp::PDF, "pdf", "Keywords", xmp::Form::Simple),
    ("Creator", xmp::XMP, "xmp", "CreatorTool", xmp::Form::Simple),
    ("Producer", xmp::PDF, "pdf", "Producer", xmp::Form::Simple),
    (
        "CreationDate",
        xmp::XMP,
        "xmp",
        "CreateDate",
        xmp::Form::Simple,
    ),
    ("ModDate", xmp::XMP, "xmp", "ModifyDate", xmp::Form::Simple),
    ("Trapped", xmp::PDF, "pdf", "Trapped", xmp::Form::Simple),
];

/// Whether a file of this version keeps this Table 349 entry out of the dictionary.
///
/// ISO 32000-2 §14.3.1 states the rule for PDF 2.0:
///
/// > Except for the CreationDate and ModDate entries, the use of the document information
/// > dictionary for document metadata is deprecated in PDF 2.0.
///
/// and §3.15 defines the word as "a part of ISO 32000 that should not be written into a PDF 2.0
/// document". So in a file that states 2.0 or later every entry but the two dates goes into
/// §14.3.2's packet alone — the clause's own words, "\[m]etadata streams are the preferred method
/// in PDF 2.0" — while a file of an earlier version, for which the dictionary is not deprecated,
/// states both and keeps them the same (ADR 1473).
pub(crate) fn deprecated_in(version: Option<Version>, key: &str) -> bool {
    version.is_some_and(|version| version >= Version { major: 2, minor: 0 })
        && key != "CreationDate"
        && key != "ModDate"
}

/// `packet` with every entry's Table 349 counterpart stating what the entry states.
///
/// **Removed, then supplemented**, and both halves are needed. [`xmp::supplement`] is additive by
/// design — §14.3.4's rule for a processor that has *not* been asked to change a value — so a
/// property the packet already states would survive it, and the dictionary and the packet would
/// then name two titles. What the operator states is the document's title now, so the packet's
/// old one is taken out first: the whole property, every language alternative of a `dc:title`
/// with it, since each of those is a rendering of the title being replaced. An entry stated with
/// no value is removed and nothing is written in its place. Every other byte of the packet
/// crosses unchanged, which is what both functions promise.
///
/// Every caller has held a date to §7.9.4 through [`validate`] first, so each one here is a date
/// [`pdf_syntax::date::Date`] reads. A value it could not read would leave the packet's property
/// exactly as it stands, neither removed nor replaced, because a packet that lost its date to a
/// value nobody could write is a loss nobody asked for.
///
/// # Errors
///
/// [`xmp::WriteError`] where the packet cannot be edited in place, every variant of which leaves
/// it untouched.
pub(crate) fn restated_packet(
    packet: &[u8],
    entries: &[InfoEntry],
    language: Option<&str>,
) -> Result<Vec<u8>, xmp::WriteError> {
    let mut stated: Vec<xmp::Name> = Vec::new();
    let mut supplements: Vec<xmp::Supplement<'static>> = Vec::new();
    for entry in entries {
        let Some(&(_, namespace, prefix, local, form)) =
            TABLE_349.iter().find(|(key, ..)| *key == entry.key)
        else {
            continue;
        };
        let name = xmp::Name {
            namespace: namespace.to_owned(),
            local: local.to_owned(),
        };
        let Some(value) = entry.value.as_deref() else {
            stated.push(name);
            continue;
        };
        let value = if entry.key == "CreationDate" || entry.key == "ModDate" {
            match pdf_syntax::date::Date::parse(value) {
                Some(date) => xmp::spelled_date(&date),
                None => continue,
            }
        } else {
            value.to_owned()
        };
        stated.push(name);
        supplements.push(xmp::Supplement {
            namespace,
            prefix,
            local,
            value,
            form,
            language: language
                .filter(|_| form == xmp::Form::Alternative)
                .map(str::to_owned),
        });
    }
    let cleared = xmp::remove(packet, &stated)?;
    xmp::supplement(&cleared, &supplements)
}

/// §14.3.2's metadata stream holding `packet`, under Table 347's two required entries.
///
/// Written unfiltered: a packet is text a person may want to read, and the stream it replaces —
/// whose other entries are kept — may have been compressed with a filter this writer would then
/// have to apply again.
pub(crate) fn metadata_stream(base: &Dictionary, packet: Vec<u8>) -> Result<Object, Refusal> {
    let mut dict = Dictionary::new();
    for (key, value) in base.iter() {
        if !matches!(
            key.as_bytes(),
            b"Filter" | b"DecodeParms" | b"DL" | b"Length"
        ) {
            dict.insert(key.clone(), value.clone());
        }
    }
    dict.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Metadata"[..])),
    );
    dict.insert(
        Name::new(&b"Subtype"[..]),
        Object::Name(Name::new(&b"XML"[..])),
    );
    // Table 5's `/Length`, which §7.3.8.2 makes required.
    let length = i64::try_from(packet.len()).map_err(|_| {
        Refusal::Assembly("the metadata packet is longer than a PDF integer".to_owned())
    })?;
    dict.insert(Name::new(&b"Length"[..]), Object::Integer(length));
    Ok(Object::Stream(std::sync::Arc::new(Stream {
        dict,
        data: packet.into(),
        decryption_failed: false,
    })))
}

/// Refuses a language that is not §14.9.2.2's language identifier.
///
/// ISO 32000-2 §14.9.2.2 makes the identifier a language tag as BCP 47 defines it, and ISO
/// 14289-2 section 8.4.4 asks the same of every `/Lang`. What is checked is the tag's shape —
/// subtags of one to eight letters or digits joined by hyphens, the first all letters — which
/// is what lets the value be written into XML and a PDF string without being misread; whether
/// a well-formed tag names a registered language is the registry's question, not a writer's.
pub(crate) fn language_tag(language: &str) -> Result<(), Refusal> {
    if pdfua::is_language_tag(language) {
        Ok(())
    } else {
        Err(Refusal::Pattern(format!(
            "{language:?} is not a language tag: §14.9.2.2 makes a language identifier a BCP 47 \
             tag, subtags of one to eight letters or digits joined by hyphens"
        )))
    }
}

/// One entry held to Table 349, refused by name where it is not.
pub(crate) fn validate(entry: &InfoEntry) -> Result<(), Refusal> {
    if !INFORMATION_KEYS.contains(&entry.key.as_str()) {
        return Err(Refusal::Pattern(format!(
            "{:?} is not one of §14.3.3's Table 349 keys ({})",
            entry.key,
            INFORMATION_KEYS.join(", ")
        )));
    }
    let Some(value) = entry.value.as_deref() else {
        return Ok(());
    };
    if entry.key == "Trapped" && !TRAPPED.contains(&value) {
        return Err(Refusal::Pattern(format!(
            "Table 349 makes /Trapped \"a name object\" that is True, False or Unknown, and \
             {value:?} is none of them"
        )));
    }
    if (entry.key == "CreationDate" || entry.key == "ModDate")
        && pdf_syntax::date::Date::parse(value).is_none()
    {
        return Err(Refusal::Pattern(format!(
            "§7.9.4 makes a date \"a text string value containing no white-space, of the form\" \
             D:YYYYMMDDHHmmSSOHH'mm, each field within the range the clause gives it, and one \
             \"may be present but only if all of their preceding fields are also present\"; \
             {value:?} is not one"
        )));
    }
    Ok(())
}

/// The refusal where the tree does not say where `page`, the page an edit is about or beside, is.
fn unplaced(page: usize) -> impl FnOnce(SpliceError) -> Refusal {
    move |error| {
        Refusal::Assembly(match error {
            SpliceError::NotAKid { parent } => format!(
                "page {page} names object {} as its /Parent, and that node's /Kids does not hold it",
                parent.number
            ),
            SpliceError::Shared { parent } => format!(
                "page {page} is a page object this document's tree lists at more places than its \
                 /Parent, object {}, does, where §7.7.3.3 says \"[a] page tree shall not contain \
                 multiple indirect references to the same page object\", so this update cannot say \
                 which of them to edit",
                parent.number
            ),
        })
    }
}

/// What the carried pages arrive without, each named (trap 5).
fn report_losses(
    incoming: &Document,
    from: usize,
    stripped: &[usize],
    grafted: bool,
    report: &mut Report,
) {
    if !stripped.is_empty() {
        report.warnings.push(Warning {
            source: from,
            page: stripped.first().copied(),
            detail: format!(
                "§14.7.5.4's /StructParents was removed from {} carried page(s), because the key \
                 is an index into this document's own parent tree and the incoming document's \
                 structure tree is not carried by an in-place insertion; the pages arrive \
                 untagged",
                stripped.len()
            ),
        });
    }
    for (key, what, then) in NOT_CARRIED {
        if grafted && key == "StructTreeRoot" {
            continue;
        }
        if incoming.catalog().is_ok_and(|root| root.get(key).is_some()) {
            report.warnings.push(Warning {
                source: from,
                page: None,
                detail: format!(
                    "source {from} states /{key}, and {what} is not carried by an in-place \
                     insertion: the pages arrive without it{then}"
                ),
            });
        }
    }
}

/// Every incoming page's object number, with §12.7's widgets refused on the way.
fn carried_ids(
    incoming: &Document,
    there: &Pages<'_>,
    from: usize,
    count: usize,
) -> Result<Vec<ObjectId>, Refusal> {
    let mut ids = Vec::with_capacity(count);
    for index in 0..count {
        let page = there.get(index).ok_or(Refusal::NoSuchPage {
            at: from,
            page: index.saturating_add(1),
            count,
        })?;
        // A page with no object number is one `Pages` recovered by scanning; §7.5.6 has nothing
        // to chain to in such a file, and `Recovered` is the true reason.
        let id = page.id.ok_or(Refusal::Update {
            at: from,
            error: pdf_syntax::write::UpdateError::Recovered,
        })?;
        refuse_widget(incoming, from, index.saturating_add(1), id)?;
        ids.push(id);
    }
    Ok(ids)
}

#[cfg(test)]
mod carry_tests {
    //! [`super::Carry::value`] counts an object's own nesting and follows references from a work
    //! list, so a long chain is carried whole, a cycle ends, and only a nest deeper than the
    //! parser admits inside one object is cut (review 2500's W13, ADR 8831). The instrument is
    //! what the carry holds afterwards: how many objects, and how many `/N` links became null.

    use pdf_syntax::object::{Dictionary, Name, Object};
    use pdf_syntax::{Document, Limits, ObjectId};

    use super::{Carry, MAX_NESTING};

    /// A file of `objects`, numbered from 1, the first its catalog.
    fn opened(objects: &[String]) -> Document {
        let mut bytes = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(bytes.len());
            bytes.extend_from_slice(
                format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
            );
        }
        let xref = bytes.len();
        let size = objects.len().saturating_add(1);
        bytes.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
        for offset in offsets {
            bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        bytes.extend_from_slice(
            format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n")
                .as_bytes(),
        );
        Document::open_with_limits(bytes, Limits::DEFAULT).expect("the fixture opens")
    }

    /// Carries object 2 of `document`, answering how many objects the carry holds and how many
    /// of them were cut: a null where an object stood, or a null `/N`.
    fn carried(document: &Document) -> (usize, usize) {
        let mut carry = Carry::new(document, 1000);
        let value = carry
            .value(&Object::Reference(ObjectId::new(2, 0)))
            .expect("the chain carries");
        assert!(matches!(value, Object::Reference(_)), "{value:?}");
        let nulls = carry
            .out
            .values()
            .filter(|object| {
                matches!(object, Object::Null)
                    || object
                        .as_dict()
                        .is_some_and(|dict| matches!(dict.get("N"), Some(Object::Null)))
            })
            .count();
        (carry.out.len(), nulls)
    }

    /// Object 1 the catalog, then `beads` beads from object 2, each naming the next by `/N` and
    /// the last naming the first, as §12.4.3's thread beads do.
    fn ring(beads: usize) -> Document {
        let mut objects = vec!["<< /Type /Catalog >>".to_owned()];
        for index in 0..beads {
            let next = if index.saturating_add(1) == beads {
                2
            } else {
                index.saturating_add(3)
            };
            objects.push(format!("<< /Type /Bead /N {next} 0 R >>"));
        }
        opened(&objects)
    }

    #[test]
    fn a_ring_of_beads_is_carried_whole_and_ends() {
        let beads = 2_000;
        assert_eq!(carried(&ring(beads)), (beads, 0));
    }

    #[test]
    fn a_chain_whose_objects_each_nest_deeply_is_carried_whole() {
        // Each object holds its link 100 arrays deep: inside the parser's 256, and past it
        // once the fourth object is reached if a reference's object were counted as nesting
        // under its referrer.
        let deep = 100;
        let mut objects = vec!["<< /Type /Catalog >>".to_owned()];
        for index in 0..4_usize {
            let link = if index == 3 {
                "null".to_owned()
            } else {
                format!("{} 0 R", index.saturating_add(3))
            };
            objects.push(format!(
                "<< /N {link} /Deep {}{link}{} >>",
                "[".repeat(deep),
                "]".repeat(deep)
            ));
        }
        let document = opened(&objects);
        let mut carry = Carry::new(&document, 1000);
        carry
            .value(&Object::Reference(ObjectId::new(2, 0)))
            .expect("the chain carries");
        // Every object's innermost `/Deep` element is the link written there, not a cut null.
        let innermost = |object: &Object| {
            let mut value = object.as_dict().and_then(|dict| dict.get("Deep")).cloned();
            while let Some(Object::Array(items)) = value {
                value = items.first().cloned();
            }
            value
        };
        let links: Vec<_> = carry.out.values().map(innermost).collect();
        assert_eq!(links.len(), 4);
        assert_eq!(
            links
                .iter()
                .filter(|link| matches!(link, Some(Object::Reference(_))))
                .count(),
            3,
            "{links:?}"
        );
    }

    #[test]
    fn a_direct_nest_past_the_parsers_depth_is_cut_at_its_own_bound() {
        // Built rather than parsed: the parser admits nothing this deep, so only a value made in
        // memory reaches the bound.
        let mut value = Object::Integer(1);
        for _ in 0..MAX_NESTING.saturating_add(10) {
            value = Object::Array(vec![value].into());
        }
        let mut dict = Dictionary::new();
        dict.insert(Name::new(&b"Deep"[..]), value);
        let document = ring(1);
        let mut carry = Carry::new(&document, 1000);
        let carried = carry
            .value(&Object::Dictionary(dict))
            .expect("the value carries");
        let mut levels = 0_usize;
        let mut value = carried.as_dict().and_then(|dict| dict.get("Deep")).cloned();
        while let Some(Object::Array(items)) = value {
            levels = levels.saturating_add(1);
            value = items.first().cloned();
        }
        assert_eq!(levels, MAX_NESTING.saturating_sub(1));
        assert_eq!(value, Some(Object::Null));
    }
}
