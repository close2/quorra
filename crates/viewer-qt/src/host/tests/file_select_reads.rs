//! ISO 32000-2 §12.7.5.3, Table 231 bit 21: a file-select control's file is read once, when the
//! person finishes with the field, never per keystroke (ADR 1216, ADR 3041). Drives the Qt host's
//! Rust callbacks without a `QApplication`, as `textEdited` and `editingFinished` call them.

use std::io::Write as _;
use std::path::PathBuf;
use std::time::Instant;

use super::Host;
use pdf_model::view::WidgetAppearances;
use viewer_core::{Answer, Query};
use viewer_host::native_window::NativeWindow as _;
use viewer_host::{ReaderWords, Scripts, Settings, trace::Trace};

/// A form whose one field, on its first page of two, is a single-line text field with Table 231
/// bit 21 set.
fn file_select_form() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] \
         /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 5 0 R >> >> >> >>",
        "<< /Type /Pages /Kids [3 0 R 6 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Tx /T (upload) /Ff 1048576 \
         /Rect [20 300 220 330] /DA (/Helv 12 Tf 0 g) >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] >>",
    ];
    assembled(&objects)
}

/// [`file_select_form`]'s first page with a push button beside the field, both on one layer, which
/// the button's §12.6.4.13 action turns off: §8.11.3.3's `/OC` leaves a host no control to place.
fn form_that_hides_its_controls() -> Vec<u8> {
    assembled(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 6 0 R] \
         /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 5 0 R >> >> >> \
         /OCProperties << /OCGs [7 0 R] /D << >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R 6 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Tx /T (upload) /OC 7 0 R /Ff 1048576 \
         /Rect [20 300 220 330] /DA (/Helv 12 Tf 0 g) >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Btn /T (hide) /OC 7 0 R /Ff 65536 \
         /Rect [20 200 220 230] /A << /S /SetOCGState /State [/OFF 7 0 R] >> >>",
        "<< /Type /OCG /Name (Form) >>",
    ])
}

/// A file of these objects, numbered from one, the first its catalogue.
fn assembled(objects: &[&str]) -> Vec<u8> {
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, object) in objects.iter().enumerate() {
        offsets.push(bytes.len());
        write!(
            bytes,
            "{} 0 obj\n{object}\nendobj\n",
            index.saturating_add(1)
        )
        .expect("write into bytes");
    }
    let xref = bytes.len();
    let size = objects.len().saturating_add(1);
    write!(bytes, "xref\n0 {size}\n0000000000 65535 f \n").expect("write xref header");
    for offset in offsets {
        writeln!(bytes, "{offset:010} 00000 n ").expect("write xref entry");
    }
    write!(
        bytes,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    )
    .expect("write trailer");
    bytes
}

fn temporary(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("pdf-viewer-qt-{name}-{}", std::process::id()))
}

#[test]
fn a_typed_path_is_read_once_when_the_field_is_committed() {
    let document = temporary("file-select.pdf");
    std::fs::write(&document, file_select_form()).expect("write the form");
    let chosen = temporary("file-select-chosen.txt");
    std::fs::write(&chosen, b"typed").expect("write the chosen file");
    let path = chosen.to_string_lossy().into_owned();

    let mut host = Host::open(
        &document,
        None,
        WidgetAppearances::Delegated,
        Settings {
            restrictions: viewer_core::RestrictionPolicy::uniform(
                viewer_core::RestrictionLevel::Off,
            ),
            links: viewer_host::Links::Refuse,
            remote_documents: viewer_host::RemoteDocuments::Refuse,
            embedded_documents: viewer_host::EmbeddedDocuments::Refuse,
            submissions: viewer_host::Submissions::Refuse,
            separations: false,
            scripts: Scripts::Off,
            launched_documents: viewer_host::LaunchedDocuments::Refuse,
            media_files: viewer_host::MediaFiles::Refuse,
            import_data: viewer_host::ImportedData::Ask,
            full_screen: viewer_host::FullScreen::Ask,
            print_losses: viewer_host::printing::PrintLosses::Ask,
        },
        ReaderWords::default(),
        Trace::off(Instant::now()),
    )
    .expect("the form opens in the Qt host");
    host.resized(800, 1000, 1.0);
    super::drawn(&mut host);
    let index = host
        .control_named("upload")
        .expect("the file-select field has a placed Qt control");

    let before = viewer_host::chosen_reads();
    for end in 1..=path.len() {
        if let Some(prefix) = path.get(..end) {
            host.set_control(index, prefix);
        }
    }
    assert_eq!(
        viewer_host::chosen_reads(),
        before,
        "no keystroke reads a file"
    );
    host.commit_control(index, true);
    // The keyboard leaving after Enter is `editingFinished` again, and finds nothing typed.
    host.commit_control(index, false);
    assert_eq!(
        viewer_host::chosen_reads(),
        before.saturating_add(1),
        "one read for the typed path and its commit"
    );

    let Answer::Fields(fields) = host.state.viewer.query(Query::Fields) else {
        panic!("the host answers its fields");
    };
    let value = fields
        .into_iter()
        .find(|field| field.name.qualified == "upload")
        .and_then(|field| field.value)
        .map(|value| value.text);
    let _ = std::fs::remove_file(&document);
    let _ = std::fs::remove_file(&chosen);
    assert_eq!(
        value.as_deref(),
        Some(path.as_str()),
        "the path is the field's text"
    );
}

/// Table 231 bit 21's file is read as its page is left, whatever turned the page: the wheel turns it
/// with the keyboard still in the control, which goes with the page before Qt says anything of it
/// (3224-S03, ADR 9986).
#[test]
fn a_field_being_typed_in_is_finished_with_as_the_wheel_turns_its_page() {
    let directory = std::env::temp_dir().join(format!("quorra-qt-wheel-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a temporary directory");
    let (form, chosen) = (directory.join("form.pdf"), directory.join("chosen.txt"));
    // One column of pages, which the wheel moves through, and a second page tall enough to put the
    // first out of the window.
    let two_pages = String::from_utf8(file_select_form())
        .expect("the form is ASCII")
        .replace("/Catalog", "/Catalog /PageLayout /OneColumn")
        .replace(
            "/Kids [3 0 R] /Count 1",
            "/Kids [3 0 R << /Type /Page /MediaBox [0 0 400 1600] >>] /Count 2",
        );
    std::fs::write(&form, two_pages).expect("the form is written");
    std::fs::write(&chosen, b"typed").expect("the chosen file is written");
    let mut host = super::opened(&form);
    let index = host.control_named("upload").expect("the field's control");
    let _ = host.take_update();
    host.set_control(index, &chosen.to_string_lossy());
    let before = viewer_host::chosen_reads();
    for _ in 0..40 {
        host.scrolled(0.0, -120.0, false);
        super::drawn(&mut host);
        if host.control_named("upload").is_none() {
            break;
        }
    }
    assert!(
        host.control_named("upload").is_none(),
        "the page has turned"
    );
    assert_eq!(
        viewer_host::chosen_reads(),
        before.saturating_add(1),
        "the file is read as the field is left"
    );
    host.commit_control(index, false);
    assert_eq!(
        viewer_host::chosen_reads(),
        before.saturating_add(1),
        "once"
    );
    host.dispatch(viewer_core::Command::GoTo(viewer_core::PageTarget::First));
    super::drawn(&mut host);
    assert_eq!(held(&host), Some(chosen.to_string_lossy().into_owned()));
    let _ = std::fs::remove_dir_all(&directory);
}

/// The path the field of the document in front holds.
fn held(host: &Host) -> Option<String> {
    let Answer::Fields(fields) = host.state.viewer.query(Query::Fields) else {
        panic!("the host answers its fields");
    };
    fields
        .into_iter()
        .find(|field| field.name.qualified == "upload")
        .and_then(|field| field.value)
        .map(|value| value.text)
        .filter(|text| !text.is_empty())
}

/// Table 231 bit 21 beside §12.7.4.2: a field's name is its document's. A path typed into one
/// copy of a form is committed there when the person leaves it for the other copy, whose own
/// commit reads no file; and the other copy's controls are built afresh, since a widget keeps
/// what was typed (ADRs 9603, 9752).
#[test]
fn a_path_typed_before_a_tab_change_is_read_for_the_document_it_was_typed_in() {
    let directory =
        std::env::temp_dir().join(format!("quorra-qt-two-forms-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a temporary directory");
    let (first, second) = (directory.join("first.pdf"), directory.join("second.pdf"));
    let chosen = directory.join("chosen.txt");
    std::fs::write(&first, file_select_form()).expect("the first form is written");
    std::fs::write(&second, file_select_form()).expect("the second form is written");
    std::fs::write(&chosen, b"typed").expect("the chosen file is written");
    let mut host = super::opened(&first);
    host.state
        .arrivals
        .wait(viewer_host::Named::file(second), true);
    host.open_the_next();
    super::drawn(&mut host);
    assert_eq!(host.documents().len(), 2, "the second form has its tab");

    let index = host.control_named("upload").expect("the first's control");
    host.set_control(index, &chosen.to_string_lossy());
    let _ = host.take_update();
    let before = viewer_host::chosen_reads();
    host.choose_document(0);
    assert_eq!(
        viewer_host::chosen_reads(),
        before,
        "the tab in front, chosen again, is not left"
    );
    host.choose_document(1);
    let before = before.saturating_add(1);
    assert_eq!(viewer_host::chosen_reads(), before, "read as it was left");
    super::drawn(&mut host);
    assert!(host.take_update().controls, "the second's own controls");
    assert_eq!(held(&host), None, "nothing reached the second form");
    let index = host.control_named("upload").expect("the second's control");
    host.commit_control(index, true);
    assert_eq!(
        viewer_host::chosen_reads(),
        before,
        "nothing was typed here"
    );

    host.choose_document(0);
    super::drawn(&mut host);
    let index = host.control_named("upload").expect("the first's control");
    host.commit_control(index, true);
    assert_eq!(
        viewer_host::chosen_reads(),
        before,
        "the first form's field was finished with"
    );
    assert_eq!(held(&host), Some(chosen.to_string_lossy().into_owned()));
    let _ = std::fs::remove_dir_all(&directory);
}

/// Table 197's `/Bl`: "the annotation loses the input focus". A page turned under the typing takes
/// the control away with the keyboard in it, and the widget that goes says nothing, so the field
/// is finished with as the controls are; a refresh that keeps them finishes with nothing.
#[test]
fn a_page_turned_under_the_typing_finishes_with_the_field() {
    let path = temporary("turned.pdf");
    std::fs::write(&path, file_select_form()).expect("the form is written");
    let chosen = temporary("turned-chosen.txt");
    std::fs::write(&chosen, b"typed").expect("the chosen file is written");
    let mut host = super::opened(&path);
    let index = host.control_named("upload").expect("the field's control");
    let before = viewer_host::chosen_reads();
    host.set_control(index, &chosen.to_string_lossy());
    assert_eq!(viewer_host::chosen_reads(), before, "the control stands");

    host.dispatch(viewer_core::Command::GoTo(viewer_core::PageTarget::Next));
    super::drawn(&mut host);
    assert_eq!(host.control_named("upload"), None, "control: it is gone");
    assert_eq!(
        viewer_host::chosen_reads(),
        before.saturating_add(1),
        "the field was finished with"
    );
    host.dispatch(viewer_core::Command::GoTo(
        viewer_core::PageTarget::Previous,
    ));
    super::drawn(&mut host);
    assert_eq!(held(&host), Some(chosen.to_string_lossy().into_owned()));
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&chosen);
}

/// §8.11.3.3: a layer turned off, by an action here as by a script, takes every control on it while
/// the page stands. The field typed into is finished with once: as the controls are placed (ADR
/// 9986), and not again by the window that sees them all go.
#[test]
fn controls_that_are_all_hidden_finish_with_the_field_once() {
    let path = temporary("hidden.pdf");
    std::fs::write(&path, form_that_hides_its_controls()).expect("the form is written");
    let chosen = temporary("hidden-chosen.txt");
    std::fs::write(&chosen, b"typed").expect("the chosen file is written");
    let mut host = super::opened(&path);
    let index = host.control_named("upload").expect("the field's control");
    let before = viewer_host::chosen_reads();
    host.set_control(index, &chosen.to_string_lossy());
    assert_eq!(viewer_host::chosen_reads(), before, "the control stands");
    let _ = host.take_update();

    let button = pdf_syntax::ObjectId::new(6, 0);
    host.dispatch(viewer_core::Command::Activate(button));
    assert!(host.placed.is_empty(), "control: every control is gone");
    assert!(host.take_update().controls, "the window is told they went");
    assert!(
        host.state.showing.typed_paths.is_empty(),
        "nothing is left to be finished with a second time"
    );
    assert_eq!(
        viewer_host::chosen_reads(),
        before.saturating_add(1),
        "the field was finished with once"
    );
    host.commit_control(index, true);
    assert_eq!(
        viewer_host::chosen_reads(),
        before.saturating_add(1),
        "the widget's own focus loss, said late, finishes with nothing"
    );
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&chosen);
}

/// The person goes on typing while §7.6.4.1's prompt about an arriving file stands, and the
/// password that opens it takes the front away: the field is finished with first (ADR 9752).
#[test]
fn a_password_given_for_an_arrival_finishes_with_the_field_typed_meanwhile() {
    let directory = temporary("arriving-while-typing");
    std::fs::create_dir_all(&directory).expect("a temporary directory");
    let (first, second) = (directory.join("first.pdf"), directory.join("second.pdf"));
    let chosen = directory.join("chosen.txt");
    std::fs::write(&first, file_select_form()).expect("the first form is written");
    std::fs::write(&second, file_select_form()).expect("the second form is written");
    std::fs::write(&chosen, b"typed").expect("the chosen file is written");
    let mut host = super::opened(&first);
    // On its way and not open, which is where a file that asks for its password waits.
    host.state
        .arrivals
        .wait(viewer_host::Named::file(second), false);
    assert!(
        host.state
            .arrivals
            .start(&mut host.state.documents)
            .is_some()
    );
    let index = host.control_named("upload").expect("the first's control");
    host.set_control(index, &chosen.to_string_lossy());
    let before = viewer_host::chosen_reads();

    host.open_arriving(String::new().into());
    super::drawn(&mut host);
    assert_eq!(host.documents().len(), 2, "the second form took the front");
    assert_eq!(held(&host), None, "nothing reached the second form");
    assert_eq!(
        viewer_host::chosen_reads(),
        before.saturating_add(1),
        "the first form's field was finished with"
    );
    let _ = std::fs::remove_dir_all(&directory);
}
