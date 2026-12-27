//! A [`Request`] and an [`Outcome`] as bytes, for the process boundary RFC 0008 section 6.2 puts
//! the engine behind.
//!
//! `confined-transport` carries a kind byte and a length and knows nothing of what is inside; this
//! is what is inside: a request, an outcome, and a script's question and the person's answer. Every integer is little-endian, every string is a `u32` byte length and that
//! many bytes of UTF-8, every boolean is one byte that is 0 or 1, and every enumeration is a tag
//! byte followed by its fields. Both encodings begin with a version byte, so that a worker and a
//! host built from different trees refuse each other rather than misread each other. Decoding
//! reads a length only against the bytes that remain, so a hostile length asks for nothing.

use std::time::Duration;

use pdf_model::action::{PageTrigger, SubmitFlags, Trigger as AnnotationTrigger};
use pdf_model::aform::Trigger;
use pdf_model::destination::View;
use pdf_model::form::Choice;
use pdf_model::view::{
    Alignment, AnnotationChange, AnnotationReach, AnnotationState, BookmarkState, BorderStyle,
    Colour, ConsoleCommand, Display, DocumentState, DocumentTrigger, Face, FieldState, FieldType,
    FontName, Glyph, InfoEntry, Layer, PageState, Property, Resumed, ScriptEdit, ScriptSite, Sound,
    TextFlag, ViewChange, WidgetState, WindowView, ZoomType,
};
use pdf_model::viewer_preferences::PageLayout;

use crate::numbers::{is_line_width, is_text_size, is_zoom_percent};
use crate::{
    Answer, Button, Buttons, Ending, Event, Exceeded, Icon, Outcome, Question, Refusal,
    RefusalKind, Request,
};

/// The first byte of every encoding this module writes.
///
/// Moved whenever what crosses changes shape: 4 carries a commit's key, a full field's two
/// changes, the unsaved mark, the document's information dictionary and groups, a push-button's
/// captions, a layer's switch, the depth budget, a run's notes, and a question and its answer
/// (ADRs 1626, 1627); 5 a script's page turn (ADR 1640); 6 a field's widgets each with its own
/// state, and a property set on one of them (ADR 1664); 7 the widget a focus request names (ADR
/// 1688), and the on state of a toggling widget (ADR 1689); 8 a timer's site, a timer set and
/// cleared, and a sound asked for (ADR 1702), and the document's annotations and a script's change
/// to one (ADR 1700); 9 what an annotation's Table 167 flags let it reach — paper, a screen, a
/// pointer — beside its two bits (ADR 1721); 10 every page's label, boundaries and rotation, a
/// named destination asked for and the calculations switched (ADR 1724), and a field's `/Opt`, its
/// selected items and a choice by index (ADR 1725); 11 the window's view with every request, and a
/// script's change to it (ADR 1736), and a field's `/Opt` as a script rewrote it (ADR 1737); 12 a
/// named destination's page and view as one change to the window's view (ADR 1751); 13 the keys
/// held at the event, the field's rich value, a widget's line width and its `/DA` font and size, a
/// group's intent, the pages' words, and a request to the host's console (ADR 1762); 14 the
/// outline, the item an outline item's script runs at, and an item executed (ADR 1934); 15 a step
/// along the window's history of views (ADR 2805); 16 a URL a script asks to have opened and a
/// submit-form action it states (ADR 7253); 17 the name of every field there is, where some may
/// have gone (ADR 10229).
pub const VERSION: u8 = 17;

/// The console's three requests, in the order their tag counts them (ADR 1762).
const CONSOLE_COMMANDS: [ConsoleCommand; 3] = [
    ConsoleCommand::Show,
    ConsoleCommand::Hide,
    ConsoleCommand::Clear,
];

/// Table 29's six page layouts, in the order their tag counts them.
const LAYOUTS: [PageLayout; 6] = [
    PageLayout::SinglePage,
    PageLayout::OneColumn,
    PageLayout::TwoColumnLeft,
    PageLayout::TwoColumnRight,
    PageLayout::TwoPageLeft,
    PageLayout::TwoPageRight,
];

/// Most fields one request may tell a realm of, and most edits one outcome may carry.
///
/// A count is read before the items it counts, and every item is at least one byte, so a hostile
/// count is already bounded by the bytes that remain; this bounds what an honest encoder of a
/// pathological form would allocate, at four times the largest form the census population holds.
const MAX_ITEMS: u32 = 1 << 16;

/// The most memory the lists of one message take where they are read, each item counted at its size
/// there: lists stand inside lists, so [`MAX_ITEMS`] alone bounds no message.
///
/// The gibibyte the confined viewer's own wire allows a message (ADR 10444), whose worker writes a
/// request that its host reads. A script's worker has less than a tenth of it to run in.
const MOST_LISTED: usize = 1 << 30;

/// Why bytes are not an encoding this module wrote.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WireError {
    /// The bytes end inside a field.
    #[error("the message ends inside a field")]
    Truncated,
    /// The version byte is not [`VERSION`].
    #[error("the message is version {0}, and this reads version {VERSION}")]
    Version(u8),
    /// A tag, a boolean or a number a script stated has a value no encoding uses.
    #[error("the message's {0} has a value no encoding uses")]
    Invalid(&'static str),
    /// A string is not UTF-8; the cause says where its bytes stop being UTF-8.
    #[error("a string in the message is not UTF-8: {0}")]
    Utf8(std::str::Utf8Error),
    /// Bytes remain after the message.
    #[error("{0} bytes follow the message")]
    Trailing(usize),
}

/// Encodes a request.
#[must_use]
pub fn encode_request(request: &Request) -> Vec<u8> {
    let mut out = vec![VERSION];
    put_site(&mut out, request.site);
    put_str(&mut out, &request.field);
    put_str(&mut out, &request.label);
    put_str(&mut out, &request.script);
    put_str(&mut out, &request.event.value);
    put_str(&mut out, &request.event.change);
    put_u32(&mut out, request.event.selection_start);
    put_u32(&mut out, request.event.selection_end);
    put_bool(&mut out, request.event.will_commit);
    put_u8(&mut out, request.event.commit_key);
    put_bool(&mut out, request.event.field_full);
    put_str(&mut out, &request.event.change_ex);
    put_str(&mut out, &request.event.source);
    put_bool(&mut out, request.event.shift);
    put_bool(&mut out, request.event.modifier);
    put_bool(&mut out, request.event.key_down);
    put_str(&mut out, &request.event.rich_value);
    put_len(&mut out, request.fields.len());
    for field in &request.fields {
        put_field(&mut out, field);
    }
    put_u32(&mut out, request.page);
    put_u32(&mut out, request.pages);
    put_bool(&mut out, request.dirty);
    match &request.document {
        None => put_u8(&mut out, 0),
        Some(document) => {
            put_u8(&mut out, 1);
            put_document(&mut out, document);
        }
    }
    put_view(&mut out, &request.view);
    put_u64(&mut out, request.moment);
    out.extend_from_slice(&request.utc_offset_seconds.to_le_bytes());
    out
}

/// Decodes a request.
///
/// # Errors
///
/// [`WireError`] for bytes that are not exactly one request of this version.
pub fn decode_request(bytes: &[u8]) -> Result<Request, WireError> {
    let mut reader = Reader::new(bytes)?;
    let site = reader.site()?;
    let field = reader.string()?;
    let label = reader.string()?;
    let script = reader.string()?;
    let event = Event {
        value: reader.string()?,
        change: reader.string()?,
        selection_start: reader.u32()?,
        selection_end: reader.u32()?,
        will_commit: reader.boolean()?,
        commit_key: match reader.u8()? {
            key @ 0..=3 => key,
            _ => return Err(WireError::Invalid("commit key")),
        },
        field_full: reader.boolean()?,
        change_ex: reader.string()?,
        source: reader.string()?,
        shift: reader.boolean()?,
        modifier: reader.boolean()?,
        key_down: reader.boolean()?,
        rich_value: reader.string()?,
    };
    let mut fields = Vec::new();
    let count = reader.count(&fields)?;
    for _ in 0..count {
        fields.push(reader.field()?);
    }
    let request = Request {
        site,
        field,
        label,
        script,
        event,
        fields,
        page: reader.u32()?,
        pages: reader.u32()?,
        dirty: reader.boolean()?,
        document: match reader.u8()? {
            0 => None,
            1 => Some(reader.document()?),
            _ => return Err(WireError::Invalid("document")),
        },
        view: reader.view()?,
        moment: reader.u64()?,
        utc_offset_seconds: i32::from_le_bytes(reader.array()?),
    };
    reader.finish()?;
    Ok(request)
}

/// Encodes an outcome.
#[must_use]
pub fn encode_outcome(outcome: &Outcome) -> Vec<u8> {
    let mut out = vec![VERSION];
    put_outcome(&mut out, outcome);
    out
}

/// A run that waited on a person and has since finished, as bytes: its site, its field, and its
/// result as the outcome [`Outcome::finished_as`] makes of it (ADR 5397).
#[must_use]
pub fn encode_resumed(resumed: &Resumed) -> Vec<u8> {
    let mut out = vec![VERSION];
    put_site(&mut out, resumed.site);
    put_str(&mut out, &resumed.field);
    put_outcome(&mut out, &Outcome::finished_as(&resumed.result));
    out
}

/// Decodes what [`encode_resumed`] wrote.
///
/// # Errors
///
/// [`WireError`] for bytes that are not exactly one finished run of this version.
pub fn decode_resumed(bytes: &[u8]) -> Result<Resumed, WireError> {
    let mut reader = Reader::new(bytes)?;
    let site = reader.site()?;
    let field = reader.string()?;
    let result = reader.outcome()?.result();
    reader.finish()?;
    Ok(Resumed {
        site,
        field,
        result,
    })
}

/// An outcome's fields, after the version byte.
fn put_outcome(out: &mut Vec<u8>, outcome: &Outcome) {
    put_bool(out, outcome.rc);
    put_optional(out, outcome.value.as_deref());
    put_optional(out, outcome.change.as_deref());
    put_len(out, outcome.edits.len());
    for edit in &outcome.edits {
        put_edit(out, edit);
    }
    match &outcome.ending {
        Ending::Finished => put_u8(out, 0),
        Ending::Exceeded(exceeded) => {
            put_u8(out, 1);
            put_exceeded(out, *exceeded);
        }
        Ending::Threw(text) => {
            put_u8(out, 2);
            put_str(out, text);
        }
        Ending::Unparsed(text) => {
            put_u8(out, 3);
            put_str(out, text);
        }
        Ending::Declined(text) => {
            put_u8(out, 4);
            put_str(out, text);
        }
    }
    put_len(out, outcome.refusals.len());
    for refusal in &outcome.refusals {
        put_str(out, &refusal.member);
        match &refusal.kind {
            RefusalKind::Excluded(reason) => {
                put_u8(out, 0);
                put_str(out, reason);
            }
            RefusalKind::NotBridged => put_u8(out, 1),
            RefusalKind::Unreachable(why) => {
                put_u8(out, 2);
                put_str(out, why);
            }
            RefusalKind::Library(why) => {
                put_u8(out, 3);
                put_str(out, why);
            }
        }
    }
    put_len(out, outcome.log.len());
    for line in &outcome.log {
        put_str(out, line);
    }
    put_len(out, outcome.notes.len());
    for note in &outcome.notes {
        put_str(out, note);
    }
}

/// Encodes a question.
#[must_use]
pub fn encode_question(question: &Question) -> Vec<u8> {
    let mut out = vec![VERSION];
    match question {
        Question::Alert {
            message,
            icon,
            buttons,
            title,
        } => {
            put_u8(&mut out, 0);
            put_str(&mut out, message);
            put_u8(&mut out, tag_of(&Icon::ALL, icon));
            put_u8(&mut out, tag_of(&Buttons::ALL, buttons));
            put_optional(&mut out, title.as_deref());
        }
        Question::Response {
            question,
            title,
            default,
            label,
            password,
        } => {
            put_u8(&mut out, 1);
            put_str(&mut out, question);
            put_optional(&mut out, title.as_deref());
            put_str(&mut out, default);
            put_optional(&mut out, label.as_deref());
            put_bool(&mut out, *password);
        }
    }
    out
}

/// Decodes a question.
///
/// # Errors
///
/// [`WireError`] for bytes that are not exactly one question of this version.
pub fn decode_question(bytes: &[u8]) -> Result<Question, WireError> {
    let mut reader = Reader::new(bytes)?;
    let question = match reader.u8()? {
        0 => Question::Alert {
            message: reader.string()?,
            icon: reader.tagged(&Icon::ALL, "icon")?,
            buttons: reader.tagged(&Buttons::ALL, "buttons")?,
            title: reader.optional()?,
        },
        1 => Question::Response {
            question: reader.string()?,
            title: reader.optional()?,
            default: reader.string()?,
            label: reader.optional()?,
            password: reader.boolean()?,
        },
        _ => return Err(WireError::Invalid("question")),
    };
    reader.finish()?;
    Ok(question)
}

/// Encodes an answer.
#[must_use]
pub fn encode_answer(answer: &Answer) -> Vec<u8> {
    let mut out = vec![VERSION];
    match answer {
        Answer::Pressed(button) => {
            put_u8(&mut out, 0);
            put_u8(&mut out, tag_of(&Button::ALL, button));
        }
        Answer::Typed(text) => {
            put_u8(&mut out, 1);
            put_optional(&mut out, text.as_deref());
        }
        Answer::Unanswerable => put_u8(&mut out, 2),
    }
    out
}

/// Decodes an answer.
///
/// # Errors
///
/// [`WireError`] for bytes that are not exactly one answer of this version.
pub fn decode_answer(bytes: &[u8]) -> Result<Answer, WireError> {
    let mut reader = Reader::new(bytes)?;
    let answer = match reader.u8()? {
        0 => Answer::Pressed(reader.tagged(&Button::ALL, "button")?),
        1 => Answer::Typed(reader.optional()?),
        2 => Answer::Unanswerable,
        _ => return Err(WireError::Invalid("answer")),
    };
    reader.finish()?;
    Ok(answer)
}

/// Decodes an outcome.
///
/// # Errors
///
/// [`WireError`] for bytes that are not exactly one outcome of this version.
pub fn decode_outcome(bytes: &[u8]) -> Result<Outcome, WireError> {
    let mut reader = Reader::new(bytes)?;
    let outcome = reader.outcome()?;
    reader.finish()?;
    Ok(outcome)
}

/// Table 199's four triggers, in tag order.
const FIELD_TRIGGERS: [Trigger; 4] = [
    Trigger::Keystroke,
    Trigger::Format,
    Trigger::Validate,
    Trigger::Calculate,
];

/// Table 197's ten events, in tag order.
const ANNOTATION_TRIGGERS: [AnnotationTrigger; 10] = [
    AnnotationTrigger::Enter,
    AnnotationTrigger::Exit,
    AnnotationTrigger::Down,
    AnnotationTrigger::Up,
    AnnotationTrigger::Focus,
    AnnotationTrigger::Blur,
    AnnotationTrigger::PageOpen,
    AnnotationTrigger::PageClose,
    AnnotationTrigger::PageVisible,
    AnnotationTrigger::PageInvisible,
];

/// Table 200's five events, in tag order.
const DOCUMENT_TRIGGERS: [DocumentTrigger; 5] = DocumentTrigger::ALL;

/// Table 231's text field flags, in tag order.
const TEXT_FLAGS: [TextFlag; 4] = TextFlag::ALL;

/// A push-button's captions, in tag order.
const FACES: [Face; 3] = Face::ALL;

/// The field types, in tag order.
const FIELD_TYPES: [FieldType; 7] = [
    FieldType::Text,
    FieldType::PushButton,
    FieldType::CheckBox,
    FieldType::RadioButton,
    FieldType::ComboBox,
    FieldType::ListBox,
    FieldType::Signature,
];

/// The display constants, in tag order.
const DISPLAYS: [Display; 4] = [
    Display::Visible,
    Display::Hidden,
    Display::NoPrint,
    Display::NoView,
];

/// The border styles, in tag order.
const BORDER_STYLES: [BorderStyle; 5] = [
    BorderStyle::Solid,
    BorderStyle::Dashed,
    BorderStyle::Beveled,
    BorderStyle::Inset,
    BorderStyle::Underline,
];

/// The alignments, in tag order.
const ALIGNMENTS: [Alignment; 3] = [Alignment::Left, Alignment::Center, Alignment::Right];

/// Where `item` is in `list`, as a tag byte.
fn tag_of<T: PartialEq>(list: &[T], item: &T) -> u8 {
    list.iter()
        .position(|held| held == item)
        .and_then(|index| u8::try_from(index).ok())
        .unwrap_or(u8::MAX)
}

/// Writes where a script runs.
fn put_site(out: &mut Vec<u8>, site: ScriptSite) {
    match site {
        ScriptSite::Field(trigger) => {
            put_u8(out, 0);
            put_u8(out, tag_of(&FIELD_TRIGGERS, &trigger));
        }
        ScriptSite::Annotation(trigger) => {
            put_u8(out, 1);
            put_u8(out, tag_of(&ANNOTATION_TRIGGERS, &trigger));
        }
        ScriptSite::Page(trigger) => {
            put_u8(out, 2);
            put_bool(out, trigger == PageTrigger::Close);
        }
        ScriptSite::OpenAction => put_u8(out, 3),
        ScriptSite::Library => put_u8(out, 4),
        ScriptSite::Document(trigger) => {
            put_u8(out, 5);
            put_u8(out, tag_of(&DOCUMENT_TRIGGERS, &trigger));
        }
        ScriptSite::Timer => put_u8(out, 6),
        ScriptSite::Outline { number, generation } => {
            put_u8(out, 7);
            put_u32(out, number);
            out.extend_from_slice(&generation.to_le_bytes());
        }
    }
}

/// Writes one field's state.
fn put_field(out: &mut Vec<u8>, field: &FieldState) {
    put_str(out, &field.name);
    put_u8(out, tag_of(&FIELD_TYPES, &field.kind));
    put_str(out, &field.value);
    put_u32(out, field.flags);
    for number in [field.char_limit, field.page] {
        put_optional_u32(out, number);
    }
    put_len(out, field.widgets.len());
    for widget in &field.widgets {
        put_widget(out, widget);
    }
    put_options(out, &field.options);
    put_len(out, field.selected.len());
    for index in &field.selected {
        put_u32(out, *index);
    }
}

/// Writes one widget's state.
fn put_widget(out: &mut Vec<u8>, widget: &WidgetState) {
    put_u8(out, tag_of(&DISPLAYS, &widget.display));
    for colour in [widget.text_color, widget.fill_color, widget.stroke_color] {
        match colour {
            None => put_u8(out, 0),
            Some(colour) => {
                put_u8(out, 1);
                put_colour(out, colour);
            }
        }
    }
    put_u8(out, tag_of(&BORDER_STYLES, &widget.border_style));
    put_u8(out, tag_of(&ALIGNMENTS, &widget.alignment));
    put_f64(out, widget.line_width);
    match widget.text_size {
        None => put_u8(out, 0),
        Some(size) => {
            put_u8(out, 1);
            put_f64(out, size);
        }
    }
    put_str(out, &widget.text_font);
    for coordinate in widget.rect {
        put_f64(out, coordinate);
    }
    for caption in &widget.captions {
        put_str(out, caption);
    }
    put_optional(out, widget.on_state.as_deref());
}

/// Writes a number that may be absent: 0, or 1 and the number.
fn put_optional_u32(out: &mut Vec<u8>, number: Option<u32>) {
    match number {
        None => put_u8(out, 0),
        Some(number) => {
            put_u8(out, 1);
            put_u32(out, number);
        }
    }
}

/// Writes the document as a whole: its information dictionary's entries, its groups, its
/// annotations, its pages, and its outline where it was read.
fn put_document(out: &mut Vec<u8>, document: &DocumentState) {
    put_len(out, document.info.len());
    for entry in &document.info {
        put_str(out, &entry.key);
        put_str(out, &entry.text);
        match entry.moment {
            None => put_u8(out, 0),
            Some(moment) => {
                put_u8(out, 1);
                out.extend_from_slice(&moment.to_le_bytes());
            }
        }
    }
    put_len(out, document.layers.len());
    for layer in &document.layers {
        put_u32(out, layer.number);
        out.extend_from_slice(&layer.generation.to_le_bytes());
        put_str(out, &layer.name);
        put_bool(out, layer.on);
        put_bool(out, layer.initially_on);
        put_bool(out, layer.locked);
        put_len(out, layer.intent.len());
        for intent in &layer.intent {
            put_str(out, intent);
        }
    }
    put_len(out, document.annotations.len());
    for annotation in &document.annotations {
        put_annotation(out, annotation);
    }
    put_len(out, document.pages.len());
    for page in &document.pages {
        put_optional(out, page.label.as_deref());
        for corner in page.boxes.iter().flatten() {
            put_f64(out, *corner);
        }
        out.extend_from_slice(&page.rotate.to_le_bytes());
        match &page.words {
            None => put_u8(out, 0),
            Some(words) => {
                put_u8(out, 1);
                put_len(out, words.len());
                for word in words {
                    put_str(out, word);
                }
            }
        }
    }
    match &document.outline {
        None => put_u8(out, 0),
        Some(items) => {
            put_u8(out, 1);
            put_len(out, items.len());
            for item in items {
                put_bookmark(out, item);
            }
        }
    }
    match &document.fields {
        None => put_u8(out, 0),
        Some(names) => {
            put_u8(out, 1);
            put_len(out, names.len());
            for name in names {
                put_str(out, name);
            }
        }
    }
}

/// Writes one outline item as a realm holds it (ADR 1934).
fn put_bookmark(out: &mut Vec<u8>, item: &BookmarkState) {
    put_u32(out, item.number);
    out.extend_from_slice(&item.generation.to_le_bytes());
    put_optional_u32(out, item.parent);
    put_str(out, &item.name);
    put_bool(out, item.open);
    put_u8(out, item.style);
    for component in item.colour {
        put_f64(out, component);
    }
}

/// Writes the window's view: the magnification where a host stated one, the zoom type, the layout
/// (ADR 1736).
fn put_view(out: &mut Vec<u8>, view: &WindowView) {
    match view.zoom {
        None => put_u8(out, 0),
        Some(zoom) => {
            put_u8(out, 1);
            put_f64(out, zoom);
        }
    }
    put_u8(out, tag_of(&ZoomType::ALL, &view.zoom_type));
    put_u8(out, tag_of(&LAYOUTS, &view.layout));
}

/// Writes one change a script asked of the window's view.
fn put_view_change(out: &mut Vec<u8>, change: &ViewChange) {
    match change {
        ViewChange::Zoom(zoom) => {
            put_u8(out, 0);
            put_f64(out, *zoom);
        }
        ViewChange::ZoomType(zoom_type) => {
            put_u8(out, 1);
            put_u8(out, tag_of(&ZoomType::ALL, zoom_type));
        }
        ViewChange::Layout(layout) => {
            put_u8(out, 2);
            put_u8(out, tag_of(&LAYOUTS, layout));
        }
        ViewChange::Scroll { page, x, y } => {
            put_u8(out, 3);
            put_u32(out, *page);
            put_f64(out, *x);
            put_f64(out, *y);
        }
        ViewChange::Destination { page, view } => {
            put_u8(out, 4);
            put_u32(out, *page);
            put_destination_view(out, view);
        }
        ViewChange::History(steps) => {
            put_u8(out, 5);
            put_i32(out, *steps);
        }
    }
}

/// Writes Table 149's view of a destination: a tag in the table's order, then its numbers, each
/// absent one — the table's null, "the current value … retained unchanged" — a 0 byte.
fn put_destination_view(out: &mut Vec<u8>, view: &View) {
    match *view {
        View::Xyz { left, top, zoom } => {
            put_u8(out, 0);
            for number in [left, top, zoom] {
                put_optional_f32(out, number);
            }
        }
        View::Fit => put_u8(out, 1),
        View::FitH { top } => {
            put_u8(out, 2);
            put_optional_f32(out, top);
        }
        View::FitV { left } => {
            put_u8(out, 3);
            put_optional_f32(out, left);
        }
        View::FitR { rect } => {
            put_u8(out, 4);
            for number in rect {
                put_f32(out, number);
            }
        }
        View::FitB => put_u8(out, 5),
        View::FitBH { top } => {
            put_u8(out, 6);
            put_optional_f32(out, top);
        }
        View::FitBV { left } => {
            put_u8(out, 7);
            put_optional_f32(out, left);
        }
    }
}

/// Writes one annotation as a realm holds it (ADR 1700).
fn put_annotation(out: &mut Vec<u8>, annotation: &AnnotationState) {
    put_u32(out, annotation.number);
    out.extend_from_slice(&annotation.generation.to_le_bytes());
    put_u32(out, annotation.page);
    put_str(out, &annotation.kind);
    for corner in annotation.rect {
        put_f64(out, corner);
    }
    put_optional(out, annotation.name.as_deref());
    put_str(out, &annotation.contents);
    put_optional(out, annotation.author.as_deref());
    match annotation.modified {
        None => put_u8(out, 0),
        Some(moment) => {
            put_u8(out, 1);
            out.extend_from_slice(&moment.to_le_bytes());
        }
    }
    put_bool(out, annotation.hidden);
    put_bool(out, annotation.read_only);
    put_bool(out, annotation.reach.printed);
    put_bool(out, annotation.reach.viewed);
    put_bool(out, annotation.reach.interactive);
    match annotation.popup_open {
        None => put_u8(out, 0),
        Some(false) => put_u8(out, 1),
        Some(true) => put_u8(out, 2),
    }
}

/// Writes a colour: a tag, then its components.
fn put_colour(out: &mut Vec<u8>, colour: Colour) {
    let components: &[f64] = match &colour {
        Colour::Transparent => &[],
        Colour::Gray(gray) => std::slice::from_ref(gray),
        Colour::Rgb(rgb) => rgb,
        Colour::Cmyk(cmyk) => cmyk,
    };
    put_u8(out, u8::try_from(components.len()).unwrap_or(u8::MAX));
    for component in components {
        put_f64(out, *component);
    }
}

/// Writes one edit.
fn put_edit(out: &mut Vec<u8>, edit: &ScriptEdit) {
    match edit {
        ScriptEdit::Value { field, value } => {
            put_u8(out, 0);
            put_str(out, field);
            put_str(out, value);
        }
        ScriptEdit::Property {
            field,
            widget,
            property,
        } => {
            put_u8(out, 1);
            put_str(out, field);
            put_optional_u32(out, *widget);
            put_property(out, property);
        }
        ScriptEdit::Reset { fields } => {
            put_u8(out, 2);
            put_len(out, fields.len());
            for field in fields {
                put_str(out, field);
            }
        }
        ScriptEdit::Calculate => put_u8(out, 3),
        ScriptEdit::Focus { field, widget } => {
            put_u8(out, 4);
            put_str(out, field);
            put_optional_u32(out, *widget);
        }
        ScriptEdit::Layer {
            number,
            generation,
            on,
        } => {
            put_u8(out, 5);
            put_u32(out, *number);
            out.extend_from_slice(&generation.to_le_bytes());
            put_bool(out, *on);
        }
        ScriptEdit::GoTo { page } => {
            put_u8(out, 6);
            put_u32(out, *page);
        }
        ScriptEdit::Timer { .. } | ScriptEdit::ClearTimer { .. } | ScriptEdit::Beep { .. } => {
            put_host_edit(out, edit);
        }
        ScriptEdit::Annotation {
            number,
            generation,
            change,
        } => {
            put_u8(out, 10);
            put_u32(out, *number);
            out.extend_from_slice(&generation.to_le_bytes());
            put_annotation_change(out, change);
        }
        ScriptEdit::Choose { field, indices } => {
            put_u8(out, 11);
            put_str(out, field);
            put_len(out, indices.len());
            for index in indices {
                put_u32(out, *index);
            }
        }
        ScriptEdit::Destination { name } => {
            put_u8(out, 12);
            put_str(out, name);
        }
        ScriptEdit::Calculation { on } => {
            put_u8(out, 13);
            put_bool(out, *on);
        }
        ScriptEdit::View { change } => {
            put_u8(out, 14);
            put_view_change(out, change);
        }
        ScriptEdit::Console(command) => {
            put_u8(out, 15);
            put_u8(out, tag_of(&CONSOLE_COMMANDS, command));
        }
        ScriptEdit::Bookmark { number, generation } => {
            put_u8(out, 16);
            put_u32(out, *number);
            out.extend_from_slice(&generation.to_le_bytes());
        }
        ScriptEdit::Launch { url } => {
            put_u8(out, 17);
            put_str(out, url);
        }
        ScriptEdit::Submit { .. } => put_submit(out, edit),
    }
}

/// Writes a script's submit-form action (ADR 7253): Table 239's `/F`, `/Fields` by name where the
/// script gave a list, `/Flags` and `/CharSet`.
fn put_submit(out: &mut Vec<u8>, edit: &ScriptEdit) {
    let ScriptEdit::Submit {
        url,
        fields,
        flags,
        charset,
    } = edit
    else {
        return;
    };
    put_u8(out, 18);
    put_str(out, url);
    match fields {
        None => put_bool(out, false),
        Some(fields) => {
            put_bool(out, true);
            put_len(out, fields.len());
            for field in fields {
                put_str(out, field);
            }
        }
    }
    put_u32(out, flags.0);
    put_optional(out, charset.as_deref());
}

/// Writes one of the three edits a host's clock or speaker carries out: a timer set, a timer
/// cleared, a sound asked for (ADR 1702).
fn put_host_edit(out: &mut Vec<u8>, edit: &ScriptEdit) {
    match edit {
        ScriptEdit::Timer {
            id,
            script,
            period,
            repeat,
        } => {
            put_u8(out, 7);
            put_u32(out, *id);
            put_str(out, script);
            put_u32(out, *period);
            put_bool(out, *repeat);
        }
        ScriptEdit::ClearTimer { id } => {
            put_u8(out, 8);
            put_u32(out, *id);
        }
        ScriptEdit::Beep { sound } => {
            put_u8(out, 9);
            put_u8(out, tag_of(&Sound::ALL, sound));
        }
        // Every other edit is `put_edit`'s, which hands only these three here.
        _ => {}
    }
}

/// Writes one property a script set: a tag, then its value.
fn put_property(out: &mut Vec<u8>, property: &Property) {
    match property {
        Property::Display(display) => {
            put_u8(out, 0);
            put_u8(out, tag_of(&DISPLAYS, display));
        }
        Property::ReadOnly(flag) => {
            put_u8(out, 1);
            put_bool(out, *flag);
        }
        Property::Required(flag) => {
            put_u8(out, 2);
            put_bool(out, *flag);
        }
        Property::TextColor(colour) => {
            put_u8(out, 3);
            put_colour(out, *colour);
        }
        Property::FillColor(colour) => {
            put_u8(out, 4);
            put_colour(out, *colour);
        }
        Property::StrokeColor(colour) => {
            put_u8(out, 5);
            put_colour(out, *colour);
        }
        Property::BorderStyle(style) => {
            put_u8(out, 6);
            put_u8(out, tag_of(&BORDER_STYLES, style));
        }
        Property::Alignment(alignment) => {
            put_u8(out, 7);
            put_u8(out, tag_of(&ALIGNMENTS, alignment));
        }
        Property::CharLimit(limit) => {
            put_u8(out, 8);
            put_u32(out, *limit);
        }
        Property::TextFlag(flag, on) => {
            put_u8(out, 9);
            put_u8(out, tag_of(&TEXT_FLAGS, flag));
            put_bool(out, *on);
        }
        Property::Caption(face, caption) => {
            put_u8(out, 10);
            put_u8(out, tag_of(&FACES, face));
            put_str(out, caption);
        }
        Property::Style(glyph) => {
            put_u8(out, 11);
            put_u8(out, tag_of(&Glyph::ALL, glyph));
        }
        Property::Options(options) => {
            put_u8(out, 12);
            put_options(out, options);
        }
        Property::LineWidth(width) => {
            put_u8(out, 13);
            put_f64(out, *width);
        }
        Property::TextSize(size) => {
            put_u8(out, 14);
            put_f64(out, *size);
        }
        Property::TextFont(font) => {
            put_u8(out, 15);
            put_str(out, &font.base);
            put_str(out, &font.resource);
        }
    }
}

/// Writes Table 234's `/Opt` entries: a count, then each export value where one is stated and
/// the text a person sees.
fn put_options(out: &mut Vec<u8>, options: &[Choice]) {
    put_len(out, options.len());
    for option in options {
        put_optional(out, option.export.as_deref());
        put_str(out, &option.label);
    }
}

/// Writes what a script set on an annotation: a tag, then the value (ADR 1700).
fn put_annotation_change(out: &mut Vec<u8>, change: &AnnotationChange) {
    match change {
        AnnotationChange::Hidden(hidden) => {
            put_u8(out, 0);
            put_bool(out, *hidden);
        }
        AnnotationChange::PopupOpen(open) => {
            put_u8(out, 1);
            put_bool(out, *open);
        }
        AnnotationChange::Contents(text) => {
            put_u8(out, 2);
            put_str(out, text);
        }
    }
}

/// Writes which budget was exceeded.
fn put_exceeded(out: &mut Vec<u8>, exceeded: Exceeded) {
    match exceeded {
        Exceeded::Wall(limit) => {
            put_u8(out, 0);
            put_u64(out, u64::try_from(limit.as_micros()).unwrap_or(u64::MAX));
        }
        Exceeded::Steps(limit) => {
            put_u8(out, 1);
            put_u64(out, limit);
        }
        Exceeded::LoopIterations(limit) => {
            put_u8(out, 2);
            put_u64(out, limit);
        }
        Exceeded::Recursion(limit) => {
            put_u8(out, 3);
            put_u32(out, limit);
        }
        Exceeded::Stack(limit) => {
            put_u8(out, 4);
            put_u32(out, limit);
        }
        Exceeded::Nesting(limit) => {
            put_u8(out, 7);
            put_u32(out, limit);
        }
        Exceeded::Depth { estimated, ceiling } => {
            put_u8(out, 8);
            put_u64(out, estimated);
            put_u64(out, ceiling);
        }
        Exceeded::Elements { asked, ceiling } => {
            put_u8(out, 5);
            put_u64(out, asked);
            put_u64(out, ceiling);
        }
        Exceeded::StringUnits { asked, ceiling } => {
            put_u8(out, 6);
            put_u64(out, asked);
            put_u64(out, ceiling);
        }
        Exceeded::Edits(limit) => {
            put_u8(out, 9);
            put_u32(out, limit);
        }
        Exceeded::EditBytes(limit) => {
            put_u8(out, 10);
            put_u64(out, limit);
        }
    }
}

/// Writes one byte.
fn put_u8(out: &mut Vec<u8>, value: u8) {
    out.push(value);
}

/// Writes an `i32`.
fn put_i32(out: &mut Vec<u8>, value: i32) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// Writes a `u32`.
fn put_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// Writes a `u64`.
fn put_u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// Writes an `f64`.
fn put_f64(out: &mut Vec<u8>, value: f64) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// Writes an `f32`.
fn put_f32(out: &mut Vec<u8>, value: f32) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// Writes an `f32` that may be absent: 0, or 1 and the number.
fn put_optional_f32(out: &mut Vec<u8>, value: Option<f32>) {
    match value {
        None => put_u8(out, 0),
        Some(number) => {
            put_u8(out, 1);
            put_f32(out, number);
        }
    }
}

/// Writes a boolean.
fn put_bool(out: &mut Vec<u8>, value: bool) {
    out.push(u8::from(value));
}

/// Writes a count, which no message this crate builds takes past `u32`.
fn put_len(out: &mut Vec<u8>, length: usize) {
    put_u32(out, u32::try_from(length).unwrap_or(u32::MAX));
}

/// Writes a string. A string longer than `u32` bytes is not one a run produces — a script's
/// strings are bounded by [`crate::Budget::string_units`] — and is cut at the last character
/// boundary that fits rather than written with a length that lies.
fn put_str(out: &mut Vec<u8>, text: &str) {
    let mut end = text.len().min(u32::MAX as usize);
    while !text.is_char_boundary(end) {
        end = end.saturating_sub(1);
    }
    let kept = text.get(..end).unwrap_or_default();
    put_len(out, kept.len());
    out.extend_from_slice(kept.as_bytes());
}

/// Writes a string that may be absent.
fn put_optional(out: &mut Vec<u8>, text: Option<&str>) {
    match text {
        None => put_u8(out, 0),
        Some(text) => {
            put_u8(out, 1);
            put_str(out, text);
        }
    }
}

/// Reads an encoding from the front.
struct Reader<'a> {
    /// What has not been read.
    rest: &'a [u8],
    /// How many bytes the lists read so far take in this process's memory.
    listed: usize,
}

impl<'a> Reader<'a> {
    /// A reader past the version byte, which it checks.
    fn new(bytes: &'a [u8]) -> Result<Self, WireError> {
        let mut reader = Self {
            rest: bytes,
            listed: 0,
        };
        match reader.u8()? {
            VERSION => Ok(reader),
            other => Err(WireError::Version(other)),
        }
    }

    /// The next `count` bytes.
    fn take(&mut self, count: usize) -> Result<&'a [u8], WireError> {
        if self.rest.len() < count {
            return Err(WireError::Truncated);
        }
        let (taken, rest) = self.rest.split_at(count);
        self.rest = rest;
        Ok(taken)
    }

    /// The next `N` bytes, as an array.
    fn array<const N: usize>(&mut self) -> Result<[u8; N], WireError> {
        let mut array = [0_u8; N];
        array.copy_from_slice(self.take(N)?);
        Ok(array)
    }

    /// One byte.
    fn u8(&mut self) -> Result<u8, WireError> {
        Ok(self.array::<1>()?[0])
    }

    /// An `i32`.
    fn i32(&mut self) -> Result<i32, WireError> {
        Ok(i32::from_le_bytes(self.array()?))
    }

    /// A `u32`.
    fn u32(&mut self) -> Result<u32, WireError> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    /// A `u64`.
    fn u64(&mut self) -> Result<u64, WireError> {
        Ok(u64::from_le_bytes(self.array()?))
    }

    /// An `f64`.
    fn f64(&mut self) -> Result<f64, WireError> {
        Ok(f64::from_le_bytes(self.array()?))
    }

    /// An `f64` that `admitted` admits: a number a script stated, asked here what the realm asked
    /// of it, because the realm's own answer is the worker's word (`crate::numbers`).
    fn stated(
        &mut self,
        admitted: impl Fn(f64) -> bool,
        what: &'static str,
    ) -> Result<f64, WireError> {
        let value = self.f64()?;
        admitted(value)
            .then_some(value)
            .ok_or(WireError::Invalid(what))
    }

    /// An `f32`.
    fn f32(&mut self) -> Result<f32, WireError> {
        Ok(f32::from_le_bytes(self.array()?))
    }

    /// An `f32` of a destination's view, which Table 149 makes a coordinate or a magnification and
    /// so a number: `pdf_model::destination` keeps none a document states that is not finite.
    fn view_number(&mut self) -> Result<f32, WireError> {
        let value = self.f32()?;
        value
            .is_finite()
            .then_some(value)
            .ok_or(WireError::Invalid("destination view's number"))
    }

    /// A count of the items to come `into` a list, no more than [`MAX_ITEMS`], and no more over the
    /// whole message than [`MOST_LISTED`] holds.
    fn count<T>(&mut self, _into: &Vec<T>) -> Result<u32, WireError> {
        let count = self.u32()?;
        if count > MAX_ITEMS {
            return Err(WireError::Invalid("count"));
        }
        let items = usize::try_from(count).map_err(|_| WireError::Invalid("count"))?;
        self.listed = self
            .listed
            .saturating_add(items.saturating_mul(size_of::<T>()));
        if self.listed > MOST_LISTED {
            return Err(WireError::Invalid("lists"));
        }
        Ok(count)
    }

    /// An item of `list` named by a tag byte.
    fn tagged<T: Copy>(&mut self, list: &[T], what: &'static str) -> Result<T, WireError> {
        list.get(usize::from(self.u8()?))
            .copied()
            .ok_or(WireError::Invalid(what))
    }

    /// Where a script runs.
    fn site(&mut self) -> Result<ScriptSite, WireError> {
        Ok(match self.u8()? {
            0 => ScriptSite::Field(self.tagged(&FIELD_TRIGGERS, "trigger")?),
            1 => ScriptSite::Annotation(self.tagged(&ANNOTATION_TRIGGERS, "trigger")?),
            2 => ScriptSite::Page(if self.boolean()? {
                PageTrigger::Close
            } else {
                PageTrigger::Open
            }),
            3 => ScriptSite::OpenAction,
            4 => ScriptSite::Library,
            5 => ScriptSite::Document(self.tagged(&DOCUMENT_TRIGGERS, "trigger")?),
            6 => ScriptSite::Timer,
            7 => ScriptSite::Outline {
                number: self.u32()?,
                generation: u16::from_le_bytes(self.array()?),
            },
            _ => return Err(WireError::Invalid("site")),
        })
    }

    /// A number that may be absent.
    fn optional_u32(&mut self) -> Result<Option<u32>, WireError> {
        match self.u8()? {
            0 => Ok(None),
            1 => Ok(Some(self.u32()?)),
            _ => Err(WireError::Invalid("optional number")),
        }
    }

    /// A colour.
    fn colour(&mut self) -> Result<Colour, WireError> {
        let count = self.u8()?;
        let mut components = [0.0_f64; 4];
        for slot in components.iter_mut().take(usize::from(count)) {
            *slot = self.stated(f64::is_finite, "colour")?;
        }
        Ok(match count {
            0 => Colour::Transparent,
            1 => Colour::Gray(components[0]),
            3 => Colour::Rgb([components[0], components[1], components[2]]),
            4 => Colour::Cmyk(components),
            _ => return Err(WireError::Invalid("colour")),
        })
    }

    /// A colour that may be absent.
    fn optional_colour(&mut self) -> Result<Option<Colour>, WireError> {
        match self.u8()? {
            0 => Ok(None),
            1 => Ok(Some(self.colour()?)),
            _ => Err(WireError::Invalid("optional colour")),
        }
    }

    /// One field's state.
    fn field(&mut self) -> Result<FieldState, WireError> {
        let name = self.string()?;
        let kind = self.tagged(&FIELD_TYPES, "field type")?;
        let value = self.string()?;
        let flags = self.u32()?;
        let char_limit = self.optional_u32()?;
        let page = self.optional_u32()?;
        let mut widgets = Vec::new();
        let count = self.count(&widgets)?;
        for _ in 0..count {
            widgets.push(self.widget()?);
        }
        let options = self.options()?;
        let mut selected = Vec::new();
        let count = self.count(&selected)?;
        for _ in 0..count {
            selected.push(self.u32()?);
        }
        Ok(FieldState {
            name,
            kind,
            value,
            flags,
            char_limit,
            page,
            widgets,
            options,
            selected,
        })
    }

    /// One widget's state.
    fn widget(&mut self) -> Result<WidgetState, WireError> {
        Ok(WidgetState {
            display: self.tagged(&DISPLAYS, "display")?,
            text_color: self.optional_colour()?,
            fill_color: self.optional_colour()?,
            stroke_color: self.optional_colour()?,
            border_style: self.tagged(&BORDER_STYLES, "border style")?,
            alignment: self.tagged(&ALIGNMENTS, "alignment")?,
            line_width: self.f64()?,
            text_size: match self.u8()? {
                0 => None,
                1 => Some(self.f64()?),
                _ => return Err(WireError::Invalid("text size")),
            },
            text_font: self.string()?,
            rect: [self.f64()?, self.f64()?, self.f64()?, self.f64()?],
            captions: [self.string()?, self.string()?, self.string()?],
            on_state: self.optional()?,
        })
    }

    /// The document as a whole.
    fn document(&mut self) -> Result<DocumentState, WireError> {
        let mut info = Vec::new();
        let count = self.count(&info)?;
        for _ in 0..count {
            info.push(InfoEntry {
                key: self.string()?,
                text: self.string()?,
                moment: match self.u8()? {
                    0 => None,
                    1 => Some(i64::from_le_bytes(self.array()?)),
                    _ => return Err(WireError::Invalid("moment")),
                },
            });
        }
        let mut layers = Vec::new();
        let count = self.count(&layers)?;
        for _ in 0..count {
            layers.push(Layer {
                number: self.u32()?,
                generation: u16::from_le_bytes(self.array()?),
                name: self.string()?,
                on: self.boolean()?,
                initially_on: self.boolean()?,
                locked: self.boolean()?,
                intent: {
                    let mut intent = Vec::new();
                    let count = self.count(&intent)?;
                    for _ in 0..count {
                        intent.push(self.string()?);
                    }
                    intent
                },
            });
        }
        let mut annotations = Vec::new();
        let count = self.count(&annotations)?;
        for _ in 0..count {
            annotations.push(self.annotation()?);
        }
        let mut pages = Vec::new();
        let count = self.count(&pages)?;
        for _ in 0..count {
            let label = self.optional()?;
            let mut boxes = [[0.0; 4]; 5];
            for corner in boxes.iter_mut().flatten() {
                *corner = self.f64()?;
            }
            let rotate = u16::from_le_bytes(self.array()?);
            let words = match self.u8()? {
                0 => None,
                1 => {
                    let mut words = Vec::new();
                    let count = self.count(&words)?;
                    for _ in 0..count {
                        words.push(self.string()?);
                    }
                    Some(words)
                }
                _ => return Err(WireError::Invalid("words")),
            };
            pages.push(PageState {
                label,
                boxes,
                rotate,
                words,
            });
        }
        let outline = match self.u8()? {
            0 => None,
            1 => {
                let mut items = Vec::new();
                let count = self.count(&items)?;
                for _ in 0..count {
                    items.push(self.bookmark()?);
                }
                Some(items)
            }
            _ => return Err(WireError::Invalid("outline")),
        };
        let fields = match self.u8()? {
            0 => None,
            1 => {
                let mut names = Vec::new();
                let count = self.count(&names)?;
                for _ in 0..count {
                    names.push(self.string()?);
                }
                Some(names)
            }
            _ => return Err(WireError::Invalid("field names")),
        };
        Ok(DocumentState {
            info,
            layers,
            annotations,
            pages,
            outline,
            fields,
        })
    }

    /// One outline item as a realm holds it (ADR 1934).
    fn bookmark(&mut self) -> Result<BookmarkState, WireError> {
        Ok(BookmarkState {
            number: self.u32()?,
            generation: u16::from_le_bytes(self.array()?),
            parent: self.optional_u32()?,
            name: self.string()?,
            open: self.boolean()?,
            style: self.u8()?,
            colour: [self.f64()?, self.f64()?, self.f64()?],
        })
    }

    /// One annotation as a realm holds it.
    fn annotation(&mut self) -> Result<AnnotationState, WireError> {
        Ok(AnnotationState {
            number: self.u32()?,
            generation: u16::from_le_bytes(self.array()?),
            page: self.u32()?,
            kind: self.string()?,
            rect: [self.f64()?, self.f64()?, self.f64()?, self.f64()?],
            name: self.optional()?,
            contents: self.string()?,
            author: self.optional()?,
            modified: match self.u8()? {
                0 => None,
                1 => Some(i64::from_le_bytes(self.array()?)),
                _ => return Err(WireError::Invalid("moment")),
            },
            hidden: self.boolean()?,
            read_only: self.boolean()?,
            reach: AnnotationReach {
                printed: self.boolean()?,
                viewed: self.boolean()?,
                interactive: self.boolean()?,
            },
            popup_open: match self.u8()? {
                0 => None,
                1 => Some(false),
                2 => Some(true),
                _ => return Err(WireError::Invalid("popup state")),
            },
        })
    }

    /// One edit.
    fn edit(&mut self) -> Result<ScriptEdit, WireError> {
        Ok(match self.u8()? {
            0 => ScriptEdit::Value {
                field: self.string()?,
                value: self.string()?,
            },
            1 => ScriptEdit::Property {
                field: self.string()?,
                widget: self.optional_u32()?,
                property: self.property()?,
            },
            2 => {
                let mut fields = Vec::new();
                let count = self.count(&fields)?;
                for _ in 0..count {
                    fields.push(self.string()?);
                }
                ScriptEdit::Reset { fields }
            }
            3 => ScriptEdit::Calculate,
            4 => ScriptEdit::Focus {
                field: self.string()?,
                widget: self.optional_u32()?,
            },
            5 => ScriptEdit::Layer {
                number: self.u32()?,
                generation: u16::from_le_bytes(self.array()?),
                on: self.boolean()?,
            },
            6 => ScriptEdit::GoTo { page: self.u32()? },
            7 => ScriptEdit::Timer {
                id: self.u32()?,
                script: self.string()?,
                period: self.u32()?,
                repeat: self.boolean()?,
            },
            8 => ScriptEdit::ClearTimer { id: self.u32()? },
            9 => ScriptEdit::Beep {
                sound: self.tagged(&Sound::ALL, "sound")?,
            },
            10 => ScriptEdit::Annotation {
                number: self.u32()?,
                generation: u16::from_le_bytes(self.array()?),
                change: match self.u8()? {
                    0 => AnnotationChange::Hidden(self.boolean()?),
                    1 => AnnotationChange::PopupOpen(self.boolean()?),
                    2 => AnnotationChange::Contents(self.string()?),
                    _ => return Err(WireError::Invalid("annotation change")),
                },
            },
            11 => {
                let field = self.string()?;
                let mut indices = Vec::new();
                let count = self.count(&indices)?;
                for _ in 0..count {
                    indices.push(self.u32()?);
                }
                ScriptEdit::Choose { field, indices }
            }
            12 => ScriptEdit::Destination {
                name: self.string()?,
            },
            13 => ScriptEdit::Calculation {
                on: self.boolean()?,
            },
            14 => ScriptEdit::View {
                change: self.view_change()?,
            },
            15 => ScriptEdit::Console(self.tagged(&CONSOLE_COMMANDS, "console command")?),
            16 => ScriptEdit::Bookmark {
                number: self.u32()?,
                generation: u16::from_le_bytes(self.array()?),
            },
            17 => ScriptEdit::Launch {
                url: self.string()?,
            },
            18 => {
                let url = self.string()?;
                let fields = if self.boolean()? {
                    let mut fields = Vec::new();
                    let count = self.count(&fields)?;
                    for _ in 0..count {
                        fields.push(self.string()?);
                    }
                    Some(fields)
                } else {
                    None
                };
                ScriptEdit::Submit {
                    url,
                    fields,
                    flags: SubmitFlags(self.u32()?),
                    charset: self.optional()?,
                }
            }
            _ => return Err(WireError::Invalid("edit")),
        })
    }

    /// One property a script set on a field.
    fn property(&mut self) -> Result<Property, WireError> {
        Ok(match self.u8()? {
            0 => Property::Display(self.tagged(&DISPLAYS, "display")?),
            1 => Property::ReadOnly(self.boolean()?),
            2 => Property::Required(self.boolean()?),
            3 => Property::TextColor(self.colour()?),
            4 => Property::FillColor(self.colour()?),
            5 => Property::StrokeColor(self.colour()?),
            6 => Property::BorderStyle(self.tagged(&BORDER_STYLES, "border style")?),
            7 => Property::Alignment(self.tagged(&ALIGNMENTS, "alignment")?),
            8 => Property::CharLimit(self.u32()?),
            9 => Property::TextFlag(self.tagged(&TEXT_FLAGS, "text flag")?, self.boolean()?),
            10 => Property::Caption(self.tagged(&FACES, "face")?, self.string()?),
            11 => Property::Style(self.tagged(&Glyph::ALL, "style")?),
            12 => Property::Options(self.options()?),
            13 => Property::LineWidth(self.stated(is_line_width, "line width")?),
            14 => Property::TextSize(self.stated(is_text_size, "text size")?),
            15 => Property::TextFont(FontName {
                base: self.string()?,
                resource: self.string()?,
            }),
            _ => return Err(WireError::Invalid("property")),
        })
    }

    /// Table 234's `/Opt` entries.
    fn options(&mut self) -> Result<Vec<Choice>, WireError> {
        let mut options = Vec::new();
        let count = self.count(&options)?;
        for _ in 0..count {
            options.push(Choice {
                export: self.optional()?,
                label: self.string()?,
            });
        }
        Ok(options)
    }

    /// One change a script asked of the window's view.
    fn view_change(&mut self) -> Result<ViewChange, WireError> {
        Ok(match self.u8()? {
            0 => ViewChange::Zoom(self.stated(is_zoom_percent, "zoom")?),
            1 => ViewChange::ZoomType(self.tagged(&ZoomType::ALL, "zoom type")?),
            2 => ViewChange::Layout(self.tagged(&LAYOUTS, "layout")?),
            3 => ViewChange::Scroll {
                page: self.u32()?,
                x: self.stated(f64::is_finite, "scroll")?,
                y: self.stated(f64::is_finite, "scroll")?,
            },
            4 => ViewChange::Destination {
                page: self.u32()?,
                view: self.destination_view()?,
            },
            5 => ViewChange::History(self.i32()?),
            _ => return Err(WireError::Invalid("view change")),
        })
    }

    /// Table 149's view of a destination.
    fn destination_view(&mut self) -> Result<View, WireError> {
        Ok(match self.u8()? {
            0 => View::Xyz {
                left: self.optional_f32()?,
                top: self.optional_f32()?,
                zoom: self.optional_f32()?,
            },
            1 => View::Fit,
            2 => View::FitH {
                top: self.optional_f32()?,
            },
            3 => View::FitV {
                left: self.optional_f32()?,
            },
            4 => View::FitR {
                rect: [
                    self.view_number()?,
                    self.view_number()?,
                    self.view_number()?,
                    self.view_number()?,
                ],
            },
            5 => View::FitB,
            6 => View::FitBH {
                top: self.optional_f32()?,
            },
            7 => View::FitBV {
                left: self.optional_f32()?,
            },
            _ => return Err(WireError::Invalid("destination view")),
        })
    }

    /// An `f32` that may be absent.
    fn optional_f32(&mut self) -> Result<Option<f32>, WireError> {
        match self.u8()? {
            0 => Ok(None),
            1 => Ok(Some(self.view_number()?)),
            _ => Err(WireError::Invalid("number")),
        }
    }

    /// The window's view.
    fn view(&mut self) -> Result<WindowView, WireError> {
        Ok(WindowView {
            zoom: match self.u8()? {
                0 => None,
                1 => Some(self.f64()?),
                _ => return Err(WireError::Invalid("zoom")),
            },
            zoom_type: self.tagged(&ZoomType::ALL, "zoom type")?,
            layout: self.tagged(&LAYOUTS, "layout")?,
        })
    }

    /// A boolean.
    fn boolean(&mut self) -> Result<bool, WireError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(WireError::Invalid("boolean")),
        }
    }

    /// A string.
    fn string(&mut self) -> Result<String, WireError> {
        // A count past this machine's `usize` is more bytes than the message can hold.
        let length = usize::try_from(self.u32()?).map_err(|_| WireError::Truncated)?;
        let bytes = self.take(length)?;
        String::from_utf8(bytes.to_vec()).map_err(|error| WireError::Utf8(error.utf8_error()))
    }

    /// A string that may be absent.
    fn optional(&mut self) -> Result<Option<String>, WireError> {
        match self.u8()? {
            0 => Ok(None),
            1 => Ok(Some(self.string()?)),
            _ => Err(WireError::Invalid("optional string")),
        }
    }

    /// Which budget was exceeded.
    fn exceeded(&mut self) -> Result<Exceeded, WireError> {
        Ok(match self.u8()? {
            0 => Exceeded::Wall(Duration::from_micros(self.u64()?)),
            1 => Exceeded::Steps(self.u64()?),
            2 => Exceeded::LoopIterations(self.u64()?),
            3 => Exceeded::Recursion(self.u32()?),
            4 => Exceeded::Stack(self.u32()?),
            7 => Exceeded::Nesting(self.u32()?),
            8 => Exceeded::Depth {
                estimated: self.u64()?,
                ceiling: self.u64()?,
            },
            5 => Exceeded::Elements {
                asked: self.u64()?,
                ceiling: self.u64()?,
            },
            6 => Exceeded::StringUnits {
                asked: self.u64()?,
                ceiling: self.u64()?,
            },
            9 => Exceeded::Edits(self.u32()?),
            10 => Exceeded::EditBytes(self.u64()?),
            _ => return Err(WireError::Invalid("budget")),
        })
    }

    /// An outcome's fields, as [`put_outcome`] wrote them.
    fn outcome(&mut self) -> Result<Outcome, WireError> {
        let reader = self;
        let rc = reader.boolean()?;
        let value = reader.optional()?;
        let change = reader.optional()?;
        let mut edits = Vec::new();
        let count = reader.count(&edits)?;
        for _ in 0..count {
            edits.push(reader.edit()?);
        }
        let ending = match reader.u8()? {
            0 => Ending::Finished,
            1 => Ending::Exceeded(reader.exceeded()?),
            2 => Ending::Threw(reader.string()?),
            3 => Ending::Unparsed(reader.string()?),
            4 => Ending::Declined(reader.string()?),
            _ => return Err(WireError::Invalid("ending")),
        };
        let mut refusals = Vec::new();
        let count = reader.count(&refusals)?;
        for _ in 0..count {
            let member = reader.string()?;
            let kind = match reader.u8()? {
                0 => RefusalKind::Excluded(reader.string()?),
                1 => RefusalKind::NotBridged,
                2 => RefusalKind::Unreachable(reader.string()?),
                3 => RefusalKind::Library(reader.string()?),
                _ => return Err(WireError::Invalid("refusal")),
            };
            refusals.push(Refusal { member, kind });
        }
        let mut log = Vec::new();
        let count = reader.count(&log)?;
        for _ in 0..count {
            log.push(reader.string()?);
        }
        let mut notes = Vec::new();
        let count = reader.count(&notes)?;
        for _ in 0..count {
            notes.push(reader.string()?);
        }
        Ok(Outcome {
            rc,
            value,
            change,
            edits,
            ending,
            refusals,
            log,
            notes,
        })
    }

    /// Succeeds where nothing remains.
    fn finish(self) -> Result<(), WireError> {
        if self.rest.is_empty() {
            Ok(())
        } else {
            Err(WireError::Trailing(self.rest.len()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_ITEMS, MOST_LISTED, Reader, WireError};

    /// The lists of one message share one bound: each within [`MAX_ITEMS`], they are refused
    /// together once what they take here is past [`MOST_LISTED`], before the list past it is read.
    #[test]
    fn the_lists_of_a_message_are_counted_together() {
        let into: Vec<[u8; 4096]> = Vec::new();
        let counts = MAX_ITEMS.to_le_bytes().repeat(8);
        let mut reader = Reader {
            rest: &counts,
            listed: 0,
        };
        let one = usize::try_from(MAX_ITEMS).unwrap_or(usize::MAX) * 4096;
        for _ in 0..MOST_LISTED / one {
            assert_eq!(reader.count(&into), Ok(MAX_ITEMS));
        }
        assert_eq!(reader.count(&into), Err(WireError::Invalid("lists")));
    }
}
