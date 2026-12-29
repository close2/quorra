//! The preferences record and its answer: three entries — the author, the memo budget and the
//! language the reader types in — answered by the two calls `quorra_window_preferences_typing` and
//! `quorra_window_preferences` make, which `c/drive_a_window.c` calls through the ABI itself
//! (ADRs 4191, 4991, 5039).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use viewer_host::native_window::NativeWindow as _;
use viewer_host::{Key, Modifiers};

use super::{OwedKind, Window};

/// Control + Shift + P's record: the dialogue's entries as the window states them now.
fn asked(window: &mut Window) -> Vec<String> {
    let _ = window.take_owed();
    window.press(Key::P, Modifiers::CTRL_SHIFT);
    let owed = window.take_owed();
    let records: Vec<String> = (0..owed.len())
        .filter(|&index| owed.kind(index) == Some(OwedKind::Preferences))
        .filter_map(|index| owed.text(index).ok().map(str::to_owned))
        .collect();
    assert_eq!(records.len(), 1, "one record a press: {records:?}");
    records[0].split('\n').map(str::to_owned).collect()
}

/// The record states the language beside the other two, the answer sets all three, and a tag of
/// the wrong shape changes none of them; the two-entry answer leaves the language as it was.
#[test]
fn the_preferences_record_states_the_typing_language_and_its_answer_sets_it() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf");
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    let began = Instant::now();
    while window.state.anticipated.is_some() && began.elapsed() < Duration::from_mins(2) {
        window.tick();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        asked(&mut window).len(),
        3,
        "the author, the memo and the language"
    );

    window.preferences_chosen_with_typing("Ada", "64", "de-AT");
    assert_eq!(asked(&mut window), ["Ada", "64", "de-AT"]);

    window.preferences_chosen_with_typing("Grace", "8", "de AT");
    assert_eq!(
        asked(&mut window),
        ["Ada", "64", "de-AT"],
        "a bad tag changes none"
    );

    window.preferences_chosen("Grace", "8");
    assert_eq!(
        asked(&mut window),
        ["Grace", "8", "de-AT"],
        "two entries keep the third"
    );

    window.preferences_chosen_with_typing("Grace", "8", "");
    assert_eq!(
        asked(&mut window),
        ["Grace", "8", ""],
        "the empty entry states none"
    );
}
