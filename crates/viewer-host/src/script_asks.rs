//! What the three windows say around a script's question — `app.alert` and `app.response`,
//! [`viewer_core::Event::ScriptAsking`] — so that they say the same (ADR 1628).
//!
//! The dialogue itself is each window's: a card `quorra` draws, a `GtkWindow`, a `QDialog`. What
//! is here is the part that is not a widget: the title that names the document asking, the keys
//! `quorra` binds to each button, and the lines each window prints when it puts a question and
//! when it is answered — the lines the drive waits for, and the only record a person has after
//! the dialogue has gone.
//!
//! **Every line here is the document's text on the reader's terminal**, so [`put`], [`title`] and
//! [`answered`] write it as [`pdf_model::quoting`] does: a script that calls
//! `app.alert("\u001b]52;c;…\u0007")` writes to no terminal, at any script level (review 2385's
//! W03, ADR 4040), and one titled like a window of this program stands between marks (ADR 10704). [`text`] is a dialogue's body, drawn by a widget rather than a terminal, and is
//! only bounded.

use pdf_model::quoting::{ADDRESS, quoted, quoted_within};
use viewer_core::{AlertButton, ScriptAnswer, ScriptQuestion};

/// The dialogue's title: the document that asks, and the script's own title behind it where the
/// script gave one, since what a title begins with is what a window list shows of it.
///
/// **The document is named whatever the script titled it**, because a script's title is the
/// document's text, and a dialogue titled only by the document could pass for this program's own
/// — or for another document's, with two open.
#[must_use]
pub fn title(document: &str, question: &ScriptQuestion) -> String {
    let asked = match question {
        ScriptQuestion::Alert { title, .. } | ScriptQuestion::Response { title, .. } => title
            .as_deref()
            .map(str::trim)
            .filter(|title| !title.is_empty()),
    };
    let document = quoted(document);
    match asked {
        Some(asked) => format!("A script in {document} asks: {}", quoted(asked)),
        None => format!("A script in {document} asks"),
    }
}

/// The most of a script's question a dialogue shows, in bytes: a dialogue is read, and sixteen
/// kilobytes is pages of it.
pub const TEXT_BYTES: usize = 16 * 1024;

/// The question's text: an alert's message, or a response's question. One longer than [`TEXT_BYTES`]
/// loses its middle, which it then says.
#[must_use]
pub fn text(question: &ScriptQuestion) -> std::borrow::Cow<'_, str> {
    let text = match question {
        ScriptQuestion::Alert { message, .. } => message,
        ScriptQuestion::Response { question, .. } => question,
    };
    crate::question_queue::readable(text, TEXT_BYTES)
}

/// The line a window prints as it puts the question up.
#[must_use]
pub fn put(document: &str, question: &ScriptQuestion) -> String {
    let document = quoted(document);
    let text = quoted_within(text(question), ADDRESS);
    match question {
        ScriptQuestion::Alert { icon, buttons, .. } => format!(
            "a script in {document} alerts ({}, {}): {text}",
            icon.word(),
            buttons
                .buttons()
                .iter()
                .map(|button| button.label())
                .collect::<Vec<_>>()
                .join("/")
        ),
        ScriptQuestion::Response { .. } => {
            format!("a script in {document} asks for an answer: {text}")
        }
    }
}

/// The line a window prints once the question is answered.
///
/// A password's text is never said back; a response's is, in quotation marks, because what the
/// script was given is what a person reading the log needs to see.
#[must_use]
pub fn answered(answer: &ScriptAnswer, password: bool) -> String {
    match answer {
        ScriptAnswer::Pressed(button) => {
            format!("you answered the script's alert: {}", button.label())
        }
        ScriptAnswer::Typed(Some(_)) if password => {
            "you answered the script's question with a password, which is not shown".to_owned()
        }
        // The answer can be the script's own default, so it is the document's text too.
        ScriptAnswer::Typed(Some(text)) => format!(
            "you answered the script's question: {}",
            quoted_within(text, ADDRESS)
        ),
        ScriptAnswer::Typed(None) => "you cancelled the script's question".to_owned(),
        ScriptAnswer::Unanswerable => UNANSWERABLE.to_owned(),
    }
}

/// The line a window prints when [`viewer_core::Event::ScriptQuestionWithdrawn`] takes a question
/// down: the script stopped waiting, so what it was given is the closed dialogue's answer and a
/// press at the dialogue afterwards reaches nothing (ADR 1643).
#[must_use]
pub fn withdrawn(document: &str) -> String {
    format!(
        "the question a script in {} asked was withdrawn: nobody answered it within {} s, \
         so the script was answered as a closed dialogue answers (ADR 1643)",
        quoted(document),
        crate::policy::script_answer_wait().as_secs_f32()
    )
}

/// How long after a script's question goes up a window wakes to have it withdrawn, if nobody has
/// answered it: the runner's wait ([`crate::policy::script_answer_wait`]) and a tenth of a second,
/// because the runner withdraws a question whose wait has *passed* and the window's clock started
/// after the runner's (ADR 1643).
#[must_use]
pub fn wake_after() -> std::time::Duration {
    crate::policy::script_answer_wait().saturating_add(std::time::Duration::from_millis(100))
}

/// How long after a look that found the question still standing a window looks again: the runner's
/// own thread marks the withdrawal, and on a busy machine it can be later than
/// [`wake_after`]'s tenth of a second (ADR 11124). Nothing looks before the first wait has run out,
/// so a person who answers in time costs no look at all.
pub const LOOK_AGAIN: std::time::Duration = std::time::Duration::from_millis(500);

/// What a window with no dialogue for a script says, beside the
/// [`ScriptAnswer::Unanswerable`] it sends.
///
/// `quorra-confined` is the one: it is pinned to the level `off` and hands its worker no runner,
/// so no question can come; the sentence is what keeps one from being a silence if it ever does.
pub const UNANSWERABLE: &str = "a script's question was not shown: this window has no dialogue for \
                                 a document's script, so it was answered as a closed dialogue \
                                 (ADR 1628)";

/// The key `quorra`'s card binds to a button: the label's first letter, lower case.
#[must_use]
pub const fn key(button: AlertButton) -> char {
    match button {
        AlertButton::Ok => 'o',
        AlertButton::Cancel => 'c',
        AlertButton::No => 'n',
        AlertButton::Yes => 'y',
    }
}

/// The line `quorra`'s card prints under a question: each key and the answer it gives.
///
/// An alert's buttons are each their label's first letter, with Enter for the affirming one — the
/// last [`viewer_core::AlertButtons::buttons`] lays out — and Escape for the one a closed
/// dialogue answers; a response is Enter to answer with what is typed and Escape to cancel.
#[must_use]
pub fn keys_line(question: &ScriptQuestion) -> String {
    match question {
        ScriptQuestion::Alert { buttons, .. } => {
            let mut keys: Vec<String> = buttons
                .buttons()
                .iter()
                .map(|button| format!("{} — {}", key(*button).to_ascii_uppercase(), button.label()))
                .collect();
            if let Some(affirming) = buttons.buttons().last() {
                keys.push(format!("Enter — {}", affirming.label()));
            }
            keys.push(format!("Escape — {}", buttons.dismissed().label()));
            keys.join("   ·   ")
        }
        ScriptQuestion::Response { .. } => {
            "Enter — answer with what is typed   ·   Escape — cancel".to_owned()
        }
    }
}

/// The button an alert's key answers with in `quorra`'s card: a button's letter, Enter for the
/// affirming one, Escape for [`viewer_core::AlertButtons::dismissed`]'s.
#[must_use]
pub fn button_for(buttons: viewer_core::AlertButtons, pressed: Pressed<'_>) -> Option<AlertButton> {
    match pressed {
        Pressed::Enter => buttons.buttons().last().copied(),
        Pressed::Escape => Some(buttons.dismissed()),
        Pressed::Character(text) => {
            let mut characters = text.chars();
            let first = characters.next()?.to_ascii_lowercase();
            if characters.next().is_some() {
                return None;
            }
            buttons
                .buttons()
                .iter()
                .copied()
                .find(|button| key(*button) == first)
        }
    }
}

/// A key as [`button_for`] reads it: the two named keys the card binds, or a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressed<'a> {
    /// Enter.
    Enter,
    /// Escape.
    Escape,
    /// The text a character key produced.
    Character(&'a str),
}

#[cfg(test)]
mod tests {
    use super::{Pressed, TEXT_BYTES, answered, button_for, keys_line, put, text, title};
    use viewer_core::{AlertButton, AlertButtons, AlertIcon, ScriptAnswer, ScriptQuestion};

    fn alert(title: Option<&str>) -> ScriptQuestion {
        ScriptQuestion::Alert {
            message: "Submit now?".to_owned(),
            icon: AlertIcon::Question,
            buttons: AlertButtons::YesNo,
            title: title.map(str::to_owned),
        }
    }

    /// The document is in the title with or without the script's own.
    #[test]
    fn the_title_names_the_document_whatever_the_script_called_it() {
        assert_eq!(
            title("form.pdf", &alert(None)),
            "A script in \"form.pdf\" asks"
        );
        assert_eq!(
            title("form.pdf", &alert(Some("Acrobat"))),
            "A script in \"form.pdf\" asks: \"Acrobat\""
        );
        assert_eq!(
            title("form.pdf", &alert(Some("  "))),
            "A script in \"form.pdf\" asks"
        );
    }

    /// Review 2385's W03: a script's alert reaches the terminal line and the title with no control
    /// or bidirectional formatting character, each named by its escape, and a message the size of a
    /// frame is cut for the dialogue.
    #[test]
    fn a_script_s_words_reach_no_terminal_unescaped() {
        let question = ScriptQuestion::Alert {
            message: "a\u{1b}]0;x\u{7}b".to_owned(),
            icon: AlertIcon::Question,
            buttons: AlertButtons::Ok,
            title: Some("t\u{202e}it".to_owned()),
        };
        let line = put("doc", &question);
        assert!(!line.chars().any(crate::untrusted::escaped), "{line:?}");
        assert!(line.ends_with("\"a\\u{1b}]0;x\\u{7}b\""), "{line:?}");
        let titled = title("doc", &question);
        assert!(titled.contains("t\\u{202e}it"), "{titled:?}");
        let typed = answered(&ScriptAnswer::Typed(Some("\u{1b}[2J".to_owned())), false);
        assert!(!typed.chars().any(crate::untrusted::escaped), "{typed:?}");
        let long = ScriptQuestion::Alert {
            message: "é".repeat(1 << 20),
            icon: AlertIcon::Question,
            buttons: AlertButtons::Ok,
            title: None,
        };
        assert!(text(&long).len() <= TEXT_BYTES);
        assert!(put("doc", &long).len() <= crate::untrusted::SENTENCE_BYTES);
    }

    /// The line put names the icon and the buttons in the order they are laid out.
    #[test]
    fn the_line_put_names_the_buttons() {
        assert_eq!(
            put("form.pdf", &alert(None)),
            "a script in \"form.pdf\" alerts (Question, No/Yes): \"Submit now?\""
        );
    }

    /// Each button has its letter, Enter is the affirming one and Escape the closed dialogue's.
    #[test]
    fn the_card_keys_answer_with_the_buttons_offered() {
        let set = AlertButtons::YesNoCancel;
        assert_eq!(
            button_for(set, Pressed::Character("y")),
            Some(AlertButton::Yes)
        );
        assert_eq!(
            button_for(set, Pressed::Character("N")),
            Some(AlertButton::No)
        );
        assert_eq!(
            button_for(set, Pressed::Character("o")),
            None,
            "OK is not offered"
        );
        assert_eq!(button_for(set, Pressed::Enter), Some(AlertButton::Yes));
        assert_eq!(button_for(set, Pressed::Escape), Some(AlertButton::Cancel));
        assert_eq!(
            keys_line(&alert(None)),
            "N — No   ·   Y — Yes   ·   Enter — Yes   ·   Escape — No"
        );
    }

    /// A password is never said back.
    #[test]
    fn a_password_is_not_said_back() {
        let typed = ScriptAnswer::Typed(Some("hunter2".to_owned()));
        assert!(!answered(&typed, true).contains("hunter2"));
        assert!(answered(&typed, false).contains("\"hunter2\""));
        assert_eq!(
            answered(&ScriptAnswer::Pressed(AlertButton::Yes), false),
            "you answered the script's alert: Yes"
        );
    }
}
