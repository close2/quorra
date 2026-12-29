//! Review 2496's B01 on the wire: the chain of 4096 fields whose `/T` is each one 64 KiB string,
//! described for a host and carried across the confined process's pipe (ADRs 4693, 4741).
//!
//! Run alone in a child (review 2498's harness C8). This crate forbids unsafe code, so the
//! harness's counting allocator cannot be its global one, and the claim is a count: the bytes of
//! each message, which a name written as text multiplies. The memory bound is a short chain first:
//! the defect this guards against asks for about 512 GiB of names on the whole chain, and the short
//! one's message fails the test on a few megabytes before the long one is built. The child's
//! high-water mark is read from `/proc` and printed. Thirty seconds of processor time is the guard
//! against a body that never ends, not a claim about speed (ADR 5021).

#![expect(
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture's numbers are small sums"
)]

#[path = "../../../../../tools/conformance/test-support/hostile_shapes.rs"]
mod hostile_shapes;

use std::sync::Arc;
use std::time::Duration;

use pdf_model::form::Control;
use pdf_model::view::{FieldName, QualifiedName};
use pdf_syntax::ObjectId;
use viewer_core::{Answer, FormField, FormWidget};

use super::super::{Marks, decode_answer, encode_answer};
use crate::Reply;

/// The processor time past which a child is a body that never ends; the claims are counts.
const HANG_GUARD: Duration = Duration::from_secs(30);

/// The chain's depth, as `pdf-model`'s `tests/hostile_forms.rs` builds it.
const LEVELS: usize = 4096;
/// The short chain's depth: 64 levels written as text are 2016 partial names, 132 MB.
const SHORT: usize = 64;
/// Each level's partial name's length: one 64 KiB `/T`, the same string at every level.
const PARTIAL: usize = 64 << 10;

/// One field a level, each the child of the one above and each with one widget: what
/// `form::fields` answers for the chain's page, names linked as the field tree links them and
/// every level's partial name the one shared text.
fn chain(levels: usize) -> Vec<FormField> {
    let partial: Arc<str> = Arc::from("a".repeat(PARTIAL));
    let mut name = QualifiedName::root(Arc::clone(&partial));
    let mut fields = Vec::with_capacity(levels);
    for level in 0..levels {
        if level > 0 {
            name = name.child(Arc::clone(&partial));
        }
        let number = u32::try_from(level + 10).expect("a small object number");
        fields.push(FormField {
            name: FieldName {
                qualified: name.clone(),
                alternative: None,
            },
            control: Control::Unstated,
            value: None,
            displayed: None,
            read_only: false,
            required: false,
            no_export: false,
            widgets: vec![FormWidget {
                annotation: ObjectId::new(number, 0),
                quad: [0.0; 8],
                on_state: None,
                export: None,
                on: false,
                words_turned: false,
            }],
        });
    }
    fields
}

/// The page's fields cross as one link a field and the shared partial name once: the message is
/// the one string and a few bytes a field, and the names read back join every level's.
#[test]
fn a_deep_chains_fields_cross_the_wire_one_link_each() {
    let bounds = hostile_shapes::Bounds::new(HANG_GUARD, usize::MAX);
    let outcome = hostile_shapes::in_a_child(bounds, || {
        let short = encode_answer(&Answer::Fields(chain(SHORT)), &Marks::default())
            .expect("a page's fields cross");
        println!("{SHORT} levels on the wire: {} bytes", short.len());
        assert!(
            short.len() < PARTIAL + SHORT * 128,
            "the message holds the partial name once and a few bytes a field: {} bytes",
            short.len()
        );
        let bytes = encode_answer(&Answer::Fields(chain(LEVELS)), &Marks::default())
            .expect("a page's fields cross");
        println!("B01 on the wire: {} bytes", bytes.len());
        assert!(
            bytes.len() < PARTIAL + LEVELS * 128,
            "the message holds the partial name once and a few bytes a field: {} bytes",
            bytes.len()
        );
        let Ok(Reply::Fields(read)) = decode_answer(&bytes) else {
            panic!("the fields read back");
        };
        assert_eq!(read.len(), LEVELS, "one field a level");
        assert_eq!(
            read[0].name.qualified.len(),
            PARTIAL,
            "the top field's name"
        );
        assert_eq!(
            read[LEVELS - 1].name.qualified.len(),
            LEVELS * (PARTIAL + 1) - 1,
            "the bottom field's name joins every level's"
        );
        assert_eq!(
            read[LEVELS - 1].partial().len(),
            PARTIAL,
            "the partial name is `/T` whole"
        );
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        let high_water = status.lines().find(|line| line.starts_with("VmHWM"));
        println!("B01 on the wire: the child's {high_water:?}");
    });
    println!("B01 on the wire: {:?}", outcome.processor);
    outcome.assert_within_bounds();
}

/// The print verdict's list (ADR 4340's first check) for every field of the chain: each name
/// crosses as one link (ADR 4761), and each reads back joining every level's, still unwritten as
/// text. Written as text it was the same `d²/2` partial names a page's fields were, and the short
/// chain's 132 MB fails the bound before the long one's half a tebibyte is asked for.
#[test]
fn a_deep_chains_print_verdicts_cross_the_wire_one_link_each() {
    use pdf_model::printed::{FieldOnPaper, NameOnPaper, Verdict};

    let verdicts_of = |levels: usize| -> Vec<FieldOnPaper> {
        chain(levels)
            .into_iter()
            .map(|field| FieldOnPaper {
                field: NameOnPaper::new(field.name.qualified),
                widget: field.widgets[0].annotation,
                expected: "v".to_owned(),
                printed: String::new(),
                verdict: Verdict::Missing,
                is_text: true,
                area: None,
            })
            .collect()
    };
    let encoded = |verdicts: &[FieldOnPaper]| {
        let mut writer = super::super::wire::Writer::new();
        super::super::answer::encode_fields(&mut writer, verdicts);
        writer.finish()
    };
    let bounds = hostile_shapes::Bounds::new(HANG_GUARD, usize::MAX);
    let outcome = hostile_shapes::in_a_child(bounds, move || {
        let short = encoded(&verdicts_of(SHORT));
        assert!(
            short.len() < PARTIAL + SHORT * 128,
            "the message holds the partial name once and a few bytes a field: {} bytes",
            short.len()
        );
        let verdicts = verdicts_of(LEVELS);
        let bytes = encoded(&verdicts);
        println!("B01's print verdicts on the wire: {} bytes", bytes.len());
        assert!(
            bytes.len() < PARTIAL + LEVELS * 128,
            "the message holds the partial name once and a few bytes a field: {} bytes",
            bytes.len()
        );
        let mut reader = super::super::wire::Reader::new(&bytes);
        let read =
            super::super::answer::decode_fields(&mut reader).expect("the verdicts read back");
        assert_eq!(read.len(), LEVELS, "one verdict a field");
        assert_eq!(
            read[LEVELS - 1].field.link().len(),
            LEVELS * (PARTIAL + 1) - 1,
            "the bottom field's name joins every level's"
        );
        assert!(
            read.iter().zip(&verdicts).all(|(read, written)| {
                read.widget == written.widget
                    && read.verdict == written.verdict
                    && read.expected == written.expected
            }),
            "every verdict reads back as it was written"
        );
    });
    println!("B01's print verdicts on the wire: {:?}", outcome.processor);
    outcome.assert_within_bounds();
}

/// The name of the field `levels` deep in the chain, each level's partial name the one shared
/// text, as the field tree links it.
fn deep_name(levels: usize) -> QualifiedName {
    let partial: Arc<str> = Arc::from("a".repeat(PARTIAL));
    let mut name = QualifiedName::root(Arc::clone(&partial));
    for _ in 1..levels {
        name = name.child(Arc::clone(&partial));
    }
    name
}

/// What a message naming the one field `name` may weigh: the shared partial name once, a few
/// bytes a level, and the message's own few.
fn within_a_link_a_level(bytes: &[u8], levels: usize, what: &str) {
    assert!(
        bytes.len() < PARTIAL + levels * 32 + 256,
        "{what} holds the partial name once and a few bytes a level: {} bytes",
        bytes.len()
    );
}

/// One field's name — the answer to a click, each command a host sends about the field, and the
/// grant of its list — crosses as the shared partial name once and a link a level (ADR 4933). As
/// text, the bottom field's name was a 256 MiB string in each message; the short chain's 4 MiB
/// fails the bound first, before the long one is built.
#[test]
fn a_deep_fields_name_crosses_the_wire_as_one_link_a_level() {
    use pdf_model::view::Entered;
    use viewer_core::{Command, Committing, DocumentId, Edit, Event};

    use super::super::command::{decode_command, encode_command};
    use super::super::event::{decode_event, encode_event};

    let bounds = hostile_shapes::Bounds::new(HANG_GUARD, usize::MAX);
    let outcome = hostile_shapes::in_a_child(bounds, || {
        for levels in [SHORT, LEVELS] {
            let name = deep_name(levels);
            let same = |read: &QualifiedName| {
                read.len() == name.len()
                    && read.partial() == name.partial()
                    && (levels > SHORT || *read == name)
            };
            let answer = encode_answer(
                &Answer::Field {
                    name: FieldName {
                        qualified: name.clone(),
                        alternative: None,
                    },
                    value: None,
                },
                &Marks::default(),
            )
            .expect("a field's answer crosses");
            within_a_link_a_level(&answer, levels, "the answer to a click");
            let Ok(Reply::Field { qualified, .. }) = decode_answer(&answer) else {
                panic!("the answer reads back");
            };
            assert!(same(&qualified), "the answer's name reads back");

            let commands = [
                Command::Edit(Edit::SetField {
                    field: name.clone(),
                    value: Entered::Text("typed".to_owned()),
                }),
                Command::CommitField {
                    field: name.clone(),
                    by: Committing::Enter,
                },
                Command::CancelField {
                    field: name.clone(),
                },
                Command::OpeningList {
                    field: name.clone(),
                },
                Command::OpenedList {
                    field: name.clone(),
                },
            ];
            for command in &commands {
                let bytes = encode_command(command).expect("a field's command crosses");
                within_a_link_a_level(&bytes, levels, "a field's command");
                let field = match decode_command(&bytes).expect("the command reads back") {
                    Command::Edit(Edit::SetField { field, .. })
                    | Command::CommitField { field, .. }
                    | Command::CancelField { field }
                    | Command::OpeningList { field }
                    | Command::OpenedList { field } => field,
                    other => panic!("read back as another command: {other:?}"),
                };
                assert!(same(&field), "the command's name reads back");
            }

            let event = encode_event(&Event::ListOpens {
                document: DocumentId(1),
                field: name.clone(),
            })
            .expect("a list's grant crosses");
            within_a_link_a_level(&event, levels, "a list's grant");
            let Ok(Event::ListOpens { field, .. }) = decode_event(&event) else {
                panic!("the grant reads back");
            };
            assert!(same(&field), "the grant's name reads back");
            println!("{levels} levels: a field's answer {} bytes", answer.len());
        }
    });
    println!("B01 one name on the wire: {:?}", outcome.processor);
    outcome.assert_within_bounds();
}
