//! An `ipps://` printer, against a TLS endpoint the test stands up on the loopback address.
//!
//! The endpoint speaks TLS through `rustls`'s server half under a test-only authority
//! (`tests/fixtures/ipps`, whose README says how it was made), and the IPP inside it is read by
//! the parent module's RFC 8010 decoder. No real printer is reached.

use std::io::{BufReader, Write as _};
use std::net::TcpListener;
use std::sync::Arc;

use super::{PRINT_JOB, Received, attribute, decoded, grant, http_body, pdf_in_colour, response};
use crate::print_submission::{Printer, SubmissionError};

/// A fixture of the test-only authority, by file name.
fn fixture(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/ipps")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The test-only root, as the client is told to trust it.
fn root() -> Vec<ureq::tls::Certificate<'static>> {
    vec![ureq::tls::Certificate::from_der(&fixture("test-only-root.der")).to_owned()]
}

/// The endpoint's TLS: the leaf the root signed for `127.0.0.1`, under `ring`.
fn server_config() -> Arc<rustls::ServerConfig> {
    let leaf = rustls::pki_types::CertificateDer::from(fixture("test-only-leaf.der"));
    let key = rustls::pki_types::PrivateKeyDer::Pkcs8(rustls::pki_types::PrivatePkcs8KeyDer::from(
        fixture("test-only-leaf-key.der"),
    ));
    let config = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .expect("the provider's protocol versions")
    .with_no_client_auth()
    .with_single_cert(vec![leaf], key)
    .expect("the test-only leaf and its key");
    Arc::new(config)
}

/// Stands up a TLS endpoint that answers one request with what `answer` makes of its body, and
/// hands back its `ipps` address and, once joined, the request it read — `None` where no request
/// arrived because the handshake did not complete.
fn tls_endpoint(
    answer: impl Fn(&[u8]) -> Vec<u8> + Send + 'static,
) -> (String, std::thread::JoinHandle<Option<Received>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let address = format!(
        "ipps://127.0.0.1:{}/printers/test",
        listener.local_addr().expect("bound").port()
    );
    let config = server_config();
    let handle = std::thread::spawn(move || {
        let (socket, _) = listener.accept().expect("a connection");
        let connection = rustls::ServerConnection::new(config).expect("a server connection");
        let mut tls = rustls::StreamOwned::new(connection, socket);
        // The handshake runs on the first read; a client that refuses the certificate ends it
        // there, and nothing of IPP crosses.
        while tls.conn.is_handshaking() {
            if tls.conn.complete_io(&mut tls.sock).is_err() {
                return None;
            }
        }
        let mut reader = BufReader::new(tls);
        let body = http_body(&mut reader);
        let reply = answer(&body);
        let mut tls = reader.into_inner();
        write!(
            tls,
            "HTTP/1.1 200 OK\r\nContent-Type: application/ipp\r\nContent-Length: {}\r\n\
             Connection: close\r\n\r\n",
            reply.len()
        )
        .expect("the head");
        tls.write_all(&reply).expect("the body");
        tls.conn.send_close_notify();
        tls.flush().expect("the close");
        Some(decoded(&body))
    });
    (address, handle)
}

/// RFC 7472's `ipps` is IPP over TLS: the job reaches the printer inside a TLS connection whose
/// certificate chains to the root the client trusts, and the printer's `job-id` comes back. The
/// `printer-uri` the request states is the `ipps` address, as RFC 7472 section 4 writes it.
#[test]
fn an_ipps_printer_takes_the_job_over_tls() {
    let spool = crate::spool::Spool::new().finish();
    let (address, served) = tls_endpoint(|request| {
        let mut job = vec![0x02];
        attribute(&mut job, 0x21, "job-id", &23_i32.to_be_bytes());
        response(request, 0x0000, &job)
    });
    let taken = Printer::trusting(&address, root())
        .expect("an ipps address")
        .submit(grant(), &pdf_in_colour(), spool.clone(), "over tls")
        .expect("the job is taken");
    assert_eq!(taken.id, Some(23));
    let job = served
        .join()
        .expect("the endpoint")
        .expect("a request inside the TLS connection");
    assert_eq!(job.operation, PRINT_JOB);
    assert_eq!(job.document, spool);
    let uri = job
        .attributes
        .iter()
        .find(|(name, _)| name == "printer-uri")
        .map(|(_, value)| value.clone());
    assert_eq!(uri, Some(address.into_bytes()));
}

/// A certificate that chains to no root the client trusts ends the connection in the handshake:
/// the submission fails by name and the printer reads no request. This machine's own store does
/// not hold the test-only root, so `Printer::at`'s printer is that client.
#[test]
fn an_ipps_printer_whose_certificate_is_not_trusted_is_sent_nothing() {
    let (address, served) = tls_endpoint(|request| response(request, 0x0000, &[]));
    let failed = Printer::at(&address)
        .expect("an ipps address")
        .submit(
            grant(),
            &pdf_in_colour(),
            crate::spool::Spool::new().finish(),
            "untrusted",
        )
        .expect_err("an untrusted certificate");
    assert!(matches!(failed, SubmissionError::Exchange(_)), "{failed}");
    assert!(served.join().expect("the endpoint").is_none());
}

/// An `ipps` address is checked before it enters the TLS stack, as a submit-form action's URL is
/// (`crate::submit::check_url`, ADR 1327): user information, a character no host name holds and an empty
/// label are refused by the check's name, and nothing is built of them.
#[test]
fn an_ipps_address_that_fails_the_check_is_refused_by_name() {
    for (address, refusal) in [
        (
            "ipps://person@printer.example/ipp",
            crate::submit::UrlRefusal::Userinfo,
        ),
        (
            "ipps://print_er.example/ipp",
            crate::submit::UrlRefusal::Character('_'),
        ),
        (
            "ipps://printer..example/ipp",
            crate::submit::UrlRefusal::EmptyLabel,
        ),
    ] {
        match Printer::at(address) {
            Err(SubmissionError::Unchecked {
                address: carried,
                refusal: found,
            }) => {
                assert_eq!(carried, address);
                assert_eq!(found, refusal, "{address}");
            }
            other => panic!("{address}: {other:?}"),
        }
    }
    assert!(Printer::at("ipps://printer.example/ipp/print").is_ok());
}
