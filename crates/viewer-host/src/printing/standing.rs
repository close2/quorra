//! The document in front as it stands, in bytes, for a print that reads a file rather than this
//! window's own viewer (ADR 11757).
//!
//! What a person did since the file was opened is in the viewer's log and in no file, so a job over
//! the file alone would print the page without it. The log is written out as a save would write it
//! ([`viewer_core::Command::Save`]), and nothing takes the place of that: where it cannot be
//! written the print is not made, and the reason is the save's own.

use pdf_model::restriction::Operation;
use pdf_syntax::file::FileBytes;
use viewer_core::{Command, CopyProtection, DocumentId, Event};
use viewer_seat::Seat;

/// How many answers a save is given before it is taken to be going round: the whole copy an update
/// was refused for is one, and the question an XFA form's `preSave` puts is one before each.
const ANSWERS: usize = 4;

/// What [`as_it_stands`] found.
#[derive(Debug)]
pub struct AsItStands {
    /// The file, or the sentence saying why there is none.
    pub bytes: Result<FileBytes, String>,
    /// What else the viewer said on the way, which the window takes in as any command's events.
    pub others: Vec<Event>,
}

/// The bytes of `document`, which is the one in front, with everything a person did to it.
///
/// Nothing is marked as saved: no [`Command::Written`] follows, so the document is as unsaved as it
/// was. A question the viewer puts is about writing the person's file, which this does not, and is
/// answered with yes.
#[must_use]
pub fn as_it_stands(viewer: &mut Seat, document: DocumentId) -> AsItStands {
    let mut others = Vec::new();
    let file = |viewer: &Seat| {
        viewer
            .file_of(document)
            .ok_or_else(|| crate::asker::ASKER_GONE.to_owned())
    };
    if !crate::keeping::is_changed(viewer, document) {
        return AsItStands {
            bytes: file(viewer),
            others,
        };
    }
    let mut next = Some(Command::Save);
    let mut found = None;
    let mut why = None;
    for _ in 0..ANSWERS {
        let Some(command) = next.take() else {
            break;
        };
        // Every event of the answer is read, those behind the bytes among them: what a save leaves
        // out is said after it.
        for event in viewer.handle(command) {
            match event {
                Event::Saved { bytes, .. } | Event::FreshCopy { bytes, .. } => {
                    found = Some(Ok(bytes.into()));
                }
                Event::Appended { update, .. } => {
                    found =
                        Some(file(viewer).and_then(|original| {
                            crate::saving::with_an_update(&original, &update)
                        }));
                }
                Event::FreshCopyOffered { document, .. } => {
                    next = Some(Command::SaveFreshCopy {
                        document,
                        protection: CopyProtection::Carried,
                    });
                }
                Event::Asking {
                    document,
                    operation: Operation::Save,
                    ..
                } => {
                    next = Some(Command::Answer {
                        document,
                        proceed: true,
                    });
                }
                Event::Reported { ref notes, .. } if *notes == [viewer_core::NOTHING_TO_SAVE] => {
                    found = Some(file(viewer));
                }
                Event::Reported { ref notes, .. } | Event::Refused { ref notes, .. } => {
                    why = Some(notes.join("; "));
                    others.push(event);
                }
                event => others.push(event),
            }
        }
    }
    let bytes = found.unwrap_or_else(|| {
        Err(why.unwrap_or_else(|| "the viewer wrote no file and gave no reason".to_owned()))
    });
    AsItStands {
        bytes: bytes.map_err(|why| {
            format!("Your changes cannot be put into the print, so nothing was printed: {why}")
        }),
        others,
    }
}
