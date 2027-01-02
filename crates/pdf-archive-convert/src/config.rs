//! A remedy configuration: a refusal answered in advance, read by the caller and handed in as data.
//!
//! # What this is, and the seam it keeps
//!
//! `doc/rfc/0007` is the design. Its sentence is the whole of the motivation — *a refusal would
//! mean that a human has to intervene* — and the reframe is that a refusal is a question the
//! converter asks, so the answer can be given in advance in a file. This module is the file's
//! reader and nothing more: it turns TOML ([`super::toml`]) into a [`Configuration`], a data value
//! the caller builds and hands to [`ArchivePlan`]. **Nothing here opens a path, reads a clock or
//! spawns a process** — RFC 0002 section 5's rule that `apply` is a pure function of its inputs is
//! why the configuration is *read by the caller*, exactly as `Policy` and `Budget` are.
//!
//! [`ArchivePlan`]: super::ArchivePlan
//!
//! # What it does today, and what it is shaped for
//!
//! The owner's answers `A54`–`A60` (2026-09-12) draw the line this file builds to. Four remedies
//! reach a real conversion:
//!
//! - **`discard`**, where the site is one of the seven `doc/pdf-a-conversion-limits.md` section 3
//!   losses — it becomes the [`Authorisations`] entry a caller would otherwise type on the command
//!   line, so a configuration authorising `image-smoothing` and `--authorise image-smoothing`
//!   convert the same document identically.
//!   **A `discard` at the part 4 `DeviceCMYK` row is the loss `press-assumed`**: the CMYK profile
//!   this program ships is written as the file's `/DefaultCMYK` where the operator named no
//!   press (`doc/adr/2518`). No shipped profile takes it: it favours the press, and what an
//!   archive shows is what the screen shows (`doc/profiles/README.md`, `doc/adr/9846`).
//!   **`[profile] press = "<file.icc>"` names the operator's own CMYK press once**, a path the
//!   caller resolves against the configuration file's directory and reads. Naming it takes
//!   `press-assumed`: the press stands in for the inks this renderer draws through, and there is
//!   no other reason to name one. A file that names a press and stops at that row is refused,
//!   because the key would do nothing (`doc/questions/A784`, `doc/adr/2704`, `doc/adr/9846`).
//! - **`derive`** at [`DERIVABLE`]'s two sites: an embedded file the target refuses becomes what a
//!   program the configuration declares made from it. `A55` is the permission and its four terms;
//!   [`super::remedies`] carries them out and `A54`'s request-and-executor shape is why nothing
//!   here starts a process.
//! - **`supply`** at [`SUPPLIABLE`]'s sites: the operator states a fact the document does not —
//!   the media type of their own attachments, which nothing in a file specification states and
//!   which this converter may not infer from an extension, or which of the file's own disagreeing
//!   statements its producer meant.
//! - **`preserve`**, in either of the two mechanisms `doc/rfc/0007` section 4.6.1 separates and
//!   the owner's answer of 2026-09-11 is the reason for: `placement = "append"` lays the content
//!   out on pages appended to the document, which every target admits and which `doc/adr/1014`'s
//!   amendment to `CLAUDE.md` permits; `placement = "attach"` keeps it an attachment, unchanged at
//!   a target that holds the original and derived into a conforming one where the target will not
//!   — the same [`Derivation`] a `derive` row builds, wired to this word rather than written
//!   twice. Neither is a fallback for the other, so a `preserve` stating no mechanism is an error.
//! - **`preserve` at ISO 19005-2 section 6.6.2's two metadata sites**, which state their
//!   mechanism in keys of their own rather than in `placement` because what they keep is not
//!   what a removal took out. [`PRESERVABLE_PACKETS`] takes `fresh-packet` and `original`: a
//!   conforming packet is composed in place of one this tree cannot read, and the producer's own
//!   goes onto an appended page. [`DESCRIBABLE`]'s one takes `undeterminable`: the extension
//!   schema is described from what the packet states, which keeps every property where it is,
//!   and the key says what happens to a property whose value type the packet does not show
//!   (`doc/adr/1245`).
//! - **`discard` at ISO 19005's two interactive form sites**, which take a key of their own
//!   beside the word because what is being chosen is what goes *with* the removal:
//!   `construct` says whether the appearances a removed `/NeedAppearances` was asking for are
//!   built first — `true` where the row states none, because §12.7.3's Table 224 makes clearing
//!   the flag a claim that streams have been provided — and `dynamic` says whether a form whose
//!   own document states `/NeedsRendering` true still loses its `/XFA`, defaulting to `stop`
//!   (`doc/adr/1257`). [`Configuration::form_answers`] is what reads them.
//! - **A departure** (section 4.7), the first of which accepts XML and only XML attachments when
//!   the target is `PDF/A-2` — `A60`'s case, `ZUGFeRD` and `Factur-X`'s, and the only route an operator
//!   has now that part 3 is not a target.
//!
//! Every remedy at a site whose rewrite is unbuilt — `preserve` by page anywhere but
//! [`PRESERVABLE_BY_PAGE`], and `derive`, `supply` or `discard` outside their own lists — is
//! **recognised, validated and enumerated but not applied**: naming one leaves that site's
//! requirement refused with the sentence it already carries, so the configuration promises nothing
//! it cannot keep (`CLAUDE.md` principle 1, and the round's own rule — *a promise nothing will
//! keep is worse than a refusal with a sentence*). The format is built so each slots in without a
//! reader change.
//!
//! Installing a configuration therefore changes no pipeline unless it authorises a built loss or
//! names a departure — which is `doc/adr/0954`'s requirement that `stop` stay every site's default.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::Duration;

use pdf_archive::{Target, table};
use pdf_syntax::Document;

use pdf_transform::tool::{Bounds, PLACEHOLDERS, Tool};

use super::base::{Inherited, ReadFrom};
use super::decision::{self, Answer, Loss, Losses, REMEDIES};
use super::drawn_twice::TransferEvidence;
use super::site_answers::{PICTURE, SiteAnswers};
use super::toml::{self, Value};

mod steps;

pub(crate) use steps::{
    PICTURE_PAGE, STATED_FONTS, STATED_GRAPHICS, STATED_RUNS, STATED_TYPE3_WIDTHS,
    statement_hands_on,
};
pub use steps::{Skipped, Statement};

/// `doc/rfc/0007` section 2's remedy vocabulary, closed and small so a configuration is legible.
///
/// The order is what happens to the document's content, which is the sort the RFC's section 2
/// argues is load-bearing: nothing, a loss, a move, a new representation — and section 0.2 of
/// `doc/pdf-a-mitigations.md` adds the fifth, where the operator rather than the document is the
/// source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The conversion refuses, as today. Every site's default.
    Stop,
    /// The information is lost, with the operator's authorisation — section 3's authorised loss.
    Discard,
    /// The information survives, somewhere the target admits.
    Preserve,
    /// A new representation is made from content the document already has.
    Derive,
    /// The operator states a fact the document does not — section 0.2's fifth kind.
    Supply,
}

impl Kind {
    /// The word a configuration names this kind by.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Stop => "stop",
            Self::Discard => "discard",
            Self::Preserve => "preserve",
            Self::Derive => "derive",
            Self::Supply => "supply",
        }
    }

    /// The kind a configuration's word names.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        [
            Self::Stop,
            Self::Discard,
            Self::Preserve,
            Self::Derive,
            Self::Supply,
        ]
        .into_iter()
        .find(|kind| kind.word() == word)
    }

    /// Whether a remedy of this kind reaches a real conversion at the sites that admit it.
    ///
    /// `stop` is a no-op, `discard` is an authorised loss, `derive` runs a declared tool over one
    /// of `DERIVABLE`'s two sites, `supply` writes the operator's own fact at `SUPPLIABLE`'s
    /// sites, and `preserve` moves content the target will not admit — onto pages appended to the
    /// document (`PRESERVABLE_BY_PAGE`, under `doc/adr/1014`'s amendment) or into an attachment
    /// the target does admit (`DERIVABLE`, through the same derivation `derive` uses).
    ///
    /// *Which sites* admit each is the question [`Configuration::unbuilt`] answers; this is only
    /// the kind.
    #[must_use]
    pub const fn is_built(self) -> bool {
        !matches!(self, Self::Stop)
    }
}

/// One thing a configuration got wrong, named so a person can fix it.
///
/// **An error naming both**, which is `doc/rfc/0007` section 4.6's rule and `doc/adr/0954`'s: a
/// configuration that silently did less than it said is the failure mode the whole feature exists
/// to remove, so an unknown site, an unknown remedy, or a remedy a target cannot admit is stated
/// rather than ignored.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConfigError {
    /// The file is not the subset of TOML a configuration is written in.
    #[error("the configuration is not readable: {0}")]
    Toml(String),
    /// `[profile] press` names a press the configuration never lets a conversion use, because it
    /// answers the row whose loss is `press-assumed` with `stop` (`doc/adr/9846`).
    #[error(
        "line {line}: [profile] press names the operator's CMYK press, and this configuration \
         stops at {row}, so no conversion would use it; remove that row, or the press",
        row = PRESS_ROW
    )]
    PressNeverAssumed {
        /// The 1-based line of the `[profile]` table.
        line: usize,
    },
    /// A `[site."…"]` names something no requirement of ISO 19005 is called.
    #[error(
        "line {line}: the site {site:?} is no requirement this converter knows; \
         `--remedy-sites --to <target>` lists every one"
    )]
    UnknownSite {
        /// The 1-based line.
        line: usize,
        /// The site the configuration named.
        site: String,
    },
    /// A `remedy` names a word outside the closed vocabulary.
    #[error(
        "line {line}: the site {site:?} states the remedy {remedy:?}, which is none of \
         stop, discard, append-statement, preserve, derive or supply"
    )]
    UnknownRemedy {
        /// The 1-based line.
        line: usize,
        /// The site.
        site: String,
        /// The word it named.
        remedy: String,
    },
    /// A key held the wrong kind of value.
    #[error("line {line}: {key} in {site:?} wants {wanted}, and this is {found}")]
    WrongValue {
        /// The 1-based line.
        line: usize,
        /// The table the key is in.
        site: String,
        /// The key.
        key: String,
        /// What the key wanted.
        wanted: &'static str,
        /// What was there.
        found: &'static str,
    },
    /// `on-failure` was a list: an ordered answer is written as `try`.
    #[error(
        "line {line}: on-failure in {site:?} takes one remedy and not a chain, so it is a \
         string, not a list; an ordered answer is written try = [...] (doc/rfc/0014 section 3, \
         the owner's answer A706)"
    )]
    FallbackChain {
        /// The 1-based line.
        line: usize,
        /// The site.
        site: String,
    },
    /// A site states `try` beside `remedy` or `on-failure`.
    #[error(
        "line {line}: {site:?} states both try and {other}; remedy with on-failure is the \
         two-step list try = [remedy, on-failure], so a site states one form or the other \
         (doc/rfc/0014 section 3)"
    )]
    TryBesideRemedy {
        /// The 1-based line.
        line: usize,
        /// The site.
        site: String,
        /// The other key it states.
        other: &'static str,
    },
    /// A step of `try` is no word of the closed grammar.
    #[error(
        "line {line}: the site {site:?} lists the step {step:?}, which is none of stop, \
         discard, append-statement, preserve, preserve:attach, preserve:append, derive, \
         derive:<tool>:attach, derive:<tool>:append, supply or depart:<name>"
    )]
    UnknownStep {
        /// The 1-based line.
        line: usize,
        /// The site.
        site: String,
        /// The word it listed.
        step: String,
    },
    /// No step of a site's `try` is one the target admits, so the answer could never act.
    #[error(
        "line {line}: no step of try in {site:?} is one the target {target} admits, so the \
         answer could never act — {skipped}"
    )]
    NoStepAdmitted {
        /// The 1-based line.
        line: usize,
        /// The site.
        site: String,
        /// The target the file was read for.
        target: String,
        /// Each step and why it was passed over.
        skipped: String,
    },
    /// A step of `try` follows one that never hands an object on, so it is never taken.
    #[error(
        "line {line}: the step {step:?} in {site:?} follows {after:?}, which never hands an \
         object on to a later step, so it would never be taken"
    )]
    StepNeverReached {
        /// The 1-based line.
        line: usize,
        /// The site.
        site: String,
        /// The step that is never reached.
        step: String,
        /// The step before it that always holds or always refuses.
        after: String,
    },
    /// A target qualifier names something that is not a target.
    #[error(
        "line {line}: {qualifier:?} in {site:?} is no target; the targets are 2b, 2u, 2a, 4, 4f, 4e"
    )]
    UnknownTargetQualifier {
        /// The 1-based line.
        line: usize,
        /// The site.
        site: String,
        /// The qualifier.
        qualifier: String,
    },
    /// A shape qualifier names something that is not one of the requirement's shapes.
    #[error(
        "line {line}: {qualifier:?} is no shape of {site:?} — {shapes}. A shape narrows a \
         requirement that fails for two different reasons (doc/rfc/0007 section 5b.2)"
    )]
    UnknownShapeQualifier {
        /// The 1-based line.
        line: usize,
        /// The site.
        site: String,
        /// The qualifier.
        qualifier: String,
        /// The shapes the requirement does split into, for an error a person can act on.
        shapes: String,
    },
    /// A `[depart."…"]` names a requirement this round's departure cannot carry.
    #[error(
        "line {line}: a departure from {requirement:?} is not built — the only departure this \
         version carries is from embedded-files/embedded-file-is-itself-pdfa (and its plain-profile \
         sibling), which is A60's XML-attachment case"
    )]
    UnsupportedDeparture {
        /// The 1-based line.
        line: usize,
        /// The requirement named.
        requirement: String,
    },
    /// A departure states no `reason`, which section 4.7.2 requires.
    #[error(
        "line {line}: the departure from {requirement:?} states no reason, and one is required — \
         a departure nobody wrote a reason for is one nobody will be able to explain in two years"
    )]
    DepartureWithoutReason {
        /// The 1-based line.
        line: usize,
        /// The requirement.
        requirement: String,
    },
    /// A `derive` site names no `tool`, which `A55` makes a condition rather than a convenience.
    ///
    /// **The guardrail, as an error.** The owner's answer requires a `derive` remedy to be
    /// unreachable "without the configuration naming the site *and* the tool": a site alone is
    /// half of an instruction, and a converter that read it as *derive somehow* would be deriving
    /// content by accident, which is the one thing `A55` rules out.
    #[error(
        "line {line}: the site {site:?} answers with `derive` and names no tool. Deriving content \
         makes something that was not in the document before, so the owner's answer A55 requires \
         the configuration to name the site *and* the tool: add `tool = \"<name>\"` and a \
         [tool.<name>] block declaring the program"
    )]
    DeriveWithoutTool {
        /// The 1-based line.
        line: usize,
        /// The site.
        site: String,
    },
    /// A site references a tool no `[tool.…]` block declares.
    #[error(
        "line {line}: the site {site:?} names the tool {tool:?}, and this configuration declares \
         no [tool.{tool}] block. Every external program a configuration can run is declared in \
         one place so a reviewer can read them all at once — doc/rfc/0007 section 3"
    )]
    UndeclaredTool {
        /// The 1-based line.
        line: usize,
        /// The site.
        site: String,
        /// The name it referenced.
        tool: String,
    },
    /// A `[tool.…]` block omits a key it cannot have a default for.
    #[error("line {line}: the tool {tool:?} states no {key}. {why}")]
    ToolWithout {
        /// The 1-based line.
        line: usize,
        /// The tool's name.
        tool: String,
        /// The missing key.
        key: &'static str,
        /// Why it has no default.
        why: &'static str,
    },
    /// A `[tool.…]` key holds a value this reader cannot make sense of.
    #[error("line {line}: the tool {tool:?} states {key} as {value:?}, which is not {wanted}")]
    ToolValue {
        /// The 1-based line.
        line: usize,
        /// The tool's name.
        tool: String,
        /// The key.
        key: &'static str,
        /// What was written.
        value: String,
        /// What the key wants.
        wanted: &'static str,
    },
    /// An argument holds a placeholder outside section 4.1's vocabulary.
    #[error(
        "line {line}: the tool {tool:?} writes {placeholder} in its args, which is no placeholder \
         this converter substitutes. The vocabulary is {{in}}, {{out}}, {{site}} and {{target}}; \
         {{media-type}} is deliberately not among them, because the only media type available at \
         a site that runs a tool is the document's own, and doc/rfc/0007 section 4.1 keeps \
         document-derived strings out of args"
    )]
    UnknownPlaceholder {
        /// The 1-based line.
        line: usize,
        /// The tool's name.
        tool: String,
        /// What was written.
        placeholder: String,
    },
    /// A site's remedy is one this version carries out, and one of its keys asks for a shape of it
    /// that is not built.
    ///
    /// **A refusal with a sentence rather than a promise nothing keeps.** A configuration key this
    /// converter read and then ignored would be the worse failure of the two, and it is the one the
    /// whole feature exists to remove.
    #[error("line {line}: the site {site:?} asks for {asked}, and {why}")]
    NotBuiltThatWay {
        /// The 1-based line.
        line: usize,
        /// The site.
        site: String,
        /// What the configuration asked for.
        asked: String,
        /// What is built instead.
        why: &'static str,
    },
    /// `[profile] base` names no profile this program ships.
    #[error("line {line}: base = {base:?} names no profile this program ships; they are {offered}")]
    UnknownBase {
        /// The 1-based line of the `[profile]` header.
        line: usize,
        /// The name the file gave.
        base: String,
        /// The shipped profiles' names.
        offered: String,
    },
    /// `[profile] base` names a profile that states a base of its own.
    #[error(
        "line {line}: base = {base:?} names a profile that states a base of its own, and a base \
         is one level deep so that what a site does is found in at most two files \
         (doc/rfc/0014 section 6)"
    )]
    BaseOfABase {
        /// The 1-based line of the `[profile]` header.
        line: usize,
        /// The name the file gave.
        base: String,
    },
}

/// A departure from one requirement, narrowed by a declarative predicate.
///
/// `doc/rfc/0007` section 4.7. **Not a remedy**: every remedy produces a file that conforms, and a
/// departure produces one that does not — so it is named per requirement, carries a narrowing
/// predicate (the media-type form is enough to start), states a `reason`, and by default leaves the
/// PDF/A identification off the output so the file does not claim what it has not earned (`A59`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Departure {
    /// The requirement identifier departed from.
    pub requirement: String,
    /// The media types the departure admits — section 4.7.2's `(and only xml)`. Empty admits any.
    pub media_types: Vec<String>,
    /// The `/AFRelationship` values the departure admits, narrowing further. Empty admits any.
    pub relationships: Vec<String>,
    /// Why, copied verbatim into the report and the file's `xmpMM:History`.
    pub reason: String,
}

/// Whether a departure's predicate covers a document, and why not where it does not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Coverage {
    /// Every embedded file the requirement is about matches the predicate; the departure applies.
    Covers,
    /// An embedded file the predicate does not admit, so the requirement stays refused.
    Leaves {
        /// The file's own name.
        file: String,
        /// The media type it stated, or `None` where it stated none.
        media_type: Option<String>,
    },
}

impl Departure {
    /// The two requirement identifiers a built departure may name.
    ///
    /// `embedded-files/embedded-file-is-itself-pdfa` binds PDF/A-2's three levels;
    /// `…-in-the-plain-profile` binds PDF/A-4 plain. Both are the embedding rule the owner's XML
    /// case departs from; the 4f and 4e flavours lift the rule outright and need no departure.
    const SUPPORTED: [&'static str; 2] = [
        "embedded-files/embedded-file-is-itself-pdfa",
        "embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile",
    ];

    /// Whether this round can carry this departure out.
    #[must_use]
    pub fn is_built(&self) -> bool {
        Self::SUPPORTED.contains(&self.requirement.as_str())
    }

    /// Whether the departure's predicate covers this document.
    ///
    /// The predicate is `(and only xml)`, so the question is asked of **every** embedded file the
    /// requirement is about — the same population ISO 19005-2 section 6.8 binds: every file
    /// specification carrying an `/EF`. The departure covers the document only where every one of
    /// them matches, which is the difference between *accept XML attachments* and *accept XML and
    /// only XML attachments* — the second is what makes a departure narrower than any target.
    #[must_use]
    pub fn covers(&self, document: &Document) -> Coverage {
        for (name, media_type, relationship) in embedded_files(document) {
            let type_ok = self.media_types.is_empty()
                || media_type
                    .as_deref()
                    .is_some_and(|stated| self.media_types.iter().any(|want| want == stated));
            let relationship_ok =
                self.relationships.is_empty() || self.relationships.contains(&relationship);
            if !type_ok || !relationship_ok {
                return Coverage::Leaves {
                    file: name,
                    media_type,
                };
            }
        }
        Coverage::Covers
    }
}

/// A site the configuration named whose remedy this round does not carry out.
///
/// Reported so the operator sees their intent was read, not ignored — the requirement itself is
/// refused with the sentence it already carries, which names what the remedy waits on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unbuilt {
    /// The site.
    pub site: String,
    /// The remedy the configuration named.
    pub remedy: Kind,
}

/// One `derive` remedy the configuration named, with the program it names and its fallback.
///
/// `doc/questions/A55`, and the type is the guardrail: it cannot be built without a [`Tool`], so
/// "never reachable without the configuration naming the site *and* the tool" is a property of
/// the shape rather than of a check somebody has to remember to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Derivation {
    /// The requirement identifier the derivation answers.
    pub site: String,
    /// The program, as the `[tool.…]` block declares it.
    pub tool: Tool,
    /// What is done where the tool declines or fails: the row's second step.
    pub on_failure: Kind,
    /// Where the derived PDF goes once this converter has converted it: kept an attachment
    /// (`derive:<tool>:attach`, the default) or laid out as pages after the document's own
    /// (`derive:<tool>:append`) — `doc/rfc/0014` section 5's third stage.
    pub placement: Placement,
}

/// One `preserve` remedy this conversion carries out by fetching what a stream points at.
///
/// `doc/adr/1209`, into the seam `doc/adr/1199` built: the bytes land in
/// [`super::ArchivePlan::external_data`] whoever resolved them, so what this adds is a request
/// population and a word — not a second mechanism. Like [`Derivation`], it cannot be constructed
/// without its [`Tool`], so *never reachable without the configuration naming the site and the
/// tool* is a property of the shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolution {
    /// The requirement identifier it answers.
    pub site: String,
    /// The program, as the `[tool.…]` block declares it.
    pub tool: Tool,
    /// What is done where the tool declines or fails: the row's second step.
    pub on_failure: Kind,
}

/// One fact the operator states that the document does not.
///
/// `doc/pdf-a-mitigations.md` section 0.2's fifth remedy kind. **The operator is the source**, which
/// is the whole of what separates it from every other kind: nothing is lost, nothing moves, and
/// nothing is computed from the document — a person has put their own knowledge into the file. So
/// it carries an obligation the other four do not, and section 5b.1 of `doc/rfc/0007` states it:
/// the report names the supplied value beside the requirement it answered, and `xmpMM:History`
/// records that a human rather than the document is its source.
///
/// One variant today. A second site adds a second variant, which is a compile error everywhere the
/// kind must be answered — the same construction `Authorisations` uses, and for the same reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Supplied {
    /// `embedded-files/associated-file-media-type`: what the operator's own attachments are.
    ///
    /// ISO 19005-4 section 6.9 asks an associated file's stream for a `/Subtype` that is a MIME
    /// media type, and nothing in a file specification states one — an extension is a convention
    /// rather than a declaration, so reading it as one would be this converter asserting what the
    /// bytes are. An operator whose pipeline produces the attachments does know.
    MediaTypes {
        /// Extension (with its full stop) to media type, in the order the file wrote them.
        by_extension: Vec<(String, String)>,
        /// Whether a file the table names no type for takes the clause's value for a type nobody knows,
        /// `application/octet-stream`; the requirement stays refused for it otherwise (ADR 11616).
        unlisted_general: bool,
    },
    /// `graphics/separations-of-one-name-agree`: which definition of an ink the archive means.
    ///
    /// ISO 19005-2 section 6.2.4.4 and ISO 19005-4 section 6.2.4.4 require every `Separation`
    /// array naming one colourant to state the same alternate space and the same tint transform,
    /// and a file that states two has said which ink it means twice over in two different ways.
    /// Nothing in the file says which its producer meant; ISO 32000-2 §8.6.6.4 makes the pair what
    /// an additive device paints the tint through, so the two genuinely differ on a screen.
    ///
    /// **What the operator supplies is a choice among the document's own definitions, not a
    /// definition.** A tint transform is a §7.10 function and no configuration file can hold one;
    /// what an operator does know is which of the two their house ink book means. So every value
    /// that reaches the output is the producer's own bytes, and what the operator contributed is
    /// which of them survives.
    SeparationWinner(Winner),
    /// `fonts/embedded-cmap-states-its-own-write-mode`: which of an embedded `CMap`'s two
    /// statements of its writing mode is the one its producer meant.
    ///
    /// ISO 19005-2 section 6.2.11.3.3 and ISO 19005-4 section 6.2.10.3.3 require a `CMap` stream's
    /// `/WMode` to be the value its program states, and ISO 32000-2 Table 118 already asks the
    /// dictionary's entry to be the program's own value, while §9.7.4.3 has the dictionary's entry
    /// select vertical writing. Between them the two decide whether the text runs across the page
    /// or down it, and nothing in the file says which statement is the mistake (`doc/adr/8487`). A person looking at one rendered page can
    /// tell; the operator states it once for a producer's output, and every value written is one
    /// the file already held (`doc/adr/1286`).
    WriteMode(WriteModeSource),
    /// `optional-content/configuration-names`: the label each configuration stating none gets.
    ///
    /// ISO 19005-2 section 6.9 and ISO 19005-4 section 6.10 require every optional content
    /// configuration to state a `/Name` unique within the file, and §8.11.4.3 makes it a label
    /// for a user interface — so where the producer wrote none, nothing in the file is the
    /// answer and `doc/questions/A48` forbids this converter inventing one. The operator states
    /// the wording once; `{n}` is replaced by the first number that makes it unique.
    ConfigurationNames {
        /// The operator's wording, holding `{n}` exactly where the number goes.
        template: String,
        /// The wording for a configuration that repeats an earlier one's name, holding `{name}`
        /// for the producer's name and `{n}` for the number (ADR 11580). Without it such a file
        /// keeps its refusal.
        repeated: Option<String>,
    },
    /// `graphics/icc-profiles-carry-the-tags-a-permitted-edition-requires`, and its part 4
    /// counterpart `…-their-version-requires`: the text a profile's missing description or
    /// copyright tag is given.
    ///
    /// Section 6.2.4.2 of either part holds an `ICCBased` space's profile to the tags an ICC
    /// edition requires — part 2 any of four, part 4 the one its header names (`doc/adr/2006`) —
    /// and every held edition requires a `desc` and a `cprt` of every class. Neither is read
    /// by a colour transform, so a profile this reader draws through and that lacks only one of
    /// them is answered by writing it in — but its words are not in the file, so they are the
    /// operator's (`doc/adr/1979`, `doc/adr/1990`). A profile lacking a tag whose key the row does
    /// not state keeps its refusal.
    ProfileText {
        /// The `description` key: what a profile with no `desc` is made to call itself.
        description: Option<String>,
        /// The `copyright` key: what a profile with no `cprt` is made to state.
        copyright: Option<String>,
    },
    /// `logical-structure/role-map-terminates-at-a-standard-type`: the standard structure type
    /// each of a producer's own types means.
    ///
    /// ISO 19005-2 section 6.7.3.4 requires every non-standard type to map to a standard one, and
    /// which one a producer's `Chapter` means is not in the file; a producer's vocabulary is
    /// finite and belongs to whoever runs the pipeline, so the operator states it once
    /// (`doc/adr/1990` section 6).
    RoleMap {
        /// Non-standard type to standard type, in the order the file wrote them.
        by_type: Vec<(String, String)>,
        /// The `role-map-preset` the operator named, answering every type `by_type` does not
        /// name and the preset does (`doc/questions/A2218`, ADR 6199).
        preset: Option<RoleMapPreset>,
    },
    /// Either of section 6.7.4's two sites: the language a `/Lang` that is not a language
    /// identifier is made to state.
    ///
    /// ISO 19005-2 section 6.7.4 requires a stated `/Lang` to be a language identifier, and which
    /// language a malformed one meant is not in the file; an operator archiving one producer's
    /// documents frequently does know (`doc/pdf-a-mitigations.md`, `doc/adr/2066`). The tag is
    /// asserted for every entry the site fails at, and only for those: an identifier the file
    /// already states well is never overwritten.
    Language {
        /// A BCP 47 tag, held to ISO 32000-2 §14.9.2.2's grammar when the configuration is read.
        tag: String,
    },
    /// `metadata/extension-schema-structure-fields-are-described`: what each of the operator's own
    /// structure fields means.
    ///
    /// ISO 19005-2 section 6.6.2.3.3's Table 6 requires a `pdfaField:description` of every field a
    /// value type describes, and a field its producer left out of the type's description has none
    /// in the file. The site is answered without this — the converter's own sentence says the
    /// converter wrote the description (`doc/adr/2050`) — but a schema belongs to an organisation
    /// rather than to a document, so an operator whose pipeline writes the field knows what it
    /// means and states it once (`doc/adr/2082`). A field the table does not name keeps the
    /// converter's sentence.
    FieldDescriptions {
        /// The field's namespace URI followed by its local name, to the operator's sentence, in
        /// the order the file wrote them.
        by_field: Vec<(String, String)>,
    },
}

/// Which of an embedded `CMap`'s two statements of its writing mode stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteModeSource {
    /// The program's `/WMode`, which the stream dictionary is made to state.
    Program,
    /// The stream dictionary's `/WMode`, which the program's own `/WMode … def` is made to state.
    Stream,
}

impl WriteModeSource {
    /// The word a configuration names it by.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Program => "program",
            Self::Stream => "stream",
        }
    }

    /// The source a configuration's word names.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        [Self::Program, Self::Stream]
            .into_iter()
            .find(|source| source.word() == word)
    }
}

/// A role map an operator names by one word rather than writes out, at
/// `logical-structure/role-map-terminates-at-a-standard-type` (`doc/questions/A2218`, ADR 6199).
///
/// **Opt-in, never a default.** Which ISO 32000-1 type a producer's PDF 2.0 type means is a
/// judgement about the producer's intent, which is why the site refuses with no answer; the owner
/// chose to keep that refusal and to let an operator who accepts this flattening name it once. The
/// report names each entry as coming from the preset the operator named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoleMapPreset {
    /// `pdf-2.0-types`: the types ISO 32000-2 Annex M lists as defined only in the PDF 2.0
    /// standard structure namespace, each mapped to the ISO 32000-1 type the owner's answer names
    /// — `H7` and every deeper heading to `H6`, `Title` to `H1`, `FENote` to `Note`, `Em`,
    /// `Strong` and `Sub` to `Span`, `Aside` and `DocumentFragment` to `Div`. `Artifact` is not
    /// in it: ISO 32000-1 has no structure type for content that is not real content, so it stays
    /// refused unless the operator's own `role-map` names it.
    PdfTwoTypes,
}

impl RoleMapPreset {
    /// The word a configuration names it by.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::PdfTwoTypes => "pdf-2.0-types",
        }
    }

    /// The preset a configuration's word names.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        (word == Self::PdfTwoTypes.word()).then_some(Self::PdfTwoTypes)
    }

    /// The standard type this preset maps `from` to, where it names one.
    #[must_use]
    pub fn standard_type(self, from: &str) -> Option<&'static str> {
        match self {
            Self::PdfTwoTypes => match from {
                "Title" => Some("H1"),
                "FENote" => Some("Note"),
                "Em" | "Strong" | "Sub" => Some("Span"),
                "Aside" | "DocumentFragment" => Some("Div"),
                // ISO 32000-2 §14.8.4.5's `Hn` is `H` followed by a level of one or more digits;
                // `H1` to `H6` are ISO 32000-1's own, and every deeper level is `H6` here.
                heading => heading
                    .strip_prefix('H')
                    .filter(|level| {
                        !level.is_empty()
                            && !level.starts_with('0')
                            && level.bytes().all(|byte| byte.is_ascii_digit())
                    })
                    .filter(|level| level.len() > 1 || *level > "6")
                    .map(|_| "H6"),
            },
        }
    }
}

/// Which of a colourant's disagreeing definitions the archive keeps.
///
/// Two, and neither is a default: a site absent from the configuration stops, as every site does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Winner {
    /// The first definition in the document's own object order.
    ///
    /// The same one the validator reports the others *against*, which is why it is the word an
    /// operator reaching for "leave the file's first answer alone" wants.
    First,
    /// The definition the most `Separation` arrays in the file state.
    ///
    /// **Counted by definitions, not by marks.** A colourant defined once in a resource dictionary
    /// ten pages use and twice in two pages nobody draws on loses under this word, and an operator
    /// has to know that: the file says how many times each definition is *written*, and nothing in
    /// it says how much of the page each one paints. Ties go to the first in object order.
    MostUsed,
}

impl Winner {
    /// The word a configuration names it by.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::First => "first",
            Self::MostUsed => "most-used",
        }
    }

    /// The winner a configuration's word names.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        [Self::First, Self::MostUsed]
            .into_iter()
            .find(|winner| winner.word() == word)
    }
}

/// One `supply` remedy the configuration named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Supply {
    /// The requirement identifier it answers.
    pub site: String,
    /// The operator's fact.
    pub fact: Supplied,
}

/// Which of `preserve`'s two mechanisms a row asks for.
///
/// `doc/rfc/0007` section 4.6.1's finding is that the six targets differ about what may be
/// *attached*, not about what may be a page — so `preserve` is not one operation with a fallback
/// but two mechanisms an operator chooses between, and the configuration has to say which. A row
/// that named neither would leave this converter guessing what an archive is for: somebody
/// archiving to PDF/A-4 may reasonably prefer the content visible in the document over an
/// attachment a reader has to go looking for, and only they know that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// The content is laid out on pages appended to the document (available at all six targets).
    Append,
    /// The content stays an attachment, unchanged where the target admits it and derived into one
    /// the target admits where it does not.
    Attach,
}

impl Placement {
    /// The word a configuration names this mechanism by.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Append => "append",
            Self::Attach => "attach",
        }
    }

    /// The mechanism a configuration's word names.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        [Self::Append, Self::Attach]
            .into_iter()
            .find(|placement| placement.word() == word)
    }
}

/// Where a `preserve` at one of ISO 19005-2 section 6.6.2.1's packet sites keeps the original.
///
/// A different key from [`Placement`] because it answers a different question: `placement` says
/// where the *content a remedy moves* goes, and this says what becomes of the packet the fresh
/// one replaces. `doc/pdf-a-mitigations.md` section 9 states the three, and the reason there are
/// three rather than two is `doc/rfc/0007` section 4.6.1's: a page is available at all six
/// targets and an attachment only at the two that hold a file unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Original {
    /// Laid out on pages appended to the document, which every target admits.
    Page,
    /// Kept as an attached file, which PDF/A-4f and PDF/A-4e admit.
    Attach,
    /// Both.
    Both,
}

impl Original {
    /// The word a configuration names it by.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Page => "page",
            Self::Attach => "attach",
            Self::Both => "both",
        }
    }

    /// The disposition a configuration's word names.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        [Self::Page, Self::Attach, Self::Both]
            .into_iter()
            .find(|original| original.word() == word)
    }

    /// Whether this disposition puts the original on a page.
    #[must_use]
    pub const fn pages_it(self) -> bool {
        matches!(self, Self::Page | Self::Both)
    }

    /// Whether this disposition attaches the original as a file.
    #[must_use]
    pub const fn attaches_it(self) -> bool {
        matches!(self, Self::Attach | Self::Both)
    }
}

/// What becomes of a `/Info` key ISO 32000-2 §14.3.3's Table 349 gives no XMP counterpart.
///
/// A key of the operator's choosing rather than a [`Kind`], because two of the three words are
/// not remedy words at all: `doc/pdf-a-mitigations.md`'s entry offers a container over an
/// invented namespace, dropping the value, and stopping, and only the last is a [`Kind`] spelling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unmapped {
    /// The key's value is described in an extension schema container of this converter's writing.
    ///
    /// **Recognised and not carried out** — [`Configuration::unbuilt`] names it. ISO 19005-2
    /// section 6.6.2.3.2's container describes a schema a *packet uses*, and a `/Info` key is in
    /// no schema: putting one into the packet needs a namespace URI, which is the property's
    /// identity rather than a label for it and which no file states. `doc/adr/1269` is the
    /// reading and `UNMAPPED_NEEDS_A_NAMESPACE` is the sentence an operator is given.
    ExtensionSchema,
    /// The key's value is written into the packet unchanged, under this converter's namespace
    /// for a dictionary key, which states where the value came from and nothing about what it
    /// means (`doc/adr/2680`). ISO 19005-4 section 6.7.2 admits any well-formed XMP and asks for
    /// no description of the schema; the key's name is the local name's escape, and a value that
    /// is not a text string is the row's `unreadable` answer's.
    ///
    /// **What a row saying nothing states, and what a run with no row at the site takes**
    /// (`doc/questions/A2257`, ADR 6533): it loses nothing, so no profile has to authorise it.
    Carry,
    /// The key's value leaves the document, and the report names it.
    Discard,
    /// The site keeps its refusal, naming the key. Taken only where a row states it.
    Stop,
}

impl Unmapped {
    /// The word a configuration names it by.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::ExtensionSchema => "extension-schema",
            Self::Carry => "carry",
            Self::Discard => "discard",
            Self::Stop => "stop",
        }
    }

    /// The answer a configuration's word names.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        [
            Self::ExtensionSchema,
            Self::Carry,
            Self::Discard,
            Self::Stop,
        ]
        .into_iter()
        .find(|unmapped| unmapped.word() == word)
    }
}

/// Why a custom `/Info` key cannot be kept in an extension schema container.
pub(super) const UNMAPPED_NEEDS_A_NAMESPACE: &str = "ISO 19005-2 section 6.6.2.3.2's container \
     describes an extension schema a packet uses, and a document information dictionary key is in \
     no schema at all: writing one into the packet needs a namespace URI, and a namespace URI is \
     the property's identity rather than a label for it. Nothing in the file states one, so this \
     converter would be deciding what somebody else's key means (doc/adr/1269). The answers this \
     version carries out are `unmapped = \"carry\"`, which writes the value into the packet under \
     a namespace stating only where it came from (doc/adr/2680), `unmapped = \"discard\"`, which \
     drops the value and names it in the report, and `unmapped = \"stop\"`, which keeps the \
     refusal";

/// One `preserve` remedy this conversion carries out by appending pages.
///
/// `doc/adr/1014`: a page composed solely of content the document already holds is on the near
/// side of `CLAUDE.md`'s authoring exclusion, and what such a page owes — the report's sentence,
/// the page labels, the structure entries, the `xmpMM:History` record — is inside the same
/// permission. `super::preserve` is where each is discharged or refused by name.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is a different row's statement about a different mechanism — a page, an \
              attachment, a property dropped, a file drawn — and they combine freely, so an enum \
              would have to name every combination"
)]
pub struct Preservation {
    /// The requirement identifier it answers.
    pub site: String,
    /// Whether the content is kept on a page appended to the document.
    ///
    /// `false` for the `preserve`s whose mechanism is neither a page nor an attachment: ISO
    /// 19005-2 section 6.6.2.3.2's container keeps the properties *where they are*, by describing
    /// the schema they use, and `PRESERVABLE_IN_PLACE`'s sites keep the object on its page.
    /// `super::preserve` never hears about such a row.
    pub by_page: bool,
    /// Whether the content is kept as a file embedded in the document.
    ///
    /// `doc/rfc/0007` section 4.6.1's other mechanism, and the one the six targets differ about:
    /// PDF/A-4f and PDF/A-4e hold a file that is not itself a conforming PDF and the other four
    /// do not, so `check_rows` refuses the answer at those four rather than quietly giving a
    /// page. `super::attach` is the construction.
    pub by_attachment: bool,
    /// `undeterminable = "discard"` at the extension schema site.
    ///
    /// `doc/pdf-a-mitigations.md`'s entry: a container describes a property's value type, and a
    /// property whose type the packet's own serialisation does not show has none to name. The
    /// operator chooses between dropping the property so that the rest can be described and
    /// stopping the run, and `stop` is what a row states by saying nothing.
    pub discard_undeterminable: bool,
    /// `on-failure` at an embedded-file site answered by appended pages.
    ///
    /// The outcome is per object (`doc/adr/2536`): each attachment the requirement failed at is
    /// laid out as pages where this reader can lay it out, and one it cannot is removed where
    /// this is [`Kind::Discard`] and stops the conversion where it is [`Kind::Stop`], which is
    /// what a row saying nothing states. At a halftone row or the font row whose loss is stated
    /// (`steps::statement_hands_on`, `doc/adr/2562`, `doc/adr/2600`) it is the step after
    /// `append-statement`, which the objects take where the statement's page cannot be composed.
    /// [`Kind::Stop`] at every other site.
    pub no_page_carries: Kind,
    /// Whether an embedded file that is a PDF, or an image this reader decodes, is drawn on the
    /// appended pages beside the text files it sets (`doc/adr/2536`'s drawn attachments).
    ///
    /// `true` at every row a configuration states, and `false` in the plan a drawn PDF is itself
    /// converted under: a PDF embedded in the PDF being drawn is that conversion's to answer
    /// without drawing it, which is what makes the drawing one level deep by the plan's shape
    /// rather than by a counter.
    pub draws_documents: bool,
    /// Whether a PDF this embedded-file row's target does not admit is converted to a part it does
    /// and kept as the file it is (`attached-pdf = "convert"`, `super::attached_pdfs`), before the
    /// row's steps are taken for what is left.
    pub converts_attached_pdfs: bool,
    /// `evidence` at a transfer-function row: whether the pages the removed functions reach are
    /// drawn with them and without them, and which of those pages are named (`doc/adr/9817`).
    /// `None` at every other row, and where the row does not ask.
    pub transfer_evidence: Option<TransferEvidence>,
    /// Whether a Screen or Movie annotation this row's removal takes keeps its clip, filed in the
    /// `/EmbeddedFiles` tree (`keep-media = "attach"`, `MEDIA_SITES`).
    pub keeps_media: bool,
    /// `unmapped` at the two ISO 19005-4 section 6.1.3 sites.
    ///
    /// What becomes of a `/Info` key §14.3.3's Table 349 names no XMP counterpart for. The
    /// default is [`Unmapped::Carry`], which a row states by saying nothing (ADR 6533).
    pub unmapped: Unmapped,
    /// `unreadable` at the two ISO 19005-4 section 6.1.3 sites.
    ///
    /// What becomes of a value of a key Table 349 does define that is not of the form ISO
    /// 32000-2 states for it — a date that is not §7.9.4's, a value that is neither a text
    /// string nor `/Trapped`'s name — and so has no home the property's form admits.
    /// [`Kind::Discard`] drops it and the report names the key; every other word is `stop`,
    /// which is also what a row saying nothing states (`doc/adr/2358`).
    pub unreadable: Kind,
    /// `disagreeing` at the two ISO 19005-4 section 6.1.3 sites.
    ///
    /// What becomes of the packet's `xmp:ModifyDate` where it names another instant than the
    /// `/ModDate` the clause keeps beside a `/PieceInfo`. [`Kind::Discard`] restates it from the
    /// dictionary's, which §14.5 compares the data dictionaries' `LastModified` against, and
    /// records the value that went in the file's history; every other word is `stop`, which is
    /// also what a row saying nothing states (`doc/adr/2748`).
    pub disagreeing: Kind,
    /// Where the row's loss is `append-statement`'s: what the page stating it says was tried.
    ///
    /// `Some` at an embedded-file row whose `discard` step is `append-statement`, whether it is the
    /// row's first step — and the row is then listed here by neither mechanism, because the page
    /// that states the loss is composed where every appended page is — or the step after
    /// `preserve:append` (`doc/rfc/0014` section 4, `A706`).
    pub statement: Option<Statement>,
    /// Whether the row is `file-structure/no-encryption`'s or
    /// `file-structure/document-signature-states-no-digest`'s `preserve` with `record` naming the
    /// page: the statement then writes what the source's encryption or signatures asserted under
    /// the loss (`doc/adr/9062`, ADR 9134).
    pub keeps_the_claim: bool,
    /// Whether the row is `file-structure/document-signature-states-no-digest`'s or
    /// `file-structure/permissions-dictionary-keys`' `preserve` with `record` naming `history`:
    /// what each signature stated, or each permission handler removed, goes into the output's
    /// `xmpMM:History` (ADR 9134, ADR 9167).
    pub claim_in_history: bool,
    /// Whether the row is one of those two `preserve`s with `attach-source = true`: the source is
    /// attached whole as an embedded file, which the configuration admits at PDF/A-4f and PDF/A-4e
    /// alone (ADR 9166, ADR 9167).
    pub attaches_the_source: bool,
}

/// The requirements a built `preserve` may answer by appending pages.
///
/// Seven, and they are the sites whose authorised loss takes content out of the document that the
/// document still holds somewhere a page could carry:
///
/// - ISO 19005-2 section 6.6.2.3.1's, whose only other answer is
///   `doc/pdf-a-conversion-limits.md` section 3.9's authorised loss: the properties come out of
///   the packet either way, and this keeps what the producer wrote where a person can still read
///   it. It is the owner's own example in `doc/rfc/0007` section 2 — *instead of losing metadata
///   it could be appended or prefixed as an extra page*;
/// - the three section 6.3.1 rows', whose authorised loss takes an annotation off a page and its
///   normal appearance with it — the two subtype rows and ISO 19005-4's `3D` and `RichMedia` row,
///   one removal (`doc/adr/2051` section 4), and its `FileAttachment` row, whose file the removal
///   keeps in the name tree (`doc/adr/2067` section 4). The appearance is a form `XObject` the producer
///   wrote, so the page this composes carries the producer's own marks at the producer's own
///   coordinates (`doc/adr/1099`);
/// - the two embedded-file rows', ISO 19005-2 section 6.8 and ISO 19005-4 section 6.9, whose
///   authorised loss takes a file out of the document: an attachment this reader can lay out is
///   appended as pages instead, under `doc/adr/1014`'s permission, and the outcome is per
///   attachment (`doc/adr/2536`).
const PRESERVABLE_BY_PAGE: [&str; 7] = [
    "metadata/properties-use-known-schemas",
    "annotations/subtype-defined-in-iso-32000-1",
    "annotations/subtype-defined-in-iso-32000-2",
    "annotations/three-dimensional-only-in-engineering-files",
    KEPT_ATTACHMENT_SITE,
    "embedded-files/embedded-file-is-itself-pdfa",
    "embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile",
];

/// The requirements a built `preserve` answers by replacing the packet and keeping the original.
///
/// ISO 19005-2 section 6.6.2.1 and ISO 19005-4 section 6.7.2.1, the four rows whose packet this
/// tree cannot edit. They are separate from [`PRESERVABLE_BY_PAGE`] because the keys are
/// different — `original` and `fresh-packet` rather than `placement`, which is
/// `doc/pdf-a-mitigations.md` section 9's own vocabulary — and because the page keeps what the
/// *replacement* displaced rather than what a removal took out. `doc/adr/1245`.
const PRESERVABLE_PACKETS: [&str; 4] = [
    "metadata/xmp-packets-well-formed",
    "metadata/xmp-packets-state-one-rdf-element",
    "metadata/xmp-packets-meet-the-xmp-data-model",
    "metadata/xmp-packets-use-only-the-rdf-xmp-presents",
];

/// The one requirement a built `preserve` answers by describing what the packet already holds.
///
/// ISO 19005-2 section 6.6.2.3.2: a property in an undescribed extension schema is kept by
/// describing its schema, which is the `preserve` the catalogue names — and the conversion does
/// it whether or not a configuration answers the site, because `doc/pdf-a-conversion-limits.md`
/// section 4.2 makes describing them the default. What a row adds is `undeterminable`.
const DESCRIBABLE: [&str; 1] = ["metadata/extension-schemas-embedded"];

/// The two requirements a built `preserve` answers by moving `/Info` into the XMP packet.
///
/// ISO 19005-4 section 6.1.3's two sentences, which part 2 does not state. The remedy is the one
/// §14.3.3 itself points at — the dictionary is deprecated and Table 349's NOTEs name an XMP
/// counterpart for every one of its keys — so `preserve` here moves the values rather than
/// keeping bytes anywhere: the key is `unmapped` rather than `placement`, because what a page or
/// an attachment would hold is a value the packet now states. `doc/adr/1269`.
const PRESERVABLE_INFORMATION: [&str; 2] = [
    "file-structure/document-information-dictionary-needs-piece-info",
    "file-structure/document-information-dictionary-holds-only-a-modification-date",
];

/// The one requirement a built `preserve` answers by attaching the resource it removes.
///
/// ISO 19005-2 section 6.4.2 and ISO 19005-4 section 6.4.2 forbid the `/XFA` key and offer
/// nothing to put in its place; `doc/pdf-a-mitigations.md` section 7's addition is that the
/// resource is XML, so a target holding a file unchanged can keep it as one. The key is
/// `keep-xfa` rather than `placement` because the `/XFA` removal is a `discard` at the same site
/// for an operator who does not want it kept. `doc/adr/1270`.
const PRESERVABLE_XFA: [&str; 1] = ["forms/no-xfa-key"];

/// The one requirement a built `preserve` answers by attaching an XFDF file of the form's values.
///
/// ISO 19005-4 section 6.4.1 names the route: a processor that removes the actions and still keeps
/// a form's values or logic keeps them as an XFDF embedded file whose relationship is `FormData`.
/// The XFDF text this tree holds has an element for a field's value and none for a widget's or a
/// field's action, so what the file keeps is the values and the action still goes, named
/// ([`super::xfdf`], `doc/adr/9407`). The key is `as = "xfdf"` because the profiles' rows already
/// state it, and a `preserve` naming no format has asked for no mechanism at all.
pub(super) const PRESERVABLE_AS_XFDF: &str = "forms/no-action-on-widget-or-field";

/// The requirements a built `preserve` answers by keeping the content where it already is.
///
/// Neither of `doc/rfc/0007` section 4.6.1's two mechanisms, and so neither a `placement` nor an
/// attachment key: at each of these the clause leaves one way to make the object conform that
/// takes nothing out of the document, and `preserve` is the word for choosing it over the
/// removal. [`in_place_preservation`] is the sentence `--remedy-sites` prints for each.
///
/// - ISO 19005-2 section 6.3.2 and ISO 19005-4 section 6.3.2's first sentence: an annotation
///   stating no `/F` stays and is given one whose only set bit is `Print` — the word for choosing
///   the future that takes nothing out, where `discard` reads as removal (`doc/adr/1942`).
/// - The same subclauses' second sentence: the annotation stays and its `/F`
///   is written with the bits both parts require, every other bit its producer's
///   (`pdf_archive::flags_permitting`). `doc/pdf-a-conversion-limits.md` section 3.7 names this
///   as the second of the two futures and `doc/adr/1285` is the build.
/// - ISO 19005-2 section 6.2.9.2 and ISO 19005-4 section 6.2.8.2: the form stays and its `Ref`
///   goes, which is §8.10.4.1's proxy — what a processor draws "when the referenced content is not
///   available", and an archive is that case (`doc/adr/1285`).
/// - ISO 19005-2 section 6.2.8.3 and ISO 19005-4 section 6.2.7.3's JPX baseline: an image that
///   states its own colour space keeps its samples in that space under `FlateDecode`, which no
///   sentence about JPEG 2000 data binds (`doc/adr/1400`) — and the same subclauses' channel
///   count, bit depth and `CIEJab` rows, whose subject is JPEG 2000 data too (`doc/adr/1412`).
/// - ISO 19005-2 and ISO 19005-4 section 6.2.3: a destination profile this reader draws through
///   and the clause does not admit becomes the page's default colour space, so every colour is
///   drawn through it still. It is what the conversion does wherever it can be done, whatever the
///   row says; the word is the profile's choice of that and nothing past it (ADR 9816).
const PRESERVABLE_IN_PLACE: [&str; 8] = [
    super::rejected_destination::SITE,
    "annotations/flags-entry-present",
    "annotations/printable-and-visible",
    "graphics/no-reference-xobjects",
    "graphics/jpeg2000-uses-the-baseline-feature-set",
    "graphics/jpeg2000-bit-depth",
    "graphics/jpeg2000-channel-count",
    "graphics/jpeg2000-no-ciejab-colour-space",
];

/// What a `preserve` that moves nothing does at one site, where it is built there.
///
/// [`PRESERVABLE_IN_PLACE`]'s sites, and [`EMBEDDABLE_CMAP`], where what is kept is the mapping a
/// name already meant and nothing leaves the page it was on.
///
/// What a profile's own key answers at a site no site key does, as `--remedy-sites` prints it.
///
/// ISO 32000-2 §7.7.3.2's Table 30 `/Kids`: the verb declines a source with a page tree node
/// stating none before any site is asked, and `[profile] recovered-structure` is what lifts it
/// (`doc/adr/2502`, ADR 7294).
fn profile_answer(requirement: &str) -> Option<&'static str> {
    (requirement == "file-structure/page-tree-node-kids-is-an-array").then_some(
        "rebuilt, with `[profile] recovered-structure = \"discard\"` or `\"append-statement\"` — \
         no site key: the pages this viewer drew are written under a root of its own, at the loss \
         recovered-structure, and the report says so (doc/adr/2502)",
    )
}

/// The sentence `--remedy-sites` prints beside the site, so an operator reads what the word
/// buys and what it costs in the listing they configure from.
#[must_use]
fn in_place_preservation(requirement: &str) -> Option<&'static str> {
    match requirement {
        "annotations/flags-entry-present" => Some(
            "preserve — an annotation stating no F entry stays on its page and is given one whose \
             only set bit is Print; nothing on the screen changes and one with an appearance now \
             prints (doc/adr/1942)",
        ),
        super::rejected_destination::SITE => Some(
            "preserve — a destination profile this viewer draws the page through is written as the \
             page's default colour space, so every colour is drawn as before, and the output intent \
             names an admitted profile; a profile no ICCBased colour space may name keeps the \
             refusal, which `discard` lifts at the loss destination-profile-replaced (ADR 9816)",
        ),
        "annotations/printable-and-visible" => Some(
            "preserve — the annotation stays on its page and its F entry is written with the Print \
             bit set and Hidden, Invisible, NoView and ToggleNoView clear, every other bit its \
             producer's; a mark its producer kept off the page or off paper is then on both, and \
             the report names each annotation shown with the flags it had (doc/adr/1285)",
        ),
        EMBEDDABLE_CMAP => Some(
            "preserve, with `source = \"shipped-cmaps\"` — the CMap the font names is embedded \
             from Adobe's published program, byte for byte, when that program builds on nothing \
             off the base standard's list and describes the font's own character collection; a \
             name no published program has keeps the refusal, and the report names each CMap \
             embedded (doc/adr/1286)",
        ),
        "graphics/jpeg2000-uses-the-baseline-feature-set" => Some(
            "preserve — a JPEG 2000 image outside the JPX baseline whose dictionary states its \
             own ColorSpace keeps its samples: a bare codestream is given the JP2 file structure \
             ISO 32000-2 7.4.9 expects, its bytes kept and the file growing by the boxes alone \
             (doc/adr/2695); any other shape is decoded to its samples and written again under \
             FlateDecode in that space, each component at its own depth, or as JPEG 2000 again \
             where a component is deeper than sixteen bits, and then the file grows, often by a \
             great deal, and this program's decoder's output becomes the archive's copy of the \
             picture. An image whose colour comes from its data keeps the refusal, and the report \
             names each image with its size before and after and whether its codestream was kept \
             (doc/adr/1400, doc/adr/2484)",
        ),
        "graphics/jpeg2000-bit-depth"
        | "graphics/jpeg2000-channel-count"
        | "graphics/jpeg2000-no-ciejab-colour-space" => Some(
            "preserve — the JPX baseline site's transcode: a JPEG 2000 image this rule names \
             whose dictionary states its own ColorSpace is decoded to its samples and written \
             again under FlateDecode in that space, and this rule's subject is JPEG 2000 data, \
             which the copy is not; an opacity channel becomes the soft-mask image Table 87 \
             names. The file grows and this program's decoder's output becomes the archive's \
             copy of the picture; an image whose colour comes from its data keeps the refusal, and \
             one with a component deeper than sixteen bits is written again as JPEG 2000, which \
             alone holds the integers (doc/adr/1400, doc/adr/1412, doc/adr/2484)",
        ),
        "graphics/no-reference-xobjects" => Some(
            "preserve — the form XObject stays and its Ref entry goes, so every reader draws the \
             proxy ISO 32000-2 8.10.4.1 has a processor draw when the imported page is not \
             available; what goes is the pointer to the other file, which the report names \
             (doc/adr/1285)",
        ),
        _ => None,
    }
}

/// The requirement a built `preserve` answers by embedding a `CMap` from the published set.
///
/// ISO 19005-2 section 6.2.11.3.3 and ISO 19005-4 section 6.2.10.3.3's first sentence: a `CMap`
/// the base standard does not predefine is embedded. Adobe's published program is the mapping the
/// name already meant, so embedding it keeps everything and invents nothing (`doc/adr/1286`).
const EMBEDDABLE_CMAP: &str = "fonts/cmap-embedded-or-predefined";

/// The requirement at which the same answer cannot be carried out.
///
/// The clause's second sentence: a `CMap` may reference only `CMaps` on the base standard's list.
/// The site's subject is an embedded `CMap` that references one elsewhere, and embedding that one
/// too leaves the reference in place, pointing at a `CMap` still not on the list.
const UNEMBEDDABLE_CHAIN: &str = "fonts/cmap-uses-only-predefined-cmaps";

/// Why `source = "shipped-cmaps"` cannot answer the chain site.
const A_CHAIN_STAYS_A_CHAIN: &str = "ISO 19005-2 section 6.2.11.3.3 and ISO 19005-4 section \
     6.2.10.3.3 let a CMap reference only the CMaps the base standard predefines, and what this \
     site reports is an embedded CMap that references another. Embedding that other one from \
     the published set leaves the reference where it was, now pointing at an embedded CMap that \
     is still not on the list, so the requirement would fail as before. Writing the two programs \
     as one is not built, and the answer is refused rather than accepted and not carried out \
     (doc/adr/1286)";

/// Why a `preserve` that keeps the object on its page takes no `placement`.
const KEPT_IN_PLACE_TAKES_NO_PLACEMENT: &str = "at this site `preserve` keeps the object where it \
     is — the clause leaves one way to make it conform that takes nothing out of the document — so \
     there is nothing for a page or an attachment to hold. Remove the placement key (doc/adr/1285)";

/// The requirement whose `preserve` keeps a claim while the thing claiming it goes.
///
/// ISO 19005-2 and ISO 19005-4 section 6.1.3 forbid the trailer's `/Encrypt`, so no output is
/// encrypted and none can enforce ISO 32000-2 §7.6.4.2's Table 22 flags. What survives is the
/// *assertion* — which operations the producer withheld — and `doc/pdf-a-mitigations.md` names
/// keeping it as this site's `preserve` beside the `discard` the removal is (`doc/adr/1187`). So a
/// `preserve` row here takes [`Loss::Encryption`] as a `discard` row does, and keeps the claim in
/// every place its `record` key names: the report and the output's own `xmpMM:History`, which the
/// removal writes wherever it is taken, and the statement page (`doc/adr/9062`).
pub(super) const CLAIM_RECORDED: &str = "file-structure/no-encryption";

/// The requirement whose `preserve` keeps what the source's signatures stated while their values go.
///
/// A rewrite invalidates every signature it carries (ISO 32000-2 §12.8.1), so no output keeps one,
/// and `doc/pdf-a-mitigations.md` names this site's `preserve` as keeping what each signature
/// stated to its reader — who signed, when, and what verifying it over the source found — beside
/// the removal. So a `preserve` row here takes [`Loss::SignatureAssertion`] as a `discard` row does,
/// at every target ([`ASKED_AT_EVERY_TARGET`]); the report names every signature wherever that loss
/// is taken (`doc/adr/1007`), and `record` adds the output's own `xmpMM:History` and the statement
/// page (ADR 9134).
pub(super) const SIGNATURES_RECORDED: &str = "file-structure/document-signature-states-no-digest";

/// The requirement whose `preserve` records the permission handlers its removal takes out.
///
/// ISO 32000-2 §12.8.6 makes each key of a permissions dictionary the name of a permission handler,
/// and Table 263 defines two; a key outside them names a handler no conforming processor can
/// consult, so the removal is `Mechanical` and takes no loss (`doc/adr/1007`). What the `preserve`
/// keeps is what the producer wrote: each removed key named in the report always, in the output's
/// `xmpMM:History` where `record` names `history`, and the source itself attached whole where
/// `attach-source = true` and the target holds a file unchanged. `record = ["page"]` is refused:
/// the statement page states losses, and this removal takes none (ADR 9167).
pub(super) const PERMISSIONS_RECORDED: &str = "file-structure/permissions-dictionary-keys";

/// The places `record` may name at [`PERMISSIONS_RECORDED`].
const PERMISSIONS_RECORDS: [&str; 2] = ["report", "history"];

/// Why `record` naming `page` is refused at [`PERMISSIONS_RECORDED`].
const NO_LOSS_TO_STATE: &str = "the statement page states the losses a conversion took, and \
     removing a key Table 263 does not define takes none: no conforming processor could consult \
     the handler it names. Name \"report\" and \"history\", and attach-source at PDF/A-4f or \
     PDF/A-4e to keep the producer's bytes whole (ADR 9167)";

/// The two sites whose `preserve` keeps a claim while the thing claiming it goes.
const CLAIMS_RECORDED: [&str; 2] = [CLAIM_RECORDED, SIGNATURES_RECORDED];

/// The places `record` may name at [`CLAIMS_RECORDED`], each a place the claim is written.
const CLAIM_RECORDS: [&str; 3] = ["report", "history", "page"];

/// Why a password answer other than `stop` is refused at [`CLAIM_RECORDED`].
const ONLY_STOP_WITHOUT_A_PASSWORD: &str = "a document this conversion cannot open without a \
     password it was not given cannot be read at all, so it is refused whatever the row says; \
     `stop` is the one answer this version carries out (doc/adr/9062)";

/// Why `attach-source` is refused at [`SIGNATURES_RECORDED`] and [`PERMISSIONS_RECORDED`] at a
/// target that holds no file unchanged.
const SOURCE_NOT_ATTACHED: &str = "ISO 19005-2 section 6.8 and ISO 19005-4 section 6.9 require \
     every embedded file to conform to a part of ISO 19005, and the source attached whole is the \
     document as its producer wrote it, which this conversion exists because it does not conform; \
     only PDF/A-4f (Annex A) and PDF/A-4e (Annex B) hold it unchanged, so leave the key out at \
     this target and `record` keeps what it names (ADR 9166, ADR 9167)";

/// Whether a row is the `preserve` of one of [`CLAIMS_RECORDED`], which takes the site's loss and
/// keeps its claim.
fn keeps_the_claim(row: &Row) -> bool {
    row.remedy == Kind::Preserve && CLAIMS_RECORDED.contains(&row.site.as_str())
}

/// Where `record` asks a kept claim written beyond the report.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct ClaimRecords {
    /// `"page"`: on the statement page.
    page: bool,
    /// `"history"`: in the output's `xmpMM:History`. The encryption's entry is written wherever its
    /// loss is taken (`doc/adr/1187`), so this decides only the signatures' (ADR 9134).
    history: bool,
    /// `attach-source = true` at [`SIGNATURES_RECORDED`] or [`PERMISSIONS_RECORDED`]: the source
    /// kept whole as an embedded file, where the target holds one unchanged (ADR 9166, ADR 9167).
    source: bool,
}

/// Reads `record` and `attach-source` at [`PERMISSIONS_RECORDED`]'s `preserve` (ADR 9167).
fn permissions_record_key(tbl: &toml::Table) -> Result<ClaimRecords, ConfigError> {
    let site = PERMISSIONS_RECORDED;
    if let Some(value) = tbl.get("record")
        && value.as_list().is_none()
    {
        return Err(ConfigError::WrongValue {
            line: tbl.line,
            site: site.to_owned(),
            key: "record".to_owned(),
            wanted: "a list of \"report\" and \"history\"",
            found: value.kind(),
        });
    }
    let records = string_list(tbl, "record");
    if records.iter().any(|record| record == "page") {
        return Err(ConfigError::NotBuiltThatWay {
            line: tbl.line,
            site: site.to_owned(),
            asked: "record = [\"page\"]".to_owned(),
            why: NO_LOSS_TO_STATE,
        });
    }
    if records
        .iter()
        .any(|record| !PERMISSIONS_RECORDS.contains(&record.as_str()))
    {
        return Err(ConfigError::WrongValue {
            line: tbl.line,
            site: site.to_owned(),
            key: "record".to_owned(),
            wanted: "a list of \"report\" and \"history\"",
            found: "another word",
        });
    }
    Ok(ClaimRecords {
        page: false,
        history: records.iter().any(|record| record == "history"),
        source: tbl.get("attach-source").and_then(Value::as_bool) == Some(true),
    })
}

/// Reads `record` and `on-missing-password` at a [`CLAIMS_RECORDED`] site's `preserve`: where the
/// claim goes besides the report, or the error naming a word this version does not carry out.
///
/// [`PERMISSIONS_RECORDED`]'s `preserve` reads its own two keys ([`permissions_record_key`]).
fn claim_record_key(
    tbl: &toml::Table,
    site: &str,
    remedy: Kind,
) -> Result<ClaimRecords, ConfigError> {
    if site == PERMISSIONS_RECORDED && remedy == Kind::Preserve {
        return permissions_record_key(tbl);
    }
    if !CLAIMS_RECORDED.contains(&site) || remedy != Kind::Preserve {
        return Ok(ClaimRecords::default());
    }
    if let Some(value) = tbl.get("record")
        && value.as_list().is_none()
    {
        return Err(ConfigError::WrongValue {
            line: tbl.line,
            site: site.to_owned(),
            key: "record".to_owned(),
            wanted: "a list of \"report\", \"history\" and \"page\"",
            found: value.kind(),
        });
    }
    let records = string_list(tbl, "record");
    if records
        .iter()
        .any(|record| !CLAIM_RECORDS.contains(&record.as_str()))
    {
        return Err(ConfigError::WrongValue {
            line: tbl.line,
            site: site.to_owned(),
            key: "record".to_owned(),
            wanted: "a list of \"report\", \"history\" and \"page\"",
            found: "another word",
        });
    }
    match tbl.get("on-missing-password").and_then(Value::as_text) {
        None | Some("stop") => {}
        Some(word) => {
            return Err(ConfigError::NotBuiltThatWay {
                line: tbl.line,
                site: site.to_owned(),
                asked: format!("on-missing-password = {word:?}"),
                why: ONLY_STOP_WITHOUT_A_PASSWORD,
            });
        }
    }
    Ok(ClaimRecords {
        page: records.iter().any(|record| record == "page"),
        history: site == SIGNATURES_RECORDED && records.iter().any(|record| record == "history"),
        // Whether the target holds the file unchanged is [`check_rows`]'s question, asked once the
        // target is known (ADR 9166).
        source: site == SIGNATURES_RECORDED
            && tbl.get("attach-source").and_then(Value::as_bool) == Some(true),
    })
}

/// Whether this target admits an embedded file that is not itself a conforming PDF.
///
/// Read off the requirement table rather than off a list of flavours, because the table already
/// knows: [`DERIVABLE`]'s two rows are the ones that require an embedded file to conform — ISO
/// 19005-2 section 6.8 and ISO 19005-4 section 6.9 — and Annex A lifts the second for PDF/A-4f
/// while Annex B lifts it for PDF/A-4e. A target neither row binds is a target that holds any
/// file at all, which is exactly the condition an attaching `preserve` needs.
fn holds_a_file_unchanged(target: Target) -> bool {
    !DERIVABLE.iter().any(|site| requirement_binds(site, target))
}

/// Why keeping a producer's own bytes as a file needs one of the two flavours that hold one.
const ATTACHING_NEEDS_A_FLAVOUR: &str = "this target requires every embedded file to itself \
     conform to a part of ISO 19005, and what this remedy would attach is the producer's own \
     bytes rather than a PDF. PDF/A-4f and PDF/A-4e are the targets that hold a file of any type, \
     and doc/pdf-a-conversion-limits.md section 9 is why this converter will not switch to one \
     for you: choose `original = \"page\"` to keep the content in the document's body instead";

/// Whether `row` answers [`PRESERVABLE_AS_XFDF`] with the XFDF file `as` names.
fn preserves_as_xfdf(row: &Row) -> bool {
    row.remedy == Kind::Preserve && row.site == PRESERVABLE_AS_XFDF && row.as_xfdf
}

/// Whether one row is a `preserve` at a packet site this version carries out.
///
/// Two keys have to agree before it is: `fresh-packet` must be true, because a site left with no
/// conforming packet is a site still refused, and `original` must say what becomes of the packet
/// the fresh one replaces. Both of its mechanisms are built — the appended page (`doc/adr/1245`)
/// and the embedded file (`doc/adr/1270`) — and `both` asks for the two together. Which targets
/// admit the attachment is [`holds_a_file_unchanged`]'s question, asked by [`check_rows`] so that
/// an answer a target cannot take is an error naming both rather than a quiet page.
fn preserves_a_packet(row: &Row) -> bool {
    row.remedy == Kind::Preserve
        && PRESERVABLE_PACKETS.contains(&row.site.as_str())
        && row.fresh_packet
        && row.original.is_some()
}

/// Whether a row's keeping step answers one object at a time, so that an object it cannot keep is
/// handed to the row's second step — `discard`, or `append-statement`, which removes it and lists
/// it on the statement page — rather than refusing the site.
///
/// One mechanism at three families of rows (`doc/rfc/0014` section 3): the embedded-file rows'
/// `preserve:append`, whose outcome is one per file (`doc/adr/2536`), the packet rows'
/// `preserve` with `original = "page"`, whose outcome is one per replaced packet
/// (`doc/adr/2678`) and, in a packet a page lays out, one per C0 control character no face draws
/// (`doc/adr/2682`), and the two ISO 19005-4 section 6.1.3 document-information rows'
/// `preserve` with `unmapped = "carry"`, whose outcome is one per dictionary entry
/// (`doc/adr/2681`). `original = "attach"` and `"both"` keep every packet's bytes as a file
/// whatever they hold, so nothing is left for a second step there; and the other `unmapped`
/// answers decide every key Table 349 does not define themselves, so none is left over either.
fn keeps_per_object(row: &Row) -> bool {
    (row.remedy == Kind::Preserve
        && row.placement == Some(Placement::Append)
        && DERIVABLE.contains(&row.site.as_str()))
        || (preserves_a_packet(row) && row.original == Some(Original::Page))
        || (row.remedy == Kind::Preserve
            && PRESERVABLE_INFORMATION.contains(&row.site.as_str())
            && row.unmapped == Unmapped::Carry)
}

/// Whether `row` keeps forbidden annotations' marks on the page they were on, or on an appended
/// page, one annotation at a time, so that `discard` may take the marks of one no page can carry.
///
/// ISO 19005-2 and ISO 19005-4 section 6.3.1's subtype rows, ISO 19005-4's 3D row and its file
/// attachment row: one removal takes the annotations all four report, and each annotation's marks
/// are composed for themselves (`doc/adr/1123`), so the outcome is per annotation as an embedded
/// file's is (`doc/adr/2536`). `discard` and `append-statement` may follow, the second listing on
/// the statement page each annotation whose marks went (ADRs 8942, 9871).
fn keeps_marks_per_annotation(row: &Row) -> bool {
    row.remedy == Kind::Preserve
        && row.placement == Some(Placement::Append)
        && super::prepare::SUBTYPE_REQUIREMENTS.contains(&row.site.as_str())
}

/// Why a `preserve` row states no mechanism.
const PRESERVE_WITHOUT_PLACEMENT: &str = "preserve has two mechanisms and neither is a fallback \
     for the other (doc/rfc/0007 section 4.6.1): `placement = \"append\"` lays the content out on \
     pages appended to the document, which every target admits, and `placement = \"attach\"` keeps \
     it an attachment, which only some do. Which of those an archive wants is the operator's \
     decision and this converter will not take it";

/// Why a `preserve` by attachment at a target that admits no such attachment needs a tool.
const ATTACHING_NEEDS_A_CONFORMING_FILE: &str = "this target admits an embedded file only where \
     that file itself conforms to a part of ISO 19005, so preserving this attachment by keeping it \
     an attachment means attaching one derived from it — name the tool that makes it (`tool = \
     \"<name>\"` and a [tool.<name>] block), or choose `placement = \"append\"` to keep the \
     content in the document's body instead. PDF/A-4f and PDF/A-4e are the targets that hold the \
     original unchanged, and doc/pdf-a-conversion-limits.md section 9 is why this converter will \
     not switch to one for you";

/// The two requirements a built `derive` may name.
///
/// `doc/pdf-a-mitigations.md` section 11's flagship entry and `doc/rfc/0007` section 5's first row:
/// an embedded file that is not itself PDF/A, derived into one with a declared tool. The plain
/// PDF/A-4 profile states the same rule under its own identifier; 4f and 4e lift it outright and
/// need no remedy at all.
const DERIVABLE: [&str; 2] = [
    "embedded-files/embedded-file-is-itself-pdfa",
    "embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile",
];

/// The one requirement a built `preserve` may answer by fetching what the file points at.
///
/// ISO 19005-2 section 6.1.7.1 and ISO 19005-4 section 6.1.6.1 forbid the keys that put a
/// stream's data outside the file, and `doc/adr/1199` built the embedding for the bytes a caller
/// can resolve: §7.11.2's plain file name beside the document, which the command-line program
/// reads under `doc/adr/1155`'s rule. What is left is §7.11.5's `/FS` `/URL`, which every corpus
/// witness turns out to be — and fetching one is a network operation this program does not have
/// and `CLAUDE.md` principle 3 will not acquire. So it is the **operator's** tool, declared and
/// run under the operator's own trust, and what reaches this conversion is the bytes it returned
/// (`doc/adr/1209`).
const FETCHABLE: [&str; 1] = ["file-structure/no-external-stream-data"];

/// Why a `preserve` at the external-data site needs a tool.
const FETCHING_NEEDS_A_TOOL: &str = "the data this stream keeps outside the file is not in the \
     document, so preserving it means somebody fetching it. This program opens no path but the \
     one --resolve-external-data reads — a plain file name beside the document itself \
     (doc/adr/1155) — and it opens no network connection at all, so a stream naming a URL or a \
     path of several components is answered by a program you declare: name the tool (`tool = \
     \"<name>\"` and a [tool.<name>] block whose program reads the file specification on \
     standard input and writes the bytes back)";

/// Why `on-failure` at a built `preserve` by fetched file takes only `stop` this version.
const ONLY_STOP_WHEN_NOTHING_WAS_FETCHED: &str = "the only on-failure this version carries out \
     is `stop`: a stream whose data nobody fetched leaves its requirement refused with the \
     sentence it already carries. The alternatives would be writing an empty stream or dropping \
     one, and both put a document in an archive claiming to hold bytes it does not";

/// Why a `derive` at an embedded-file site needs a tool that makes a PDF.
const WANTS_A_PDF: &str = "the requirement it answers is that the embedded file itself conform to \
     a part of ISO 19005, so the only artefact that can answer it is a PDF: declare the tool with \
     expects = \"application/pdf\"";

/// Why `on-failure` at a built `derive` site takes only `stop` this version.
const ONLY_STOP_ON_FAILURE: &str = "the only on-failure this version carries out at a derive \
     is `stop`. The attachment's removal is built — --authorise embedded-file takes it for every \
     attachment the requirement names, and a preserve by appended page takes it, with on-failure \
     = \"discard\", for the one attachment no page can carry (doc/adr/2536) — but a derive whose \
     tool fails does not fall back to it in this version";

/// Why `on-failure` at a `preserve` by appended page takes only `stop` this version.
///
/// The rows whose outcome is per object — the embedded-file rows and the forbidden-annotation
/// rows — also take `discard`, for the one object no page can carry; this is the sentence for a
/// row whose preservation is one composition.
const ONLY_STOP_WHEN_A_PAGE_CANNOT_BE_COMPOSED: &str = "the only on-failure this version carries \
     out at this row is `stop`: a preservation this converter cannot compose leaves the \
     requirement refused with the composition's own reason, which says what stopped it. Falling \
     back to `discard` would quietly lose the very content the remedy was named to keep, which is \
     the one outcome an operator choosing `preserve` has ruled out";

/// Why `unlisted` at a built `supply` site takes no other word.
const ONLY_STOP_UNLISTED: &str = "a subject your table does not name takes `stop`, which leaves its \
     requirement refused, and at embedded-files/associated-file-media-type also `discard`, which \
     writes ISO 32000-2 \u{a7}14.13.2's application/octet-stream for a type nobody knows. Any other \
     value would be a guess, the one thing `supply` exists to avoid";

/// The requirements a built `supply` may name.
///
/// `doc/pdf-a-mitigations.md` section 11's `embedded-files/associated-file-media-type`, which its own
/// entry calls "a good test of the owner's question" and says passes cleanly: the operator needs to
/// know what their own attachments are, types nothing about any individual document, and can read
/// the cost in one line — *the archive asserts these media types on our authority*. Beside it,
/// [`Supplied`]'s two choices among a file's own disagreeing statements: which definition of an
/// ink, and which statement of a `CMap`'s writing mode. Last, the label an optional content
/// configuration states none of, which `doc/pdf-a-mitigations.md` section 12 makes the operator's
/// to write (`doc/adr/1952`), the text an ICC profile's missing description or copyright tag
/// states (`doc/adr/1990`), the language a malformed `/Lang` states (`doc/adr/2066`), and the
/// description a structure field its type left out is given (`doc/adr/2082`).
const SUPPLIABLE: [&str; 10] = [
    "embedded-files/associated-file-media-type",
    "graphics/separations-of-one-name-agree",
    "fonts/embedded-cmap-states-its-own-write-mode",
    "optional-content/configuration-names",
    super::icc::SITE,
    super::icc::SITE_FOUR,
    super::roles::SITE,
    super::languages::CATALOG_SITE,
    super::languages::MARKED_SITE,
    super::prepare::FIELDS_SITE,
];

/// One remedy configuration, read from a file and validated against a target.
///
/// The two things a conversion consumes are [`Self::authorisations`] and [`Self::departures`]; the
/// rest is what the report tells the operator about answers this round could not yet act on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Configuration {
    /// The profile's own name, where the file is a shipped profile (`[profile] name`).
    pub name: Option<String>,
    /// The profile's one sentence about itself (`[profile] sentence`), which is what a window
    /// offering the profile says beside its name (ADR 1966).
    pub sentence: Option<String>,
    /// `[profile] press` — the operator's CMYK press, as the path the file wrote, which the caller
    /// resolves against the file's own directory and reads (`doc/adr/2704`).
    ///
    /// Held as text because this crate opens no path (RFC 0002 section 5): the face converting
    /// reads the profile and hands its bytes to [`super::configured_press`], which holds it to the
    /// target. It stands in for the CMYK press this program ships, and only there
    /// (`doc/adr/2705`).
    pub press: Option<String>,
    /// `[profile] or-else-to` — the target to convert to where this one refuses, which the face
    /// reads as it reads the verb's `--or-else-to` (ADR 9016, amending ADR 2498's R06b). `None`
    /// where the file names none, or names the very target it was read for: a second try there
    /// would refuse the same way, and a profile works with all six targets, so the key is no error
    /// at its own target. It is the profile's stance that a lower level is acceptable where the one
    /// asked for refuses, as ISO 19005-2's Level A refused for want of a structure tree, which this
    /// converter never invents, leaves Level U or B open.
    pub fallback: Option<Target>,
    /// `[profile] unopenable-source` — whether a file nobody can open is given the PDF/A-4f
    /// envelope [`crate::Envelope`] describes, as a caller that knows the file's name asks for it
    /// ([`super::ArchivePlan::envelope`], ADR 10022).
    pub envelope: bool,
    /// Every site the file named that answers this target, with the remedy it chose and its keys.
    ///
    /// One row per site: a qualified row wins its site over the unqualified default, whichever
    /// order the file wrote the two in, and the rest of the order is the file's.
    sites: Vec<Row>,
    /// Every external program the file declares, by the name a site references it under.
    tools: BTreeMap<String, Tool>,
    /// The departures the file states.
    pub departures: Vec<Departure>,
    /// Per-annotation flag answers; absent unless this site has explicit shape rows.
    pub annotation_flags: Option<AnnotationFlagAnswers>,
    /// `[profile] recovered-structure` — whether a document the verb declines as a source for
    /// stating no page tree is written out as the structure this viewer recovered, under the loss
    /// [`Loss::RecoveredStructure`]. It is no site's key because no requirement of the table
    /// declines: the refusal comes from the source's structure, before any site is asked
    /// (`doc/adr/2502`). `discard` takes the loss, `append-statement` takes it and states the
    /// structure on the appended page as well (`doc/adr/2669`), and anything else leaves the
    /// refusal in place.
    recovered_structure: StructureLoss,
    /// `[profile] page-not-held` — whether a rebuilt structure may hold fewer pages than the source
    /// states, under the loss [`Loss::PageNotHeld`], the two counts written into the report. Like
    /// `recovered-structure` it is no site's key, and it is asked only of a source that is rebuilt
    /// (`doc/questions/A727`, `doc/adr/2596`). `discard` takes the loss, `append-statement` takes it
    /// and states it on the appended page as well, and anything else leaves the refusal in place.
    page_not_held: StructureLoss,
    /// `[profile] tagging-of-preserved-marks` — whether a tagged document's annotation marks kept on
    /// an appended page may stand outside its structure tree, under the loss
    /// [`Loss::TaggingOfPreservedMarks`]. No site's key, because the condition is the document's
    /// structure tree and every row whose `preserve` appends marks meets it alike
    /// (`doc/questions/A1011`, `doc/adr/3509`). `discard` takes the loss, `append-statement` takes
    /// it and lists each annotation on the appended statement page as well (`doc/adr/3518`), and
    /// anything else leaves the refusal in place; Level A keeps it whatever the profile says.
    tagging_of_preserved_marks: StructureLoss,
    /// `[profile] unmapped-structure-type` — whether a PDF 2.0 source written at PDF/A-2 may keep
    /// an element no mapping brings to a type ISO 32000-1 defines, under the loss
    /// [`Loss::UnmappedStructureType`] (ADR 4815). No site's key, because the loss is the header
    /// rewrite's and every structure element alike meets it. `discard` takes it, named per type
    /// in the report and the file's history; `append-statement` takes it and lists each type on
    /// the appended statement page as well (ADR 4942); anything else leaves the refusal in place.
    unmapped_structure_type: StructureLoss,
    /// `[profile] program-redrawn` — whether a font no rewrite of its own program brings to
    /// ISO 19005 may be written with one built from the outlines the window drew, under the loss
    /// [`Loss::ProgramRedrawn`] (ADR 9901, ADR 9921). No site's key, because the one act answers
    /// whichever row of the font's failed, and a row answered `stop` keeps its refusal. `discard`
    /// takes the loss, `append-statement` takes it and names each font on the appended page, and
    /// anything else leaves the refusal.
    program_redrawn: StructureLoss,
    /// `[profile] picture-incomplete` — whether a page this reader draws in part may be kept as the
    /// picture of what it draws, the loss [`Loss::PictureIncomplete`] (ADR 9980). No site's key,
    /// because one picture answers whichever row asked for it.
    picture_incomplete: StructureLoss,
    /// `[profile] document-as-images` — whether a document nothing else brings to its target may be
    /// written as a new file of one picture a page, the loss [`Loss::DocumentAsImages`] (ADR 11577).
    /// No site's key, because it is asked where every site's answers together made no file.
    document_as_images: StructureLoss,
    /// `[profile] associated-file-relationship` — whether a PDF 2.0 source written at PDF/A-2 may
    /// keep its associated files' `/AF`, `/AFRelationship` and `/Thumb` under the loss
    /// [`Loss::AssociatedFileRelationship`] (Q2332, ADR 7029). No site's key, for
    /// `unmapped-structure-type`'s reason: the loss is the header rewrite's. `discard` takes it,
    /// named in the report and the file's history, which is all the owner's answer asks.
    associated_file_relationship: bool,
    /// `[profile] later-construct` — whether a PDF 2.0 source written at PDF/A-2 may keep a key
    /// ISO 32000-1 does not define and no other answer reaches, under the loss
    /// [`Loss::LaterConstruct`] (ADR 11581). `discard` takes it; no appended page states it.
    later_construct: bool,
    /// `[profile] base`, and the sites read from it (`doc/rfc/0014` section 6).
    inherited: Option<Inherited>,
}

/// The bounded Table 167 flag shapes, answered independently within one document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnnotationFlagAnswers {
    /// `Hidden` or `NoView`, with `Invisible` clear: not drawn at rest. `ToggleNoView` beside
    /// either shows the annotation at most under the pointer, which is no more than nothing at rest.
    pub hidden: Kind,
    /// Missing Print alone, with all four forbidden flags clear.
    pub visible: Kind,
    /// `ToggleNoView` with `Hidden`, `Invisible` and `NoView` clear: drawn at rest, hidden only
    /// under the pointer or while selected, whatever `Print` says (ADRs 8677, 9872). `None` where
    /// no row names the shape, which leaves it to [`Self::rest`].
    pub hover: Option<Kind>,
    /// `NoView` and `Print` set and `Hidden` clear: kept off the screen and printed (ADR 9848).
    /// `None` where no row names the shape, which leaves it where [`Self::hidden`] has it.
    pub on_screen: Option<Kind>,
    /// Whether a row names `hidden-at-rest` or `visible-nonprinting`. Where none does, the
    /// population the two shapes above leave is answered by the site's one remedy, site-wide,
    /// exactly as it is with no shape row at all (ADR 8677).
    pub by_shape: bool,
    /// The site's own remedy, which answers what no shape is named for: flags outside every shape,
    /// and a value that is no flags at all. `stop` refuses them; `preserve` keeps them with
    /// section 6.3.2's flags; `discard` removes them with the
    /// annotations a shape discards, so naming a shape to keep never costs a document the
    /// conversion the site's `discard` gave it (ADR 9848).
    pub rest: Kind,
}

impl AnnotationFlagAnswers {
    /// The configured answer, or no answer for a flag combination outside these shapes.
    pub(super) fn for_flags(self, flags: i64) -> Option<Kind> {
        if super::in_place::hidden_on_hover(flags) {
            self.hover
        } else if super::in_place::hidden_on_screen(flags) && self.on_screen.is_some() {
            self.on_screen
        } else if flags < 0 || flags & (1 << 0) != 0 {
            None
        } else if flags & ((1 << 1) | (1 << 5)) != 0 {
            Some(self.hidden)
        } else if flags & (1 << 2) == 0 {
            Some(self.visible)
        } else {
            None
        }
    }

    /// The answers left once [`super::in_place::split_on_screen`] has taken what `hidden-on-screen`
    /// keeps: an annotation of that shape still in the population stayed with a popup or a parent
    /// that leaves, so it has the answer it has where no row names the shape (ADR 9848).
    pub(super) fn after_the_split(self) -> Self {
        Self {
            on_screen: self.on_screen.filter(|answer| *answer != Kind::Preserve),
            ..self
        }
    }

    /// The answers a configuration with no `hidden-on-screen` row gives, which take back what that
    /// row kept where the file's history will not name it (ADR 9848).
    pub(super) fn with_no_row_for_the_screen(self) -> Self {
        Self {
            on_screen: None,
            ..self
        }
    }

    /// Whether every annotation of the population needs an answer of its own, because the site's
    /// one remedy is not what some shape is answered with: a site that discards takes what its
    /// shapes discard and leaves what they keep, and one that keeps or stops can remove nothing.
    pub(super) fn partitions(self) -> bool {
        let removes = |shape| shape == Some(Kind::Discard);
        self.rest != Kind::Discard
            && (self.by_shape || removes(self.hover) || removes(self.on_screen))
    }
}

/// One `[site."…"]` table, read.
///
/// The site-specific keys live here rather than in five parallel maps because
/// `doc/rfc/0007` section 3 makes them a property of the site: a reader that split them would have
/// to put them back together to answer any question about one row.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one key or one step word of the file — fresh-packet, construct, source, \
              append-statement — and they vary independently, so folding them into one state \
              would invent a structure the format does not have"
)]
struct Row {
    /// The requirement identifier.
    site: String,
    /// The remedy word.
    remedy: Kind,
    /// The `[tool.…]` block this row references, where it references one.
    tool: Option<String>,
    /// The second step: `on-failure`, or `try`'s second admitted step. `stop` where there is none.
    on_failure: Kind,
    /// Whether the row's `discard` step is `append-statement`: the loss taken as `discard` takes
    /// it, then stated on a page appended to the document (`doc/rfc/0014` section 4, `A706`).
    states_the_loss: bool,
    /// `try`'s steps as the file wrote them, until `steps::resolved` makes them the fields
    /// above; empty for a row stating `remedy`.
    steps: Vec<String>,
    /// The steps of `try` this target does not admit, each with the sentence it was passed over
    /// for.
    skipped: Vec<(String, &'static str)>,
    /// The losses of the site the row admits one by one, `try`'s `discard:<loss>` steps.
    named: Losses,
    /// Whether a page this site fails on is kept as a picture where nothing before it answered,
    /// `try`'s `picture:page` step.
    pictured: bool,
    /// Whether the file's own word at the site is `stop`, written or by naming no remedy. A `try`
    /// list this target does not ask, or passes over whole, stops and says no such thing.
    says_stop: bool,
    /// `placement` — which of `preserve`'s two mechanisms, where the row is a `preserve`.
    placement: Option<Placement>,
    /// `original` — what becomes of the packet a fresh one replaces, at the three packet sites.
    original: Option<Original>,
    /// `fresh-packet` — whether a conforming packet is composed in place of the unreadable one.
    fresh_packet: bool,
    /// `undeterminable` — what happens to a property whose value type the packet does not show.
    undeterminable: Kind,
    /// `media-types`, the `supply` table this version reads.
    media_types: Vec<(String, String)>,
    /// `unlisted` — what happens to a subject the supplied table does not name.
    unlisted: Kind,
    /// `unmapped` — what happens to a `/Info` key Table 349 names no XMP counterpart for.
    unmapped: Unmapped,
    /// `unreadable` — what happens to a `/Info` value not of the form its key's row states.
    unreadable: Kind,
    /// `disagreeing` — what happens to a packet's `xmp:ModifyDate` naming another instant than
    /// the kept `/ModDate`.
    disagreeing: Kind,
    /// `keep-xfa` — whether the `/XFA` resource stays in the archive as an embedded file.
    keep_xfa: Option<Placement>,
    /// `keep-media` — whether a removed Screen or Movie annotation's clip stays as an embedded
    /// file.
    keep_media: Option<Placement>,
    /// `attached-pdf = "convert"` — whether an attached PDF is kept as a file, converted.
    converts_attached_pdfs: bool,
    /// `as = "xfdf"` — whether a removed widget or field action leaves the form's values behind
    /// as an XFDF file ([`PRESERVABLE_AS_XFDF`]).
    as_xfdf: bool,
    /// `keep = "attach"` at a transfer-function row — whether the functions its removal takes
    /// stay in the archive as a file ([`preserves_the_transfer_functions`]).
    keep_transfer: bool,
    /// `evidence` at a transfer-function row — when the limits document's section 4.8 comparison
    /// names a page ([`Preservation::transfer_evidence`]).
    transfer_evidence: Option<TransferEvidence>,
    /// `keep = "attach"` at one of the three halftone rows — whether what its removal takes stays
    /// in the archive as a file ([`preserves_the_halftones`]).
    keep_halftones: bool,
    /// `winner` — which of a colourant's disagreeing definitions the archive keeps.
    winner: Option<Winner>,
    /// `write-mode` — which of an embedded `CMap`'s two write-mode statements stands.
    write_mode: Option<WriteModeSource>,
    /// `name-template` — the label an optional content configuration stating none is given.
    name_template: Option<String>,
    /// `repeated-name-template` — the label one repeating another's name is given.
    repeated_name_template: Option<String>,
    /// `description` and `copyright` — the text an ICC profile's missing tag states.
    profile_text: (Option<String>, Option<String>),
    /// `role-map` — the standard structure type each non-standard one is mapped to.
    role_map: Vec<(String, String)>,
    /// `role-map-preset` — a role map named by one word (ADR 6199).
    role_map_preset: Option<RoleMapPreset>,
    /// `language` — the tag a `/Lang` that is not a language identifier is made to state.
    language: Option<String>,
    /// `field-descriptions` — the sentence each named structure field's description states.
    field_descriptions: Vec<(String, String)>,
    /// `construct` — whether the field appearances a removed `/NeedAppearances` asked for are
    /// built first. `true` where the row states none, which is the catalogue's *owed, not
    /// optional*.
    construct: bool,
    /// `dynamic` — what happens at `forms/no-xfa-key` to a form the document says is dynamic.
    dynamic: Kind,
    /// `text-as-image` — whether `fonts/font-programs-embedded` may photograph a page whose
    /// text no reader can extract, whatever the row's remedy says of the site's other losses
    /// (`doc/adr/2394`).
    text_as_image: Kind,
    /// `glyphs-from-to-unicode` — whether `fonts/font-programs-embedded` may embed an
    /// `Adobe-Identity` font with the glyphs its `/ToUnicode` chose, whatever the row's remedy says
    /// of the site's other losses (owner answer A832, `doc/adr/2829`).
    glyphs_from_to_unicode: Kind,
    /// `unreadable-program` — whether `fonts/font-programs-embedded` may embed a font this viewer
    /// drew as nothing, its program unreadable and no substitute reached, with a program that draws
    /// that nothing, whatever the row's remedy says of the site's other losses (`doc/adr/2830`,
    /// `doc/adr/2870`).
    unreadable_program: Kind,
    /// `source = "shipped-cmaps"` — a `CMap` is embedded from the published set (`doc/adr/1286`).
    shipped_cmaps: bool,
    /// `record` naming `"page"` at a [`CLAIMS_RECORDED`] site: the claim the removal keeps is
    /// written on the statement page as well (`doc/adr/9062`, ADR 9134).
    claim_on_page: bool,
    /// `record` naming `"history"` at [`SIGNATURES_RECORDED`] or [`PERMISSIONS_RECORDED`]: what
    /// each signature stated, or each handler removed, is written into the output's `xmpMM:History`
    /// (ADR 9134, ADR 9167).
    claim_in_history: bool,
    /// `attach-source = true` at either site's `preserve`: the source is attached whole (ADR 9166,
    /// ADR 9167).
    attach_source: bool,
    /// The 1-based line its header sits on, for an error a person can find.
    line: usize,
}

/// The `annotations/printable-and-visible` shape a qualified row answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FlagShape {
    /// `hidden-at-rest`.
    HiddenAtRest,
    /// `visible-nonprinting`.
    VisibleNonprinting,
    /// `hidden-on-hover` (ADR 8677).
    HiddenOnHover,
    /// `hidden-on-screen` (ADR 9848).
    HiddenOnScreen,
}

/// The per-shape answers the qualified rows give, each unnamed shape taking the site's own remedy;
/// `None` where no row names a shape.
fn flag_answers(
    flag_shapes: Vec<(FlagShape, Row)>,
    sites: &[Row],
) -> Option<AnnotationFlagAnswers> {
    if flag_shapes.is_empty() {
        return None;
    }
    let fallback = sites
        .iter()
        .find(|row| row.site == super::in_place::PRINTABLE_AND_VISIBLE)
        .map_or(Kind::Stop, |row| row.remedy);
    let mut answers = AnnotationFlagAnswers {
        hidden: fallback,
        visible: fallback,
        hover: None,
        on_screen: None,
        by_shape: false,
        rest: fallback,
    };
    for (shape, row) in flag_shapes {
        match shape {
            FlagShape::HiddenAtRest => answers.hidden = row.remedy,
            FlagShape::VisibleNonprinting => answers.visible = row.remedy,
            FlagShape::HiddenOnHover => answers.hover = Some(row.remedy),
            FlagShape::HiddenOnScreen => answers.on_screen = Some(row.remedy),
        }
        answers.by_shape |= matches!(
            shape,
            FlagShape::HiddenAtRest | FlagShape::VisibleNonprinting
        );
    }
    Some(answers)
}

/// Reads the bounded object qualifier without turning it into a site-wide permission.
///
/// The site's own row beside the shapes may state its loss (`try = ["append-statement", …]`): the
/// page then names what that row removed and nothing a shape kept (ADR 9872).
fn flag_shape(
    tbl: &toml::Table,
    row: &Row,
    tables: &[toml::Table],
) -> Result<Option<FlagShape>, ConfigError> {
    let shaped = row.site == super::in_place::PRINTABLE_AND_VISIBLE
        && tables.iter().any(|candidate| {
            candidate.path.get(1) == Some(&row.site)
                && candidate.path.get(2).is_some_and(|key| key == "shape")
        });
    if !shaped {
        return Ok(None);
    }
    let names_a_shape = tbl.path.get(2).is_some_and(|key| key == "shape");
    // Asked before `try` is resolved, so the list is read off the steps the file wrote.
    let states = row.states_the_loss
        || row
            .steps
            .first()
            .is_some_and(|step| step == steps::APPEND_STATEMENT);
    if !names_a_shape && states {
        return Ok(None);
    }
    if !matches!(row.remedy, Kind::Stop | Kind::Discard | Kind::Preserve)
        || row.on_failure != Kind::Stop
        || tbl
            .entries
            .iter()
            .any(|entry| !matches!(entry.key.as_str(), "remedy" | "on-failure"))
    {
        return Err(ConfigError::WrongValue {
            line: tbl.line,
            site: row.site.clone(),
            key: "shape".to_owned(),
            wanted: "only remedy stop, discard or preserve, with on-failure stop",
            found: "an unsupported flag-shape option",
        });
    }
    match qualifier(tbl, &row.site)? {
        Qualifier::Shape("hidden-at-rest") => Ok(Some(FlagShape::HiddenAtRest)),
        Qualifier::Shape("visible-nonprinting") => Ok(Some(FlagShape::VisibleNonprinting)),
        Qualifier::Shape(super::in_place::HIDDEN_ON_HOVER) => Ok(Some(FlagShape::HiddenOnHover)),
        Qualifier::Shape(super::in_place::HIDDEN_ON_SCREEN) => Ok(Some(FlagShape::HiddenOnScreen)),
        Qualifier::Shape(shape) => Err(ConfigError::UnknownShapeQualifier {
            line: tbl.line,
            site: row.site.clone(),
            qualifier: shape.to_owned(),
            shapes: shape_names(&row.site),
        }),
        _ => Ok(None),
    }
}

impl Configuration {
    /// Reads and validates a configuration against the target it will be used for.
    ///
    /// # Errors
    ///
    /// [`ConfigError`], naming the line and what was wrong. A site the target does not bind is not
    /// an error — the refusal never arises, so the answer is never consulted (a profile works with
    /// all six targets for exactly this reason) — but a site no requirement is called, a remedy
    /// outside the vocabulary, and an `on-failure` chain are all stated rather than ignored.
    pub fn read(text: &str, target: Target) -> Result<Self, ConfigError> {
        let tables = toml::parse(text).map_err(|error| ConfigError::Toml(error.to_string()))?;
        // `doc/rfc/0014` section 6: the base's tables are folded in before anything is checked,
        // so the merged file is held to the target by exactly the reader a single file is.
        let (tables, inherited) = super::base::inherit(tables)?;
        let requirements: BTreeSet<&'static str> = table::requirements()
            .map(|requirement| requirement.id)
            .collect();
        let mut name = None;
        let mut sentence = None;
        let mut press = None;
        let mut fallback = None;
        let mut envelope = false;
        let mut losses = ProfileLosses::default();
        let mut sites: Vec<Row> = Vec::new();
        let mut applicable: Vec<(bool, Row)> = Vec::new();
        let mut flag_shapes = Vec::new();
        let mut seen_sites: BTreeSet<String> = BTreeSet::new();
        let mut departures = Vec::new();
        let mut tools: BTreeMap<String, Tool> = BTreeMap::new();
        for tbl in &tables {
            match tbl.path.first().map(String::as_str) {
                Some("profile") => {
                    name = tbl.get("name").and_then(Value::as_text).map(str::to_owned);
                    sentence = tbl
                        .get("sentence")
                        .and_then(Value::as_text)
                        .map(str::to_owned);
                    losses = ProfileLosses::read(tbl);
                    losses.associated_file_relationship = kept_key(tbl, ASSOCIATED_FILE)?;
                    losses.later_construct = kept_key(tbl, LATER_CONSTRUCT)?;
                    check_profile_default(tbl)?;
                    press = press_key(tbl)?.map(|path| (path, tbl.line));
                    fallback = fallback_key(tbl)?.filter(|second| *second != target);
                    envelope = envelope_key(tbl)?;
                }
                Some("site") => {
                    let site = site_identifier(tbl, &requirements)?;
                    check_fallback(tbl, &site)?;
                    check_qualifier(tbl, &site)?;
                    check_key_shapes(tbl, &site)?;
                    let row = steps::site_row(tbl, site)?;
                    // The target qualifier decides *whether this row applies* to the conversion:
                    // an unqualified row is the default, a qualified one wins for its target. A
                    // row for another target is read (and validated) but does not answer here.
                    //
                    // **Collected rather than pushed**, because *wins* is a property of the row
                    // and not of where in the file it was written: a profile stating the
                    // unqualified row first and the qualified one under it means the same thing
                    // as one written the other way round, and a first-past-the-post reader made
                    // the second row dead text.
                    if let Some(shape) = flag_shape(tbl, &row, &tables)? {
                        flag_shapes.push((shape, row));
                    } else if applies_to(tbl, target) {
                        applicable.push((
                            !matches!(qualifier(tbl, &row.site), Ok(Qualifier::None)),
                            row,
                        ));
                    }
                }
                Some("depart") => {
                    if let Some(departure) = departure(tbl, target)? {
                        departures.push(departure);
                    }
                }
                Some("tool") => {
                    let declared = declared_tool(tbl)?;
                    tools.insert(declared.name.clone(), declared);
                }
                _ => {}
            }
        }
        // Qualified rows first, so that one wins its site whatever order the file wrote them in;
        // then the defaults, for every site no qualified row answered.
        for wanted in [true, false] {
            for (qualified, row) in &applicable {
                if *qualified == wanted && seen_sites.insert(row.site.clone()) {
                    sites.push(row.clone());
                }
            }
        }
        // `try` is resolved once every `[tool.…]` block has been read, for `check_rows`'s own
        // reason: whether a step is admitted cannot depend on where in the file a tool is declared.
        steps::resolve_all(&mut sites, &tools, target)?;
        check_rows(&sites, &tools, target)?;
        let annotation_flags = flag_answers(flag_shapes, &sites);
        let read = Self {
            name,
            sentence,
            press: press.as_ref().map(|(path, _)| path.clone()),
            fallback,
            envelope,
            sites,
            tools,
            departures,
            annotation_flags,
            recovered_structure: losses.recovered_structure,
            page_not_held: losses.page_not_held,
            tagging_of_preserved_marks: losses.tagging_of_preserved_marks,
            unmapped_structure_type: losses.unmapped_structure_type,
            program_redrawn: losses.program_redrawn,
            picture_incomplete: losses.picture_incomplete,
            document_as_images: losses.document_as_images,
            associated_file_relationship: losses.associated_file_relationship,
            later_construct: losses.later_construct,
            inherited,
        };
        press_is_assumed(&read, press.map(|(_, line)| line), target)?;
        Ok(read)
    }

    /// The shipped profile `[profile] base` names, where the file names one.
    #[must_use]
    pub fn base(&self) -> Option<&str> {
        self.inherited
            .as_ref()
            .map(|inherited| inherited.base.as_str())
    }

    /// What a face says where `[profile] base` gives a shipped profile a name it no longer has
    /// ([`crate::profiles::renamed`], ADR 9845).
    #[must_use]
    pub fn renamed(&self) -> Option<String> {
        crate::profiles::renamed(&self.inherited.as_ref()?.stated)
    }

    /// Every site that answers this target, with its remedy and the file it was read from.
    ///
    /// `doc/rfc/0014` section 6's listing: a site is *this file*'s or *from `<base>`*, so an
    /// operator reading `--remedy-sites` sees which answers are theirs.
    #[must_use]
    pub fn answered(&self) -> Vec<(String, Kind, ReadFrom)> {
        self.sites
            .iter()
            .map(|row| {
                let origin = match &self.inherited {
                    Some(inherited) if inherited.sites.contains(&row.site) => {
                        ReadFrom::Base(inherited.base.clone())
                    }
                    _ => ReadFrom::ThisFile,
                };
                (row.site.clone(), row.remedy, origin)
            })
            .collect()
    }

    /// Every step of a `try` list this target does not admit, with the sentence it was passed
    /// over for — `doc/rfc/0014` section 3's *the listing says so*.
    #[must_use]
    pub fn skipped(&self) -> Vec<Skipped> {
        self.sites
            .iter()
            .flat_map(|row| {
                row.skipped.iter().map(|(step, why)| Skipped {
                    site: row.site.clone(),
                    step: step.clone(),
                    why,
                })
            })
            .collect()
    }

    /// What this configuration answers site by site: the losses each site's own answer admits, and
    /// the sites it answers `stop` though the decision table costs each a loss (ADR 9554, ADR 9869).
    ///
    /// `doc/rfc/0007` section 1 makes a remedy the operator's answer about that site, and about no
    /// other. A site one loss of which is admitted apart from its remedy, or that keeps its page as
    /// a picture, stops for the rest and is no stop; neither is a site answered by annotation flag
    /// shapes.
    #[must_use]
    pub fn stopped(&self, target: Target) -> SiteAnswers {
        let losses = loss_sites();
        let mut answers = SiteAnswers::default();
        for row in &self.sites {
            if !requirement_binds(&row.site, target) {
                continue;
            }
            let admitted = admitted_by(row, &losses);
            answers.admit(&row.site, admitted);
            if row.remedy == Kind::Stop
                && admitted.is_empty()
                && !(row.site == super::in_place::PRINTABLE_AND_VISIBLE
                    && self.annotation_flags.is_some())
                // A row of a font's stops the font's redrawing whether or not a rewrite there costs
                // a loss (ADR 9921).
                && (losses.contains_key(row.site.as_str()) || super::redrawn::answers(&row.site))
            {
                answers.stop(&row.site);
            }
        }
        answers
    }

    /// Every loss this configuration admits at some site or for the document, as the command line's
    /// `--authorise` would state them.
    ///
    /// **A listing, and not what a conversion under the configuration asks**: that is
    /// [`Self::everywhere`] and [`Self::stopped`], which keep each answer at its own site.
    #[must_use]
    pub fn authorisations(&self, target: Target) -> Authorisations {
        self.stopped(target)
            .iter()
            .fold(self.everywhere(), |held, (_, losses)| held.with(losses))
    }

    /// The losses this configuration accepts for the document rather than at a site.
    ///
    /// The ones `[profile]` states by name belong to no site, because the refusals they lift are
    /// the source's and not a row's. `ASKED_AT_EVERY_TARGET`'s are asked by the conversion itself
    /// and once, whichever row states them.
    #[must_use]
    pub fn everywhere(&self) -> Authorisations {
        let losses = loss_sites();
        let mut authorised = Authorisations::default();
        for row in &self.sites {
            let admitted = admitted_by(row, &losses);
            for loss in ASKED_AT_EVERY_TARGET {
                if admitted.contains(loss) {
                    authorised.authorise(loss);
                }
            }
        }
        // The two losses that belong to no site: the refusals they lift are the source's, not a
        // row's (`doc/adr/2502`, `doc/adr/2596`).
        if self.recovered_structure != StructureLoss::Refused {
            authorised.authorise(Loss::RecoveredStructure);
            authorised.recovered_structure_stated =
                self.recovered_structure == StructureLoss::Stated;
        }
        if self.page_not_held != StructureLoss::Refused {
            authorised.authorise(Loss::PageNotHeld);
            authorised.page_not_held_stated = self.page_not_held == StructureLoss::Stated;
        }
        // A third that belongs to no site: the condition is the document's structure tree, and
        // the target's level is asked where the marks are placed (`doc/adr/3509`).
        if self.tagging_of_preserved_marks != StructureLoss::Refused {
            authorised.authorise(Loss::TaggingOfPreservedMarks);
            authorised.tagging_of_preserved_marks_stated =
                self.tagging_of_preserved_marks == StructureLoss::Stated;
        }
        // A fourth: the header rewrite's, at 2b and 2u; level A refuses it whatever this says
        // (ADR 4815, ADR 4919).
        if self.unmapped_structure_type != StructureLoss::Refused {
            authorised.authorise(Loss::UnmappedStructureType);
            authorised.unmapped_structure_type_stated =
                self.unmapped_structure_type == StructureLoss::Stated;
        }
        // The fonts', which any row of theirs may ask for (ADR 9921).
        if self.picture_incomplete != StructureLoss::Refused {
            authorised.authorise(Loss::PictureIncomplete);
            authorised.picture_incomplete_stated = self.picture_incomplete == StructureLoss::Stated;
        }
        // The last step of them all (ADR 11577).
        if self.document_as_images != StructureLoss::Refused {
            authorised.authorise(Loss::DocumentAsImages);
            authorised.document_as_images_stated = self.document_as_images == StructureLoss::Stated;
        }
        if self.program_redrawn != StructureLoss::Refused {
            authorised.authorise(Loss::ProgramRedrawn);
            authorised.program_redrawn_stated = self.program_redrawn == StructureLoss::Stated;
        }
        // A fifth, the header rewrite's too, at every level of part 2 (ADR 7029).
        if self.later_construct {
            authorised.authorise(Loss::LaterConstruct);
        }
        if self.associated_file_relationship {
            authorised.authorise(Loss::AssociatedFileRelationship);
        }
        // A sixth, the operator's own: a press is named only to stand where this renderer's inks
        // would, so naming one takes the loss, and only a `stop` at its row says otherwise
        // (`doc/adr/9846`).
        let stops_at_the_press = self
            .sites
            .iter()
            .any(|row| row.site == PRESS_ROW && row.says_stop);
        if self.press.is_some() && !stops_at_the_press {
            authorised.authorise(Loss::PressAssumed);
        }
        authorised
    }

    /// The losses another site's answer admits here though this configuration says nothing of the
    /// site, or stops at it, and which are therefore not taken here (ADR 9869).
    ///
    /// Until an answer belonged to its site, a loss named at one was taken at every other that costs
    /// it, and `discard` at the font row photographed a page for any fault its content held. A file
    /// written against that reads the same and refuses more, so what reads it says which site to
    /// name rather than leave the operator with a refusal alone. A site answered by any other word
    /// is not listed: its answer is the operator's own.
    #[must_use]
    pub fn admitted_only_elsewhere(&self, target: Target) -> Vec<AdmittedElsewhere> {
        let answers = self.stopped(target);
        let row_at = |site: &str| self.sites.iter().find(|row| row.site == site);
        // A picture is lent only by the font row's older spelling: a file that names the step names
        // it where it wants it.
        let lends_pictures = row_at(FONTS_EMBEDDED).is_some_and(|row| !row.pictured)
            && answers.at(FONTS_EMBEDDED).contains(Loss::PageAsImage)
            && super::fonts::Gate::admits(target);
        let mut out = Vec::new();
        for requirement in table::binding(target) {
            let site = requirement.id;
            let row = row_at(site);
            let own = losses_at(site)
                .unwrap_or_default()
                .without(PICTURE)
                .without(losses_of(&ASKED_AT_EVERY_TARGET));
            let mut losses = Losses::default();
            let mut admitted_at: BTreeSet<String> = BTreeSet::new();
            if row.is_none() {
                for loss in own.iter() {
                    let lenders: Vec<&str> = answers.admitting(loss).collect();
                    if !lenders.is_empty() {
                        losses = losses.with(loss);
                        admitted_at.extend(lenders.into_iter().map(str::to_owned));
                    }
                }
            }
            let pictured = lends_pictures
                && site != FONTS_EMBEDDED
                && (super::fenced::PICTURED_BY_THE_FONT_ROW.contains(&site)
                    || answered_beside_a_picture(site))
                && row.is_none_or(|row| row.remedy == Kind::Stop && !row.pictured);
            if pictured {
                admitted_at.insert(FONTS_EMBEDDED.to_owned());
            }
            if !admitted_at.is_empty() {
                out.push(AdmittedElsewhere {
                    site,
                    losses,
                    pictured,
                    stops: row.is_some(),
                    admitted_at: admitted_at.into_iter().collect(),
                });
            }
        }
        out
    }

    /// The sites answered in part, each with the steps that answer it: one named loss of the site,
    /// or its page kept as a picture (`discard:<word>`, `picture:page`).
    #[must_use]
    pub fn answered_in_part(&self) -> Vec<(String, Vec<String>)> {
        self.sites
            .iter()
            .filter(|row| row.answers_in_part())
            .map(|row| {
                let mut words: Vec<String> = row
                    .named
                    .iter()
                    .map(|loss| format!("{}{}", steps::DISCARD_ONE, loss.word()))
                    .collect();
                words.extend(row.pictured.then(|| PICTURE_PAGE.to_owned()));
                (row.site.clone(), words)
            })
            .collect()
    }

    /// The sites whose remedy this round recognised but cannot carry out.
    #[must_use]
    pub fn unbuilt(&self, target: Target) -> Vec<Unbuilt> {
        let losses = loss_sites();
        let mut out = Vec::new();
        for row in &self.sites {
            if row.remedy == Kind::Stop || !requirement_binds(&row.site, target) {
                continue;
            }
            let built = match row.remedy {
                // A `discard` is carried out where the loss table names the site — that is what
                // the word authorises — **and equally where the site's answer needs nothing
                // authorised at all**: a rewrite that loses nothing never stops the conversion,
                // so *do not stop here* is already done and the note saying the site stays
                // refused would be false (`doc/adr/1233`).
                Kind::Discard => {
                    losses.contains_key(row.site.as_str())
                        || decision::answered_without_authorisation(&row.site)
                }
                Kind::Derive => self.derivation(row).is_some(),
                Kind::Supply => supplied(row).is_some(),
                // A `preserve` by appended page is built at the one site `PRESERVABLE_BY_PAGE`
                // names; one by attachment is carried out by the same derivation a `derive` row
                // would be, so it is built wherever that is.
                Kind::Preserve if FETCHABLE.contains(&row.site.as_str()) => {
                    self.resolution(row).is_some()
                }
                // The packet sites state their mechanism in `original` rather than in
                // `placement`, so they are asked first and by their own keys.
                Kind::Preserve if PRESERVABLE_PACKETS.contains(&row.site.as_str()) => {
                    preserves_a_packet(row)
                }
                // **`doc/adr/1233`'s argument, at the one site where `preserve` is what the
                // rewrite already does.** Describing an extension schema keeps every property
                // the packet states, which is what the word asks for, and the conversion writes
                // the container whether or not a configuration names the site — so the note
                // saying the site stays refused would be false. What the row adds is
                // `undeterminable`, which [`Configuration::preservations`] carries.
                Kind::Preserve if DESCRIBABLE.contains(&row.site.as_str()) => true,
                // Keeping the object where it is has no mechanism key to state: the word is the
                // whole of the answer ([`PRESERVABLE_IN_PLACE`]).
                Kind::Preserve if PRESERVABLE_IN_PLACE.contains(&row.site.as_str()) => true,
                // A `CMap` embedded from the published set, which the row asks for by its source.
                Kind::Preserve if row.site == EMBEDDABLE_CMAP => row.shipped_cmaps,
                // The encryption's claim, kept while its enforcement goes: the report and the
                // history are written wherever the loss is taken, and `record` adds the page
                // ([`CLAIM_RECORDED`]).
                Kind::Preserve if CLAIMS_RECORDED.contains(&row.site.as_str()) => true,
                // The permission handlers' record and the source attached (ADR 9167).
                Kind::Preserve if row.site == PERMISSIONS_RECORDED => true,
                // ISO 19005-4 section 6.1.3's two rows: the move is built, and the one answer
                // this version recognises and does not carry out is the container over a
                // namespace no file states ([`UNMAPPED_NEEDS_A_NAMESPACE`]).
                Kind::Preserve if PRESERVABLE_INFORMATION.contains(&row.site.as_str()) => {
                    row.unmapped != Unmapped::ExtensionSchema
                }
                // ISO 19005-2 section 6.4.2's `/XFA`, kept as the XML it is where the target
                // holds a file unchanged. A row that names no `keep-xfa` has asked for a
                // `preserve` with no mechanism at all.
                Kind::Preserve if PRESERVABLE_XFA.contains(&row.site.as_str()) => {
                    row.keep_xfa == Some(Placement::Attach)
                }
                // ISO 19005-4 section 6.4.1's XFDF route, which `as` names ([`PRESERVABLE_AS_XFDF`]).
                Kind::Preserve if row.site == PRESERVABLE_AS_XFDF => row.as_xfdf,
                // The functions kept as a file ([`preserves_the_transfer_functions`]).
                Kind::Preserve if super::transfer::ROWS.contains(&row.site.as_str()) => {
                    preserves_the_transfer_functions(row)
                }
                // What the halftone rows take kept as a file ([`preserves_the_halftones`]).
                Kind::Preserve if super::halftones::ROWS.contains(&row.site.as_str()) => {
                    preserves_the_halftones(row)
                }
                Kind::Preserve => match row.placement {
                    Some(Placement::Append) => PRESERVABLE_BY_PAGE.contains(&row.site.as_str()),
                    Some(Placement::Attach) => self.derivation(row).is_some(),
                    None => false,
                },
                Kind::Stop => false,
            };
            if !built {
                out.push(Unbuilt {
                    site: row.site.clone(),
                    remedy: row.remedy,
                });
            }
        }
        out
    }

    /// Every `derive` remedy this conversion carries out.
    ///
    /// A row naming a site outside `DERIVABLE` is not one: its requirement stays refused with the
    /// sentence it already carries, and [`Self::unbuilt`] names it so the operator sees their
    /// intent was read rather than ignored.
    #[must_use]
    pub fn derivations(&self, target: Target) -> Vec<Derivation> {
        self.sites
            .iter()
            .filter(|row| requirement_binds(&row.site, target))
            .filter_map(|row| self.derivation(row))
            .collect()
    }

    /// Every `preserve` remedy this conversion carries out by fetching what a stream points at.
    ///
    /// A row naming a site outside `FETCHABLE` is not one, and neither is one naming no tool:
    /// its requirement stays refused with the sentence it already carries, and [`Self::unbuilt`]
    /// names it so the operator sees their intent was read rather than ignored.
    #[must_use]
    pub fn resolutions(&self, target: Target) -> Vec<Resolution> {
        self.sites
            .iter()
            .filter(|row| requirement_binds(&row.site, target))
            .filter_map(|row| self.resolution(row))
            .collect()
    }

    /// One row as a built resolution, where it is one.
    fn resolution(&self, row: &Row) -> Option<Resolution> {
        if row.remedy != Kind::Preserve || !FETCHABLE.contains(&row.site.as_str()) {
            return None;
        }
        let tool = self.tools.get(row.tool.as_ref()?)?;
        Some(Resolution {
            site: row.site.clone(),
            tool: tool.clone(),
            on_failure: row.on_failure,
        })
    }

    /// Every `supply` remedy this conversion carries out.
    #[must_use]
    pub fn supplies(&self, target: Target) -> Vec<Supply> {
        self.sites
            .iter()
            .filter(|row| requirement_binds(&row.site, target))
            .filter_map(supplied)
            .collect()
    }

    /// What this configuration answers at ISO 19005's two interactive form sites.
    ///
    /// Two keys rather than two remedy words: at both sites the word is `discard`, and what the
    /// operator is choosing beside it is whether the appearances a removed `/NeedAppearances` was
    /// asking for are built first, and whether a form the *document* says is dynamic may lose its
    /// `/XFA` at all. A row the target does not bind states nothing, so the defaults stand.
    #[must_use]
    pub fn form_answers(&self, target: Target) -> super::FormAnswers {
        let mut answers = super::FormAnswers::default();
        for row in &self.sites {
            if !requirement_binds(&row.site, target) {
                continue;
            }
            match row.site.as_str() {
                "forms/need-appearances-absent-or-false" => {
                    answers.construct_appearances = row.construct;
                }
                // `dynamic = "stop"` is the default and the shipped profiles' word; any other
                // remedy word at that key is the operator saying the removal happens anyway,
                // which is `doc/adr/1257`'s second answer.
                // `preserve` removes it and sets the form's data on a page (ADR 11619).
                "forms/no-xfa-key" => {
                    answers.remove_dynamic_xfa = row.dynamic != Kind::Stop;
                    answers.dynamic_data_as_pages = row.dynamic == Kind::Preserve;
                }
                _ => {}
            }
        }
        answers
    }

    /// Every external program this configuration can run, in name order.
    ///
    /// What a reviewer reads to see the whole of what a configuration may start —
    /// `doc/rfc/0007` section 3's reason for declaring tools once and referencing them by name.
    pub fn tools(&self) -> impl Iterator<Item = &Tool> {
        self.tools.values()
    }

    /// One row as a built derivation, where it is one.
    fn derivation(&self, row: &Row) -> Option<Derivation> {
        if !answers_by_derivation(row) {
            return None;
        }
        // The tool is required of *every* `derive` row by [`ConfigError::DeriveWithoutTool`], so
        // reaching here without one is impossible; the `?` states that rather than asserting it.
        let tool = self.tools.get(row.tool.as_ref()?)?;
        Some(Derivation {
            site: row.site.clone(),
            tool: tool.clone(),
            on_failure: row.on_failure,
            // A `preserve` by attachment is a derivation kept an attachment; a `derive` row
            // states its placement, and one that states none keeps the attachment one.
            placement: if row.remedy == Kind::Derive {
                row.placement.unwrap_or(Placement::Attach)
            } else {
                Placement::Attach
            },
        })
    }

    /// Every `preserve` remedy this conversion carries out by appending pages.
    ///
    /// A row naming a site outside `PRESERVABLE_BY_PAGE`, or one whose mechanism is
    /// [`Placement::Attach`], is not one: the first stays refused with the sentence it carries and
    /// [`Self::unbuilt`] names it, and the second is carried out as a [`Derivation`] instead —
    /// which is `doc/rfc/0007` section 4.6's table read as the two mechanisms it is rather than as
    /// two implementations of one.
    #[must_use]
    pub fn preservations(&self, target: Target) -> Vec<Preservation> {
        self.sites
            .iter()
            // The signatures' row is read at every target, as its loss is asked at every target
            // ([`ASKED_AT_EVERY_TARGET`]): what its `record` keeps is kept wherever the loss is
            // taken (ADR 9134).
            .filter(|row| {
                requirement_binds(&row.site, target)
                    || (row.site == SIGNATURES_RECORDED && keeps_the_claim(row))
            })
            .filter(|row| {
                (row.remedy == Kind::Preserve
                    && row.placement == Some(Placement::Append)
                    && PRESERVABLE_BY_PAGE.contains(&row.site.as_str()))
                    || preserves_a_packet(row)
                    || (row.remedy == Kind::Preserve && DESCRIBABLE.contains(&row.site.as_str()))
                    || (row.remedy == Kind::Preserve
                        && PRESERVABLE_IN_PLACE.contains(&row.site.as_str()))
                    || (row.remedy == Kind::Preserve
                        && row.site == EMBEDDABLE_CMAP
                        && row.shipped_cmaps)
                    || (row.remedy == Kind::Preserve
                        && PRESERVABLE_INFORMATION.contains(&row.site.as_str()))
                    || (row.remedy == Kind::Preserve
                        && PRESERVABLE_XFA.contains(&row.site.as_str())
                        && row.keep_xfa == Some(Placement::Attach))
                    || preserves_as_xfdf(row)
                    || preserves_the_transfer_functions(row)
                    || preserves_the_halftones(row)
                    || (row.remedy == Kind::Discard
                        && row.states_the_loss
                        && (DERIVABLE.contains(&row.site.as_str())
                            || statement_hands_on(&row.site)))
                    || (keeps_the_claim(row)
                        && (row.claim_on_page || row.claim_in_history || row.attach_source))
                    || (row.remedy == Kind::Preserve
                        && row.site == PERMISSIONS_RECORDED
                        && (row.claim_in_history || row.attach_source))
            })
            .map(|row| Preservation {
                site: row.site.clone(),
                by_page: row.remedy == Kind::Preserve
                    && match row.original {
                        // The packet sites say which mechanism in `original`; every other built
                        // `preserve` has one mechanism and says nothing about it here.
                        Some(original) => original.pages_it(),
                        None => {
                            !DESCRIBABLE.contains(&row.site.as_str())
                                && !PRESERVABLE_IN_PLACE.contains(&row.site.as_str())
                                && row.site != EMBEDDABLE_CMAP
                                && !PRESERVABLE_INFORMATION.contains(&row.site.as_str())
                                && !PRESERVABLE_XFA.contains(&row.site.as_str())
                                && row.site != PRESERVABLE_AS_XFDF
                                && !super::transfer::ROWS.contains(&row.site.as_str())
                                && !super::halftones::ROWS.contains(&row.site.as_str())
                                && !CLAIMS_RECORDED.contains(&row.site.as_str())
                                && row.site != PERMISSIONS_RECORDED
                        }
                    },
                by_attachment: row.original.is_some_and(Original::attaches_it)
                    || (PRESERVABLE_XFA.contains(&row.site.as_str())
                        && row.keep_xfa == Some(Placement::Attach))
                    || preserves_as_xfdf(row)
                    || preserves_the_transfer_functions(row)
                    || preserves_the_halftones(row),
                discard_undeterminable: row.undeterminable == Kind::Discard,
                no_page_carries: if ((keeps_per_object(row) || keeps_marks_per_annotation(row))
                    && row.on_failure == Kind::Discard)
                    || (statement_hands_on(&row.site)
                        && row.states_the_loss
                        && row.on_failure == Kind::Discard)
                {
                    Kind::Discard
                } else {
                    Kind::Stop
                },
                draws_documents: true,
                transfer_evidence: row.transfer_evidence,
                converts_attached_pdfs: row.converts_attached_pdfs,
                keeps_media: row.keep_media == Some(Placement::Attach),
                statement: steps::statement(row),
                keeps_the_claim: keeps_the_claim(row) && row.claim_on_page,
                // Read only at the two sites `claim_record_key` reads it for (ADR 9134, ADR 9167).
                claim_in_history: row.claim_in_history,
                attaches_the_source: row.attach_source,
                unmapped: row.unmapped,
                unreadable: row.unreadable,
                disagreeing: row.disagreeing,
            })
            .collect()
    }

    /// The departures that bind the target and this round can carry out.
    #[must_use]
    pub fn built_departures(&self, target: Target) -> Vec<Departure> {
        self.departures
            .iter()
            .filter(|departure| {
                departure.is_built() && requirement_binds(&departure.requirement, target)
            })
            .cloned()
            .collect()
    }
}

/// `attach-source = true` at a target that holds no file unchanged: RFC 0007 section 4.6's error
/// naming both, at the signatures' and the permissions' rows. Asked at every target rather than where
/// the requirement binds: the signatures' row is read at every target, as its loss is asked at
/// every target, and part 4 binds it nowhere (ADR 9166, ADR 9167).
fn check_source_row(row: &Row, target: Target) -> Result<(), ConfigError> {
    if row.attach_source && !holds_a_file_unchanged(target) {
        return Err(ConfigError::NotBuiltThatWay {
            line: row.line,
            site: row.site.clone(),
            asked: format!("attach-source = true at the target {target}"),
            why: SOURCE_NOT_ATTACHED,
        });
    }
    Ok(())
}

/// What a `preserve` row at the external-data site owes, checked once.
///
/// **`doc/adr/1209`, as a refusal rather than a silent no-op.** A `preserve` there keeps the
/// stream's data by bringing it inside the file, and there is nothing in the document to bring:
/// the bytes are the operator's program's to fetch, so the tool is not optional.
fn check_fetching_row(row: &Row, target: Target) -> Result<(), ConfigError> {
    if row.remedy != Kind::Preserve || !FETCHABLE.contains(&row.site.as_str()) {
        return Ok(());
    }
    if row.tool.is_none() {
        if !requirement_binds(&row.site, target) {
            return Ok(());
        }
        return Err(ConfigError::NotBuiltThatWay {
            line: row.line,
            site: row.site.clone(),
            asked: "remedy = \"preserve\" with no tool".to_owned(),
            why: FETCHING_NEEDS_A_TOOL,
        });
    }
    if row.on_failure != Kind::Stop {
        return Err(ConfigError::NotBuiltThatWay {
            line: row.line,
            site: row.site.clone(),
            asked: format!("on-failure = \"{}\"", row.on_failure.word()),
            why: ONLY_STOP_WHEN_NOTHING_WAS_FETCHED,
        });
    }
    Ok(())
}

/// Every check a row needs once the whole file has been read.
///
/// **Separated from the reader because it is a different question**, and one the reader cannot ask
/// as it goes: a `[tool.…]` block may be written below the site that names it, so an error that
/// depended on the order lines appear in would be an error about this reader rather than about the
/// configuration.
fn check_rows(
    sites: &[Row],
    tools: &BTreeMap<String, Tool>,
    target: Target,
) -> Result<(), ConfigError> {
    // **The second half of `A55`'s guardrail**, and it is checked after every table has been
    // read rather than at the row: a `[tool.…]` block may be written below the site that
    // names it, and an error that depended on the order lines appear in would be an error
    // about this reader rather than about the configuration.
    for row in sites {
        if let Some(named) = &row.tool {
            let Some(tool) = tools.get(named) else {
                return Err(ConfigError::UndeclaredTool {
                    line: row.line,
                    site: row.site.clone(),
                    tool: named.clone(),
                });
            };
            // The requirement a built `derive` answers is *that the embedded file conform to a
            // part of ISO 19005*, so a tool that promises anything else could not answer it —
            // and a configuration whose tool makes a spreadsheet into a spreadsheet is a
            // mistake worth naming before a conversion rather than after one.
            if answers_by_derivation(row) && tool.expects != "application/pdf" {
                return Err(ConfigError::NotBuiltThatWay {
                    line: row.line,
                    site: row.site.clone(),
                    asked: format!("a tool promising {}", tool.expects),
                    why: WANTS_A_PDF,
                });
            }
        }
        // **`doc/rfc/0007` section 4.6.1, as a refusal rather than a default.** Appending is an
        // operator's choice and not a fallback, so a `preserve` that names no mechanism is half an
        // instruction and the half it leaves out is the one only an archive's owner can give.
        //
        // **Asked only where this converter carries a `preserve` out**, which is the narrowness
        // the catalogue's own entries argue for: `preserve` at an ICC profile site is
        // section 8.6.5.5's alternate space and at an annotation site it is the appearance the
        // producer wrote, and neither is a page or an attachment. A row for a site with no built
        // preserve stays inert and [`Configuration::unbuilt`] names it, as every other unbuilt
        // remedy does.
        if row.remedy == Kind::Preserve
            && row.placement.is_none()
            && (PRESERVABLE_BY_PAGE.contains(&row.site.as_str())
                || DERIVABLE.contains(&row.site.as_str()))
        {
            return Err(ConfigError::NotBuiltThatWay {
                line: row.line,
                site: row.site.clone(),
                asked: "remedy = \"preserve\" with no placement".to_owned(),
                why: PRESERVE_WITHOUT_PLACEMENT,
            });
        }
        check_what_moves_nothing(row)?;
        // **`doc/rfc/0007` section 4.6's error naming both.** At a target that admits an
        // embedded file only where the file itself conforms, keeping the attachment *as* an
        // attachment means attaching a conforming one derived from it — which is `derive`'s
        // machinery, wired to this row rather than written twice. Without a tool there is
        // nothing to attach, and a configuration that silently did less than it said is the
        // failure this whole feature exists to remove.
        if row.remedy == Kind::Preserve
            && row.placement == Some(Placement::Attach)
            && DERIVABLE.contains(&row.site.as_str())
            && requirement_binds(&row.site, target)
            && row.tool.is_none()
        {
            return Err(ConfigError::NotBuiltThatWay {
                line: row.line,
                site: row.site.clone(),
                asked: format!(
                    "remedy = \"preserve\" with placement = \"attach\" at the target {target}"
                ),
                why: ATTACHING_NEEDS_A_CONFORMING_FILE,
            });
        }
        check_media_row(row, target)?;
        check_attached_pdf_row(row)?;
        // **`doc/rfc/0007` section 4.6's error naming both, at the two sites whose attachment is
        // the producer's own bytes rather than a derived PDF.** A target that requires every
        // embedded file to conform has nowhere to put an XMP packet or an XFA resource, so the
        // answer is refused with the targets that do take it named.
        if attaches_the_producers_own(row)
            && requirement_binds(&row.site, target)
            && !holds_a_file_unchanged(target)
        {
            return Err(ConfigError::NotBuiltThatWay {
                line: row.line,
                site: row.site.clone(),
                asked: format!("keeping the producer's own bytes as a file at the target {target}"),
                why: ATTACHING_NEEDS_A_FLAVOUR,
            });
        }
        check_source_row(row, target)?;
        check_fetching_row(row, target)?;
        if answers_by_derivation(row) && row.on_failure != Kind::Stop {
            return Err(ConfigError::NotBuiltThatWay {
                line: row.line,
                site: row.site.clone(),
                asked: format!("on-failure = \"{}\"", row.on_failure.word()),
                why: ONLY_STOP_ON_FAILURE,
            });
        }
        // **The embedded-file rows take `discard` as well**, because their outcome is per object
        // (`doc/adr/2536`): the alternative is taken for the one attachment no page can carry and
        // named for it, never for the site, so what the operator chose to keep is kept wherever
        // it can be. The four forbidden-annotation rows take it the same way, per annotation:
        // the marks no page can carry go with the annotation, named for it, and every other
        // annotation's marks are kept (ADR 8942).
        if row.remedy == Kind::Preserve
            && row.placement == Some(Placement::Append)
            && PRESERVABLE_BY_PAGE.contains(&row.site.as_str())
            && row.on_failure != Kind::Stop
            && !(row.on_failure == Kind::Discard
                && (keeps_per_object(row) || keeps_marks_per_annotation(row)))
        {
            return Err(ConfigError::NotBuiltThatWay {
                line: row.line,
                site: row.site.clone(),
                asked: format!("on-failure = \"{}\"", row.on_failure.word()),
                why: ONLY_STOP_WHEN_A_PAGE_CANNOT_BE_COMPOSED,
            });
        }
        // `unlisted` is the media-type table's key: it says what happens to an attachment the
        // operator's table does not name. The separation site supplies no table — it supplies a
        // choice among the document's own definitions — so it has no unlisted subject.
        if row.remedy == Kind::Supply
            && ((row.site == super::roles::SITE && row.unlisted != Kind::Stop)
                || (row.site == super::sites::MEDIA_TYPE_ROW
                    && !matches!(row.unlisted, Kind::Stop | Kind::Discard)))
        {
            return Err(ConfigError::NotBuiltThatWay {
                line: row.line,
                site: row.site.clone(),
                asked: format!("unlisted = \"{}\"", row.unlisted.word()),
                why: ONLY_STOP_UNLISTED,
            });
        }
    }
    Ok(())
}

/// The losses `append-statement` states at `site` by the places the validator found the source
/// failing it, where the page lists no record of the site's own (`doc/adr/3995`).
///
/// `Some` exactly where the decision table answers the requirement with one loss whatever the
/// document holds, so that the page's `Loss:` line is true of every document that fails it. Not
/// at the sites whose page lists records of their own ([`steps::stated_by_its_records`],
/// [`DERIVABLE`]) or whose keeping step is the packet's or the information dictionary's, which
/// list what that step removed.
pub(crate) fn stated_by_requirement(site: &str) -> Option<Losses> {
    if steps::stated_by_its_records(site)
        || DERIVABLE.contains(&site)
        || PRESERVABLE_PACKETS.contains(&site)
        || PRESERVABLE_INFORMATION.contains(&site)
        || decision::conditional(site).is_some()
    {
        return None;
    }
    REMEDIES
        .iter()
        .find(|remedy| remedy.requirement == site)
        .and_then(|remedy| match remedy.answer {
            Answer::Loses(loss, _) => Some(Losses::one(loss)),
            _ => None,
        })
}

/// The losses `append-statement` may state at `site` from this document's own decision there, where
/// the decision table's answer costs a loss only where the document or the configuration makes the
/// rewrite costly ([`decision::conditional`], ADR 6973).
///
/// `Some` with every loss the row can incur, the ones of [`TAKEN_BESIDE`] among them where the
/// table answers the row with no loss of its own; the page lists the site only where the decision taken
/// for this document took one, because it is composed after the decisions. Not at the sites whose
/// page lists records of their own ([`steps::stated_by_its_records`]).
pub(crate) fn stated_by_its_decision(site: &str) -> Option<Losses> {
    // The header's loss is a key's removal, which the page of the row for that key lists
    // (`super::header_as_stated`).
    if steps::stated_by_its_records(site) || site == super::header::SITE {
        return None;
    }
    let conditional = decision::conditional(site).map(decision::Conditional::losses);
    let losses = match conditional {
        Some(losses) => losses,
        None if stated_by_requirement(site).is_none() => taken_beside(site),
        None => Losses::default(),
    };
    (!losses.is_empty()).then_some(losses)
}

/// The row whose `append-statement` states a loss that `site`'s decision takes where `site` states
/// none itself, with that loss.
///
/// Three families have one, and each is listed under the row that took it (ADR 9849):
///
/// - ISO 19005-2 and ISO 19005-4 section 6.2.4.3's `DeviceCMYK` rows, answered with a
///   `/DefaultCMYK`, make a mark `ICCBased`, and section 6.2.4.2 then holds only with the overprint
///   mode written 0 (`doc/adr/2749`).
/// - Section 6.2.3's destination profile, where it becomes that `/DefaultCMYK`, takes the same loss
///   (ADR 9816).
/// - Section 6.3.3's appearance rows write a check box's states with no mark of the state, at the
///   loss section 6.4.1's `/NeedAppearances` row states (`doc/adr/3340`).
pub(crate) fn stated_elsewhere(site: &str) -> Option<(&'static str, Loss)> {
    if super::prepare::DEVICE_CMYK_ROWS.contains(&site) || site == super::rejected_destination::SITE
    {
        Some((super::overprint::SITE, Loss::OverprintMode))
    } else if decision::APPEARANCE_ROWS.contains(&site) {
        Some((
            "forms/need-appearances-absent-or-false",
            Loss::FieldAppearances,
        ))
    } else {
        None
    }
}

/// The two answers `doc/adr/1285` and `doc/adr/1286` refuse by name rather than read and ignore.
///
/// A `preserve` that keeps the object where it is has no second mechanism, so a row naming a
/// placement asked for something this converter would not do; and `source = "shipped-cmaps"` at
/// the chain site cannot be carried out at all, for [`A_CHAIN_STAYS_A_CHAIN`]'s reason.
fn check_what_moves_nothing(row: &Row) -> Result<(), ConfigError> {
    // **`doc/rfc/0014` section 4, built where the loss is reported per object**: the page lists
    // each object the step removed, so it is built at the two embedded-file rows whose outcome is
    // already one per file (`doc/adr/2536`), at the three packet rows answered by page, whose
    // outcome is one per replaced packet (`doc/adr/2678`), at the two document-information rows
    // carrying their keys, whose outcome is one per entry (`doc/adr/2681`), at the three halftone
    // rows, whose removal takes
    // one entry from each object it names (`doc/adr/2562`), at the font row, whose losses are
    // reported one photographed page or one embedded face at a time (`doc/adr/2600`), and at the
    // operator row, whose runs are reported one at a time (`doc/adr/2638`), and at the Type 3 width
    // row, whose widths are reported one glyph procedure at a time (`doc/adr/2917`), and refused by
    // name at every other.
    //
    // **And as a site's own first step, at every site whose `discard` takes a loss the decision
    // table names** (`doc/adr/3995`): the page lists the requirement, the loss and every place the
    // validator found the source failing it, so every loss a profile takes can be stated; a site
    // whose loss each document decides is listed where this document's decision took it, the page
    // being composed after the decisions (ADR 6973). A site whose answer loses nothing is a stated
    // rewrite, which A1177 keeps off the page, and carries its sentence into the report.
    let site = row.site.as_str();
    let stated_here = DERIVABLE.contains(&site)
        || keeps_per_object(row)
        || keeps_marks_per_annotation(row)
        || steps::stated_by_its_records(site)
        || (row.remedy == Kind::Discard
            && (stated_by_requirement(site).is_some() || stated_by_its_decision(site).is_some()));
    if row.states_the_loss && !stated_here {
        let why = if row.remedy != Kind::Discard {
            steps::STATED_ONLY_PER_OBJECT
        } else if decision::answered_without_authorisation(site) {
            steps::A_STATED_REWRITE_IS_NO_LOSS
        } else {
            steps::NO_LOSS_TO_STATE
        };
        return Err(ConfigError::NotBuiltThatWay {
            line: row.line,
            site: row.site.clone(),
            asked: format!("the step {:?}", steps::APPEND_STATEMENT),
            why,
        });
    }
    if row.shipped_cmaps && row.site == UNEMBEDDABLE_CHAIN {
        return Err(ConfigError::NotBuiltThatWay {
            line: row.line,
            site: row.site.clone(),
            asked: "source = \"shipped-cmaps\"".to_owned(),
            why: A_CHAIN_STAYS_A_CHAIN,
        });
    }
    if row.remedy == Kind::Preserve
        && row.placement.is_some()
        && PRESERVABLE_IN_PLACE.contains(&row.site.as_str())
    {
        return Err(ConfigError::NotBuiltThatWay {
            line: row.line,
            site: row.site.clone(),
            asked: "remedy = \"preserve\" with a placement".to_owned(),
            why: KEPT_IN_PLACE_TAKES_NO_PLACEMENT,
        });
    }
    Ok(())
}

/// Reads the `[site."<id>"]` identifier, or the error that names the unknown one.
fn site_identifier(
    tbl: &toml::Table,
    requirements: &BTreeSet<&'static str>,
) -> Result<String, ConfigError> {
    let site = tbl.path.get(1).cloned().unwrap_or_default();
    if !requirements.contains(site.as_str()) {
        return Err(ConfigError::UnknownSite {
            line: tbl.line,
            site,
        });
    }
    Ok(site)
}

/// Reads a site's `remedy`, or the error naming the unknown word.
///
/// The second half is whether the word was `append-statement`, which is `discard` with its loss
/// stated on an appended page (`doc/rfc/0014` section 4).
fn site_remedy(tbl: &toml::Table, site: &str) -> Result<(Kind, bool), ConfigError> {
    let Some(value) = tbl.get("remedy") else {
        // A site table stating no remedy at all defaults to `stop`, like an absent site.
        return Ok((Kind::Stop, false));
    };
    let Some(word) = value.as_text() else {
        return Err(ConfigError::WrongValue {
            line: tbl.line,
            site: site.to_owned(),
            key: "remedy".to_owned(),
            wanted: "a string",
            found: value.kind(),
        });
    };
    remedy_word(word).ok_or_else(|| ConfigError::UnknownRemedy {
        line: tbl.line,
        site: site.to_owned(),
        remedy: word.to_owned(),
    })
}

/// Reads `on-failure`: its kind, and whether it is `append-statement`.
///
/// An unknown word is the error naming it rather than `stop`: a configuration that silently did
/// less than it said is the failure this format exists to remove.
fn on_failure_key(tbl: &toml::Table, site: &str) -> Result<(Kind, bool), ConfigError> {
    match tbl.get("on-failure").and_then(Value::as_text) {
        Some(word) => remedy_word(word).ok_or_else(|| ConfigError::UnknownRemedy {
            line: tbl.line,
            site: site.to_owned(),
            remedy: word.to_owned(),
        }),
        None => Ok((Kind::Stop, false)),
    }
}

/// The kind a `remedy` or `on-failure` word names, and whether it states its loss.
fn remedy_word(word: &str) -> Option<(Kind, bool)> {
    if word == steps::APPEND_STATEMENT {
        return Some((Kind::Discard, true));
    }
    Kind::parse(word).map(|kind| (kind, false))
}

/// One `[site."…"]` table read into a [`Row`], with `A55`'s guardrail applied.
#[expect(
    clippy::too_many_lines,
    reason = "one key read per line and one field of the row per line; splitting it would scatter \
              the one place a site table is read"
)]
fn row(tbl: &toml::Table, site: String, remedy: Kind) -> Result<Row, ConfigError> {
    let tool = tbl.get("tool").and_then(Value::as_text).map(str::to_owned);
    // **`A55`, as a refusal rather than a warning.** A `derive` row naming no tool is half an
    // instruction, and the half it states is the dangerous one: *make something that was not in
    // the document*. The owner's answer requires the site **and** the tool, so the site alone is
    // an error naming the site.
    if remedy == Kind::Derive && tool.is_none() {
        return Err(ConfigError::DeriveWithoutTool {
            line: tbl.line,
            site,
        });
    }
    let (on_failure, states_the_loss) = on_failure_key(tbl, &site)?;
    let placement = match tbl.get("placement").and_then(Value::as_text) {
        Some(word) => Some(
            Placement::parse(word).ok_or_else(|| ConfigError::WrongValue {
                line: tbl.line,
                site: site.clone(),
                key: "placement".to_owned(),
                wanted: "either \"append\" or \"attach\"",
                found: "another word",
            })?,
        ),
        None => None,
    };
    let original = match tbl.get("original").and_then(Value::as_text) {
        Some(word) => Some(
            Original::parse(word).ok_or_else(|| ConfigError::WrongValue {
                line: tbl.line,
                site: site.clone(),
                key: "original".to_owned(),
                wanted: "one of \"page\", \"attach\" or \"both\"",
                found: "another word",
            })?,
        ),
        None => None,
    };
    let fresh_packet = tbl
        .get("fresh-packet")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let construct = tbl
        .get("construct")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let (dynamic, unlisted) = (kind_or_stop(tbl, "dynamic"), kind_or_stop(tbl, "unlisted"));
    let undeterminable = kind_or_stop(tbl, "undeterminable");
    let unreadable = kind_or_stop(tbl, "unreadable");
    let disagreeing = kind_or_stop(tbl, "disagreeing");
    let keep_xfa = keeps_the_xfa(tbl, &site)?;
    let keep_media = keeps_the_media(tbl, &site)?;
    let converts_attached_pdfs = converts_the_attached_pdfs(tbl, &site)?;
    let as_xfdf = as_xfdf_key(tbl, &site)?;
    let (keep_transfer, transfer_evidence) = transfer_keys(tbl, &site, remedy)?;
    let keep_halftones = halftone_keep(tbl, &site)?;
    let write_mode = write_mode_key(tbl, &site)?;
    let name_template = wording_key(tbl, &site, ("name-template", &["{n}"]))?;
    let repeated_name_template =
        wording_key(tbl, &site, ("repeated-name-template", &["{name}", "{n}"]))?;
    let profile_text = (
        profile_text_key(tbl, &site, "description")?,
        profile_text_key(tbl, &site, "copyright")?,
    );
    let shipped_cmaps = source_key(tbl, &site)?;
    let ClaimRecords {
        page: claim_on_page,
        history: claim_in_history,
        source: attach_source,
    } = claim_record_key(tbl, &site, remedy)?;
    let (unmapped, language) = (unmapped_key(tbl, &site)?, language_key(tbl, &site)?);
    let (media_types, role_map) = (string_map(tbl, "media-types"), string_map(tbl, "role-map"));
    let field_descriptions = field_descriptions_key(tbl, &site)?;
    let role_map_preset = role_map_preset_key(tbl, &site)?;
    let winner = match tbl.get("winner").and_then(Value::as_text) {
        Some(word) => Some(Winner::parse(word).ok_or_else(|| ConfigError::WrongValue {
            line: tbl.line,
            site: site.clone(),
            key: "winner".to_owned(),
            wanted: "either \"first\" or \"most-used\"",
            found: "another word",
        })?),
        None => None,
    };
    Ok(Row {
        site,
        remedy,
        tool,
        on_failure,
        states_the_loss,
        steps: Vec::new(),
        skipped: Vec::new(),
        named: Losses::default(),
        pictured: false,
        says_stop: remedy == Kind::Stop,
        placement,
        original,
        construct,
        dynamic,
        text_as_image: kind_or_stop(tbl, "text-as-image"),
        glyphs_from_to_unicode: kind_or_stop(tbl, "glyphs-from-to-unicode"),
        unreadable_program: kind_or_stop(tbl, "unreadable-program"),
        fresh_packet,
        undeterminable,
        media_types,
        unlisted,
        unmapped,
        unreadable,
        disagreeing,
        keep_xfa,
        keep_media,
        converts_attached_pdfs,
        as_xfdf,
        keep_transfer,
        transfer_evidence,
        keep_halftones,
        winner,
        shipped_cmaps,
        write_mode,
        name_template,
        repeated_name_template,
        profile_text,
        role_map,
        role_map_preset,
        language,
        field_descriptions,
        claim_on_page,
        claim_in_history,
        attach_source,
        line: tbl.line,
    })
}

/// An inline table of strings under `key`, empty where the row states none.
fn string_map(tbl: &toml::Table, key: &str) -> Vec<(String, String)> {
    tbl.get(key)
        .and_then(Value::as_map)
        .map_or_default(<[(String, String)]>::to_vec)
}

/// `field-descriptions`: each structure field the operator describes, by its namespace URI and
/// local name written together, to the sentence its `pdfaField:description` states.
///
/// An empty table states no fact and is inert, for `role-map`'s reason. **An empty sentence is
/// refused**, because Table 6 makes the description required and an empty one describes nothing:
/// written, it would meet the clause's letter and tell a later reader less than the converter's
/// own sentence does (`doc/adr/2082`). So is a key with no namespace in it, which names no field.
fn field_descriptions_key(
    tbl: &toml::Table,
    site: &str,
) -> Result<Vec<(String, String)>, ConfigError> {
    let Some(value) = tbl.get("field-descriptions") else {
        return Ok(Vec::new());
    };
    let Some(entries) = value.as_map() else {
        return Err(ConfigError::WrongValue {
            line: tbl.line,
            site: site.to_owned(),
            key: "field-descriptions".to_owned(),
            wanted: "an inline table of strings",
            found: value.kind(),
        });
    };
    for (field, sentence) in entries {
        if sentence.trim().is_empty() {
            return Err(ConfigError::WrongValue {
                line: tbl.line,
                site: site.to_owned(),
                key: format!("field-descriptions.\"{field}\""),
                wanted: "a sentence saying what the field means",
                found: "an empty string",
            });
        }
        if !super::prepare::names_a_field(field) {
            return Err(ConfigError::WrongValue {
                line: tbl.line,
                site: site.to_owned(),
                key: format!("field-descriptions.\"{field}\""),
                wanted: "a field's namespace URI followed by its local name, such as \
                         \"http://acme.example/batch/number\"",
                found: "a key naming no namespace",
            });
        }
    }
    Ok(entries.to_vec())
}

/// The `role-map-preset` key: a preset this version knows, by its word (ADR 6199).
fn role_map_preset_key(
    tbl: &toml::Table,
    site: &str,
) -> Result<Option<RoleMapPreset>, ConfigError> {
    let Some(value) = tbl.get("role-map-preset") else {
        return Ok(None);
    };
    value
        .as_text()
        .and_then(RoleMapPreset::parse)
        .map(Some)
        .ok_or_else(|| ConfigError::WrongValue {
            line: tbl.line,
            site: site.to_owned(),
            key: "role-map-preset".to_owned(),
            wanted: "\"pdf-2.0-types\"",
            found: value.as_text().map_or(value.kind(), |_| "another word"),
        })
}

/// `language`: the BCP 47 tag section 6.7.4's two sites are answered with.
///
/// The empty string is accepted and states no fact — `doc/profiles/keep-everything.toml` writes
/// `language = ""` with the note *empty stops rather than guessing* — so the site keeps its
/// refusal. Any other value is held to BCP 47, the narrower of the two grammars: the rows the
/// value answers read RFC 3066 (ISO 19005-2 section 6.7.4 names ISO 32000-1:2008, 14.9.2), and
/// every tag BCP 47 admits has RFC 3066's shape, so a supply can never write a tag the
/// requirement it answers would refuse (`doc/adr/2066`).
fn language_key(tbl: &toml::Table, site: &str) -> Result<Option<String>, ConfigError> {
    let Some(value) = tbl.get("language") else {
        return Ok(None);
    };
    match value.as_text() {
        Some("") => Ok(None),
        Some(tag) if pdf_model::structure::well_formed_language_tag(tag) => {
            Ok(Some(tag.to_owned()))
        }
        Some(_) => Err(ConfigError::WrongValue {
            line: tbl.line,
            site: site.to_owned(),
            key: "language".to_owned(),
            wanted: "a BCP 47 language tag, such as \"de-DE\"",
            found: "a string BCP 47 does not admit",
        }),
        None => Err(ConfigError::WrongValue {
            line: tbl.line,
            site: site.to_owned(),
            key: "language".to_owned(),
            wanted: "a string",
            found: value.kind(),
        }),
    }
}

/// The answer a profile gives one of the two losses that belong to no site, `recovered-structure`
/// and `page-not-held` (`doc/adr/2596`, `doc/adr/2669`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum StructureLoss {
    /// Not taken: the source's refusal stands.
    #[default]
    Refused,
    /// `discard`: taken, and named in the report and the file's history.
    Discarded,
    /// `append-statement`: taken, and stated on the appended page as well.
    Stated,
}

/// The `[profile]` keys naming the losses that belong to no site, as one table read them.
#[derive(Debug, Clone, Copy, Default)]
struct ProfileLosses {
    /// `recovered-structure`.
    recovered_structure: StructureLoss,
    /// `page-not-held`.
    page_not_held: StructureLoss,
    /// `tagging-of-preserved-marks`.
    tagging_of_preserved_marks: StructureLoss,
    /// `unmapped-structure-type`.
    unmapped_structure_type: StructureLoss,
    /// `program-redrawn`.
    program_redrawn: StructureLoss,
    /// `picture-incomplete`.
    picture_incomplete: StructureLoss,
    /// `document-as-images`.
    document_as_images: StructureLoss,
    /// `associated-file-relationship`, read by [`kept_key`] since it has no statement.
    associated_file_relationship: bool,
    /// `[profile] later-construct` — whether a PDF 2.0 source written at PDF/A-2 may keep a key
    /// ISO 32000-1 does not define and no other answer reaches, under the loss
    /// [`Loss::LaterConstruct`] (ADR 11581). `discard` takes it; no appended page states it.
    later_construct: bool,
}

impl ProfileLosses {
    /// The five keys of one `[profile]` table.
    fn read(tbl: &toml::Table) -> Self {
        Self {
            recovered_structure: structure_loss_key(tbl, "recovered-structure"),
            page_not_held: structure_loss_key(tbl, "page-not-held"),
            tagging_of_preserved_marks: structure_loss_key(tbl, MARKS_KEY),
            unmapped_structure_type: structure_loss_key(tbl, UNMAPPED_STRUCTURE_KEY),
            program_redrawn: structure_loss_key(tbl, "program-redrawn"),
            picture_incomplete: structure_loss_key(tbl, "picture-incomplete"),
            document_as_images: structure_loss_key(tbl, "document-as-images"),
            associated_file_relationship: false,
            later_construct: false,
        }
    }
}

/// The `[profile]` key naming the loss `associated-file-relationship` (ADR 7029), and why
/// `append-statement` is refused there.
const ASSOCIATED_FILE: (&str, &str) = (
    "associated-file-relationship",
    "the string \"discard\", since no appended page states an associated file (doc/adr/7029)",
);

/// The `[profile]` key naming the loss `later-construct` (ADR 11581), and the same.
const LATER_CONSTRUCT: (&str, &str) = (
    "later-construct",
    "the string \"discard\", since no appended page states a key that is kept (doc/adr/11581)",
);

/// A `[profile]` key whose loss keeps what it names: `discard` takes the loss, and any other word
/// leaves the refusal in place, as [`structure_loss_key`] reads its keys — except
/// `append-statement`, which is refused out loud: no appended page states the loss, and a profile
/// asking for one would otherwise get a loss it asked to see stated taken silently (ADR 7029).
fn kept_key(tbl: &toml::Table, (key, wanted): (&str, &'static str)) -> Result<bool, ConfigError> {
    match tbl.get(key).and_then(Value::as_text).and_then(remedy_word) {
        Some((Kind::Discard, false)) => Ok(true),
        Some((Kind::Discard, true)) => Err(ConfigError::WrongValue {
            line: tbl.line,
            site: "profile".to_owned(),
            key: key.to_owned(),
            wanted,
            found: "the string \"append-statement\"",
        }),
        _ => Ok(false),
    }
}

/// The `[profile]` key naming the loss `tagging-of-preserved-marks` (`doc/adr/3509`, `doc/adr/3518`).
const MARKS_KEY: &str = "tagging-of-preserved-marks";

/// `[profile] recovered-structure`, `[profile] page-not-held`, `[profile]
/// tagging-of-preserved-marks` or `[profile] unmapped-structure-type`: `discard` takes the loss, `append-statement` takes and states it,
/// and anything else leaves the refusal in place.
fn structure_loss_key(tbl: &toml::Table, key: &str) -> StructureLoss {
    match tbl.get(key).and_then(Value::as_text).and_then(remedy_word) {
        Some((Kind::Discard, true)) => StructureLoss::Stated,
        Some((Kind::Discard, false)) => StructureLoss::Discarded,
        _ => StructureLoss::Refused,
    }
}

/// `doc/pdf-a-mitigations.md` section 14's ninth finding: a `default` may only be `stop` — today's
/// behaviour, stated deliberately so `refuse-any-loss` is not the empty file. A default of anything
/// else would authorise a loss for every site at once, which is exactly what a per-site vocabulary
/// exists to prevent.
fn check_profile_default(tbl: &toml::Table) -> Result<(), ConfigError> {
    match tbl.get("default") {
        Some(default) if default.as_text() != Some("stop") => Err(ConfigError::WrongValue {
            line: tbl.line,
            site: "profile".to_owned(),
            key: "default".to_owned(),
            wanted: "the string \"stop\" (the only default a profile may state)",
            found: default.kind(),
        }),
        _ => Ok(()),
    }
}

/// The row whose loss is [`Loss::PressAssumed`]: part 4's, for `DeviceCMYK` beside a destination
/// profile of another family (ISO 19005-4 section 6.2.4.3).
const PRESS_ROW: &str =
    "graphics/device-cmyk-needs-a-default-a-blending-space-or-a-cmyk-output-intent";

/// A configuration naming a press shall not stop at the row whose loss the press stands behind.
///
/// A key that does nothing is the silent failure section 4.6 of RFC 0007 refuses. The loss is asked
/// at every target (`ASKED_AT_EVERY_TARGET`), so this target's answer is every target's
/// (`doc/adr/2704`, `doc/adr/9846`).
fn press_is_assumed(
    read: &Configuration,
    line: Option<usize>,
    target: Target,
) -> Result<(), ConfigError> {
    match line {
        Some(line) if !read.authorisations(target).grants(Loss::PressAssumed) => {
            Err(ConfigError::PressNeverAssumed { line })
        }
        _ => Ok(()),
    }
}

/// `[profile] press`: the path of the operator's CMYK press profile, which must be a non-empty
/// string; what it names is read and checked by the caller (`doc/adr/2704`).
fn press_key(tbl: &toml::Table) -> Result<Option<String>, ConfigError> {
    match tbl.get("press") {
        None => Ok(None),
        Some(value) => match value.as_text() {
            Some(path) if !path.is_empty() => Ok(Some(path.to_owned())),
            found => Err(ConfigError::WrongValue {
                line: tbl.line,
                site: "profile".to_owned(),
                key: "press".to_owned(),
                wanted: "the path of a CMYK output ICC profile, as a non-empty string",
                found: if found.is_some() {
                    "an empty string"
                } else {
                    value.kind()
                },
            }),
        },
    }
}

/// `[profile] unopenable-source`: `envelope`, or `stop`, which is what a profile without the key
/// has. The key is read the same at every target, and the target that admits an envelope is asked
/// for where a file needs one.
fn envelope_key(tbl: &toml::Table) -> Result<bool, ConfigError> {
    let Some(value) = tbl.get(ENVELOPE_KEY) else {
        return Ok(false);
    };
    match value.as_text() {
        Some("envelope") => Ok(true),
        Some("stop") => Ok(false),
        _ => Err(ConfigError::WrongValue {
            line: tbl.line,
            site: "profile".to_owned(),
            key: ENVELOPE_KEY.to_owned(),
            wanted: "the string \"stop\" or the string \"envelope\"",
            found: value.kind(),
        }),
    }
}

/// The `[profile]` key [`envelope_key`] reads.
const ENVELOPE_KEY: &str = "unopenable-source";

/// `[profile] or-else-to`: one of the six targets, spelt as the verb's `--to` spells it
/// (ADR 9016).
fn fallback_key(tbl: &toml::Table) -> Result<Option<Target>, ConfigError> {
    let Some(value) = tbl.get(FALLBACK_KEY) else {
        return Ok(None);
    };
    match value.as_text().and_then(Target::parse) {
        Some(second) => Ok(Some(second)),
        None => Err(ConfigError::WrongValue {
            line: tbl.line,
            site: "profile".to_owned(),
            key: FALLBACK_KEY.to_owned(),
            wanted: "one of the targets 2b, 2u, 2a, 4, 4f and 4e, as a string",
            found: if value.as_text().is_some() {
                "a string naming no target"
            } else {
                value.kind()
            },
        }),
    }
}

/// The `[profile]` key naming the target to try where the one asked for refuses (ADR 9016).
const FALLBACK_KEY: &str = "or-else-to";

/// The `[profile]` key naming the loss `unmapped-structure-type` (ADR 4815, ADR 4919).
const UNMAPPED_STRUCTURE_KEY: &str = "unmapped-structure-type";

/// A key whose value is a remedy word, `stop` where the row states none or a word no remedy is.
fn kind_or_stop(tbl: &toml::Table, key: &str) -> Kind {
    tbl.get(key)
        .and_then(Value::as_text)
        .and_then(Kind::parse)
        .unwrap_or(Kind::Stop)
}

/// `description` or `copyright`: a version 2 profile states both tags in 7-bit ASCII (ICC.1:1998-09
/// sections 6.5.16 and 6.5.17), so a text that is not ASCII could not be written into one and is
/// refused here, where a person can correct it, rather than at a profile.
fn profile_text_key(
    tbl: &toml::Table,
    site: &str,
    key: &'static str,
) -> Result<Option<String>, ConfigError> {
    let Some(value) = tbl.get(key) else {
        return Ok(None);
    };
    match value.as_text() {
        Some(text) if !text.is_empty() && text.is_ascii() && !text.contains('\0') => {
            Ok(Some(text.to_owned()))
        }
        Some(_) => Err(ConfigError::WrongValue {
            line: tbl.line,
            site: site.to_owned(),
            key: key.to_owned(),
            wanted: "a non-empty string of 7-bit ASCII characters",
            found: "an empty string, or one with a character outside ASCII",
        }),
        None => Err(ConfigError::WrongValue {
            line: tbl.line,
            site: site.to_owned(),
            key: key.to_owned(),
            wanted: "a string",
            found: value.kind(),
        }),
    }
}

/// A wording that holds each of `places` exactly once: `name-template` holds `{n}`, since without a
/// number two configurations would be named alike, and `repeated-name-template` holds `{name}` as
/// well, since the producer's name is what it keeps.
fn wording_key(
    tbl: &toml::Table,
    site: &str,
    (key, places): (&str, &[&str]),
) -> Result<Option<String>, ConfigError> {
    let Some(value) = tbl.get(key) else {
        return Ok(None);
    };
    let wrong = |wanted, found| ConfigError::WrongValue {
        line: tbl.line,
        site: site.to_owned(),
        key: key.to_owned(),
        wanted,
        found,
    };
    match value.as_text() {
        Some(text) if places.iter().all(|place| text.matches(place).count() == 1) => {
            Ok(Some(text.to_owned()))
        }
        Some(_) if places.len() == 1 => Err(wrong(
            "a string holding {n} exactly once",
            "a string without it, or with it twice",
        )),
        Some(_) => Err(wrong(
            "a string holding {name} and {n}, each exactly once",
            "a string without one of them, or with one twice",
        )),
        None => Err(wrong("a string", value.kind())),
    }
}

/// `keep-xfa`, whose one word is `attach`.
///
/// The XFA resource is XML, so PDF/A-4f and PDF/A-4e can hold it as a file
/// (`doc/pdf-a-mitigations.md` section 7). Laying it out on a page is not this key's answer — a
/// template is not a document — so the other word [`Placement`] admits is refused by name rather
/// than read as something this converter would then not do.
fn keeps_the_xfa(tbl: &toml::Table, site: &str) -> Result<Option<Placement>, ConfigError> {
    match tbl.get("keep-xfa").and_then(Value::as_text) {
        None => Ok(None),
        Some("attach") => Ok(Some(Placement::Attach)),
        Some(_) => Err(ConfigError::WrongValue {
            line: tbl.line,
            site: site.to_owned(),
            key: "keep-xfa".to_owned(),
            wanted: "the string \"attach\"",
            found: "another word",
        }),
    }
}

/// `as`, whose one word is `xfdf` ([`PRESERVABLE_AS_XFDF`]).
fn as_xfdf_key(tbl: &toml::Table, site: &str) -> Result<bool, ConfigError> {
    match tbl.get("as").and_then(Value::as_text) {
        None => Ok(false),
        Some("xfdf") => Ok(true),
        Some(_) => Err(ConfigError::WrongValue {
            line: tbl.line,
            site: site.to_owned(),
            key: "as".to_owned(),
            wanted: "the string \"xfdf\"",
            found: "another word",
        }),
    }
}

/// Why `evidence` is not carried out beside a remedy that keeps no function.
const EVIDENCE_BESIDE_PRESERVE: &str = "the pages a transfer function reaches are drawn with it and \
     without it where the row keeps the function, with `remedy = \"preserve\"` and `keep = \
     \"attach\"`; beside any other remedy nothing is drawn, so the key would say a comparison was made \
     that was not. Without the key the row does what its remedy says (ADR 9817)";

/// `keep` and `evidence` at the three transfer-function rows (`doc/adr/9431`, `doc/adr/9817`).
///
/// `doc/pdf-a-mitigations.md` section 4.3 gives the rows `keep = "history" | "attach"` and
/// `evidence = "always" | "when-it-changes"`, which is drawn beside a `preserve` alone and refused
/// by name beside any other `remedy`. `history` is what every removal of a function does
/// already (ADR 1964), so only `attach` asks for something more. Both keys are read at these rows
/// alone: another row's `keep` is that row's own, which no version carries out yet.
fn transfer_keys(
    tbl: &toml::Table,
    site: &str,
    remedy: Kind,
) -> Result<(bool, Option<TransferEvidence>), ConfigError> {
    if !super::transfer::ROWS.contains(&site) {
        return Ok((false, None));
    }
    let keep = match tbl.get("keep").and_then(Value::as_text) {
        None | Some("history") => false,
        Some("attach") => true,
        Some(_) => {
            return Err(ConfigError::WrongValue {
                line: tbl.line,
                site: site.to_owned(),
                key: "keep".to_owned(),
                wanted: "the string \"attach\" or \"history\"",
                found: "another word",
            });
        }
    };
    // A list is resolved after its keys are read, so the step that keeps is looked for in it.
    let keeps = remedy == Kind::Preserve
        || tbl
            .get("try")
            .and_then(Value::as_list)
            .is_some_and(|listed| listed.iter().any(|step| step.starts_with("preserve")));
    let evidence = match tbl.get("evidence").and_then(Value::as_text) {
        None => None,
        // Drawn for the row that keeps the function, and never read in silence beside another.
        Some(asked) if !keeps => {
            return Err(ConfigError::NotBuiltThatWay {
                line: tbl.line,
                site: site.to_owned(),
                asked: format!("evidence = {asked:?} beside remedy = \"{}\"", remedy.word()),
                why: EVIDENCE_BESIDE_PRESERVE,
            });
        }
        Some("always") => Some(TransferEvidence::Always),
        Some("when-it-changes") => Some(TransferEvidence::WhenItChanges),
        Some(_) => {
            return Err(ConfigError::WrongValue {
                line: tbl.line,
                site: site.to_owned(),
                key: "evidence".to_owned(),
                wanted: "the string \"always\" or \"when-it-changes\"",
                found: "another word",
            });
        }
    };
    Ok((keep, evidence))
}

/// Whether `row` is a `preserve` that keeps something of the producer's as an embedded file
/// unchanged, which only a target holding such a file admits (`doc/rfc/0007` section 4.6).
fn attaches_the_producers_own(row: &Row) -> bool {
    (row.remedy == Kind::Preserve
        && PRESERVABLE_PACKETS.contains(&row.site.as_str())
        && row.original.is_some_and(Original::attaches_it))
        || (row.remedy == Kind::Preserve
            && PRESERVABLE_XFA.contains(&row.site.as_str())
            && row.keep_xfa == Some(Placement::Attach))
        || preserves_as_xfdf(row)
        || preserves_the_transfer_functions(row)
        || preserves_the_halftones(row)
}

/// `keep` at the three halftone rows (`doc/adr/9447`, `doc/adr/9471`).
///
/// `doc/pdf-a-mitigations.md` section 4.3 pairs the halftone rows' `discard` with a `preserve`
/// that records the halftone in `xmpMM:History` and attaches it at 4f or 4e. Only `attach` asks
/// for something the removal does not already do — the name's removal writes the history entry
/// (ADR 2693), and `history` at the other two rows asks for nothing this version carries out
/// beyond the report — so `history` reads as no file.
fn halftone_keep(tbl: &toml::Table, site: &str) -> Result<bool, ConfigError> {
    if !super::halftones::ROWS.contains(&site) {
        return Ok(false);
    }
    match tbl.get("keep").and_then(Value::as_text) {
        None | Some("history") => Ok(false),
        Some("attach") => Ok(true),
        Some(_) => Err(ConfigError::WrongValue {
            line: tbl.line,
            site: site.to_owned(),
            key: "keep".to_owned(),
            wanted: "the string \"attach\" or \"history\"",
            found: "another word",
        }),
    }
}

/// Whether `row` answers one of the three halftone rows by keeping what its removal takes as a
/// file (`doc/adr/9447`, `doc/adr/9471`).
fn preserves_the_halftones(row: &Row) -> bool {
    row.remedy == Kind::Preserve
        && super::halftones::ROWS.contains(&row.site.as_str())
        && row.keep_halftones
}

/// Whether `row` answers a transfer-function row by keeping the functions as a file
/// (`doc/adr/9431`).
///
/// `evidence` asks for more beside the file and withholds nothing: a page that could not be drawn
/// both ways is named as that, and the file and the history keep the function all the same.
fn preserves_the_transfer_functions(row: &Row) -> bool {
    row.remedy == Kind::Preserve
        && super::transfer::ROWS.contains(&row.site.as_str())
        && row.keep_transfer
}

/// `keep-media`, whose one word is `attach`.
///
/// A clip is the producer's bytes in whatever format it was recorded, so only a target that holds
/// a file of any type keeps it; laying it out on a page is not this key's answer, because playing
/// it is `CLAUDE.md`'s clause 13 exclusion and its poster is already `placement`'s.
fn keeps_the_media(tbl: &toml::Table, site: &str) -> Result<Option<Placement>, ConfigError> {
    match tbl.get("keep-media").and_then(Value::as_text) {
        None => Ok(None),
        Some("attach") => Ok(Some(Placement::Attach)),
        Some(_) => Err(ConfigError::WrongValue {
            line: tbl.line,
            site: site.to_owned(),
            key: "keep-media".to_owned(),
            wanted: "the string \"attach\"",
            found: "another word",
        }),
    }
}

/// `attached-pdf`, whose one word is `convert`.
fn converts_the_attached_pdfs(tbl: &toml::Table, site: &str) -> Result<bool, ConfigError> {
    match tbl.get("attached-pdf") {
        None => Ok(false),
        Some(word) if word.as_text() == Some("convert") => Ok(true),
        Some(_) => Err(ConfigError::WrongValue {
            line: tbl.line,
            site: site.to_owned(),
            key: "attached-pdf".to_owned(),
            wanted: "the string \"convert\"",
            found: "another value",
        }),
    }
}

/// What an `attached-pdf` row owes: it is a step before the pages a `preserve` row at an
/// embedded-file site lays its files out on, so it is read there and nowhere else. A key a row
/// cannot honour is an error naming the row.
fn check_attached_pdf_row(row: &Row) -> Result<(), ConfigError> {
    if !row.converts_attached_pdfs
        || (row.remedy == Kind::Preserve
            && row.placement == Some(Placement::Append)
            && super::prepare::ATTACHMENT_REQUIREMENTS.contains(&row.site.as_str()))
    {
        return Ok(());
    }
    Err(ConfigError::NotBuiltThatWay {
        line: row.line,
        site: row.site.clone(),
        asked: "attached-pdf = \"convert\"".to_owned(),
        why: PDF_CONVERTED_ONLY_BEFORE_ITS_PAGES,
    })
}

/// Why `attached-pdf` is refused away from a row that lays embedded files out as pages.
const PDF_CONVERTED_ONLY_BEFORE_ITS_PAGES: &str = "attached-pdf keeps an attached PDF as a file, \
     converted to a part of PDF/A the target admits, before the row lays what is left out as pages, \
     so it is read on a remedy = \"preserve\", placement = \"append\" row at \
     embedded-files/embedded-file-is-itself-pdfa or \
     embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile and nowhere else";

/// The section 6.3.1 rows whose removal takes a Screen or a Movie annotation.
///
/// ISO 19005-4 section 6.3.1: "the Sound, Screen and Movie types shall not be permitted". The
/// part 2 row is listed because a configuration is read once for every target it may meet, and
/// at part 2 the key is then refused by [`check_media_row`]'s target test rather than ignored.
pub(super) const MEDIA_SITES: [&str; 2] = [
    "annotations/subtype-defined-in-iso-32000-1",
    "annotations/subtype-defined-in-iso-32000-2",
];

/// What a `keep-media` row owes, checked once.
///
/// The key keeps the clip beside the poster `preserve` keeps, so it is read on a `preserve` row
/// at a `MEDIA_SITES` row and nowhere else; and the clip is not itself PDF/A, so ISO 19005-4
/// section 6.9's first item admits it only where Annex A.2 or B.4 relaxes it to "any type" —
/// PDF/A-4f and PDF/A-4e. A key it cannot honour is an error naming the row, never a key read and
/// then not carried out.
fn check_media_row(row: &Row, target: Target) -> Result<(), ConfigError> {
    if row.keep_media.is_none() {
        return Ok(());
    }
    if row.remedy != Kind::Preserve || !MEDIA_SITES.contains(&row.site.as_str()) {
        return Err(ConfigError::NotBuiltThatWay {
            line: row.line,
            site: row.site.clone(),
            asked: "keep-media = \"attach\"".to_owned(),
            why: MEDIA_KEPT_ONLY_BESIDE_ITS_POSTER,
        });
    }
    if requirement_binds(&row.site, target) && !holds_a_file_unchanged(target) {
        return Err(ConfigError::NotBuiltThatWay {
            line: row.line,
            site: row.site.clone(),
            asked: format!("keeping a media clip as a file at the target {target}"),
            why: ATTACHING_NEEDS_A_FLAVOUR,
        });
    }
    Ok(())
}

/// Why `keep-media` is refused away from a `preserve` row at a section 6.3.1 subtype row.
const MEDIA_KEPT_ONLY_BESIDE_ITS_POSTER: &str = "keep-media keeps a removed Screen or Movie \
     annotation's clip as an embedded file beside the poster a preserve row keeps, so it is read \
     on a remedy = \"preserve\" row at annotations/subtype-defined-in-iso-32000-1 or \
     annotations/subtype-defined-in-iso-32000-2 and nowhere else";

/// `write-mode`, whose two words are [`WriteModeSource`]'s.
fn write_mode_key(tbl: &toml::Table, site: &str) -> Result<Option<WriteModeSource>, ConfigError> {
    match tbl.get("write-mode").and_then(Value::as_text) {
        None => Ok(None),
        Some(word) => {
            WriteModeSource::parse(word)
                .map(Some)
                .ok_or_else(|| ConfigError::WrongValue {
                    line: tbl.line,
                    site: site.to_owned(),
                    key: "write-mode".to_owned(),
                    wanted: "either \"program\" or \"stream\"",
                    found: "another word",
                })
        }
    }
}

/// `source`, whose one word is `shipped-cmaps` (`doc/adr/1286`).
fn source_key(tbl: &toml::Table, site: &str) -> Result<bool, ConfigError> {
    match tbl.get("source").and_then(Value::as_text) {
        None => Ok(false),
        Some("shipped-cmaps") => Ok(true),
        Some(_) => Err(ConfigError::WrongValue {
            line: tbl.line,
            site: site.to_owned(),
            key: "source".to_owned(),
            wanted: "the string \"shipped-cmaps\"",
            found: "another word",
        }),
    }
}

/// `unmapped`, whose four words are [`Unmapped`]'s; a row saying nothing states `carry`, which
/// loses nothing (`doc/questions/A2257`, ADR 6533).
fn unmapped_key(tbl: &toml::Table, site: &str) -> Result<Unmapped, ConfigError> {
    match tbl.get("unmapped").and_then(Value::as_text) {
        None => Ok(Unmapped::Carry),
        Some(word) => Unmapped::parse(word).ok_or_else(|| ConfigError::WrongValue {
            line: tbl.line,
            site: site.to_owned(),
            key: "unmapped".to_owned(),
            wanted: "one of \"extension-schema\", \"carry\", \"discard\" or \"stop\"",
            found: "another word",
        }),
    }
}

/// One row as a built `supply`, where it is one.
///
/// An empty table is **not** an error: `doc/profiles/keep-everything.toml` writes `role-map = { }`
/// with the note *an empty map stops*, and the same reading holds here — an operator who has not
/// yet filled the table in has stated no fact, so the site keeps its refusal and [`Configuration::unbuilt`]
/// says so. Erroring instead would make a half-written profile unloadable rather than inert.
fn supplied(row: &Row) -> Option<Supply> {
    if row.remedy != Kind::Supply || !SUPPLIABLE.contains(&row.site.as_str()) {
        return None;
    }
    let fact = match row.site.as_str() {
        "graphics/separations-of-one-name-agree" => Supplied::SeparationWinner(row.winner?),
        "fonts/embedded-cmap-states-its-own-write-mode" => Supplied::WriteMode(row.write_mode?),
        "optional-content/configuration-names" => Supplied::ConfigurationNames {
            template: row.name_template.clone()?,
            repeated: row.repeated_name_template.clone(),
        },
        super::languages::CATALOG_SITE | super::languages::MARKED_SITE => Supplied::Language {
            tag: row.language.clone()?,
        },
        super::prepare::FIELDS_SITE if row.field_descriptions.is_empty() => return None,
        super::prepare::FIELDS_SITE => Supplied::FieldDescriptions {
            by_field: row.field_descriptions.clone(),
        },
        super::roles::SITE if row.role_map.is_empty() && row.role_map_preset.is_none() => {
            return None;
        }
        super::roles::SITE => Supplied::RoleMap {
            by_type: row.role_map.clone(),
            preset: row.role_map_preset,
        },
        super::icc::SITE | super::icc::SITE_FOUR => {
            let (description, copyright) = row.profile_text.clone();
            if description.is_none() && copyright.is_none() {
                return None;
            }
            Supplied::ProfileText {
                description,
                copyright,
            }
        }
        _ if row.media_types.is_empty() => return None,
        _ => Supplied::MediaTypes {
            by_extension: row.media_types.clone(),
            unlisted_general: row.unlisted == Kind::Discard,
        },
    };
    Some(Supply {
        site: row.site.clone(),
        fact,
    })
}

/// One `[tool."…"]` block read into a [`Tool`].
///
/// Every key but `args` is required, and `doc/rfc/0007` section 4.3 states the reason for the two
/// that look like they could have defaults: *the right value is a property of the tool and a wrong
/// default is worse than an absent one*.
fn declared_tool(tbl: &toml::Table) -> Result<Tool, ConfigError> {
    let name = tbl.path.get(1).cloned().unwrap_or_default();
    let missing = |key: &'static str, why: &'static str| ConfigError::ToolWithout {
        line: tbl.line,
        tool: name.clone(),
        key,
        why,
    };
    let wrong = |key: &'static str, value: String, wanted: &'static str| ConfigError::ToolValue {
        line: tbl.line,
        tool: name.clone(),
        key,
        value,
        wanted,
    };
    let program = tbl
        .get("program")
        .and_then(Value::as_text)
        .ok_or_else(|| missing("program", NO_PROGRAM))?;
    let args: Vec<String> = tbl
        .get("args")
        .and_then(Value::as_list)
        .map_or_default(|items| items.into_iter().map(str::to_owned).collect());
    for argument in &args {
        if let Some(unknown) = unknown_placeholder(argument) {
            return Err(ConfigError::UnknownPlaceholder {
                line: tbl.line,
                tool: name.clone(),
                placeholder: unknown,
            });
        }
    }
    let expects = tbl
        .get("expects")
        .and_then(Value::as_text)
        .ok_or_else(|| missing("expects", NO_EXPECTS))?;
    if !is_media_type(expects) {
        return Err(wrong("expects", expects.to_owned(), "a MIME media type"));
    }
    let timeout = tbl
        .get("timeout")
        .and_then(Value::as_text)
        .ok_or_else(|| missing("timeout", NO_TIMEOUT))?;
    let timeout = duration(timeout).ok_or_else(|| {
        wrong(
            "timeout",
            timeout.to_owned(),
            "a time such as 60s, 5m or 2h",
        )
    })?;
    let limit = tbl
        .get("output-limit")
        .and_then(Value::as_text)
        .ok_or_else(|| missing("output-limit", NO_OUTPUT_LIMIT))?;
    let output_limit = size(limit).ok_or_else(|| {
        wrong(
            "output-limit",
            limit.to_owned(),
            "a size such as 64MiB, 512KiB or 1GiB",
        )
    })?;
    Ok(Tool {
        name,
        program: PathBuf::from(program),
        args,
        expects: expects.to_owned(),
        bounds: Bounds {
            timeout,
            output_limit,
        },
    })
}

/// Why `program` has no default.
const NO_PROGRAM: &str = "a tool is a program on this operator's machine and there is nothing to \
     guess; write the path the operating system will execute";

/// Why `expects` has no default.
const NO_EXPECTS: &str = "doc/rfc/0007 section 4.2: what comes back is not trusted, so the tool \
     declares what it promises to produce and the converter checks it — a tool returning something \
     other than what it promised would otherwise put arbitrary bytes into an archive";

/// Why `timeout` has no default.
const NO_TIMEOUT: &str = "doc/rfc/0007 section 4.3: an external program is unbounded by nature, \
     and the right timeout is a property of the tool, so a wrong default would be worse than an \
     absent one";

/// Why `output-limit` has no default.
const NO_OUTPUT_LIMIT: &str = "doc/rfc/0007 section 4.3, the same argument as the timeout's: what \
     a tool may produce is a property of the tool, and a result past the limit is a failure named \
     rather than a truncation carried into an archive";

/// The first `{…}` in an argument that is not one this converter substitutes.
fn unknown_placeholder(argument: &str) -> Option<String> {
    let mut rest = argument;
    while let Some(open) = rest.find('{') {
        let after = rest.get(open..)?;
        let close = after.find('}')?;
        let placeholder = after.get(..=close)?;
        if !PLACEHOLDERS.contains(&placeholder) {
            return Some(placeholder.to_owned());
        }
        rest = after.get(close.saturating_add(1)..)?;
    }
    None
}

/// Whether a string is a MIME media type as Internet RFC 2046 composes one: a type and a subtype.
pub(super) fn is_media_type(value: &str) -> bool {
    let mut halves = value.splitn(2, '/');
    let (Some(top), Some(sub)) = (halves.next(), halves.next()) else {
        return false;
    };
    let token = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|byte| byte.is_ascii_graphic() && byte != b'/')
    };
    token(top) && token(sub)
}

/// A time written as a count and a unit: `500ms`, `60s`, `5m`, `2h`.
fn duration(value: &str) -> Option<Duration> {
    for (suffix, scale) in [
        ("ms", Duration::from_millis(1)),
        ("s", Duration::from_secs(1)),
        ("m", Duration::from_mins(1)),
        ("h", Duration::from_hours(1)),
    ] {
        let Some(count) = value.strip_suffix(suffix) else {
            continue;
        };
        let count: u32 = count.parse().ok()?;
        return scale.checked_mul(count);
    }
    None
}

/// A size written as a count and a binary unit: `4096B`, `512KiB`, `256MiB`, `1GiB`.
fn size(value: &str) -> Option<u64> {
    // Longest suffix first: every one of the three binary units ends in `B`, so testing `B`
    // before them would read `512KiB` as a count of `512Ki` bytes and refuse it.
    for (suffix, scale) in [
        ("KiB", 1_u64 << 10),
        ("MiB", 1 << 20),
        ("GiB", 1 << 30),
        ("B", 1),
    ] {
        let Some(count) = value.strip_suffix(suffix) else {
            continue;
        };
        let count: u64 = count.parse().ok()?;
        return count.checked_mul(scale);
    }
    None
}

/// `on-failure` is one step; an ordered answer is `try` (`A706`, `doc/rfc/0014` section 3).
fn check_fallback(tbl: &toml::Table, site: &str) -> Result<(), ConfigError> {
    match tbl.get("on-failure") {
        None | Some(Value::Text(_)) => Ok(()),
        Some(Value::List(_)) => Err(ConfigError::FallbackChain {
            line: tbl.line,
            site: site.to_owned(),
        }),
        Some(other) => Err(ConfigError::WrongValue {
            line: tbl.line,
            site: site.to_owned(),
            key: "on-failure".to_owned(),
            wanted: "a remedy word",
            found: other.kind(),
        }),
    }
}

/// Well-known site keys whose value is a boolean, checked so a typo is caught rather than ignored.
///
/// A site documents its own keys (`doc/rfc/0007` section 3), and the reader does not know most of
/// them — but the ones the shipped profiles use most are flags, and `fresh-packet = "yes"` is a
/// mistake worth naming rather than passing over. A key whose remedy no version carries out yet is
/// still validated for shape, so a configuration written against the format is well formed before
/// the remedy that reads it exists.
const BOOLEAN_KEYS: &[&str] = &[
    "keep-attachment",
    "construct",
    "fresh-packet",
    "attach-source",
];

/// Well-known site keys whose value is an inline table (the `supply` kind's, section 0.2).
const MAP_KEYS: &[&str] = &["media-types", "role-map", "colourants", "schemas"];

/// Checks the well-known keys hold the shape they are documented to.
fn check_key_shapes(tbl: &toml::Table, site: &str) -> Result<(), ConfigError> {
    for entry in &tbl.entries {
        let wanted = if BOOLEAN_KEYS.contains(&entry.key.as_str()) {
            Some(("a boolean", entry.value.as_bool().is_some()))
        } else if MAP_KEYS.contains(&entry.key.as_str()) {
            Some(("an inline table", entry.value.as_map().is_some()))
        } else {
            None
        };
        if let Some((wanted, ok)) = wanted
            && !ok
        {
            return Err(ConfigError::WrongValue {
                line: entry.line,
                site: site.to_owned(),
                key: entry.key.clone(),
                wanted,
                found: entry.value.kind(),
            });
        }
    }
    // `keep-attachment` at ISO 19005-4 section 6.3.1's `FileAttachment` row is the construction
    // rather than a choice: the removal files the annotation's file in `/EmbeddedFiles` whatever
    // the row says, so `false` would be read and not done (`doc/adr/2067` section 4).
    if site == KEPT_ATTACHMENT_SITE
        && tbl.get("keep-attachment").and_then(Value::as_bool) == Some(false)
    {
        return Err(ConfigError::NotBuiltThatWay {
            line: tbl.line,
            site: site.to_owned(),
            asked: "keep-attachment = false".to_owned(),
            why: ATTACHMENT_ALWAYS_KEPT,
        });
    }
    Ok(())
}

/// The row whose removal keeps the file the annotation names.
const KEPT_ATTACHMENT_SITE: &str = "annotations/file-attachment-only-in-embedded-file-files";

/// Why a `FileAttachment` annotation's file cannot be discarded with it.
const ATTACHMENT_ALWAYS_KEPT: &str = "a FileAttachment annotation removed at PDF/A-4 or PDF/A-4e \
     has its file filed in the document's EmbeddedFiles tree, which both flavours admit, so only \
     the marker on the page is lost. Removing the attachment as well is a second loss nothing \
     asks for and is not built; remove the key, or answer embedded-files/embedded-file-is-itself-\
     pdfa-in-the-plain-profile with discard where the file itself is the problem";

/// What narrows a site row beyond its identifier.
///
/// Two qualifiers, both `doc/rfc/0007` and the mitigations catalogue argue the site key needs:
/// `doc/rfc/0007` section 4.6's **target** (a remedy differs in kind by target) and section 5b.2's
/// **shape** (one requirement splits into two shapes with different answers — a blend mode written
/// as an array against a bare name, an inline image's `LZWDecode` against its `Crypt` filter).
/// Both select: the target against the conversion's own target, the shape against
/// [`super::decision::shapes`], which states each split requirement's halves and which of them
/// [`super::decision::REMEDIES`] answers.
enum Qualifier<'a> {
    /// `[site."x"]` — applies to every target and to both halves of a split requirement.
    None,
    /// `[site."x".target."<t>"]`.
    Target(&'a str),
    /// `[site."x".shape."<s>"]` — the half of a split requirement this row answers.
    Shape(&'a str),
}

/// The qualifier a site header carries, or the error naming a malformed one.
fn qualifier<'a>(tbl: &'a toml::Table, site: &str) -> Result<Qualifier<'a>, ConfigError> {
    match tbl.path.as_slice() {
        [_, _] => Ok(Qualifier::None),
        [_, _, marker, value] if marker == "target" => Ok(Qualifier::Target(value.as_str())),
        [_, _, marker, value] if marker == "shape" => Ok(Qualifier::Shape(value.as_str())),
        _ => Err(ConfigError::UnknownTargetQualifier {
            line: tbl.line,
            site: site.to_owned(),
            qualifier: tbl.path.get(2).cloned().unwrap_or_default(),
        }),
    }
}

/// Validates a site header's qualifier: a target one must name a target, a shape one a shape the
/// requirement actually splits into.
///
/// `doc/rfc/0007` section 3.1's enumerability rule reaches the shape as it reaches the site: a
/// header naming a shape no requirement has is an error naming both, because the alternative is a
/// row an operator believes they wrote and nothing reads.
fn check_qualifier(tbl: &toml::Table, site: &str) -> Result<(), ConfigError> {
    match qualifier(tbl, site)? {
        Qualifier::Target(value) if Target::parse(value).is_none() => {
            Err(ConfigError::UnknownTargetQualifier {
                line: tbl.line,
                site: site.to_owned(),
                qualifier: value.to_owned(),
            })
        }
        Qualifier::Shape(name)
            if !decision::shapes(site)
                .iter()
                .any(|shape| shape.name == name) =>
        {
            Err(ConfigError::UnknownShapeQualifier {
                line: tbl.line,
                site: site.to_owned(),
                qualifier: name.to_owned(),
                shapes: shape_names(site),
            })
        }
        _ => Ok(()),
    }
}

/// The shapes a requirement splits into, for an error a person can act on.
fn shape_names(site: &str) -> String {
    let names: Vec<&str> = decision::shapes(site)
        .iter()
        .map(|shape| shape.name)
        .collect();
    if names.is_empty() {
        "it splits into none".to_owned()
    } else {
        format!("its shapes are {}", names.join(", "))
    }
}

/// Whether a site row applies to this conversion.
///
/// An unqualified row applies to every target; a target-qualified one only to the target it names
/// (`doc/rfc/0007` section 4.6, why the same profile works with all six targets — the 4f-only answer
/// sits behind a qualifier the other five skip).
///
/// A shape-qualified row applies to the half this converter answers and is inert for the other,
/// which is [`super::decision::SHAPES`]'s `answered` column and therefore
/// [`super::decision::REMEDIES`] read once rather than restated here. That keeps
/// `doc/pdf-a-mitigations.md` section 14's first finding true in the direction it cares about: an
/// operator who answered the half with a rewrite behind it has not thereby answered the half whose
/// honest answer is still the refusal its requirement carries.
fn applies_to(tbl: &toml::Table, target: Target) -> bool {
    let site = tbl.path.get(1).map_or("", String::as_str);
    match qualifier(tbl, site) {
        Ok(Qualifier::None) => true,
        Ok(Qualifier::Target(value)) => Target::parse(value) == Some(target),
        Ok(Qualifier::Shape(name)) => decision::shapes(site)
            .iter()
            .any(|shape| shape.name == name && shape.answered),
        Err(_) => false,
    }
}

/// Reads a `[depart."<id>"]` table into a [`Departure`], where the target binds the requirement.
fn departure(tbl: &toml::Table, target: Target) -> Result<Option<Departure>, ConfigError> {
    let requirement = tbl.path.get(1).cloned().unwrap_or_default();
    let media_types = string_list(tbl, "media-type");
    let relationships = string_list(tbl, "relationship");
    let Some(reason) = tbl.get("reason").and_then(Value::as_text) else {
        return Err(ConfigError::DepartureWithoutReason {
            line: tbl.line,
            requirement,
        });
    };
    let departure = Departure {
        requirement: requirement.clone(),
        media_types,
        relationships,
        reason: reason.to_owned(),
    };
    if !departure.is_built() {
        return Err(ConfigError::UnsupportedDeparture {
            line: tbl.line,
            requirement,
        });
    }
    // A departure from a requirement the target does not bind is inert — the rule is not in force,
    // so there is nothing to depart from. It is read and validated, and simply does not apply.
    Ok(requirement_binds(&requirement, target).then_some(departure))
}

/// A key's value read as a list of strings, empty where the key is absent.
fn string_list(tbl: &toml::Table, key: &str) -> Vec<String> {
    tbl.get(key)
        .and_then(Value::as_list)
        .map_or_default(|items| items.into_iter().map(str::to_owned).collect())
}

/// The losses the conversion asks about itself, at every target, whichever requirement binds.
///
/// A rewrite invalidates every signature in the source whatever requirement asked for it, so
/// `super::signature_decision` puts [`Loss::SignatureAssertion`]'s question to every signed
/// source at every target — and ISO 19005-4 has no requirement a part 4 profile could answer it
/// at. The loss is the same at both parts (`doc/pdfa-remedies.md` section 5 keys it by loss: the
/// output carries no signature), so a `discard` at a row whose answer is that loss authorises it
/// wherever the conversion asks, and a profile that wants a part 4 signature kept says so with a
/// target-qualified `stop` at the same row (`doc/adr/2542`).
///
/// [`Loss::PressAssumed`] is asked at every target for another reason: its row is part 4's, but
/// whether a profile accepts a real press assumed for colour the file never characterised also
/// decides which CMYK output intent a part 2 conversion writes — the shipped real press, or the
/// profile of this renderer's own inks (A780, `doc/adr/2701`).
///
/// [`Loss::CountedCharacter`] is asked wherever a page's text is written again, and the text under a
/// picture is at every target, while the rows that state it bind the levels that ask a character of a
/// code (ADR 10626).
const ASKED_AT_EVERY_TARGET: [Loss; 3] = [
    Loss::SignatureAssertion,
    Loss::PressAssumed,
    Loss::CountedCharacter,
];

/// The losses a site's answer takes beside the ones its row in the decision table names, each found
/// where the converter answers the site and none of them conditional on anything a table states.
///
/// - An appearance dictionary whose annotation selects no normal appearance is written showing the
///   nothing the window draws, at `unselected-appearance` (ADR 7093).
/// - A byte that is no digit in a hexadecimal string, and an `ri` operand naming no intent, are
///   written as this reader draws them, at `content-as-drawn` (ADR 3735, `doc/adr/3997`).
/// - The two rows about a destination profile's own bytes are answered by the profile that takes its
///   place, where this reader drew through it (ADR 9816).
/// - The header's lowering removes a graphics state's halftone origin, at `halftone` (ADR 6917).
/// - The font row's one decision carries every loss of the embedding, a `/CIDToGIDMap` this reader
///   refused among them (ADR 7382), and the row for a `/DescendantFonts` that names no one `CIDFont`
///   is answered by the same decision (`doc/adr/2262`).
///
/// `overprint-mode` is not here. A `/DefaultCMYK` makes a mark `ICCBased`, and ISO 19005-2 and ISO
/// 19005-4 section 6.2.4.2 then ask the mode to be 0: the requirement that takes the loss is that
/// one, and it is its own row that is asked ([`super::overprint::SITE`], `doc/adr/2749`).
const TAKEN_BESIDE: &[(&str, Losses)] = &[
    (
        "annotations/appearance-dictionary-holds-only-normal",
        Losses::one(Loss::UnselectedAppearance),
    ),
    (
        super::fenced::STRAY_BYTES,
        Losses::one(Loss::ContentAsDrawn),
    ),
    (
        super::fenced::RENDERING_INTENT_OPERATOR,
        Losses::one(Loss::ContentAsDrawn),
    ),
    (
        "graphics/destination-profile-carries-the-tags-its-class-requires",
        Losses::one(Loss::DestinationProfileReplaced),
    ),
    (
        "graphics/destination-profile-states-a-correct-profile-id",
        Losses::one(Loss::DestinationProfileReplaced),
    ),
    (super::header::SITE, Losses::one(Loss::Halftone)),
    (
        FONTS_EMBEDDED,
        Losses::one(Loss::RefusedMapAsDrawn).with(Loss::StandInOutlines),
    ),
    (
        super::fonts::DESCENDANT_ROW,
        Losses::one(Loss::MachineFace)
            .with(Loss::SubstituteStretch)
            .with(Loss::GlyphsFromToUnicode)
            .with(Loss::LayoutFromThisViewer)
            .with(Loss::UnreadableProgram)
            .with(Loss::RefusedMapAsDrawn),
    ),
];

/// The font row, whose `discard` keeps its own pages as pictures where no face can be embedded.
const FONTS_EMBEDDED: &str = super::fonts::EMBEDDED_PROGRAMS;

/// Whether the decision table answers `site` with the `/DefaultCMYK` of the `DeviceCMYK` row, which is
/// written beside the pictures of the pages a mark is blended in four components on (`doc/adr/3358`)
/// and so costs `site` the pictures' losses, though its own fault is on no such page (ADR 10017).
fn answered_beside_a_picture(site: &str) -> bool {
    REMEDIES.iter().any(|remedy| {
        remedy.requirement == site && remedy.answer == Answer::RgbUnderPartTwoOrFour(None)
    })
}

/// What [`TAKEN_BESIDE`] names at `site`.
fn taken_beside(site: &str) -> Losses {
    TAKEN_BESIDE
        .iter()
        .filter(|(named, _)| *named == site)
        .fold(Losses::default(), |held, (_, losses)| held.and(*losses))
}

/// The set holding every loss of `losses`.
fn losses_of(losses: &[Loss]) -> Losses {
    losses.iter().copied().fold(Losses::default(), Losses::with)
}

/// The requirement identifier → [`Losses`] map: every loss a site's answer can take.
///
/// The one place a `discard` becomes a built authorisation. Read off [`REMEDIES`], its conditional
/// losses and [`TAKEN_BESIDE`], so that `discard` says *I accept what this site costs* and one
/// decision there carries every loss it incurs (`doc/adr/1209`, `doc/adr/2262`): a loss a site
/// takes and does not list here could be accepted at no site, and the document would be refused
/// under the profile that says to take it (ADR 9869). A row waiting on bytes rather than on a
/// document costs nothing and contributes none.
fn loss_sites() -> BTreeMap<&'static str, Losses> {
    let mut sites: BTreeMap<&'static str, Losses> = BTreeMap::new();
    for remedy in REMEDIES {
        let stated = match remedy.answer {
            Answer::Loses(loss, _) => Losses::one(loss),
            _ => Losses::default(),
        };
        let losses = decision::conditional(remedy.requirement)
            .map_or(stated, |conditional| stated.and(conditional.losses()));
        let held = sites.entry(remedy.requirement).or_default();
        *held = held.and(losses);
    }
    for (site, losses) in TAKEN_BESIDE {
        let held = sites.entry(*site).or_default();
        *held = held.and(*losses);
    }
    sites.retain(|_, losses| !losses.is_empty());
    sites
}

/// The losses `row`'s own answer admits at its own site.
fn admitted_by(row: &Row, losses: &BTreeMap<&'static str, Losses>) -> Losses {
    let own = losses.get(row.site.as_str()).copied().unwrap_or_default();
    // A forbidden-annotation row whose second step is `discard` admits the removal's loss as a
    // `discard` row does (ADR 8942): that step takes the annotation itself where no page carries
    // its marks.
    let discards = row.remedy == Kind::Discard
        || (keeps_marks_per_annotation(row) && row.on_failure == Kind::Discard)
        || keeps_the_claim(row);
    let mut admitted = if discards { own } else { Losses::default() }.and(row.named);
    if row.pictured {
        admitted = admitted.and(PICTURE);
    }
    // The font row's three keys are the older spelling of `discard:<loss>` at that site
    // (`doc/adr/2394`, `doc/adr/2829`, `doc/adr/2830`).
    if row.site == FONTS_EMBEDDED {
        for (key, loss) in [
            (row.text_as_image, Loss::TextAsImage),
            (row.glyphs_from_to_unicode, Loss::GlyphsFromToUnicode),
            (row.unreadable_program, Loss::UnreadableProgram),
        ] {
            if key == Kind::Discard {
                admitted = admitted.with(loss);
            }
        }
    }
    admitted
}

impl Row {
    /// Whether the row answers some of its site and stops for the rest: one named loss, or the page
    /// kept as a picture.
    fn answers_in_part(&self) -> bool {
        self.remedy == Kind::Stop && (!self.named.is_empty() || self.pictured)
    }
}

/// A site whose loss a configuration admits only at another site
/// ([`Configuration::admitted_only_elsewhere`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmittedElsewhere {
    /// The site that takes nothing.
    pub site: &'static str,
    /// The losses of the site that another site admits.
    pub losses: Losses,
    /// Whether the font row's `discard` would have been read as keeping this site's page as a
    /// picture.
    pub pictured: bool,
    /// Whether the configuration answers the site `stop`, rather than saying nothing of it.
    pub stops: bool,
    /// The sites that admit them.
    pub admitted_at: Vec<String>,
}

impl AdmittedElsewhere {
    /// The site, what is not taken there and the answer to write, as one sentence.
    #[must_use]
    pub fn sentence(&self) -> String {
        let mut steps: Vec<String> = self
            .losses
            .iter()
            .map(|loss| format!("\"{}{}\"", steps::DISCARD_ONE, loss.word()))
            .collect();
        if self.pictured {
            steps.push(format!("\"{PICTURE_PAGE}\""));
        }
        format!(
            "{:?} {}, and an answer is taken only at the site it names: what this configuration \
             accepts at {} is not taken here. To take it here too, answer the site: \
             [site.{:?}] try = [{}]",
            self.site,
            if self.stops {
                "is answered `stop`"
            } else {
                "is not answered"
            },
            self.admitted_at.join(", "),
            self.site,
            steps.join(", ")
        )
    }
}

/// The losses [`loss_sites`] names at one site.
pub(crate) fn losses_at(site: &str) -> Option<Losses> {
    loss_sites().get(site).copied()
}

/// Whether one row is answered by handing an attachment to a declared program.
///
/// Two remedy words reach the same mechanism, and that is deliberate rather than an accident of
/// the reader: `derive` says *make a new representation*, and `preserve` with
/// [`Placement::Attach`] says *keep this attachment an attachment* — which at a target admitting
/// only conforming attachments is the same act, and the report says it was derived because it
/// was. `doc/rfc/0007` section 4.6's table is the argument, and wiring the two together is what
/// keeps the second from being a second implementation of the first.
fn answers_by_derivation(row: &Row) -> bool {
    if !DERIVABLE.contains(&row.site.as_str()) {
        return false;
    }
    row.remedy == Kind::Derive
        || (row.remedy == Kind::Preserve && row.placement == Some(Placement::Attach))
}

/// The row that grants `loss` at `target` and states it: a row binding there whose `discard` step
/// is `append-statement`, at a site whose decision-table answer costs that loss — the row
/// [`Configuration::authorisations`] reads the loss from (ADR 6949).
///
/// `None` where no such row states the loss, so a loss taken without one is taken unstated, as a
/// `discard` takes it.
pub(crate) fn row_stating(
    preservations: &[Preservation],
    loss: Loss,
    target: Target,
) -> Option<&Preservation> {
    let losses = loss_sites();
    preservations.iter().find(|preservation| {
        preservation.statement.is_some()
            && !preservation.by_page
            && requirement_binds(&preservation.site, target)
            && losses
                .get(preservation.site.as_str())
                .is_some_and(|answered| answered.contains(loss))
    })
}

/// Whether a requirement identifier names a requirement the target binds.
fn requirement_binds(id: &str, target: Target) -> bool {
    table::requirements().any(|requirement| requirement.id == id && requirement.binds(target))
}

/// Every embedded file the departure predicate is asked about: its name, media type and
/// relationship.
///
/// The population is ISO 19005-2 section 6.8's — every file specification dictionary carrying an
/// `/EF`. The media type is the embedded stream's own `/Subtype`, which §7.11.4.1's Table 44 makes a MIME
/// media type; the relationship is §7.11.3's Table 43 `/AFRelationship`, defaulting to
/// `Unspecified`. Walking every object with an `/EF` mirrors what the validator's predicate does,
/// so *only XML* means only XML by the same reckoning the requirement was failed on.
fn embedded_files(document: &Document) -> Vec<(String, Option<String>, String)> {
    let mut out = Vec::new();
    for number in document.xref().object_numbers() {
        let object = document.get(document.defined_id(number));
        let Some(specification) = object.as_dict() else {
            continue;
        };
        let files = document.get_key(specification, "EF");
        let Some(files) = files.as_dict() else {
            continue;
        };
        let name = specification_name(document, specification);
        let media_type = ["F", "UF", "DOS", "Mac", "Unix"]
            .into_iter()
            .find_map(|key| {
                let stream = document.get_key(files, key);
                let stream = stream.as_stream()?;
                let subtype = document.get_key(&stream.dict, "Subtype");
                subtype.as_name()?.as_str().map(str::to_owned)
            });
        let relationship = document
            .get_key(specification, "AFRelationship")
            .as_name()
            .and_then(|name| name.as_str().map(str::to_owned))
            .unwrap_or_else(|| "Unspecified".to_owned());
        out.push((name, media_type, relationship));
    }
    out
}

/// A file specification's own name, for a report a person reads.
///
/// §7.11.3's Table 43 makes `/UF` and `/F` the same file name written twice in two types, and the
/// Unicode one is preferred where the file states both — `pdf_syntax::text_string` is §7.9.2.2's
/// decoding. Shared with [`super::remedies`], which needs the same name for the same file.
pub(super) fn specification_name(
    document: &Document,
    specification: &pdf_syntax::object::Dictionary,
) -> String {
    for key in ["UF", "F"] {
        if let Some(bytes) = document.get_key(specification, key).as_string() {
            return pdf_syntax::text_string(bytes);
        }
    }
    "an unnamed embedded file".to_owned()
}

use super::decision::Authorisations;

/// One refusal site a configuration may answer, for `--remedy-sites --to <target>`.
///
/// `doc/rfc/0007` section 3.1: every site is enumerable, printed *from the same table the converter
/// decides from* so a site cannot exist undocumented and a configuration naming one that does not
/// exist is an error rather than an ignored line.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per remedy a configuration may answer this site with, and they are \
              independent of each other: a site can take a discard and a page, or a tool and a \
              departure. An enumeration would say they were exclusive, which is the thing \
              doc/rfc/0007 section 3.1's listing must not say"
)]
pub struct Site {
    /// The requirement identifier — the site's key in a configuration.
    pub requirement: &'static str,
    /// Its clause, as cited for the target asked for.
    pub citation: String,
    /// The losses a built `discard` at this site authorises, where one is built.
    pub built_discard: Option<Losses>,
    /// Whether this site is one of the two the XML departure may name.
    pub departable: bool,
    /// Whether a configuration may answer this site with `derive`, which runs an external program.
    ///
    /// **The flag `--remedy-sites` prints [`UNTRUSTED_INPUT_WARNING`] beside**, which is
    /// `doc/questions/A56`'s answer: the warning lives where an operator configures a tool rather
    /// than in a security document nobody opens, and the two places an operator meets a tool are
    /// the shipped profiles' `[tool.…]` blocks and this list.
    pub takes_a_tool: bool,
    /// Whether a configuration may answer this site with `supply` — the operator's own fact.
    pub takes_a_supplied_fact: bool,
    /// Whether a configuration may answer this site with `preserve` by an appended page.
    ///
    /// `doc/adr/1014`'s amendment, and the listing says so because `doc/rfc/0007` section 3.1
    /// makes enumerability a gate: a remedy a configuration may name and this listing does not
    /// mention is a site that exists undocumented.
    pub takes_a_page: bool,
    /// Whether a configuration may answer this site with `preserve` and a tool that fetches the
    /// bytes the file keeps outside itself.
    ///
    /// `doc/adr/1209`. The tool is the operator's own program under the operator's own trust,
    /// which is the whole reason it is a tool rather than a rule of this program's: §7.11.5's
    /// `/FS` `/URL` names a locator, and fetching one is a network operation `CLAUDE.md`
    /// principle 3 will not acquire.
    pub takes_a_fetched_file: bool,
    /// What a `preserve` keeping the object where it is does at this site, where one is built.
    ///
    /// `in_place_preservation`'s sentence, carried so the listing names it (`doc/adr/1285`).
    pub preserves_in_place: Option<&'static str>,
    /// What a profile's own key, rather than this site's, answers here, where one does.
    ///
    /// A source the verb declines for its structure is no site's to answer (`[profile]
    /// recovered-structure`, `doc/adr/2502`), and a row that only that key lifts would otherwise
    /// be listed as a remedy not built (ADR 7294).
    pub answered_by_profile: Option<&'static str>,
    /// What this site's built answer waits on, where the decision table does not settle it.
    ///
    /// `doc/adr/1209`: a `Mechanical` row whose answer depends on the document's own geometry or
    /// on bytes the caller hands in is still a site an operator has something to say about, and
    /// the listing says which of the two it is.
    pub conditional: Option<super::Conditional>,
    /// The two halves a `[site."…".shape."<name>"]` header selects between, where the requirement
    /// fails for two reasons that take different answers; empty for every other site.
    ///
    /// `doc/adr/1211` built the qualifier and `doc/adr/1673` puts it in the listing: an operator
    /// who met the distinction only in the error naming a shape had answered the half they did
    /// not mean before learning there were two.
    pub shapes: Vec<SiteShape>,
    /// Whether the step `picture:page` answers this site: a fault a page holds, whose page is
    /// kept as the picture this reader draws of it where the site names the step, nothing before
    /// it answered and every place the validator keeps names a page or an object only pages reach
    /// (`doc/adr/2516`, ADR 9870). No row of the decision table shows it.
    pub photographed: bool,
    /// The kind of *no* the decision table answers this site with, where it refuses: a gap, the
    /// fence, or a target no conforming file can be made for are three different facts, and a
    /// listing that worded all three as a gap said something false about two (review 2320, L09).
    pub refusal: Option<SiteRefusal>,
}

/// A site's refusal in the decision table: its kind's word and its sentence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SiteRefusal {
    /// [`super::Because::word`].
    pub word: &'static str,
    /// [`super::Because::sentence`].
    pub sentence: &'static str,
    /// Whether nothing later in this project's life closes it: the fence, or no conforming file
    /// for this target ([`super::Because::TheFence`], [`super::Because::NotThisTarget`]).
    pub settled: bool,
}

impl Site {
    /// Whether some answer is built at this site: a `discard` authorising its loss, a tool, a
    /// supplied fact, a fetched file, an in-place `preserve`, a profile's own key, a condition
    /// the table settles, or the photograph. The question `--remedy-sites` asks of each site it
    /// lists, before it says which answer.
    #[must_use]
    pub fn has_a_built_answer(&self) -> bool {
        self.built_discard.is_some()
            || self.takes_a_tool
            || self.takes_a_supplied_fact
            || self.takes_a_fetched_file
            || self.preserves_in_place.is_some()
            || self.answered_by_profile.is_some()
            || self.conditional.is_some()
            || self.photographed
    }

    /// Whether this site is a gap: no answer is built, and the table's refusal is not one of
    /// the two kinds nothing later builds (the fence, and no conforming file for this target).
    /// What the listing's "not built yet" counts, and what `archive_unbuilt` ranks.
    #[must_use]
    pub fn is_a_gap(&self) -> bool {
        !self.has_a_built_answer() && !self.refusal.is_some_and(|refusal| refusal.settled)
    }
}

/// One half of a requirement that splits into two shapes, as `--remedy-sites` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SiteShape {
    /// The word a `[site."…".shape."<name>"]` header states.
    pub name: &'static str,
    /// Whether a row for this half is carried out; the other half keeps the refusal its
    /// requirement carries, so a row for it is inert (`config::applies_to`).
    pub answered: bool,
}

/// What an operator is agreeing to when they declare a `[tool.…]` block.
///
/// **`doc/questions/A56`, in the owner's chosen shape.** Of the options put, the owner chose *no
/// offer in the first version, warn at the configuration site*: this project cannot confine
/// somebody else's program to the standard `CLAUDE.md` principle 3 holds its own renderer to —
/// `LibreOffice` will not run under our seccomp profile — and a confinement profile written against
/// no particular program is a guess. So the honest thing is the sentence, in the place where the
/// decision is actually made.
///
/// It is printed by `--remedy-sites` for every site that takes a tool, and written above every
/// `[tool.…]` block in `doc/profiles/`.
pub const UNTRUSTED_INPUT_WARNING: &str =
    "this runs a program you chose, on a document you did not write";

/// Every refusal site the target binds, in clause order, for the enumeration.
///
/// A refusal site is a requirement the converter answers with a refusal or an authorised loss —
/// the ones a configuration has anything to say about. A requirement the writer meets by
/// construction, or that is already answered without a choice, is not a site: there is no refusal
/// to configure. The list is generated from [`super::census()`], so it is exactly the table the
/// converter decides from.
#[must_use]
pub fn sites(target: Target) -> Vec<Site> {
    use super::census::{Kind as Standing, Standing as Row};
    let losses = loss_sites();
    super::census::census(target)
        .filter_map(|(requirement, standing)| {
            // **`doc/adr/1209` widened this predicate.** A site is a requirement a configuration
            // has something to say about, and a row whose `Mechanical` answer the table does not
            // settle by itself is one: it still refuses documents until an operator supplies a
            // tool or authorises a loss, so leaving it out made the listing quietly untrue.
            let is_site = matches!(
                standing,
                Row::Refused(_) | Row::Remedy(Standing::Loses | Standing::Conditional(_))
            ) || losses.contains_key(requirement.id);
            if !is_site {
                return None;
            }
            Some(Site {
                requirement: requirement.id,
                citation: requirement
                    .clauses
                    .citation(target)
                    .unwrap_or_else(|| requirement.id.to_owned()),
                built_discard: losses.get(requirement.id).copied(),
                departable: Departure::SUPPORTED.contains(&requirement.id),
                takes_a_tool: DERIVABLE.contains(&requirement.id),
                takes_a_supplied_fact: SUPPLIABLE.contains(&requirement.id),
                takes_a_page: PRESERVABLE_BY_PAGE.contains(&requirement.id),
                takes_a_fetched_file: FETCHABLE.contains(&requirement.id),
                preserves_in_place: in_place_preservation(requirement.id),
                answered_by_profile: profile_answer(requirement.id),
                conditional: decision::conditional(requirement.id),
                shapes: decision::shapes(requirement.id)
                    .iter()
                    .map(|shape| SiteShape {
                        name: shape.name,
                        answered: shape.answered,
                    })
                    .collect(),
                photographed: super::fenced::pictured_by_its_own_step(requirement.id),
                refusal: if let Row::Refused(because) = &standing {
                    Some(SiteRefusal {
                        word: because.word(),
                        sentence: because.sentence(),
                        settled: matches!(
                            because,
                            super::Because::TheFence(_) | super::Because::NotThisTarget(_)
                        ),
                    })
                } else {
                    None
                },
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Loss;
    use pdf_archive::{Flavour, Level};

    const TWO_B: Target = Target::Two(Level::B);

    #[test]
    fn no_shipped_profile_states_a_key_the_reader_does_not_read() {
        // A profile documents what can be chosen and what each choice costs, so a key nothing reads
        // tells an operator of an answer they do not get (`doc/adr/9850`).
        let mut unread = Vec::new();
        for shipped in crate::profiles::SHIPPED {
            let _ = toml::asked::take();
            for target in Target::ALL {
                Configuration::read(shipped.text, target)
                    .unwrap_or_else(|error| panic!("{} at {target}: {error}", shipped.name));
            }
            let asked = toml::asked::take();
            for table in toml::parse(shipped.text).expect("a shipped profile parses") {
                for entry in &table.entries {
                    if !asked.contains(&(table.path.clone(), entry.key.clone())) {
                        unread.push(format!(
                            "{} line {}: {}",
                            shipped.name, entry.line, entry.key
                        ));
                    }
                }
            }
        }
        assert_eq!(unread, Vec::<String>::new());
    }

    #[test]
    fn the_sentences_about_attachments_and_outside_data_name_the_answers_that_exist() {
        // A derive whose tool fails does not fall back to the removal, but the removal is built.
        assert!(ONLY_STOP_ON_FAILURE.contains("--authorise embedded-file"));
        assert!(!ONLY_STOP_ON_FAILURE.contains("nobody has written"));
        // The external-data refusal names the site whose `preserve` takes a declared tool's bytes.
        for site in FETCHABLE {
            assert!(crate::external::NOT_RESOLVED.contains(site), "{site}");
        }
        assert!(crate::external::NOT_RESOLVED.contains("remedy = \"preserve\""));
    }

    #[test]
    fn every_requirement_that_splits_into_shapes_is_listed_with_both_halves() {
        // `doc/adr/1673`: the listing is where an operator meets a split requirement's two
        // halves, so every requirement `decision::SHAPES` states that is a site under a target
        // carries its halves there — the population is the table's, not a hand-written list.
        use super::super::census::{Kind as Answer, Standing as Row, census};
        let mut listed_anywhere = 0_usize;
        for (requirement, halves) in decision::SHAPES {
            let listed: Vec<Site> = Target::ALL
                .into_iter()
                .flat_map(sites)
                .filter(|site| site.requirement == *requirement)
                .collect();
            if listed.is_empty() {
                // Not a site anywhere, and for `sites`'s own reason: the answered half is applied
                // without a configuration and a row for the other is inert, so no row changes
                // what happens — wherever the target binds the requirement at all.
                for target in Target::ALL {
                    for (_, standing) in census(target).filter(|(r, _)| r.id == *requirement) {
                        assert!(
                            matches!(standing, Row::Remedy(Answer::Stated | Answer::Mechanical)),
                            "{requirement} under {target}: {standing:?} is a site's standing"
                        );
                    }
                }
                continue;
            }
            listed_anywhere += 1;
            for site in listed {
                let names: Vec<(&str, bool)> = site
                    .shapes
                    .iter()
                    .map(|shape| (shape.name, shape.answered))
                    .collect();
                let expected: Vec<(&str, bool)> = halves
                    .iter()
                    .map(|shape| (shape.name, shape.answered))
                    .collect();
                assert_eq!(names, expected, "{requirement}");
            }
        }
        assert!(
            listed_anywhere > 0,
            "the listing shows no split requirement at all"
        );
        // And a site that does not split lists no shapes.
        assert!(
            sites(TWO_B)
                .iter()
                .find(|site| site.requirement == "graphics/image-interpolation-is-off")
                .is_some_and(|site| site.shapes.is_empty())
        );
    }

    /// Review 2320's L09: the listing's "not built yet" is a gap's word. A site the photograph
    /// answers (`fenced::ROWS`, `doc/adr/2516`) has a built answer, and a site the table refuses
    /// by the fence or for want of any conforming file is not a gap, at every target.
    #[test]
    fn a_photographed_or_settled_site_is_no_gap() {
        let mut photographed = 0_usize;
        let mut settled = 0_usize;
        for target in Target::ALL {
            for site in sites(target) {
                if crate::fenced::ROWS.contains(&site.requirement) {
                    photographed += 1;
                    assert!(site.photographed, "{} under {target}", site.requirement);
                    assert!(
                        site.has_a_built_answer(),
                        "{} under {target}",
                        site.requirement
                    );
                }
                if site.refusal.is_some_and(|refusal| refusal.settled) {
                    settled += 1;
                    assert!(!site.is_a_gap(), "{} under {target}", site.requirement);
                }
            }
        }
        assert!(
            photographed > 0,
            "no photographed site is listed at any target"
        );
        assert!(settled > 0, "no settled refusal is listed at any target");
        // And the bound-names row the review named is one of them at 2b.
        assert!(
            sites(TWO_B)
                .iter()
                .find(|site| site.requirement == "file-structure/bound-names-are-valid-utf8")
                .is_some_and(|site| !site.is_a_gap())
        );
    }

    #[test]
    fn every_site_the_picture_answers_is_a_requirement_and_reads_the_step() {
        let held = crate::fenced::HELD_BY_A_PAGE;
        assert!(held.is_sorted(), "in the order of their names");
        for site in held.iter().chain(&crate::fenced::PICTURED_BY_THE_FONT_ROW) {
            let target = [TWO_B, Target::Two(Level::U), Target::Four(Flavour::Plain)]
                .into_iter()
                .find(|target| requirement_binds(site, *target))
                .unwrap_or_else(|| panic!("{site} binds no target that offers a picture"));
            let text = format!("[site.\"{site}\"]\ntry = [\"picture:page\"]\n");
            let config = Configuration::read(&text, target)
                .unwrap_or_else(|error| panic!("{site} at {target}: {error}"));
            assert!(
                config.stopped(target).at(site).contains(Loss::PageAsImage),
                "{site} at {target}"
            );
        }
        for site in crate::fenced::PICTURED_BY_THE_FONT_ROW {
            assert!(
                !held.contains(&site),
                "{site} is answered by its own reading"
            );
        }
    }

    #[test]
    fn an_answer_is_admitted_at_its_own_site_and_the_reader_is_told_where_else_it_was_wanted() {
        let operators = crate::fenced::OPERATORS;
        let blend = "graphics/graphics-state-blend-modes-are-defined";
        let text = format!("[site.\"{operators}\"]\nremedy = \"discard\"\n");
        let config = Configuration::read(&text, TWO_B).expect("it reads");
        let answers = config.stopped(TWO_B);
        assert!(answers.at(operators).contains(Loss::ContentAsDrawn));
        assert!(answers.at(blend).is_empty());
        assert!(!config.everywhere().grants(Loss::ContentAsDrawn));
        let elsewhere = config.admitted_only_elsewhere(TWO_B);
        let told = elsewhere
            .iter()
            .find(|told| told.site == blend)
            .expect("the site the answer used to reach");
        assert_eq!(told.losses, Losses::one(Loss::ContentAsDrawn));
        assert_eq!(told.admitted_at, [operators]);
        assert!(
            told.sentence()
                .contains("try = [\"discard:content-as-drawn\"]"),
            "{}",
            told.sentence()
        );
    }

    #[test]
    fn the_font_row_s_older_spelling_pictures_its_own_pages_and_names_the_sites_it_reached() {
        let text = "[site.\"fonts/font-programs-embedded\"]\nremedy = \"discard\"\n";
        let config = Configuration::read(text, TWO_B).expect("the older spelling reads");
        let answers = config.stopped(TWO_B);
        assert!(answers.at(FONTS_EMBEDDED).contains(Loss::PageAsImage));
        let transfer = "graphics/no-transfer-function-in-a-graphics-state";
        assert!(answers.at(transfer).is_empty());
        let told = config.admitted_only_elsewhere(TWO_B);
        assert!(
            told.iter().any(|told| told.site == transfer
                && told.pictured
                && told.sentence().contains("\"picture:page\"")),
            "{told:?}"
        );
        // A file that names the step names it where it wants it.
        let named = "[site.\"fonts/font-programs-embedded\"]\n\
                     try = [\"discard\", \"picture:page\"]\n";
        let config = Configuration::read(named, TWO_B).expect("the step reads");
        assert!(
            !config
                .admitted_only_elsewhere(TWO_B)
                .iter()
                .any(|told| told.pictured)
        );
    }

    #[test]
    fn no_shipped_profile_relies_on_an_answer_another_site_gave() {
        // A loss admitted at one site of a profile and wanted at a site the profile says nothing of
        // refuses the document there, so every such site has its own answer in the file (ADR 9869).
        for shipped in crate::profiles::SHIPPED {
            for target in Target::ALL {
                let config = Configuration::read(shipped.text, target)
                    .unwrap_or_else(|error| panic!("{} at {target}: {error}", shipped.name));
                let told: Vec<String> = config
                    .admitted_only_elsewhere(target)
                    .iter()
                    .map(AdmittedElsewhere::sentence)
                    .collect();
                assert_eq!(told, Vec::<String>::new(), "{} at {target}", shipped.name);
            }
        }
    }

    /// The sites `shipped` says nothing of at `target` though it keeps a page as its picture for
    /// another fault of a page's content and the step is built there.
    fn silent_beside_a_picture(
        shipped: &crate::profiles::Shipped,
        target: Target,
    ) -> Vec<&'static str> {
        let config = Configuration::read(shipped.text, target)
            .unwrap_or_else(|error| panic!("{} at {target}: {error}", shipped.name));
        let answers = config.stopped(target);
        let built: Vec<&'static str> = table::binding(target)
            .map(|requirement| requirement.id)
            .filter(|site| crate::fenced::pictured_by_its_own_step(site))
            .collect();
        if !built
            .iter()
            .any(|site| answers.at(site).contains(Loss::PageAsImage))
        {
            return Vec::new();
        }
        built
            .into_iter()
            .filter(|site| !config.sites.iter().any(|row| row.site == *site))
            .collect()
    }

    #[test]
    fn a_shipped_profile_that_pictures_a_page_says_so_at_every_site_the_picture_answers() {
        // An answer belongs to its site (ADR 9869), and one picture may be the ground another row
        // stands on: the `/DefaultCMYK` that answers an ink's alternate is written only beside the
        // picture of a page blended by the overprint mode. So a profile that takes the last resort
        // for one fault of a page's content, and says nothing of another it answers, refuses a
        // document by silence. A `stop` written at the site is an answer (ADR 10017).
        for shipped in crate::profiles::SHIPPED {
            for target in Target::ALL {
                assert_eq!(
                    silent_beside_a_picture(&shipped, target),
                    Vec::<&str>::new(),
                    "{} at {target}",
                    shipped.name
                );
            }
        }
        // The walk reaches the profiles that take the step and leaves the ones that do not.
        let pictures = |name: &str| {
            let text = crate::profiles::named(name)
                .expect("a shipped profile")
                .text;
            let config = Configuration::read(text, TWO_B).expect("it reads");
            crate::fenced::HELD_BY_A_PAGE
                .iter()
                .any(|site| config.stopped(TWO_B).at(site).contains(Loss::PageAsImage))
        };
        assert!(pictures("at-least-a-scan") && pictures("state-every-loss"));
        assert!(!pictures("as-shown") && !pictures("no-data-loss"));
    }

    #[test]
    fn the_font_row_s_older_spelling_names_the_rows_the_default_beside_a_picture_answers() {
        // The four-component default was written beside pictures the font row's `discard` allowed,
        // and it answered these rows too, so a file written against that is told of them.
        let text = "[site.\"fonts/font-programs-embedded\"]\nremedy = \"discard\"\n";
        for target in [TWO_B, Target::Four(Flavour::Plain)] {
            let config = Configuration::read(text, target).expect("the older spelling reads");
            let told = config.admitted_only_elsewhere(target);
            for remedy in REMEDIES {
                if !answered_beside_a_picture(remedy.requirement)
                    || !requirement_binds(remedy.requirement, target)
                {
                    continue;
                }
                assert!(
                    told.iter().any(|told| told.site == remedy.requirement
                        && told.pictured
                        && told.sentence().contains("\"picture:page\"")),
                    "{target}: {}",
                    remedy.requirement
                );
            }
        }
    }

    /// Reads `try = ["append-statement", "discard"]` at `site` at the first target that binds it,
    /// with the reason the statement step was passed over, where it was.
    fn stating(site: &str) -> Option<(Configuration, Target, Option<&'static str>)> {
        let target = Target::ALL
            .into_iter()
            .find(|target| requirement_binds(site, *target))?;
        let text = format!("[site.\"{site}\"]\ntry = [\"append-statement\", \"discard\"]\n");
        let config = Configuration::read(&text, target).ok()?;
        let why = config
            .skipped()
            .into_iter()
            .find(|skipped| skipped.step == steps::APPEND_STATEMENT)
            .map(|skipped| skipped.why);
        Some((config, target, why))
    }

    #[test]
    fn every_loss_a_discard_takes_has_a_stated_fate_and_a_stated_rewrite_stays_off_the_page() {
        // `doc/adr/3995` (2320-L06) and the owner's A1177: every requirement the decision table
        // answers with a loss whatever the document holds is listed on the statement page, by
        // records of its own or by the places the source failed it at; one whose loss each
        // document decides is passed over by that sentence; and one whose answer is a rewrite
        // that loses nothing — ADR 3913's removal of stray XMP character data among them — is
        // passed over by A1177's, never listed. The population is the decision table's.
        let mut by_requirement = 0_usize;
        let mut by_decision = 0_usize;
        for remedy in REMEDIES {
            let site = remedy.requirement;
            let Some((config, target, why)) = stating(site) else {
                continue;
            };
            // A conditional row listing records of its own is stated by them, as the font row is.
            let per_document = stated_by_its_decision(site).is_some();
            match remedy.answer {
                Answer::Loses(loss, _) if !per_document => {
                    let own_records = steps::stated_by_its_records(site)
                        || DERIVABLE.contains(&site)
                        || PRESERVABLE_PACKETS.contains(&site)
                        || PRESERVABLE_INFORMATION.contains(&site);
                    if own_records {
                        continue;
                    }
                    assert_eq!(
                        stated_by_requirement(site),
                        Some(Losses::one(loss)),
                        "{site}"
                    );
                    assert_eq!(why, None, "{site}: the step is admitted");
                    by_requirement += 1;
                    assert!(
                        config.preservations(target).iter().any(|preservation| {
                            preservation.site == site && preservation.statement.is_some()
                        }),
                        "{site}: the plan carries the statement"
                    );
                }
                _ if per_document => {
                    // Listed where this document's decision took the loss (ADR 6973).
                    assert_eq!(stated_by_requirement(site), None, "{site}");
                    assert!(stated_by_its_decision(site).is_some(), "{site}");
                    assert_eq!(why, None, "{site}: the step is admitted");
                    assert!(
                        config.preservations(target).iter().any(|preservation| {
                            preservation.site == site && preservation.statement.is_some()
                        }),
                        "{site}: the plan carries the statement"
                    );
                    by_decision += 1;
                }
                Answer::Mechanical(_) | Answer::Stated(..) | Answer::OrStated(..) => {
                    assert_eq!(stated_by_requirement(site), None, "{site}");
                    // A row waiting on bytes the caller supplies is answered without a loss
                    // only once they are given, and is no stated rewrite until then.
                    let expected = if decision::answered_without_authorisation(site) {
                        steps::A_STATED_REWRITE_IS_NO_LOSS
                    } else {
                        steps::NO_LOSS_TO_STATE
                    };
                    if !steps::stated_by_its_records(site) {
                        assert_eq!(why, Some(expected), "{site}");
                    }
                }
                _ => assert_eq!(stated_by_requirement(site), None, "{site}"),
            }
        }
        assert!(by_requirement > 20, "{by_requirement}");
        // Every row `decision::conditional` answers at a cost, the stated ones apart, and every
        // row of the table that takes a loss only beside its answer.
        let conditional = decision::CONDITIONAL
            .iter()
            .filter(|(_, answer)| !answer.losses().is_empty())
            .map(|(site, _)| *site)
            .chain(
                TAKEN_BESIDE
                    .iter()
                    .map(|(site, _)| *site)
                    .filter(|site| decision::conditional(site).is_none())
                    .filter(|site| REMEDIES.iter().any(|remedy| remedy.requirement == *site))
                    .filter(|site| {
                        stated_by_requirement(site).is_none() && *site != crate::header::SITE
                    }),
            )
            .filter(|site| !steps::stated_by_its_records(site) && stating(site).is_some())
            .count();
        assert_eq!(by_decision, conditional);
        // ADR 3913's removal, named: the row whose stray character data is cut is a stated
        // rewrite, so no profile lists it on the page (A1177).
        let stray = "metadata/xmp-character-data-only-in-simple-values";
        assert_eq!(stated_by_requirement(stray), None);
        assert_eq!(
            stating(stray).and_then(|(_, _, why)| why),
            Some(steps::A_STATED_REWRITE_IS_NO_LOSS)
        );
    }

    #[test]
    fn a_discard_at_a_loss_site_becomes_the_authorisation_the_flag_would() {
        let text = "\
[site.\"graphics/image-interpolation-is-off\"]
remedy = \"discard\"
";
        let config = Configuration::read(text, TWO_B).expect("it reads");
        let authorised = config.authorisations(TWO_B);
        assert!(authorised.grants(Loss::ImageSmoothing));
        assert_eq!(config.unbuilt(TWO_B), [] as [Unbuilt; 0]);
    }

    #[test]
    fn a_discard_at_an_unbuilt_site_authorises_nothing_and_is_named() {
        // A site no `discard` answers, because there is no smaller object to drop: ISO 19005-2
        // section 6.1.13 bounds a DeviceN space's colourants, and a colourant taken out of the
        // space changes every mark painted in it.
        let text = "\
[site.\"implementation-limits/devicen-colourants\"]
remedy = \"discard\"
";
        let config = Configuration::read(text, TWO_B).expect("it reads");
        assert_eq!(config.authorisations(TWO_B), Authorisations::default());
        let unbuilt = config.unbuilt(TWO_B);
        assert_eq!(unbuilt.len(), 1);
        assert_eq!(unbuilt[0].site, "implementation-limits/devicen-colourants");
    }

    #[test]
    fn a_discard_where_nothing_needs_authorising_is_carried_out_and_not_named() {
        // `doc/adr/1233`: `discard` says *do not stop the conversion here*, and a site answered by
        // a rewrite that loses nothing never stops it. So the instruction is carried out, nothing
        // is authorised because nothing needs to be, and a note saying the site stays refused
        // would be false. §12.8.6's permissions dictionary is the example because ADR 1007 made
        // its answer mechanical: a key naming a handler the standard does not define is one no
        // conforming processor can consult.
        let text = "\
[site.\"file-structure/permissions-dictionary-keys\"]
remedy = \"discard\"
";
        let config = Configuration::read(text, TWO_B).expect("it reads");
        assert_eq!(config.authorisations(TWO_B), Authorisations::default());
        assert_eq!(config.unbuilt(TWO_B), [] as [Unbuilt; 0]);
    }

    #[test]
    fn an_unknown_site_is_an_error_naming_it() {
        let text = "[site.\"graphics/not-a-requirement\"]\nremedy = \"discard\"\n";
        let error = Configuration::read(text, TWO_B).expect_err("unknown site");
        assert!(matches!(error, ConfigError::UnknownSite { .. }), "{error}");
    }

    #[test]
    fn an_unknown_remedy_is_an_error_naming_it() {
        let text = "[site.\"file-structure/no-encryption\"]\nremedy = \"ignore\"\n";
        let error = Configuration::read(text, TWO_B).expect_err("unknown remedy");
        assert!(
            matches!(error, ConfigError::UnknownRemedy { .. }),
            "{error}"
        );
    }

    #[test]
    fn an_on_failure_chain_is_refused_per_a57() {
        let text = "\
[site.\"annotations/three-dimensional-stream-format\"]
remedy = \"derive\"
on-failure = [\"preserve\", \"stop\"]
";
        let error = Configuration::read(text, Target::Four(Flavour::E)).expect_err("a chain");
        assert!(
            matches!(error, ConfigError::FallbackChain { .. }),
            "{error}"
        );
    }

    #[test]
    fn a_target_qualifier_decides_which_row_applies() {
        let site = "embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile";
        let plain = format!("[site.{site:?}]\nremedy = \"discard\"\n");
        let qualified = format!(
            "{plain}\n[site.{site:?}.target.\"4\"]\nremedy = \"preserve\"\nplacement = \"append\"\n"
        );
        // The unqualified row is a `discard` and the qualified one asks for the attachment's
        // pages appended, and both are carried out (`doc/adr/2536`). So whether a preservation by
        // page is planned is the whole of what the qualifier decided.
        let target = Target::Four(Flavour::Plain);
        let by_page = |config: &Configuration| {
            config
                .preservations(target)
                .iter()
                .filter(|row| row.site == site && row.by_page)
                .count()
        };
        let four = Configuration::read(&plain, target).expect("reads");
        assert_eq!(four.unbuilt(target), [] as [Unbuilt; 0]);
        assert_eq!(by_page(&four), 0);
        let four = Configuration::read(&qualified, target).expect("reads");
        assert_eq!(four.unbuilt(target), [] as [Unbuilt; 0]);
        assert_eq!(by_page(&four), 1);
    }

    /// A target-qualified row wins its site however far down the file it was written.
    ///
    /// `doc/rfc/0007` section 3 makes the qualifier a statement about *which target a row
    /// answers*, and a profile stating the default first and the exception under it means the
    /// same thing as one written the other way round. A reader taking the first applicable row
    /// made the second dead text, which is how `doc/profiles/only-metadata-loss.toml` came to
    /// ask for an attachment at PDF/A-4f and quietly get a page. Both mechanisms are built now,
    /// so what the test reads is which of the two the row asked for.
    #[test]
    fn a_target_qualified_row_wins_however_late_the_file_states_it() {
        let text = "\
[site.\"metadata/xmp-packets-well-formed\"]
remedy = \"preserve\"
original = \"page\"
fresh-packet = true

[site.\"metadata/xmp-packets-well-formed\".target.\"4f\"]
remedy = \"preserve\"
original = \"attach\"
fresh-packet = true
";
        // The mechanism each target gets is what says which row won: both are built
        // (`doc/adr/1245`, `doc/adr/1270`), so a count of unbuilt answers would no longer
        // discriminate between them.
        let two = Configuration::read(text, TWO_B).expect("reads");
        assert_eq!(two.unbuilt(TWO_B), [] as [Unbuilt; 0]);
        let mechanism = |config: &Configuration, target| {
            let rows = config.preservations(target);
            assert_eq!(rows.len(), 1, "one preservation: {rows:?}");
            let row = rows.first().expect("the preservation").clone();
            (row.by_page, row.by_attachment)
        };
        assert_eq!(
            mechanism(&two, TWO_B),
            (true, false),
            "at PDF/A-2b the unqualified row answers, and the page is what it asks for"
        );

        let target = Target::Four(Flavour::F);
        let four = Configuration::read(text, target).expect("reads");
        assert_eq!(four.unbuilt(target), [] as [Unbuilt; 0]);
        assert_eq!(
            mechanism(&four, target),
            (false, true),
            "at PDF/A-4f the qualified row answers, and the operator gets the attachment they \
             asked for rather than the page they did not"
        );
    }

    /// A shape qualifier selects the half of a split requirement the converter answers.
    ///
    /// `doc/rfc/0007` section 5b.2 and `doc/pdf-a-mitigations.md` section 14's first finding: a
    /// JPEG 2000 image whose dictionary states its own colour space keeps its samples in that
    /// space (`doc/adr/1412`), and one whose colour comes from its data has no answer, since the
    /// space is the codestream's and not one the file states. So an operator who answers the first
    /// half has not thereby answered the other, which is exactly what the qualifier exists to say
    /// (ADR 1211).
    ///
    /// **Asked with `supply`**, which neither half carries out, so that the two answers differ by
    /// the thing under test: a `preserve` would be carried out at the answered half, and both rows
    /// would then come back empty, which is an instrument that cannot tell them apart.
    #[test]
    fn a_shape_qualifier_selects_the_half_the_converter_answers() {
        let answered = "\
[site.\"graphics/jpeg2000-bit-depth\".shape.\"stated-colour-space\"]
remedy = \"supply\"
";
        let config = Configuration::read(answered, TWO_B).expect("a shape qualifier reads");
        assert_eq!(
            config
                .unbuilt(TWO_B)
                .iter()
                .map(|row| row.site.as_str())
                .collect::<Vec<_>>(),
            vec!["graphics/jpeg2000-bit-depth"],
            "the answered half's row applies, and is named because no supply is built there"
        );

        let other = "\
[site.\"graphics/jpeg2000-bit-depth\".shape.\"data-colour-space\"]
remedy = \"supply\"
";
        let config = Configuration::read(other, TWO_B).expect("a shape qualifier reads");
        assert!(
            config.unbuilt(TWO_B).is_empty(),
            "the half with no answer stays inert, exactly as a row for another target does"
        );
    }

    /// A shape no requirement splits into is an error naming both, as an unknown target is.
    #[test]
    fn a_shape_the_requirement_does_not_have_is_an_error_naming_its_shapes() {
        let text = "\
[site.\"graphics/graphics-state-blend-modes-are-defined\".shape.\"dictionary\"]
remedy = \"discard\"
";
        let error = Configuration::read(text, TWO_B).expect_err("no such shape");
        let ConfigError::UnknownShapeQualifier { shapes, .. } = &error else {
            panic!("{error}");
        };
        assert_eq!(shapes, "its shapes are array, name", "{error}");
    }

    #[test]
    fn an_unknown_header_marker_is_an_error() {
        let text = "[site.\"file-structure/no-encryption\".flavour.\"x\"]\nremedy = \"discard\"\n";
        let error = Configuration::read(text, TWO_B).expect_err("unknown marker");
        assert!(
            matches!(error, ConfigError::UnknownTargetQualifier { .. }),
            "{error}"
        );
    }

    #[test]
    fn a_departure_without_a_reason_is_refused() {
        let text = "\
[depart.\"embedded-files/embedded-file-is-itself-pdfa\"]
media-type = [\"application/xml\"]
";
        let error = Configuration::read(text, TWO_B).expect_err("no reason");
        assert!(
            matches!(error, ConfigError::DepartureWithoutReason { .. }),
            "{error}"
        );
    }

    #[test]
    fn the_xml_departure_reads_and_binds_part_two() {
        let text = "\
[depart.\"embedded-files/embedded-file-is-itself-pdfa\"]
media-type = [\"application/xml\", \"text/xml\"]
relationship = [\"Alternative\"]
reason = \"Factur-X invoices; our archive accepts them\"
";
        let config = Configuration::read(text, TWO_B).expect("reads");
        let built = config.built_departures(TWO_B);
        assert_eq!(built.len(), 1);
        assert_eq!(built[0].media_types, vec!["application/xml", "text/xml"]);
        // At PDF/A-4f the embedding rule is lifted, so the departure does not apply.
        assert_eq!(
            config.built_departures(Target::Four(Flavour::F)),
            [] as [Departure; 0]
        );
    }

    #[test]
    fn a_derive_naming_only_the_site_is_refused_by_name() {
        // **`doc/questions/A55`'s guardrail, as a test.** The owner's answer makes `derive`
        // unreachable "without the configuration naming the site *and* the tool": a site alone
        // states half an instruction, and the half it states is *make something that was not in
        // the document*. So it is an error naming the site rather than a remedy taken on faith.
        let text = "\
[site.\"embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile\"]
remedy = \"derive\"
";
        let error = Configuration::read(text, Target::Four(Flavour::Plain))
            .expect_err("a derive with no tool");
        let ConfigError::DeriveWithoutTool { site, .. } = &error else {
            panic!("the site is named: {error}");
        };
        assert_eq!(
            site,
            "embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile"
        );
        assert!(error.to_string().contains("A55"), "{error}");
    }

    #[test]
    fn a_site_naming_a_tool_no_block_declares_is_refused() {
        let text = "\
[site.\"embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile\"]
remedy = \"derive\"
tool = \"to-pdf\"
";
        let error = Configuration::read(text, Target::Four(Flavour::Plain))
            .expect_err("an undeclared tool");
        assert!(
            matches!(error, ConfigError::UndeclaredTool { .. }),
            "{error}"
        );
    }

    #[test]
    fn a_tool_declaration_reads_and_the_keys_with_no_default_are_required() {
        let text = "\
[site.\"embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile\"]
remedy = \"derive\"
tool = \"to-pdf\"

[tool.to-pdf]
program = \"/usr/bin/soffice\"
args = [\"--headless\", \"--convert-to\", \"pdf\", \"--outdir\", \"{out}\", \"{in}\"]
expects = \"application/pdf\"
timeout = \"60s\"
output-limit = \"256MiB\"
";
        let config =
            Configuration::read(text, Target::Four(Flavour::Plain)).expect("the declaration reads");
        let derivations = config.derivations(Target::Four(Flavour::Plain));
        assert_eq!(derivations.len(), 1);
        let tool = &derivations[0].tool;
        assert_eq!(tool.bounds.timeout, Duration::from_mins(1));
        assert_eq!(tool.bounds.output_limit, 256 << 20);
        // A tool given `{out}` writes there; one that is not writes to standard output.
        assert_eq!(
            tool.delivery(),
            pdf_transform::tool::Delivery::OutputDirectory
        );
        assert_eq!(
            config.unbuilt(Target::Four(Flavour::Plain)),
            [] as [Unbuilt; 0]
        );

        for missing in ["program", "expects", "timeout", "output-limit"] {
            let without: String = text
                .lines()
                .filter(|line| !line.starts_with(missing))
                .collect::<Vec<_>>()
                .join("\n");
            let error = Configuration::read(&without, Target::Four(Flavour::Plain))
                .expect_err("a key with no default");
            assert!(
                matches!(error, ConfigError::ToolWithout { key, .. } if key == missing),
                "{missing}: {error}"
            );
        }
    }

    #[test]
    fn a_placeholder_outside_the_vocabulary_is_refused_and_names_the_one_left_out() {
        let text = "\
[site.\"embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile\"]
remedy = \"derive\"
tool = \"t\"

[tool.t]
program = \"/bin/true\"
args = [\"{media-type}\"]
expects = \"application/pdf\"
timeout = \"1s\"
output-limit = \"1MiB\"
";
        let error = Configuration::read(text, Target::Four(Flavour::Plain))
            .expect_err("an unknown placeholder");
        let ConfigError::UnknownPlaceholder { placeholder, .. } = &error else {
            panic!("{error}");
        };
        assert_eq!(placeholder, "{media-type}");
        // The sentence says why that one in particular is not substituted: the only media type
        // available at a site running a tool is the document's own, and section 4.1 keeps
        // document-derived strings out of args.
        assert!(error.to_string().contains("document-derived"), "{error}");
    }

    #[test]
    fn a_supply_whose_table_is_empty_stops_rather_than_erroring() {
        // `doc/profiles/keep-everything.toml` writes `role-map = { }` with the note *an empty map
        // stops*, and the same reading holds here: an operator who has not filled the table in has
        // stated no fact, so the site keeps its refusal and the configuration still loads.
        let text = "[site.\"embedded-files/associated-file-media-type\"]\nremedy = \"supply\"\n";
        let target = Target::Four(Flavour::F);
        let config = Configuration::read(text, target).expect("it reads");
        assert_eq!(config.supplies(target), [] as [Supply; 0]);
        assert_eq!(config.unbuilt(target).len(), 1);
    }

    #[test]
    fn a_name_template_states_where_its_number_goes_exactly_once() {
        // The number is what makes each configuration's name unique (`doc/adr/1952`), so a
        // wording without it — or with two — is refused when the file is read.
        let target = Target::Two(Level::B);
        let row = |template: &str| {
            format!(
                "[site.\"optional-content/configuration-names\"]\nremedy = \"supply\"\n\
                 name-template = \"{template}\"\n"
            )
        };
        let config = Configuration::read(&row("Variant {n}"), target).expect("it reads");
        assert_eq!(
            config.supplies(target),
            vec![Supply {
                site: "optional-content/configuration-names".to_owned(),
                fact: Supplied::ConfigurationNames {
                    template: "Variant {n}".to_owned(),
                    repeated: None,
                },
            }]
        );
        let both = |repeated: &str| {
            format!(
                "{}repeated-name-template = \"{repeated}\"\n",
                row("Variant {n}")
            )
        };
        assert!(Configuration::read(&both("{name}, {n}"), target).is_ok());
        assert!(Configuration::read(&both("{name}"), target).is_err());
        assert!(Configuration::read(&both("Again {n}"), target).is_err());
        assert!(Configuration::read(&row("Variant"), target).is_err());
        assert!(Configuration::read(&row("{n} of {n}"), target).is_err());
    }

    #[test]
    fn a_derive_whose_tool_promises_something_other_than_a_pdf_is_refused() {
        let text = "\
[site.\"embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile\"]
remedy = \"derive\"
tool = \"t\"

[tool.t]
program = \"/bin/true\"
args = []
expects = \"text/csv\"
timeout = \"1s\"
output-limit = \"1MiB\"
";
        let error = Configuration::read(text, Target::Four(Flavour::Plain))
            .expect_err("a tool that cannot answer the requirement");
        assert!(
            matches!(error, ConfigError::NotBuiltThatWay { .. }),
            "{error}"
        );
    }

    #[test]
    fn a_departure_this_round_cannot_carry_is_an_error() {
        let text = "\
[depart.\"file-structure/no-encryption\"]
reason = \"we accept it\"
";
        let error = Configuration::read(text, TWO_B).expect_err("unsupported departure");
        assert!(
            matches!(error, ConfigError::UnsupportedDeparture { .. }),
            "{error}"
        );
    }

    /// `[profile] or-else-to` names a second target the face tries where the first refuses
    /// (ADR 9016): read at another target it is that target, read at its own it is none, and a
    /// word naming no target is refused with the key named.
    #[test]
    fn or_else_to_names_a_second_target_except_its_own() {
        let text = "[profile]\ndefault = \"stop\"\nor-else-to = \"2u\"\n";
        let level_a = Configuration::read(text, Target::Two(Level::A)).expect("reads");
        assert_eq!(level_a.fallback, Some(Target::Two(Level::U)));
        let level_u = Configuration::read(text, Target::Two(Level::U)).expect("reads");
        assert_eq!(level_u.fallback, None);
        let error = Configuration::read("[profile]\nor-else-to = \"3b\"\n", Target::Two(Level::A))
            .expect_err("no such target");
        assert!(error.to_string().contains("or-else-to"), "{error}");
        let none = Configuration::read("[profile]\ndefault = \"stop\"\n", Target::Two(Level::A))
            .expect("reads");
        assert_eq!(none.fallback, None);
    }

    #[test]
    fn the_encryptions_preserve_takes_its_loss_and_keeps_the_claim_where_record_names() {
        // doc/adr/9062: a `preserve` at the encryption row is the removal ADR 1187 built, its
        // claim kept in the report and the history wherever the loss is taken, and on the
        // statement page where `record` names the page.
        let text = "\
[site.\"file-structure/no-encryption\"]
remedy = \"preserve\"
record = [\"report\", \"history\", \"page\"]
on-missing-password = \"stop\"
";
        for target in [TWO_B, Target::Two(Level::A), Target::Four(Flavour::F)] {
            let config = Configuration::read(text, target).expect("it reads");
            assert!(config.authorisations(target).grants(Loss::Encryption));
            assert_eq!(config.unbuilt(target), [] as [Unbuilt; 0]);
            let preservations = config.preservations(target);
            let claim = preservations
                .iter()
                .find(|preservation| preservation.site == CLAIM_RECORDED)
                .expect("the page is asked for");
            assert!(claim.keeps_the_claim && !claim.by_page && !claim.by_attachment);
            let asked = claim.statement.as_ref().expect("the loss is stated");
            assert_eq!(asked.before, None);
        }
        // Without the page the claim is the report's and the history's, and no page is composed
        // for it.
        let text = "\
[site.\"file-structure/no-encryption\"]
remedy = \"preserve\"
record = [\"report\", \"history\"]
";
        let config = Configuration::read(text, TWO_B).expect("it reads");
        assert!(config.authorisations(TWO_B).grants(Loss::Encryption));
        assert_eq!(config.unbuilt(TWO_B), [] as [Unbuilt; 0]);
        assert!(
            config
                .preservations(TWO_B)
                .iter()
                .all(|preservation| preservation.site != CLAIM_RECORDED)
        );
    }

    #[test]
    fn the_encryptions_preserve_refuses_a_record_or_a_password_answer_it_does_not_carry_out() {
        let text = "\
[site.\"file-structure/no-encryption\"]
remedy = \"preserve\"
record = [\"report\", \"attachment\"]
";
        let error = Configuration::read(text, TWO_B).expect_err("an unknown place");
        assert!(
            matches!(error, ConfigError::WrongValue { ref key, .. } if key == "record"),
            "{error}"
        );
        let text = "\
[site.\"file-structure/no-encryption\"]
remedy = \"preserve\"
record = [\"page\"]
on-missing-password = \"ask\"
";
        let error = Configuration::read(text, TWO_B).expect_err("only stop is carried out");
        assert!(
            matches!(error, ConfigError::NotBuiltThatWay { ref asked, .. } if asked.contains("ask")),
            "{error}"
        );
    }

    #[test]
    fn the_signatures_preserve_is_read_at_every_target_and_attaches_the_source_where_a_file_is_held()
     {
        // ADR 9134: the row binds part 2 alone, and its loss is asked at every target, so its
        // `preserve` is read and authorises at part 4 too.
        let text = "\
[site.\"file-structure/document-signature-states-no-digest\"]
remedy = \"preserve\"
record = [\"report\", \"history\", \"page\"]
";
        for target in [
            TWO_B,
            Target::Four(Flavour::Plain),
            Target::Four(Flavour::F),
        ] {
            let config = Configuration::read(text, target).expect("it reads");
            assert!(
                config
                    .authorisations(target)
                    .grants(Loss::SignatureAssertion)
            );
            assert_eq!(config.unbuilt(target), [] as [Unbuilt; 0]);
            let preservations = config.preservations(target);
            let kept = preservations
                .iter()
                .find(|preservation| preservation.site == SIGNATURES_RECORDED)
                .expect("the record is asked for");
            assert!(kept.keeps_the_claim && kept.claim_in_history && !kept.by_page);
        }
        // ADR 9166: the signed original is attached whole where the target holds a file
        // unchanged, and refused naming the target everywhere else.
        let attaching = format!("{text}attach-source = true\n");
        for target in [Target::Four(Flavour::F), Target::Four(Flavour::E)] {
            let config = Configuration::read(&attaching, target).expect("it reads");
            let preservations = config.preservations(target);
            let kept = preservations
                .iter()
                .find(|preservation| preservation.site == SIGNATURES_RECORDED)
                .expect("the record is asked for");
            assert!(kept.attaches_the_source && !kept.by_attachment, "{target}");
        }
        for target in [
            TWO_B,
            Target::Two(Level::U),
            Target::Two(Level::A),
            Target::Four(Flavour::Plain),
        ] {
            let error = Configuration::read(&attaching, target).expect_err("no file is held");
            assert!(
                matches!(error, ConfigError::NotBuiltThatWay { ref asked, .. }
                    if asked.contains("attach-source") && asked.contains(&target.to_string())),
                "{error}"
            );
        }
        // And the key alone asks for the attachment: no `record` beyond the report is needed.
        let alone = "\
[site.\"file-structure/document-signature-states-no-digest\"]
remedy = \"preserve\"
attach-source = true
";
        let target = Target::Four(Flavour::F);
        let config = Configuration::read(alone, target).expect("it reads");
        assert!(
            config
                .preservations(target)
                .iter()
                .any(|preservation| preservation.site == SIGNATURES_RECORDED
                    && preservation.attaches_the_source
                    && !preservation.keeps_the_claim
                    && !preservation.claim_in_history)
        );
    }

    #[test]
    fn keep_everything_answers_the_encryption_with_a_remedy_it_carries_out_at_every_target() {
        let text = crate::profiles::named("keep-everything")
            .expect("a shipped profile")
            .text;
        for target in [
            TWO_B,
            Target::Two(Level::U),
            Target::Two(Level::A),
            Target::Four(Flavour::Plain),
            Target::Four(Flavour::F),
            Target::Four(Flavour::E),
        ] {
            let config = Configuration::read(text, target).expect("it reads");
            assert!(
                config
                    .unbuilt(target)
                    .iter()
                    .all(|unbuilt| unbuilt.site != CLAIM_RECORDED),
                "{target}"
            );
            assert!(
                config.authorisations(target).grants(Loss::Encryption),
                "{target}"
            );
        }
    }
}
