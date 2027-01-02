//! What reaches an object, and what nothing reaches: one walk of the file, shared by every row.
//!
//! # The question this answers, and why no predicate could
//!
//! A [`crate::Requirement`]'s predicate is handed an [`crate::Examination`] and sees *one object
//! at a time*. Several requirements of ISO 19005 are not about an object at all but about a
//! **relationship between objects** — whether anything reaches this one, and by what route. The
//! standing case is the last sentence of ISO 19005-2 section 6.2.2 and ISO 19005-4 section 6.2.2,
//! the exemption [`Exempt`] below computes: a named resource the associated content stream never
//! references is not used for rendering. Answering it needs the whole file, once, which is what
//! this module is.
//!
//! It was a hand walk in `examples/unreferenced.rs` before it was this, and the example is now a
//! printer over it. `doc/todo/62` is the item, `doc/adr/1021` the decision.
//!
//! # The roots, and why they are more than `/Root`
//!
//! ISO 32000-2 §7.5.5 makes the trailer the entry point, so the walk starts at every reference
//! the trailer states — `/Root` and `/Info` in nearly every file, `/Encrypt` where §7.6 applies.
//! Two further populations are named by the file's *structure* rather than by any reference, and
//! a walk that did not start at them would report the file's own plumbing as unreferenced:
//!
//! - §7.5.7's object streams. A compressed object's location is "which stream, and the index
//!   within it", so the container is named by the cross-reference table and by nothing else.
//! - §7.5.8's cross-reference streams, including the one a hybrid-reference file's `/XRefStm`
//!   names (§7.5.8.4). Each is found by a byte offset — `startxref`, then the `/Prev` chain —
//!   and the trailer this reader hands out is the merge of every section's, so the sections
//!   themselves are reachable by no edge of the object graph.
//!
//! **Annex F's linearisation parameter dictionary and hint stream are deliberately not roots.**
//! The first object of a linearised file states `/Linearized`, and its `/H` gives the hint
//! stream's offset and length as integers rather than as a reference, so no edge of the object
//! graph reaches either. A walk that named them would be answering Annex F's question — which
//! objects the file's layout describes — rather than this module's, which is which objects the
//! graph reaches, so leaving them in [`Reach::unreferenced`] is the true answer here. They are
//! most of what that set holds over `doc/veraPDF-corpus`; a stray `/Info` no trailer names, an
//! orphaned integer and a `/Metadata` nothing references are the rest, and each of those three is
//! a fact about the document worth having.
//!
//! # What a bound does here, and which direction it fails in
//!
//! Every walk in this tree is bounded, and this one's bound decides whether a requirement is
//! *withdrawn*. So when a bound stops the walk the answer is not truncated, it is **refused**:
//! [`Reach::unreferenced`] and [`Exempt::objects`] are empty, [`Reach::stopped_at`] names the
//! limit, and every row judges every object exactly as it did before this module existed. An
//! exemption inferred from a walk that did not finish is a failure withdrawn in silence, which
//! `doc/todo/62` section 3 names as the one direction a validator may not move by accident.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use pdf_model::content::reader::PartLexing;
use pdf_syntax::{Dictionary, Document, Lexer, Location, Name, Object, ObjectId, Token};

use crate::examination::Examination;
use crate::requirement::Clauses;
use crate::target::{Part, Target};

/// How one edge of the object graph was taken.
///
/// A [`Reach::path`] is a sequence of these, root first, so that a report can say *how* a
/// requirement's subject is reached and not merely that it is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Entry {
    /// A dictionary key — `/Root`, `/Kids`, `/Font`.
    Key(Name),
    /// A zero-based position in an array.
    Index(usize),
    /// The file's own structure named it rather than any reference: see the module comment.
    Structure(&'static str),
}

/// How one object was first reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arrival {
    /// The object the edge left, or `None` where the trailer or the file's structure named it.
    pub from: Option<ObjectId>,
    /// The entries *within* that object that led here, outermost first.
    ///
    /// More than one where the reference sits inside a direct value: a page reached through the
    /// `/Kids` array of a `/Pages` node arrives through `[Key("Kids"), Index(0)]`, and recording
    /// only the innermost of those would say the page came from the node's first entry of any
    /// kind. `doc/reviews/984` finding 5 asks for "the entries it was reached through", plural,
    /// and the plural is the load-bearing part.
    pub through: Vec<Entry>,
}

/// A bound this walk stopped at, by name.
///
/// `CLAUDE.md` principle 3: a bound is reported rather than applied in silence, and here it is
/// load-bearing for correctness as well as for honesty — see the module comment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    /// More references were examined than [`EDGES`].
    Edges(usize),
    /// A direct value nested deeper than [`DEPTH`] inside one object.
    Depth(usize),
}

/// How many references one walk examines before it refuses to answer.
///
/// Sized against the largest file this project measures anything on — ISO 32000-2's own
/// specification, 110 000 objects — with room for a document an order of magnitude larger. A
/// file that crosses it gets the unbounded answer, which is the answer this crate gave before
/// the walk existed.
pub const EDGES: usize = 8_000_000;

/// How deeply a *direct* value may nest inside one object before the walk refuses.
///
/// Not the depth of the object graph, which needs no bound because each object is visited once:
/// this is the array-inside-dictionary-inside-array nesting within a single object's own bytes.
///
/// **It is `pdf_syntax::Limits::max_depth`'s number, and that crate refuses first**, so this
/// bound cannot fire for a value this reader parsed — the parser will not build the object. It is
/// here because the traversal below must be total over any [`Object`] it is handed rather than
/// over the ones one parser happens to produce, and because a bound that depends on another
/// crate's constant is better stated than assumed. A round that raises the parser's limit and
/// not this one gets a refusal named [`Limit::Depth`] rather than an exemption read off a walk
/// that stopped.
pub const DEPTH: usize = 256;

/// Which objects the file reaches from its trailer, by what route, and which it reaches not at all.
///
/// Computed once per [`crate::Examination`] and lent to every row; see [`Examination::reaches`].
#[derive(Debug, Clone)]
pub struct Reach {
    /// Every object reached, with how it was first reached.
    arrivals: BTreeMap<ObjectId, Arrival>,
    /// Every object a cross-reference section names that the walk did not reach.
    unreferenced: BTreeSet<ObjectId>,
    /// The bound that stopped the walk, where one did.
    stopped: Option<Limit>,
}

impl Reach {
    /// Walks the document once from the roots the module comment names.
    #[must_use]
    pub fn of(exam: &Examination<'_>) -> Self {
        let walk = Walk::run(exam, &Cuts::none());
        let unreferenced = if walk.stopped.is_some() {
            BTreeSet::new()
        } else {
            exam.objects()
                .iter()
                .map(|(id, _)| *id)
                .filter(|id| !walk.arrivals.contains_key(id))
                .collect()
        };
        Self {
            arrivals: walk.arrivals,
            unreferenced,
            stopped: walk.stopped,
        }
    }

    /// Whether the walk reached this object.
    #[must_use]
    pub fn reaches(&self, id: ObjectId) -> bool {
        self.arrivals.contains_key(&id)
    }

    /// How this object was first reached, or `None` where nothing reached it.
    #[must_use]
    pub fn arrival(&self, id: ObjectId) -> Option<&Arrival> {
        self.arrivals.get(&id)
    }

    /// The entries this object was reached through, root first.
    ///
    /// **One route rather than every route**, and which one is decided by the breadth-first
    /// order: the fewest objects, and among equally short routes the one the walk met first. A
    /// question about *all* the routes to an object is a different walk, and [`Exempt`] is the
    /// one this crate needs — it asks whether every route passes through a named resource entry
    /// nothing references, which is answered by cutting those edges and walking again rather
    /// than by enumerating paths.
    #[must_use]
    pub fn path(&self, id: ObjectId) -> Option<Vec<Entry>> {
        let mut path: Vec<Vec<Entry>> = Vec::new();
        let mut at = id;
        // Each step moves to the object the arrival came from, and an arrival is recorded only
        // when the object is first reached, so the links form a tree and cannot cycle. The
        // count is bounded by the arrivals for the same reason; the guard states it rather than
        // trusting it.
        for _ in 0..=self.arrivals.len() {
            let arrival = self.arrivals.get(&at)?;
            path.push(arrival.through.clone());
            match arrival.from {
                None => {
                    path.reverse();
                    return Some(path.concat());
                }
                Some(previous) => at = previous,
            }
        }
        None
    }

    /// Every object a cross-reference section names that the walk did not reach.
    ///
    /// Empty where a bound stopped the walk, which the module comment argues for: an
    /// unreferenced set read off an unfinished walk names objects the file may well reference.
    #[must_use]
    pub fn unreferenced(&self) -> &BTreeSet<ObjectId> {
        &self.unreferenced
    }

    /// How many objects the walk reached.
    #[must_use]
    pub fn len(&self) -> usize {
        self.arrivals.len()
    }

    /// Whether the walk reached nothing at all — a file with no trailer worth the name.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.arrivals.is_empty()
    }

    /// The bound that stopped this walk, where one did.
    #[must_use]
    pub const fn stopped_at(&self) -> Option<Limit> {
        self.stopped
    }
}

/// The resources dictionary's own subdictionaries, ISO 32000-2 §7.8.3's Table 34.
///
/// `/ProcSet` is absent: its value is an array of names rather than a dictionary of named
/// resources, so it holds no entry this exemption could be about.
const CATEGORIES: [&str; 7] = [
    "ExtGState",
    "ColorSpace",
    "Pattern",
    "Shading",
    "XObject",
    "Font",
    "Properties",
];

/// The entries of a `/ColorSpace` category a content stream draws with and never names (ISO 32000-2
/// §8.6.5.6, ADR 11665).
///
/// > If such an entry is present, its value shall be used as the colour space for the operation
/// > currently being performed.
///
/// What selects one is a device colour space, and `rg`, an image's own `/ColorSpace`, a shading's
/// and the black a page begins with all select one. So whether an entry is used is not read off a
/// stream's names, and it is taken to be used.
const DEFAULT_SPACES: [&str; 3] = ["DefaultGray", "DefaultRGB", "DefaultCMYK"];

/// Whether `name` is one of the three names by which a `/ColorSpace` category stands in for a
/// device colour space (ISO 32000-2 §8.6.5.6): a content stream draws through such an entry and
/// does not state its name, so the name's absence from [`names_stated_in`] says nothing about it.
#[must_use]
pub fn stands_in_unnamed(name: &[u8]) -> bool {
    DEFAULT_SPACES.iter().any(|space| space.as_bytes() == name)
}

/// The names one owner's content streams state as operands.
type Names = BTreeSet<Vec<u8>>;

/// ISO 19005 section 6.2.2's last sentence: the objects no content stream's names reach.
///
/// # The sentence
///
/// ISO 19005-2 section 6.2.2 and ISO 19005-4 section 6.2.2 both close with the same exemption: a
/// named resource present in a resources dictionary whose name the associated content stream
/// never references is not used for rendering, and is therefore exempt from the part's
/// requirements — wholly in part 2 as published, and in part 4 with its four object-syntax
/// subclauses carved back out. `TechNote 0010` A010 narrows part 2's to a comparable shape.
/// [`crate::clarification`] carries both readings and [`exemption_narrows`] is where the carve-out
/// is applied; this type computes only the population, which is the half no predicate can.
///
/// # What "associated" means, and what it costs to get wrong
///
/// ISO 32000-2 §7.8.3 and `TechNote 0010` A003 draw the association the same way: a resources
/// dictionary belongs to the stream that states it — a form `XObject`, a tiling pattern, an
/// annotation appearance — to the page whose `/Contents` it governs, or to the glyph procedures
/// of the Type 3 font that states it, and **never** to a page that inherits it, which is A003's
/// own sentence. A resources dictionary with no such owner exempts nothing here: an `/AcroForm`
/// `/DR` has no associated content stream, so the clause's premise fails — and neither does one
/// whose owner states no content at all, for the same reason and not a weaker one. `owners`
/// carries both cases and what each cost when it was got wrong.
///
/// # Three approximations, and all run the same way
///
/// **Every name operand of a content stream counts as a reference**, with no operator table, so
/// `/F1` reaching a `Tf` and `/F1` reaching nothing are the same token. And a resources
/// dictionary two owners share carries the union of their names. An entry that stands in for a
/// device colour space counts as used whatever the stream paints in. Each can only make the exempt
/// set *smaller*, so this type under-exempts rather than over-exempts — the direction
/// `doc/todo/62` section 3 argues every unit of risk in this work lies against.
#[derive(Debug, Clone)]
pub struct Exempt {
    /// Every object reachable only through a named resource entry nothing references.
    objects: Arc<BTreeSet<ObjectId>>,
    /// The entries the cut removed, where they are written; empty where a walk stopped.
    cut: Vec<CutEntry>,
    /// How many such entries the file states.
    entries: usize,
    /// The bound that stopped one of the two walks, where one did.
    stopped: Option<Limit>,
}

impl Exempt {
    /// Computes the exempt population: the objects the full walk reaches and the cut walk does not.
    #[must_use]
    pub fn of(exam: &Examination<'_>, reach: &Reach) -> Self {
        let streams = Streams {
            document: exam.document,
            lexed: exam.lexed_streams(),
        };
        let cuts = Cuts::of(streams, exam.objects());
        let kept = Walk::run(exam, &cuts);
        let stopped = reach.stopped_at().or(kept.stopped);
        let (objects, cut) = if stopped.is_some() {
            (BTreeSet::new(), Vec::new())
        } else {
            let objects = reach
                .arrivals
                .keys()
                .filter(|id| !kept.arrivals.contains_key(id))
                .copied()
                .collect();
            (objects, kept.cut)
        };
        Self {
            objects: Arc::new(objects),
            cut,
            entries: kept.entries,
            stopped,
        }
    }

    /// Every object this part's exemption reaches.
    #[must_use]
    pub fn objects(&self) -> &BTreeSet<ObjectId> {
        &self.objects
    }

    /// The same set, shareable with a [`crate::Findings`] that is to drop what it exempts.
    #[must_use]
    pub fn shared(&self) -> Arc<BTreeSet<ObjectId>> {
        Arc::clone(&self.objects)
    }

    /// Every named resource entry the associated content streams never reference, and whose
    /// name no content stream in the file states at all, where it is written: what a converter
    /// may remove without changing a mark (ADR 3410).
    ///
    /// Narrower than the cut, and on purpose: the exemption reads a resources dictionary by its
    /// owners' names, and a removal has to be safe for every stream that could look the name up
    /// — a page inheriting a dictionary another owner states (A003 makes inheritance no
    /// association), and a form or a pattern stating no `/Resources` of its own, which is no
    /// owner at all. So every content stream in the file is read for its names, owner or not;
    /// a stream that is not one only adds names, which only keeps entries. Read here and not in
    /// [`Self::of`], because only a converter about to remove something pays for it. Empty where
    /// a walk stopped at a bound, as [`Self::objects`] is, or a content stream did not decode
    /// whole: an entry this crate could not show is unreferenced is not handed to anything that
    /// removes it.
    #[must_use]
    pub fn removable_entries(&self, exam: &Examination<'_>) -> Vec<CutEntry> {
        if self.cut.is_empty() {
            return Vec::new();
        }
        let streams = Streams {
            document: exam.document,
            lexed: exam.lexed_streams(),
        };
        let Some(stated) = names_any_content_stream_states(streams, exam.objects()) else {
            return Vec::new();
        };
        self.cut
            .iter()
            .filter(|entry| !stated.contains(entry.name.as_bytes()))
            .cloned()
            .collect()
    }

    /// Whether the exemption reaches this object.
    #[must_use]
    pub fn holds(&self, id: ObjectId) -> bool {
        self.objects.contains(&id)
    }

    /// Whether the exemption reaches nothing in this document.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    /// How many named resource entries the associated content stream does not reference.
    ///
    /// Not the same number as [`Self::objects`]' length, and both are worth printing: an entry
    /// whose value is a direct object, or an indirect one something else also reaches, states
    /// the exemption's premise without exempting anything.
    ///
    /// Counted by the walk that cuts, so it counts the entries of every resources dictionary the
    /// file **reaches** — and not those inside a subtree the cut already removed, which no
    /// conforming reader reaches either.
    #[must_use]
    pub const fn entries(&self) -> usize {
        self.entries
    }

    /// The bound that stopped one of the two walks, where one did.
    #[must_use]
    pub const fn stopped_at(&self) -> Option<Limit> {
        self.stopped
    }
}

/// One named resource entry the associated content streams never reference, where it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutEntry {
    /// The object the category dictionary holding the entry is written in.
    pub object: ObjectId,
    /// The entries within that object that lead to the category dictionary, outermost first;
    /// empty where the category dictionary is the object itself.
    pub through: Vec<Entry>,
    /// The resource name the entry is keyed by.
    pub name: Name,
}

/// Where in a document's object graph one value sits, for the purpose of the exemption.
#[derive(Debug, Clone, Copy)]
enum Spot<'a> {
    /// Anywhere else — every edge from here is an ordinary reference.
    Elsewhere,
    /// A `/Resources` dictionary, with what its associated content streams reference.
    Resources(&'a Names),
    /// One category of such a dictionary, so its keys are the resource names.
    Category(&'a Names),
}

/// Which edges of the object graph the exemption cuts.
///
/// Empty for [`Reach`], which follows every edge; filled for [`Exempt`]'s second walk, whose
/// reached set is what survives *without* the unreferenced named resource entries.
#[derive(Debug, Default)]
struct Cuts {
    /// The objects each resources dictionary's owners reference by name, by object number.
    resources: BTreeMap<ObjectId, Names>,
    /// The same for a category dictionary that is an indirect object of its own.
    categories: BTreeMap<ObjectId, Names>,
    /// Every object A003 makes an owner of a resources dictionary, with what its streams name.
    owners: BTreeMap<ObjectId, Names>,
    /// Whether this walk cuts anything at all.
    cutting: bool,
}

impl Cuts {
    /// The walk that follows every edge.
    fn none() -> Self {
        Self::default()
    }

    /// The walk that cuts a named resource entry the associated content stream never references.
    fn of(streams: Streams<'_>, objects: &[(ObjectId, Object)]) -> Self {
        let owners = owners(streams, objects);
        let (resources, categories) = indirect_dictionaries(objects, &owners);
        Self {
            resources,
            categories,
            owners,
            cutting: true,
        }
    }
}

/// Where an object sits, given what the two passes found.
///
/// A free function rather than a method so that the [`Spot`] it returns borrows the cuts and not
/// the walker holding them, which is what lets the traversal take `&mut self` in the same breath.
fn spot_of(cuts: &Cuts, id: ObjectId) -> Spot<'_> {
    if let Some(names) = cuts.categories.get(&id) {
        Spot::Category(names)
    } else if let Some(names) = cuts.resources.get(&id) {
        Spot::Resources(names)
    } else {
        Spot::Elsewhere
    }
}

/// One breadth-first walk of the object graph, with or without the exemption's cuts.
struct Walk {
    arrivals: BTreeMap<ObjectId, Arrival>,
    entries: usize,
    cut: Vec<CutEntry>,
    stopped: Option<Limit>,
}

impl Walk {
    /// Runs it, from the roots the module comment names.
    fn run<'x>(exam: &'x Examination<'_>, cuts: &'x Cuts) -> Self {
        let mut state = Walker {
            document: exam.document,
            cuts,
            entries: 0,
            cut: Vec::new(),
            at: None,
            arrivals: BTreeMap::new(),
            queue: VecDeque::new(),
            edges: 0,
            stopped: None,
        };
        state.seed(exam);
        state.drain(exam);
        Self {
            arrivals: state.arrivals,
            entries: state.entries,
            cut: state.cut,
            stopped: state.stopped,
        }
    }
}

/// The walk's own state, apart so that the traversal can borrow one thing.
struct Walker<'a> {
    document: &'a Document,
    cuts: &'a Cuts,
    /// Named resource entries nothing references, counted as the walk meets them.
    entries: usize,
    /// The same entries, where they are written, as a cutting walk meets them.
    cut: Vec<CutEntry>,
    /// The object whose value [`Self::follow`] is walking, `None` for the trailer.
    at: Option<ObjectId>,
    arrivals: BTreeMap<ObjectId, Arrival>,
    queue: VecDeque<ObjectId>,
    edges: usize,
    stopped: Option<Limit>,
}

impl<'a> Walker<'a> {
    /// Enters the roots: the trailer's references, then the two structural populations.
    ///
    /// The trailer is walked as a value rather than key by key, so an `/Encrypt` or an `/Info`
    /// reached through a direct array the trailer states is a root as surely as `/Root` is.
    fn seed(&mut self, exam: &Examination<'_>) {
        let trailer = Object::Dictionary(self.document.trailer().clone());
        self.follow(None, &trailer, Spot::Elsewhere, None);
        for (id, object) in exam.objects() {
            if let Some(Location::InStream { stream, .. }) =
                self.document.xref().location(id.number)
            {
                self.enter(
                    ObjectId::new(stream, 0),
                    None,
                    vec![Entry::Structure("§7.5.7's object stream")],
                );
            }
            let Object::Stream(stream) = object else {
                continue;
            };
            // §7.5.8.2's `/Type` is required and is the only mark a cross-reference stream
            // carries; it is a direct name in every file that has one, and resolving a
            // reference here would be asking the object graph about an object the object
            // graph does not reach.
            if stream
                .dict
                .get("Type")
                .and_then(Object::as_name)
                .is_some_and(|kind| kind.0.as_ref() == b"XRef")
            {
                self.enter(
                    *id,
                    None,
                    vec![Entry::Structure("§7.5.8's cross-reference stream")],
                );
            }
        }
    }

    /// Walks until the queue is empty or a bound stops it.
    fn drain<'v>(&mut self, exam: &'v Examination<'_>)
    where
        'a: 'v,
    {
        let objects = exam.objects();
        while let Some(id) = self.queue.pop_front() {
            if self.stopped.is_some() {
                return;
            }
            let Some(object) = object_at(objects, id) else {
                continue;
            };
            let spot = spot_of(self.cuts, id);
            let owner = self.cuts.owners.get(&id);
            self.follow(Some(id), object, spot, owner);
        }
    }

    /// Records one object's outgoing references, honouring the cuts.
    fn follow<'v>(
        &mut self,
        from: Option<ObjectId>,
        object: &'v Object,
        spot: Spot<'v>,
        owner: Option<&'v Names>,
    ) where
        'a: 'v,
    {
        // An explicit stack rather than a recursion: how deeply a direct value nests inside one
        // object is the document's to choose, and `DEPTH` is what this walk will follow.
        //
        // `trail` is how an arrival gets the *whole* run of entries inside this object without a
        // `Vec` per step: every entry is appended once and remembers the one it hangs off, so a
        // stack item carries an index into it and a reference reconstructs its run by walking
        // back. A page reached through `/Kids` and then position 0 costs two slots and no
        // allocation until the arrival is recorded.
        self.at = from;
        let mut trail: Vec<(Entry, Option<usize>)> = Vec::new();
        let mut stack: Vec<(&'v Object, Spot<'v>, Option<usize>, usize)> =
            vec![(object, spot, None, 0)];
        while let Some((value, here, through, depth)) = stack.pop() {
            if depth > DEPTH {
                self.stopped = Some(Limit::Depth(DEPTH));
                return;
            }
            match value {
                Object::Reference(id) => {
                    self.edges = self.edges.saturating_add(1);
                    if self.edges > EDGES {
                        self.stopped = Some(Limit::Edges(EDGES));
                        return;
                    }
                    let run = run_of(&trail, through);
                    self.enter(*id, from, run);
                }
                Object::Array(items) => {
                    for (at, item) in items.iter().enumerate() {
                        trail.push((Entry::Index(at), through));
                        stack.push((
                            item,
                            Spot::Elsewhere,
                            Some(trail.len().saturating_sub(1)),
                            depth.saturating_add(1),
                        ));
                    }
                }
                Object::Dictionary(dict) => {
                    self.push_keys(dict, here, owner, depth, through, &mut trail, &mut stack);
                }
                Object::Stream(stream) => {
                    self.push_keys(
                        &stream.dict,
                        here,
                        owner,
                        depth,
                        through,
                        &mut trail,
                        &mut stack,
                    );
                }
                _ => {}
            }
        }
    }

    /// One dictionary's entries, with the cut applied to a category's unreferenced names.
    #[expect(
        clippy::too_many_arguments,
        reason = "one traversal step's whole context: where it is, what it may cut, how deep it \
                  is, and the two buffers the loop above owns"
    )]
    fn push_keys<'v>(
        &mut self,
        dict: &'v Dictionary,
        spot: Spot<'v>,
        owner: Option<&'v Names>,
        depth: usize,
        through: Option<usize>,
        trail: &mut Vec<(Entry, Option<usize>)>,
        stack: &mut Vec<(&'v Object, Spot<'v>, Option<usize>, usize)>,
    ) {
        for (key, value) in dict.iter() {
            if let Spot::Category(names) = spot
                && !names.contains(key.0.as_ref())
                && !stands_in_unnamed(key.0.as_ref())
            {
                self.entries = self.entries.saturating_add(1);
                if self.cuts.cutting {
                    if let Some(object) = self.at {
                        self.cut.push(CutEntry {
                            object,
                            through: run_of(trail, through),
                            name: key.clone(),
                        });
                    }
                    continue;
                }
            }
            trail.push((Entry::Key(key.clone()), through));
            stack.push((
                value,
                inner_spot(spot, owner, key.0.as_ref()),
                Some(trail.len().saturating_sub(1)),
                depth.saturating_add(1),
            ));
        }
    }

    /// Records an arrival at an object the walk has not seen before.
    fn enter(&mut self, id: ObjectId, from: Option<ObjectId>, through: Vec<Entry>) {
        if self.arrivals.contains_key(&id) {
            return;
        }
        self.arrivals.insert(id, Arrival { from, through });
        self.queue.push_back(id);
    }
}

/// The run of entries a stack item hangs off, outermost first.
fn run_of(trail: &[(Entry, Option<usize>)], at: Option<usize>) -> Vec<Entry> {
    let mut run = Vec::new();
    let mut here = at;
    // The links only ever point backwards into the arena, so the walk terminates; the bound is
    // the arena's length and is stated rather than assumed.
    for _ in 0..=trail.len() {
        let Some(index) = here else {
            run.reverse();
            return run;
        };
        let Some((entry, previous)) = trail.get(index) else {
            run.reverse();
            return run;
        };
        run.push(entry.clone());
        here = *previous;
    }
    run.reverse();
    run
}

/// Where one entry's value sits, given where its dictionary sits and what the key is.
fn inner_spot<'a>(spot: Spot<'a>, owner: Option<&'a Names>, key: &[u8]) -> Spot<'a> {
    match spot {
        Spot::Elsewhere if key == b"Resources" => owner.map_or(Spot::Elsewhere, Spot::Resources),
        Spot::Resources(names) if CATEGORIES.iter().any(|name| name.as_bytes() == key) => {
            Spot::Category(names)
        }
        // A resources dictionary's other keys, and everything below a category's entries, are
        // ordinary objects again.
        _ => Spot::Elsewhere,
    }
}

/// Every object A003 makes an owner of a resources dictionary, with what its streams reference.
///
/// The three owners A003 recognises, and no fourth: a **stream** — a form `XObject`, a tiling
/// pattern, an annotation appearance — is associated with its own data; a **page** with the
/// streams its `/Contents` names; a **Type 3 font** with its glyph procedures. Anything else that
/// carries a `/Resources` key is absent here and exempts nothing, which is the clause's own
/// premise: the exemption is about a resource *an associated content stream* does not reference,
/// and where there is no such stream the premise fails.
///
/// **The test is what the object is *and* whether it has content, not whether it happens to hold
/// a `/Resources` key.** Two cases make the difference, and both were over-exempting when this
/// walk was lifted out of `examples/unreferenced.rs`:
///
/// - A `/Type /Pages` node holding the `/Resources` its descendants inherit. A003 says
///   inheritance is not association, and an owner list that took the node would hand it an
///   *empty* set of referenced names — exempting every resource in a dictionary a hundred pages
///   draw with.
/// - A page, or a Type 3 font, with a `/Resources` entry and **no content at all**. There is no
///   associated content stream, so there is no fact about what it references, so the clause's
///   premise fails exactly as it does for an `/AcroForm` `/DR`. Reading the absent stream as one
///   that references nothing is an *inference* — the resource draws nothing, so nothing uses it —
///   and a different sentence from the one the standard states. Where the reading is open the
///   direction that withdraws no failure is the one this crate takes, and `doc/todo/62` section 3
///   says why.
///
/// **An owner whose content did not decode whole states every entry of its dictionary** (ADR
/// 9658): which of them the unread bytes reference is not known, and the exemption is for a
/// resource its stream *does not* reference. Every entry rather than no owner at all, because a
/// dictionary two owners share carries the union of their names.
fn owners(streams: Streams<'_>, objects: &[(ObjectId, Object)]) -> BTreeMap<ObjectId, Names> {
    let document = streams.document;
    let mut found: BTreeMap<ObjectId, Names> = BTreeMap::new();
    for (id, object) in objects {
        let dict = match object {
            Object::Dictionary(dict) => dict,
            Object::Stream(stream) => &stream.dict,
            _ => continue,
        };
        if matches!(document.get_key(dict, "Resources"), Object::Null) {
            continue;
        }
        let mut names = Names::new();
        let mut has_content = false;
        let mut whole = true;
        // A stream is associated with its own data: a form XObject, a tiling pattern, an
        // annotation appearance. There is always content, even where it is empty.
        if let Object::Stream(_) = object {
            has_content = true;
            whole &= read_stream_names(streams, Some(*id), object, &mut names);
        }
        // A page is associated with the streams its `/Contents` names, and with every stream
        // drawn on it that states no `/Resources` (`Lender`, below).
        if is_page(document, dict) {
            let contents = document.get_key(dict, "Contents");
            has_content |= holds_a_stream(document, &contents);
            whole &= read_names(
                streams,
                dict.get("Contents").unwrap_or(&Object::Null),
                &mut names,
            );
        }
        // A Type 3 font is associated with its glyph procedures.
        if let Object::Dictionary(procedures) = document.get_key(dict, "CharProcs") {
            for (_, value) in procedures.iter() {
                let procedure = document.resolve(value);
                has_content |= holds_a_stream(document, &procedure);
                whole &= read_names(streams, value, &mut names);
            }
        }
        if !whole {
            every_entry_named(document, dict, &mut names);
        }
        if has_content {
            found.insert(*id, names);
        }
    }
    let lent: Vec<(ObjectId, Names)> = objects
        .iter()
        .filter_map(|(id, object)| {
            let Object::Dictionary(page) = object else {
                return None;
            };
            let stated = found.get(id)?;
            if !is_page(document, page) {
                return None;
            }
            let lent = Lender::names_lent_to(streams, page, stated, &found);
            (!lent.is_empty()).then_some((*id, lent))
        })
        .collect();
    for (id, names) in lent {
        found.entry(id).or_default().extend(names);
    }
    found
}

/// Adds the name of every entry of every category of the `/Resources` `owner` states.
fn every_entry_named(document: &Document, owner: &Dictionary, into: &mut Names) {
    let resources = document.get_key(owner, "Resources");
    let Some(resources) = resources.as_dict() else {
        return;
    };
    for category in CATEGORIES {
        if let Some(entries) = document.get_key(resources, category).as_dict() {
            into.extend(entries.iter().map(|(name, _)| name.as_bytes().to_vec()));
        }
    }
}

/// Whether a dictionary states `/Type /Page`.
fn is_page(document: &Document, dict: &Dictionary) -> bool {
    document
        .get_key(dict, "Type")
        .as_name()
        .is_some_and(|kind| kind.0.as_ref() == b"Page")
}

/// The names a page's resources dictionary answers for content streams that state no
/// `/Resources` of their own, drawn anywhere on that page (ADR 3425).
///
/// ISO 32000-2 §7.8.3 associates each resources dictionary with the content stream that states
/// it, and then names the one case where a stream draws with a dictionary it does not state:
///
/// > PDF files written obeying earlier versions of PDF may have omitted the Resources entry in
/// > all form XObjects and Type 3 fonts used on a page. All resources that are referenced from
/// > those forms and fonts shall be inherited from the resource dictionary of the page on which
/// > they are used.
///
/// So such a stream's names are references into **the page's** dictionary, and an owner list
/// that read only each page's `/Contents` would call the entries they draw unreferenced and
/// exempt them. The page is the lender whatever the depth: a stream stating no `/Resources`
/// inside a form that states its own still draws from the page, which is the reading
/// `pdf_model`'s interpreter takes (ADR 1059), and an annotation appearance stating none does
/// the same (`pdf_model::content::annotations`, ADR 0255).
///
/// The descent follows every name a stream states through the `/XObject`, `/Pattern`, `/Font`
/// and `/ExtGState` entries of the dictionary that stream draws with — a form, a tiling pattern,
/// a Type 3 font's glyph procedures, a soft mask's group — and visits each value once per page,
/// an indirect object by its number and a direct one by where it is written ([`Place`]), so it
/// ends on any graph. Reading every name as a reference is the module's one approximation and
/// runs the same way here: a name the descent should not have followed only adds names, and
/// names only keep entries.
struct Lender<'d> {
    document: &'d Document,
    /// The page, whose resources dictionary is the one lent.
    page: &'d Dictionary,
    /// The document again, with what the content survey lexed (ADR 6221).
    streams: Streams<'d>,
    owners: &'d BTreeMap<ObjectId, Names>,
    seen: BTreeSet<Place>,
    lent: Names,
    /// Streams' names still to follow, with the dictionary each draws with: `None` is the page's.
    queue: VecDeque<(Names, Option<Placed>)>,
}

/// Where a value is written: the indirect object holding it, and the entries that lead from that
/// object down to it, none for the object itself (ADR 9621).
///
/// A direct value has no number to be remembered by, and one it reaches through a reference may
/// lead back to it (ISO 32000-2 §7.3.10 lets any object be labelled as an indirect one). Its place
/// is the same each time it is met, and a file writes only so many places, so a walk that
/// remembers places ends where one that remembers numbers alone does not.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    /// The object holding the value; `None` is the page the walk is for.
    object: Option<ObjectId>,
    /// The entries within it, outermost first.
    through: Vec<Entry>,
}

/// A dictionary, with where it is written.
#[derive(Debug, Clone)]
struct Placed {
    dict: Dictionary,
    place: Place,
}

impl Placed {
    /// The value under `entry` of this dictionary, as it is written there, and its place.
    fn value(&self, document: &Document, key: &Name) -> Option<(&Object, Place)> {
        let value = self.dict.get_by_name(key)?;
        Some((
            value,
            self.place.of(document, Entry::Key(key.clone()), value),
        ))
    }

    /// The dictionary `key` names, followed through a reference; `None` where it names none.
    fn dictionary(&self, document: &Document, key: &'static str) -> Option<Self> {
        let (value, place) = self.value(document, &Name::new(key.as_bytes()))?;
        match document.resolve(value) {
            Object::Dictionary(dict) => Some(Self { dict, place }),
            _ => None,
        }
    }
}

impl Place {
    /// The place of `value`, written under `entry` of the value at this place.
    fn of(&self, document: &Document, entry: Entry, value: &Object) -> Self {
        if let Some(id) = crate::named(document, value) {
            return Self {
                object: Some(id),
                through: Vec::new(),
            };
        }
        let mut through = self.through.clone();
        through.push(entry);
        Self {
            object: self.object,
            through,
        }
    }
}

impl<'d> Lender<'d> {
    /// The names lent to `page` by everything drawn on it that states no `/Resources`.
    fn names_lent_to(
        streams: Streams<'d>,
        stating: &'d Dictionary,
        stated: &Names,
        owners: &'d BTreeMap<ObjectId, Names>,
    ) -> Names {
        let document = streams.document;
        let page = Placed {
            dict: stating.clone(),
            place: Place {
                object: None,
                through: Vec::new(),
            },
        };
        let Some(resources) = page.dictionary(document, "Resources") else {
            return Names::new();
        };
        let mut lender = Self {
            document,
            page: stating,
            streams,
            owners,
            seen: BTreeSet::new(),
            lent: Names::new(),
            queue: VecDeque::from([(stated.clone(), None)]),
        };
        if let Object::Array(annotations) = pdf_model::page_annots(document, &page.dict) {
            for (at, stated) in annotations.iter().enumerate() {
                let Object::Dictionary(dict) = document.resolve(stated) else {
                    continue;
                };
                let annotation = Placed {
                    dict,
                    place: page.place.of(document, Entry::Index(at), stated),
                };
                let Some(appearances) = annotation.dictionary(document, "AP") else {
                    continue;
                };
                for (kind, appearance) in appearances.dict.iter() {
                    let place =
                        appearances
                            .place
                            .of(document, Entry::Key(kind.clone()), appearance);
                    if let Object::Dictionary(by_state) = document.resolve(appearance) {
                        for (name, state) in by_state.iter() {
                            lender
                                .visit(state, place.of(document, Entry::Key(name.clone()), state));
                        }
                    } else {
                        lender.visit(appearance, place);
                    }
                }
            }
        }
        while let Some((names, own)) = lender.queue.pop_front() {
            let drawn_with = own.as_ref().unwrap_or(&resources);
            for category in ["XObject", "Pattern", "Font", "ExtGState"] {
                let Some(entries) = drawn_with.dictionary(document, category) else {
                    continue;
                };
                for (name, value) in entries.dict.iter() {
                    if names.contains(name.0.as_ref()) {
                        lender.visit(
                            value,
                            entries.place.of(document, Entry::Key(name.clone()), value),
                        );
                    }
                }
            }
        }
        lender.lent
    }

    /// Follows one resource value, written at `place`, to the content streams it draws, if any.
    fn visit(&mut self, value: &Object, place: Place) {
        // A graphics state leads to its soft mask's group and to nothing else, so the descent is
        // one value at a time and needs no stack; the places remembered end it.
        let mut next = Some((value.clone(), place));
        while let Some((value, place)) = next.take() {
            if !self.seen.insert(place.clone()) {
                return;
            }
            next = self.follow(&value, place);
        }
    }

    /// Queues the names of the content streams `value` draws, or answers the group its soft mask
    /// draws (Table 142's `/G`) where it is a graphics state.
    fn follow(&mut self, value: &Object, place: Place) -> Option<(Object, Place)> {
        let target = self.document.resolve(value);
        let (dict, contents) = match &target {
            Object::Stream(stream)
                if stream.dict.get("BBox").is_some()
                    || stream.dict.get("PatternType").is_some() =>
            {
                (&stream.dict, value.clone())
            }
            Object::Dictionary(dict) => {
                if let Object::Dictionary(procedures) = self.document.get_key(dict, "CharProcs") {
                    (
                        dict,
                        Object::Array(procedures.iter().map(|(_, proc)| proc.clone()).collect()),
                    )
                } else {
                    let state = Placed {
                        dict: dict.clone(),
                        place,
                    };
                    let mask = state.dictionary(self.document, "SMask")?;
                    let (group, place) = mask.value(self.document, &Name::new(&b"G"[..]))?;
                    return Some((group.clone(), place));
                }
            }
            _ => return None,
        };
        let known = crate::named(self.document, value).and_then(|id| self.owners.get(&id));
        let names = known.cloned().unwrap_or_else(|| {
            let mut names = Names::new();
            if !read_names(self.streams, &contents, &mut names) {
                // What the unread bytes name is looked up in the stream's own dictionary, or in
                // the page's where it states none.
                let states_its_own = self.document.get_key(dict, "Resources").as_dict().is_some();
                let lookup = if states_its_own { dict } else { self.page };
                every_entry_named(self.document, lookup, &mut names);
            }
            names
        });
        let drawing = Placed {
            dict: dict.clone(),
            place,
        };
        if let Some(own) = drawing.dictionary(self.document, "Resources") {
            self.queue.push_back((names, Some(own)));
        } else {
            self.lent.extend(names.iter().cloned());
            self.queue.push_back((names, None));
        }
        None
    }
}

/// Every name any content stream in the file states as an operand, whatever owns it: each page's
/// `/Contents`, each Type 3 font's glyph procedures, and every stream that states a `/BBox`, a
/// form `/Subtype` or a `/PatternType` — the forms, appearance streams and tiling patterns
/// §7.8.2 lists, with or without `/Resources` of their own. `None` where one of them did not
/// decode whole, since what it names is then not known (ADR 9658).
fn names_any_content_stream_states(
    streams: Streams<'_>,
    objects: &[(ObjectId, Object)],
) -> Option<Names> {
    let document = streams.document;
    let mut names = Names::new();
    let mut whole = true;
    for (id, object) in objects {
        let dict = match object {
            Object::Dictionary(dict) => dict,
            Object::Stream(stream) => &stream.dict,
            _ => continue,
        };
        if let Object::Stream(_) = object
            && (dict.get("BBox").is_some()
                || dict.get("PatternType").is_some()
                || document
                    .get_key(dict, "Subtype")
                    .as_name()
                    .is_some_and(|kind| kind.0.as_ref() == b"Form"))
        {
            whole &= read_stream_names(streams, Some(*id), object, &mut names);
        }
        if document
            .get_key(dict, "Type")
            .as_name()
            .is_some_and(|kind| kind.0.as_ref() == b"Page")
        {
            whole &= read_names(
                streams,
                dict.get("Contents").unwrap_or(&Object::Null),
                &mut names,
            );
        }
        if let Object::Dictionary(procedures) = document.get_key(dict, "CharProcs") {
            for (_, value) in procedures.iter() {
                whole &= read_names(streams, value, &mut names);
            }
        }
    }
    whole.then_some(names)
}

/// Whether a `/Contents` or glyph procedure value is, or holds, a stream.
///
/// §7.7.3.3 lets a page's `/Contents` be one stream or an array of them, "which, when
/// concatenated, shall behave as a single stream"; an empty array and an absent entry are both a
/// page with no content stream at all. An array's items are streams, so an item that is an array
/// is not one and is not followed — as `pdf_model`'s page reader reads it — which is also what
/// ends an array that names itself.
fn holds_a_stream(document: &Document, value: &Object) -> bool {
    match value {
        Object::Stream(_) => true,
        Object::Array(items) => items
            .iter()
            .any(|item| matches!(document.resolve(item), Object::Stream(_))),
        _ => false,
    }
}

/// Adds every name a content stream, or an array of them, states as an operand.
///
/// **An inline image's data is not tokens** (ISO 32000-2 §8.9.7): the bytes between `ID` and
/// `EI` are samples, and a `(` among them read as a string's opening swallows every operator up
/// to the next `)` it meets — the names of the `Do`s it hides among them, which this exemption
/// would then call unreferenced. So the data is stepped over where `pdf_model`'s interpreter
/// steps over it, at the end [`pdf_model::inline_image::scan`] finds for the image whose `BI`
/// preceded it; the names of the image's own dictionary, which can name a colour space resource,
/// were read on the way to its `ID`.
///
/// An array's items are read as streams and an item that is not one states nothing, for
/// [`holds_a_stream`]'s reason.
///
/// `stated` is the value as its owner states it, so that a stream named by reference is known by
/// its object, which is what the content survey keeps its lexing under.
///
/// Answers whether every stream was read whole, as [`read_stream_names`] does.
#[must_use]
fn read_names(streams: Streams<'_>, stated: &Object, into: &mut Names) -> bool {
    let document = streams.document;
    match document.resolve(stated) {
        Object::Array(items) => {
            let mut whole = true;
            for item in items.iter() {
                let object = document.resolve(item);
                whole &= read_stream_names(streams, crate::named(document, item), &object, into);
            }
            whole
        }
        object => read_stream_names(streams, crate::named(document, stated), &object, into),
    }
}

/// Every name the content streams of `stated` state outside their inline images' data, or `None` where
/// one of them does not read to its end.
///
/// `stated` is a content stream or an array of them, as a page's `/Contents` holds them, by
/// reference or directly. It is the question [`Exempt`] asks of an owner's streams, for a caller
/// that asks it of the pages it keeps rather than of the file: a resource whose name is not in the
/// answer is one these streams do not draw with (ISO 32000-2 §7.8.3), save the three
/// [`stands_in_unnamed`] knows.
#[must_use]
pub fn names_stated_in(document: &Document, stated: &Object) -> Option<BTreeSet<Vec<u8>>> {
    let streams = Streams {
        document,
        lexed: None,
    };
    let mut names = Names::new();
    read_names(streams, stated, &mut names).then_some(names)
}

/// [`read_names`] for one stream, `object` being `id` where it is an indirect object; anything else
/// states no name.
///
/// **A stream the content survey lexed whole is not lexed again** (ADR 6221): its reader handed
/// over every name token these bytes hold, which is this function's answer wherever it stepped over
/// no inline image. Where it stepped over images, only each image's dictionary is read here
/// ([`image_dictionary_names`], ADR 6358), because the survey steps over the dictionary with the
/// data; and where one of its images ends elsewhere than this reading ends it, or the survey never
/// lexed the stream, the whole stream is lexed.
///
/// Answers whether the names are the whole stream's: not where its data was refused, and not where
/// the decode stopped short of what the stream holds. A stream the survey lexed is one it read to
/// its end.
#[must_use]
fn read_stream_names(
    streams: Streams<'_>,
    id: Option<ObjectId>,
    object: &Object,
    into: &mut Names,
) -> bool {
    let Object::Stream(stream) = object else {
        return true;
    };
    let surveyed = id.and_then(|id| streams.lexed?.get(&id));
    if let Some(lexing) = surveyed
        && lexing.stepped_over.is_empty()
    {
        into.extend(lexing.names.iter().cloned());
        return true;
    }
    let document = streams.document;
    // not a repair: a decline — the caller is told the names were not read, and takes every entry
    // the stream could name as named.
    let Ok(decoded) = document.decoded_stream_data_reported(stream) else {
        return false;
    };
    let whole = !decoded.damage.is_some_and(pdf_syntax::Damage::stops_short);
    let data = decoded.data;
    if let Some(lexing) = surveyed
        && let Some(images) = image_dictionary_names(document, &data, &lexing.stepped_over)
    {
        into.extend(lexing.names.iter().cloned());
        into.extend(images);
        return whole;
    }
    let mut lexer = Lexer::new(&data);
    let mut image_at = None;
    while let Some(token) = lexer.next_token() {
        match token {
            Token::Name(name) => {
                into.insert(name);
            }
            Token::Keyword(b"BI") => image_at = Some(lexer.position()),
            Token::Keyword(b"ID") => {
                if let Some(at) = image_at.take() {
                    let scanned = pdf_model::inline_image::scan(
                        document,
                        &data,
                        at,
                        &Dictionary::new(),
                        true,
                    );
                    lexer.seek(scanned.resume);
                }
            }
            _ => {}
        }
    }
    whole
}

/// The names the dictionaries of a stream's inline images state, where the content survey stepped
/// over each image where [`read_stream_names`] would (ADR 6358); `None` where one ends elsewhere.
///
/// The survey's lexing holds every name outside the images and none inside, each image being
/// stepped over from where its `BI` ended to where the survey resumed. Each stretch is read here as
/// [`read_stream_names`] reads it from that place: its names up to `ID`, a later `BI` moving where
/// the image begins, then the same scan under the same empty resources for where the data ends.
/// Where every scan resumes where the survey did, the two readings meet the same tokens everywhere
/// else, so the survey's names and these are that function's whole answer.
fn image_dictionary_names(
    document: &Document,
    data: &[u8],
    stepped_over: &[(usize, usize)],
) -> Option<Names> {
    let mut names = Names::new();
    for &(from, to) in stepped_over {
        let mut lexer = Lexer::at(data, from);
        let mut image_at = from;
        loop {
            match lexer.next_token()? {
                Token::Name(name) => {
                    names.insert(name);
                }
                Token::Keyword(b"BI") => image_at = lexer.position(),
                Token::Keyword(b"ID") => break,
                _ => {}
            }
        }
        let scanned =
            pdf_model::inline_image::scan(document, data, image_at, &Dictionary::new(), true);
        if scanned.resume != to {
            return None;
        }
    }
    Some(names)
}

/// The document whose content streams' names are read, and what the content survey already found
/// lexing them where it has walked (ADR 6221).
#[derive(Debug, Clone, Copy)]
struct Streams<'d> {
    /// The document.
    document: &'d Document,
    /// [`crate::survey::Survey::lexed`], where a report has already walked the survey.
    lexed: Option<&'d BTreeMap<ObjectId, PartLexing>>,
}

/// The resources dictionaries and categories that are indirect objects of their own.
type Indirect = (BTreeMap<ObjectId, Names>, BTreeMap<ObjectId, Names>);

/// Finds them, with the names of every owner that reaches each.
///
/// **Two passes, and two is the whole answer rather than an approximation of it.**
/// [`inner_spot`] admits exactly two steps: a `/Resources` key under an owner makes a resources
/// dictionary, and a category key under one of those makes a category — everything below a
/// category's entries is an ordinary object again. So an owner's own value yields every resources
/// dictionary it names indirectly (and every category of one it states directly), and a second
/// pass over those yields the categories that were invisible until their dictionary was known.
/// Nothing a third pass could find exists.
///
/// This replaced a fixpoint that re-read every object of the file on every round; on
/// ISO 32000-2's own specification that was 110 000 fetches a round and most of what a report
/// asking for the exemption cost. A dictionary two owners share carries the union of their names,
/// which can only shrink the exempt set — the direction [`Exempt`] states.
fn indirect_dictionaries(
    objects: &[(ObjectId, Object)],
    owners: &BTreeMap<ObjectId, Names>,
) -> Indirect {
    let mut resources: BTreeMap<ObjectId, Names> = BTreeMap::new();
    let mut categories: BTreeMap<ObjectId, Names> = BTreeMap::new();
    for (id, object) in objects {
        let Some(names) = owners.get(id) else {
            continue;
        };
        note(
            objects,
            object,
            Spot::Elsewhere,
            Some(names),
            &mut resources,
            &mut categories,
        );
    }
    let found: Vec<(ObjectId, Names)> = resources
        .iter()
        .map(|(id, names)| (*id, names.clone()))
        .collect();
    for (id, names) in found {
        if let Some(object) = object_at(objects, id) {
            note(
                objects,
                object,
                Spot::Resources(&names),
                None,
                &mut resources,
                &mut categories,
            );
        }
    }
    (resources, categories)
}

/// One object of the shared population, found by number.
///
/// `Examination::objects` is built from the cross-reference table's ascending object numbers, so
/// it is sorted and a search costs a logarithm rather than a map of its own over a hundred
/// thousand entries.
fn object_at(objects: &[(ObjectId, Object)], id: ObjectId) -> Option<&Object> {
    // A reference names an object by its number and generation together, and one naming the
    // number at a generation the file does not define it at names nothing (ISO 32000-2
    // §7.3.10); the objects are in number order, one under each number.
    let at = objects
        .binary_search_by_key(&id.number, |(had, _)| had.number)
        .ok()
        .filter(|at| objects.get(*at).is_some_and(|(had, _)| *had == id))?;
    objects.get(at).map(|(_, object)| object)
}

/// The object that holds the value a reference to `named` leads to, among the shared population
/// (ISO 32000-2 §7.3.10's chains, `pdf_syntax::place_of`).
fn end_of(objects: &[(ObjectId, Object)], named: ObjectId) -> ObjectId {
    pdf_syntax::place_of(named, |id| {
        object_at(objects, id).cloned().unwrap_or(Object::Null)
    })
    .0
}

/// Records every indirect resources dictionary and category this value names.
fn note(
    objects: &[(ObjectId, Object)],
    object: &Object,
    spot: Spot<'_>,
    owner: Option<&Names>,
    resources: &mut BTreeMap<ObjectId, Names>,
    categories: &mut BTreeMap<ObjectId, Names>,
) {
    match object {
        Object::Array(items) => {
            for item in items.iter() {
                note(objects, item, Spot::Elsewhere, owner, resources, categories);
            }
        }
        Object::Dictionary(dict) => note_keys(objects, dict, spot, owner, resources, categories),
        Object::Stream(stream) => {
            note_keys(objects, &stream.dict, spot, owner, resources, categories);
        }
        _ => {}
    }
}

/// The same, for one dictionary's entries.
fn note_keys(
    objects: &[(ObjectId, Object)],
    dict: &Dictionary,
    spot: Spot<'_>,
    owner: Option<&Names>,
    resources: &mut BTreeMap<ObjectId, Names>,
    categories: &mut BTreeMap<ObjectId, Names>,
) {
    for (key, value) in dict.iter() {
        let inner = inner_spot(spot, owner, key.0.as_ref());
        match (inner, value) {
            (Spot::Resources(names), Object::Reference(id)) => {
                resources
                    .entry(end_of(objects, *id))
                    .or_default()
                    .extend(names.iter().cloned());
            }
            (Spot::Category(names), Object::Reference(id)) => {
                categories
                    .entry(end_of(objects, *id))
                    .or_default()
                    .extend(names.iter().cloned());
            }
            _ => note(objects, value, inner, owner, resources, categories),
        }
    }
}

/// Whether section 6.2.2's exemption narrows this requirement's population, for this target.
///
/// # The two carve-outs, and why they are read by clause rather than by row
///
/// Both parts exempt an unreferenced named resource from the part's requirements and then take
/// some of them back, and the two take back different sets:
///
/// - **ISO 19005-4 section 6.2.2** keeps its own four object-syntax subclauses, sections 6.1.6 to
///   6.1.9, in its published text.
/// - **ISO 19005-2 section 6.2.2** as published keeps nothing at all, and `TechNote 0010` A010
///   narrows it to the part's file-structure and implementation-limit subclauses, sections 6.1.2
///   to 6.1.13. `doc/todo/62` section 3 is why the two land together or not at all: part 2's
///   published sentence *without* A010 would withdraw failures this crate and the corpus agree
///   on, so A010 is what makes the exemption safe rather than a refinement to apply after it.
///
/// **Where the per-subclause reading of this function lives.** [`crate::withdrawal`] records, for
/// every subclause a row cites, whether the exemption can reach it at all — the carve-out keeps
/// it, a named resource can be its subject, nothing a resources dictionary names can be, or no
/// document can state a finding there — and its tests hold that reading against this function.
/// The single `else` arm below is right for the clause and says nothing about which of those four
/// a subclause is.
///
/// A carve-out stated as a range of *clauses* is honoured where a clause is known, which is here
/// and not inside a predicate: a row identifier says which rule a requirement is, and the
/// sentence being read says which part of the part it is in. `doc/todo/62` section 4's second
/// point asks for exactly this placement.
///
/// **Section 5.1 is kept for both parts**, and for two different reasons. For part 2 it is A010's
/// second sentence: an unreferenced resource is exempt from the part and shall still conform to
/// the base standard, which is what section 5.1 requires. For part 4 no clarification says so and
/// the published sentence reads wider; keeping it is the direction that withdraws nothing, and
/// nothing turns on it today because `conformance/adheres-to-the-base-standard` is
/// [`crate::Check::Unchecked`] in both parts — the residue `doc/todo/62` section 4's third point
/// names, and the one part of this work that could ever *add* a failure.
#[must_use]
pub fn exemption_narrows(clauses: Clauses, target: Target) -> bool {
    let (clause, kept) = match target.part() {
        Part::Two => (clauses.two, 2..=13),
        Part::Four => (clauses.four, 6..=9),
    };
    let Some(parts) = clause.map(components) else {
        // A requirement the target's part does not state is not judged at all; saying "not
        // narrowed" here keeps this function total rather than making its caller ask twice.
        return false;
    };
    // Section 5.1's base standard is kept for both parts, and so is a row citing a whole clause
    // — `6`, or `6.1` — because that covers the subclauses inside it, the carve-out's among
    // them: the exemption may not withdraw a finding it cannot place.
    let kept_whole = matches!(parts.as_slice(), [5, 1] | [6]) || parts.as_slice() == [6, 1];
    if kept_whole {
        return false;
    }
    if let [6, 1, subclause, ..] = parts.as_slice() {
        !kept.contains(subclause)
    } else {
        true
    }
}

/// A clause number's components — `"6.1.7.2"` as `[6, 1, 7, 2]` — and an empty reading for a
/// number that is not digits and dots.
///
/// **An annex is such a number, and rows of [`crate::table`] cite one** — three of them with a
/// predicate, at ISO 19005-2 Annex B.1, ISO 19005-4 Annex A.2 and ISO 19005-4 Annex B.2.2, and
/// the rest binding a processor. An empty reading falls outside
/// both carve-outs, so [`exemption_narrows`] answers *yes* for them — the exemption reaches an
/// annex — and that is what the two sentences say rather than an accident of the parser: each
/// exempts the resource from every requirement of the **document**, and a normative annex is part
/// of the document. [`crate::withdrawal`] records the answer for each of those three subclauses
/// beside the reason, which is where a reader should find it.
fn components(clause: &str) -> Vec<u32> {
    let mut out = Vec::new();
    for piece in clause.split('.') {
        let Ok(number) = piece.parse::<u32>() else {
            return Vec::new();
        };
        out.push(number);
    }
    out
}
