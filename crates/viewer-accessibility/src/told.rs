//! The published tree as a flat list, for a window whose platform has no adapter in this program.
//!
//! [`crate::tree`] decides what a screen reader is told: what each element is, what it is called, what
//! is said beside it and in which order. On Linux `accesskit_unix` carries that tree to the platform. A
//! host that is no Rust program, such as the `WinUI` window behind the C interface, has to hand it over
//! itself, and this is the form it takes: the same [`TreeUpdate`], read once into elements in document
//! order, with nothing decided again (ADR 11633).
//!
//! # What an adapter would have done, and is done here
//!
//! `accesskit_consumer` and its adapters do three things between a [`TreeUpdate`] and a platform, and a
//! host that reads this list needs them done:
//!
//! - **The nodes no person meets are left out.** A [`Role::TextRun`] and a [`Role::GenericContainer`]
//!   are no elements, and what stands below a container stands where the container did.
//! - **A page's text is put together**, out of the runs in the order of §14.8.2.5, as characters with a
//!   place each. Lines and paragraphs are told apart by the element the runs belong to and by where they
//!   lie, and an element says which characters are its own.
//! - **An element a person is taken to by name has a whole one** ([`named_by_content`]). The tree names
//!   an element by its own words and leaves a `Span`'s to the `Span`; a heading whose every word stands in
//!   one would be a heading without a name. Those below it are then marked as said already
//!   ([`Element::repeated`]), so that nobody hears them twice.
//!
//! # What is bounded
//!
//! The document is not trusted, and `viewer_core` bounds what it states of one page. This list bounds
//! what a window of many small pages adds up to, and how long one name is, and says so in the element's
//! own description or in an element at the end.

use std::collections::HashMap;

use accesskit::{Action, Node, NodeId, Role, TextDirection, Toggled, TreeUpdate};
use pdf_syntax::ObjectId;
use viewer_core::TableCell;

/// The most elements one reading holds, over every page in the window. `viewer_core` reads at most
/// [`viewer_core::StructureCut::NODES`] of one page; this is eight such pages at once.
pub const MOST_ELEMENTS: usize = 1 << 16;

/// The most characters one reading holds, over every page in the window: some three hundred full pages.
pub const MOST_CHARACTERS: usize = 1 << 20;

/// The most bytes of one element's name or description. A choice, since no clause states one: it is
/// longer than a page of words, which no person listens to as the name of anything.
pub const MOST_WORDS: usize = 1 << 14;

/// The most bytes of one field's value.
pub const MOST_VALUE: usize = 1 << 20;

/// What is said beside a text one of the bounds cut.
const BEGINNING: &str = "this is only the beginning, since it is longer than can be told at once";

/// What an element is, in the words a platform has an answer for.
///
/// Coarser than [`accesskit::Role`] on purpose: two roles that every platform without an adapter here
/// would present alike are one, and what the difference was is in the element's description already.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum Kind {
    /// Things that belong together, and everything no other word fits.
    Group = 0,
    /// A page of the document, which holds its text.
    Page = 1,
    /// What this reader could not draw or read on the page before it.
    Status = 2,
    /// A section with a title, which a person can be taken to.
    Region = 3,
    /// A heading, whose [`Element::level`] is its depth.
    Heading = 4,
    /// A paragraph.
    Paragraph = 5,
    /// Words within something else, or a sentence of this program's.
    Words = 6,
    /// A link.
    Link = 7,
    /// A picture.
    Picture = 8,
    /// A formula.
    Formula = 9,
    /// A list.
    List = 10,
    /// An entry of a list.
    ListItem = 11,
    /// A table.
    Table = 12,
    /// A row of a table.
    Row = 13,
    /// A cell of a table.
    Cell = 14,
    /// A cell that describes its row.
    RowHeader = 15,
    /// A cell that describes its column.
    ColumnHeader = 16,
    /// A push button.
    Button = 17,
    /// A box to tick.
    CheckBox = 18,
    /// One of several to choose from.
    RadioButton = 19,
    /// A field for text.
    TextField = 20,
    /// A field for a password.
    Password = 21,
    /// A list to choose in.
    ListBox = 22,
    /// A menu to choose in, with a field for text where the document allows one.
    ComboBox = 23,
    /// An entry of a list or a menu to choose in.
    Choice = 24,
}

impl Kind {
    /// How many there are.
    pub const COUNT: u32 = 25;

    /// The word for a role of the tree's.
    const fn of(role: Role) -> Self {
        match role {
            Role::Document => Self::Page,
            Role::Status => Self::Status,
            Role::Region => Self::Region,
            Role::Heading => Self::Heading,
            Role::Paragraph => Self::Paragraph,
            Role::Label | Role::Emphasis | Role::Strong | Role::Code | Role::RubyAnnotation => {
                Self::Words
            }
            Role::Link => Self::Link,
            Role::Image => Self::Picture,
            Role::Math => Self::Formula,
            Role::List => Self::List,
            Role::ListItem => Self::ListItem,
            Role::Table => Self::Table,
            Role::Row => Self::Row,
            Role::Cell => Self::Cell,
            Role::RowHeader => Self::RowHeader,
            Role::ColumnHeader => Self::ColumnHeader,
            Role::Button => Self::Button,
            Role::CheckBox => Self::CheckBox,
            Role::RadioButton => Self::RadioButton,
            Role::TextInput | Role::MultilineTextInput => Self::TextField,
            Role::PasswordInput => Self::Password,
            Role::ListBox => Self::ListBox,
            Role::ComboBox | Role::EditableComboBox => Self::ComboBox,
            Role::ListBoxOption => Self::Choice,
            _ => Self::Group,
        }
    }

    /// Whether an element of this kind stands inside a paragraph rather than beside it.
    const fn inline(self) -> bool {
        matches!(
            self,
            Self::Words
                | Self::Link
                | Self::Picture
                | Self::Formula
                | Self::Button
                | Self::CheckBox
                | Self::RadioButton
                | Self::TextField
                | Self::Password
                | Self::ListBox
                | Self::ComboBox
                | Self::Choice
        )
    }

    /// Whether what such an element is called is part of what the page says, where it has no text of
    /// its own on the page: a picture's words are, a section's title or a table's are not.
    const fn speaks_in_the_text(self) -> bool {
        self.inline() && !matches!(self, Self::Choice)
            || matches!(
                self,
                Self::Heading | Self::Paragraph | Self::Cell | Self::RowHeader | Self::ColumnHeader
            )
    }
}

/// Whether an element of this kind is called by everything it holds, up to a list or a table inside it.
///
/// A person is taken to a heading, a link, a cell or an entry of a list by what it says, and hears a
/// paragraph as one thing, so each has the whole of that for its name, however the producer divided it.
#[must_use]
pub const fn named_by_content(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Heading
            | Kind::Paragraph
            | Kind::Words
            | Kind::Link
            | Kind::Cell
            | Kind::RowHeader
            | Kind::ColumnHeader
            | Kind::ListItem
    )
}

/// The state of a box to tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ticked {
    /// It is not ticked.
    No,
    /// It is.
    Yes,
    /// The document says that it is neither (§14.8.5.6's `neutral`).
    Neither,
}

impl Ticked {
    const fn of(toggled: Toggled) -> Self {
        match toggled {
            Toggled::False => Self::No,
            Toggled::True => Self::Yes,
            Toggled::Mixed => Self::Neither,
        }
    }
}

/// What a person can be told of one element.
#[expect(
    clippy::struct_excessive_bools,
    reason = "one field per thing said of an element, each of which holds or not whatever the others do"
)]
#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    /// The published tree's number for it: the same one for the same element of the same page.
    pub id: NodeId,
    /// The element it stands in, before it in the list; `None` for a page and for what is said of one.
    pub parent: Option<usize>,
    /// What it is.
    pub kind: Kind,
    /// What it is called.
    pub name: String,
    /// What a field holds, or the one thing chosen of a menu.
    pub value: Option<String>,
    /// What is said about it beside its name.
    pub description: String,
    /// The language of its words, where it is known.
    pub language: Option<String>,
    /// The address a link leads to, where it leads to one.
    pub address: Option<String>,
    /// A heading's depth, from 1; 0 for everything else and for a title.
    pub level: u32,
    /// Where it is, in device pixels of the viewport: `[x0, y0, x1, y1]`.
    pub bounds: Option<[f32; 4]>,
    /// Whether a box is ticked; `None` for what has no such state.
    pub ticked: Option<Ticked>,
    /// Whether a person cannot change it.
    pub read_only: bool,
    /// Whether the form asks for it.
    pub required: bool,
    /// Whether more than one of its entries may be chosen.
    pub many: bool,
    /// Whether an entry is chosen; `None` for what cannot be.
    pub chosen: Option<bool>,
    /// Whether a press on it does something.
    pub presses: bool,
    /// Whether its words are in the name of an element it stands in.
    pub repeated: bool,
    /// The annotation it is, which a press on it presses.
    pub annotation: Option<ObjectId>,
    /// Where it stands in its table, and which element that table is.
    pub cell: Option<(usize, pdf_model::structure::CellPlacement)>,
    /// Its characters in its page's text, the first and the one after the last.
    pub text: (usize, usize),
    /// Its page's place in [`Told::page`]; `None` outside a page.
    pub page: Option<usize>,
}

/// One character of a page's text: how many bytes it is, and where it stands.
///
/// What the page drew as one is one here, a ligature included. What divides two lines or two paragraphs is a
/// character too, one that is as wide as nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    /// Its bytes in [`PageText::text`].
    pub bytes: usize,
    /// Where it is, in device pixels of the viewport.
    pub bounds: [f32; 4],
}

/// A page's text in the order its author gave it, or, where the page's first sentence says so, in the order
/// it was drawn.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageText {
    /// The text.
    pub text: String,
    /// Its characters.
    pub characters: Vec<Placed>,
    /// The characters each line begins at.
    pub lines: Vec<usize>,
    /// The characters each paragraph begins at, each of which begins a line too.
    pub paragraphs: Vec<usize>,
    /// The element whose words the last run was.
    block: Option<NodeId>,
}

impl PageText {
    /// The characters each word begins at: what stands after white space or at the beginning of a line.
    #[must_use]
    pub fn words(&self) -> Vec<usize> {
        let mut words = Vec::new();
        let mut at = 0_usize;
        let mut between = true;
        for (index, character) in self.characters.iter().enumerate() {
            let end = at.saturating_add(character.bytes);
            let blank = self
                .text
                .get(at..end)
                .is_none_or(|text| text.chars().all(char::is_whitespace));
            if !blank && between {
                words.push(index);
            }
            between = blank;
            at = end;
        }
        words
    }

    /// One more character.
    fn push(&mut self, text: &str, bounds: [f32; 4]) {
        self.text.push_str(text);
        self.characters.push(Placed {
            bytes: text.len(),
            bounds,
        });
    }
}

/// Everything a window tells an assistive technology of the document at one moment.
#[derive(Debug, Clone, Default)]
pub struct Told {
    elements: Vec<Element>,
    pages: Vec<PageText>,
    focus: Option<usize>,
}

impl Told {
    /// What [`crate::Reading::of`] gathered, as elements.
    #[must_use]
    pub fn of(reading: &crate::Reading) -> Self {
        let notes = reading.notes();
        reading.with_view(|view| {
            let update = crate::tree::build_noted(view, &notes);
            Self::read(
                &update,
                crate::tree::annotations_shown(view),
                crate::tree::cells_shown(view),
            )
        })
    }

    /// A tree's elements, with the annotation and the cell each of them is.
    fn read(
        update: &TreeUpdate,
        annotations: HashMap<NodeId, ObjectId>,
        cells: HashMap<NodeId, (NodeId, TableCell)>,
    ) -> Self {
        let mut walk = Walk {
            nodes: update.nodes.iter().map(|(id, node)| (*id, node)).collect(),
            annotations,
            cells,
            places: HashMap::new(),
            told: Self::default(),
            collecting: Vec::new(),
            open: Vec::new(),
            characters: 0,
            cut: false,
        };
        for root in walk.roots() {
            walk.visit(root, &Within::default());
        }
        walk.finish(update.focus)
    }

    /// The elements, each after the one it stands in, in the order a person meets them.
    #[must_use]
    pub fn elements(&self) -> &[Element] {
        &self.elements
    }

    /// The element the page's own keyboard focus is on, where it is on one.
    #[must_use]
    pub const fn focus(&self) -> Option<usize> {
        self.focus
    }

    /// The text of the page at `page`, an [`Element::page`].
    #[must_use]
    pub fn page(&self, page: usize) -> Option<&PageText> {
        self.pages.get(page)
    }
}

/// Where the walk stands.
#[derive(Debug, Clone, Copy, Default)]
struct Within {
    /// The element it is in.
    parent: Option<usize>,
    /// The page's text.
    page: Option<usize>,
    /// The element that begins and ends the paragraph.
    block: Option<NodeId>,
}

/// A name being put together while the walk is below its element.
#[derive(Debug, Default)]
struct Collected {
    words: String,
    cut: bool,
}

/// One pass over the tree.
struct Walk<'a> {
    nodes: HashMap<NodeId, &'a Node>,
    annotations: HashMap<NodeId, ObjectId>,
    /// Each cell's table and place.
    cells: HashMap<NodeId, (NodeId, TableCell)>,
    /// Which element each node became.
    places: HashMap<NodeId, usize>,
    told: Told,
    /// The names being put together, the innermost last.
    collecting: Vec<Collected>,
    /// The elements the walk is in that have no character yet, the innermost last.
    open: Vec<usize>,
    /// How many characters every page together has.
    characters: usize,
    /// Whether a bound left something out.
    cut: bool,
}

impl Walk<'_> {
    /// What stands directly in the document: the window and the document are the host's own.
    fn roots(&self) -> Vec<NodeId> {
        self.nodes
            .values()
            .find(|node| node.role() == Role::PdfRoot)
            .map_or_else(Vec::new, |node| node.children().to_vec())
    }

    fn visit(&mut self, id: NodeId, within: &Within) {
        let Some(&node) = self.nodes.get(&id) else {
            return;
        };
        match node.role() {
            Role::TextRun => {
                self.run(node, within);
                return;
            }
            Role::GenericContainer => {
                for child in node.children() {
                    self.visit(*child, within);
                }
                return;
            }
            _ => {}
        }
        if self.told.elements.len() >= MOST_ELEMENTS {
            self.cut = true;
            return;
        }
        let kind = Kind::of(node.role());
        let index = self.told.elements.len();
        let page = if kind == Kind::Page && within.page.is_none() {
            self.told.pages.push(PageText::default());
            Some(self.told.pages.len().saturating_sub(1))
        } else {
            within.page
        };
        // A `Document` inside a page is §14.8.4.3's element, and a page is what holds the text.
        let kind = if kind == Kind::Page && within.page.is_some() {
            Kind::Group
        } else {
            kind
        };
        let element = self.element(id, node, kind, within, page);
        let words = element.name.clone();
        self.places.insert(id, index);
        self.told.elements.push(element);

        let below = Within {
            parent: Some(index),
            page,
            block: if kind.inline() {
                within.block
            } else {
                Some(id)
            },
        };
        let own = node.children().iter().any(|child| self.is_a_run(*child));
        // A list or a table inside an entry or a cell is not part of what that one is called.
        let apart =
            matches!(kind, Kind::List | Kind::Table).then(|| std::mem::take(&mut self.collecting));
        let named = named_by_content(kind);
        if named {
            self.collecting.push(Collected::default());
        }
        self.open.push(index);
        // A picture is where its words are, whatever a person can press inside it.
        if !own && matches!(kind, Kind::Picture | Kind::Formula) {
            self.say(&words, node, &below);
        }
        for child in node.children() {
            self.visit(*child, &below);
        }
        if self.open.last() == Some(&index) {
            if kind.speaks_in_the_text() {
                self.say(&words, node, &below);
            }
            if self.open.last() == Some(&index) {
                self.open.pop();
                let end = self.end_of(page);
                if let Some(element) = self.told.elements.get_mut(index) {
                    element.text = (end, end);
                }
            }
        }
        let end = self.end_of(page);
        if let Some(element) = self.told.elements.get_mut(index) {
            element.text.1 = end;
        }
        if named && let Some(collected) = self.collecting.pop() {
            self.name(index, own || words.is_empty(), &collected);
        }
        if let Some(apart) = apart {
            self.collecting = apart;
        }
    }

    fn is_a_run(&self, id: NodeId) -> bool {
        self.nodes
            .get(&id)
            .is_some_and(|node| node.role() == Role::TextRun)
    }

    fn end_of(&self, page: Option<usize>) -> usize {
        page.and_then(|page| self.told.pages.get(page))
            .map_or(0, |page| page.characters.len())
    }

    /// What the tree says of one node.
    fn element(
        &self,
        id: NodeId,
        node: &Node,
        kind: Kind,
        within: &Within,
        page: Option<usize>,
    ) -> Element {
        // The platform reads a label's words off its value (`tree::say`).
        let (name, value) = if node.role() == Role::Label {
            (node.value(), None)
        } else {
            (node.label(), node.value())
        };
        let mut description = node.description().unwrap_or_default().to_owned();
        let mut shortened = cut_at(&mut description, MOST_WORDS);
        let mut name = name.unwrap_or_default().trim().to_owned();
        shortened |= cut_at(&mut name, MOST_WORDS);
        // A button's and a heading's value is the own text of something named otherwise, and only what a
        // person fills in has one to read.
        let value = value
            .filter(|_| {
                matches!(
                    kind,
                    Kind::TextField | Kind::Password | Kind::ComboBox | Kind::ListBox
                )
            })
            .map(|value| {
                let mut value = value.to_owned();
                shortened |= cut_at(&mut value, MOST_VALUE);
                value
            });
        if shortened {
            say_beside(&mut description, BEGINNING);
        }
        Element {
            id,
            parent: within.parent,
            kind,
            name,
            value,
            description,
            language: node.language().map(str::to_owned),
            address: node.url().map(str::to_owned),
            level: node
                .level()
                .and_then(|level| u32::try_from(level).ok())
                .unwrap_or(0),
            bounds: node.bounds().map(crate::bridge::corners),
            ticked: node.toggled().map(Ticked::of),
            read_only: node.is_read_only(),
            required: node.is_required(),
            many: node.is_multiselectable(),
            chosen: node.is_selected(),
            presses: node.supports_action(Action::Click),
            repeated: false,
            annotation: self.annotations.get(&id).copied(),
            cell: self
                .cells
                .get(&id)
                .and_then(|(table, cell)| Some((self.places.get(table).copied()?, cell.place))),
            text: (0, 0),
            page,
        }
    }

    /// One run of a page's text.
    fn run(&mut self, node: &Node, within: &Within) {
        let Some(value) = node.value() else { return };
        let Some(bounds) = node.bounds().map(crate::bridge::corners) else {
            return;
        };
        self.begin(bounds, value, node.previous_on_line().is_some(), within);
        let positions = node.character_positions().unwrap_or_default();
        let widths = node.character_widths().unwrap_or_default();
        let direction = node.text_direction().unwrap_or(TextDirection::LeftToRight);
        let mut at = 0_usize;
        for (index, &length) in node.character_lengths().iter().enumerate() {
            let end = at.saturating_add(usize::from(length));
            let text = value.get(at..end).unwrap_or_default();
            at = end;
            let place = match (positions.get(index), widths.get(index)) {
                (Some(&start), Some(&width)) => character(bounds, direction, start, width),
                _ => bounds,
            };
            self.push(text, place, within);
        }
    }

    /// An element's own words, where the page drew none for it: its characters are all where it is.
    fn say(&mut self, words: &str, node: &Node, within: &Within) {
        let Some(bounds) = node.bounds().map(crate::bridge::corners) else {
            return;
        };
        if words.is_empty() {
            return;
        }
        self.begin(bounds, words, false, within);
        let mut bytes = [0_u8; 4];
        for letter in words.chars() {
            self.push(letter.encode_utf8(&mut bytes), bounds, within);
        }
    }

    /// Puts what divides the last words from the `next` ones at `bounds`, where something does.
    fn begin(&mut self, bounds: [f32; 4], next: &str, joined: bool, within: &Within) {
        let Some(page) = within.page.and_then(|page| self.told.pages.get_mut(page)) else {
            return;
        };
        let here = page.characters.len();
        let Some(last) = page.characters.last().copied() else {
            page.lines.push(0);
            page.paragraphs.push(0);
            page.block = within.block;
            return;
        };
        if joined {
            return;
        }
        // Nothing wide, at the end of what stands before it.
        let after = [
            last.bounds[2],
            last.bounds[1],
            last.bounds[2],
            last.bounds[3],
        ];
        let blank =
            page.text.ends_with(char::is_whitespace) || next.starts_with(char::is_whitespace);
        if page.block != within.block {
            page.push("\n", after);
            page.lines.push(here.saturating_add(1));
            page.paragraphs.push(here.saturating_add(1));
            page.block = within.block;
        } else if !beside(last.bounds, bounds) {
            if blank {
                page.lines.push(here);
            } else {
                page.push(" ", after);
                page.lines.push(here.saturating_add(1));
            }
        } else if !blank && apart(last.bounds, bounds) {
            page.push(" ", after);
        } else {
            return;
        }
        for collected in &mut self.collecting {
            if !collected.words.is_empty() && !collected.words.ends_with(char::is_whitespace) {
                collected.words.push(' ');
            }
        }
    }

    fn push(&mut self, text: &str, bounds: [f32; 4], within: &Within) {
        let Some(page) = within.page.and_then(|page| self.told.pages.get_mut(page)) else {
            return;
        };
        let here = page.characters.len();
        if self.characters >= MOST_CHARACTERS {
            self.cut = true;
            return;
        }
        self.characters = self.characters.saturating_add(1);
        page.push(text, bounds);
        for open in self.open.drain(..) {
            if let Some(element) = self.told.elements.get_mut(open) {
                element.text.0 = here;
            }
        }
        for collected in &mut self.collecting {
            if collected.words.len().saturating_add(text.len()) > MOST_WORDS {
                collected.cut = true;
            } else if !collected.cut {
                collected.words.push_str(text);
            }
        }
    }

    /// Calls the element at `index` by what stands below it, where that is its name, and marks what the
    /// name says as said.
    fn name(&mut self, index: usize, unnamed: bool, collected: &Collected) {
        let words = collected.words.trim();
        let Some(element) = self.told.elements.get_mut(index) else {
            return;
        };
        if !unnamed || words.is_empty() {
            return;
        }
        words.clone_into(&mut element.name);
        if collected.cut {
            say_beside(&mut element.description, BEGINNING);
            return;
        }
        // A list, a table and what a person presses have words of their own to say, with all they hold.
        let mut whole: Option<usize> = None;
        for at in index.saturating_add(1)..self.told.elements.len() {
            let Some(element) = self.told.elements.get_mut(at) else {
                return;
            };
            // Everything below it follows it without a gap, and stands in it or in something after it.
            if whole.is_some_and(|from| element.parent.is_some_and(|parent| parent >= from)) {
                continue;
            }
            whole = None;
            if element.presses || matches!(element.kind, Kind::List | Kind::Table) {
                whole = Some(at);
            } else {
                element.repeated = true;
            }
        }
    }

    fn finish(mut self, focus: NodeId) -> Told {
        if self.cut {
            self.told.elements.push(Element {
                id: NodeId(u64::MAX),
                parent: None,
                kind: Kind::Status,
                name: format!(
                    "the pages in this window hold more than can be told at once: what comes after \
                     {MOST_ELEMENTS} elements, or after {MOST_CHARACTERS} characters, is left out"
                ),
                value: None,
                description: String::new(),
                language: None,
                address: None,
                level: 0,
                bounds: None,
                ticked: None,
                read_only: false,
                required: false,
                many: false,
                chosen: None,
                presses: false,
                repeated: false,
                annotation: None,
                cell: None,
                text: (0, 0),
                page: None,
            });
        }
        self.told.focus = self.places.get(&focus).copied();
        self.told
    }
}

/// Cuts `text` to `most` bytes at a character's edge, and whether anything was cut.
fn cut_at(text: &mut String, most: usize) -> bool {
    if text.len() <= most {
        return false;
    }
    let mut end = most;
    while !text.is_char_boundary(end) {
        end = end.saturating_sub(1);
    }
    text.truncate(end);
    true
}

/// One more thing said beside an element's name, divided as [`crate::tree`] divides them.
fn say_beside(description: &mut String, words: &str) {
    if !description.is_empty() {
        description.push_str("; ");
    }
    description.push_str(words);
}

/// A character's place in its run, which `tree::along` measured along the run's direction.
fn character(run: [f32; 4], direction: TextDirection, start: f32, width: f32) -> [f32; 4] {
    let [x0, y0, x1, y1] = run;
    match direction {
        TextDirection::LeftToRight => [x0 + start, y0, x0 + start + width, y1],
        TextDirection::RightToLeft => [x1 - start - width, y0, x1 - start, y1],
        TextDirection::TopToBottom => [x0, y0 + start, x1, y0 + start + width],
        TextDirection::BottomToTop => [x0, y1 - start - width, x1, y1 - start],
    }
}

/// Whether `next` stands on the line of `last`: across either direction of reading, the middle of one
/// lies within the other.
fn beside(last: [f32; 4], next: [f32; 4]) -> bool {
    let within = |low: usize, high: usize| {
        let middle = f32::midpoint(next[low], next[high]);
        last[low] <= middle && middle <= last[high]
    };
    within(1, 3) || (within(0, 2) && next[2] - next[0] < next[3] - next[1])
}

/// Whether there is room for a space between two things on one line: a fifth of the line's height, where a
/// space is a quarter of it or more in every font a page is set in.
fn apart(last: [f32; 4], next: [f32; 4]) -> bool {
    let room = (next[0] - last[2]).max(last[0] - next[2]);
    room > (last[3] - last[1]) * 0.2
}

#[cfg(test)]
mod tests;
