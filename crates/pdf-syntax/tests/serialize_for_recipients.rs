//! ISO 32000-2 §7.6.5 on the way out: a whole file written for the holders of certain certificates.
//!
//! # What a round trip is worth here
//!
//! What reads these files is the code that opens the `PDFBox` corpus's documents
//! (`public_key_witnesses.rs`), which stood before any was written here, so a file it opens by a
//! person's own key is a witness and not a mirror. What the clause says of the bytes, the names and
//! the numbers in the encryption dictionary, is asserted directly beside it. What other programs made
//! of such a file is evidence and stands in ADR 11543.
//!
//! The people are `crates/pdf-pki/tests/people`'s, who do not exist.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use pdf_pki::enveloped::sealing::{SealError, Unservable};
use pdf_syntax::serialize::{
    Access, Assembly, Entropy, Form, Granted, Options, RecipientList, Recipients, RecipientsError,
    serialize_for_recipients,
};
use pdf_syntax::write::{CopyEncryption, fresh_copy};
use pdf_syntax::{
    Dictionary, Document, Limits, Object, ObjectId, RecipientKey, SyntaxError, Version,
};

/// A source of octets that counts, so that a written file is a function of its plan.
struct Counter(u8);

impl Entropy for Counter {
    fn fill(&mut self, out: &mut [u8]) -> bool {
        for byte in out.iter_mut() {
            *byte = self.0;
            self.0 = self.0.wrapping_add(1);
        }
        true
    }
}

/// A source that has none.
struct Refuses;

impl Entropy for Refuses {
    fn fill(&mut self, _: &mut [u8]) -> bool {
        false
    }
}

/// One file of `crates/pdf-pki/tests/people`.
fn person(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../pdf-pki/tests/people")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// What `name` opens a document by.
fn key_of(name: &str) -> RecipientKey {
    RecipientKey::new(
        person(&format!("{name}.cer")),
        &person(&format!("{name}.key.der")),
    )
    .expect("the person's own key and certificate")
}

/// Words that must not be readable in what is written.
const SECRET: &[u8] = b"a secret note";
/// And a piece of the metadata, which is where it says so.
const METADATA: &[u8] = b"<x:xmpmeta/>";

/// A file of six objects: a page, its content, a note and the metadata.
fn source() -> Document {
    let bodies = [
        "<< /Type /Catalog /Pages 2 0 R /Metadata 5 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R /Annots [6 0 R] >>",
        "<< /Length 26 >>\nstream\n0 0 1 rg 10 10 50 50 re f\nendstream",
        "<< /Type /Metadata /Subtype /XML /Length 12 >>\nstream\n<x:xmpmeta/>\nendstream",
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /Contents (a secret note) >>",
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut table = String::new();
    for (number, body) in (1..).zip(bodies) {
        let _ = writeln!(table, "{:010} 00000 n ", out.len());
        let _ = write!(out, "{number} 0 obj\n{body}\nendobj\n");
    }
    let at = out.len();
    let _ = write!(
        out,
        "xref\n0 7\n0000000000 65535 f \n{table}trailer\n<< /Size 7 /Root 1 0 R \
         /ID [<0102> <0304>] >>\nstartxref\n{at}\n%%EOF\n"
    );
    Document::open(out.into_bytes()).expect("the fixture opens")
}

/// Lists of people by name, sealed.
fn sealed(
    lists: &[(Granted, &[&str])],
    encrypt_metadata: bool,
) -> Result<Recipients, RecipientsError> {
    let read: Vec<Vec<Vec<u8>>> = lists
        .iter()
        .map(|(_, names)| {
            names
                .iter()
                .map(|name| person(&format!("{name}.cer")))
                .collect()
        })
        .collect();
    let borrowed: Vec<Vec<&[u8]>> = read
        .iter()
        .map(|list| list.iter().map(Vec::as_slice).collect())
        .collect();
    let lists: Vec<_> = lists
        .iter()
        .zip(&borrowed)
        .map(|((granted, _), certificates)| RecipientList {
            granted: *granted,
            certificates,
        })
        .collect();
    Recipients::seal(&lists, encrypt_metadata, &mut Counter(1))
}

/// The fixture written for `recipients`.
fn written(recipients: &Recipients, form: Form) -> Vec<u8> {
    let source = source();
    let mut assembly = Assembly::new(vec![&source]);
    for number in 1..=6 {
        assembly
            .copy(0, ObjectId::new(number, 0))
            .expect("the assembly takes the object");
    }
    assembly.set_root(ObjectId::new(1, 0));
    let mut out = Vec::new();
    serialize_for_recipients(
        &assembly,
        Version { major: 1, minor: 7 },
        Options::new(form),
        recipients,
        &mut Counter(100),
        &mut out,
    )
    .expect("the file is written");
    out
}

/// Nothing held back but the changing of the pages.
const NO_CHANGE: Granted = Granted::Only(Access {
    modify: false,
    ..Access::ALL
});

/// `bytes` holds `wanted`.
fn holds(bytes: &[u8], wanted: &[u8]) -> bool {
    bytes.windows(wanted.len()).any(|window| window == wanted)
}

/// That `document` says what the fixture says.
fn says_what_the_source_says(document: &Document) {
    let content = document.get(ObjectId::new(4, 0));
    let content = content.as_stream().expect("object 4 is the content");
    assert_eq!(
        *document.decoded_stream_data(content).expect("it decodes"),
        *b"0 0 1 rg 10 10 50 50 re f\n",
    );
    let note = document.get(ObjectId::new(6, 0));
    assert_eq!(
        note.as_dict()
            .and_then(|note| note.get("Contents")?.as_string()),
        Some(SECRET),
    );
}

/// §7.6.5.1: the reader "shall attempt to find a match with a certificate that belongs to the user",
/// and each of these has one, whatever the kind of key; nobody else has, and nor has whoever has no
/// key at all. Each is allowed what their own list says: Table 23 has "the permissions field in the
/// matching list" apply.
#[test]
fn each_person_opens_the_file_and_nobody_else_does() {
    let recipients = sealed(
        &[
            (Granted::Everything, &["anna", "dora"]),
            (NO_CHANGE, &["ben", "carla"]),
        ],
        true,
    )
    .expect("everybody can be served");
    for form in [Form::Table, Form::Stream] {
        let file = written(&recipients, form);
        assert!(!holds(&file, SECRET), "the note is not in the clear");
        for (name, everything) in [
            ("anna", true),
            ("dora", true),
            ("ben", false),
            ("carla", false),
        ] {
            let opened =
                Document::open_with_recipient(file.clone(), Limits::DEFAULT, &key_of(name))
                    .unwrap_or_else(|error| panic!("{name} opens it: {error}"));
            says_what_the_source_says(&opened);
            let allowed = opened.permissions().expect("it is encrypted");
            assert_eq!(allowed.owner, everything, "{name}: Table 24's bit 2");
            assert_eq!(allowed.modify, everything, "{name}: bit 4");
            assert!(allowed.print && allowed.copy && allowed.annotate, "{name}");
        }
        assert!(matches!(
            Document::open_with_recipient(file.clone(), Limits::DEFAULT, &key_of("emil")),
            Err(SyntaxError::RecipientRequired)
        ));
        assert!(matches!(
            Document::open(file.clone()),
            Err(SyntaxError::RecipientRequired)
        ));
        says_what_the_source_says(
            &Document::open_with_recipient(file, Limits::DEFAULT, &recipients.as_made())
                .expect("whoever has just written it reads it again"),
        );
    }
}

/// What §7.6.5.2's Table 23, Table 20, Table 25 and Table 27 have the encryption dictionary say.
#[test]
fn the_dictionary_says_what_the_tables_ask_for() {
    let recipients = sealed(
        &[
            (NO_CHANGE, &["ben"]),
            (Granted::Everything, &["anna"]),
            // The same as the first list: "only one CMS object per unique set of access
            // permissions", and once in it.
            (NO_CHANGE, &["carla", "ben"]),
        ],
        true,
    )
    .expect("everybody can be served");
    let file = written(&recipients, Form::Table);
    assert!(file.starts_with(b"%PDF-2.0"), "AESV3 is PDF 2.0's");
    let opened = Document::open_with_recipient(file, Limits::DEFAULT, &key_of("carla"))
        .expect("carla opens it");
    let encrypt = opened.trailer().get("Encrypt").cloned().expect("/Encrypt");
    let encrypt = opened.resolve(&encrypt);
    let encrypt = encrypt.as_dict().expect("a dictionary");
    let name = |dictionary: &Dictionary, key: &str| {
        dictionary
            .get(key)
            .and_then(Object::as_name)
            .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
    };
    for (key, value) in [
        ("Filter", "Adobe.PubSec"),
        ("SubFilter", "adbe.pkcs7.s5"),
        ("StmF", "DefaultCryptFilter"),
        ("StrF", "DefaultCryptFilter"),
        ("EFF", "DefaultCryptFilter"),
    ] {
        assert_eq!(name(encrypt, key).as_deref(), Some(value), "/{key}");
    }
    assert_eq!(encrypt.get("V").and_then(Object::as_integer), Some(5));
    // Table 23: "If this Recipients entry is present in the crypt filter dictionary, it shall not be
    // present in the encryption dictionary"; and /R, /O, /U and /P are the other handler's.
    for absent in ["Recipients", "R", "O", "U", "P", "Length"] {
        assert!(encrypt.get(absent).is_none(), "/{absent}");
    }
    let filters = encrypt.get("CF").and_then(Object::as_dict).expect("/CF");
    let filter = filters
        .get("DefaultCryptFilter")
        .and_then(Object::as_dict)
        .expect("the one filter");
    assert_eq!(name(filter, "CFM").as_deref(), Some("AESV3"));
    assert_eq!(filter.get("Length").and_then(Object::as_integer), Some(256));
    let lists = filter
        .get("Recipients")
        .and_then(Object::as_array)
        .expect("Table 27's array of byte strings");
    assert_eq!(lists.len(), 2, "one for each set of permissions");
    assert!(lists.iter().all(|list| list.as_string().is_some()));
}

/// Table 27's `/EncryptMetadata`, and §7.6.5.3's step (c), which has the key turn on it.
#[test]
fn the_metadata_stays_readable_where_it_is_asked_to() {
    for encrypted in [true, false] {
        let recipients = sealed(&[(Granted::Everything, &["anna"])], encrypted).expect("sealed");
        let file = written(&recipients, Form::Table);
        assert_eq!(holds(&file, METADATA), !encrypted);
        assert!(!holds(&file, SECRET));
        let opened = Document::open_with_recipient(file, Limits::DEFAULT, &key_of("anna"))
            .expect("anna opens it");
        says_what_the_source_says(&opened);
        let metadata = opened.get(ObjectId::new(5, 0));
        let metadata = metadata.as_stream().expect("the metadata");
        assert_eq!(
            *opened.decoded_stream_data(metadata).expect("it decodes"),
            *METADATA
        );
    }
}

/// Table 24's word: bits 13 to 32 are 1 by Issue #475, bit 10 is always 1, and bit 1 has no meaning.
#[test]
fn the_word_of_permissions_is_table_24s() {
    let nothing = Access {
        print: false,
        modify: false,
        copy: false,
        annotate: false,
        fill_forms: false,
        assemble: false,
        print_faithfully: false,
    };
    assert_eq!(Granted::Only(nothing).word(), 0xFFFF_F2C0);
    assert_eq!(Granted::Only(Access::ALL).word(), 0xFFFF_FFFC);
    assert_eq!(Granted::Everything.word(), 0xFFFF_FFFE);
}

/// Whoever cannot be served is named by their place, and nothing is made.
#[test]
fn a_person_who_could_not_open_it_is_refused_before_anything_is_written() {
    let refused = |lists: &[(Granted, &[&str])]| {
        sealed(lists, true).expect_err("somebody here cannot be served")
    };
    assert_eq!(refused(&[]), RecipientsError::Nobody);
    assert_eq!(
        refused(&[(Granted::Everything, &["anna"]), (NO_CHANGE, &[])]),
        RecipientsError::Nobody
    );
    assert!(matches!(
        refused(&[
            (Granted::Everything, &["anna"]),
            (NO_CHANGE, &["ben", "signs"])
        ]),
        RecipientsError::Unservable {
            list: 1,
            at: 1,
            why: Unservable::Usage(_)
        }
    ));
    assert_eq!(
        refused(&[
            (Granted::Everything, &["anna"]),
            (NO_CHANGE, &["ben", "anna"])
        ]),
        RecipientsError::Twice { list: 1, at: 1 }
    );
    assert!(matches!(
        Recipients::seal(
            &[RecipientList {
                granted: Granted::Everything,
                certificates: &[b"not a certificate"],
            }],
            true,
            &mut Counter(0),
        ),
        Err(RecipientsError::Unreadable { list: 0, at: 0, .. })
    ));
    let anna = person("anna.cer");
    assert!(matches!(
        Recipients::seal(
            &[RecipientList {
                granted: Granted::Everything,
                certificates: &[&anna]
            }],
            true,
            &mut Refuses,
        ),
        Err(RecipientsError::Envelope(SealError::Random))
    ));
}

/// [`CopyEncryption::Recipients`]: a copy of a document that is open, and a copy of that copy for
/// somebody else, in which nothing of the first one's handler is left.
#[test]
fn a_copy_is_for_the_people_it_is_made_for_and_no_longer_for_the_last_ones() {
    let copy = |document: &Document, recipients: &Recipients| {
        fresh_copy(
            document,
            &BTreeMap::new(),
            &[],
            &[],
            &Dictionary::new(),
            CopyEncryption::Recipients(recipients),
            &mut Counter(50),
        )
        .expect("the copy is written")
        .bytes
    };
    let for_anna = sealed(&[(Granted::Everything, &["anna"])], true).expect("sealed");
    let for_ben = sealed(&[(Granted::Everything, &["ben"])], true).expect("sealed");
    let first = copy(&source(), &for_anna);
    let first = Document::open_with_recipient(first, Limits::DEFAULT, &key_of("anna"))
        .expect("anna opens it");
    let second = copy(&first, &for_ben);
    assert!(matches!(
        Document::open_with_recipient(second.clone(), Limits::DEFAULT, &key_of("anna")),
        Err(SyntaxError::RecipientRequired)
    ));
    let second = Document::open_with_recipient(second, Limits::DEFAULT, &key_of("ben"))
        .expect("ben opens it");
    assert_eq!(
        second.permissions().map(|allowed| allowed.owner),
        Some(true)
    );
}
