//! What a document says of itself, and what its signatures come to, as `viewer_core` has it: the values
//! of [`crate::About`] and [`crate::Standing`].

use pdf_model::reference::Refusal;
use pdf_model::restriction::Operation;
use pdf_signature::revocation::wanted::Wanted;
use pdf_syntax::Date;
use viewer_core::{
    Allows, Damage, Day, Facts, Finding, IssuersAnswered, LooksSigned, Marked, Marks,
    ShownAsSigned, SignatureMark, SignedBy, SignedName, Since, Told, Topic, Word,
};

use super::crosses::{Crosses, one_of, record};
use super::edit::{operation_code, operation_of};
use super::error::ProtocolError;
use super::wire::{Reader, Writer};
use crate::{About, Standing};

/// The most findings there are against one signature: each at most once.
const MOST_FINDINGS: usize = Finding::EVERY.len();

impl Crosses for Date {
    const WHAT: &'static str = "a date";

    fn put(&self, writer: &mut Writer) {
        let Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
            offset,
        } = self;
        writer.i64(i64::from(*year));
        for field in [month, day, hour, minute, second] {
            writer.u8(*field);
        }
        writer.option_i64(offset.map(i64::from));
    }

    fn take(reader: &mut Reader<'_>) -> Result<Self, ProtocolError> {
        let what = Self::WHAT;
        let outside = ProtocolError::Unbuildable {
            what,
            why: "a field is outside what ISO 32000-2 §7.9.4 gives it",
        };
        let year = i32::try_from(reader.i64(what)?).map_err(|_| outside.clone())?;
        let mut field = |from: u8, to: u8| {
            let value = reader.u8(what)?;
            if (from..=to).contains(&value) {
                Ok(value)
            } else {
                Err(outside.clone())
            }
        };
        let (month, day) = (field(1, 12)?, field(1, 31)?);
        let (hour, minute, second) = (field(0, 23)?, field(0, 59)?, field(0, 59)?);
        let offset = reader
            .option_i64(what)?
            .map(i16::try_from)
            .transpose()
            .map_err(|_| outside)?;
        Ok(Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
            offset,
        })
    }
}

impl Crosses for Day {
    const WHAT: &'static str = "a day a certificate states";

    fn put(&self, writer: &mut Writer) {
        writer.i64(i64::from(self.year)).u8(self.month).u8(self.day);
    }

    fn take(reader: &mut Reader<'_>) -> Result<Self, ProtocolError> {
        let what = Self::WHAT;
        let year = i32::try_from(reader.i64(what)?);
        let (month, day) = (reader.u8(what)?, reader.u8(what)?);
        match year {
            Ok(year) if (1..=12).contains(&month) && (1..=31).contains(&day) => {
                Ok(Self { year, month, day })
            }
            _ => Err(ProtocolError::Unbuildable {
                what,
                why: "it is a day of no calendar",
            }),
        }
    }
}

impl Crosses for Operation {
    const WHAT: &'static str = "an operation";

    fn put(&self, writer: &mut Writer) {
        writer.u8(operation_code(*self));
    }

    fn take(reader: &mut Reader<'_>) -> Result<Self, ProtocolError> {
        operation_of(reader)
    }
}

one_of!(Damage, "how far a file is damaged", {
    0 => None,
    1 => Mended,
    2 => PartsLost,
    3 => EndMissing,
});

one_of!(SignedName, "a signer's name", {
    0 => Certificate(name),
    1 => File(name),
});

one_of!(Allows, "what a signature allows", {
    0 => Nothing,
    1 => FillingIn,
    2 => Comments,
});

one_of!(Since, "what came after a signature", {
    0 => Nothing,
    1 => Signatures,
    2 => WhatIsAllowed,
    3 => Found,
});

one_of!(Word, "whose word a signature is", {
    0 => Signer,
    1 => TimeStamp,
    2 => Rights,
});

one_of!(Finding, "what was found against a signature", {
    0 => Altered,
    1 => NotUnderTheKey,
    2 => AnotherCertificate,
    3 => CutOff,
    4 => NamesNoPart,
    5 => PartLeftOut,
    6 => StopsShort,
    7 => ChangedAgainstTheRule,
    8 => Withdrawn { from, own },
    9 => NotForSigning,
    10 => Unreadable,
    11 => NoCertificate,
    12 => SaysNotWhatWasSigned,
    13 => UnknownKind,
    14 => TakenOut,
    15 => Changed,
    16 => NotCompared,
    17 => Marked,
    18 => FilledIn,
    19 => SelfMade,
    20 => RanOut { on },
    21 => NotInForce,
    22 => OldMethod,
    23 => MethodRanOut,
    24 => PolicyBroken,
    25 => WithdrawalNotAsked,
    26 => WithdrawalUnknown,
    27 => TimeNotProven,
    28 => ChainRefused,
    29 => NobodyVouches,
    30 => NobodyNamed,
    31 => NotAsked,
});

one_of!(Topic, "what a report is about", {
    0 => Damage,
    1 => Permissions,
    2 => PageOrder,
    3 => Asks,
    4 => Files,
    5 => Form,
    6 => Structure,
    7 => Signature { by, word },
    8 => PlacesToSign { count },
    9 => AllSignatures { authority_named },
});

one_of!(LooksSigned, "what makes a place look signed", {
    0 => Words(name),
    1 => PictureInAnEmptyField,
});

one_of!(Marked, "what a signature's mark is of", {
    0 => Signature(place),
    1 => LooksSigned(looks),
});

one_of!(Refusal, "why a file is not imported from", {
    0 => Unopenable { name, error },
    1 => Unidentified { name },
});

impl Crosses for SignedBy {
    const WHAT: &'static str = "a signature";

    fn put(&self, writer: &mut Writer) {
        let Self {
            place,
            name,
            typed,
            certificate,
            at,
            allows,
            since,
            vouched_for,
            findings,
        } = self;
        place.put(writer);
        name.put(writer);
        typed.put(writer);
        writer.option_bytes(certificate.as_deref());
        at.put(writer);
        allows.put(writer);
        since.put(writer);
        vouched_for.put(writer);
        findings.put(writer);
    }

    fn take(reader: &mut Reader<'_>) -> Result<Self, ProtocolError> {
        Ok(Self {
            place: Crosses::take(reader)?,
            name: Crosses::take(reader)?,
            typed: Crosses::take(reader)?,
            certificate: reader.option_bytes("a signer's certificate")?,
            at: Crosses::take(reader)?,
            allows: Crosses::take(reader)?,
            since: Crosses::take(reader)?,
            vouched_for: Crosses::take(reader)?,
            findings: reader.list_of_at_most(Finding::WHAT, MOST_FINDINGS, Finding::take)?,
        })
    }
}

record!(Told, "some of a report", { topic, notes });

record!(IssuersAnswered, "what issuers answered", { from, until });

record!(ShownAsSigned, "whose signature a document is shown as signed by", { name, at, holds });

record!(SignatureMark, "where a signature stands", { what, page, quad });

record!(Marks, "the marks of a document", { mine, in_file });

record!(Facts, "what a document says of itself", {
    damage,
    pages_in_a_guessed_order,
    asks_for_more,
    builds_its_own_pages,
    withheld,
    to_fill_in,
    files_inside,
    signatures,
    places_to_sign,
    shown_as_signed,
    issuers_answered,
});

record!(Standing, "how a document stands", {
    past_count,
    words_count,
    information_count,
    pages_put_in,
    states,
    report_is_made,
    report_waits,
    checks_signatures,
    may_have_something_to_say,
    holds_a_signature,
    was_signed,
    is_comparable,
    went_on_over_a_certification,
    selected_words,
    undrawn,
    marks,
});

impl Crosses for Wanted {
    const WHAT: &'static str = "a certificate whose status is wanted";

    fn put(&self, writer: &mut Writer) {
        let Self {
            position,
            serial_number,
            crls,
            ocsp,
            certificates,
        } = self;
        writer
            .usize(*position)
            .bytes(serial_number)
            .strings(crls)
            .strings(ocsp)
            .strings(certificates);
    }

    fn take(reader: &mut Reader<'_>) -> Result<Self, ProtocolError> {
        Ok(Self {
            position: reader.usize("a wanted certificate's position")?,
            serial_number: reader.owned_bytes("a wanted certificate's serial number")?,
            crls: reader.strings("a distribution point")?,
            ocsp: reader.strings("an OCSP request's location")?,
            certificates: reader.strings("a list signer's certificate's location")?,
        })
    }
}

impl Crosses for About {
    const WHAT: &'static str = "what there is to tell about a document";

    fn put(&self, writer: &mut Writer) {
        let Self {
            facts,
            report,
            signed,
            revocation_wanted,
            own_certificate,
            identifier,
            reference_refusals,
        } = self;
        facts.put(writer);
        report.put(writer);
        signed.put(writer);
        revocation_wanted.put(writer);
        writer.option_bytes(own_certificate.as_deref());
        writer.bool(identifier.is_some());
        for half in identifier.iter().flatten() {
            writer.bytes(half);
        }
        reference_refusals.put(writer);
    }

    fn take(reader: &mut Reader<'_>) -> Result<Self, ProtocolError> {
        Ok(Self {
            facts: Crosses::take(reader)?,
            report: Crosses::take(reader)?,
            signed: Crosses::take(reader)?,
            revocation_wanted: Crosses::take(reader)?,
            own_certificate: reader.option_bytes("the reader's certificate")?,
            identifier: if reader.bool("whether a file has an identifier")? {
                let what = "half of a file's identifier";
                Some([reader.owned_bytes(what)?, reader.owned_bytes(what)?])
            } else {
                None
            },
            reference_refusals: Crosses::take(reader)?,
        })
    }
}
