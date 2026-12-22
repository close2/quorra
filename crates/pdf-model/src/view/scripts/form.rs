//! A hybrid form's automation objects, run through the runner a host supplied (ADR 2525).
//!
//! XFA 3.3 page 379 names the moments a form's calculations are activated: the completion of the
//! merge, and a person's entry into a field. [`ViewState::activate_form_on_merge`] and
//! [`ViewState::activate_form_on_entry`] raise those two over the XFA resource §K.2 lets an
//! interactive form carry, as [`crate::xfa::Resource::activate`] orders them (ADR 2506), and
//! [`ViewState::activate_form_on_exit`] and [`ViewState::activate_form_on_enter`] raise the events
//! pages 390–391 fire when the keyboard focus moves (ADR 2566), and
//! [`ViewState::activate_form_on_click`] the `click` events page 391 fires when a mouse click
//! occurs within a field (ADR 2584), and [`ViewState::activate_form_on_mouse_down`] and
//! [`ViewState::activate_form_on_mouse_up`] the `mouseDown` and `mouseUp` events page 392 fires
//! when a mouse button is pressed or released within one (ADR 2627), and
//! [`ViewState::activate_form_before_save`], [`ViewState::activate_form_after_save`],
//! [`ViewState::activate_form_before_submit`] and [`ViewState::activate_form_after_submit`] the
//! pre- and post-events pages 388–389 fire around a save and a submit (ADR 2702), and
//! [`ViewState::activate_form_before_print`], [`ViewState::activate_form_after_print`] and
//! [`ViewState::activate_form_on_close`] page 388's around a print and at the close (ADR 2777),
//! and
//! [`ViewState::activate_form_before_selection`] and [`ViewState::activate_form_on_selection`] the
//! `enter` and `exit` page 392 fires around a choice list's selection commit (ADR 2707). Every
//! activation is given the validation state of the form's containers the view state keeps, whose
//! changes fire `validationState` (pages 396–397; ADR 2706). **The
//! scripts run in the runner**, never here: this crate reads no script language and does not depend
//! on one (ADR 2482), so [`ScriptRunner::run_form_script`] is the one call that carries a script
//! out, and a runner that has none refuses it by name. What the scripts computed lands in the edit
//! log as a person's typing does, and what `override` asks a host to present is held for it
//! ([`ViewState::take_form_overrides`]), as are the messages of the script tests the form fails
//! ([`ViewState::take_form_validations`], ADR 2696).
//!
//! Only a form XFA 3.3 does not call dynamic is activated: a `NeedsRendering` document or a
//! template whose containers occur a varying number of times is the dynamic half's (Q639), and
//! says so once instead of half-running.

use std::sync::Arc;

use super::{Document, Duration, Instant, ObjectId, ScriptRunner, ViewState};
use crate::xfa::{Change, Form, FormLanguage, Limits, Overridden, Ran, Resource, Runner, Stimulus};

/// Most field names kept as entered by a person: a document's fields are its own, and a name past
/// this many is not remembered for the merge (principle 3).
pub(super) const MAX_ENTERED_FIELDS: usize = 10_000;

/// Most validation messages held for a host that has not taken them: a form fails as many script
/// tests as it states, and a host that never asks is not made to hold them all (principle 3).
pub(super) const MAX_HELD_VALIDATIONS: usize = 256;

/// The form's resource as this view state has read it: not yet asked, or what the document has.
///
/// Compared by identity, as [`super::Runner`] is, because two view states hold the same resource
/// only where they hold the same one.
#[derive(Debug, Clone, Default)]
pub(super) struct FormResource(Option<Held>);

/// What a document has of an XFA form to activate.
#[derive(Debug, Clone)]
enum Held {
    /// No XFA resource.
    Nothing,
    /// A resource that can be activated.
    Resource(Arc<Resource>),
    /// A resource that cannot, and the sentence saying why (Q639 for the dynamic half).
    Refused(String),
}

impl PartialEq for FormResource {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (None, None) | (Some(Held::Nothing), Some(Held::Nothing)) => true,
            (Some(Held::Resource(mine)), Some(Held::Resource(theirs))) => Arc::ptr_eq(mine, theirs),
            (Some(Held::Refused(mine)), Some(Held::Refused(theirs))) => mine == theirs,
            _ => false,
        }
    }
}

/// A field a person's entry hit the `override` of, for a host to present (XFA 3.3 page 642).
///
/// Closed, and not `#[non_exhaustive]`, for `doc/ui-boundary.md`'s reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormOverride {
    /// The field, by its PDF field name.
    pub field: String,
    /// What the calculation's `override` asks the host to present.
    pub mode: FormOverrideMode,
}

/// What a calculation's `override` asks a host to present when a person enters a value into a
/// calculated field (XFA 3.3 pages 641–642).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormOverrideMode {
    /// `error`: an error message, and the calculated value replaced the entry.
    Error,
    /// `warning`: a warning, and the entry stands; the person's choice to dismiss the warning, which
    /// would put the calculated value back, is not carried out here (ADR 2525).
    Warning,
}

/// What the pre-event of an action — a save or a submit — did (XFA 3.3 pages 387–389 and 402).
///
/// Closed, and not `#[non_exhaustive]`, for `doc/ui-boundary.md`'s reason.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FormAction {
    /// Whether a value changed, which is ink to draw again.
    pub changed: bool,
    /// Whether a script set `$event.cancelAction`, which page 402 says "causes the action to
    /// abort".
    pub cancelled: bool,
}

/// What raised an activation: page 379's two stimuli, a move of the keyboard focus (pages
/// 390–391), each half of which is [`Stimulus`]'s own, a click, and the open sequence's end.
#[derive(Debug, Clone, Copy)]
enum Raised<'a> {
    /// The completion of the merge.
    Merge,
    /// A person's entry into the field `name`, which showed `before` before it where the caller
    /// said (XFA 3.3 page 400's `prevText`).
    Entry {
        name: &'a str,
        before: Option<&'a str>,
    },
    /// The focus reached `reached` from `leaving`, alike ([`Stimulus::Enter`]).
    Enter {
        reached: (&'a str, Option<&'a str>),
        leaving: Option<(&'a str, Option<&'a str>)>,
    },
    /// A mouse click occurred within the field of this PDF name, on the button of this on value
    /// where the field is an exclusion group ([`Stimulus::Click`]); the four after it alike.
    Click(&'a str, Option<&'a str>),
    /// A mouse button was pressed within the field of this PDF name.
    MouseDown(&'a str, Option<&'a str>),
    /// A mouse button was released within the field of this PDF name.
    MouseUp(&'a str, Option<&'a str>),
    /// The pointer moved into the region of the field of this PDF name.
    MouseEnter(&'a str, Option<&'a str>),
    /// The pointer moved out of the region of the field of this PDF name.
    MouseExit(&'a str, Option<&'a str>),
    /// A person dismissed the warning page 642 presents for an entry into the field of this PDF
    /// name.
    Dismissed(&'a str),
    /// The open sequence ended: the Form DOM's `ready` and the application's `docReady` (pages 388
    /// and 704).
    Ready,
    /// A stimulus the caller builds whole: a pre- or post-event of a save or a submit
    /// ([`Stimulus::PreSave`] and the three after it), a focus leaving a field, whose stimulus
    /// says whether a selection commit fired its `exit` already, and a choice list's selection
    /// commit and re-entry ([`Stimulus::Selected`], [`Stimulus::Reentered`]).
    Action(Stimulus<'a>),
}

impl<'a> Raised<'a> {
    /// The stimulus this is. An entry's names and what each field showed are owned by the caller,
    /// which builds its stimulus itself, so an entry here names no field.
    fn stimulus(self) -> Stimulus<'a> {
        match self {
            Raised::Merge => Stimulus::Merge,
            Raised::Entry { .. } => Stimulus::Entry {
                entered: &[],
                before: &[],
                typing: &[],
            },
            Raised::Enter { reached, leaving } => Stimulus::Enter {
                reached: reached.0,
                leaving: leaving.map(|(name, _)| name),
                reached_button: reached.1,
                leaving_button: leaving.and_then(|(_, button)| button),
            },
            Raised::Click(clicked, button) => Stimulus::Click { clicked, button },
            Raised::MouseDown(pressed, button) => Stimulus::MouseDown { pressed, button },
            Raised::MouseUp(released, button) => Stimulus::MouseUp { released, button },
            Raised::MouseEnter(entered, button) => Stimulus::MouseEnter { entered, button },
            Raised::MouseExit(exited, button) => Stimulus::MouseExit { exited, button },
            Raised::Ready => Stimulus::Ready,
            Raised::Dismissed(field) => Stimulus::Dismissed { field },
            Raised::Action(stimulus) => stimulus,
        }
    }
}

/// A runner seen as the [`Runner`] an activation runs its scripts through, counting the scripts
/// that ran to an end and holding the whole activation to the view state's sequence budget.
///
/// Each script is held to its runner's own deadline, and an activation may run ten thousand of
/// them (`Limits::DEFAULT`), so thirty calculations each just under the deadline would hold the
/// window for seconds. Past the sequence budget a script is not run and reports the largest step
/// count, which ends the activation as a spent step budget does: every value it calculated is
/// dropped, and `timed_out` lets the caller say that it was the clock (ADR 2525).
struct ThroughRunner<'r> {
    runner: &'r dyn ScriptRunner,
    ran: usize,
    started: Instant,
    budget: Duration,
    timed_out: bool,
}

impl<'r> ThroughRunner<'r> {
    fn new(runner: &'r dyn ScriptRunner, started: Instant, budget: Duration) -> Self {
        Self {
            runner,
            ran: 0,
            started,
            budget,
            timed_out: false,
        }
    }
}

impl Runner for ThroughRunner<'_> {
    fn run(
        &mut self,
        form: &mut Form<'_>,
        node: usize,
        language: FormLanguage,
        script: &str,
        steps_left: u64,
    ) -> Ran {
        if self.timed_out || self.started.elapsed() > self.budget {
            self.timed_out = true;
            return Ran {
                steps: u64::MAX,
                outcome: Err(format!(
                    "the scripts' sequence budget of {} ms was spent before it ran",
                    self.budget.as_millis()
                )),
            };
        }
        let ran = self
            .runner
            .run_form_script(form, node, language, script, steps_left);
        if ran.outcome.is_ok() {
            self.ran = self.ran.saturating_add(1);
        }
        ran
    }
}

impl ViewState {
    /// Activates the calculations of the document's XFA form for the completion of its merge, in
    /// page 379's order, through the runner a host supplied (XFA 3.3 pages 379 and 407).
    ///
    /// A document with no XFA form and a form that is a dynamic one run nothing; the last says so
    /// in [`Self::script_reports`] where a runner is supplied. A view state with no runner runs no
    /// script, and carries out what of the merge is not one: every field's format test, page
    /// 382's initialization, and the `submit` of any event it raises (ADR 2767). Answers whether a
    /// value changed, which is ink to draw again.
    ///
    /// **A person's entry made before the merge stands.** A runner that arrives late — a reader at
    /// `ask` who answers after typing — finds values a person entered, and a merge that wrote the
    /// calculated value over one would lose input that page 642 says an `override` of `warning`
    /// keeps. So the merge leaves the entered fields as they are and then raises each entry as an
    /// entry, which is the rule page 379 gives it: an `error` replaces the entry and says so, a
    /// `warning` or a disabled calculation keeps it (ADR 2525 item 2). The cost is a second
    /// activation, and the notices arrive with the merge instead of with the keystroke.
    ///
    /// **The open sequence ends with `ready`.** Once the merge and the entries it raises again are
    /// done, the `ready` events bound to the Form DOM run, which page 388 fires after the merge's
    /// calculations and validations, and then the `docReady` events bound to the application,
    /// which page 388 puts after the Form DOM's `ready` and before the document is rendered; this
    /// is the one call that raises them, so a sequence raises them once. They are an activation
    /// of their own under the same sequence clock, so a `ready` script that never ends is stopped
    /// within the one second the merge started, keeps nothing and leaves the form as the merge
    /// left it. The same activation names the events whose `listen` or `ref` this reader does not
    /// follow (ADR 2606).
    pub fn activate_form_on_merge(&mut self, document: &Document) -> bool {
        let started = Instant::now();
        let merged = self.activate_form(document, Raised::Merge, started);
        let ready = self.activate_form(document, Raised::Ready, started);
        merged || ready
    }

    /// Activates the calculations that depend on the field `name`, which a person just committed a
    /// value to, in page 379's order (XFA 3.3 pages 379 and 641–642). `before` is what the field
    /// showed before the typing began, where the caller knows it, which the field's `change`
    /// event reads as `$event.prevText` (page 400).
    ///
    /// The entered field is put to its format test (pages 382 and 396) whether or not a runner
    /// is supplied, since the test is no script (ADRs 2727, 2767).
    pub fn activate_form_on_entry(
        &mut self,
        document: &Document,
        name: &str,
        before: Option<&str>,
    ) -> bool {
        if self.scripting.form_entered.len() < MAX_ENTERED_FIELDS {
            self.scripting.form_entered.insert(name.to_owned());
        }
        self.activate_form(document, Raised::Entry { name, before }, Instant::now())
    }

    /// Holds what the window handed the field `name` a person is typing into, the whole text
    /// before the field's limits cut it and whether it fills the field to its room, with whether
    /// an arrow key made it as the window last said ([`Self::set_keys`]), until the commit's
    /// `change` event reads them as `$event.fullText` and `$event.keyDown` and its `full` event
    /// fires where the field is full (XFA 3.3 pages 391, 402 and 406; ADRs 2732, 2783). `None`
    /// forgets the field: a choice or a clear is whole when it is made and no typing is under way.
    pub(in crate::view) fn hold_typing(
        &mut self,
        name: &crate::view::QualifiedName,
        typed: Option<(&str, bool)>,
    ) {
        let Some((whole, full)) = typed else {
            self.scripting.form_typing.remove(name);
            return;
        };
        let typing = crate::xfa::Typing {
            whole: whole.to_owned(),
            arrows: self.scripting.keys.arrows,
            full,
        };
        if let Some(held) = self.scripting.form_typing.get_mut(name) {
            *held = typing;
        } else if self.scripting.form_typing.len() < MAX_ENTERED_FIELDS {
            self.scripting.form_typing.insert(name.clone(), typing);
        }
    }

    /// Runs the `exit` events of the keyboard focus leaving the field `left` for the field
    /// `reaching`, or for no field (XFA 3.3 pages 390–391): the field's, and those of each
    /// subform and exclusion group around it that the focus goes out of, followed by the
    /// calculations that depend on what the events changed (page 379). Answers whether a value
    /// changed, which is ink to draw again.
    ///
    /// A host calls it after the commit a loss of focus makes, so that an `exit` script reads the
    /// person's entry. The events are one activation under the sequence budget of one second, and
    /// one that is stopped drops what its scripts changed and leaves the entry as the person made
    /// it.
    ///
    /// Each field comes with the on value of the widget the focus is on
    /// ([`crate::form::button_on_value`]), which, for an exclusion group, names the group's field
    /// whose `exit` and `enter` page 391 fires (ADR 2698); `None` for any other field.
    ///
    /// Where `left` is the choice list whose own `exit` fired at a selection commit with no
    /// `enter` since ([`Self::activate_form_on_selection`]), page 392's XFA 2.4 behaviour has
    /// paired that `exit` already, so only the containers the focus goes out of fire theirs.
    ///
    /// `committed` is what happened to the value of `left` as the focus left it — committed by
    /// a click, Enter or a tab, or not committed where a person pressed Escape — which the
    /// field's `exit` scripts read as `$event.commitKey` (page 402); `None` where the host cannot
    /// say, which leaves the property unoffered (ADRs 2726, 2756).
    pub fn activate_form_on_exit(
        &mut self,
        document: &Document,
        left: (&str, Option<&str>),
        reaching: Option<(&str, Option<&str>)>,
        committed: Option<crate::xfa::Exited>,
    ) -> bool {
        let selected = self.scripting.form_selected.take();
        let stimulus = Stimulus::Exit {
            left: left.0,
            reaching: reaching.map(|(name, _)| name),
            left_button: left.1,
            reaching_button: reaching.and_then(|(_, button)| button),
            exited_at_selection: selected.as_deref() == Some(left.0),
            committed,
        };
        self.activate_form(document, Raised::Action(stimulus), Instant::now())
    }

    /// Runs the `exit` events of the choice list `field`, in which a person committed a selection
    /// by a click or Enter while it keeps the focus (XFA 3.3 page 392): XFA 2.4 fires the field's
    /// own `exit` though the focus remains, as the versions before it did. Answers whether a value
    /// changed. A host calls it after the commit, so that the `exit` script reads the selection,
    /// and only for a field that holds the keyboard focus (ADR 2707).
    /// A field that is no choice list runs nothing.
    ///
    /// `committed` is [`crate::view::CommitKey::Enter`] where the host says Enter committed the
    /// selection, which the `exit` scripts read as page 402's `$event.commitKey` 2; `None` for a
    /// click on an item, which page 402's four values do not describe (ADR 2755).
    pub fn activate_form_on_selection(
        &mut self,
        document: &Document,
        field: impl crate::view::FieldAddress,
        committed: Option<crate::view::CommitKey>,
    ) -> bool {
        if !matches!(self.held_form(document), Held::Resource(_)) {
            return false;
        }
        // XFA's SOM addresses the field by its text, made here for a document that holds a form.
        let field = field.addressed().to_string();
        let field = field.as_str();
        if !self.form_choice_list(document, field) {
            return false;
        }
        self.scripting.form_selected = Some(field.to_owned());
        self.activate_form(
            document,
            Raised::Action(Stimulus::Selected { field, committed }),
            Instant::now(),
        )
    }

    /// Runs the `enter` events of the choice list `field` where a person begins another selection
    /// in it after [`Self::activate_form_on_selection`], the focus never having left it (XFA 3.3
    /// page 392): XFA 2.4 fires the field's own `enter` again, with `$event.reenter` true (page
    /// 403), and a template that asks for the behaviour of the versions before it runs nothing
    /// (pages 392–393). A host calls it before the commit of the next selection; a field whose
    /// own `exit` has not fired since the focus reached it runs nothing, since its `enter` is
    /// unpaired. Answers whether a value changed (ADR 2707).
    pub fn activate_form_before_selection(
        &mut self,
        document: &Document,
        field: impl crate::view::FieldAddress,
    ) -> bool {
        let field = field.addressed();
        if !self
            .scripting
            .form_selected
            .as_deref()
            .is_some_and(|selected| field.eq_text(selected))
        {
            return false;
        }
        // The selection held is the field's name as text, which XFA's SOM addresses it by.
        let Some(selected) = self.scripting.form_selected.take() else {
            return false;
        };
        self.activate_form(
            document,
            Raised::Action(Stimulus::Reentered { field: &selected }),
            Instant::now(),
        )
    }

    /// Runs the `preOpen` events of the drop-down choice list `field`, which page 392 fires when a
    /// person clicks the symbol that drops the list down or presses the key sequence that does,
    /// and not for Enter, followed by the calculations that depend on what they changed. A host
    /// calls it before the list is displayed, so that what the scripts change is what the person
    /// sees. A field that is no drop-down — a list displayed `always` or for `multiSelect` (page
    /// 653) — runs nothing.
    ///
    /// **[`FormAction::cancelled`] does not keep the list closed here**, for the save's reason
    /// ([`Self::activate_form_before_save`]): page 399 has `cancelAction` cancel "whatever action
    /// fired the event", and a person dropping a list down to choose a field's value is the
    /// reader's own filling-in, so the caller asks its level with
    /// `crate::restriction::Restriction::OpeningCancelled` against
    /// `crate::restriction::Operation::FillInForm` (ADR 2791).
    pub fn activate_form_before_opening(
        &mut self,
        document: &Document,
        field: impl crate::view::FieldAddress,
    ) -> FormAction {
        if !matches!(self.held_form(document), Held::Resource(_)) {
            return FormAction::default();
        }
        // XFA's SOM addresses the field by its text, made here for a document that holds a form.
        let field = field.addressed().to_string();
        let field = field.as_str();
        if !self.form_drop_down(document, field) {
            return FormAction::default();
        }
        self.run_form(
            document,
            Raised::Action(Stimulus::PreOpen { field }),
            Instant::now(),
        )
    }

    /// Runs the `postOpen` events of the drop-down choice list `field`, which page 392 fires
    /// "after the combo box is displayed" and "when the display of the combo box fails, to ensure
    /// that any cleanup code is executed". A host calls it once the list is shown or could not be,
    /// and after an opening the reader's level declined, page 400's cleanup of the `preOpen` that
    /// fired. Answers whether a value changed (ADR 2791).
    pub fn activate_form_after_opening(
        &mut self,
        document: &Document,
        field: impl crate::view::FieldAddress,
    ) -> bool {
        if !matches!(self.held_form(document), Held::Resource(_)) {
            return false;
        }
        // XFA's SOM addresses the field by its text, made here for a document that holds a form.
        let field = field.addressed().to_string();
        let field = field.as_str();
        if !self.form_drop_down(document, field) {
            return false;
        }
        self.activate_form(
            document,
            Raised::Action(Stimulus::PostOpen { field }),
            Instant::now(),
        )
    }

    /// Runs the `enter` events of the keyboard focus reaching the field `reached` from the field
    /// `leaving`, or from no field (XFA 3.3 pages 390–391): those of each subform and exclusion
    /// group around it that the focus comes into, and the field's, followed by the calculations
    /// that depend on what the events changed (page 379). Answers whether a value changed. Each
    /// field comes with its widget's on value, as [`Self::activate_form_on_exit`]'s do.
    pub fn activate_form_on_enter(
        &mut self,
        document: &Document,
        reached: (&str, Option<&str>),
        leaving: Option<(&str, Option<&str>)>,
    ) -> bool {
        self.scripting.form_selected = None;
        self.activate_form(document, Raised::Enter { reached, leaving }, Instant::now())
    }

    /// Runs the `click` events of the field `clicked`, within whose region a mouse click occurred
    /// (XFA 3.3 page 391), followed by the calculations that depend on what the events changed
    /// (page 379). Answers whether a value changed, which is ink to draw again.
    ///
    /// Page 390 gives a subform and an exclusion group no `click`, so the field is the object the
    /// click happens on, and an enclosing container's event hears it only where its `listen` is
    /// `refAndDescendents` (page 387; ADRs 2584, 2626). Where `clicked` is an exclusion group,
    /// whose PDF field is one for all its buttons, `button` is the on value of the widget clicked
    /// ([`crate::form::button_on_value`]) and names the group's field the click was within (ADR 2698);
    /// the four pointer methods after this one take it alike. The events are one activation under the
    /// sequence budget of one second, and one that is stopped drops what its scripts changed and
    /// leaves every value a person entered as it was. With no runner supplied no script runs, and a
    /// `submit` in an event's place (page 703) is still held for the host ([`Self::take_form_submits`],
    /// ADR 2767): it is the submit-form action the template states, under the host's submit level.
    pub fn activate_form_on_click(
        &mut self,
        document: &Document,
        clicked: &str,
        button: Option<&str>,
    ) -> bool {
        self.activate_form(document, Raised::Click(clicked, button), Instant::now())
    }

    /// Carries out a person's answer to the warning XFA 3.3 page 642 presents for an entry into
    /// the field `field`, whose calculation's `override` is `warning` ([`FormOverrideMode::Warning`]).
    /// Page 642 gives two choices: to override, which keeps the entry and is what the entry
    /// already did, so `dismissed` false changes nothing; and to dismiss, which leaves the
    /// calculated value undisturbed, so `dismissed` true runs the field's calculation again in an
    /// activation of its own, under the sequence budget of one second, its value replacing the
    /// entry, and the field is no longer one a person entered, which a later merge would leave as
    /// it is (ADR 2697). Answers whether a value changed, which is ink to draw again.
    pub fn answer_form_warning(
        &mut self,
        document: &Document,
        field: &str,
        dismissed: bool,
    ) -> bool {
        if !dismissed {
            return false;
        }
        self.scripting.form_entered.remove(field);
        self.activate_form(document, Raised::Dismissed(field), Instant::now())
    }

    /// Carries out a person's answer to the warning XFA 3.3 page 385 presents when the script tests
    /// of `containers`, whose `scriptTest` is `warning`, fail (ADR 2698). Page 385 gives two
    /// choices: to override, which contravenes the constraint and keeps the value, and is what
    /// the entry already did, so `dismissed` false changes nothing; and to dismiss, by which the
    /// person "wishes to return to the form, so that s/he may satisfy this constraint", so
    /// `dismissed` true asks a host for the keyboard focus on the first widget of the first of
    /// `containers` the document names as a field, as a script's `setFocus` asks for it. A
    /// container that is no field — a subform's script test — has no widget to return to.
    pub fn answer_form_validation(
        &mut self,
        document: &Document,
        containers: &[String],
        dismissed: bool,
    ) {
        if !dismissed {
            return;
        }
        let table = crate::view::widgets_by_field_name(document);
        if let Some(field) = containers
            .iter()
            .find(|name| table.get(name).is_some_and(|widgets| !widgets.is_empty()))
        {
            self.scripting.focus = Some(super::FocusRequest {
                field: field.clone(),
                widget: 0,
            });
        }
    }

    /// Runs the `mouseDown` events of the field `pressed`, within whose region a mouse button was
    /// pressed (XFA 3.3 page 392), followed by the calculations that depend on what the events
    /// changed (page 379). Answers whether a value changed, which is ink to draw again. The
    /// events reach what [`Self::activate_form_on_click`]'s reach, under the same budget.
    pub fn activate_form_on_mouse_down(
        &mut self,
        document: &Document,
        pressed: &str,
        button: Option<&str>,
    ) -> bool {
        self.activate_form(document, Raised::MouseDown(pressed, button), Instant::now())
    }

    /// Runs the `mouseUp` events of the field `released`, within whose region a mouse button was
    /// released (XFA 3.3 page 392) wherever it was pressed, followed by the calculations that
    /// depend on what the events changed (page 379). Answers whether a value changed. The events
    /// reach what [`Self::activate_form_on_click`]'s reach, under the same budget.
    pub fn activate_form_on_mouse_up(
        &mut self,
        document: &Document,
        released: &str,
        button: Option<&str>,
    ) -> bool {
        self.activate_form(document, Raised::MouseUp(released, button), Instant::now())
    }

    /// Runs the `mouseEnter` events of the field `entered`, into whose region the pointer moved
    /// with a button up or down (XFA 3.3 page 391), followed by the calculations that depend on
    /// what the events changed (page 379). Answers whether a value changed. The events reach what
    /// [`Self::activate_form_on_click`]'s reach, under the same budget (ADR 2647).
    pub fn activate_form_on_mouse_enter(
        &mut self,
        document: &Document,
        entered: &str,
        button: Option<&str>,
    ) -> bool {
        self.activate_form(
            document,
            Raised::MouseEnter(entered, button),
            Instant::now(),
        )
    }

    /// Runs the `mouseExit` events of the field `exited`, out of whose region the pointer moved
    /// with a button up or down (XFA 3.3 page 391), followed by the calculations that depend on
    /// what the events changed (page 379). Answers whether a value changed, under the budget of
    /// [`Self::activate_form_on_mouse_enter`].
    pub fn activate_form_on_mouse_exit(
        &mut self,
        document: &Document,
        exited: &str,
        button: Option<&str>,
    ) -> bool {
        self.activate_form(document, Raised::MouseExit(exited, button), Instant::now())
    }

    /// Runs the `preSave` events bound to the application, which page 388 fires "just before the
    /// form data is written out in PDF", followed by the calculations that depend on what they
    /// changed (page 379), and then, where the form's `config` lists `preSave` (page 1340), the
    /// script test of every container, whose failures are held for a host as an entry's are
    /// ([`Self::take_form_validations`]). A host calls it before [`Self::save`], so that what
    /// the scripts wrote is in the update. [`FormAction::changed`] is whether a value changed,
    /// which is ink to draw again.
    ///
    /// **[`FormAction::cancelled`] does not cancel the save here.** Page 402 has a script's
    /// `$event.cancelAction` abort the action, and a save is the reader's own: the document
    /// declining it is a document's restriction on its reader, which `CLAUDE.md` makes the
    /// reader's to set, so the caller asks its level with
    /// `crate::restriction::Restriction::SaveCancelled` against
    /// `crate::restriction::Operation::Save` and writes, asks, warns or refuses as the verdict
    /// says. Page 1340 has the validations a save runs leave it written "regardless", and they
    /// do here (ADR 2763).
    pub fn activate_form_before_save(&mut self, document: &Document) -> FormAction {
        self.run_form(document, Raised::Action(Stimulus::PreSave), Instant::now())
    }

    /// Runs the `postSave` events bound to the application, which page 388 fires "just after the
    /// form has been written out in PDF", followed by the calculations that depend on what they
    /// changed. A host calls it once [`Self::save`] has written the update, and after a save the
    /// reader's level declined, because page 400's cleanup fires the post-event of every
    /// pre-event that fired ("pre-events push their matching post-events onto a last-in first-out
    /// stack"); a value a script changes is an edit the next save writes. Answers whether a value
    /// changed.
    pub fn activate_form_after_save(&mut self, document: &Document) -> bool {
        self.run_form(document, Raised::Action(Stimulus::PostSave), Instant::now())
            .changed
    }

    /// Runs the `prePrint` events bound to the application, which page 388 fires "just before
    /// rendering for print begins", followed by the calculations that depend on what they changed
    /// (page 379). A host calls it before the pages are interpreted for paper, so that what the
    /// scripts wrote is printed. [`FormAction::changed`] is whether a value changed.
    ///
    /// **[`FormAction::cancelled`] does not cancel the print here**, for the save's reason
    /// ([`Self::activate_form_before_save`]): page 399 has `cancelAction` cancel "whatever action
    /// fired the event", and a print is the reader's own, so the caller asks its level with
    /// `crate::restriction::Restriction::PrintCancelled` against
    /// `crate::restriction::Operation::Print` (ADR 2777). The form's null, datatype and format
    /// tests before a print are [`crate::xfa::before_print`]'s, which the caller runs after this,
    /// over what the scripts left (ADR 7182).
    pub fn activate_form_before_print(&mut self, document: &Document) -> FormAction {
        self.run_form(document, Raised::Action(Stimulus::PrePrint), Instant::now())
    }

    /// Runs the `postPrint` events bound to the application, which page 388 fires "just after the
    /// rendered form has been sent to the printer, spooler, or output destination". A host calls
    /// it when the print operation ends, and after a print the reader's level declined, page
    /// 400's cleanup of the `prePrint` that fired. Answers whether a value changed.
    pub fn activate_form_after_print(&mut self, document: &Document) -> bool {
        self.run_form(
            document,
            Raised::Action(Stimulus::PostPrint),
            Instant::now(),
        )
        .changed
    }

    /// Runs page 388's `docClose`, "at the very end of processing if and only if all validations
    /// succeeded": every container's validations, and the `docClose` events bound to the
    /// application where none fails at the level `error`. A host calls it as the document closes;
    /// what the scripts change is not written anywhere, as page 388 says the event "comes too
    /// late to modify the saved document", and what they say is reported (ADR 2777).
    pub fn activate_form_on_close(&mut self, document: &Document) {
        self.run_form(document, Raised::Action(Stimulus::DocClose), Instant::now());
    }

    /// Runs the `preSubmit` events bound to the Form DOM, which page 389 fires before the data is
    /// validated and submitted so that a script "has the chance to examine and alter the data
    /// before it is submitted", followed by the calculations that depend on what they changed,
    /// and then, where the form's `config` lists `preSubmit` (page 1340's default), the script
    /// test of every container, held for a host as an entry's are. `widget` is the widget a click
    /// on which raised the submit, where one did: its field's click gives the events their
    /// primary properties (page 398). A host calls it before composing the submission, so that
    /// what the scripts wrote is in it.
    ///
    /// [`FormAction::cancelled`] is page 402's abort: a script set `$event.cancelAction`, and
    /// the caller does not submit and then calls [`Self::activate_form_after_submit`], which page
    /// 389 fires "\[a]fter a cancelled or failed submit operation" too (ADR 2702). A failed script
    /// test does not cancel it: the null, datatype and format tests a submit runs are named and
    /// not enforced (ADR 2475), and the script test is one of the same validations (ADR 2703).
    pub fn activate_form_before_submit(
        &mut self,
        document: &Document,
        widget: Option<ObjectId>,
    ) -> FormAction {
        let clicked = clicked_field(document, widget);
        self.activate_form_before_form_submit(document, clicked.as_ref())
    }

    /// [`Self::activate_form_before_submit`] for a `submit` the form's own event performed
    /// ([`Self::take_form_submits`]), whose click the [`crate::xfa::FormSubmit`] names by field
    /// rather than by widget (ADR 2738).
    pub fn activate_form_before_form_submit(
        &mut self,
        document: &Document,
        clicked: Option<&(String, Option<String>)>,
    ) -> FormAction {
        let (field, button) = match clicked {
            Some((field, button)) => (Some(field.as_str()), button.as_deref()),
            None => (None, None),
        };
        self.run_form(
            document,
            Raised::Action(Stimulus::PreSubmit {
                clicked: field,
                button,
            }),
            Instant::now(),
        )
    }

    /// Runs the `postSubmit` events bound to the Form DOM, which page 389 fires once a submit has
    /// ended: answered, cancelled or failed. `widget` is as [`Self::activate_form_before_submit`]'s.
    /// Answers whether a value changed.
    pub fn activate_form_after_submit(
        &mut self,
        document: &Document,
        widget: Option<ObjectId>,
    ) -> bool {
        let clicked = clicked_field(document, widget);
        self.activate_form_after_form_submit(document, clicked.as_ref())
    }

    /// [`Self::activate_form_after_submit`] for a `submit` the form's own event performed, as
    /// [`Self::activate_form_before_form_submit`] is (ADR 2738).
    pub fn activate_form_after_form_submit(
        &mut self,
        document: &Document,
        clicked: Option<&(String, Option<String>)>,
    ) -> bool {
        let (field, button) = match clicked {
            Some((field, button)) => (Some(field.as_str()), button.as_deref()),
            None => (None, None),
        };
        self.run_form(
            document,
            Raised::Action(Stimulus::PostSubmit {
                clicked: field,
                button,
            }),
            Instant::now(),
        )
        .changed
    }

    /// The fields whose `override` asks a host to present a message since a host last took them, in
    /// the order a person entered them.
    pub fn take_form_overrides(&mut self) -> Vec<FormOverride> {
        std::mem::take(&mut self.scripting.form_overrides)
    }

    /// The `submit`s the XFA form's events performed since a host last took them, in the order
    /// they fired (XFA 3.3 pages 450–453 and 858; ADR 2738). A host carries out each as the
    /// submit-form action it holds: [`Self::activate_form_before_form_submit`], then
    /// [`crate::submission::compose`] and the host's submit policy, then
    /// [`Self::activate_form_after_form_submit`] where nothing was sent, as page 446's standard
    /// submit processing orders them.
    pub fn take_form_submits(&mut self) -> Vec<crate::xfa::FormSubmit> {
        std::mem::take(&mut self.scripting.form_submits)
    }

    /// The messages of the script tests the XFA form failed since a host last took them, in the
    /// order the activations ran: each a group of containers page 386's `validationMessaging`
    /// makes one message of, which page 383 asks a host to present (ADR 2696).
    pub fn take_form_validations(&mut self) -> Vec<Vec<crate::xfa::Invalid>> {
        std::mem::take(&mut self.scripting.form_invalid)
    }

    /// The form's resource, read the first time it is asked for.
    /// Whether the document's XFA form, where it has one to activate, makes `field` a choice list.
    fn form_choice_list(&mut self, document: &Document, field: &str) -> bool {
        matches!(self.held_form(document), Held::Resource(resource) if resource.is_choice_list(field))
    }

    fn form_drop_down(&mut self, document: &Document, field: &str) -> bool {
        matches!(self.held_form(document), Held::Resource(resource) if resource.drops_down(field))
    }

    /// Whether the document states an XFA form this view reads, run or refused: what a commit, a
    /// focus change or a pointer event asks before activating the form, whose events address a
    /// field by its name as text, so that a field of a document with none is not written out for
    /// it (ADR 4933).
    pub fn holds_form(&mut self, document: &Document) -> bool {
        !matches!(self.held_form(document), Held::Nothing)
    }

    fn held_form(&mut self, document: &Document) -> &Held {
        self.scripting.form.0.get_or_insert_with(|| {
            let Some(stated) = crate::xfa::stated(document).filter(|stated| stated.resource) else {
                return Held::Nothing;
            };
            if stated.needs_rendering {
                return Held::Refused(
                    "the document asks to be regenerated when opened (Table 29's \
                     /NeedsRendering), so its XFA form is a dynamic one (Q639)"
                        .to_owned(),
                );
            }
            match Resource::read(document) {
                Some(Ok(resource)) => match resource.template.dynamic() {
                    Some(why) => {
                        Held::Refused(format!("its XFA form is a dynamic one: {why} (Q639)"))
                    }
                    None => Held::Resource(Arc::new(resource)),
                },
                Some(Err(error)) => {
                    Held::Refused(format!("its XFA resource does not read: {error}"))
                }
                None => Held::Nothing,
            }
        })
    }

    /// `started` is when the sequence began: a merge and the entries it re-raises are one sequence
    /// and share one budget.
    fn activate_form(&mut self, document: &Document, raised: Raised<'_>, started: Instant) -> bool {
        self.run_form(document, raised, started).changed
    }

    /// [`Self::activate_form`], answering whether a pre-event's script cancelled its action too.
    fn run_form(
        &mut self,
        document: &Document,
        raised: Raised<'_>,
        started: Instant,
    ) -> FormAction {
        let runner = self.runner.0.clone();
        let resource = match self.held_form(document).clone() {
            Held::Resource(resource) => resource,
            // Where no script runs, the level has said what of the form does not run.
            Held::Refused(why) if runner.is_some() => {
                if matches!(raised, Raised::Merge) {
                    self.report(format!("the XFA form's calculations are not run: {why}"));
                }
                return FormAction::default();
            }
            Held::Refused(_) | Held::Nothing => return FormAction::default(),
        };
        // The pointer crosses widgets on nearly every movement, and a form with no event of the
        // crossing has nothing to run, so it is not given a whole activation of the form.
        // A form with no `docClose` event is not validated as it closes either (ADR 2777).
        let crossing = match raised {
            Raised::MouseEnter(..) => Some("mouseEnter"),
            Raised::MouseExit(..) => Some("mouseExit"),
            Raised::Action(Stimulus::DocClose) => Some("docClose"),
            _ => None,
        };
        if crossing.is_some_and(|activity| !resource.has_activity(activity)) {
            return FormAction::default();
        }
        let table = crate::view::field_table(document, crate::view::Omitted::Calculation);
        let fields = self.form_fields(document, &table);
        let (entered, shown, typing) = match raised {
            Raised::Entry { name, before } => (
                vec![name.to_owned()],
                vec![before.map(str::to_owned)],
                vec![
                    self.scripting
                        .form_typing
                        .remove(&crate::view::QualifiedName::parse(name)),
                ],
            ),
            _ => (Vec::new(), Vec::new(), Vec::new()),
        };
        let stimulus = match raised {
            Raised::Entry { .. } => Stimulus::Entry {
                entered: &entered,
                before: &shown,
                typing: &typing,
            },
            other => other.stimulus(),
        };
        // What a person entered before this merge stands under it (the merge's own comment).
        let before_the_merge: Vec<String> = match raised {
            Raised::Merge => self
                .scripting
                .form_entered
                .iter()
                .filter(|name| table.contains_key(name))
                .cloned()
                .collect(),
            _ => Vec::new(),
        };
        let (activation, timed_out) =
            self.activation(&resource, &fields, stimulus, runner.as_ref(), started);
        for sentence in &activation.report {
            self.report(format!("the XFA form: {sentence}"));
        }
        if timed_out {
            self.report_stop(format!(
                "the XFA form's scripts were stopped: they ran longer than their budget of \
                 {} ms, and the values they had calculated were dropped (ADR 2525)",
                self.sequence_budget.as_millis()
            ));
        }
        let mut result = activation.result();
        result.edits.retain(|edit| match edit {
            crate::view::ScriptEdit::Value { field, .. } => !before_the_merge.contains(field),
            _ => true,
        });
        let applied = self.apply_form_values(document, &table, &result.edits);
        self.hold_for_host(activation.overridden, activation.script_tests);
        self.hold_submits(activation.submits);
        let mut changed = applied.values;
        for name in &before_the_merge {
            if started.elapsed() > self.sequence_budget {
                self.report_stop(format!(
                    "the XFA form's entries made before its calculations ran were not all \
                     raised: the sequence ran longer than its budget of {} ms (ADR 2525)",
                    self.sequence_budget.as_millis()
                ));
                break;
            }
            changed |= self.activate_form(document, Raised::Entry { name, before: None }, started);
        }
        FormAction {
            changed,
            cancelled: activation.cancelled,
        }
    }

    /// Activates `stimulus` over `resource` through `runner`, or, where none is supplied, raising
    /// the same events and carrying out what of them is not a script — a `submit` (page 703) — with
    /// the format test (ADR 2767). Answers the activation and whether the sequence clock stopped it,
    /// and says the runner's own note where a script ran.
    fn activation(
        &mut self,
        resource: &Resource,
        fields: &[(String, Change)],
        stimulus: Stimulus<'_>,
        runner: Option<&Arc<dyn ScriptRunner>>,
        started: Instant,
    ) -> (crate::xfa::Activation, bool) {
        let keys = Some(self.scripting.keys);
        let validity = &mut self.scripting.form_validity;
        let Some(runner) = runner else {
            let activation =
                resource.activate_unscripted(fields, stimulus, keys, Limits::DEFAULT, validity);
            return (activation, false);
        };
        let mut through = ThroughRunner::new(runner.as_ref(), started, self.sequence_budget);
        let activation = resource.activate_held(
            fields,
            stimulus,
            keys,
            &mut through,
            Limits::DEFAULT,
            validity,
        );
        if through.ran > 0
            && let Some(note) = runner.form_runs_note()
        {
            self.report(format!("the XFA form: {note}"));
        }
        (activation, through.timed_out)
    }

    /// Holds the `submit`s an activation performed for the host, at most
    /// [`crate::xfa::MAX_SUBMITS`], saying each past the bound (ADR 2738).
    fn hold_submits(&mut self, submits: Vec<crate::xfa::FormSubmit>) {
        let room = crate::xfa::MAX_SUBMITS.saturating_sub(self.scripting.form_submits.len());
        for (at, submit) in submits.into_iter().enumerate() {
            if at < room {
                self.scripting.form_submits.push(submit);
            } else {
                self.report(format!(
                    "the XFA form: {}'s submit is not performed: {} submits wait for the \
                     window already, the most held (ADR 2738)",
                    submit.label,
                    crate::xfa::MAX_SUBMITS
                ));
            }
        }
    }

    /// Holds what an activation asks a host to present: the message page 642 asks for an entry
    /// into a calculated field, and the messages of the script tests the form failed (page 383).
    fn hold_for_host(
        &mut self,
        overridden: Vec<Overridden>,
        script_tests: Vec<Vec<crate::xfa::Invalid>>,
    ) {
        for Overridden { field, mode } in overridden {
            let mode = match mode {
                crate::xfa::Override::Warning => FormOverrideMode::Warning,
                _ => FormOverrideMode::Error,
            };
            self.scripting
                .form_overrides
                .push(FormOverride { field, mode });
        }
        let room = MAX_HELD_VALIDATIONS.saturating_sub(self.scripting.form_invalid.len());
        self.scripting
            .form_invalid
            .extend(script_tests.into_iter().take(room));
    }

    /// Every field of the form by its PDF name with the text it holds now, a person's entry
    /// included: what [`crate::xfa::Resource::activate`] reads the values of.
    fn form_fields(
        &self,
        document: &Document,
        table: &crate::view::FieldTable,
    ) -> Vec<(String, Change)> {
        table
            .iter()
            .filter_map(|(name, widgets)| {
                let text = self.text_of(document, *widgets.first()?)?;
                let change = if text.is_empty() {
                    Change::Cleared
                } else if text.as_bytes() == crate::appearance::OFF {
                    Change::Off
                } else {
                    Change::Text(text)
                };
                Some((name.to_string(), change))
            })
            .collect()
    }
}

/// The PDF field name of `widget`'s field, with the widget's on value where it is a button
/// ([`crate::form::button_on_value`], which names an exclusion group's field, ADR 2698); `None`
/// where no widget was named or the document's field tree does not hold it.
fn clicked_field(
    document: &Document,
    widget: Option<ObjectId>,
) -> Option<(String, Option<String>)> {
    let (name, widgets) = crate::view::field_of_widget(document, widget?)?;
    let on = crate::form::button_on_value(document, &widgets, widget?);
    Some((name.to_string(), on))
}
