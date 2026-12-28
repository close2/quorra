//! The cards that hold everything until they are answered, as a screen reader is told them (ADR 10705).
//!
//! Each says what it draws, in the order it draws it, and says the whole of it: a card that leaves out
//! lines its window has no room for leaves them out of the picture and not out of the question.

use viewer_accessibility::{Asked, Part};
use viewer_host::print_route::panel::{LineLook, Panel};

use super::{PASSWORD_ECHO, PasswordCard, QuestionCard};

/// What the password card and its entry are called, and what the two native windows title theirs.
const PASSWORD: &str = "Password";

/// What a question's card is called where its first line does not say who asks.
const QUESTION: &str = "This program asks";

/// `words` as parts, a line each.
fn lines(words: &str) -> impl Iterator<Item = Part> {
    words
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| Part::Words(line.to_owned()))
}

/// As many bullets as characters were typed.
fn bullets(typed: usize) -> String {
    std::iter::repeat_n(PASSWORD_ECHO, typed).collect()
}

impl PasswordCard {
    /// The card in words, where it is up: the typed password is its bullets here too.
    #[must_use]
    pub fn aloud(&self) -> Option<Asked> {
        self.shown.then(|| Asked {
            title: PASSWORD.to_owned(),
            parts: lines(&self.prompt)
                .chain(lines(&self.counted))
                .chain([
                    Part::Entry {
                        name: PASSWORD.to_owned(),
                        shows: bullets(self.typed.characters()),
                        password: true,
                    },
                    Part::Words(super::PASSWORD_KEYS.to_owned()),
                ])
                .collect(),
        })
    }
}

impl QuestionCard {
    /// The card in words, where it is up.
    ///
    /// A script's title says that a script asks and of which document, so nothing the script wrote is read
    /// as this program's own question.
    #[must_use]
    pub fn aloud(&self) -> Option<Asked> {
        if !self.shown {
            return None;
        }
        let mut parts: Vec<Part> = lines(&self.reasons).chain(lines(&self.choice)).collect();
        if let Some((typed, password)) = self.script.as_ref().and_then(|asked| asked.entry.as_ref())
        {
            parts.push(Part::Entry {
                name: "Your answer".to_owned(),
                shows: if *password {
                    bullets(typed.chars().count())
                } else {
                    typed.clone()
                },
                password: *password,
            });
        }
        parts.extend(lines(&self.keys()));
        Some(Asked {
            title: self
                .script
                .as_ref()
                .map_or_else(|| QUESTION.to_owned(), |asked| asked.title.clone()),
            parts,
        })
    }
}

/// The print panel's card in words.
#[must_use]
pub fn panel_aloud(panel: &Panel) -> Asked {
    let mut title = String::new();
    let mut parts = Vec::new();
    for line in panel.whole() {
        parts.push(match line.look {
            LineLook::Title => {
                title = line.text;
                continue;
            }
            LineLook::Body => Part::Status(line.text),
            LineLook::Scrolled | LineLook::Quiet => Part::Words(line.text),
            LineLook::Chosen | LineLook::Offered => Part::Row {
                chosen: line.look == LineLook::Chosen,
                words: line.text,
            },
        });
    }
    Asked { title, parts }
}

#[cfg(test)]
mod tests {
    use viewer_accessibility::Part;

    use super::super::{PasswordCard, QuestionCard};

    /// The words of a card, in order.
    fn words(parts: &[Part]) -> Vec<&str> {
        parts
            .iter()
            .filter_map(|part| match part {
                Part::Words(words) => Some(words.as_str()),
                _ => None,
            })
            .collect()
    }

    /// A question says its reasons, what the answers do and which key gives which answer, in that order,
    /// and nothing once it is answered.
    #[test]
    fn a_question_is_read_whole_and_its_answers_are_named() {
        let mut card = QuestionCard::default();
        assert_eq!(card.aloud(), None);
        card.ask(&viewer_host::Question {
            reasons: "One mark is left out.\na field \"n\"".to_owned(),
            choice: "Go ahead prints.".to_owned(),
        });
        let asked = card.aloud().expect("a card that is up");
        let said = words(&asked.parts);
        assert_eq!(
            said[..3],
            ["One mark is left out.", "a field \"n\"", "Go ahead prints."]
        );
        assert!(said[3].contains(viewer_host::restriction::GO_AHEAD));
        assert!(said[3].contains(viewer_host::restriction::DO_NOT));
        card.answered();
        assert_eq!(card.aloud(), None);
    }

    /// A password is told as the bullets the card draws, and its characters nowhere.
    #[test]
    fn a_password_is_read_as_its_bullets() {
        let mut card = PasswordCard::default();
        card.ask(viewer_host::password::prompt("a.pdf", 1, 3));
        assert!(card.typed("secret"));
        let asked = card.aloud().expect("a card that is up");
        assert!(asked.parts.iter().any(|part| matches!(
            part,
            Part::Entry { shows, password: true, .. } if shows == "••••••"
        )));
        assert!(!format!("{asked:?}").contains("secret"));
        assert!(
            words(&asked.parts)
                .iter()
                .any(|line| line.contains("Escape"))
        );
    }
}
