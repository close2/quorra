//! How a field or an annotation looks where something other than an edit said so, as a value an edit log
//! can keep.
//!
//! Two writers say it: a script, which shows, hides, colours, letters or locks a field, and ISO 32000-2
//! §12.6.4.11's hide action. An undo is a replay of what is left of the log, so without this a replay
//! would leave a field hidden by the scripts of a commit that was taken back (ADR 11284).
//!
//! **Kept as what was said, in order, and not as what each field came to.** Two scripts may each set
//! another property of one field, and a person may take back the first and keep the second. Each saying
//! is one assignment, so making them again in their order gives the look they gave, whichever are left
//! out. A later one that sets the same thing takes the place of the earlier, so a script that turns a
//! colour a thousand times leaves one.

use pdf_syntax::ObjectId;

use super::ViewState;
use super::script_model::Property;

/// One thing said of how something looks.
#[derive(Debug, Clone, PartialEq)]
enum Saying {
    /// A hide action put this annotation on the screen or took it off.
    Hide(ObjectId, bool),
    /// A script set `hidden` on this annotation.
    AnnotationHidden(ObjectId, bool),
    /// A script set a property of a field.
    Property {
        /// The field's name.
        field: String,
        /// The one widget it was set on, by its index, or none for the whole field.
        widget: Option<u32>,
        /// The widgets it reached.
        widgets: Vec<ObjectId>,
        /// The property.
        property: Property,
    },
    /// An import replaced a choice field's options on this widget (Table 249's `/Opt`).
    Options(ObjectId, Property),
}

impl Saying {
    /// Whether this one leaves nothing of `earlier`.
    fn replaces(&self, earlier: &Self) -> bool {
        match (self, earlier) {
            (Self::Hide(mine, _), Self::Hide(theirs, _))
            | (Self::AnnotationHidden(mine, _), Self::AnnotationHidden(theirs, _)) => {
                mine == theirs
            }
            (Self::Options(mine, one), Self::Options(theirs, other)) => {
                mine == theirs && one.replaces(other)
            }
            (
                Self::Property {
                    field,
                    widget,
                    property,
                    ..
                },
                Self::Property {
                    field: in_field,
                    widget: on_widget,
                    property: other,
                    ..
                },
            ) => {
                field == in_field
                    && (widget.is_none() || widget == on_widget)
                    && property.replaces(other)
            }
            _ => false,
        }
    }
}

/// One thing said, and whether an undo of the entry it followed takes it back.
#[derive(Debug, Clone, PartialEq)]
struct Said {
    saying: Saying,
    with_the_entry: bool,
}

/// What was said of how fields and annotations look, in the order it was said
/// ([`ViewState::take_looks`]).
///
/// Each stands whatever is undone, until [`Self::go_with_the_entry`] says it is an entry's.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Looks {
    said: Vec<Said>,
}

impl Looks {
    /// Whether nothing was said.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.said.is_empty()
    }

    /// Makes what scripts and imports said here part of the entry it followed, to be taken back with
    /// it. A hide action stays a click of the person's on the screen, which no undo takes back.
    pub fn go_with_the_entry(&mut self) {
        for said in &mut self.said {
            said.with_the_entry = !matches!(said.saying, Saying::Hide(..));
        }
    }

    /// Keeps only what no undo takes back.
    pub fn keep_what_stands(&mut self) {
        self.said.retain(|said| !said.with_the_entry);
    }

    /// Adds `later`, said after this.
    pub fn then(&mut self, later: Self) {
        for said in later.said {
            self.say(said);
        }
    }

    /// Adds one, in the place of what it replaces. What an undo may take back replaces nothing that
    /// stands, which is there again after that undo.
    fn say(&mut self, later: Said) {
        self.said.retain(|earlier| {
            !later.saying.replaces(&earlier.saying)
                || (later.with_the_entry && !earlier.with_the_entry)
        });
        self.said.push(later);
    }
}

/// What was said since a host last asked. Two are equal whatever they hold, as
/// [`super::beside_the_log::Watched`] is: the state they made draws the page, and not the way to it.
#[derive(Debug, Clone, Default)]
pub(super) struct SinceAsked(Looks);

impl PartialEq for SinceAsked {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl ViewState {
    /// What was said of how things look since this was last asked.
    ///
    /// Asked beside [`Self::take_moved_fields`] by a caller that keeps an edit log, for its reason.
    pub fn take_looks(&mut self) -> Looks {
        std::mem::take(&mut self.looks.0)
    }

    /// Says `looks` again, over what is said now.
    pub fn put_looks(&mut self, looks: &Looks) {
        for said in &looks.said {
            self.look(said.saying.clone());
        }
    }

    /// Takes back all that was said of how things look, for a replay that says again what is left of it.
    pub fn clear_all_looks(&mut self) {
        self.hidden.clear();
        self.shown.clear();
        self.scripting.overrides.clear();
        self.scripting.drawn.clear();
        self.scripting.one_widget.clear();
        self.scripting.annotations.hidden.clear();
    }

    /// §12.6.4.11's hide action on one annotation: performed here, or in the view a print is of.
    pub fn hide_by_action(&mut self, annotation: ObjectId, hide: bool) {
        self.look(Saying::Hide(annotation, hide));
    }

    /// A script's `hidden` on one annotation.
    pub(super) fn hide_by_script(&mut self, annotation: ObjectId, hidden: bool) {
        self.look(Saying::AnnotationHidden(annotation, hidden));
    }

    /// A script's property of `field`, set on the one `widget` or on the whole field, which reaches
    /// `widgets`.
    pub(super) fn set_property(
        &mut self,
        field: &str,
        widget: Option<u32>,
        widgets: Vec<ObjectId>,
        property: Property,
    ) {
        self.look(Saying::Property {
            field: field.to_owned(),
            widget,
            widgets,
            property,
        });
    }

    /// An import's options for the choice field `widget` shows.
    pub(super) fn replace_options(&mut self, widget: ObjectId, options: Property) {
        self.look(Saying::Options(widget, options));
    }

    /// Makes one so, and writes it down.
    fn look(&mut self, saying: Saying) {
        match &saying {
            Saying::Hide(annotation, hide) => self.set_hidden(*annotation, *hide),
            Saying::AnnotationHidden(annotation, hidden) => {
                self.set_hidden(*annotation, *hidden);
                self.scripting
                    .annotations
                    .hidden
                    .insert(*annotation, *hidden);
            }
            Saying::Options(widget, options) => self.draw_with(*widget, options),
            Saying::Property {
                field,
                widget,
                widgets,
                property,
            } => self.keep_property(field, *widget, widgets, property),
        }
        self.looks.0.say(Said {
            saying,
            with_the_entry: false,
        });
    }

    /// Keeps a script's property where its readers look for it.
    fn keep_property(
        &mut self,
        field: &str,
        widget: Option<u32>,
        widgets: &[ObjectId],
        property: &Property,
    ) {
        let member = property.member();
        for one in widgets {
            if widget.is_some() {
                self.scripting.one_widget.insert((*one, member));
            } else {
                self.scripting.one_widget.remove(&(*one, member));
            }
        }
        self.scripting
            .overrides
            .entry(field.to_owned())
            .or_default()
            .record(widget, property.clone());
        match property {
            Property::Display(display) => {
                for one in widgets {
                    self.set_hidden(*one, !display.on_screen());
                }
            }
            // Table 227 bit 1 bars a *user*, and `set_field` is where a user's value
            // arrives, so that is where the override is read. A flag of the text is drawn by nothing.
            Property::ReadOnly(_) | Property::TextFlag(..) => {}
            // What the appearance draws, and `required`, which a save writes: kept per widget for
            // `AnnotationView::scripted` (ADR 1617). A caption is Table 192's `/CA`, `/AC` or `/RC`,
            // drawn and saved the same way (ADR 1626), and the options are Table 234's `/Opt` as a
            // script rewrote it: what a list box draws, what a host's control lists and what a save
            // writes, each read as the entry it writes (ADR 1737).
            Property::TextColor(_)
            | Property::FillColor(_)
            | Property::StrokeColor(_)
            | Property::BorderStyle(_)
            | Property::Alignment(_)
            | Property::LineWidth(_)
            | Property::TextSize(_)
            | Property::TextFont(_)
            | Property::CharLimit(_)
            | Property::Required(_)
            | Property::Caption(..)
            | Property::Style(_)
            | Property::Options(_) => {
                for one in widgets {
                    self.draw_with(*one, property);
                }
            }
        }
    }

    /// Draws `widget` with `property` from now on.
    fn draw_with(&mut self, widget: ObjectId, property: &Property) {
        let held = self.scripting.drawn.entry(widget).or_default();
        held.retain(|kept| !kept.replaces(property));
        held.push(property.clone());
    }
}

#[cfg(test)]
mod tests {
    use pdf_syntax::ObjectId;

    use super::super::ViewState;
    use super::super::script_model::Property;

    const FIELD: ObjectId = ObjectId {
        number: 4,
        generation: 0,
    };

    fn of_an_empty_form() -> ViewState {
        let bytes = b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog >>\nendobj\n\
                      trailer\n<< /Root 1 0 R >>\n%%EOF\n";
        let document =
            pdf_syntax::Document::open(bytes.to_vec()).expect("a file without a table is read");
        ViewState::of(&document)
    }

    #[test]
    fn what_was_said_is_said_again_without_what_was_taken_out() {
        let mut view = of_an_empty_form();
        let untouched = view.clone();
        view.set_property("a", None, vec![FIELD], Property::CharLimit(3));
        let _ = view.take_looks();
        view.hide_by_action(FIELD, true);
        view.set_property("a", None, vec![FIELD], Property::Required(true));
        let mut later = view.take_looks();
        later.go_with_the_entry();

        view.clear_all_looks();
        assert_eq!(view, untouched, "all of it is taken back");
        view.put_looks(&later);
        assert_eq!(view.scripted(FIELD), [Property::Required(true)]);
        assert_eq!(view.annotation_hidden(FIELD), Some(true));

        later.keep_what_stands();
        view.clear_all_looks();
        view.put_looks(&later);
        assert_eq!(view.scripted(FIELD), []);
        assert_eq!(view.annotation_hidden(FIELD), Some(true), "a click stands");
    }

    #[test]
    fn what_an_undo_takes_back_covers_what_stands_and_does_not_replace_it() {
        let mut view = of_an_empty_form();
        view.set_property("a", None, vec![FIELD], Property::CharLimit(1));
        let mut looks = view.take_looks();
        view.set_property("a", None, vec![FIELD], Property::CharLimit(2));
        let mut later = view.take_looks();
        later.go_with_the_entry();
        looks.then(later);
        view.clear_all_looks();
        view.put_looks(&looks);
        assert_eq!(view.scripted(FIELD), [Property::CharLimit(2)]);
        looks.keep_what_stands();
        view.clear_all_looks();
        view.put_looks(&looks);
        assert_eq!(view.scripted(FIELD), [Property::CharLimit(1)]);
    }

    #[test]
    fn the_same_said_a_thousand_times_is_kept_once() {
        let mut view = of_an_empty_form();
        for limit in 0..1000 {
            view.set_property("a", Some(0), vec![FIELD], Property::CharLimit(limit));
            view.hide_by_script(FIELD, limit % 2 == 0);
        }
        assert_eq!(view.take_looks().said.len(), 2);
        view.set_property("a", Some(0), vec![FIELD], Property::CharLimit(1));
        view.set_property("a", None, vec![FIELD], Property::CharLimit(2));
        assert_eq!(
            view.take_looks().said.len(),
            1,
            "one on the whole field replaces a widget's"
        );
    }
}
