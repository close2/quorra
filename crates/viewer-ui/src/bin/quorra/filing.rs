//! §7.11.4's three file commands in this window: a file attached to the document or to a page,
//! and one removed, each on its chord (`viewer_host::WindowAct::Files`) and each answered on a
//! typed line where the toolkit windows put a dialogue.
//!
//! The two attach lines take a path, as Ctrl + O's does and for its reason (ADR 1275): a path
//! typed is the control a chooser is a convenience over. The remove line takes the name a file is
//! filed under, and the names it can take are printed when it opens, because a list to choose from is
//! the toolkit windows' dialogue and this window's equivalent is the sentence beside the line.
//! What the line's answer becomes is `viewer_host::attaching`'s in every window: the file read by
//! `read_to_attach`, the removal by `detach` (ADRs 4147, 8662, 8887).

use viewer_host::answering::{NOT_ANSWERED_YET, NotYet};
use viewer_host::attaching::{self, Files};
use winit::keyboard::{Key, NamedKey};

use crate::app::App;
use viewer_ui::chrome::FindBar;

/// The typed line one of the three commands opened, and which command it answers.
#[derive(Debug, Default)]
pub(crate) struct Filing {
    /// The command the line was opened for, while it is open.
    pub(crate) files: Option<Files>,
    /// The line itself, drawn in the band the find bar and Ctrl + O's line share.
    pub(crate) line: FindBar,
}

/// The word in front of the box for each command.
const fn label(files: Files) -> &'static str {
    match files {
        Files::AttachToDocument => "Attach to the document:",
        Files::AttachToPage => "Attach to a page:",
        Files::Detach => "Remove the attached file:",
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
        self.close_the_find_bar();
        if self.opener.shown {
            self.opener.toggle();
        }
        self.filing.line = FindBar::default();
        self.filing.line.toggle();
        self.filing.files = Some(files);
        match files {
            // Beside the document showing, as Ctrl + O's line begins.
            Files::AttachToDocument | Files::AttachToPage => {
                if let Some(directory) = self.directory.as_deref() {
                    let mut beside = directory.to_string_lossy().into_owned();
                    if !beside.is_empty() && !beside.ends_with(std::path::MAIN_SEPARATOR) {
                        beside.push(std::path::MAIN_SEPARATOR);
                    }
                    self.filing.line.typed(&beside);
                }
            }
            Files::Detach => {
                viewer_host::tell!(
                    "note: {}",
                    crate::said(&format!("attached files: {}", names.join(", ")))
                );
            }
        }
        self.redraw();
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
            Key::Named(NamedKey::Escape) => self.close_filing(),
            Key::Named(NamedKey::Enter) => {
                let typed = std::mem::take(&mut self.filing.line.needle);
                let files = self.filing.files;
                self.close_filing();
                if let Some(files) = files
                    && !typed.is_empty()
                {
                    self.file(files, &typed);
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
        let files = self.filing.files?;
        let chrome = self.chrome.as_ref()?;
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        self.filing
            .line
            .draw_labelled(chrome, width, scale, label(files))
    }
}

#[cfg(test)]
mod tests {
    use super::{Files, label};

    /// Each line says which of the three commands it answers, and no two say the same.
    #[test]
    fn each_line_names_its_command() {
        let labels = [
            label(Files::AttachToDocument),
            label(Files::AttachToPage),
            label(Files::Detach),
        ];
        assert!(labels[0].contains("document") && labels[1].contains("page"));
        assert!(labels[2].starts_with("Remove"));
        assert_ne!(labels[0], labels[1]);
    }
}
