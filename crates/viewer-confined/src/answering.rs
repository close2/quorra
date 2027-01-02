//! Which [`Reply`] answers which [`Query`]: the host reads an answer against the question it
//! asked, so a worker that answers another question is named rather than believed (review
//! 2385's W09).
//!
//! The transport is one question and one answer, so a reply of the wrong variant is never a stale
//! answer; it is a worker that broke the contract, and [`crate::Confined::query`] ends it as it
//! ends one that sends a frame this build does not define.
//!
//! **One arm per question, and no wildcard**, so that a question added to
//! [`viewer_core::Query`] stops this crate's build until somebody has said which reply it takes.
//! [`Reply::None`] answers every question but [`Query::TimerDue`]: the core answers it when no
//! document is focused, and where a question names a page or a place that is not showing.
//! `Query::TimerDue` is answered over every document, focused or not, so it always has its own.

use viewer_core::Query;

use crate::Reply;

/// `Ok` where `reply` is an answer the core gives to `query`; else the name of the reply the
/// question takes.
pub(crate) fn check(query: Query<'_>, reply: &Reply) -> Result<(), &'static str> {
    let (takes, name) = match query {
        Query::TimerDue => {
            return if matches!(reply, Reply::TimerDue(_)) {
                Ok(())
            } else {
                Err("Reply::TimerDue")
            };
        }
        Query::PageCount => (matches!(reply, Reply::Count(_)), "Reply::Count"),
        Query::CurrentPage => (matches!(reply, Reply::Page { .. }), "Reply::Page"),
        Query::PageGeometry(_) => (matches!(reply, Reply::Geometry(_)), "Reply::Geometry"),
        Query::View => (matches!(reply, Reply::View(_)), "Reply::View"),
        Query::Outline => (matches!(reply, Reply::Outline(_)), "Reply::Outline"),
        Query::Layers => (matches!(reply, Reply::Layers(_)), "Reply::Layers"),
        Query::Attachments => (matches!(reply, Reply::Attachments(_)), "Reply::Attachments"),
        Query::ExternalFiles => (
            matches!(reply, Reply::ExternalFiles(_)),
            "Reply::ExternalFiles",
        ),
        Query::Collection => (
            matches!(reply, Reply::Collection { .. }),
            "Reply::Collection",
        ),
        Query::Articles => (matches!(reply, Reply::Articles(_)), "Reply::Articles"),
        Query::PageLabel(_) | Query::TitleOnThePage => {
            (matches!(reply, Reply::Label(_)), "Reply::Label")
        }
        Query::HiddenAnnotations => (
            matches!(reply, Reply::HiddenAnnotations(_)),
            "Reply::HiddenAnnotations",
        ),
        Query::Thumbnail(_) | Query::AttachmentPreview(_) => {
            (matches!(reply, Reply::Thumbnail(_)), "Reply::Thumbnail")
        }
        Query::PrintPage(_) => (matches!(reply, Reply::PrintPage { .. }), "Reply::PrintPage"),
        Query::PrintSize(_) => (matches!(reply, Reply::PrintSize(_)), "Reply::PrintSize"),
        Query::LinkAt(_) => (matches!(reply, Reply::Link(_)), "Reply::Link"),
        Query::TextAt(_) => (matches!(reply, Reply::OverText(_)), "Reply::OverText"),
        Query::FieldAt(_) => (matches!(reply, Reply::Field { .. }), "Reply::Field"),
        Query::Fields => (matches!(reply, Reply::Fields(_)), "Reply::Fields"),
        Query::Caret { .. } => (matches!(reply, Reply::Caret { .. }), "Reply::Caret"),
        Query::Offset { .. } => (matches!(reply, Reply::Offset(_)), "Reply::Offset"),
        Query::FieldSelection { .. } => (
            matches!(reply, Reply::FieldSelection(_)),
            "Reply::FieldSelection",
        ),
        Query::FreeTextAt { .. } => (matches!(reply, Reply::FreeText { .. }), "Reply::FreeText"),
        Query::Measure(_) => (matches!(reply, Reply::Measured { .. }), "Reply::Measured"),
        Query::Dirty => (matches!(reply, Reply::Dirty(_)), "Reply::Dirty"),
        Query::SaveReadsTypingLanguage => (
            matches!(reply, Reply::SaveReadsTypingLanguage(_)),
            "Reply::SaveReadsTypingLanguage",
        ),
        Query::Properties => (
            matches!(reply, Reply::Properties { .. }),
            "Reply::Properties",
        ),
        Query::Opening => (matches!(reply, Reply::Opening(_)), "Reply::Opening"),
        Query::Preferences => (matches!(reply, Reply::Preferences(_)), "Reply::Preferences"),
        Query::Find(_) => (matches!(reply, Reply::Found(_)), "Reply::Found"),
        Query::LogicalSelection => (
            matches!(reply, Reply::LogicalSelection(_)),
            "Reply::LogicalSelection",
        ),
        Query::Focus => (matches!(reply, Reply::Focus { .. }), "Reply::Focus"),
        Query::Screen(_) => (matches!(reply, Reply::Screen(_)), "Reply::Screen"),
        Query::Annotation(_) => (
            matches!(reply, Reply::Annotation { .. }),
            "Reply::Annotation",
        ),
        Query::Highlight => (matches!(reply, Reply::Highlighted(_)), "Reply::Highlighted"),
        Query::Popups => (matches!(reply, Reply::Popups(_)), "Reply::Popups"),
        Query::Selection => (matches!(reply, Reply::Selected { .. }), "Reply::Selected"),
        Query::Frame => (matches!(reply, Reply::Frame(_)), "Reply::Frame"),
        Query::AccessibilityTree => (
            matches!(reply, Reply::Accessibility(_)),
            "Reply::Accessibility",
        ),
        Query::Reports => (matches!(reply, Reply::Reports(_)), "Reply::Reports"),
        Query::Readback => (matches!(reply, Reply::Readback(_)), "Reply::Readback"),
        Query::Text => (matches!(reply, Reply::Text(_)), "Reply::Text"),
        Query::TrustedListReferences => (
            matches!(reply, Reply::TrustedListReferences(_)),
            "Reply::TrustedListReferences",
        ),
        Query::Signatures => (matches!(reply, Reply::Signatures(_)), "Reply::Signatures"),
        Query::RevocationLocations => (
            matches!(reply, Reply::RevocationLocations(_)),
            "Reply::RevocationLocations",
        ),
    };
    if takes || matches!(reply, Reply::None) {
        Ok(())
    } else {
        Err(name)
    }
}

#[cfg(test)]
mod tests {
    use viewer_core::Query;

    use super::check;
    use crate::Reply;

    /// Review 2385's W09: the answer to one question is not an answer to another.
    #[test]
    fn a_reply_of_another_question_is_not_an_answer() {
        assert_eq!(check(Query::Frame, &Reply::Count(3)), Err("Reply::Frame"));
        assert_eq!(
            check(Query::Focus, &Reply::Dirty(true)),
            Err("Reply::Focus")
        );
        assert_eq!(check(Query::PageCount, &Reply::Count(3)), Ok(()));
        assert_eq!(check(Query::Frame, &Reply::None), Ok(()));
        assert_eq!(check(Query::TimerDue, &Reply::None), Err("Reply::TimerDue"));
        assert_eq!(check(Query::TimerDue, &Reply::TimerDue(None)), Ok(()));
    }
}
