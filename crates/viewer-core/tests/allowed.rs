//! What a window is told of an operation it carries out itself: the document's restrictions and the
//! reader's level for them, asked once and before it begins (ADR 11373).

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use pdf_model::restriction::Operation;
use pdf_syntax::serialize::{Form, Options};
use pdf_syntax::write::{CopyEncryption, standing_copy};
use pdf_syntax::{Access, Dictionary, Document, Protection, SystemEntropy};
use viewer_core::{
    Allowed, Command, DocumentId, RestrictionLevel, RestrictionPolicy, RestrictionScope, Secret,
    Viewer,
};

const ONE_PAGE: &[u8] = b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n\
    << /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n3 0 obj\n<< /Type /Page /Parent 2 0 R \
    /MediaBox [0 0 9 9] >>\nendobj\nxref\n0 4\n0000000000 65535 f \n\
    0000000009 00000 n \n0000000058 00000 n \n0000000115 00000 n \n\
    trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n184\n%%EOF\n";

/// A viewer at `level` with a document whose first password does not allow a change: ISO 32000-2
/// §7.6.4.2, Table 22, bit 4.
fn opened_with(password: &str, level: RestrictionLevel) -> Viewer {
    let document = Document::open(ONE_PAGE.to_vec()).expect("a document");
    let locked = standing_copy(
        &document,
        &Dictionary::new(),
        Options::new(Form::Table),
        CopyEncryption::Revision6(Protection {
            user_password: "first",
            access: Access {
                modify: false,
                ..Access::ALL
            },
            ..Protection::owner_only("second")
        }),
        &mut SystemEntropy,
    )
    .expect("a copy");
    let mut viewer = Viewer::new(90, 90, 1.0);
    let policy = RestrictionPolicy::default().with(Operation::Modify, level);
    for command in [
        Command::Restrict(RestrictionScope::Window(policy)),
        Command::Open {
            id: DocumentId(1),
            bytes: locked.bytes.into(),
            password: Some(Secret::from(password.to_owned())),
            fragment: None,
        },
    ] {
        viewer.handle(command).for_each(drop);
    }
    viewer
}

/// Each level has its own answer, a refusal has its reasons, and whoever has the second password is
/// not held back at any.
#[test]
fn the_level_decides_and_the_second_password_is_not_held_back() {
    for (level, expected) in [
        (RestrictionLevel::Off, Allowed::Freely),
        (RestrictionLevel::Warn, Allowed::Warned),
        (RestrictionLevel::Ask, Allowed::Asked),
    ] {
        let viewer = opened_with("first", level);
        assert_eq!(viewer.allowed(Operation::Modify), expected, "{level:?}");
    }
    let refused = opened_with("first", RestrictionLevel::On).allowed(Operation::Modify);
    assert!(
        matches!(&refused, Allowed::Refused(why) if !why.is_empty()),
        "{refused:?}"
    );
    let owner = opened_with("second", RestrictionLevel::On);
    assert_eq!(owner.allowed(Operation::Modify), Allowed::Freely);
    let nothing = Viewer::new(9, 9, 1.0);
    assert_eq!(nothing.allowed(Operation::Modify), Allowed::Freely);
}
