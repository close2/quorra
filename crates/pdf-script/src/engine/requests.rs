//! `app.launchURL`, `this.getURL` and `this.submitForm`: the three calls whose effect is a request a
//! link or a submit-form action also makes, carried out of the realm as data for a host to ask about
//! (`doc/questions/A193` answer 4, ADR 7253).
//!
//! Adobe's *JavaScript for Acrobat API Reference*, read at `adobe/dc-acrobat-sdk-docs` commit
//! `ab3b42a7` ("app methods" for `launchURL`; "Doc methods" for `getURL` and `submitForm`), cited and
//! never quoted, gives each call's arguments. The owner's answer gives what a call may do: "a script
//! raising the question a link raises and never more". So each call records one [`ScriptEdit`] —
//! the URL, or the submit-form action its arguments state in Table 239's and Table 240's terms — and
//! the worker makes no connection, opens nothing and sends nothing; the view state holds the edit and
//! a host asks about it under its level for links or for submissions.
//!
//! What *never more* refuses, each by name: a `file` or `javascript` URL, which the reference itself
//! runs only in a privileged context and no context here is (RFC 0008 section 4.3); and a
//! `cSubmitAs` naming a packaging no submit-form action states (`XDP`, `XML`, `XFD`), since a script
//! may raise only the request an action raises.

use boa_engine::{
    Context, JsError, JsNativeError, JsObject, JsResult, JsString, JsValue, NativeFunction,
};
use pdf_model::action::SubmitFlags;
use pdf_model::view::ScriptEdit;

use super::bridge::{data, function};
use super::members::named;
use super::{State, refuse};
use crate::outcome::RefusalKind;

/// Installs `app.launchURL`.
///
/// # Errors
///
/// The engine's, where a property cannot be defined.
pub(super) fn app(app: &JsObject, context: &mut Context) -> JsResult<()> {
    let launch = function(
        context,
        "launchURL",
        NativeFunction::from_fn_ptr(launch_url),
    );
    data(app, "launchURL", JsValue::from(launch), false, context)
}

/// Installs `this.getURL` and `this.submitForm`.
///
/// # Errors
///
/// The engine's, where a property cannot be defined.
pub(super) fn document(global: &JsObject, context: &mut Context) -> JsResult<()> {
    let get = function(context, "getURL", NativeFunction::from_fn_ptr(get_url));
    data(global, "getURL", JsValue::from(get), false, context)?;
    let submit = function(
        context,
        "submitForm",
        NativeFunction::from_fn_ptr(submit_form),
    );
    data(global, "submitForm", JsValue::from(submit), false, context)
}

/// `app.launchURL(cURL, bNewFrame)`: the URL asked about as §12.6.4.8's URI action's is.
///
/// `bNewFrame` is read and carries nothing: which window of the browser a URL opens in is the
/// browser's, and a host hands a link's URL to the desktop's opener without one.
fn launch_url(_this: &JsValue, arguments: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let values = named(arguments, &["cURL", "bNewFrame"], context)?;
    launch("app.launchURL", values.first(), context)
}

/// `this.getURL(cURL, bAppend)`: the URL asked about as `app.launchURL`'s is.
///
/// The reference has `bAppend` count as false where the Web Capture plug-in is not available, and
/// this processor has none, so the call is always the "open a web page" its page likens it to.
fn get_url(_this: &JsValue, arguments: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let values = named(arguments, &["cURL", "bAppend"], context)?;
    launch("this.getURL", values.first(), context)
}

/// The one request both calls make: a [`ScriptEdit::Launch`], or a refusal for a URL whose scheme
/// the reference reserves to a privileged context.
fn launch(member: &str, url: Option<&JsValue>, context: &mut Context) -> JsResult<JsValue> {
    let url = required_url(member, url, context)?;
    let scheme = url
        .trim_start()
        .split_once(':')
        .map(|(scheme, _)| scheme.to_ascii_lowercase());
    if matches!(scheme.as_deref(), Some("file" | "javascript")) {
        return Err(refuse(
            member.to_owned(),
            RefusalKind::Unreachable(
                "it names a file or javascript URL, which the reference runs only in a privileged \
                 context, and no context here is privileged (RFC 0008 section 4.3, ADR 7253)"
                    .to_owned(),
            ),
            context,
        ));
    }
    State::note(context, ScriptEdit::Launch { url });
    Ok(JsValue::undefined())
}

/// `cURL`, which every one of the three calls requires: a `TypeError` where it is absent.
fn required_url(member: &str, url: Option<&JsValue>, context: &mut Context) -> JsResult<String> {
    match url {
        Some(url) if !url.is_null_or_undefined() => {
            Ok(url.to_string(context)?.to_std_string_lossy())
        }
        _ => Err(JsError::from(
            JsNativeError::typ().with_message(format!("{member} needs a cURL")),
        )),
    }
}

/// The arguments of `this.submitForm`, in the reference's order.
const SUBMIT_ARGUMENTS: [&str; 23] = [
    "cURL",
    "bFDF",
    "bEmpty",
    "aFields",
    "bGet",
    "bAnnotations",
    "bXML",
    "bIncrChanges",
    "bPDF",
    "bCanonical",
    "bExclNonUserAnnots",
    "bExclFKey",
    "cPassword",
    "bEmbedForm",
    "oJavaScript",
    "cSubmitAs",
    "bInclNMKey",
    "aPackets",
    "cCharset",
    "oXML",
    "cPermID",
    "cInstID",
    "cUsageRights",
];

/// Each boolean argument that is a Table 240 flag, by its place in [`SUBMIT_ARGUMENTS`], and the
/// flag's value: Table 240's bit *n* is `1 << (n - 1)`.
const SUBMIT_FLAG_ARGUMENTS: [(usize, u32); 8] = [
    (2, 1 << 1),   // bEmpty: bit 2, IncludeNoValueFields
    (4, 1 << 3),   // bGet: bit 4, GetMethod
    (5, 1 << 7),   // bAnnotations: bit 8, IncludeAnnotations
    (7, 1 << 6),   // bIncrChanges: bit 7, IncludeAppendSaves
    (9, 1 << 9),   // bCanonical: bit 10, CanonicalFormat
    (10, 1 << 10), // bExclNonUserAnnots: bit 11, ExclNonUserAnnots
    (11, 1 << 11), // bExclFKey: bit 12, ExclFKey
    (13, 1 << 13), // bEmbedForm: bit 14, EmbedForm
];

/// Each argument Table 239 has no entry for, by its place in [`SUBMIT_ARGUMENTS`]: given, it is
/// said and not carried.
const SUBMIT_UNCARRIED: [usize; 8] = [12, 14, 16, 17, 19, 20, 21, 22];

/// `this.submitForm(…)`: the submit-form action the arguments state, as a [`ScriptEdit::Submit`].
///
/// The format follows the reference's priority — `cSubmitAs`, then `bPDF`, then `bXML`, then
/// `bFDF` — onto Table 240's three format bits: `FDF` none, `HTML` bit 3, `XFDF` bit 6, `PDF` bit 9.
/// Two readings are choices, each written down here: `bXML` true is XFDF, the one XML format a
/// submit-form action states; and `cSubmitAs` is matched without regard to case. `aFields`, a name
/// or a list of names, is Table 239's `/Fields` with the Include/Exclude flag clear, so that an
/// omitted list submits every field and an empty one submits none, as the reference has it.
fn submit_form(_this: &JsValue, arguments: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    const MEMBER: &str = "this.submitForm";
    let values = named(arguments, &SUBMIT_ARGUMENTS, context)?;
    let value = |index: usize| values.get(index).cloned().unwrap_or_default();
    let url = required_url(MEMBER, values.first(), context)?;

    let mut flags = 0_u32;
    for (index, flag) in SUBMIT_FLAG_ARGUMENTS {
        if value(index).to_boolean() {
            flags |= flag;
        }
    }
    let submit_as = value(15);
    let format = if submit_as.is_null_or_undefined() {
        if value(8).to_boolean() {
            "PDF".to_owned()
        } else if value(6).to_boolean() {
            "XFDF".to_owned()
        } else if value(1).is_undefined() || value(1).to_boolean() {
            "FDF".to_owned()
        } else {
            "HTML".to_owned()
        }
    } else {
        submit_as.to_string(context)?.to_std_string_lossy()
    };
    match format.to_ascii_uppercase().as_str() {
        "FDF" => {}
        "HTML" => flags |= 1 << 2,
        "XFDF" => flags |= 1 << 5,
        "PDF" => flags |= 1 << 8,
        _ => {
            return Err(refuse(
                MEMBER.to_owned(),
                RefusalKind::Unreachable(format!(
                    "its cSubmitAs {format:?} names a packaging no submit-form action states \
                     (Table 240), and a script raises only the request an action raises \
                     (doc/questions/A193 answer 4, ADR 7253)"
                )),
                context,
            ));
        }
    }

    let fields = submitted_fields(&value(3), context)?;
    let charset = value(18);
    let charset = if charset.is_null_or_undefined() {
        None
    } else {
        Some(charset.to_string(context)?.to_std_string_lossy())
    };
    for index in SUBMIT_UNCARRIED {
        let given = value(index);
        if !given.is_null_or_undefined() && given.to_boolean() {
            let name = SUBMIT_ARGUMENTS.get(index).copied().unwrap_or_default();
            State::with(context, |record| {
                record.note(&format!(
                    "{MEMBER}'s {name} states nothing a submit-form action carries (Table 239), \
                     and is not carried (ADR 7253)"
                ));
            });
        }
    }
    State::note(
        context,
        ScriptEdit::Submit {
            url,
            fields,
            flags: SubmitFlags(flags),
            charset,
        },
    );
    Ok(JsValue::undefined())
}

/// `aFields`: `None` where it is absent or `null`, else the names it holds — one for a string, each
/// element's text for a list — at most `u16::MAX`, as `resetForm` reads its own list.
fn submitted_fields(value: &JsValue, context: &mut Context) -> JsResult<Option<Vec<String>>> {
    if value.is_null_or_undefined() {
        return Ok(None);
    }
    let Some(list) = value.as_object() else {
        let name = value.to_string(context)?.to_std_string_lossy();
        return Ok(Some(vec![name]));
    };
    let length = list
        .get(JsString::from("length"), context)?
        .to_length(context)?;
    let mut fields = Vec::new();
    for index in 0..length.min(u64::from(u16::MAX)) {
        fields.push(
            list.get(index, context)?
                .to_string(context)?
                .to_std_string_lossy(),
        );
    }
    Ok(Some(fields))
}
