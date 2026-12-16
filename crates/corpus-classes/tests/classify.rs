//! What `classify` answers for a file it cannot read and for a document encrypted to recipients.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture that cannot be written fails loudly, and a fixture's object count \
              is a handful"
)]

use std::path::{Path, PathBuf};

use corpus_classes::{Class, classify};

/// A classic PDF of `objects` (numbered from one) and a trailer holding `trailer`, its
/// cross-reference table at the offsets ISO 32000-2 §7.5.4 has it state.
fn assemble(objects: &[&str], trailer: &str) -> Vec<u8> {
    let mut file = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(file.len());
        file.extend_from_slice(format!("{} 0 obj\n{object}\nendobj\n", index + 1).as_bytes());
    }
    let start = file.len();
    file.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets {
        file.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    file.extend_from_slice(
        format!(
            "trailer\n<< /Size {} {trailer} >>\nstartxref\n{start}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    file
}

/// `bytes` written under this test binary's private directory as `name`.
fn written(name: &str, bytes: &[u8]) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, bytes).expect("the target directory takes a file");
    path
}

/// A file that is not there is opened by no sweep, so it is `Unopenable` rather than a document
/// with no class, which a sampled root would drop without a word.
#[test]
fn a_file_that_cannot_be_read_is_unopenable() {
    let absent = Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-such-document.pdf");
    assert_eq!(classify(&absent, ""), [Class::Unopenable]);
}

/// ISO 32000-2 §7.6.5.1: a public-key handler's reader scans the recipient list for a certificate
/// of its own, and finding none is the handler's "password required", which a person is asked
/// about. So with no certificate the document is `Locked`, the class a password handler's
/// document gets, and not `EncryptionUnread`, which says nothing would open it — although the
/// sentence `pdf_syntax` words that refusal with contains "encrypted".
///
/// The control is a security handler this reader does not implement, which is
/// `EncryptionUnread`: the two differ by the refusal's variant alone.
#[test]
fn a_document_encrypted_to_recipients_is_locked_and_an_unknown_handler_is_unread() {
    let pages = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ];
    let recipients = format!("<{}>", "30".repeat(48));
    let public_key = format!(
        "<< /Filter /Adobe.PubSec /SubFilter /adbe.pkcs7.s5 /V 5 /Length 256 \
         /StmF /DefaultCryptFilter /StrF /DefaultCryptFilter \
         /CF << /DefaultCryptFilter << /CFM /AESV3 /Recipients [{recipients}] >> >> >>"
    );
    let mut objects = pages.to_vec();
    objects.push(&public_key);
    let path = written(
        "encrypted-to-recipients.pdf",
        &assemble(&objects, "/Root 1 0 R /Encrypt 4 0 R"),
    );
    assert_eq!(classify(&path, ""), [Class::Locked]);

    let mut objects = pages.to_vec();
    objects.push("<< /Filter /NoSuchHandler /V 2 /Length 128 >>");
    let path = written(
        "encrypted-by-an-unknown-handler.pdf",
        &assemble(&objects, "/Root 1 0 R /Encrypt 4 0 R /ID [<00> <00>]"),
    );
    assert_eq!(classify(&path, ""), [Class::EncryptionUnread]);
}
