//! Where a field's script is: Table 199's four entries in a field's additional-actions dictionary,
//! and the ECMAScript action each names.
//!
//! ISO 32000-2 §12.7.4.1 makes `/AA` an entry of the *field* dictionary — Table 226 gives a field
//! an additional-actions dictionary defining its behaviour in response to trigger events — and a
//! widget that is the only widget of its field is merged with it. `/AA` is not one of the
//! entries Table 226 makes inheritable — it marks `FT`, `Ff`, `V` and `DV` so, and §12.7.4.3's
//! Table 228 adds `DA` and `Q` — so the entry is
//! the terminal field's own: the widget's where the widget is that field, and its `/Parent`'s
//! where the widget is a kid of one. A widget's own `/AA` holds Table 197's pointer events as
//! well, which is why the lookup asks for the trigger's key rather than stopping at the first
//! `/AA` (`terminal_action`).
//!
//! §12.6.4.17's Table 221 says what the action carries: `/JS`, "\[a] text string or text stream
//! containing the ECMAScript script to be executed". Both are read as §7.9.2.2's text string.

use pdf_syntax::{Dictionary, Document, Object};

use super::{Call, NotOneCall, Trigger};

/// What a field states for one of Table 199's triggers.
///
/// Public so that an instrument can count what Tier 0 runs and what it reports without running
/// either — `tests/script_corpus.rs` and `examples/javascript_census.rs` ask it.
#[derive(Debug, Clone, PartialEq)]
pub enum Site {
    /// Nothing: no entry for the trigger, or an entry that is not an ECMAScript action.
    Absent,
    /// One call of the library, which Tier 0 runs.
    Library(Call),
    /// A script this tier does not run, with the sentence that says why.
    NotRun(String),
}

/// The script a field states for `trigger`, read from a widget and its terminal field.
pub fn of_widget(document: &Document, widget: &Dictionary, trigger: Trigger) -> Site {
    terminal_action(document, widget, trigger.key())
        .map_or(Site::Absent, |entry| of_action(document, &entry, trigger))
}

/// The action the terminal field of `widget` states for `trigger` in its `/AA`, as written there.
///
/// The widget's own `/AA` first; then, where the widget is not itself the field — it states no
/// `/T`, the one entry Table 226 gives a field and Table 168 does not give a widget — its
/// `/Parent`, which is the field. No further: an enclosing field's `/AA` is that field's and is
/// not inherited, because Table 226 does not make it inheritable.
pub(crate) fn terminal_action(
    document: &Document,
    widget: &Dictionary,
    trigger: &str,
) -> Option<Object> {
    let stated = |dict: &Dictionary| {
        document
            .get_key(dict, "AA")
            .as_dict()
            .and_then(|additional| additional.get(trigger).cloned())
    };
    if let Some(entry) = stated(widget) {
        return Some(entry);
    }
    if !document.get_key(widget, "T").is_null() {
        return None;
    }
    let parent = document.get_key(widget, "Parent");
    stated(parent.as_dict()?)
}

/// The script a field dictionary states for `trigger` on that dictionary alone.
///
/// What Table 224's `/CO` names: "indirect references to field dictionaries with calculation
/// actions", so the `/C` is on the dictionary the array points at.
pub fn of_field(document: &Document, field: &Dictionary, trigger: Trigger) -> Site {
    let additional = document.get_key(field, "AA");
    match additional
        .as_dict()
        .and_then(|additional| additional.get(trigger.key()))
    {
        Some(entry) => of_action(document, entry, trigger),
        None => Site::Absent,
    }
}

/// One action entry, read as Tier 0 reads it.
fn of_action(document: &Document, entry: &Object, trigger: Trigger) -> Site {
    let Object::Dictionary(action) = document.resolve(entry) else {
        return Site::Absent;
    };
    if !matches!(document.get_key(&action, "S"), Object::Name(ref name) if name.as_bytes() == b"JavaScript")
    {
        return Site::Absent;
    }
    let field_script = format!("the field's {} script", trigger.noun());
    // Table 196's `/Next` makes the trigger perform more than this one action, and the shape
    // Tier 0 runs is one call and nothing else.
    let next = document.get_key(&action, "Next");
    let has_next = match &next {
        Object::Null => false,
        Object::Array(items) => !items.is_empty(),
        _ => true,
    };
    let Some(text) = script_text(document, &action) else {
        return Site::NotRun(format!(
            "{field_script} states no /JS this program can read as Table 221's text string or \
             text stream"
        ));
    };
    if has_next {
        return Site::NotRun(format!(
            "{field_script} is not run (RFC 0008, ADR 1579: it is followed by a /Next action, and \
             Tier 0 runs one call of the AF library and nothing more)"
        ));
    }
    match Call::parse(&text) {
        Ok(call) => Site::Library(call),
        Err(NotOneCall::Unknown(name)) => Site::NotRun(format!(
            "{field_script} is not run, because it uses {name}, which this program does not know \
             (RFC 0008: not one of the AF library's functions)"
        )),
        Err(NotOneCall::Shape) => Site::NotRun(format!(
            "{field_script} is not run (RFC 0008, ADR 1579: a script this tier does not run: Tier \
             0 runs one AF library call with literal arguments and constructs no ECMAScript \
             engine)"
        )),
    }
}

/// Table 221's `/JS`, as text, bounded by the grammar's own limit.
///
/// A script longer than any one call can be in either encoding is not read: the grammar would
/// refuse it, and decoding it to say so is work a keystroke should not pay for. So a stream is
/// decoded no further than that, whatever it holds (ADR 9928).
fn script_text(document: &Document, action: &Dictionary) -> Option<String> {
    const LONGEST: usize = super::call::MAX_CALL_BYTES.saturating_mul(2);
    let too_long = || Some(String::from("\u{0}"));
    let bytes = match document.resolve(action.get("JS")?) {
        Object::String(bytes) => bytes.to_vec(),
        Object::Stream(stream) => match document.decoded_within(&stream, LONGEST) {
            Ok(decoded) => decoded.data.to_vec(),
            Err(pdf_syntax::StreamRefusal::Filter {
                why: pdf_syntax::filter::FilterRefusal::TooLarge { .. },
                ..
            }) => return too_long(),
            Err(_) => return None,
        },
        _ => return None,
    };
    if bytes.len() > LONGEST {
        return too_long();
    }
    Some(pdf_syntax::text_string(&bytes))
}
