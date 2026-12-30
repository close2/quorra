//! The window comes up as the person left the last one, and what they change is the next one's
//! (ADR 11240).

use pdf_model::view::WidgetAppearances;
use viewer_host::kept_settings::{AtLaunch, Name};
use viewer_host::menu::{Does, ENTRIES};
use viewer_host::native_window::NativeWindow as _;
use viewer_host::restriction::{Act, Row};
use viewer_host::saving::SaveTo;
use viewer_host::tools::Form;

use super::Host;

/// The size, the form of the tools, an act's level and an operation's, from the file and into it.
#[test]
fn the_window_is_as_the_person_left_it() {
    let file = std::env::temp_dir().join(format!("quorra-qt-kept-{}.txt", std::process::id()));
    std::fs::write(
        &file,
        "window-size = 640x480\ntools = ribbon\nlinks = open\n",
    )
    .expect("the settings");
    let start = AtLaunch::of(file.clone(), crate::DELIVERED);
    let (settings, reader) = start.words().into_parts();
    let document =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf");
    let mut host = Host::open(
        &document,
        None,
        WidgetAppearances::Delegated,
        settings,
        reader,
        viewer_host::trace::Trace::off(std::time::Instant::now()),
    )
    .expect("the committed document is on disk");
    host.state_mut().keeper = start.keeper();
    let first = host.window_size();
    assert_eq!((first.width, first.height, first.kept), (640, 480, true));
    assert_eq!(host.state.tools.form, Form::Large);

    // The size the window came up at is nobody's; the one after page one is the person's.
    host.window_takes(640, 470);
    host.state.presented = true;
    host.window_takes(700, 500);
    let small = ENTRIES
        .iter()
        .position(|entry| entry.does == Does::Tools(Form::Small))
        .expect("the entry");
    host.choose_command(small);
    let refuses = host
        .state
        .restrictions
        .rows()
        .iter()
        .position(|row| {
            matches!(row, Row::ActLevel(act)
                if act.level == viewer_host::ActLevel::Links(viewer_host::Links::Refuse))
        })
        .expect("the row");
    host.chose_restriction(refuses);
    host.window_closes_at(700, 500);
    // Where saves go lies beside it, and is read once page one is up (ADR 11288).
    let about_saving =
        file.with_file_name(format!("quorra-qt-kept-{}-saving.txt", std::process::id()));
    std::fs::write(&about_saving, "save = beside\n").expect("the second file");
    assert_eq!(host.state.look.save, SaveTo::Ask);
    host.first_page_seen();
    assert_eq!(host.state.look.save, SaveTo::Beside);
    drop(std::fs::remove_file(about_saving));

    let kept = std::fs::read_to_string(&file).expect("the settings");
    assert_eq!(
        kept,
        format!(
            "window-size = 700x500\n{} = refuse\n",
            Name::Act(Act::OpeningLinks)
        ),
        "the row of small tools is what this program is delivered with"
    );
    drop(std::fs::remove_file(file));
}
