//! A print spool handed to a printer over IPP, after the reader's level has let the print through.
//!
//! RFC 0009 section 2.7, adopted by the owner (`doc/questions/A254`, question 1): "a job to CUPS
//! over IPP from `viewer-host` using `ipp`'s blocking client on `ureq`", whose "job body is the
//! spool container" ([`crate::spool`]). The host spools and submits; nothing confined touches a
//! socket, and the renderer's system calls are unchanged.
//!
//! # Whose choice each half is
//!
//! - **Whether to print at all is the reader's**, at the level they set for §7.6.4.2's bit 3
//!   (`CLAUDE.md`, *A document's restrictions are the reader's to set*). `viewer_core` asks that
//!   level and answers with `Event::Printing`; [`PrintGrant`] can be had only from that event, so
//!   no job is submitted that the level did not let through, and no document can submit one.
//! - **Which printer is the host's**: a [`Printer`] is built from a URI the host supplies — the
//!   person's choice in its dialogue, or this machine's print system — and never from anything a
//!   document states.
//! - **Which colourants the spool carries is the printer's**: [`Printer::accepts`] asks it what
//!   it takes, and [`Accepts::press_cmyk`] is the one reading of the answer (ADR 3911). The same
//!   answer goes to [`Printer::submit`], which sends a printer that takes no PDF nothing and says
//!   so (ADR 4095).
//!
//! # Over TLS
//!
//! An `ipps://` printer (RFC 7472) is reached over TLS, which is principle 3's one named exception:
//! `ring`, under `rustls`, in this unconfined host, for a transmission whose host is checked before
//! it enters the TLS stack (`doc/questions/A130`, ADR 1327). So [`Printer::at`] runs
//! `crate::submit::check_url` on an `ipps` address before anything is built of it, and the
//! connection is made through `crate::submit::tls_config` with this machine's own trust store, the
//! TLS a submit-form action speaks — one stack, configured in one place. The address is still the
//! host's and never a document's. ADR 9143.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use std::io::Read as _;

use ipp::prelude::{IppOperationBuilder, IppPayload, Uri};
use ipp::request::IppRequestResponse;
use ipp::value::{IPP_NAME_LENGTH, IPP_STRING_MAX_LENGTH, IppKeywordLiteral, IppNameLiteral};

mod media;
mod options;
mod wire;

pub use media::{JobPaper, ListedSize, MediaSize, PaperSupport};
pub use options::PrintOption;

/// How long a printer is waited for before the job is said to have failed.
///
/// The upload has a limit of its own, by its size, because how long it takes is the spool's and
/// the printer's doing: a printer with a small memory takes a long job no faster than it prints it.
/// One limit over the whole exchange would cut that job in the middle of a page (ADR 9868).
#[derive(Debug, Clone, Copy)]
struct Patience {
    /// The most any other step may take: finding the printer, connecting, sending the request's
    /// head, and each half of its answer.
    step: Duration,
    /// How long the upload may stand still.
    stall: Duration,
    /// The slowest upload that is still waited for, in bytes a second, beside one such standstill.
    slowest: std::num::NonZeroU64,
}

impl Patience {
    /// A print system on this machine answers in milliseconds; a network printer waking from sleep
    /// takes seconds. A minute is long enough for the second and short enough that a printer which
    /// never answers is reported rather than waited for.
    ///
    /// Five minutes without a byte taken is time for a person to fill a tray or clear a jam, and
    /// thirty-two kibibytes a second is a page of two megabytes a minute, slower than a printer
    /// prints. All three are choices.
    const USUAL: Self = Self {
        step: Duration::from_secs(60),
        stall: Duration::from_mins(5),
        // A constant that is not zero, so this is decided when the program is compiled.
        slowest: std::num::NonZeroU64::new(32 * 1024).unwrap(),
    };

    /// The most the upload of `bytes` may take.
    fn upload(self, bytes: u64) -> Duration {
        self.stall
            .saturating_add(Duration::from_secs(bytes.div_ceil(self.slowest.get())))
    }

    /// The limits of an exchange whose request may take `within` to send. There is none on the
    /// whole: it would run during the upload too, whatever the upload's own is.
    fn limits(self, within: Duration) -> ureq::config::ConfigBuilder<ureq::typestate::AgentScope> {
        let step = Some(self.step);
        ureq::Agent::config_builder()
            .timeout_resolve(step)
            .timeout_connect(step)
            .timeout_send_request(step)
            .timeout_send_body(Some(within))
            .timeout_recv_response(step)
            .timeout_recv_body(step)
    }
}

/// The most of a printer's answer that is read: one mebibyte, a choice (ADR 6277).
///
/// RFC 8011 bounds no answer. What this module asks for is six attributes of a printer, whose
/// list of papers is a few kilobytes, and the `job-id` of a job. Even a whole
/// `Get-Printer-Attributes` answer of a large print system is tens of kilobytes. A printer that
/// answers more than this is said to have failed rather than read without end, as
/// `crate::submit::RESPONSE_LIMIT` bounds a form's answer.
const ANSWER_LIMIT: u64 = 1024 * 1024;

/// RFC 3510 section 4's default port for an `ipp` URI with none written, and RFC 7472 section 4's
/// for an `ipps` one.
const IPP_PORT: u16 = 631;

/// What the core's grant of a print says a submission may do.
///
/// Only [`PrintGrant::of`] makes one, and only from `Event::Printing`: the event is the reader's
/// level having let §7.6.4.2's bit 3 through, so holding a grant is holding that answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrintGrant {
    /// What Table 22's bit 12 leaves of the job.
    fidelity: viewer_core::Fidelity,
}

impl PrintGrant {
    /// The grant an event carries, if it is the grant of a print.
    #[must_use]
    pub fn of(event: &viewer_core::Event) -> Option<Self> {
        match event {
            viewer_core::Event::Printing { fidelity, .. } => Some(Self {
                fidelity: *fidelity,
            }),
            _ => None,
        }
    }

    /// What Table 22's bit 12 leaves of the job.
    #[must_use]
    pub fn fidelity(self) -> viewer_core::Fidelity {
        self.fidelity
    }

    /// The scale a spooled page is drawn at for a printer that reports `dpi`: the clamp bit 12
    /// imposes where the reader's level obeys it, which is `crate::printing::scale_at`.
    #[must_use]
    pub fn scale(self, dpi: Option<f32>) -> f32 {
        crate::printing::scale_at(self.fidelity, dpi)
    }
}

/// Why a submission failed, worded for the person who asked to print.
#[derive(Debug, thiserror::Error)]
pub enum SubmissionError {
    /// The URI is not one this program submits to.
    #[error(
        "{0:?} is not a printer this program can submit to: it takes an ipp://, ipps:// or http:// \
         address"
    )]
    Address(String),
    /// An `ipps://` address failed the check every address passes before it enters the TLS stack
    /// (`crate::submit::check_url`), so nothing was built of it and nothing was sent.
    #[error("{address:?} is not sent over TLS: {refusal}")]
    Unchecked {
        /// The address as the host gave it.
        address: String,
        /// The check it failed.
        refusal: crate::submit::UrlRefusal,
    },
    /// The printer could not be reached, or answered with something other than IPP.
    #[error("the printer did not take the job: {0}")]
    Exchange(String),
    /// The whole job went to the printer, and what it answered did not come back or could not be
    /// read: it may have the job, and nothing here says whether (ADR 9681).
    #[error("the printer's answer to the job was lost: {0}")]
    Unanswered(String),
    /// The printer answered, and refused.
    #[error("the printer refused the job: {0}")]
    Refused(String),
    /// A job the printer has was not cancelled ([`Printer::cancel`]).
    #[error("the printer did not cancel it: {0}")]
    NotCancelled(String),
    /// The printer's `document-format-supported` lacks `application/pdf`, so it is not sent the
    /// spool, which is a PDF whatever its colourants; the formats it named are kept (ADR 4095).
    #[error(
        "the printer takes no application/pdf, which is the only format this program sends; it \
         takes {0:?}"
    )]
    NoPdf(Vec<String>),
    /// A value a request would carry is longer than IPP lets it be, and cutting it would change
    /// what it names, so it is refused here, by name, before any request is built (ADR 6334).
    #[error(
        "{attribute} is {octets} octets, longer than the {most} IPP lets it be, so nothing was \
         sent"
    )]
    TooLong {
        /// The attribute the value would have been, as RFC 8011 names it.
        attribute: &'static str,
        /// The value's length.
        octets: usize,
        /// The most that attribute's syntax admits.
        most: usize,
    },
}

/// How an exchange that brought back no IPP answer ended ([`Printer::send`]).
enum Broken {
    /// Before the printer had the whole request, or on an HTTP answer that refused it: whatever was
    /// asked, it was not done.
    Unsent(String),
    /// After it: what the printer did with the request is not known.
    Unanswered(String),
}

/// For a request that asks and changes nothing the two are one failure: there is no answer.
impl From<Broken> for SubmissionError {
    fn from(broken: Broken) -> Self {
        let (Broken::Unsent(why) | Broken::Unanswered(why)) = broken;
        Self::Exchange(why)
    }
}

/// A job the printer took, and what it says of having taken it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Taken {
    /// Its `job-id`, where the printer stated one.
    pub id: Option<i32>,
    /// The attributes it says it ignored or changed: the names in its answer's Unsupported
    /// Attributes group (RFC 8011 section 4.1.7).
    pub unmet: Vec<String>,
    /// Whether it says it ignored or changed something, by its status or by naming it: RFC 8011
    /// appendix B.1.2's second and third successful status codes.
    pub changed: bool,
}

/// How many of the attributes a printer changed a job's last word names: more than any job here
/// states, so that only a printer that answers with somebody else's list is cut short.
const NAMED: usize = 12;

impl Taken {
    /// What `response`, a success, says of the job.
    fn of(response: &IppRequestResponse) -> Self {
        use ipp::model::{DelimiterTag, StatusCode};
        let attributes = response.attributes();
        let id = attributes.groups().iter().find_map(|group| {
            match group.get("job-id").map(ipp::attribute::IppAttribute::value) {
                Some(ipp::value::IppValue::Integer(id)) => Some(*id),
                _ => None,
            }
        });
        let unmet: Vec<String> = attributes
            .groups_of(DelimiterTag::UnsupportedAttributes)
            .flat_map(ipp::attribute::IppAttributeGroup::attributes)
            .take(NAMED)
            .map(|attribute| attribute.name().to_string())
            .collect();
        Self {
            id,
            changed: !unmet.is_empty()
                || response.header().status_code() != StatusCode::SuccessfulOk,
            unmet,
        }
    }

    /// What a person is owed where the job is not the one they asked for, or `None` where the
    /// printer took it whole.
    #[must_use]
    pub fn unmet_sentence(&self) -> Option<String> {
        if !self.changed {
            return None;
        }
        if self.unmet.is_empty() {
            return Some(
                "the printer says it ignored or changed something it was asked for, and does not \
                 say what"
                    .to_owned(),
            );
        }
        let mut words: Vec<&str> = self.unmet.iter().map(|name| in_words(name)).collect();
        words.dedup();
        Some(format!(
            "the printer says it ignored or changed what it was asked for: {}",
            words.join(", ")
        ))
    }
}

/// An attribute this program sends, as a person calls it; another's name as the printer gave it.
fn in_words(attribute: &str) -> &str {
    match attribute {
        "copies" => "the number of copies",
        "sides" => "the sides of the sheet to print on",
        "media" | "media-col" => "the paper or its tray",
        "print-scaling" => "printing each page at its own size",
        "job-name" => "the job's name",
        other => other,
    }
}

/// What a printer says it takes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Accepts {
    /// RFC 8011 section 5.4.22's `document-format-supported`, each a MIME type as it answered.
    pub formats: Vec<String>,
    /// RFC 8011 section 5.4.24's `color-supported`, where it answered.
    pub colour: Option<bool>,
    /// The papers, trays and scalings it lists.
    pub paper: PaperSupport,
}

impl Accepts {
    /// Whether a spool in a press's colourants is the job this printer is sent.
    ///
    /// **Where it takes PDF and prints in colour.** A printer that takes `application/pdf` is a
    /// PDF processor, and §8.6.5.5's `ICCBased` space is the one PDF names for "these four numbers
    /// are this press's" — so the spool's CMYK is a statement it reads rather than a format it
    /// has to declare. IPP has no attribute that says more about a consumer's colour management
    /// than that, and none is invented here (ADR 3911). A printer that takes PDF and says it
    /// prints no colour is sent the page as the screen draws it, in RGB and still as a PDF; a
    /// printer that takes no PDF is sent nothing, because [`Printer::submit`] refuses it by name
    /// (ADR 4095).
    #[must_use]
    pub fn press_cmyk(&self) -> bool {
        self.colour != Some(false) && self.formats.iter().any(|format| format == PDF)
    }

    /// Whether the printer takes the spool container at all: the condition [`Printer::submit`]
    /// sends under.
    #[must_use]
    pub fn pdf(&self) -> bool {
        self.formats.iter().any(|format| format == PDF)
    }
}

/// What a person chose in a print dialogue that a job carries to the printer: RFC 8011 section
/// 5.2's Job Template attributes, each only where it was chosen, so that a printer's own default
/// stands wherever the dialogue said nothing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct JobTemplate {
    /// Section 5.2.5's `copies`, "the number of copies to be printed", where more than one.
    pub copies: Option<std::num::NonZeroU16>,
    /// Section 5.2.8's `sides`.
    pub sides: Option<Sides>,
    /// The paper, as a `media-col`. `None` says nothing of it, and a press's job then asks for its
    /// own pages' paper where they have one ([`crate::print_route::PressJob`]).
    pub paper: Option<JobPaper>,
    /// Whether the printer is told not to scale a page to its paper, `print-scaling` `none`: what
    /// a spool whose every page is drawn at its own size asks (ADR 9680).
    pub own_size: bool,
    /// What the dialogue chose under the print system's own names, handed to it as chosen: its
    /// output bin, paper type, quality, cover sheets and the time to hold the job until (ADR 9932).
    pub options: Vec<PrintOption>,
}

/// RFC 8011 section 5.2.8's `sides`: how pages are placed on the sides of a sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sides {
    /// `one-sided`.
    OneSided,
    /// `two-sided-long-edge`: turned about the sheet's long edge.
    TwoSidedLongEdge,
    /// `two-sided-short-edge`: turned about the sheet's short edge.
    TwoSidedShortEdge,
}

impl JobTemplate {
    /// The attributes a Print-Job carries for this template.
    ///
    /// # Errors
    ///
    /// [`SubmissionError::TooLong`] for a tray whose name no keyword holds, and for an option IPP
    /// has no room for.
    fn attributes(&self) -> Result<Vec<ipp::attribute::IppAttribute>, SubmissionError> {
        // Constants, so that `const_new`'s length check is the compiler's and not a run's.
        const COPIES: IppNameLiteral = IppNameLiteral::const_new("copies");
        const SIDES: IppNameLiteral = IppNameLiteral::const_new("sides");
        const ONE_SIDED: IppKeywordLiteral = IppKeywordLiteral::const_new("one-sided");
        const LONG_EDGE: IppKeywordLiteral = IppKeywordLiteral::const_new("two-sided-long-edge");
        const SHORT_EDGE: IppKeywordLiteral = IppKeywordLiteral::const_new("two-sided-short-edge");
        let mut attributes = Vec::new();
        if let Some(copies) = self.copies.filter(|copies| copies.get() > 1) {
            attributes.push(ipp::attribute::IppAttribute::new(
                COPIES,
                ipp::value::IppValue::Integer(i32::from(copies.get())),
            ));
        }
        if let Some(sides) = self.sides {
            let keyword = match sides {
                Sides::OneSided => ONE_SIDED,
                Sides::TwoSidedLongEdge => LONG_EDGE,
                Sides::TwoSidedShortEdge => SHORT_EDGE,
            };
            attributes.push(ipp::attribute::IppAttribute::new(
                SIDES,
                ipp::value::IppValue::Keyword(keyword.into()),
            ));
        }
        if let Some(paper) = &self.paper {
            attributes.extend(paper.attribute()?);
        }
        if self.own_size {
            attributes.push(media::at_its_own_size());
        }
        for option in &self.options {
            attributes.push(option.attribute()?);
        }
        Ok(attributes)
    }
}

/// One queue of a print system, as [`Printer::queues`] lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Queue {
    /// `printer-name`: the name a job is sent to, which [`crate::print_route::cups_queue`] makes
    /// an address of.
    pub name: String,
    /// `printer-info`: the description the system shows a person, where it states one other
    /// than the name.
    pub info: Option<String>,
}

/// The MIME type the spool container is.
const PDF: &str = "application/pdf";

/// A printer, named by the host.
#[derive(Debug, Clone)]
pub struct Printer {
    /// Its IPP address.
    uri: Uri,
    /// Whose certificates an `ipps` printer is checked against.
    trust: Trust,
    /// How long it is waited for.
    patience: &'static Patience,
    /// The login name a job and its cancelling are sent under ([`login_name`]), for a print system
    /// on this machine alone.
    user: Option<String>,
}

/// The roots an `ipps` printer's certificate must chain to.
#[derive(Debug, Clone)]
enum Trust {
    /// This machine's own trust store, read when the connection is made.
    Machine,
    /// These roots alone: a test's own authority, so that a loopback endpoint can be reached over
    /// TLS without this machine trusting it.
    #[cfg(test)]
    Only(Vec<ureq::tls::Certificate<'static>>),
}

impl Printer {
    /// The printer at `address`, an `ipp://`, `ipps://` or `http://` URI such as CUPS's
    /// `ipp://localhost:631/printers/<name>`.
    ///
    /// # Errors
    ///
    /// [`SubmissionError::Address`] for anything else, [`SubmissionError::Unchecked`] for an
    /// `ipps://` address that fails `crate::submit::check_url` (the module comment says why that
    /// check comes first), and [`SubmissionError::TooLong`] for an address no request could carry: every request
    /// states it as `printer-uri`, which `ipp` holds to the 1023 octets of a `uri` and refuses past
    /// when the request is built — as the printer's refusal, naming nothing (ADR 6334).
    pub fn at(address: &str) -> Result<Self, SubmissionError> {
        let refused = || SubmissionError::Address(address.to_owned());
        // The address is carried, and the URI parser's refusal names a class of fault the
        // address shows.
        let uri: Uri = address.parse().map_err(|_| refused())?;
        match uri.scheme_str() {
            Some("ipp" | "http") if uri.host().is_some() => {}
            // The host is what `rustls` writes into the handshake and matches the certificate
            // against, so it is checked before anything of the address is built (ADR 1327).
            Some("ipps") if uri.host().is_some() => {
                crate::submit::check_url(address).map_err(|refusal| {
                    SubmissionError::Unchecked {
                        address: address.to_owned(),
                        refusal,
                    }
                })?;
            }
            _ => return Err(refused()),
        }
        // `ipp` writes the address in its own canonical form, so that is the length bounded.
        let octets = ipp::util::canonicalize_uri(&uri).to_string().len();
        if octets > IPP_STRING_MAX_LENGTH {
            return Err(SubmissionError::TooLong {
                attribute: "printer-uri",
                octets,
                most: IPP_STRING_MAX_LENGTH,
            });
        }
        let user = on_this_machine(&uri)
            .then(|| login_name(|variable| std::env::var(variable).ok()))
            .flatten();
        Ok(Self {
            uri,
            trust: Trust::Machine,
            patience: &Patience::USUAL,
            user,
        })
    }

    /// [`Self::at`], checking an `ipps` printer's certificate against `roots` alone.
    #[cfg(test)]
    pub(crate) fn trusting(
        address: &str,
        roots: Vec<ureq::tls::Certificate<'static>>,
    ) -> Result<Self, SubmissionError> {
        Self::at(address).map(|printer| Self {
            trust: Trust::Only(roots),
            ..printer
        })
    }

    /// RFC 8011 section 4.2.5's Get-Printer-Attributes, for the attributes [`Accepts`] reads.
    ///
    /// # Errors
    ///
    /// [`SubmissionError::Exchange`] where the printer cannot be reached, and
    /// [`SubmissionError::Refused`] where it answers with an error status.
    pub fn accepts(&self, _grant: PrintGrant) -> Result<Accepts, SubmissionError> {
        let operation = IppOperationBuilder::get_printer_attributes(self.uri.clone())
            .attributes(["document-format-supported", "color-supported"])
            .attributes(media::ASKED)
            .build()
            .map_err(|error| SubmissionError::Exchange(error.to_string()))?;
        let response = self.send(operation)?;
        let status = response.header().status_code();
        if !status.is_success() {
            return Err(SubmissionError::Refused(status.to_string()));
        }
        let mut accepts = Accepts::default();
        for group in response.attributes().groups() {
            for attribute in group.attributes() {
                match attribute.name().as_ref() {
                    "document-format-supported" => accepts
                        .formats
                        .extend(attribute.value().into_iter().map(ToString::to_string)),
                    "color-supported" => {
                        if let ipp::value::IppValue::Boolean(colour) = attribute.value() {
                            accepts.colour = Some(*colour);
                        }
                    }
                    _ => accepts.paper.read(attribute),
                }
            }
        }
        Ok(accepts)
    }

    /// CUPS-Get-Printers, asked of the print system at this address: every queue it has, by the
    /// name a job is sent to and the description it shows a person (CUPS Implementation of IPP,
    /// section 4.2.4; ADR 8998).
    ///
    /// Asks for `printer-name` and `printer-info` alone, so the answer stays far inside the answer
    /// limit (`ANSWER_LIMIT`) for any number of queues a machine has. CUPS answers a system with
    /// no queue with `client-error-not-found`, which is read as the empty list it means rather
    /// than as a refusal. The order is the system's own.
    ///
    /// # Errors
    ///
    /// [`SubmissionError::Exchange`] where the print system cannot be reached, and
    /// [`SubmissionError::Refused`] where it answers with any other error status.
    pub fn queues(&self, _grant: PrintGrant) -> Result<Vec<Queue>, SubmissionError> {
        use ipp::attribute::{IppAttribute, IppAttributeName};
        use ipp::model::{DelimiterTag, IppVersion, Operation, StatusCode};
        use ipp::value::IppValue;
        // Constants, for `JobTemplate::attributes`' reason.
        const NAME: IppKeywordLiteral = IppKeywordLiteral::const_new("printer-name");
        const INFO: IppKeywordLiteral = IppKeywordLiteral::const_new("printer-info");

        let mut operation =
            IppRequestResponse::new(IppVersion::v1_1(), Operation::CupsGetPrinters, None)
                .map_err(|error| SubmissionError::Exchange(error.to_string()))?;
        operation.attributes_mut().add(
            DelimiterTag::OperationAttributes,
            IppAttribute::new(
                IppAttributeName::REQUESTED_ATTRIBUTES,
                IppValue::Array(vec![
                    IppValue::Keyword(NAME.into()),
                    IppValue::Keyword(INFO.into()),
                ]),
            ),
        );
        let response = self.send(operation)?;
        let status = response.header().status_code();
        if status == StatusCode::ClientErrorNotFound {
            return Ok(Vec::new());
        }
        if !status.is_success() {
            return Err(SubmissionError::Refused(status.to_string()));
        }
        Ok(response
            .attributes()
            .groups_of(DelimiterTag::PrinterAttributes)
            .filter_map(|group| {
                let name = group.get("printer-name")?.value().to_string();
                let info = group
                    .get("printer-info")
                    .map(|info| info.value().to_string())
                    .filter(|info| !info.is_empty() && *info != name);
                (!name.is_empty()).then_some(Queue { name, info })
            })
            .collect())
    }

    /// RFC 8011 section 4.2.1's Print-Job: the spool, as `application/pdf`, under `title`, to a
    /// printer whose answer `accepts` — [`Self::accepts`]'s — names `application/pdf` among its
    /// `document-format-supported`.
    ///
    /// The spool is RFC 0009 section 2.8's container, a PDF whatever its colourants, so a printer
    /// that takes no PDF is not sent it in RGB instead: it is sent nothing (ADR 4095). `title` is
    /// the job's `job-name`, cut where it is longer than a name (`job_name`, ADR 6334). To a print
    /// system on this machine it goes under the person's login name, as [`Self::cancel`] does, so
    /// that the job is theirs to stop (ADR 9931).
    ///
    /// Returns the job as the printer took it: its `job-id` where it states one, and what it says
    /// it did not do as asked.
    ///
    /// # Errors
    ///
    /// [`SubmissionError::NoPdf`] where `accepts` names no `application/pdf`, before anything is
    /// sent; [`SubmissionError::Exchange`] where the printer did not get the job,
    /// [`SubmissionError::Unanswered`] where it did and its answer did not come back, and
    /// [`SubmissionError::Refused`] where it answers with an error status.
    pub fn submit(
        &self,
        grant: PrintGrant,
        accepts: &Accepts,
        spool: Vec<u8>,
        title: &str,
    ) -> Result<Taken, SubmissionError> {
        self.submit_with(grant, accepts, spool, title, &JobTemplate::default())
    }

    /// [`Self::submit`], carrying what a person chose in a print dialogue as `template`'s Job
    /// Template attributes (RFC 8011 section 5.2).
    ///
    /// # Errors
    ///
    /// As [`Self::submit`], and [`SubmissionError::TooLong`] for a tray whose name no keyword
    /// holds or an option IPP has no room for, before anything is sent.
    pub fn submit_with(
        &self,
        grant: PrintGrant,
        accepts: &Accepts,
        spool: Vec<u8>,
        title: &str,
        template: &JobTemplate,
    ) -> Result<Taken, SubmissionError> {
        self.submit_unless(grant, accepts, spool, title, template, &Arc::default())
    }

    /// [`Self::submit_with`], given up where `recalled` is raised before the printer has the whole
    /// job: it is then left with an incomplete request, which it prints nothing of.
    ///
    /// # Errors
    ///
    /// [`Self::submit_with`]'s, and [`SubmissionError::Exchange`] for a job given up.
    pub fn submit_unless(
        &self,
        _grant: PrintGrant,
        accepts: &Accepts,
        spool: Vec<u8>,
        title: &str,
        template: &JobTemplate,
        recalled: &Arc<AtomicBool>,
    ) -> Result<Taken, SubmissionError> {
        if !accepts.pdf() {
            return Err(SubmissionError::NoPdf(accepts.formats.clone()));
        }
        let within = self
            .patience
            // Not exact where `usize` is wider than 64 bits, which no spool's budget reaches.
            .upload(u64::try_from(spool.len()).unwrap_or(u64::MAX));
        let payload = IppPayload::new(std::io::Cursor::new(spool));
        let mut operation = IppOperationBuilder::print_job(self.uri.clone(), payload)
            .job_title(job_name(title))
            .document_format(PDF)
            .attributes(template.attributes()?);
        if let Some(user) = &self.user {
            operation = operation.user_name(user);
        }
        let operation = operation
            .build()
            .map_err(|error| SubmissionError::Exchange(error.to_string()))?;
        let sent = self.send_within(operation, within, recalled);
        let response = sent.map_err(|broken| match broken {
            Broken::Unsent(why) => SubmissionError::Exchange(why),
            Broken::Unanswered(why) => SubmissionError::Unanswered(why),
        })?;
        let status = response.header().status_code();
        if !status.is_success() {
            return Err(SubmissionError::Refused(status.to_string()));
        }
        Ok(Taken::of(&response))
    }

    /// RFC 8011 section 4.3.3's Cancel-Job: the job this printer gave the number `id` is not to be
    /// printed. "Since a Job might already be printing by the time a Cancel-Job is received, some
    /// Media Sheet pages might be printed before the Job is actually terminated."
    ///
    /// Sent under the name the job was sent under, or under none as the job was, so to the printer
    /// the two come from one person: a print system may let nobody but a job's owner cancel it.
    ///
    /// # Errors
    ///
    /// [`SubmissionError::NotCancelled`], with the printer's status or what became of the exchange.
    pub fn cancel(&self, _grant: PrintGrant, id: i32) -> Result<(), SubmissionError> {
        let mut operation = IppOperationBuilder::cancel_job(self.uri.clone(), id);
        if let Some(user) = &self.user {
            operation = operation.user_name(user);
        }
        let operation = operation
            .build()
            .map_err(|error| SubmissionError::NotCancelled(error.to_string()))?;
        let response = self.send(operation).map_err(|broken| {
            let (Broken::Unsent(why) | Broken::Unanswered(why)) = broken;
            SubmissionError::NotCancelled(why)
        })?;
        let status = response.header().status_code();
        if status.is_success() {
            Ok(())
        } else {
            Err(SubmissionError::NotCancelled(status.to_string()))
        }
    }

    /// Sends one operation that carries no document, and reads the printer's answer
    /// ([`Self::send_within`]).
    fn send(&self, operation: impl Into<IppRequestResponse>) -> Result<IppRequestResponse, Broken> {
        self.send_within(operation, self.patience.step, &Arc::default())
    }

    /// Sends one operation over HTTP (RFC 8010 section 4), or over HTTPS for an `ipps` printer
    /// (RFC 7472 section 4), and reads the printer's answer.
    ///
    /// **The agent is built the way `crate::submit` builds one, not by `ipp`'s client**, because
    /// that client follows redirects and offers no way to stop it. A redirect names a host the
    /// person did not choose, so it is refused, which is the rule for every transmission this host
    /// makes (ADR 6277, review 2307 finding S07). Refusing it also keeps an `https` hop out of a
    /// TLS stack this module never configured. The answer is read to at most [`ANSWER_LIMIT`]
    /// bytes. The upload takes at most `within`, and is given up once `recalled` is raised or the
    /// printer has taken nothing for [`Patience::stall`]; every other step takes at most
    /// [`Patience::step`].
    ///
    /// Built per exchange: a print is an operation after open, so nothing of HTTP or IPP is
    /// constructed until the first job asks (RFC 0009 section 2.11).
    fn send_within(
        &self,
        operation: impl Into<IppRequestResponse>,
        within: Duration,
        recalled: &Arc<AtomicBool>,
    ) -> Result<IppRequestResponse, Broken> {
        let mut config = self
            .patience
            .limits(within)
            .max_redirects(0)
            .http_status_as_error(false);
        if self.uri.scheme_str() == Some("ipps") {
            let roots = match &self.trust {
                Trust::Machine => crate::submit::machine_roots()
                    .map_err(|error| Broken::Unsent(error.to_string()))?,
                #[cfg(test)]
                Trust::Only(roots) => roots.clone(),
            };
            config = config.tls_config(crate::submit::tls_config(roots));
        }
        let watch = Arc::new(wire::Watch::new(Arc::clone(recalled), self.patience.stall));
        let agent = ureq::Agent::with_parts(
            config.build(),
            wire::connector(Arc::clone(&watch)),
            ureq::unversioned::resolver::DefaultResolver::default(),
        );
        let mut request = Outgoing {
            body: operation.into().into_read(),
            watch: &watch,
        };
        let sent = agent
            .post(&http_address(&self.uri))
            .header("Content-Type", "application/ipp")
            .send(ureq::SendBody::from_reader(&mut request));
        let mut answer = sent.map_err(|error| {
            if watch.may_be_whole() {
                Broken::Unanswered(error.to_string())
            } else {
                Broken::Unsent(error.to_string())
            }
        })?;
        let status = answer.status();
        if status.is_redirection() {
            let to = answer
                .headers()
                .get("location")
                .and_then(|value| value.to_str().ok())
                .unwrap_or("nowhere stated");
            return Err(Broken::Unsent(format!(
                "the printer answered HTTP {status} to {to}, and a redirect is not followed"
            )));
        }
        if !status.is_success() {
            return Err(Broken::Unsent(format!(
                "the printer answered HTTP {status}"
            )));
        }
        let mut body = Vec::new();
        answer
            .body_mut()
            .as_reader()
            .take(ANSWER_LIMIT.saturating_add(1))
            .read_to_end(&mut body)
            .map_err(|error| {
                Broken::Unanswered(format!("the answer could not be read: {error}"))
            })?;
        if u64::try_from(body.len()).unwrap_or(u64::MAX) > ANSWER_LIMIT {
            return Err(Broken::Unanswered(format!(
                "the printer's answer is longer than {ANSWER_LIMIT} bytes"
            )));
        }
        ipp::parser::IppParser::new(ipp::reader::IppReader::new(std::io::Cursor::new(body)))
            .parse()
            .map_err(|error| Broken::Unanswered(error.to_string()))
    }
}

/// A request's body, which knows when the last of it has been read out to the connection.
///
/// A printer acts on a request it has whole (RFC 9112 section 8 makes one cut short an incomplete
/// message), so a connection lost before that left nothing behind, and one lost after it may have
/// left a job (ADR 9681).
struct Outgoing<'a, R> {
    /// The bytes.
    body: R,
    /// Told when the end of them has been read.
    watch: &'a wire::Watch,
}

impl<R: std::io::Read> std::io::Read for Outgoing<'_, R> {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let read = self.body.read(into)?;
        if read == 0 && !into.is_empty() {
            self.watch.read_out();
        }
        Ok(read)
    }
}

/// Whether `uri` names this machine: `localhost`, or an address of its loopback network.
fn on_this_machine(uri: &Uri) -> bool {
    uri.host().is_some_and(|host| {
        host.eq_ignore_ascii_case("localhost")
            || host
                .trim_matches(['[', ']'])
                .parse::<std::net::IpAddr>()
                .is_ok_and(|address| address.is_loopback())
    })
}

/// The person's login name as the session states it, for RFC 8011's `requesting-user-name`; `None`
/// where it states none that attribute can hold, and a job then goes under no name.
///
/// Section 4.2.1.1 has a client send it with a Print-Job and section 4.3.3.1 with a Cancel-Job, and
/// section 5.4.2 says what a printer makes of its absence: "the Printer assumes that the
/// authenticated user is 'anonymous'". A name too long for the attribute's 255 octets is not cut,
/// because the name cut is another person's.
///
/// `variable` reads the environment: POSIX's `LOGNAME`, then `USER`, which a session that sets one
/// sets too, and Windows' `USERNAME`.
fn login_name(variable: impl Fn(&str) -> Option<String>) -> Option<String> {
    ["LOGNAME", "USER", "USERNAME"]
        .into_iter()
        .find_map(|name| variable(name).filter(|user| !user.is_empty()))
        .filter(|user| user.len() <= IPP_NAME_LENGTH)
}

/// `title` as a job's `job-name`: whole where it fits RFC 8011 section 5.1.3's `name`, which is
/// limited "so that its encoded form MUST NOT exceed 255 (MAX) octets", and otherwise cut after
/// the last character that fits.
///
/// Cut rather than refused, because the title labels the job in the printer's queue and the
/// document is what is printed. `ipp` refuses a longer name when the operation is built, which
/// failed the whole job over its label and reported that as the printer's refusal (review 2307
/// finding S09, ADR 6334).
fn job_name(title: &str) -> &str {
    let end = title.floor_char_boundary(IPP_NAME_LENGTH);
    // `floor_char_boundary` answers a boundary, so the slice is always there.
    title.get(..end).unwrap_or_default()
}

/// The HTTP address an IPP URI is reached at: RFC 3510 section 4 maps `ipp://host/path` to
/// `http://host:631/path`, and RFC 7472 section 4 maps `ipps://host/path` to
/// `https://host:631/path`, each its own port where none is written. An `http` URI is its own
/// address.
fn http_address(uri: &Uri) -> String {
    let scheme = match uri.scheme_str() {
        Some("ipp") => "http",
        Some("ipps") => "https",
        _ => return uri.to_string(),
    };
    let host = uri.host().unwrap_or_default();
    let port = uri.port_u16().unwrap_or(IPP_PORT);
    let path = uri.path_and_query().map_or("/", |path| path.as_str());
    format!("{scheme}://{host}:{port}{path}")
}

#[cfg(test)]
pub(crate) mod tests;
