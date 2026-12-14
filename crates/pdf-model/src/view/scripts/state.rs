//! Script requests, reports and saved-state comparisons exposed to the host.

use super::{
    ConsoleRequest, FocusRequest, Keys, MAX_REPORTS, MAX_STOP_REPORTS, ObjectId, Overrides,
    Property, Saved, ViewChange, ViewState, WindowView,
};

impl ViewState {
    /// What Tier 0's dispatch did not run, and what every runner's script said, each sentence
    /// once, in the order it was met.
    ///
    /// A field's script that is not one call of the library, a call whose arguments the library
    /// refuses, a `/CO` entry (ISO 32000-2 §12.7.3, Table 224) whose `/C` (§12.6.3, Table 199)
    /// is either, a runner's refusals, throws and stops — each named with its field, never
    /// raised as a dialog and never repeated (RFC 0008 section 6.8).
    #[must_use]
    pub fn script_reports(&self) -> &[String] {
        &self.script_reports
    }

    /// The widget a script's `setFocus` last asked the keyboard focus for, taken: `None` once a
    /// host has taken it, and where no script asked.
    ///
    /// The focus is the host's — which widget a key reaches, and the page turned or the view
    /// scrolled to show it, as Adobe's "Field methods" page describes `setFocus` — so a view state
    /// holds the request and a host carries it out after any call that ran scripts, raising
    /// ISO 32000-2 §12.6.3's Table 197 `/Bl` and `/Fo` as a press would (ADR 1615): the actions
    /// performed when a widget loses and receives the input focus. The latest request stands: a
    /// script that asks twice has asked for the second. The widget is the one the script's
    /// `Field` stood for (ADR 1688).
    pub fn take_focus_request(&mut self) -> Option<FocusRequest> {
        self.scripting.focus.take()
    }

    /// The zero-based page a script's `this.pageNum = n` last turned to, taken: `None` once a host
    /// has taken it, and where no script turned one.
    ///
    /// Which page is shown is the host's, as the focus is, so a view state holds the request and a
    /// host carries it out after any call that ran scripts, as the page turn a person asks for —
    /// ISO 32000-2 §12.6.3's Table 198 `/C` of the page left and `/O` of the page reached run as
    /// they would for a person's turn, the order the table fixes for `/C`:
    ///
    /// > This action applies to the page being closed and shall be executed before any other
    /// > page is opened.
    ///
    /// The page is one of the document's, checked when the script's run was applied; the latest
    /// request stands (ADR 1640).
    pub fn take_page_request(&mut self) -> Option<usize> {
        self.scripting.page.take()
    }

    /// Every change a script asked of the window's view since a host last took them, in the order
    /// asked: a zoom, a fitting mode, a page layout, a point scrolled to the middle (ADR 1736).
    ///
    /// The view is the host's, as the focus and the page are, so a view state holds the requests
    /// and a host carries them out after any call that ran scripts, as it carries a person's zoom
    /// or layout. A scroll names a page of the document, checked when the script's run was
    /// applied.
    pub fn take_view_requests(&mut self) -> Vec<ViewChange> {
        std::mem::take(&mut self.scripting.views)
    }

    /// Says what the window's view of the document now is, so that a script reads it as
    /// `this.zoom`, `this.zoomType` and `this.layout` (ADR 1736).
    ///
    /// A host calls it with the document and after each change of its view; the next event a
    /// runner is handed carries it. Until a host calls it, a script reads the layout the document
    /// asks to open with and no magnification.
    pub fn set_window_view(&mut self, view: WindowView) {
        self.scripting.window = Some(view);
    }

    /// Says what the host's keyboard holds, so that the next event a runner is handed carries it as
    /// `event.shift`, `event.modifier` and `event.keyDown` (ADR 1762).
    ///
    /// A host calls it with each pointer or keyboard event it raises a script's event for — a
    /// widget's `/D` with shift held, a list box's selection made with the arrows — and again
    /// when the keys are let go; until a host calls it every key reads as up.
    pub fn set_keys(&mut self, keys: Keys) {
        self.scripting.keys = keys;
    }

    /// The requests scripts made of the host's console since a host last took them, in the order
    /// made: `console.show`, `hide` and `clear` (ADR 1762). What a console shows is what scripts
    /// logged and every sentence [`Self::script_reports`] holds; a host without a console drops
    /// them.
    pub fn take_console_requests(&mut self) -> Vec<ConsoleRequest> {
        std::mem::take(&mut self.scripting.console)
    }

    /// Records each of a runner's sentences against the field it ran for.
    pub(in crate::view) fn report_each(&mut self, name: &str, sentences: Vec<String>) {
        for sentence in sentences {
            self.report(format!("{name}: {sentence}"));
        }
    }

    /// The properties scripts set on this widget's field that its appearance draws (ADR 1617).
    pub(in crate::view) fn scripted(&self, annotation: ObjectId) -> &[Property] {
        self.scripting
            .drawn
            .get(&annotation)
            .map_or(&[], Vec::as_slice)
    }

    /// Whether this widget's field is being typed into and has not been committed.
    pub(in crate::view) fn is_editing(&self, annotation: ObjectId) -> bool {
        self.uncommitted
            .values()
            .any(|widgets| widgets.iter().any(|(widget, _)| *widget == annotation))
    }

    /// Whether a script has set the field this widget belongs to read-only, writable, or neither.
    ///
    /// The widget's half of [`Self::script_read_only_of`], for the hit tests: Table 227's bit 1 is the
    /// field's, and a script's `readonly` stands over the file's (ADR 1603), so a widget of a field
    /// a script locked does not interact either (ADR 3413). The field tree is walked only where a
    /// script has set some property, which no document does until one runs.
    pub(crate) fn widget_script_read_only(
        &self,
        document: &pdf_syntax::Document,
        widget: ObjectId,
    ) -> Option<bool> {
        if self.scripting.overrides.is_empty() {
            return None;
        }
        crate::view::field_of_widget(document, widget)
            .and_then(|(name, _)| self.script_read_only_of(&name))
    }

    /// Whether a script has set the field `name` names read-only (`Some(true)`), writable
    /// (`Some(false)`), or neither, compared with each field a script has set a property of rather
    /// than written out as text: a page asks this of every field on it (ADRs 4693, 4933).
    pub(crate) fn script_read_only_of(&self, name: &crate::view::QualifiedName) -> Option<bool> {
        self.overrides_of(name).and_then(Overrides::read_only)
    }

    /// [`Self::script_required`] for a name the field tree holds, as [`Self::script_read_only_of`].
    pub(crate) fn script_required_of(&self, name: &crate::view::QualifiedName) -> Option<bool> {
        self.overrides_of(name).and_then(Overrides::required)
    }

    /// The properties a script has set on the field `name` names, found by comparing it with the
    /// names of the fields a script has touched, which are few, without making its text.
    fn overrides_of(&self, name: &crate::view::QualifiedName) -> Option<&Overrides> {
        self.scripting
            .overrides
            .iter()
            .find_map(|(key, overrides)| name.eq_text(key).then_some(overrides))
    }

    /// Whether a script has set this field required (`Some(true)`), optional (`Some(false)`), or
    /// neither: Table 227 bit 2 as the document's own script left it, which the form's
    /// description and a submission's bit-2 check read over the file's flag (ADR 2980).
    pub(crate) fn script_required(&self, name: &str) -> Option<bool> {
        self.scripting
            .overrides
            .get(name)
            .and_then(Overrides::required)
    }

    /// The `charLimit` a script last set on this widget, if any: Table 232's `/MaxLen` as the
    /// document's own script left it, which a later value is held to (ADR 2980).
    pub(crate) fn script_char_limit(&self, widget: ObjectId) -> Option<u32> {
        self.scripting.drawn.get(&widget).and_then(|held| {
            held.iter().rev().find_map(|property| match property {
                Property::CharLimit(limit) => Some(*limit),
                _ => None,
            })
        })
    }

    /// Records that a save has written everything this view state holds: what `this.dirty` is
    /// measured against from now on (ADR 1626).
    ///
    /// **What a host calls once [`ViewState::save`]'s update is in a file.** The host keeps its
    /// own mark of unsaved work, which is the reader's and which no script moves; this is the one a
    /// script reads.
    pub fn mark_saved(&mut self) {
        self.scripting.saved = Some(Box::new(self.written()));
    }

    /// The parts of this view state a save writes, copied.
    fn written(&self) -> Saved {
        Saved {
            edited: self.edited.clone(),
            imported: self.imported.clone(),
            reset: self.reset.clone(),
            added: self.added.clone(),
            retyped: self.retyped.clone(),
            filed: self.filed.clone(),
            unfiled: self.unfiled.clone(),
            drawn: self.scripting.drawn.clone(),
            annotations_hidden: self.scripting.annotations.hidden.clone(),
            popups_opened: self.written_windows(),
        }
    }

    /// Whether this view state holds work a save would write that no save has written:
    /// `this.dirty`.
    ///
    /// Measured against what [`Self::mark_saved`] last recorded, or against a view state as a
    /// document opens — holding no edit — where no save has been marked.
    pub(in crate::view) fn unsaved(&self) -> bool {
        match self.scripting.saved.as_deref() {
            Some(saved) => {
                saved.edited != self.edited
                    || saved.imported != self.imported
                    || saved.reset != self.reset
                    || saved.added != self.added
                    || saved.retyped != self.retyped
                    || saved.filed != self.filed
                    || saved.unfiled != self.unfiled
                    || saved.drawn != self.scripting.drawn
                    || saved.annotations_hidden != self.scripting.annotations.hidden
                    || saved.popups_opened != self.written_windows()
            }
            None => {
                !(self.edited.is_empty()
                    && self.imported.is_empty()
                    && self.reset.is_empty()
                    && self.added.is_empty()
                    && self.retyped.is_empty()
                    && self.filed.is_empty()
                    && self.unfiled.is_empty()
                    && self.scripting.drawn.is_empty()
                    && self.scripting.annotations.hidden.is_empty()
                    && self.written_windows().is_empty())
            }
        }
    }

    /// Records one sentence of [`Self::script_reports`], once.
    pub(in crate::view) fn report(&mut self, sentence: String) {
        if self.script_reports.len() < MAX_REPORTS && !self.script_reports.contains(&sentence) {
            self.script_reports.push(sentence);
        }
    }

    /// Records that a sequence of scripts ran past its budget and was stopped, with the
    /// sentence that says where: counted always, and reported even once ordinary sentences have
    /// filled the report, up to a cap of its own (ADR 3469).
    pub(in crate::view) fn report_stop(&mut self, sentence: String) {
        self.sequences_stopped = self.sequences_stopped.saturating_add(1);
        if self.script_reports.len() < MAX_REPORTS.saturating_add(MAX_STOP_REPORTS)
            && !self.script_reports.contains(&sentence)
        {
            self.script_reports.push(sentence);
        }
    }

    /// Holds every sequence of scripts to `budget` rather than the one second a person waiting on
    /// a commit is owed (ADR 1603): a commit's walk of Table 224's `/CO` (ISO 32000-2 §12.7.3),
    /// the open sequence, a document trigger's chain, an FDF file's scripts, an XFA form's
    /// activation.
    ///
    /// For a host nobody watches — RFC 0008 section 6.7's corpus walk is the one this tree has —
    /// whose figures must be a function of the bytes and not of how loaded the machine was: one
    /// second is a measure of the machine, and a document whose walk runs near it is stopped at an
    /// entry the load chooses (ADR 3469). Each script stays held to its runner's own budget, in
    /// steps and in time, and a walk to Table 224's first 4 096 entries, so a longer sequence budget
    /// is still a bound. Every stop is still counted in [`Self::sequences_stopped`] and said.
    pub fn hold_sequences_to(&mut self, budget: std::time::Duration) {
        self.sequence_budget = budget;
    }

    /// The budget every sequence of scripts is held to: [`super::MAX_SEQUENCE_TIME`] unless
    /// [`Self::hold_sequences_to`] said otherwise.
    #[must_use]
    pub fn sequence_budget(&self) -> std::time::Duration {
        self.sequence_budget
    }

    /// How many sequences of scripts were stopped by their time budget: a commit's walk of Table
    /// 224's `/CO` (ISO 32000-2 §12.7.3), the open sequence, a document trigger's chain, an FDF
    /// file's scripts, an XFA form's activation.
    ///
    /// Each such sequence is held to one second unless [`Self::hold_sequences_to`] said otherwise
    /// (ADR 1603), so how far a stopped one ran depends on the machine as well as the file: a
    /// caller that holds a figure to the bytes counts a document this answers non-zero for apart
    /// (ADR 3469).
    #[must_use]
    pub fn sequences_stopped(&self) -> usize {
        self.sequences_stopped
    }
}
