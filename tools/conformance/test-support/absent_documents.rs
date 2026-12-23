//! What a performance gate says of a row whose document is not on the disk (ADR 9783).
//!
//! A check file's row is a promise about a document. Where the document is absent the row is not
//! judged, and a gate that counted it on one line and passed held nothing of it: with `doc/specs`
//! not checked out, the large file that shows whether opening is incremental went unread and the gate
//! was green. So an absent document fails the run by its path. A checkout that has none of them by
//! choice says so with [`WITHOUT_DOCUMENTS`], and the rows it has are still judged; a run that finds
//! none of its documents fails whatever the variable says, because it measured nothing.
//!
//! Included by `#[path]` from `crates/viewer-ui/tests/launch_path.rs` and
//! `crates/render-raster/tests/turn_path.rs`.

use std::collections::BTreeMap;

/// The variable whose presence accepts a run that lacks some of its check file's documents.
pub(crate) const WITHOUT_DOCUMENTS: &str = "PDFVIEWER_CLOCK_GATES_WITHOUT_DOCUMENTS";

/// Each document a check file names, by its path there, and whether it is on the disk. A document
/// the gate writes itself is not one: it is always there, and says nothing about the checkout.
pub(crate) type Documents = BTreeMap<String, bool>;

/// Whether this run was told that documents may be absent.
pub(crate) fn are_accepted() -> bool {
    std::env::var_os(WITHOUT_DOCUMENTS).is_some()
}

/// Nothing, or the sentence a run over `documents` fails with; `accepted` is [`are_accepted`]'s
/// answer.
pub(crate) fn complaint(documents: &Documents, accepted: bool) -> Option<String> {
    let absent: Vec<&str> = documents
        .iter()
        .filter(|&(_, &here)| !here)
        .map(|(path, _)| path.as_str())
        .collect();
    let (missing, named) = (absent.len(), documents.len());
    if absent.is_empty() {
        return None;
    }
    let absent = absent.join(", ");
    if missing == named {
        return Some(format!(
            "none of the check file's {named} documents is on the disk, so nothing was measured: \
             {absent}"
        ));
    }
    (!accepted).then(|| {
        format!(
            "{missing} of the check file's {named} documents are not on the disk, so their rows \
             were not judged: {absent}. Check them out (doc/verify.md says from where), or set \
             {WITHOUT_DOCUMENTS}=1 to accept a run without them"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::{Documents, WITHOUT_DOCUMENTS, complaint};

    /// `here` documents on the disk and then `absent` that are not.
    fn documents(here: usize, absent: usize) -> Documents {
        (0..here.saturating_add(absent))
            .map(|at| (format!("doc/{at}.pdf"), at < here))
            .collect()
    }

    /// **One absent document of twelve fails and is named**, and passes only where the variable says
    /// documents are not expected; a run that has them all says nothing.
    #[test]
    fn an_absent_document_fails_by_its_path_unless_it_is_accepted() {
        let one_absent = documents(11, 1);
        let said = complaint(&one_absent, false).expect("an absent document is a failure");
        assert!(
            said.contains("1 of the check file's 12 documents"),
            "{said}"
        );
        assert!(said.contains("doc/11.pdf"), "{said}");
        assert!(!said.contains("doc/1.pdf"), "{said}");
        assert!(said.contains(WITHOUT_DOCUMENTS), "{said}");
        assert_eq!(complaint(&one_absent, true), None);
        assert_eq!(complaint(&documents(12, 0), false), None);
    }

    /// A run that has none of its documents measured nothing, accepted or not.
    #[test]
    fn a_run_with_no_document_at_all_fails_whatever_was_accepted() {
        assert!(complaint(&documents(0, 2), true).is_some());
        assert_eq!(complaint(&documents(0, 0), false), None, "a file of no row");
    }
}
