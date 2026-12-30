//! A file's place as a person knows it.
//!
//! Where Windows is asked for the one true path of a file it answers in the form it calls verbatim,
//! `\\?\C:\Papers\a.pdf`, which no person has typed and which Explorer does not take. The program goes on
//! working with that form, since it is the one two paths are compared in and the one a name of any length
//! or ending is opened by, and says the ordinary one (ADR 11387).

use std::borrow::Cow;
use std::fmt;
use std::path::Path;

/// `path` for a sentence, a dialogue or a title.
#[must_use]
pub const fn shown(path: &Path) -> Shown<'_> {
    Shown(path)
}

/// What [`shown`] answers: written as [`Path::display`] writes it, in the ordinary form.
#[derive(Debug, Clone, Copy)]
pub struct Shown<'a>(&'a Path);

impl fmt::Display for Shown<'_> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Elsewhere the same characters are a name like any other.
        if cfg!(windows) {
            return out.write_str(&ordinary(&self.0.to_string_lossy()));
        }
        fmt::Display::fmt(&self.0.display(), out)
    }
}

/// The ordinary form of a path of Windows in its verbatim one, and any other as it is: a volume without a
/// letter has no other form.
fn ordinary(path: &str) -> Cow<'_, str> {
    let Some(rest) = path.strip_prefix(r"\\?\") else {
        return Cow::Borrowed(path);
    };
    if let Some(share) = rest.strip_prefix(r"UNC\") {
        return Cow::Owned(format!(r"\\{share}"));
    }
    match rest.as_bytes() {
        [letter, b':', b'\\', ..] if letter.is_ascii_alphabetic() => Cow::Borrowed(rest),
        _ => Cow::Borrowed(path),
    }
}

#[cfg(test)]
mod tests {
    use super::{ordinary, shown};

    #[test]
    fn the_verbatim_form_is_not_shown() {
        assert_eq!(ordinary(r"\\?\C:\Papers\a.pdf"), r"C:\Papers\a.pdf");
        assert_eq!(
            ordinary(r"\\?\UNC\desk\papers\a.pdf"),
            r"\\desk\papers\a.pdf"
        );
        for as_it_is in [
            r"C:\Papers\a.pdf",
            r"\\desk\papers\a.pdf",
            r"\\?\Volume{0b3f}\a.pdf",
            "/home/a.pdf",
        ] {
            assert_eq!(ordinary(as_it_is), as_it_is);
        }
    }

    /// What this system answers for a file that is there is shown as a person would write it.
    #[test]
    fn a_path_the_system_resolved_is_shown_in_its_ordinary_form() {
        let resolved = std::env::temp_dir().canonicalize().expect("a directory");
        let said = shown(&resolved).to_string();
        assert!(!said.starts_with(r"\\?\"), "{said}");
        assert!(std::path::Path::new(&said).is_dir(), "{said}");
    }
}
