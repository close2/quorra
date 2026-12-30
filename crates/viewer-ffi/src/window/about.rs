//! *About* in a C caller's window: what the document says of itself, changed where it is read (ADRs 11314
//! and 11388). The rows and what each does are `viewer_host::about`'s.

use viewer_host::RowAction;
use viewer_host::about;
use viewer_host::native_window::NativeWindow as _;

use super::Window;
use crate::Status;
use crate::panels::Panel;

impl Window {
    /// §14.3's information of the document in front, its fields to be typed in, and beneath it, where the
    /// panel is in sight, what the person changed.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no document is focused.
    pub fn document_panel(&self) -> Result<Panel, Status> {
        let rows = about::rows_of(&self.state.viewer).ok_or(Status::NoAnswer)?;
        let mut panel = Panel::of_rows(&rows);
        if self.shown.changes {
            let document = self.state.documents.focused();
            let lines = viewer_host::past::lines(&self.state.viewer, document);
            panel.goes_on_with(&viewer_host::past::rows(&lines));
        }
        Ok(panel)
    }

    /// The row at `row` of `panel` was acted on: `typed` is what a person typed into a field, and is not
    /// read for any other row.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the rows, [`Status::WrongKind`] for a row that says nothing of the
    /// document, and [`Status::NullArgument`] for a field without words.
    pub fn act_on_a_row(
        &mut self,
        panel: &Panel,
        row: usize,
        typed: Option<&str>,
    ) -> Result<(), Status> {
        let action = panel.says(row)?;
        let command = match action {
            RowAction::Type { key, .. } => {
                Some(about::say(key, Some(typed.ok_or(Status::NullArgument)?)))
            }
            RowAction::SaveKnown => {
                let said = about::saved_beside(&self.state.viewer, &self.state.showing.path);
                self.say(&said);
                None
            }
            said => about::command(said),
        };
        if let Some(command) = command
            && self.a_row_may_act()
        {
            self.dispatch(command);
        }
        self.settle();
        Ok(())
    }
}
