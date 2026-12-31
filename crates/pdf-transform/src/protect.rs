//! `protect` — one document written whole under a password somebody chose, for certain people alone,
//! or without either (ADRs 10974, 11063, 11370, 11543).
//!
//! The copy holds what the document leads to and nothing of its earlier states, since the writer is
//! the clean copy's ([`standing_copy`]), and none of its signatures ([`crate::unsigned`]); nothing
//! else of it changes. Under a password it is encrypted
//! by ISO 32000-2 §7.6.4 at revision 6, the only one the standard does not deprecate, whatever the
//! document was encrypted by.
//!
//! # It is opened again before it is written
//!
//! With the password, which has to open it, and without, which must not; a copy without a password has
//! to open for anybody. A person who sends a file under a password they cannot open it with, or under
//! none, learns it from somebody else, so `run` asks the file and not the writer. Of a copy for certain
//! people it asks what can be asked without their keys, which nobody but them has ([`people`]).

use pdf_model::{Pages, pdfua};
use pdf_syntax::object::Dictionary;
use pdf_syntax::serialize::{Form, ObjectStreams, Options, Streams, Unsigning};
use pdf_syntax::write::{CopyEncryption, standing_copy};
use pdf_syntax::{Document, SyntaxError};

use crate::pattern::Pattern;
use crate::{Budget, Origin, Protect, Refusal, Report, Sinks, Warning};

pub mod people;

use people::{Allowed, People};

/// A copy under another password, for certain people, or under none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtectPlan {
    /// Which source.
    pub source: usize,
    /// How the copy is named.
    pub names: Pattern,
    /// Which of the three it is.
    pub lock: Lock,
}

/// What opens the copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lock {
    /// The one that is given beside the plan ([`crate::apply_protected`]).
    New,
    /// The key of any of these people, and no password (ISO 32000-2 §7.6.5).
    For(People),
    /// None. The document has one, or was locked in another way, and the copy opens for anybody.
    Removed,
}

/// Who can open a copy, as the run found when it opened it again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpensFor {
    /// Anybody.
    Anybody,
    /// Whoever has its password.
    ThePassword,
    /// These people, and nobody else.
    People(Vec<Allowed>),
}

/// Writes the copy.
///
/// # Errors
///
/// [`Refusal::Assembly`] where the two do not fit — a password with [`Lock::Removed`] or
/// [`Lock::For`], none with [`Lock::New`], a document that has none to take off — where somebody the
/// copy is for could not open it, and where the copy cannot be made or does not
/// open as it has to; [`Refusal::Reconstructed`] where only this reader's recovery reads the document;
/// [`Refusal::Sink`] where it cannot be written.
pub(crate) fn run(
    plan: &ProtectPlan,
    document: &Document,
    sinks: &dyn Sinks,
    protect: Option<&Protect>,
    budget: &Budget,
    report: &mut Report,
) -> Result<(), Refusal> {
    let refused = |why: &str| Refusal::Assembly(why.to_owned());
    let mut sealed = None;
    let encryption = match (&plan.lock, protect) {
        (Lock::New, Some(protect)) => {
            usable(protect).map_err(refused)?;
            CopyEncryption::Revision6(protect.stated())
        }
        (Lock::New, None) => return Err(refused("no password was chosen for the copy")),
        (Lock::Removed, None) if document.is_encrypted() => CopyEncryption::Removed,
        (Lock::Removed, None) => {
            return Err(refused(
                "this document has no password, so none can be taken off",
            ));
        }
        (Lock::For(people), None) => {
            CopyEncryption::Recipients(sealed.insert(people.sealed().map_err(Refusal::Assembly)?))
        }
        (Lock::Removed | Lock::For(_), Some(_)) => {
            return Err(refused("a copy without a password was given one"));
        }
    };
    let root = crate::optimize::catalog_of(document)?;
    crate::optimize::refuse_a_source_a_copy_would_carry_broken(document, root)?;

    let unsigning = Unsigning::of(document);
    let mut unsigned = crate::clean::Changed::new();
    crate::optimize::without_the_security_store(document, root, &mut unsigned);
    let standing = crate::unsigned::without(crate::clean::with(document, unsigned), root);
    let options = Options {
        form: Form::of(document),
        object_streams: ObjectStreams::DEFAULT,
        // What the producer packed stays packed as it is: a password changes nothing else.
        streams: Streams::Carry,
    };
    let copy = standing_copy(
        &standing,
        &Dictionary::new(),
        options,
        encryption,
        &mut pdf_syntax::SystemEntropy,
    )
    .map_err(|error| Refusal::Assembly(error.to_string()))?;

    let again = match (&plan.lock, &sealed) {
        (Lock::For(people), Some(sealed)) => people::opened(&copy.bytes, people, sealed, budget)?,
        _ => opened_as_it_has_to(&copy.bytes, protect, budget)?,
    };
    let pages = Pages::new(&again).len();
    if pages != Pages::new(document).len() {
        return Err(refused(
            "the copy was made and has not as many pages as the document, so it was not written",
        ));
    }
    report.warnings.extend(crate::unsigned::warnings(
        &unsigning,
        plan.source,
        "the copy",
    ));
    let opens_for = match &plan.lock {
        Lock::New => OpensFor::ThePassword,
        Lock::Removed => OpensFor::Anybody,
        Lock::For(people) => {
            let worth_knowing = people.beware().into_iter().map(|detail| Warning {
                source: plan.source,
                page: None,
                detail,
            });
            report.warnings.extend(worth_knowing);
            OpensFor::People(people.each())
        }
    };
    let settlement = pdfua::carried(&standing);
    let origin = Origin::Protected {
        source: plan.source,
        pages,
        opens_for,
    };
    let output = crate::repair::write(&plan.names, &again, origin, sinks)?;
    report.settled(plan.source, &output.name, settlement);
    report.outputs.push(output);
    Ok(())
}

/// Why the passwords of `protect` cannot be a copy's, or nothing.
fn usable(protect: &Protect) -> Result<(), &'static str> {
    let (user, owner) = (
        protect.user_password.reveal(),
        protect.owner_password.reveal(),
    );
    why_not(user).map_or(Ok(()), Err)?;
    if owner.is_empty() {
        return Ok(());
    }
    if owner == user {
        return Err(SAME);
    }
    why_not(owner).map_or(Ok(()), Err)
}

/// What is said where a password was typed twice and not the same twice.
pub const DIFFERENT: &str = "The two are not the same.";

/// What a copy asks of whoever opens it with the first password, where it has a second, or of one of
/// the people it is for.
///
/// ISO 32000-2 §7.6.4.2's Table 22 has seven bits; these are the four things a person means by them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Withheld {
    /// Bits 3 and 12.
    Print,
    /// Bit 5.
    Copy,
    /// Bits 4 and 11: the pages and what is on them.
    Change,
    /// Bits 6 and 9: notes, and what stands in fields.
    Fill,
}

impl Withheld {
    /// All of them, in the order they are shown in.
    pub const ALL: [Self; 4] = [Self::Print, Self::Copy, Self::Change, Self::Fill];

    /// The word a command line has for it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Print => "print",
            Self::Copy => "copy",
            Self::Change => "change",
            Self::Fill => "fill",
        }
    }

    /// Reads a list of [`Self::word`]s with commas between them.
    ///
    /// # Errors
    ///
    /// The word that is none.
    pub fn read(list: &str) -> Result<Vec<Self>, String> {
        list.split(',')
            .map(|word| {
                let known = Self::ALL
                    .into_iter()
                    .find(|known| known.word() == word.trim());
                known.ok_or_else(|| word.to_owned())
            })
            .collect()
    }

    /// What is left to whoever opens the copy, of whom these are asked.
    #[must_use]
    pub fn access(withheld: &[Self]) -> pdf_syntax::Access {
        let leaves = |one: Self| !withheld.contains(&one);
        pdf_syntax::Access {
            print: leaves(Self::Print),
            print_faithfully: leaves(Self::Print),
            copy: leaves(Self::Copy),
            modify: leaves(Self::Change),
            assemble: leaves(Self::Change),
            annotate: leaves(Self::Fill),
            fill_forms: leaves(Self::Fill),
        }
    }
}

/// What is said of a second password that is the first one.
pub const SAME: &str =
    "The second password is the first one, so nothing would be asked of anybody. Choose another.";

/// Why `password` cannot be chosen for a file, in words a person reads, or `None` where it can.
///
/// ISO 32000-2 §7.6.4.1 prepares a password before it is used, and what that preparation refuses no
/// program that follows it could be given.
#[must_use]
pub fn why_not(password: &str) -> Option<&'static str> {
    use pdf_syntax::Unusable;
    match pdf_syntax::prepared_length(password) {
        Ok(_) => None,
        Err(Unusable::Empty) => Some("An empty password keeps nobody out."),
        Err(Unusable::Character) => Some(
            "A sign in this password cannot be used in the password of a PDF, as small pictures \
             cannot. Leave it out.",
        ),
        Err(Unusable::Direction) => Some(
            "A password with Hebrew or Arabic letters has to begin and end with one, and has no Latin \
             letters in it.",
        ),
    }
}

/// What is worth knowing of a password that can be chosen, or `None`: that a keyboard elsewhere may
/// not have its signs, and that its end counts for nothing.
#[must_use]
pub fn beware(password: &str) -> Option<&'static str> {
    if pdf_syntax::prepared_length(password)
        .is_ok_and(|length| length > pdf_syntax::MOST_PASSWORD_BYTES)
    {
        return Some("Only its first 127 letters count, and fewer where they have accents.");
    }
    (!password.is_ascii()).then_some(
        "It has signs that a keyboard in another country may not have. Whoever is to open the copy \
         has to be able to type them.",
    )
}

/// The refusal of a copy that is not as it has to be.
fn not_so(what: &str) -> Refusal {
    Refusal::Assembly(format!(
        "the copy was made and {what}, so it was not written"
    ))
}

/// The copy, read again: it opens with each password it has, and with none only where it has none.
fn opened_as_it_has_to(
    bytes: &[u8],
    protect: Option<&Protect>,
    budget: &Budget,
) -> Result<Document, Refusal> {
    let open =
        |password: &str| Document::open_with_password(bytes.to_vec(), budget.limits, password);
    let nobody = open("");
    let Some(protect) = protect else {
        let copy = nobody.map_err(|error| not_so(&format!("does not open again ({error})")))?;
        if copy.is_encrypted() {
            return Err(not_so("is still encrypted"));
        }
        return Ok(copy);
    };
    if !matches!(nobody, Err(SyntaxError::PasswordRequired)) {
        return Err(not_so("opens without the password"));
    }
    let owner = protect.owner_password.reveal();
    if !owner.is_empty() {
        let as_owner = open(owner).map_err(|_| not_so("does not open with its second password"))?;
        if !as_owner.permissions().is_some_and(|granted| granted.owner) {
            return Err(not_so("does not know its second password for one"));
        }
    }
    open(protect.user_password.reveal()).map_err(|_| not_so("does not open with its password"))
}
