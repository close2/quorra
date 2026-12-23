//! ISO 32000-2 §12.7.6.2's verb, checked where it lands: a listener on this machine's loopback.
//!
//! "Upon invocation of a submit-form action, an interactive PDF processor shall transmit the names
//! and values of selected interactive form fields to a specified uniform resource locator (URL)."
//! `pdf_model::submission` has its own tests for *which* names and values; what these hold is that
//! what it composed is what arrives — the method Table 240 bit 4 chose, the media type the format
//! and §12.7.5.3 chose, and the body byte for byte — and that the policy in front of the network
//! answers in the order ADR 1291 fixes.
//!
//! The server is a `std::net::TcpListener` bound to `127.0.0.1:0` and read by hand, so no
//! dependency is taken to test the one that was (ADR 1291).

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "a test's failure is its purpose, and these helpers run outside #[test] bodies \
              where `allow-panic-in-tests` does not reach"
)]

use std::fmt::Write as _;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::TcpListener;
use std::time::Duration;

use pdf_model::action::{Action, DataFormat, SubmitForm};
use pdf_model::submission::{Method, Submission, compose};
use pdf_model::view::ViewState;
use pdf_syntax::{Document, Object, ObjectId};
use viewer_core::{Command, DocumentId, Event, Viewer};
use viewer_host::submit::reach::{AddressClass, Reach};
use viewer_host::submit::{
    Importing, Reply, Submitter, TransmitError, UrlRefusal, check_url, transmit,
};
use viewer_host::{ActLevel, Restrictions, Row, Sending, Submissions, may_submit};

/// How long a loopback answer may take before the test calls it lost. A bound on a failure only:
/// the wait ends at the submitter's wake, which comes as soon as the answer is on its channel.
const ANSWERED_WITHIN: Duration = Duration::from_secs(30);

/// A form of two fields with values and one without, beside §7.5.4's table.
fn form() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R] >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /Rect [10 100 190 130] /F 4 /FT /Tx /T (name) \
         /V (Ada) >>",
        "<< /Type /Annot /Subtype /Widget /Rect [10 50 190 80] /F 4 /FT /Tx /T (city) \
         /V (London) >>",
    ];
    let size = objects.len().saturating_add(1);
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1_usize..).zip(objects) {
        offsets.push(out.len());
        let _ = write!(out, "{number} 0 obj\n{object}\nendobj\n");
    }
    let xref = out.len();
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R /ID [<0102> <0304>] >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Table 239's action with these flags, sending to `url`.
fn action(url: &str, flags: u32) -> SubmitForm {
    let source = format!(
        "%PDF-2.0\n1 0 obj\n<< /Type /Catalog >>\nendobj\n\
         2 0 obj\n<< /S /SubmitForm /F << /FS /URL /F ({url}) >> /Flags {flags} >>\nendobj\n\
         trailer\n<< /Root 1 0 R /Size 3 >>\n"
    );
    let holder = Document::open(pdf_syntax::FileBytes::from(source.into_bytes()))
        .expect("the action parses");
    match pdf_model::action::read(&holder, &Object::Reference(ObjectId::new(2, 0)))
        .into_iter()
        .next()
    {
        Some(Action::SubmitForm(submit)) => submit,
        other => panic!("Table 239's action is read whole: {other:?}"),
    }
}

/// What `compose` makes of the form under that action.
fn composed(url: &str, flags: u32) -> Submission {
    let document = Document::open(pdf_syntax::FileBytes::from(form())).expect("the form parses");
    let view = ViewState::of(&document);
    compose(&document, &view, &action(url, flags), None).expect("the composition succeeds")
}

/// One request as a server reads it: the request line, the headers, the body.
#[derive(Debug)]
struct Arrived {
    /// `POST` or `GET`.
    method: String,
    /// The request target — the path and the query.
    target: String,
    /// `Content-Type`, where one was sent.
    media_type: Option<String>,
    /// The entity body, `Content-Length` bytes of it.
    body: Vec<u8>,
}

/// A listener that answers one request with `answer` and hands back what it was sent.
fn serve_once(
    content_type: &'static str,
    answer: Vec<u8>,
) -> (String, std::thread::JoinHandle<Arrived>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("the loopback takes a listener");
    let port = listener.local_addr().expect("a bound port").port();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("one connection arrives");
        let mut reader = BufReader::new(stream.try_clone().expect("the stream clones"));
        let mut line = String::new();
        reader.read_line(&mut line).expect("a request line");
        let mut words = line.split_whitespace();
        let method = words.next().unwrap_or_default().to_owned();
        let target = words.next().unwrap_or_default().to_owned();
        let (mut length, mut media_type) = (0_usize, None);
        loop {
            let mut header = String::new();
            reader.read_line(&mut header).expect("a header line");
            let header = header.trim_end();
            if header.is_empty() {
                break;
            }
            if let Some((name, value)) = header.split_once(':') {
                match name.to_ascii_lowercase().as_str() {
                    "content-length" => length = value.trim().parse().unwrap_or(0),
                    "content-type" => media_type = Some(value.trim().to_owned()),
                    _ => {}
                }
            }
        }
        let mut body = vec![0; length];
        reader
            .read_exact(&mut body)
            .expect("the body the length names");
        let mut stream = stream;
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n\
             Connection: close\r\n\r\n",
            answer.len()
        )
        .expect("the answer's head is written");
        stream
            .write_all(&answer)
            .expect("the answer's body is written");
        Arrived {
            method,
            target,
            media_type,
            body,
        }
    });
    (format!("http://127.0.0.1:{port}/cgi"), server)
}

/// Every format §12.7.6.2 names, and the one method bit 4 can change, arrives as it was composed.
///
/// Table 240: bit 3 set is "HTML Form format", clear is FDF; bit 4 set is "an HTTP GET request";
/// bit 6 is XFDF; bit 9 is "the document … as PDF, using the MIME media type application/pdf".
/// And §12.7.8.1: "FDF shall use the MIME media type application/vnd.fdf".
#[test]
fn each_format_reaches_the_server_as_it_was_composed() {
    let cases: [(u32, &str, Option<&str>); 5] = [
        (0, "POST", Some("application/vnd.fdf")),
        (1 << 2, "POST", Some("application/x-www-form-urlencoded")),
        ((1 << 2) | (1 << 3), "GET", None),
        (1 << 5, "POST", Some("application/xfdf")),
        (1 << 8, "POST", Some("application/pdf")),
    ];
    for (flags, method, media_type) in cases {
        let (url, server) = serve_once("text/plain", b"received".to_vec());
        let submission = composed(&url, flags);
        let answer = transmit(&submission, &loopback()).expect("the loopback answers");
        let arrived = server.join().expect("the server thread returns");

        assert_eq!(arrived.method, method, "flags {flags}");
        assert_eq!(arrived.media_type.as_deref(), media_type, "flags {flags}");
        assert_eq!(
            arrived.body, submission.body,
            "flags {flags}: the body, byte for byte"
        );
        assert_eq!(answer.status, 200);
        assert_eq!(answer.media_type.as_deref(), Some("text/plain"));
        assert_eq!(answer.body, b"received");
        match submission.method {
            // A GET carries its data in the query and nothing in the body.
            Method::Get => {
                let query = submission.url.split_once('?').map(|(_, query)| query);
                assert_eq!(
                    arrived.target,
                    format!("/cgi?{}", query.expect("a GET's data is its query")),
                    "flags {flags}"
                );
                assert_eq!(arrived.body, [] as [u8; 0]);
            }
            Method::Post => assert_eq!(arrived.target, "/cgi", "flags {flags}"),
        }
    }
    // The three bodies with a shape of their own, checked for it rather than for this tree's
    // spelling of it: §12.7.8.1's header, HTML 4.01 section 17.13.4's pairs, and a whole PDF.
    let fdf = composed("http://127.0.0.1:1/cgi", 0);
    assert!(fdf.body.starts_with(b"%FDF-"));
    let html = composed("http://127.0.0.1:1/cgi", 1 << 2);
    let pairs = String::from_utf8_lossy(&html.body);
    let mut pairs: Vec<&str> = pairs.split('&').collect();
    pairs.sort_unstable();
    assert_eq!(pairs, ["city=London", "name=Ada"]);
    let pdf = composed("http://127.0.0.1:1/cgi", 1 << 8);
    assert!(pdf.body.starts_with(b"%PDF-"));
}

/// A `file` or `mailto` URL is refused at every level alike — which is what "before the level is
/// read" means from outside — and the client refuses it again on its own.
#[test]
fn a_scheme_outside_http_is_refused_before_the_level_is_read() {
    for url in [
        "file:///etc/passwd",
        "mailto:forms@example.invalid",
        "FILE:///tmp/x",
    ] {
        let submission = composed(url, 1 << 2);
        let answers: Vec<Sending> = Submissions::ALL
            .into_iter()
            .map(|level| may_submit(&submission, level))
            .collect();
        let Sending::Refuse(first) = &answers[0] else {
            panic!("{url}: refused at `refuse`: {answers:?}");
        };
        assert!(
            first.contains("is not one of the schemes"),
            "{url}: {first}"
        );
        for answer in &answers {
            assert_eq!(answer, &answers[0], "{url}: the level decided nothing");
        }
        assert!(matches!(
            transmit(&submission, &Reach::Public),
            Err(TransmitError::Scheme(_))
        ));
    }
    // And the four levels answer four ways once the scheme is one a form is sent to.
    let submission = composed("https://example.invalid/cgi", 1 << 2);
    assert!(matches!(
        may_submit(&submission, Submissions::Refuse),
        Sending::Refuse(_)
    ));
    assert!(matches!(
        may_submit(&submission, Submissions::Ask),
        Sending::Ask(_)
    ));
    assert!(matches!(
        may_submit(&submission, Submissions::Warn),
        Sending::Warn(_)
    ));
    assert_eq!(may_submit(&submission, Submissions::Send), Sending::Send);
}

/// The owner's default (`doc/questions/Q98`): *ask*, in the type, in a window's menu state, and
/// in what the policy answers for a window nobody has configured.
#[test]
fn the_default_level_is_ask() {
    assert_eq!(Submissions::default(), Submissions::Ask);
    let restrictions = Restrictions::new(viewer_core::RestrictionPolicy::default());
    assert_eq!(restrictions.submissions(), Submissions::Ask);
    let submission = composed("http://127.0.0.1:1/cgi", 0);
    let Sending::Ask(question) = may_submit(&submission, restrictions.submissions()) else {
        panic!("a window at its defaults asks");
    };
    assert!(question.reasons.contains("http://127.0.0.1:1/cgi"));
    assert!(question.reasons.contains("application/vnd.fdf"));
}

/// The restriction menu's third group: sending a form's four levels, `ask` ticked, and a pick moves
/// the tick without sending the viewer anything.
#[test]
fn the_menu_holds_the_level_and_a_pick_moves_the_tick() {
    let mut restrictions = Restrictions::new(viewer_core::RestrictionPolicy::default());
    let ticked = |restrictions: &Restrictions| -> Vec<(&'static str, bool)> {
        restrictions
            .rows()
            .into_iter()
            .filter_map(|row| match row {
                Row::ActLevel(entry) if matches!(entry.level, ActLevel::Submissions(_)) => {
                    Some((entry.label, entry.chosen))
                }
                _ => None,
            })
            .collect()
    };
    assert_eq!(
        ticked(&restrictions),
        [
            ("refuse", false),
            ("ask", true),
            ("warn", false),
            ("send", false)
        ]
    );
    assert!(
        restrictions
            .rows()
            .iter()
            .any(|row| matches!(row, Row::Machine { .. }))
    );
    restrictions.set(ActLevel::Submissions(Submissions::Send));
    assert_eq!(restrictions.submissions(), Submissions::Send);
    assert_eq!(ticked(&restrictions)[3], ("send", true));
}

/// The whole path a window takes: sent on its own thread, collected, and an FDF answer imported
/// into the document that sent the form, with Table 246's `/Status` displayed.
///
/// Table 246: `/Status` is "[a] status string that shall be displayed indicating the result of an
/// action, typically a submit-form action".
#[test]
fn an_fdf_answer_is_imported_into_the_document_that_sent_the_form() {
    let answer = b"%FDF-1.2\n1 0 obj\n<< /FDF << /Fields [<< /T (name) /V (Grace) >>] \
                   /Status (Thank you) >> >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n"
        .to_vec();
    let (url, server) = serve_once("application/vnd.fdf", answer);
    let document = DocumentId(7);
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: document,
            bytes: form().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);

    let mut submitter = Submitter::new();
    // Waited for at the wake a window's loop is given, so the test looks once the answer is there
    // rather than on a timer of its own (ADR 1800).
    let (wake, woken) = std::sync::mpsc::channel();
    submitter
        .send(
            document,
            composed(&url, 1 << 2),
            None,
            Some(Box::new(move || {
                // A test that already failed has dropped the receiver, and nobody is owed a wake.
                let _ = wake.send(());
            })),
        )
        .expect("a thread to send on");
    assert!(
        submitter.interval().is_some(),
        "a window's timer runs while one is out"
    );
    woken
        .recv_timeout(ANSWERED_WITHIN)
        .expect("the loopback is found and the submission wakes the window");
    let returned = agreed_to_the_loopback(&mut submitter, &url);
    assert!(submitter.interval().is_none(), "and stops once it is in");
    let _ = server.join().expect("the server thread returns");

    assert_eq!(returned.document, document);
    let source = returned.url.clone();
    let Reply::Import {
        answers,
        format,
        bytes,
        note,
    } = returned.reply()
    else {
        panic!("an FDF answer is an import");
    };
    assert_eq!(answers, Importing::Submission);
    assert_eq!(format, DataFormat::Fdf);
    assert!(note.words().contains("answered 200"), "{note}");

    let notes: Vec<String> = viewer
        .handle(answers.respond(document, source, format, bytes))
        .filter_map(|event| match event {
            Event::Reported { notes, .. } => Some(notes),
            _ => None,
        })
        .flatten()
        .collect();
    assert!(
        notes
            .iter()
            .any(|note| note == "submit-form answer: status — Thank you"),
        "{notes:?}"
    );
    assert!(
        notes.iter().any(|note| note
            .starts_with("submit-form answer: 1 field(s) imported from http://127.0.0.1:")),
        "{notes:?}"
    );
}

/// A host the document chose is checked before it enters the TLS stack, and each failure is
/// refused by its own name at every level and by the client on its own (`doc/questions/A130`,
/// ADR 1327). RFC 1035 section 2.3.4 bounds a name at 253 octets written out and a label at 63.
#[test]
fn a_malformed_host_is_refused_by_name_before_the_tls_stack() {
    let long_label = "a".repeat(64);
    let long_name = format!("{}.example", ["abcdefghij"; 25].join("."));
    assert!(long_name.len() > 253);
    let cases: [(String, UrlRefusal); 9] = [
        (
            format!("https://{long_name}/cgi"),
            UrlRefusal::NameTooLong(long_name.len()),
        ),
        (
            format!("https://{long_label}.example/cgi"),
            UrlRefusal::LabelTooLong(64),
        ),
        (
            "https://exa mple.test/cgi".to_owned(),
            UrlRefusal::Character(' '),
        ),
        (
            "https://ex%61mple.test/cgi".to_owned(),
            UrlRefusal::PercentEncoded,
        ),
        (
            "https://user:secret@example.test/cgi".to_owned(),
            UrlRefusal::Userinfo,
        ),
        (
            "https://example.test:99999/cgi".to_owned(),
            UrlRefusal::Port("99999".to_owned()),
        ),
        (
            "https://example.test:+80/cgi".to_owned(),
            UrlRefusal::Port("+80".to_owned()),
        ),
        (
            "https://example..test/cgi".to_owned(),
            UrlRefusal::EmptyLabel,
        ),
        (
            "https://[::1:zz]/cgi".to_owned(),
            UrlRefusal::Ipv6("::1:zz".to_owned()),
        ),
    ];
    for (url, refusal) in cases {
        let submission = composed(&url, 1 << 2);
        let named = refusal.to_string();
        for level in Submissions::ALL {
            let Sending::Refuse(sentence) = may_submit(&submission, level) else {
                panic!("{url}: refused at {level:?}");
            };
            assert!(sentence.contains(&named), "{url} at {level:?}: {sentence}");
        }
        match transmit(&submission, &Reach::Public) {
            Err(TransmitError::Url { refusal: got, .. }) => assert_eq!(got, refusal, "{url}"),
            other => panic!("{url}: refused by the client too: {other:?}"),
        }
    }
    // A well-formed IPv6 literal and a name at the bounds pass the check; whether a server
    // answers there is the network's business, not the check's.
    let label = "a".repeat(63);
    let at_bounds = format!("{label}.{label}.{label}.{}", "b".repeat(61));
    assert_eq!(at_bounds.len(), 253);
    for url in [
        "https://[::1]:8443/cgi".to_owned(),
        format!("https://{at_bounds}./cgi"),
        "http://127.0.0.1:80/cgi?name=Ada".to_owned(),
    ] {
        assert_eq!(check_url(&url), Ok(()), "{url}");
    }
}

/// And a plain host still reaches the loopback listener through the check.
#[test]
fn a_plain_host_still_reaches_the_listener() {
    let (url, server) = serve_once("text/plain", b"received".to_vec());
    assert_eq!(check_url(&url), Ok(()));
    let submission = composed(&url, 1 << 2);
    assert_eq!(may_submit(&submission, Submissions::Send), Sending::Send);
    let answer = transmit(&submission, &loopback()).expect("the loopback answers");
    let _ = server.join().expect("the server thread returns");
    assert_eq!(answer.status, 200);
}

/// One way a transmitted submission can end, and whether its answer carried §12.7.8's form data.
fn endings() -> Vec<(
    &'static str,
    Result<viewer_host::submit::Response, TransmitError>,
    bool,
)> {
    let answered = |status: u16, media: Option<&str>, body: &[u8]| {
        Ok(viewer_host::submit::Response {
            status,
            media_type: media.map(str::to_owned),
            location: None,
            body: body.to_vec(),
        })
    };
    vec![
        (
            "FDF",
            answered(200, Some("application/vnd.fdf"), b"%FDF-1.2"),
            true,
        ),
        (
            "XFDF",
            answered(200, Some("application/xfdf"), b"<xfdf/>"),
            true,
        ),
        (
            "a PDF",
            answered(200, Some("application/pdf"), b"%PDF-1.7"),
            false,
        ),
        (
            "a page",
            answered(200, Some("text/html"), b"<p>thanks</p>"),
            false,
        ),
        ("no content", answered(204, None, b""), false),
        (
            "a refusal",
            answered(500, Some("application/vnd.fdf"), b"%FDF-1.2"),
            false,
        ),
        (
            "no answer",
            Err(TransmitError::Scheme("ftp://example.org".to_owned())),
            false,
        ),
    ]
}

/// XFA 3.3 page 447: "after any attempted submit operation", the client's first step runs the
/// form's `postSubmit` events "[w]hether or not the submit succeeded", and only where "the submit
/// succeeded and data was returned" does the second merge it. So a submission whose answer is
/// imported ends with `Command::Respond`, which fires them before the import, and every other end
/// — no answer, a refusal, an answer that is not §12.7.8's form data — ends with
/// `Command::Unanswered` naming the document that sent it (ADR 2764). An import fetched by URI
/// and a refused one end with neither, because no submission was attempted.
#[test]
fn a_submission_that_brought_no_form_data_ends_unanswered() {
    use viewer_host::submit::{Asked, Returned};
    let submission = || Asked::Submission(Box::new(composed("https://example.org/form", 1 << 2)));
    let returned = |asked: Asked, answer| Returned {
        document: DocumentId(3),
        asked,
        url: "https://example.org/form".to_owned(),
        warned: None,
        answer,
        asker_left: false,
    };
    for (said, answer, imported) in endings() {
        let follow_up = returned(submission(), answer).follow_up();
        assert_eq!(
            matches!(
                follow_up,
                Some(Command::Unanswered {
                    document: DocumentId(3)
                })
            ),
            !imported,
            "{said}: {follow_up:?}"
        );
    }
    // The window's reading of the same answers agrees: what ends unanswered is what is not
    // handed to `Command::Respond`.
    for (said, answer, imported) in endings() {
        let reply = returned(submission(), answer).reply();
        assert_eq!(matches!(reply, Reply::Import { .. }), imported, "{said}");
    }
    for (said, answer, _) in endings() {
        let follow_up = returned(
            Asked::Import {
                format: DataFormat::Fdf,
                number: viewer_core::QuestionNumber::new(1),
            },
            answer,
        )
        .follow_up();
        assert!(follow_up.is_none(), "an import's {said}: {follow_up:?}");
    }
}

/// The loopback is this machine: nothing was sent, and the window asks first, naming the address's
/// class and the URL (`doc/questions/A1755`), whatever the level was. Agreed to as a person would,
/// the request is sent again and its answer is waited for at its own wake.
fn agreed_to_the_loopback(submitter: &mut Submitter, url: &str) -> viewer_host::submit::Returned {
    let [stopped] = <[_; 1]>::try_from(submitter.collect()).expect("one stopped request");
    assert!(
        stopped.follow_up().is_none(),
        "the question has not been answered yet"
    );
    let unreached = match stopped.reply() {
        Reply::Ask(unreached) => Some(unreached),
        _ => None,
    }
    .expect("a request to the loopback is asked about");
    let question = unreached.question();
    assert!(
        question.reasons.contains("a loopback address") && question.reasons.contains(url),
        "{}",
        question.reasons
    );
    let (wake, woken) = std::sync::mpsc::channel();
    submitter
        .resend(
            *unreached,
            Some(Box::new(move || {
                // A test that already failed has dropped the receiver, and nobody is owed a wake.
                let _ = wake.send(());
            })),
        )
        .expect("a thread to send on");
    woken
        .recv_timeout(ANSWERED_WITHIN)
        .expect("the loopback answers once agreed to");
    <[_; 1]>::try_from(submitter.collect())
        .map(|[returned]| returned)
        .expect("the wake comes after the answer is on the channel, and there is one")
}

/// The listener a test opens is on the loopback, so a test that means to reach it agrees to it as
/// a person answering [`Reply::Ask`] would.
fn loopback() -> Reach {
    Reach::Agreed(vec![std::net::Ipv4Addr::LOCALHOST.into()])
}

/// Whether nothing connected to `listener`.
fn nothing_arrived(listener: &TcpListener) -> bool {
    listener
        .set_nonblocking(true)
        .expect("the listener is polled");
    matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock)
}

/// The class a refused request named, where it was refused for its address.
fn refused_as(
    answer: Result<viewer_host::submit::Response, TransmitError>,
) -> Option<AddressClass> {
    match answer {
        Err(TransmitError::Reserved { found, .. }) => {
            found.first().map(|found| found.reserved.class)
        }
        _ => None,
    }
}

/// `doc/questions/A1755`: a URL a document chose does not reach this machine unasked — a literal
/// loopback address is stopped before anything is sent, and nothing reaches the listener.
#[test]
fn a_loopback_literal_is_not_sent_unasked() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("the loopback takes a listener");
    let port = listener.local_addr().expect("a bound port").port();
    let submission = composed(&format!("http://127.0.0.1:{port}/cgi"), 1 << 2);
    assert_eq!(
        refused_as(transmit(&submission, &Reach::Public)),
        Some(AddressClass::Loopback)
    );
    assert!(nothing_arrived(&listener));
}

/// `localhost` is judged by the address it resolves to, as every name is.
#[test]
fn localhost_is_judged_by_its_address() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("the loopback takes a listener");
    let port = listener.local_addr().expect("a bound port").port();
    let url = format!("http://localhost:{port}/form.fdf");
    assert_eq!(
        refused_as(viewer_host::submit::fetch(&url, &Reach::Public)),
        Some(AddressClass::Loopback)
    );
    assert!(nothing_arrived(&listener));
}

/// An IPv6 literal in brackets is checked as its address.
#[test]
fn an_ipv6_loopback_literal_is_not_sent_unasked() {
    assert_eq!(
        refused_as(viewer_host::submit::fetch(
            "http://[::1]:9/form.fdf",
            &Reach::Public
        )),
        Some(AddressClass::Loopback)
    );
    assert_eq!(
        refused_as(viewer_host::submit::fetch(
            "http://[::ffff:127.0.0.1]:9/form.fdf",
            &Reach::Public
        )),
        Some(AddressClass::Loopback)
    );
}

/// A private-range literal is stopped before a connection is tried, and the refusal says which
/// block it is in.
#[test]
fn a_private_literal_is_refused_by_its_class() {
    let answer = viewer_host::submit::fetch("http://10.255.255.1/form.fdf", &Reach::Public);
    let said = answer
        .as_ref()
        .map_err(ToString::to_string)
        .err()
        .unwrap_or_default();
    assert!(said.contains("a private address (10.0.0.0/8"), "{said}");
    assert_eq!(refused_as(answer), Some(AddressClass::Private));
}

/// A name a resolver maps to a private address is stopped on the address, through the seam a
/// window's resolver is replaced at; no network is consulted.
#[test]
fn a_name_resolving_to_a_private_address_is_not_sent() {
    let resolver: std::sync::Arc<viewer_host::submit::reach::Lookup> =
        std::sync::Arc::new(|_: &str, port| {
            Ok(vec![std::net::SocketAddr::from(([192, 168, 4, 4], port))])
        });
    let submission = composed("https://intranet.example.test/cgi", 1 << 2);
    assert_eq!(
        refused_as(viewer_host::submit::transmit_through(
            &submission,
            &Reach::Public,
            &resolver
        )),
        Some(AddressClass::Private)
    );
    let answer = viewer_host::submit::fetch_through(
        "http://intranet.example.test/a.fdf",
        &Reach::Public,
        &resolver,
    );
    assert_eq!(refused_as(answer), Some(AddressClass::Private));
}

/// A redirect is not followed, so one pointing at a reserved address reaches nothing: the answer
/// is said with where it pointed, and only the agreed listener was contacted.
#[test]
fn a_redirect_to_a_reserved_address_is_not_followed() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("the loopback takes a listener");
    let port = listener.local_addr().expect("a bound port").port();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("one connection arrives");
        let mut line = String::new();
        BufReader::new(stream.try_clone().expect("the stream clones"))
            .read_line(&mut line)
            .expect("a request line");
        stream
            .write_all(
                b"HTTP/1.1 302 Found\r\nLocation: http://10.0.0.1/form.fdf\r\n\
                  Content-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .expect("the answer is written");
    });
    let url = format!("http://127.0.0.1:{port}/form.fdf");
    let answer = viewer_host::submit::fetch(&url, &loopback()).expect("the loopback answers");
    server.join().expect("the server thread returns");
    assert_eq!(answer.status, 302);
    assert_eq!(answer.location.as_deref(), Some("http://10.0.0.1/form.fdf"));
}

/// A person who declines the question ends a submission as a cancelled one, and is told which
/// address it was not sent to.
#[test]
fn a_declined_reserved_address_ends_the_submission_unanswered() {
    let resolver: std::sync::Arc<viewer_host::submit::reach::Lookup> =
        std::sync::Arc::new(|_: &str, port| {
            Ok(vec![std::net::SocketAddr::from((
                [169, 254, 169, 254],
                port,
            ))])
        });
    let submission = composed("http://metadata.example.test/cgi", 1 << 2);
    let answer = viewer_host::submit::transmit_through(&submission, &Reach::Public, &resolver);
    let returned = viewer_host::submit::Returned {
        document: DocumentId(5),
        asked: viewer_host::submit::Asked::Submission(Box::new(submission)),
        url: "http://metadata.example.test/cgi".to_owned(),
        warned: None,
        answer,
        asker_left: false,
    };
    let Reply::Ask(unreached) = returned.reply() else {
        panic!("a link-local address is asked about");
    };
    assert!(
        unreached
            .question()
            .reasons
            .contains("a link-local address (169.254.0.0/16")
    );
    assert!(matches!(
        unreached.ended(),
        Some(Command::Unanswered {
            document: DocumentId(5)
        })
    ));
    assert!(
        unreached
            .declined("you answered no")
            .to_string()
            .contains("169.254.169.254")
    );
}
