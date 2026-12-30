//! The box of a note as the window that draws its own controls lays it out: whole in the window, its
//! caret where the next letter goes, and its buttons where they are drawn (ADR 11354).

use viewer_host::noting::{Button, Field, Shown, ShownButton};
use viewer_ui::chrome::{Chrome, MarkedButtons, NoteCard, NotePress, Over};

/// A box about something in the lower right corner, with `words` read and `field` written.
fn shown(words: &str, field: Option<&str>) -> Shown {
    let button = |button| ShownButton {
        button,
        on: None,
        dimmed: None,
    };
    Shown {
        stage: 1,
        name: "Note by Ada".to_owned(),
        who: "Ada".to_owned(),
        when: "2026-01-02 03:04".to_owned(),
        words: words.to_owned(),
        states: vec!["Done: Bert".to_owned()],
        thread: Vec::new(),
        more: 0,
        field: field.map(|text| Field {
            label: "Your answer".to_owned(),
            text: text.to_owned(),
            one_line: false,
        }),
        buttons: vec![button(Button::Keep), button(Button::Close)],
        about: (900.0, 700.0, 20.0, 20.0),
    }
}

fn card(shown: &Shown) -> NoteCard<'_> {
    NoteCard {
        shown,
        caret: 0,
        focus: 0,
        from: 0,
    }
}

fn over(width: u32, height: u32, scale: f32) -> Over {
    Over {
        width,
        height,
        scale,
        edge: (0.0, 40.0),
        above: 40.0,
    }
}

/// Wide and narrow, once and twice as dense, with nothing, a long text, words from right to left and a
/// word that never ends.
#[test]
fn the_box_lies_whole_in_every_window() {
    let chrome = Chrome::compiled_in_only().expect("the compiled-in faces");
    let long = "word ".repeat(3000);
    let endless = "w".repeat(3000);
    for words in [
        "",
        "short",
        &long,
        &endless,
        "\u{5e9}\u{5dc}\u{5d5}\u{5dd} (1) \u{202e}abc",
    ] {
        for field in [None, Some(words)] {
            let shown = shown(words, field);
            for (width, height, scale) in [(1000, 800, 1.0), (360, 480, 1.0), (720, 960, 2.0)] {
                let on = over(width, height, scale);
                let (x, y, wide, tall) = card(&shown).place(&chrome, on);
                #[expect(clippy::cast_precision_loss, reason = "a window's extent")]
                let (right, bottom) = (width as f32, height as f32);
                assert!(
                    x >= 0.0 && y >= on.above && x + wide <= right && y + tall <= bottom,
                    "{x} {y} {wide} {tall} in {width} by {height}"
                );
                assert_ne!(card(&shown).draw(&chrome, on).commands().len(), 0);
            }
        }
    }
}

/// A line down and a line up come back to the same letter, and the last line has none beneath it. A
/// carriage return with its line feed is one break between two paragraphs.
#[test]
fn the_caret_goes_from_line_to_line() {
    let chrome = Chrome::compiled_in_only().expect("the compiled-in faces");
    let on = over(1000, 800, 1.0);
    let shown = shown("", Some("one\r\ntwo"));
    let first = NoteCard {
        caret: 2,
        ..card(&shown)
    };
    let below = first.line(true, &chrome, on).expect("a line beneath");
    assert!((5..=8).contains(&below), "in the second paragraph: {below}");
    let second = NoteCard {
        caret: below,
        ..card(&shown)
    };
    assert_eq!(second.line(true, &chrome, on), None);
    assert_eq!(second.line(false, &chrome, on), Some(2));
}

/// Every button is pressed somewhere on the box, the field too, and beside the box nothing is.
#[test]
fn a_press_finds_what_is_drawn() {
    let chrome = Chrome::compiled_in_only().expect("the compiled-in faces");
    let on = over(1000, 800, 1.0);
    let shown = shown("Is it so?", Some("Yes"));
    let card = card(&shown);
    let (x, y, wide, tall) = card.place(&chrome, on);
    let mut found = Vec::new();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a box of some hundred pixels"
    )]
    for (down, across) in (0..tall as u16).step_by(4).flat_map(|down| {
        (0..wide as u16)
            .step_by(4)
            .map(move |across| (down, across))
    }) {
        let press = card.press((x + f32::from(across), y + f32::from(down)), &chrome, on);
        if !found.contains(&press) {
            found.push(press);
        }
    }
    for wanted in [
        NotePress::Button(Button::Keep),
        NotePress::Button(Button::Close),
        NotePress::Field(0),
        NotePress::Field(3),
    ] {
        assert!(found.contains(&wanted), "{wanted:?} in {found:?}");
    }
    assert!(!found.contains(&NotePress::Beside));
    assert_eq!(card.press((x - 5.0, y), &chrome, on), NotePress::Beside);
}

/// The bar's buttons stand side by side, and a screen reader is told each by its name and which one the
/// keyboard is on.
#[test]
fn the_bar_s_buttons_are_named() {
    let commands: Vec<usize> = ["Highlight", "Note"]
        .iter()
        .filter_map(|name| {
            viewer_host::menu::ENTRIES
                .iter()
                .position(|entry| entry.label == *name)
        })
        .collect();
    let bar = MarkedButtons {
        commands: &commands,
        at: (100.0, 100.0),
        chosen: Some(1),
    };
    let (wide, tall) = MarkedButtons::size(2, 1.0);
    assert_eq!(bar.button_at((108.0, 108.0), 1.0), Some(0));
    assert_eq!(bar.button_at((92.0 + wide, 92.0 + tall), 1.0), Some(1));
    assert_eq!(bar.button_at((101.0 + wide, 101.0), 1.0), None);
    let told: Vec<_> = bar
        .aloud()
        .parts
        .into_iter()
        .filter_map(|part| match part {
            viewer_accessibility::Part::Row { words, chosen } => Some((words, chosen)),
            _ => None,
        })
        .collect();
    assert!(told[0].0.starts_with("Highlight") && !told[0].1, "{told:?}");
    assert!(told[1].0.starts_with("Note") && told[1].1, "{told:?}");
}
