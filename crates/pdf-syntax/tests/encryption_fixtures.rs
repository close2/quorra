//! ISO 32000-2 §7.6, on documents this file encrypts by the clause's own algorithms.
//!
//! # Why these exist beside the corpus witnesses
//!
//! `tests/encryption.rs` decrypts files real producers encrypted, which is a statement about the
//! clause rather than about this crate's self-consistency — and it reads them from the optional
//! `doc/pdf.js` checkout, so on a machine without it every one of those tests returns having read
//! nothing. Eighteen ledger rows of §7.6 were held by them alone (ADR 1497).
//!
//! The documents here are encrypted by this file, step by step from the clause's own algorithms,
//! and never by `pdf_syntax`: Algorithm 2's key, Algorithms 3 to 5's `/O` and `/U`, Algorithm 1's
//! per-object key, Algorithms 2.B, 8, 9 and 10's revision 6 entries are each written below under
//! their clause number. So the reader under test meets the clause written a second time, by
//! somebody reading the same steps, and a document it opens is one the clause's writer would have
//! produced. What this cannot catch is a step both writings misread the same way — which is what
//! the producers' files in `tests/encryption.rs` remain for.
//!
//! Every document is the same seven objects: a catalogue, a page tree, a page whose content stream
//! is encrypted, a font, an information dictionary whose `/Title` is an encrypted string, the
//! encryption dictionary, and — for the crypt filter fixture — a second content stream. What is
//! asserted is the plaintext: a wrong key gives bytes uniform over the whole range, and these have
//! to come out as the operators and the title that were put in.

#![expect(
    clippy::panic,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly, and the \
              arithmetic and truncations are the clause's own — byte counters XORed into a key, \
              object numbers split into their low-order bytes, a remainder modulo 3"
)]

use aes::cipher::{BlockCipherEncrypt, BlockModeEncrypt, KeyInit, KeyIvInit, StreamCipher};
use aes::{Aes128, Aes256};
use md5::Md5;
use pdf_syntax::{Document, Limits, Object, ObjectId, Packed, SyntaxError};
use sha2::Digest;

/// The 32-byte padding string of §7.6.4.3.2 step (a), verbatim from the clause.
const PADDING: [u8; 32] = [
    0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41, 0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01, 0x08,
    0x2E, 0x2E, 0x00, 0xB6, 0xD0, 0x68, 0x3E, 0x80, 0x2F, 0x0C, 0xA9, 0xFE, 0x64, 0x53, 0x69, 0x7A,
];

/// The page's operators, before encryption.
const CONTENT: &[u8] = b"BT /F1 12 Tf 72 100 Td (A page the clause encrypted) Tj ET";

/// The information dictionary's `/Title`, before encryption.
const TITLE: &[u8] = b"Encrypted by the clause's steps";

/// The second content stream of the crypt filter fixture, written in the clear.
const IN_THE_CLEAR: &[u8] = b"0 0 1 rg";

/// The first element of the file identifier, which Algorithms 2 and 5 hash.
const ID0: [u8; 16] = *b"fixture-id-first";

/// The user password every fixture is opened with.
const USER: &str = "user";

/// The owner password every fixture is opened with.
const OWNER: &str = "owner";

/// RC4 under `key`. The cipher is §7.6.3.1's and not the clause's to define; the key schedule is
/// the dependency's, and what this file writes is which key, over which bytes, how many times.
fn rc4(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut out = data.to_vec();
    let mut cipher = rc4::Rc4::new_from_slice(key).expect("RC4 takes 1 to 256 key bytes");
    cipher.apply_keystream(&mut out);
    out
}

/// MD5 over several pieces in order.
fn md5(pieces: &[&[u8]]) -> [u8; 16] {
    let mut hash = Md5::new();
    for piece in pieces {
        hash.update(piece);
    }
    hash.finalize().into()
}

/// §7.6.4.3.2 step (a): "Pad or truncate the resulting password string to exactly 32 bytes."
fn padded(password: &str) -> [u8; 32] {
    let bytes = password.as_bytes();
    let mut out = PADDING;
    let used = bytes.len().min(32);
    out[..used].copy_from_slice(&bytes[..used]);
    out[used..].copy_from_slice(&PADDING[..32 - used]);
    out
}

/// What differs between the revision-4-and-earlier fixtures.
#[derive(Clone, Copy)]
struct Older {
    /// Table 21's `/R`: 2, 3 or 4.
    revision: u8,
    /// The file encryption key's length in bytes — Algorithm 2's `n`.
    length: usize,
    /// Table 22's `/P`.
    flags: i32,
    /// Table 21's `/EncryptMetadata`, which Algorithm 2 step (f) hashes when it is false.
    encrypt_metadata: bool,
}

/// §7.6.4.4.2 Algorithm 3, steps (a) to (d): the RC4 key the owner password yields.
fn owner_key(owner: &str, older: Older) -> Vec<u8> {
    // Step (b): MD5 of the padded owner password.
    let mut digest = md5(&[&padded(owner)]);
    // Step (c): "(Security handlers of revision 3 or greater) Do the following 50 times".
    if older.revision >= 3 {
        for _ in 0..50 {
            digest = md5(&[&digest]);
        }
    }
    // Step (d): the first n bytes, n being 5 at revision 2.
    let n = if older.revision == 2 { 5 } else { older.length };
    digest[..n].to_vec()
}

/// §7.6.4.4.2 Algorithm 3: the encryption dictionary's `/O`.
fn owner_entry(owner: &str, user: &str, older: Older) -> Vec<u8> {
    let key = owner_key(owner, older);
    // Steps (e) and (f): RC4 of the padded user password.
    let mut value = rc4(&key, &padded(user));
    // Step (g): nineteen more, under the key XORed with the counter 1 to 19.
    if older.revision >= 3 {
        for counter in 1..=19u8 {
            let round: Vec<u8> = key.iter().map(|byte| byte ^ counter).collect();
            value = rc4(&round, &value);
        }
    }
    value
}

/// §7.6.4.3.2 Algorithm 2: the file encryption key a user password yields.
fn file_key(user: &str, owner_entry: &[u8], older: Older) -> Vec<u8> {
    file_key_identified(user, owner_entry, older, &ID0)
}

/// [`file_key`] under a stated first identifier: empty for a file that states no `/ID`.
fn file_key_identified(user: &str, owner_entry: &[u8], older: Older, id_first: &[u8]) -> Vec<u8> {
    let mut hash = Md5::new();
    // Steps (a) and (b).
    hash.update(padded(user));
    // Step (c): the `/O` entry.
    hash.update(owner_entry);
    // Step (d): `/P` as a 32-bit unsigned number, low-order byte first.
    hash.update(older.flags.to_le_bytes());
    // Step (e): the first element of the file identifier.
    hash.update(id_first);
    // Step (f): revision 4 or greater, metadata not encrypted.
    if older.revision >= 4 && !older.encrypt_metadata {
        hash.update([0xFF; 4]);
    }
    // Step (g).
    let mut digest: [u8; 16] = hash.finalize().into();
    let n = if older.revision == 2 { 5 } else { older.length };
    // Step (h): fifty more MD5s, each over the first n bytes of the last.
    if older.revision >= 3 {
        for _ in 0..50 {
            digest = md5(&[&digest[..n]]);
        }
    }
    // Step (i).
    digest[..n].to_vec()
}

/// §7.6.4.4.3 Algorithm 4 (revision 2) and §7.6.4.4.4 Algorithm 5 (revisions 3 and 4): `/U`.
fn user_entry(key: &[u8], older: Older) -> Vec<u8> {
    user_entry_identified(key, older, &ID0)
}

/// [`user_entry`] under a stated first identifier: empty for a file that states no `/ID`.
fn user_entry_identified(key: &[u8], older: Older, id_first: &[u8]) -> Vec<u8> {
    if older.revision == 2 {
        // Algorithm 4 step (b): the padding string under the file encryption key.
        return rc4(key, &PADDING);
    }
    // Algorithm 5 steps (b) and (c): MD5 of the padding string and the identifier.
    let digest = md5(&[&PADDING, id_first]);
    // Step (d), then step (e)'s nineteen rounds under the key XORed with 1 to 19.
    let mut value = rc4(key, &digest);
    for counter in 1..=19u8 {
        let round: Vec<u8> = key.iter().map(|byte| byte ^ counter).collect();
        value = rc4(&round, &value);
    }
    // Step (f): "Append 16 bytes of arbitrary padding".
    value.extend_from_slice(&[0xA5; 16]);
    value
}

/// §7.6.3.2 Algorithm 1 steps (a) to (d): the key one object's strings and streams take.
fn object_key(file_key: &[u8], number: u32, aes: bool) -> Vec<u8> {
    let number = number.to_le_bytes();
    let mut extended = file_key.to_vec();
    // Step (b): the low-order 3 bytes of the object number and 2 of the generation, low first.
    extended.extend_from_slice(&number[..3]);
    extended.extend_from_slice(&[0, 0]);
    if aes {
        extended.extend_from_slice(b"sAlT");
    }
    // Steps (c) and (d): "the first (n + 5) bytes, up to a maximum of 16".
    let digest = md5(&[&extended]);
    digest[..(file_key.len() + 5).min(16)].to_vec()
}

/// AES in CBC mode over whole blocks, with no padding: the mode every algorithm here uses.
fn cbc(key: &[u8], iv: &[u8], data: &[u8]) -> Vec<u8> {
    assert!(
        data.len().is_multiple_of(16),
        "CBC without padding takes whole blocks"
    );
    let mut out = data.to_vec();
    let (blocks, _) = out.as_chunks_mut::<16>();
    match key.len() {
        16 => {
            let mut cipher =
                cbc::Encryptor::<Aes128>::new_from_slices(key, iv).expect("a 16-byte key");
            for block in blocks {
                cipher.encrypt_block(block.into());
            }
        }
        32 => {
            let mut cipher =
                cbc::Encryptor::<Aes256>::new_from_slices(key, iv).expect("a 32-byte key");
            for block in blocks {
                cipher.encrypt_block(block.into());
            }
        }
        other => panic!("no AES key is {other} bytes"),
    }
    out
}

/// AES in CBC mode with §7.6.3.1's padding, the initialisation vector stored first.
///
/// §7.6.3.1: "For an original message length of M, the pad shall consist of 16 - (M modulo 16)
/// bytes whose value shall also be 16 - (M modulo 16)."
fn aes_cbc(key: &[u8], iv: [u8; 16], data: &[u8]) -> Vec<u8> {
    let pad = 16 - data.len() % 16;
    let mut padded = data.to_vec();
    padded.resize(data.len() + pad, pad as u8);
    let mut out = iv.to_vec();
    out.extend_from_slice(&cbc(key, &iv, &padded));
    out
}

/// How one document's strings and streams are encrypted.
#[derive(Clone, Copy)]
enum Method {
    /// §7.6.3.2 Algorithm 1 with RC4.
    Rc4,
    /// §7.6.3.2 Algorithm 1 with AES-128 and the `sAlT` extension.
    Aes128,
    /// §7.6.3.3 Algorithm 1.A: AES-256 under the file encryption key itself.
    Aes256,
    /// The `Identity` crypt filter of Table 26: the data as it is.
    Identity,
}

/// Encrypts the data of object `number` under `method`.
fn encrypt(method: Method, file_key: &[u8], number: u32, data: &[u8]) -> Vec<u8> {
    // A fixed vector: §7.6.3.2 asks for a random one, and nothing a reader does may depend on it.
    let iv = [number as u8; 16];
    match method {
        Method::Rc4 => rc4(&object_key(file_key, number, false), data),
        Method::Aes128 => aes_cbc(&object_key(file_key, number, true), iv, data),
        Method::Aes256 => aes_cbc(file_key, iv, data),
        Method::Identity => data.to_vec(),
    }
}

/// A PDF hexadecimal string (§7.3.4.3).
fn hex_string(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::from("<");
    for byte in bytes {
        let _ = write!(out, "{byte:02X}");
    }
    out.push('>');
    out
}

/// A stream object's text around `data`, with `extra` dictionary entries.
fn stream(data: &[u8], extra: &str) -> Vec<u8> {
    let mut out = format!("<< /Length {} {extra} >>\nstream\n", data.len()).into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

/// Assembles numbered objects into a file with a §7.5.4 cross-reference table whose offsets are
/// those of the bytes as laid down, so the reader takes a well-formed file's path.
fn assemble(objects: &[Vec<u8>], trailer_entries: &str) -> Vec<u8> {
    let mut out: Vec<u8> = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let table_at = out.len();
    let size = objects.len() + 1;
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} {trailer_entries} >>\nstartxref\n{table_at}\n%%EOF\n")
            .as_bytes(),
    );
    out
}

/// The seven objects every fixture has, the encryption dictionary's text given.
///
/// `streams` encrypts the content stream (object 4), `strings` the `/Title` (object 6). With a
/// `crypt_filter`, object 8 is a second content stream in the clear whose `/Filter` array opens
/// with §7.4.10's `Crypt` naming `Identity`.
fn document(
    encrypt_dictionary: &str,
    file_key: &[u8],
    streams: Method,
    strings: Method,
    crypt_filter: bool,
) -> Vec<u8> {
    let content = stream(&encrypt(streams, file_key, 4, CONTENT), "");
    document_around(encrypt_dictionary, file_key, content, strings, crypt_filter)
}

/// [`document`], with object 4 — the content stream — given whole as `content`.
fn document_around(
    encrypt_dictionary: &str,
    file_key: &[u8],
    content: Vec<u8>,
    strings: Method,
    crypt_filter: bool,
) -> Vec<u8> {
    let contents = if crypt_filter {
        "[4 0 R 8 0 R]"
    } else {
        "4 0 R"
    };
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 200] \
             /Resources << /Font << /F1 5 0 R >> >> /Contents {contents} >>"
        )
        .into_bytes(),
        content,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        format!(
            "<< /Title {} >>",
            hex_string(&encrypt(strings, file_key, 6, TITLE))
        )
        .into_bytes(),
        encrypt_dictionary.as_bytes().to_vec(),
    ];
    if crypt_filter {
        objects.push(stream(
            IN_THE_CLEAR,
            "/Filter [/Crypt] /DecodeParms [<< /Type /CryptFilterDecodeParms /Name /Identity >>]",
        ));
    }
    assemble(
        &objects,
        &format!(
            "/Root 1 0 R /Info 6 0 R /Encrypt 7 0 R /ID [{} {}]",
            hex_string(&ID0),
            hex_string(b"fixture-id-other")
        ),
    )
}

/// A revision 2, 3 or 4 document, with what its encryption dictionary states.
struct OlderDocument {
    bytes: Vec<u8>,
    owner_entry: Vec<u8>,
}

/// A document under the standard security handler at revision 4 or earlier.
///
/// `crypt_filters` is the `/CF`, `/StmF` and `/StrF` text of a `/V` 4 dictionary, or empty.
fn older_document(
    older: Older,
    version: u8,
    crypt_filters: &str,
    methods: (Method, Method),
) -> OlderDocument {
    let owner_entry = owner_entry(OWNER, USER, older);
    let key = file_key(USER, &owner_entry, older);
    let user_entry = user_entry(&key, older);
    let dictionary = format!(
        "<< /Filter /Standard /V {version} /R {} /Length {} {crypt_filters} /O {} /U {} /P {} \
         /EncryptMetadata {} >>",
        older.revision,
        older.length * 8,
        hex_string(&owner_entry),
        hex_string(&user_entry),
        older.flags,
        older.encrypt_metadata,
    );
    OlderDocument {
        bytes: document(&dictionary, &key, methods.0, methods.1, false),
        owner_entry,
    }
}

/// Page one's content streams, decoded and joined by newlines.
fn page_content(document: &Document) -> Vec<u8> {
    let catalog = document.catalog().expect("a catalogue");
    let pages = document.get_key(&catalog, "Pages");
    let kids = document.get_key(pages.as_dict().expect("a page tree"), "Kids");
    let page = document.resolve(kids.as_array().and_then(<[Object]>::first).expect("a kid"));
    let contents = document.get_key(page.as_dict().expect("a page"), "Contents");
    let streams: Vec<Object> = match &contents {
        Object::Array(items) => items.iter().map(|item| document.resolve(item)).collect(),
        other => vec![other.clone()],
    };
    let mut out = Vec::new();
    for (index, item) in streams.iter().enumerate() {
        if index > 0 {
            out.push(b'\n');
        }
        let stream = item.as_stream().expect("a content stream");
        out.extend_from_slice(&document.decoded_stream_data(stream).expect("it decodes"));
    }
    out
}

/// The information dictionary's `/Title`, as the reader decrypted it.
fn title(document: &Document) -> Vec<u8> {
    let info = document.get_key(document.trailer(), "Info");
    document
        .get_key(info.as_dict().expect("an information dictionary"), "Title")
        .as_string()
        .expect("a /Title string")
        .to_vec()
}

/// Opens `bytes` with `password`, or says why not.
fn open(bytes: &[u8], password: &str) -> Result<Document, SyntaxError> {
    Document::open_with_password(bytes.to_vec(), Limits::DEFAULT, password)
}

/// Asserts what every fixture owes: §7.6.4.1's empty default refused, the user and owner
/// passwords each authenticated as what they are, a third refused, and the plaintext back.
fn opens_as_the_clause_says(bytes: &[u8], revision: u8) {
    assert!(
        matches!(open(bytes, ""), Err(SyntaxError::PasswordRequired)),
        "the empty default password is not this document's"
    );
    assert!(
        matches!(open(bytes, "neither"), Err(SyntaxError::PasswordRequired)),
        "a password that is neither is refused"
    );
    for (password, owner) in [(USER, false), (OWNER, true)] {
        let document = open(bytes, password).unwrap_or_else(|error| {
            panic!("{password:?} does not open revision {revision}: {error}")
        });
        let permissions = document.permissions().expect("the document is encrypted");
        assert_eq!(
            permissions.owner, owner,
            "{password:?} authenticates as what it is"
        );
        assert_eq!(permissions.revision, revision);
        assert_eq!(
            page_content(&document),
            CONTENT,
            "{password:?}: the page decrypts"
        );
        assert_eq!(title(&document), TITLE, "{password:?}: the string decrypts");
    }
    a_list_opens_it_by_the_entry_that_is_its_own(bytes, revision);
}

/// Opens `bytes` with the first of `passwords` that is its own.
fn open_with_any(bytes: &[u8], passwords: &[&str]) -> Result<Document, SyntaxError> {
    let passwords: Vec<pdf_syntax::Secret> = passwords
        .iter()
        .map(|password| pdf_syntax::Secret::from((*password).to_owned()))
        .collect();
    Document::open_with_passwords(bytes.to_vec(), Limits::DEFAULT, &passwords)
}

/// Asserts what a list of passwords owes the same fixture (`doc/questions/A2797`): either password
/// opens it as what it is from any place, the last among them, and none of the others is mistaken
/// for one.
///
/// U+3042 has no code in Annex D's Table D.3, so no password holding it can be prepared at
/// revisions 2 to 4 (§7.6.4.3.2 step (a)); U+0007 is one RFC 4013's `SASLprep` prohibits, so none
/// holding it can be at 5 and 6 (§7.6.4.1). Neither is this file's, and neither ends the list.
fn a_list_opens_it_by_the_entry_that_is_its_own(bytes: &[u8], revision: u8) {
    for (own, owner) in [(USER, false), (OWNER, true)] {
        let list = ["neither", "", "\u{3042}", "\u{7}", "nor", own];
        let document = open_with_any(bytes, &list)
            .unwrap_or_else(|error| panic!("revision {revision}: the last entry opens: {error}"));
        assert_eq!(document.opened_by_entry(), Some(5));
        let permissions = document.permissions().expect("the document is encrypted");
        assert_eq!((permissions.owner, permissions.revision), (owner, revision));
        assert_eq!(page_content(&document), CONTENT, "the page decrypts");
    }
    let first = open_with_any(bytes, &[OWNER, USER]).expect("either entry opens it");
    assert_eq!(first.opened_by_entry(), Some(0), "the first that does");
    for none in [&["neither", "\u{3042}"][..], &[]] {
        assert!(matches!(
            open_with_any(bytes, none),
            Err(SyntaxError::PasswordRequired)
        ));
    }
}

const REVISION_2: Older = Older {
    revision: 2,
    length: 5,
    flags: -4,
    encrypt_metadata: true,
};

const REVISION_3: Older = Older {
    revision: 3,
    length: 16,
    flags: -3904,
    encrypt_metadata: true,
};

const REVISION_4: Older = Older {
    revision: 4,
    length: 16,
    flags: -3904,
    encrypt_metadata: true,
};

/// The `/CF` of a `/V` 4 document whose one filter is `AESV2`, with `/StmF` and `/StrF` given.
fn aesv2_filters(stream_filter: &str, string_filter: &str) -> String {
    format!(
        "/CF << /StdCF << /Type /CryptFilter /CFM /AESV2 /Length 16 /AuthEvent /DocOpen >> >> \
         /StmF /{stream_filter} /StrF /{string_filter}"
    )
}

/// Revision 2: Algorithms 2, 3 and 4 with a 40-bit key, and Algorithm 1 with RC4.
///
/// §7.6.4.4.5 Algorithm 6 step (b): "If the result of step (a) is equal to the value of the
/// encryption dictionary's U entry … the password supplied is the correct user password", and
/// §7.6.4.4.6 Algorithm 7 step (c) makes the owner password the one whose decrypted `/O` is.
#[test]
fn a_revision_2_document_opens_on_either_password_and_decrypts() {
    let built = older_document(REVISION_2, 1, "", (Method::Rc4, Method::Rc4));
    opens_as_the_clause_says(&built.bytes, 2);
}

/// Revision 3: Algorithm 2 step (h)'s fifty MD5s, Algorithm 3 steps (c) and (g), Algorithm 5's
/// nineteen RC4 rounds, and a `/U` compared "on the first 16 bytes" (Algorithm 6 step (b)).
#[test]
fn a_revision_3_document_opens_on_either_password_and_decrypts() {
    let built = older_document(REVISION_3, 2, "", (Method::Rc4, Method::Rc4));
    opens_as_the_clause_says(&built.bytes, 3);
}

/// Revision 4 through §7.6.6's `AESV2` crypt filter: Algorithm 1 with the `sAlT` extension and a
/// stored initialisation vector.
#[test]
fn a_revision_4_aes_document_opens_on_either_password_and_decrypts() {
    let built = older_document(
        REVISION_4,
        4,
        &aesv2_filters("StdCF", "StdCF"),
        (Method::Aes128, Method::Aes128),
    );
    opens_as_the_clause_says(&built.bytes, 4);
}

/// Algorithm 2 step (f): "(Security handlers of revision 4 or greater) If document metadata is
/// not being encrypted, pass 4 bytes with the value 0xFFFFFFFF to the MD5 hash function."
///
/// The key changes with that one entry, so a reader that left the four bytes out derives a key
/// under which neither the page nor the title decrypts.
#[test]
fn unencrypted_metadata_changes_the_revision_4_key() {
    let older = Older {
        encrypt_metadata: false,
        ..REVISION_4
    };
    let built = older_document(
        older,
        4,
        &aesv2_filters("StdCF", "StdCF"),
        (Method::Aes128, Method::Aes128),
    );
    opens_as_the_clause_says(&built.bytes, 4);
}

/// §7.6.2's first two exceptions: "The values for the ID entry in the trailer" and "Any strings
/// in an Encrypt dictionary".
///
/// Both are compared with the bytes this file wrote, so a reader that decrypted either would
/// hand back a different string.
#[test]
fn the_identifier_and_the_encryption_dictionary_are_read_as_written() {
    let built = older_document(REVISION_3, 2, "", (Method::Rc4, Method::Rc4));
    let document = open(&built.bytes, USER).expect("the user password opens it");
    let id = document.get_key(document.trailer(), "ID");
    let first = id
        .as_array()
        .and_then(<[Object]>::first)
        .and_then(Object::as_string)
        .expect("an /ID");
    assert_eq!(first, ID0);
    let encrypt = document.get_key(document.trailer(), "Encrypt");
    let owner = document
        .get_key(encrypt.as_dict().expect("an encryption dictionary"), "O")
        .as_string()
        .expect("/O")
        .to_vec();
    assert_eq!(owner, built.owner_entry);
}

/// Table 20's `/StmF` naming `Identity` while `/StrF` names the document's filter.
///
/// §7.6.6 and Table 26: `Identity` is the filter that leaves data as it is, so the content
/// stream is in the clear while the title is encrypted — and each has to come back as written.
#[test]
fn an_identity_stream_filter_leaves_streams_and_decrypts_strings() {
    let built = older_document(
        REVISION_4,
        4,
        &aesv2_filters("Identity", "StdCF"),
        (Method::Identity, Method::Aes128),
    );
    let document = open(&built.bytes, USER).expect("the user password opens it");
    assert_eq!(page_content(&document), CONTENT);
    assert_eq!(title(&document), TITLE);
    assert!(
        built
            .bytes
            .windows(CONTENT.len())
            .any(|window| window == CONTENT),
        "the content stream is in the file unchanged"
    );
}

/// §7.4.10's `Crypt` filter: a stream whose `/Filter` array names it with `/Name /Identity` is
/// not decrypted by the document's default.
///
/// Table 20's `/StmF`: "All streams in the document, except for cross-reference streams … or
/// streams that have a Crypt entry in their Filter array …, shall be decrypted by the security
/// handler, using this crypt filter." Object 4 is AES-encrypted under `/StmF`; object 8 is in
/// the clear behind its own `Crypt` entry, and both have to come back as written.
#[test]
fn a_crypt_filter_naming_identity_overrides_the_default_stream_filter() {
    let older = REVISION_4;
    let owner_entry = owner_entry(OWNER, USER, older);
    let key = file_key(USER, &owner_entry, older);
    let dictionary = format!(
        "<< /Filter /Standard /V 4 /R 4 /Length 128 {} /O {} /U {} /P {} >>",
        aesv2_filters("StdCF", "StdCF"),
        hex_string(&owner_entry),
        hex_string(&user_entry(&key, older)),
        older.flags,
    );
    let bytes = document(&dictionary, &key, Method::Aes128, Method::Aes128, true);
    let document = open(&bytes, USER).expect("the user password opens it");
    let mut expected = CONTENT.to_vec();
    expected.push(b'\n');
    expected.extend_from_slice(IN_THE_CLEAR);
    assert_eq!(page_content(&document), expected);
}

/// §7.6.4.3.4 Algorithm 2.B, written from the clause's steps.
///
/// `input` is the original input — password, salt and, for the owner, the 48-byte `/U` — and
/// `user_key` is that `/U` again when step (a) is to repeat it, or empty.
fn hash_2b(password: &[u8], input: &[u8], user_key: &[u8]) -> [u8; 32] {
    // "Take the SHA-256 hash of the original input to the algorithm and name the resulting 32
    // bytes, K."
    let mut k: Vec<u8> = sha2::Sha256::digest(input).to_vec();
    let mut rounds = 0u32;
    loop {
        // Step (a): 64 repetitions of password, K and the user key.
        let mut sequence = password.to_vec();
        sequence.extend_from_slice(&k);
        sequence.extend_from_slice(user_key);
        let k1 = sequence.repeat(64);
        // Step (b): AES-128, CBC, no padding, key and vector the two halves of K's first 32.
        let e = cbc(&k[..16], &k[16..32], &k1);
        // Step (c): the first 16 bytes as a big-endian integer, modulo 3. 256 is 1 modulo 3, so
        // the remainder is that of the sum of the bytes.
        let remainder = e[..16].iter().map(|byte| u32::from(*byte)).sum::<u32>() % 3;
        // Step (d).
        k = match remainder {
            0 => sha2::Sha256::digest(&e).to_vec(),
            1 => sha2::Sha384::digest(&e).to_vec(),
            _ => sha2::Sha512::digest(&e).to_vec(),
        };
        rounds += 1;
        // Steps (e) and (f): from round number 64, stop once E's last byte is at most the round
        // number less 32.
        let last = u32::from(*e.last().expect("E is never empty"));
        if rounds >= 64 && last + 32 <= rounds {
            break;
        }
    }
    let mut out = [0; 32];
    out.copy_from_slice(&k[..32]);
    out
}

/// AES-256 in CBC mode with no padding and a vector of zero, as Algorithms 8 and 9 step (b) wrap
/// the file encryption key.
fn wrap(key: &[u8; 32], file_key: &[u8; 32]) -> Vec<u8> {
    cbc(key, &[0; 16], file_key)
}

/// The revision 6 file encryption key: §7.6.4.4.1 asks for a random one, and a fixed one serves
/// the reader no differently.
const FILE_KEY_6: [u8; 32] = *b"a 256-bit key the fixture chose.";

/// The hash a 256-bit revision runs: the password, the string §7.6.4.3.4's Algorithm 2.B is given,
/// and the 48-byte `/U` of an owner's.
type Hash256 = fn(&[u8], &[u8], &[u8]) -> [u8; 32];

/// A revision 6 document with the given user and owner passwords.
fn revision_6_document(user: &str, owner: &str, flags: i32) -> Vec<u8> {
    document_under_256_bits((6, hash_2b), user.as_bytes(), owner, flags)
}

/// Revision 5's hash, one SHA-256 of the string: the Adobe Supplement to ISO 32000-1,
/// `ExtensionLevel` 3, Algorithms 3.8 and 3.9, whose other steps are revision 6's.
fn hash_once(_: &[u8], input: &[u8], _: &[u8]) -> [u8; 32] {
    use sha2::Digest as _;
    sha2::Sha256::digest(input).into()
}

/// A document of `revision`, 5 or 6, under the hash that revision runs.
fn document_under_256_bits(
    (revision, hash): (u8, Hash256),
    user: &[u8],
    owner: &str,
    flags: i32,
) -> Vec<u8> {
    // Algorithm 8 step (a): validation salt, key salt, and `/U`.
    let (user_validation, user_key_salt) = (*b"uvsalt-8", *b"uksalt-8");
    let mut u = hash(user, &[user, &user_validation].concat(), &[]).to_vec();
    u.extend_from_slice(&user_validation);
    u.extend_from_slice(&user_key_salt);
    // Step (b): `/UE`.
    let ue = wrap(
        &hash(user, &[user, &user_key_salt].concat(), &[]),
        &FILE_KEY_6,
    );
    // Algorithm 9: the same with the owner's salts and the 48-byte `/U` after each.
    let (owner_validation, owner_key_salt) = (*b"ovsalt-8", *b"oksalt-8");
    let mut o = hash(
        owner.as_bytes(),
        &[owner.as_bytes(), &owner_validation, &u].concat(),
        &u,
    )
    .to_vec();
    o.extend_from_slice(&owner_validation);
    o.extend_from_slice(&owner_key_salt);
    let oe = wrap(
        &hash(
            owner.as_bytes(),
            &[owner.as_bytes(), &owner_key_salt, &u].concat(),
            &u,
        ),
        &FILE_KEY_6,
    );
    // Algorithm 10: `/P` extended to 64 bits with ones, low byte first; "T"; "adb"; four bytes
    // that are ignored; one AES-256 block under the file encryption key.
    let mut block = [0u8; 16];
    block[..8].copy_from_slice(&i64::from(flags).to_le_bytes());
    block[8] = b'T';
    block[9..12].copy_from_slice(b"adb");
    block[12..].copy_from_slice(b"rand");
    Aes256::new_from_slice(&FILE_KEY_6)
        .expect("a 32-byte key")
        .encrypt_block((&mut block).into());

    let dictionary = format!(
        "<< /Filter /Standard /V 5 /R {revision} /Length 256 \
         /CF << /StdCF << /Type /CryptFilter /CFM /AESV3 /Length 32 /AuthEvent /DocOpen >> >> \
         /StmF /StdCF /StrF /StdCF /O {} /U {} /OE {} /UE {} /Perms {} /P {flags} \
         /EncryptMetadata true >>",
        hex_string(&o),
        hex_string(&u),
        hex_string(&oe),
        hex_string(&ue),
        hex_string(&block),
    );
    document(
        &dictionary,
        &FILE_KEY_6,
        Method::Aes256,
        Method::Aes256,
        false,
    )
}

/// Revision 6: Algorithm 2.A through Algorithm 2.B's hash, Algorithm 11 against `/U`,
/// Algorithm 12 against `/O`, each unwrapping its own copy of the one file encryption key, and
/// §7.6.3.3's Algorithm 1.A decrypting with it.
#[test]
fn a_revision_6_document_opens_on_either_password_and_decrypts() {
    opens_as_the_clause_says(&revision_6_document(USER, OWNER, -3904), 6);
}

/// Revision 5: the same steps under one SHA-256.
#[test]
fn a_revision_5_document_opens_on_either_password_and_decrypts() {
    opens_as_the_clause_says(
        &document_under_256_bits((5, hash_once), USER.as_bytes(), OWNER, -3904),
        5,
    );
}

/// §7.6.4.1's default user password is tried before any entry of a list, so a document it opens is
/// opened by none of them and keeps the user's access, though a list holds its owner password.
#[test]
fn a_list_is_not_asked_of_a_document_the_empty_password_opens() {
    let document = open_with_any(&revision_6_document("", OWNER, -3904), &[OWNER])
        .expect("the empty password opens it");
    assert_eq!(document.opened_by_entry(), None);
    assert!(!document.permissions().expect("it is encrypted").owner);
}

/// A list is tried against no more than 4096 bytes of `/O`, `/U` and identifier, which Algorithm 2
/// hashes for every password (ADR 10238), and the refusal names that bound of this reader's rather than an
/// encryption it cannot read; one password still is, whatever they measure.
#[test]
fn a_list_is_not_tried_against_entries_of_any_length() {
    let mut owner_entry = owner_entry(OWNER, USER, REVISION_3);
    owner_entry.resize(5000, 0);
    let key = file_key(USER, &owner_entry, REVISION_3);
    let dictionary = format!(
        "<< /Filter /Standard /V 2 /R 3 /Length 128 /O {} /U {} /P {} >>",
        hex_string(&owner_entry),
        hex_string(&user_entry(&key, REVISION_3)),
        REVISION_3.flags,
    );
    let bytes = document(&dictionary, &key, Method::Rc4, Method::Rc4, false);
    open(&bytes, USER).expect("the one password opens it");
    match open_with_any(&bytes, &["neither", USER]) {
        Err(SyntaxError::LimitExceeded { limit, .. }) => {
            assert!(limit.starts_with("MOST_HASHED_BYTES"), "{limit}");
        }
        other => panic!("refused as this reader's bound, not {other:?}"),
    }
}

/// §7.6.4.3.3 step (c) tests the owner key first, so an empty owner password is the owner's.
///
/// Algorithm 12 is what decides it: the empty string's hash, salted with the owner validation
/// salt and the 48-byte `/U`, matches `/O`'s first 32 bytes — and §7.6.4.1 says such a password
/// "should allow full (owner) access".
#[test]
fn an_empty_owner_password_opens_a_revision_6_document_as_its_owner() {
    let bytes = revision_6_document(USER, "", -3904);
    let document = open(&bytes, "").expect("the empty password is the owner's");
    assert!(document.permissions().expect("encrypted").owner);
    assert_eq!(page_content(&document), CONTENT);
    let document = open(&bytes, USER).expect("and the user password is still the user's");
    assert!(!document.permissions().expect("encrypted").owner);
}

/// Passwords as strangers choose them. Past 127 bytes a password counts for nothing (§7.6.4.1), so
/// one that agrees so far opens the file; one of letters written from the right is a password as any
/// other; and one whose writer left §7.6.4.3.3 step (a) out opens with what was typed, though the
/// preparation refuses it (ADR 11371).
#[test]
fn a_strangers_password_opens_its_file() {
    let long = "a long password ".repeat(20);
    let kept = long.get(..127).expect("ASCII");
    let bytes = revision_6_document(kept, OWNER, -4);
    assert_eq!(title(&open(&bytes, &long).expect("opens")), TITLE);
    assert!(open(&bytes, long.get(..126).expect("ASCII")).is_err());

    for unusual in ["\u{5e9}\u{5dc}\u{5d5}\u{5dd} 7 \u{5d0}", "Gr\u{fc}\u{df}e"] {
        let bytes = revision_6_document(unusual, OWNER, -4);
        assert_eq!(title(&open(&bytes, unusual).expect("opens")), TITLE);
    }
    for unprepared in ["\u{fb01}sh", "sun \u{1f31e}", "\u{627}1"] {
        let bytes = revision_6_document(unprepared, OWNER, -4);
        assert_eq!(title(&open(&bytes, unprepared).expect("opens")), TITLE);
        assert!(open(&bytes, "fish").is_err());
    }
    // A byte for each letter, as an older keyboard sent them: these are no UTF-8.
    let bytes = document_under_256_bits((6, hash_2b), b"caf\xe9 noir", OWNER, -4);
    assert_eq!(
        title(&open(&bytes, "caf\u{e9} noir").expect("opens")),
        TITLE
    );
    assert!(open(&bytes, "cafe noir").is_err());
}

/// A copy given one password opens with it and with nothing else, the empty one among them, which a
/// reader tries first; and whoever opens it may do everything. A copy whose encryption was taken off
/// opens for anybody and says no word of it (ADR 11370).
#[test]
fn a_copy_under_one_password_and_a_copy_under_none() {
    let copied = |bytes: &[u8], password: &str, encryption| {
        let copy = pdf_syntax::write::standing_copy(
            &open(bytes, password).expect("opens"),
            &pdf_syntax::Dictionary::new(),
            pdf_syntax::serialize::Options::new(pdf_syntax::serialize::Form::Table),
            encryption,
            &mut Counting(0),
        );
        copy.expect("a whole copy is written").bytes
    };
    let bytes = revision_6_document(USER, OWNER, -44);
    let locked = copied(
        &bytes,
        OWNER,
        pdf_syntax::write::CopyEncryption::Revision6(pdf_syntax::Protection {
            user_password: "new",
            owner_password: "",
            access: pdf_syntax::Access::ALL,
            encrypt_metadata: true,
        }),
    );
    for wrong in ["", USER, OWNER] {
        assert!(matches!(
            open(&locked, wrong),
            Err(SyntaxError::PasswordRequired)
        ));
    }
    let reopened = open(&locked, "new").expect("the new password opens it");
    assert_eq!(title(&reopened), TITLE);
    assert!(reopened.permissions().is_none_or(|granted| granted.owner));

    let plain = copied(&locked, "new", pdf_syntax::write::CopyEncryption::Removed);
    let reopened = open(&plain, "").expect("nobody is asked");
    assert!(!reopened.is_encrypted());
    assert_eq!(page_content(&reopened), CONTENT);
    assert_eq!(title(&reopened), TITLE);
}

/// Table 20 requires CF entries named by Table 26 to be ignored before interpretation.
#[test]
fn a_cf_entry_named_identity_is_ignored_even_if_its_cfm_is_unknown() {
    let older = REVISION_4;
    let control = older_document(
        older,
        4,
        "/StmF /Identity /StrF /Identity",
        (Method::Identity, Method::Identity),
    );
    let control = open(&control.bytes, USER).expect("valid Identity-only control opens");
    assert!(!control.was_recovered(), "exact-xref control");
    assert_eq!(page_content(&control), CONTENT);

    let ignored = older_document(
        older,
        4,
        "/CF << /Identity << /CFM /Unsupported >> >> /StmF /Identity /StrF /Identity",
        (Method::Identity, Method::Identity),
    );
    let ignored = open(&ignored.bytes, USER)
        .expect("Table 20 requires a CF entry named Identity to be ignored");
    assert!(!ignored.was_recovered(), "exact-xref challenged fixture");
    assert_eq!(page_content(&ignored), CONTENT);
}

// Insertable companion test for crates/pdf-syntax/tests/encryption_fixtures.rs.
// It uses that file's clause-derived exact-xref R4 builder and literal plaintext constants.
// This covers only absent-default selection; it is not a crypto known-answer vector.

/// Table 20 defaults each omitted entry to Identity, not to the other default entry.
#[test]
fn absent_stream_and_string_defaults_are_identity() {
    let both_absent = older_document(REVISION_4, 4, "", (Method::Identity, Method::Identity));
    let explicit_identity = older_document(
        REVISION_4,
        4,
        "/StmF /Identity /StrF /Identity",
        (Method::Identity, Method::Identity),
    );
    let stream_default_fixture = older_document(
        REVISION_4,
        4,
        "/CF << /StdCF << /Type /CryptFilter /CFM /AESV2 /Length 16 \
         /AuthEvent /DocOpen >> >> /StrF /StdCF",
        (Method::Identity, Method::Aes128),
    );
    let unencrypted_title_fixture = older_document(
        REVISION_4,
        4,
        "/CF << /StdCF << /Type /CryptFilter /CFM /AESV2 /Length 16 \
         /AuthEvent /DocOpen >> >> /StmF /StdCF",
        (Method::Aes128, Method::Identity),
    );

    let absent_document = open(&both_absent.bytes, USER).expect("omitted defaults use Identity");
    let explicit_document = open(&explicit_identity.bytes, USER).expect("Identity control opens");
    let stream_identity_doc = open(&stream_default_fixture.bytes, USER)
        .expect("an omitted StmF defaults to Identity even when StrF is AESV2");
    let clear_title_doc = open(&unencrypted_title_fixture.bytes, USER)
        .expect("an omitted StrF defaults to Identity even when StmF is AESV2");
    let observations = [
        &absent_document,
        &explicit_document,
        &stream_identity_doc,
        &clear_title_doc,
    ]
    .map(|document| {
        (
            !document.was_recovered(),
            page_content(document),
            title(document),
        )
    });
    assert!(
        both_absent
            .bytes
            .windows(CONTENT.len())
            .any(|w| w == CONTENT)
    );
    assert_eq!(
        observations,
        std::array::from_fn(|_| (true, CONTENT.to_vec(), TITLE.to_vec()))
    );
}

/// Table 14 defaults an omitted Crypt Name to Identity even beside an AES `StmF`.
#[test]
fn a_crypt_filter_with_no_name_uses_identity_instead_of_stmf() {
    let older = REVISION_4;
    let owner_entry = owner_entry(OWNER, USER, older);
    let key = file_key(USER, &owner_entry, older);
    let dictionary = format!(
        "<< /Filter /Standard /V 4 /R 4 /Length 128 {} /O {} /U {} /P {} >>",
        aesv2_filters("StdCF", "StdCF"),
        hex_string(&owner_entry),
        hex_string(&user_entry(&key, older)),
        older.flags,
    );
    let original = document(&dictionary, &key, Method::Aes128, Method::Aes128, true);
    let mut expected = CONTENT.to_vec();
    expected.push(b'\n');
    expected.extend_from_slice(IN_THE_CLEAR);
    for omitted in [
        "",
        "/Name /Identity",
        "/DecodeParms [<< /Type /CryptFilterDecodeParms /Name /Identity >>]",
    ] {
        let mut bytes = original.clone();
        // Equal-width edits preserve every exact xref offset. The initial ID pair is equal.
        let second_id = hex_string(b"fixture-id-other");
        let first_id = hex_string(&ID0);
        assert_eq!(second_id.len(), first_id.len());
        let at = bytes
            .windows(second_id.len())
            .position(|w| w == second_id.as_bytes())
            .expect("second trailer ID");
        bytes[at..at + second_id.len()].copy_from_slice(first_id.as_bytes());
        if !omitted.is_empty() {
            let positions: Vec<_> = bytes
                .windows(omitted.len())
                .enumerate()
                .filter_map(|(i, w)| (w == omitted.as_bytes()).then_some(i))
                .collect();
            assert_eq!(positions.len(), 1, "exactly one parameter occurrence");
            let at = positions[0];
            bytes[at..at + omitted.len()].fill(b' ');
        }
        let document = open(&bytes, USER).expect("valid R4 fixture opens");
        assert!(!document.was_recovered());
        assert!(!document.cross_reference_chain_was_cut());
        assert_eq!(page_content(&document), expected, "omitted={omitted}");
        assert_eq!(title(&document), TITLE);
    }
}

// ---- the encryption dictionary read as Tables 20 and 21 state it (review 2334, ADR 3985) ----

/// The repair class a `/V` and `/R` read under a stated repair are recorded as.
const PAIRING: &str = "syntax/encryption-version-revision";

/// Whether `document` recorded the `/V`–`/R` pairing repair.
fn records_pairing(document: &Document) -> bool {
    document
        .repairs()
        .iter()
        .any(|repair| repair.class.name == PAIRING)
}

/// A revision 2, 3 or 4 encryption dictionary at `/V version` with `extra` entries, and the file
/// encryption key Algorithm 2 derives for it; no `/Length` is written unless `extra` has one.
fn older_dictionary(older: Older, version: i64, extra: &str) -> (String, Vec<u8>) {
    let owner_entry = owner_entry(OWNER, USER, older);
    let key = file_key(USER, &owner_entry, older);
    let user_entry = user_entry(&key, older);
    let dictionary = format!(
        "<< /Filter /Standard /V {version} /R {} {extra} /O {} /U {} /P {} >>",
        older.revision,
        hex_string(&owner_entry),
        hex_string(&user_entry),
        older.flags,
    );
    (dictionary, key)
}

/// 2334-P02. Table 20's `/V` 4 row: the handler uses "7.6.3.2, "Algorithm 1: Encryption of data
/// using the RC4 or AES algorithms" … with a file encryption key length of 128 bits", and its
/// `/Length` row, whose 40-bit default applies "only if V is 2 or 3". So a `/V` 4 file whose
/// crypt filter states no `/Length` and whose dictionary states none either has Algorithm 2's
/// `n` at 16 (step (i): "shall depend on the value of the encryption dictionary's Length
/// entry", and that value is the row's 128 bits), and opens under its user password.
#[test]
fn a_version_4_dictionary_with_no_length_anywhere_has_a_128_bit_key() {
    for (cfm, method) in [("V2", Method::Rc4), ("AESV2", Method::Aes128)] {
        let (dictionary, key) = older_dictionary(
            REVISION_4,
            4,
            &format!(
                "/CF << /StdCF << /Type /CryptFilter /CFM /{cfm} /AuthEvent /DocOpen >> >> \
                 /StmF /StdCF /StrF /StdCF"
            ),
        );
        assert_eq!(key.len(), 16, "the fixture derives Algorithm 2's 16 bytes");
        let bytes = document(&dictionary, &key, method, method, false);
        let document = open(&bytes, USER)
            .unwrap_or_else(|error| panic!("/CFM /{cfm} with no /Length must open: {error}"));
        assert_eq!(page_content(&document), CONTENT, "/CFM /{cfm}");
        assert_eq!(title(&document), TITLE, "/CFM /{cfm}");
        assert!(
            !records_pairing(&document),
            "/V 4 /R 4 is Table 21's own pair"
        );
    }
}

/// 2334-P05 (a). Table 21's `/R` 6 is "if the document is encrypted with a V value of 5", and
/// Algorithm 2.A gives a 256-bit key that only Algorithm 1.A's AES-256 takes; `/V` 2 names
/// Algorithm 1 with RC4 and no crypt filters. Nothing the tables give reads the pair, so it is
/// refused by name rather than decrypted with RC4 under the AES key.
#[test]
fn a_revision_6_dictionary_under_version_2_is_refused_by_name() {
    let bytes = revision_6_document(USER, OWNER, -4);
    let at = bytes
        .windows(9)
        .position(|window| window == b"/V 5 /R 6")
        .expect("the fixture states /V 5 /R 6");
    for version in *b"123" {
        let mut changed = bytes.clone();
        changed[at + 3] = version;
        assert!(
            matches!(
                open(&changed, USER),
                Err(SyntaxError::UnsupportedEncryption { .. })
            ),
            "/V {} with /R 6 must be refused by name",
            char::from(version)
        );
    }
    // `/V` 4 with `AESV3` in `/CF`: the crypt filter and the revision agree on AES-256 and only
    // `/V` disagrees, so it is read by them under the stated repair.
    let mut four = bytes;
    four[at + 3] = b'4';
    let document = open(&four, USER).expect("/V 4 /R 6 with AESV3 is read by its filters");
    assert_eq!(page_content(&document), CONTENT);
    assert!(records_pairing(&document), "/V 4 with /R 6 is recorded");
}

/// 2334-P05 (b). §7.6.4.3.2 Algorithm 2 step (i): "n shall always be 5 for security handlers of
/// revision 2", and §7.6.4.4.2 Algorithm 3 step (d) says the same of the owner key. So an
/// `/R` 2 file states a 40-bit key whatever its `/Length` says; the fixture's Algorithm 2 derives
/// 5 bytes at revision 2 and writes `/Length 128` beside it.
#[test]
fn a_revision_2_key_is_five_bytes_whatever_length_states() {
    let older = Older {
        revision: 2,
        length: 16,
        flags: -4,
        encrypt_metadata: true,
    };
    let fixture = older_document(older, 2, "", (Method::Rc4, Method::Rc4));
    for password in [USER, OWNER] {
        let document = open(&fixture.bytes, password)
            .unwrap_or_else(|error| panic!("{password:?} opens /R 2 /Length 128: {error}"));
        assert_eq!(page_content(&document), CONTENT);
        assert_eq!(title(&document), TITLE);
        // Table 21 gives `/R` 2 to "a V value less than 2", so `/V` 2 beside it is read by the
        // revision's rule and recorded.
        assert!(records_pairing(&document), "/V 2 with /R 2 is recorded");
    }
}

/// 2334-P05 (c). Table 20's `/V`: "0 An algorithm that is undocumented. This value shall not be
/// used." and "3 … An unpublished algorithm … This value shall not appear in a conforming PDF
/// file." Neither states an algorithm, so each is read as the one its revision's handler gives
/// (Algorithm 1 under `/V` 1's and `/V` 2's keys respectively) and recorded as a repair; `/V` 1
/// with `/R` 2 is Table 21's own pair and records nothing.
#[test]
fn an_undocumented_or_unpublished_version_is_read_under_a_stated_repair() {
    for (older, version, recorded) in [
        (REVISION_2, 0, true),
        (REVISION_3, 3, true),
        (REVISION_2, 1, false),
        (REVISION_3, 2, false),
    ] {
        let fixture = older_document(older, version, "", (Method::Rc4, Method::Rc4));
        let document = open(&fixture.bytes, USER)
            .unwrap_or_else(|error| panic!("/V {version} /R {}: {error}", older.revision));
        assert_eq!(page_content(&document), CONTENT, "/V {version}");
        assert_eq!(
            records_pairing(&document),
            recorded,
            "/V {version} /R {}",
            older.revision
        );
    }
}

/// 2334-P05, the pairs no rule reads. `/R` 2's Algorithm 2 fixes a 40-bit key (step (i)) where
/// Table 20's `/V` 4 fixes 128 bits; Algorithm 2 at revisions 2 to 4 gives at most 16 bytes
/// (step (i)'s "first n bytes" of one MD5) where `/V` 5 fixes 256 bits; and Table 20 defines no
/// `/V` past 5. Each is refused by name.
#[test]
fn a_version_no_revision_can_derive_the_key_for_is_refused_by_name() {
    let aesv2 = "/CF << /StdCF << /Type /CryptFilter /CFM /AESV2 /Length 16 /AuthEvent /DocOpen \
                 >> >> /StmF /StdCF /StrF /StdCF";
    for (older, version) in [
        (REVISION_2, 4),
        (REVISION_4, 5),
        (REVISION_3, 5),
        (REVISION_4, 6),
        (REVISION_3, -1),
    ] {
        let (dictionary, key) = older_dictionary(older, version, aesv2);
        // The refusal comes before any object is decrypted, so the body is left in the clear.
        let bytes = document(&dictionary, &key, Method::Identity, Method::Identity, false);
        assert!(
            matches!(
                open(&bytes, USER),
                Err(SyntaxError::UnsupportedEncryption { .. })
            ),
            "/V {version} /R {} must be refused by name",
            older.revision
        );
    }
}

/// 2334-P04. §7.4.10: "The Crypt filter shall be the first filter in the Filter array entry." A
/// chain that names it elsewhere has not stated which bytes are ciphertext, so every decode of
/// the stream refuses it by name, as ADR 3274 refuses the other chains Table 5 does not admit.
#[test]
fn a_crypt_stage_that_is_not_first_is_refused_by_name() {
    let filters = "/CF << /StdCF << /Type /CryptFilter /CFM /V2 /Length 16 /AuthEvent /DocOpen >> >> \
         /StmF /StdCF /StrF /StdCF";
    let (dictionary, key) = older_dictionary(REVISION_4, 4, filters);
    let parms = "<< /Type /CryptFilterDecodeParms /Name /StdCF >>";
    for chain in [
        format!("/Filter [/FlateDecode /Crypt] /DecodeParms [null {parms}]"),
        format!("/Filter [/Crypt /Crypt] /DecodeParms [{parms} {parms}]"),
    ] {
        let content = stream(&encrypt(Method::Rc4, &key, 4, CONTENT), &chain);
        let bytes = document_around(&dictionary, &key, content, Method::Rc4, false);
        let document = open(&bytes, USER).expect("the document opens");
        let object = document.resolve(&Object::Reference(ObjectId {
            number: 4,
            generation: 0,
        }));
        let stream = object.as_stream().expect("object 4 is a stream");
        assert_eq!(
            document.decoded_stream_data_reported(stream).err(),
            Some(pdf_syntax::StreamRefusal::Chain(
                pdf_syntax::MalformedChain::CryptNotFirst { index: 1 }
            )),
            "{chain}"
        );
    }
}

/// 2388-Y20. The writer asks the question the reader asks: a `/Crypt` that is not the first stage is
/// not the stream's filter (§7.4.10: "The Crypt filter shall be the first filter in the Filter
/// array entry"), so the reader decrypts the stream under `/StmF`, and a whole copy encrypts it
/// under `/StmF` again rather than by the later stage's `/Name` — here `Identity`, which would
/// have written the stream the source held encrypted in the clear (ADR 9281).
#[test]
fn a_crypt_stage_that_is_not_first_does_not_choose_the_copys_filter() {
    let filters = "/CF << /StdCF << /Type /CryptFilter /CFM /V2 /Length 16 /AuthEvent /DocOpen >> >> \
         /StmF /StdCF /StrF /StdCF";
    let (dictionary, key) = older_dictionary(REVISION_4, 4, filters);
    let chain = "/Filter [/FlateDecode /Crypt] \
         /DecodeParms [null << /Type /CryptFilterDecodeParms /Name /Identity >>]";
    let content = stream(&encrypt(Method::Rc4, &key, 4, CONTENT), chain);
    let bytes = document_around(&dictionary, &key, content, Method::Rc4, false);
    let document = open(&bytes, USER).expect("the document opens");
    let copy = pdf_syntax::write::fresh_copy(
        &document,
        &std::collections::BTreeMap::new(),
        &[],
        &[],
        &pdf_syntax::Dictionary::new(),
        pdf_syntax::write::CopyEncryption::Carried,
        &mut Counting(0),
    )
    .expect("a whole copy is written");
    assert!(
        !copy
            .bytes
            .windows(CONTENT.len())
            .any(|window| window == CONTENT),
        "the stream the source held under /StmF is not written in the clear"
    );
    let reopened = open(&copy.bytes, USER).expect("the user password opens the copy");
    let object = reopened.resolve(&Object::Reference(ObjectId {
        number: 4,
        generation: 0,
    }));
    let stream = object.as_stream().expect("object 4 is a stream");
    assert_eq!(
        reopened.decoded_stream_data_reported(stream).err(),
        Some(pdf_syntax::StreamRefusal::Chain(
            pdf_syntax::MalformedChain::CryptNotFirst { index: 1 }
        )),
        "the copy's chain is still refused by name"
    );
}

/// 2334-P03. §7.6.6: "PDF readers and security handlers shall treat any attempt to access a
/// stream for which authorization has failed as an error." An `AESV2` body that is not a whole
/// number of 16-byte blocks is no output of §7.6.3.2's CBC encryption, so it fails to decrypt;
/// handed back to §7.5.6's incremental update unchanged, it is refused by name rather than
/// written as an empty stream.
#[test]
fn an_update_refuses_a_stream_that_did_not_decrypt() {
    let (dictionary, key) = older_dictionary(
        REVISION_4,
        4,
        "/CF << /StdCF << /Type /CryptFilter /CFM /AESV2 /Length 16 /AuthEvent /DocOpen >> >> \
         /StmF /StdCF /StrF /StdCF",
    );
    let content = stream(b"seventeen bytes!!", "");
    let bytes = document_around(&dictionary, &key, content, Method::Aes128, false);
    let document = open(&bytes, USER).expect("the document opens");
    let id = ObjectId {
        number: 4,
        generation: 0,
    };
    let object = document.resolve(&Object::Reference(id));
    assert!(
        object.as_stream().expect("a stream").decryption_failed,
        "a 17-byte AES body does not decrypt"
    );
    let replacements = std::collections::BTreeMap::from([(id, object)]);
    assert_eq!(
        pdf_syntax::write::incremental_update(&document, &replacements).err(),
        Some(pdf_syntax::write::UpdateError::UndecryptedStream { object: id })
    );
}

/// A revision 2, 3 or 4 document that states no trailer `/ID`, encrypted as its producer must
/// have encrypted it for this reader to open it: Algorithm 2 step (e) over an empty identifier.
///
/// The trailer is the fixture's own with the `/ID` entry taken out; the cross-reference table
/// and `startxref` precede it, so every offset still names what it named.
fn unidentified_document(
    older: Older,
    version: u8,
    crypt_filters: &str,
    methods: (Method, Method),
) -> Vec<u8> {
    let owner_entry = owner_entry(OWNER, USER, older);
    let key = file_key_identified(USER, &owner_entry, older, &[]);
    let user_entry = user_entry_identified(&key, older, &[]);
    let dictionary = format!(
        "<< /Filter /Standard /V {version} /R {} /Length {} {crypt_filters} /O {} /U {} /P {} >>",
        older.revision,
        older.length * 8,
        hex_string(&owner_entry),
        hex_string(&user_entry),
        older.flags,
    );
    let identified = document(&dictionary, &key, methods.0, methods.1, false);
    let id = format!(
        " /ID [{} {}]",
        hex_string(&ID0),
        hex_string(b"fixture-id-other")
    );
    let at = identified
        .windows(id.len())
        .position(|window| window == id.as_bytes())
        .expect("the fixture's trailer states its /ID");
    let mut bytes = identified[..at].to_vec();
    bytes.extend_from_slice(&identified[at + id.len()..]);
    bytes
}

/// 2334-P01, as `doc/questions/A1223` answers it. §7.6.4.3.2 Algorithm 2 step (e) hashes "the
/// first element of the file's file identifier array", so a revision 2, 3 or 4 file that states
/// none was keyed on an empty one; §7.5.6's update must write Table 15's `/ID`, whose strings
/// have "a minimum length of 16 bytes", and any first identifier it writes gives another key.
/// The update is refused by name, the file it was asked to append to is not changed, and the
/// same edit into the same file with an `/ID` is written and reads back.
#[test]
fn an_update_into_a_file_keyed_on_no_identifier_is_refused_by_name() {
    let aes = aesv2_filters("StdCF", "StdCF");
    let shapes = [
        (REVISION_2, 1, "", (Method::Rc4, Method::Rc4)),
        (REVISION_3, 2, "", (Method::Rc4, Method::Rc4)),
        (
            REVISION_4,
            4,
            aes.as_str(),
            (Method::Aes128, Method::Aes128),
        ),
    ];
    let info = ObjectId {
        number: 6,
        generation: 0,
    };
    for (older, version, filters, methods) in shapes {
        let bytes = unidentified_document(older, version, filters, methods);
        let document = open(&bytes, USER).expect("the producer's key opens the file");
        assert_eq!(
            page_content(&document),
            CONTENT,
            "revision {}",
            older.revision
        );
        assert_eq!(title(&document), TITLE, "revision {}", older.revision);
        let replacements =
            std::collections::BTreeMap::from([(info, document.resolve(&Object::Reference(info)))]);
        assert_eq!(
            pdf_syntax::write::incremental_update(&document, &replacements).err(),
            Some(pdf_syntax::write::UpdateError::UnstatedIdentifier),
            "revision {}",
            older.revision
        );
        assert_eq!(document.bytes().whole().expect("held"), &bytes[..]);

        let identified = older_document(older, version, filters, methods).bytes;
        let document = open(&identified, USER).expect("the identified file opens");
        let replacements =
            std::collections::BTreeMap::from([(info, document.resolve(&Object::Reference(info)))]);
        let saved = pdf_syntax::write::incremental_update(&document, &replacements)
            .expect("a file that states its /ID takes the update");
        let reopened = open(&saved, USER).expect("the update keeps the key");
        assert_eq!(title(&reopened), TITLE, "revision {}", older.revision);
    }
}

/// A counter, so that a fresh copy's identifier and vectors are a function of the test.
struct Counting(u8);

impl pdf_syntax::Entropy for Counting {
    fn fill(&mut self, out: &mut [u8]) -> bool {
        for byte in out {
            self.0 = self.0.wrapping_add(1);
            *byte = self.0;
        }
        true
    }
}

/// ADR 4172's other half (ADR 4219). The update §7.5.6 cannot write into a file keyed on no `/ID`
/// is written as a whole copy instead: a new `/ID` whose first string is Table 15's sixteen bytes,
/// the same handler at the same revision, and the file key Algorithm 2 derives anew from that
/// identifier. The copy opens with the user password and with the owner password, states the
/// edit — a replaced object and one the edit log added — and carries the producer's page content
/// as the producer wrote it.
#[test]
fn a_file_keyed_on_no_identifier_is_saved_as_a_copy_encrypted_afresh() {
    let aes = aesv2_filters("StdCF", "StdCF");
    let shapes = [
        (REVISION_2, 1, "", (Method::Rc4, Method::Rc4)),
        (REVISION_3, 2, "", (Method::Rc4, Method::Rc4)),
        (
            REVISION_4,
            4,
            aes.as_str(),
            (Method::Aes128, Method::Aes128),
        ),
    ];
    let info = ObjectId {
        number: 6,
        generation: 0,
    };
    let added = ObjectId {
        number: 40,
        generation: 0,
    };
    for (older, version, filters, methods) in shapes {
        let bytes = unidentified_document(older, version, filters, methods);
        let document = open(&bytes, USER).expect("the producer's key opens the file");
        let mut edited = document
            .resolve(&Object::Reference(info))
            .as_dict()
            .cloned()
            .expect("an information dictionary");
        edited.insert(
            pdf_syntax::Name::new(&b"Title"[..]),
            Object::String(b"Retitled by a reader".to_vec().into()),
        );
        edited.insert(
            pdf_syntax::Name::new(&b"Subject"[..]),
            Object::Reference(added),
        );
        let replacements = std::collections::BTreeMap::from([
            (info, Object::Dictionary(edited)),
            (
                added,
                Object::String(b"An object the edit added".to_vec().into()),
            ),
        ]);
        let copy = pdf_syntax::write::fresh_copy(
            &document,
            &replacements,
            &[],
            &[],
            &pdf_syntax::Dictionary::new(),
            pdf_syntax::write::CopyEncryption::Carried,
            &mut Counting(0),
        )
        .expect("a whole copy is written");
        assert_eq!(document.bytes().whole().expect("held"), &bytes[..]);
        for password in [USER, OWNER] {
            let reopened = open(&copy.bytes, password).unwrap_or_else(|error| {
                panic!(
                    "revision {}: the copy opens with {password}: {error}",
                    older.revision
                )
            });
            let identifier = reopened.get_key(reopened.trailer(), "ID");
            let first = identifier
                .as_array()
                .and_then(<[Object]>::first)
                .and_then(Object::as_string)
                .expect("the copy states an /ID");
            assert!(first.len() >= 16, "revision {}", older.revision);
            assert_eq!(
                page_content(&reopened),
                CONTENT,
                "revision {}",
                older.revision
            );
            assert_eq!(
                title(&reopened),
                b"Retitled by a reader",
                "revision {}",
                older.revision
            );
            let info = reopened.get_key(reopened.trailer(), "Info");
            assert_eq!(
                reopened
                    .get_key(
                        info.as_dict().expect("an information dictionary"),
                        "Subject"
                    )
                    .as_string(),
                Some(&b"An object the edit added"[..]),
                "revision {}",
                older.revision
            );
            let handler = reopened.get_key(reopened.trailer(), "Encrypt");
            let handler = handler.as_dict().expect("the copy is encrypted");
            assert_eq!(
                reopened.get_key(handler, "R").as_integer(),
                Some(i64::from(older.revision)),
                "the same revision"
            );
        }
    }
}

/// ADR 4331, the owner's `doc/questions/A1635`: the same copy can instead be encrypted afresh at
/// §7.6.4's revision 6, `/V` 5 with `AESV3`, under passwords the person saving typed. Algorithms
/// 8, 9 and 10 write `/U`, `/O` and `/Perms`; §7.6.4.3.3's Algorithm 2.A, which every reader runs,
/// retrieves the key from either typed password, and from neither of the source's nor a wrong one.
/// Each source names its own cipher first ([`Document::handler_cipher`]): RC4 under Algorithm 2's
/// 40-bit key at revision 2 and 128-bit key at revision 3, `AESV2` at revision 4 — each of them
/// "deprecated in PDF 2.0" by Table 25 — so that a host can say what the carried copy keeps.
#[test]
fn a_file_keyed_on_no_identifier_is_saved_as_a_copy_at_revision_6_under_typed_passwords() {
    const TYPED_USER: &str = "reader";
    const TYPED_OWNER: &str = "keeper";
    let aes = aesv2_filters("StdCF", "StdCF");
    let shapes = [
        (
            REVISION_2,
            1,
            "",
            (Method::Rc4, Method::Rc4),
            pdf_syntax::HandlerCipher::Rc4 { key_bits: 40 },
        ),
        (
            REVISION_3,
            2,
            "",
            (Method::Rc4, Method::Rc4),
            pdf_syntax::HandlerCipher::Rc4 { key_bits: 128 },
        ),
        (
            REVISION_4,
            4,
            aes.as_str(),
            (Method::Aes128, Method::Aes128),
            pdf_syntax::HandlerCipher::Aes128,
        ),
    ];
    for (older, version, filters, methods, cipher) in shapes {
        let bytes = unidentified_document(older, version, filters, methods);
        let document = open(&bytes, USER).expect("the producer's key opens the file");
        assert_eq!(
            document.handler_cipher(),
            Some(cipher),
            "revision {}",
            older.revision
        );
        assert!(cipher.deprecated(), "revision {}", older.revision);
        let protection = pdf_syntax::Protection {
            user_password: TYPED_USER,
            owner_password: TYPED_OWNER,
            access: pdf_syntax::Access::ALL,
            encrypt_metadata: true,
        };
        let copy = pdf_syntax::write::fresh_copy(
            &document,
            &std::collections::BTreeMap::new(),
            &[],
            &[],
            &pdf_syntax::Dictionary::new(),
            pdf_syntax::write::CopyEncryption::Revision6(protection),
            &mut Counting(0),
        )
        .expect("a whole copy is written");
        assert_eq!(document.bytes().whole().expect("held"), &bytes[..]);
        for password in [TYPED_USER, TYPED_OWNER] {
            let reopened = open(&copy.bytes, password).unwrap_or_else(|error| {
                panic!(
                    "revision {}: the copy opens with {password}: {error}",
                    older.revision
                )
            });
            assert_eq!(
                page_content(&reopened),
                CONTENT,
                "revision {}",
                older.revision
            );
            assert_eq!(title(&reopened), TITLE, "revision {}", older.revision);
            let handler = reopened.get_key(reopened.trailer(), "Encrypt");
            let handler = handler.as_dict().expect("the copy is encrypted");
            assert_eq!(reopened.get_key(handler, "V").as_integer(), Some(5));
            assert_eq!(reopened.get_key(handler, "R").as_integer(), Some(6));
            assert_eq!(
                reopened.handler_cipher(),
                Some(pdf_syntax::HandlerCipher::Aes256)
            );
        }
        for wrong in [USER, OWNER, "", "keeper "] {
            assert!(
                matches!(open(&copy.bytes, wrong), Err(SyntaxError::PasswordRequired)),
                "revision {}: {wrong:?} opens nothing",
                older.revision
            );
        }
    }
}

/// The third content stream of the named crypt filter fixture, before encryption.
const UNDER_ITS_OWN_FILTER: &[u8] = b"0.5 g";

/// The fixture of [`a_fresh_copy_keeps_each_streams_own_crypt_filter`], and its file key.
fn own_filter_document() -> (Vec<u8>, Vec<u8>) {
    let older = REVISION_4;
    let owner_entry = owner_entry(OWNER, USER, older);
    let key = file_key(USER, &owner_entry, older);
    let dictionary = format!(
        "<< /Filter /Standard /V 4 /R 4 /Length 128 \
         /CF << /StdCF << /Type /CryptFilter /CFM /AESV2 /Length 16 /AuthEvent /DocOpen >> \
         /Secret << /Type /CryptFilter /CFM /V2 /Length 16 /AuthEvent /DocOpen >> >> \
         /StmF /StdCF /StrF /StdCF /O {} /U {} /P {} >>",
        hex_string(&owner_entry),
        hex_string(&user_entry(&key, older)),
        older.flags,
    );
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 200] \
           /Resources << /Font << /F1 5 0 R >> >> /Contents [4 0 R 8 0 R 9 0 R] >>"
            .to_vec(),
        stream(&encrypt(Method::Aes128, &key, 4, CONTENT), ""),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        format!(
            "<< /Title {} >>",
            hex_string(&encrypt(Method::Aes128, &key, 6, TITLE))
        )
        .into_bytes(),
        dictionary.into_bytes(),
        stream(
            &encrypt(Method::Rc4, &key, 8, UNDER_ITS_OWN_FILTER),
            "/Filter [/Crypt] /DecodeParms [<< /Type /CryptFilterDecodeParms /Name /Secret >>]",
        ),
        stream(
            IN_THE_CLEAR,
            "/Filter [/Crypt] /DecodeParms [<< /Type /CryptFilterDecodeParms /Name /Identity >>]",
        ),
    ];
    let bytes = assemble(
        &objects,
        &format!(
            "/Root 1 0 R /Info 6 0 R /Encrypt 7 0 R /ID [{} {}]",
            hex_string(&ID0),
            hex_string(b"fixture-id-other")
        ),
    );
    (bytes, key)
}

/// The `/Name` of the `/Crypt` stage that opens a stream's `/DecodeParms`, where one does.
fn crypt_stage_name(document: &Document, stream: &Object) -> Option<Vec<u8>> {
    let stream = document.resolve(stream);
    let stream = stream.as_stream().expect("a stream");
    let parms = document.get_key(&stream.dict, "DecodeParms");
    let first = parms
        .as_array()
        .and_then(<[Object]>::first)
        .map(|parms| document.resolve(parms));
    let name = first
        .as_ref()
        .and_then(Object::as_dict)
        .map(|parms| document.get_key(parms, "Name"));
    name.and_then(|name| name.as_name().map(|name| name.as_bytes().to_vec()))
}

/// ADR 4235. A whole copy keeps the same handler, so a stream whose §7.4.10 `/Crypt` stage names
/// a crypt filter of the source's `/CF` keeps that stage: §7.4.10 Table 14's `/Name` is "\[t]he
/// name of the crypt filter that shall be used to decrypt this stream", and the copy's `/CF` is
/// the source's, so the name still means what it meant. A revision 4 file holds one stream under
/// the default `StdCF` (`AESV2`), one under its own `Secret` (`V2`, RC4 under Algorithm 1) and one
/// under Table 26's `Identity`. In the copy, the second still names `Secret`, its bytes are RC4
/// under its new number's object key, and the third is in the clear as the producer left it.
#[test]
fn a_fresh_copy_keeps_each_streams_own_crypt_filter() {
    let (bytes, key) = own_filter_document();
    let mut expected = CONTENT.to_vec();
    for piece in [UNDER_ITS_OWN_FILTER, IN_THE_CLEAR] {
        expected.push(b'\n');
        expected.extend_from_slice(piece);
    }
    let document = open(&bytes, USER).expect("the user password opens the source");
    assert_eq!(page_content(&document), expected, "the source reads");

    let copy = pdf_syntax::write::fresh_copy(
        &document,
        &std::collections::BTreeMap::new(),
        &[],
        &[],
        &pdf_syntax::Dictionary::new(),
        pdf_syntax::write::CopyEncryption::Carried,
        &mut Counting(0),
    )
    .expect("a whole copy is written");
    let reopened = open(&copy.bytes, USER).expect("the user password opens the copy");
    assert_eq!(page_content(&reopened), expected, "the copy reads");

    let handler = reopened.get_key(reopened.trailer(), "Encrypt");
    let filters = reopened.get_key(handler.as_dict().expect("encrypted"), "CF");
    assert!(
        filters
            .as_dict()
            .is_some_and(|cf| cf.get("Secret").is_some()),
        "the copy's /CF defines the filter its stream names"
    );

    let catalog = reopened.catalog().expect("a catalogue");
    let pages = reopened.get_key(&catalog, "Pages");
    let kids = reopened.get_key(pages.as_dict().expect("a page tree"), "Kids");
    let page = reopened.resolve(kids.as_array().and_then(<[Object]>::first).expect("a kid"));
    let contents = reopened.get_key(page.as_dict().expect("a page"), "Contents");
    let contents = contents.as_array().expect("three content streams");
    let named = |at: usize| crypt_stage_name(&reopened, &contents[at]);
    assert_eq!(
        named(1).as_deref(),
        Some(&b"Secret"[..]),
        "the stage is kept"
    );
    assert_eq!(
        named(2).as_deref(),
        Some(&b"Identity"[..]),
        "the stage is kept"
    );

    let number = contents[1]
        .as_reference()
        .expect("the stream is an indirect object")
        .number;
    // The source states sixteen bytes of first identifier, so the copy keeps it and the key.
    let ciphertext = encrypt(Method::Rc4, &key, number, UNDER_ITS_OWN_FILTER);
    assert!(
        copy.bytes
            .windows(ciphertext.len())
            .any(|window| window == ciphertext),
        "the stream is encrypted under its own filter, RC4, at its new number"
    );
    assert!(
        copy.bytes
            .windows(IN_THE_CLEAR.len())
            .any(|window| window == IN_THE_CLEAR),
        "the Identity stream stays in the clear"
    );
}

// ---- a whole copy's encryption dictionary made direct within bounds (review 2471 M01, ADR 8413) ----

/// A revision 3 file keyed on no `/ID` whose encryption dictionary also states `/X` as `x`, with
/// `extra` appended as §7.5.6's update numbering objects from 8. Nothing in `extra` is a string or
/// a stream, so nothing in it is encrypted, and nothing at open reads `/X`.
fn unidentified_with_x(x: &str, extra: &[String]) -> Vec<u8> {
    let mut bytes = unidentified_document(
        REVISION_3,
        2,
        &format!("/X {x}"),
        (Method::Rc4, Method::Rc4),
    );
    if extra.is_empty() {
        return bytes;
    }
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let previous: usize = text
        .rsplit("startxref")
        .next()
        .and_then(|tail| tail.split_whitespace().next())
        .and_then(|offset| offset.parse().ok())
        .expect("the fixture ends with startxref");
    let mut offsets = Vec::with_capacity(extra.len());
    for (index, body) in extra.iter().enumerate() {
        offsets.push(bytes.len());
        bytes.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 8).as_bytes());
    }
    let table_at = bytes.len();
    bytes.extend_from_slice(format!("xref\n8 {}\n", extra.len()).as_bytes());
    for offset in &offsets {
        bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    bytes.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R /Info 6 0 R /Encrypt 7 0 R /Prev {previous} >>\n\
             startxref\n{table_at}\n%%EOF\n",
            extra.len() + 8
        )
        .as_bytes(),
    );
    bytes
}

/// [`pdf_syntax::write::fresh_copy`] of `bytes` with no edits, timed: the bomb this guards against
/// never returned, so a bound that held is one that answered at once.
fn copied(bytes: &[u8]) -> Result<Vec<u8>, pdf_syntax::write::FreshCopyError> {
    let document = open(bytes, USER).expect("the producer's key opens the file");
    let started = std::time::Instant::now();
    let copy = pdf_syntax::write::fresh_copy(
        &document,
        &std::collections::BTreeMap::new(),
        &[],
        &[],
        &pdf_syntax::Dictionary::new(),
        pdf_syntax::write::CopyEncryption::Carried,
        &mut Counting(0),
    );
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
    copy.map(|copy| copy.bytes)
}

/// The copy's `/Encrypt /X`, read back with the user password.
fn copied_x(copy: &[u8]) -> Object {
    let reopened = open(copy, USER).expect("the copy opens");
    let encrypt = reopened.get_key(reopened.trailer(), "Encrypt");
    let dictionary = encrypt.as_dict().expect("the copy states /Encrypt").clone();
    reopened.get_key(&dictionary, "X")
}

/// §7.3.10's cycle under a key of `/Encrypt` nothing at open reads: `9 0 obj [9 0 R 9 0 R]`
/// unrolled doubles at every level, so it is refused by name rather than expanded.
#[test]
fn a_cycle_under_the_encryption_dictionary_is_refused_by_name_for_a_copy() {
    let bytes = unidentified_with_x("9 0 R", &["null".to_owned(), "[9 0 R 9 0 R]".to_owned()]);
    let refused = copied(&bytes).expect_err("a cycle is not carried");
    assert!(
        matches!(
            refused,
            pdf_syntax::write::FreshCopyError::EncryptionDictionary(
                pdf_syntax::write::Unexpanded::Cycle { object }
            ) if object.number == 9
        ),
        "{refused}"
    );
}

/// A diamond — one object two values share — is made direct once and written in both places,
/// so the copy states what the source states.
#[test]
fn a_shared_object_under_the_encryption_dictionary_is_carried_in_both_places() {
    let bytes = unidentified_with_x("[8 0 R 8 0 R]", &["<< /A 1 >>".to_owned()]);
    let copy = copied(&bytes).expect("a diamond is carried");
    let x = copied_x(&copy);
    let items = x.as_array().expect("/X is an array");
    assert_eq!(items.len(), 2);
    for item in items {
        let item = item
            .as_dict()
            .expect("each arm is the shared dictionary, direct");
        assert_eq!(item.get("A").and_then(Object::as_integer), Some(1));
    }
}

/// Forty diamonds stacked, each object naming the next twice, are 2^40 values direct: refused by
/// the budget at once rather than written.
#[test]
fn a_stack_of_shared_objects_is_refused_by_the_copys_budget() {
    let extra: Vec<String> = (8..48)
        .map(|number| format!("[{0} 0 R {0} 0 R]", number + 1))
        .chain(std::iter::once("0".to_owned()))
        .collect();
    let bytes = unidentified_with_x("8 0 R", &extra);
    let refused = copied(&bytes).expect_err("2^40 values are not written");
    assert!(
        matches!(
            refused,
            pdf_syntax::write::FreshCopyError::EncryptionDictionary(
                pdf_syntax::write::Unexpanded::Larger { .. }
            )
        ),
        "{refused}"
    );
}

/// A direct nest seventy deep, which the parser admits, is carried whole: never cut to `null`.
#[test]
fn a_deep_direct_nest_under_the_encryption_dictionary_is_carried_whole() {
    let x = format!("{}7{}", "[".repeat(70), "]".repeat(70));
    let copy = copied(&unidentified_with_x(&x, &[])).expect("the nest is carried");
    let mut value = copied_x(&copy);
    for level in 0..70 {
        value = value
            .as_array()
            .and_then(<[Object]>::first)
            .cloned()
            .unwrap_or_else(|| panic!("level {level} is an array"));
    }
    assert_eq!(value.as_integer(), Some(7));
}

/// **What was read before the key is not what is read after it** (§7.5.7 has an object stream
/// encrypted as a whole). The trailer's `/ID` is a stream here, so it is no identifier, and its
/// `/Length` is a member of an object stream that is ciphertext while the key is worked out: null
/// then, and the integer the file states from there on, whether or not the integer is asked for
/// first.
#[test]
fn a_length_read_before_the_key_is_read_again_after_it() {
    use std::fmt::Write as _;

    let owner = owner_entry(OWNER, "", REVISION_3);
    let key = file_key_identified("", &owner, REVISION_3, b"");
    let dictionary = format!(
        "<< /Filter /Standard /V 2 /R 3 /Length 128 /O {} /U {} /P {} >>",
        hex_string(&owner),
        hex_string(&user_entry_identified(&key, REVISION_3, b"")),
        REVISION_3.flags,
    );
    let data = b"ab endstream cd";
    let mut identifier = b"<< /Length 6 0 R >>\nstream\n".to_vec();
    identifier.extend_from_slice(data);
    identifier.extend_from_slice(b"\nendstream");
    let objects = [
        b"<< /Type /Catalog >>".to_vec(),
        dictionary.into_bytes(),
        identifier,
        stream(
            &encrypt(Method::Rc4, &key, 4, b"6 0 15 "),
            "/Type /ObjStm /N 1 /First 4",
        ),
    ];
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let mut entries = String::new();
    for (index, body) in objects.iter().enumerate() {
        let _ = write!(entries, "01{:08x}00", bytes.len());
        bytes.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        bytes.extend_from_slice(body);
        bytes.extend_from_slice(b"\nendobj\n");
    }
    entries.push_str("020000000400>");
    let table = bytes.len();
    bytes.extend_from_slice(b"7 0 obj\n");
    bytes.extend_from_slice(&stream(
        entries.as_bytes(),
        "/Type /XRef /Size 8 /Root 1 0 R /Encrypt 2 0 R /ID 3 0 R /W [1 4 1] /Index [1 4 6 1] \
         /Filter /ASCIIHexDecode",
    ));
    bytes.extend_from_slice(format!("\nendobj\nstartxref\n{table}\n%%EOF\n").as_bytes());

    for asked in [&[][..], &[6]] {
        let document = open(&bytes, "").expect("the empty password opens it");
        for &number in asked {
            assert_eq!(
                document.get(ObjectId::new(number, 0)).as_integer(),
                Some(15)
            );
        }
        let read = document.get(ObjectId::new(3, 0));
        let length = read.as_stream().map(|stream| stream.data.len());
        assert_eq!(length, Some(data.len()), "after {asked:?}");
    }
}

/// The section alone, of a file whose strings are encrypted (ADR 10158): after the file it is the
/// file the writer of whole files made, whose digest was taken before a section could be asked
/// for. RC4, because it is the cipher with no initialisation vector to draw afresh (§7.6.3.1).
#[test]
fn an_encrypted_files_section_after_the_file_is_the_file_written_whole() {
    let built = older_document(REVISION_3, 2, "", (Method::Rc4, Method::Rc4));
    let document = open(&built.bytes, USER).expect("opens");
    let id = document
        .trailer()
        .get("Info")
        .and_then(Object::as_reference)
        .expect("an /Info");
    let mut info = document.get(id).as_dict().cloned().expect("a dictionary");
    info.insert(
        pdf_syntax::Name::new(&b"Title"[..]),
        Object::String(b"Retitled".to_vec().into()),
    );
    let update = pdf_syntax::write::update_section(
        &document,
        &[(id, Object::Dictionary(info))].into(),
        &[],
        &pdf_syntax::object::Dictionary::new(),
    )
    .expect("an update");
    let whole = [&built.bytes[..], &update.section].concat();
    assert_eq!(
        hex_string(&sha2::Sha256::digest(&whole)),
        "<E38C197DE8774C133BA30D1BB67F1250A3E76D7C25F288A911A2942BEC782CC9>"
    );
    assert_eq!(title(&open(&whole, USER).expect("opens")), b"Retitled");
}

/// **An object stream of an encrypted file is asked in the clear** (ISO 32000-2 §7.5.7, §7.6.3.1): the numbers are
/// in its data, and data that did not decrypt say none (review 3455 C08).
#[test]
fn an_encrypted_object_stream_says_what_it_holds_only_where_it_decrypts() {
    let owner = owner_entry(OWNER, USER, REVISION_4);
    let key = file_key(USER, &owner, REVISION_4);
    let dictionary = format!(
        "<< /Filter /Standard /V 4 /R 4 /Length 128 {} /O {} /U {} /P {} >>",
        aesv2_filters("StdCF", "StdCF"),
        hex_string(&owner),
        hex_string(&user_entry(&key, REVISION_4)),
        REVISION_4.flags,
    );
    let pairs = b"9 0 15 ";
    let packed = |data: &[u8]| {
        let content = stream(data, "/Type /ObjStm /N 1 /First 4");
        let bytes = document_around(&dictionary, &key, content, Method::Aes128, false);
        let at = bytes
            .windows(7)
            .position(|window| window == b"4 0 obj")
            .expect("the stream");
        open(&bytes, USER).expect("opens").packed_at(at, 100)
    };
    let enciphered = packed(&encrypt(Method::Aes128, &key, 4, pairs));
    assert!(
        matches!(&enciphered, Packed::Holding { numbers, .. } if numbers.iter().eq(&[9])),
        "{enciphered:?}"
    );
    // No initialization vector and no whole block (§7.6.3.1), so nothing decrypts, though the pairs stand there in the clear.
    assert_eq!(packed(pairs), Packed::Unread);
}

/// `bytes` with §7.5.6's update after them: `objects` under their numbers, and a trailer stating
/// `trailer_entries`.
fn updated_by_hand(bytes: &[u8], objects: &[(u32, Vec<u8>)], trailer_entries: &str) -> Vec<u8> {
    use std::fmt::Write as _;
    let previous = String::from_utf8_lossy(bytes)
        .rsplit_once("startxref\n")
        .and_then(|(_, tail)| tail.lines().next().map(str::to_owned))
        .expect("the fixture ends in a startxref");
    let mut out = bytes.to_vec();
    let mut section = String::from("xref\n");
    for (number, body) in objects {
        let _ = write!(section, "{number} 1\n{:010} 00000 n \n", out.len());
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let at = out.len();
    out.extend_from_slice(section.as_bytes());
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size 20 /Prev {previous} {trailer_entries} >>\nstartxref\n{at}\n%%EOF\n"
        )
        .as_bytes(),
    );
    out
}

/// §7.6.4.1: "If this authentication attempt fails, the interactive PDF processor should prompt for
/// a password." A password holding a character `PDFDocEncoding` has no code for is one §7.6.4.3.2
/// step (a) makes no key from, so the attempt with it fails as one with any wrong password does, and
/// the person is asked again.
#[test]
fn a_password_step_a_cannot_encode_is_a_wrong_password() {
    let aes = aesv2_filters("StdCF", "StdCF");
    for (older, version, filters, method) in [
        (REVISION_2, 1, "", Method::Rc4),
        (REVISION_3, 2, "", Method::Rc4),
        (REVISION_4, 4, aes.as_str(), Method::Aes128),
    ] {
        let built = older_document(older, version, filters, (method, method));
        let refused = open(&built.bytes, "\u{4E2D}").err();
        assert!(
            matches!(refused, Some(SyntaxError::PasswordRequired)),
            "revision {}: {refused:?}",
            older.revision
        );
    }
}

/// §7.6.2 encrypts neither "[t]he values for the ID entry in the trailer" nor "[a]ny strings in an
/// Encrypt dictionary", and §7.6.4.3.2 step (e) makes the key of the first identifier as written.
/// One stated through references is that same string, so an update that states anything else leaves
/// a file its own password no longer opens.
#[test]
fn an_encrypted_file_whose_identifier_is_a_reference_is_opened_by_its_password_after_an_update() {
    let aes = aesv2_filters("StdCF", "StdCF");
    for (older, version, filters, method) in [
        (REVISION_3, 2, "", Method::Rc4),
        (REVISION_4, 4, aes.as_str(), Method::Aes128),
    ] {
        let built = older_document(older, version, filters, (method, method));
        let bytes = updated_by_hand(
            &built.bytes,
            &[
                (
                    8,
                    format!("[9 0 R {}]", hex_string(b"another-of-16-by")).into_bytes(),
                ),
                (9, hex_string(&ID0).into_bytes()),
                (10, b"7 0 R".to_vec()),
            ],
            "/Root 1 0 R /Info 6 0 R /Encrypt 10 0 R /ID 8 0 R",
        );
        let document = open(&bytes, USER).expect("the user password opens it");
        assert_eq!(title(&document), TITLE);
        assert_eq!(
            pdf_syntax::serialize::file_identifier(&document),
            Some([ID0.to_vec(), b"another-of-16-by".to_vec()]),
            "the identifier is read as written"
        );
        let id = ObjectId::new(20, 0);
        let written = std::collections::BTreeMap::from([(id, Object::Integer(1))]);
        let saved = pdf_syntax::write::incremental_update(&document, &written).expect("it saves");
        let again = open(&saved, USER).expect("the same password opens what was saved");
        assert_eq!(title(&again), TITLE);
        assert_eq!(page_content(&again), CONTENT);
        assert_eq!(
            pdf_syntax::serialize::permanent_identifier(&again).as_deref(),
            Some(&ID0[..])
        );
    }
}

/// Table 21's `/EncryptMetadata` false leaves §14.3.2's stream in the clear whichever references
/// lead to it: §7.3.10's note has an object "consist solely of an object reference", at the
/// trailer's `/Root` and at the catalog's `/Metadata` alike.
#[test]
fn a_metadata_stream_named_through_references_is_read_in_the_clear() {
    let older = Older {
        encrypt_metadata: false,
        ..REVISION_4
    };
    let aes = aesv2_filters("StdCF", "StdCF");
    let built = older_document(older, 4, &aes, (Method::Aes128, Method::Aes128));
    let packet = b"<?xpacket begin='' id='W5M0MpCehiHzreSzNTczkc9d'?>";
    let id = hex_string(&ID0);
    let bytes = updated_by_hand(
        &built.bytes,
        &[
            (
                1,
                b"<< /Type /Catalog /Pages 2 0 R /Metadata 11 0 R >>".to_vec(),
            ),
            (10, b"1 0 R".to_vec()),
            (11, b"12 0 R".to_vec()),
            (12, stream(packet, "/Type /Metadata /Subtype /XML")),
        ],
        &format!("/Root 10 0 R /Info 6 0 R /Encrypt 7 0 R /ID [{id} {id}]"),
    );
    let document = open(&bytes, USER).expect("the user password opens it");
    let catalog = document.catalog().expect("a catalog");
    let metadata = document.get_key(&catalog, "Metadata");
    let stream = metadata.as_stream().expect("the metadata stream");
    assert_eq!(
        document.decoded_stream_data(stream).expect("it decodes")[..],
        packet[..]
    );
}

/// A trailer whose entries lead nowhere: each of the four a reader follows, in a ring, in a chain
/// longer than any reader follows, and under a generation no object has. An encrypted file so
/// damaged is refused with a reason or opened, and one opened is read and written again without
/// a value being made up: what no reference leads to is no identifier.
#[test]
fn a_trailer_of_rings_and_long_chains_is_answered() {
    use std::fmt::Write as _;
    let built = older_document(REVISION_3, 2, "", (Method::Rc4, Method::Rc4));
    let id = hex_string(&ID0);
    let mut objects: Vec<(u32, Vec<u8>)> = vec![
        (8, b"9 0 R".to_vec()),
        (9, b"8 0 R".to_vec()),
        (10, b"[8 0 R 10 0 R]".to_vec()),
    ];
    for number in 100..400_u32 {
        objects.push((
            number,
            format!("{} 0 R", number.saturating_add(1)).into_bytes(),
        ));
    }
    let sound = [
        ("Root", "1 0 R".to_owned()),
        ("Info", "6 0 R".to_owned()),
        ("Encrypt", "7 0 R".to_owned()),
        ("ID", format!("[{id} {id}]")),
    ];
    for (broken, _) in &sound {
        for value in ["8 0 R", "100 0 R", "10 0 R", "1 70000 R"] {
            let mut trailer = String::new();
            for (key, whole) in &sound {
                let stated = if key == broken { value } else { whole };
                let _ = write!(trailer, "/{key} {stated} ");
            }
            let bytes = updated_by_hand(&built.bytes, &objects, &trailer);
            let opened = open(&bytes, USER);
            // The parser reads a reference to a generation no object has as §7.3.10's null, and
            // §7.3.7 has an entry whose value is null be no entry: the update's trailer states no
            // such entry, and the one of the section it updates stands.
            if matches!(*broken, "Encrypt" | "ID") && value == "1 70000 R" {
                let document = opened.expect("what the earlier section states opens it");
                assert_eq!(title(&document), TITLE);
                continue;
            }
            // The identifier is part of Algorithm 2's key and the encryption dictionary is all of
            // it, so without either the password is never the right one.
            if matches!(*broken, "Encrypt" | "ID") {
                let refused = opened.err();
                assert!(refused.is_some(), "{broken} {value}");
                continue;
            }
            // A catalog that is not there is a refusal or a repair; what opens can be saved.
            let Ok(document) = opened else { continue };
            assert_eq!(
                pdf_syntax::serialize::permanent_identifier(&document).as_deref(),
                Some(&ID0[..]),
                "{broken} {value}"
            );
            let one =
                std::collections::BTreeMap::from([(ObjectId::new(500, 0), Object::Integer(1))]);
            if let Ok(saved) = pdf_syntax::write::incremental_update(&document, &one) {
                assert!(open(&saved, USER).is_ok(), "{broken} {value}");
            }
        }
    }
}

/// `bytes`, an encrypted fixture, whose encryption dictionary states the string at each of `keys`
/// by a reference: to object 10, 11 and so on.
fn with_strings_by_reference(bytes: &[u8], keys: &[&str]) -> Vec<u8> {
    let start = bytes
        .windows(8)
        .position(|window| window == b"\n7 0 obj")
        .expect("object 7 is the encryption dictionary");
    let dictionary = String::from_utf8_lossy(&bytes[start..]).into_owned();
    let (_, dictionary) = dictionary.split_once("obj\n").expect("its body");
    let (dictionary, _) = dictionary.split_once("\nendobj").expect("its end");
    let mut dictionary = dictionary.to_owned();
    let mut objects = Vec::new();
    for (number, key) in (10..).zip(keys) {
        let name = format!("/{key} <");
        let at = dictionary.find(&name).expect("the entry is there") + name.len() - 1;
        let end = at + dictionary[at..].find('>').expect("a hex string") + 1;
        objects.push((number, dictionary.as_bytes()[at..end].to_vec()));
        dictionary.replace_range(at..end, &format!("{number} 0 R"));
    }
    objects.push((7, dictionary.into_bytes()));
    let id = hex_string(&ID0);
    updated_by_hand(
        bytes,
        &objects,
        &format!("/Root 1 0 R /Info 6 0 R /Encrypt 7 0 R /ID [{id} {id}]"),
    )
}

/// §7.6.2 encrypts no "strings in an Encrypt dictionary", and has them "be direct objects". A file
/// that states one through a reference made its key of that string as it is written, so a whole copy
/// that keeps the file's encryption states the same one: both passwords open it.
#[test]
fn a_copy_of_a_file_whose_key_strings_are_objects_of_their_own_opens() {
    let aes = aesv2_filters("StdCF", "StdCF");
    let of_4 = older_document(REVISION_4, 4, &aes, (Method::Aes128, Method::Aes128)).bytes;
    let of_6 = revision_6_document(USER, OWNER, -3904);
    for (revision, bytes, keys) in [
        (4, &of_4, &["O"][..]),
        (4, &of_4, &["O", "U"]),
        (6, &of_6, &["U"]),
        (6, &of_6, &["O", "U", "OE", "UE", "Perms"]),
    ] {
        let stated = with_strings_by_reference(bytes, keys);
        let copy = copied(&stated).expect("the copy is made");
        for password in [USER, OWNER] {
            let opened = open(&copy, password)
                .unwrap_or_else(|error| panic!("revision {revision} {keys:?} {password}: {error}"));
            assert_eq!(title(&opened), TITLE);
            assert_eq!(page_content(&opened), CONTENT);
            assert!(opened.unbound_permissions().is_none(), "{keys:?}");
        }
    }
}

/// The key is made of such a string, so an update that would write another over it is refused: no
/// reader could open what it left.
#[test]
fn an_update_over_a_string_the_key_is_made_of_is_refused() {
    let bytes = with_strings_by_reference(&revision_6_document(USER, OWNER, -3904), &["U"]);
    let document = open(&bytes, USER).expect("it opens");
    let write = |value: Object| {
        pdf_syntax::write::incremental_update(
            &document,
            &std::collections::BTreeMap::from([(ObjectId::new(10, 0), value)]),
        )
    };
    assert!(write(Object::String(b"typed"[..].into())).is_err());
    let same = write(document.get(ObjectId::new(10, 0))).expect("the same string");
    assert_eq!(title(&open(&same, USER).expect("it opens")), TITLE);
}

/// §7.6.2 exempts "[t]he values for the ID entry in the trailer", and a stream or a dictionary that a
/// damaged or hostile `/ID` names is none. At revision 6 the key needs no identifier (Algorithm 2.A),
/// so the file opens, and the object is decrypted and written as any other is.
#[test]
fn what_a_wrong_identifier_names_is_enciphered_as_any_object_is() {
    let whole = revision_6_document(USER, OWNER, -3904);
    let secret = b"what the person typed";
    for entry in ["4 0 R", "[4 0 R 4 0 R]", "8 0 R"] {
        let bytes = updated_by_hand(
            &whole,
            &[(8, b"4 0 R".to_vec())],
            &format!("/Root 1 0 R /Info 6 0 R /Encrypt 7 0 R /ID {entry}"),
        );
        let document = open(&bytes, USER).expect("it opens");
        assert_eq!(page_content(&document), CONTENT, "/ID {entry}");
        let mut field = pdf_syntax::Dictionary::new();
        field.insert(
            pdf_syntax::Name::new(&b"V"[..]),
            Object::String(secret[..].into()),
        );
        let written = std::collections::BTreeMap::from([(
            ObjectId::new(4, 0),
            Object::Dictionary(field.clone()),
        )]);
        let saved = pdf_syntax::write::incremental_update(&document, &written).expect("it saves");
        assert!(
            !saved.windows(secret.len()).any(|window| window == secret),
            "/ID {entry}: the value is in the file as it was typed"
        );
        let again = open(&saved, USER).expect("it opens again");
        assert_eq!(
            again.get(ObjectId::new(4, 0)),
            Object::Dictionary(field),
            "/ID {entry}"
        );
    }
}

/// An identifier that is an object of its own and becomes another value in an update is that value to
/// whoever reads the update, whose trailer states the identifier itself.
#[test]
fn an_object_that_was_the_identifier_is_enciphered_when_it_is_written_again() {
    let id = hex_string(&ID0);
    let bytes = updated_by_hand(
        &revision_6_document(USER, OWNER, -3904),
        &[
            (8, format!("[{id} 9 0 R]").into_bytes()),
            (9, id.clone().into_bytes()),
        ],
        "/Root 1 0 R /Info 6 0 R /Encrypt 7 0 R /ID 8 0 R",
    );
    let document = open(&bytes, USER).expect("it opens");
    let secret = b"what the person typed";
    let value = Object::String(secret[..].into());
    let written = [8, 9].map(|number| (ObjectId::new(number, 0), value.clone()));
    let saved =
        pdf_syntax::write::incremental_update(&document, &written.into()).expect("it saves");
    assert!(!saved.windows(secret.len()).any(|window| window == secret));
    let again = open(&saved, USER).expect("it opens again");
    assert_eq!(again.get(ObjectId::new(8, 0)), value);
    assert_eq!(again.get(ObjectId::new(9, 0)), value);
    assert_eq!(
        pdf_syntax::serialize::permanent_identifier(&again).as_deref(),
        Some(&ID0[..])
    );
}
