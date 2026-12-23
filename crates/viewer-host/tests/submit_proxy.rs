//! `doc/questions/A1845`: a request a document chose goes through a proxy only where the reader
//! configured one with `--proxy`, never through one this machine's environment names, and the
//! question put before it is sent names the proxy as the address reached (ADR 4501).
//!
//! The proxy and the server are `std::net::TcpListener`s on this machine's loopback, read by hand,
//! as `tests/submit.rs`'s server is (ADR 1291).

#![expect(
    clippy::expect_used,
    reason = "a test's failure is its purpose, and these helpers run outside #[test] bodies \
              where `allow-panic-in-tests` does not reach"
)]

use std::io::{BufReader, Write as _};
use std::net::TcpListener;
use std::time::Duration;

use viewer_core::DocumentId;
use viewer_host::submit::reach::{Reach, proxy};
use viewer_host::submit::{Reply, Returned, Submitter};

/// How long a test waits for a thread's answer before calling it lost.
const ANSWERED_WITHIN: Duration = Duration::from_secs(30);

/// The variable [`an_environment_proxy_is_not_used`] starts this binary again with: the URL its
/// child fetches.
const CHILD_TARGET: &str = "QUORRA_TEST_ENVIRONMENT_PROXY_TARGET";

/// Every name `ureq` reads a proxy from (`ureq::Proxy::try_from_env`).
const PROXY_VARIABLES: [&str; 6] = [
    "ALL_PROXY",
    "all_proxy",
    "HTTPS_PROXY",
    "https_proxy",
    "HTTP_PROXY",
    "http_proxy",
];

/// Reads one request's head from `reader`, up to its blank line, and answers its first line.
fn head(reader: &mut impl std::io::BufRead) -> String {
    let mut first = String::new();
    reader.read_line(&mut first).expect("a request line");
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).expect("a header line");
        if header.trim_end().is_empty() {
            break;
        }
    }
    first.trim_end().to_owned()
}

/// The body every server here answers with: the header line §12.7.8.2.2 gives an FDF file.
const BODY: &[u8] = b"%FDF-1.2\n";

/// The answer every server here gives: [`BODY`] under §12.7.8.1's media type.
fn answer(stream: &mut std::net::TcpStream) {
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: application/vnd.fdf\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n",
        BODY.len()
    )
    .expect("the answer's head is written");
    stream
        .write_all(BODY)
        .expect("the answer's body is written");
}

/// A server that answers one request, and hands back its request line.
fn serve_once(listener: TcpListener) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("one connection arrives");
        let mut reader = BufReader::new(stream.try_clone().expect("the stream clones"));
        let line = head(&mut reader);
        let mut stream = stream;
        answer(&mut stream);
        line
    })
}

/// An HTTP `CONNECT` proxy that carries one request (RFC 9110 section 9.3.6): it answers the
/// `CONNECT` itself, then answers the request sent through the tunnel as the server would, and
/// hands back both request lines.
fn proxy_once(listener: TcpListener) -> std::thread::JoinHandle<(String, String)> {
    std::thread::spawn(move || {
        let (stream, _) = listener
            .accept()
            .expect("one connection arrives at the proxy");
        let mut reader = BufReader::new(stream.try_clone().expect("the stream clones"));
        let connect = head(&mut reader);
        let mut stream = stream;
        write!(stream, "HTTP/1.1 200 Connection established\r\n\r\n")
            .expect("the tunnel is opened");
        let request = head(&mut reader);
        answer(&mut stream);
        (connect, request)
    })
}

/// Whether nothing connected to `listener`.
fn nothing_arrived(listener: &TcpListener) -> bool {
    listener
        .set_nonblocking(true)
        .expect("the listener is polled");
    matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock)
}

/// What a request calls once its answer is on the channel (`Submitter::send`'s `wake`).
type Wake = Option<Box<dyn Fn() + Send>>;

/// A wake for one request, and the receiver its test waits on.
fn wake() -> (Wake, std::sync::mpsc::Receiver<()>) {
    let (sender, woken) = std::sync::mpsc::channel();
    (
        Some(Box::new(move || {
            // A test that already failed has dropped the receiver, and nobody is owed a wake.
            let _ = sender.send(());
        })),
        woken,
    )
}

/// The one answer `submitter` holds once `woken` has fired.
fn the_answer(submitter: &mut Submitter, woken: &std::sync::mpsc::Receiver<()>) -> Returned {
    woken
        .recv_timeout(ANSWERED_WITHIN)
        .expect("the thread answers");
    <[_; 1]>::try_from(submitter.collect())
        .map(|[returned]| returned)
        .expect("the wake comes after the answer is on the channel, and there is one")
}

/// The child half of [`an_environment_proxy_is_not_used`], which does nothing unless that test
/// started it: with every proxy variable naming a listener, a request with no `--proxy` fetches
/// from the server it was agreed to.
#[test]
fn environment_child() {
    let Ok(url) = std::env::var(CHILD_TARGET) else {
        return;
    };
    let answered = viewer_host::submit::fetch(
        &url,
        &Reach::Agreed(vec![std::net::Ipv4Addr::LOCALHOST.into()]),
    )
    .expect("the server answers");
    assert_eq!(answered.status, 200);
}

/// `HTTP_PROXY`, `HTTPS_PROXY` and `ALL_PROXY` are not this program's settings, and a request a
/// document chose does not go through the proxy they name: the request arrives at the server,
/// and nothing at the proxy. The variables are read once, as the process starts, so the test
/// starts this binary again with them set, and runs [`environment_child`] there.
#[test]
fn an_environment_proxy_is_not_used() {
    let proxy = TcpListener::bind("127.0.0.1:0").expect("the loopback takes a listener");
    let proxy_port = proxy.local_addr().expect("a bound port").port();
    let server = TcpListener::bind("127.0.0.1:0").expect("the loopback takes a listener");
    let server_port = server.local_addr().expect("a bound port").port();
    let answering = serve_once(server);
    let mut child =
        std::process::Command::new(std::env::current_exe().expect("this test binary names itself"));
    child
        .args(["--exact", "environment_child", "--nocapture"])
        .env(
            CHILD_TARGET,
            format!("http://127.0.0.1:{server_port}/form.fdf"),
        )
        .env_remove("NO_PROXY")
        .env_remove("no_proxy");
    for variable in PROXY_VARIABLES {
        child.env(variable, format!("http://127.0.0.1:{proxy_port}"));
    }
    let status = child.status().expect("the child runs");
    assert!(status.success(), "the child's fetch failed: {status}");
    assert_eq!(
        answering.join().expect("the server answered"),
        "GET /form.fdf HTTP/1.1"
    );
    assert!(nothing_arrived(&proxy), "the environment's proxy was used");
}

/// The import `document` asked for.
fn wanted(document: DocumentId) -> viewer_core::Wanted {
    viewer_core::Wanted {
        document,
        purpose: viewer_core::Purpose::ImportData,
        number: viewer_core::QuestionNumber::new(1),
    }
}

/// With no `--proxy`, a host that resolves to this machine is asked about by its address, as
/// `doc/questions/A1755` built it, and no question names a proxy.
#[test]
fn with_none_configured_the_checked_path_names_no_proxy() {
    let mut submitter = Submitter::new();
    let (wake, woken) = wake();
    submitter
        .fetch(
            wanted(DocumentId(1)),
            "http://127.0.0.1:9/form.fdf".to_owned(),
            None,
            wake,
        )
        .expect("a thread to fetch on");
    let Reply::Ask(unreached) = the_answer(&mut submitter, &woken).reply() else {
        panic!("a loopback address is asked about");
    };
    assert!(unreached.proxy().is_none());
    assert_eq!(unreached.found().len(), 1);
}

/// A configured proxy is named in the question as the address reached, nothing is sent before the
/// person agrees, and once agreed the request goes through the proxy by the host's *name* — the
/// proxy resolves it, so a name this machine cannot resolve still arrives as written.
#[test]
fn a_configured_proxy_is_named_in_the_question_and_carries_the_request() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("the loopback takes a listener");
    let port = listener.local_addr().expect("a bound port").port();
    let configured = proxy(&format!("http://127.0.0.1:{port}")).expect("an http proxy");
    assert_eq!(configured.reached(), format!("127.0.0.1:{port}"));
    let mut submitter = Submitter::through(Some(configured));
    let url = "http://forms.invalid/form.fdf";
    let (asked, woken) = wake();
    submitter
        .fetch(wanted(DocumentId(2)), url.to_owned(), None, asked)
        .expect("a thread to fetch on");
    let stopped = the_answer(&mut submitter, &woken);
    assert!(
        stopped.follow_up().is_none(),
        "the question is not answered yet"
    );
    let Reply::Ask(unreached) = stopped.reply() else {
        panic!("a request through the proxy is asked about");
    };
    let question = unreached.question();
    assert!(
        question
            .reasons
            .contains(&format!("the proxy at 127.0.0.1:{port}"))
            && question.reasons.contains(url),
        "{}",
        question.reasons
    );
    assert_eq!(unreached.found(), []);
    assert!(nothing_arrived(&listener), "sent before it was agreed to");
    listener
        .set_nonblocking(false)
        .expect("the listener blocks again");
    let carried = proxy_once(listener);
    let (agreed, woken) = wake();
    submitter
        .resend(*unreached, agreed)
        .expect("a thread to send on");
    let returned = the_answer(&mut submitter, &woken);
    assert!(
        matches!(returned.reply(), Reply::Import { bytes, .. } if bytes == BODY),
        "the proxy's answer is the import"
    );
    let (connect, request) = carried.join().expect("the proxy carried it");
    assert_eq!(connect, "CONNECT forms.invalid:80 HTTP/1.1");
    assert_eq!(request, "GET /form.fdf HTTP/1.1");
}

/// A revocation location a certificate names never goes through the proxy: it stays on the checked
/// path, refused at a reserved address and never asked about.
#[test]
fn a_revocation_fetch_does_not_go_through_the_proxy() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("the loopback takes a listener");
    let port = listener.local_addr().expect("a bound port").port();
    let mut submitter = Submitter::through(Some(
        proxy(&format!("http://127.0.0.1:{port}")).expect("an http proxy"),
    ));
    let (wake, woken) = wake();
    submitter
        .fetch_revocation(
            DocumentId(3),
            "http://127.0.0.1:9/ca.crl".to_owned(),
            None,
            wake,
        )
        .expect("a thread to fetch on");
    assert!(matches!(
        the_answer(&mut submitter, &woken).reply(),
        Reply::Say(_)
    ));
    assert!(nothing_arrived(&listener), "the proxy was used");
}

/// Only an `http://` or `https://` proxy with a host is taken, and the refusal names the word.
#[test]
fn a_proxy_word_names_an_http_proxy() {
    for refused in ["socks4://127.0.0.1:1080", "127.0.0.1:3128", "http://"] {
        let said = proxy(refused).expect_err(refused).to_string();
        assert!(said.starts_with("--proxy "), "{said}");
    }
    assert_eq!(
        proxy("https://proxy.example").map(|taken| taken.reached().to_owned()),
        Ok("proxy.example:443".to_owned())
    );
}
