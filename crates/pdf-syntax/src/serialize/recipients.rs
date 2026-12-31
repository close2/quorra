//! ISO 32000-2 §7.6.5's public-key security handler, written: a file only certain people can open.
//!
//! > When encrypting the data, each recipient's X.509 public key certificate (as described in ITU-T
//! > Recommendation X.509) shall be available.
//!
//! §7.6.5.1 asks no more of whoever writes one. The people are chosen by their certificates, and no
//! private key is read or needed. What is written is the one configuration the standard does not
//! deprecate, as [`super::serialize_encrypted`] writes it of the other handler: `/SubFilter`
//! `adbe.pkcs7.s5`, Table 20's `/V` 5 and Table 25's `AESV3`, so §7.6.3.3's Algorithm 1.A over a
//! 256-bit file encryption key.
//!
//! # In two steps, and the first is where it can fail
//!
//! [`Recipients::seal`] makes the lists and the key, and refuses whoever cannot be served by name;
//! then [`serialize_for_recipients`] or [`crate::write::CopyEncryption::Recipients`] writes a file
//! under them. So a refusal comes before a byte is written, and the writer has nothing to ask of a
//! certificate.
//!
//! # The numbers of the clauses
//!
//! They are those of the printed standard. Errata Collection 3's Issue #196 gives Table 24 a heading
//! of its own, and what is printed as §7.6.5.3 is §7.6.5.4 there.

use std::io::Write;
use std::sync::Arc;

use pdf_pki::enveloped::sealing::{self, SealError, Unservable};
use pdf_pki::x509::{self, Certificate, X509Error};

use super::{
    Access, Assembly, Entropy, Options, Protected, SerializeError, Written, one_filter, write_file,
};
use crate::crypt::{self, Encryption};
use crate::object::{Dictionary, Name, Object};
use crate::version::Version;

/// §7.6.4.1: "Public-Key security handlers in this case shall use crypt filters named
/// `DefaultCryptFilter` when all document content is encrypted" (a crypt filter so named, as Issue
/// #89 of the errata has it).
const DEFAULT_CRYPT_FILTER: &[u8] = b"DefaultCryptFilter";

/// What the people of one list may do with the file.
///
/// §7.6.5.2's Table 24 is Table 22 but for bit 2, which "permits change of encryption and enables all
/// other permissions", so there are two answers and not one: somebody from whom nothing is held back
/// is told so by that bit, and may also take the protection off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Granted {
    /// Bit 2, and with it every other: what §7.6.4.1 calls full access.
    Everything,
    /// These, and bit 2 clear.
    Only(Access),
}

impl Granted {
    /// Table 24's word, "interpreted as an unsigned 32-bit quantity".
    ///
    /// Errata Collection 3's Issue #475 states bits 13 to 32: "Reserved. Must be 1." Bit 10 is "Not
    /// used" and "PDF writers shall always set this bit to 1". Of bits 1, 7 and 8 the table says
    /// nothing and a reader ignores them; they are written as Table 22 has them, which is what a
    /// reader that has one table for both handlers expects.
    #[must_use]
    pub const fn word(self) -> u32 {
        match self {
            Self::Everything => Access::ALL.flags().cast_unsigned() | 0b10,
            Self::Only(access) => access.flags().cast_unsigned(),
        }
    }
}

/// People who may do the same.
#[derive(Debug, Clone, Copy)]
pub struct RecipientList<'a> {
    /// What they may do.
    pub granted: Granted,
    /// Their certificates, each in X.509's DER.
    pub certificates: &'a [&'a [u8]],
}

/// Why a file cannot be written for the people it is meant for.
///
/// A person is named by their place: the list, and in it the certificate, each from zero.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum RecipientsError {
    /// There is nobody in the lists, or in one of them, so there is somebody missing whom the
    /// caller meant.
    #[error("nobody was chosen, so nobody could open the file")]
    Nobody,
    /// A certificate does not read.
    #[error("certificate {at} of list {list} does not read as X.509: {why}")]
    Unreadable {
        /// Which list.
        list: usize,
        /// Which of its certificates.
        at: usize,
        /// What stopped the reading.
        why: X509Error,
    },
    /// Nothing can be encrypted for this person.
    #[error("certificate {at} of list {list}: {why}")]
    Unservable {
        /// Which list.
        list: usize,
        /// Which of its certificates.
        at: usize,
        /// Why not.
        why: Unservable,
    },
    /// One person is in two lists that allow different things. §7.6.5.2's Table 23 has a reader take
    /// "those in the first matching list", so the second would say something that does not hold.
    #[error("certificate {at} of list {list} is in another list that allows something else")]
    Twice {
        /// The later list.
        list: usize,
        /// Which of its certificates.
        at: usize,
    },
    /// Two certificates have one issuer and one serial number, which is what a list names a person
    /// by, and are not the same: one of the two could not open the file.
    #[error("certificate {at} of list {list} has the issuer and the number of another person's")]
    Alike {
        /// The later list.
        list: usize,
        /// Which of its certificates.
        at: usize,
    },
    /// The source of random numbers refused, or the lists are longer than any that are read.
    #[error("the recipient lists could not be made: {0}")]
    Envelope(SealError),
}

/// The recipient lists of a file that is about to be written, and the key only they lead to.
pub struct Recipients {
    /// Table 27's `/Recipients`: one CMS object for each set of permissions.
    lists: Vec<Arc<[u8]>>,
    /// What the first list envelopes: §7.6.5.3's seed, which is in every list, and the first one's
    /// permissions.
    made: [u8; 24],
    /// The file encryption key.
    key: [u8; 32],
    /// Table 27's `/EncryptMetadata`.
    encrypt_metadata: bool,
}

impl std::fmt::Debug for Recipients {
    /// How many lists there are; the seed and the key are what the file keeps secret.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Recipients")
            .field("lists", &self.lists.len())
            .field("encrypt_metadata", &self.encrypt_metadata)
            .finish_non_exhaustive()
    }
}

/// The people of one set of permissions, as the lists are put together.
struct Gathered<'a> {
    /// Table 24's word.
    word: u32,
    /// Each certificate, with where it was named.
    people: Vec<(Certificate<'a>, &'a [u8], (usize, usize))>,
}

impl Recipients {
    /// Makes the recipient lists for `lists`, and the file encryption key they lead to.
    ///
    /// §7.6.5.2's Table 23: "There shall be only one CMS object per unique set of access
    /// permissions", so two lists that allow the same are written as one, and somebody named twice
    /// in it is in it once. The order is the one the permissions were first named in.
    ///
    /// # Errors
    ///
    /// [`RecipientsError`].
    pub fn seal(
        lists: &[RecipientList<'_>],
        encrypt_metadata: bool,
        entropy: &mut dyn Entropy,
    ) -> Result<Self, RecipientsError> {
        let gathered = gather(lists)?;
        let mut random = |out: &mut [u8]| entropy.fill(out);
        // §7.6.5.3: "The seed shall be a unique random number generated by the security handler that
        // encrypted the document." One seed for every list, because the key is a digest over the seed
        // and all the lists, and there is one key.
        let mut seed = [0u8; 20];
        if !random(&mut seed) {
            return Err(RecipientsError::Envelope(SealError::Random));
        }
        // "A 20-byte seed", then "[a] 4-byte value defining the permissions, most significant byte
        // first".
        let array = |word: u32| {
            let mut array = [0u8; 24];
            array[..20].copy_from_slice(&seed);
            array[20..].copy_from_slice(&word.to_be_bytes());
            array
        };
        let made = array(gathered.first().ok_or(RecipientsError::Nobody)?.word);
        let mut sealed: Vec<Arc<[u8]>> = Vec::with_capacity(gathered.len());
        for Gathered { word, people } in &gathered {
            let certificates: Vec<_> = people.iter().map(|(person, ..)| *person).collect();
            let list =
                sealing::seal(&array(*word), &certificates, &mut random).map_err(|error| {
                    match error {
                        SealError::Recipient { at, why } => people
                            .get(at)
                            .map_or(RecipientsError::Nobody, |&(_, _, (list, at))| {
                                RecipientsError::Unservable { list, at, why }
                            }),
                        other => RecipientsError::Envelope(other),
                    }
                })?;
            sealed.push(list.into());
        }
        // §7.6.5.3's steps (a) to (d), by the function the reader has.
        let digest = crypt::recipients_file_key(&seed, &sealed, !encrypt_metadata, 32);
        let mut key = [0u8; 32];
        key.copy_from_slice(&digest);
        Ok(Self {
            lists: sealed,
            made,
            key,
            encrypt_metadata,
        })
    }

    /// What opens the file for the program that has just written it, so that it can be read again
    /// before anybody is given it: no person's key, and no part of the file.
    ///
    /// It shows that the file decrypts under the key its lists envelope. That each person's own key
    /// leads to it only that person can show.
    #[must_use]
    pub fn as_made(&self) -> crate::RecipientKey {
        crate::RecipientKey::as_made(self.made)
    }
}

/// `lists` by what each allows, everybody in them once.
fn gather<'a>(lists: &[RecipientList<'a>]) -> Result<Vec<Gathered<'a>>, RecipientsError> {
    let mut gathered: Vec<Gathered<'a>> = Vec::new();
    for (
        list,
        RecipientList {
            granted,
            certificates,
        },
    ) in lists.iter().enumerate()
    {
        if certificates.is_empty() {
            return Err(RecipientsError::Nobody);
        }
        let word = granted.word();
        for (at, der) in certificates.iter().enumerate() {
            let person =
                x509::parse(der).map_err(|why| RecipientsError::Unreadable { list, at, why })?;
            sealing::key_of(&person).map_err(|why| RecipientsError::Unservable {
                list,
                at,
                why,
            })?;
            let known = gathered.iter().find_map(|group| {
                let (_, other, _) = group
                    .people
                    .iter()
                    .find(|(other, ..)| other.is_named_by(person.issuer, person.serial_number))?;
                Some((group.word, *other))
            });
            match known {
                Some((_, other)) if other != *der => {
                    return Err(RecipientsError::Alike { list, at });
                }
                Some((other, _)) if other != word => {
                    return Err(RecipientsError::Twice { list, at });
                }
                Some(_) => continue,
                None => {}
            }
            let named = (person, *der, (list, at));
            match gathered.iter_mut().find(|group| group.word == word) {
                Some(group) => group.people.push(named),
                None => gathered.push(Gathered {
                    word,
                    people: vec![named],
                }),
            }
        }
    }
    Ok(gathered)
}

impl<'e> Protected<'e> {
    /// §7.6.5's handler over the key of `recipients`, and the dictionary that states their lists.
    pub(crate) fn for_recipients(recipients: &Recipients, entropy: &'e mut dyn Entropy) -> Self {
        let name = |name: &'static [u8]| Object::Name(Name::new(name));
        // Table 20, and §7.6.5.2: "The Filter entry shall be the name of a public-key security
        // handler." Of the three the clause's NOTE names this is the one files are found with, and
        // `/SubFilter` is what says how the file is read.
        let mut dictionary = Dictionary::new();
        dictionary.insert(Name::new(&b"Filter"[..]), name(b"Adobe.PubSec"));
        dictionary.insert(Name::new(&b"SubFilter"[..]), name(b"adbe.pkcs7.s5"));
        dictionary.insert(Name::new(&b"V"[..]), Object::Integer(5));

        // Table 25's entries, and Table 27's beside them. `/Length` is in bits here: "public-key
        // security handlers express it as is (e.g., 256 means a length of 256 bits)".
        let mut filter = Dictionary::new();
        filter.insert(Name::new(&b"Type"[..]), name(b"CryptFilter"));
        filter.insert(Name::new(&b"CFM"[..]), name(b"AESV3"));
        filter.insert(Name::new(&b"AuthEvent"[..]), name(b"DocOpen"));
        filter.insert(Name::new(&b"Length"[..]), Object::Integer(256));
        let lists: Vec<_> = recipients
            .lists
            .iter()
            .cloned()
            .map(Object::String)
            .collect();
        filter.insert(Name::new(&b"Recipients"[..]), Object::Array(lists.into()));
        filter.insert(
            Name::new(&b"EncryptMetadata"[..]),
            Object::Boolean(recipients.encrypt_metadata),
        );
        one_filter(&mut dictionary, DEFAULT_CRYPT_FILTER, filter);

        Self {
            encryption: Encryption::for_output(
                recipients.key,
                DEFAULT_CRYPT_FILTER,
                Granted::Everything.word().cast_signed(),
                recipients.encrypt_metadata,
            ),
            dictionary,
            entropy,
            // Table 20 introduces `/V` 5, and Table 25 `AESV3`, at PDF 2.0.
            floor: Version { major: 2, minor: 0 },
        }
    }
}

/// [`super::serialize`], with §7.6.5's public-key security handler over the output: the file opens
/// for whoever has the private key of a certificate in `recipients`, and for nobody else.
///
/// What is left in the clear, and how each string and stream is encrypted, is
/// [`super::serialize_encrypted`]'s, by the same code: §7.6.2's exceptions do not turn on the
/// handler. `entropy` is where §7.6.3.3's initialisation vectors come from. The output's version is
/// raised to 2.0 where it is lower, for that function's reason.
///
/// # Errors
///
/// [`super::serialize`]'s, plus [`SerializeError::Entropy`] and [`SerializeError::Cipher`].
pub fn serialize_for_recipients<W: Write>(
    assembly: &Assembly<'_>,
    version: Version,
    options: Options,
    recipients: &Recipients,
    entropy: &mut dyn Entropy,
    out: &mut W,
) -> Result<Written, SerializeError> {
    let mut protected = Protected::for_recipients(recipients, entropy);
    write_file(assembly, version, options, Some(&mut protected), out)
}
