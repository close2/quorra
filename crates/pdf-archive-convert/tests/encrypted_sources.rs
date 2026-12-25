//! The archive conversion of an AES-256 and an RC4 source, read back page by page: the
//! conversion's half of `pdf-transform`'s `tests/encrypted_sources.rs`, over the same fixtures
//! (ADR 5725).
//!
//! A [`pdf_syntax::Document`] holds every stream decrypted (ISO 32000-2 §7.6.2), so what the
//! conversion carries is plaintext under a dictionary the source wrote for ciphertext: §7.3.8.2's
//! `/Length` counted ciphertext, §7.4.10's `/Crypt` stage names an entry of the *source's* `/CF`
//! (ADR 3685), and a stream the source's decryption refused is held empty by the reader and is
//! refused by name rather than written empty (ADR 3685). The conversion writes no encrypted file:
//! ISO 19005-4 section 6.1.3 forbids encryption, so it is never asked to protect its output.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::collections::BTreeMap;

use pdf_archive::{Flavour, Target};
use pdf_archive_convert::{ArchivePlan, Authorisations, Clock, Converted, FormAnswers};
use pdf_transform::tool::ToolOutputs;
use pdf_transform::{Budget, MemorySinks, Policy, Refusal, Source};

#[path = "../../pdf-transform/tests/encrypted_sources/shared.rs"]
mod shared;
use shared::{
    FIRST, SECOND, every_stream_is_written_as_stated, read, texts, two_pages, under_aes, under_rc4,
    under_rc4_stating, with_own_crypt_filter,
};

/// A conversion to PDF/A-4. ISO 19005-4 section 6.1.3 forbids encryption, so the conversion of an
/// encrypted source is a loss somebody has to authorise.
fn plan() -> ArchivePlan {
    ArchivePlan {
        source: 0,
        names: "out.pdf".parse().expect("a pattern"),
        target: Target::Four(Flavour::Plain),
        authorised: Authorisations {
            encryption: true,
            ..Authorisations::default()
        },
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
        source_modified: None,
        envelope: None,
    }
}

/// Converts `source` into `sinks`.
fn convert(source: &[u8], sinks: &MemorySinks) -> Result<Converted, Refusal> {
    let source = Source::new(source.to_vec());
    pdf_archive_convert::convert(
        &plan(),
        &[&source],
        sinks,
        &Policy::default(),
        &Budget::default(),
    )
}

/// Converts `source` and checks the one output: it shows both pages' text, it is clear, nothing
/// was repaired on reading it back, and every stream is written as stated. The pages are not
/// compared as drawn: the conversion embeds a substitute for the fixtures' unembedded Helvetica.
fn check(source: &[u8]) {
    let sinks = MemorySinks::new();
    let converted = convert(source, &sinks).unwrap_or_else(|refusal| panic!("{refusal}"));
    let outputs = sinks.into_outputs();
    assert_eq!(
        outputs.len(),
        1,
        "the outputs, after {:?}",
        converted.report
    );
    let (name, bytes) = &outputs[0];
    assert_eq!(texts(bytes), [FIRST, SECOND], "{name}: the pages' text");
    let document = read(bytes);
    assert!(!document.is_encrypted(), "{name}");
    assert!(
        document.repairs().is_empty(),
        "{name}: read back with repairs {:?}",
        document.repairs()
    );
    every_stream_is_written_as_stated(&"Archive", name, &document);
}

/// ISO 32000-2 §7.3.8.2: "Every stream dictionary shall have a Length entry that indicates how
/// many bytes of the PDF file are used for the stream's data". An AES-256 source's streams are
/// held decrypted (§7.6.2), sixteen bytes of initialisation vector and the padding shorter than
/// its `/Length`; the conversion writes them under a `/Length` that counts what it wrote.
#[test]
fn the_conversion_carries_an_aes_source_into_a_clear_file() {
    check(&under_aes());
}

/// The same from an RC4 source, whose ciphertext is as long as its plaintext: the route on which
/// a `/Length` copied from the source would happen to be right.
#[test]
fn the_conversion_carries_an_rc4_source_into_a_clear_file() {
    check(&under_rc4());
}

/// ISO 32000-2 §7.4.10: the `Crypt` filter "allows the document-level security handler (see 7.6,
/// "Encryption") to determine which algorithms should be used to decrypt the input data", and
/// Table 14's `/Name` "shall correspond to an entry in the CF entry of the encryption
/// dictionary". The data the conversion carries is already out of the source's crypt filter, and
/// the output has no `/CF`, so the stage goes.
#[test]
fn a_stream_s_own_crypt_filter_stays_with_its_source() {
    check(&with_own_crypt_filter(&under_aes()));
    check(&with_own_crypt_filter(&under_rc4()));
}

/// A stream §7.6's decryption refused is refused by name rather than carried empty.
///
/// Page one's content stream in an RC4 source states a `/Crypt` stage naming `/Secret`, which
/// Table 14's `/Name` "shall correspond to an entry in the CF entry of the encryption
/// dictionary": the source's `/CF` holds only `/StdCF`, so the reader holds the stream empty and
/// marks it, and writing it would replace the page's content with nothing. The same in a source
/// with no encryption dictionary at all. The conversion answers with the document's refusal —
/// [`Report::refused`] naming the source's object, nothing written — and not with a failure to
/// write (ADR 9102).
///
/// [`Report::refused`]: pdf_transform::Report::refused
#[test]
fn a_stream_whose_decryption_failed_is_refused_by_the_conversion() {
    let undecryptable = "/Filter [/Crypt] /DecodeParms [<< /Name /Secret >>] ";
    for source in [
        under_rc4_stating(undecryptable),
        two_pages(undecryptable, &|_, data| data.to_vec(), "", Vec::new()),
    ] {
        assert_eq!(
            texts(&source),
            ["", SECOND],
            "the plant: the reader holds page one's stream empty"
        );
        let sinks = MemorySinks::new();
        let converted = convert(&source, &sinks)
            .unwrap_or_else(|refusal| panic!("a refusal of the document, not {refusal}"));
        assert!(
            converted.report.outputs.is_empty(),
            "{:?}",
            converted.report
        );
        let [declined] = converted.report.refused.as_slice() else {
            panic!("one refusal: {:?}", converted.report.refused);
        };
        // Both fixtures number page one's content stream 4 0.
        assert!(
            declined.subject.starts_with("the source's object 4 0,")
                && declined.subject.contains("decryption refused"),
            "the refusal names the stream: {declined:?}"
        );
        assert!(
            declined.detail.contains("no file is written"),
            "{declined:?}"
        );
        assert!(sinks.into_outputs().is_empty(), "nothing reaches the sink");
    }
}
