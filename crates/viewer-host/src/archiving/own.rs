//! A person's own profiles of archiving: the answers they gave in the third step, kept as a file where their
//! settings lie, and the line that does the same on the command line (ADRs 11053, 11697).
//!
//! **A file is written here only where a person asked for it**, by a tick or by asking for the line, and never
//! over another. The folder is read when profiles are offered or a conversion begins, and not before.

use std::path::{Path, PathBuf};

use pdf_archive_convert::facts::{Answer, with_answers};
use pdf_archive_convert::profiles::{self, MOST_OPERATOR_PROFILES};
use viewer_core::Archiving;

use super::{Offered, offered, target_word, the_profile};

/// The folder beside the person's settings.
const FOLDER: &str = "archive-profiles";

/// What is added to a profile's name where a person's answers are in it.
pub(super) const WITH_ANSWERS: &str = "-with-answers";

/// The folder a test keeps its profiles in, since no test may write among a person's own.
#[cfg(test)]
pub(super) static FOLDER_OF_A_TEST: std::sync::RwLock<Option<PathBuf>> =
    std::sync::RwLock::new(None);

/// Where the person's own profiles lie; `None` where the system names no place for a person's settings.
#[cfg(not(test))]
pub(super) fn folder() -> Option<PathBuf> {
    let settings = crate::kept_settings::place().ok()?;
    Some(settings.parent()?.join(FOLDER))
}

/// The folder a test named.
#[cfg(test)]
pub(super) fn folder() -> Option<PathBuf> {
    let held = FOLDER_OF_A_TEST.read().expect("no test panics with it");
    held.as_ref().map(|folder| folder.join(FOLDER))
}

/// The person's own profiles and the files among them that are not offered; none where none was ever kept.
pub(super) fn read() -> (Vec<profiles::OperatorProfile>, Vec<profiles::NotOffered>) {
    match folder().filter(|folder| folder.is_dir()) {
        Some(folder) => profiles::operators_profiles(&folder),
        None => (Vec::new(), Vec::new()),
    }
}

/// Whether the answers become a profile.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) enum Keeping {
    /// Nobody asked for it.
    #[default]
    No,
    /// When the archive is saved.
    WithTheFile,
    /// They are this one.
    Done(Offered),
}

/// The line that does the same on the command line.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) enum Line {
    /// Nobody asked for it.
    #[default]
    Unasked,
    /// The window is to put it on the clipboard.
    Made(String),
    /// It did.
    Copied,
    /// There is none, and why.
    Cannot(String),
}

/// A profile with a person's answers in it, which a file can be made of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Own {
    /// The name of the profile the answers were given to.
    base: String,
    /// Its text, in which every file it names is named from the root.
    text: String,
    answers: Vec<(String, Answer)>,
}

impl Own {
    /// The profile `asked` names with `answers` in it; `None` where there are none, or the profile does not
    /// read, which the conversion has said then.
    pub(super) fn of(asked: &Archiving, answers: &[(String, Answer)]) -> Option<Self> {
        if answers.is_empty() {
            return None;
        }
        let (base, text, file) = the_profile(asked, &mut Vec::new())?;
        let folder = file.as_deref().and_then(Path::parent);
        Some(Self {
            base,
            text: folder.map_or_else(|| text.clone(), |folder| named_from(&text, folder)),
            answers: answers.to_vec(),
        })
    }

    fn text(&self, name: &str) -> String {
        with_answers(&self.text, name, &self.answers)
    }

    /// The first name no profile has: the profile's own, with what it has more.
    pub(super) fn name(&self) -> String {
        let taken: Vec<String> = offered().into_iter().map(|one| one.name).collect();
        let base = self.base.split(WITH_ANSWERS).next().unwrap_or(&self.base);
        let first = format!("{base}{WITH_ANSWERS}");
        // One more number than there are names is enough for one of them to be free.
        (1..=taken.len().saturating_add(1))
            .map(|number| match number {
                1 => first.clone(),
                number => format!("{first}-{number}"),
            })
            .find(|name| !taken.contains(name))
            .unwrap_or(first) // not a repair: there is always one.
    }

    /// Keeps it among the person's own profiles; the one that says the same already is taken where there is
    /// one.
    ///
    /// # Errors
    ///
    /// The sentence to say, where nothing was written.
    pub(super) fn keep(&self) -> Result<Offered, String> {
        let folder = folder().ok_or("This system names no place for your own settings.")?;
        let (held, refused) = read();
        if let Some(same) = held.iter().find(|one| one.text == self.text(&one.name)) {
            return Ok(Offered {
                name: same.name.clone(),
                sentence: same.sentence.clone().unwrap_or_default(), // not a repair: it may have none.
                from: Some(same.path.clone()),
            });
        }
        if held.len().saturating_add(refused.len()) >= MOST_OPERATOR_PROFILES {
            return Err(format!(
                "There are {MOST_OPERATOR_PROFILES} profiles of your own already, and no more are read."
            ));
        }
        std::fs::create_dir_all(&folder).map_err(|error| {
            format!(
                "The folder {} cannot be made ({error}).",
                crate::place::shown(&folder)
            )
        })?;
        let name = self.name();
        let text = self.text(&name);
        let file = format!("{name}.toml");
        let path = crate::saving::write_new(&folder, &file, text.as_bytes(), None)?;
        let kept = offered()
            .into_iter()
            .find(|one| one.from.as_deref().and_then(Path::file_name) == path.file_name());
        Ok(kept.unwrap_or(Offered {
            name,
            sentence: String::new(),
            from: Some(path),
        }))
    }
}

/// `text` with the press it names relative to itself in `folder` named from the root.
fn named_from(text: &str, folder: &Path) -> String {
    let mut in_profile = false;
    let mut out = String::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('[') {
            in_profile = trimmed.starts_with("[profile]");
        }
        let press = trimmed
            .strip_prefix("press")
            .and_then(|rest| rest.trim_start().strip_prefix('='))
            .filter(|_| in_profile)
            .and_then(|value| value.trim_start().strip_prefix('"'));
        if let (Some(value), Some(folder)) = (press, folder.to_str()) {
            let folder = format!("{folder}{}", std::path::MAIN_SEPARATOR);
            // What the file itself wrote is in its own escapes already.
            let whole = is_from_the_root(value);
            let folder = if whole { String::new() } else { folder };
            let folder = folder.replace('\\', "\\\\").replace('"', "\\\"");
            out.extend(["press = \"", &folder, value]);
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

/// Whether the quoted path that `value` begins with is one from the root.
fn is_from_the_root(value: &str) -> bool {
    let path = value
        .split('"')
        .next()
        .unwrap_or(value)
        .replace("\\\\", "\\");
    Path::new(&path).is_absolute()
}

/// The line that makes the archive `asked` names of `document` on the command line, beside it, under the
/// profile in `config` or the one this program ships; `None` where a name cannot stand in a line.
pub(super) fn line(asked: &Archiving, document: &Path, config: Option<&Path>) -> Option<String> {
    let document = std::path::absolute(document).ok()?;
    let (folder, name) = crate::clean::Copying::Archive(asked.target).begins(&document);
    let output = folder.map_or_else(|| PathBuf::from(&name), |folder| folder.join(&name));
    let mut words = vec![
        "quorra-transform".to_owned(),
        "archive".to_owned(),
        word(document.to_str()?)?,
        "--to".to_owned(),
        target_word(asked.target),
    ];
    match config {
        Some(config) => words.extend(["--config".to_owned(), word(config.to_str()?)?]),
        None => words.extend(["--profile".to_owned(), word(&asked.profile)?]),
    }
    words.extend(["-o".to_owned(), word(output.to_str()?)?]);
    Some(words.join(" "))
}

/// `text` as one word of a line that is pasted where commands are typed, in quotation marks where it holds
/// anything but letters, digits and the signs no shell reads; `None` for a control character, which a
/// terminal acts on before any shell reads the quotation marks, and on Windows for what is read within them.
fn word(text: &str) -> Option<String> {
    let plain = |c: char| c.is_ascii_alphanumeric() || "-_./:+,@".contains(c);
    if text.chars().any(char::is_control) {
        return None;
    }
    if cfg!(windows) {
        if text.contains(['"', '%', '$', '`', '!']) {
            return None;
        }
        let plain = text.chars().all(|c| plain(c) || c == '\\');
        return Some(if plain {
            text.to_owned()
        } else {
            format!("\"{text}\"")
        });
    }
    if !text.is_empty() && text.chars().all(plain) {
        return Some(text.to_owned());
    }
    Some(format!("'{}'", text.replace('\'', "'\\''")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A name is one word whatever it holds: POSIX's shell reads nothing within `'`, and a `'` is written by
    /// ending them, escaping it and beginning again.
    #[cfg(unix)]
    #[test]
    fn a_name_is_one_word() {
        assert_eq!(word("/a/b.pdf").as_deref(), Some("/a/b.pdf"));
        assert_eq!(word("/a b/$(x).pdf").as_deref(), Some("'/a b/$(x).pdf'"));
        assert_eq!(word("it's").as_deref(), Some("'it'\\''s'"));
        assert_eq!(word("a\u{1b}[2J"), None);
        assert_eq!(word("a\nb"), None);
    }

    /// Within `"` both of Windows' shells read a few signs still, and a name that holds one makes no line.
    #[cfg(windows)]
    #[test]
    fn a_name_is_one_word() {
        assert_eq!(word(r"C:\a\b.pdf").as_deref(), Some(r"C:\a\b.pdf"));
        assert_eq!(word(r"C:\a b.pdf").as_deref(), Some("\"C:\\a b.pdf\""));
        assert_eq!(word("100%.pdf"), None);
    }

    /// A press is named relative to the profile's file, which the kept one is not beside.
    #[cfg(unix)]
    #[test]
    fn a_press_is_named_from_the_root() {
        let text =
            "[profile]\nname = \"x\"\npress = \"our.icc\" # ours\n[site.\"a\"]\npress = \"b\"\n";
        let named = named_from(text, Path::new("/etc/our \"own\""));
        assert!(named.contains("press = \"/etc/our \\\"own\\\"/our.icc\" # ours\n"));
        assert!(named.contains("\npress = \"b\"\n"));
        let whole = "[profile]\npress = \"/our.icc\"\n";
        assert_eq!(named_from(whole, Path::new("/etc")), whole);
    }
}
