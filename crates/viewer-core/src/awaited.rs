//! The files a document asked its host for and has not been given: what each was wanted for, whole.
//!
//! ISO 32000-2 §12.6.2 makes `/Next` a sequence of actions and §12.6.3 gives a document, a page and
//! an annotation triggers of their own, so two files may be wanted for one purpose before a host
//! has answered for either — an open action's import and page one's. Each is asked about
//! ([`crate::Event::NeedsFile`]) and each is kept here, so that the bytes that answer the second
//! are read as the second, and a decline names the file it declined (ADR 9838).

use pdf_model::action::{EmbeddedGoTo, ImportData, RemoteAct, RemoteGoTo, ThreadJump};

use crate::command::Purpose;
use crate::questions::MAX_REQUESTS;

/// One action suspended at the file it names, until the host supplies it or declines.
///
/// The whole action rather than what is left of it: what each says about a page is read in the
/// document that has not arrived, and means nothing in this one (ADRs 1227, 1239).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Requested {
    /// §12.7.6.4's import, or Annex O's `fdf`.
    Import(ImportData),
    /// §12.6.4.4's embedded go-to, suspended at Table 204's `/F` until the root document arrives.
    /// `pdf_model::action::MAX_TARGET_DEPTH` bounded its path when the action was read.
    Root(EmbeddedGoTo),
    /// §12.6.4.3's remote go-to and §12.6.4.6's launch, suspended at Table 203's and Table 207's
    /// `/F`.
    Document(RemoteGoTo),
    /// §12.7.8's named page in a second file, by that file's name: what waits for it is in the
    /// document's view state (`pdf_model::view::ViewState::file_awaited`).
    NamedPage(String),
    /// §12.6.4.7's thread action, suspended at Table 209's `/F`.
    Thread(ThreadJump),
}

impl Requested {
    /// What the host is told the file is wanted for.
    pub(crate) const fn purpose(&self) -> Purpose {
        match self {
            Self::Import(_) => Purpose::ImportData,
            Self::Root(_) => Purpose::TargetRoot,
            Self::Document(remote) => purpose_of(remote.act),
            Self::NamedPage(_) => Purpose::NamedPage,
            Self::Thread(_) => Purpose::ThreadDocument,
        }
    }

    /// The file as the document named it; empty where an action of the kind names none, which is
    /// never one that asks.
    pub(crate) fn name(&self) -> &str {
        use pdf_model::action::TargetRoot;
        match self {
            Self::Import(import) => &import.file,
            Self::Root(target) => target.root.as_ref().map_or("", TargetRoot::name),
            Self::Document(remote) => remote.file.name(),
            Self::NamedPage(file) => file,
            Self::Thread(threaded) => threaded.file.as_ref().map_or("", TargetRoot::name),
        }
    }
}

/// Which question a host is asked for the file one of the two acts named.
pub(crate) const fn purpose_of(act: RemoteAct) -> Purpose {
    match act {
        RemoteAct::GoTo => Purpose::RemoteDocument,
        RemoteAct::Launch => Purpose::LaunchDocument,
    }
}

/// The requests one document has open, in the order they were asked — the order
/// [`crate::questions::Questions`] holds their questions in, under the same bound, so that a
/// question's place among those of its purpose is its request's here.
#[derive(Debug, Default)]
pub(crate) struct Awaited(Vec<Requested>);

impl Awaited {
    /// Keeps `requested`, letting go of the oldest for its purpose past [`MAX_REQUESTS`].
    pub(crate) fn push(&mut self, requested: Requested) {
        let purpose = requested.purpose();
        let same = |one: &Requested| one.purpose() == purpose;
        if self.0.iter().filter(|one| same(one)).count() >= MAX_REQUESTS
            && let Some(oldest) = self.0.iter().position(same)
        {
            self.0.remove(oldest);
        }
        self.0.push(requested);
    }

    /// Whether a second file for §12.7.8's named pages is asked for already, which is asked one file
    /// at a time.
    pub(crate) fn wants_a_named_page(&self) -> bool {
        self.0
            .iter()
            .any(|one| matches!(one, Requested::NamedPage(_)))
    }

    /// Takes the request that is `place`th, from zero, among those for `purpose`.
    pub(crate) fn take(&mut self, purpose: Purpose, place: usize) -> Option<Requested> {
        let at = self
            .0
            .iter()
            .enumerate()
            .filter(|(_, one)| one.purpose() == purpose)
            .map(|(at, _)| at)
            .nth(place)?;
        Some(self.0.remove(at))
    }
}

#[cfg(test)]
mod tests {
    use super::{Awaited, Requested};
    use crate::command::Purpose;
    use crate::questions::MAX_REQUESTS;

    /// A file is taken by its place among those wanted for the same purpose, whatever else waits
    /// between them.
    #[test]
    fn a_request_is_taken_by_its_place_among_its_own_kind() {
        let import = |file: &str| {
            Requested::Import(pdf_model::action::ImportData {
                file: file.to_owned(),
                format: pdf_model::action::DataFormat::Fdf,
            })
        };
        let mut awaited = Awaited::default();
        awaited.push(import("a.fdf"));
        awaited.push(Requested::NamedPage("library.pdf".to_owned()));
        awaited.push(import("b.fdf"));
        assert_eq!(awaited.take(Purpose::ImportData, 1), Some(import("b.fdf")));
        assert_eq!(awaited.take(Purpose::ImportData, 1), None);
        assert_eq!(awaited.take(Purpose::ImportData, 0), Some(import("a.fdf")));
        assert!(awaited.take(Purpose::NamedPage, 0).is_some());
    }

    /// A document that asks on every page turn of a host that answers none keeps a bounded list.
    #[test]
    fn requests_nobody_answers_are_bounded() {
        let mut awaited = Awaited::default();
        for index in 0..MAX_REQUESTS.saturating_mul(2) {
            awaited.push(Requested::NamedPage(index.to_string()));
        }
        assert_eq!(
            awaited.take(Purpose::NamedPage, 0),
            Some(Requested::NamedPage(MAX_REQUESTS.to_string()))
        );
        assert_eq!(awaited.take(Purpose::NamedPage, MAX_REQUESTS), None);
    }
}
