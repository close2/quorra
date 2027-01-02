//! *Save a Copy for Certain People…*: whom a copy is for, and what each of them may do (ADRs 10974,
//! 11547 to 11550).
//!
//! `pdf_transform::protect::people` writes the copy for the holders of certificates and opens it again,
//! in `quorra-transform-worker` and never in the window's own process; the run is
//! [`crate::clean::Cleaner`]'s, as that of the other copies is. This module holds what a window asks
//! first, in the one dialogue that is a list ([`crate::list_dialogue`]), so that no window has a word or
//! a judgement of its own.
//!
//! # The steps
//!
//! [`Choosing`] is the whole conversation, and each answer is the next of its steps ([`Next`]). The
//! first is the only one that is always asked: who, with oneself ticked. The others come where the
//! person wants them: which certificate is their own, once; what each may do; and who is kept on this
//! machine, to take somebody away.
//!
//! # Every name is a stranger's text
//!
//! Whoever made a certificate chose the letters in it. [`Person`] bounds them and takes out what shows
//! nothing or turns the direction; two people here who are called the same are told apart by who made
//! their certificates out and by the sum over each. **That nobody has checked whom a certificate
//! belongs to stands over the list**, before a copy is made and not after.

pub(crate) mod kept;

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use pdf_transform::protect::Withheld;
use pdf_transform::protect::people::{Allowed, People, Person};
use viewer_seat::Seat;

use crate::clean::Copying;
use crate::list_dialogue::{Judged, ListAnswer, ListAsked, ListRow, Role};
use crate::locked::Told;
use crate::remembered::{Files, Remember};

/// The command, as the one table names it.
pub const COMMAND: &str = "Save a Copy for Certain People…";

/// What the chooser for the files is called.
pub const FILES_TITLE: &str = "Choose the certificates people sent you";

/// What the button says that opens it.
pub const ADD: &str = "Add From Files…";

/// The endings of the files people hand certificates over in, for a chooser that shows some files only.
pub const ENDINGS: [&str; 6] = ["cer", "crt", "der", "pem", "p7b", "p7c"];

/// What is said of every certificate, before the copy is made.
pub const NOBODY_CHECKED: &str = "Nobody has checked that a certificate belongs to the person it names. Be \
                                  sure that each came from them.";

/// What stands over the list.
const FIRST: &str = "Only the people ticked here can open this copy, each with the key that belongs to their \
                     certificate. There is no password.";

/// What is said where nobody is there to be ticked.
const NOBODY_YET: &str = "Ask each person to send you their certificate, a small file whose name often ends in \
                          .cer, .crt or .pem, and add it here.";

/// What the ticks for what somebody may not do are worth.
const OBEDIENCE: &str = "Everybody here may do everything until something is ticked. Every program decides for \
                         itself whether it keeps to what is ticked, and in many the reader can switch it off.";

/// The most people in the list.
const MOST: usize = 200;

/// Where a person in the list is from.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Whence {
    /// A signature in the document in front is theirs.
    Signed,
    /// The file of this name.
    File(String),
    /// A copy was made for them before.
    Kept,
}

/// One person in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Listed {
    person: Person,
    whence: Whence,
    ticked: bool,
    /// What the copy asks of them.
    withheld: Vec<Withheld>,
}

/// The certificate that belongs to whoever makes the copy.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Own {
    person: Person,
    /// Whether it is to be kept as theirs, which one that was handed over at the start is not.
    keeps: bool,
}

/// What is asked now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Whom the copy is for.
    Who,
    /// Which of the people is oneself.
    WhoAmI,
    /// What each may do.
    WhatEach,
    /// Who is kept on this machine.
    WhoIsKept,
}

/// The dialogue, as far as it was answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choosing {
    told: Told,
    step: Step,
    /// What was found of the files that were chosen last and of the signers, to be said once.
    notes: Vec<String>,
    /// Whether whoever makes the copy is one of the people it is for.
    with_me: bool,
    own: Option<Own>,
    listed: Vec<Listed>,
    /// Whether it is asked what each may do.
    asks_what: bool,
    /// Where people are kept; `None` where nobody is to be.
    folder: Option<PathBuf>,
}

/// What comes after an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// The dialogue again, for its next step.
    Ask(Choosing),
    /// The files of certificates are chosen, [`Choosing::add`] takes them, and the dialogue comes again:
    /// also where the person chose none.
    Files(Choosing),
    /// The place of this copy is asked for.
    Place(Copying),
}

/// The folder people are kept in, where this window remembers anything.
#[must_use]
pub fn folder(files: &Files, remember: Remember) -> Option<PathBuf> {
    files
        .writes(remember)
        .then(|| files.beside_the_list("people"))
        .flatten()
}

impl Choosing {
    /// The dialogue for the document in front, as `told` says of it. The people kept in `folder` are read
    /// now and at no other time.
    #[must_use]
    pub fn of(told: Told, viewer: &Seat, folder: Option<PathBuf>) -> Self {
        let kept = folder.as_deref().map_or_default(kept::read);
        let handed_over = viewer
            .own_certificate()
            .and_then(|certificate| Person::read(certificate).ok())
            .map(|person| Own {
                person,
                keeps: false,
            });
        let mut choosing = Self {
            told,
            step: Step::Who,
            notes: Vec::new(),
            with_me: true,
            own: handed_over.or(kept.own.map(|person| Own {
                person,
                keeps: true,
            })),
            listed: Vec::new(),
            asks_what: false,
            folder,
        };
        for signed in viewer.signed() {
            // One that does not fit the document says nothing of who had it in hand.
            let Some(certificate) = signed.certificate.as_deref().filter(|_| signed.fits()) else {
                continue;
            };
            match Person::read(certificate) {
                Ok(person) => choosing.list(person, Whence::Signed, false),
                Err(why) => {
                    let said =
                        format!("The signer of this document is not in the list, since {why}.");
                    if !choosing.notes.contains(&said) {
                        choosing.notes.push(said);
                    }
                }
            }
        }
        for person in kept.others {
            choosing.list(person, Whence::Kept, false);
        }
        choosing
    }

    fn is_own(&self, person: &Person) -> bool {
        self.own.as_ref().is_some_and(|own| own.person == *person)
    }

    /// Puts `person` at the end of the list, where they are not in it.
    fn list(&mut self, person: Person, whence: Whence, ticked: bool) {
        if self.is_own(&person) || self.listed.iter().any(|one| one.person == person) {
            return;
        }
        self.listed.push(Listed {
            person,
            whence,
            ticked,
            withheld: Vec::new(),
        });
    }

    /// Takes the certificates in the files at `paths`, ticked, and says of each that is no person's why.
    pub fn add<P: AsRef<Path>>(&mut self, paths: &[P]) {
        self.notes.clear();
        let mut at = 0;
        for path in paths {
            let path = path.as_ref();
            let name = path.file_name().unwrap_or(path.as_os_str());
            let name = crate::untrusted::said(&name.to_string_lossy(), 200);
            let person = kept::read_file(path)
                .map_err(|error| error.to_string())
                .and_then(|bytes| Person::read(&bytes).map_err(|why| why.to_string()));
            let person = match person {
                Ok(person) => person,
                Err(why) => {
                    self.notes.push(format!("{name}: {why}."));
                    continue;
                }
            };
            if self.is_own(&person) {
                self.with_me = true;
                self.notes.push(format!("{name} is your own certificate."));
            } else if let Some(known) = self.listed.iter_mut().find(|one| one.person == person) {
                known.ticked = true;
                self.notes
                    .push(format!("{} was in the list already.", known.person.name()));
            } else if self.listed.len() >= MOST {
                self.notes.push(format!(
                    "{name} is not in the list, which has room for {MOST} people."
                ));
            } else {
                // Those that were added last are the first in sight, in the order they were chosen in.
                self.listed.insert(
                    at,
                    Listed {
                        person,
                        whence: Whence::File(name),
                        ticked: true,
                        withheld: Vec::new(),
                    },
                );
                at = at.saturating_add(1);
            }
        }
    }

    /// What the chooser is called that the second button opens in this step; `None` where it opens none.
    #[must_use]
    pub fn files_title(&self) -> Option<&'static str> {
        matches!(self.step, Step::Who | Step::WhoAmI).then_some(FILES_TITLE)
    }

    fn kept(&self) -> impl Iterator<Item = &Listed> {
        self.listed.iter().filter(|one| one.whence == Whence::Kept)
    }

    /// The person's own certificate, where it is kept as theirs.
    fn own_kept(&self) -> Option<&Own> {
        self.own
            .as_ref()
            .filter(|own| own.keeps && self.folder.is_some())
    }

    fn anybody_kept(&self) -> bool {
        self.own_kept().is_some() || self.kept().next().is_some()
    }

    fn ticked(&self) -> impl Iterator<Item = &Listed> {
        self.listed.iter().filter(|one| one.ticked)
    }

    /// The dialogue for the step it is at.
    #[must_use]
    pub fn asked(&self) -> ListAsked {
        let (title, about, rows, go, other) = match self.step {
            Step::Who => (
                "Save a Copy for Certain People",
                self.about(),
                self.who(),
                crate::locked::GO,
                Some(ADD),
            ),
            Step::WhoAmI => (
                "Which One Is You?",
                vec![
                    if self.listed.is_empty() {
                        "Add the file of your own certificate."
                    } else {
                        "Choose your own certificate, or add its file."
                    }
                    .to_owned(),
                    if self.folder.is_some() {
                        "It is kept on this computer, and you are not asked again."
                    } else {
                        "It is not kept, since this window remembers nothing."
                    }
                    .to_owned(),
                ],
                self.choices(self.listed.iter()),
                "This Is Me",
                Some(ADD),
            ),
            Step::WhatEach => (
                "What Each May Do",
                vec![OBEDIENCE.to_owned()],
                self.what_each(),
                crate::locked::GO,
                None,
            ),
            Step::WhoIsKept => (
                "People Kept on This Computer",
                vec![
                    "A copy was made for them before, so they are in the list. Whoever is taken off can be \
                     added from their file again."
                        .to_owned(),
                ],
                self.own_kept()
                    .map(|own| ListRow {
                        title: format!("You: {}", own.person.name()),
                        sentence: format!("Your own certificate, {}.", self.told_of(&own.person)),
                        role: Role::Choice,
                        further: false,
                    })
                    .into_iter()
                    .chain(self.choices(self.kept()))
                    .collect(),
                "Done",
                Some("Take Off the List"),
            ),
        };
        let mut about = about;
        if self.step != Step::Who {
            about.splice(0..0, self.notes.iter().cloned());
        }
        ListAsked {
            title: title.to_owned(),
            about,
            rows,
            go: go.to_owned(),
            other: other.map(str::to_owned),
            people: Some(Box::new(self.clone())),
            pages: None,
        }
    }

    fn about(&self) -> Vec<String> {
        let mut about = self.notes.clone();
        about.extend(self.told.sentences(
            FIRST,
            "The copy opens without the password this document has now.",
        ));
        // The one that matters most stands nearest the names.
        if self.listed.is_empty() {
            about.push(NOBODY_YET.to_owned());
        }
        about.push(NOBODY_CHECKED.to_owned());
        about
    }

    /// The people and the two ticks for more.
    fn who(&self) -> Vec<ListRow> {
        let me = self.own.as_ref().map_or_else(
            || ListRow {
                title: "You".to_owned(),
                sentence: "Which certificate is yours is asked next. Without this you cannot open the copy."
                    .to_owned(),
                role: Role::Tick(self.with_me),
                further: false,
            },
            |own| ListRow {
                title: format!("You: {}", own.person.name()),
                sentence: format!("Your own certificate, {}.", self.told_of(&own.person)),
                role: Role::Tick(self.with_me),
                further: false,
            },
        );
        let further = |title: &str, sentence: &str, ticked| ListRow {
            title: title.to_owned(),
            sentence: sentence.to_owned(),
            role: Role::Tick(ticked),
            further: true,
        };
        let mut rows = vec![me];
        rows.extend(
            self.listed
                .iter()
                .map(|one| self.row(one, Role::Tick(one.ticked))),
        );
        rows.push(ListRow {
            title: "More".to_owned(),
            sentence: String::new(),
            role: Role::More,
            further: false,
        });
        rows.push(further(
            "Say what each may do",
            "This is asked next. Otherwise everybody may print, copy and change what they open.",
            self.asks_what,
        ));
        if self.anybody_kept() {
            rows.push(further(
                "Take people off this list",
                "This is asked next, and then you are here again.",
                false,
            ));
        }
        rows
    }

    /// `one` as a row.
    fn row(&self, one: &Listed, role: Role) -> ListRow {
        let whence = match &one.whence {
            Whence::Signed => "Signed this document".to_owned(),
            Whence::File(name) => format!("From {name}"),
            Whence::Kept => "Kept from an earlier copy".to_owned(),
        };
        ListRow {
            title: one.person.name().to_owned(),
            sentence: format!("{whence}. Certificate {}.", self.told_of(&one.person)),
            role,
            further: false,
        }
    }

    fn choices<'a>(&self, people: impl Iterator<Item = &'a Listed>) -> Vec<ListRow> {
        people.map(|one| self.row(one, Role::Choice)).collect()
    }

    /// Who made the certificate of `person` out and until when, and its sum where somebody else in the
    /// list has the same name.
    fn told_of(&self, person: &Person) -> String {
        let by = if person.made_out_by() == person.name() {
            "made out by nobody else".to_owned()
        } else {
            format!("made out by {}", person.made_out_by())
        };
        let until = person
            .last_second()
            .and_then(crate::modification::at_unix_seconds)
            .and_then(crate::message_line::told::on_the_day)
            .map_or_default(|day| format!(", until {day}"));
        let everybody = self
            .own
            .iter()
            .map(|own| &own.person)
            .chain(self.listed.iter().map(|one| &one.person));
        let twin = everybody
            .filter(|other| *other != person)
            .any(|other| plain(other.name()) == plain(person.name()));
        let sum = if twin {
            let sum = kept::sum(person.certificate());
            let (first, rest) = sum.split_at(4);
            let (second, _) = rest.split_at(4);
            format!(", with the number {first} {second}")
        } else {
            String::new()
        };
        format!("{by}{until}{sum}")
    }

    /// Four ticks for each person who is ticked, in the order of [`Withheld::ALL`].
    fn what_each(&self) -> Vec<ListRow> {
        self.ticked()
            .flat_map(|one| {
                Withheld::ALL.map(|held| ListRow {
                    title: format!(
                        "{}: {}",
                        one.person.name(),
                        crate::locked::not_allowed(held)
                    ),
                    sentence: String::new(),
                    role: Role::Tick(one.withheld.contains(&held)),
                    further: false,
                })
            })
            .collect()
    }

    /// It with what the ticks of `answer` say in this step, and whether somebody is to be taken off the
    /// list.
    fn with(&self, answer: &ListAnswer) -> (Self, bool) {
        let mut choosing = self.clone();
        let mut ticks = answer.ticked.iter().copied();
        let mut takes_off = false;
        match self.step {
            Step::Who => {
                choosing.with_me = ticks.next().unwrap_or(self.with_me);
                for one in &mut choosing.listed {
                    one.ticked = ticks.next().unwrap_or(one.ticked);
                }
                choosing.asks_what = ticks.next().unwrap_or(self.asks_what);
                takes_off = ticks.next().unwrap_or(false);
            }
            Step::WhatEach => {
                for one in choosing.listed.iter_mut().filter(|one| one.ticked) {
                    one.withheld = Withheld::ALL
                        .into_iter()
                        .filter(|_| ticks.next().unwrap_or(false))
                        .collect();
                }
            }
            Step::WhoAmI | Step::WhoIsKept => {}
        }
        (choosing, takes_off)
    }

    /// It with the ticks of this step as `ticked` has them, for a window that shows it again.
    #[must_use]
    pub fn ticked_as(&self, ticked: Vec<bool>) -> Self {
        let answer = ListAnswer {
            ticked,
            ..ListAnswer::default()
        };
        self.with(&answer).0
    }

    /// What is said of `answer` as it stands, and whether the button takes it.
    #[must_use]
    pub fn judged(&self, answer: &ListAnswer) -> Judged {
        let (now, takes_off) = self.with(answer);
        let good = |says: String| Judged { says, good: true };
        match self.step {
            Step::Who if takes_off => {
                good("Who is to be taken off the list is asked next.".to_owned())
            }
            Step::Who if !now.with_me && now.ticked().next().is_none() => Judged {
                says: "Tick whoever is to open the copy, or add somebody from a file.".to_owned(),
                good: false,
            },
            Step::Who => good(now.people().beware().join(" ")),
            Step::WhoAmI => Judged {
                says: String::new(),
                good: answer.other || answer.row < self.listed.len(),
            },
            Step::WhatEach | Step::WhoIsKept => good(String::new()),
        }
    }

    /// Whom the copy is for.
    fn people(&self) -> People {
        let own = self.own.iter().filter(|_| self.with_me);
        People {
            chosen: own
                .map(|own| Allowed {
                    person: own.person.clone(),
                    withheld: Vec::new(),
                })
                .chain(self.ticked().map(|one| Allowed {
                    person: one.person.clone(),
                    withheld: one.withheld.clone(),
                }))
                .collect(),
            mine: self.with_me,
            now: SystemTime::now(),
        }
    }

    /// What comes after `answer`, one its button takes; for one it does not, the same again.
    #[must_use]
    pub fn answered(&self, answer: &ListAnswer) -> Next {
        let (mut choosing, takes_off) = self.with(answer);
        if answer.other && self.files_title().is_some() {
            return Next::Files(choosing);
        }
        choosing.notes.clear();
        match self.step {
            Step::WhoIsKept if answer.other => {
                choosing.take_away(answer.row);
                if !choosing.anybody_kept() {
                    choosing.step = Step::Who;
                }
                return Next::Ask(choosing);
            }
            Step::WhoIsKept => {
                choosing.step = Step::Who;
                return Next::Ask(choosing);
            }
            Step::Who if takes_off => {
                choosing.step = Step::WhoIsKept;
                return Next::Ask(choosing);
            }
            _ if !self.judged(answer).good => return Next::Ask(self.clone()),
            Step::WhoAmI => {
                let me = choosing.listed.remove(answer.row);
                choosing.own = Some(Own {
                    person: me.person,
                    keeps: true,
                });
            }
            Step::Who | Step::WhatEach => {}
        }
        if choosing.with_me && choosing.own.is_none() {
            choosing.step = Step::WhoAmI;
            return Next::Ask(choosing);
        }
        if self.step != Step::WhatEach && choosing.asks_what && choosing.ticked().next().is_some() {
            choosing.step = Step::WhatEach;
            return Next::Ask(choosing);
        }
        Next::Place(Copying::For(ForPeople {
            people: choosing.people(),
            keeps: choosing
                .own
                .filter(|own| own.keeps && choosing.with_me)
                .map(|own| own.person),
            folder: choosing.folder,
        }))
    }

    /// Takes the person in row `row` of those who are kept off the list and off the disk.
    fn take_away(&mut self, row: usize) {
        let own = self.own_kept().map(|own| own.person.clone());
        let before = usize::from(own.is_some());
        if let Some((own, folder)) = own.filter(|_| row == 0).zip(self.folder.as_deref()) {
            self.notes = vec![match kept::forget(folder, &own) {
                Ok(()) => {
                    self.own = None;
                    "Your own certificate is off the list.".to_owned()
                }
                Err(error) => format!("Your own certificate is still in the list: {error}."),
            }];
            return;
        }
        let row = row.saturating_sub(before);
        let place = self
            .listed
            .iter()
            .enumerate()
            .filter(|(_, one)| one.whence == Whence::Kept)
            .nth(row)
            .map(|(place, _)| place);
        let Some((place, folder)) = place.zip(self.folder.as_deref()) else {
            return;
        };
        let Some(one) = self.listed.get(place) else {
            return;
        };
        let name = one.person.name().to_owned();
        match kept::forget(folder, &one.person) {
            Ok(()) => {
                self.notes = vec![format!("{name} is off the list.")];
                self.listed.remove(place);
            }
            Err(error) => self.notes = vec![format!("{name} is still in the list: {error}.")],
        }
    }
}

/// A name as two of them are compared: without its spaces and its capitals.
fn plain(name: &str) -> String {
    name.split_whitespace()
        .flat_map(str::chars)
        .flat_map(char::to_lowercase)
        .collect()
}

/// A copy for certain people, as it was chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForPeople {
    people: People,
    /// The certificate that is kept as the person's own.
    keeps: Option<Person>,
    folder: Option<PathBuf>,
}

impl ForPeople {
    /// Whom it is for, each with what the copy asks of them, and whether whoever makes it is the first.
    pub(crate) fn people(&self) -> &People {
        &self.people
    }

    /// Keeps the people it is for, where this window remembers anything: once the copy is written.
    ///
    /// # Errors
    ///
    /// Why they are not kept, for the person.
    pub(crate) fn keep(&self) -> Result<(), String> {
        let Some(folder) = &self.folder else {
            return Ok(());
        };
        let own = usize::from(self.people.mine);
        let others = self.people.chosen.iter().skip(own).map(|one| &one.person);
        kept::keep(folder, self.keeps.as_ref(), others)
            .map_err(|error| format!("They are not kept for the next copy: {error}."))
    }

    /// Everybody it is for by name, with commas between them and *and* before the last. Past `most`
    /// names the rest are counted.
    pub(crate) fn names(&self, most: usize) -> String {
        let own = usize::from(self.people.mine);
        let mut names: Vec<String> = self
            .people
            .chosen
            .iter()
            .enumerate()
            .map(|(place, one)| {
                if place < own {
                    "you".to_owned()
                } else {
                    one.person.name().to_owned()
                }
            })
            .collect();
        if names.len() > most {
            let more = names.len().saturating_sub(most);
            names.truncate(most);
            names.push(format!("{more} more"));
        }
        match names.split_last() {
            None => String::new(),
            Some((one, [])) => one.clone(),
            Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        }
    }
}

#[cfg(test)]
mod tests;
