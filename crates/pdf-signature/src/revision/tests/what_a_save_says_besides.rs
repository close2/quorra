//! What a program that saves a certified document writes beside the change a person made: the date
//! of the last change (ISO 32000-2 §14.3.2, §14.3.3; `doc/questions/A2770`) and, with a security
//! store, the developer extension it uses (§7.12; `doc/questions/A2772`). Each is admitted alone,
//! and each test here also writes what somebody would hide behind it.

use super::super::Kind;
use super::what_a_change_was::{
    LEVELS, SECOND_VALUE, TIMESTAMP, after, compared, permitted, refused, refused_or_not_ranked,
};
use super::what_reads_otherwise::under_a_table_stream;
use super::*;

/// The information dictionary the signed revision states, but for its date.
const SAID: &str = "/Title (An order) /Author (Ada) /CreationDate (D:20260101000000Z)";

/// The catalog, with `more`.
fn catalog(more: &str) -> String {
    format!(
        "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> /AcroForm 8 0 R \
         /Metadata 9 0 R {more} >>"
    )
}

/// The field `Name`, showing nothing, with `more`.
fn field(more: &str) -> String {
    format!(
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /F 4 /Rect [0 0 9 9] /P 3 0 R {more} >>"
    )
}

/// The information dictionary dated `date`, with `more`.
fn information(date: &str, more: &str) -> String {
    format!("<< {SAID} /ModDate ({date}) {more} >>")
}

/// A metadata stream of `packet`, with `more` in its dictionary.
fn stream(packet: &str, more: &str) -> String {
    format!(
        "<< /Type /Metadata /Subtype /XML {more} /Length {} >>\nstream\n{packet}\nendstream",
        packet.len()
    )
}

/// A packet whose one description holds `properties`.
fn packet(properties: &str) -> String {
    format!(
        "<?xpacket begin=\"\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\
         <x:xmpmeta xmlns:x=\"adobe:ns:meta/\" x:xmptk=\"A 1\">\
         <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
         <rdf:Description rdf:about=\"\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" \
         xmlns:dc=\"http://purl.org/dc/elements/1.1/\">{properties}</rdf:Description></rdf:RDF>\
         </x:xmpmeta>  \n  <?xpacket end=\"w\"?>"
    )
}

/// The title every packet here states.
const TITLE: &str = "<dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">An order</rdf:li></rdf:Alt>\
                     </dc:title>";

/// The properties of the signed packet, both dates being `date`.
fn dated(date: &str) -> String {
    format!(
        "{TITLE}<xmp:ModifyDate>{date}</xmp:ModifyDate><xmp:MetadataDate>{date}</xmp:MetadataDate>"
    )
}

/// The signed file, `catalog` its catalog and `page` what its page states besides.
fn signed_under(catalog: &str, page: &str) -> Vec<u8> {
    signed_objects(
        &[
            catalog,
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            &format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [5 0 R 6 0 R] {page} >>"
            ),
            SIGNATURE,
            "<< /FT /Sig /T (Signature1) /V 4 0 R /Subtype /Widget >>",
            &field(""),
            &information("D:20260101000000Z", ""),
            "<< /Fields [5 0 R 6 0 R] /SigFlags 3 >>",
            &stream(&packet(&dated("2026-01-01T00:00:00Z")), ""),
        ],
        "/Info 7 0 R",
    )
}

/// [`signed_under`] with nothing more.
fn signed() -> Vec<u8> {
    signed_under(&catalog(""), "")
}

/// `bytes` after an update writing `objects` under a trailer naming object `info` as `/Info`.
fn then(mut bytes: Vec<u8>, objects: &[(u32, String)], info: u32) -> Vec<u8> {
    let objects: Vec<(u32, &str)> = objects
        .iter()
        .map(|(number, body)| (*number, body.as_str()))
        .collect();
    update_under(&mut bytes, &objects, &[], 1, &format!("/Info {info} 0 R"));
    bytes
}

/// The field filled in, which is what the person did.
fn filled() -> (u32, String) {
    (6, field("/V (Ada)"))
}

/// Asserts that a form filling and what `bytes` holds besides are permitted at levels 2 and 3 and
/// not at 1.
fn only_dates(case: &str, bytes: Vec<u8>) {
    println!("{case}");
    let comparison = compared(bytes);
    refused(&comparison, Modification::None);
    permitted(&comparison, Modification::FormFilling);
    permitted(&comparison, Modification::FormFillingAndAnnotation);
    assert!(
        comparison
            .kinds()
            .iter()
            .any(|(kind, _)| *kind == Kind::ModificationDate),
        "{case}: {:?}",
        comparison.kinds()
    );
}

/// Asserts that no level permits what `bytes` holds.
fn says_more(case: &str, bytes: Vec<u8>) {
    println!("{case}");
    let comparison = compared(bytes);
    for level in LEVELS {
        refused(&comparison, level);
    }
}

/// **A save that dates the document is the change the person made** (§14.3.3: "The date and time
/// the document was most recently modified"), in either place, in both, under the old object
/// numbers and under new ones.
#[test]
fn a_filled_form_that_is_dated_is_a_filled_form() {
    let info = information("D:20260202101500+02'00'", "");
    let metadata = stream(&packet(&dated("2026-02-02T10:15:00+02:00")), "");
    only_dates(
        "dictionary",
        then(signed(), &[filled(), (7, info.clone())], 7),
    );
    only_dates(
        "packet",
        then(signed(), &[filled(), (9, metadata.clone())], 7),
    );
    only_dates(
        "both",
        then(
            signed(),
            &[filled(), (7, info.clone()), (9, metadata.clone())],
            7,
        ),
    );
    let of_its_own = metadata.replace(
        &format!(
            "/Length {}",
            packet(&dated("2026-02-02T10:15:00+02:00")).len()
        ),
        "/Length 22 0 R",
    );
    let length = packet(&dated("2026-02-02T10:15:00+02:00")).len();
    let renamed = catalog("").replace("/Metadata 9 0 R", "/Metadata 21 0 R");
    only_dates(
        "under new numbers",
        then(
            signed(),
            &[
                (1, renamed),
                filled(),
                (20, info),
                (21, of_its_own),
                (22, length.to_string()),
            ],
            20,
        ),
    );
    // A signed revision with no information dictionary said nothing, and a date alone adds nothing.
    let mut bytes = String::from_utf8(signed()).expect("ascii");
    bytes = bytes.replace("/Info 7 0 R", "           ");
    only_dates(
        "the first dictionary",
        then(
            bytes.into_bytes(),
            &[filled(), (20, "<< /ModDate (D:2026) >>".to_owned())],
            20,
        ),
    );
}

/// The same where the update's own cross-reference stream is what names the dictionary (§7.5.8.2:
/// the stream's dictionary holds the trailer's entries).
#[test]
fn a_date_the_cross_reference_stream_names_is_a_date() {
    let info = information("D:20260202101500", "");
    let (_, field) = filled();
    let mut dated = signed();
    under_a_table_stream(&mut dated, &[(6, &field), (7, &info)], &[], "/Info 7 0 R");
    only_dates("under its number", dated);
    let mut renamed = signed();
    under_a_table_stream(
        &mut renamed,
        &[(6, &field), (20, &info)],
        &[],
        "/Info 20 0 R",
    );
    only_dates("under a new number", renamed);
}

/// A packet states what it states however it is written: other prefixes, a property as an attribute,
/// other padding, two descriptions of the one resource, and the name of another library.
#[test]
fn a_packet_written_another_way_states_the_same() {
    let whole = "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
                 xmlns:a=\"http://ns.adobe.com/xap/1.0/\">\n\
                 <rdf:Description rdf:about='' a:ModifyDate='2026-02-02' a:MetadataDate='2026'/>\n\
                 <rdf:Description xmlns:b=\"http://purl.org/dc/elements/1.1/\"><b:title><rdf:Alt>\n\
                 <rdf:li xml:lang=\"x-default\">An &#x6f;rder</rdf:li>\n</rdf:Alt></b:title>\
                 </rdf:Description></rdf:RDF>\n\n\n";
    let another = packet(&dated("2026-02-02")).replace("A 1", "B 2");
    for written in [whole, &another] {
        only_dates(
            written,
            then(signed(), &[filled(), (9, stream(written, ""))], 7),
        );
    }
}

/// **What the information dictionary says besides its date is what a reader shows of the document**,
/// and a date is a date.
#[test]
fn an_information_dictionary_that_says_anything_else_is_a_change() {
    let date = "D:20260202000000Z";
    let same = information(date, "");
    let cases = [
        ("another title", same.replace("An order", "Paid")),
        ("a title gone", same.replace("/Title (An order)", "")),
        ("a key more", information(date, "/Paid (yes)")),
        ("no date", format!("<< {SAID} >>")),
        ("a creation date", same.replace("20260101", "20250101")),
        ("words for a date", information("paid in full", "")),
        (
            "a date and words",
            information("D:20260202000000Z, paid", ""),
        ),
        ("an entry of nothing", format!("<< {SAID} /ModDate null >>")),
        ("a stream", stream(&packet(""), "")),
    ];
    for (case, dictionary) in cases {
        let named = [filled(), (7, dictionary.clone())];
        says_more(case, then(signed(), &named, 7));
        let renamed = [filled(), (20, dictionary)];
        says_more(case, then(signed(), &renamed, 20));
    }
    let elsewhere = [
        filled(),
        (7, format!("<< {SAID} /ModDate 20 0 R >>")),
        (20, "(paid in full)".to_owned()),
    ];
    says_more("a date somewhere else", then(signed(), &elsewhere, 7));
    // A dictionary the signed file already held for something else, now named by the trailer.
    says_more("the page", then(signed(), &[filled()], 3));
}

/// A dictionary the signed file also uses for something else says there what an update writes in it:
/// `/ModDate` is Table 45's entry of an embedded file too.
#[test]
fn what_a_document_also_uses_otherwise_is_not_only_dated() {
    let uses = [
        "/Names << /EmbeddedFiles << /Names [(a) << /EF << /F 30 0 R >> /Params 7 0 R >>] >> >>",
        "/PieceInfo 7 0 R",
        "/Beside 9 0 R",
    ];
    let info = (7, information("D:2026", ""));
    let metadata = (9, stream(&packet(&dated("2026")), ""));
    for used in uses {
        let signed = signed_under(&catalog(used), "");
        let changed = if used.contains("7 0 R") {
            &info
        } else {
            &metadata
        };
        says_more(used, then(signed, &[filled(), changed.clone()], 7));
    }
    for used in ["/Contents 9 0 R", "/Metadata 9 0 R"] {
        let signed = signed_under(&catalog(""), used);
        says_more(used, then(signed, &[filled(), metadata.clone()], 7));
    }
    // And by the update itself, which shows it as a field's value.
    let shown = [(6, field("/V 7 0 R")), info];
    says_more("shown by the update", then(signed(), &shown, 7));
}

/// **One object does not say both.** §14.3.2 has the metadata in a stream and Table 15 the information in a
/// dictionary, so an update that writes one of them over the object of the other, while something
/// still names that object as the other, has taken the other's every property away.
#[test]
fn one_written_over_the_other_erases_it() {
    let info = information("D:2027", "");
    let dated = stream(&packet(&dated("2027")), "");
    let also =
        |number: u32| catalog("").replace("/Metadata 9 0 R", &format!("/Metadata {number} 0 R"));
    for (case, objects, named) in [
        ("over the packet", vec![(9, info.clone())], 9),
        (
            "over the packet and beside itself",
            vec![(7, info.clone()), (9, info.clone())],
            9,
        ),
        (
            "over the packet, whose catalog is written again",
            vec![(1, catalog("")), (9, info.clone())],
            9,
        ),
        (
            "over the dictionary",
            vec![(1, also(7)), (7, dated.clone())],
            7,
        ),
        ("both named anew", vec![(1, also(20)), (20, info)], 20),
        (
            "both named anew, a stream",
            vec![(1, also(20)), (20, dated)],
            20,
        ),
    ] {
        says_more(case, then(signed(), &objects, named));
    }
}

/// Two that trade their numbers still say what they said, each where it is named now.
#[test]
fn two_that_trade_their_numbers_are_only_dated() {
    let traded = [
        filled(),
        (1, catalog("").replace("/Metadata 9 0 R", "/Metadata 7 0 R")),
        (7, stream(&packet(&dated("2027")), "")),
        (9, information("D:2027", "")),
    ];
    only_dates("traded", then(signed(), &traded, 9));
}

/// **Every other property is compared, and a packet that is not followed to its end is not compared
/// at all.**
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one table of packets, each a way to say more than a date"
)]
fn a_packet_that_says_anything_else_is_a_change() {
    let date = "2026-02-02";
    let same = dated(date);
    let more = |property: &str| packet(&format!("{same}{property}"));
    let whole = packet(&same);
    let modified = format!("<xmp:ModifyDate>{date}</xmp:ModifyDate>");
    let instead = |written: &str| packet(&same.replace(&modified, written));
    let cases = [
        ("another title", whole.replace("An order", "Paid")),
        (
            "a title in another language",
            whole.replace("x-default", "de"),
        ),
        ("no title", packet(&same.replace(TITLE, ""))),
        ("a property more", more("<dc:rights>none</dc:rights>")),
        ("no date", instead("")),
        (
            "words for a date",
            instead("<xmp:ModifyDate>paid</xmp:ModifyDate>"),
        ),
        (
            "a date and words",
            instead("<xmp:ModifyDate>2026-02-02 paid</xmp:ModifyDate>"),
        ),
        (
            "a date that says something of itself",
            instead("<xmp:ModifyDate xml:lang=\"paid\">2026-02-02</xmp:ModifyDate>"),
        ),
        (
            "a date of parts",
            instead(
                "<xmp:ModifyDate><rdf:Seq><rdf:li>2026-02-02</rdf:li></rdf:Seq></xmp:ModifyDate>",
            ),
        ),
        ("a second date", more(&modified)),
        (
            "a second title as an attribute",
            whole.replace("rdf:about=\"\"", "rdf:about=\"\" dc:title=\"Paid\""),
        ),
        (
            "the date of another schema",
            more("<dc:ModifyDate>2026-02-02</dc:ModifyDate>"),
        ),
        (
            "a date whose prefix is another schema's",
            whole.replace(
                "http://ns.adobe.com/xap/1.0/",
                "http://ns.adobe.com/xap/1.0/x/",
            ),
        ),
        ("a comment", more("<!-- paid -->")),
        ("an instruction", more("<?paid yes?>")),
        (
            "another instruction before it",
            format!("<?paid yes?>{whole}"),
        ),
        ("words between the properties", more("paid")),
        ("words after the packet", format!("{whole}paid")),
        ("a second packet", format!("{whole}{whole}")),
        ("an entity", more("<dc:rights>&paid;</dc:rights>")),
        ("a document type", format!("<!DOCTYPE x>{whole}")),
        (
            "another subject",
            whole.replace("rdf:about=\"\"", "rdf:about=\"paid\""),
        ),
        (
            "a description of another subject",
            whole.replace(
                "</rdf:RDF>",
                "<rdf:Description rdf:about=\"paid\"/></rdf:RDF>",
            ),
        ),
        (
            "a language for all of them",
            whole.replace("rdf:about=\"\"", "rdf:about=\"\" xml:lang=\"de\""),
        ),
        ("a packet cut short", whole.replace("</rdf:RDF>", "")),
        ("no packet", String::new()),
        (
            "more than is read",
            format!("{whole}{}", " ".repeat(super::super::packet::MOST_OCTETS)),
        ),
    ];
    for (case, written) in cases {
        let objects = [filled(), (9, stream(&written, ""))];
        says_more(case, then(signed(), &objects, 7));
    }
    for (case, entries) in [
        ("another entry", "/Paid (yes)"),
        ("data in another file", "/F (paid.xml)"),
        ("a filter that is not there", "/Filter /Paid"),
    ] {
        says_more(
            case,
            then(signed(), &[filled(), (9, stream(&whole, entries))], 7),
        );
    }
    let renamed = catalog("").replace("/Metadata 9 0 R", "/Metadata 21 0 R");
    let paid = stream(&whole.replace("An order", "Paid"), "");
    says_more(
        "another title under a new number",
        then(signed(), &[(1, renamed), filled(), (21, paid)], 7),
    );
    let none = catalog("").replace("/Metadata 9 0 R", "");
    says_more("no metadata", then(signed(), &[(1, none), filled()], 7));
}

/// The declaration of the store ADBE's extension level 5 describes, as writers of PDF 1.7 spell it.
const DECLARED: &str = "/ESIC << /BaseVersion /1.7 /ExtensionLevel 5 >>";
/// A store and nothing in it.
const STORE: &str = "<< /Type /DSS /Certs [31 0 R] >>";
/// A certificate's stream.
const CERTIFICATE: &str = "<< /Length 4 >>\nstream\nDER.\nendstream";

/// An update that adds a store under `declared`, with `more`.
fn stored(declared: &str, more: &[(u32, String)]) -> Vec<(u32, String)> {
    let mut objects = vec![
        (1, catalog(&format!("/DSS 30 0 R {declared}"))),
        (30, STORE.to_owned()),
        (31, CERTIFICATE.to_owned()),
    ];
    objects.extend_from_slice(more);
    objects
}

/// Asserts that no level counts what `bytes` holds as a change, and that the declaration is named.
fn only_declares(case: &str, bytes: Vec<u8>) {
    println!("{case}");
    let comparison = compared(bytes);
    for level in LEVELS {
        permitted(&comparison, level);
        assert!(comparison.rank(level).permitted.is_empty(), "{case}");
    }
    assert!(comparison.declares_an_extension(), "{case}");
    assert!(
        comparison
            .kinds()
            .iter()
            .any(|(kind, _)| *kind == Kind::ExtensionDeclared),
        "{case}: {:?}",
        comparison.kinds()
    );
}

/// Asserts that no level permits what `bytes` holds, whether or not it could be ranked.
fn is_reported(case: &str, bytes: Vec<u8>) {
    println!("{case}");
    let comparison = compared(bytes);
    for level in LEVELS {
        refused_or_not_ranked(&comparison, level);
    }
}

/// **A store or a timestamp that declares its extension is the store or the timestamp**, at every
/// level, beside the extensions the signed file declares already.
#[test]
fn a_store_that_declares_its_extension_is_a_store() {
    let adbe = "/Type /Extensions /ADBE << /BaseVersion /1.7 /ExtensionLevel 8 >>";
    let several = "/ISO_ [<< /Type /DeveloperExtensions /BaseVersion /2.0 /ExtensionLevel 24064 \
                   /URL (https://www.iso.org) /ExtensionRevision (:2022) >>]";
    let first = format!("/Extensions << {DECLARED} >>");
    only_declares("the first", then(signed(), &stored(&first, &[]), 7));
    let held = signed_under(&catalog(&format!("/Extensions << {adbe} >>")), "");
    let both = format!("/Extensions << {adbe} {DECLARED} {several} >>");
    only_declares("beside another", then(held, &stored(&both, &[]), 7));

    let stamp = "<< /Type /Annot /Subtype /Widget /FT /Sig /T (t) /F 132 /P 3 0 R \
                 /Rect [0 0 0 0] /V 41 0 R >>";
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [5 0 R 6 0 R 40 0 R] >>";
    let stamped = [
        (1, catalog(&first)),
        (3, page.to_owned()),
        (
            8,
            "<< /Fields [5 0 R 6 0 R 40 0 R] /SigFlags 3 >>".to_owned(),
        ),
        (40, stamp.to_owned()),
        (41, TIMESTAMP.to_owned()),
    ];
    only_declares("a timestamp", then(signed(), &stamped, 7));
}

/// The declaration comes with a store and with nothing else, loses nothing, and says nothing Table
/// 49 does not.
#[test]
fn a_declaration_that_is_more_than_one_is_a_change() {
    let level = "/ESIC << /BaseVersion /1.7 /ExtensionLevel 2 >>";
    let held = || signed_under(&catalog(&format!("/Extensions << {level} >>")), "");
    for (case, declared) in [
        ("one altered", format!("/Extensions << {DECLARED} >>")),
        (
            "one gone",
            "/Extensions << /ADBE << /BaseVersion /1.7 /ExtensionLevel 8 >> >>".to_owned(),
        ),
        ("all gone", String::new()),
        (
            "one made two",
            "/Extensions << /ESIC [<< /BaseVersion /1.7 /ExtensionLevel 2 >> \
             << /BaseVersion /1.7 /ExtensionLevel 5 >>] >>"
                .to_owned(),
        ),
    ] {
        is_reported(case, then(held(), &stored(&declared, &[]), 7));
    }
    for (case, declared) in [
        ("no declaration", "/Extensions << /Paid (yes) >>"),
        (
            "an entry of its own",
            "/Extensions << /ESIC << /BaseVersion /1.7 /ExtensionLevel 5 /Paid (yes) >> >>",
        ),
        (
            "no level",
            "/Extensions << /ESIC << /BaseVersion /1.7 >> >>",
        ),
        (
            "a level of another type",
            "/Extensions << /ESIC << /BaseVersion /1.7 /ExtensionLevel (paid) >> >>",
        ),
        (
            "another kind of dictionary",
            "/Extensions << /Type /Paid >>",
        ),
        ("a list of none", "/Extensions << /ESIC [] >>"),
        (
            "another entry of the catalog",
            "/Extensions << >> /Lang (de)",
        ),
    ] {
        is_reported(case, then(signed(), &stored(declared, &[]), 7));
    }
    // An object of its own, which §7.12.1 does not allow and the page may use too.
    let own = [(32, format!("<< {DECLARED} >>"))];
    is_reported(
        "an object of its own",
        then(signed(), &stored("/Extensions 32 0 R", &own), 7),
    );
    let used = signed_under(&catalog("/Extensions 6 0 R"), "");
    is_reported(
        "the field",
        then(used, &stored("/Extensions 6 0 R", &[filled()]), 7),
    );
}

/// Only an update that adds validation material and nothing else may declare one: alone, beside a
/// filled field and beside another signature it is reported as before.
#[test]
fn a_declaration_without_a_store_is_a_change() {
    let first = format!("/Extensions << {DECLARED} >>");
    let declared = (1, catalog(&first));
    says_more("alone", then(signed(), std::slice::from_ref(&declared), 7));
    says_more(
        "filled in",
        then(signed(), &[declared.clone(), filled()], 7),
    );
    is_reported(
        "filled in and stored",
        then(signed(), &stored(&first, &[filled()]), 7),
    );
    let after_the_store = then(
        then(signed(), &stored("", &[]), 7),
        &[(1, catalog(&format!("/DSS 30 0 R {first}")))],
        7,
    );
    is_reported("an update after the store", after_the_store);
}

/// A form filled in and signed again, and then a store under its extension in an update of its own,
/// is the filling in and the signature; and the store's update may not date the document.
#[test]
fn a_store_after_what_is_permitted_leaves_it_permitted() {
    let written_in = |fields: &str, more: &str| {
        catalog(more).replace(
            "/AcroForm 8 0 R",
            &format!("/AcroForm << /Fields [5 0 R 6 0 R {fields}] /SigFlags 3 >>"),
        )
    };
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [5 0 R 6 0 R 40 0 R] >>";
    let widget = "<< /Type /Annot /Subtype /Widget /FT /Sig /T (Second) /F 132 /P 3 0 R \
                  /Rect [0 0 0 0] /V 41 0 R >>";
    let info = |date: &str| (7, information(date, ""));
    let signed_again = [
        (
            1,
            written_in("40 0 R", "").replace("/Metadata 9 0 R", "/Metadata 21 0 R"),
        ),
        (3, page.to_owned()),
        filled(),
        info("D:2027"),
        (21, stream(&packet(&dated("2027")), "")),
        (40, widget.to_owned()),
        (41, SECOND_VALUE.to_owned()),
    ];
    let twice = then(signed_under(&written_in("", ""), ""), &signed_again, 7);
    only_dates("signed again and dated", twice.clone());
    let mut archived = stored("", &[]);
    archived[0].1 = written_in(
        "40 0 R",
        &format!("/DSS 30 0 R /Extensions << {DECLARED} >>"),
    )
    .replace("/Metadata 9 0 R", "/Metadata 21 0 R");
    only_dates("and then stored", then(twice.clone(), &archived, 7));
    archived.push(info("D:2028"));
    is_reported("and dated by the store", then(twice, &archived, 7));

    let declared = format!("/Extensions << {DECLARED} >>");
    for dated in [info("D:2028"), (9, stream(&packet(&dated("2028")), ""))] {
        is_reported(
            "stored and dated",
            then(signed(), &stored(&declared, &[dated]), 7),
        );
    }
    let renamed = [(20, information("D:2028", ""))];
    is_reported(
        "dated by the trailer",
        then(signed(), &stored(&declared, &renamed), 20),
    );
}

/// **A store under its extension, and then a second signature** (review 3356 C03): the catalog is the
/// signature's update's by then, and the declaration stays the store's.
#[test]
fn a_signature_after_a_store_leaves_its_declaration_with_the_store() {
    let declared = format!("/Extensions << {DECLARED} >>");
    let written_in = |fields: &str, more: &str| {
        (
            1,
            catalog(more).replace(
                "/AcroForm 8 0 R",
                &format!("/AcroForm << /Fields [5 0 R 6 0 R {fields}] /SigFlags 3 >>"),
            ),
        )
    };
    let stored_as = |store: u32, held: &[u32], more: &str| {
        let certificates: Vec<String> = held.iter().map(|held| format!("{held} 0 R")).collect();
        let mut objects = vec![
            written_in("", &format!("/DSS {store} 0 R {more}")),
            (
                store,
                format!("<< /Type /DSS /Certs [{}] >>", certificates.join(" ")),
            ),
        ];
        objects.extend(held.iter().map(|&held| (held, CERTIFICATE.to_owned())));
        objects
    };
    let signs = |more: &str| {
        vec![
            written_in("40 0 R", more),
            (
                3,
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [5 0 R 6 0 R 40 0 R] >>"
                    .to_owned(),
            ),
            (
                40,
                "<< /Type /Annot /Subtype /Widget /FT /Sig /T (Second) /F 132 /P 3 0 R \
                 /Rect [0 0 0 0] /V 41 0 R >>"
                    .to_owned(),
            ),
            (41, SECOND_VALUE.to_owned()),
        ]
    };
    let first = || signed_under(&written_in("", "").1, "");
    let permits = |case: &str, bytes: Vec<u8>| {
        println!("{case}");
        let comparison = compared(bytes);
        refused(&comparison, Modification::None);
        permitted(&comparison, Modification::FormFilling);
        permitted(&comparison, Modification::FormFillingAndAnnotation);
        // Said although the catalog is by now the signature's.
        assert!(comparison.declares_an_extension(), "{case}");
    };
    let kept = format!("/DSS 30 0 R {declared}");
    let stored = then(first(), &stored_as(30, &[31], &declared), 7);
    permits("stored and signed", then(stored.clone(), &signs(&kept), 7));
    // The store of the update that declared is another by now, and none of its objects is left.
    let renewed = then(stored.clone(), &stored_as(32, &[33], &declared), 7);
    permits(
        "stored twice and signed",
        then(renewed, &signs(&format!("/DSS 32 0 R {declared}")), 7),
    );
    // A second declaration with the second store, beside the first.
    let other = "/ADBE << /BaseVersion /1.7 /ExtensionLevel 8 >>";
    let both = format!("/Extensions << {DECLARED} {other} >>");
    let twice = then(stored.clone(), &stored_as(32, &[33], &both), 7);
    permits(
        "declared twice and signed",
        then(twice, &signs(&format!("/DSS 32 0 R {both}")), 7),
    );

    // What the signature's own update declares, or takes the place of, is no store's.
    let plain = then(first(), &stored_as(30, &[31], ""), 7);
    says_more("declared by the signature", then(plain, &signs(&kept), 7));
    says_more(
        "declared again by the signature",
        then(stored.clone(), &signs(&format!("/DSS 30 0 R {both}")), 7),
    );
    let level = DECLARED.replace("/ExtensionLevel 5", "/ExtensionLevel 6");
    says_more(
        "another level in the signature",
        then(
            stored,
            &signs(&format!("/DSS 30 0 R /Extensions << {level} >>")),
            7,
        ),
    );
    // Declared by an update of its own, before the store and after it.
    let alone = then(first(), &[written_in("", &declared)], 7);
    is_reported(
        "declared, and then stored",
        then(alone, &stored_as(30, &[31], &declared), 7),
    );
    let after = then(first(), &stored_as(30, &[31], ""), 7);
    let after = then(after, &[written_in("", &kept)], 7);
    says_more("stored, declared, signed", then(after, &signs(&kept), 7));
    // The store written again as it stood is nothing its update added.
    let again = then(first(), &stored_as(30, &[31], ""), 7);
    let again = then(again, &stored_as(30, &[31], &declared), 7);
    is_reported("stored, and declared with the same store", again.clone());
    says_more(
        "stored, declared with the same store, signed",
        then(again, &signs(&kept), 7),
    );
}

/// What is a date for the packet, by the forms ISO 16684-1 gives one.
#[test]
fn a_date_of_a_packet_is_a_date_and_nothing_more() {
    for (date, is_one) in [
        ("2026", true),
        ("2026-02", true),
        ("2026-02-02", true),
        ("2026-02-02T10:15", true),
        ("2026-02-02T10:15Z", true),
        ("2026-02-02T10:15:59", true),
        ("2026-02-02T10:15:59.123-05:30", true),
        ("", false),
        ("26", false),
        ("2026-13", false),
        ("2026-02-02T", false),
        ("2026-02T10:15", false),
        ("2026-02-02T10", false),
        ("2026-02-02T10:15:", false),
        ("2026-02-02T10:15:5", false),
        ("2026-02-02T10:15:59.", false),
        ("2026-02-02T10:15:59.1234567890", false),
        ("2026-02-02T10:15Zulu", false),
        ("2026-02-02T10:15+2", false),
        ("2026-02-02T25:15", false),
        (" 2026-02-02", false),
        ("2026-02-02-02", false),
    ] {
        let bytes = then(signed(), &[(9, stream(&packet(&dated(date)), ""))], 7);
        let judgement = compared(bytes).against(Modification::FormFilling);
        assert_eq!(
            matches!(judgement, Judgement::WithinWhatIsPermitted { .. }),
            is_one,
            "{date}: {judgement:?}"
        );
    }
}

/// **A catalog written in the trailer itself is a change of its own**, whatever else of the trailer
/// moved. Table 15 has `/Root` "shall be an indirect reference", and a reader that follows a
/// dictionary there all the same shows what it says: here, an action run at opening. The date the
/// same trailer brings is admitted and the catalog is not.
#[test]
fn a_catalog_written_in_the_trailer_is_not_hidden_by_the_date_beside_it() {
    let dated = then(signed(), &[(7, information("D:20260202101500Z", ""))], 7);
    let direct = format!(
        "/Root {}",
        catalog("/OpenAction << /S /URI /URI (https://example.com) >>")
    );
    says_more("a direct catalog", with_the_last_root(&dated, &direct));
    // Under another number for the information dictionary, so that `/Info` itself moved.
    let moved = then(signed(), &[(10, information("D:20260202101500Z", ""))], 10);
    only_dates("the date alone", moved.clone());
    assert!(!compared(moved.clone()).declares_an_extension());
    says_more("both entries moved", with_the_last_root(&moved, &direct));
}

/// `bytes` with the `/Root 1 0 R` of its last trailer replaced by `root`.
fn with_the_last_root(bytes: &[u8], root: &str) -> Vec<u8> {
    const ROOT: &[u8] = b"/Root 1 0 R";
    let at = bytes
        .windows(ROOT.len())
        .rposition(|window| window == ROOT)
        .expect("a trailer that names the catalog");
    [
        &bytes[..at],
        root.as_bytes(),
        &bytes[at.saturating_add(ROOT.len())..],
    ]
    .concat()
}

/// **The form's flags say that signatures are there, and follow one that was applied.** ISO 32000-2
/// Table 225's second bit warns that "signatures that may be invalidated if the PDF file is saved
/// (written) in a way that alters its previous contents": an update that signs may set both bits, and
/// one that takes them away or signed nothing changed the form.
#[test]
fn the_forms_flags_move_with_a_signature_and_lose_none() {
    let form = |fields: &str, flags: &str| format!("<< /Fields [5 0 R {fields}] {flags} >>");
    let waiting = |more: &str| {
        format!(
            "<< /Type /Annot /Subtype /Widget /FT /Sig /T (Second) /F 4 /Rect [0 0 0 0] /P 3 0 R \
             {more} >>"
        )
    };
    let judged = |was: &str, now: &str, value: Option<&str>| {
        let signed = signed_objects(
            &[
                &catalog(""),
                "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [5 0 R 6 0 R] >>",
                SIGNATURE,
                "<< /FT /Sig /T (Signature1) /V 4 0 R /Subtype /Widget >>",
                &waiting(""),
                "null",
                &form("6 0 R", was),
                &stream(&packet(&dated("2026-01-01T00:00:00Z")), ""),
            ],
            "",
        );
        let mut objects = vec![(8, form("6 0 R", now))];
        if let Some(value) = value {
            objects.push((6, waiting("/V 10 0 R")));
            objects.push((10, value.to_owned()));
        }
        let objects: Vec<(u32, &str)> = objects
            .iter()
            .map(|(number, body)| (*number, body.as_str()))
            .collect();
        after(signed, &objects)
    };
    for (was, now) in [
        ("/SigFlags 1", "/SigFlags 3"),
        ("", "/SigFlags 3"),
        ("/SigFlags 0", "/SigFlags 1"),
    ] {
        let signed = judged(was, now, Some(SECOND_VALUE));
        refused(&signed, Modification::None);
        permitted(&signed, Modification::FormFilling);
        permitted(
            &judged(was, now, Some(TIMESTAMP)),
            Modification::FormFilling,
        );
        refused(
            &judged(was, now, None),
            Modification::FormFillingAndAnnotation,
        );
    }
    for (was, now) in [
        ("/SigFlags 3", "/SigFlags 0"),
        ("/SigFlags 3", ""),
        ("/SigFlags 3", "/SigFlags 1"),
        ("/SigFlags 3", "/SigFlags 7"),
        ("/SigFlags 3", "/SigFlags /None"),
    ] {
        for value in [None, Some(SECOND_VALUE), Some(TIMESTAMP)] {
            for level in LEVELS {
                // An update that holds a time-stamp and a change beside it is ranked by no level.
                if value == Some(TIMESTAMP) {
                    refused_or_not_ranked(&judged(was, now, value), level);
                } else {
                    refused(&judged(was, now, value), level);
                }
            }
        }
    }
}
