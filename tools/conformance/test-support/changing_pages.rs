//! A document whose pages can be changed in every way a window's page area is changed, for the
//! window tests of ADR 10122: each window keeps a picture it was given until the page's pixels are
//! others, and must be given the new one however they became so.
//!
//! Page one holds a text field, a layer that can be switched off and a line of text; page two is
//! the same size and another colour, so that a picture kept by its size or its place would be the
//! wrong one. A second file of the same shape takes the first's place in its tab (ISO 32000-2
//! §12.6.4.3's Table 203, `/NewWindow` false) and draws its page one in a third colour.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use pdf_syntax::ObjectId;

/// The layer page one's square belongs to.
pub(super) const LAYER: ObjectId = ObjectId::new(6, 0);
/// The outline item that puts the second file in the first's tab.
pub(super) const REPLACE: ObjectId = ObjectId::new(11, 0);
/// The fully qualified name of page one's text field.
pub(super) const FIELD: &str = "Name";

/// The two files in `directory`, made empty first; the path of the first.
pub(super) fn written(directory: &Path) -> PathBuf {
    // A directory left by an earlier run is the one thing to clear; its absence is the usual case.
    let _ = std::fs::remove_dir_all(directory);
    std::fs::create_dir_all(directory).expect("a temporary directory");
    let first = directory.join("a.pdf");
    std::fs::write(&first, file("1 0 0")).expect("the first file is written");
    std::fs::write(directory.join("b.pdf"), file("0 0 1")).expect("the second file is written");
    first
}

/// Two pages, the first with its square in `colour`.
fn file(colour: &str) -> String {
    let one = format!(
        "/OC /Layer BDC {colour} rg 20 20 60 60 re f EMC \
         BT 0 g /F 18 Tf 20 150 Td (Some words) Tj ET"
    );
    let two = "0 0.6 0 rg 20 20 60 60 re f";
    let content = |data: &str| format!("<< /Length {} >>\nstream\n{data}\nendstream", data.len());
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Outlines 10 0 R \
         /AcroForm << /Fields [9 0 R] /DR << /Font << /F 7 0 R >> >> /DA (/F 12 Tf 0 g) >> \
         /OCProperties << /OCGs [6 0 R] /D << /Order [6 0 R] >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /MediaBox [0 0 200 200] \
         /Resources << /Font << /F 7 0 R >> /Properties << /Layer 6 0 R >> >> >>"
            .to_owned(),
        "<< /Type /Page /Parent 2 0 R /Contents 5 0 R /Annots [9 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /Contents 8 0 R >>".to_owned(),
        content(&one),
        "<< /Type /OCG /Name (Layer) >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        content(two),
        format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T ({FIELD}) /F 4 /P 3 0 R \
             /Rect [100 100 180 120] >>"
        ),
        "<< /Type /Outlines /First 11 0 R /Last 11 0 R /Count 1 >>".to_owned(),
        "<< /Title (Other) /Parent 10 0 R \
         /A << /S /GoToR /F (b.pdf) /D [0 /Fit] /NewWindow false >> >>"
            .to_owned(),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(&objects) {
        offsets.push(out.len());
        let _ = write!(out, "{number} 0 obj\n{object}\nendobj\n");
    }
    let xref = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out
}

/// What a step does to the pixels of the page area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pixels {
    /// The page is drawn differently: a window that shows the picture it had shows a wrong page.
    Others,
    /// Only the chrome over the page, or where the page lies, is different: a window that copies
    /// the page again copies it for nothing.
    TheSame,
}

/// What a test asks for before the steps: the page draws its own fields, so that a filled one is a
/// change of the page's pixels rather than of a toolkit's control over them.
pub(super) fn the_page_draws_its_fields() -> viewer_core::Command {
    viewer_core::Command::Delegate(pdf_model::view::WidgetAppearances::Drawn)
}

/// Every kind of change a window makes to its page area, in the order a test turns them, except the
/// ones that are not a command: a resize, and the theme.
pub(super) fn steps() -> Vec<(&'static str, viewer_core::Command, Pixels)> {
    use pdf_model::view::QualifiedName;
    use pdf_model::viewer_preferences::PageLayout;
    use viewer_core::{Command, Edit, Entered, Find, FindDirection, FocusMove, PageTarget};
    use viewer_core::{PointerAction, Selection, Zoom};

    let name = |text: &str| {
        Command::Edit(Edit::SetField {
            field: QualifiedName::root(FIELD),
            value: Entered::Text(text.to_owned()),
        })
    };
    let layer = |on| Command::SetGroup { group: LAYER, on };
    let zoom = |zoom| Command::Zoom { zoom, at: None };
    let moved = |at| Command::Pointer {
        at,
        action: PointerAction::Moved,
    };
    vec![
        ("the pointer moves", moved((100.0, 100.0)), Pixels::TheSame),
        ("it moves again", moved((104.0, 90.0)), Pixels::TheSame),
        (
            "all is selected",
            Command::Select(Selection::All),
            Pixels::TheSame,
        ),
        (
            "nothing is selected",
            Command::Select(Selection::None),
            Pixels::TheSame,
        ),
        (
            "words are found",
            Command::Find(Find::Start {
                needle: "words".to_owned(),
                direction: FindDirection::Forward,
            }),
            Pixels::TheSame,
        ),
        (
            "the find bar closes",
            Command::Find(Find::Stop),
            Pixels::TheSame,
        ),
        (
            "the focus goes to the field",
            Command::Focused(FocusMove::Next),
            Pixels::TheSame,
        ),
        ("the field is filled", name("Ann"), Pixels::Others),
        ("it is filled again", name("Bob"), Pixels::Others),
        ("the edit is undone", Command::Undo, Pixels::Others),
        ("and redone", Command::Redo, Pixels::Others),
        ("the layer goes off", layer(false), Pixels::Others),
        ("the layer comes on", layer(true), Pixels::Others),
        (
            "a note is put down",
            Command::Edit(Edit::Note {
                at: (200.0, 150.0),
                text: "mine".to_owned(),
            }),
            Pixels::Others,
        ),
        ("the note is taken back", Command::Undo, Pixels::Others),
        (
            "the next page",
            Command::GoTo(PageTarget::Next),
            Pixels::Others,
        ),
        (
            "and back",
            Command::GoTo(PageTarget::Previous),
            Pixels::Others,
        ),
        ("a zoom in", zoom(Zoom::In), Pixels::Others),
        ("the page fitted", zoom(Zoom::FitPage), Pixels::Others),
        (
            "a spread",
            Command::Layout(PageLayout::TwoPageLeft),
            Pixels::Others,
        ),
        (
            "one page again",
            Command::Layout(PageLayout::SinglePage),
            Pixels::TheSame,
        ),
        // A document with unsaved changes is not replaced, so the field's edit goes first.
        ("the name is taken back", Command::Undo, Pixels::Others),
        (
            "another file under the same page number",
            Command::Activate(REPLACE),
            Pixels::Others,
        ),
        // The destination fitted the page once; asked for as a mode, it is followed by the resize a
        // test ends with.
        (
            "that page kept fitted",
            zoom(Zoom::FitPage),
            Pixels::TheSame,
        ),
    ]
}
