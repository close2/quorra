//! A person's changes as the bytes of one file, so that they outlive the window (ADR 11291).
//!
//! **What is written is commands and no copy of the document**: each in the encoding it crosses to
//! a confined worker with, which the host hands in ([`Codec`]), beside what it was measured against.
//! Read back, the list is what [`super::KeptEdits`] sends a worker that took a dead one's place, by
//! the same exchanges.
//!
//! **It is read whole or not at all.** An undo counts back through the list and an annotation is
//! named by the number its place gives it, so a list with one entry missing is another list.

use std::collections::BTreeSet;

use pdf_model::view::{Entered, QualifiedName};
use viewer_core::{
    Command, DocumentId, Edit, Event, RestrictionOverride, RestrictionPolicy, RestrictionScope,
    Viewing,
};

use super::{Act, Chosen, Kept, KeptEdits, MOST_COMMANDS, Names, Phase, Seen, Stopped, Told};

/// How a command becomes bytes and comes back from them.
///
/// The encoding is the one between a window and its confined worker, which is written in a crate
/// above this one, so a host hands it in.
#[derive(Debug, Clone, Copy)]
pub struct Codec {
    /// The bytes of a command; `None` where it has none.
    pub encode: fn(&Command) -> Option<Vec<u8>>,
    /// The command those bytes are; `None` where they are none.
    pub decode: fn(&[u8]) -> Option<Command>,
}

/// Why a list is not written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unlisted {
    /// Nothing is kept any more, and why.
    Stopped(Stopped),
    /// It would be longer than was allowed.
    TooLong,
}

/// The changes of one sitting, read back.
#[derive(Debug)]
pub struct List {
    /// The commands, in order.
    entries: Vec<Kept>,
    /// How many of them the last save wrote.
    written: Option<usize>,
    /// How many of them had their words left out, because the field hides what is typed.
    hidden: usize,
}

impl List {
    /// How many changes no save wrote, counted as the steps an undo takes.
    #[must_use]
    pub fn changes(&self) -> usize {
        let mut edits = KeptEdits::default();
        edits.count_again(&self.entries, self.written);
        edits.unwritten.steps().max(1)
    }

    /// Those changes named, the first few of them.
    #[must_use]
    pub fn names(&self) -> Option<String> {
        let mut names = Names::default();
        for kept in self.entries.iter().skip(self.written.unwrap_or_default()) {
            names.add(kept);
        }
        names.list()
    }

    /// Whether words are missing from it that a person typed into a field that hides them.
    #[must_use]
    pub const fn hides_words(&self) -> bool {
        self.hidden > 0
    }

    /// The list `bytes` are, or `None` where they are none.
    #[must_use]
    pub fn read(bytes: &[u8], codec: Codec) -> Option<Self> {
        let mut reader = Reader(bytes);
        let written = reader.number()?.checked_sub(1);
        let count = reader.number()?;
        if count > MOST_COMMANDS || written.is_some_and(|written| written > count) {
            return None;
        }
        let mut entries = Vec::new();
        let mut hidden = 0_usize;
        for _ in 0..count {
            let (kept, hides) = reader.kept(codec)?;
            entries.push(kept);
            hidden = hidden.saturating_add(usize::from(hides));
        }
        reader.0.is_empty().then_some(Self {
            entries,
            written,
            hidden,
        })
    }
}

impl KeptEdits {
    /// A number that is another one whenever the list may have changed.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// What the document is seen in and under from here on, for a window that has it in its own
    /// process and is told of none of it by a worker.
    pub fn stands_in(
        &mut self,
        extent: Option<(u32, u32, f32)>,
        view: Option<Viewing>,
        levels: (RestrictionPolicy, RestrictionOverride),
    ) {
        // A window that cannot say how large it is has said it with its last resize.
        self.extent = extent.or(self.extent);
        self.view = view;
        self.levels = levels;
    }

    /// The person answers the question that waits, in a window whose viewer numbers none.
    pub fn answering(&mut self, proceed: bool) {
        if proceed {
            self.out.granted = self.asked.is_some();
        } else {
            self.asked = None;
        }
        // The question may have been about a save.
        self.out.save_at.push(self.out.acts.len());
    }

    /// What is typed into `field` is hidden on the screen, or is not: Table 231 bit 14. The words of
    /// one that hides them are in no list.
    pub fn hides(&mut self, field: &QualifiedName, hides: bool) {
        if hides {
            self.hidden.insert(field.clone());
        } else {
            self.hidden.remove(field);
        }
    }

    /// The list as bytes, `most` of them at the most. What was typed and not committed yet is
    /// committed in it, because nobody will be typing when it is read.
    ///
    /// # Errors
    ///
    /// [`Unlisted`], where there is no list to put back.
    pub fn listed(&self, codec: Codec, most: usize) -> Result<Vec<u8>, Unlisted> {
        if let Some(why) = self.stopped {
            return Err(Unlisted::Stopped(why));
        }
        let commits: Vec<Kept> = self
            .typed
            .iter()
            .map(|(field, _)| {
                let commit = Act::Commit(field.clone(), viewer_core::Committing::Unstated);
                Kept::plain(commit, self.under())
            })
            .collect();
        let count = self.entries.len().saturating_add(commits.len());
        if count > MOST_COMMANDS || self.bytes > most {
            return Err(Unlisted::TooLong);
        }
        let mut bytes = Vec::new();
        number(
            &mut bytes,
            self.written.map_or(0, |at| at.saturating_add(1)),
        );
        number(&mut bytes, count);
        for kept in self.entries.iter().chain(&commits) {
            write_kept(&mut bytes, kept, &self.hidden, codec).ok_or(Unlisted::TooLong)?;
            if bytes.len() > most {
                return Err(Unlisted::TooLong);
            }
        }
        Ok(bytes)
    }

    /// Takes `list` as this document's changes, none of its own having been made: from here
    /// [`Self::next_to_put_back`] makes them again. `saved` says whether the file holds what the last save
    /// among them wrote.
    pub fn put_back(&mut self, list: List, saved: bool) {
        let written = list.written.filter(|_| saved);
        let levels = self.levels;
        *self = Self {
            extent: self.extent,
            view: self.view,
            scripts: self.scripts,
            was_open: self.was_open,
            standing: self.standing,
            levels,
            revision: self.revision.wrapping_add(1),
            ..Self::default()
        };
        self.count_again(&list.entries, written);
        self.bytes = list
            .entries
            .iter()
            .fold(0, |sum, kept| kept.weight().saturating_add(sum));
        self.entries = list.entries;
        self.written = written;
        self.phase = Phase::Sending(0);
        self.sent_at = Told::default();
        // What the document asks for on the way was asked for when this was first done.
        self.replayed = true;
    }

    /// [`Self::put_back`] for a window whose worker is let go for it: the one that takes its place is
    /// given the changes once it has opened the file, as after a death.
    pub fn put_back_in_a_new_worker(&mut self, list: List, saved: bool) {
        self.put_back(list, saved);
        self.phase = Phase::Reopening;
        self.of_an_earlier_sitting = true;
    }

    /// Whether anything was done to the document that a list would hold.
    #[must_use]
    pub fn holds_a_change(&self) -> bool {
        !(self.entries.is_empty() && self.unanswered.is_empty()) || self.a_change_is_out()
    }

    /// The next commands that make the changes of [`Self::put_back`] again, in order; `None` once all
    /// were handed over. None of them needs to be answered before the next.
    pub fn next_to_put_back(&mut self, document: DocumentId) -> Option<Vec<Command>> {
        if let Phase::Sending(sent) = self.phase
            && sent > 0
            && sent >= self.entries.len()
        {
            self.phase = Phase::Together;
            return None;
        }
        let (levels, departures) = self.levels;
        self.next_exchange(document, levels, departures)
    }

    /// The changes of [`Self::put_back`] were made again, so what comes now is asked for the first time.
    pub const fn is_put_back(&mut self) {
        self.replayed = false;
    }

    /// Whether `event` is passed over while the changes are made again ([`Self::withholds`]).
    #[must_use]
    pub const fn passes_over(&self, event: &Event) -> bool {
        self.withholds(event)
    }

    /// Counts `entries` as the person's steps, the first `written` of them on the disk.
    fn count_again(&mut self, entries: &[Kept], written: Option<usize>) {
        for (at, kept) in entries.iter().enumerate() {
            if written == Some(at) {
                self.unwritten.is_on_the_disk();
            }
            self.count(&kept.act);
        }
        if written == Some(entries.len()) {
            self.unwritten.is_on_the_disk();
        }
    }
}

/// Which of [`Chosen`]'s two a list states, as a byte; nothing chosen is 0.
const ALL: u8 = 1;
/// See [`ALL`].
const SWEPT: u8 = 2;

/// Writes `kept`; `None` where the codec has no bytes for it.
fn write_kept(
    bytes: &mut Vec<u8>,
    kept: &Kept,
    hidden: &BTreeSet<QualifiedName>,
    codec: Codec,
) -> Option<()> {
    let mut acted = Vec::new();
    kept.acted(&mut acted);
    let mut command = acted.pop()?;
    let hides = blank(&mut command, hidden);
    bytes.push(u8::from(hides));
    write_command(bytes, &command, codec)?;
    bytes.push(u8::from(kept.seen.is_some()));
    for command in kept.seen.into_iter().flat_map(Seen::shown) {
        write_command(bytes, &command, codec)?;
    }
    match kept.chosen {
        Chosen::Nothing | Chosen::Unstated => bytes.push(0),
        Chosen::All => bytes.push(ALL),
        Chosen::Swept(from, to) => {
            bytes.push(SWEPT);
            for value in [from.0, from.1, to.0, to.1] {
                bytes.extend(value.to_bits().to_le_bytes());
            }
        }
    }
    for policy in [kept.under, kept.placed_under] {
        let told = Command::Restrict(RestrictionScope::Window(policy));
        write_command(bytes, &told, codec)?;
    }
    Some(())
}

/// Takes the words out of `command` where it fills in a field of `hidden`, and answers whether it did.
fn blank(command: &mut Command, hidden: &BTreeSet<QualifiedName>) -> bool {
    let Command::Edit(Edit::SetField { field, value }) = command else {
        return false;
    };
    let Entered::Text(text) = value else {
        return false;
    };
    if text.is_empty() || !hidden.contains(field) {
        return false;
    }
    *value = Entered::Text(String::new());
    true
}

/// Writes one command, behind its length.
fn write_command(bytes: &mut Vec<u8>, command: &Command, codec: Codec) -> Option<()> {
    let encoded = (codec.encode)(command)?;
    number(bytes, encoded.len());
    bytes.extend(encoded);
    Some(())
}

/// Writes one number.
fn number(bytes: &mut Vec<u8>, number: usize) {
    // A length of this process is 64 bits at the most.
    bytes.extend(u64::try_from(number).unwrap_or(u64::MAX).to_le_bytes());
}

/// What is left of a list's bytes. Each reading is `None` where they are not what was written.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    /// The next `length` bytes.
    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let (taken, left) = self.0.split_at_checked(length)?;
        self.0 = left;
        Some(taken)
    }

    /// The next few bytes, as many as fit the answer.
    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    /// One byte that says yes or no.
    fn flag(&mut self) -> Option<bool> {
        match self.array()? {
            [0] => Some(false),
            [1] => Some(true),
            _ => None,
        }
    }

    /// One number.
    fn number(&mut self) -> Option<usize> {
        usize::try_from(u64::from_le_bytes(self.array()?)).ok()
    }

    /// One point.
    fn point(&mut self) -> Option<(f32, f32)> {
        let mut value = || Some(f32::from_bits(u32::from_le_bytes(self.array()?)));
        let (x, y) = (value()?, value()?);
        (x.is_finite() && y.is_finite()).then_some((x, y))
    }

    /// One command.
    fn command(&mut self, codec: Codec) -> Option<Command> {
        let length = self.number()?;
        (codec.decode)(self.take(length)?)
    }

    /// The levels of one command.
    fn policy(&mut self, codec: Codec) -> Option<RestrictionPolicy> {
        match self.command(codec)? {
            Command::Restrict(RestrictionScope::Window(policy)) => Some(policy),
            _ => None,
        }
    }

    /// One entry, and whether its words were left out.
    fn kept(&mut self, codec: Codec) -> Option<(Kept, bool)> {
        let hides = self.flag()?;
        let act = match self.command(codec)? {
            Command::Edit(edit) => Act::Edit(edit),
            Command::CommitField { field, by } => Act::Commit(field, by),
            Command::CancelField { field } => Act::Cancel(field),
            Command::Undo => Act::Undo,
            Command::Redo => Act::Redo,
            Command::BackTo(at) => Act::BackTo(at),
            Command::TakeOut(at) => Act::TakeOut(at),
            _ => return None,
        };
        let seen = if self.flag()? {
            let (shown, view) = (self.command(codec)?, self.command(codec)?);
            let (
                Command::Resize {
                    width,
                    height,
                    scale,
                },
                Command::View(view),
            ) = (shown, view)
            else {
                return None;
            };
            Some(Seen {
                extent: (width, height, scale),
                view,
            })
        } else {
            None
        };
        let chosen = match self.array()? {
            [0] => Chosen::Nothing,
            [ALL] => Chosen::All,
            [SWEPT] => Chosen::Swept(self.point()?, self.point()?),
            _ => return None,
        };
        let kept = Kept {
            act,
            seen,
            chosen,
            under: self.policy(codec)?,
            placed_under: self.policy(codec)?,
        };
        Some((kept, hides))
    }
}
