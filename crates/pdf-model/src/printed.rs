//! Whether every field value reaches a printed page: ADR 4340's first check.
//!
//! The defect this exists for is a filled field printed blank — pdfium issue 932, Mozilla bug
//! 1715476 and KDE bug 343834, each recorded in `doc/rfc/0017` §0 — and a windowless print is
//! where nobody would see it, because there is no screen to compare the paper with. So the check
//! reads what the print interpretation placed and draws nothing: for each widget §12.5.3's Table
//! 167 prints and whose field holds a value, the glyphs its own appearance painted inside its
//! clip must read back as that value. A check box or radio button holds a state and not text,
//! so for its widgets the check reads which appearance state's stream was drawn.
//!
//! What is read is [`Interpretation::annotations`] over [`Interpretation::text_layer`], which is
//! the readback selection already uses (ADR 4341). Nothing in the display list says which
//! annotation a mark came from or which character a glyph is, and the list stays that way: it is
//! what a rasteriser reads, and a rasteriser has no use for either.
//!
//! The value compared is the one a person sees: [`crate::form::FormField::value`], which is the
//! view state's — typed and unsaved, imported, reset or calculated — through §12.7.5.3's
//! `DoNotScroll` truncation and Table 231 bit 14's echo (ADR 4338 point 1).

use std::fmt;

use pdf_syntax::{Document, ObjectId};

use crate::content::{AnnotationMarks, Interpretation};
use crate::form::{Control, FormField};
use crate::page::Page;
use crate::quoting::{quoted, quoted_apart};
use crate::view::{QualifiedName, ViewState};

/// How the sentence of a field begins that prints something else than its value
/// ([`FieldOnPaper::sentence`]).
pub const PRINTS_ANOTHER_VALUE: &str = "a field prints";

/// How the sentence of a field begins that prints nothing of its value.
pub const PRINTS_NO_VALUE: &str = "a field would print without its value";

/// One widget's value against what its appearance put on the page.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldOnPaper {
    /// §12.7.4.2's fully qualified name of the field, as the field tree's link (ADR 4761).
    pub field: NameOnPaper,
    /// The widget annotation whose appearance was read.
    pub widget: ObjectId,
    /// What the field says now, as §12.7.4.3 lays it out: the characters of a text field, the
    /// bullets of a password field, the chosen option's text of a choice field. For a check box
    /// or radio button widget, the appearance state its value gives it: its on state's name, or
    /// §12.7.5.2.3's `Off`.
    pub expected: String,
    /// What the widget's appearance painted inside its clip, in the order it placed it; for a
    /// toggling button, the name of the appearance state whose stream was drawn, empty where none
    /// was.
    pub printed: String,
    /// How the two compare.
    pub verdict: Verdict,
    /// Whether [`Self::printed`] is glyphs' text, as it is for every field but a check box or
    /// radio button, whose printed value is an appearance state's name: what a check that reads
    /// the printed page's text again, such as a print job's read-back (ADR 4422), asks of.
    pub is_text: bool,
    /// The box the printed text was read inside, in the display list's space: the widget
    /// appearance's clip (§8.10.2), or `None` where it stated none.
    pub area: Option<[f32; 4]>,
}

/// A checked field's §12.7.4.2 name: the field tree's own link, written out only where it is
/// displayed (ADRs 4761, 4925).
///
/// The check names every field it reads, which is what lets a job say which one lost its value
/// (RFC 0017 §0), and a field's name is its parent's, a PERIOD and its own partial name. Written
/// out per field, a chain `d` deep made `d²/2` partial names before anything was printed — about
/// 512 GiB on review 2496's B01 chain. Held as the link, the list costs one reference a field, and
/// the text is made where a verdict is shown: [`FieldOnPaper::sentence`] writes it into the
/// sentence a job says.
///
/// It is written out where it is displayed, and a caller that compares names as text does so
/// through `PartialEq<str>`, which walks the links: a print job's read-back of the package it sent
/// (ADR 4428) holds it as a `Display` and writes out only a lost field's name (ADR 4925).
#[derive(Clone)]
pub struct NameOnPaper {
    /// The field tree's link.
    link: QualifiedName,
}

impl NameOnPaper {
    /// The name of the field whose qualified name is `link`.
    #[must_use]
    pub fn new(link: QualifiedName) -> Self {
        Self { link }
    }

    /// The field tree's link, which names the field without making its text.
    #[must_use]
    pub fn link(&self) -> &QualifiedName {
        &self.link
    }
}

impl From<QualifiedName> for NameOnPaper {
    fn from(link: QualifiedName) -> Self {
        Self::new(link)
    }
}

impl PartialEq for NameOnPaper {
    fn eq(&self, other: &Self) -> bool {
        self.link == other.link
    }
}

impl PartialEq<str> for NameOnPaper {
    fn eq(&self, other: &str) -> bool {
        self.link.eq_text(other)
    }
}

impl PartialEq<&str> for NameOnPaper {
    fn eq(&self, other: &&str) -> bool {
        self.link.eq_text(other)
    }
}

impl fmt::Display for NameOnPaper {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.link, formatter)
    }
}

impl fmt::Debug for NameOnPaper {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.link, formatter)
    }
}

/// How a widget's printed glyphs compare with its field's value.
///
/// Whitespace is set aside on both sides before comparing, and only there: §12.7.4.3's
/// multiline layout breaks a line where a space was and a comb field puts each character in a
/// cell of its own, so where the spaces fall is the layout's and not the value's. Every other
/// character is compared in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Every character of the value is on the page, and nothing else.
    Printed,
    /// The glyphs on the page are a part of the value, and the rest were placed outside the
    /// widget's clip: Table 231's field that does not scroll cut by its own rectangle, which is
    /// the producer's field (ADR 4338 point 4). Said, at `warn`, and not a loss.
    Clipped,
    /// None of the value is on the page: the defect this module exists for. A loss (ADR 4337).
    Missing,
    /// The page shows text that is not the value. §12.5.5 makes the appearance what is drawn,
    /// so it is drawn and named (ADR 4338 point 5), and a loss where characters of the value are
    /// absent.
    Different,
}

impl FieldOnPaper {
    /// The sentence a print job says for this field, with the page (`page_index`, zero-based) and
    /// the widget's object number, or `None` for a field printed with its value.
    ///
    /// **It begins with what happened, in this program's words**, [`PRINTS_ANOTHER_VALUE`] or
    /// [`PRINTS_NO_VALUE`], then the values, and the field's name last. The name and the values are the
    /// document's and stand as [`crate::quoting`] writes them, so no name begins the sentence, ends it
    /// early, or takes the values' place (ADR 10704).
    #[must_use]
    pub fn sentence(&self, page_index: usize) -> Option<String> {
        let at = || {
            format!(
                "field {} (object {}, page {})",
                quoted(&self.field),
                self.widget.number,
                page_index.saturating_add(1)
            )
        };
        match self.verdict {
            Verdict::Printed => None,
            Verdict::Missing => Some(format!(
                "{PRINTS_NO_VALUE}, {}: {}; its appearance put none of it on the page",
                quoted(&self.expected),
                at()
            )),
            Verdict::Clipped => {
                let (printed, expected) = quoted_apart(&self.printed, &self.expected);
                Some(format!(
                    "{PRINTS_ANOTHER_VALUE} {printed} of its value {expected}: {}; the field's own rectangle \
                     cuts the rest",
                    at()
                ))
            }
            Verdict::Different => {
                let (printed, expected) = quoted_apart(&self.printed, &self.expected);
                Some(format!(
                    "{PRINTS_ANOTHER_VALUE} {printed} where its value is {expected}: {}",
                    at()
                ))
            }
        }
    }

    /// Whether the field reached the paper with every character of its value, which
    /// [`Verdict::Printed`] and [`Verdict::Clipped`] both are: a clipped field lost what its own
    /// rectangle cut, which the job says without calling it a loss.
    #[must_use]
    pub fn is_loss(&self) -> bool {
        matches!(self.verdict, Verdict::Missing | Verdict::Different)
    }
}

/// ADR 4340's first check over one page's print interpretation: every field on it holding a
/// value, against what its widgets' appearances painted.
///
/// `view` is the state the page was interpreted under, which for a print job is
/// `Purpose::Print`'s; `interpretation` is that page's. A widget Table 167 does not print under
/// `view`, one §8.11.3.3's `/OC` hides, and a field with no value to show — a push button, a
/// signature, which holds a dictionary — is not asked. A check box or radio button widget is
/// asked for the appearance state its value selects (§12.7.5.2.3, §12.7.5.2.4), where its `/AP`
/// states an on state; one with none has its appearance constructed from the same value, and
/// nothing on the page could say otherwise.
#[must_use]
pub fn check(
    document: &Document,
    page: &Page,
    view: &ViewState,
    interpretation: &Interpretation,
) -> Vec<FieldOnPaper> {
    let mut found = Vec::new();
    for field in crate::form::fields(document, page, view) {
        if matches!(
            field.control,
            Control::CheckBox { .. } | Control::RadioButton { .. }
        ) {
            found.extend(states_on_paper(document, &field, view, interpretation));
            continue;
        }
        let Some(expected) = expected_text(&field) else {
            continue;
        };
        for widget in &field.widgets {
            let shown = document.get(widget.annotation);
            let Some(dict) = shown.as_dict() else {
                continue;
            };
            if !crate::annotation::displayed(document, dict, view.annotation(widget.annotation)) {
                continue;
            }
            let marks: Vec<&AnnotationMarks> = interpretation
                .annotations
                .iter()
                .filter(|marks| marks.object == Some(widget.annotation))
                .collect();
            let (printed, placed) = read_back(interpretation, &marks);
            found.push(FieldOnPaper {
                field: NameOnPaper::new(field.name.qualified.clone()),
                widget: widget.annotation,
                verdict: verdict(&field, &expected, &printed, &placed),
                expected: expected.clone(),
                printed,
                is_text: true,
                area: marks.first().and_then(|marks| marks.clip),
            });
        }
    }
    found
}

/// Each printed widget of a toggling button against the appearance state its value selects.
///
/// §12.7.5.2.3: the box's states are "defined by an appearance stream in the appearance
/// dictionary of the field's widget annotation", so a checked box is on paper exactly where its
/// on state's stream was drawn, and an unchecked one where it was not.
fn states_on_paper(
    document: &Document,
    field: &FormField,
    view: &ViewState,
    interpretation: &Interpretation,
) -> Vec<FieldOnPaper> {
    let mut found = Vec::new();
    for widget in &field.widgets {
        let Some(on_state) = &widget.on_state else {
            continue;
        };
        let shown = document.get(widget.annotation);
        let Some(dict) = shown.as_dict() else {
            continue;
        };
        if !crate::annotation::displayed(document, dict, view.annotation(widget.annotation)) {
            continue;
        }
        let printed = interpretation
            .annotations
            .iter()
            .filter(|marks| marks.object == Some(widget.annotation))
            .find_map(|marks| marks.state.clone())
            // not a repair: no state drawn is what the check reports, as the empty printed state
            // the verdict below reads, and not a value standing in for the file's.
            .unwrap_or_default();
        let verdict = if widget.on {
            if printed == *on_state {
                Verdict::Printed
            } else if printed.is_empty() {
                Verdict::Missing
            } else {
                Verdict::Different
            }
        } else if printed == *on_state {
            Verdict::Different
        } else {
            Verdict::Printed
        };
        found.push(FieldOnPaper {
            field: NameOnPaper::new(field.name.qualified.clone()),
            widget: widget.annotation,
            expected: if widget.on {
                on_state.clone()
            } else {
                String::from_utf8_lossy(crate::appearance::OFF).into_owned()
            },
            printed,
            verdict,
            is_text: false,
            area: None,
        });
    }
    found
}

/// The text §12.7.4.3 lays out for a field, or `None` where there is none to print.
///
/// A list box's is its chosen options' text, one to a line: §12.7.5.4 makes `/V` name the
/// chosen items, and the box draws them among the rest, so that is what the paper owes.
fn expected_text(field: &FormField) -> Option<String> {
    let text = match &field.control {
        Control::Choice(choice) if !choice.combo => choice
            .selected
            .iter()
            .filter_map(|index| choice.options.get(*index))
            .map(|option| option.label.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => field.value.as_ref()?.text.clone(),
    };
    (!compact(&text).is_empty()).then_some(text)
}

/// What the widget's appearances painted inside their clips, and everything they painted
/// wherever it fell — the second is what tells a field its rectangle cut from one whose
/// construction lost characters.
fn read_back(interpretation: &Interpretation, marks: &[&AnnotationMarks]) -> (String, String) {
    let mut inside = String::new();
    let mut anywhere = String::new();
    for marks in marks {
        for index in marks.glyphs.clone() {
            if marks.unpainted.contains(&index) {
                continue;
            }
            let Some(placed) = interpretation.text_layer.get(index) else {
                continue;
            };
            let Some(text) = interpretation.text.get(placed.span.clone()) else {
                continue;
            };
            anywhere.push_str(text);
            if marks
                .clip
                .is_none_or(|clip| centre_inside(&placed.quad, clip))
            {
                inside.push_str(text);
            }
        }
    }
    (inside, anywhere)
}

/// Whether a glyph's quadrilateral has its centre inside `clip`, with a hundredth of a unit of
/// slack for the rounding of the two transforms that placed them.
fn centre_inside(quad: &[f32; 8], clip: [f32; 4]) -> bool {
    const SLACK: f32 = 0.01;
    let x = (quad[0] + quad[2] + quad[4] + quad[6]) / 4.0;
    let y = (quad[1] + quad[3] + quad[5] + quad[7]) / 4.0;
    x >= clip[0] - SLACK && x <= clip[2] + SLACK && y >= clip[1] - SLACK && y <= clip[3] + SLACK
}

/// The comparison, with whitespace set aside for [`Verdict`]'s reason.
fn verdict(field: &FormField, expected: &str, printed: &str, placed: &str) -> Verdict {
    let (expected, printed, placed) = (compact(expected), compact(printed), compact(placed));
    if printed.is_empty() {
        return Verdict::Missing;
    }
    // §12.7.5.4's list box draws its options and marks the chosen ones, so its page holds more
    // text than the value, and the value is on it where every chosen option's text is.
    if let Control::Choice(choice) = &field.control
        && !choice.combo
    {
        let every_chosen = choice.selected.iter().all(|index| {
            choice
                .options
                .get(*index)
                .is_some_and(|option| printed.contains(&compact(&option.label)))
        });
        return if every_chosen {
            Verdict::Printed
        } else {
            Verdict::Different
        };
    }
    if printed == expected {
        Verdict::Printed
    } else if placed == expected && expected.contains(&printed) {
        Verdict::Clipped
    } else {
        Verdict::Different
    }
}

/// The characters of `text` that are not whitespace, in order.
fn compact(text: &str) -> String {
    text.chars()
        .filter(|character| !character.is_whitespace())
        .collect()
}
