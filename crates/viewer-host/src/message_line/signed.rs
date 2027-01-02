//! What is said of signatures: the one line for all of them, and the entry of each (ADRs 10900 to
//! 10902, 10915, 11337 and 11338).
//!
//! **One finding is one clause** ([`clause`]), and the line, the entry in *Notices* and what stands
//! under *Details* are made of the same clause, so that a person meets one wording. A clause says what
//! the check found and no more; what usually lies behind it, and what to do, is the longer words'.
//!
//! **The result has three names** ([`result`]), one for each [`Outcome`], and none is the standard's
//! *valid*, which is about a version of the file and is heard as one about the page.

use viewer_core::{
    Allows, Day, Facts, Finding, FindingAbout, Outcome, ShownAsSigned, SignedBy, SignedName, Since,
    Word,
};

use pdf_difference::{CannotSay, Grade, Report};

use super::about::{named, saying};
use super::told::{MONTHS, on_the_day};
use super::{Act, Kind, Reply, Saying, Subject};
use crate::signed_changes::words;

/// The most names a sentence gives before it counts the others (ADR 10901 point 4).
const NAMED: usize = 3;

/// The words of a result, before the reason.
pub(super) const fn result(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Confirmed => "Confirmed",
        Outcome::CannotBeConfirmed => "Cannot be confirmed",
        Outcome::DoNotRely => "Do not rely on this",
    }
}

/// The signature the line speaks of, where there is one: the one with the gravest finding, and of
/// several the first made.
pub(super) fn worst(signed: &[SignedBy]) -> Option<&SignedBy> {
    signed
        .iter()
        .min_by_key(|by| (by.findings.is_empty(), by.gravest()))
}

/// Whose signature it is, as a sentence names them.
pub(super) fn who(by: &SignedBy) -> String {
    by.name
        .as_ref()
        .map_or_else(|| "the signer".to_owned(), named)
}

/// `day` as a person writes it.
fn day(day: Day) -> Option<String> {
    let month = MONTHS.get(usize::from(day.month).checked_sub(1)?)?;
    Some(format!("{} {month} {}", day.day, day.year))
}

/// What `finding` found about the signature of `who`: a clause that begins with a small letter, a name
/// apart, and has no full stop.
pub(super) fn clause(finding: Finding, who: &str) -> String {
    match finding {
        Finding::Altered => format!("what {who} signed was altered or damaged"),
        Finding::NotUnderTheKey => {
            format!("the signature of {who} does not fit the certificate that came with it")
        }
        Finding::AnotherCertificate => {
            format!("the certificate that came with the signature of {who} is not the one it names")
        }
        Finding::CutOff => format!("the file ends before what {who} signed does"),
        Finding::NamesNoPart => {
            format!("the signature of {who} does not say which part of the file it is for")
        }
        Finding::PartLeftOut => format!("the signature of {who} leaves part of the file out"),
        Finding::StopsShort => {
            format!("the signature of {who} stops before the end of what was saved with it")
        }
        Finding::ChangedAgainstTheRule => {
            format!("something was changed that {who} did not allow")
        }
        Finding::Withdrawn { from, own } => {
            let certificate = if own {
                format!("the certificate of {who}")
            } else {
                format!("a certificate that vouches for {who}")
            };
            from.and_then(day).map_or_else(
                || format!("{certificate} was withdrawn"),
                |from| format!("{certificate} was withdrawn on {from}"),
            )
        }
        Finding::NotForSigning => {
            format!("the certificate of {who} was not issued for signing documents")
        }
        Finding::Unreadable => format!("the signature of {who} cannot be read"),
        Finding::NoCertificate => format!("the certificate of {who} is not in the file"),
        Finding::SaysNotWhatWasSigned => {
            format!("the signature of {who} does not say what was signed")
        }
        Finding::UnknownKind => "this program cannot check this kind of signature".to_owned(),
        Finding::TakenOut => format!("a signature of {who} was removed from this document"),
        Finding::Changed => format!("the document was changed after {who} signed it"),
        Finding::NotCompared => format!(
            "something was added after {who} signed this, and what it changes cannot be told"
        ),
        Finding::Marked => {
            format!("a comment or mark was added, changed or removed after {who} signed this")
        }
        Finding::FilledIn => format!("a field was filled in after {who} signed this"),
        Finding::SelfMade => "the signer made the certificate themselves".to_owned(),
        Finding::RanOut { on } => on.and_then(day).map_or_else(
            || format!("the certificate of {who} had run out"),
            |on| format!("the certificate of {who} ran out on {on}"),
        ),
        Finding::NotInForce => {
            format!("the certificate of {who}, or one that vouches for it, is not in force")
        }
        Finding::OldMethod => {
            "the signature is made with a method that is not held to be safe any more".to_owned()
        }
        Finding::MethodRanOut => {
            "nothing proves that it was signed before its method ran out".to_owned()
        }
        Finding::PolicyBroken => "a rule the signature was made under is broken".to_owned(),
        Finding::WithdrawalNotAsked => {
            format!("it was not asked whether the certificate of {who} was withdrawn")
        }
        Finding::WithdrawalUnknown => {
            format!("whether the certificate of {who} was withdrawn could not be found out")
        }
        Finding::TimeNotProven => {
            "the time stamp in the document could not be confirmed".to_owned()
        }
        Finding::ChainRefused => {
            format!("a certificate that should vouch for {who} does not hold")
        }
        Finding::NobodyVouches | Finding::NobodyNamed => {
            format!("nobody you trust vouches for the certificate of {who}")
        }
        Finding::NotAsked => "who signed was not looked into".to_owned(),
    }
}

/// What a finding means for whoever wants to rely on the document, and what they can do.
const fn means(finding: Finding) -> &'static str {
    match finding {
        Finding::Altered => {
            "The file does not hold what was signed any more. Nobody can tell from it what was \
             changed, or where, or whether somebody did it or it was damaged on its way. Ask whoever \
             sent it for the file again."
        }
        Finding::NotUnderTheKey => {
            "The certificate says whose key it is, and the signature was not made with that key, or \
             was damaged. So it says nothing of the person."
        }
        Finding::AnotherCertificate => {
            "A signature can name the certificate it was made with, so that no other can be put in its \
             place. This one names another."
        }
        Finding::CutOff => {
            "The end of the file is probably missing. Ask whoever sent it for the file again."
        }
        Finding::NamesNoPart => "So nobody can tell what it was meant to protect.",
        Finding::PartLeftOut => {
            "What stands in that part could be changed without the signature noticing, and the signer \
             may not have known."
        }
        Finding::StopsShort => {
            "What stands behind that place could be changed without the signature noticing, and the \
             signer may not have known."
        }
        Finding::ChangedAgainstTheRule => {
            "Whoever signed said what may be changed afterwards, and this was not among it. What was \
             signed is still whole inside the file."
        }
        Finding::Withdrawn { .. } => {
            "Whoever issued it takes back its word for it, for example because the key was stolen."
        }
        Finding::NotForSigning => {
            "Whoever issued it named what it is for, and signing documents is not among it."
        }
        Finding::Unreadable => {
            "It, its certificate or the bytes it is for could not be read. Take it as if it were not \
             there."
        }
        Finding::NoCertificate => {
            "Without it nobody can check the signature. Take it as if it were not there."
        }
        Finding::SaysNotWhatWasSigned => {
            "So nothing ties it to this document. Take it as if it were not there."
        }
        Finding::UnknownKind => {
            "That is this program's lack and says nothing against the document. Another program may \
             know it."
        }
        Finding::TakenOut => {
            "Somebody took it out later. What was signed then is still inside the file."
        }
        Finding::Changed => {
            "What was signed is still whole inside the file. The change may be one the signer never saw."
        }
        Finding::NotCompared => {
            "What was signed is still whole inside the file. The addition may be harmless, and it may be \
             a change the signer never saw."
        }
        Finding::Marked => {
            "Beside that, nothing in the document was changed. A comment or mark may lie over what was \
             signed."
        }
        Finding::FilledIn => {
            "Beside fields, nothing in the document was changed. The signer did not say whether \
             that is allowed."
        }
        Finding::SelfMade => {
            "It proves that the same key signed, and not who holds it. Ask the signer in another way, \
             for example by telephone."
        }
        Finding::RanOut { .. } => {
            "A certificate speaks for its holder only until its last day, and nothing proves that the \
             signature is older. A time stamp could have proved it."
        }
        Finding::NotInForce => "A certificate speaks for its holder only between two days.",
        Finding::OldMethod => "Somebody with enough means might be able to forge such a signature.",
        Finding::MethodRanOut => {
            "A method to sign with counts only until a set day, and the day of this one is past. That is \
             no sign that somebody broke it. A time stamp from before that day could have proved it."
        }
        Finding::PolicyBroken => {
            "The signer bound the signature to rules, and one of them was not kept."
        }
        Finding::WithdrawalNotAsked => {
            "A certificate can be taken back before its last day, for example because the key was \
             stolen, and only whoever issued it knows."
        }
        Finding::WithdrawalUnknown => {
            "Whoever issued it knows, and what it said is not in the file or does not answer."
        }
        Finding::TimeNotProven => "So the only date is the signer's own word.",
        Finding::ChainRefused => "So its word for the signer counts for nothing.",
        Finding::NobodyVouches | Finding::NobodyNamed => {
            "The name is what the certificate says of itself. It counts only where an authority you \
             trust vouches for it."
        }
        Finding::NotAsked => "What stands before it comes first.",
    }
}

/// How the signature of `by` stands, in the few words there is room for beside its name.
pub(crate) fn in_short(by: &SignedBy) -> &'static str {
    match (by.outcome(), by.gravest().map(Finding::about)) {
        (Outcome::DoNotRely, _) => result(Outcome::DoNotRely),
        (_, None) if by.allows.is_some() => "Certified",
        (_, None) => "Signed",
        (_, Some(FindingAbout::WhatCameAfter)) => "Changed since",
        (_, Some(FindingAbout::WhoSigned)) => "Signer not confirmed",
        (_, Some(FindingAbout::WhatWasSigned)) => result(Outcome::CannotBeConfirmed),
    }
}

/// `clause` as a sentence of its own.
fn sentence(clause: &str) -> String {
    format!("{}.", sentence_start(clause))
}

/// What is in the file behind what was signed, where that is nothing against it.
fn since(by: &SignedBy) -> Option<String> {
    match by.since {
        Since::Nothing => Some("Unchanged since it was signed.".to_owned()),
        Since::Signatures => {
            Some("Only a signature or a time stamp was added since it was signed.".to_owned())
        }
        Since::WhatIsAllowed => Some(format!("Only what {} allows was changed since.", who(by))),
        Since::Found => None,
    }
}

/// That nobody can say who signed and whom the file names, or what stands against the certificate.
fn unknown(by: &SignedBy, finding: Finding) -> String {
    if !matches!(
        finding,
        Finding::NobodyNamed | Finding::NobodyVouches | Finding::NotAsked
    ) {
        return sentence(&clause(finding, &who(by)));
    }
    let says = match by.name.as_ref() {
        Some(name @ SignedName::Certificate(_)) => {
            format!("; the certificate says {}", named(name))
        }
        Some(name @ SignedName::File(_)) => format!("; the file says {}", named(name)),
        None => String::new(),
    };
    format!("Who signed cannot be confirmed{says}.")
}

/// The one sentence on a signature that stands alone.
fn of_one(by: &SignedBy) -> String {
    let who = who(by);
    let Some(finding) = by.gravest() else {
        let verb = if by.allows.is_some() {
            "Certified"
        } else {
            "Signed"
        };
        let signed = match by.name {
            Some(_) => format!("{verb} by {who}."),
            None => "This is signed.".to_owned(),
        };
        let since = match by.since {
            Since::Nothing | Since::Found => "You see what was signed.".to_owned(),
            Since::Signatures => "Only a signature or a time stamp was added since.".to_owned(),
            Since::WhatIsAllowed => "Only what they allow was changed.".to_owned(),
        };
        return format!("{signed} {since}");
    };
    if finding.outcome() == Outcome::DoNotRely {
        return format!("{}: {}.", result(Outcome::DoNotRely), clause(finding, &who));
    }
    match finding.about() {
        FindingAbout::WhatCameAfter => sentence(&clause(finding, &who)),
        FindingAbout::WhatWasSigned => {
            format!(
                "The signature cannot be confirmed: {}.",
                clause(finding, &who)
            )
        }
        FindingAbout::WhoSigned => [since(by), Some(unknown(by, finding))]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" "),
    }
}

/// The names of `people`, up to [`NAMED`] of them and then a number; `None` where one has no name.
pub(crate) fn people(people: &[&SignedBy]) -> Option<String> {
    let mut names: Vec<String> = Vec::new();
    for by in people {
        let name = by.name.as_ref().map(named)?;
        if !names.contains(&name) {
            names.push(name);
        }
    }
    if names.len() > NAMED {
        let others = names.len().saturating_sub(NAMED.saturating_sub(1));
        names.truncate(NAMED.saturating_sub(1));
        return Some(format!("{} and {others} others", names.join(", ")));
    }
    let (last, before) = names.split_last()?;
    Some(if before.is_empty() {
        last.clone()
    } else {
        format!("{} and {last}", before.join(", "))
    })
}

/// The one sentence, or two, on several signatures (ADR 10901): how many are the trouble and whose, and
/// what stands. Nothing is said of a signature that holds which its own checks did not find.
fn of_several(signed: &[SignedBy], worst: &SignedBy) -> String {
    let count = signed.len();
    let part = |wanted: &dyn Fn(&SignedBy) -> bool| -> Vec<&SignedBy> {
        signed.iter().filter(|by| wanted(by)).collect()
    };
    let bad = part(&|by| by.outcome() == Outcome::DoNotRely);
    let changed_since = signed
        .iter()
        .find(|by| by.fits() && by.findings.contains(&Finding::Changed));
    if !bad.is_empty() {
        let prefix = result(Outcome::DoNotRely);
        if bad.len() == count {
            return format!("{prefix}: none of the {count} signatures holds.");
        }
        let trouble = if let [one] = bad.as_slice() {
            let why = one
                .gravest()
                .map_or_else(String::new, |finding| clause(finding, &who(one)));
            format!("{prefix}: {why}.")
        } else {
            let whose =
                people(&bad).map_or_else(String::new, |names| format!(", those of {names}"));
            format!(
                "{prefix}: {} of {count} signatures do not hold{whose}.",
                bad.len()
            )
        };
        if let Some(by) = changed_since {
            return format!(
                "{trouble} {}",
                sentence(&clause(Finding::Changed, &who(by)))
            );
        }
        // Whole is said of the bytes, and only where every check of them was made.
        let whole = part(&|by| by.outcome() != Outcome::DoNotRely && by.fits());
        return match people(&whole) {
            Some(names) => format!("{trouble} What {names} signed is whole."),
            None => trouble,
        };
    }
    let Some(gravest) = worst.gravest() else {
        return all_good(signed);
    };
    match gravest.about() {
        FindingAbout::WhatWasSigned => {
            let open = part(&|by| !by.fits());
            let which = match (open.len(), people(&open)) {
                (1, _) | (_, None) => format!(": {}", clause(gravest, &who(worst))),
                (_, Some(names)) => format!(", those of {names}"),
            };
            format!(
                "{} of {count} signatures cannot be confirmed{which}.",
                open.len()
            )
        }
        FindingAbout::WhatCameAfter => after_some(signed, worst, gravest),
        FindingAbout::WhoSigned => {
            let known = part(&|by| by.outcome() == Outcome::Confirmed);
            let unknown = part(&|by| by.outcome() != Outcome::Confirmed);
            let says = people(&unknown);
            match (people(&known), says) {
                (Some(known_names), Some(names)) => format!(
                    "{known_names} {} confirmed. Who signed as {names} cannot be confirmed.",
                    if known.len() == 1 { "is" } else { "are" }
                ),
                (_, Some(names)) => format!(
                    "The {count} signatures fit the file. Who signed cannot be confirmed; the file \
                     says {names}."
                ),
                (_, None) => format!(
                    "The {count} signatures fit the file. Who made {} of them cannot be confirmed.",
                    unknown.len()
                ),
            }
        }
    }
}

/// Several signatures that hold, behind one or more of which something came.
fn after_some(signed: &[SignedBy], worst: &SignedBy, gravest: Finding) -> String {
    let trouble = clause(gravest, &who(worst));
    // The last one's version is the one that is shown, where nothing came after it.
    let last = signed
        .iter()
        .rfind(|by| !by.findings.contains(&Finding::TakenOut));
    let shown = last.filter(|by| by.fits() && by.since == Since::Nothing);
    let shown = shown
        .filter(|last| *last != worst)
        .and_then(|last| people(&[last]))
        .map(|name| format!("You see what {name} signed."));
    let trouble = sentence(&trouble);
    match shown {
        Some(shown) if gravest == Finding::TakenOut => format!("{trouble} {shown}"),
        Some(shown) => format!("{shown} {trouble}"),
        None if gravest == Finding::Changed
            && last.is_some_and(|last| last.findings.contains(&Finding::Changed)) =>
        {
            format!(
                "The document was changed after the last of {} signatures.",
                signed.len()
            )
        }
        None => trouble,
    }
}

/// Several signatures against which nothing was found.
fn all_good(signed: &[SignedBy]) -> String {
    let everybody: Vec<&SignedBy> = signed.iter().collect();
    let allowed = signed.iter().find(|by| by.since == Since::WhatIsAllowed);
    let certified = signed.first().filter(|first| first.allows.is_some());
    let by = match (certified, people(&everybody)) {
        (Some(first), Some(_)) => {
            let others: Vec<&SignedBy> = signed.iter().skip(1).collect();
            let others = people(&others).unwrap_or_default();
            format!("Certified by {}, then signed by {others}.", who(first))
        }
        (_, Some(names)) => format!("Signed by {names}."),
        (_, None) => format!("Signed {} times.", signed.len()),
    };
    let since = allowed.map_or_else(
        || "Only signatures and time stamps were added after the first.".to_owned(),
        |allowed| format!("Only what {} allows was changed.", who(allowed)),
    );
    format!("{by} {since}")
}

/// That there are places nobody has signed at.
pub(crate) fn places(count: usize) -> Option<String> {
    match count {
        0 => None,
        1 => Some("A place for a signature is still empty.".to_owned()),
        count => Some(format!("{count} places for a signature are still empty.")),
    }
}

/// What opens the document as `by` signed it, under a button that says `label`; nothing where the
/// signature does not fit, since nobody can say then what was signed.
pub(super) fn show(label: &'static str, by: &SignedBy) -> Option<Act> {
    by.fits()
        .then(|| Act::reply(label, Reply::ShowSigned(by.place)))
}

/// The line on the signatures of a document (ADRs 10900 and 10901): one sentence for all, and which one
/// is the trouble.
pub(crate) fn line(facts: &Facts) -> Option<Saying> {
    if let Some(shown) = &facts.shown_as_signed {
        return Some(as_signed(shown));
    }
    let signed = facts.signatures.as_deref()?;
    let worst = worst(signed)?;
    let outcome = worst.outcome();
    let mut sentence = if signed.len() == 1 {
        of_one(worst)
    } else {
        of_several(signed, worst)
    };
    let mut longer: Vec<String> = Vec::new();
    match worst.gravest() {
        None => longer.push(
            "It was checked against the authorities you trust, and what is behind it in the file was \
             looked at."
                .to_owned(),
        ),
        Some(finding) => {
            if signed.len() > 1 {
                longer.push(self::sentence(&clause(finding, &who(worst))));
            }
            longer.push(means(finding).to_owned());
        }
    }
    if let Some(places) = places(facts.places_to_sign) {
        if outcome == Outcome::Confirmed {
            sentence.push(' ');
            sentence.push_str(&places);
        } else {
            longer.push(places);
        }
    }
    if let Some((word, how_it_was)) = super::issuers::word_of(facts) {
        if outcome == Outcome::Confirmed {
            sentence.push(' ');
            sentence.push_str(&word);
        }
        longer.push(how_it_was);
    }
    if signed.len() > 1 {
        longer.push(format!(
            "This document has {} signatures, and each has its own entry here.",
            signed.len()
        ));
    }
    let came_after = |by: &SignedBy| by.since == Since::Found;
    let baseline = match worst.gravest() {
        Some(Finding::TakenOut) => show("Show It", worst),
        Some(finding) if finding.about() == FindingAbout::WhatCameAfter => {
            show("Show What Was Signed", worst)
        }
        // One that holds, beside those that do not.
        Some(finding) if finding.outcome() == Outcome::DoNotRely => signed
            .iter()
            .find(|by| by.outcome() != Outcome::DoNotRely && by.fits())
            .or_else(|| Some(worst).filter(|by| came_after(by)))
            .and_then(|by| show("Show What Was Signed", by)),
        _ => None,
    };
    let details = Some(Act::notices(if outcome == Outcome::CannotBeConfirmed {
        "Why?"
    } else {
        "Details"
    }));
    let ask = worst
        .gravest()
        .filter(|finding| super::issuers::settles(*finding))
        .and_then(|_| super::issuers::ask_now());
    let acts = match baseline.or(ask) {
        Some(first) => [Some(first), details],
        None => [details, None],
    };
    let kind = if outcome == Outcome::Confirmed {
        Kind::CanBeDone
    } else {
        Kind::MayBeWrong
    };
    Some(saying(
        Subject::Signatures,
        kind,
        sentence,
        longer.join(" "),
        acts,
    ))
}

/// The signatures that fit the file and are still in it.
fn standing(signed: &[SignedBy]) -> Vec<&SignedBy> {
    signed
        .iter()
        .filter(|by| by.fits() && !by.findings.contains(&Finding::TakenOut))
        .collect()
}

/// Who certified the document, and what they allow.
fn certifying<'a>(whole: &[&'a SignedBy]) -> Option<(&'a SignedBy, Allows)> {
    whole
        .iter()
        .copied()
        .find_map(|by| by.allows.map(|allows| (by, allows)))
}

/// The question before a change that whoever certified the document does not allow (ADR 11520). It names
/// them where their signature has been checked and fits; until then nobody is named.
pub(crate) fn before_a_certification_breaks(facts: Option<&Facts>) -> crate::Question {
    let signed = facts.and_then(|facts| facts.signatures.as_deref());
    let certified = signed.and_then(|signed| certifying(&standing(signed)));
    let who = certified.map_or_else(
        || "Whoever certified this document".to_owned(),
        |(by, _)| sentence_start(&who(by)),
    );
    let allows = match certified.map(|(_, allows)| allows) {
        Some(Allows::Nothing) => "allows no change to it",
        Some(Allows::FillingIn) => "allows only filling in and signing",
        Some(Allows::Comments) => "allows only filling in, signing and comments",
        None => "does not allow this change",
    };
    let answers = crate::Subject::Certified.answers();
    let instead = answers.instead.unwrap_or_default(); // not a repair: the question has its third answer.
    crate::Question {
        reasons: format!("{who} {allows}. If you go on, their certification breaks."),
        choice: format!(
            "\"{}\" makes your change, and you are not asked again in this document. \"{instead}\" asks \
             where a new file goes that has none, and leaves this document and its signatures as they \
             are. Whether you are asked at all is among the settings, under what documents forbid.",
            answers.yes
        ),
    }
}

/// Said under *Details* where the pages were compared and no warning came of it.
const COMPARED: &str = "Every page that something in the file could have changed was drawn as it was signed \
                        and as it is, and the two were compared.";

/// [`line()`] with what the comparison of the document with its signed versions found (ADR 11464).
///
/// Whether a signature holds comes first: where it does not, or where nobody can tell what it is for, no
/// comparison has a side one could trust, and the line stays as it was. Everywhere else the sentence is
/// what a person sees of the change, and that a signer is not confirmed is said behind it.
pub(crate) fn line_compared(facts: &Facts, report: &Report) -> Option<Saying> {
    let line = line(facts)?;
    let Some(signed) = facts
        .signatures
        .as_deref()
        .filter(|_| facts.shown_as_signed.is_none())
    else {
        return Some(line);
    };
    let Some((grade, found)) = words::line(report, signed) else {
        return Some(line);
    };
    let worst = worst(signed)?;
    let is_open = worst.gravest().is_some_and(|finding| {
        finding.outcome() == Outcome::DoNotRely || finding.about() == FindingAbout::WhatWasSigned
    });
    if is_open || report.cannot_say() == CannotSay::TheDocument {
        return Some(Saying {
            longer: format!("{} {found}", line.longer),
            ..line
        });
    }
    let unknown: Vec<&SignedBy> = signed
        .iter()
        .filter(|by| {
            by.findings
                .iter()
                .any(|finding| finding.about() == FindingAbout::WhoSigned)
        })
        .collect();
    let mut sentence = found;
    if let [only] = signed
        && let Some(finding) = only
            .gravest()
            .filter(|finding| finding.about() == FindingAbout::WhoSigned)
    {
        sentence.push(' ');
        sentence.push_str(&self::unknown(only, finding));
    } else if unknown.len() == signed.len() {
        sentence.push_str(" Who signed cannot be confirmed.");
    } else if let Some(names) = people(&unknown) {
        sentence.push_str(" Who signed as ");
        sentence.push_str(&names);
        sentence.push_str(" cannot be confirmed.");
    }
    let word = super::issuers::word_of(facts);
    if worst.outcome() == Outcome::Confirmed {
        let more = places(facts.places_to_sign).into_iter();
        for more in more.chain(word.as_ref().map(|(word, _)| word.clone())) {
            sentence.push(' ');
            sentence.push_str(&more);
        }
    }
    if grade != Grade::Loud {
        return Some(Saying {
            kind: if unknown.is_empty() {
                Kind::CanBeDone
            } else {
                Kind::MayBeWrong
            },
            sentence,
            longer: match word {
                _ if !unknown.is_empty() => format!("{COMPARED} {}", line.longer),
                Some((_, how_it_was)) => format!("{COMPARED} {how_it_was}"),
                None => COMPARED.to_owned(),
            },
            ..line
        });
    }
    let has_the_version = line
        .acts
        .iter()
        .flatten()
        .any(|act| matches!(act.does, super::ActDoes::Reply(Reply::ShowSigned(_))));
    let acts = if has_the_version {
        line.acts
    } else {
        let another = report
            .changes()
            .into_iter()
            .filter(|change| change.grade == Grade::Loud)
            .flat_map(|change| change.differs_from)
            .filter_map(|place| signed.iter().find(|by| by.place == place && by.fits()))
            .max_by_key(|by| by.place);
        [
            another.and_then(|by| show("Show What Was Signed", by)),
            Some(Act::notices("Details")),
            None,
            None,
            None,
        ]
    };
    Some(Saying {
        kind: Kind::MayBeWrong,
        sentence,
        acts,
        ..line
    })
}

/// What the first change to a signed document does to its signatures, said once (ADR 10926): nothing to
/// what was signed, which §7.5.6 leaves in the file, and that everybody sees it. `None` where no signature
/// fits the file, since there is none to spoil.
///
/// Under a certifying signature it says instead what that allows. **What the change was is not
/// judged here**: the sentence is true of every change, and the check after saving judges the one made.
pub(super) fn before_it_is_changed(facts: &Facts) -> Option<Saying> {
    let signed = facts.signatures.as_deref()?;
    let whole = standing(signed);
    let certified = certifying(&whole);
    let stays = "What was signed stays in the file as it was, and your change is added behind it when you \
                 save. Whoever checks the signatures sees that something was changed after them.";
    if let Some((by, allows)) = certified {
        let who = who(by);
        let sentence = match allows {
            Allows::Nothing => format!(
                "{} allows no change to this document. If you save yours, their signature does not hold \
                 any more.",
                sentence_start(&who)
            ),
            Allows::FillingIn => format!(
                "{} allows only filling in and signing. If you save another change, their signature does \
                 not hold any more.",
                sentence_start(&who)
            ),
            Allows::Comments => format!(
                "{} allows only filling in, signing and comments. If you save another change, their \
                 signature does not hold any more.",
                sentence_start(&who)
            ),
        };
        return Some(saying(
            Subject::SignedAndChanged,
            Kind::MayBeWrong,
            sentence,
            format!("{stays} Undo takes your change back."),
            [Some(Act::notices("Details")), None],
        ));
    }
    let sentence = match (people(&whole), whole.len()) {
        (_, 0) => return None,
        (None, _) => {
            "You changed a signed document. What was signed stays whole, and others will see that \
                      something was changed after it."
                .to_owned()
        }
        (Some(names), _) => format!(
            "You changed a document {names} signed. What they signed stays whole, and others will see that \
             something was changed after it."
        ),
    };
    Some(saying(
        Subject::SignedAndChanged,
        Kind::Done,
        sentence,
        stays,
        [Some(Act::notices("Details")), None],
    ))
}

/// `words` with a great first letter, as a sentence begins.
fn sentence_start(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        format!("{}{}", first.to_uppercase(), letters.as_str())
    })
}

/// The line of a tab that shows a document as somebody signed it (ADR 10906).
fn as_signed(shown: &ShownAsSigned) -> Saying {
    let who = shown
        .name
        .as_ref()
        .map_or_else(|| "the signer".to_owned(), named);
    if shown.holds {
        let on = shown.at.and_then(on_the_day);
        let on = on.map_or_else(String::new, |on| format!(", dated {on}"));
        let mut shown = saying(
            Subject::Signatures,
            Kind::CanBeDone,
            format!("This is what {who} signed{on}. It can be read and not changed."),
            "What was added to the file later is not shown here. The document as it is now stands in the \
             tab it was opened in. The name and the date are what the signature says.",
            [
                Act::command("Print…", "Print…"),
                Act::command("Save This Version…", "Save a Copy…"),
            ],
        );
        shown.acts[2] = Some(Act::notices("Details"));
        return shown;
    }
    saying(
        Subject::Signatures,
        Kind::MayBeWrong,
        format!(
            "This is the part of the file the signature of {who} is for. The two do not fit, so it may \
             not be what was signed."
        ),
        "It can be read and not changed. What was added to the file later is not shown here.",
        [Some(Act::notices("Details")), None],
    )
}

/// The words of the entry of one signature: the result and its reason, what it means, and whose word it
/// is; and the sentences of everything else that was found, for *Details*.
pub(crate) fn entry(by: &SignedBy, word: Word) -> (Kind, String, Vec<String>) {
    let outcome = by.outcome();
    let who = who(by);
    let kind = if outcome == Outcome::Confirmed {
        Kind::CanBeDone
    } else {
        Kind::MayBeWrong
    };
    let mut words: Vec<String> = Vec::new();
    // Whose key made a time stamp or granted a right is no question about a person.
    let of_a_person = word == Word::Signer;
    let mut findings = by
        .findings
        .iter()
        .copied()
        .filter(|finding| of_a_person || finding.about() != FindingAbout::WhoSigned);
    match findings.next() {
        Some(finding) => {
            words.push(format!(
                "{}: {}.",
                result(finding.outcome()),
                clause(finding, &who)
            ));
            words.push(means(finding).to_owned());
            if finding.about() == FindingAbout::WhoSigned {
                words.extend(since(by));
            }
        }
        None if of_a_person => {
            words.push(format!("{}.", result(Outcome::Confirmed)));
            words.push(
                "It fits the file, and an authority you trust vouches for the signer.".to_owned(),
            );
            words.extend(since(by));
        }
        None => {
            words.push("It fits the file.".to_owned());
            words.extend(since(by));
        }
    }
    let whose = match (word, by.vouched_for, &by.name) {
        (Word::TimeStamp, ..) => {
            "It is an authority's word about when the document existed, and nobody's signature under what \
             it says."
        }
        (Word::Rights, ..) => {
            "It lets certain programs do more with the file, and is nobody's signature under what it says."
        }
        (Word::Signer, true, _) => "",
        (Word::Signer, false, Some(SignedName::Certificate(_))) => {
            "The name is the one in the certificate that came with the file. Whether it is that person's \
             is not confirmed."
        }
        (Word::Signer, false, Some(SignedName::File(_))) => {
            "The name was typed into the file, and nothing here bears it out."
        }
        (Word::Signer, false, None) => "Who signed is not confirmed.",
    };
    // Where nobody vouches, what that means says it already.
    let said = matches!(
        by.gravest(),
        Some(Finding::NobodyVouches | Finding::NobodyNamed)
    );
    let left_out = whose.is_empty() || (of_a_person && said);
    if !left_out {
        words.push(whose.to_owned());
    }
    // *Not asked* is no more than that something graver stands first.
    let more = findings
        .filter(|finding| *finding != Finding::NotAsked)
        .map(|finding| format!("{}: {}.", result(finding.outcome()), clause(finding, &who)))
        .collect();
    (kind, words.join(" "), more)
}
