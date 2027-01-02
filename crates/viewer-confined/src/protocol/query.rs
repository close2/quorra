//! Questions, host to viewer: their discriminants, encode, and the owned form the worker reads.
//!
//! The bytes are unchanged by the split that made this module (ADR 2256).

use pdf_syntax::ObjectId;
use viewer_core::Query;

use super::error::{ProtocolError, Uncarried};
use super::wire::{Reader, Writer};

/// Query discriminants. One per variant of [`viewer_core::Query`] that crosses.
mod query_kind {
    pub(in crate::protocol) const PAGE_COUNT: u8 = 1;
    pub(in crate::protocol) const CURRENT_PAGE: u8 = 2;
    pub(in crate::protocol) const PAGE_GEOMETRY: u8 = 3;
    pub(in crate::protocol) const PAGE_LABEL: u8 = 4;
    pub(in crate::protocol) const LINK_AT: u8 = 5;
    pub(in crate::protocol) const FIELD_AT: u8 = 6;
    pub(in crate::protocol) const CARET: u8 = 7;
    pub(in crate::protocol) const DIRTY: u8 = 8;
    pub(in crate::protocol) const FIND: u8 = 9;
    pub(in crate::protocol) const SELECTION: u8 = 10;
    pub(in crate::protocol) const LOGICAL_SELECTION: u8 = 11;
    pub(in crate::protocol) const FOCUS: u8 = 12;
    pub(in crate::protocol) const FRAME: u8 = 13;
    pub(in crate::protocol) const REPORTS: u8 = 14;
    // The eleven a panel is made of. Each answers with a `pdf-model` type: `protocol::panels` is
    // the encoding of those types and ADR 0223 is the argument.
    pub(in crate::protocol) const OUTLINE: u8 = 15;
    pub(in crate::protocol) const LAYERS: u8 = 16;
    pub(in crate::protocol) const ATTACHMENTS: u8 = 17;
    pub(in crate::protocol) const COLLECTION: u8 = 18;
    pub(in crate::protocol) const ARTICLES: u8 = 19;
    pub(in crate::protocol) const THUMBNAIL: u8 = 20;
    pub(in crate::protocol) const PROPERTIES: u8 = 21;
    pub(in crate::protocol) const OPENING: u8 = 22;
    pub(in crate::protocol) const PREFERENCES: u8 = 23;
    pub(in crate::protocol) const POPUPS: u8 = 24;
    pub(in crate::protocol) const ACCESSIBILITY_TREE: u8 = 25;
    // The caret's inverse and the shapes over a selected range of a field's value. ADR 0225.
    pub(in crate::protocol) const OFFSET: u8 = 26;
    pub(in crate::protocol) const FIELD_SELECTION: u8 = 27;
    // §12.7's form fields: the sixth of ADR 0235's six chrome populations.
    pub(in crate::protocol) const FIELDS: u8 = 28;
    // §12.5.6.6's annotation at a point: the way in to typing on the one markup subtype whose text
    // is the annotation. ADR 0238.
    pub(in crate::protocol) const FREE_TEXT_AT: u8 = 29;
    // Annex O's highlighted rectangle: the fragment identifier's own shape, which no host can
    // derive because no host sees the fragment. ADR 0357.
    pub(in crate::protocol) const HIGHLIGHT: u8 = 30;
    // What the page's codes cost the readback: §9.10.2's own "there is no way", counted rather than
    // reported. ADR 0422.
    pub(in crate::protocol) const READBACK: u8 = 31;
    // Where the reader is looking: the question a host holds per frame so that a worker's death
    // costs the reader nothing but the wait. ADR 0737.
    pub(in crate::protocol) const VIEW: u8 = 32;
    // One page of a print operation, at the printer's resolution. It crosses because the worker
    // holds the document and therefore the interpretation; the window process holds the printer
    // (ADR 1180).
    pub(in crate::protocol) const PRINT_PAGE: u8 = 33;
    // §12.9's measurement of a traced path. It crosses because the worker holds the document and
    // therefore the page's `/VP`, while the window process holds the pointer (ADR 1191).
    pub(in crate::protocol) const MEASURE: u8 = 34;
    // §12.3.6's preview picture for one attachment, which is that attachment's own first page's
    // §12.3.4 `/Thumb`. It crosses because only the worker holds the bytes to open (ADR 1251).
    pub(in crate::protocol) const ATTACHMENT_PREVIEW: u8 = 35;
    // When a script's timer is next owed. It crosses because the worker holds the view the timers
    // are in and the window holds the clock (ADR 1702).
    pub(in crate::protocol) const TIMER_DUE: u8 = 36;
    // §14.13.2's associated files outside the document, which the attachments panel lists as rows
    // with no save action. It crosses because the worker holds the catalog and the page in view
    // (ADR 2799).
    pub(in crate::protocol) const EXTERNAL_FILES: u8 = 37;
    // §9.10.1's text of the pages on the screen. It crosses because the worker holds the fonts
    // every code is mapped through (`doc/todo/63`, ADR 2836).
    pub(in crate::protocol) const TEXT: u8 = 38;
    // Whether a glyph is under a point: the second half of choosing a cursor, beside `LINK_AT`.
    // It crosses because the worker holds the interpretation the glyphs' boxes are in (ADR 2856).
    pub(in crate::protocol) const TEXT_AT: u8 = 39;
    // How large one page of a print operation is, before it is drawn: §12.2's
    // `/PickTrayByPDFSize` chooses the sheet from it. It crosses because the worker holds the page
    // dictionaries; the window process holds the printer (ADR 2919).
    pub(in crate::protocol) const PRINT_SIZE: u8 = 40;
    // The trusted lists a bound signature policy references, which a window asks the reader about
    // before a refresh. It crosses because the worker holds and binds the policy documents (ADR
    // 2936).
    pub(in crate::protocol) const TRUSTED_LIST_REFERENCES: u8 = 41;
    pub(in crate::protocol) const SCREEN: u8 = 42;
    pub(in crate::protocol) const SIGNATURES: u8 = 43;
    // `viewer_core::Query::RevocationLocations` (ADR 4201).
    pub(in crate::protocol) const REVOCATION_LOCATIONS: u8 = 44;
    // Whether a save would read the typing language. It crosses because the worker holds the
    // document's claim and the person's edits; the window holds the person it asks (ADR 5125).
    pub(in crate::protocol) const SAVE_READS_TYPING_LANGUAGE: u8 = 45;
    // `viewer_core::Query::Annotation`, by a point and by an object: what a person takes hold of
    // to delete, move or resize, asked by the window that draws the handles.
    pub(in crate::protocol) const ANNOTATION_AT: u8 = 46;
    pub(in crate::protocol) const ANNOTATION_OBJECT: u8 = 47;
    // Page one's largest line, which *About* offers as a title. It crosses because the worker holds the
    // letters of the page (ADR 11314).
    pub(in crate::protocol) const TITLE_ON_THE_PAGE: u8 = 48;
    // What an action has hidden or shown, which a print has to be told (ADR 11802).
    pub(in crate::protocol) const HIDDEN_ANNOTATIONS: u8 = 49;
}

/// What a host that asks for a frame holds already, which the answer may name instead of sending: the
/// worker then names the pages that are still what is held (ADR 10210).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct FrameHeld {
    /// The last frame answer the host took whole, zero for none.
    pub(crate) answer: u64,
    /// Whether it holds the marks of the pages the view turned away from last (ADR 11198). Both sides
    /// keep those by one rule, so one word names them.
    pub(crate) left: bool,
}

/// Encodes the question of a frame, asked by a host that holds `held`.
pub(crate) fn encode_frame_query(held: FrameHeld) -> Vec<u8> {
    let mut writer = Writer::of_a_few_bytes();
    writer
        .u8(query_kind::FRAME)
        .u64(held.answer)
        .bool(held.left);
    writer.finish()
}

/// Encodes one question.
///
/// **Every question crosses** (ADR 0223), so this function returns [`Uncarried`] for nothing. It
/// still returns a `Result` because the answers do — see [`encode_answer_after`](super::encode_answer_after), where a collection
/// value outside Table 47 and an `#[non_exhaustive]` metadata failure are the two refusals left in
/// this module besides the render round trip.
///
/// A frame is asked for here as by a host that holds none; [`encode_frame_query`] is the question of
/// one that does.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the symmetry with `encode_command` and `encode_answer` is the shape a caller reads, \
              and a question this transport cannot carry is a thing that has existed twice"
)]
#[expect(
    clippy::too_many_lines,
    reason = "one arm per variant of a `viewer-core` enum, and the count is that enum's — the same \
              reason `encode_answer` carries this, and splitting it would lose the property this \
              module rests on: the compiler naming the variant nobody handled"
)]
pub(crate) fn encode_query(query: Query<'_>) -> Result<Vec<u8>, Uncarried> {
    use query_kind as k;

    let mut writer = Writer::of_a_few_bytes();
    match query {
        Query::PageCount => {
            writer.u8(k::PAGE_COUNT);
        }
        Query::CurrentPage => {
            writer.u8(k::CURRENT_PAGE);
        }
        Query::View => {
            writer.u8(k::VIEW);
        }
        Query::PageGeometry(index) => {
            writer.u8(k::PAGE_GEOMETRY).usize(index);
        }
        Query::PageLabel(index) => {
            writer.u8(k::PAGE_LABEL).usize(index);
        }
        Query::LinkAt(at) => {
            writer.u8(k::LINK_AT).point(at);
        }
        Query::TextAt(at) => {
            writer.u8(k::TEXT_AT).point(at);
        }
        Query::FieldAt(at) => {
            writer.u8(k::FIELD_AT).point(at);
        }
        Query::Caret { at, offset } => {
            writer.u8(k::CARET).point(at).usize(offset);
        }
        Query::Offset { at, point } => {
            writer.u8(k::OFFSET).point(at).point(point);
        }
        Query::FieldSelection { at, from, to } => {
            writer
                .u8(k::FIELD_SELECTION)
                .point(at)
                .usize(from)
                .usize(to);
        }
        Query::FreeTextAt { at } => {
            writer.u8(k::FREE_TEXT_AT).point(at);
        }
        Query::Dirty => {
            writer.u8(k::DIRTY);
        }
        Query::SaveReadsTypingLanguage => {
            writer.u8(k::SAVE_READS_TYPING_LANGUAGE);
        }
        Query::TimerDue => {
            writer.u8(k::TIMER_DUE);
        }
        Query::Find(needle) => {
            writer.u8(k::FIND).str(needle);
        }
        Query::Selection => {
            writer.u8(k::SELECTION);
        }
        Query::LogicalSelection => {
            writer.u8(k::LOGICAL_SELECTION);
        }
        Query::Focus => {
            writer.u8(k::FOCUS);
        }
        Query::Screen(object) => {
            writer.u8(k::SCREEN).object(object);
        }
        Query::Annotation(viewer_core::Holding::At(at)) => {
            writer.u8(k::ANNOTATION_AT).point(at);
        }
        Query::Annotation(viewer_core::Holding::Object(object)) => {
            writer.u8(k::ANNOTATION_OBJECT).object(object);
        }
        Query::Highlight => {
            writer.u8(k::HIGHLIGHT);
        }
        Query::Frame => return Ok(encode_frame_query(FrameHeld::default())),
        Query::Reports => {
            writer.u8(k::REPORTS);
        }
        Query::Readback => {
            writer.u8(k::READBACK);
        }
        Query::Text => {
            writer.u8(k::TEXT);
        }
        Query::Signatures => {
            writer.u8(k::SIGNATURES);
        }
        Query::RevocationLocations => {
            writer.u8(k::REVOCATION_LOCATIONS);
        }
        Query::TrustedListReferences => {
            writer.u8(k::TRUSTED_LIST_REFERENCES);
        }
        Query::Outline => {
            writer.u8(k::OUTLINE);
        }
        Query::Layers => {
            writer.u8(k::LAYERS);
        }
        Query::Attachments => {
            writer.u8(k::ATTACHMENTS);
        }
        Query::ExternalFiles => {
            writer.u8(k::EXTERNAL_FILES);
        }
        Query::Collection => {
            writer.u8(k::COLLECTION);
        }
        Query::Articles => {
            writer.u8(k::ARTICLES);
        }
        Query::Thumbnail(index) => {
            writer.u8(k::THUMBNAIL).usize(index);
        }
        Query::AttachmentPreview(name) => {
            writer.u8(k::ATTACHMENT_PREVIEW).str(name);
        }
        Query::PrintPage(index) => {
            writer.u8(k::PRINT_PAGE).usize(index);
        }
        Query::PrintSize(index) => {
            writer.u8(k::PRINT_SIZE).usize(index);
        }
        Query::Properties => {
            writer.u8(k::PROPERTIES);
        }
        Query::TitleOnThePage => {
            writer.u8(k::TITLE_ON_THE_PAGE);
        }
        Query::HiddenAnnotations => {
            writer.u8(k::HIDDEN_ANNOTATIONS);
        }
        Query::Opening => {
            writer.u8(k::OPENING);
        }
        Query::Preferences => {
            writer.u8(k::PREFERENCES);
        }
        Query::Popups => {
            writer.u8(k::POPUPS);
        }
        Query::Fields => {
            writer.u8(k::FIELDS);
        }
        Query::AccessibilityTree => {
            writer.u8(k::ACCESSIBILITY_TREE);
        }
        Query::Measure(points) => {
            writer.u8(k::MEASURE).usize(points.len());
            for [x, y] in points {
                writer.point((*x, *y));
            }
        }
    }
    Ok(writer.finish())
}

/// A question read on the confined side.
///
/// Owned, because [`Query::Find`] borrows the string a host already has and there is no such
/// string on this side of the pipe — it arrived in the message and has to outlive the reader.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum OwnedQuery {
    /// A question carrying nothing a caller has to keep alive.
    Plain(PlainQuery),
    /// [`Query::Find`], with the string it searches for.
    Find(String),
    /// [`Query::AttachmentPreview`], with the `/EmbeddedFiles` key it names.
    ///
    /// Owned for [`Self::Find`]'s reason: the key belongs to the panel that asked, and nothing on
    /// this side of the transport is holding it.
    AttachmentPreview(String),
    /// [`Query::Measure`], with the path it measures.
    ///
    /// Owned for [`Self::Find`]'s reason: the slice a host passes is the host's own gesture, and
    /// on this side of the pipe the points arrived in the message.
    Measure(Vec<[f32; 2]>),
    /// [`Query::Frame`], with what the host holds.
    Frame(FrameHeld),
}

/// Every carried question that owns nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum PlainQuery {
    PageCount,
    CurrentPage,
    View,
    PageGeometry(usize),
    PageLabel(usize),
    LinkAt((f32, f32)),
    TextAt((f32, f32)),
    FieldAt((f32, f32)),
    Caret {
        at: (f32, f32),
        offset: usize,
    },
    Offset {
        at: (f32, f32),
        point: (f32, f32),
    },
    FieldSelection {
        at: (f32, f32),
        from: usize,
        to: usize,
    },
    FreeTextAt {
        at: (f32, f32),
    },
    Dirty,
    SaveReadsTypingLanguage,
    TimerDue,
    Selection,
    LogicalSelection,
    Focus,
    Screen(ObjectId),
    Annotation(viewer_core::Holding),
    Highlight,
    Reports,
    Readback,
    Text,
    TrustedListReferences,
    Signatures,
    RevocationLocations,
    Outline,
    Layers,
    Attachments,
    ExternalFiles,
    Collection,
    Articles,
    Thumbnail(usize),
    PrintPage(usize),
    PrintSize(usize),
    Properties,
    TitleOnThePage,
    HiddenAnnotations,
    Opening,
    Preferences,
    Popups,
    Fields,
    AccessibilityTree,
}

impl OwnedQuery {
    /// What the host says it holds, where this asks for a frame.
    pub(crate) const fn frame_held(&self) -> Option<FrameHeld> {
        match self {
            Self::Frame(held) => Some(*held),
            _ => None,
        }
    }

    /// `query`, with what it borrows copied. A frame's is asked by a host that holds nothing.
    pub(crate) fn of(query: Query<'_>) -> Self {
        Self::Plain(match query {
            Query::Find(needle) => return Self::Find(needle.to_owned()),
            Query::AttachmentPreview(name) => return Self::AttachmentPreview(name.to_owned()),
            Query::Measure(points) => return Self::Measure(points.to_vec()),
            Query::Frame => return Self::Frame(FrameHeld::default()),
            Query::PageCount => PlainQuery::PageCount,
            Query::CurrentPage => PlainQuery::CurrentPage,
            Query::View => PlainQuery::View,
            Query::PageGeometry(index) => PlainQuery::PageGeometry(index),
            Query::PageLabel(index) => PlainQuery::PageLabel(index),
            Query::LinkAt(at) => PlainQuery::LinkAt(at),
            Query::TextAt(at) => PlainQuery::TextAt(at),
            Query::FieldAt(at) => PlainQuery::FieldAt(at),
            Query::Caret { at, offset } => PlainQuery::Caret { at, offset },
            Query::Offset { at, point } => PlainQuery::Offset { at, point },
            Query::FieldSelection { at, from, to } => PlainQuery::FieldSelection { at, from, to },
            Query::FreeTextAt { at } => PlainQuery::FreeTextAt { at },
            Query::Dirty => PlainQuery::Dirty,
            Query::SaveReadsTypingLanguage => PlainQuery::SaveReadsTypingLanguage,
            Query::TimerDue => PlainQuery::TimerDue,
            Query::Selection => PlainQuery::Selection,
            Query::LogicalSelection => PlainQuery::LogicalSelection,
            Query::Focus => PlainQuery::Focus,
            Query::Screen(object) => PlainQuery::Screen(object),
            Query::Annotation(holding) => PlainQuery::Annotation(holding),
            Query::Highlight => PlainQuery::Highlight,
            Query::Reports => PlainQuery::Reports,
            Query::Readback => PlainQuery::Readback,
            Query::Text => PlainQuery::Text,
            Query::TrustedListReferences => PlainQuery::TrustedListReferences,
            Query::Signatures => PlainQuery::Signatures,
            Query::RevocationLocations => PlainQuery::RevocationLocations,
            Query::Outline => PlainQuery::Outline,
            Query::Layers => PlainQuery::Layers,
            Query::Attachments => PlainQuery::Attachments,
            Query::ExternalFiles => PlainQuery::ExternalFiles,
            Query::Collection => PlainQuery::Collection,
            Query::Articles => PlainQuery::Articles,
            Query::Thumbnail(index) => PlainQuery::Thumbnail(index),
            Query::PrintPage(index) => PlainQuery::PrintPage(index),
            Query::PrintSize(index) => PlainQuery::PrintSize(index),
            Query::Properties => PlainQuery::Properties,
            Query::TitleOnThePage => PlainQuery::TitleOnThePage,
            Query::HiddenAnnotations => PlainQuery::HiddenAnnotations,
            Query::Opening => PlainQuery::Opening,
            Query::Preferences => PlainQuery::Preferences,
            Query::Popups => PlainQuery::Popups,
            Query::Fields => PlainQuery::Fields,
            Query::AccessibilityTree => PlainQuery::AccessibilityTree,
        })
    }

    /// The question, borrowed for as long as this value lives.
    pub(crate) fn as_query(&self) -> Query<'_> {
        match self {
            Self::Find(needle) => Query::Find(needle),
            Self::AttachmentPreview(name) => Query::AttachmentPreview(name),
            Self::Frame(_) => Query::Frame,
            Self::Plain(plain) => match *plain {
                PlainQuery::PageCount => Query::PageCount,
                PlainQuery::CurrentPage => Query::CurrentPage,
                PlainQuery::View => Query::View,
                PlainQuery::PageGeometry(index) => Query::PageGeometry(index),
                PlainQuery::PageLabel(index) => Query::PageLabel(index),
                PlainQuery::LinkAt(at) => Query::LinkAt(at),
                PlainQuery::TextAt(at) => Query::TextAt(at),
                PlainQuery::FieldAt(at) => Query::FieldAt(at),
                PlainQuery::Caret { at, offset } => Query::Caret { at, offset },
                PlainQuery::Offset { at, point } => Query::Offset { at, point },
                PlainQuery::FieldSelection { at, from, to } => {
                    Query::FieldSelection { at, from, to }
                }
                PlainQuery::FreeTextAt { at } => Query::FreeTextAt { at },
                PlainQuery::Dirty => Query::Dirty,
                PlainQuery::SaveReadsTypingLanguage => Query::SaveReadsTypingLanguage,
                PlainQuery::TimerDue => Query::TimerDue,
                PlainQuery::Selection => Query::Selection,
                PlainQuery::LogicalSelection => Query::LogicalSelection,
                PlainQuery::Focus => Query::Focus,
                PlainQuery::Screen(object) => Query::Screen(object),
                PlainQuery::Annotation(holding) => Query::Annotation(holding),
                PlainQuery::Highlight => Query::Highlight,
                PlainQuery::Reports => Query::Reports,
                PlainQuery::Readback => Query::Readback,
                PlainQuery::Text => Query::Text,
                PlainQuery::TrustedListReferences => Query::TrustedListReferences,
                PlainQuery::Signatures => Query::Signatures,
                PlainQuery::RevocationLocations => Query::RevocationLocations,
                PlainQuery::Outline => Query::Outline,
                PlainQuery::Layers => Query::Layers,
                PlainQuery::Attachments => Query::Attachments,
                PlainQuery::ExternalFiles => Query::ExternalFiles,
                PlainQuery::Collection => Query::Collection,
                PlainQuery::Articles => Query::Articles,
                PlainQuery::Thumbnail(index) => Query::Thumbnail(index),
                PlainQuery::PrintPage(index) => Query::PrintPage(index),
                PlainQuery::PrintSize(index) => Query::PrintSize(index),
                PlainQuery::Properties => Query::Properties,
                PlainQuery::TitleOnThePage => Query::TitleOnThePage,
                PlainQuery::HiddenAnnotations => Query::HiddenAnnotations,
                PlainQuery::Opening => Query::Opening,
                PlainQuery::Preferences => Query::Preferences,
                PlainQuery::Popups => Query::Popups,
                PlainQuery::Fields => Query::Fields,
                PlainQuery::AccessibilityTree => Query::AccessibilityTree,
            },
            Self::Measure(points) => Query::Measure(points),
        }
    }
}

/// Reads one question.
///
/// # Errors
///
/// [`ProtocolError`] where a field is truncated, a discriminant is not one this build defines,
/// or bytes are left over.
pub(crate) fn decode_query(bytes: &[u8]) -> Result<OwnedQuery, ProtocolError> {
    use query_kind as k;

    let mut reader = Reader::new(bytes);
    let what = "a query";
    let query = match reader.u8(what)? {
        k::PAGE_COUNT => OwnedQuery::Plain(PlainQuery::PageCount),
        k::CURRENT_PAGE => OwnedQuery::Plain(PlainQuery::CurrentPage),
        k::VIEW => OwnedQuery::Plain(PlainQuery::View),
        k::PAGE_GEOMETRY => {
            OwnedQuery::Plain(PlainQuery::PageGeometry(reader.usize("a page index")?))
        }
        k::PAGE_LABEL => OwnedQuery::Plain(PlainQuery::PageLabel(reader.usize("a page index")?)),
        k::LINK_AT => OwnedQuery::Plain(PlainQuery::LinkAt(reader.point("a point")?)),
        k::TEXT_AT => OwnedQuery::Plain(PlainQuery::TextAt(reader.point("a point")?)),
        k::FIELD_AT => OwnedQuery::Plain(PlainQuery::FieldAt(reader.point("a point")?)),
        k::CARET => OwnedQuery::Plain(PlainQuery::Caret {
            at: reader.point("a point")?,
            offset: reader.usize("a caret offset")?,
        }),
        k::OFFSET => OwnedQuery::Plain(PlainQuery::Offset {
            at: reader.point("a point")?,
            point: reader.point("a point")?,
        }),
        k::FIELD_SELECTION => OwnedQuery::Plain(PlainQuery::FieldSelection {
            at: reader.point("a point")?,
            from: reader.usize("a selection offset")?,
            to: reader.usize("a selection offset")?,
        }),
        k::FREE_TEXT_AT => OwnedQuery::Plain(PlainQuery::FreeTextAt {
            at: reader.point("a point")?,
        }),
        k::DIRTY => OwnedQuery::Plain(PlainQuery::Dirty),
        k::SAVE_READS_TYPING_LANGUAGE => OwnedQuery::Plain(PlainQuery::SaveReadsTypingLanguage),
        k::TIMER_DUE => OwnedQuery::Plain(PlainQuery::TimerDue),
        k::FIND => OwnedQuery::Find(reader.string("a search string")?),
        k::ATTACHMENT_PREVIEW => {
            OwnedQuery::AttachmentPreview(reader.string("an attachment's name")?)
        }
        k::SELECTION => OwnedQuery::Plain(PlainQuery::Selection),
        k::LOGICAL_SELECTION => OwnedQuery::Plain(PlainQuery::LogicalSelection),
        k::FOCUS => OwnedQuery::Plain(PlainQuery::Focus),
        k::SCREEN => OwnedQuery::Plain(PlainQuery::Screen(reader.object("a screen annotation")?)),
        k::ANNOTATION_AT => OwnedQuery::Plain(PlainQuery::Annotation(viewer_core::Holding::At(
            reader.point("a point")?,
        ))),
        k::ANNOTATION_OBJECT => OwnedQuery::Plain(PlainQuery::Annotation(
            viewer_core::Holding::Object(reader.object("an annotation")?),
        )),
        k::HIGHLIGHT => OwnedQuery::Plain(PlainQuery::Highlight),
        k::FRAME => OwnedQuery::Frame(FrameHeld {
            answer: reader.u64("the last frame answer held")?,
            left: reader.bool("whether the pages left are held")?,
        }),
        k::REPORTS => OwnedQuery::Plain(PlainQuery::Reports),
        k::READBACK => OwnedQuery::Plain(PlainQuery::Readback),
        k::TEXT => OwnedQuery::Plain(PlainQuery::Text),
        k::TRUSTED_LIST_REFERENCES => OwnedQuery::Plain(PlainQuery::TrustedListReferences),
        k::SIGNATURES => OwnedQuery::Plain(PlainQuery::Signatures),
        k::REVOCATION_LOCATIONS => OwnedQuery::Plain(PlainQuery::RevocationLocations),
        k::OUTLINE => OwnedQuery::Plain(PlainQuery::Outline),
        k::LAYERS => OwnedQuery::Plain(PlainQuery::Layers),
        k::ATTACHMENTS => OwnedQuery::Plain(PlainQuery::Attachments),
        k::EXTERNAL_FILES => OwnedQuery::Plain(PlainQuery::ExternalFiles),
        k::COLLECTION => OwnedQuery::Plain(PlainQuery::Collection),
        k::ARTICLES => OwnedQuery::Plain(PlainQuery::Articles),
        k::THUMBNAIL => OwnedQuery::Plain(PlainQuery::Thumbnail(reader.usize("a page index")?)),
        k::PRINT_PAGE => OwnedQuery::Plain(PlainQuery::PrintPage(reader.usize("a page index")?)),
        k::PRINT_SIZE => OwnedQuery::Plain(PlainQuery::PrintSize(reader.usize("a page index")?)),
        k::PROPERTIES => OwnedQuery::Plain(PlainQuery::Properties),
        k::TITLE_ON_THE_PAGE => OwnedQuery::Plain(PlainQuery::TitleOnThePage),
        k::HIDDEN_ANNOTATIONS => OwnedQuery::Plain(PlainQuery::HiddenAnnotations),
        k::OPENING => OwnedQuery::Plain(PlainQuery::Opening),
        k::PREFERENCES => OwnedQuery::Plain(PlainQuery::Preferences),
        k::POPUPS => OwnedQuery::Plain(PlainQuery::Popups),
        k::FIELDS => OwnedQuery::Plain(PlainQuery::Fields),
        k::ACCESSIBILITY_TREE => OwnedQuery::Plain(PlainQuery::AccessibilityTree),
        k::MEASURE => OwnedQuery::Measure(reader.list("a measured path", |reader| {
            let (x, y) = reader.point("a measured point")?;
            Ok([x, y])
        })?),
        value => {
            return Err(ProtocolError::Unrecognised {
                what,
                value: u32::from(value),
            });
        }
    };
    reader.end(what)?;
    Ok(query)
}
