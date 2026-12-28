//! The scripts a document runs outside a field's own four triggers: Table 32's name tree and the
//! catalog's `/OpenAction` when the document is opened, Table 198's page events, Table 197's
//! annotation events (RFC 0008 sections 6.5 and 6.6, ADR 1602), Table 200's events of the
//! document as a whole, which a host marks around a close, a save and a print (ADR 1614), and an
//! outline item's `/A` when a person activates the item (ADR 1904).
//!
//! **Only the ECMAScript actions are run here.** A host already performs every other action of the
//! same chains — `crate::action::for_annotation` and `crate::action::for_page` read them and
//! [`ViewState::perform_all`] performs them, `JavaScript` among them a refusal that a host drops
//! where the runner was handed the chain's scripts (ADR 1752) — so each method here walks the same
//! chain for its scripts alone and hands them to the runner, and a host calls both at the event it
//! raises: [`ViewState::run_annotation_scripts`] at a widget's pointer and focus events,
//! [`ViewState::run_page_scripts`] as the page shown changes (ADR 1750), and
//! [`ViewState::run_outline_scripts`] at an outline item's activation. Where no runner is supplied
//! nothing runs and the open says, once, how many document-level scripts went unrun.
//!
//! **The open sequence runs after the first present.** §12.6.4.17 says of the name tree: "When the
//! document is opened, all of the actions in this name tree shall be executed, defining ECMAScript
//! functions for use by other scripts in the document." *When opened* is not *before the first
//! frame*, and `CLAUDE.md`'s principle 2 puts nothing eager on the launch path — so a host calls
//! [`ViewState::run_open_scripts`] once page one is on the screen (RFC 0008 section 6.6), and a
//! field a format changes repaints as a `NeedAppearances` rewrite does. The cost to
//! time-to-first-page is nothing, by construction.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use pdf_syntax::{Dictionary, Document, Object, ObjectId};

use super::ViewState;
use super::script_model::{DocumentTrigger, ScriptSite};
use super::scripts::{ScriptEvent, ScriptText, read_script};
use crate::action::{PageTrigger, Trigger as AnnotationTrigger};

/// Most document-level scripts the open sequence runs.
///
/// Table 32's tree is the document's, so its size is too; the census's largest library is a few
/// dozen entries, and a tree of thousands is a document using the open as a loop.
const MAX_LIBRARY: usize = 1024;

/// Most actions one chain's walk visits, the same bound `crate::action` reads a chain under.
const MAX_CHAIN: usize = 256;

/// What a host's request to run an event's scripts did (ADR 1762).
///
/// The two answers a host acts on separately: whether the view state answered for the event's
/// scripts — handed them to the runner, or said why it did not — so that the action path's
/// refusal of the same chain's ECMAScript actions is not said as well (ADRs 1752, 1975), and
/// whether what a page draws may have changed, so that the page is interpreted again only then — a
/// cursor crossing a widget whose `/E` script only logs or asks a question changes nothing a page
/// draws.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScriptsRan {
    /// How many scripts the runner was handed: 0 where the level is `off`, where the chain holds
    /// none, and before the open sequence has run.
    pub handed: usize,
    /// Whether a script's edits can have changed what a page draws ([`ScriptEdit::redraws`],
    /// a value written over a different one, or a walk of `/CO` that may write one).
    ///
    /// [`ScriptEdit::redraws`]: super::ScriptEdit::redraws
    pub changed: bool,
    /// How many of the chain's ECMAScript actions the view state did not hand over and said so,
    /// each with its reason: a text this program will not read (ADR 1950), or an event raised
    /// before the open sequence (ADR 1750). 0 where the level is `off`, because then nothing is
    /// said here and the action path's refusal is the one sentence.
    pub said: usize,
}

impl ScriptsRan {
    /// Whether the view state answered for the event's ECMAScript actions, by handing them to the
    /// runner or by saying why it did not — what a host drops the action path's refusal of the
    /// same actions on, so that a script is said once and with its own reason (ADRs 1752, 1975).
    #[must_use]
    pub fn answered(&self) -> bool {
        self.handed > 0 || self.said > 0
    }
}

/// One sequence's tally while it runs.
#[derive(Debug, Clone, Copy, Default)]
struct Ran {
    /// Scripts handed to the runner.
    handed: usize,
    /// Whether a value changed, which walks `/CO`.
    values: bool,
    /// Whether a script asked for `/CO` to be walked.
    calculate: bool,
    /// Whether what a page draws may have changed.
    drawn: bool,
    /// ECMAScript actions not handed over, each said with its reason ([`ScriptsRan::said`]).
    said: usize,
}

impl Ran {
    /// One more script run, and what applying its edits did.
    fn count(&mut self, applied: super::scripts::Applied) {
        self.handed = self.handed.saturating_add(1);
        self.values |= applied.values;
        self.calculate |= applied.calculate;
        self.drawn |= applied.drawn;
    }

    /// Another sequence's tally added to this one.
    fn add(&mut self, other: Self) {
        self.handed = self.handed.saturating_add(other.handed);
        self.values |= other.values;
        self.calculate |= other.calculate;
        self.drawn |= other.drawn;
        self.said = self.said.saturating_add(other.said);
    }
}

impl ViewState {
    /// Runs the open sequence of RFC 0008 section 6.5 step 1, after the first present: every
    /// entry of Table 32's `/JavaScript` name tree in the tree's order, then the catalog's
    /// `/OpenAction` where it is a script, then page `page`'s Table 198 `/O` and its annotations'
    /// Table 197 `/PO` and `/PV` ([`Self::run_page_scripts`]), then every format a runner runs.
    ///
    /// Answers how many scripts were handed to the runner. **What a host calls once page one has
    /// been presented**, with the page it presented; calling it again runs the sequence again.
    /// §12.11.1's requirements are a host's to evaluate first, as it does today, and an entry that
    /// §12.11.5 makes a requirement handler this processor disables is reported and not run
    /// ([`crate::requirements::disabled_handlers`], ADR 1923). Every script is
    /// held to its runner's budget and the sequence as a whole to `MAX_SEQUENCE_TIME` — RFC
    /// 0008 section 6.8's open-sequence deadline — after which the rest are reported as not run
    /// (ADR 1602).
    pub fn run_open_scripts(&mut self, document: &Document, page: usize) -> usize {
        self.scripting.opened = true;
        let library = library(document);
        let opening = open_action(document);
        if self.runner.0.is_none() {
            if !library.is_empty() {
                self.report(format!(
                    "the document carries {} document-level script(s) in Table 32's /JavaScript \
                     name tree, and none was run: no host has supplied a runner for scripts",
                    library.len()
                ));
            }
            return 0;
        }
        // The page shown, and no other: this runs as the document opens (ADR 1653 section 4).
        let shown = self.pages_of(document).get(page);
        let table = super::field_table_on_page(document, shown.as_ref());
        let started = Instant::now();
        let mut handed = 0_usize;
        let mut changed = false;
        let mut calculate = false;
        let disabled = crate::requirements::disabled_handlers(document);
        for (index, (label, script, unread)) in library.iter().enumerate() {
            if started.elapsed() > self.sequence_budget {
                self.report_stop(format!(
                    "the open sequence was stopped at document-level script {} of {}: it ran \
                     longer than its budget of {} ms (ADR 1602)",
                    index.saturating_add(1),
                    library.len(),
                    self.sequence_budget.as_millis()
                ));
                return handed;
            }
            self.report_unread(&format!("the document-level script {label:?}"), unread);
            if script.is_empty() {
                continue;
            }
            if disabled.contains(label) {
                self.report(format!(
                    "the document-level script {label:?} was not run: a requirement this \
                     processor checks names it as its alternative handler, which §12.11.5 \
                     disables (ADR 1923)"
                ));
                continue;
            }
            let event = ScriptEvent {
                label,
                script,
                page,
                ..ScriptEvent::at(ScriptSite::Library, "")
            };
            if let Some((result, applied)) = self.run_event(document, &table, event) {
                handed = handed.saturating_add(1);
                changed |= applied.values;
                calculate |= applied.calculate;
                self.report_each(
                    &format!("the document-level script {label:?}"),
                    result.report,
                );
            }
        }
        self.report_unread("the document's open action", &opening.unread);
        for script in &opening.scripts {
            let event = ScriptEvent {
                script,
                page,
                ..ScriptEvent::at(ScriptSite::OpenAction, "")
            };
            if let Some((result, applied)) = self.run_event(document, &table, event) {
                handed = handed.saturating_add(1);
                changed |= applied.values;
                calculate |= applied.calculate;
                self.report_each("the document's open action", result.report);
            }
        }
        let ran = self.page_scripts(document, &table, page, PageTrigger::Open, true);
        handed = handed.saturating_add(ran.handed);
        self.after_scripts(
            document,
            &table,
            changed || ran.values,
            calculate || ran.calculate,
        );
        self.refresh_formatted(document, &table);
        handed
    }

    /// Runs the Table 248 scripts of an FDF import at one of its two moments, each as a
    /// document-level script labelled with its `/Doc` name or its entry's key.
    ///
    /// ISO 32000-2 §12.7.8.3.1 calls them "ECMAScript scripts that shall be defined globally at
    /// the document level", so they run where Table 32's name tree's scripts run — as
    /// [`ScriptSite::Library`] — over the document's whole field table, since an import may reach
    /// any field (ADR 2816). Where no runner is supplied nothing runs, and
    /// [`ViewState::import`] has said so once.
    pub(super) fn run_fdf_scripts(&mut self, document: &Document, scripts: &[(&str, &str)]) {
        if self.runner.0.is_none() || scripts.is_empty() {
            return;
        }
        let table = super::widgets_by_field_name(document);
        let started = Instant::now();
        let (mut changed, mut calculate) = (false, false);
        for (index, (label, script)) in scripts.iter().enumerate() {
            if started.elapsed() > self.sequence_budget {
                self.report_stop(format!(
                    "the FDF file's scripts were stopped at {} of {}: they ran longer than their \
                     budget of {} ms (ADR 1602)",
                    index.saturating_add(1),
                    scripts.len(),
                    self.sequence_budget.as_millis()
                ));
                break;
            }
            let event = ScriptEvent {
                label,
                script,
                ..ScriptEvent::at(ScriptSite::Library, "")
            };
            if let Some((result, applied)) = self.run_event(document, &table, event) {
                changed |= applied.values;
                calculate |= applied.calculate;
                self.report_each(&format!("the FDF file's script {label:?}"), result.report);
            }
        }
        self.after_scripts(document, &table, changed, calculate);
        self.refresh_formatted(document, &table);
    }

    /// Runs Table 198's `/O` or `/C` of page `page` and its annotations' matching Table 197
    /// events, in the order the two tables state, and answers how many scripts were handed over
    /// and whether what a page draws may have changed ([`ScriptsRan`]).
    ///
    /// Table 197's `/PO` "shall be executed after the O action in the page's additional - actions
    /// dictionary", so an open runs the page's script first and then each annotation's `/PO`;
    /// its `/PC` "shall be executed before the C action", so a close runs each annotation's `/PC`
    /// first. **The request a host raises as the page shown changes** — the leaving page's close,
    /// then the arriving page's open — beside the non-script actions it already performs; an
    /// annotation's `/PO` and `/PC` are run here rather than through
    /// [`Self::run_annotation_scripts`], so a host that raises them per annotation for their other
    /// actions does not run their scripts twice (ADRs 1602, 1750). `/PV` and `/PI` are not run
    /// here: a page is visible while the window shows it, whether or not it is the page shown,
    /// so a host raises them where its arrangement gains or loses a page, through
    /// [`Self::run_annotation_scripts`] (ADR 2986).
    ///
    /// Before [`Self::run_open_scripts`] has run nothing is run: an open is the open sequence's,
    /// which runs the page shown when it runs, and a close says it was not run
    /// (`Self::before_open`).
    pub fn run_page_scripts(
        &mut self,
        document: &Document,
        page: usize,
        trigger: PageTrigger,
    ) -> ScriptsRan {
        if self.runner.0.is_none() {
            return ScriptsRan::default();
        }
        // Cheap where the turn holds no script, which is nearly every turn: the fields are read
        // only once one is found.
        let turned = self.pages_of(document).get(page);
        let held = turned
            .as_ref()
            .map_or(0, |turned| page_turn_scripts(document, turned, trigger));
        if held == 0 {
            return ScriptsRan::default();
        }
        if !self.scripting.opened {
            let said = if trigger == PageTrigger::Close {
                self.before_open(held, &format!("page {}'s close", page.saturating_add(1)))
            } else {
                0
            };
            return ScriptsRan {
                said,
                ..ScriptsRan::default()
            };
        }
        // The page turned to or from, and no other (ADR 1653 section 4).
        let table = super::field_table_on_page(document, turned.as_ref());
        let ran = self.page_scripts(document, &table, page, trigger, false);
        self.finish(document, &table, ran)
    }

    /// Whether a host has supplied a runner for scripts: where one has, a rendition action's
    /// `/JS` is handed to it and its `/OP`, Table 218's fallback for a processor that cannot run
    /// scripts, is not performed (ADR 2988).
    #[must_use]
    pub fn runs_scripts(&self) -> bool {
        self.runner.0.is_some()
    }

    /// Whether the open sequence has run ([`Self::run_open_scripts`]): before it, a script a
    /// host raises is reported and not run, and the page an open presents has its `/PV` run by
    /// the sequence itself.
    #[must_use]
    pub fn scripts_opened(&self) -> bool {
        self.scripting.opened
    }

    /// Runs one of Table 197's events' scripts on one annotation, and answers how many were handed
    /// over and whether what a page draws may have changed ([`ScriptsRan`]).
    ///
    /// The chain is the one `crate::action::for_annotation` reads — `/U`'s with Table 197's
    /// precedence, the annotation's `/A` where it has one — and its ECMAScript actions are run in
    /// the chain's order. What a host calls beside performing the same event's other actions
    /// (ADR 1602). A widget's event has its field as `event.target`; Adobe's reference does not
    /// listen to `event.rc` at any of these, and neither does this.
    ///
    /// **The request a host raises at a widget's pointer and focus events** — `/E`, `/X`, `/D`,
    /// `/U`, `/Fo`, `/Bl` — beside performing the same event's other actions (ADR 1750). Cheap
    /// where the chain holds no script, which is nearly every event a cursor crossing a page
    /// raises: the field tree is walked only once a script is found. `/PO` and `/PC` are
    /// [`Self::run_page_scripts`]'s; `/PV` and `/PI` are a host's to raise here as its arrangement
    /// gains and loses pages (ADR 2986).
    /// Before [`Self::run_open_scripts`] has run nothing is run, and a chain that holds scripts
    /// says so (`Self::before_open`).
    pub fn run_annotation_scripts(
        &mut self,
        document: &Document,
        annotation: ObjectId,
        trigger: AnnotationTrigger,
    ) -> ScriptsRan {
        self.annotation_chain(document, annotation, trigger, None).0
    }

    /// Performs one of Table 197's events on an annotation whole: its non-script `actions`
    /// ([`Self::perform_all`]'s) and its ECMAScript actions ([`Self::run_annotation_scripts`]'s),
    /// in §12.6.2's one order.
    ///
    /// `actions` is `crate::action::read` of the same chain, in which each ECMAScript action stands
    /// as its `JavaScript` refusal; each script runs where its refusal stands, so a script after a
    /// `/SetOCGState` in the chain sees the state that action set and one before it does not. Table
    /// 196: "an array of action dictionaries that shall be performed in order" (ADR 2814).
    ///
    /// Where no script runs — no runner, the open sequence not yet run, no script in the chain —
    /// this is the two calls one after the other, because there is nothing to interleave. Where
    /// the two walks disagree about how many ECMAScript actions the chain holds (each stops at its
    /// own bound on a chain built to be long), the scripts run first, as they would through the
    /// two calls, and the order is kept as far as it can be told.
    pub fn perform_annotation_chain(
        &mut self,
        document: &Document,
        annotation: ObjectId,
        trigger: AnnotationTrigger,
        actions: &[crate::action::Action],
    ) -> (ScriptsRan, Vec<super::Request>) {
        self.annotation_chain(document, annotation, trigger, Some(actions))
    }

    /// [`Self::run_annotation_scripts`] and [`Self::perform_annotation_chain`], one body:
    /// `actions` is [`None`] for the scripts alone.
    fn annotation_chain(
        &mut self,
        document: &Document,
        annotation: ObjectId,
        trigger: AnnotationTrigger,
        actions: Option<&[crate::action::Action]>,
    ) -> (ScriptsRan, Vec<super::Request>) {
        // What the scripts do not interleave with is performed after them: either there are no
        // scripts to run, or the chain cannot be matched against the list.
        let after = |state: &mut Self| state.perform_beside_scripts(document, actions);
        if self.runner.0.is_none() {
            return (ScriptsRan::default(), after(self));
        }
        let Some(dictionary) = document.value_of(annotation).as_dict().cloned() else {
            return (ScriptsRan::default(), after(self));
        };
        let Walked {
            scripts,
            unread,
            slots,
            ..
        } = annotation_chain(document, &dictionary, trigger)
            .map_or_default(|entry| chain(document, &entry));
        let said = self.report_unread(
            &format!(
                "the /{} event of the annotation of object {}",
                trigger.key(),
                annotation.number
            ),
            &unread,
        );
        if scripts.is_empty() {
            let ran = ScriptsRan {
                said,
                ..ScriptsRan::default()
            };
            return (ran, after(self));
        }
        if !self.scripting.opened {
            let before = self.before_open(
                scripts.len(),
                &format!(
                    "the /{} event of the annotation of object {}",
                    trigger.key(),
                    annotation.number
                ),
            );
            let ran = ScriptsRan {
                said: said.saturating_add(before),
                ..ScriptsRan::default()
            };
            return (ran, after(self));
        }
        // The place of each ECMAScript action in `actions`, matched one for one with `slots`: a
        // §12.6.4.17 action, which `crate::action` reads as its refusal, and a rendition stating
        // a `/JS`, whose `/OP` is not performed where its script stands.
        let places: Vec<usize> = actions.map_or_else(Vec::new, |actions| {
            actions
                .iter()
                .enumerate()
                .filter(|(_, action)| {
                    matches!(action, crate::action::Action::Refused(why)
                        if why.starts_with("JavaScript:"))
                        || is_script_rendition(action)
                })
                .map(|(place, _)| place)
                .collect()
        });
        let interleaved = actions.is_some() && places.len() == slots.len();
        let table = super::widgets_by_field_name(document);
        let page = page_of(
            document,
            self.page_indices(document),
            annotation,
            &dictionary,
        );
        let mut requests = Vec::new();
        let mut ran = if let (true, Some(actions)) = (interleaved, actions) {
            let mut ran = Ran::default();
            let mut from = 0;
            for (slot, place) in slots.iter().zip(&places) {
                requests
                    // not a repair: a range of this program's own list of actions at positions it
                    //   computed, not a value the file states.
                    .extend(self.perform_all(document, actions.get(from..*place).unwrap_or(&[])));
                from = place.saturating_add(1);
                if let Some(script) = slot.and_then(|index| scripts.get(index)) {
                    let one = self.annotation_scripts(
                        document,
                        &table,
                        annotation,
                        std::slice::from_ref(script),
                        trigger,
                        page,
                    );
                    ran.add(one);
                }
            }
            // not a repair: a range of this program's own list of actions at positions it
            //   computed, not a value the file states.
            requests.extend(self.perform_all(document, actions.get(from..).unwrap_or(&[])));
            ran
        } else {
            let ran =
                self.annotation_scripts(document, &table, annotation, &scripts, trigger, page);
            requests = after(self);
            ran
        };
        ran.said = ran.said.saturating_add(said);
        (self.finish(document, &table, ran), requests)
    }

    /// [`Self::perform_all`] of a chain whose scripts are run apart from it. Where a runner is
    /// supplied, a rendition stating `/JS` is not performed: its `/OP` is Table 218's fallback for
    /// a processor that cannot run scripts (ADR 2988).
    fn perform_beside_scripts(
        &mut self,
        document: &Document,
        actions: Option<&[crate::action::Action]>,
    ) -> Vec<super::Request> {
        let Some(actions) = actions else {
            return Vec::new();
        };
        if self.runner.0.is_none() {
            return self.perform_all(document, actions);
        }
        let kept: Vec<crate::action::Action> = actions
            .iter()
            .filter(|action| !is_script_rendition(action))
            .cloned()
            .collect();
        self.perform_all(document, &kept)
    }

    /// Runs the ECMAScript actions of outline item `item`'s Table 151 `/A` chain, in §12.6.2's
    /// order, and answers how many scripts were handed over and whether what a page draws may have
    /// changed ([`ScriptsRan`]).
    ///
    /// §12.3.3: "\[c]licking the text of any visible item activates the item, causing the
    /// interactive PDF processor to jump to a destination or trigger an action associated with the
    /// item", and §12.6.4.17 makes the trigger of an ECMAScript action an execution. **What a host
    /// calls as it performs the item's other actions**, so that the action path's refusal of the
    /// same scripts is said only where none was handed over (ADR 1752). The script's event is
    /// Adobe's `Bookmark` `Mouse Up`, with the item's `/Title` as `event.targetName` and its
    /// `Bookmark` as `event.target`; `page` is the zero-based page the host shows, `this.pageNum`
    /// (ADRs 1904, 1934). Before
    /// [`Self::run_open_scripts`] has run nothing is run, as at every other site
    /// (`Self::before_open`).
    pub fn run_outline_scripts(
        &mut self,
        document: &Document,
        item: ObjectId,
        page: usize,
    ) -> ScriptsRan {
        if self.runner.0.is_none() {
            return ScriptsRan::default();
        }
        let Some(dictionary) = document.value_of(item).as_dict().cloned() else {
            return ScriptsRan::default();
        };
        let Walked {
            scripts, unread, ..
        } = dictionary
            .get("A")
            .map_or_default(|entry| chain(document, entry));
        // Table 151's `/Title` is the text a person clicked, so it is what names the script.
        let title = match document.get_key(&dictionary, "Title") {
            Object::String(bytes) => pdf_syntax::text_string(&bytes),
            _ => String::new(),
        };
        let subject = format!("the outline item {title:?}");
        let said = self.report_unread(&subject, &unread);
        if scripts.is_empty() {
            return ScriptsRan {
                said,
                ..ScriptsRan::default()
            };
        }
        if !self.scripting.opened {
            let before = self.before_open(scripts.len(), &subject);
            return ScriptsRan {
                said: said.saturating_add(before),
                ..ScriptsRan::default()
            };
        }
        let table = super::widgets_by_field_name(document);
        let mut ran = Ran {
            said,
            ..Ran::default()
        };
        for script in &scripts {
            let event = ScriptEvent {
                label: &title,
                script,
                page,
                ..ScriptEvent::at(
                    ScriptSite::Outline {
                        number: item.number,
                        generation: item.generation,
                    },
                    "",
                )
            };
            if let Some((result, applied)) = self.run_event(document, &table, event) {
                ran.count(applied);
                self.report_each(&format!("{subject}'s script"), result.report);
            }
        }
        self.finish(document, &table, ran)
    }

    /// What a host's request ends with once its scripts have run: `/CO` walked where they changed
    /// a value or asked for it, the formats refreshed, and the answer.
    fn finish(
        &mut self,
        document: &Document,
        table: &crate::view::FieldTable,
        ran: Ran,
    ) -> ScriptsRan {
        if ran.handed > 0 {
            self.after_scripts(document, table, ran.values, ran.calculate);
            self.refresh_formatted(document, table);
        }
        ScriptsRan {
            handed: ran.handed,
            changed: ran.drawn,
            said: ran.said,
        }
    }

    /// Runs Table 200's script for one moment of the document as a whole, and answers how many
    /// scripts were handed over and whether what a page draws may have changed ([`ScriptsRan`]):
    /// a value a will-save script writes is on the page as it is in the file.
    ///
    /// **What a host calls at each of the five moments** (ADR 1614): [`DocumentTrigger::WillClose`]
    /// before it lets a document go, [`DocumentTrigger::WillSave`] before
    /// [`ViewState::save`] writes §7.5.6's update and [`DocumentTrigger::DidSave`] once it has —
    /// so what a will-save script writes into a field is in the file — and
    /// [`DocumentTrigger::WillPrint`] and [`DocumentTrigger::DidPrint`] at the start and the end of
    /// a print operation. `page` is the zero-based page the host shows, `this.pageNum`.
    ///
    /// **A trigger here is a notification, never a question.** Table 200 says of each entry only
    /// when its action "shall be performed" — `/WC` "before closing a document", `/WS` "before
    /// saving a document" — and gives the action no part in whether the operation happens; so a
    /// script that sets `event.rc` false is reported, and the close, the save or the print goes
    /// ahead. A document that could keep its reader from closing or saving it would be a
    /// restriction no level could turn off, which `CLAUDE.md` principle 3 forbids.
    ///
    /// The value column makes every entry "\[a]n ECMAScript action", so an action of another type
    /// in the chain is not performed, and is reported. The chain is held to its runner's budget per
    /// script and to `MAX_SEQUENCE_TIME` as a whole; with no runner supplied, the scripts are
    /// reported as not run, once.
    pub fn run_document_scripts(
        &mut self,
        document: &Document,
        trigger: DocumentTrigger,
        page: usize,
    ) -> ScriptsRan {
        let key = trigger.key();
        let subject = format!("the document's /{key} script");
        let Some(entry) = document_entry(document, trigger) else {
            return ScriptsRan::default();
        };
        let Walked {
            scripts,
            others,
            unread,
            ..
        } = chain(document, &entry);
        let mut ran = Ran::default();
        if !unread.is_empty() && self.runner.0.is_some() {
            ran.said = self.report_unread(&format!("the catalog's /AA /{key} chain"), &unread);
        }
        if others > 0 {
            self.report(format!(
                "the catalog's /AA /{key} chain holds {others} action(s) that are not \
                 ECMAScript, which Table 200 does not admit there, and none was performed"
            ));
        }
        if scripts.is_empty() {
            return ScriptsRan {
                said: ran.said,
                ..ScriptsRan::default()
            };
        }
        if self.runner.0.is_none() {
            self.report(format!(
                "{subject} was not run, before or after the {} it marks: no host has supplied a \
                 runner for scripts",
                trigger.operation()
            ));
            return ScriptsRan::default();
        }
        let table = super::widgets_by_field_name(document);
        let started = Instant::now();
        for (index, script) in scripts.iter().enumerate() {
            if started.elapsed() > self.sequence_budget {
                self.report_stop(format!(
                    "{subject} chain was stopped at script {} of {}: it ran longer than its \
                     budget of {} ms (ADR 1614)",
                    index.saturating_add(1),
                    scripts.len(),
                    self.sequence_budget.as_millis()
                ));
                break;
            }
            let event = ScriptEvent {
                script,
                page,
                ..ScriptEvent::at(ScriptSite::Document(trigger), "")
            };
            let Some((result, applied)) = self.run_event(document, &table, event) else {
                continue;
            };
            ran.count(applied);
            let refused = !result.rc;
            self.report_each(&subject, result.report);
            if refused {
                let operation = trigger.operation();
                self.report(if trigger.before() {
                    format!(
                        "{subject} set event.rc false, and the {operation} goes ahead: Table 200 \
                         performs the script before the {operation} and gives it no say in \
                         whether the {operation} happens (ADR 1614)"
                    )
                } else {
                    format!(
                        "{subject} set event.rc false after the {operation}, which nothing \
                         listens to (ADR 1614)"
                    )
                });
            }
        }
        self.finish(document, &table, ran)
    }

    /// Says that a request a host raised held scripts and ran none, because the open sequence has
    /// not run (ADR 1750).
    ///
    /// Table 32's name tree is executed "\[w]hen the document is opened … defining ECMAScript
    /// functions for use by other scripts in the document", so a script run before it would meet a
    /// library that does not exist yet, and a person would read the `ReferenceError` as the
    /// form's. A host runs the sequence after its first present (RFC 0008 section 6.6), so only a
    /// host that raises an event before it, or never presents, reaches this. Answers how many
    /// scripts it said were not run ([`ScriptsRan::said`]).
    fn before_open(&mut self, scripts: usize, subject: &str) -> usize {
        if scripts > 0 {
            self.report(format!(
                "{subject} holds {scripts} script(s), and none was run: the document's open \
                 sequence, which defines the functions its scripts call, has not run yet (ADR \
                 1750)"
            ));
        }
        scripts
    }

    /// Says each ECMAScript action of a chain whose text is not run, with why, once per document
    /// (ADR 1950).
    ///
    /// A host drops the action path's refusal of a chain's scripts where the level lets them run
    /// (ADR 1752), so a script this program will not read would otherwise go unsaid, or be said
    /// with Tier 0's reason (trap 5) — or said twice, the second time with that reason, where the
    /// host is not told: so this answers how many it said ([`ScriptsRan::said`], ADR 1975).
    fn report_unread(&mut self, subject: &str, unread: &[String]) -> usize {
        for why in unread {
            self.report(format!("{subject} holds {why}, and it was not run"));
        }
        unread.len()
    }

    /// Says, once a page, what of its `/Annots` no script reaches, each under the sentence the file
    /// breaks to put it there.
    ///
    /// Both are a walk that leaves an entry out without a word (trap 5): [`page_annotations`]
    /// takes Table 31's references, so an annotation written in the array as a dictionary has no
    /// event run and no identity a script or a field could name; and [`super::field_table`] reads
    /// fields from the interactive form alone, so where the catalog names none, or the form states
    /// no `/Fields` array, no widget on the page is a field. The two conditions are those two early
    /// returns and nothing wider: a root `/Fields` merely omits is recovered from the page (ADR
    /// 1653) and is not said here.
    fn report_unreachable(&mut self, document: &Document, page_dict: &Dictionary, page: usize) {
        let unreachable = Unreachable::on(document, page_dict, page);
        if let Some(sentence) = unreachable.direct {
            self.report(sentence);
        }
        if let Some(sentence) = unreachable.fieldless {
            self.report(sentence);
        }
    }

    /// Says, for a press at a point of a page in default user space, the sentence the page's open
    /// says (`report_unreachable`), where what the press landed on is one of the two it names: an
    /// annotation written into `/Annots` as a dictionary, or a widget no interactive form makes a
    /// field.
    ///
    /// The page's open says it only where a runner was supplied, and a press on either does
    /// nothing whatever the level — no event of the first is run, and the second is no field to
    /// fill — so a reader whose level runs no scripts would otherwise press and hear nothing
    /// (trap 5). The sentence is the open's own, so it is said once a document between the two:
    /// [`Self::script_reports`] keeps each sentence once (ADR 1970).
    ///
    /// The annotation pressed is the topmost one the point reaches — the interaction gate and
    /// the active area where §12.5.3 draws it — which is [`super::annotation_at`]'s choice for the
    /// annotations it can name (ADR 3413).
    pub fn report_unreachable_press(
        &mut self,
        document: &Document,
        page_object: &crate::Page,
        page: usize,
        (x, y): (f32, f32),
    ) {
        let page_dict = &page_object.dict;
        let annotations = crate::annotation::page_annots(document, page_dict);
        let Some(entries) = annotations.as_array() else {
            return;
        };
        let pressed = entries.iter().rev().find(|entry| {
            let resolved = document.resolve(entry);
            resolved.as_dict().is_some_and(|annotation| {
                super::annotations::reaches(
                    super::annotations::Gate::Responds,
                    document,
                    page_object,
                    self,
                    (entry.as_reference(), annotation),
                    (x, y),
                )
            })
        });
        let Some(pressed) = pressed else {
            return;
        };
        let unreachable = Unreachable::on(document, page_dict, page);
        let sentence = if matches!(pressed, Object::Dictionary(_)) {
            unreachable.direct
        } else if is_widget(document, pressed) {
            unreachable.fieldless
        } else {
            None
        };
        if let Some(sentence) = sentence {
            self.report(sentence);
        }
    }

    /// The page's scripts and its annotations' for one of Table 198's events.
    fn page_scripts(
        &mut self,
        document: &Document,
        table: &crate::view::FieldTable,
        page: usize,
        trigger: PageTrigger,
        visible: bool,
    ) -> Ran {
        let Some(found) = self.pages_of(document).get(page) else {
            return Ran::default();
        };
        let annotations = page_annotations(document, &found.dict);
        let Walked {
            scripts: page_scripts,
            unread,
            ..
        } = page_entry_scripts(document, &found.dict, trigger);
        let said = self.report_unread(
            &format!(
                "page {}'s {} chain",
                page.saturating_add(1),
                page_noun(trigger)
            ),
            &unread,
        );
        if trigger == PageTrigger::Open {
            self.report_unreachable(document, &found.dict, page);
        }
        let mut total = Ran {
            said,
            ..Ran::default()
        };
        let run_page = |view: &mut Self| {
            let mut ran = Ran::default();
            for script in &page_scripts {
                let event = ScriptEvent {
                    script,
                    page,
                    ..ScriptEvent::at(ScriptSite::Page(trigger), "")
                };
                if let Some((result, applied)) = view.run_event(document, table, event) {
                    ran.count(applied);
                    view.report_each(
                        &format!(
                            "page {}'s {} script",
                            page.saturating_add(1),
                            page_noun(trigger)
                        ),
                        result.report,
                    );
                }
            }
            ran
        };
        if trigger == PageTrigger::Open {
            total.add(run_page(self));
        }
        // Each annotation's pair together, the order a host raises them in for their other
        // actions: Table 197 orders `/PO` and `/PC` against the page's own entry and states no
        // order between one annotation's events and another's.
        for annotation in annotations {
            let Some(dictionary) = document.value_of(annotation).as_dict().cloned() else {
                continue;
            };
            for &each in annotation_triggers(trigger, visible) {
                let Walked {
                    scripts, unread, ..
                } = annotation_chain(document, &dictionary, each)
                    .map_or_default(|entry| chain(document, &entry));
                total.said = total.said.saturating_add(self.report_unread(
                    &format!(
                        "the /{} event of the annotation of object {}",
                        each.key(),
                        annotation.number
                    ),
                    &unread,
                ));
                if scripts.is_empty() {
                    continue;
                }
                total.add(
                    self.annotation_scripts(document, table, annotation, &scripts, each, page),
                );
            }
        }
        if trigger == PageTrigger::Close {
            total.add(run_page(self));
        }
        total
    }

    /// One annotation's scripts for one of Table 197's events, `scripts` being its chain's.
    fn annotation_scripts(
        &mut self,
        document: &Document,
        table: &crate::view::FieldTable,
        annotation: ObjectId,
        scripts: &[String],
        trigger: AnnotationTrigger,
        page: usize,
    ) -> Ran {
        // A script's event names its target as text.
        let field = table
            .field_of(annotation)
            .map_or_default(|(name, _)| name.to_string());
        let value = if field.is_empty() {
            String::new()
        } else {
            // not a repair: Table 226 makes `/V` optional, and a field with no value is the empty
            // text a script reads.
            self.text_of(document, annotation).unwrap_or_default()
        };
        let mut ran = Ran::default();
        for script in scripts {
            let event = ScriptEvent {
                script,
                value: &value,
                page,
                ..ScriptEvent::at(ScriptSite::Annotation(trigger), &field)
            };
            if let Some((result, applied)) = self.run_event(document, table, event) {
                ran.count(applied);
                let subject = if field.is_empty() {
                    format!("the annotation of object {}", annotation.number)
                } else {
                    field.clone()
                };
                self.report_each(
                    &format!("{subject}'s /{} script", trigger.key()),
                    result.report,
                );
            }
        }
        ran
    }

    /// Walks `/CO` where a sequence's scripts changed a value or asked for it.
    ///
    /// Table 224's order is walked "when the value of any field changes", and a script's change is
    /// a change; `calculateNow` asks for the same walk whether or not anything changed.
    fn after_scripts(
        &mut self,
        document: &Document,
        table: &crate::view::FieldTable,
        changed: bool,
        calculate: bool,
    ) {
        if changed || calculate {
            self.recalculate_scripts(document, table, "");
        }
    }
}

/// Whether `action` is a rendition action stating Table 218's `/JS`, which the walk counts as an
/// ECMAScript action (`super::scripts::read_script`).
fn is_script_rendition(action: &crate::action::Action) -> bool {
    matches!(action, crate::action::Action::Rendition(rendition) if rendition.script)
}

/// The zero-based page an annotation is on, `this.pageNum` at its events: the page Table 166's
/// `/P` names, or where it names none the page whose `/Annots` lists the annotation (ADR 1700).
///
/// `/P` is Optional for every subtype but a screen annotation, so a page's own `/Annots` is the
/// statement every annotation has; the walk is made only at an annotation's event, a person's act.
/// Page one where neither names a page.
///
/// A `/P` that is no reference to a page of the tree is read as absent, and logged as
/// `ANNOTATION_ENTRY_UNUSABLE`: Table 166 makes it "\[a]n indirect reference to the page object
/// with which this annotation is associated".
fn page_of(
    document: &Document,
    indices: &BTreeMap<ObjectId, usize>,
    id: ObjectId,
    annotation: &Dictionary,
) -> usize {
    if let Some(stated) = annotation.get("P") {
        match stated
            .as_reference()
            .and_then(|page| crate::page::index_in(document, indices, page))
        {
            Some(index) => return index,
            None => crate::annotation::annotation_entry_unusable(document),
        }
    }
    crate::page::once_each(document, indices)
        .into_iter()
        .find(|(_, page)| {
            document.value_of(*page).as_dict().is_some_and(|page| {
                // not a repair: `page_annots` has logged a value that is no array; an absent
                // `/Annots` lists nothing, Table 31's entry being optional.
                crate::annotation::page_annots(document, page)
                    .as_array()
                    .unwrap_or_default()
                    .iter()
                    .any(|entry| entry.as_reference() == Some(id))
            })
        })
        .map_or(0, |(index, _)| index)
}

/// How many scripts a page turn's request would hand over: the page's own and its annotations' for
/// one of Table 198's events.
fn page_turn_scripts(document: &Document, page: &crate::page::Page, trigger: PageTrigger) -> usize {
    let own = page_entry_scripts(document, &page.dict, trigger).held();
    page_annotations(document, &page.dict)
        .into_iter()
        .filter_map(|annotation| document.value_of(annotation).as_dict().cloned())
        .flat_map(|dictionary| {
            annotation_triggers(trigger, false).iter().map(move |each| {
                annotation_chain(document, &dictionary, *each)
                    .map_or(0, |entry| chain(document, &entry).held())
            })
        })
        .fold(own, usize::saturating_add)
}

/// What of one page's `/Annots` no script reaches, as the sentence each says
/// ([`ViewState::report_unreachable`]).
struct Unreachable {
    /// Table 31's sentence, where the array holds an annotation written as a dictionary.
    direct: Option<String>,
    /// §12.7.3's or Table 224's, where the page holds widgets and no form makes them fields.
    fieldless: Option<String>,
}

impl Unreachable {
    /// The two sentences for page `page` (from zero) of `document`.
    fn on(document: &Document, page_dict: &Dictionary, page: usize) -> Self {
        let mut unreachable = Self {
            direct: None,
            fieldless: None,
        };
        let annotations = crate::annotation::page_annots(document, page_dict);
        let Some(entries) = annotations.as_array() else {
            return unreachable;
        };
        let number = page.saturating_add(1);
        let direct = entries
            .iter()
            .filter(|entry| matches!(entry, Object::Dictionary(_)))
            .count();
        if direct > 0 {
            unreachable.direct = Some(format!(
                "page {number}'s /Annots holds {direct} annotation(s) written into the array as \
                 dictionaries, where Table 31 says it \"shall contain indirect references to all \
                 annotations associated with the page\"; no script reaches them and none of their \
                 events is run"
            ));
        }
        let widgets = entries
            .iter()
            .filter(|entry| is_widget(document, entry))
            .count();
        if widgets == 0 {
            return unreachable;
        }
        let Ok(catalog) = document.catalog() else {
            return unreachable;
        };
        let form = document.get_key(&catalog, "AcroForm");
        let missing = match form.as_dict() {
            None => {
                "the catalog names no interactive form dictionary, which §12.7.3 says \"shall be \
                 referenced from the AcroForm entry in the document catalog dictionary\""
            }
            Some(form) if document.get_key(form, "Fields").as_array().is_none() => {
                "the interactive form states no /Fields, which Table 224 makes Required: \"An \
                 array of references to the document's root fields\""
            }
            Some(_) => return unreachable,
        };
        unreachable.fieldless = Some(format!(
            "page {number} holds {widgets} widget annotation(s), and {missing}; none of them is a \
             field, so no script reaches one as a field"
        ));
        unreachable
    }
}

/// Whether an entry of `/Annots` is a widget annotation (§12.5.6.19).
fn is_widget(document: &Document, entry: &Object) -> bool {
    let resolved = document.resolve(entry);
    resolved.as_dict().is_some_and(|annotation| {
        document
            .get_key(annotation, "Subtype")
            .as_name()
            .is_some_and(|subtype| subtype.as_bytes() == b"Widget")
    })
}

/// The annotations a page's `/Annots` lists, by object.
fn page_annotations(document: &Document, page: &Dictionary) -> Vec<ObjectId> {
    match crate::annotation::page_annots(document, page) {
        Object::Array(items) => items.iter().filter_map(Object::as_reference).collect(),
        _ => Vec::new(),
    }
}

/// The chain of a page's own Table 198 entry for one event.
///
/// `/AA` is not one of §7.7.3.4's inheritable entries, so it is read from the page's own
/// dictionary, as `crate::action::for_page` reads it.
fn page_entry_scripts(document: &Document, page: &Dictionary, trigger: PageTrigger) -> Walked {
    let additional = document.get_key(page, "AA");
    additional
        .as_dict()
        .and_then(|additional| additional.get(page_key(trigger)).cloned())
        .map_or_default(|entry| chain(document, &entry))
}

/// Which of Table 197's annotation events ride with one of Table 198's page events.
///
/// `/PO` with the page's `/O` and `/PC` with its `/C`, always. `/PV` and `/PI` are about the
/// window rather than the current page — §12.6.3: "\[t]he PV and PI entries allow a distinction
/// between pages that are open and pages that are visible" — so a page turn raises them where the
/// arrangement changes and not here (ADR 2986 supersedes ADR 2814 section 3 on this point). The
/// open sequence is the one exception, `visible` true: it is the first moment any script may run,
/// and the page it presents became visible then.
fn annotation_triggers(trigger: PageTrigger, visible: bool) -> &'static [AnnotationTrigger] {
    match (trigger, visible) {
        (PageTrigger::Open, true) => &[AnnotationTrigger::PageOpen, AnnotationTrigger::PageVisible],
        (PageTrigger::Open, false) => &[AnnotationTrigger::PageOpen],
        (PageTrigger::Close, _) => &[AnnotationTrigger::PageClose],
    }
}

/// The key of a page's additional-actions dictionary that states one of Table 198's events.
fn page_key(trigger: PageTrigger) -> &'static str {
    match trigger {
        PageTrigger::Open => "O",
        PageTrigger::Close => "C",
    }
}

/// How a page's event names itself in a report.
fn page_noun(trigger: PageTrigger) -> String {
    format!("/{}", page_key(trigger))
}

/// The action entry one of Table 197's events states on an annotation, `/U`'s precedence applied.
///
/// "For backward compatibility, the A entry in an annotation dictionary, if present, takes
/// precedence over this entry" — the rule `crate::action::for_annotation` applies to the same
/// annotation, applied here to the same entry.
fn annotation_chain(
    document: &Document,
    annotation: &Dictionary,
    trigger: AnnotationTrigger,
) -> Option<Object> {
    if trigger == AnnotationTrigger::Up
        && let Some(stated) = annotation.get("A")
        && !matches!(document.resolve(stated), Object::Null)
    {
        return Some(stated.clone());
    }
    let additional = document.get_key(annotation, "AA");
    additional.as_dict()?.get(trigger.key()).cloned()
}

/// Every entry of Table 32's `/JavaScript` name tree, in the tree's order, with each entry's
/// scripts joined in its chain's order and the phrase for each of its scripts that is not run.
///
/// §7.9.6 orders a name tree's keys, so the walk's order is the tree's; an entry whose action is
/// not ECMAScript contributes nothing, and one whose text is not run contributes its phrase.
fn library(document: &Document) -> Vec<(String, String, Vec<String>)> {
    let Ok(catalog) = document.catalog() else {
        return Vec::new();
    };
    let names = document.get_key(&catalog, "Names");
    let Some(names) = names.as_dict() else {
        return Vec::new();
    };
    let root = document.get_key(names, "JavaScript");
    let Some(root) = root.as_dict() else {
        return Vec::new();
    };
    let pairs = crate::attachment::pairs_of(document, root);
    if pairs.len() > MAX_LIBRARY {
        document.record_cut(crate::repair::cut(
            &crate::repair::DOCUMENT_SCRIPTS,
            pdf_syntax::Site::WholeFile,
            pairs.len(),
            MAX_LIBRARY,
        ));
    }
    pairs
        .into_iter()
        .take(MAX_LIBRARY)
        .filter_map(|(name, action)| {
            let walked = chain(document, &action);
            (walked.held() > 0).then(|| {
                (
                    pdf_syntax::text_string(&name),
                    walked.scripts.join("\n"),
                    walked.unread,
                )
            })
        })
        .collect()
}

/// The catalog's `/OpenAction` chain, where it is an action rather than a destination.
fn open_action(document: &Document) -> Walked {
    let Ok(catalog) = document.catalog() else {
        return Walked::default();
    };
    match catalog.get("OpenAction") {
        Some(entry) if document.resolve(entry).as_dict().is_some() => chain(document, entry),
        _ => Walked::default(),
    }
}

/// The catalog's Table 200 entry for one trigger, where its additional-actions dictionary states
/// one.
///
/// Table 29 makes the catalog's `/AA` "\[a]n additional-actions dictionary defining the actions
/// that shall be taken in response to various trigger events affecting the document as a whole".
fn document_entry(document: &Document, trigger: DocumentTrigger) -> Option<Object> {
    // not a repair: an unreadable catalog declines (None), the answer for a document with no
    // `/AA`; nothing is read in its place, and the catalog's own failure is recorded where the
    // page tree reads it (CATALOG_UNREADABLE).
    let catalog = document.catalog().ok()?;
    let additional = document.get_key(&catalog, "AA");
    additional.as_dict()?.get(trigger.key()).cloned()
}

/// The text of every ECMAScript action in one chain, in §12.6.2's execution order — an action,
/// then its `/Next` subtree, then the next sibling — every occurrence visited and an action
/// reached again from itself skipped, as `crate::action::read` walks the same chain; with
/// how many actions are of another type, and why each ECMAScript action whose text is not run is
/// not.
fn chain(document: &Document, entry: &Object) -> Walked {
    let mut walked = Walked::default();
    walk(document, entry, &mut walked);
    walked
}

/// What one chain's walk has found so far.
#[derive(Debug, Default)]
struct Walked {
    /// Each script's text, in order.
    scripts: Vec<String>,
    /// How many actions were not ECMAScript.
    others: usize,
    /// For each ECMAScript action whose text is not run, the phrase saying why (ADR 1950).
    unread: Vec<String>,
    /// Each ECMAScript action in walk order: the index into [`Self::scripts`] of one whose text
    /// is run, [`None`] for one counted in [`Self::unread`]. The order `crate::action::read`
    /// writes its `JavaScript` placeholders in, which is what lets a caller put each script
    /// between the actions it stands between.
    slots: Vec<Option<usize>>,
    /// The action dictionaries between the chain's root and the one being visited, by object.
    seen: BTreeSet<ObjectId>,
    /// How many entries the walk has visited, held to [`MAX_CHAIN`].
    visited: usize,
}

impl Walked {
    /// How many ECMAScript actions the chain holds, run or not.
    fn held(&self) -> usize {
        self.scripts.len().saturating_add(self.unread.len())
    }
}

/// Appends one action's script and its `/Next` subtree's.
fn walk(document: &Document, entry: &Object, walked: &mut Walked) {
    if walked.visited >= MAX_CHAIN {
        return;
    }
    walked.visited = walked.visited.saturating_add(1);
    // Table 196's array performs every occurrence, so only an action on its own path is a cycle
    // (§12.6.2 NOTE 1's "self-referential actions"); the identity leaves the path on the way out.
    let entered = match entry {
        Object::Reference(id) => {
            if !walked.seen.insert(*id) {
                return;
            }
            Some(*id)
        }
        _ => None,
    };
    walk_one(document, entry, walked);
    if let Some(id) = entered {
        walked.seen.remove(&id);
    }
}

/// [`walk`]'s visit of one occurrence already on the path.
fn walk_one(document: &Document, entry: &Object, walked: &mut Walked) {
    let resolved = document.resolve(entry);
    let Some(action) = resolved.as_dict() else {
        return;
    };
    match read_script(document, action) {
        ScriptText::Read(script) => {
            walked.slots.push(Some(walked.scripts.len()));
            walked.scripts.push(script);
        }
        ScriptText::NotScript => walked.others = walked.others.saturating_add(1),
        ScriptText::Unread(why) => {
            walked.slots.push(None);
            walked.unread.push(why);
        }
    }
    // not a repair: an absent /Next is carried as null, no value is substituted.
    let next = action.get("Next").cloned().unwrap_or(Object::Null);
    match document.resolve(&next) {
        Object::Array(items) => {
            for item in items.iter() {
                walk(document, item, walked);
            }
        }
        Object::Dictionary(_) => walk(document, &next, walked),
        _ => {}
    }
}
