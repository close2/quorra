//! Turning pages, presenting and the clock: §12.4.4's transitions and the events a page raises on
//! arrival and departure.

use pdf_model::action::Trigger;
use pdf_syntax::ObjectId;

use super::answers::label;
use super::geometry::annotations_on;
use super::layout::resolve;
use super::{DocumentId, Turn, Viewer};
#[cfg(doc)]
use crate::Command;
use crate::command::PageTarget;
use crate::event::Event;
use crate::interact;
use crate::open::Report;
use crate::page_work::LedThere;

/// What a person is told of a signed document until its report is made (ADR 10232): that nothing is
/// known of the signatures yet, which is neither that they hold nor that they do not.
///
/// Public because a window that hears it from the confined process has only the sentence to know the
/// state by.
pub const SIGNATURES_BEING_CHECKED: &str = "this document is signed, and its signatures are still being checked: \
     whether they hold is not known yet";

impl Viewer {
    /// Moves the log's cursor, which is what undo and redo are, by `by` steps.
    ///
    /// A step is an entry, except that a field's typing and the commit or abandonment that ended
    /// it are one step ([`crate::open::Open::steps_at`], ADR 7933).
    pub(super) fn move_cursor(&mut self, by: isize, events: &mut Vec<Event>) {
        let Some(open) = self.focused() else { return };
        let mut cursor = open.cursor;
        for _ in 0..by.unsigned_abs() {
            let next = if by < 0 {
                (0..cursor).rev().find(|at| open.steps_at(*at))
            } else {
                (cursor.saturating_add(1)..=open.log.len()).find(|at| open.steps_at(*at))
            };
            let Some(next) = next else { break };
            cursor = next;
        }
        self.stand_at(cursor, events);
    }

    /// [`Command::BackTo`]: the log's cursor put where `at` names, or at the end of the typing that
    /// moment is inside.
    pub(super) fn back_to(&mut self, at: crate::Moment, events: &mut Vec<Event>) {
        let Some(open) = self.focused() else { return };
        let place = open.place_of(at);
        let end = open.log.len();
        let cursor = (place..=end).find(|at| open.steps_at(*at));
        // not a repair: past the last edit nothing is typed, so a step stops at the log's end.
        self.stand_at(cursor.unwrap_or(end), events);
    }

    /// [`Command::TakeOut`]: one entry of the list taken out by itself. What is being typed is
    /// committed first, as before a save, so that the list the person chose from is the one asked.
    pub(super) fn take_out(&mut self, at: crate::Moment, events: &mut Vec<Event>) {
        let Some(id) = self.focused else { return };
        if let Some(refused) = self.read_only(id, pdf_model::restriction::Operation::Annotate) {
            events.push(refused);
            return;
        }
        let Some(open) = self.focused_mut() else {
            return;
        };
        super::editing::commit_every_typing(id, open, events);
        super::scripts::another_act(open);
        match open.taking_out(at) {
            Ok((done, entries)) => {
                self.rebuilt(entries, events, |open| open.take_out(done));
            }
            Err(by) => events.push(Event::HeldInPlace { document: id, by }),
        }
    }

    /// [`Command::ShowChange`]: the page one entry of the list was made on, with the place on it in
    /// the middle of the window. A jump, so that the way back leads to the view left behind.
    pub(super) fn show_change(&mut self, at: crate::Moment, events: &mut Vec<Event>) {
        let Some((page, place)) = self.focused().and_then(|open| open.where_was(at)) else {
            return;
        };
        let (viewport, scale) = (self.viewport, self.scale);
        self.turn_to(PageTarget::Index(page), events);
        let Some(open) = self.focused_mut() else {
            return;
        };
        // A page event of the page left may have led the reader elsewhere, which stands.
        if open.page_index != page {
            return;
        }
        if let Some([left, bottom, right, top]) = place
            && let Some(object) = open.page(page)
        {
            let (x, y) = (left.midpoint(right), bottom.midpoint(top));
            let place = pdf_model::content::page_space_at(&object, x, y);
            crate::layout::bring_to_middle(open, page, place, viewport, scale);
        }
        events.push(super::layout::damage(viewport));
    }

    /// [`Command::ShowComment`]: `page`, with `annotation` in the middle of the window, or nothing moved
    /// where all of it is in sight.
    pub(super) fn show_comment(
        &mut self,
        annotation: ObjectId,
        page: usize,
        events: &mut Vec<Event>,
    ) {
        if let Some(open) = self.focused_mut() {
            open.aim_at(Some(annotation));
        }
        let Some(open) = self.focused() else { return };
        let Some(object) = open.page(page) else {
            return;
        };
        let rect =
            pdf_model::structure::shown_annotation_rectangles(&open.document, &open.view, &object)
                .get(&annotation)
                .copied();
        if let Some(rect) = rect
            && self.is_in_sight(open, page, rect)
        {
            return;
        }
        let (viewport, scale) = (self.viewport, self.scale);
        self.turn_to(PageTarget::Index(page), events);
        let Some(open) = self.focused_mut() else {
            return;
        };
        // A page event of the page left may have led the reader elsewhere, which stands.
        if open.page_index != page {
            return;
        }
        if let Some([x0, y0, x1, y1]) = rect {
            let middle = (x0.midpoint(x1), y0.midpoint(y1));
            let place = pdf_model::content::page_space_at(&object, middle.0, middle.1);
            crate::layout::bring_to_middle(open, page, place, viewport, scale);
        }
        events.push(super::layout::damage(viewport));
    }

    /// [`Command::DrawPale`]: the page is drawn again where that is another set.
    pub(super) fn draw_pale(&mut self, annotations: Vec<ObjectId>) {
        if let Some(open) = self.focused_mut()
            && open.view.draw_pale(annotations.into_iter().collect())
        {
            open.stale();
        }
    }

    /// Puts the log's cursor at `cursor` and rebuilds the state there.
    fn stand_at(&mut self, cursor: usize, events: &mut Vec<Event>) {
        let (Some(id), Some(open)) = (self.focused, self.focused()) else {
            return;
        };
        let crossed = open.cursor.min(cursor)..open.cursor.max(cursor);
        if !open
            .log
            .get(crossed.clone())
            .is_some_and(|entries| entries.iter().any(crate::open::Done::is_a_persons))
        {
            events.push(Event::PassedNoEdit { document: id });
        }
        if crossed.is_empty() {
            return;
        }
        self.rebuilt(crossed, events, |open| {
            open.cursor = cursor;
            open.replay();
        });
    }

    /// Rebuilds the focused document's state by `rebuild`, which crosses the entries `crossed` of
    /// its log, and says what that moved.
    fn rebuilt(
        &mut self,
        crossed: std::ops::Range<usize>,
        events: &mut Vec<Event>,
        rebuild: impl FnOnce(&mut crate::open::Open),
    ) {
        let Some(id) = self.focused else { return };
        let Some(open) = self.focused_mut() else {
            return;
        };
        // Asked on both sides of the step: a deleted annotation carries its file only on the side
        // where it is still on the page.
        let files_among = |open: &crate::open::Open| {
            open.log.get(crossed.clone()).is_some_and(|entries| {
                entries
                    .iter()
                    .any(|done| super::editing::moves_the_files(open, done))
            })
        };
        let before = files_among(open);
        let (left, count) = (open.page_index, open.page_count);
        rebuild(open);
        if open
            .focus
            .is_some_and(|annotation| !super::editing::on_an_open_page(open, annotation))
        {
            // It went with the page it was on, or was itself what was undone, and what is gone
            // has no `/Bl` to raise. An annotation a person added has no object in the document,
            // and the widget of a page made from the document's own template keeps its object
            // when the page goes, so the pages are asked and not the objects (ADR 10330).
            open.focus = None;
        }
        let rearranged = open.rearranged.take();
        let turned = rearranged.is_none() && open.page_index != left;
        let recounted = open.page_count != count;
        let attachments = before || files_among(open);
        super::editing::say_the_mark(id, open, events);
        if attachments {
            super::editing::say_the_files_moved(id, open, events);
        }
        if let Some(rearranged) = rearranged {
            self.say_the_pages_changed(id, rearranged, LedThere::default(), events);
        } else if turned {
            // The page the reader was on went, so the reader is on another: a turn, which raises
            // what a turn raises (ADR 10228). The page left has no `/C` to perform, having gone
            // with every object it named.
            self.turned_from(Some(left), false, Turn::Requested, events);
        } else if recounted {
            self.announce_page(events);
        }
    }

    /// Does [`crate::Edit::Pages`]: one step, and one sentence of what led to a page it took out.
    pub(super) fn commit_pages(
        &mut self,
        id: DocumentId,
        done: crate::open::Done,
        events: &mut Vec<Event>,
    ) {
        let Some(open) = self.documents.get_mut(&id) else {
            return;
        };
        // Asked while the pages are still there.
        let leads = open.what_leads_there(&done);
        super::editing::commit(id, open, done, events);
        if open
            .focus
            .is_some_and(|annotation| !super::editing::on_an_open_page(open, annotation))
        {
            open.focus = None;
        }
        if let Some(rearranged) = open.rearranged.take() {
            let led = leads.map(|leads| open.what_led_there(&leads));
            let says = led.as_ref().and_then(LedThere::says);
            self.say_the_pages_changed(id, rearranged, led.unwrap_or_default(), events);
            let Some(says) = says else { return };
            events.push(Event::Reported {
                document: id,
                page: None,
                notes: vec![says],
            });
        }
    }

    /// Says that the pages of `id` are others than they were. The one in front is announced again:
    /// its number, its label or how many there are changed. Where it went, the one that took its
    /// place is turned to, and the page left performs no `/C`, having gone.
    fn say_the_pages_changed(
        &mut self,
        id: DocumentId,
        rearranged: crate::open::page_order::Rearranged,
        led: LedThere,
        events: &mut Vec<Event>,
    ) {
        if let Some(open) = self.documents.get_mut(&id)
            && open.searching.take().is_some()
        {
            // It counted pages that are not where they were.
            events.push(Event::Searched {
                document: id,
                found: None,
                remaining: 0,
                wrapped: false,
            });
        }
        events.push(Event::PagesRearranged {
            document: id,
            went: rearranged.went,
            led,
        });
        if self.focused != Some(id) {
            return;
        }
        if rearranged.same_in_front {
            self.announce_page(events);
        } else {
            self.turned_from(None, false, Turn::Requested, events);
        }
        events.push(super::layout::damage(self.viewport));
    }

    /// [`Command::Report`]: what the focused document says about itself, in words.
    ///
    /// **The one place `notes::about` is called, and it is not the open path.** Its clauses
    /// are claims about the *file* — §12.8's signatures above all, whose answer reads and digests
    /// the signed byte ranges — and `CLAUDE.md` principle 2 defers what page one does not need
    /// until something asks. This is the asking; [`crate::open::Open::about`] is the `OnceLock`
    /// that makes a second asking free. ADR 1044.
    ///
    /// Nothing at all where nothing is open, and nothing where the document has nothing to say:
    /// an empty report is not a sentence, and a host that printed one would be telling a reader
    /// something about a file that said nothing.
    ///
    /// **And after the sentences, the servers the signatures name**, as
    /// [`Event::SignaturePoliciesPublished`]: the report is where a signature's policy is read, so
    /// it is where a host first learns that a copy of it is published, and it comes after the
    /// sentence saying which policy so that the question a host may put reads in that order (ADR
    /// 1738).
    ///
    /// **A signed document's is not made here where the host makes it beside the document**
    /// ([`Self::reports_beside`]): until it lands, what is said is that the signatures are being
    /// checked, once (ADR 10232). Nor is that of one whose file holds an earlier revision, which may
    /// name a signature that the document does not: it waits without a word, since nothing says that
    /// it was signed (ADR 10466). Any other document's report reads nothing that grows with its file.
    pub(super) fn report_the_document(&mut self, events: &mut Vec<Event>) {
        let beside = self.reports_beside;
        let (Some(id), Some(open)) = (self.focused, self.focused_mut()) else {
            return;
        };
        let waits = match () {
            () if !beside || open.about.get().is_some() => None,
            () if open.is_signed() => Some(Report::Waiting),
            () if open.states_an_earlier_revision() => Some(Report::WaitingUntold),
            () => None,
        };
        if let Some(waits) = waits {
            let before = std::mem::replace(&mut open.report, waits);
            if waits == Report::Waiting && before != Report::Waiting {
                events.push(Event::Reported {
                    document: id,
                    page: None,
                    notes: vec![SIGNATURES_BEING_CHECKED.to_owned()],
                });
            }
            return;
        }
        open.report = Report::Said;
        self.say_the_report(events);
    }

    /// Says the report a person waits for, once it is made and its document is the one in front: a
    /// window shows what is said as being about that one.
    pub(super) fn say_the_report_that_waited(&mut self, events: &mut Vec<Event>) {
        if let Some(open) = self.focused_mut()
            && open.report.waits()
            && open.about.get().is_some()
        {
            open.report = Report::Said;
            self.say_the_report(events);
        }
    }

    /// The sentences, the servers the signatures name, and the bounds this reader stopped at while it
    /// read for them: the report lists the embedded files, and a list that ends at its bound is not
    /// the document's whole one (ADR 10604).
    fn say_the_report(&mut self, events: &mut Vec<Event>) {
        let (Some(id), Some(open)) = (self.focused, self.focused()) else {
            return;
        };
        let about = open.about(&self.trust);
        let mut notes = about.notes.clone();
        let published = about.published.clone();
        if let Some(open) = self.focused_mut() {
            notes.extend(crate::notes::cuts(open));
        }
        if !notes.is_empty() {
            events.push(Event::Reported {
                document: id,
                page: None,
                notes,
            });
        }
        if !published.is_empty() {
            events.push(Event::SignaturePoliciesPublished {
                document: id,
                policies: published,
            });
        }
    }

    /// [`crate::Command::RevocationMaterial`]: the answer kept beside the document, the report
    /// worded again with it, and what is new said (ADR 4201).
    ///
    /// **At most one answer for each location the signatures name**, so what a host can make this
    /// keep is bounded by the document's own certificates, as [`Self::policy_copy`]'s copies are.
    /// The location is checked against the locations asked before the answer was read, so the
    /// report is worded first where nothing has asked for it yet.
    ///
    /// **An answer is kept only where it reads as the kind its location names** (ADR 8366):
    /// Table 261 makes each `/CRLs` stream "a DER-encoded Certificate Revocation List (CRL)", each
    /// `/OCSPs` stream "a DER-encoded Online Certificate Status Protocol (OCSP) response" and each
    /// `/Certs` stream "one DER-encoded X.509 certificate", and what is kept here is what a save
    /// writes there. A body that does not read — a page of HTML, a truncated list, a response with
    /// no status — is said and dropped, and an answer kept earlier from the same location stays.
    pub(super) fn revocation_material(
        &mut self,
        document: DocumentId,
        url: String,
        material: Vec<u8>,
        events: &mut Vec<Event>,
    ) {
        let Some(open) = self.documents.get_mut(&document) else {
            return;
        };
        let about = open.about(&self.trust);
        // A location whose answer made the status good is no longer named, so a second answer
        // from it is taken under the kind the first was kept as.
        let kind = crate::notes::RevocationKind::of(&url, &about.revocation).or_else(|| {
            open.revocation_fetched
                .iter()
                .find(|held| held.url == url)
                .map(|held| held.kind)
        });
        let Some(kind) = kind else {
            events.push(Event::Reported {
                document,
                page: None,
                notes: vec![format!(
                    "revocation material from {url} was handed in, and no certificate on a \
                     signer's path in this document names that location, so it was not read"
                )],
            });
            return;
        };
        if let Err(why) = kind.reads(&material) {
            events.push(Event::Reported {
                document,
                page: None,
                notes: vec![format!(
                    "revocation material from {url} was handed in and does not read as {why}, so                      it was not kept beside the document or offered to its document security                      store (ISO 32000-2 §12.8.4.3, Table 261)"
                )],
            });
            return;
        }
        let before = about.notes.clone();
        open.revocation_fetched.retain(|held| held.url != url);
        open.revocation_fetched
            .push(crate::notes::FetchedRevocation {
                url,
                kind,
                in_force: pdf_signature::revocation::in_force(&material),
                octets: material,
            });
        open.forget_about();
        let notes: Vec<String> = open
            .about(&self.trust)
            .notes
            .iter()
            .filter(|note| !before.contains(note))
            .cloned()
            .collect();
        if !notes.is_empty() {
            events.push(Event::Reported {
                document,
                page: None,
                notes,
            });
        }
    }

    /// [`crate::Command::PolicyCopy`]: the copy kept beside the document, the report worded again
    /// with it, and what is new said (ADR 2624).
    ///
    /// **At most one copy for each published entry**, so what a host can make this keep is bounded
    /// by what the file's own signatures publish: a second copy of the same entry replaces the
    /// first, and a copy of an entry no signature names is said and dropped.
    pub(super) fn policy_copy(
        &mut self,
        document: DocumentId,
        policy: pdf_signature::policy::PublishedPolicy,
        copy: Vec<u8>,
        events: &mut Vec<Event>,
    ) {
        let Some(open) = self.documents.get_mut(&document) else {
            return;
        };
        let about = open.about(&self.trust);
        if !about.published.contains(&policy) {
            events.push(Event::Reported {
                document,
                page: None,
                notes: vec![format!(
                    "signature policy {}: a copy of its document from {} was handed in, and no \
                     signature in this document names that copy, so it was not read",
                    policy.identifier, policy.url
                )],
            });
            return;
        }
        let before = about.notes.clone();
        open.policy_copies.retain(|held| held.published != policy);
        open.policy_copies.push(crate::notes::FetchedCopy {
            published: policy,
            octets: copy,
        });
        open.forget_about();
        let notes: Vec<String> = open
            .about(&self.trust)
            .notes
            .iter()
            .filter(|note| !before.contains(note))
            .cloned()
            .collect();
        if !notes.is_empty() {
            events.push(Event::Reported {
                document,
                page: None,
                notes,
            });
        }
    }

    /// §12.4.4: enters or leaves presentation mode, in every open document.
    ///
    /// Nothing at all when the mode is already what the host says it is, which is what lets a host
    /// send it on every frame if that is what its own state is easiest to mirror from.
    pub(super) fn present(&mut self, mode: crate::PresentationMode) {
        if self.presenting == mode {
            return;
        }
        self.presenting = mode;
        for open in self.documents.values_mut() {
            match mode {
                crate::PresentationMode::On => crate::presentation::enter(open),
                // §12.4.4.2 NOTE 2's restore changes what is *drawn*, so it invalidates the
                // display list rather than only the pixels made from it — the same thing
                // `Command::SetGroup` does, and for the same clause's reason.
                crate::PresentationMode::Off => {
                    if crate::presentation::leave(open) {
                        open.stale();
                    }
                }
            }
        }
    }

    /// Shows another page, or — during a presentation — another *state* of the page being shown.
    ///
    /// §12.4.4.2 puts a decision in front of every page turn a person asks for: "\[i]f the user
    /// requests to navigate forward (such as an arrow key press) **and there is a current
    /// navigation node**", what happens is the node's own actions and not a page turn. So a
    /// presentation steps through a page's states first and turns the page when they run out,
    /// which is what NOTE 1's bullet points are for.
    ///
    /// `turn` is why the page is being turned, and it decides two things that are not the same
    /// question: §12.4.4.1's own clock is not a person requesting anything, so it never steps
    /// within a page — it advances the page, which is what `/Dur` says it does.
    pub(super) fn go_to(&mut self, target: PageTarget, turn: Turn, events: &mut Vec<Event>) {
        let requested = match target {
            PageTarget::Next => Some(true),
            PageTarget::Previous => Some(false),
            _ => None,
        };
        if turn == Turn::Requested
            && self.presenting == crate::PresentationMode::On
            && let Some(forward) = requested
        {
            let stepped = self.focused_mut().and_then(|open| {
                crate::presentation::step(open, forward)
                    .map(|step| (interact::navigate(open, &step.actions), step.onward))
            });
            if let (Some((outcome, onward)), Some(id)) = (stepped, self.focused) {
                // §12.4.4.2: "[i]f NA specifies an action that navigates to another page, the
                // following actions for navigating to another page take place, and Next should
                // not be present." A node whose actions have already moved the page has had its
                // turn, so errata issue #304's page turn is not owed a second one.
                let jumped = outcome.target.is_some();
                self.apply(id, outcome, events);
                if jumped || !onward {
                    return;
                }
            }
        }

        let (viewport, scale) = (self.viewport, self.scale);
        let Some(open) = self.focused_mut() else {
            return;
        };
        let Some(index) = resolve(open, target) else {
            return;
        };
        if index == open.page_index {
            return;
        }
        let left = open.page_index;
        open.retain_corner(viewport, scale);
        open.page_index = index;
        // §12.4.4.2 makes random access forward — "[i]f the navigation request was forward, or if
        // the navigation request was for random access (such as by clicking on a link)" — so only
        // a request that names a page *behind* this one is backward.
        let forward = !matches!(target, PageTarget::Previous)
            && !matches!(target, PageTarget::Relative(delta) if delta < 0);
        self.turned_from(Some(left), forward, turn, events);
    }

    /// What a turn to the page now current owes, once and whatever turned it: the view at the
    /// page's top, the word of it to the host, Table 198's and Table 197's events for page `left`
    /// and for this one, and §12.4.4's arrival. `left` is nothing where that page is gone.
    fn turned_from(
        &mut self,
        left: Option<usize>,
        forward: bool,
        turn: Turn,
        events: &mut Vec<Event>,
    ) {
        let (Some(id), Some(open)) = (self.focused, self.focused_mut()) else {
            return;
        };
        // A new page starts at its top: carrying a scroll position across a page turn
        // would land a reader in the middle of a page they have not seen.
        open.scroll = (0.0, 0.0);
        // §12.4.4.1's clock is a property of the page, so a turn restarts it — which is
        // also NOTE 1's "[t]he user can advance the page manually before the specified
        // time has expired" doing the right thing without a second rule.
        open.shown_for = 0.0;
        self.announce_page(events);
        self.page_events(id, left, events);
        self.arrive(id, forward, turn, events);
    }

    /// What §12.4.4 says happens on arriving at a page, where a presentation is running.
    ///
    /// The last paragraph of §12.4.4.2, then its step (c): the page's own navigation node becomes
    /// current and one request is performed against it, and then "\[a]ny page transitions specified
    /// by the Trans entry of the page dictionary shall be performed".
    ///
    /// **The two are gated differently, and the difference is what a host has said.** The node
    /// walk needs [`crate::PresentationMode::On`], because walking the nodes changes §8.11's
    /// groups and NOTE 2's obligation to put them back is discharged by entering the mode; a host
    /// that only drives the clock has saved nothing to restore. The transition needs either that
    /// or an automatic advance, because §12.4.4.1's `/Dur` running out *is* a presentation running
    /// — which is ADR 0135's reading and the one thing a tick alone does say.
    pub(super) fn arrive(
        &mut self,
        id: DocumentId,
        forward: bool,
        turn: Turn,
        events: &mut Vec<Event>,
    ) {
        // A nested arrival is the outer one's business, and that is not only a bound on the
        // cascade: the clause's step (c) is about "the new page", so an `/NA` that jumped again
        // has one transition to perform and not one per page it passed through.
        if self.stepping {
            return;
        }
        self.stepping = true;
        if self.presenting == crate::PresentationMode::On {
            let outcome = self.focused_mut().map_or_default(|open| {
                let actions = crate::presentation::arrived(open, forward);
                interact::navigate(open, &actions)
            });
            self.apply(id, outcome, events);
        }
        if turn == Turn::Automatic || self.presenting == crate::PresentationMode::On {
            self.play_transition(events);
        }
        self.stepping = false;
    }

    /// §12.4.4.1's `/Trans`: names the transition of the page a presentation has arrived at.
    ///
    /// > The transition style that shall be used when moving to this page from another during a
    /// > presentation
    ///
    /// *This* page, so it is the page arrived at whose `/Trans` plays, and the page is fetched
    /// from the tree rather than read from `Open::shown_page`, because the arrangement it reads
    /// is built in `settle` — after this. Reading it here would
    /// name the transition of the page just *left*, which is the same off-by-one §12.4.4.1's own
    /// wording rules out. One page-tree walk per advance.
    fn play_transition(&mut self, events: &mut Vec<Event>) {
        let (Some(id), Some(open)) = (self.focused, self.focused()) else {
            return;
        };
        let pages = open.pages();
        let Some(page) = pages.get(open.page_index) else {
            return;
        };
        if let Some(transition) = pdf_model::navigation::transition(&open.document, &page.dict) {
            // A transition no frame is shaped for is *named* rather than quietly drawn as a cut,
            // which is trap 5 in the one place a viewer is most tempted to be silent: the page
            // that arrives looks right, and only the file knows it asked for an effect. And one
            // drawn at a quantity this program chose says the quantity is ours (ADR 1299).
            // `crate::transition` decides which those are, because it is what draws them — and
            // it is asked the whole transition, because a style is not the whole of what
            // decides a frame.
            if let Some(note) = crate::transition::note(&transition) {
                let index = self.focused().map(|open| open.page_index);
                events.push(Event::Reported {
                    document: id,
                    page: index,
                    notes: vec![note],
                });
            }
            events.push(Event::Transition {
                document: id,
                transition,
            });
        }
    }

    /// Says which page is showing, where there is one.
    /// §12.4.4.1's `/Dur`: advances the page when it has been shown for as long as it asked.
    ///
    /// > the maximum length of time, in seconds, that the page shall be displayed before the
    /// > presentation automatically advances to the next page.
    ///
    /// A *maximum*, which is why the comparison is `>=` and why any page turn resets the clock.
    /// The last page does not advance and does not loop: §12.4.4 says nothing about what follows
    /// the end, and looping is a decision a host can make with a `GoTo` and this crate cannot
    /// unmake.
    pub(super) fn tick(&mut self, millis: u32, events: &mut Vec<Event>) {
        self.run_timers(millis);
        self.elapse_form_clips(millis, events);
        // Everything below is §12.4.4's advance timing, and the clause makes it a presentation's:
        // a page's `/Dur` and `/Trans` "specify how to display that page in presentation mode".
        // A window reading a document ticks for a script's timers too (ADR 1702), and those ticks
        // must not turn a page a person is reading.
        if self.presenting != crate::PresentationMode::On {
            return;
        }
        // Milliseconds in, seconds out, because the clause counts in seconds and a host counts
        // in whatever its event loop gives it. `f32` loses exactness above sixteen million
        // milliseconds — four and a half hours on one page — and what is being measured is a
        // duration a person perceives, which `pdf_model::navigation` narrows for the same reason.
        let seconds =
            f32::from(u16::try_from(millis.min(u32::from(u16::MAX))).unwrap_or(u16::MAX)) / 1000.0;
        let Some(open) = self.focused_mut() else {
            return;
        };
        open.shown_for += seconds;

        // Table 165's `/Dur` first, because it is the inner of the two clocks: "[t]he maximum
        // number of seconds before the interactive PDF processor shall automatically advance
        // forward to the next navigation node".
        //
        // **To a node, and never to a page**, which is where this entry and an arrow key part
        // company. Errata issue #304 makes a *user's* forward request with no `/Next` navigate to
        // the next page (§12.4.4.2 item (b)); Table 165 names the next navigation node as its own
        // destination, so a node with no successor has nothing to advance to and this clock stops
        // there. The page's own `/Dur` below is the one that turns a page.
        if self.presenting == crate::PresentationMode::On {
            let due = self
                .focused_mut()
                .is_some_and(|open| crate::presentation::node_due(open, seconds));
            if due {
                let stepped = self.focused_mut().and_then(|open| {
                    crate::presentation::step(open, true)
                        .map(|step| interact::navigate(open, &step.actions))
                });
                if let (Some(outcome), Some(id)) = (stepped, self.focused) {
                    self.apply(id, outcome, events);
                }
            }
        }

        let Some(open) = self.focused_mut() else {
            return;
        };
        let Some(page) = open.shown_page() else {
            return;
        };
        let Some(duration) = pdf_model::navigation::display_duration(&open.document, &page.dict)
        else {
            return;
        };
        if open.shown_for < duration || open.page_index.saturating_add(1) >= open.page_count {
            return;
        }
        // §12.4.4.1's own advance, which is a page turn and never a step within a page: `/Dur` is
        // "the maximum length of time … that the page shall be displayed before the presentation
        // automatically advances to the **next page**".
        self.go_to(PageTarget::Next, Turn::Automatic, events);
    }

    pub(super) fn announce_page(&mut self, events: &mut Vec<Event>) {
        self.announce_page_reading(true, events);
    }

    /// [`Self::announce_page`], with `read` false for the opening announcement: a section only
    /// from an outline already read (ADR 1543).
    pub(super) fn announce_page_reading(&mut self, read: bool, events: &mut Vec<Event>) {
        let (Some(id), Some(open)) = (self.focused, self.focused()) else {
            return;
        };
        let index = open.page_index;
        // §7.7.3's tree placed once for the life of the document rather than once per turn, and
        // no `Pages` built here at all: both were per-turn costs that scale with the document —
        // 1023 pages of ISO 32000-2 cost about six milliseconds of walk and a further third of
        // one to construct the tree, on the path an arrow key takes. See `Open::page_indices`.
        // **Read only where it is already read, when the document is opening**: the section is
        // not worth the outline and the whole tree in front of page one, and
        // `Viewer::prepared` announces the page again once they are read (ADR 1543).
        let section = open.section_at(index, read);
        events.push(Event::PageChanged {
            document: id,
            index,
            label: label(open, index),
            of: open.page_count,
            section,
        });
    }

    /// Says that the files `Query::Attachments` and `Query::ExternalFiles` answer are others than
    /// they were, where the page in view has become another since the last command ended and
    /// either page carries files of its own.
    ///
    /// ISO 32000-2 §14.13.4 associates files with a page and §12.5.6.15 with an annotation on
    /// one, and both queries answer the page in view, so a page turn moves them and nothing else
    /// tells a host so. Asked once a command has ended rather than at each turn inside it, because
    /// a script or a `/PO` action may turn the page again, and the list is asked about the page
    /// the reader is left on (ADR 9766).
    ///
    /// **The opening page is asked nothing**: what is remembered of it is its index, since the host
    /// asks for the list itself when the document opens, and the launch path does not pay for it
    /// twice. The first turn away asks both pages, and every later one the page arrived at.
    pub(super) fn say_whether_the_files_moved(&mut self, events: &mut Vec<Event>) {
        let Some(id) = self.focused else { return };
        let Some(open) = self.focused_mut() else {
            return;
        };
        let page = open.page_index;
        let Some((before, known)) = open.files_of else {
            open.files_of = Some((page, None));
            return;
        };
        if before == page {
            return;
        }
        let carries = super::answers::page_carries_files(open, page);
        open.files_of = Some((page, Some(carries)));
        if carries || known.unwrap_or_else(|| super::answers::page_carries_files(open, before)) {
            events.push(Event::AttachmentsChanged { document: id });
        }
    }

    /// Says that `Query::Layers` answers another list or other states than it did, where a group
    /// moved since the last command ended, or the pages on the screen did under Table 99's
    /// `/ListMode` `VisiblePages`.
    ///
    /// A switch in a panel is one of the ways a group moves and not the only one: Table 99's
    /// `/RBGroups` turns a group's others off with it, and a set-OCG-state action, a script and
    /// §8.11.4.4's magnification move groups no panel was pressed for. A window that keeps the
    /// states it built its switches from has no other way to hear of those (ADR 9769).
    pub(super) fn say_whether_the_layers_moved(&mut self, events: &mut Vec<Event>) {
        use pdf_model::optional_content::ListMode;

        let (Some(id), Some(open)) = (self.focused, self.focused()) else {
            return;
        };
        let Some(content) = open.view.optional_content() else {
            return;
        };
        let locks_stand = self.layer_locks_stand(open);
        let by_page = content.list_mode() == ListMode::VisiblePages;
        let pages = || open.on_screen.iter().map(|shown| shown.page);
        let states = || super::answers::layer_states(content);
        // Compared before anything is copied: this runs at the end of every command, a pointer
        // move among them.
        let stands = open.layers_at.as_ref().is_some_and(|before| {
            before.locks_stand == locks_stand
                && (!by_page || before.pages.iter().copied().eq(pages()))
                && before.states.iter().copied().eq(states())
        });
        if stands {
            return;
        }
        let now = crate::open::LayersAt {
            states: states().collect(),
            pages: if by_page {
                pages().collect()
            } else {
                Vec::new()
            },
            locks_stand,
        };
        let Some(open) = self.focused_mut() else {
            return;
        };
        // The first look is the opening command's, whose host asks for the list itself.
        if open.layers_at.replace(now).is_some() {
            events.push(Event::LayersChanged { document: id });
        }
    }

    /// §12.6.3's four page-scoped events and Table 198's two, in the order the clause states.
    ///
    /// A page turn raises six things, and §12.6.3 states the order of four of them:
    ///
    /// > The action shall be executed after the O action in the page's additional - actions
    /// > dictionary (see "Table 198 - Entries in a page object's additional - actions
    /// > dictionary") and the OpenAction entry in the document Catalog (see "Table 29 - Entries
    /// > in the catalog dictionary"), if such actions are present.
    ///
    /// and, of `/PC`, that it shall be executed before the page's own `/C`. So leaving a page is
    /// its annotations' `/PC` then the page's `/C`, and
    /// arriving at one is the page's `/O` then its annotations' `/PO` — which is the sequence
    /// below.
    ///
    /// **`/PV` and `/PI` are not `/PO` and `/PC`.** §12.6.3 says why the pair exists: "\[t]he PV
    /// and PI entries allow a distinction between pages that are open and pages that are
    /// visible." The current page is the one opened; the visible ones are what the arrangement
    /// places, and [`Self::visibility_of`] raises the pair for those, actions and scripts alike
    /// (ADR 2986).
    ///
    /// NOTE 1 is honoured by not consulting Table 167 at all: "\[f]or these trigger events, the
    /// values of the flags specified by the annotation's F entry … have no bearing on whether a
    /// given trigger event occurs" — so a hidden annotation's `/PO` is performed.
    ///
    /// **Nothing cascades.** An action performed here may turn the page again; raising the same
    /// six events for *that* turn would let a document with `/PO` pointing at the next page walk
    /// the whole file, and §12.6.2 states no bound. `raising` is that bound, and it is a flag
    /// rather than a depth because one level is the only one the clause describes.
    pub(super) fn page_events(
        &mut self,
        id: DocumentId,
        left: Option<usize>,
        events: &mut Vec<Event>,
    ) {
        if self.raising {
            return;
        }
        self.raising = true;
        let mut raised: Vec<(ObjectId, Trigger)> = Vec::new();
        let mut closed = None;
        let mut opened = None;
        // A page turned takes the focus with it: the widget that held it is not on the screen
        // any more, so §12.6.3's `/Bl` is due before the page's own events. Raised here rather
        // than in `pointer` because this is where a page stops being shown, whatever caused it.
        if let Some(open) = self.focused_mut()
            && left.is_some_and(|index| index != open.page_index)
            && let Some(lost) = open.focus.take()
        {
            raised.push((lost, Trigger::Blur));
        }
        if let Some(open) = self.focused() {
            let pages = open.pages();
            if let Some(index) = left.filter(|index| *index != open.page_index) {
                closed = pages.get(index).map(|page| page.dict.clone());
                for annotation in annotations_on(open, &pages, index) {
                    raised.push((annotation, Trigger::PageClose));
                }
            }
            opened = pages.get(open.page_index).map(|page| page.dict.clone());
        }
        self.raise(id, raised, None, None, events);
        // Table 197's `/PI` for what the turn takes off the screen, before the page's `/C`, as
        // `/PC` is (ADR 2814).
        self.visibility_of(id, Change::Leaving, events);
        let runner = !matches!(self.scripting, crate::Scripting::Off);
        let turned =
            left.filter(|index| Some(*index) != self.focused().map(|open| open.page_index));
        for (page, event) in [
            (closed, pdf_model::action::PageTrigger::Close),
            (opened.clone(), pdf_model::action::PageTrigger::Open),
        ] {
            let Some(page) = page else { continue };
            let Some(open) = self.focused_mut() else {
                break;
            };
            let outcome = interact::page_trigger(open, &page, event, runner);
            self.apply(id, outcome, events);
            // Table 198's `/C` and Table 197's `/PC` of the page left, scripts and all, before
            // anything of the page reached (ADR 1752).
            if event == pdf_model::action::PageTrigger::Close
                && let Some(left) = turned
            {
                self.page_scripts(left, event);
            }
        }
        let mut raised: Vec<(ObjectId, Trigger)> = Vec::new();
        if let Some(open) = self.focused() {
            let pages = open.pages();
            for annotation in annotations_on(open, &pages, open.page_index) {
                raised.push((annotation, Trigger::PageOpen));
            }
        }
        self.raise(id, raised, None, None, events);
        // And `/PV` for what it brings on, after `/PO`.
        self.visibility_of(id, Change::Arriving, events);
        // The open's own page is the open sequence's, run once page one is presented; a turn's is
        // run here, `/O` and then each annotation's `/PO` and `/PV`, in Table 197's order.
        if turned.is_some()
            && let Some(page) = self.focused().map(|open| open.page_index)
        {
            self.page_scripts(page, pdf_model::action::PageTrigger::Open);
        }
        self.raising = false;
    }

    /// Table 197's `/PV` and `/PI`, raised for the pages the arrangement gained and lost since it
    /// was last settled.
    ///
    /// ISO 32000-2 §12.6.3 Table 197:
    ///
    /// > (Optional; PDF 1.5) An action that shall be performed when the page containing the
    /// > annotation becomes visible.
    ///
    /// and `/PI` "when the page containing the annotation is no longer visible in the interactive
    /// PDF processor's user interface". Visibility is the window's, not the current page's: a
    /// two-page spread or a continuous column shows pages beside the current one, and a page that
    /// stays on the screen while another becomes current has neither become visible nor stopped
    /// being so. So these two are raised against what the arrangement places, apart from `/PO`
    /// and `/PC`, which are the current page's (ADR 2814), and their scripts run with them
    /// (ADR 2986).
    pub(super) fn visibility(&mut self, id: DocumentId, events: &mut Vec<Event>) {
        if self.raising {
            return;
        }
        self.raising = true;
        self.visibility_of(id, Change::Both, events);
        self.raising = false;
    }

    /// [`Self::visibility`]'s work, for the pages leaving the screen, arriving on it, or both.
    ///
    /// "The screen" is what the arrangement places now, worked out rather than read from
    /// `Open::on_screen`, because a page turn raises its events before the frame that arranges
    /// the new page: Table 197 puts `/PC` before the page's `/C` and `/PO` after its `/O`, and
    /// `/PI` and `/PV` are raised beside them.
    fn visibility_of(&mut self, id: DocumentId, change: Change, events: &mut Vec<Event>) {
        let (viewport, scale) = (self.viewport, self.scale);
        if self.focused != Some(id) || viewport.0 == 0 || viewport.1 == 0 {
            return;
        }
        let Some(open) = self.documents.get_mut(&id) else {
            return;
        };
        let Some(magnification) = open.magnification(viewport, scale) else {
            return;
        };
        let mut now: Vec<usize> = crate::layout::place(open, viewport, scale, magnification)
            .iter()
            .map(|placed| placed.page)
            .collect();
        now.sort_unstable();
        now.dedup();
        let before = open.visible.clone();
        let leaving: Vec<usize> = if matches!(change, Change::Arriving) {
            Vec::new()
        } else {
            before
                .iter()
                .copied()
                .filter(|page| !now.contains(page))
                .collect()
        };
        let arriving: Vec<usize> = if matches!(change, Change::Leaving) {
            Vec::new()
        } else {
            now.iter()
                .copied()
                .filter(|page| !before.contains(page))
                .collect()
        };
        if leaving.is_empty() && arriving.is_empty() {
            return;
        }
        open.visible.retain(|page| !leaving.contains(page));
        open.visible.extend(&arriving);
        open.visible.sort_unstable();
        let pages = open.pages();
        let mut raised: Vec<(ObjectId, Trigger)> = Vec::new();
        for page in &leaving {
            for annotation in annotations_on(open, &pages, *page) {
                raised.push((annotation, Trigger::PageInvisible));
            }
        }
        let mut posters = Vec::new();
        for page in &arriving {
            for annotation in annotations_on(open, &pages, *page) {
                raised.push((annotation, Trigger::PageVisible));
                posters.push(annotation);
            }
        }
        drop(pages);
        interact::posters(open, id, &posters, events);
        self.raise(id, raised, None, None, events);
    }

    /// §13.4's posters of the movie annotations on every page already on the screen, for a window
    /// that has just said it shows video ([`interact::posters`], ADR 3609).
    pub(super) fn posters_on_screen(&mut self, events: &mut Vec<Event>) {
        for (id, open) in &mut self.documents {
            let pages = open.pages();
            let annotations: Vec<ObjectId> = open
                .visible
                .iter()
                .flat_map(|page| annotations_on(open, &pages, *page))
                .collect();
            drop(pages);
            interact::posters(open, *id, &annotations, events);
        }
    }

    /// Runs Table 198's `/O` or `/C` scripts of page `page` of the document in front, and its
    /// annotations' Table 197 `/PO` and `/PV` or `/PC` and `/PI`, under the runner the reader's
    /// level supplied; a page whose ink a script changed is drawn again, and only such a page
    /// (ADRs 1750, 1752, 1771).
    fn page_scripts(&mut self, page: usize, trigger: pdf_model::action::PageTrigger) {
        let Some(open) = self.focused_mut() else {
            return;
        };
        if open
            .view
            .run_page_scripts(&open.document, page, trigger)
            .changed
        {
            open.stale();
        }
    }
}

/// Which half of Table 197's visibility pair [`Viewer::visibility_of`] raises.
#[derive(Debug, Clone, Copy)]
enum Change {
    /// `/PI` for the pages leaving the screen.
    Leaving,
    /// `/PV` for the pages arriving on it.
    Arriving,
    /// Both, as a settled arrangement compares with the last.
    Both,
}
