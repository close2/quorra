//! An organisation's settings for a machine: defaults for everybody on it, and some of them fixed (ADRs
//! 10988, 11348, 11537).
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
//! **On Windows it is a key of the registry**, `HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Quorra`, where the
//! system's own group policies are and which the administrator alone may write. Each line of the file is
//! a value of that key: its name is what stands before the `=`, `fixed links`, and its text what stands
//! after it, without quotation marks. Everything below holds for both.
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

use std::borrow::Cow;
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

/// The key of the registry that is the organisation's place on Windows, beneath `HKEY_LOCAL_MACHINE`.
#[cfg(any(windows, test))]
const POLICY: &str = r"SOFTWARE\Policies\Quorra";

/// The file's place on this system, or `None` on Windows, where it is a key of the registry.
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

/// A value of the organisation's key: its name, and what it says where that is a text.
#[cfg(any(windows, test))]
pub(super) type Said = (String, Option<String>);

/// What the organisation says, and nothing where it has no file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Company {
    /// The file, where there is one, or the key of the registry.
    pub(super) path: Option<PathBuf>,
    /// Whether it is a key of the registry.
    pub(super) is_policy: bool,
    /// What everybody begins with.
    pub(super) defaults: Vec<Value>,
    /// What nobody changes.
    pub(super) fixed: Vec<Fixed>,
}

/// One line of the organisation's, or one value of its key.
struct Stated<'a> {
    /// Which it is, from one.
    line: usize,
    /// The name, with `fixed` or `reason` before it.
    name: Cow<'a, str>,
    /// What it says, or `None` where that is no text.
    says: Option<Cow<'a, str>>,
    /// The same as it is shown where it is no value.
    shown: Cow<'a, str>,
}

impl Company {
    /// The organisation's word on `name`, where it is fixed.
    #[must_use]
    pub fn fixed(&self, name: Name) -> Option<&Fixed> {
        self.fixed.iter().find(|fixed| fixed.value.name() == name)
    }

    /// What the organisation says on this machine, and what the person is told of it.
    pub(super) fn of_this_machine() -> (Self, Option<String>) {
        #[cfg(windows)]
        return Self::of_a_policy(of_the_registry());
        #[cfg(not(windows))]
        Self::read(place().as_ref())
    }

    /// What the values of the key say; `None` where there is no key.
    #[cfg(any(windows, test))]
    pub(super) fn of_a_policy(read: Result<Option<Vec<Said>>, Unread>) -> (Self, Option<String>) {
        let key = policy();
        let mut values = match read {
            Ok(None) => return (Self::default(), None),
            Ok(Some(values)) => values,
            Err(unread) => {
                let (company, said) = Self::unbelieved(key, &unread);
                let is_policy = true;
                return (
                    Self {
                        is_policy,
                        ..company
                    },
                    said,
                );
            }
        };
        // The registry has an order of its own, which no administrator sees.
        values.sort();
        let stated = values
            .iter()
            .enumerate()
            .map(|(index, (name, says))| Stated {
                line: index.saturating_add(1),
                name: file::as_named(name.trim()),
                says: says.as_deref().map(|says| says.trim().into()),
                shown: says.as_deref().unwrap_or("that is no text").into(), // not a repair: it is only said.
            });
        let (mut company, troubles) = Self::stated(stated, Vec::new(), key.clone());
        company.is_policy = true;
        let said = super::launch::listed(&troubles, |line| {
            let named = line.checked_sub(1).and_then(|at| values.get(at));
            let name = named.map_or("", |(name, _)| name);
            format!("the value {}", crate::policy::quoted(name))
        });
        (company, Self::told(&key, said))
    }

    /// The sentence for what is wrong with some of the lines or values.
    fn told(path: &Path, said: Option<String>) -> Option<String> {
        said.map(|said| {
            format!(
                "in your organisation's settings, {}, {said}. The rest counts",
                path.display()
            )
        })
    }

    /// What holds where what is there cannot be relied on, and the sentence that says so.
    fn unbelieved(path: PathBuf, unread: &Unread) -> (Self, Option<String>) {
        (
            Self::strictest(path),
            Some(format!(
                "your organisation's settings cannot be relied on, so what a document may ask of \
                 this machine is at its strictest: {unread}"
            )),
        )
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
                let said = super::launch::listed(&troubles, |line| format!("line {line}"));
                (company, Self::told(&place.path, said))
            }
            Err(unread) => Self::unbelieved(place.path.clone(), &unread),
        }
    }

    /// Everything that can be fixed, fixed at its strictest.
    fn strictest(path: PathBuf) -> Self {
        Self {
            path: Some(path),
            is_policy: false,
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
        let (lines, troubles) = file::lines(bytes);
        let stated = lines.into_iter().map(|line| Stated {
            line: line.number,
            name: line.name,
            says: file::unquoted(line.value),
            shown: line.value.into(),
        });
        Self::stated(stated, troubles, path)
    }

    /// What is `stated` at `path`, with what is wrong with it after the `troubles` there were.
    fn stated<'a>(
        lines: impl Iterator<Item = Stated<'a>>,
        mut troubles: Vec<Trouble>,
        path: PathBuf,
    ) -> (Self, Vec<Trouble>) {
        let mut said = Self {
            path: Some(path),
            ..Self::default()
        };
        let mut reasons = Vec::new();
        for stated in lines {
            let line = stated.line;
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
                reasons.push((line, name, stated.says));
                continue;
            }
            let value = stated
                .says
                .as_deref()
                .and_then(|says| file::worth(name, says));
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
                    value: crate::policy::quoted(&stated.shown),
                }),
            }
        }
        for (line, name, says) in reasons {
            let reason = says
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

/// The organisation's key, as the person is told of it.
#[cfg(any(windows, test))]
fn policy() -> PathBuf {
    PathBuf::from(format!(r"HKEY_LOCAL_MACHINE\{POLICY}"))
}

/// The values of the organisation's key, in one read of at most [`file::BOUND`] bytes. Whose they are is not
/// asked: the system gives this branch to the administrator alone, and a key has no path that another
/// could be put into.
#[cfg(windows)]
fn of_the_registry() -> Result<Option<Vec<Said>>, Unread> {
    use windows_sandbox::Policy;

    let most = usize::try_from(file::BOUND).unwrap_or(usize::MAX); // Four thousand is less.
    match windows_sandbox::machine_policy(POLICY, most) {
        Ok(Policy::None) => Ok(None),
        Ok(Policy::Values(values)) => Ok(Some(
            values
                .into_iter()
                .map(|value| (value.name, value.text))
                .collect(),
        )),
        Ok(Policy::TooLarge) => Err(Unread::TooLarge { path: policy() }),
        Err(error) => Err(Unread::Unreadable {
            path: policy(),
            source: std::io::Error::other(error),
        }),
    }
}
