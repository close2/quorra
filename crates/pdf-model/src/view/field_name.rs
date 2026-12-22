//! §12.7.4.2's fully qualified field name kept as a link to its parent's, and the table from
//! names to widgets built over it (review 2496's B01, the owner's A1744, ADR 4657).
//!
//! ISO 32000-2 §12.7.4.2:
//!
//! > For a field with no parent, the partial and fully qualified names are the same. For a field
//! > that is the child of another field, the fully qualified name shall be formed by appending the
//! > child field's partial name to the parent's fully qualified name, separated by a PERIOD (2Eh)
//!
//! **The clause defines the name by its parent's, and this type keeps it that way.** Written out as
//! text for every field, a chain of `d` fields each naming itself by one long indirect string holds
//! `d²/2` copies of the string; held as a link to the parent's name, it holds one link per field,
//! and the text is made only where a caller asks for it (`Display`). No length or depth is bounded:
//! the clause states none, §12.7.4.1 forbids limiting the range of inheritance, and the walk that
//! builds these names is bounded by the file's own objects (ADR 2448).

use std::cmp::Ordering;
use std::collections::HashMap;
use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use pdf_syntax::ObjectId;

/// A field's fully qualified name (ISO 32000-2 §12.7.4.2): its parent's fully qualified name, if
/// it has a parent that is named, and its own partial name.
///
/// Compared, ordered and printed as the text the clause joins — partial names separated by a
/// PERIOD — so two names that join to the same text are the same name, however each was reached.
/// Cloning one is a reference count.
#[derive(Clone)]
pub struct QualifiedName(Arc<Link>);

/// One link of a [`QualifiedName`]: the parent's name and this field's partial name.
struct Link {
    /// The parent's fully qualified name; `None` for a name with no named parent.
    parent: Option<QualifiedName>,
    /// This field's partial name, Table 226's `/T` as text.
    partial: Arc<str>,
    /// The number of partial names joined, this one included.
    depth: usize,
    /// The bytes of the joined text.
    length: usize,
}

impl Drop for Link {
    /// Unlinks a chain from its leaf upwards in a loop, so that dropping a name as deep as a
    /// document makes it costs no recursion on the thread's stack.
    fn drop(&mut self) {
        let mut parent = self.parent.take();
        while let Some(QualifiedName(link)) = parent {
            parent = match Arc::try_unwrap(link) {
                Ok(mut link) => link.parent.take(),
                // Another name still holds the rest of the chain.
                Err(_) => None,
            };
        }
    }
}

impl QualifiedName {
    /// The name of a field with no named parent: its partial name alone.
    #[must_use]
    pub fn root(partial: impl Into<Arc<str>>) -> Self {
        let partial = partial.into();
        let length = partial.len();
        Self(Arc::new(Link {
            parent: None,
            partial,
            depth: 1,
            length,
        }))
    }

    /// The name of a child of this field whose partial name is `partial`.
    #[must_use]
    pub fn child(&self, partial: impl Into<Arc<str>>) -> Self {
        let partial = partial.into();
        // The PERIOD between the two, and the child's own bytes.
        let length = self
            .0
            .length
            .saturating_add(1)
            .saturating_add(partial.len());
        Self(Arc::new(Link {
            parent: Some(self.clone()),
            partial,
            depth: self.0.depth.saturating_add(1),
            length,
        }))
    }

    /// The name a text spells under §12.7.4.2, split into partial names at each PERIOD: "\[b]ecause
    /// the PERIOD is used as a separator for fully qualified names, a partial name shall not
    /// contain a PERIOD character".
    ///
    /// For a name given as text — by a host, a script, a submission's field list or a message from
    /// another process — where no field tree says where one partial name ends. It compares, orders
    /// and prints as `text` whichever way the text was split.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut partials = text.split('.');
        // not a repair: `split` yields at least one item, the whole text where it holds no
        //   PERIOD, so the default is never taken.
        let mut name = Self::root(partials.next().unwrap_or_default());
        for partial in partials {
            name = name.child(partial);
        }
        name
    }

    /// This field's own partial name, the last of the names joined.
    #[must_use]
    pub fn partial(&self) -> &str {
        &self.0.partial
    }

    /// The parent field's fully qualified name; `None` for a name with no named parent.
    #[must_use]
    pub fn parent(&self) -> Option<&Self> {
        self.0.parent.as_ref()
    }

    /// The length of the joined text in bytes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.length
    }

    /// Whether the joined text is empty: one partial name, of no characters.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.length == 0
    }

    /// The partial names from the top of the hierarchy down to this field's own.
    #[must_use]
    pub fn partials(&self) -> Vec<&str> {
        let mut partials = Vec::with_capacity(self.0.depth);
        let mut link = Some(self);
        while let Some(name) = link {
            partials.push(&*name.0.partial);
            link = name.parent();
        }
        partials.reverse();
        partials
    }

    /// Whether the joined text is `text`, compared from this field's own partial name upwards
    /// without making the text.
    #[must_use]
    pub fn eq_text(&self, text: &str) -> bool {
        if text.len() != self.len() {
            return false;
        }
        let mut rest = text;
        let mut link = Some(self);
        while let Some(name) = link {
            let Some(before) = rest.strip_suffix(&*name.0.partial) else {
                return false;
            };
            link = name.parent();
            rest = match link {
                Some(_) => match before.strip_suffix('.') {
                    Some(before) => before,
                    None => return false,
                },
                None => before,
            };
        }
        rest.is_empty()
    }

    /// The joined text's order against `text`'s, byte by byte as `str`'s own order compares.
    #[must_use]
    pub fn cmp_text(&self, text: &str) -> Ordering {
        joined_bytes(&self.partials(), false).cmp(text.bytes())
    }

    /// Whether this name's text begins with `ancestor` and a PERIOD: the test of a name below
    /// another in the hierarchy that text alone can make, which is what a name given as text asks
    /// (Table 241's "fully qualified name of a field", whose descendants Table 242 includes).
    #[must_use]
    pub fn is_below(&self, ancestor: &str) -> bool {
        if self.len() <= ancestor.len() {
            return false;
        }
        // Longer than the ancestor, so the text has a byte for each of the ancestor's and the
        // PERIOD's.
        let wanted = ancestor.bytes().chain(std::iter::once(b'.'));
        joined_bytes(&self.partials(), false)
            .zip(wanted)
            .all(|(have, want)| have == want)
    }
}

impl QualifiedName {
    /// Whether this name is `name` or a name below it: the fields a name given as text reaches
    /// (Table 242: "\[a]ll descendants of the specified fields in the field hierarchy").
    #[must_use]
    pub fn is_or_is_below(&self, name: &str) -> bool {
        self.eq_text(name) || self.is_below(name)
    }
}

/// The bytes of `partials` joined by PERIODs, preceded by one where `after_a_name` says the
/// first of them follows a name already written.
fn joined_bytes<'a>(partials: &'a [&'a str], after_a_name: bool) -> impl Iterator<Item = u8> + 'a {
    partials
        .iter()
        .enumerate()
        .flat_map(move |(index, partial)| {
            let period = (index > 0 || after_a_name).then_some(b'.');
            period.into_iter().chain(partial.bytes())
        })
}

impl Ord for QualifiedName {
    /// The order of the joined texts, which is the order a table keyed by the text kept.
    ///
    /// Two names that share a link share all the text above it, so the walk climbs both to the
    /// nearest link they share and compares only what lies below it: for a parent and its child,
    /// or two siblings, a few steps whatever the depth.
    fn cmp(&self, other: &Self) -> Ordering {
        if Arc::ptr_eq(&self.0, &other.0) {
            return Ordering::Equal;
        }
        let depth = |name: Option<&Self>| name.map_or(0, |name| name.0.depth);
        let (mut left, mut right) = (Some(self), Some(other));
        let (mut left_below, mut right_below) = (Vec::new(), Vec::new());
        loop {
            match (left, right) {
                (Some(a), Some(b)) if Arc::ptr_eq(&a.0, &b.0) => break,
                (Some(a), _) if depth(left) > depth(right) => {
                    left_below.push(&*a.0.partial);
                    left = a.parent();
                }
                (_, Some(b)) if depth(right) > depth(left) => {
                    right_below.push(&*b.0.partial);
                    right = b.parent();
                }
                (Some(a), Some(b)) => {
                    left_below.push(&*a.0.partial);
                    right_below.push(&*b.0.partial);
                    left = a.parent();
                    right = b.parent();
                }
                _ => break,
            }
        }
        left_below.reverse();
        right_below.reverse();
        let shared = left.is_some();
        joined_bytes(&left_below, shared).cmp(joined_bytes(&right_below, shared))
    }
}

impl PartialOrd for QualifiedName {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for QualifiedName {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.cmp(other) == Ordering::Equal
    }
}

impl Eq for QualifiedName {}

impl PartialEq<str> for QualifiedName {
    fn eq(&self, other: &str) -> bool {
        self.eq_text(other)
    }
}

impl PartialEq<&str> for QualifiedName {
    fn eq(&self, other: &&str) -> bool {
        self.eq_text(other)
    }
}

impl PartialEq<String> for QualifiedName {
    fn eq(&self, other: &String) -> bool {
        self.eq_text(other)
    }
}

impl PartialEq<QualifiedName> for str {
    fn eq(&self, other: &QualifiedName) -> bool {
        other.eq_text(self)
    }
}

impl PartialEq<QualifiedName> for &str {
    fn eq(&self, other: &QualifiedName) -> bool {
        other.eq_text(self)
    }
}

impl PartialEq<QualifiedName> for String {
    fn eq(&self, other: &QualifiedName) -> bool {
        other.eq_text(self)
    }
}

impl From<&str> for QualifiedName {
    /// [`QualifiedName::parse`].
    fn from(text: &str) -> Self {
        Self::parse(text)
    }
}

impl From<String> for QualifiedName {
    /// [`QualifiedName::parse`].
    fn from(text: String) -> Self {
        Self::parse(&text)
    }
}

/// What a call that addresses one field is given to name it: §12.7.4.2's fully qualified name as
/// text, split at each PERIOD as [`QualifiedName::parse`] splits it, or a name a field tree holds,
/// its links shared.
///
/// Both, because a host holding the name an answer gave it hands that name back and is not made
/// to write it out — on review 2496's B01 chain one name is 256 MiB of text — while a script, a
/// test or a person types a name as text (ADR 4933).
pub trait FieldAddress {
    /// The name this addresses.
    fn addressed(self) -> QualifiedName;
}

impl<T: AsRef<str>> FieldAddress for T {
    fn addressed(self) -> QualifiedName {
        QualifiedName::parse(self.as_ref())
    }
}

impl FieldAddress for QualifiedName {
    fn addressed(self) -> QualifiedName {
        self
    }
}

impl FieldAddress for &QualifiedName {
    fn addressed(self) -> QualifiedName {
        self.clone()
    }
}

impl fmt::Display for QualifiedName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, partial) in self.partials().into_iter().enumerate() {
            if index > 0 {
                formatter.write_str(".")?;
            }
            formatter.write_str(partial)?;
        }
        Ok(())
    }
}

impl fmt::Debug for QualifiedName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.to_string(), formatter)
    }
}

/// Names written as links, each link and each partial name once: what a process boundary carries
/// in place of a list of names' texts (ADR 4741).
///
/// A list of fields that each name themselves by joining every ancestor's partial name, written
/// out as text, holds `d²/2` partial names for a chain `d` deep — and B01's chain of 4096 fields,
/// each `/T` one 64 KiB string, about 512 GiB of them. Written as this table, it holds one link a
/// field and one copy of each partial name the names share: [`Self::place`] gives every link an
/// index after its parent's, so a reader rebuilds each name from names it has already rebuilt.
///
/// A link is recognised by its own address and a partial name by its text's, which is what the
/// field tree shares (`field_tree`'s memo hands one `/T` the same text wherever it is read), so
/// building the table compares no names at all. Two equal names that were built apart are two
/// links here, and still compare equal once rebuilt; the table holds every name it placed, so no
/// address it keys by can be reused while it lives.
#[derive(Clone, Default)]
pub struct NameLinks {
    /// Each placed link: the name it ends, its parent's index and its partial name's index.
    links: Vec<(QualifiedName, Option<usize>, usize)>,
    /// Each distinct partial name, in the order first placed.
    partials: Vec<Arc<str>>,
    /// The index in `links` of each placed link, keyed by the link's address.
    link_at: HashMap<usize, usize>,
    /// The index in `partials` of each placed partial name, keyed by its text's address.
    partial_at: HashMap<usize, usize>,
}

impl NameLinks {
    /// An empty table.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The index of `name`'s own link, placing it — and every ancestor link not yet placed, each
    /// before its child — if it is not there already.
    ///
    /// The work is one step per link placed and one for the placed link the climb stops at, so a
    /// whole list of names costs the number of distinct links among them, whatever their depth.
    pub fn place(&mut self, name: &QualifiedName) -> usize {
        let mut unplaced = Vec::new();
        let mut link = Some(name);
        let mut parent = None;
        while let Some(at) = link {
            if let Some(&index) = self.link_at.get(&Arc::as_ptr(&at.0).addr()) {
                parent = Some(index);
                break;
            }
            unplaced.push(at);
            link = at.parent();
        }
        for at in unplaced.into_iter().rev() {
            let partial = self.place_partial(&at.0.partial);
            let index = self.links.len();
            self.links.push((at.clone(), parent, partial));
            self.link_at.insert(Arc::as_ptr(&at.0).addr(), index);
            parent = Some(index);
        }
        // not a repair: the climb either stopped at a placed link or placed `name`'s own last, so
        //   `parent` is `name`'s index and is never `None` here.
        parent.unwrap_or_default()
    }

    /// The index of one partial name's text, placing it if it is not there already.
    fn place_partial(&mut self, partial: &Arc<str>) -> usize {
        let address = Arc::as_ptr(partial).addr();
        if let Some(&index) = self.partial_at.get(&address) {
            return index;
        }
        let index = self.partials.len();
        self.partials.push(Arc::clone(partial));
        self.partial_at.insert(address, index);
        index
    }

    /// Every placed link as its parent's index — always below the link's own — and its partial
    /// name's index into [`Self::partials`], in the order placed.
    pub fn links(&self) -> impl ExactSizeIterator<Item = (Option<usize>, usize)> + '_ {
        self.links
            .iter()
            .map(|&(_, parent, partial)| (parent, partial))
    }

    /// Every distinct partial name, in the order placed.
    pub fn partials(&self) -> impl ExactSizeIterator<Item = &str> + '_ {
        self.partials.iter().map(|partial| &**partial)
    }

    /// The link at `index`, as [`Self::links`] hands each out.
    #[must_use]
    pub fn link(&self, index: usize) -> Option<(Option<usize>, usize)> {
        self.links
            .get(index)
            .map(|&(_, parent, partial)| (parent, partial))
    }

    /// The partial name at `index`, as [`Self::partials`] hands each out.
    #[must_use]
    pub fn partial(&self, index: usize) -> Option<&str> {
        self.partials.get(index).map(|partial| &**partial)
    }

    /// The name the link at `index` ends.
    #[must_use]
    pub fn name(&self, index: usize) -> Option<&QualifiedName> {
        self.links.get(index).map(|(name, _, _)| name)
    }

    /// The number of links placed.
    #[must_use]
    pub fn len(&self) -> usize {
        self.links.len()
    }

    /// Whether no link is placed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.links.is_empty()
    }
}

/// The counts: a name's text is what this table exists not to write.
impl fmt::Debug for NameLinks {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NameLinks")
            .field("links", &self.links.len())
            .field("partials", &self.partials.len())
            .finish_non_exhaustive()
    }
}

/// Rebuilds names written as [`NameLinks`]' links: each link's parent from the links rebuilt before
/// it, so a reader holds one link a name and shares each partial name's text as the writer did.
#[derive(Debug, Clone, Default)]
pub struct NameLinksReader {
    /// The partial names, as written.
    partials: Vec<Arc<str>>,
    /// The names rebuilt so far.
    names: Vec<QualifiedName>,
}

/// Why a link could not be rebuilt: it named an entry not written before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{what} names entry {index} of the {held} written before it")]
pub struct UnwrittenLink {
    /// Which index it was: a link's parent, a link's partial name, or a name's own link.
    pub what: &'static str,
    /// The index stated.
    pub index: usize,
    /// How many entries that table held when it was read.
    pub held: usize,
}

impl NameLinksReader {
    /// A reader holding `partials`, the texts [`NameLinks::partials`] wrote.
    #[must_use]
    pub fn new(partials: Vec<Arc<str>>) -> Self {
        Self {
            partials,
            names: Vec::new(),
        }
    }

    /// Rebuilds the next link from its parent's index and its partial name's.
    ///
    /// # Errors
    ///
    /// [`UnwrittenLink`] where either index names an entry not read before it — a parent's index
    /// must be below the link's own, which is what makes a cycle impossible to state.
    pub fn push(&mut self, parent: Option<usize>, partial: usize) -> Result<(), UnwrittenLink> {
        let text = self.partials.get(partial).ok_or(UnwrittenLink {
            what: "a field name's partial name",
            index: partial,
            held: self.partials.len(),
        })?;
        let name = match parent {
            None => QualifiedName::root(Arc::clone(text)),
            Some(parent) => self
                .names
                .get(parent)
                .ok_or(UnwrittenLink {
                    what: "a field name's parent link",
                    index: parent,
                    held: self.names.len(),
                })?
                .child(Arc::clone(text)),
        };
        self.names.push(name);
        Ok(())
    }

    /// The name the link at `index` ends.
    ///
    /// # Errors
    ///
    /// [`UnwrittenLink`] where no link of that index was read.
    pub fn name(&self, index: usize) -> Result<QualifiedName, UnwrittenLink> {
        self.names.get(index).cloned().ok_or(UnwrittenLink {
            what: "a field's name link",
            index,
            held: self.names.len(),
        })
    }
}

/// Every field's fully qualified name and the widget annotations under it, in the order of the
/// names' text.
///
/// Sorted once when made, so a lookup by text is a binary search and an iteration visits the
/// names in the order a map keyed by the text would.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct FieldTable {
    entries: Vec<(QualifiedName, Vec<ObjectId>)>,
}

/// One entry of a [`FieldTable`] as its iterators hand it out.
type Entry<'a> = (&'a QualifiedName, &'a Vec<ObjectId>);

/// [`FieldTable`]'s borrowing iterator.
pub type FieldTableIter<'a> = std::iter::Map<
    std::slice::Iter<'a, (QualifiedName, Vec<ObjectId>)>,
    fn(&'a (QualifiedName, Vec<ObjectId>)) -> Entry<'a>,
>;

impl FieldTable {
    /// The table of `leaves`, each a widget and its field's name in the order the walk reached
    /// them: names that join to the same text become one entry, its widgets in that order.
    pub(crate) fn from_leaves(mut leaves: Vec<(QualifiedName, ObjectId)>) -> Self {
        // Stable, so one name's widgets keep the order the walk reached them in.
        leaves.sort_by(|left, right| left.0.cmp(&right.0));
        let mut entries: Vec<(QualifiedName, Vec<ObjectId>)> = Vec::new();
        for (name, widget) in leaves {
            match entries.last_mut() {
                Some((last, widgets)) if *last == name => widgets.push(widget),
                _ => entries.push((name, vec![widget])),
            }
        }
        Self { entries }
    }

    /// The widgets of the field whose fully qualified name is `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Vec<ObjectId>> {
        self.position(name).map(|index| &self.entries[index].1)
    }

    /// The entry of the field whose fully qualified name is `name`.
    #[must_use]
    pub fn get_key_value(&self, name: &str) -> Option<Entry<'_>> {
        self.position(name).map(|index| {
            let (name, widgets) = &self.entries[index];
            (name, widgets)
        })
    }

    /// The widgets of the field named `name`, looked up by the name itself rather than its text.
    #[must_use]
    pub fn widgets_of(&self, name: &QualifiedName) -> Option<&Vec<ObjectId>> {
        // not a repair: a name no field holds is the lookup's answer, not a value replaced.
        let index = self
            .entries
            .binary_search_by(|(key, _)| key.cmp(name))
            .ok()?;
        Some(&self.entries[index].1)
    }

    /// Whether a field's fully qualified name is `name`.
    #[must_use]
    pub fn contains_key(&self, name: &str) -> bool {
        self.position(name).is_some()
    }

    /// Where `name`'s entry is.
    fn position(&self, name: &str) -> Option<usize> {
        // not a repair: a name no field holds is the lookup's answer, not a value replaced.
        self.entries
            .binary_search_by(|(key, _)| key.cmp_text(name))
            .ok()
    }

    /// Every entry, in the order of the names' text.
    pub fn iter(&self) -> FieldTableIter<'_> {
        self.entries.iter().map(|(name, widgets)| (name, widgets))
    }

    /// Every name, in order.
    pub fn keys(&self) -> impl DoubleEndedIterator<Item = &QualifiedName> + ExactSizeIterator {
        self.entries.iter().map(|(name, _)| name)
    }

    /// Every field's widgets, in the order of the names.
    pub fn values(&self) -> impl DoubleEndedIterator<Item = &Vec<ObjectId>> + ExactSizeIterator {
        self.entries.iter().map(|(_, widgets)| widgets)
    }

    /// The number of fields.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the table names no field.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Every entry whose name is below `name`'s — whose text begins with `name` and a PERIOD — in
    /// order: one contiguous run of the table, found by a binary search.
    pub fn below<'a>(&'a self, name: &'a str) -> impl Iterator<Item = Entry<'a>> + 'a {
        self.entries[self.run_below(name)]
            .iter()
            .map(|(key, widgets)| (key, widgets))
    }

    /// Where the entries whose names are below `name` are.
    fn run_below(&self, name: &str) -> Range<usize> {
        // Every text beginning `name.` sorts from `name.` itself to before `name/`, the solidus
        // being the byte after the PERIOD, and no other text sorts between those two.
        let before = |last: u8| {
            self.entries.partition_point(|(key, _)| {
                joined_bytes(&key.partials(), false).cmp(name.bytes().chain(std::iter::once(last)))
                    == Ordering::Less
            })
        };
        before(b'.')..before(b'/')
    }

    /// The position of every entry named by one of `names` or below one, each once and in order
    /// ([`QualifiedName::is_or_is_below`], asked of every name at once).
    ///
    /// Each name is a binary search and the runs found are walked once, however many names reach
    /// one entry: the names are a document's or a script's to write, and so is the table.
    pub(crate) fn at_or_below<'n>(&self, names: impl IntoIterator<Item = &'n str>) -> Vec<usize> {
        let mut runs: Vec<Range<usize>> = Vec::new();
        for name in names {
            if let Some(at) = self.position(name) {
                runs.push(at..at.saturating_add(1));
            }
            runs.push(self.run_below(name));
        }
        runs.sort_unstable_by_key(|run| run.start);
        let mut walked = 0;
        runs.into_iter()
            .flat_map(|run| {
                let from = run.start.max(walked);
                walked = walked.max(run.end);
                from..run.end
            })
            .collect()
    }

    /// The field whose widgets include `widget`, the first in the order of the names where more
    /// than one does; `None` for a widget no field of this table reaches.
    #[must_use]
    pub fn field_of(&self, widget: ObjectId) -> Option<Entry<'_>> {
        self.iter().find(|(_, widgets)| widgets.contains(&widget))
    }

    /// The entry at `index` in the order of the names.
    pub(crate) fn entry(&self, index: usize) -> Option<&(QualifiedName, Vec<ObjectId>)> {
        self.entries.get(index)
    }
}

/// A table from names given as text, each read as one partial name — which compares, orders and
/// prints as the text does — for a caller holding names and not a document's tree.
impl FromIterator<(String, Vec<ObjectId>)> for FieldTable {
    fn from_iter<I: IntoIterator<Item = (String, Vec<ObjectId>)>>(texts: I) -> Self {
        let mut named: Vec<(QualifiedName, Vec<ObjectId>)> = texts
            .into_iter()
            .map(|(name, widgets)| (QualifiedName::root(Arc::from(name)), widgets))
            .collect();
        named.sort_by(|left, right| left.0.cmp(&right.0));
        let mut entries: Vec<(QualifiedName, Vec<ObjectId>)> = Vec::new();
        for (name, widgets) in named {
            match entries.last_mut() {
                Some((last, held)) if *last == name => held.extend(widgets),
                _ => entries.push((name, widgets)),
            }
        }
        Self { entries }
    }
}

impl std::ops::Index<&str> for FieldTable {
    type Output = Vec<ObjectId>;

    /// The widgets of the field named `name`, as a map's index gives them.
    ///
    /// # Panics
    ///
    /// Where no field is named `name`; [`FieldTable::get`] is the lookup that may find none.
    #[expect(
        clippy::panic,
        reason = "`Index`'s contract, as a map's: the fallible lookup is `get`"
    )]
    fn index(&self, name: &str) -> &Self::Output {
        // not a repair: a name no field holds panics, as `Index` does for a map; nothing is replaced.
        self.get(name)
            .unwrap_or_else(|| panic!("no field is named {name:?}"))
    }
}

impl fmt::Debug for FieldTable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_map().entries(self.iter()).finish()
    }
}

impl<'a> IntoIterator for &'a FieldTable {
    type Item = Entry<'a>;
    type IntoIter = FieldTableIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl IntoIterator for FieldTable {
    type Item = (QualifiedName, Vec<ObjectId>);
    type IntoIter = std::vec::IntoIter<(QualifiedName, Vec<ObjectId>)>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The run a name reaches is what asking every entry finds, for names that sort around the
    /// PERIOD, names nested in one another and names no field has.
    #[test]
    fn names_reach_the_entries_at_and_below_them_once_each() {
        let texts = [
            "a", "a b.c", "a-b", "a.", "a.b", "a.b.c", "a.b/c", "a/b", "ab", "b", "b.a.c", "c.d",
        ];
        let table: FieldTable = texts
            .iter()
            .map(|text| ((*text).to_owned(), Vec::new()))
            .collect();
        for names in [
            vec![],
            vec!["a"],
            vec!["a.b"],
            vec!["b"],
            vec!["none"],
            vec![""],
            vec!["a.b", "a", "a.b.c", "a"],
            vec!["c", "b.a", "a b"],
        ] {
            let asked: Vec<usize> = table
                .keys()
                .enumerate()
                .filter(|(_, key)| names.iter().any(|name| key.is_or_is_below(name)))
                .map(|(index, _)| index)
                .collect();
            assert_eq!(table.at_or_below(names.iter().copied()), asked, "{names:?}");
        }
    }

    fn name(partials: &[&str]) -> QualifiedName {
        let mut iter = partials.iter();
        let first = QualifiedName::root(Arc::from(*iter.next().expect("one partial at least")));
        iter.fold(first, |name, partial| name.child(Arc::from(*partial)))
    }

    /// The order is the joined text's: a parent before its child, `a.b` after `a` and before `a0`
    /// (PERIOD is 2Eh, below `0`), and a partial holding a PERIOD the same name as two partials.
    #[test]
    fn names_order_and_compare_as_their_joined_text() {
        let texts = ["a", "a.b", "a0", ".a", "", "a.b.c", "b", "a.a"];
        let mut names: Vec<QualifiedName> = vec![
            name(&["a"]),
            name(&["a", "b"]),
            name(&["a0"]),
            name(&["", "a"]),
            name(&[""]),
            name(&["a", "b", "c"]),
            name(&["b"]),
            name(&["a", "a"]),
        ];
        let mut sorted_texts = texts.to_vec();
        sorted_texts.sort_unstable();
        names.sort();
        let printed: Vec<String> = names.iter().map(ToString::to_string).collect();
        assert_eq!(printed, sorted_texts);
        assert_eq!(name(&["a.b"]), name(&["a", "b"]));
        assert!(name(&["a", "b"]).eq_text("a.b"));
        assert!(!name(&["a", "b"]).eq_text("ab."));
        assert!(name(&["a", "b", "c"]).is_below("a"));
        assert!(!name(&["a", "b"]).is_below("a.b"));
        assert!(name(&["a.b", "c"]).is_below("a"));
        assert_eq!(name(&["a", "b"]).cmp_text("a.b"), Ordering::Equal);
    }

    /// Names reaching one widget twice merge, and a lookup by text finds a name made of links.
    #[test]
    fn a_table_merges_equal_text_and_finds_it_by_text() {
        let widget = |number| ObjectId::new(number, 0);
        let table = FieldTable::from_leaves(vec![
            (name(&["b"]), widget(1)),
            (name(&["a", "b"]), widget(2)),
            (name(&["a.b"]), widget(3)),
        ]);
        assert_eq!(table.len(), 2);
        assert_eq!(table.get("a.b"), Some(&vec![widget(2), widget(3)]));
        assert_eq!(table.get("b"), Some(&vec![widget(1)]));
        assert!(table.get("a").is_none());
    }

    /// §12.7.4.2: "\[b]ecause the PERIOD is used as a separator for fully qualified names, a
    /// partial name shall not contain a PERIOD character", so a name given as text is split at
    /// each one; it is the same name as the tree's, however the tree's partial names lie.
    #[test]
    fn a_name_given_as_text_is_split_at_each_period() {
        let parsed = QualifiedName::parse("a.b.c");
        assert_eq!(parsed.partials(), ["a", "b", "c"]);
        assert_eq!(parsed.partial(), "c");
        assert_eq!(parsed, name(&["a.b", "c"]));
        assert_eq!(QualifiedName::parse("").partials(), [""]);
        assert_eq!(QualifiedName::parse("a.").partials(), ["a", ""]);
        assert_eq!("a.b.c", parsed);
        assert_eq!(parsed, "a.b.c");
        assert_eq!(QualifiedName::root("a").child("b").to_string(), "a.b");
    }

    /// A chain's names placed as links hold each link and each shared partial name once, parents
    /// before children, and rebuild to the same names (ADR 4741).
    #[test]
    fn names_placed_as_links_hold_each_link_once_and_rebuild_equal() {
        let shared: Arc<str> = Arc::from("x".repeat(64));
        let mut chain = vec![QualifiedName::root(Arc::clone(&shared))];
        for _ in 1..100 {
            let next = chain[chain.len() - 1].child(Arc::clone(&shared));
            chain.push(next);
        }
        let sibling = chain[49].child(Arc::from("other"));
        let mut links = NameLinks::new();
        let mut places: Vec<usize> = chain.iter().rev().map(|name| links.place(name)).collect();
        places.push(links.place(&sibling));
        assert_eq!(
            links.len(),
            101,
            "one link a name, the sibling's own one more"
        );
        assert_eq!(
            links.partials().count(),
            2,
            "the shared text once, and the sibling's"
        );
        assert!(
            links
                .links()
                .enumerate()
                .all(|(index, (parent, _))| parent.is_none_or(|parent| parent < index)),
            "every parent is placed before its child"
        );
        let mut reader = NameLinksReader::new(links.partials().map(Arc::from).collect());
        for (parent, partial) in links.links() {
            reader.push(parent, partial).expect("written by the table");
        }
        for (name, place) in chain.iter().rev().chain([&sibling]).zip(places) {
            assert_eq!(&reader.name(place).expect("placed"), name);
        }
        assert_eq!(
            reader.push(Some(500), 0),
            Err(UnwrittenLink {
                what: "a field name's parent link",
                index: 500,
                held: 101
            }),
            "a parent not yet written is refused"
        );
    }

    /// ADR 4926's bounded name: whole where it fits, else the partial names nearest the field
    /// after an ellipsis, and a `/TU` or own partial name past the bound cut at a character.
    #[test]
    fn a_name_shown_within_a_bound_keeps_the_levels_nearest_the_field() {
        use super::super::FieldName;
        let shown = |qualified: QualifiedName, alternative: Option<&str>, bytes: usize| {
            FieldName {
                qualified,
                alternative: alternative.map(str::to_owned),
            }
            .shown_within(bytes)
            .into_owned()
        };
        let three = || name(&["alpha", "b", "total"]);
        assert_eq!(shown(three(), None, 13), "alpha.b.total");
        assert_eq!(shown(three(), None, 9), "\u{2026}.total");
        assert_eq!(shown(three(), None, 12), "\u{2026}.b.total");
        assert_eq!(shown(name(&["a", "total"]), None, 6), "tot\u{2026}");
        assert_eq!(shown(name(&["é", "é"]), None, 4), "\u{2026}");
        assert_eq!(shown(name(&["a"]), Some("Total due"), 9), "Total due");
        assert_eq!(shown(name(&["a"]), Some("Total due"), 8), "Total\u{2026}");
        assert_eq!(shown(name(&["a"]), Some("ééé"), 5), "é\u{2026}");
        assert_eq!(shown(name(&["a", "b"]), None, 2), "");
        // B01's chain: 4096 levels of one 64 KiB partial name, about 256 MiB written whole.
        let partial: Arc<str> = Arc::from("a".repeat(64 << 10));
        let deep = (1..4096).fold(QualifiedName::root(Arc::clone(&partial)), |name, _| {
            name.child(Arc::clone(&partial))
        });
        let shown = FieldName {
            qualified: deep,
            alternative: None,
        };
        assert_eq!(shown.shown_within(1024).len(), 1024);
    }
}
