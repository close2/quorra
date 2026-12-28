//! The one-page PDF/A-4f file written around a file nobody can open (`doc/questions/A2750`, ADR
//! 10022).
//!
//! The expected values come from ISO 19005-4 Annex A (a level F file carries a file of any kind,
//! listed in `/EmbeddedFiles`), ISO 32000-2 §7.11.4 (the embedded stream's data are the file's
//! bytes) and §7.6.4.1 (a password the reader lacks), from FIPS 180-4's SHA-256, and from the
//! owner's answer: only where it is asked for, only at PDF/A-4f, and the document still needs a
//! person.
#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::collections::BTreeMap;
use std::time::{Duration, SystemTime};

use pdf_archive::{Flavour, Level, Target};
use pdf_archive_convert::{
    ArchivePlan, Authorisations, Clock, Converted, Envelope, FormAnswers, MOST_ENCLOSED_BYTES,
    Unconvertible,
};
use pdf_syntax::object::Object;
use pdf_syntax::{Document, Limits};
use pdf_transform::tool::ToolOutputs;
use pdf_transform::{Budget, Exit, MemorySinks, Policy, Refusal, Source};
use sha2::{Digest as _, Sha256};

const FOUR_F: Target = Target::Four(Flavour::F);

/// A conversion of `bytes`, which arrived as `file_name`, with the envelope asked for or not.
fn convert(
    bytes: &[u8],
    target: Target,
    file_name: Option<&str>,
) -> (Result<Converted, Refusal>, Option<Vec<u8>>) {
    convert_source(&Source::new(bytes.to_vec()), target, file_name)
}

/// [`convert`] of a source already made.
fn convert_source(
    source: &Source,
    target: Target,
    file_name: Option<&str>,
) -> (Result<Converted, Refusal>, Option<Vec<u8>>) {
    convert_dated(source, target, (file_name, None))
}

/// [`convert_source`] of a file whose file system says when it was last written.
fn convert_dated(
    source: &Source,
    target: Target,
    (file_name, source_modified): (Option<&str>, Option<SystemTime>),
) -> (Result<Converted, Refusal>, Option<Vec<u8>>) {
    let plan = ArchivePlan {
        source: 0,
        names: "out.pdf".parse().expect("a pattern"),
        target,
        authorised: Authorisations::default(),
        profile: None,
        press: None,
        substitute_fonts: true,
        supplied_fonts: BTreeMap::new(),
        cjk_pack: None,
        lgc_pack: None,
        departures: Vec::new(),
        claim_conformance: false,
        forms: FormAnswers::default(),
        derivations: Vec::new(),
        supplies: Vec::new(),
        preservations: Vec::new(),
        annotation_flags: None,
        stopped: pdf_archive_convert::SiteAnswers::default(),
        resolutions: Vec::new(),
        tool_outputs: ToolOutputs::new(),
        external_data: BTreeMap::new(),
        clock: Clock::System,
        source_modified,
        envelope: file_name.map(|name| Envelope {
            file_name: name.to_owned(),
        }),
    };
    let sinks = MemorySinks::new();
    let converted = pdf_archive_convert::convert(
        &plan,
        &[source],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    );
    (
        converted,
        sinks.into_outputs().pop().map(|(_, bytes)| bytes),
    )
}

/// A PDF file of one page, or of none, in the clear.
fn a_document(pages: usize) -> Vec<u8> {
    let kids = if pages == 0 { "" } else { "3 0 R" };
    format!(
        "%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages \
         /Kids [{kids}] /Count {pages} >>\nendobj\n{}trailer\n<< /Root 1 0 R /Size 4 >>\n%%EOF\n",
        if pages == 0 {
            ""
        } else {
            "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> \
             >>\nendobj\n"
        }
    )
    .into_bytes()
}

/// [`a_document`] whose page tree counts five pages and names one, and which ends before that one: a
/// file cut short on its way.
fn five_pages_stated_and_none_held() -> Vec<u8> {
    String::from_utf8(a_document(0))
        .expect("ASCII")
        .replace("/Kids [] /Count 0", "/Kids [3 0 R] /Count 5")
        .into_bytes()
}

/// [`a_document`] of one page, encrypted under a user password.
fn under_a_password() -> Vec<u8> {
    use pdf_syntax::serialize::{Assembly, Form, Options};
    let source = Document::open_with_limits(a_document(1), Limits::DEFAULT).expect("it opens");
    let mut assembly = Assembly::new(vec![&source]);
    let root = assembly
        .copy(0, pdf_syntax::object::ObjectId::new(1, 0))
        .expect("it copies");
    for number in 2..=3 {
        assembly
            .copy(0, pdf_syntax::object::ObjectId::new(number, 0))
            .expect("it copies");
    }
    assembly.set_root(root);
    let mut protection = pdf_syntax::Protection::owner_only("owner");
    protection.user_password = "reader";
    let mut out = Vec::new();
    pdf_syntax::serialize_encrypted(
        &assembly,
        pdf_syntax::Version { major: 1, minor: 7 },
        Options::new(Form::Table),
        &protection,
        &mut pdf_syntax::SystemEntropy,
        &mut out,
    )
    .expect("it is encrypted");
    out
}

/// [`a_document`] of one page whose trailer names the encryption dictionary `encrypt`.
fn encrypted_by(encrypt: &str) -> Vec<u8> {
    let plain = String::from_utf8(a_document(1)).expect("ASCII");
    let trailer = plain.rfind("<< /Root").expect("the trailer");
    let (before, after) = plain.split_at(trailer);
    let after = after.strip_prefix("<<").expect("a dictionary");
    format!("{before}<< /ID [(first) (first)] /Encrypt {encrypt}{after}").into_bytes()
}

/// [`a_document`] of one page encrypted to a recipient whose certificate nobody gives (§7.6.5).
fn for_a_certificate() -> Vec<u8> {
    encrypted_by(
        "<< /Filter /Adobe.PubSec /SubFilter /adbe.pkcs7.s4 /V 2 /Length 128 /Recipients [<3000>] >>",
    )
}

/// [`a_document`] of one page encrypted by a security handler ISO 32000-2 does not define.
fn by_an_unknown_method() -> Vec<u8> {
    encrypted_by("<< /Filter /Example.Handler /V 1 >>")
}

/// A header and no object: the reader has no list of pages to look at, nor a page to find.
fn no_object_after_the_header() -> Vec<u8> {
    let mut broken = b"%PDF-1.7\n".to_vec();
    broken.extend_from_slice(NO_PDF);
    broken
}

/// A catalog whose `/Pages` names an object the file does not hold, and no page anywhere in it.
fn no_page_tree() -> Vec<u8> {
    b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 9 0 R >>\nendobj\n\
      trailer\n<< /Root 1 0 R /Size 2 >>\n%%EOF\n"
        .to_vec()
}

/// A word-processing file's first bytes and a few that would end a PDF stream early: whatever the
/// file holds, the envelope holds the same.
const NO_PDF: &[u8] = b"PK\x03\x04 endstream endobj %%EOF \x00\xff\r\n";

/// The one file an envelope carries: its `/UF`, its `/AFRelationship` and its bytes.
fn carried(output: &[u8]) -> (String, String, Vec<u8>) {
    let held = Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("it opens");
    let files = pdf_model::attachment::attachments(&held);
    let [file] = files.as_slice() else {
        panic!("one file: {}", files.len());
    };
    let catalog = held.catalog().expect("a catalog");
    let associated = held.get_key(&catalog, "AF");
    let [specification] = associated.as_array().expect("/AF") else {
        panic!("one associated file");
    };
    let specification = held.resolve(specification);
    let specification = specification.as_dict().expect("a file specification");
    let embedded = held.get_key(specification, "EF");
    let Object::Stream(stream) = held.get_key(embedded.as_dict().expect("/EF"), "F") else {
        panic!("an embedded file stream");
    };
    (
        file.name.clone(),
        held.get_key(specification, "AFRelationship")
            .as_name()
            .map_or_default(|name| String::from_utf8_lossy(name.as_bytes()).into_owned()),
        held.decoded_stream_data(&stream)
            .expect("it decodes")
            .to_vec(),
    )
}

/// The text of the page, without its line ends.
fn page_text(output: &[u8]) -> String {
    let held = Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("it opens");
    let pages = pdf_model::Pages::new(&held).every();
    let [Some(page)] = pages.as_slice() else {
        panic!("one page: {}", pages.len());
    };
    pdf_model::content::interpret(&held, page)
        .text
        .split_whitespace()
        .collect()
}

/// Both renderings of the report say that the file needs a person, the text on its first line.
fn asks_for_a_person(converted: &Converted) {
    assert!(
        converted
            .conversion
            .render()
            .starts_with("NOT CONVERTED, AND IT NEEDS A PERSON"),
        "{}",
        converted.conversion.render()
    );
    assert!(
        converted
            .to_json()
            .render()
            .replace(' ', "")
            .contains("\"needs_a_person\":true"),
    );
}

#[test]
fn each_kind_is_given_one_page_of_facts_with_the_file_inside() {
    for (bytes, why, sentence) in [
        (
            under_a_password(),
            Unconvertible::PasswordRequired,
            "no password that opens it was given",
        ),
        (
            for_a_certificate(),
            Unconvertible::CertificateRequired,
            "It is a PDF file encrypted for the holders of certain certificates",
        ),
        (
            by_an_unknown_method(),
            Unconvertible::EncryptionNotKnown,
            "It is a PDF file encrypted by a method this program does not know",
        ),
        (
            no_object_after_the_header(),
            Unconvertible::PagesUnreadable,
            "It is a PDF file so damaged that no list of its pages could be read",
        ),
        (
            no_page_tree(),
            Unconvertible::PagesUnreadable,
            "It is a PDF file so damaged that no list of its pages could be read",
        ),
        (NO_PDF.to_vec(), Unconvertible::NotAPdf, "It is no PDF file"),
        (
            a_document(0),
            Unconvertible::NoPage { stated: None },
            "It is a PDF file that holds no page",
        ),
        (
            five_pages_stated_and_none_held(),
            Unconvertible::NoPage { stated: Some(5) },
            "It is a PDF file that states pages, and none of them could be found in it. What it \
             needs: A person, to ask the sender for the same file again",
        ),
    ] {
        let (converted, output) = convert(&bytes, FOUR_F, Some("letter (2).pdf"));
        let converted = converted.unwrap_or_else(|error| panic!("{why:?}: {error}"));
        let output = output.expect("the envelope is written");
        if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
            let path = std::path::Path::new(&directory).join(format!("envelope-{why:?}.pdf"));
            std::fs::write(path, &output).expect("the artifact is written");
        }
        let held = Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("it opens");
        let report = pdf_archive::check(&held, FOUR_F);
        assert_eq!(
            report.verdict(),
            pdf_archive::Verdict::Conforms,
            "{why:?}: {}",
            report.render()
        );
        assert_eq!(
            carried(&output),
            (
                "letter (2).pdf".to_owned(),
                "Source".to_owned(),
                bytes.clone()
            ),
            "{why:?}"
        );
        let digest = Sha256::digest(&bytes)
            .iter()
            .fold(String::new(), |out, byte| format!("{out}{byte:02x}"));
        let text = page_text(&output);
        for fact in [
            "A file that could not be opened".to_owned(),
            "File name: letter (2).pdf".to_owned(),
            format!("Size: {} bytes", bytes.len()),
            format!("SHA-256: {digest}"),
            sentence.to_owned(),
        ] {
            let fact: String = fact.split_whitespace().collect();
            assert!(text.contains(&fact), "{why:?}: {fact}: {text}");
        }
        assert_eq!(
            text.contains("thereisnothinginittoshow"),
            why == Unconvertible::NoPage { stated: None },
            "{why:?}: only a file stating no page is said to hold nothing: {text}"
        );
        // It is no converted document, in the status, the seam's report and the converter's own.
        assert_eq!(converted.report.exit(false, true), Exit::Partial, "{why:?}");
        let [declined] = converted.report.refused.as_slice() else {
            panic!("{why:?}: {:?}", converted.report.refused);
        };
        assert!(declined.detail.contains("needs a person"), "{declined:?}");
        // How many pages the file states is the report's to say; the page keeps to its fixed words.
        assert_eq!(
            declined.detail.contains("5 pages"),
            why == Unconvertible::NoPage { stated: Some(5) },
            "{declined:?}"
        );
        let enveloped = converted.conversion.enveloped.as_ref().expect("said");
        assert_eq!((enveloped.why, &enveloped.sha256), (why, &digest));
        asks_for_a_person(&converted);
    }
}

/// ISO 32000-2 Table 45 requires a `/ModDate` of an associated file's stream, "the latest modification
/// date of the source file" by §14.13.2. The file inside is the source file whole, and its file
/// system is who says when it was last written (ADR 10287).
///
/// The page keeps to what is computed from the bytes and their name (`doc/scope-ratifications.md`), and
/// no date is made up where nobody states one.
#[test]
fn the_file_inside_is_dated_by_the_file_system_it_came_from() {
    let written = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    for bytes in [under_a_password(), NO_PDF.to_vec(), a_document(0)] {
        for (known, date, said) in [
            (
                Some(written),
                pdf_syntax::Date::parse("D:20231114221320Z"),
                "last written 2023-11-14T22:13:20Z by its file system",
            ),
            (None, None, "when it was last written not known"),
        ] {
            let source = Source::new(bytes.clone());
            let (converted, output) = convert_dated(&source, FOUR_F, (Some("a.pdf"), known));
            let converted = converted.expect("an envelope");
            let output = output.expect("the envelope is written");
            let held = Document::open_with_limits(output.clone(), Limits::DEFAULT);
            let held = held.expect("it opens");
            let catalog = held.catalog().expect("a catalog");
            let files = pdf_model::attachment::associated(&held, &catalog);
            let [file] = files.as_slice() else {
                panic!("one associated file: {files:?}");
            };
            let stated = file.modified.as_deref().and_then(pdf_syntax::Date::parse);
            assert_eq!(stated, date);
            let report = converted.conversion.render();
            assert!(report.contains(said), "{said}: {report}");
            assert!(!page_text(&output).contains("2023"));
        }
    }
}

/// Without the answer the three are refused as they are under every shipped profile, and a file of
/// no page is refused rather than archived as nothing (`doc/questions/A775`).
#[test]
fn nothing_is_written_where_no_envelope_was_asked_for() {
    for (bytes, exit) in [
        (under_a_password(), Exit::PasswordNeeded),
        (NO_PDF.to_vec(), Exit::Error),
        (a_document(0), Exit::Refused),
    ] {
        for target in [FOUR_F, Target::Two(Level::B)] {
            let (converted, output) = convert(&bytes, target, None);
            let refusal = converted.expect_err("refused");
            assert_eq!(refusal.exit(), exit, "{refusal}");
            assert!(output.is_none());
        }
    }
    for shipped in pdf_archive_convert::profiles::SHIPPED {
        for target in [FOUR_F, Target::Two(Level::B)] {
            let read = pdf_archive_convert::profiles::Contribution::read(shipped.text, target)
                .expect("a shipped profile reads");
            assert!(!read.envelope, "{} takes no envelope", shipped.name);
        }
    }
}

/// A list opens the document by the line that holds its password and the conversion says which; one
/// that opens nothing is counted in the refusal and in the report beside an envelope, and the
/// envelope's page keeps to its fixed words (`doc/questions/A2797`, ADR 10238).
#[test]
fn a_list_of_passwords_is_said_by_its_line_or_by_how_many_were_tried() {
    let listed = |text: &str| {
        let list = pdf_transform::passwords::PasswordList::read(text.as_bytes().to_vec());
        Source::with_passwords(under_a_password(), list.expect("a list"))
    };
    let (converted, _) = convert_source(&listed("no\n\nreader\n"), FOUR_F, Some("a.pdf"));
    let converted = converted.expect("the third line opens it");
    assert!(converted.conversion.enveloped.is_none(), "it was opened");
    assert_eq!(converted.conversion.opened_by_line, Some(3));
    assert!(
        converted
            .conversion
            .render()
            .contains("on line 3 of the list opened it"),
        "{}",
        converted.conversion.render()
    );

    let shut = "no\n\nneither\n";
    let (refused, output) = convert_source(&listed(shut), FOUR_F, None);
    let refused = refused.expect_err("no line opens it").to_string();
    assert!(
        refused.contains("none of the 2 in the list opens it"),
        "{refused}"
    );
    assert!(
        !refused.contains("neither") && output.is_none(),
        "{refused}"
    );

    let (enveloped, output) = convert_source(&listed(shut), FOUR_F, Some("a.pdf"));
    let enveloped = enveloped.expect("an envelope");
    assert_eq!(enveloped.conversion.opened_by_line, None);
    let [declined] = enveloped.report.refused.as_slice() else {
        panic!("{:?}", enveloped.report.refused);
    };
    assert!(
        declined
            .detail
            .contains("none of the 2 in the list opens it"),
        "{declined:?}"
    );
    let text = page_text(&output.expect("the envelope is written"));
    let (alone, plain) = convert(&under_a_password(), FOUR_F, Some("a.pdf"));
    assert!(alone.is_ok());
    let plain = page_text(&plain.expect("the envelope is written"));
    // Each run encrypts the document anew, so the two pages differ in the digest they state.
    let words = |text: &str| text.split("SHA-256:").next().map(str::to_owned);
    assert_eq!(words(&text), words(&plain), "the page says no count");
}

/// ISO 19005-2 section 6.8 admits an embedded file only where it is PDF/A itself, and ISO 19005-4
/// section 6.9 at the plain level the same, so the envelope is refused by name at every other
/// target, beside the document's own refusal and at its status.
#[test]
fn at_another_target_the_envelope_is_refused_by_name() {
    for target in [
        Target::Two(Level::B),
        Target::Two(Level::U),
        Target::Two(Level::A),
        Target::Four(Flavour::Plain),
        Target::Four(Flavour::E),
    ] {
        let (converted, output) = convert(&under_a_password(), target, Some("letter.pdf"));
        let refusal = converted.expect_err("refused");
        let said = refusal.to_string();
        assert!(
            said.contains("password") && said.contains("only PDF/A-4f"),
            "{target}: {said}"
        );
        assert_eq!(refusal.exit(), Exit::PasswordNeeded);
        assert_eq!(
            refusal.unopened().map(|(_, why)| why.name()),
            Some("password-required")
        );
        assert!(output.is_none(), "{target}");
    }
}

/// Each kind's sentence is on its own page and on no other's (`doc/questions/A2783`).
#[test]
fn a_kind_is_said_in_words_no_other_kind_has() {
    let pages: Vec<String> = [
        under_a_password(),
        for_a_certificate(),
        by_an_unknown_method(),
        no_object_after_the_header(),
        NO_PDF.to_vec(),
        a_document(0),
        five_pages_stated_and_none_held(),
    ]
    .iter()
    .map(|bytes| {
        let text = page_text(
            &convert(bytes, FOUR_F, Some("letter.pdf"))
                .1
                .expect("written"),
        );
        let why = text.find("Whyitwasnotopened:").expect("the page says why");
        text[why..].to_owned()
    })
    .collect();
    for (at, page) in pages.iter().enumerate() {
        assert_eq!(
            pages.iter().filter(|other| *other == page).count(),
            1,
            "{at}: {page}"
        );
    }
}

/// A file this reader stopped at for a bound of its own, and one whose certificate and key the caller gave
/// and cannot be used, are no such files: neither says that the file cannot be opened.
#[test]
fn a_file_refused_for_a_bound_of_this_reader_is_given_no_envelope() {
    let refused = || Refusal::Unopenable {
        at: 0,
        error: pdf_syntax::SyntaxError::LimitExceeded {
            at: 0,
            limit: "max_objects",
        },
    };
    assert_eq!(
        refused().unopened(),
        Some((0, pdf_transform::Unopened::OverBudget))
    );
    // §7.6.4.4.8 hashes 48 bytes of /U with each password; past 4 KiB a list is not tried. The bound is
    // this reader's, so the refusal is no word about the method.
    let long = "<00>".replace("00", &"00".repeat(5000));
    let bytes = encrypted_by(&format!(
        "<< /Filter /Standard /V 1 /R 2 /P -4 /O {long} /U {long} >>"
    ));
    let list = pdf_transform::passwords::PasswordList::read(b"one\ntwo\n".to_vec());
    let source = Source::with_passwords(bytes, list.expect("a list"));
    let (converted, output) = convert_source(&source, FOUR_F, Some("letter.pdf"));
    let refusal = converted.expect_err("refused");
    assert_eq!(
        refusal.unopened(),
        Some((0, pdf_transform::Unopened::OverBudget)),
        "{refusal}"
    );
    assert!(!matches!(refusal, Refusal::NoEnvelope { .. }), "{refusal}");
    assert!(output.is_none());
}

/// The name is the sender's. It is cleaned as an attachment's is before it names a file, and the
/// page spells what is outside ASCII instead of choosing glyphs for it.
#[test]
fn a_name_is_cleaned_before_it_is_written() {
    let (converted, output) = convert(NO_PDF, FOUR_F, Some("../a\u{202E}b/Grüße.doc"));
    converted.expect("an envelope");
    let output = output.expect("written");
    let (name, _, _) = carried(&output);
    assert_eq!(name, ".._a_b_Grüße.doc");
    let text = page_text(&output);
    assert!(
        text.contains("Filename:.._a_b_Gr<U+00FC><U+00DF>e.doc"),
        "{text}"
    );
    let (converted, output) = convert(NO_PDF, FOUR_F, Some(&"a".repeat(255)));
    converted.expect("the longest name a file system admits still leaves one page");
    assert!(output.is_some());
}

/// NTFS and exFAT admit a name of 255 units of UTF-16, so 104 characters of Japanese are an ordinary
/// name, whatever they are in bytes. A longer name is no reason to leave the file without its
/// envelope: its beginning and its extension are written, and the page says that it was cut.
#[test]
fn a_long_name_is_written_whole_or_cut_and_said_to_be() {
    let named = |name: &str| {
        let (converted, output) = convert(NO_PDF, FOUR_F, Some(name));
        let enveloped = converted
            .unwrap_or_else(|error| panic!("{error}"))
            .conversion
            .enveloped
            .expect("said");
        let output = output.expect("written");
        let (carried, _, bytes) = carried(&output);
        assert_eq!(bytes, NO_PDF);
        assert_eq!(carried, enveloped.file_name);
        (carried, enveloped.file_name_cut_from, page_text(&output))
    };
    for whole in [
        format!("{}.pdf", "\u{66F8}".repeat(100)),
        format!("{}.pdf", "\u{66F8}".repeat(251)),
    ] {
        let (carried, cut, text) = named(&whole);
        assert_eq!((&carried, cut), (&whole, None));
        assert!(!text.contains("thenameislonger"), "{text}");
    }
    for (character, kept, extension) in [
        ("\u{66F8}", 251, ".pdf"),
        // Two units each, of which a cut leaves whole ones: 251 units hold 125.
        ("\u{20BB7}", 125, ".pdf"),
        ("a", 255, ""),
    ] {
        let (carried, cut, text) = named(&format!("{}{extension}", character.repeat(10_000)));
        assert_eq!(carried, format!("{}{extension}", character.repeat(kept)));
        assert_eq!(cut, Some(10_000 + extension.len()));
        assert!(text.contains("(thenameislonger,andiscuthere)"), "{text}");
    }
}

/// `CLAUDE.md` principle 3: the size is asked before the bytes are.
#[test]
fn a_file_past_the_bound_is_refused_without_being_read() {
    let at = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("past-the-envelope.bin");
    let file = std::fs::File::create(&at).expect("a file");
    // Sparse: it occupies no such room, and reading it would.
    file.set_len(u64::try_from(MOST_ENCLOSED_BYTES).expect("a length") + 1)
        .expect("a length");
    let source = Source::new(pdf_syntax::FileBytes::on_disk(&at).expect("it opens"));
    assert!(source.len() > MOST_ENCLOSED_BYTES);
    let (converted, output) = convert_source(&source, FOUR_F, Some("large.bin"));
    let _ = std::fs::remove_file(&at);
    let said = converted.expect_err("refused").to_string();
    assert!(said.contains("holds a file of at most"), "{said}");
    assert!(output.is_none());
}
