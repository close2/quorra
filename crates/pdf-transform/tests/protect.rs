//! `protect` — a copy under a password, and a copy without one (ADR 11370).

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot be built must fail loudly"
)]

use pdf_model::Pages;
use pdf_model::restriction::{Level, Operation};
use pdf_syntax::{Access, Document, Limits, Secret, SyntaxError};
use pdf_transform::protect::{Lock, ProtectPlan, SAME, beware, why_not};
use pdf_transform::{
    Budget, MemorySinks, Origin, Plan, Policy, Protect, Refusal, Source, apply_protected,
};

const PAGE: &str = "BT /F 12 Tf 20 100 Td (Dear Ada) Tj ET";

/// One page, with `catalog` and `more` in it.
fn letter(catalog: &str, more: &str) -> Vec<u8> {
    let objects = [
        format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 4 0 R >>".to_owned(),
        format!("<< /Length {} >>\nstream\n{PAGE}\nendstream", PAGE.len()),
        format!("<< /Title (A letter) {more} >>"),
    ];
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(&objects) {
        offsets.push(bytes.len());
        bytes.extend_from_slice(format!("{number} 0 obj\n{object}\nendobj\n").as_bytes());
    }
    let table = bytes.len();
    bytes.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
    for offset in offsets {
        bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    bytes.extend_from_slice(
        format!("trailer\n<< /Size 6 /Root 1 0 R /Info 5 0 R >>\nstartxref\n{table}\n%%EOF\n")
            .as_bytes(),
    );
    bytes
}

fn protection(user: &str, owner: &str, access: Access) -> Protect {
    Protect {
        user_password: Secret::from(user.to_owned()),
        owner_password: Secret::from(owner.to_owned()),
        access,
        encrypt_metadata: true,
    }
}

fn asked(
    source: &Source,
    lock: Lock,
    protect: Option<&Protect>,
    policy: Policy,
) -> Result<(Vec<u8>, pdf_transform::Report), Refusal> {
    let sinks = MemorySinks::new();
    let plan = Plan::Protect(ProtectPlan {
        source: 0,
        names: "out.pdf".parse().expect("a name"),
        lock,
    });
    let report = apply_protected(
        &plan,
        &[source],
        &sinks,
        &policy,
        &Budget::default(),
        protect,
    )?;
    let bytes = sinks.into_outputs().pop().expect("one file is written").1;
    Ok((bytes, report))
}

fn locked(bytes: Vec<u8>, protect: &Protect) -> Vec<u8> {
    asked(
        &Source::new(bytes),
        Lock::New,
        Some(protect),
        Policy::default(),
    )
    .expect("the copy is made")
    .0
}

fn open(bytes: &[u8], password: &str) -> Result<Document, SyntaxError> {
    Document::open_with_password(bytes.to_vec(), Limits::DEFAULT, password)
}

fn page_of(document: &Document) -> Vec<u8> {
    Pages::new(document)
        .get(0)
        .expect("a page")
        .content(document)
}

/// The copy opens with the password, gives whoever has it everything, and opens for nobody else.
/// Taken off again, it opens for anybody and holds the same page.
#[test]
fn a_password_is_put_on_and_taken_off() {
    let copy = locked(letter("", ""), &protection("lantern", "", Access::ALL));
    for wrong in ["", "Lantern", "lantern "] {
        assert!(matches!(
            open(&copy, wrong),
            Err(SyntaxError::PasswordRequired)
        ));
    }
    let opened = open(&copy, "lantern").expect("opens");
    assert!(opened.permissions().expect("encrypted").owner);
    assert!(page_of(&opened).starts_with(PAGE.as_bytes()));
    assert!(!copy.windows(3).any(|three| three == b"Ada"));

    let source = Source::with_password(copy, Secret::from("lantern".to_owned()));
    let (plain, report) =
        asked(&source, Lock::Removed, None, Policy::default()).expect("it is taken off");
    let opened = open(&plain, "").expect("for anybody");
    assert!(!opened.is_encrypted());
    assert!(page_of(&opened).starts_with(PAGE.as_bytes()));
    assert!(matches!(
        report.outputs.first().map(|output| &output.origin),
        Some(Origin::Protected {
            locked: false,
            pages: 1,
            ..
        })
    ));
}

/// With a second password the first one leaves the reader what was not kept back, and the second
/// gives everything.
#[test]
fn a_second_password_keeps_something_back() {
    let access = Access {
        copy: false,
        ..Access::ALL
    };
    let copy = locked(letter("", ""), &protection("lantern", "keeper", access));
    let reader = open(&copy, "lantern").expect("opens");
    let granted = reader.permissions().expect("encrypted");
    assert!(!granted.owner && !granted.copy && granted.print);
    let owner = open(&copy, "keeper").expect("opens");
    assert!(owner.permissions().expect("encrypted").owner);
}

/// What a document asks of its reader is the reader's level to decide, and to change its password is
/// the owner's where the document says so (§7.6.4.1).
#[test]
fn a_document_that_asks_not_to_be_changed() {
    let access = Access {
        modify: false,
        ..Access::ALL
    };
    let copy = locked(letter("", ""), &protection("lantern", "keeper", access));
    let with = |password: &str, level| {
        let source = Source::with_password(copy.clone(), Secret::from(password.to_owned()));
        let policy = Policy::default().with(Operation::Modify, level);
        asked(&source, Lock::Removed, None, policy)
    };
    assert!(matches!(
        with("lantern", Level::On),
        Err(Refusal::Restricted { .. })
    ));
    assert!(matches!(
        with("lantern", Level::Ask),
        Err(Refusal::Unanswered { .. })
    ));
    let (_, warned) = with("lantern", Level::Warn).expect("it is done");
    assert_eq!(warned.warnings.len(), 1);
    assert!(with("lantern", Level::Off).is_ok());
    assert!(with("keeper", Level::On).is_ok());
}

/// A signature is of the bytes it was made over, so the copy has none and says so.
#[test]
fn a_signature_does_not_cross() {
    let signed = letter(
        "/AcroForm << /SigFlags 3 /Fields [<< /FT /Sig /T (s) /V << /Type /Sig /Filter \
         /Adobe.PPKLite /ByteRange [0 1 2 3] /Contents <00> >> >>] >>",
        "",
    );
    let (copy, report) = asked(
        &Source::new(signed),
        Lock::New,
        Some(&protection("lantern", "", Access::ALL)),
        Policy::default(),
    )
    .expect("made");
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("signature")),
        "{:?}",
        report.warnings
    );
    assert!(open(&copy, "lantern").is_ok());
}

/// What does not fit is refused, and nothing is written.
#[test]
fn what_does_not_fit_is_refused() {
    let plain = Source::new(letter("", ""));
    let refused =
        |lock, protect: Option<&Protect>| match asked(&plain, lock, protect, Policy::default()) {
            Err(Refusal::Assembly(why)) => why,
            other => panic!("not refused: {other:?}"),
        };
    assert!(refused(Lock::Removed, None).contains("has no password"));
    assert!(refused(Lock::New, None).contains("no password was chosen"));
    for unusable in ["", "\u{1f600}", "\u{5d0}1"] {
        let why = refused(Lock::New, Some(&protection(unusable, "", Access::ALL)));
        assert_eq!(Some(why.as_str()), why_not(unusable));
    }
    let twice = protection("lantern", "lantern", Access::ALL);
    assert_eq!(refused(Lock::New, Some(&twice)), SAME);
}

/// Long, not ASCII and written from the right: each opens its copy, and what is worth knowing of it
/// is said.
#[test]
fn passwords_of_every_kind_open_their_copies() {
    let long = "a lantern ".repeat(30);
    for (password, remark) in [
        ("lantern", None),
        (long.as_str(), Some("127")),
        ("Stra\u{df}e", Some("keyboard")),
        ("\u{5e9}\u{5dc}\u{5d5}\u{5dd}", Some("keyboard")),
    ] {
        assert_eq!(why_not(password), None);
        match (beware(password), remark) {
            (None, None) => {}
            (Some(said), Some(word)) => assert!(said.contains(word), "{said}"),
            other => panic!("{other:?}"),
        }
        let copy = locked(letter("", ""), &protection(password, "", Access::ALL));
        assert!(open(&copy, password).is_ok());
    }
}
