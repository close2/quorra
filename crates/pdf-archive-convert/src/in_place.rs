//! `preserve` where the content already is: the sites whose clause leaves one way to conform that
//! takes nothing out of the document.
//!
//! `doc/rfc/0007` section 4.6.1 separates two `preserve` mechanisms, a page appended to the
//! document and an attachment, and both *move* what a removal would otherwise take away. At the
//! two sites here nothing has to move. `doc/adr/1285` is the argument; each site in brief:
//!
//! - **ISO 19005-2 section 6.3.2 and ISO 19005-4 section 6.3.2** require an annotation's `/F` to
//!   set `Print` and clear `Hidden`, `Invisible`, `NoView` and `ToggleNoView`.
//!   `doc/pdf-a-conversion-limits.md` section 3.7 gives such an annotation two futures, removal
//!   and being shown, and makes removal the default. `preserve` is the other: the annotation stays
//!   and its flags become [`pdf_archive::flags_permitting`]'s value. The population is the one
//!   the removal is prepared over, so this module adds only the report row.
//! - **ISO 19005-2 section 6.2.9.2 and ISO 19005-4 section 6.2.8.2** forbid a reference `XObject`,
//!   and ISO 32000-2 §8.10.4.1 makes the form carrying the `Ref` entry a proxy:
//!
//!   > This form XObject shall serve as a proxy that should be processed by a PDF processor when
//!   > the referenced content is not available.
//!
//!   An archive holds no other file, so the proxy is what its reader draws already, and removing
//!   the entry leaves every reader drawing it. What goes is the pointer, and the report names
//!   the file and page it pointed at.
//!
//! Neither needs anything recorded in `xmpMM:History`. The permissions that make a record a
//! condition, `doc/questions/A55` for a derived file and `doc/adr/1014` for an appended page,
//! are about content this program made or placed, and neither site has any. The report is where
//! each change is named, as for the removals these replace.

use std::collections::BTreeSet;

use pdf_archive::Target;
use pdf_model::file_spec::FileSpec;
use pdf_syntax::Document;
use pdf_syntax::object::{Object, ObjectId};

use pdf_transform::json::Value;

use super::decision::Because;
use super::prepare::RemovedAnnotation;

mod linked_popups;

/// The requirement whose `preserve` shows an annotation its producer hid.
pub(super) const PRINTABLE_AND_VISIBLE: &str = "annotations/printable-and-visible";

/// The requirement whose `preserve` keeps an annotation that stated no flags and gives it `Print`.
pub(super) const FLAGS_ENTRY_PRESENT: &str = "annotations/flags-entry-present";

/// The requirement whose `preserve` keeps a reference `XObject`'s proxy.
pub(super) const NO_REFERENCE_XOBJECTS: &str = "graphics/no-reference-xobjects";

/// What an operator answering the flag site with `preserve` is agreeing to.
pub(super) const SHOWN: &str = "each annotation whose flags ISO 19005 forbids stays on its page \
     and is shown on screen and on paper, including one its producer hid or kept off one of the \
     two; the report names every annotation shown and the flags it had";

/// What an operator answering the absent-flags site with `preserve` is agreeing to.
///
/// `doc/adr/1942`: ISO 19005 section 6.3.2 leaves such an annotation two futures, being given the
/// `Print` bit or leaving the page, and this is the one that takes nothing out. Nothing on the
/// screen changes; what changes is paper, where an annotation with an appearance now prints.
pub(super) const GIVEN_PRINT: &str = "each annotation that stated no F entry stays on its page \
     and is given one whose only set bit is Print, which ISO 19005 section 6.3.2 requires of it; \
     nothing is taken out and nothing on the screen changes, and one with an appearance now \
     prints where ISO 32000-2's Table 167 had it left off paper";

/// What an operator answering the reference `XObject` site with `preserve` is agreeing to.
pub(super) const PROXIED: &str = "each reference XObject keeps the proxy its producer drew and \
     stops pointing at the page of another file it would otherwise import, so a reader that could \
     reach that file draws the proxy as well; the report names every file and page that was \
     named";

/// Why a reference `XObject` held somewhere other than in a stream of its own is not proxied.
const PROXY_THAT_IS_NOT_A_STREAM: &str = "a form XObject naming another file through a Ref entry \
     is held inside another object rather than being a stream of its own, and ISO 32000-2 \
     \u{a7}7.3.8.1 makes every stream an indirect object. Which dictionary the requirement was \
     reported at is then not something this rewrite can act on without guessing";

/// One annotation kept on its page with the flags the requirement asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownAnnotation {
    /// The annotation object.
    pub at: ObjectId,
    /// The zero-based page it is on.
    pub page: usize,
    /// Its `/Subtype`, or the words for an annotation that states none.
    pub subtype: String,
    /// The `/F` its producer wrote.
    pub stated: i64,
    /// The `/F` this conversion wrote.
    pub written: i64,
}

impl ShownAnnotation {
    /// The row for an annotation the removal would have taken, where the flags are why.
    pub(super) fn of(hidden: &RemovedAnnotation) -> Option<Self> {
        let stated = hidden.flags?;
        Some(Self {
            at: hidden.at,
            page: hidden.page,
            subtype: hidden.subtype.clone(),
            stated,
            written: pdf_archive::flags_permitting(stated),
        })
    }

    /// Whether the one bit its stated `/F` failed by is an `Invisible` that means nothing on its
    /// subtype ([`already_permitted`]), so that nothing drawn or printed changed.
    pub(super) fn only_a_meaningless_bit(&self) -> bool {
        pdf_archive::flags_permitted(flags_read(&self.subtype, self.stated))
    }

    /// One shown annotation as JSON.
    pub(super) fn to_json(&self) -> Value {
        Value::Object(vec![
            ("page".to_owned(), Value::count(self.page)),
            ("subtype".to_owned(), Value::text(self.subtype.clone())),
            (
                "object".to_owned(),
                Value::text(format!("{} {}", self.at.number, self.at.generation)),
            ),
            ("stated_flags".to_owned(), Value::Integer(self.stated)),
            ("written_flags".to_owned(), Value::Integer(self.written)),
        ])
    }
}

/// One reference `XObject` whose `Ref` entry this conversion removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxiedReference {
    /// The form `XObject`.
    pub at: ObjectId,
    /// The file Table 95's `/F` names, as §7.11's file specification reads, where it reads.
    pub file: Option<String>,
    /// The page Table 95's `/Page` names: an index as a number, or a page label as text.
    pub page: Option<String>,
}

impl ProxiedReference {
    /// One proxied reference as JSON.
    pub(super) fn to_json(&self) -> Value {
        Value::Object(vec![
            (
                "object".to_owned(),
                Value::text(format!("{} {}", self.at.number, self.at.generation)),
            ),
            (
                "file".to_owned(),
                self.file.clone().map_or(Value::Null, Value::text),
            ),
            (
                "page".to_owned(),
                self.page.clone().map_or(Value::Null, Value::text),
            ),
        ])
    }
}

/// The reference `XObject`s whose `Ref` entry goes, and what each named.
#[derive(Debug)]
pub(super) struct ReferenceXObjects {
    /// The form `XObject` streams to rewrite.
    pub(super) at: BTreeSet<ObjectId>,
    /// One row per form, for the report.
    pub(super) proxied: Vec<ProxiedReference>,
}

/// The reference `XObject`s the requirement reported, read off the document once.
///
/// The population is [`pdf_archive::reference_xobjects`]'s, which is the requirement's own walk
/// read as a list, so the rewrite acts on exactly what the requirement found.
pub(super) fn prepare_reference_xobjects(
    document: &Document,
    target: Target,
) -> Result<ReferenceXObjects, Because> {
    let mut at = BTreeSet::new();
    let mut proxied = Vec::new();
    for id in pdf_archive::reference_xobjects(document, target) {
        let Object::Stream(stream) = document.get(id) else {
            return Err(Because::NotBuiltYet(PROXY_THAT_IS_NOT_A_STREAM));
        };
        let stated = document.get_key(&stream.dict, "Ref");
        let reference = stated.as_dict();
        let file = reference.and_then(|dict| {
            let specification = document.get_key(dict, "F");
            let parsed = FileSpec::parse(document, &specification)?;
            parsed.url().or_else(|| parsed.display_name())
        });
        let page = reference.and_then(|dict| match document.get_key(dict, "Page") {
            Object::Integer(index) => Some(index.to_string()),
            Object::String(label) => Some(pdf_syntax::text_string(&label)),
            _ => None,
        });
        at.insert(id);
        proxied.push(ProxiedReference { at: id, file, page });
    }
    Ok(ReferenceXObjects { at, proxied })
}

/// What a per-object flag policy preserves, and what its separately authorised removal loses.
pub(super) const BY_SHAPE: &str = "each annotation is answered by its flag shape: preserved \
    annotations stay on their pages with conforming flags; discarded annotations leave the page, and a closed popup leaves with the hidden markup annotation it belongs to; other linked structures are refused. The report names each original flag value and each kept value";

/// Splits the one validated population without granting a site-wide loss.
/// Ambiguous flag shapes remain a refusal, never a guessed screen state.
///
/// **A hidden widget is discarded as any hidden annotation is** (ADR 2851): taken out of its page's
/// `/Annots` array and nothing else, which is what the site-wide removal does to it. Its field
/// stays in the interactive form dictionary with its value: ISO 32000-2 §12.7.2 says a terminal
/// field "may have children that are widget annotations", which §12.5.6.19 makes the field's
/// appearance on a page, so a field no page shows is still a field of the form.
///
/// **A closed popup leaves with the hidden annotation it belongs to** ([`linked_popups::prove`]):
/// its own flags may conform, so no row names it, and it is still nothing a reader can show.
///
/// **A shape section 6.3.2 already permits is kept, whatever the shapes answer** (ADRs 8605,
/// 8621): `permitted` arrives split off by [`already_permitted`], and no configured shape is asked
/// about it. `failing` is the whole population, `permitted` included, because a popup in it is a
/// row of its own and not one [`linked_popups::prove`] may take as conforming.
pub(super) fn partition_flags(
    document: &Document,
    answers: super::config::AnnotationFlagAnswers,
    rows: Vec<RemovedAnnotation>,
    permitted: Vec<RemovedAnnotation>,
    failing: &BTreeSet<ObjectId>,
) -> Result<super::prepare::HiddenAnnotations, Because> {
    use super::config::Kind;
    const STOP: &str = "the annotation flag shape is stopped or outside the configured Hidden/NoView \
        and visible-nonprinting shapes; Invisible, ToggleNoView and malformed flags need their own answer";
    let mut at = BTreeSet::new();
    let mut removed = Vec::new();
    let mut kept = Vec::new();
    for row in rows {
        match shape_flags(&row).and_then(|flags| answers.for_flags(flags)) {
            Some(Kind::Preserve) => kept.push(row),
            Some(Kind::Discard) => {
                at.insert(row.at);
                removed.push(row);
            }
            _ => return Err(Because::NotBuiltYet(STOP)),
        }
    }
    for companion in linked_popups::prove(document, &removed, failing)? {
        at.insert(companion.at);
        removed.push(companion);
    }
    removed.sort_by_key(|row| row.page);
    if kept
        .iter()
        .chain(&permitted)
        .any(|row| at.contains(&row.at))
    {
        return Err(Because::NotBuiltYet(
            "a removed popup is also an annotation the flag plan keeps",
        ));
    }
    Ok(super::prepare::HiddenAnnotations {
        at,
        removed,
        kept: Some(kept),
        permitted,
    })
}

/// Whether the flags [`shape_flags`] reads already meet section 6.3.2 (ADRs 8605, 8621).
///
/// An annotation is in the population because its stated `/F` fails. Where the flags read pass,
/// the one bit that failed is an `Invisible` ISO 32000-2 Table 167 gives no meaning on this
/// subtype, so the annotation is drawn and printed as it was. It is kept under every answer to
/// the row and written with that bit clear: it is neither hidden at rest nor kept off paper,
/// which are the two things a removal for its flags is about.
pub(super) fn already_permitted(row: &RemovedAnnotation) -> bool {
    shape_flags(row).is_some_and(pdf_archive::flags_permitted)
}

/// The flags a shape is read from: the stated ones, less an `Invisible` bit that states nothing.
///
/// ISO 32000-2 Table 167 says of `Invisible` that it "\[a]pplies only to annotations which do not
/// belong to one of the standard annotation types and for which no annotation handler is
/// available". So on a subtype of Table 171 the bit draws and prints nothing differently, and a
/// shape read with it set would stop an annotation whose screen state the other bits state whole
/// (ADR 2851). The subtypes are the ones ISO 19005-4 section 6.3.1 admits, which is Table 171
/// less `Sound`, `Screen` and `Movie`; those three keep the bit, and section 6.3.1's removal is
/// theirs anyway.
pub(super) fn shape_flags(row: &RemovedAnnotation) -> Option<i64> {
    row.flags.map(|flags| flags_read(&row.subtype, flags))
}

/// [`shape_flags`]' reading of `flags` stated on an annotation of `subtype`.
fn flags_read(subtype: &str, flags: i64) -> i64 {
    const INVISIBLE: i64 = 1;
    let standard =
        pdf_archive::annotation_subtype_permitted(Some(subtype), pdf_archive::Part::Four);
    if standard && flags >= 0 {
        flags & !INVISIBLE
    } else {
        flags
    }
}

/// Missing flags have Table 166's default zero; an unreadable value has no proven screen state.
pub(super) fn validate_flag_types(document: &Document) -> Result<(), Because> {
    let refused = Because::NotBuiltYet(
        "the flag-shape plan cannot infer the screen state of malformed annotation flags",
    );
    for page in pdf_model::Pages::new(document).every() {
        let page = page.ok_or(refused.clone())?;
        let annotations = pdf_model::page_annots(document, &page.dict);
        let Some(annotations) = annotations.as_array() else {
            continue;
        };
        for annotation in annotations {
            let annotation = document.resolve(annotation);
            let Some(dict) = annotation.as_dict() else {
                continue;
            };
            if !matches!(
                document.get_key(dict, "F"),
                Object::Null | Object::Integer(_)
            ) {
                return Err(refused);
            }
        }
    }
    Ok(())
}
