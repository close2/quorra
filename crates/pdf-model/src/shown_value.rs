//! Whether the words a field shows on its page are the words of its value.
//!
//! ISO 32000-2 §12.7.4.3 has a text field's or a choice field's appearance made from its value, and
//! a file states the two apart: `/V` in the field, the picture in the widget's `/AP`. A program that
//! reads the form takes the first and a person reads the second. An update after a signature may
//! write either, so whoever reports on the update asks here whether they still say one thing.
//!
//! **What is compared is what the interpreter reads back** of the widget drawn by itself, by the
//! code-to-character decisions that draw it. Letters drawn as shapes or as a picture are no text to
//! it, and a font that names a glyph by another character is believed, so an answer that a
//! field shows its value is no proof that it does (ADR 11180).

use std::collections::BTreeMap;

use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId, Site};

use crate::FontCache;
use crate::appearance::{Field, FieldKind, field_text_value};
use crate::content::{Interpretation, interpret_with_fonts};
use crate::displayed_text::DisplayedText;
use crate::form::{ChoiceControl, Control, fields};
use crate::view::{FieldValue, ViewState};

/// How many widgets are drawn for one document.
const WIDGETS: usize = 1024;

/// How many operators are read for one document before no more is drawn: about a large page's worth,
/// since the question is asked while the document opens.
const OPERATORS: usize = 1 << 20;

/// How many content streams one widget's appearance may enter. A text field's is one.
const STREAMS: u64 = 256;

/// What a widget shows, beside its field's value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shows {
    /// The words of the value.
    TheValue,
    /// Other words.
    Otherwise(Otherwise),
    /// Letters whose characters the file does not say, or that make no mark.
    Unread,
    /// It was not drawn: the work allowed for one document was done.
    NotAsked,
}

/// A widget whose words are not those of its field's value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Otherwise {
    /// Its field's fully qualified name (§12.7.4.2).
    pub field: String,
    /// What the value says; of a list box, the items chosen.
    pub value: String,
    /// What the widget shows.
    pub shown: String,
    /// Whether the field has a format action (Table 199's `/F`), which shows the value in another
    /// form on purpose: a number with its currency, a date in words.
    pub is_formatted: bool,
}

/// The widgets of one document that were asked, each drawn once however often it is asked.
pub struct ShownValues<'d> {
    /// The document.
    document: &'d Document,
    /// What was answered.
    answers: BTreeMap<ObjectId, Shows>,
    /// The work done.
    done: Work,
}

/// How much was drawn to answer.
#[derive(Debug, Clone, Copy, Default)]
pub struct Work {
    /// Widgets.
    widgets: usize,
    /// Operators of their appearances.
    operators: usize,
}

impl Work {
    /// Whether nothing more is drawn.
    const fn is_done(self) -> bool {
        self.widgets >= WIDGETS || self.operators >= OPERATORS
    }
}

impl std::fmt::Debug for ShownValues<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShownValues").finish_non_exhaustive()
    }
}

impl<'d> ShownValues<'d> {
    /// The widgets of `document`, of which none was asked, where `done` was done for another state of
    /// the same file.
    #[must_use]
    pub const fn of(document: &'d Document, done: Work) -> Self {
        Self {
            document,
            answers: BTreeMap::new(),
            done,
        }
    }

    /// The document.
    #[must_use]
    pub const fn document(&self) -> &'d Document {
        self.document
    }

    /// The work done so far.
    #[must_use]
    pub const fn work(&self) -> Work {
        self.done
    }

    /// What each of `widgets` shows, where it is a widget of a text field or a choice field that a
    /// page shows.
    ///
    /// Not of a password field, which shows none of its value on purpose (Table 231, bit 14). White
    /// space is left out of the comparison, because a line break in a box is the layout's.
    pub fn ask(&mut self, widgets: &[ObjectId]) -> Vec<(ObjectId, Shows)> {
        let new: Vec<ObjectId> = widgets
            .iter()
            .copied()
            .filter(|widget| !self.answers.contains_key(widget))
            .collect();
        if !new.is_empty() {
            self.draw(&new);
        }
        widgets
            .iter()
            .filter_map(|widget| Some((*widget, self.answers.get(widget)?.clone())))
            .collect()
    }

    /// Answers for `widgets`.
    fn draw(&mut self, widgets: &[ObjectId]) {
        let document = self.document;
        let mut view = ViewState::of(document);
        view.set_form_entry_allowance(Some(STREAMS));
        let pages = crate::Pages::new(document);
        let fonts = FontCache::new();
        // One page holding them all, so that the form is walked once.
        let every = pages.detached(&page_of(widgets, [0.0, 0.0, 1.0, 1.0]));
        for field in fields(document, &every, &view) {
            for widget in &field.widgets {
                let Object::Dictionary(dict) = document.get(widget.annotation) else {
                    continue;
                };
                let value = view.annotation(widget.annotation).value;
                let Some(value) = Said::by(document, (&dict, value), &field.control) else {
                    continue;
                };
                let [left, bottom, right, top] = widget.rect;
                if left >= right || bottom >= top {
                    continue;
                }
                let shows = if self.done.is_done() {
                    Shows::NotAsked
                } else {
                    let page = pages.detached(&page_of(&[widget.annotation], widget.rect));
                    let read = interpret_with_fonts(document, &page, &view, &fonts);
                    self.done.widgets = self.done.widgets.saturating_add(1);
                    self.done.operators = self.done.operators.saturating_add(read.operators);
                    // not a repair: no answer from `beside` is the finding this function reports.
                    value.beside(&read).unwrap_or_else(|| {
                        Shows::Otherwise(Otherwise {
                            field: field.name.qualified.to_string(),
                            value: value.words(),
                            shown: read.text.trim().to_owned(),
                            is_formatted: is_formatted(document, widget.annotation),
                        })
                    })
                };
                self.answers.insert(widget.annotation, shows);
            }
        }
    }
}

/// What a field's value says, and how a widget has to show it.
enum Said {
    /// The widget shows this and nothing else.
    Text(String),
    /// The widget is a list, which shows these among its other items.
    Items(Vec<String>),
}

impl Said {
    /// What the value of the field of `widget`, stated by `value`, says, where it is one that is shown
    /// as words; `control` describes the field its name is of.
    ///
    /// The widget is asked and not the name alone: a damaged form may give two fields one name.
    fn by(
        document: &Document,
        (widget, value): (&Dictionary, FieldValue<'_>),
        control: &Control,
    ) -> Option<Self> {
        let field = Field::read(document, widget, value);
        match (field.kind, control) {
            (Some(FieldKind::Choice { combo: false }), Control::Choice(list)) => {
                Some(Self::Items(Self::chosen(document, field.value, list)))
            }
            (Some(FieldKind::Text | FieldKind::Choice { combo: true }), _) => {
                field_text_value(document, widget, value)
                    .filter(|value| !value.obscured)
                    .map(|value| Self::Text(value.text))
            }
            _ => None,
        }
    }

    /// The items of `list` that `value` names, as the words shown for them.
    ///
    /// A value names an item by the text shown for it (§12.7.5.4), and many files by its export value;
    /// one that names no item is looked for as it is.
    fn chosen(document: &Document, value: Option<Object>, list: &ChoiceControl) -> Vec<String> {
        let values = match value {
            Some(Object::Array(values)) => values.to_vec(),
            Some(value) => vec![value],
            None => return Vec::new(),
        };
        // Each name once, the first item's where two have it.
        let mut shown: BTreeMap<&str, &str> = BTreeMap::new();
        for item in &list.options {
            if let Some(export) = &item.export {
                shown.entry(export).or_insert(&item.label);
            }
        }
        for item in &list.options {
            shown.insert(&item.label, &item.label);
        }
        let mut text = DisplayedText::new();
        let mut chosen = Vec::new();
        for value in &values {
            let value = document.resolve(value);
            let Some(value) = value
                .as_string()
                .and_then(|value| text.decode(value, Site::WholeFile))
            else {
                continue;
            };
            chosen.push(match shown.get(value.as_str()) {
                Some(&label) => label.to_owned(),
                None => value,
            });
        }
        let _ = text.end(document);
        chosen
    }

    /// What a widget read as `read` shows; `None` for other words.
    fn beside(&self, read: &Interpretation) -> Option<Shows> {
        if self.is_shown_by(&read.text) {
            let has_words = read.text.chars().any(|letter| !letter.is_whitespace());
            return Some(if has_words && read.glyphs == 0 {
                Shows::Unread
            } else {
                Shows::TheValue
            });
        }
        (read.codes_without_a_character.total() > 0 || read.past_form_entry_allowance().is_some())
            .then_some(Shows::Unread)
    }

    /// Whether a widget that shows `text` shows it.
    fn is_shown_by(&self, text: &str) -> bool {
        let shown = letters(text);
        match self {
            Self::Text(value) => {
                let mut value = letters(value);
                if value == shown {
                    return true;
                }
                // A line that runs from right to left is drawn from its other end, and its letters
                // are read in the order they are drawn.
                let mut shown = shown;
                value.iter().any(|&letter| runs_from_the_right(letter)) && {
                    value.sort_unstable();
                    shown.sort_unstable();
                    value == shown
                }
            }
            Self::Items(items) => items.iter().all(|item| {
                let item = letters(item);
                item.is_empty() || shown.windows(item.len()).any(|there| there == item)
            }),
        }
    }

    /// The value as a person is told it.
    fn words(&self) -> String {
        match self {
            Self::Text(value) => value.trim().to_owned(),
            Self::Items(items) => items.join(", "),
        }
    }
}

/// The letters of `text` as they are compared: white space left out, a joined form as the letters it
/// joins, and an accent apart from its letter.
fn letters(text: &str) -> Vec<char> {
    let mut letters = Vec::new();
    for character in text.chars().filter(|c| !c.is_whitespace()) {
        match pdf_font::shaping::fold(character) {
            Some(joined) => letters.extend_from_slice(joined),
            None => pdf_font::shaping::decompose(character, &mut letters),
        }
    }
    letters
}

/// Whether `letter` is of a block of Unicode whose scripts are written from right to left.
const fn runs_from_the_right(letter: char) -> bool {
    matches!(letter, '\u{590}'..='\u{8FF}' | '\u{10800}'..='\u{10FFF}' | '\u{1E800}'..='\u{1EFFF}')
}

/// Whether the field of `widget` has Table 199's `/F`, an action that shows the value in a form of its
/// own.
fn is_formatted(document: &Document, widget: ObjectId) -> bool {
    let formats = |dict: &Dictionary| {
        document
            .get_key(dict, "AA")
            .as_dict()
            .is_some_and(|triggers| triggers.get("F").is_some())
    };
    let Object::Dictionary(widget) = document.get(widget) else {
        return false;
    };
    formats(&widget)
        || widget.get("T").is_none()
            && document
                .get_key(&widget, "Parent")
                .as_dict()
                .is_some_and(formats)
}

/// A page of `widgets` alone, as large as `rect`.
fn page_of(widgets: &[ObjectId], rect: [f32; 4]) -> Dictionary {
    let name = |key: &str| Name::new(key.as_bytes());
    let mut page = Dictionary::default();
    page.insert(name("Type"), Object::Name(name("Page")));
    page.insert(
        name("MediaBox"),
        Object::Array(rect.map(|at| Object::Real(f64::from(at))).to_vec().into()),
    );
    page.insert(
        name("Annots"),
        Object::Array(
            widgets
                .iter()
                .map(|&widget| Object::Reference(widget))
                .collect(),
        ),
    );
    page
}
