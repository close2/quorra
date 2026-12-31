//! A copy that only certain people can open: who they are, by the certificates they handed over.
//!
//! ISO 32000-2 §7.6.5 encrypts a file for the holders of certificates. Each opens it with the private
//! key that goes with their own, so no password is sent and none can be passed on; and whoever makes
//! the copy needs none of those keys.
//!
//! # What is said and what is refused
//!
//! Refused, by name and before anything is written: a certificate nothing can be encrypted for, and
//! one that says it is not to be used so (`pdf_pki::enveloped::sealing`); a file that is not one
//! person's certificate; and a person named twice who may do something else each time.
//!
//! Said, and the copy is made ([`People::beware`]): that whoever makes it is not among the people it is
//! for; that a certificate is out of its time, which changes nothing about the key; and that a key is
//! short. **That a certificate belongs to whom it names is nobody's word but the sender's**: nothing
//! here follows it to an authority, and a host tells the person so beside the names (ADR 11544).
//!
//! # What can be asked of the copy
//!
//! That it does not open without a key, that every one of these people is in its lists, and that what
//! the lists lead to decrypts it ([`pdf_syntax::serialize::Recipients::as_made`]).

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use pdf_pki::enveloped;
use pdf_pki::enveloped::sealing::{self, SealingKey, Unservable};
use pdf_pki::files::{self, NotOne};
use pdf_pki::x509::{self, Instant, X509Error};
use pdf_signature::trust::names;
use pdf_syntax::object::Object;
use pdf_syntax::serialize::{Granted, RecipientList, Recipients, RecipientsError};
use pdf_syntax::{Document, SyntaxError};

use super::{Withheld, not_so};
use crate::json::Value;
use crate::{Budget, Refusal};

/// The width in bits below which an RSA key is called short: SP 800-131A's line, since 2014, under
/// which a new thing is not to be encrypted with one.
const SHORT: usize = 2048;

/// The most characters of a name that are shown.
const MOST_SHOWN: usize = 100;

/// One person, by the certificate they handed over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    /// The certificate, in DER.
    certificate: Vec<u8>,
    /// What the certificate calls them.
    name: String,
    /// What it calls whoever made it out.
    made_out_by: String,
    /// The first and the last instant it is made out for, where they read.
    time: Option<(Instant, Instant)>,
    /// The width of an RSA key shorter than [`SHORT`].
    short: Option<usize>,
}

/// Why a file does not give a person a copy can be made for.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum NotAPerson {
    /// The file is not one person's certificate.
    #[error("{0}")]
    File(#[from] NotOne),
    /// It looks like one and does not read.
    #[error("the certificate in it does not read ({0})")]
    Unreadable(#[from] X509Error),
    /// It reads, and nothing can be encrypted for whoever has it.
    #[error("no copy can be made for {name}: {why}")]
    Unservable {
        /// What the certificate calls them.
        name: String,
        /// Why not.
        why: Unservable,
    },
}

impl Person {
    /// The person whose certificate `file` holds, in any form `pdf_pki::files` reads.
    ///
    /// # Errors
    ///
    /// [`NotAPerson`].
    pub fn read(file: &[u8]) -> Result<Self, NotAPerson> {
        let der = files::of_one_person(file)?;
        let certificate = x509::parse(&der)?;
        let name = shown(certificate.subject);
        let short = match sealing::key_of(&certificate) {
            Ok(SealingKey::Rsa(key)) => Some(key.bits()).filter(|bits| *bits < SHORT),
            Ok(SealingKey::Ec(_)) => None,
            Err(why) => return Err(NotAPerson::Unservable { name, why }),
        };
        let time = certificate
            .validity
            .map(|validity| (validity.not_before, validity.not_after));
        Ok(Self {
            name,
            made_out_by: shown(certificate.issuer),
            time,
            short,
            certificate: der,
        })
    }

    /// What the certificate calls them, fit to be shown.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What the certificate calls whoever made it out, which is the person where nobody else did.
    #[must_use]
    pub fn made_out_by(&self) -> &str {
        &self.made_out_by
    }

    /// The last second the certificate is made out for, since 1970, where it reads.
    #[must_use]
    pub fn last_second(&self) -> Option<i64> {
        self.time.map(|(_, last)| last.unix_seconds())
    }

    /// The certificate, in DER, for a host that keeps it.
    #[must_use]
    pub fn certificate(&self) -> &[u8] {
        &self.certificate
    }

    /// What is worth knowing of the certificate at `now`, in sentences a person reads.
    #[must_use]
    pub fn beware(&self, now: SystemTime) -> Vec<String> {
        let name = &self.name;
        let now = now
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|since| i64::try_from(since.as_secs()).ok())
            .map(Instant::from_unix_seconds);
        let mut said = Vec::new();
        if let (Some(now), Some((first, last))) = (now, self.time) {
            if now > last {
                said.push(format!(
                    "The certificate of {name} ran out on {}. The copy opens with the key all the same, \
                     where {name} still has it.",
                    day_of(last)
                ));
            }
            if now < first {
                said.push(format!(
                    "The certificate of {name} holds only from {}. The copy opens with the key \
                     all the same.",
                    day_of(first)
                ));
            }
        }
        if mixes_alphabets(name) {
            said.push(format!(
                "The name {name} has letters of more than one alphabet, some of which look alike. Be sure \
                 that it is who you think."
            ));
        }
        if let Some(bits) = self.short {
            said.push(format!(
                "The key of {name} is short, with {bits} bits. Somebody with enough machines can work \
                 it out and open the copy."
            ));
        }
        said
    }
}

/// `2024-05-01`.
fn day_of(instant: Instant) -> String {
    u64::try_from(instant.unix_seconds())
        .ok()
        .and_then(|seconds| UNIX_EPOCH.checked_add(Duration::from_secs(seconds)))
        .and_then(pdf_model::xmp::instant)
        .and_then(|date| date.split_once('T').map(|(day, _)| day.to_owned()))
        .unwrap_or_else(|| "a day before 1970".to_owned())
}

/// The name in a certificate as it is shown: whoever made the certificate chose its letters, so what
/// moves a terminal's cursor, turns the direction of the words beside it or shows nothing at all is left
/// out: two names that differ in such a letter alone would look like one.
fn shown(name: &[u8]) -> String {
    let called = names::called(name).unwrap_or_default();
    let words: Vec<_> = called
        .split(|letter: char| letter.is_whitespace() || letter.is_control())
        .map(|word| {
            word.chars()
                .filter(|letter| !shows_nothing(*letter))
                .collect::<String>()
        })
        .filter(|word| !word.is_empty())
        .collect();
    let words: String = words.join(" ").chars().take(MOST_SHOWN).collect();
    if words.is_empty() {
        return "somebody without a name".to_owned();
    }
    words
}

/// Whether `letter` turns the direction of what stands beside it or is one that a reader does not see:
/// Unicode's `Bidi_Control` and `Default_Ignorable_Code_Point`, and the notes between lines.
const fn shows_nothing(letter: char) -> bool {
    matches!(
        letter,
        '\u{AD}'
            | '\u{34F}'
            | '\u{61C}'
            | '\u{115F}'..='\u{1160}'
            | '\u{17B4}'..='\u{17B5}'
            | '\u{180B}'..='\u{180F}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{3164}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
            | '\u{FFA0}'
            | '\u{FFF0}'..='\u{FFFB}'
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0000}'..='\u{E0FFF}'
    )
}

/// Whether `name` has letters of two of the alphabets whose letters look like each other's: Latin, Greek
/// and Cyrillic.
fn mixes_alphabets(name: &str) -> bool {
    let has = |of: fn(char) -> bool| {
        name.chars()
            .any(|letter| letter.is_alphabetic() && of(letter))
    };
    let latin = has(
        |letter| matches!(letter, 'A'..='Z' | 'a'..='z' | '\u{C0}'..='\u{24F}' | '\u{1E00}'..='\u{1EFF}'),
    );
    let greek = has(|letter| matches!(letter, '\u{370}'..='\u{3FF}' | '\u{1F00}'..='\u{1FFF}'));
    let cyrillic = has(|letter| matches!(letter, '\u{400}'..='\u{52F}'));
    [latin, greek, cyrillic]
        .into_iter()
        .filter(|has| *has)
        .count()
        > 1
}

/// A person, and what they are asked not to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Allowed {
    /// Who.
    pub person: Person,
    /// What is kept back. With nothing here they may do everything, which includes taking the
    /// protection off (§7.6.5.2's Table 24, bit 2).
    pub withheld: Vec<Withheld>,
}

impl Allowed {
    /// Table 24's permissions.
    fn granted(&self) -> Granted {
        if self.withheld.is_empty() {
            Granted::Everything
        } else {
            Granted::Only(Withheld::access(&self.withheld))
        }
    }

    /// The person as a report's JSON has them.
    pub(crate) fn as_json(&self) -> Value {
        let withheld = self.withheld.iter().map(|one| Value::text(one.word()));
        Value::Object(vec![
            ("name".to_owned(), Value::text(self.person.name.clone())),
            (
                "made_out_by".to_owned(),
                Value::text(self.person.made_out_by.clone()),
            ),
            ("forbidden".to_owned(), Value::Array(withheld.collect())),
        ])
    }
}

/// Whom a copy is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct People {
    /// Everybody it is for, in the order they were chosen in.
    pub chosen: Vec<Allowed>,
    /// Whether whoever makes the copy is one of them, as far as they said.
    pub mine: bool,
    /// When it is made, which a certificate's time is held against.
    pub now: SystemTime,
}

impl People {
    /// What is worth knowing before the copy is sent, in sentences a person reads.
    #[must_use]
    pub fn beware(&self) -> Vec<String> {
        let mut said = Vec::new();
        if !self.mine {
            said.push(
                "You did not say that you are one of the people this copy is for. If you are not, \
                 you cannot open it, so keep the document it was made from."
                    .to_owned(),
            );
        }
        for Allowed { person, .. } in &self.chosen {
            for sentence in person.beware(self.now) {
                if !said.contains(&sentence) {
                    said.push(sentence);
                }
            }
        }
        said
    }

    /// Everybody once, though they were named twice.
    pub(super) fn each(&self) -> Vec<Allowed> {
        let mut each: Vec<Allowed> = Vec::with_capacity(self.chosen.len());
        for one in &self.chosen {
            if !each.iter().any(|known| known.person == one.person) {
                each.push(one.clone());
            }
        }
        each
    }

    /// The lists and the key of the copy, or why it cannot be made for these people.
    pub(super) fn sealed(&self) -> Result<Recipients, String> {
        let certificates: Vec<[&[u8]; 1]> = self
            .chosen
            .iter()
            .map(|one| [one.person.certificate()])
            .collect();
        let lists: Vec<_> = self
            .chosen
            .iter()
            .zip(&certificates)
            .map(|(one, certificates)| RecipientList {
                granted: one.granted(),
                certificates,
            })
            .collect();
        // Every list is of one person, so the list is what names them.
        let name = |list: usize| {
            self.chosen
                .get(list)
                .map_or("somebody", |one| one.person.name())
        };
        Recipients::seal(&lists, true, &mut pdf_syntax::SystemEntropy).map_err(|why| match why {
            RecipientsError::Nobody => {
                "nobody was chosen for the copy, so nobody could open it".to_owned()
            }
            RecipientsError::Unreadable { list, why, .. } => {
                format!("the certificate of {} does not read ({why})", name(list))
            }
            RecipientsError::Unservable { list, why, .. } => {
                format!("no copy can be made for {}: {why}", name(list))
            }
            RecipientsError::Twice { list, .. } => format!(
                "{} is named twice and may do something else each time; name each person once",
                name(list)
            ),
            RecipientsError::Alike { list, .. } => format!(
                "the certificate of {} has the number of another one here and is not the same, so \
                 one of the two could not open the copy",
                name(list)
            ),
            other => format!("the copy cannot be made: {other}"),
        })
    }
}

/// The copy, read again: it opens for nobody without a key, its lists name everybody it is for, and
/// what the lists lead to opens it.
pub(super) fn opened(
    bytes: &[u8],
    people: &People,
    sealed: &Recipients,
    budget: &Budget,
) -> Result<Document, Refusal> {
    if !matches!(
        Document::open_with_password(bytes.to_vec(), budget.limits, ""),
        Err(SyntaxError::RecipientRequired)
    ) {
        return Err(not_so("opens without anybody's key"));
    }
    let copy = Document::open_with_recipient(bytes.to_vec(), budget.limits, &sealed.as_made())
        .map_err(|error| not_so(&format!("does not open again ({error})")))?;
    let lists = lists_of(&copy);
    for one in &people.chosen {
        let named = x509::parse(one.person.certificate()).is_ok_and(|certificate| {
            lists.iter().any(|list| {
                enveloped::parse(list).is_ok_and(|list| list.recipient(&certificate).is_some())
            })
        });
        if !named {
            return Err(not_so(&format!("does not name {}", one.person.name())));
        }
    }
    Ok(copy)
}

/// Table 27's `/Recipients` in every crypt filter of `copy`.
fn lists_of(copy: &Document) -> Vec<Vec<u8>> {
    let encrypt = copy
        .trailer()
        .get("Encrypt")
        .map(|entry| copy.resolve(entry));
    let filters = encrypt
        .as_ref()
        .and_then(Object::as_dict)
        .map(|encrypt| copy.get_key(encrypt, "CF"));
    let mut lists = Vec::new();
    for (_, filter) in filters
        .as_ref()
        .and_then(Object::as_dict)
        .into_iter()
        .flat_map(pdf_syntax::Dictionary::iter)
    {
        let filter = copy.resolve(filter);
        let Some(filter) = filter.as_dict() else {
            continue;
        };
        let stated = copy.get_key(filter, "Recipients");
        for list in stated.as_array().unwrap_or_default() {
            lists.extend(copy.resolve(list).as_string().map(<[u8]>::to_vec));
        }
    }
    lists
}

#[cfg(test)]
mod tests {
    use super::{mixes_alphabets, shows_nothing};

    /// Letters nobody sees, and those that turn the direction of writing, are no part of a name; those
    /// of every script that is written are.
    #[test]
    fn letters_nobody_sees_are_known() {
        for letter in [
            '\u{AD}',
            '\u{200B}',
            '\u{200E}',
            '\u{202E}',
            '\u{2066}',
            '\u{3164}',
            '\u{FE0F}',
            '\u{FEFF}',
            '\u{E0041}',
        ] {
            assert!(shows_nothing(letter), "{:x}", u32::from(letter));
        }
        for letter in "Müßig Ελένη Олена محمد 明 עדה आदा".chars() {
            assert!(!shows_nothing(letter), "{letter}");
        }
    }

    /// One Cyrillic letter in a Latin name is remarked upon, and a name in one alphabet is not, whatever
    /// stands beside its letters.
    #[test]
    fn a_name_in_two_alphabets_is_known() {
        for name in ["Ann\u{430} Beispiel", "\u{391}nna", "Олена Beispiel"] {
            assert!(mixes_alphabets(name), "{name}");
        }
        for name in [
            "Carla Müßig 2.",
            "Олена",
            "Ελένη",
            "明 Wang",
            "",
            "Łukasz Żak",
        ] {
            assert!(!mixes_alphabets(name), "{name}");
        }
    }
}
