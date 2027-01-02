//! §7.11.4's three file commands in this window — a file attached to the document or to a page, and
//! one removed — and the place of *Save a Copy…*, each on its chord and each answered on a typed
//! line where the toolkit windows put a dialogue.
//!
//! The two attach lines take a path, as Ctrl + O's does and for its reason (ADR 1275): a path
//! typed is the control a chooser is a convenience over. The remove line takes the name a file is
//! filed under, and the names it can take are printed when it opens, because a list to choose from is
//! the toolkit windows' dialogue and this window's equivalent is the sentence beside the line.
//! What the line's answer becomes is `viewer_host::attaching`'s in every window: the file read by
//! `read_to_attach`, the removal by `detach` (ADRs 4147, 8662, 8887).

use viewer_host::answering::{NOT_ANSWERED_YET, NotYet};
use viewer_host::attaching::{self, Files};
use viewer_host::clean::Copying;
use viewer_host::for_people::Choosing;
use winit::keyboard::{Key, NamedKey};

use crate::app::App;
use viewer_ui::chrome::FindBar;

/// The typed line one of the three commands opened, and which command it answers.
#[derive(Debug, Default)]
pub(crate) struct Filing {
    /// The command the line was opened for, while it is open.
    pub(crate) files: Option<Asks>,
    /// The line itself, drawn in the band the find bar and Ctrl + O's line share.
    pub(crate) line: FindBar,
}

/// What the line asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Asks {
    /// One of the three file commands' name.
    Files(Files),
    /// The place of *Save a Copy…*, or of one the worker makes (ADRs 11330, 11375).
    Copy(Option<Copying>),
    /// The place of a document as it once was (ADR 11506).
    Version,
    /// The file of somebody's certificate, for a copy for certain people (ADR 11547).
    Certificate(Box<Choosing>),
}

/// The word in front of the box for each command.
const fn label(asks: &Asks) -> &'static str {
    match asks {
        Asks::Files(Files::AttachToDocument) => "Attach to the document:",
        Asks::Files(Files::AttachToPage) => "Attach to a page:",
        Asks::Files(Files::Detach) => "Remove the attached file:",
        Asks::Copy(None) => "Save a copy as:",
        Asks::Version => "Save this version as:",
        Asks::Copy(Some(Copying::Clean(_))) => "Save a clean copy as:",
        Asks::Copy(Some(Copying::Locked(_))) => "Save a copy with a password as:",
        Asks::Certificate(_) => "The file of a certificate:",
        Asks::Copy(Some(Copying::For(_))) => "Save a copy for these people as:",
        Asks::Copy(Some(Copying::Unlocked)) => "Save a copy without a password as:",
        Asks::Copy(Some(Copying::Unsigned)) => "Save a copy without signatures as:",
        Asks::Copy(Some(Copying::BlackedOut)) => "Save the new file as:",
        Asks::Copy(Some(Copying::Smaller)) => "Save the smaller copy as:",
        Asks::Copy(Some(Copying::Archive(_))) => "Save the archive copy as:",
    }
}

impl App {
    /// One of the three chords: its line over the page, or the sentence that there is nothing for
    /// a removal to choose from.
    ///
    /// The band holds one bar at a time, so the find bar and Ctrl + O's line close first, as
    /// [`Self::choose_a_document`] closes the find bar.
    pub(crate) fn ask_for_files(&mut self, files: Files) {
        let names = match files {
            Files::Detach => match attaching::detachable(&self.viewer) {
                Ok(names) if names.is_empty() => {
                    viewer_host::tell!("note: {}", crate::said(attaching::NOTHING_TO_DETACH));
                    return;
                }
                Ok(names) => names,
                Err(NotYet) => {
                    viewer_host::tell!("note: {NOT_ANSWERED_YET}");
                    return;
                }
            },
            Files::AttachToDocument | Files::AttachToPage => Vec::new(),
        };
        self.open_the_line(Asks::Files(files));
        match files {
            Files::AttachToDocument | Files::AttachToPage => self.begin_beside_the_document(),
            Files::Detach => {
                viewer_host::tell!(
                    "note: {}",
                    crate::said(&format!("attached files: {}", names.join(", ")))
                );
            }
        }
        self.redraw();
    }

    /// The line begins beside the document showing, as Ctrl + O's does.
    fn begin_beside_the_document(&mut self) {
        if let Some(directory) = self.directory.as_deref() {
            let mut beside = directory.to_string_lossy().into_owned();
            if !beside.is_empty() && !beside.ends_with(std::path::MAIN_SEPARATOR) {
                beside.push(std::path::MAIN_SEPARATOR);
            }
            self.filing.line.typed(&beside);
        }
    }

    /// The line for the file of one certificate, after which the card of `choosing` comes back, also where
    /// the line is put away.
    pub(crate) fn ask_for_a_certificate(&mut self, choosing: Choosing) {
        self.open_the_line(Asks::Certificate(Box::new(choosing)));
        self.begin_beside_the_document();
        self.redraw();
    }

    /// The line up, empty, for what it `asks`.
    fn open_the_line(&mut self, asks: Asks) {
        self.close_the_find_bar();
        if self.opener.shown {
            self.opener.toggle();
        }
        self.filing.line = FindBar::default();
        self.filing.line.toggle();
        self.filing.files = Some(asks);
    }

    /// *Save a Copy…*: the line for its place, which starts beside the document and not on the
    /// document itself.
    pub(crate) fn ask_for_a_copy(&mut self, copying: Option<Copying>) {
        let front = self.documents.focused();
        let (directory, name) = copying.as_ref().map_or_else(
            || viewer_host::native_window::saves::copy_asks(&self.viewer, front, &self.path).1,
            |copying| copying.begins(&self.path),
        );
        let is_a_version = copying.is_none() && self.viewer.as_it_was(front).is_some();
        self.open_the_line(if is_a_version {
            Asks::Version
        } else {
            Asks::Copy(copying)
        });
        let beside =
            directory.map_or_else(|| name.clone().into(), |directory| directory.join(&name));
        self.filing.line.typed(&beside.to_string_lossy());
        self.redraw();
    }

    /// The document in front saved as another file at `place`. This window has no dialogue that asks
    /// before a file is written over, so it writes over none.
    pub(crate) fn save_a_copy(&mut self, place: std::path::PathBuf, copying: Option<Copying>) {
        let made_first = copying.as_ref().is_some_and(Copying::is_made_first);
        if place.symlink_metadata().is_ok() {
            self.said_of_a_save(Err(format!(
                "{} is there already; nothing was written",
                place.display()
            )));
            if made_first {
                self.show_the_smaller();
            }
            return;
        }
        // It is made already.
        if made_first {
            self.save_the_smaller(&place);
            return;
        }
        // Nothing is made anew for a document as it once was: its bytes are the file.
        if copying.is_none()
            && let Some(bytes) = self.viewer.as_it_was(self.documents.focused())
        {
            self.said_of_a_save(viewer_host::saving::copied_whole(&place, &bytes));
            return;
        }
        self.copy_to = Some(viewer_host::clean::CopyTo {
            document: self.documents.focused(),
            place,
            copying,
        });
        self.dispatch(viewer_core::Command::Save);
    }

    /// Whether a line is up that takes what is typed: [`Self::typed_line_key`]'s.
    pub(crate) fn typed_line_is_up(&self) -> bool {
        self.opener.shown || self.filing.files.is_some()
    }

    /// A key press for whichever typed line is open, Ctrl + O's or one of the file chords',
    /// and `false` where neither is.
    pub(crate) fn typed_line_key(&mut self, key: &Key<&str>) -> bool {
        if self.opener.shown {
            self.open_key(key);
        } else if self.filing.files.is_some() {
            self.filing_key(key);
        } else {
            return false;
        }
        true
    }

    /// A key press while the line is open. Every key is the line's, which is the find bar's rule.
    fn filing_key(&mut self, key: &Key<&str>) {
        match key {
            Key::Named(NamedKey::Escape) => {
                let asks = self.filing.files.take();
                self.close_filing();
                if let Some(Asks::Certificate(choosing)) = asks {
                    self.a_certificate_chosen(*choosing, None);
                }
                self.show_the_smaller();
            }
            Key::Named(NamedKey::Enter) => {
                let typed = std::mem::take(&mut self.filing.line.needle);
                let files = self.filing.files.clone();
                self.close_filing();
                if let Some(Asks::Certificate(choosing)) = files {
                    self.a_certificate_chosen(
                        *choosing,
                        Some(&*typed).filter(|typed| !typed.is_empty()),
                    );
                } else if let Some(files) = files
                    && !typed.is_empty()
                {
                    match files {
                        Asks::Files(files) => self.file(files, &typed),
                        Asks::Copy(copying) => self.save_a_copy(typed.into(), copying),
                        // Answered above, whatever was typed.
                        Asks::Certificate(_) => {}
                        Asks::Version => self.save_a_copy(typed.into(), None),
                    }
                } else {
                    self.show_the_smaller();
                }
            }
            Key::Named(NamedKey::Backspace) => {
                self.filing.line.backspace();
            }
            Key::Named(NamedKey::Space) => {
                self.filing.line.typed(" ");
            }
            Key::Character(text) if !text.is_empty() => {
                self.filing.line.typed(text);
            }
            // An arrow, a function key: taken anyway, as Ctrl + O's line takes them.
            _ => {}
        }
        self.redraw();
    }

    /// What the line's answer does: the file read and attached, or carried to the next press on
    /// the page (§12.5.6.15), or the file filed under the typed name removed.
    fn file(&mut self, files: Files, typed: &str) {
        match files {
            Files::Detach => self.dispatch(attaching::detach(typed)),
            Files::AttachToDocument | Files::AttachToPage => {
                match attaching::read_to_attach(std::path::Path::new(typed)) {
                    Err(refused) => viewer_host::tell!("note: {}", crate::said(&refused)),
                    Ok(chosen) if files == Files::AttachToPage => {
                        let said = self.arranging.carry(chosen);
                        self.mind_the_tools();
                        viewer_host::tell!("note: {}", crate::said(&said));
                    }
                    Ok(chosen) => {
                        self.dispatch(chosen.into_command(viewer_core::AttachHome::Document));
                    }
                }
            }
        }
    }

    /// Takes the line down, whatever it was open for.
    pub(crate) fn close_filing(&mut self) {
        self.filing = Filing::default();
    }

    /// The line, where it is open, drawn where the find bar is drawn.
    pub(crate) fn filing_list(&self, width: u32) -> Option<pdf_render::DisplayList> {
        let files = self.filing.files.as_ref()?;
        let chrome = self.chrome.as_ref()?;
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        self.filing
            .line
            .draw_labelled(chrome, width, scale, label(files))
    }
}

#[cfg(test)]
mod tests {
    use super::{Asks, Copying, Files, label};

    /// Each line says which of the three commands it answers, and no two say the same.
    #[test]
    fn each_line_names_its_command() {
        let labels = [
            label(&Asks::Files(Files::AttachToDocument)),
            label(&Asks::Files(Files::AttachToPage)),
            label(&Asks::Files(Files::Detach)),
            label(&Asks::Copy(None)),
            label(&Asks::Copy(Some(Copying::Clean(
                viewer_host::clean::Without::default(),
            )))),
            label(&Asks::Copy(Some(Copying::Unlocked))),
        ];
        assert_ne!(labels[3], labels[4]);
        assert_ne!(labels[4], labels[5]);
        assert!(labels[0].contains("document") && labels[1].contains("page"));
        assert!(labels[2].starts_with("Remove"));
        assert_ne!(labels[0], labels[1]);
    }
}
