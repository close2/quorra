//! What a right click offers: the few commands that fit the thing under the pointer (ADRs 10755,
//! 11212).
//!
//! It is the third form of what [`crate::menu`] says, after the menus and the tools, and holds no
//! list of its own: a line is a row of [`ENTRIES`], so nothing stands here that stands nowhere else.
//! A window asks three things, in this order:
//!
//! 1. [`under`] for the [`Thing`] a press or a long press was aimed at, or [`focused`] for the one the
//!    keyboard is on;
//! 2. [`offer`] for the lines, in groups, and for how many of them are a row of small pictures where
//!    the system has such a row;
//! 3. [`carry_out`] for what the chosen line comes to. A line is about the thing the menu was opened
//!    at and not about whatever is held or focused, so *Delete* deletes that comment.
//!
//! **A document adds nothing and takes nothing away.** What a thing may be asked follows from its kind
//! and from the reader's own levels ([`Answering::refuses`]), never from a word in the file.
//!
//! **Opening it changes nothing.** No press of the right button marks words, follows a link or takes a
//! tool up (ADR 4046): everything here is a question until a line is chosen.
//!
//! Every line is an index and every thing a small value, so that a C interface can carry them.

use std::borrow::Cow;

use pdf_model::restriction::Operation;
use pdf_syntax::ObjectId;
use viewer_core::{Answer, Command, DocumentId, Edit, Holding, PointerAction, Query};

use crate::answering::Answering;
use crate::geometry::{bounds, covers};
use crate::keys::Mode;
use crate::menu::{Does, ENTRIES, Entry, Needs};
use crate::native_window::WindowState;
use crate::tools::named;

#[cfg(test)]
mod tests;

/// The most lines a menu has.
pub const MOST_LINES: usize = 10;

/// The most groups they stand in.
pub const MOST_GROUPS: usize = 3;

/// What a menu was opened at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Thing {
    /// The page, where nothing of its own is.
    Page,
    /// The words marked on it.
    MarkedWords,
    /// An annotation somebody put on the page.
    Comment(ObjectId),
    /// A link (ISO 32000-2 §12.5.6.5).
    Link(Link),
    /// A form field.
    Field,
    /// A signature somebody made, by its place among the document's ([`viewer_core::SignedBy::place`]).
    Signature(usize),
    /// The pages chosen in the list of them ([`crate::page_choice`]).
    Pages,
    /// The tab of a document, by its place in the strip.
    Tab(usize),
}

impl Thing {
    /// What a screen reader calls the menu.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Page => "For the page",
            Self::MarkedWords => "For the marked words",
            Self::Comment(_) => "For this comment",
            Self::Link(_) => "For this link",
            Self::Field => "For this field",
            Self::Signature(_) => "For this signature",
            Self::Pages => "For the chosen pages",
            Self::Tab(_) => "For this document",
        }
    }
}

/// A link a menu was opened at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Link {
    /// Where it was pointed at, in device pixels of the viewport; `None` where the keyboard is on it.
    pub at: Option<(f32, f32)>,
    /// Which annotation it is, where the viewer can say.
    pub annotation: Option<ObjectId>,
}

/// What is under `at`, in device pixels of the viewport: of several things, the topmost.
///
/// **The marking comes first where the point is on it**, since who marked words a moment ago means
/// them, and last where the point is only beside it: then any other thing under the point is meant.
#[must_use]
pub fn under(viewer: &dyn Answering, at: (f32, f32)) -> Thing {
    let marking = marking(viewer);
    if marking.iter().any(|quad| covers(*quad, at)) {
        return Thing::MarkedWords;
    }
    if let Some(thing) = thing_at(viewer, at) {
        return thing;
    }
    if marking.iter().any(|quad| beside(*quad, at)) {
        return Thing::MarkedWords;
    }
    Thing::Page
}

/// The annotation or the field under `at`.
fn thing_at(viewer: &dyn Answering, at: (f32, f32)) -> Option<Thing> {
    // §12.5.6.14's open window lies over the page, and is the words of the comment it belongs to.
    if let Answer::Popups(windows) = viewer.query(Query::Popups)
        && let Some(window) = windows.iter().rev().find(|window| covers(window.quad, at))
    {
        return window.parent.map(Thing::Comment);
    }
    if let Some(place) = viewer.signature(Holding::At(at)) {
        return Some(Thing::Signature(place));
    }
    if matches!(viewer.query(Query::FieldAt(at)), Answer::Field { .. }) {
        return Some(Thing::Field);
    }
    let top = match viewer.query(Query::Annotation(Holding::At(at))) {
        Answer::Annotation { annotation, .. } => Some(annotation),
        _ => None,
    };
    if matches!(viewer.query(Query::LinkAt(at)), Answer::Link(true)) {
        let annotation = viewer.link(Holding::At(at));
        // A comment may lie over the link, and then it is the comment that is meant; a click goes on
        // following the link.
        let covered = annotation.is_some() && top.is_some() && top != annotation;
        if !covered {
            return Some(Thing::Link(Link {
                at: Some(at),
                annotation,
            }));
        }
    }
    top.map(Thing::Comment)
}

/// The comment §12.5.1's focus is on, where it is on one.
#[must_use]
pub fn focused_comment(viewer: &dyn Answering) -> Option<ObjectId> {
    if !matches!(viewer.query(Query::Focus), Answer::Focus { .. }) {
        return None;
    }
    match focused(viewer, None).0 {
        Thing::Comment(comment) => Some(comment),
        _ => None,
    }
}

/// What the keyboard is on, and where it is so that the menu opens beside it: the thing `held` on the
/// page, then what §12.5.1's focus is on, then the marked words. The page itself is nowhere in
/// particular, and a window opens its menu in the middle.
#[must_use]
pub fn focused(viewer: &dyn Answering, held: Option<ObjectId>) -> (Thing, Option<[f32; 8]>) {
    let kind = |annotation: ObjectId| match viewer.link(Holding::Object(annotation)) {
        Some(link) => Thing::Link(Link {
            at: None,
            annotation: Some(link),
        }),
        None => Thing::Comment(annotation),
    };
    if let Some(held) = held
        && let Answer::Annotation { annotation, quad } =
            viewer.query(Query::Annotation(Holding::Object(held)))
    {
        return (kind(annotation), Some(quad));
    }
    if let Answer::Focus { object, quad } = viewer.query(Query::Focus) {
        if let Some(place) = viewer.signature(Holding::Object(object)) {
            return (Thing::Signature(place), Some(quad));
        }
        let (left, top, wide, tall) = bounds(quad);
        let middle = (left + wide / 2.0, top + tall / 2.0);
        let field = matches!(viewer.query(Query::FieldAt(middle)), Answer::Field { .. });
        return (if field { Thing::Field } else { kind(object) }, Some(quad));
    }
    match marking(viewer).last() {
        Some(quad) => (Thing::MarkedWords, Some(*quad)),
        None => (Thing::Page, None),
    }
}

/// The shapes of the marked words.
fn marking(viewer: &dyn Answering) -> Vec<[f32; 8]> {
    match viewer.query(Query::Selection) {
        Answer::Selected(selected) => selected.quads,
        _ => Vec::new(),
    }
}

/// How far beside the marking, in heights of its line, a click still means it.
///
/// **A choice**: about two words. A click further along the line is in the margin or in another column,
/// where the person has let the marking go.
const BESIDE: f32 = 6.0;

/// Whether `at` is on the line of the marked `quad` and not far from it, whichever way the page and its
/// lines are turned: along the quadrilateral's top edge, and within its height.
fn beside(quad: [f32; 8], at: (f32, f32)) -> bool {
    let corner = (quad[0], quad[1]);
    let along = (quad[2] - corner.0, quad[3] - corner.1);
    let down = (quad[6] - corner.0, quad[7] - corner.1);
    let to = (at.0 - corner.0, at.1 - corner.1);
    let dot = |a: (f32, f32), b: (f32, f32)| a.0 * b.0 + a.1 * b.1;
    let (wide, tall) = (dot(along, along).sqrt(), dot(down, down).sqrt());
    if wide <= 0.0 || tall <= 0.0 {
        return false;
    }
    let reach = BESIDE * tall;
    (0.0..=tall).contains(&(dot(to, down) / tall))
        && (-reach..=wide + reach).contains(&(dot(to, along) / wide))
}

/// The lines of a menu, by their place in [`ENTRIES`].
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    /// What it was opened at.
    pub thing: Thing,
    /// The groups, a line drawn between them.
    pub groups: Vec<Vec<usize>>,
    /// How many of the groups, from the first, are one row of small pictures in a system whose menus
    /// have such a row. Everywhere else they are lines like the others.
    pub pictured: usize,
}

impl Offer {
    /// The row of small pictures.
    #[must_use]
    pub fn pictures(&self) -> Vec<usize> {
        self.groups[..self.pictured].concat()
    }

    /// The groups beneath the row of small pictures.
    #[must_use]
    pub fn beneath(&self) -> &[Vec<usize>] {
        &self.groups[self.pictured..]
    }
}

/// What a kind of thing is offered: names in [`ENTRIES`], group by group, and how many of the groups
/// can stand as small pictures.
///
/// What the maps list and no command does yet is not here; it comes with its row in the table.
const fn wanted(thing: Thing) -> (&'static [&'static [&'static str]], usize) {
    match thing {
        Thing::Page => (
            &[
                &["Select All", "Note", "Text Box"],
                &["Fit Page", "Fit Width", "Left", "Right"],
                &["Find a Command…"],
            ],
            0,
        ),
        Thing::MarkedWords => (
            &[
                &["Copy"],
                &[
                    "Highlight",
                    "Underline",
                    "Wavy Underline",
                    "Strike Out",
                    "Note",
                ],
                &["Find…", "Black Out…"],
            ],
            2,
        ),
        Thing::Comment(_) => (
            &[
                &["Reply", "Done"],
                &["Accepted", "Rejected", "Cancelled", "Undecided"],
                &["Move or Resize", "Delete"],
            ],
            0,
        ),
        Thing::Link(_) => (&[&["Follow the Link"], &["Delete"]], 0),
        Thing::Field => (&[&["Fit Fields"]], 0),
        Thing::Signature(_) => (&[&["Show the Signed Version"], &["Notices"]], 0),
        Thing::Pages => (
            &[
                &["Quarter Left", "Quarter Right"],
                &[
                    "Move Page Up",
                    "Move Page Down",
                    "Duplicate Page",
                    "Delete Pages",
                ],
                &["Every Page", "The Other Pages"],
            ],
            0,
        ),
        Thing::Tab(_) => (&[&["Close Tab"], &["Reopen Closed Tab", "Open Recent…"]], 0),
    }
}

/// The words of `entry` in a menu under the pointer, which has no menus inside it: a line that stands
/// in one elsewhere says that menu's name first, *Rotate View Left*.
#[must_use]
pub fn words(entry: &Entry) -> Cow<'static, str> {
    entry.within.map_or(Cow::Borrowed(entry.label), |within| {
        Cow::Owned(format!("{} {}", within.label, entry.label))
    })
}

/// What a window offers at `thing`; `has` says whether the window has a command at all.
///
/// What cannot be done at this place is left out rather than dimmed (ADR 10755): who points at a thing
/// asks what can be done with it. Empty where nothing is left, and then no menu opens.
pub fn offer(viewer: &dyn Answering, thing: Thing, has: &dyn Fn(&Entry) -> bool) -> Offer {
    let (wanted, pictured) = wanted(thing);
    let mut offer = Offer {
        thing,
        groups: Vec::new(),
        pictured: 0,
    };
    for (nth, group) in wanted.iter().enumerate() {
        let lines: Vec<usize> = group
            .iter()
            .filter_map(|label| named(label))
            .filter(|&line| has(&ENTRIES[line]) && allowed(viewer, thing, &ENTRIES[line]))
            .collect();
        if !lines.is_empty() {
            offer.groups.push(lines);
            if nth < pictured {
                offer.pictured = offer.groups.len();
            }
        }
    }
    offer
}

/// [`offer`] at `thing`, or at the page beneath it where nothing fits the thing itself: a menu that
/// does not come looks like a program that did not hear.
pub fn offer_or_the_page(
    viewer: &dyn Answering,
    thing: Thing,
    has: &dyn Fn(&Entry) -> bool,
) -> Offer {
    let offered = offer(viewer, thing, has);
    if offered.groups.is_empty() && !matches!(thing, Thing::Tab(_)) {
        return offer(viewer, Thing::Page, has);
    }
    offered
}

/// Whether the thing can be asked for `entry`, as far as the viewer and the reader's levels know.
fn allowed(viewer: &dyn Answering, thing: Thing, entry: &Entry) -> bool {
    let annotation = match thing {
        Thing::Comment(annotation) => Some(annotation),
        Thing::Link(link) => link.annotation,
        _ => None,
    };
    match entry.label {
        "Copy" => !viewer.refuses(Operation::Extract, None),
        "Highlight" | "Underline" | "Wavy Underline" | "Strike Out" | "Note" | "Text Box"
        | "Reply" | "Done" | "Accepted" | "Rejected" | "Cancelled" | "Undecided" | "Black Out…" => {
            !viewer.refuses(Operation::Annotate, None)
        }
        "Move or Resize" | "Delete" => annotation
            .is_some_and(|annotation| !viewer.refuses(Operation::Annotate, Some(annotation))),
        _ => true,
    }
}

/// What a chosen line comes to.
#[derive(Debug)]
pub enum CarriedOut {
    /// What the entry does chosen from any menu ([`crate::menu::chosen`]).
    AsFromAMenu(&'static Entry),
    /// These messages to the viewer, in this order.
    Send(Vec<Command>),
    /// The box of this comment is put up and this is done in it ([`crate::noting::for_a_note`]).
    InTheBoxOf(ObjectId, crate::keys::WindowAct),
    /// This annotation is taken hold of ([`crate::Annotating::hold`]).
    Hold(ObjectId),
    /// The search opens with these words in it, and what of them is on the page is shown.
    Find(String),
    /// The document whose tab this is closes, in front or behind.
    Close(usize),
    /// The document opens as the signature at this place signed it, beside the one in front
    /// ([`NativeWindow::show_as_signed`](crate::native_window::NativeWindow::show_as_signed)).
    ShowSigned(usize),
}

/// The line `entry`, an index into [`ENTRIES`], was chosen in a menu opened at `thing`. `None` for an
/// index that names nothing.
#[must_use]
pub fn carry_out(viewer: &dyn Answering, thing: Thing, entry: usize) -> Option<CarriedOut> {
    let entry = ENTRIES.get(entry)?;
    Some(match (thing, entry.label) {
        (
            Thing::Comment(annotation)
            | Thing::Link(Link {
                annotation: Some(annotation),
                ..
            }),
            "Delete",
        ) => CarriedOut::Send(vec![Command::Edit(Edit::Delete { annotation })]),
        (Thing::Comment(annotation), "Move or Resize") => CarriedOut::Hold(annotation),
        (Thing::Comment(annotation), _) if let Some(act) = in_the_box(entry) => {
            CarriedOut::InTheBoxOf(annotation, act)
        }
        // A click where the person pointed, and not the annotation activated: §12.6.4.8's `/IsMap`
        // sends the point along.
        (Thing::Link(Link { at: Some(at), .. }), "Follow the Link") => {
            let act = |action| Command::Pointer { at, action };
            CarriedOut::Send(vec![
                act(PointerAction::Pressed),
                act(PointerAction::Released),
            ])
        }
        (
            Thing::Link(Link {
                annotation: Some(annotation),
                ..
            }),
            "Follow the Link",
        ) => CarriedOut::Send(vec![Command::Activate(annotation)]),
        (Thing::MarkedWords, "Find…") => CarriedOut::Find(words_to_find(viewer)),
        (Thing::Signature(place), "Show the Signed Version") => CarriedOut::ShowSigned(place),
        (Thing::Tab(at), "Close Tab") => CarriedOut::Close(at),
        _ => CarriedOut::AsFromAMenu(entry),
    })
}

/// What `entry` asks of a comment's box, where it asks anything.
const fn in_the_box(entry: &Entry) -> Option<crate::keys::WindowAct> {
    match entry.does {
        Does::InTheBox(button) => Some(crate::keys::WindowAct::InTheBox(button)),
        Does::State(state) => Some(crate::keys::WindowAct::Decide(state)),
        _ => None,
    }
}

/// How a person asked for the menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Asked {
    /// At a point of the page, in device pixels of the viewport.
    At((f32, f32)),
    /// With the keyboard.
    WithTheKeyboard,
    /// In a form field whose own control has a menu, for the lines that stand beneath that one's.
    InAField,
    /// In the list of pages, for the pages chosen there.
    InThePages,
    /// At the tab at this place in the strip.
    AtTab(usize),
}

/// A menu that is open in a window, and the document it is about.
#[derive(Debug, Clone, PartialEq)]
pub struct Opened {
    /// Its lines.
    pub offer: Offer,
    /// What it was opened at with the keyboard, in device pixels of the viewport, where that is
    /// somewhere: the menu stands beside it.
    pub beside: Option<[f32; 8]>,
    document: DocumentId,
}

/// Whether the viewer has still to answer what the menu `asked` for is made out of, which is asked here: a
/// window opens it once it has, since a menu made before would be the page's over a comment or a link.
#[must_use]
pub fn waits(window: &WindowState, asked: Asked, has: &dyn Fn(&Entry) -> bool) -> bool {
    let viewer = &window.viewer;
    viewer.answers_later() && {
        let _ = open(window, asked, has);
        viewer.owes_an_answer()
    }
}

/// The menu a person asked for in `window`, or nothing where none opens: in a presentation, which shows
/// no chrome, and while the page in sight is one the viewer has not reached yet.
#[must_use]
pub fn open(window: &WindowState, asked: Asked, has: &dyn Fn(&Entry) -> bool) -> Option<Opened> {
    if !matches!(Mode::of(&window.presenting), Mode::Reading) {
        return None;
    }
    let of_the_page = !matches!(asked, Asked::AtTab(_));
    if of_the_page && window.waits_for_its_document() {
        return None;
    }
    let (thing, beside) = match asked {
        Asked::At(at) => (under(&window.viewer, at), None),
        Asked::WithTheKeyboard => focused(&window.viewer, window.showing.annotating.held()),
        Asked::InAField => (Thing::Field, None),
        Asked::InThePages => (Thing::Pages, None),
        Asked::AtTab(tab) => (Thing::Tab(tab), None),
    };
    // What a window has not to hand is left out as what cannot be done at the place is.
    let has = |entry: &Entry| match entry.needs {
        Needs::ClosedTab => window.files.can_reopen() && has(entry),
        Needs::ListOfFiles => window.files.has_a_list() && has(entry),
        _ => has(entry),
    };
    // Beneath a menu that is there already and beside the list, the page's lines would be out of place.
    let offer = if matches!(asked, Asked::InAField | Asked::InThePages) {
        offer(&window.viewer, thing, &has)
    } else {
        offer_or_the_page(&window.viewer, thing, &has)
    };
    (!offer.groups.is_empty()).then(|| Opened {
        offer,
        beside,
        document: window.documents.focused(),
    })
}

impl Opened {
    /// [`carry_out`] in `window`, or nothing where another document has come to the front since: a
    /// number in the one names another thing in the other.
    #[must_use]
    pub fn chosen(&self, window: &WindowState, entry: usize) -> Option<CarriedOut> {
        (window.documents.focused() == self.document)
            .then(|| carry_out(&window.viewer, self.offer.thing, entry))
            .flatten()
    }
}

/// The marked words as one types them into a search: the first line that has any, with single spaces.
/// A search goes line by line, so more would find nothing.
fn words_to_find(viewer: &dyn Answering) -> String {
    let Answer::Selected(selected) = viewer.query(Query::Selection) else {
        return String::new();
    };
    selected
        .text
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .find(|line| !line.is_empty())
        .unwrap_or_default()
}
