//! ISO 32000-2 §12.3.3's document outline.
//!
//! The outline — bookmarks, to most people — is "a tree-structured hierarchy of outline items
//! … which serve as a visual table of contents to display the document's structure to the
//! user". `CLAUDE.md` names it in scope, and 176 of the 974 corpus documents have one.
//!
//! # A tree written as four linked lists
//!
//! The clause does not store children in an array. Each level is a doubly-linked list threaded
//! through `/Prev` and `/Next`, entered by the parent's `/First` and `/Last`, and every item
//! points back at its `/Parent`:
//!
//! > The items at each level of the hierarchy form a linked list, chained together through
//! > their Prev and Next entries and accessed through the First and Last entries in the parent
//! > item (or in the outline dictionary in the case of top-level items).
//!
//! Six references per item, all indirect, all writable by a producer that got one of them
//! wrong — so this module follows `/First` and `/Next` only, bounds the walk, and refuses to
//! visit an object twice. `/Prev`, `/Last` and `/Parent` are redundant with what it already
//! has; reading them could only disagree.
//!
//! # What is here and what is not
//!
//! An outline is a *panel*, which `viewer_ui::chrome` draws. What the module answers is the
//! whole hierarchy — the panel reads it through `viewer_core::Query::Outline` — plus the question
//! a viewer *without* a panel can still ask: **which item covers the page being shown**, which is
//! [`Outline::section_at`], and which is what the title bar uses.

use std::collections::BTreeMap;

use pdf_syntax::{Dictionary, Document, Object, ObjectId};

use crate::destination::Destination;
use crate::displayed_text::DisplayedText;
use crate::page::Pages;

/// Deepest nesting followed.
///
/// A table of contents nests as deep as a book has heading levels. Anything approaching this
/// is malformed, and the visited set below already catches the cycle case — this bounds the
/// stack.
const MAX_DEPTH: usize = 32;

/// Most items read from one document.
///
/// A bound on the work a malformed file can ask for, in the same spirit as the page tree's.
/// The largest outline in the corpus is two orders of magnitude below it.
const MAX_ITEMS: usize = 1 << 16;

/// One entry in the outline.
///
/// `PartialEq` because an outline crosses a process boundary — `viewer_confined::Reply::Outline`
/// — and a transport whose round trip cannot be asserted is a transport nobody has checked.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// The item's own object, which is how a caller asks for it to be *activated*.
    ///
    /// §12.3.3: "\[c]licking the text of any visible item activates the item, causing the
    /// interactive PDF processor to jump to a destination or trigger an action associated with
    /// the item." [`Self::destination`] is the first half; the second is `/A`, which may be any
    /// of §12.6's types and a `/Next` chain of them — so what a caller needs is not a payload
    /// but a *name* for the thing to activate, and the object is it. Every item is reached
    /// through an indirect reference, which Table 151 requires of `/First`, `/Next` and `/Last`
    /// alike, so this is always known.
    pub id: ObjectId,
    /// Table 151's `/Title`, "\[t]he text that shall be displayed on the screen for this item".
    ///
    /// A *text string*, so §7.9.2.2's three encodings apply and `pdf_syntax::text_string`
    /// decodes it — the same route a page label's prefix and a field's value take.
    pub title: String,
    /// The languages §7.9.2.2.2's escape sequences state inside [`Self::title`], each with the
    /// byte offset in the decoded title from which it governs; empty where the title states
    /// none, and then the title is in [`Outline::language`].
    ///
    /// > Escape sequences may appear anywhere in a Unicode text string to indicate the language
    /// > in which subsequent text shall be written.
    ///
    /// The decoding removes the sequences, so they are kept here rather than lost with them: an
    /// escape overrides the catalog's `/Lang` from where it stands (§14.9.2.1's hierarchy puts
    /// the escape innermost), and a panel row says which language its title is in (ADR 3633).
    pub title_languages: Vec<(usize, String)>,
    /// Where the item goes: its `/Dest`, or the destination of a go-to action in its `/A` —
    /// `/SD` where it names one, `/D` otherwise (Table 202).
    ///
    /// Table 151 makes those mutually exclusive — `/Dest` "shall not be present if an A entry
    /// is present" — so a file writing both has said something the clause forbids, and `/Dest`
    /// wins here because it is the older and simpler statement of the same thing.
    pub destination: Option<Destination>,
    /// Whether the item is open, from the sign of `/Count`.
    ///
    /// "If the outline item is open, Count is the sum of the number of visible descendent
    /// outline items at all levels… If the outline item is closed, Count is negative". An item
    /// with no descendants states no `/Count` and is neither; it reads as closed, which is
    /// what a leaf looks like on a screen.
    pub open: bool,
    /// Table 152's bit 1: display the item in italic.
    pub italic: bool,
    /// Table 152's bit 2: display the item in bold.
    pub bold: bool,
    /// Table 151's `/C`, "the components in the `DeviceRGB` colour space of the colour that
    /// shall be used for the outline entry's text. Default value: [0.0 0.0 0.0]."
    pub colour: [f32; 3],
    /// The item's immediate children, in the order the linked list holds them.
    pub children: Vec<Item>,
}

/// A document's outline, read once.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outline {
    /// The top-level items.
    pub items: Vec<Item>,
    /// The outline dictionary's own `/Count`, where it states one.
    ///
    /// Kept as the file wrote it rather than as a computed value, because the clause defines
    /// it by an algorithm this module can run — so the two can be compared, which is the only
    /// way to find out whether a producer ran it too.
    pub stated_count: Option<i64>,
    /// The language the item titles are in: the catalog's `/Lang`, where the document has an
    /// outline and states one.
    ///
    /// ISO 32000-2 §14.9.2.1 extends the catalog's language past the content streams:
    ///
    /// > This applies to both content within content streams and any text strings, including
    /// > text strings not included in the structure hierarchy such as, for example, entries in
    /// > metadata, outline entries and names for optional content groups.
    ///
    /// So a panel presenting the titles to a screen reader says which language they are in,
    /// rather than leaving the desktop's to be assumed.
    pub language: Option<String>,
}

impl Outline {
    /// Reads the catalog's `/Outlines`, which most documents do not have.
    ///
    /// An absent entry is a document with no outline, not a defect, and produces an empty
    /// outline rather than an error.
    #[must_use]
    pub fn read(document: &Document, pages: &Pages<'_>) -> Self {
        let Ok(catalog) = document.catalog() else {
            return Self::default();
        };
        let root = document.get_key(&catalog, "Outlines");
        let Some(root) = root.as_dict() else {
            return Self::default();
        };
        let mut reading = Reading {
            visited: std::collections::BTreeSet::new(),
            budget: MAX_ITEMS,
            // One allowance on the titles' bytes for the whole outline: a `/Title` may name one
            // string every item shares (review 2497, D06; ADR 4455).
            text: DisplayedText::new(),
        };
        let items = level(document, pages, root, 0, &mut reading);
        let _ = reading.text.end(document);
        Self {
            items,
            stated_count: document.integer_key(root, "Count"),
            language: crate::structure::document_language(document),
        }
    }

    /// Whether the document states an outline at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The visible-item count §12.3.3 defines, run over what was read.
    ///
    /// The clause states this as an algorithm rather than as a number, which is what makes it
    /// checkable:
    ///
    /// > Step 1. Initialize Count to zero. Step 2. Add to Count the number of immediate
    /// > children. During repetitions of this step, update only the Count of the original
    /// > outline item. Step 3. For each of those immediate children whose Count is positive and
    /// > non-zero, repeat steps 2 and 3.
    ///
    /// "\[T]hose immediate children whose Count is positive" are the *open* ones, so this counts
    /// every item reachable without opening anything that is closed. A file states the same
    /// number in its outline dictionary, and the two agreeing is the file agreeing with itself.
    #[must_use]
    pub fn visible_count(&self) -> usize {
        fn walk(items: &[Item]) -> usize {
            items.iter().fold(items.len(), |total, item| {
                if item.open {
                    total.saturating_add(walk(&item.children))
                } else {
                    total
                }
            })
        }
        walk(&self.items)
    }

    /// The title of the innermost item covering a page, or `None`.
    ///
    /// The question a viewer with no outline panel can still answer: *where in the document am
    /// I*. An item covers a page when its destination names that page or an earlier one and no
    /// later item does — which is the reading order of a table of contents, and it is a
    /// property of the outline rather than a rule the clause states, so it is a **documented
    /// choice**: §12.3.3 describes a panel a person clicks, and says nothing about mapping a
    /// page back to an item.
    ///
    /// Items with no resolvable destination are skipped rather than treated as covering
    /// nothing, because a heading whose link is broken still names the section that follows it.
    #[must_use]
    pub fn section_at(&self, document: &Document, pages: &Pages<'_>, index: usize) -> Option<&str> {
        // **One walk of the page tree for the whole outline, rather than one per item.**
        // `Pages::index_of` cannot skip a subtree, so resolving every item's destination
        // separately is quadratic in the document: ISO 32000-2's 988 items over its 1023 pages
        // cost 344 ms, on a path a person takes by pressing an arrow key. See `Pages::indices`.
        self.section_at_with(document, &pages.indices(), index)
    }

    /// [`Self::section_at`], against a page index the caller already holds.
    ///
    /// **The walk this saves is the largest single item in a large document's open**, which is
    /// why the two are separate: [`Pages::indices`] resolves every node of §7.7.3's tree, and on
    /// ISO 32000-2 — 1023 pages — that is about six milliseconds and more than a third of what
    /// opening the document costs. `pdf_syntax::Document` is immutable, so the map is a function
    /// of the file and is the same map on every page turn; a caller that keeps it pays the walk
    /// once for the life of the document instead of once per turn (ADR 0890).
    #[must_use]
    pub fn section_at_with(
        &self,
        document: &Document,
        indices: &BTreeMap<ObjectId, usize>,
        index: usize,
    ) -> Option<&str> {
        // The title is borrowed from `self`, so the walk is the same as `Sections::read`'s and
        // keeps its title rather than a copy.
        fn walk<'a>(
            items: &'a [Item],
            document: &Document,
            indices: &BTreeMap<ObjectId, usize>,
            index: usize,
            best: &mut Option<(usize, &'a str)>,
        ) {
            for item in items {
                if let Some(page) = item
                    .destination
                    .and_then(|destination| destination.page_index_with(document, indices))
                    && page <= index
                    && best.is_none_or(|(at, _)| page >= at)
                {
                    *best = Some((page, item.title.as_str()));
                }
                walk(&item.children, document, indices, index, best);
            }
        }
        let mut best = None;
        walk(&self.items, document, indices, index, &mut best);
        best.map(|(_, title)| title)
    }

    /// These items without the ones that lead to a page of `gone`, each page by its index in `indices`.
    ///
    /// One with others under it that stay is kept and leads nowhere: what it is called is still the
    /// heading of what follows it.
    pub(crate) fn without(
        &self,
        document: &Document,
        indices: &BTreeMap<ObjectId, usize>,
        gone: &std::collections::BTreeSet<usize>,
    ) -> Self {
        fn kept(
            items: &[Item],
            document: &Document,
            indices: &BTreeMap<ObjectId, usize>,
            gone: &std::collections::BTreeSet<usize>,
        ) -> Vec<Item> {
            let mut kept_items = Vec::with_capacity(items.len());
            for item in items {
                let children = kept(&item.children, document, indices, gone);
                let leads_there = item
                    .destination
                    .and_then(|destination| destination.page_index_with(document, indices))
                    .is_some_and(|index| gone.contains(&index));
                if leads_there && children.is_empty() {
                    continue;
                }
                kept_items.push(Item {
                    destination: item.destination.filter(|_| !leads_there),
                    children,
                    ..item.clone()
                });
            }
            kept_items
        }
        Self {
            items: kept(&self.items, document, indices, gone),
            ..self.clone()
        }
    }

    /// Every item's page resolved once, for [`Sections::at`] to answer each page turn by a
    /// lookup.
    ///
    /// [`Self::section_at_with`] resolves the destination of every item, each a name looked up in
    /// `/Dests` or a name tree, and a viewer asks it on every turn; 65 536 items naming
    /// destinations made each turn as dear as the outline (review 2497, D11; review 2498, R07).
    /// The answer is a function of the file, so a caller that keeps a `Sections` beside the
    /// outline and the page index pays the resolution once. ADR 4460.
    #[must_use]
    pub fn sections(&self, document: &Document, indices: &BTreeMap<ObjectId, usize>) -> Sections {
        fn walk(
            items: &[Item],
            document: &Document,
            indices: &BTreeMap<ObjectId, usize>,
            by_page: &mut BTreeMap<usize, String>,
        ) {
            for item in items {
                if let Some(page) = item
                    .destination
                    .and_then(|destination| destination.page_index_with(document, indices))
                {
                    // The later item in reading order wins a page two items name, as
                    // `section_at_with`'s `page >= at` keeps it.
                    by_page.insert(page, item.title.clone());
                }
                walk(&item.children, document, indices, by_page);
            }
        }
        let mut by_page = BTreeMap::new();
        walk(&self.items, document, indices, &mut by_page);
        Sections { by_page }
    }
}

/// An outline's items by the page each names, read once by [`Outline::sections`] (ADR 4460).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sections {
    /// The title of the last item, in reading order, that names each page some item names.
    by_page: BTreeMap<usize, String>,
}

impl Sections {
    /// [`Outline::section_at_with`]'s answer for page `index`, by a lookup: the title of the item
    /// naming the latest page at or before it.
    #[must_use]
    pub fn at(&self, index: usize) -> Option<&str> {
        self.by_page
            .range(..=index)
            .next_back()
            .map(|(_, title)| title.as_str())
    }
}

/// What one outline read carries from item to item: the items entered, how many more it may
/// enter, and the allowance on their titles.
struct Reading {
    visited: std::collections::BTreeSet<u32>,
    budget: usize,
    text: DisplayedText,
}

/// Reads one level's linked list, from a node whose `/First` starts it.
fn level(
    document: &Document,
    pages: &Pages<'_>,
    parent: &Dictionary,
    depth: usize,
    reading: &mut Reading,
) -> Vec<Item> {
    let mut items = Vec::new();
    let mut next = parent.get("First").and_then(Object::as_reference);
    if depth > MAX_DEPTH {
        if let Some(id) = next {
            document.record_cut(crate::repair::cut(
                &crate::repair::OUTLINE_DEPTH,
                pdf_syntax::Site::Object(id),
                depth,
                MAX_DEPTH,
            ));
        }
        return items;
    }
    while let Some(id) = next {
        if reading.visited.contains(&id.number) {
            // The `/Next` chain points back at something already read. That ends the level rather
            // than the whole outline: what was read before is still the document's own list.
            break;
        }
        if reading.budget == 0 {
            document.record_cut(crate::repair::cut(
                &crate::repair::OUTLINE_ITEMS,
                pdf_syntax::Site::Object(id),
                MAX_ITEMS.saturating_add(1),
                MAX_ITEMS,
            ));
            break;
        }
        reading.visited.insert(id.number);
        reading.budget = reading.budget.saturating_sub(1);
        // An item is the object that holds it, whatever it is named through (ADR 10362).
        let (id, item) = document.place_of(id);
        let Some(item) = item.as_dict() else {
            break;
        };
        // A title past the allowance ends the outline there: the items read keep their place,
        // and the cut is recorded once the read ends.
        let Some(read) = read_item(document, pages, id, item, depth, reading) else {
            break;
        };
        items.push(read);
        if reading.text.is_cut() {
            break;
        }
        next = item.get("Next").and_then(Object::as_reference);
    }
    items
}

/// Reads one item and its children.
fn read_item(
    document: &Document,
    pages: &Pages<'_>,
    id: ObjectId,
    dict: &Dictionary,
    depth: usize,
    reading: &mut Reading,
) -> Option<Item> {
    let count = document.integer_key(dict, "Count");
    // Table 151: `/F` is "Default value: 0"; one of another type is read as that default.
    let stated_flags = document.get_key(dict, "F");
    let flags = document
        .integer(&stated_flags, pdf_syntax::Site::WholeFile)
        .unwrap_or_else(|| {
            if !stated_flags.is_null() {
                document.record_repair(
                    &crate::repair::OUTLINE_ENTRY_UNUSABLE,
                    pdf_syntax::Site::Object(id),
                );
            }
            0
        });
    let (title, title_languages) = match document.get_key(dict, "Title") {
        Object::String(bytes) => {
            if !reading
                .text
                .admits(bytes.len(), pdf_syntax::Site::Object(id))
            {
                return None;
            }
            (
                document.text_string(&bytes, pdf_syntax::Site::Object(id)),
                pdf_syntax::text_string_languages(&bytes),
            )
        }
        _ => (String::new(), Vec::new()),
    };
    Some(Item {
        id,
        title,
        title_languages,
        destination: destination(document, dict),
        open: count.is_some_and(|count| count > 0),
        // Table 152 numbers its bits "from low-order to high-order bits, with the lowest-order
        // bit numbered 1", so bit 1 is the value 1 and bit 2 the value 2.
        italic: flags & 1 != 0,
        bold: flags & 2 != 0,
        colour: colour(document, id, dict),
        children: level(document, pages, dict, depth.saturating_add(1), reading),
    })
}

/// Table 151's `/Dest`, or the destination inside `/A`'s go-to action.
///
/// This is the view [`Outline::section_at`] maps pages back to items with, not what activating
/// the item does: activation reads `/A` itself, of whatever type and with its `/Next` chain.
/// §12.6.4.2 is the only action type that states a view of *this* document, so an item whose
/// `/A` is of any other type names no page here. The go-to is read through
/// [`Destination::of_go_to`], the one reader every route to a go-to action shares, so Table
/// 202's `/SD` takes precedence over `/D` here as it does on a link and an `/OpenAction`.
pub(crate) fn destination(document: &Document, dict: &Dictionary) -> Option<Destination> {
    if let Some(dest) = dict.get("Dest")
        && let Some(destination) = Destination::read(document, dest)
    {
        return Some(destination);
    }
    let action = document.get_key(dict, "A");
    let action = action.as_dict()?;
    let kind = document.get_key(action, "S");
    if kind.as_name()?.as_bytes() != b"GoTo" {
        return None;
    }
    Destination::of_go_to(document, action)
}

/// Table 151's `/C`, defaulting to black.
///
/// "An array of three numbers in the range 0.0 to 1.0" — a value outside that range is not a
/// colour the clause describes, and clamping is what every other `DeviceRGB` component in this
/// tree gets, so it is what this one gets.
fn colour(document: &Document, id: ObjectId, dict: &Dictionary) -> [f32; 3] {
    let array = document.get_key(dict, "C");
    let unusable = || {
        document.record_repair(
            &crate::repair::OUTLINE_ENTRY_UNUSABLE,
            pdf_syntax::Site::Object(id),
        );
    };
    let Some(items) = array.as_array() else {
        // not a repair: an absent `/C` is Table 151's "Default value: [0.0 0.0 0.0]"; one of
        // another type is that default as well, and logged.
        if !array.is_null() {
            unusable();
        }
        return [0.0; 3];
    };
    if items.len() != 3 {
        unusable();
    }
    let mut out = [0.0f32; 3];
    for (slot, item) in out.iter_mut().zip(items) {
        let Some(value) = document.resolve(item).as_number() else {
            unusable();
            continue;
        };
        // A number outside the range is held to its nearer end (`OUTLINE_ENTRY_UNUSABLE`).
        if !(0.0..=1.0).contains(&value) {
            unusable();
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a colour component is between 0 and 1 and is clamped to it here"
        )]
        {
            *slot = (value as f32).clamp(0.0, 1.0);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::Outline;
    use crate::page::Pages;
    use pdf_syntax::Document;

    /// Builds a document from object bodies numbered from 1.
    fn document(objects: &[&str]) -> Document {
        use std::fmt::Write as _;
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
        }
        let xref_at = out.len();
        let _ = write!(
            out,
            "xref\n0 {}\n0000000000 65535 f \n",
            objects.len().saturating_add(1)
        );
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
            objects.len().saturating_add(1)
        );
        Document::open(out.into_bytes()).expect("a valid file")
    }

    /// The clause's own example from H.6, cut to the shape that matters.
    ///
    /// Two top-level items, the first open with two children, the second closed with one — so
    /// the visible count is 2 + 2 = 4 and *not* 5, which is the whole content of the clause's
    /// three-step algorithm. The nesting also proves the walk descends: a reader that followed
    /// only `/Next` would return two items and count two.
    fn outlined() -> Document {
        document(&[
            "<< /Type /Catalog /Pages 2 0 R /Outlines 5 0 R >>",
            "<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
            "<< /Type /Outlines /First 6 0 R /Last 9 0 R /Count 4 >>",
            "<< /Title (Chapter 1) /Parent 5 0 R /Next 9 0 R /First 7 0 R /Last 8 0 R \
             /Count 2 /Dest [3 0 R /Fit] >>",
            "<< /Title (Section 1.1) /Parent 6 0 R /Next 8 0 R /Dest [3 0 R /XYZ null 700 null] >>",
            "<< /Title (Section 1.2) /Parent 6 0 R /Prev 7 0 R /Dest [3 0 R /XYZ null 400 null] >>",
            "<< /Title (Chapter 2) /Parent 5 0 R /Prev 6 0 R /First 10 0 R /Last 10 0 R \
             /Count -1 /Dest [4 0 R /Fit] /C [1 0 0] /F 2 >>",
            "<< /Title (Section 2.1) /Parent 9 0 R /Dest [4 0 R /Fit] >>",
        ])
    }

    /// The hierarchy is read as a tree, with titles, destinations, colour and style.
    #[test]
    fn the_linked_lists_read_as_a_tree() {
        let doc = outlined();
        let pages = Pages::new(&doc);
        let outline = Outline::read(&doc, &pages);

        assert_eq!(outline.items.len(), 2);
        let first = outline.items.first().expect("chapter 1");
        assert_eq!(first.title, "Chapter 1");
        assert!(first.open, "a positive /Count is an open item");
        assert_eq!(
            first
                .children
                .iter()
                .map(|item| item.title.as_str())
                .collect::<Vec<_>>(),
            ["Section 1.1", "Section 1.2"],
            "the children come back in the order the /Next chain holds them"
        );

        let second = outline.items.get(1).expect("chapter 2");
        assert!(!second.open, "a negative /Count is a closed item");
        assert!(second.bold && !second.italic, "Table 152's bit 2");
        // `[1 0 0]` reaches the array unchanged: every component is exactly representable and
        // nothing scales it, so an exact comparison is the assertion the clause supports.
        assert_eq!(second.colour, [1.0, 0.0, 0.0]);
        assert_eq!(second.children.len(), 1, "a closed item still has children");
    }

    /// The clause's three-step count, and it is not the number of items.
    ///
    /// Five items exist and four are visible, because chapter 2 is closed. The distinction is
    /// the entire content of the algorithm, and a reader that returned five would agree with
    /// no producer.
    #[test]
    fn the_visible_count_skips_a_closed_items_descendants() {
        let doc = outlined();
        let pages = Pages::new(&doc);
        let outline = Outline::read(&doc, &pages);
        assert_eq!(outline.visible_count(), 4);
        assert_eq!(
            outline.stated_count,
            Some(4),
            "and the document says so itself"
        );
    }

    /// A `/Next` chain that points back at an earlier item terminates.
    ///
    /// Every one of Table 151's six links is an indirect reference a producer can get wrong,
    /// and a reader that followed `/Next` without a visited set would not return.
    #[test]
    fn a_cycle_in_the_next_chain_terminates() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R >>",
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
            "<< /Type /Outlines /First 5 0 R >>",
            "<< /Title (A) /Next 6 0 R >>",
            "<< /Title (B) /Next 5 0 R >>",
        ]);
        let pages = Pages::new(&doc);
        let outline = Outline::read(&doc, &pages);
        assert_eq!(outline.items.len(), 2, "both items, and then it stops");
    }

    /// The page a reader is on names the innermost item at or before it.
    ///
    /// Mapping a page back to an item is this program's choice, not a derived value: §12.3.3
    /// describes a panel a person clicks and says nothing about naming the section a page is in
    /// (see [`Outline::section_at`]).
    #[test]
    fn a_page_finds_the_section_that_covers_it() {
        let doc = outlined();
        let pages = Pages::new(&doc);
        let outline = Outline::read(&doc, &pages);
        assert_eq!(
            outline.section_at(&doc, &pages, 0),
            Some("Section 1.2"),
            "the last item on page one, not the first"
        );
        assert_eq!(outline.section_at(&doc, &pages, 1), Some("Section 2.1"));
    }

    /// §7.9.2.2.2: a title's escape sequences are removed from what is shown and kept, each with
    /// the offset from which its language governs — the first at the start, the second after
    /// "Kapitel 1" — while [`Outline::language`] stays the catalog's.
    #[test]
    fn a_titles_language_escapes_are_kept_beside_it() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R /Lang (fr) >>",
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
            "<< /Type /Outlines /First 5 0 R /Last 5 0 R >>",
            "<< /Title <EFBBBF1B64651B4B61706974656C20311B656E1B20496E74726F> /Parent 4 0 R >>",
        ]);
        let pages = Pages::new(&doc);
        let outline = Outline::read(&doc, &pages);
        let item = outline.items.first().expect("the one item");
        assert_eq!(item.title, "Kapitel 1 Intro");
        assert_eq!(
            item.title_languages,
            [(0, "de".to_owned()), (9, "en".to_owned())]
        );
        assert_eq!(outline.language.as_deref(), Some("fr"));
    }
}
