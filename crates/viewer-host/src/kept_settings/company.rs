//! An organisation's settings for a machine: defaults for everybody on it, and some of them fixed (ADRs
//! 10988, 11348).
//!
//! One file in the form of the person's own ([`super`]), where the machine's administrator keeps
//! settings and nobody else may write: `/etc/quorra/settings.txt` on Linux.
//!
//! ```text
//! # What people here begin with, and may change.
//! page-layout = continuous
//! # What they may not.
//! fixed links = ask
//! reason links = "The network team wants to know where a document leads."
//! ```
//!
//! # What can be fixed
//!
//! What a document may ask this machine to do, and whom to believe ([`Name::strictest`]). **Not a
//! document's own restrictions**: an organisation can say how they stand at first, and the person can
//! always switch them off. **Not the locked process** that reads a document's bytes: no setting of any
//! file names it, so no file can switch it off.
//!
//! # A file that cannot be believed
//!
//! The person must be able to rely on what is fixed, and so must the organisation. So where there is
//! something at the place and it cannot be read, or others may write it, the program does not go on as
//! though there were nothing: it says so, and everything that could have been fixed is at its
//! strictest. The same holds for a single `fixed` line whose value is none.
//!
//! A link is followed, since only the administrator can have put it there, and what it leads to has to
//! pass the same question; one that leads nowhere is a file that cannot be read. A folder, a pipe or a
//! device is no file.

use std::path::{Path, PathBuf};

use super::file::{self, Trouble, Unread};
use super::keeper::set;
use super::{Name, Value};

/// What a row that is fixed says.
pub const SET_BY: &str = "Set by your organisation";

/// A setting the organisation fixed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fixed {
    /// The setting, and what it is fixed at.
    pub value: Value,
    /// Why, in the organisation's words, where it states a reason.
    pub reason: Option<String>,
}

impl Fixed {
    /// What the row says: [`SET_BY`], and the reason.
    #[must_use]
    pub fn sentence(&self) -> String {
        match &self.reason {
            Some(reason) => format!("{SET_BY}: {reason}"),
            None => format!("{SET_BY}."),
        }
    }
}

/// Where an organisation's file lies, and whose it has to be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// The file.
    pub path: PathBuf,
    /// The user who alone may write it: the administrator, whose number is 0.
    pub owner: u32,
}

/// The place on this system, or `None` where this program reads none yet: on Windows it is the policy
/// branch of the registry, which has to be read by other means.
#[must_use]
pub fn place() -> Option<Place> {
    let path = if cfg!(target_os = "macos") {
        "/Library/Application Support/quorra/settings.txt"
    } else if cfg!(unix) {
        "/etc/quorra/settings.txt"
    } else {
        return None;
    };
    Some(Place {
        path: path.into(),
        owner: 0,
    })
}

/// What the organisation says, and nothing where it has no file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Company {
    /// The file, where there is one.
    pub(super) path: Option<PathBuf>,
    /// What everybody begins with.
    pub(super) defaults: Vec<Value>,
    /// What nobody changes.
    pub(super) fixed: Vec<Fixed>,
}

impl Company {
    /// The organisation's word on `name`, where it is fixed.
    #[must_use]
    pub fn fixed(&self, name: Name) -> Option<&Fixed> {
        self.fixed.iter().find(|fixed| fixed.value.name() == name)
    }

    /// What stands at `place`, and what the person is told of it.
    pub(super) fn read(place: Option<&Place>) -> (Self, Option<String>) {
        let Some(place) = place else {
            return (Self::default(), None);
        };
        // The one question every start asks: nearly every machine has no such file.
        match std::fs::symlink_metadata(&place.path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return (Self::default(), None);
            }
            _ => {}
        }
        match believed(place).and_then(|()| file::contents(&place.path)) {
            Ok(bytes) => {
                let (company, troubles) = Self::of(&bytes, place.path.clone());
                let said = super::launch::listed(&troubles).map(|said| {
                    format!(
                        "in your organisation's settings, {}, {said}. The rest counts",
                        place.path.display()
                    )
                });
                (company, said)
            }
            Err(unread) => (
                Self::strictest(place.path.clone()),
                Some(format!(
                    "your organisation's settings cannot be relied on, so what a document may ask of \
                     this machine is at its strictest: {unread}"
                )),
            ),
        }
    }

    /// Everything that can be fixed, fixed at its strictest.
    fn strictest(path: PathBuf) -> Self {
        Self {
            path: Some(path),
            defaults: Vec::new(),
            fixed: Name::all()
                .filter_map(Name::strictest)
                .map(|value| Fixed {
                    value,
                    reason: Some("its settings cannot be read on this machine".to_owned()),
                })
                .collect(),
        }
    }

    /// What the lines of `bytes` say.
    pub(super) fn of(bytes: &[u8], path: PathBuf) -> (Self, Vec<Trouble>) {
        let mut said = Self {
            path: Some(path),
            ..Self::default()
        };
        let mut reasons = Vec::new();
        let (lines, mut troubles) = file::lines(bytes);
        for stated in lines {
            let line = stated.number;
            let (word, plain) = match stated.name.split_once(' ') {
                Some((word @ ("fixed" | "reason"), rest)) => (word, rest),
                _ => ("", &*stated.name),
            };
            let Some(name) = Name::read_any(plain) else {
                troubles.push(Trouble::NoSuchName {
                    line,
                    name: crate::policy::quoted(&stated.name),
                });
                continue;
            };
            if word == "reason" {
                reasons.push((line, name, stated.value));
                continue;
            }
            let value = file::value_of(name, stated.value);
            let strictest = (word == "fixed").then(|| name.strictest()).flatten();
            match (value, strictest) {
                (value, Some(strictest)) => {
                    if value.is_none() {
                        troubles.push(Trouble::FixedAtStrictest {
                            line,
                            name,
                            strictest: strictest.to_string(),
                        });
                    }
                    if said.fixed(name).is_some() {
                        troubles.push(Trouble::Again { line, name });
                    }
                    said.fixed.retain(|fixed| fixed.value.name() != name);
                    said.fixed.push(Fixed {
                        value: value.unwrap_or(strictest), // not a repair: said above.
                        reason: None,
                    });
                }
                (Some(value), None) => {
                    if word == "fixed" {
                        troubles.push(Trouble::NotToBeFixed { line, name });
                    }
                    set(&mut said.defaults, value);
                }
                (None, None) => troubles.push(Trouble::NoSuchValue {
                    line,
                    name,
                    value: crate::policy::quoted(stated.value),
                }),
            }
        }
        for (line, name, written) in reasons {
            let reason = file::unquoted(written)
                .and_then(|text| super::line(&text).map(str::to_owned))
                .filter(|text| !text.is_empty());
            match said
                .fixed
                .iter_mut()
                .find(|fixed| fixed.value.name() == name)
            {
                Some(fixed) if reason.is_some() => fixed.reason = reason,
                _ => troubles.push(Trouble::NoReason { line }),
            }
        }
        troubles.sort_by_key(Trouble::line);
        (said, troubles)
    }
}

/// Whether what stands at `place` is a regular file nobody but its owner may write, in a folder of
/// which the same is true.
fn believed(place: &Place) -> Result<(), Unread> {
    let unreadable = |path: &Path| {
        let path = path.to_path_buf();
        move |source| Unread::Unreadable { path, source }
    };
    // Where a link leads, so that the folder asked about is the one the file lies in.
    let path = std::fs::canonicalize(&place.path).map_err(unreadable(&place.path))?;
    let kind = std::fs::metadata(&path).map_err(unreadable(&path))?;
    if kind.is_dir() {
        return Err(Unread::Directory { path });
    }
    if !kind.is_file() {
        return Err(Unread::NotAFile { path });
    }
    #[cfg(unix)]
    {
        let only_the_owner_writes = |asked: &Path, of: &std::fs::Metadata| {
            use std::os::unix::fs::MetadataExt as _;

            /// The two bits that let a group and everybody write.
            const OTHERS_WRITE: u32 = 0o022;
            if of.uid() != place.owner || of.mode() & OTHERS_WRITE != 0 {
                return Err(Unread::NotTheAdministrators {
                    path: asked.to_path_buf(),
                });
            }
            Ok(())
        };
        only_the_owner_writes(&path, &kind)?;
        // A link's own folder is one it can be put into another's place in.
        let (within, of_the_link) = (path.parent(), place.path.parent());
        for asked in [within, of_the_link.filter(|folder| within != Some(*folder))]
            .into_iter()
            .flatten()
        {
            let of = std::fs::metadata(asked).map_err(unreadable(asked))?;
            only_the_owner_writes(asked, &of)?;
        }
    }
    Ok(())
}
