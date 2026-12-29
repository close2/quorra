//! Review 2496's B01 at the C ABI: the chain of 4096 fields whose `/T` is each one 64 KiB string,
//! flattened for a C caller (ADRs 4693, 4741).
//!
//! Run alone in a child under a processor-time and a memory bound (review 2498's harness C8),
//! because the defect this guards against asks for about 512 GiB of names and must fail this test,
//! not the machine.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture's numbers are small sums, and a fixture that cannot be built is \
              a test fault to say loudly"
)]

#[path = "../../../tools/conformance/test-support/counting_allocator.rs"]
mod counting_allocator;
#[path = "../../../tools/conformance/test-support/hostile_shapes.rs"]
mod hostile_shapes;

use std::sync::Arc;
use std::time::Duration;

use pdf_model::form::Control;
use pdf_model::view::{FieldName, QualifiedName};
use pdf_syntax::ObjectId;
use viewer_core::{FormField, FormWidget};
use viewer_ffi::{EventKind, Form, Session, Status, TextKind};

/// The chain's depth, as `pdf-model`'s `tests/hostile_forms.rs` builds it.
const LEVELS: usize = 4096;
/// Each level's partial name's length: one 64 KiB `/T`, the same string at every level.
const PARTIAL: usize = 64 << 10;

/// One field a level, each the child of the one above and each with one widget: what
/// `Query::Fields` answers for the chain's page, names linked as the field tree links them.
fn chain() -> Vec<FormField> {
    let partial: Arc<str> = Arc::from("a".repeat(PARTIAL));
    let mut name = QualifiedName::root(Arc::clone(&partial));
    let mut fields = Vec::with_capacity(LEVELS);
    for level in 0..LEVELS {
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

/// The page's fields flatten with one link a field and the shared partial name once, and a
/// caller asking one field's qualified name is handed its text, made for that field. 64 MiB,
/// counted, is the claim; thirty seconds of processor time is the guard against a body that never
/// ends (ADR 5021).
#[test]
fn a_deep_chains_fields_reach_a_c_caller_one_link_each() {
    let bounds = hostile_shapes::Bounds::new(Duration::from_secs(30), 64 << 20).counted_by(
        counting_allocator::count_from_here,
        counting_allocator::peak,
    );
    let outcome = hostile_shapes::in_a_child(bounds, || {
        let form = Form::of(&chain());
        assert_eq!(form.len(), LEVELS, "one field a level");
        assert_eq!(form.links_len(), LEVELS, "one link a level");
        let bottom = form.name_link(LEVELS - 1).expect("the bottom field");
        let (parent, partial) = form.link(bottom).expect("its link");
        assert_eq!(parent, form.name_link(LEVELS - 2).ok(), "its parent's link");
        assert_eq!(
            form.partial(partial).expect("its partial name").len(),
            PARTIAL,
            "the partial name is `/T` whole"
        );
        // The hundredth level's, 6.5 MB: the bottom's text alone is 268 MB, past any bound a
        // test of the rest could hold, and is the caller's to ask for.
        assert_eq!(
            form.name(99, TextKind::Qualified)
                .expect("the hundredth field's name")
                .len(),
            100 * (PARTIAL + 1) - 1,
            "the qualified text a caller asks for joins every level's above it"
        );
    });
    println!(
        "B01 at the C ABI: peak {:?} bytes, {:?}",
        outcome.peak, outcome.processor
    );
    outcome.assert_within_bounds();
}

/// 2496-B01's chain on one page, as `pdf-model`'s `tests/hostile_forms.rs` builds it: object 3 a
/// string of [`PARTIAL`] bytes, and from object 4 [`LEVELS`] text fields each `/T 3 0 R`, each
/// followed by its widget; each field's `/Kids` its widget and the next field. The last object is
/// the page listing every widget.
fn long_partial_chain() -> Vec<u8> {
    let first = 4;
    let page_number = first + 2 * LEVELS;
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [{first} 0 R] >> >>")
            .into_bytes(),
        format!("<< /Type /Pages /Kids [{page_number} 0 R] /Count 1 >>").into_bytes(),
        format!("({})", "a".repeat(PARTIAL)).into_bytes(),
    ];
    for level in 0..LEVELS {
        let field = first + 2 * level;
        let parent = if level == 0 {
            String::new()
        } else {
            format!("/Parent {} 0 R", field - 2)
        };
        let kids = if level + 1 == LEVELS {
            format!("[{} 0 R]", field + 1)
        } else {
            format!("[{} 0 R {} 0 R]", field + 2, field + 1)
        };
        objects.push(format!("<< /FT /Tx /T 3 0 R {parent} /Kids {kids} >>").into_bytes());
        objects.push(
            format!("<< /Type /Annot /Subtype /Widget /Rect [0 0 1 1] /F 4 /Parent {field} 0 R >>")
                .into_bytes(),
        );
    }
    let widgets: Vec<String> = (0..LEVELS)
        .map(|level| format!("{} 0 R", first + 2 * level + 1))
        .collect();
    objects.push(
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [{}] >>",
            widgets.join(" ")
        )
        .into_bytes(),
    );
    hostile_shapes::file(&objects, 1, "")
}

/// A C caller asking the size of the bottom field's qualified name — 256 MiB as text — is told it
/// from the link, and one reading a name sixteen levels down is handed it in its own buffer; the
/// grant of the bottom field's list, `QUORRA_EVENT_LIST_OPENS`, describes it the same way. No copy
/// of a name is made whole (ADR 4933). 64 MiB, counted, is the claim, and thirty seconds of
/// processor time the guard against a body that never ends (ADR 5021).
#[test]
fn a_deep_fields_name_reaches_a_c_caller_only_in_its_own_room() {
    let bounds = hostile_shapes::Bounds::new(Duration::from_secs(30), 64 << 20).counted_by(
        counting_allocator::count_from_here,
        counting_allocator::peak,
    );
    let outcome = hostile_shapes::in_a_child(bounds, || {
        let whole = LEVELS * (PARTIAL + 1);
        let form = Form::of(&chain());
        let mut needed = 0_usize;
        // SAFETY: `form` and `needed` are live for the call, and a null buffer of no room is the
        // two-call idiom's first call.
        let code = unsafe {
            viewer_ffi::abi::quorra_field_name(
                &raw const form,
                LEVELS - 1,
                TextKind::Qualified as u32,
                std::ptr::null_mut(),
                0,
                &raw mut needed,
            )
        };
        assert_eq!(code, Status::BufferTooSmall.code(), "asked for the size");
        assert_eq!(needed, whole, "the bottom name's bytes and its NUL");

        let sixteen = 16 * (PARTIAL + 1);
        let mut room = vec![0_u8; sixteen];
        // SAFETY: `room` is writable for its length, which is the `cap` given.
        let code = unsafe {
            viewer_ffi::abi::quorra_field_name(
                &raw const form,
                15,
                TextKind::Shown as u32,
                room.as_mut_ptr().cast(),
                room.len(),
                &raw mut needed,
            )
        };
        assert_eq!(
            code,
            Status::Ok.code(),
            "the name fits the room it asked for"
        );
        assert_eq!(needed, sixteen, "sixteen levels and a NUL");
        assert_eq!(room[PARTIAL], b'.', "a PERIOD between the partial names");
        assert_eq!(room[sixteen - 1], 0, "the NUL");
        drop(room);
        drop(form);

        let mut session = Session::new(400, 300, 1.0);
        drop(session.open(1, long_partial_chain(), None, None));
        let page = session.reads().fields().expect("the page's fields");
        let bottom = page
            .field_name(LEVELS - 1)
            .expect("the bottom field")
            .qualified
            .clone();
        drop(page);
        assert_eq!(bottom.len() + 1, whole, "the bottom field of the chain");
        let events = session.opening_list(bottom);
        let granted = (0..events.len())
            .find(|index| events.kind(*index) == Ok(EventKind::ListOpens))
            .expect("a list of a form with no XFA opens at once");
        // SAFETY: `events` and `needed` are live for the call; the buffer is null.
        let code = unsafe {
            viewer_ffi::abi::quorra_events_describe(
                &raw const events,
                granted,
                std::ptr::null_mut(),
                0,
                &raw mut needed,
            )
        };
        assert_eq!(code, Status::BufferTooSmall.code(), "asked for the size");
        assert_eq!(needed, whole, "the grant names the bottom field");
    });
    println!(
        "B01 one name at the C ABI: peak {:?} bytes, {:?}",
        outcome.peak, outcome.processor
    );
    outcome.assert_within_bounds();
}
