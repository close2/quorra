//! An embedded file under a crypt filter that states `/AuthEvent /EFOpen` asks for its password
//! when a person reaches it, and is handed over once the password is supplied.
//!
//! ISO 32000-2 §7.6.6 Table 25's `/AuthEvent`:
//!
//! > The event that shall be used to trigger the authorization that is required to access file
//! > encryption keys used by this filter. If authorization fails, the event shall fail.
//!
//! and §7.6.6's own sentence naming the second value:
//!
//! > AuthEvent can also be EFOpen , which indicates the presence of an embedded file that is
//! > encrypted with a crypt filter that may be different from the crypt filters used by default
//! > to encrypt strings and streams in the document
//!
//! The document opens under the default password because nothing it shows is encrypted; the
//! attachment's access is the event that wants the key, and §7.6.4.1 says what the reader does
//! when the default password does not authenticate: "If this authentication attempt fails, the
//! interactive PDF processor should prompt for a password." Review 2334's P06; ADR 9022.
//!
//! **The fixture is built here**, because the corpus's one `EFOpen` file authenticates against no
//! password anybody has. `pdf_syntax::serialize_encrypted` writes a revision 6 handler over a file
//! with one embedded file, and the test lifts out of that file what §7.6.4.4's algorithms and
//! §7.6.3.3's Algorithm 1.A produced — the `/O`, `/U`, `/OE`, `/UE` and `/Perms` strings and the
//! embedded file stream's ciphertext — and writes them into a file whose `/StmF` and `/StrF` are
//! `Identity` and whose `/EFF` names an `AESV3` filter stating `/AuthEvent /EFOpen`. Algorithm 1.A
//! uses the file encryption key as it is, with no object number mixed in, so the ciphertext
//! decrypts wherever it is placed.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "test code: the object numbers and offsets below are the small integers this file wrote"
)]
#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that does not build is a test that cannot run, said loudly"
)]

use std::fmt::Write as _;

use pdf_syntax::serialize::{Access, Assembly, Form, Options};
use pdf_syntax::{Document, Limits, Object, ObjectId};
use viewer_core::{Answer, Command, DocumentId, Event, Extraction, PointerAction, Query, Viewer};

/// The document under test.
const DOCUMENT: DocumentId = DocumentId(1);

/// The attachment's user password.
const PASSWORD: &str = "efpw";

/// The attachment's owner password.
const OWNER: &str = "owner";

/// What the attachment holds.
const PAYLOAD: &[u8] = b"the attachment's own bytes";

/// The catalog both files share, naming the one embedded file.
const CATALOG: &str = "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(secret.txt) 5 0 R] >> >> >>";

/// The page tree both files share.
const PAGES: &str = "<< /Type /Pages /Kids [3 0 R] /Count 1 >>";

/// The page's empty content stream.
const EMPTY_CONTENT: &str = "<< /Length 0 >>\nstream\n\nendstream";

/// The file specification both files share.
const FILESPEC: &str = "<< /Type /Filespec /F (secret.txt) /UF (secret.txt) /EF << /F 6 0 R >> >>";

/// Objects written as a classic file with a cross-reference table, and the trailer's extra entries.
fn file_of(objects: &[Vec<u8>], trailer: &str) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref_at = out.len();
    let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for offset in &offsets {
        let _ = writeln!(table, "{offset:010} 00000 n ");
    }
    let _ = write!(
        table,
        "trailer\n<< /Size {} /Root 1 0 R {trailer} >>\nstartxref\n{xref_at}\n%%EOF\n",
        objects.len() + 1
    );
    out.extend_from_slice(table.as_bytes());
    out
}

/// A string as a hexadecimal string object.
fn hex(bytes: &[u8]) -> String {
    let mut out = String::from("<");
    for byte in bytes {
        let _ = write!(out, "{byte:02X}");
    }
    out.push('>');
    out
}

/// What `serialize_encrypted` wrote for one embedded file: the encryption dictionary's strings
/// and `/P`, and the embedded file stream's ciphertext.
struct Encrypted {
    /// The encryption dictionary's entries this fixture copies, written out.
    entries: String,
    /// The embedded file stream's data, as it stands in the file.
    ciphertext: Vec<u8>,
}

/// A one-page file with one embedded file, encrypted whole by the standard handler at revision 6.
fn encrypted_whole() -> Encrypted {
    let payload = String::from_utf8(PAYLOAD.to_vec()).expect("the payload is text");
    let clear = file_of(
        &[
            CATALOG.as_bytes().to_vec(),
            PAGES.as_bytes().to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R >>".to_vec(),
            EMPTY_CONTENT.as_bytes().to_vec(),
            FILESPEC.as_bytes().to_vec(),
            format!(
                "<< /Type /EmbeddedFile /Length {} >>\nstream\n{payload}\nendstream",
                PAYLOAD.len()
            )
            .into_bytes(),
        ],
        "",
    );
    let source = Document::open_with_limits(clear, Limits::DEFAULT).expect("the clear file opens");
    let mut assembly = Assembly::new(vec![&source]);
    for number in 1..=6 {
        assembly
            .copy(0, ObjectId::new(number, 0))
            .expect("the object copies");
    }
    assembly.set_root(ObjectId::new(1, 0));
    let mut out = Vec::new();
    pdf_syntax::serialize_encrypted(
        &assembly,
        pdf_syntax::Version { major: 2, minor: 0 },
        Options::new(Form::Table),
        &pdf_syntax::Protection {
            user_password: PASSWORD,
            owner_password: OWNER,
            access: Access::ALL,
            encrypt_metadata: true,
        },
        &mut pdf_syntax::SystemEntropy,
        &mut out,
    )
    .expect("the fixture encrypts");

    // The encryption dictionary's strings are exempt from decryption (§7.6.2), so the reading
    // under the password gives them back as they were written.
    let written = Document::open_with_password(out.clone(), Limits::DEFAULT, PASSWORD)
        .expect("the encrypted file opens with its user password");
    let encrypt = written.get_key(written.trailer(), "Encrypt");
    let encrypt = encrypt.as_dict().expect("an encryption dictionary");
    let mut entries = String::new();
    for key in ["O", "U", "OE", "UE", "Perms"] {
        let value = written.get_key(encrypt, key);
        let bytes = value.as_string().expect("a string entry");
        let _ = write!(entries, " /{key} {}", hex(bytes));
    }
    let flags = written
        .get_key(encrypt, "P")
        .as_integer()
        .expect("a /P entry");
    let _ = write!(entries, " /P {flags}");

    // The embedded file stream's dictionary is not encrypted, so its `/Type` finds it in the
    // bytes; its data is the ciphertext.
    let marker = b"/Type /EmbeddedFile";
    let at = out
        .windows(marker.len())
        .position(|window| window == marker)
        .expect("the embedded file stream is in the file");
    let start = out[..at]
        .windows(4)
        .rposition(|window| window == b" obj")
        .expect("the object's header");
    let keyword = at
        + out[at..]
            .windows(6)
            .position(|window| window == b"stream")
            .expect("the stream keyword");
    let dict = String::from_utf8_lossy(&out[start..keyword]);
    let length_at = dict.find("/Length ").expect("the stream states its length") + 8;
    let length: usize = dict[length_at..]
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .and_then(|digits| digits.parse().ok())
        .expect("a direct length");
    let mut data = keyword + "stream".len();
    if out[data] == b'\r' {
        data += 1;
    }
    if out[data] == b'\n' {
        data += 1;
    }
    Encrypted {
        entries,
        ciphertext: out[data..data + length].to_vec(),
    }
}

/// One page whose embedded file alone is encrypted, under a filter stating `/AuthEvent /EFOpen`,
/// and a file attachment annotation over the page's left half carrying the same file.
fn ef_open_document() -> Vec<u8> {
    let Encrypted {
        entries,
        ciphertext,
    } = encrypted_whole();
    let mut stream = format!(
        "<< /Type /EmbeddedFile /Length {} >>\nstream\n",
        ciphertext.len()
    )
    .into_bytes();
    stream.extend_from_slice(&ciphertext);
    stream.extend_from_slice(b"\nendstream");
    let objects = [
        CATALOG.as_bytes().to_vec(),
        PAGES.as_bytes().to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R /Annots [7 0 R] >>"
            .to_vec(),
        EMPTY_CONTENT.as_bytes().to_vec(),
        FILESPEC.as_bytes().to_vec(),
        stream,
        b"<< /Type /Annot /Subtype /FileAttachment /Rect [0 0 100 100] /FS 5 0 R >>".to_vec(),
        format!(
            "<< /Filter /Standard /V 5 /R 6 /Length 256 \
             /CF << /StdCF << /CFM /AESV3 /AuthEvent /EFOpen /Length 32 >> >> \
             /StmF /Identity /StrF /Identity /EFF /StdCF{entries} /EncryptMetadata true >>"
        )
        .into_bytes(),
    ];
    file_of(
        &objects,
        "/Encrypt 8 0 R /ID [<00112233445566778899AABBCCDDEEFF> <00112233445566778899AABBCCDDEEFF>]",
    )
}

/// A viewer with the fixture open, and the fixture's bytes, which every retry sends again: each
/// build of the fixture draws fresh salts and initialisation vectors, so a second build is another
/// file.
fn opened() -> (Viewer, Vec<u8>) {
    let bytes = ef_open_document();
    let mut viewer = Viewer::new(400, 300, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.clone().into(),
            password: None,
            fragment: None,
        })
        .collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Opened { .. })),
        "the body needs no key, so the document opens under the default password: {events:?}"
    );
    (viewer, bytes)
}

/// The files that crossed, with how they were asked for.
fn extracted(events: &[Event]) -> Vec<(String, Extraction, Vec<u8>)> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Extracted {
                name, asked, bytes, ..
            } => Some((name.clone(), *asked, bytes.clone())),
            _ => None,
        })
        .collect()
}

fn asks_for_the_password(events: &[Event]) -> bool {
    events
        .iter()
        .any(|event| matches!(event, Event::PasswordRequired { document } if *document == DOCUMENT))
}

fn retry(viewer: &mut Viewer, bytes: &[u8], password: &str) -> Vec<Event> {
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.to_vec().into(),
            password: Some(password.to_owned().into()),
            fragment: None,
        })
        .collect()
}

/// A person's save of the attachment is the event that wants the key: the password is asked for
/// there, a wrong one is asked again, and the right one hands the file over without reopening the
/// document in front of the person.
#[test]
fn a_save_of_an_ef_open_attachment_asks_for_its_password_and_hands_it_over() {
    let (mut viewer, bytes) = opened();
    let asked: Vec<Event> = viewer
        .handle(Command::Extract {
            name: "secret.txt".to_owned(),
        })
        .collect();
    assert!(
        asks_for_the_password(&asked),
        "the attachment's access triggers the authorization: {asked:?}"
    );
    assert!(
        extracted(&asked).is_empty(),
        "nothing before the key: {asked:?}"
    );
    assert!(
        !asked
            .iter()
            .any(|event| matches!(event, Event::Reported { .. })),
        "a stream waiting for a key is not reported as one that did not decode: {asked:?}"
    );

    let wrong = retry(&mut viewer, &bytes, "not it");
    assert!(
        asks_for_the_password(&wrong),
        "§7.6.4.1's prompt again after a wrong password: {wrong:?}"
    );
    assert!(extracted(&wrong).is_empty(), "{wrong:?}");

    let right = retry(&mut viewer, &bytes, PASSWORD);
    assert_eq!(
        extracted(&right),
        [("secret.txt".to_owned(), Extraction::Asked, PAYLOAD.to_vec())],
        "{right:?}"
    );
    assert!(
        !right
            .iter()
            .any(|event| matches!(event, Event::Opened { .. })),
        "the document stays open; it is not opened again in front of the person: {right:?}"
    );

    // Authorized once: the next save asks nothing.
    let again: Vec<Event> = viewer
        .handle(Command::Extract {
            name: "secret.txt".to_owned(),
        })
        .collect();
    assert_eq!(
        extracted(&again),
        [("secret.txt".to_owned(), Extraction::Asked, PAYLOAD.to_vec())],
        "{again:?}"
    );
}

/// §7.6.4.1: "Correctly supplying either password (owner or user password) should enable the user
/// to gain access to the document."
#[test]
fn the_owner_password_authorizes_the_attachment_too() {
    let (mut viewer, bytes) = opened();
    let asked: Vec<Event> = viewer
        .handle(Command::Extract {
            name: "secret.txt".to_owned(),
        })
        .collect();
    assert!(asks_for_the_password(&asked), "{asked:?}");
    let right = retry(&mut viewer, &bytes, OWNER);
    assert_eq!(
        extracted(&right),
        [("secret.txt".to_owned(), Extraction::Asked, PAYLOAD.to_vec())],
        "{right:?}"
    );
}

/// A click on a file attachment annotation carrying the file is §12.5.6.15's extraction, and the
/// same access: asked for, then offered as the click's.
#[test]
fn a_click_on_an_annotation_carrying_it_asks_then_offers_it() {
    let (mut viewer, bytes) = opened();
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the one-page document has page geometry");
    };
    let at = (
        geometry.origin.0 + 50.0 * geometry.scale,
        geometry.origin.1 + 50.0 * geometry.scale,
    );
    viewer
        .handle(Command::Pointer {
            at,
            action: PointerAction::Pressed,
        })
        .for_each(drop);
    let clicked: Vec<Event> = viewer
        .handle(Command::Pointer {
            at,
            action: PointerAction::Released,
        })
        .collect();
    assert!(asks_for_the_password(&clicked), "{clicked:?}");
    assert!(extracted(&clicked).is_empty(), "{clicked:?}");
    let right = retry(&mut viewer, &bytes, PASSWORD);
    assert_eq!(
        extracted(&right),
        [(
            "secret.txt".to_owned(),
            Extraction::Activated,
            PAYLOAD.to_vec()
        )],
        "{right:?}"
    );
}

/// A host that opens the file again under the same name without a password is reopening it, not
/// answering: the held file goes with the document it replaced.
#[test]
fn a_reopen_without_a_password_is_a_reopen() {
    let (mut viewer, bytes) = opened();
    viewer
        .handle(Command::Extract {
            name: "secret.txt".to_owned(),
        })
        .for_each(drop);
    let reopened: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.clone().into(),
            password: None,
            fragment: None,
        })
        .collect();
    assert!(
        reopened
            .iter()
            .any(|event| matches!(event, Event::Opened { .. })),
        "{reopened:?}"
    );
    let after = retry(&mut viewer, &bytes, PASSWORD);
    assert!(
        extracted(&after).is_empty(),
        "nothing was held across the reopen: {after:?}"
    );
}

/// The keyless reading refuses the stream, and the reading under the password decodes it: the
/// fixture is the case the tests above are about, not a file that decodes either way.
#[test]
fn the_fixture_withholds_the_key_until_the_password_is_given() {
    let bytes = ef_open_document();
    let keyless = Document::open(bytes.clone()).expect("opens under the default password");
    assert_eq!(
        keyless.key_withheld(),
        Some(pdf_syntax::Credential::Password)
    );
    let keyed = Document::open_with_password(bytes, Limits::DEFAULT, PASSWORD)
        .expect("opens with the password");
    assert_eq!(keyed.key_withheld(), None);
    let file = pdf_model::attachment::named(&keyed, b"secret.txt").expect("the file is named");
    assert_eq!(
        keyed.decoded_stream_data(&file.stream).as_deref(),
        Some(PAYLOAD)
    );
    let refused = pdf_model::attachment::named(&keyless, b"secret.txt").expect("named keyless");
    assert!(matches!(
        keyless.get(ObjectId::new(6, 0)),
        Object::Stream(_)
    ));
    assert_eq!(
        keyless.decoded_stream_data_reported(&refused.stream).err(),
        Some(pdf_syntax::StreamRefusal::DecryptionFailed)
    );
}

/// Bytes that are not the file open under this name authorize nothing, whatever they decrypt to:
/// the key they yield is another file's.
#[test]
fn another_file_under_the_same_name_authorizes_nothing() {
    let (mut viewer, _) = opened();
    viewer
        .handle(Command::Extract {
            name: "secret.txt".to_owned(),
        })
        .for_each(drop);
    let other = ef_open_document();
    let answered = retry(&mut viewer, &other, PASSWORD);
    assert!(extracted(&answered).is_empty(), "{answered:?}");
    assert!(
        answered
            .iter()
            .any(|event| matches!(event, Event::Reported { .. })),
        "the refusal is said: {answered:?}"
    );
}
