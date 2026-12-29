//! §12.7's controls placed over the page, what a change to one sends to the viewer, and the value written back into the control.

use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;
use viewer_core::{Answer, Command, Entered, FormField, PointerAction, Query};

use crate::controls::FieldChange;
use pdf_model::view::QualifiedName;
use viewer_host::ControlFit;
use viewer_host::form::Remake;
use viewer_host::native_window::NativeWindow as _;
use viewer_host::trace::Topic;

use crate::controls;

use super::{Host, with};

impl Host {
    /// The widget annotations a control of GTK's stands over, which say their own focus on the
    /// accessibility bus (ADR 10055).
    pub(crate) fn controlled(&self) -> impl Iterator<Item = pdf_syntax::ObjectId> + '_ {
        self.placed.iter().map(|placed| placed.key.1)
    }

    /// A drop-down's popover became visible (ADR 2791): the display the core granted, which runs
    /// XFA 3.3 page 392's `postOpen`, or a person asking for the list, which is taken down again
    /// and asked for, so that the list is displayed after its `preOpen` and not before.
    pub(super) fn list_shown(&mut self, field: QualifiedName) {
        if self
            .list_granted
            .take_if(|granted| *granted == field)
            .is_some()
        {
            self.dispatch(Command::OpenedList { field });
            return;
        }
        if let Some(popover) = self.list_popover(&field) {
            popover.popdown();
        }
        self.dispatch(Command::OpeningList { field });
    }

    /// The popover of the drop-down control placed for `field`, where one is.
    pub(super) fn list_popover(&self, field: &QualifiedName) -> Option<gtk4::Popover> {
        self.placed
            .iter()
            .find(|placed| placed.key.0 == *field)
            .and_then(|placed| controls::descendant_popover(&placed.widget))
    }

    /// §12.7's controls, built once and moved thereafter.
    ///
    /// All of them are built again only when the set of fields and widgets on the page changes or
    /// another file takes the front, because that takes the keyboard away from whatever a person
    /// is typing into and the page moves under them on every scroll. A control whose own field was
    /// changed under it — a script's options, flag or limit — is made again where it stands
    /// (ADR 9750).
    pub(super) fn place_fields(&mut self, fields: &[FormField]) {
        if self.state.waits_for_its_document() {
            return;
        }
        let scale = self.scale;
        let sitting = Some(self.state.showing.sitting());
        let another = sitting != self.placed_in && !self.placed.is_empty();
        self.placed_in = sitting;
        let remade = if another {
            Remake::Everything
        } else {
            controls::stale(&self.placed, fields)
        };
        if let Remake::These(places) = &remade {
            self.make_again(fields, places);
        }
        if remade == Remake::Everything {
            for placed in self.placed.drain(..) {
                self.ui.fixed.remove(&placed.widget);
            }
            let change = self.field_sink();
            self.placed = controls::build_all(fields, &self.suppress, &change);
            for placed in &self.placed {
                self.ui.fixed.put(&placed.widget, 0.0, 0.0);
            }
            self.state.trace.say(
                Topic::Panel,
                format_args!(
                    "{} field(s) on the page, {} control(s) placed",
                    fields.len(),
                    self.placed.len()
                ),
            );
        }
        self.name_the_controls(fields);
        let focused = GtkWindowExt::focus(&self.ui.window);
        let fixed = self.ui.fixed.clone();
        let fit = controls::place(
            &self.placed,
            fields,
            (scale, focused.as_ref()),
            // What waits behind a page's read is not in the viewer's answer yet (ADR 10192).
            &self.state.fields_waiting(),
            &self.suppress,
            |widget, (x, y)| fixed.move_(widget, x, y),
        );
        self.report_fit(&fit);
    }

    /// Names the placed controls to an assistive technology, where one is listening: as they are
    /// placed, and those that stood before it arrived as the page is first spoken to it.
    pub(crate) fn name_the_controls(&self, fields: &[FormField]) {
        if self
            .accessibility
            .as_ref()
            .is_some_and(viewer_accessibility::Bridge::attended)
        {
            controls::named_aloud(&self.placed, fields);
        }
    }

    /// Makes the controls at these places again, each where it stood, the keyboard and the
    /// half-typed characters going to the new one where the old one had them (ADR 9750).
    fn make_again(&mut self, fields: &[FormField], places: &[usize]) {
        let change = self.field_sink();
        let focused = GtkWindowExt::focus(&self.ui.window);
        for place in places {
            let made = controls::build_at(fields, *place, &self.suppress, &change);
            let (Some(standing), Some(made)) = (self.placed.get_mut(*place), made) else {
                continue;
            };
            let replaced = std::mem::replace(standing, made);
            let (was, now) = (&replaced.widget, &standing.widget);
            self.ui.fixed.put(now, 0.0, 0.0);
            // In the old one's turn of the drawing order and of GTK's Tab.
            now.insert_after(&self.ui.fixed, Some(was));
            controls::takes_over(&replaced, standing, focused.as_ref(), &self.suppress);
            self.ui.fixed.remove(was);
        }
        self.state.trace.say(
            Topic::Panel,
            format_args!("{} control(s) made again where they stood", places.len()),
        );
    }

    /// What the controls' minimum sizes say about the magnification, said once per placement.
    ///
    /// **ADR 0245 left this as a third decision and it needed no message.** The count is what
    /// ADR 0244 and ADR 0246 measured by hand on the two toolkits; the magnification beside it is
    /// `viewer_host::ControlFit`'s arithmetic over the same numbers, and pressing `w` sends it as
    /// `Zoom::Scale`, which the vocabulary has (ADR 0116).
    fn report_fit(&mut self, fit: &ControlFit) {
        let (placed, wider, taller, widest, tallest) = fit.counts();
        if placed == 0 {
            self.fit_magnification = None;
            return;
        }
        self.fit_magnification = self
            .showing_at()
            .and_then(|showing| fit.magnification(showing));
        self.state.trace.say(
            Topic::Panel,
            format_args!(
                "{wider} of {placed} control(s) wider than their /Rect (worst +{} on {} px), \
                 {taller} taller (worst +{} on {} px){}",
                widest.0,
                widest.1,
                tallest.0,
                tallest.1,
                match self.fit_magnification {
                    Some(wanted) => format!("; every control fits at {wanted:.3}, which `w` sends"),
                    None => String::from("; every control fits at this magnification"),
                }
            ),
        );
    }

    /// The magnification the page is drawn at now, in the units [`Zoom::Scale`](viewer_core::Zoom::Scale) takes.
    ///
    /// `PageGeometry::scale` is device pixels per user space unit — "the zoom and the display's
    /// scale together" — and `Zoom::Scale` is *logical* pixels per user space unit, so the
    /// display's own factor comes back out. Getting that wrong on a doubled display would put the
    /// answer out by two, which is exactly the class of arithmetic ADR 0118 keeps in one place.
    fn showing_at(&self) -> Option<f32> {
        let Answer::Page { index, .. } = self.state.viewer.query(Query::CurrentPage) else {
            return None;
        };
        let Answer::Geometry(geometry) = self.state.viewer.query(Query::PageGeometry(index)) else {
            return None;
        };
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a compositor's scale is a small ratio stated in 120ths, which f32 holds to \
                      far below a pixel"
        )]
        let logical = geometry.scale / self.scale as f32;
        (logical.is_finite() && logical > 0.0).then_some(logical)
    }

    /// The control placed for `field`, where one is.
    fn control_of(&self, field: &QualifiedName) -> Option<viewer_host::ControlKind> {
        self.placed
            .iter()
            .find(|placed| placed.key.0 == *field)
            .map(|placed| placed.kind.clone())
    }

    /// What a control does when a person changes it.
    ///
    /// A change names its field by the field tree's link, and the command it sends carries that
    /// link on to the core, so that no name's text is made for anything a person did (ADRs 4762,
    /// 4933).
    ///
    /// The name is that of the document the control was placed for. A control taken off the window
    /// loses the keyboard and says so from the idle queue, when another document may be in front
    /// with a field of the same name, so what a control has to say of a field is heard only while
    /// its document is there; the typing in it was committed as it was left (ADR 9752).
    fn field_sink(&self) -> Rc<dyn Fn(FieldChange)> {
        let me = self.me.clone();
        let sitting = self.state.showing.sitting();
        Rc::new(move |change| {
            with(&me, |host| match change {
                // Another tab was chosen, and its page is not up yet: the person sees this one's.
                FieldChange::Set { .. } | FieldChange::Turned { .. }
                    if host.state.showing.sitting() != sitting =>
                {
                    host.say(viewer_host::in_order::NOT_THERE_ANY_MORE);
                }
                FieldChange::Commit { .. }
                | FieldChange::Cancel { .. }
                | FieldChange::ListShown { .. }
                    if host.state.showing.sitting() != sitting => {}
                FieldChange::Set { field, value } => {
                    if let Entered::Chosen(chosen) = &value {
                        host.state.trace.say(
                            Topic::Panel,
                            format_args!(
                                "{field}: option(s) {chosen:?} of Table 234's /Opt selected"
                            ),
                        );
                    }
                    // §12.7.5.3's file-select control takes a *file* where every other text
                    // field takes text, and it takes it at the commit below rather than here:
                    // a read per keystroke is the one ADR 1216 rules out (ADR 3041).
                    let control = host.control_of(&field);
                    let edit =
                        host.state
                            .showing
                            .typed_paths
                            .typed(control.as_ref(), &field, value);
                    host.dispatch(Command::Edit(edit));
                }
                FieldChange::Turned {
                    annotation,
                    field,
                    value,
                } => {
                    let at = host.on_a_control.clicked();
                    host.turn_the_box(viewer_host::form::turned(annotation, field, value, at));
                }
                // The button keeps its value, and was clicked all the same: what its press and its
                // release do is done as a click on the page's own does it.
                FieldChange::Stayed => {
                    if let Some(at) = host.on_a_control.clicked() {
                        for action in [PointerAction::Pressed, PointerAction::Released] {
                            host.dispatch(Command::Pointer { at, action });
                        }
                    }
                }
                FieldChange::Commit { field, enter } => {
                    let by = if enter {
                        viewer_core::Committing::Enter
                    } else {
                        viewer_core::Committing::Unstated
                    };
                    let control = host.control_of(&field);
                    let commit =
                        host.state
                            .showing
                            .typed_paths
                            .commit(control.as_ref(), &field, by);
                    if let Some(refusal) = &commit.refusal {
                        host.say(&refusal.to_string());
                    }
                    for command in commit.commands {
                        host.dispatch(command);
                    }
                    if enter {
                        // From an idle, as every focus move here is: GTK finishes its own handling
                        // of the key after this returns. The control losing the keyboard commits
                        // again, which finds nothing typed and does nothing (ADR 1592), and the
                        // refresh it ends in writes what the field displays (ADR 1604).
                        let page = host.ui.page_area.clone();
                        glib::idle_add_local_once(move || {
                            page.grab_focus();
                        });
                    }
                }
                // The field shows what it showed before the typing began, and the keyboard goes
                // back to the page as Enter's does; the control losing it then commits nothing,
                // since nothing typed is left (ADR 2756).
                FieldChange::ListShown { field } => host.list_shown(field),
                FieldChange::Cancel { field } => {
                    host.state.showing.typed_paths.cancel(&field);
                    host.dispatch(Command::CancelField { field });
                    let page = host.ui.page_area.clone();
                    glib::idle_add_local_once(move || {
                        page.grab_focus();
                    });
                }
                FieldChange::Arrows { held } => {
                    if held {
                        host.state.trace.say(
                            Topic::Panel,
                            format_args!("the selection is an arrow key's"),
                        );
                    }
                    host.tell_keys_with(held);
                }
                FieldChange::Holds { .. } => {
                    let fields = viewer_host::form::fields(&host.state.viewer);
                    host.place_fields(&fields);
                }
                FieldChange::Said(said) => host.say(&said),
            });
        })
    }
}
