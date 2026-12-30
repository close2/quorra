//! `repair` — a damaged file saved whole, and what was lost of it said (ADR 11065 point 3, ADR
//! 11220).
//!
//! Every reader of this tree reads a damaged file as far as it can, and `pdf_syntax` keeps the list
//! of what it read otherwise than it is written. This verb writes what was read as a new file, in
//! which nothing has to be read otherwise any more:
//!
//! 1. **the pages** are found, and the tree the copy lists them in (`tree.rs`);
//! 2. **every object the copy will hold is read**, streams and all, so that what is missing and what
//!    ends early is known before anything is written (`look.rs`);
//! 3. **the copy is made in memory and opened again** by the reader that read the damaged file. What
//!    still has to be mended in it is said, and each page is drawn from both and compared;
//! 4. **it is written**, unless only a check was asked for or the file is whole.
//!
//! # Nothing is made up
//!
//! What the producer wrote crosses as it stands. A stream that ends early is kept as far as it goes,
//! packed anew so that a reader finds an end where the data ends, but for a font, half of which would
//! be taken for the whole (ADR 11221); an object that cannot be read is left out, which §7.3.10
//! makes a null, and is named; a page's size that is not in the file is not filled in. The one thing
//! the file does not say is the order of pages whose tree is gone, and that is written as the guess
//! it is: this is the one verb that writes it, because a person asked for a repair and is told (ADR
//! 11065 point 5).
//!
//! # What it is not
//!
//! A check of the file against the standard. A file this verb calls whole is one this reader had to
//! read nowhere otherwise than it is written; it may still break a rule no reader trips over.

mod look;
mod tree;
mod words;

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::time::{Duration, Instant};

use pdf_model::pdfua::{self, Claim, Shortfall, Unshown};
use pdf_model::view::ViewState;
use pdf_model::{FontCache, Page, Pages};
use pdf_render::Raster;
use pdf_syntax::object::{Dictionary, Object};
use pdf_syntax::repair::{self, Repair, RepairClass, Site};
use pdf_syntax::serialize::{Assembly, Edits, Form, ObjectStreams, Options, Streams, Unsigning};
use pdf_syntax::{Document, SyntaxError, Version};
use render_cpu::CpuRasterizer;

pub use words::Mending;

use crate::mend::{
    self, Broken, CONTENT, DOUBTFUL, Gone, INCOMPLETE, Loss, NOT_IN_THE_FILE, UNREADABLE,
};
use crate::pattern::{Fill, Pattern};
use crate::render::{Drawing, PageRefusal, Sizing, render_page};
use crate::{Budget, Listed, Origin, Output, Protect, Refusal, Report, Sinks, Warning};
use look::{Looked, look};
use tree::{Sheet, Tree};

/// The longer side, in dots, of the pictures two pages are compared by: a line of small text is
/// some five dots high, so a letter that is gone is seen, and a page takes a few hundredths of a
/// second.
const COMPARED_AT: u32 = 700;

/// How long pages are compared before the rest are left uncompared, and said to be.
///
/// Two minutes is some thousands of pages of a book, and what a person will wait for who was told
/// that a file is being mended. It bears on the report and never on the file written.
pub const COMPARE_FOR: Duration = Duration::from_secs(120);

/// A damaged file to be saved whole.
#[derive(Debug, Clone, PartialEq)]
pub struct RepairPlan {
    /// Which source.
    pub source: usize,
    /// How the copy is named; `None` where the file is only to be checked.
    pub names: Option<Pattern>,
    /// Whether a copy is written of a file that is whole.
    pub whole_too: bool,
    /// How long pages are compared before the rest are left ([`COMPARE_FOR`]).
    pub compare_for: Duration,
}

/// What one kind of mending was made of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mended {
    /// What was mended, as a person knows it.
    pub what: Mending,
    /// The classes of repair behind it; none for a list of pages that was only written anew.
    pub classes: Vec<&'static RepairClass>,
}

/// How much of a page is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageState {
    /// Nothing it names is known to be missing.
    Complete,
    /// Something is.
    Incomplete,
    /// Something is, and nothing shows.
    Empty,
}

/// How a page of the copy looks beside the damaged file's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picture {
    /// Dot for dot the same.
    Same,
    /// Different.
    Differs,
    /// One of the two could not be drawn, and why.
    NotDrawn(String),
    /// Not asked: only the copy shows the page, no copy was made, or the time was up.
    NotCompared,
}

/// One page of the copy, or of the file where no copy is made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageDone {
    /// The page, counted from 1.
    pub number: usize,
    /// Its object in the damaged file, where it was one.
    pub object: Option<u32>,
    /// How much of it is there.
    pub state: PageState,
    /// What it lacks, each a few words.
    pub lacks: Vec<String>,
    /// Whether the damaged file no longer showed it.
    pub found_again: bool,
    /// How it looks in the copy.
    pub picture: Picture,
}

/// What became of the copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Written {
    /// It was written under this name.
    As(String),
    /// Only a check was asked for.
    NotAsked,
    /// The file is whole.
    NotNeeded,
}

/// What a repair found and did: what a window shows and what the command line says
/// ([`Account::lines`], [`Account::headline`]).
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a sentence of its own that a person is told or not, whatever the others say"
)]
pub struct Account {
    /// What was mended, one entry a kind.
    pub mended: Vec<Mended>,
    /// What is missing or ends early, one entry a kind of thing.
    pub lost: Vec<Loss>,
    /// Every page, in the copy's order.
    pub pages: Vec<PageDone>,
    /// How many pages the file says it has, where it says so.
    pub stated: Option<usize>,
    /// How many bytes the file is and how many it says it was written with, where it is shorter.
    pub cut: Option<(usize, u64)>,
    /// Whether §7.5.5's end-of-file marker is missing, or an object stands after the last one.
    pub has_no_end: bool,
    /// Whether the order of the pages, or of some of them, is not the file's.
    pub order_is_a_guess: bool,
    /// Whether the catalog was not in the file.
    pub catalog_was_lost: bool,
    /// The names of the signed fields, whose signatures no copy carries.
    pub signatures: Vec<String>,
    /// How many streams were not looked into, for their size.
    pub beyond: usize,
    /// Whether the pages name so much that not all of it was looked at, so that a page called
    /// complete may lack something.
    pub too_much_to_look_at: bool,
    /// What became of the copy.
    pub written: Written,
    /// What still has to be mended in the copy, where one was made.
    pub left: Option<Vec<Mended>>,
}

impl Account {
    /// Whether anything had to be mended, is lost, or may be.
    #[must_use]
    pub fn is_damaged(&self) -> bool {
        !self.mended.is_empty() || !self.lost.is_empty() || self.is_cut()
    }

    /// Whether the end of the file is gone, though nothing else may say so: a cut through what was
    /// added to a file leaves the file as it was before, with nothing in it to mend.
    #[must_use]
    pub fn is_cut(&self) -> bool {
        self.has_no_end || self.cut.is_some()
    }

    /// How many pages are complete.
    #[must_use]
    pub fn complete(&self) -> usize {
        self.pages
            .iter()
            .filter(|page| page.state == PageState::Complete)
            .count()
    }

    /// How many pages the file has, or says it has where that is more.
    #[must_use]
    pub fn pages_there_should_be(&self) -> usize {
        // not a repair: a file that states no count has the pages found in it.
        self.stated.unwrap_or(0).max(self.pages.len())
    }
}

/// Why there is nothing to mend in a file that does not open, for a person; `None` where the
/// refusal is about something else.
#[must_use]
pub fn why_not(refusal: &Refusal) -> Option<&'static str> {
    let error = match refusal {
        Refusal::PasswordRequired { .. } => {
            return Some(
                "the file is protected by a password, and it is not known whether it is \
                         damaged before it is opened with it",
            );
        }
        Refusal::Unopenable { error, .. } => error,
        _ => return None,
    };
    Some(match error {
        SyntaxError::NoHeader { searched: 0 } => "the file is empty, so there is nothing to mend",
        SyntaxError::NoHeader { .. } => {
            "this is not a PDF, or nothing of one is left in it: neither its start nor any of its \
             parts could be found"
        }
        SyntaxError::NoCrossReferences { .. } => {
            "only the start of a PDF is left: none of its parts could be found"
        }
        SyntaxError::RecipientRequired | SyntaxError::RecipientKey { .. } => {
            "the file is protected for certain people, and this program was not given the key of \
             one of them"
        }
        SyntaxError::UnsupportedEncryption { .. } => {
            "the file is protected, and what is needed to open it is damaged or not known to this \
             program"
        }
        SyntaxError::LimitExceeded { .. } => {
            "the file asks for more than this program gives one file, so it was not opened"
        }
        _ => "the file is damaged so far that it does not open",
    })
}

/// Checks one file and writes its mended copy.
///
/// # Errors
///
/// [`Refusal::HoldsNoPage`] where a copy was asked for and the file has no page to put in it,
/// [`Refusal::Assembly`] where the copy cannot be written or does not open, [`Refusal::Threads`]
/// where nothing can be drawn, and [`Refusal::Sink`].
pub(crate) fn run(
    plan: &RepairPlan,
    document: &Document,
    sinks: &dyn Sinks,
    protect: Option<&Protect>,
    budget: &Budget,
    report: &mut Report,
) -> Result<(), Refusal> {
    let tree = Tree::of(document);
    let mut roots = vec![Object::Reference(tree.root)];
    roots.extend(document.trailer().get("Info").cloned());
    let looked = look(document, &roots, &tree.edits);
    // Before a page is drawn, since what is wrong inside a page's painting is carried as it stands.
    let mut mended = mended(&document.repairs());
    if tree.written_anew {
        add_the_page_list(&mut mended);
    }
    let (lost, too_much_to_look_at) = losses(document, &tree, &looked);
    let edits = objects_to_write(document, &tree, &looked);
    let unsigning = Unsigning::of_edited(document, &tree.edits);
    let mut account = Account {
        pages: pages_of(&tree.sheets, &lost, !mended.is_empty() || !lost.is_empty()),
        stated: tree::pages_stated(document),
        cut: tree::length_stated(document).map(|was| (document.bytes().len(), was)),
        has_no_end: !mend::ends_with_a_marker(document) || mend::goes_on_after_its_end(document),
        order_is_a_guess: tree.order_is_a_guess,
        catalog_was_lost: tree.catalog_was_lost,
        signatures: unsigning
            .signed()
            .iter()
            .map(|field| crate::merge::printable(field.name.as_bytes()))
            .collect(),
        beyond: looked.beyond,
        too_much_to_look_at,
        written: Written::NotAsked,
        left: None,
        mended,
        lost,
    };
    let is_asked_for_anyway = plan.whole_too && plan.names.is_some();
    if !(account.is_damaged() || is_asked_for_anyway) {
        // A signature stands as long as nothing is written.
        account.signatures.clear();
        if plan.names.is_some() {
            account.written = Written::NotNeeded;
        }
        report.listed.push(Listed::Repair(Box::new(account)));
        return Ok(());
    }
    if account.pages.is_empty() {
        return without_a_page(plan, account, report);
    }

    let (copy, objects, settlement) = copy_of(
        document,
        &tree,
        edits,
        !account.lost.is_empty(),
        protect,
        budget,
    )?;
    account.left = Some(left_in(&copy));
    compare(
        &tree.sheets,
        document,
        &copy,
        plan.compare_for,
        budget,
        &mut account.pages,
    )?;

    if account.is_damaged() {
        report.warnings.push(Warning {
            source: plan.source,
            page: None,
            detail: account.headline(),
        });
    }
    if let Some(names) = &plan.names {
        if !account.signatures.is_empty() {
            report.warnings.push(Warning {
                source: plan.source,
                page: None,
                detail: format!(
                    "the mended copy is a new file, so it is no longer signed: {}",
                    account.signatures.join(", ")
                ),
            });
        }
        if document.is_encrypted() && protect.is_none() {
            report.warnings.push(Warning {
                source: plan.source,
                page: None,
                detail: Protect::lost("the mended copy"),
            });
        }
        let origin = Origin::Repaired {
            source: plan.source,
            pages: account.pages.len(),
            objects,
        };
        let output = write(names, &copy, origin, sinks)?;
        report.settled(plan.source, &output.name, settlement);
        account.written = Written::As(output.name.clone());
        report.outputs.push(output);
    }
    report.listed.push(Listed::Repair(Box::new(account)));
    Ok(())
}

/// The answer for a file with no page in it: the account under a check, and a refusal where a copy
/// was asked for, since a copy would hold nothing.
fn without_a_page(plan: &RepairPlan, account: Account, report: &mut Report) -> Result<(), Refusal> {
    if plan.names.is_some() {
        return Err(Refusal::HoldsNoPage {
            sentence: "this file is damaged, and no page could be found in it, so there is \
                       nothing to write a copy of"
                .to_owned(),
            stated: account.stated,
            list_read: false,
        });
    }
    report.warnings.push(Warning {
        source: plan.source,
        page: None,
        detail: account.headline(),
    });
    report.listed.push(Listed::Repair(Box::new(account)));
    Ok(())
}

/// The repairs that are about the file, one entry a kind, each class once.
///
/// What was mended inside a page's painting is not among them ([`Site::Content`]): a content stream
/// crosses as its producer wrote it, so it is neither mended nor this verb's to judge.
fn mended(repairs: &[Repair]) -> Vec<Mended> {
    let mut kinds: BTreeMap<Mending, BTreeSet<&'static RepairClass>> = BTreeMap::new();
    for made in repairs {
        let of_the_file = !matches!(made.at, Site::Content(_))
            && repair::CLASSES
                .iter()
                .any(|class| class.name == made.class.name);
        if of_the_file {
            kinds
                .entry(Mending::of(made.class))
                .or_default()
                .insert(made.class);
        }
    }
    kinds
        .into_iter()
        .map(|(what, classes)| Mended {
            what,
            classes: classes.into_iter().collect(),
        })
        .collect()
}

/// The list of pages, where it was written anew and no class of `pdf_syntax` says so.
fn add_the_page_list(mended: &mut Vec<Mended>) {
    if mended.iter().any(|one| one.what == Mending::PageList) {
        return;
    }
    mended.push(Mended {
        what: Mending::PageList,
        classes: Vec::new(),
    });
    mended.sort_by_key(|one| one.what);
}

/// What the pages lack and what is lost besides, and whether there was more than was looked at.
fn losses(document: &Document, tree: &Tree, looked: &Looked) -> (Vec<Loss>, bool) {
    let broken = Broken {
        incomplete: looked.incomplete.clone(),
        unreadable: looked.unreadable.clone(),
        doubtful: looked.doubtful.clone(),
        gone: Gone::These(looked.gone.clone()),
    };
    let broken_ones = [
        (INCOMPLETE, &looked.incomplete),
        (UNREADABLE, &looked.unreadable),
        (DOUBTFUL, &looked.doubtful),
        (NOT_IN_THE_FILE, &looked.gone),
    ];
    if broken_ones.iter().all(|(_, objects)| objects.is_empty()) {
        return (Vec::new(), false);
    }
    let sheets = tree.sheets.iter().enumerate().map(|(index, sheet)| {
        // not a repair: a page found again states the resources it has on itself.
        let resources = sheet
            .shown
            .as_ref()
            .map_or_default(|page| Dictionary::clone(&page.resources));
        (
            index.saturating_add(1),
            sheet.id,
            sheet.dict.clone(),
            resources,
        )
    });
    let (mut lost, stopped) = mend::lost_from(document, sheets, &broken);
    let on_pages: BTreeSet<u32> = lost
        .iter()
        .flat_map(|loss| loss.objects.iter().copied())
        .collect();
    for (how, objects) in broken_ones {
        let objects: BTreeSet<u32> = objects.difference(&on_pages).copied().collect();
        if !objects.is_empty() {
            lost.push(Loss {
                kind: "other part",
                how,
                objects,
                pages: BTreeSet::new(),
            });
        }
    }
    (lost, stopped)
}

/// The pages, each with what `lost` says of it.
fn pages_of(sheets: &[Sheet], lost: &[Loss], is_damaged: bool) -> Vec<PageDone> {
    sheets
        .iter()
        .enumerate()
        .map(|(index, sheet)| {
            let number = index.saturating_add(1);
            let mut lacks: Vec<String> = lost
                .iter()
                .filter(|loss| loss.pages.contains(&number))
                .map(lack)
                .collect();
            if is_damaged && let Some(page) = &sheet.shown {
                if page.damaged_dictionary.is_some() {
                    lacks.push("its own description breaks off".to_owned());
                }
                if page.substituted_media_box.is_some() {
                    lacks.push("its size is not in the file".to_owned());
                }
            }
            PageDone {
                number,
                object: sheet
                    .shown
                    .as_ref()
                    .map_or(sheet.id, |page| page.id)
                    .map(|id| id.number),
                state: if lacks.is_empty() {
                    PageState::Complete
                } else {
                    PageState::Incomplete
                },
                lacks,
                found_again: sheet.shown.is_none(),
                picture: Picture::NotCompared,
            }
        })
        .collect()
}

/// One loss as a page's own lack.
fn lack(loss: &Loss) -> String {
    let what = match loss.kind {
        CONTENT => "what is painted on it",
        "annotation" => "a note or a field on it",
        "object" => "something it uses",
        "font" => "a font it uses",
        "picture" => "a picture on it",
        other => other,
    };
    format!("{what} is {}", loss.how)
}

/// Every object the copy states otherwise than the file: the pages' tree, the streams that end
/// early, those the file's encryption does not give up, and the signed fields without their
/// signatures.
fn objects_to_write(document: &Document, tree: &Tree, looked: &Looked) -> Edits {
    let mut edits = tree.edits.clone();
    edits.extend(
        looked
            .rewritten
            .iter()
            .map(|(id, stream)| (*id, stream.clone())),
    );
    // The serializer refuses to write one, and null is what an object that is not there reads as.
    edits.extend(looked.locked.iter().map(|id| (*id, Object::Null)));
    let unsigned =
        Unsigning::of_edited(document, &edits).unsigned_objects(document, tree.root, &edits);
    edits.extend(unsigned);
    crate::optimize::without_the_security_store(document, tree.root, &mut edits);
    edits
}

/// The copy, made in memory and opened, how many objects it holds, and what became of the claim
/// to be accessible.
fn copy_of(
    document: &Document,
    tree: &Tree,
    mut edits: Edits,
    is_lossy: bool,
    protect: Option<&Protect>,
    budget: &Budget,
) -> Result<(Document, u32, pdfua::Settlement), Refusal> {
    // A claim is kept that a file with something missing still meets, and cut otherwise.
    let shortfall = Claim::of(document)
        .filter(|_| is_lossy || tree.written_anew)
        .and_then(|claim| Shortfall::of(document, &claim));
    let because: Vec<Unshown> = shortfall.into_iter().map(Unshown::PartNotMet).collect();
    let settlement = pdfua::settle_update(document, &because, &mut edits);

    let mut assembly = Assembly::new(vec![document]);
    assembly.set_permanent_identifier(pdf_syntax::serialize::permanent_identifier(document));
    crate::optimize::copy_document(&mut assembly, document, tree.root, true, None, &edits)?;
    let form = Form::of(document);
    let options = Options {
        form,
        // As the file was made: a file with packages keeps to them, or its copy would be some
        // times its size, and one without gets none.
        object_streams: match form {
            Form::Stream => ObjectStreams::DEFAULT,
            Form::Table => ObjectStreams::Disable,
        },
        streams: Streams::Carry,
    };
    let version = document
        .version()
        // not a repair: a file whose first line is gone states no version, and 1.7 is the last one
        // whose readers read every file this tree writes.
        .unwrap_or(Version { major: 1, minor: 7 });
    let mut bytes = Vec::new();
    let written = Protect::write(protect, &assembly, version, options, &mut bytes)
        .map_err(|error| Refusal::Assembly(format!("the mended copy: {error}")))?;
    let copy = match protect {
        Some(protect) => {
            Document::open_with_password(bytes, budget.limits, protect.owner_password.reveal())
        }
        None => Document::open_with_limits(bytes, budget.limits),
    }
    .map_err(|error| Refusal::Assembly(format!("the mended copy does not open: {error}")))?;
    Ok((copy, written.objects, settlement))
}

/// What still has to be mended in the copy, read as the damaged file was.
fn left_in(copy: &Document) -> Vec<Mended> {
    let tree = Tree::of(copy);
    let mut roots = vec![Object::Reference(tree.root)];
    roots.extend(copy.trailer().get("Info").cloned());
    let _ = look(copy, &roots, &tree.edits);
    let mut left = mended(&copy.repairs());
    if tree.written_anew {
        add_the_page_list(&mut left);
    }
    left
}

/// Draws every page from the damaged file and from the copy, and says which look the same and
/// which show nothing.
///
/// # Errors
///
/// [`Refusal::Assembly`] where the copy has other pages than it was given, and
/// [`Refusal::Threads`].
fn compare(
    sheets: &[Sheet],
    document: &Document,
    copy: &Document,
    compare_for: Duration,
    budget: &Budget,
    done: &mut [PageDone],
) -> Result<(), Refusal> {
    let pages: Vec<Page> = Pages::new(copy).every().into_iter().flatten().collect();
    if pages.len() != sheets.len() {
        return Err(Refusal::Assembly(format!(
            "the mended copy has {} pages where it was given {}",
            pages.len(),
            sheets.len()
        )));
    }
    let pairs: Vec<(&Sheet, &Page)> = sheets.iter().zip(&pages).collect();
    let was = Drawer::new(document, budget);
    let is = Drawer::new(copy, budget);
    let began = Instant::now();
    let looks = pdf_model::own_threads::map(
        &pairs,
        rayon::current_num_threads(),
        || CpuRasterizer::new().with_strips(render_cpu::MAX_STRIPS),
        |rasterizer, _, (sheet, page)| {
            if began.elapsed() >= compare_for {
                return (Picture::NotCompared, false);
            }
            let new = match is.draw(page, rasterizer) {
                Ok(new) => new,
                Err(refusal) => return (Picture::NotDrawn(refusal.to_string()), false),
            };
            let blank = is_blank(&new);
            let Some(shown) = &sheet.shown else {
                return (Picture::NotCompared, blank);
            };
            let picture = match was.draw(shown, rasterizer) {
                Ok(old)
                    if (old.width, old.height, &old.data) == (new.width, new.height, &new.data) =>
                {
                    Picture::Same
                }
                Ok(_) => Picture::Differs,
                Err(refusal) => Picture::NotDrawn(refusal.to_string()),
            };
            (picture, blank)
        },
    )
    .map_err(Refusal::Threads)?;
    for (page, (picture, blank)) in done.iter_mut().zip(looks) {
        page.picture = picture;
        // A page that shows nothing is empty only where something of it is gone: a file may hold
        // blank pages.
        if blank && page.state == PageState::Incomplete {
            page.state = PageState::Empty;
        }
    }
    Ok(())
}

/// One file, drawn from.
struct Drawer<'a> {
    /// The file.
    document: &'a Document,
    /// Its own defaults.
    view: ViewState,
    /// Its fonts, once for every page.
    fonts: FontCache,
    /// The ceilings.
    budget: &'a Budget,
}

impl<'a> Drawer<'a> {
    /// Nothing drawn yet.
    fn new(document: &'a Document, budget: &'a Budget) -> Self {
        Self {
            document,
            view: budget.view_for(&ViewState::of(document)).into_owned(),
            fonts: FontCache::new(),
            budget,
        }
    }

    /// One page.
    fn draw(&self, page: &Page, rasterizer: &mut CpuRasterizer) -> Result<Raster, PageRefusal> {
        render_page(
            self.document,
            page,
            &self.view,
            &self.fonts,
            rasterizer,
            Drawing {
                size: Sizing::Longest(COMPARED_AT),
                page_box: None,
                annotations: true,
            },
            self.budget,
        )
        .map(|drawn| drawn.raster)
    }
}

/// Whether every dot is the same one.
fn is_blank(raster: &Raster) -> bool {
    let (dots, _) = raster.data.as_chunks::<4>();
    dots.first()
        .is_none_or(|first| dots.iter().all(|dot| dot == first))
}

/// Writes the copy under the name the plan gives it.
pub(crate) fn write(
    names: &Pattern,
    copy: &Document,
    origin: Origin,
    sinks: &dyn Sinks,
) -> Result<Output, Refusal> {
    let expanded = names.expand(&Fill {
        ordinal: 1,
        count: 1,
        page: None,
        label: None,
        title: None,
    });
    let refused = |error| Refusal::Sink {
        name: expanded.name.clone(),
        error,
    };
    let bytes = copy
        .bytes()
        .whole()
        .map_err(|error| Refusal::Assembly(error.to_string()))?;
    let mut writer = sinks.open(&expanded.name).map_err(refused)?;
    writer
        .write_all(bytes)
        .and_then(|()| writer.flush())
        .map_err(refused)?;
    drop(writer);
    Ok(Output {
        bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        sanitised: expanded.sanitised,
        name: expanded.name,
        origin,
    })
}

#[cfg(test)]
mod tests {
    use pdf_syntax::repair::CLASSES;

    use super::Mending;

    /// Each class a rewrite puts right by writing a file's structure anew is told as what it is,
    /// and *spelling*, which says that nothing was lost, is said of none that may lose something.
    #[test]
    fn only_spelling_is_called_spelling() {
        let spelling: Vec<&str> = CLASSES
            .iter()
            .filter(|class| Mending::of(class) == Mending::Spelling)
            .map(|class| class.name)
            .collect();
        assert_eq!(
            spelling,
            [
                "syntax/delimiter-unmatched",
                "syntax/name-escape-incomplete",
                "syntax/name-holds-null",
                "syntax/string-unterminated",
                "syntax/hexadecimal-string-unterminated",
                "syntax/hexadecimal-string-stray-byte",
                "syntax/integer-past-i64",
                "syntax/number-with-an-exponent",
                "syntax/number-salvaged",
                "syntax/reference-out-of-range",
                "syntax/object-number-spelling",
                "syntax/duplicate-key",
                "syntax/key-not-a-name",
                "syntax/integer-written-as-a-real",
                "syntax/text-string-undecodable",
            ]
        );
    }
}
