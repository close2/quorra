//! §12.7.6.2's verb: the composed request sent, and what came back handed to the window.
//!
//! # What the clause asks, and what it leaves to the processor
//!
//! ISO 32000-2 §12.7.6.2:
//!
//! > Upon invocation of a submit-form action, an interactive PDF processor shall transmit the
//! > names and values of selected interactive form fields to a specified uniform resource locator
//! > (URL).
//!
//! Which names, which values, which format, which method and which URL are the document's, and
//! `pdf_model::submission::compose` has answered all of them before a host sees the request. What
//! is left is the transmission, and it is this module's: [`transmit`] sends the method, the media
//! type and the body exactly as composed, to the URL exactly as composed.
//!
//! **The clause states no duty about the answer, and that is a reading rather than an omission.**
//! Its only word on one is a NOTE — "Presumably, the URL is the address of a Web server that will
//! process them and send back a response" — and a NOTE states no requirement. The one `shall`
//! about a response is §12.7.8's, one clause over, on the format the server may answer in: Table
//! 246's `/Status` is "\[a] status string that shall be displayed indicating the result of an
//! action, typically a submit-form action", and §12.7.8.1 says FDF "can be used when submitting
//! form data to a server, receiving the response, and incorporating it into the interactive form".
//! So an FDF answer is imported through the §12.7.8 reader the import-data action already uses,
//! whose `/Status` is displayed there; a PDF answer is a document and opens beside the one that
//! sent the form; and anything else is said in a sentence with its media type, because a person
//! who pressed a button is owed what the server said even where this program cannot show it
//! (ADR 1291).
//!
//! # Which thread, and why
//!
//! **A thread of its own per submission, named `submit-form`, and never the window's.** A request
//! waits on a network for as long as the server takes, so the event thread would stop drawing and
//! stop answering keys; and the drawing thread belongs to `crate::drawing`, whose whole contract is
//! that a draw can be taken back — a request already on the wire cannot. What crosses back is a
//! [`Returned`] on a channel, collected by the window on its own timer ([`Submitter::interval`]),
//! which is [`crate::drawing`]'s pull model for its reason: one of the three toolkits cannot be
//! pushed to from another thread.
//!
//! # What is bounded
//!
//! `CLAUDE.md` principle 3: a server is as untrusted as a document. The answer's body is read to
//! at most [`RESPONSE_LIMIT`] bytes and the whole exchange to [`TIMEOUT`], each a documented
//! choice rather than a number the standard states; redirects are **not** followed, because the
//! person was asked about one URL and a server that answers "go elsewhere" is saying something
//! the person should read rather than something this program should do for them.
//!
//! # What is checked before the TLS stack sees it
//!
//! **A string a document chose enters the TLS stack, so it is checked first.** Table 239's `/F`
//! is sent exactly as composed, and its host is what `rustls` writes into the handshake's server
//! name and what `rustls-webpki` matches the server's certificate against. `ring` itself is handed
//! none of it — its inputs are the keys, signatures and transcript the server's handshake brings —
//! but the owner's condition on admitting `ring` into this process (`doc/questions/A130`, ADR 1327)
//! is that only well-formed input is passed onward. [`check_url`] is that check, run by
//! [`transmit`] and by `crate::policy::may_submit` alike: rudimentary rather than a full URL
//! grammar, each bound written beside the constant that holds it, and each failure a
//! [`UrlRefusal`] that names the check.
//!
//! # Where the request may go
//!
//! **A URL a document chose is not let reach this machine or its network unasked**
//! (`doc/questions/A1755`, ADR 4436). After [`check_url`], the host is resolved and every address
//! it resolved to is checked against the reserved blocks [`reach::reserved`] names — loopback,
//! link-local, private, unspecified and the registries' other special-purpose blocks — and the
//! connection is made to exactly the addresses checked. A submission, an import and a signature
//! policy that would reach one are not sent; the window asks about the address by its class
//! ([`Reply::Ask`]), at every level but `refuse`, and sends again only to the addresses the person
//! agreed to ([`Submitter::resend`]). A revocation location a certificate names is refused by
//! name and never asked about, since nobody reading a document can judge a certification
//! authority's address.
//!
//! **A proxy is used only where the reader configured one with [`reach::PROXY`]**
//! (`doc/questions/A1845`, ADR 4501), and never from `HTTP_PROXY`, `HTTPS_PROXY` or `ALL_PROXY`. A
//! proxy resolves the host on its own side, so through one the address check cannot be made: each
//! submission, import and signature policy is then asked about with the proxy named as the address
//! reached ([`Unreached::proxy`]), at every level but `refuse`, and sent through it only once the
//! person agreed ([`reach::Reach::Proxied`]). A revocation location stays on the checked path
//! without the proxy, refused at a reserved address as before.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

pub mod reach;

use pdf_model::action::DataFormat;
use pdf_model::submission::{Method, Submission};
use viewer_core::{DocumentId, QuestionNumber, Wanted};

/// The longest a submission may take, from the lookup of its host to the last byte of the answer
/// (ADR 4556).
///
/// **A documented choice**: the standard states none. A minute is long enough for a server doing
/// real work on a form and short enough that a person who pressed a button learns something
/// happened to it before they have given up on it.
pub const TIMEOUT: Duration = Duration::from_mins(1);

/// The most of an answer's body this program reads.
///
/// **A documented choice, and principle 3's**: a server that answers without end is the network's
/// decompression bomb. 64 MiB holds any form's answer and any PDF a form would reasonably be
/// answered with; a larger one is refused by name rather than truncated, because half a document
/// is not a document.
pub const RESPONSE_LIMIT: u64 = 64 * 1024 * 1024;

/// The longest host name [`check_url`] passes on, in octets.
///
/// RFC 1035 section 2.3.4 bounds a domain name at 255 octets in the form it travels in on the
/// wire, a length octet before each label and a zero after the last; written out with dots and
/// without the root's trailing one, that is 253 characters.
pub const NAME_OCTETS: usize = 253;

/// The longest label of a host name [`check_url`] passes on, in octets — RFC 1035 section 2.3.4's
/// bound on one label.
pub const LABEL_OCTETS: usize = 63;

/// How often a window asks whether an answer has arrived, while one is outstanding.
pub const LOOK: Duration = Duration::from_millis(50);

/// Why a submission produced no answer at all.
#[derive(Debug, thiserror::Error)]
pub enum TransmitError {
    /// The scheme is not one this program sends a form to — `crate::policy::SUBMIT_SCHEMES`.
    ///
    /// Checked again here although `crate::policy::may_submit` refused it first, for
    /// `crate::policy::open_uri`'s reason: this is the function that actually reaches the network,
    /// so it is the last place the guarantee can be made.
    #[error("{0} names no scheme this reader sends a form to (http, https)")]
    Scheme(String),
    /// The URL failed one of [`check_url`]'s checks, so nothing of it reached the TLS stack.
    #[error("{url} was refused before anything was sent: {refusal}")]
    Url {
        /// The URL as composed.
        url: String,
        /// The check it failed.
        refusal: UrlRefusal,
    },
    /// The host resolved to an address [`reach::Reach`] does not admit, so nothing was sent.
    #[error(
        "{url} was not sent: its host is {}, not an address on the public internet",
        said(found)
    )]
    Reserved {
        /// The URL as composed.
        url: String,
        /// Every address the host resolved to that was not admitted.
        found: Vec<reach::Found>,
    },
    /// Nothing was sent, because the request would go through the proxy the reader configured and
    /// the person has not yet agreed to it ([`Unreached::question`]).
    #[error("{url} was not sent: it would go through the proxy at {}", proxy.reached())]
    Proxied {
        /// The URL as composed.
        url: String,
        /// The proxy it would go through.
        proxy: reach::Proxy,
    },
    /// The host did not resolve.
    #[error("{url} names a host that did not resolve: {why}")]
    Unresolved {
        /// The URL as composed.
        url: String,
        /// The resolver's reason.
        why: String,
    },
    /// This machine's trust store could not be read, so no server could be believed.
    #[error("this machine's certificate store could not be read: {0}")]
    TrustStore(String),
    /// The request did not complete: no connection, a TLS refusal, a timeout, an answer too large.
    #[error("{0}")]
    Network(String),
}

/// The addresses a [`TransmitError::Reserved`] names, joined for its sentence.
fn said(found: &[reach::Found]) -> String {
    found
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<String>>()
        .join(" and ")
}

/// Addresses a document chose, each as a question shows it ([`crate::shown_in_a_question`]).
pub(crate) fn each_shown(addresses: &[String]) -> String {
    addresses
        .iter()
        .map(|address| crate::shown_in_a_question(address))
        .collect::<Vec<String>>()
        .join(", ")
}

/// Which of [`check_url`]'s checks a URL failed, by name.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UrlRefusal {
    /// No `//` and authority after the scheme, so the URL names no server (RFC 3986 section 3.2).
    #[error("the URL names no host after its scheme")]
    NoAuthority,
    /// User information before the host (`user@host`): a form's address has no use for it, and it
    /// is where a URL hides a host behind something that looks like one.
    #[error(
        "the URL carries user information (`@`) before its host, which this reader does not send"
    )]
    Userinfo,
    /// A `%` in the authority: a host is sent only as it is written, never decoded first.
    #[error(
        "the URL's host is percent-encoded (`%`), and this reader sends only a host written out"
    )]
    PercentEncoded,
    /// Nothing between the `//` and the port or path.
    #[error("the URL's host is empty")]
    EmptyHost,
    /// Longer than [`NAME_OCTETS`].
    #[error(
        "the host name is {0} octets long, past the {NAME_OCTETS} a domain name may have (RFC 1035 \
         section 2.3.4)"
    )]
    NameTooLong(usize),
    /// A label longer than [`LABEL_OCTETS`].
    #[error(
        "the host name has a label of {0} octets, past the {LABEL_OCTETS} a label may have (RFC \
         1035 section 2.3.4)"
    )]
    LabelTooLong(usize),
    /// Two dots together, or a dot first.
    #[error("the host name has an empty label")]
    EmptyLabel,
    /// A character that is not an ASCII letter, a digit or a hyphen, inside a label.
    #[error(
        "the host name holds {0:?}, which is not a letter, a digit, a hyphen or a dot (RFC 1035 \
         section 2.3.1)"
    )]
    Character(char),
    /// A bracketed host that does not parse as an IPv6 address.
    #[error("the bracketed host {0:?} is not an IPv6 address (RFC 3986 section 3.2.2)")]
    Ipv6(String),
    /// A port that is not one to five digits naming a number up to 65535.
    #[error("the port {0:?} is not a number from 0 to 65535 (RFC 3986 section 3.2.3)")]
    Port(String),
    /// A control character or white space in the path, query or fragment.
    #[error("the URL holds a control character or white space after its host")]
    Control,
}

/// Checks a submission's URL before any of it is handed to the HTTP client and the TLS stack.
///
/// Why this exists is the module's section *What is checked before the TLS stack sees it*: the
/// host is a string a document chose, and it enters `rustls` for the server name and for the
/// certificate's name check. What is checked, in this order:
///
/// - the authority: a `//` after the scheme, no user information (`@`) and no percent-encoding
///   (`%`) anywhere in it — which also refuses an IPv6 zone identifier, since RFC 6874 writes one
///   as `%25`;
/// - the host: either an IPv6 literal in brackets that `std::net::Ipv6Addr` parses, or a name of
///   at most [`NAME_OCTETS`] octets whose labels are non-empty, at most [`LABEL_OCTETS`] octets
///   and made of ASCII letters, digits and hyphens (RFC 1035 section 2.3.1's letters, digits and
///   hyphens, with a digit admitted first as RFC 1123 section 2.1 allows, so a dotted IPv4 address
///   passes as a name). One trailing dot, the root's, is admitted;
/// - the port, where one is written: one to five ASCII digits naming a `u16`;
/// - the rest: no control character and no white space.
///
/// **What is not checked, and why.** A hyphen first or last in a label, an all-digit name that is
/// not a real IPv4 address, and the path's and query's grammar: none of them is a string the TLS
/// stack parses — the path and query travel as application data inside the connection, and a host
/// of the wrong shape but the right characters fails at the resolver or at the certificate's name
/// check, both of which refuse by name already. An internationalised name is refused rather than
/// converted: a document that means one writes its ASCII form (RFC 5890), and this reader does
/// not choose a conversion on its behalf. The owner asked for rudimentary checks rather than a
/// grammar (`doc/questions/A130`), and a grammar is where a checker's own defects would live.
///
/// # Errors
///
/// The [`UrlRefusal`] naming the first check the URL failed.
pub fn check_url(url: &str) -> Result<(), UrlRefusal> {
    checked_authority(url).map(|_| ())
}

/// [`check_url`]'s checks, answering the host as written (an IPv6 literal with its brackets) and
/// the port where one is written.
pub(crate) fn checked_authority(url: &str) -> Result<(&str, Option<u16>), UrlRefusal> {
    let after_scheme = url
        .split_once(':')
        .map_or("", |(_, after_scheme)| after_scheme);
    let rest = after_scheme
        .strip_prefix("//")
        .ok_or(UrlRefusal::NoAuthority)?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let remainder = rest.get(authority.len()..).unwrap_or_default();
    if authority.contains('@') {
        return Err(UrlRefusal::Userinfo);
    }
    if authority.contains('%') {
        return Err(UrlRefusal::PercentEncoded);
    }
    let (host, port) = if let Some(bracketed) = authority.strip_prefix('[') {
        let (literal, after) = bracketed
            .split_once(']')
            .ok_or_else(|| UrlRefusal::Ipv6(bracketed.to_owned()))?;
        literal
            .parse::<std::net::Ipv6Addr>()
            // `AddrParseError` holds nothing; the literal is carried.
            .map_err(|_| UrlRefusal::Ipv6(literal.to_owned()))?;
        let host = authority
            .get(..literal.len().saturating_add(2))
            .unwrap_or(authority);
        if after.is_empty() {
            (host, None)
        } else {
            (
                host,
                Some(
                    after
                        .strip_prefix(':')
                        .ok_or_else(|| UrlRefusal::Port(after.to_owned()))?,
                ),
            )
        }
    } else {
        let (host, port) = match authority.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (authority, None),
        };
        check_name(host)?;
        (host, port)
    };
    let mut number = None;
    if let Some(port) = port {
        // `u16::from_str` admits a leading `+`, which is no port RFC 3986 section 3.2.3 writes.
        let digits =
            !port.is_empty() && port.len() <= 5 && port.bytes().all(|b| b.is_ascii_digit());
        number = Some(
            port.parse::<u16>()
                .ok()
                .filter(|_| digits)
                .ok_or_else(|| UrlRefusal::Port(port.to_owned()))?,
        );
    }
    if remainder
        .chars()
        .any(|character| character.is_control() || character.is_whitespace())
    {
        return Err(UrlRefusal::Control);
    }
    Ok((host, number))
}

/// [`check_url`]'s checks on a host written as a name.
fn check_name(host: &str) -> Result<(), UrlRefusal> {
    if host.is_empty() {
        return Err(UrlRefusal::EmptyHost);
    }
    let name = host.strip_suffix('.').unwrap_or(host);
    if name.len() > NAME_OCTETS {
        return Err(UrlRefusal::NameTooLong(name.len()));
    }
    for label in name.split('.') {
        if label.is_empty() {
            return Err(UrlRefusal::EmptyLabel);
        }
        if label.len() > LABEL_OCTETS {
            return Err(UrlRefusal::LabelTooLong(label.len()));
        }
        if let Some(character) = label
            .chars()
            .find(|character| !(character.is_ascii_alphanumeric() || *character == '-'))
        {
            return Err(UrlRefusal::Character(character));
        }
    }
    Ok(())
}

/// What a server answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    /// RFC 9110 section 15's status code.
    pub status: u16,
    /// The answer's media type, lower-cased and without parameters, where it stated one.
    pub media_type: Option<String>,
    /// RFC 9110 section 10.2.2's `Location`, where the answer is a redirect this program did not
    /// follow.
    pub location: Option<String>,
    /// The body, at most [`RESPONSE_LIMIT`] bytes.
    pub body: Vec<u8>,
}

/// Sends §12.7.6.2's composed request, blocking, and returns what the server answered.
///
/// The method, the URL, the media type and the body are the composition's, sent unchanged: a GET
/// carries its data in the URL's query and no body, and a POST carries the body under
/// `Submission::media_type` — which is §12.7.5.3's `multipart/form-data` with its boundary where a
/// file-select control made it one.
///
/// **TLS is `rustls` over `ring`, with this machine's own trust store**, which is ADR 1291's
/// choice: no OpenSSL, and the certificates a person trusts are their setting rather than a list
/// this program ships.
///
/// **It goes only where `reach` admits** (`doc/questions/A1755`): the host is resolved, every
/// address is checked, and the connection is made to those addresses and no others.
///
/// # Errors
///
/// [`TransmitError`], where nothing was answered — [`TransmitError::Reserved`] where the host
/// resolved to an address `reach` does not admit. An answer with any status is a [`Response`]: a
/// `404` is something the server *said*.
pub fn transmit(submission: &Submission, reach: &reach::Reach) -> Result<Response, TransmitError> {
    transmit_through(submission, reach, &reach::system())
}

/// [`transmit`], with the host resolved by `lookup` rather than the system's resolver — the seam a
/// test resolves a name to an address of its choosing through.
///
/// # Errors
///
/// As [`transmit`].
pub fn transmit_through(
    submission: &Submission,
    reach: &reach::Reach,
    lookup: &Arc<reach::Lookup>,
) -> Result<Response, TransmitError> {
    let agent = checked_agent(&submission.url, Some((reach, lookup)))?;
    let sent = match submission.method {
        Method::Get => agent.get(&submission.url).call(),
        Method::Post => agent
            .post(&submission.url)
            .header("Content-Type", &submission.media_type)
            .send(&submission.body[..]),
    };
    answered(sent)
}

/// Fetches the form data an import names by an absolute URI, blocking: Table Annex O.4's `fdf`
/// (ADR 1527).
///
/// [`transmit`]'s client, scheme check, [`check_url`], [`TIMEOUT`] and [`RESPONSE_LIMIT`], with a
/// GET and no body: the same act class under the same level (`crate::policy::may_fetch_import`), so
/// the same bounds, and a server that answers more than a form's data could be is refused by name
/// rather than read without end.
///
/// It goes only where `reach` admits, as [`transmit`] does.
///
/// # Errors
///
/// [`TransmitError`], where nothing was answered or the answer was over the bound.
pub fn fetch(url: &str, reach: &reach::Reach) -> Result<Response, TransmitError> {
    fetch_through(url, reach, &reach::system())
}

/// [`fetch`], with the host resolved by `lookup`, for [`transmit_through`]'s reason.
///
/// # Errors
///
/// As [`fetch`].
pub fn fetch_through(
    url: &str,
    reach: &reach::Reach,
    lookup: &Arc<reach::Lookup>,
) -> Result<Response, TransmitError> {
    answered(checked_agent(url, Some((reach, lookup)))?.get(url).call())
}

/// [`fetch`] for a trusted list, whose URL is not a document's: the European Commission's list of
/// lists, or a list that signed list names (`crate::trusted_list_fetch`). `doc/questions/A1755`
/// is about the URLs a document chooses, so a list's host is resolved and connected to as the
/// HTTP client does by itself, through any proxy this machine names.
pub(crate) fn fetch_list(url: &str) -> Result<Response, TransmitError> {
    answered(checked_agent(url, None)?.get(url).call())
}

/// The agent for one URL, after the scheme and [`check_url`] — the last place either guarantee can
/// be made, for `crate::policy::open_uri`'s reason — and, where `reach` is given, after its host
/// resolved to addresses `reach` admits, which the agent is then pinned to.
///
/// **One deadline for the lookup and the exchange** (ADR 4556): the lookup is waited for at most
/// [`TIMEOUT`], and the agent is given what the lookup left of it.
fn checked_agent(
    url: &str,
    reach: Option<(&reach::Reach, &Arc<reach::Lookup>)>,
) -> Result<ureq::Agent, TransmitError> {
    let began = std::time::Instant::now();
    let scheme = url
        .split_once(':')
        .map(|(scheme, _)| scheme.to_ascii_lowercase());
    let secure = match scheme.as_deref() {
        Some("https") => true,
        Some("http") => false,
        _ => return Err(TransmitError::Scheme(url.to_owned())),
    };
    let (host, port) = checked_authority(url).map_err(|refusal| TransmitError::Url {
        url: url.to_owned(),
        refusal,
    })?;
    let Some((reach, lookup)) = reach else {
        return agent(secure, Through::Machine, TIMEOUT);
    };
    if let reach::Reach::Proxied(proxy) = reach {
        return agent(secure, Through::Proxy(proxy), TIMEOUT);
    }
    // RFC 9110 sections 4.2.1 and 4.2.2: port 80 for `http` and 443 for `https` where none is
    // written.
    let port = port.unwrap_or(if secure { 443 } else { 80 });
    let addresses =
        reach::resolve(host, port, reach, lookup, TIMEOUT).map_err(
            |unresolved| match unresolved {
                reach::Unresolved::Lookup(why) => TransmitError::Unresolved {
                    url: url.to_owned(),
                    why,
                },
                reach::Unresolved::Expired(waited) => TransmitError::Unresolved {
                    url: url.to_owned(),
                    why: expired(waited),
                },
                reach::Unresolved::Reserved(found) => TransmitError::Reserved {
                    url: url.to_owned(),
                    found,
                },
            },
        )?;
    agent(
        secure,
        Through::Pinned(addresses),
        TIMEOUT.saturating_sub(began.elapsed()),
    )
}

/// What an expired lookup says: the resolver's silence, the ceiling it ran into, and that nothing
/// was sent.
fn expired(waited: Duration) -> String {
    format!(
        "the resolver gave no answer in {} s, the whole of this request's ceiling, so nothing was \
         sent (ADR 4556)",
        waited.as_secs()
    )
}

/// How an agent reaches the host a URL names.
enum Through<'a> {
    /// Connected to these addresses, which [`reach::resolve`] checked, through no proxy.
    Pinned(Vec<std::net::SocketAddr>),
    /// Through the proxy the reader configured and the person agreed to, which resolves the host.
    Proxy(&'a reach::Proxy),
    /// As the HTTP client does by itself, through any proxy this machine's environment names: a
    /// trusted list's URL, which no document chose.
    Machine,
}

/// What came back, with the body read to at most [`RESPONSE_LIMIT`] bytes.
fn answered(
    sent: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<Response, TransmitError> {
    let mut answer = sent.map_err(|error| TransmitError::Network(error.to_string()))?;
    let status = answer.status().as_u16();
    let header = |name: &str| {
        answer
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
    };
    let media_type = header("content-type").map(|value| media_type_of(&value));
    let location = header("location");
    let body = answer
        .body_mut()
        .with_config()
        .limit(RESPONSE_LIMIT)
        .read_to_vec()
        .map_err(|error| {
            TransmitError::Network(format!("the answer could not be read: {error}"))
        })?;
    Ok(Response {
        status,
        media_type,
        location,
        body,
    })
}

/// The agent one submission is sent with.
///
/// Built per submission rather than held, because a submission is a rare act off the launch path
/// and an agent held from startup would read the trust store before page one — `CLAUDE.md` section
/// 2's rule. The store is read only for `https`, which is the only scheme that needs it.
///
/// [`Through::Pinned`] is the addresses [`reach::resolve`] checked: the agent connects to them and
/// to nothing it resolves itself, and **through no proxy**, the environment's included, because a
/// proxy resolves the name on its own side and the check would then be of an address nothing
/// connects to (ADR 4436). [`Through::Proxy`] is the one proxy a person agreed to (ADR 4501).
fn agent(
    secure: bool,
    through: Through<'_>,
    ceiling: Duration,
) -> Result<ureq::Agent, TransmitError> {
    let mut config = ureq::Agent::config_builder()
        .timeout_global(Some(ceiling))
        .max_redirects(0)
        .http_status_as_error(false);
    if secure {
        config = config.tls_config(tls_config(machine_roots()?));
    }
    Ok(match through {
        Through::Pinned(addresses) => ureq::Agent::with_parts(
            config.proxy(None).build(),
            ureq::unversioned::transport::DefaultConnector::default(),
            reach::Pinned(addresses),
        ),
        Through::Proxy(proxy) => {
            let client = proxy.client().map_err(|error| {
                TransmitError::Network(format!(
                    "the proxy at {} could not be used: {error}",
                    proxy.reached()
                ))
            })?;
            config.proxy(Some(client)).build().new_agent()
        }
        Through::Machine => config.build().new_agent(),
    })
}

/// This machine's own trust store, read when a TLS connection is about to be made and not before.
///
/// # Errors
///
/// [`TransmitError::TrustStore`] where the store holds no certificate.
pub(crate) fn machine_roots() -> Result<Vec<ureq::tls::Certificate<'static>>, TransmitError> {
    let found = rustls_native_certs::load_native_certs();
    if found.certs.is_empty() {
        let why = found
            .errors
            .first()
            .map_or_else(|| "it holds no certificate".to_owned(), ToString::to_string);
        return Err(TransmitError::TrustStore(why));
    }
    Ok(found
        .certs
        .iter()
        .map(|certificate| ureq::tls::Certificate::from_der(certificate.as_ref()).to_owned())
        .collect())
}

/// The TLS this host speaks, and the only one: `rustls` over `ring`, trusting `roots` and nothing
/// else (ADR 1291's choice, and principle 3's named exception, ADR 1327). A submit-form action and
/// an `ipps` print both connect through it (`crate::print_submission`), each after its address
/// passed [`check_url`].
pub(crate) fn tls_config(roots: Vec<ureq::tls::Certificate<'static>>) -> ureq::tls::TlsConfig {
    ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::Rustls)
        .root_certs(ureq::tls::RootCerts::Specific(Arc::new(roots)))
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .build()
}

/// RFC 9110 section 8.3.1's `type/subtype`, lower-cased, with any parameter dropped.
fn media_type_of(value: &str) -> String {
    value
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
}

/// What a window does with an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// §12.7.8's form data: hand it to `viewer_core::Command::Respond` in this format.
    Import {
        /// Which request the bytes answer: a submission, or the import that named the URL.
        answers: Importing,
        /// FDF or XFDF: a submission's by the answer's media type, a fetched import's by the URI's
        /// name (`pdf_model::action::data_format`).
        format: DataFormat,
        /// The body.
        bytes: Vec<u8>,
        /// What to say about the exchange before the import says what it applied, told where the
        /// level's warning is in it (ADR 4062).
        note: crate::Said,
    },
    /// A PDF: open it beside the document that sent the form.
    Document {
        /// The body.
        bytes: Vec<u8>,
        /// What to say about the exchange, told where the level's warning is in it.
        note: crate::Said,
    },
    /// Say this, and do nothing else — told where the level's warning is in it.
    Say(crate::Said),
    /// Nothing was sent, because the host resolved to an address on this machine or its network:
    /// put [`Unreached::question`] to the person, at every level but `refuse` — the level was
    /// already asked and this is the separate question `doc/questions/A1755` owes — and then
    /// [`Submitter::resend`] it, or say [`Unreached::declined`].
    Ask(Box<Unreached>),
}

/// One request as its thread is started with it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Request {
    /// The document that asked.
    document: DocumentId,
    /// Which request it is.
    asked: Asked,
    /// Where it goes.
    url: String,
    /// The level's warning, where it gave one.
    warned: Option<crate::Warning>,
    /// Whether the file that asked had left its tab when this was last sent
    /// ([`Returned::asker_left`]).
    asker_left: bool,
}

/// A request stopped before anything was sent, because its host resolved to addresses that are
/// not on the public internet (`doc/questions/A1755`, ADR 4436), or because it would go through the
/// proxy the reader configured (`doc/questions/A1845`, ADR 4501): what [`Reply::Ask`] asks about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unreached {
    /// The request, kept whole to be sent again.
    request: Request,
    /// The addresses the question names, which [`Submitter::resend`] then admits; empty where the
    /// request was stopped for its proxy.
    found: Vec<reach::Found>,
    /// The proxy the question names as the address reached, which [`Submitter::resend`] then
    /// sends through.
    through: Option<reach::Proxy>,
}

impl Unreached {
    /// The same request, for a file that has left its tab since it was stopped
    /// ([`Returned::asker_left`]).
    #[must_use]
    pub const fn left(mut self) -> Self {
        self.request.asker_left = true;
        self
    }

    /// The document that asked.
    #[must_use]
    pub const fn document(&self) -> DocumentId {
        self.request.document
    }

    /// Where it was to go.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.request.url
    }

    /// The addresses the host resolved to that are not on the public internet.
    #[must_use]
    pub fn found(&self) -> &[reach::Found] {
        &self.found
    }

    /// The proxy the request would go through, where that is what stopped it.
    #[must_use]
    pub const fn proxy(&self) -> Option<&reach::Proxy> {
        self.through.as_ref()
    }

    /// What the question's window is called by: the subject of the request it stopped.
    #[must_use]
    pub const fn subject(&self) -> crate::Subject {
        match self.request.asked {
            Asked::Submission(_) => crate::Subject::Submission,
            Asked::Import { .. } => crate::Subject::Fetch,
            Asked::Policy(_) => crate::Subject::Policy,
            Asked::Revocation => crate::Subject::Revocation,
        }
    }

    /// What the act was, in the words its question and its refusal use.
    fn act(&self) -> &'static str {
        match self.request.asked {
            Asked::Submission(_) => "This document's form would be sent to",
            Asked::Import { .. } => "This document's import would fetch form data from",
            Asked::Policy(_) => "This document's signature policy would be fetched from",
            Asked::Revocation => "A certificate's revocation status would be fetched from",
        }
    }

    /// The question a window puts before sending: each address by its class and its block, and
    /// what the two answers do.
    ///
    /// **Asked at every level but `refuse`**, `send` included, because the levels were set about
    /// servers on the internet: a document reaching this machine's own services or its local
    /// network is a different act, and at `warn` and `send` nobody would otherwise see the URL.
    ///
    /// Through a proxy, the question names **the proxy as the address reached**: this program
    /// connects to it and to nothing else, and where the proxy sends the request is the proxy's
    /// network's to decide, which is why it is asked every time rather than checked.
    #[must_use]
    pub fn question(&self) -> crate::restriction::Question {
        if let Some(proxy) = &self.through {
            return crate::restriction::Question {
                reasons: crate::policy::under_its_host(
                    &self.request.url,
                    &format!(
                        "{} {} through the proxy at {} — the address this program reaches. The proxy \
                     looks up the host on its own network, so this program cannot tell whether it \
                     leads to the public internet or to a service near the proxy.",
                        self.act(),
                        crate::shown_in_a_question(&self.request.url),
                        proxy.reached(),
                    ),
                ),
                choice: format!(
                    "This is asked whatever the level for sending to a server is, unless it is {}. \
                     \"{}\" sends it through {} this once; \"{}\" sends nothing.",
                    crate::policy::Submissions::Refuse.as_str(),
                    crate::restriction::GO_AHEAD,
                    proxy.reached(),
                    crate::restriction::DO_NOT,
                ),
            };
        }
        crate::restriction::Question {
            reasons: crate::policy::under_its_host(
                &self.request.url,
                &format!(
                    "{} {}, whose host is {} — on this machine or the network it is on, not on the \
                 public internet. A document that reaches such an address can reach a service \
                 that trusts it because it is local.",
                    self.act(),
                    crate::shown_in_a_question(&self.request.url),
                    said(&self.found),
                ),
            ),
            choice: format!(
                "This is asked whatever the level for sending to a server is, unless it is {}. \
                 \"{}\" sends it to {} this once; \"{}\" sends nothing.",
                crate::policy::Submissions::Refuse.as_str(),
                crate::restriction::GO_AHEAD,
                if self.found.len() == 1 {
                    "that address"
                } else {
                    "those addresses"
                },
                crate::restriction::DO_NOT,
            ),
        }
    }

    /// What a window says when the request is not sent after all: `why` is the person's no, or
    /// the reason the question could not be put.
    #[must_use]
    pub fn declined(&self, why: &str) -> crate::Said {
        if let Some(proxy) = &self.through {
            return crate::Said::with(
                format!(
                    "{} was not sent through the proxy at {} — {why}",
                    self.request.url,
                    proxy.reached()
                ),
                self.request.warned.as_ref(),
            );
        }
        crate::Said::with(
            format!(
                "{} was not sent: its host is {} — {why}",
                self.request.url,
                said(&self.found)
            ),
            self.request.warned.as_ref(),
        )
    }

    /// The command that ends the request where it is not sent, if one does: a submission not sent
    /// is a cancelled one, whose `postSubmit` the form still runs (XFA 3.3 page 389, ADR 2764).
    ///
    /// `None` where the file that composed it has left its tab: the form there now sent nothing
    /// (ADR 9837).
    #[must_use]
    pub const fn ended(&self) -> Option<viewer_core::Command> {
        if self.request.asker_left {
            return None;
        }
        match self.request.asked {
            Asked::Submission(_) => Some(viewer_core::Command::Unanswered {
                document: self.request.document,
            }),
            Asked::Import { .. } | Asked::Policy(_) | Asked::Revocation => None,
        }
    }
}

/// The media types an FDF answer may arrive under.
///
/// §12.7.8.1 states the first — "FDF shall use the MIME media type application/vnd.fdf" — and the
/// second is IANA's registration of the same format by ISO TC 171/SC 2, taken as the same bytes
/// because a server using the registry's name has named FDF (ADR 1291).
pub const FDF_TYPES: [&str; 2] = ["application/vnd.fdf", "application/fdf"];

/// The media types an XFDF answer may arrive under: ISO TC 171/SC 2's registration, and the alias
/// that registration names as deprecated.
pub const XFDF_TYPES: [&str; 2] = ["application/xfdf", "application/vnd.adobe.xfdf"];

/// What an answer comes to: an import, a document, or a sentence.
///
/// **Only a successful answer is acted on.** RFC 9110 section 15.3's 2xx is the server saying the
/// request was accepted; anything else is said, with its media type, and not imported — a form
/// filled from an error page would be a form filled from something the server did not mean.
#[must_use]
pub fn reply(url: &str, response: Response, warned: Option<&crate::Warning>) -> Reply {
    use std::fmt::Write as _;

    let media = response.media_type.as_deref().unwrap_or("no media type");
    let note = format!(
        "submit-form: {url} answered {} ({media}, {} byte(s))",
        response.status,
        response.body.len()
    );
    let mut note = crate::Said::with(note, warned);
    if !(200..300).contains(&response.status) {
        if let Some(location) = &response.location {
            // `fmt::Write for String` never answers `Err`: the discard is that infallibility.
            let _ = write!(
                note,
                "; it points to {location}, which this reader does not follow on a document's \
                 behalf"
            );
        }
        return Reply::Say(note);
    }
    if let Some(format) = form_data(&response) {
        return Reply::Import {
            answers: Importing::Submission,
            format,
            bytes: response.body,
            note,
        };
    }
    if response.media_type.as_deref() == Some("application/pdf") {
        return Reply::Document {
            bytes: response.body,
            note,
        };
    }
    if response.body.is_empty() {
        return Reply::Say(note);
    }
    // `fmt::Write for String` never answers `Err`: the discard is that infallibility.
    let _ = write!(
        note,
        "; this program shows form values and PDF documents, and the server's answer is neither \
         (ISO 32000-2 §12.7.8: {media})"
    );
    Reply::Say(note)
}

/// The format of §12.7.8's form data a submission's answer carries, where it carries any: a 2xx
/// under one of [`FDF_TYPES`] or [`XFDF_TYPES`]. The one reading [`reply`] imports by and
/// [`Returned::follow_up`] tells an unanswered submission by, so the two cannot disagree.
fn form_data(response: &Response) -> Option<DataFormat> {
    if !(200..300).contains(&response.status) {
        return None;
    }
    match response.media_type.as_deref() {
        Some(media) if FDF_TYPES.contains(&media) => Some(DataFormat::Fdf),
        Some(media) if XFDF_TYPES.contains(&media) => Some(DataFormat::Xfdf),
        _ => None,
    }
}

/// What a fetched import's answer comes to: the bytes to import, or a sentence.
///
/// **The format is the URI's name, never the answer's media type** — `pdf_model::action::data_format`
/// answers both §12.7.6.4's file and Annex O's, and one opinion of what an `.xfdf` is holds for
/// both routes. Only a 2xx is imported, for [`reply`]'s reason; a body that is not the format its
/// name says is reported by the import that reads it (ADR 1527).
#[must_use]
pub fn fetched(
    url: &str,
    format: DataFormat,
    number: QuestionNumber,
    response: Response,
    warned: Option<&crate::Warning>,
) -> Reply {
    use std::fmt::Write as _;

    let media = response.media_type.as_deref().unwrap_or("no media type");
    let note = format!(
        "import-data: {url} answered {} ({media}, {} byte(s))",
        response.status,
        response.body.len()
    );
    let mut note = crate::Said::with(note, warned);
    if !(200..300).contains(&response.status) {
        if let Some(location) = &response.location {
            // `fmt::Write for String` never answers `Err`: the discard is that infallibility.
            let _ = write!(
                note,
                "; it points to {location}, which this reader does not follow on a document's \
                 behalf"
            );
        }
        note.push_str("; nothing was imported");
        return Reply::Say(note);
    }
    if response.body.is_empty() {
        note.push_str("; there is nothing to import");
        return Reply::Say(note);
    }
    Reply::Import {
        answers: Importing::Request(number),
        format,
        bytes: response.body,
        note,
    }
}

/// Which request form data from a server answers, and so how it is given to the viewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Importing {
    /// A submission's answer.
    Submission,
    /// The import that asked for the file by this number.
    Request(QuestionNumber),
}

impl Importing {
    /// The command that gives `document` the form data `source` answered with, naming the question
    /// it answers where it answers one (ADR 9837).
    #[must_use]
    pub fn respond(
        self,
        document: DocumentId,
        source: String,
        format: DataFormat,
        bytes: Vec<u8>,
    ) -> viewer_core::Command {
        let respond = |answers| viewer_core::Command::Respond {
            document,
            answers,
            source,
            format,
            bytes,
        };
        match self {
            Self::Submission => respond(viewer_core::Answered::Submission),
            Self::Request(number) => respond(viewer_core::Answered::Import).in_answer_to(number),
        }
    }
}

/// Which request a [`Returned`] answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// §12.7.6.2's submission, whose answer [`reply`] reads. It travels with the request so that
    /// one stopped at a reserved address can be sent again once the person agrees
    /// ([`Submitter::resend`]).
    Submission(Box<Submission>),
    /// A fetched import, whose answer [`fetched`] reads.
    Import {
        /// The format its URI's name says.
        format: DataFormat,
        /// Which of the viewer's questions it answers, so that what one file asked for is given to
        /// no other that names the same URL (ADR 9837).
        number: QuestionNumber,
    },
    /// A signature policy's published copy, whose answer
    /// [`crate::policy::signature_policy_fetched`] compares with the digest the signer signed
    /// (ADRs 1728, 1738). Boxed because the identifier, the URL and the digest travel with it and
    /// the other two arms are a byte.
    Policy(Box<pdf_signature::policy::PublishedPolicy>),
    /// A CRL or an OCSP response from a location a certificate names, whose answer
    /// [`crate::revocation_fetch::revocation_fetched`] says and [`Returned::follow_up`] hands to
    /// the document's validation (ADR 4202).
    Revocation,
}

/// One request's end, as it crosses back to the window.
#[derive(Debug)]
pub struct Returned {
    /// The document that sent the form or asked for the data, which is the one an FDF answer is
    /// imported into.
    pub document: DocumentId,
    /// Which request it was.
    pub asked: Asked,
    /// Where it was sent.
    pub url: String,
    /// [`Submissions::Warn`](crate::policy::Submissions::Warn)'s sentence, where the level asked
    /// for one.
    pub warned: Option<crate::Warning>,
    /// What the server answered, or why nothing was.
    pub answer: Result<Response, TransmitError>,
    /// Whether the file that asked has left the tab since — closed, or another put in its place
    /// ([`Submitter::file_gone`]). What the server sent for that file is then nobody's here: it
    /// fills no other file's fields and stands behind no other file's signature (ADR 9837). A
    /// document it answered with still opens, in a tab of its own.
    pub asker_left: bool,
}

impl Returned {
    /// The command that follows [`Self::reply`]'s sentence, where one does: dispatched after it
    /// is said.
    ///
    /// **A signature policy's copy** goes to the document's validation, so the reader is told
    /// what was fetched before what its constraints come to. Every 2xx body goes, whatever
    /// [`crate::policy::signature_policy_fetched`]'s comparison found: the core binds the copy
    /// from the signature's own identifier, and a document stating a digest over its own rules can
    /// be bound by that digest where its octets are not (ADR 2624). Only a 2xx is read, for
    /// [`reply`]'s reason.
    ///
    /// **A submission that brought no form data** ends with `viewer_core::Command::Unanswered`: it
    /// was not answered, the server refused it, or it answered with a document or with nothing
    /// [`reply`] imports. XFA 3.3 page 447 has the client run a form's `postSubmit` events
    /// "\[w]hether or not the submit succeeded", and only the window sees how the transmission
    /// ended (ADR 2764). A submission whose answer is imported ends with
    /// `viewer_core::Command::Respond` instead, which fires them before the import.
    ///
    /// `None` for every other request, and for one whose file has left ([`Self::asker_left`]).
    #[must_use]
    pub fn follow_up(&self) -> Option<viewer_core::Command> {
        if self.asker_left {
            return None;
        }
        match (&self.asked, &self.answer) {
            (Asked::Policy(policy), Ok(response)) => {
                (200..300)
                    .contains(&response.status)
                    .then(|| viewer_core::Command::PolicyCopy {
                        document: self.document,
                        policy: (**policy).clone(),
                        copy: response.body.clone(),
                    })
            }
            (Asked::Revocation, Ok(response)) => (200..300).contains(&response.status).then(|| {
                viewer_core::Command::RevocationMaterial {
                    document: self.document,
                    url: self.url.clone(),
                    material: response.body.clone(),
                }
            }),
            (Asked::Submission(_), answer) => {
                ends_unanswered(answer).then_some(viewer_core::Command::Unanswered {
                    document: self.document,
                })
            }
            (Asked::Policy(_) | Asked::Revocation, Err(_)) | (Asked::Import { .. }, _) => None,
        }
    }

    /// What the window does about it — [`reply`] for an answer, a sentence for none. Form data for
    /// a file that has left is said and imported nowhere.
    #[must_use]
    pub fn reply(self) -> Reply {
        let asker_left = self.asker_left;
        match self.read() {
            Reply::Import { mut note, .. } if asker_left => {
                note.push_str("; not imported, because the file that asked is no longer open here");
                Reply::Say(note)
            }
            read => read,
        }
    }

    /// [`Self::reply`] for a file that is still there.
    fn read(self) -> Reply {
        match (self.asked, self.answer) {
            // A revocation location is refused at a reserved address and never asked about:
            // nobody reading a document can judge a certification authority's address
            // (`doc/questions/A1755`).
            (Asked::Revocation, Err(TransmitError::Reserved { url, found })) => {
                Reply::Say(crate::Said::with(
                    format!(
                        "revocation: {url} was refused: its host is {}, and a location a \
                         certificate names is never fetched from this machine or its network",
                        said(&found)
                    ),
                    self.warned.as_ref(),
                ))
            }
            (asked, Err(TransmitError::Reserved { url, found })) => {
                Reply::Ask(Box::new(Unreached {
                    request: Request {
                        document: self.document,
                        asked,
                        url,
                        warned: self.warned,
                        asker_left: self.asker_left,
                    },
                    found,
                    through: None,
                }))
            }
            (asked, Err(TransmitError::Proxied { url, proxy })) => {
                Reply::Ask(Box::new(Unreached {
                    request: Request {
                        document: self.document,
                        asked,
                        url,
                        warned: self.warned,
                        asker_left: self.asker_left,
                    },
                    found: Vec::new(),
                    through: Some(proxy),
                }))
            }
            // Both halves are the policy module's, which says every outcome — a failure to
            // connect included — in the one sentence that ends by saying where the policy's
            // constraints are enforced from.
            (Asked::Policy(policy), answer) => {
                crate::policy::signature_policy_fetched(&policy, answer, self.warned.as_ref())
            }
            (Asked::Revocation, answer) => Reply::Say(crate::revocation_fetch::revocation_fetched(
                &self.url,
                &answer,
                self.warned.as_ref(),
            )),
            (Asked::Submission(_), Ok(response)) => {
                reply(&self.url, response, self.warned.as_ref())
            }
            (Asked::Import { format, number }, Ok(response)) => {
                fetched(&self.url, format, number, response, self.warned.as_ref())
            }
            (Asked::Submission(_), Err(error)) => Reply::Say(crate::Said::plain(format!(
                "submit-form: {} was not answered — {error}",
                self.url
            ))),
            (Asked::Import { .. }, Err(error)) => Reply::Say(crate::Said::plain(format!(
                "import-data: {} was not fetched — {error}",
                self.url
            ))),
        }
    }
}

/// Whether a submission's answer ends it unanswered: every answer but form data, except a stop at
/// a reserved address, which has not ended — [`Reply::Ask`]'s question decides, and its no
/// follows up with [`Unreached::ended`].
fn ends_unanswered(answer: &Result<Response, TransmitError>) -> bool {
    match answer {
        Err(TransmitError::Reserved { .. } | TransmitError::Proxied { .. }) => false,
        Ok(response) => form_data(response).is_none(),
        Err(_) => true,
    }
}

/// A request's end as its thread sends it: how many files had left the tab when it was sent, or
/// `None` where the file that asked was already among them.
type Sent = (Option<u64>, Returned);

/// The submissions a window has on the wire, and the answers that have come back.
///
/// Held by the window for its life. [`Self::send`] starts a thread per submission; [`Self::collect`]
/// is what the window's timer calls, and [`Self::interval`] is whether that timer runs at all.
#[derive(Debug)]
pub struct Submitter {
    /// Where each thread puts its [`Returned`].
    sender: Sender<Sent>,
    /// Where the window takes them from.
    receiver: Receiver<Sent>,
    /// How many files have left each document's tab, by which an answer is known to have outlived
    /// the file that asked.
    gone: std::collections::BTreeMap<DocumentId, u64>,
    /// How many threads have not answered yet.
    outstanding: usize,
    /// The proxy [`reach::PROXY`] configured, which every request but a revocation fetch is asked
    /// about and then sent through; `None` by default (`doc/questions/A1845`).
    proxy: Option<reach::Proxy>,
}

impl Default for Submitter {
    fn default() -> Self {
        Self::new()
    }
}

impl Submitter {
    /// A window with nothing on the wire.
    #[must_use]
    pub fn new() -> Self {
        let (sender, receiver) = channel();
        Self {
            sender,
            receiver,
            gone: std::collections::BTreeMap::new(),
            outstanding: 0,
            proxy: None,
        }
    }

    /// A submitter that sends through `proxy`, the one [`reach::PROXY`] configured: each request
    /// but a revocation fetch is asked about first, the proxy named as the address it reaches
    /// (ADR 4501). `None` is [`Self::new`].
    #[must_use]
    pub fn through(proxy: Option<reach::Proxy>) -> Self {
        Self {
            proxy,
            ..Self::new()
        }
    }

    /// The file in `document`'s tab has left it, closed or replaced: whatever is on the wire for it
    /// comes back with [`Returned::asker_left`] (ADR 9837).
    pub fn file_gone(&mut self, document: DocumentId) {
        let gone = self.gone.entry(document).or_default();
        *gone = gone.saturating_add(1);
    }

    /// How many files have left `document`'s tab.
    fn left(&self, document: DocumentId) -> u64 {
        self.gone.get(&document).copied().unwrap_or_default()
    }

    /// Sends one submission on a `submit-form` thread of its own.
    ///
    /// `wake` is called on that thread once the answer is on the channel, for a window whose loop
    /// can be woken from another thread (`winit`'s proxy); a window that polls passes nothing.
    ///
    /// # Errors
    ///
    /// The sentence to say where no thread could be started, in which case nothing was sent.
    pub fn send(
        &mut self,
        document: DocumentId,
        submission: Submission,
        warned: Option<crate::Warning>,
        wake: Option<Box<dyn Fn() + Send>>,
    ) -> Result<(), String> {
        let url = submission.url.clone();
        self.start(
            Request {
                document,
                asked: Asked::Submission(Box::new(submission)),
                url,
                warned,
                asker_left: false,
            },
            reach::Reach::Public,
            wake,
        )
        .map_err(|error| format!("submit-form: no thread to send it on: {error}"))
    }

    /// Fetches one import's form data on a `fetch-import` thread of its own — [`Self::send`]'s
    /// shape, so the answer is collected on the same timer and imported into the document that
    /// asked, whichever is in front when it arrives (ADR 1527).
    ///
    /// # Errors
    ///
    /// The sentence to say where no thread could be started, in which case nothing was fetched.
    pub fn fetch(
        &mut self,
        wanted: Wanted,
        url: String,
        warned: Option<crate::Warning>,
        wake: Option<Box<dyn Fn() + Send>>,
    ) -> Result<(), String> {
        let format = pdf_model::action::data_format(&url);
        self.start(
            Request {
                document: wanted.document,
                asked: Asked::Import {
                    format,
                    number: wanted.number,
                },
                url,
                warned,
                asker_left: false,
            },
            reach::Reach::Public,
            wake,
        )
        .map_err(|error| format!("import-data: no thread to fetch it on: {error}"))
    }

    /// Fetches a signature policy's published copy on a `fetch-policy` thread of its own —
    /// [`Self::fetch`]'s shape, so the answer is collected on the same timer and a bound PDF opens
    /// beside the document whose signature named it (ADR 1738).
    ///
    /// Asked first: a window calls this only after
    /// [`crate::policy::may_fetch_signature_policy`] answered [`crate::Sending::Send`] or
    /// [`crate::Sending::Warn`], or a person answered its question yes.
    ///
    /// # Errors
    ///
    /// The sentence to say where no thread could be started, in which case nothing was fetched.
    pub fn fetch_policy(
        &mut self,
        document: DocumentId,
        policy: pdf_signature::policy::PublishedPolicy,
        warned: Option<crate::Warning>,
        wake: Option<Box<dyn Fn() + Send>>,
    ) -> Result<(), String> {
        let identifier = policy.identifier.clone();
        let url = policy.url.clone();
        self.start(
            Request {
                document,
                asked: Asked::Policy(Box::new(policy)),
                url,
                warned,
                asker_left: false,
            },
            reach::Reach::Public,
            wake,
        )
        .map_err(|error| {
            format!("signature policy {identifier}: no thread to fetch its document on: {error}")
        })
    }

    /// Fetches the revocation material at one location a certificate names on a `fetch-revocation`
    /// thread of its own — [`Self::fetch`]'s shape, so the answer is collected on the same timer
    /// and handed to the document that asked, whichever is in front when it arrives (ADR 4202).
    ///
    /// Asked first, at [`crate::revocation_fetch::may_fetch_revocation`]; `warned` is its
    /// [`crate::policy::Sending::Warn`] sentence, where the level gave one. **Always at
    /// [`reach::Reach::Public`]**: a location that resolves to a reserved address is refused by
    /// name and never asked about (`doc/questions/A1755`), so no [`Unreached`] is made of one.
    ///
    /// # Errors
    ///
    /// The sentence to say where no thread could be started, in which case nothing was fetched.
    pub fn fetch_revocation(
        &mut self,
        document: DocumentId,
        url: String,
        warned: Option<crate::Warning>,
        wake: Option<Box<dyn Fn() + Send>>,
    ) -> Result<(), String> {
        let named = url.clone();
        self.start(
            Request {
                document,
                asked: Asked::Revocation,
                url,
                warned,
                asker_left: false,
            },
            reach::Reach::Public,
            wake,
        )
        .map_err(|error| format!("revocation: no thread to fetch {named} on: {error}"))
    }

    /// Sends a request again after the person agreed to the reserved addresses its host resolved
    /// to ([`Reply::Ask`]): to the public internet and **those addresses**, and no other reserved
    /// address — so a name whose record changed since the question is asked about again rather
    /// than followed (`doc/questions/A1755`).
    ///
    /// # Errors
    ///
    /// The sentence to say where no thread could be started, in which case nothing was sent.
    pub fn resend(
        &mut self,
        unreached: Unreached,
        wake: Option<Box<dyn Fn() + Send>>,
    ) -> Result<(), String> {
        let reach = match unreached.through {
            Some(proxy) => reach::Reach::Proxied(proxy),
            None => {
                reach::Reach::Agreed(unreached.found.iter().map(|found| found.address).collect())
            }
        };
        let url = unreached.request.url.clone();
        self.start(unreached.request, reach, wake)
            .map_err(|error| format!("{url}: no thread to send it on: {error}"))
    }

    /// Starts one request's thread, named for what it asks, and counts it outstanding.
    fn start(
        &mut self,
        request: Request,
        reach: reach::Reach,
        wake: Option<Box<dyn Fn() + Send>>,
    ) -> std::io::Result<()> {
        let sender = self.sender.clone();
        let sent_after = (!request.asker_left).then(|| self.left(request.document));
        let name = match request.asked {
            Asked::Submission(_) => "submit-form",
            Asked::Import { .. } => "fetch-import",
            Asked::Policy(_) => "fetch-policy",
            Asked::Revocation => "fetch-revocation",
        };
        // A request not yet agreed to goes no further than the question where a proxy is
        // configured; a revocation location is never sent through it, and stays on the checked
        // path where a reserved address is refused rather than asked about (ADR 4501).
        let unasked_proxy =
            if reach == reach::Reach::Public && !matches!(request.asked, Asked::Revocation) {
                self.proxy.clone()
            } else {
                None
            };
        std::thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                let answer = match (&request.asked, unasked_proxy) {
                    (_, Some(proxy)) => Err(TransmitError::Proxied {
                        url: request.url.clone(),
                        proxy,
                    }),
                    (Asked::Submission(submission), None) => transmit(submission, &reach),
                    (Asked::Import { .. } | Asked::Policy(_) | Asked::Revocation, None) => {
                        fetch(&request.url, &reach)
                    }
                };
                // A window that has closed has no receiver, and an answer nobody can read is one
                // nobody is owed: the discard is the window's absence rather than a lost error.
                let returned = Returned {
                    document: request.document,
                    asked: request.asked,
                    url: request.url,
                    warned: request.warned,
                    answer,
                    asker_left: request.asker_left,
                };
                let _ = sender.send((sent_after, returned));
                if let Some(wake) = wake {
                    wake();
                }
            })?;
        self.outstanding = self.outstanding.saturating_add(1);
        Ok(())
    }

    /// Every answer that has arrived since the last look.
    pub fn collect(&mut self) -> Vec<Returned> {
        let arrived: Vec<Returned> = self
            .receiver
            .try_iter()
            .map(|(sent_after, returned)| Returned {
                asker_left: sent_after != Some(self.left(returned.document)),
                ..returned
            })
            .collect();
        self.outstanding = self.outstanding.saturating_sub(arrived.len());
        arrived
    }

    /// How long to wait before looking again, or `None` where nothing is on the wire — which is
    /// what stops a window's timer, so an idle window wakes for this never.
    #[must_use]
    pub const fn interval(&self) -> Option<Duration> {
        if self.outstanding == 0 {
            None
        } else {
            Some(LOOK)
        }
    }
}

/// Where a PDF answer is kept so that a window can open it beside the document that sent the form.
///
/// **A file, because every window opens a tab from a path**: `crate::Arrivals` carries one, and a
/// document's path is what §12.7.6.4's import resolves against and what §7.6.4.1's second attempt
/// reads again. The file is created new — never over another — readable by this user alone, in
/// `$XDG_RUNTIME_DIR` where the session has one (the directory the XDG base directory
/// specification gives a user's non-persistent runtime files) and the system's temporary
/// directory otherwise. The window says where it is, so the person can keep it (ADR 1291).
///
/// # Errors
///
/// The sentence to say where it could not be written.
pub fn keep_answer(bytes: &[u8]) -> Result<std::path::PathBuf, String> {
    use std::io::Write as _;

    let directory = std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .filter(|directory| directory.is_dir())
        .unwrap_or_else(std::env::temp_dir);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());
    let path = directory.join(format!("quorra-answer-{}-{stamp}.pdf", std::process::id()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let mut file = options.open(&path).map_err(|error| {
        format!(
            "the answer could not be kept at {}: {error}",
            path.display()
        )
    })?;
    file.write_all(bytes).map_err(|error| {
        format!(
            "the answer could not be kept at {}: {error}",
            path.display()
        )
    })?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::{Reply, Response, Through, agent, reach, reply};
    use pdf_model::action::DataFormat;

    /// The checked path's agent carries no proxy, whatever the environment's would have been
    /// (`doc/questions/A1845`): `ureq`'s default reads `HTTP_PROXY` and its kin, and `proxy(None)`
    /// replaces it. A configured proxy is the one the agent carries.
    #[test]
    fn only_a_configured_proxy_reaches_the_agent() {
        let pinned = agent(
            false,
            Through::Pinned(vec![([192, 0, 2, 1], 80).into()]),
            super::TIMEOUT,
        )
        .expect("an http agent needs no trust store");
        assert!(pinned.config().proxy().is_none());
        let configured = reach::proxy("http://127.0.0.1:3128").expect("an http proxy");
        let proxied =
            agent(false, Through::Proxy(&configured), super::TIMEOUT).expect("an http agent");
        assert_eq!(proxied.config().proxy().map(ureq::Proxy::port), Some(3128));
    }

    fn answered(status: u16, media: Option<&str>, body: &[u8]) -> Response {
        Response {
            status,
            media_type: media.map(str::to_owned),
            location: None,
            body: body.to_vec(),
        }
    }

    /// §12.7.8.1's own media type, and the registry's name for the same bytes, both import.
    #[test]
    fn an_fdf_answer_is_imported_under_either_name() {
        for media in super::FDF_TYPES {
            match reply("http://h/", answered(200, Some(media), b"%FDF-1.2"), None) {
                Reply::Import { format, .. } => assert_eq!(format, DataFormat::Fdf),
                other => panic!("{media}: {other:?}"),
            }
        }
    }

    /// A PDF opens beside; an error page is said and nothing is imported from it.
    #[test]
    fn a_pdf_opens_and_an_error_is_said() {
        assert!(matches!(
            reply(
                "http://h/",
                answered(200, Some("application/pdf"), b"%PDF"),
                None
            ),
            Reply::Document { .. }
        ));
        match reply(
            "http://h/",
            answered(500, Some("application/vnd.fdf"), b"%FDF"),
            None,
        ) {
            Reply::Say(note) => assert!(note.words().contains("answered 500"), "{note}"),
            other => panic!("{other:?}"),
        }
        match reply(
            "http://h/",
            answered(200, Some("text/html"), b"<p>thanks</p>"),
            None,
        ) {
            Reply::Say(note) => assert!(note.words().contains("text/html"), "{note}"),
            other => panic!("{other:?}"),
        }
    }
}
