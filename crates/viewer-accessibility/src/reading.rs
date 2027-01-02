//! What a host publishes to an assistive technology, gathered once for all three of them.
//!
//! # Why this is here rather than in each host
//!
//! Publishing §14.7's tree is seven questions asked of the viewer and one decision
//! about *when* to ask them, and none of it is a toolkit's. `viewer-ui` held the whole of it as
//! a hundred and fifty lines of `access.rs` while the two native hosts published nothing at all;
//! the moment they do, that becomes three copies of a decision — and `viewer_host`'s own founding
//! sentence is that the third copy of a function is where two hosts stop agreeing (ADR 0246).
//!
//! It is in **this** crate rather than in `viewer-host` because of what it would drag: nothing may
//! depend on `viewer-accessibility` that does not want `accesskit_unix` and its executor, and
//! `viewer-ffi` — which draws nothing and cross-compiles to Windows and macOS — depends on
//! `viewer-host`. So the crate that already owns the adapter owns the gathering too, and the two
//! native hosts take it directly. ADR 0623.
//!
//! **The viewer is asked through [`Answering`]**, so the questions are the same whether the viewer
//! is in this process or behind a confined worker's pipe, where the window holds the answers its
//! worker last gave (ADR 5214). The dependency points the way ADR 0623 needs it to: this crate
//! reads `viewer-host`, and `viewer-host` never reads this one.
//!
//! # What is a host's, and it is exactly three things
//!
//! What the window is called, how large the viewport is, and what the document is called. Every
//! other fact in a [`Reading`] is an answer `viewer_core` gives, which is what makes the tree three
//! windows publish the same tree.

use viewer_core::{Answer, Query};
use viewer_host::answering::Answering;

/// What decides whether the tree already published is still the right one: the page, the viewport,
/// where the page is in it, and how far the pages on the screen have been read.
///
/// **Every place in the tree is in the viewport's own pixels**, and an assistive technology's click
/// is answered from the tree last published ([`crate::Act`]). So a page that moved or changed its
/// magnification makes the tree false as surely as a page turn does: a click would land where the
/// element was. A scroll or a zoom therefore publishes again, once for each frame that shows the
/// page somewhere new, and only while somebody is attending (ADR 10055).
///
/// The page is the *current* one rather than the list of pages on the screen, and that is
/// deliberate: under Table 29's continuous arrangements the set of pages showing changes exactly
/// when the current page does, because `viewer_core::layout` derives one from the other. Its place
/// answers for the others' too: they are laid out from one origin and one magnification.
///
/// A page can be on the screen before it is read — its read runs on a thread of its own while the
/// view stands or moves (ADRs 2344, 10139) — and a tree published then says nothing of it. It can
/// also be shown as an older state of the document had it until it is read once more (ADR 10181).
/// The page read is the same page in the same place, so how far each has been read is what
/// publishes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Showing {
    /// The page a person is on, zero-based.
    pub page: usize,
    /// The viewport's width in device pixels.
    pub width: u32,
    /// Its height.
    pub height: u32,
    /// The current page's place in the viewport, `[x0, y0, x1, y1]` in device pixels, or `None`
    /// where the viewer does not say — a page whose size is not read yet.
    pub place: Option<[f32; 4]>,
    /// How many of the pages on the screen have been read, and how many as they stand: the sum of the
    /// two, which only a page read further moves while the page and its place are the same.
    pub read: usize,
}

impl Showing {
    /// What the viewer is showing now, for a host to compare against what it last published.
    ///
    /// `None` where there is no document open, which is a window with nothing to say rather than a
    /// document with nothing in it — the second is a [`Reading`] with pages in it and no elements.
    #[must_use]
    pub fn of(viewer: &dyn Answering, width: u32, height: u32) -> Option<Self> {
        match viewer.query(Query::CurrentPage) {
            Answer::Page { index, .. } => Some(Self {
                page: index,
                width,
                height,
                place: placed(viewer, index),
                read: read_so_far(viewer),
            }),
            _ => None,
        }
    }
}

/// How far the pages on the screen have been read, for [`Showing::read`]: one for a page with a
/// reading, which has reports, and one more for a reading of the page as it stands, which has its
/// readback counted.
fn read_so_far(viewer: &dyn Answering) -> usize {
    let shown = match viewer.query(Query::Reports) {
        Answer::Reports(reports) => reports.len(),
        _ => 0,
    };
    let standing = match viewer.query(Query::Readback) {
        Answer::Readback(pages) => pages.len(),
        _ => 0,
    };
    shown.saturating_add(standing)
}

/// One page of a [`Reading`], owning what the borrowed [`crate::PageView`] points at.
///
/// Owned rather than borrowed because the answers come from seven separate queries and each borrows
/// the viewer: a host cannot hold `Query::Reports`' slice while asking `Query::Readback`, and the
/// bridge it publishes through is a field of the same struct the viewer is. Copying one screen's
/// worth of notes is measured in tens of bytes; `doc/todo/31` has what the *tree* costs, which is
/// the part that is not a copy.
#[derive(Debug, Clone)]
struct PageReading {
    /// Which page, zero-based.
    page: usize,
    /// §12.4.2's label, where the document states one.
    label: Option<String>,
    /// Where the page sits in the viewport, `[x0, y0, x1, y1]` in device pixels.
    bounds: [f32; 4],
    /// §14.7's elements for it, in §14.8.2.5's order.
    nodes: Vec<viewer_core::AccessibilityNode>,
    /// Its annotations no element reaches (ADRs 1369, 1381, 10055).
    widgets: Vec<viewer_core::AccessibilityNode>,
    /// Which of four answers `nodes` is (ADR 1393).
    tagging: viewer_core::Tagging,
    /// An untagged page's text in page content or article order, as
    /// `viewer_core::PageStructure::drawn` answers it (ADR 3993).
    drawn: Option<viewer_core::DrawnText>,
    /// Which bounds cut `nodes`, as `viewer_core::PageStructure::cut` answers it (ADR 8974).
    cut: viewer_core::StructureCut,
    /// What the page could not draw.
    reports: Vec<String>,
    /// §9.10.2's count of codes nothing could name.
    readback: pdf_model::content::Shortfall,
}

/// Everything a host publishes for one screen, gathered from the viewer in one place.
///
/// Built by [`Reading::of`] and handed to [`crate::Bridge::speak`]. It owns its strings so that it
/// can outlive the borrows the seven queries take, which is what lets a host with the viewer and the
/// bridge in one struct do both in one function.
#[derive(Debug, Clone)]
pub struct Reading {
    /// What the window's title bar says.
    window: String,
    /// What the document is called.
    document: String,
    /// How many pages it has.
    pages: usize,
    /// The viewport in device pixels, which is the space every quadrilateral is in.
    viewport: (f32, f32),
    /// Where the viewport's top-left corner sits in the window; see [`Reading::at`].
    origin: (f32, f32),
    /// The pages Table 29's arrangement is showing, in page order.
    shown: Vec<PageReading>,
    /// The annotation §12.5.1's input focus is on, where the tree is to say so.
    focused: Option<pdf_syntax::ObjectId>,
}

impl Reading {
    /// Asks the viewer everything an assistive technology is owed about this screen.
    ///
    /// Seven questions, and the *population* is the structure answer: it carries one entry per page
    /// the arrangement is showing, so a page that reported nothing and read back perfectly still
    /// gets a node saying it is there. The other six are looked up against it.
    ///
    /// **Not on the launch path.** A host calls this after its first frame is on the screen and
    /// then only when [`Showing`] changes — `CLAUDE.md`'s startup section forbids building this on
    /// the way to page one, and `doc/todo/31` has what it costs on a thousand-page document.
    #[must_use]
    pub fn of(viewer: &dyn Answering, window: &str, document: &str, viewport: (f32, f32)) -> Self {
        let pages = match viewer.query(Query::CurrentPage) {
            Answer::Page { of, .. } => of,
            _ => 0,
        };
        let structures = match viewer.query(Query::AccessibilityTree) {
            Answer::Accessibility(pages) => pages,
            _ => Vec::new(),
        };
        let reports: Vec<(usize, Vec<String>)> = match viewer.query(Query::Reports) {
            Answer::Reports(pages) => pages
                .iter()
                .map(|page| (page.page, page.notes.to_vec()))
                .collect(),
            _ => Vec::new(),
        };
        // The other half of what a person who cannot see the page is owed, and it is a *count*
        // rather than a note: §9.10.2's own "there is no way to determine what the character code
        // represents" is the standard's answer and not a refusal of ours, so it may not join the
        // list above (ADR 0422).
        let readbacks: Vec<(usize, pdf_model::content::Shortfall)> =
            match viewer.query(Query::Readback) {
                Answer::Readback(pages) => pages
                    .iter()
                    .map(|page| (page.page, page.shortfall))
                    .collect(),
                _ => Vec::new(),
            };
        let shown = structures
            .into_iter()
            .map(|structure| PageReading {
                page: structure.page,
                label: match viewer.query(Query::PageLabel(structure.page)) {
                    Answer::Label(label) => Some(label),
                    _ => None,
                },
                bounds: place(viewer, structure.page, viewport),
                reports: reports
                    .iter()
                    .find(|(page, _)| *page == structure.page)
                    .map_or_else(Vec::new, |(_, notes)| notes.clone()),
                readback: readbacks
                    .iter()
                    .find(|(page, _)| *page == structure.page)
                    .map_or_else(pdf_model::content::Shortfall::default, |(_, count)| *count),
                nodes: structure.nodes,
                widgets: structure.widgets,
                tagging: structure.tagging,
                drawn: structure.drawn,
                cut: structure.cut,
            })
            .collect();
        Self {
            window: window.to_owned(),
            document: document.to_owned(),
            pages,
            viewport,
            origin: (0.0, 0.0),
            shown,
            focused: match viewer.query(Query::Focus) {
                Answer::Focus { object, .. } => Some(object),
                _ => None,
            },
        }
    }

    /// The same reading in a window whose toolkit has placed a control of its own over each of
    /// `controls`.
    ///
    /// Such a control has the keyboard itself and the toolkit says so on the same bus, so this tree
    /// leaves the focus with it: two objects claiming it would have a screen reader announce one
    /// field twice (ADR 10055).
    #[must_use]
    pub fn beside_the_controls(
        mut self,
        controls: impl IntoIterator<Item = pdf_syntax::ObjectId>,
    ) -> Self {
        if let Some(focused) = self.focused
            && controls.into_iter().any(|control| control == focused)
        {
            self.focused = None;
        }
        self
    }

    /// The same reading with the viewport placed at `origin` in the window, in device pixels.
    ///
    /// AT-SPI's window coordinates are the window's and every quadrilateral here is the
    /// viewport's, which is the same space only where the page fills the window. A host whose page
    /// area sits beside a panel or under a toolbar says where, and the document node carries the
    /// offset as its transform — so a client is told where a node is in the window, while what a
    /// request resolves to stays in the viewport, which is where the host acts (ADR 1516).
    #[must_use]
    pub fn at(mut self, origin: (f32, f32)) -> Self {
        self.origin = origin;
        self
    }

    /// How many pages this screen is publishing, which is what a host's trace line says.
    #[must_use]
    pub fn pages_shown(&self) -> usize {
        self.shown.len()
    }

    /// How many §14.7 elements crossed, over every page on the screen.
    #[must_use]
    pub fn elements(&self) -> usize {
        self.shown.iter().map(|page| page.nodes.len()).sum()
    }

    /// How many annotations no element reaches crossed, over every page on the screen.
    ///
    /// Counted apart from [`Self::elements`] because they are not §14.7's elements: ADR 1369
    /// publishes them where the document states no structure tree, and ADR 1381 where a tagged
    /// page's structure left them out; ADR 10055 is why links and notes are among them.
    #[must_use]
    pub fn widgets(&self) -> usize {
        self.shown.iter().map(|page| page.widgets.len()).sum()
    }

    /// How many sentences this screen's pages could not draw.
    #[must_use]
    pub fn reports(&self) -> usize {
        self.shown.iter().map(|page| page.reports.len()).sum()
    }

    /// How many character codes §9.10.2 could name nothing for, over every page on the screen.
    ///
    /// **The half of this answer that reached no native host at all**, which is why it is counted
    /// here rather than left inside the tree: `tools/state.sh windows` named `Query::Readback` as a
    /// debt of its own, landing and falling with the tree it is published inside.
    #[must_use]
    pub fn unreadable(&self) -> usize {
        self.shown
            .iter()
            .map(|page| page.readback.unnamed.total())
            .sum()
    }

    /// Each shown page's untagged text, indexed as the view's pages are, for
    /// [`crate::tree::build_drawn`] (ADR 3993).
    #[must_use]
    pub fn drawn(&self) -> Vec<Option<&viewer_core::DrawnText>> {
        self.shown.iter().map(|page| page.drawn.as_ref()).collect()
    }

    /// What each shown page's structure answer said beside its nodes, indexed as the view's pages
    /// are, for [`crate::tree::build_noted`] (ADRs 3993, 8974, 10055).
    #[must_use]
    pub fn notes(&self) -> Vec<crate::PageNotes<'_>> {
        self.shown
            .iter()
            .map(|page| crate::PageNotes {
                drawn: page.drawn.as_ref(),
                cut: page.cut,
                focused: self.focused,
            })
            .collect()
    }

    /// The borrowed view [`crate::tree::build`] takes, assembled from what this owns.
    ///
    /// Called with a closure rather than returned, because [`crate::DocumentView`] borrows a slice
    /// of [`crate::PageView`] that has to live somewhere and this is the only place that can own it.
    pub fn with_view<T>(&self, take: impl FnOnce(&crate::DocumentView<'_>) -> T) -> T {
        let shown: Vec<crate::PageView<'_>> = self
            .shown
            .iter()
            .map(|page| crate::PageView {
                page: page.page,
                label: page.label.as_deref(),
                bounds: page.bounds,
                nodes: &page.nodes,
                widgets: &page.widgets,
                tagging: page.tagging,
                reports: &page.reports,
                readback: page.readback,
            })
            .collect();
        take(&crate::DocumentView {
            window: &self.window,
            document: &self.document,
            pages: self.pages,
            viewport: self.viewport,
            origin: self.origin,
            shown: &shown,
        })
    }
}

/// Where one page sits in the viewport, in the device pixels every quadrilateral is in.
///
/// The whole viewport where the viewer will not say, which is the `SinglePage` case a page with no
/// geometry can only be: two page nodes claiming the viewport would be two nodes claiming one
/// place, and under a column the geometry is always answered.
fn place(viewer: &dyn Answering, page: usize, viewport: (f32, f32)) -> [f32; 4] {
    placed(viewer, page).unwrap_or([0.0, 0.0, viewport.0, viewport.1])
}

/// The same, where the viewer says.
fn placed(viewer: &dyn Answering, page: usize) -> Option<[f32; 4]> {
    match viewer.query(Query::PageGeometry(page)) {
        Answer::Geometry(geometry) => Some(corners(geometry)),
        _ => None,
    }
}

/// A page's place in the viewport as two corners, `[x0, y0, x1, y1]` in device pixels.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "a raster's extent in device pixels; f32 is exact to 2^24 and no display is"
)]
pub fn corners(geometry: viewer_core::PageGeometry) -> [f32; 4] {
    [
        geometry.origin.0,
        geometry.origin.1,
        geometry.origin.0 + geometry.width as f32,
        geometry.origin.1 + geometry.height as f32,
    ]
}

/// Whether a command can have changed what §14.7's tree says, so that it must be published again.
///
/// **[`Showing`] is not enough on its own, and this is the other half of the same decision.** That
/// comparison asks whether the *page* changed or moved; an edit does neither,
/// so without this a check box a person ticked — or one an assistive technology clicked itself —
/// would go on being announced as unticked (ADR 0425). It is here rather than in a host because
/// three hosts publish, and the third copy of a rule is where two hosts stop agreeing about it
/// (ADR 0623).
///
/// **Every command is classified here, by an exhaustive `match`**, so a variant added to
/// [`viewer_core::Command`] does not build until somebody has said whether it republishes (ADR
/// 7405); a list of the commands that do is silent about the next one. A command republishes if it
/// can change **a field's value or state, an optional content group, an appearance, which document
/// is the one shown, or whether Table 227's `ReadOnly` binds this reader**. Anything that can run
/// one of the document's scripts can change the first three, since §12.6.4.17's scripts set
/// values, switch layers and hide fields — which is why §12.7.5.2's toggle by Space or Enter
/// ([`viewer_core::Command::Activate`]), §12.7.5.3's commit and a script's timer are all on the
/// first arm. What stays off it changes only the view, which [`Showing`] already compares, or the
/// host's own configuration, or nothing a page shows.
///
/// `Event::Dirty` looked like the condition and is not: it fires when the flag *changes*, so only
/// the first edit of a session raises it.
///
/// **A released pointer republishes and the other pointer actions do not**, which is what driving
/// the two native hosts over a real bus showed: those hosts delegate §12.7's widgets, so an
/// assistive technology's `Action.DoAction` arrives as a press and a release on the page rather
/// than as an [`viewer_core::Edit`] — and §12.5.1's activation, §12.6.3's triggers and
/// §12.7.5.2's toggling all follow from a click. The *release* rather than the motion is what
/// keeps it cheap: a drag emits hundreds of `Dragged` and one `Released`, so this costs one tree
/// per click and per completed selection rather than one per pointer sample.
///
/// **A tick republishes, and what it costs is written down rather than avoided** (ADR 7405): a
/// script's `app.setInterval` fires inside one and can set any field, and nothing in the command
/// says whether one did. A host gathers a reading only while an assistive technology has brought
/// its bridge up, so the price is one gather per tick of a running clock — a tenth of a second
/// under §12.4.4's presentation, a frame during a transition — paid only by a person listening.
#[must_use]
pub fn republishes(command: &viewer_core::Command) -> bool {
    use viewer_core::{Command, PointerAction};
    match command {
        // What the answer itself does, whichever question it is to (ADR 9837).
        Command::InAnswerTo { answer, .. } => republishes(answer),
        // Which document is shown, and so every node in the tree.
        Command::Open { .. }
        | Command::Close(..)
        | Command::Focus(..)
        | Command::Recipient(..)
        | Command::Supply { .. }
        | Command::SupplyFor { .. }
        | Command::OpenSignedRevision { .. }
        | Command::OpenEarlierState { .. }
        | Command::AsSigned(_)
        // §12.7's field values and states, directly or through the scripts §12.6.3's triggers run.
        | Command::Edit(..)
        | Command::Undo
        | Command::Redo
        | Command::BackTo(..)
        | Command::TakeOut(..)
        | Command::Activate(..)
        | Command::Focused(..)
        | Command::CommitField { .. }
        | Command::CancelField { .. }
        | Command::OpeningList { .. }
        | Command::OpenedList { .. }
        | Command::Respond { .. }
        | Command::Unanswered { .. }
        | Command::Answer { .. }
        | Command::Scripts(..)
        | Command::AnswerScripts { .. }
        | Command::AnswerScript { .. }
        | Command::Presented
        | Command::Reopened { .. }
        | Command::Tick { .. }
        | Command::Print(..)
        | Command::Save
        | Command::SaveFreshCopy { .. }
        | Command::Delegate(..)
        // The reader's level for Table 227's `ReadOnly`, which decides whether a field is
        // published as one they cannot change (ADR 7407).
        | Command::Restrict(..)
        | Command::Pointer {
            action: PointerAction::Released,
            ..
        }
        // §8.11's optional content: a switch, and §8.11.4.4's categories that decide one.
        | Command::SetGroup { .. }
        | Command::DrawPale(_)
        | Command::Audience(..)
        | Command::Clock(..) => true,
        // The view, which `Showing` compares; a page change it sees republishes on its own.
        Command::Present(..)
        | Command::Resize { .. }
        | Command::GoTo(..)
        | Command::ShowChange(..)
        | Command::ShowComment { .. }
        | Command::Zoom { .. }
        | Command::Scroll { .. }
        | Command::View(..)
        | Command::History(..)
        | Command::Layout(..)
        | Command::RotateView(..)
        | Command::Pointer { .. }
        | Command::Select(..)
        | Command::Find(..)
        | Command::RenderReady { .. }
        | Command::Declined { .. }
        // The host's configuration and the reader's settings, none of them in §14.7's tree.
        | Command::Trust(..)
        | Command::References(..)
        | Command::Author(..)
        | Command::TypingLanguage(..)
        | Command::Separations(..)
        | Command::Guidelines(..)
        | Command::LayoutWhereUnstated(..)
        | Command::NullFontSubstitute(..)
        | Command::PlaysHere(..)
        | Command::ShowsVideoHere(..)
        | Command::OpensMediaWindows(..)
        | Command::Oversize(..)
        | Command::Beside(..)
        | Command::OpensElsewhere(..)
        | Command::ReachedBy { .. }
        | Command::MemoBudget(..)
        | Command::SequenceBudget(..)
        | Command::Keys(..)
        // Operations that read the document and change nothing it shows.
        | Command::Copy
        | Command::Archive(..)
        | Command::Extract { .. }
        | Command::Report
        | Command::SaveRevocation
        // The host's word that a save is on disk, which moves only the unsaved mark.
        | Command::Written { .. }
        | Command::OnDisk { .. }
        | Command::PlayingIn { .. }
        | Command::InHand { .. }
        | Command::PolicyCopy { .. }
        | Command::RevocationMaterial { .. } => false,
    }
}

#[cfg(test)]
mod tests;
