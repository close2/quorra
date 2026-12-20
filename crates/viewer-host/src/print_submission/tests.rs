//! The submission against an IPP endpoint the test stands up on the loopback address.
//!
//! The endpoint is written from RFC 8010's encoding rather than from the client crate, so that
//! what the client sends is read by a second implementation: section 3.1.1's header (version,
//! operation or status, request id), section 3.1.2's delimiter-tagged groups, section 3.1.3's
//! attributes as tag, name length, name, value length and value, and the document data after the
//! `end-of-attributes-tag`. No real printer is reached.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "offsets into a request the test's own client wrote, each bounded by the lengths it states"
)]

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::TcpListener;

use super::{Accepts, PrintGrant, Printer, SubmissionError};

/// RFC 8011 section 5.4.15's operation codes this module sends.
pub(crate) const PRINT_JOB: u16 = 0x0002;
pub(crate) const GET_PRINTER_ATTRIBUTES: u16 = 0x000B;
/// CUPS-Get-Printers, CUPS Implementation of IPP section 4.2.4.
pub(crate) const CUPS_GET_PRINTERS: u16 = 0x4002;

/// One request the endpoint read: its operation, its attributes by name, and its document.
#[derive(Debug)]
pub(crate) struct Received {
    pub(crate) operation: u16,
    pub(crate) attributes: Vec<(String, Vec<u8>)>,
    pub(crate) document: Vec<u8>,
}

/// Reads one HTTP request's body, whether its length is stated or it is chunked (RFC 9112
/// section 7.1), which is how a client streaming its payload sends it.
fn http_body(stream: &mut BufReader<std::net::TcpStream>) -> Vec<u8> {
    let mut length = None;
    let mut chunked = false;
    loop {
        let mut line = String::new();
        stream.read_line(&mut line).expect("a header line");
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        let lower = line.to_ascii_lowercase();
        if let Some(value) = lower.strip_prefix("content-length:") {
            length = value.trim().parse::<usize>().ok();
        }
        if lower.starts_with("transfer-encoding:") && lower.contains("chunked") {
            chunked = true;
        }
    }
    let mut body = Vec::new();
    if chunked {
        loop {
            let mut size = String::new();
            stream.read_line(&mut size).expect("a chunk size");
            let size = usize::from_str_radix(size.trim().split(';').next().unwrap_or("0"), 16)
                .expect("a hexadecimal chunk size");
            let mut chunk = vec![0; size];
            stream.read_exact(&mut chunk).expect("the chunk");
            body.extend_from_slice(&chunk);
            let mut end = String::new();
            stream.read_line(&mut end).expect("the chunk's line end");
            if size == 0 {
                break;
            }
        }
    } else {
        let mut chunk = vec![0; length.expect("a stated length")];
        stream.read_exact(&mut chunk).expect("the body");
        body = chunk;
    }
    body
}

/// RFC 8010 section 3.1's request, decoded.
fn decoded(body: &[u8]) -> Received {
    let operation = u16::from_be_bytes([body[2], body[3]]);
    let mut at = 8;
    let mut attributes = Vec::new();
    loop {
        let tag = body[at];
        at += 1;
        // Section 3.5.1: 0x00 to 0x0F are delimiters, and 0x03 ends the attributes.
        if tag == 0x03 {
            break;
        }
        if tag < 0x10 {
            continue;
        }
        let name_length = usize::from(u16::from_be_bytes([body[at], body[at + 1]]));
        at += 2;
        let name = String::from_utf8(body[at..at + name_length].to_vec()).expect("a name");
        at += name_length;
        let value_length = usize::from(u16::from_be_bytes([body[at], body[at + 1]]));
        at += 2;
        let value = body[at..at + value_length].to_vec();
        at += value_length;
        attributes.push((name, value));
    }
    Received {
        operation,
        attributes,
        document: body[at..].to_vec(),
    }
}

/// One RFC 8010 attribute: value tag, name, value.
pub(crate) fn attribute(out: &mut Vec<u8>, tag: u8, name: &str, value: &[u8]) {
    out.push(tag);
    out.extend_from_slice(&u16::try_from(name.len()).expect("short").to_be_bytes());
    out.extend_from_slice(name.as_bytes());
    out.extend_from_slice(&u16::try_from(value.len()).expect("short").to_be_bytes());
    out.extend_from_slice(value);
}

/// An IPP/1.1 response with `status`, echoing `request`'s id, and `extra` after the operation
/// attributes section 4.1.4 of RFC 8011 requires of every response.
pub(crate) fn response(request: &[u8], status: u16, extra: &[u8]) -> Vec<u8> {
    let mut out = vec![0x01, 0x01];
    out.extend_from_slice(&status.to_be_bytes());
    out.extend_from_slice(&request[4..8]);
    out.push(0x01);
    attribute(&mut out, 0x47, "attributes-charset", b"utf-8");
    attribute(&mut out, 0x48, "attributes-natural-language", b"en");
    out.extend_from_slice(extra);
    out.push(0x03);
    out
}

/// Stands up an endpoint that answers `answers` requests in turn, each with the response the
/// closure makes of the request's body, and hands back what it received.
pub(crate) fn endpoint(
    answers: usize,
    answer: impl Fn(&[u8]) -> Vec<u8> + Send + 'static,
) -> (String, std::thread::JoinHandle<Vec<Received>>) {
    endpoint_at(vec!["/printers/test"; answers], answer)
}

/// [`endpoint`], answering one request at each of `paths` in turn: a print system's root and its
/// queues alike.
pub(crate) fn endpoint_at(
    paths: Vec<&'static str>,
    answer: impl Fn(&[u8]) -> Vec<u8> + Send + 'static,
) -> (String, std::thread::JoinHandle<Vec<Received>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let address = format!(
        "ipp://127.0.0.1:{}/printers/test",
        listener.local_addr().expect("bound").port()
    );
    let handle = std::thread::spawn(move || {
        let mut received = Vec::new();
        for path in paths {
            let (stream, _) = listener.accept().expect("a connection");
            let mut reader = BufReader::new(stream);
            let mut request_line = String::new();
            reader.read_line(&mut request_line).expect("a request line");
            assert!(
                request_line.starts_with(&format!("POST {path} ")),
                "{request_line}"
            );
            let body = http_body(&mut reader);
            let reply = answer(&body);
            let mut stream = reader.into_inner();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/ipp\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n",
                reply.len()
            )
            .expect("the head");
            stream.write_all(&reply).expect("the body");
            received.push(decoded(&body));
        }
        received
    });
    (address, handle)
}

/// A grant, as `Event::Printing` makes it.
pub(crate) fn grant() -> PrintGrant {
    PrintGrant::of(&viewer_core::Event::Printing {
        document: viewer_core::DocumentId(1),
        pages: 1,
        fidelity: viewer_core::Fidelity::Faithful,
        scaling_held: false,
    })
    .expect("the grant of a print")
}

/// What a printer that takes PDF in colour answers.
pub(crate) fn pdf_in_colour() -> Accepts {
    Accepts {
        formats: vec!["application/pdf".to_owned()],
        colour: Some(true),
    }
}

/// Get-Printer-Attributes is asked for the two attributes the choice reads, and a printer that
/// takes PDF in colour is sent the press's CMYK.
#[test]
fn a_printer_that_takes_pdf_in_colour_is_sent_the_presss_colourants() {
    let (address, served) = endpoint(1, |request| {
        let mut printer = vec![0x04];
        attribute(
            &mut printer,
            0x49,
            "document-format-supported",
            b"image/pwg-raster",
        );
        attribute(&mut printer, 0x49, "", b"application/pdf");
        attribute(&mut printer, 0x22, "color-supported", &[1]);
        response(request, 0x0000, &printer)
    });
    let accepts = Printer::at(&address)
        .expect("an ipp address")
        .accepts(grant())
        .expect("the printer answers");
    assert_eq!(
        accepts,
        Accepts {
            formats: vec!["image/pwg-raster".to_owned(), "application/pdf".to_owned()],
            colour: Some(true),
        }
    );
    assert!(accepts.press_cmyk());
    let received = served.join().expect("the endpoint");
    assert_eq!(received[0].operation, GET_PRINTER_ATTRIBUTES);
    let asked: Vec<&[u8]> = received[0]
        .attributes
        .iter()
        .filter(|(name, _)| name == "requested-attributes" || name.is_empty())
        .map(|(_, value)| value.as_slice())
        .collect();
    assert!(
        asked.contains(&&b"document-format-supported"[..]),
        "{received:?}"
    );
    assert!(asked.contains(&&b"color-supported"[..]), "{received:?}");
}

/// Neither a printer that takes no PDF nor one that prints no colour is sent the press's CMYK: the
/// second takes the screen's RGB as a PDF, and the first takes no PDF at all, which
/// [`Printer::submit`] refuses (ADR 4095).
#[test]
fn a_printer_that_takes_no_pdf_or_no_colour_is_not_sent_the_press_s_colourants() {
    let raster = Accepts {
        formats: vec!["image/urf".to_owned()],
        colour: Some(true),
    };
    assert!(!raster.press_cmyk());
    assert!(!raster.pdf());
    let grey = Accepts {
        formats: vec!["application/pdf".to_owned()],
        colour: Some(false),
    };
    assert!(!grey.press_cmyk());
    assert!(grey.pdf());
}

/// Print-Job carries the spool byte for byte after the attributes, as `application/pdf`, under
/// the job's title, and the printer's `job-id` comes back.
#[test]
fn print_job_carries_the_spool_and_returns_the_job_id() {
    let spool = crate::spool::Spool::new().finish();
    let (address, served) = endpoint(1, |request| {
        let mut job = vec![0x02];
        attribute(&mut job, 0x21, "job-id", &17_i32.to_be_bytes());
        response(request, 0x0000, &job)
    });
    let id = Printer::at(&address)
        .expect("an ipp address")
        .submit(grant(), &pdf_in_colour(), spool.clone(), "a spooled page")
        .expect("the job is taken");
    assert_eq!(id, Some(17));
    let received = served.join().expect("the endpoint");
    let job = &received[0];
    assert_eq!(job.operation, PRINT_JOB);
    assert_eq!(job.document, spool);
    let named = |wanted: &str| {
        job.attributes
            .iter()
            .find(|(name, _)| name == wanted)
            .map(|(_, value)| value.clone())
    };
    assert_eq!(named("document-format"), Some(b"application/pdf".to_vec()));
    assert_eq!(named("job-name"), Some(b"a spooled page".to_vec()));
    assert_eq!(named("printer-uri"), Some(address.into_bytes()));
}

/// A printer whose `document-format-supported` (RFC 8011 section 5.4.22) lacks `application/pdf`
/// is not sent the spool, which is a PDF whatever its colourants: the submission is refused by
/// name, saying what the printer takes, and the printer sees no Print-Job (ADR 4095).
#[test]
fn a_printer_that_takes_no_pdf_is_refused_by_name_and_sent_nothing() {
    let (address, served) = endpoint(1, |request| {
        let mut printer = vec![0x04];
        attribute(
            &mut printer,
            0x49,
            "document-format-supported",
            b"image/urf",
        );
        attribute(&mut printer, 0x22, "color-supported", &[1]);
        response(request, 0x0000, &printer)
    });
    let printer = Printer::at(&address).expect("an ipp address");
    let accepts = printer.accepts(grant()).expect("the printer answers");
    let refused = printer.submit(
        grant(),
        &accepts,
        b"%PDF-1.7\n".to_vec(),
        "a raster printer",
    );
    assert!(
        matches!(&refused, Err(SubmissionError::NoPdf(formats)) if formats == &["image/urf"]),
        "{refused:?}"
    );
    assert!(
        refused.is_err_and(|error| error.to_string().contains("application/pdf")),
        "the refusal names the format the printer lacks"
    );
    let received = served.join().expect("the endpoint");
    assert!(
        received
            .iter()
            .all(|request| request.operation != PRINT_JOB),
        "{received:?}"
    );
}

/// A printer that answers with an error status has refused the job, and says which status.
#[test]
fn a_refusal_is_reported_with_the_printers_status() {
    let (address, served) = endpoint(1, |request| response(request, 0x040A, &[]));
    let refused = Printer::at(&address).expect("an ipp address").submit(
        grant(),
        &pdf_in_colour(),
        b"%PDF-1.7\n".to_vec(),
        "refused",
    );
    assert!(
        matches!(refused, Err(SubmissionError::Refused(_))),
        "{refused:?}"
    );
    drop(served.join());
}

/// Only an `ipp://` or `http://` address with a host is a printer, and only `Event::Printing` is
/// a grant.
#[test]
fn an_address_or_an_event_that_is_not_a_printer_or_a_grant_is_refused() {
    for address in [
        "ipps://printer/",
        "file:///tmp/out.pdf",
        "not a uri",
        "ipp:///nohost",
    ] {
        assert!(
            matches!(Printer::at(address), Err(SubmissionError::Address(_))),
            "{address}"
        );
    }
    assert!(Printer::at("ipp://localhost:631/printers/office").is_ok());
    assert_eq!(
        PrintGrant::of(&viewer_core::Event::Printing {
            document: viewer_core::DocumentId(1),
            pages: 3,
            fidelity: viewer_core::Fidelity::Degraded,
            scaling_held: false,
        })
        .map(|grant| grant.scale(Some(600.0))),
        Some(crate::printing::MIN_DPI / 72.0)
    );
}

/// Stands up a listener that answers one request with `head` and `body` as they are, whatever
/// the request was, and hands back the address it listens at.
fn raw_endpoint(head: String, body: Vec<u8>) -> (String, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let address = format!(
        "ipp://127.0.0.1:{}/printers/test",
        listener.local_addr().expect("bound").port()
    );
    let handle = std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("a connection");
        let mut reader = BufReader::new(stream);
        let mut request_line = String::new();
        reader.read_line(&mut request_line).expect("a request line");
        drop(http_body(&mut reader));
        let mut stream = reader.into_inner();
        // The client may close once it has read what it accepts, so a failed write here is the
        // client's refusal, not the test's failure.
        drop(stream.write_all(head.as_bytes()));
        drop(stream.write_all(&body));
    });
    (address, handle)
}

/// A redirect is a host the person did not name, so it is not followed, which is
/// `crate::submit`'s rule for every other transmission: a `302` to a second listener reaches it
/// with nothing, and a `302` to `https://` is an exchange that failed rather than a panic in the
/// unconfined host (2307-S07).
#[test]
fn a_printer_s_redirect_is_not_followed() {
    let elsewhere = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let elsewhere_port = elsewhere.local_addr().expect("bound").port();
    for location in [
        format!("http://127.0.0.1:{elsewhere_port}/printers/test"),
        "https://127.0.0.1:1/printers/test".to_owned(),
    ] {
        let (address, served) = raw_endpoint(
            format!(
                "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\n\
                 Connection: close\r\n\r\n"
            ),
            Vec::new(),
        );
        let answered = Printer::at(&address)
            .expect("an ipp address")
            .accepts(grant());
        assert!(
            matches!(answered, Err(SubmissionError::Exchange(_))),
            "{location}: {answered:?}"
        );
        served.join().expect("the endpoint");
    }
    elsewhere
        .set_nonblocking(true)
        .expect("a listener that can be asked without waiting");
    assert!(
        matches!(elsewhere.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock),
        "the redirect's host was connected to"
    );
}

/// A printer's answer is read to `ANSWER_LIMIT` bytes and no further: one byte more is an
/// exchange that failed, not an answer held whole (2307-S08, ADR 6277).
#[test]
fn an_answer_past_the_limit_is_refused_rather_than_read() {
    let length = usize::try_from(super::ANSWER_LIMIT).expect("a mebibyte fits") + 1;
    let (address, served) = raw_endpoint(
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/ipp\r\nContent-Length: {length}\r\n\
             Connection: close\r\n\r\n"
        ),
        vec![0; length],
    );
    let answered = Printer::at(&address)
        .expect("an ipp address")
        .accepts(grant());
    assert!(
        matches!(&answered, Err(SubmissionError::Exchange(why)) if why.contains("longer than")),
        "{answered:?}"
    );
    served.join().expect("the endpoint");
}

/// RFC 8011 section 5.1.3 limits a `name` "so that its encoded form MUST NOT exceed 255 (MAX)
/// octets", and `ipp` refuses a longer one when the operation is built — which failed the whole
/// job, reported as the printer's refusal. A job's title is cut instead, at the last character
/// that fits: `a` and a hundred three-octet `€` are 301 octets, and the eighty-fifth `€` would end
/// at octet 256, so 253 are sent. A title of exactly 255 octets is sent whole (review 2307 finding
/// S09, ADR 6334).
#[test]
fn a_title_longer_than_a_name_is_cut_at_a_character_and_sent() {
    let (address, served) = endpoint(2, |request| response(request, 0x0000, &[]));
    let printer = Printer::at(&address).expect("an ipp address");
    let long = format!("a{}", "€".repeat(100));
    let fits = "t".repeat(255);
    for title in [&long, &fits] {
        printer
            .submit(grant(), &pdf_in_colour(), b"%PDF-2.0".to_vec(), title)
            .expect("a job whose title is too long for a name is still sent");
    }
    let names: Vec<Vec<u8>> = served
        .join()
        .expect("the endpoint")
        .into_iter()
        .filter_map(|job| {
            job.attributes
                .into_iter()
                .find_map(|(name, value)| (name == "job-name").then_some(value))
        })
        .collect();
    assert_eq!(
        names,
        [
            format!("a{}", "€".repeat(84)).into_bytes(),
            fits.into_bytes()
        ]
    );
}

/// A printer's address goes into every request as `printer-uri`, a `uri`, which `ipp` holds to
/// 1023 octets and refuses past when a request is built. Cutting an address would name another
/// printer, so one past that is refused by name when the printer is named, before any request
/// exists (ADR 6334).
#[test]
fn an_address_ipp_cannot_carry_is_refused_by_name() {
    let base = "ipp://localhost:631/printers/";
    let longest = format!("{base}{}", "p".repeat(1023 - base.len()));
    assert!(Printer::at(&longest).is_ok());
    let refused =
        Printer::at(&format!("{longest}p")).expect_err("one octet past the bound ipp holds");
    assert!(
        refused.to_string().contains("printer-uri") && refused.to_string().contains("1024"),
        "{refused}"
    );
}

/// What a dialogue chose goes on the wire as RFC 8011 section 5.2's Job Template attributes —
/// `copies` as an integer, `sides` as its keyword — and a template that chose nothing, or one
/// copy, states neither, so the printer's own default stands.
#[test]
fn a_job_template_carries_copies_and_sides_only_where_chosen() {
    let (address, served) = endpoint(2, |request| response(request, 0x0000, &[]));
    let printer = Printer::at(&address).expect("an ipp address");
    let chosen = super::JobTemplate {
        copies: std::num::NonZeroU16::new(3),
        sides: Some(super::Sides::TwoSidedLongEdge),
    };
    printer
        .submit_with(
            grant(),
            &pdf_in_colour(),
            b"%PDF-1.7\n".to_vec(),
            "copies",
            chosen,
        )
        .expect("the job is taken");
    let one = super::JobTemplate {
        copies: std::num::NonZeroU16::new(1),
        sides: None,
    };
    printer
        .submit_with(
            grant(),
            &pdf_in_colour(),
            b"%PDF-1.7\n".to_vec(),
            "one",
            one,
        )
        .expect("the job is taken");
    let received = served.join().expect("the endpoint");
    let value = |request: &Received, name: &str| {
        request
            .attributes
            .iter()
            .find(|(named, _)| named == name)
            .map(|(_, value)| value.clone())
    };
    assert_eq!(
        value(&received[0], "copies"),
        Some(3_i32.to_be_bytes().to_vec())
    );
    assert_eq!(
        value(&received[0], "sides"),
        Some(b"two-sided-long-edge".to_vec())
    );
    assert_eq!(value(&received[1], "copies"), None);
    assert_eq!(value(&received[1], "sides"), None);
}
