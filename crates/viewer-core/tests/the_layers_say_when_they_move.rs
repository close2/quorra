//! `Query::Layers` answers states that more than a panel's own switch moves, so the viewer says
//! when they moved: ISO 32000-2 §8.11.4.3's `/RBGroups` and `/ListMode`, and §12.6.4.13's
//! set-OCG-state action (ADR 9769).

use pdf_syntax::ObjectId;
use viewer_core::{
    Answer, Command, DocumentId, Event, Layer, PageTarget, Query, RestrictionLevel,
    RestrictionPolicy, RestrictionScope, Viewer,
};

const DOCUMENT: DocumentId = DocumentId(1);

/// The two groups of [`layered`]: `First` is on as the document opens and `Second` is off.
const FIRST: ObjectId = ObjectId::new(5, 0);
const SECOND: ObjectId = ObjectId::new(6, 0);

/// The outline item whose action turns `First` off and `Second` on.
const ITEM: ObjectId = ObjectId::new(10, 0);

/// `objects`, numbered from 1 in order, as a file with §7.5.4's cross-reference table.
fn assembled(objects: &[&str]) -> Vec<u8> {
    use std::fmt::Write as _;

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(objects) {
        offsets.push(out.len());
        let _ = writeln!(out, "{number} 0 obj\n{object}\nendobj");
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Two pages, each drawing one of the two groups, whose configuration holds `rest` beside its
/// `/Order`.
fn layered(rest: &str) -> Vec<u8> {
    let catalog = format!(
        "<< /Type /Catalog /Pages 2 0 R /Outlines 9 0 R /OCProperties << /OCGs [5 0 R 6 0 R] \
         /D << /OFF [6 0 R] /Order [5 0 R 6 0 R] {rest} >> >> >>"
    );
    let content = "<< /Length 32 >>\nstream\n/OC /Layer BDC\n0 0 9 9 re f\nEMC\nendstream";
    assembled(&[
        &catalog,
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 7 0 R \
         /Resources << /Properties << /Layer 5 0 R >> >> >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 8 0 R \
         /Resources << /Properties << /Layer 6 0 R >> >> >>",
        "<< /Type /OCG /Name (First) >>",
        "<< /Type /OCG /Name (Second) >>",
        content,
        content,
        "<< /Type /Outlines /First 10 0 R /Last 10 0 R /Count 1 >>",
        "<< /Title (Swap) /Parent 9 0 R \
         /A << /S /SetOCGState /State [/OFF 5 0 R /ON 6 0 R] /PreserveRB false >> >>",
    ])
}

/// A window on [`layered`]'s document, on page one.
fn opened(rest: &str) -> Viewer {
    let mut viewer = Viewer::new(200, 200, 1.0);
    let moved = moves(
        &mut viewer,
        Command::Open {
            id: DOCUMENT,
            bytes: layered(rest).into(),
            password: None,
            fragment: None,
        },
    );
    assert!(!moved, "a host asks for the list when the document opens");
    viewer
}

/// Whether handling `command` says, once, that the layers moved.
fn moves(viewer: &mut Viewer, command: Command) -> bool {
    let said = viewer
        .handle(command)
        .filter(|event| matches!(event, Event::LayersChanged { document } if *document == DOCUMENT))
        .count();
    assert!(said <= 1, "one command says it once");
    said == 1
}

/// The groups the panel lists, with the state of each.
fn shown(viewer: &Viewer) -> Vec<(ObjectId, bool)> {
    let Answer::Layers(layers) = viewer.query(Query::Layers) else {
        return Vec::new();
    };
    layers
        .iter()
        .filter_map(|layer| match layer {
            Layer::Group { group, on, .. } => Some((*group, *on)),
            Layer::Collection { .. } => None,
        })
        .collect()
}

/// ISO 32000-2 §8.11.4.3, Table 99, of `/RBGroups`:
///
/// > If one group is turned ON , all others shall be turned OFF .
#[test]
fn a_radio_button_switch_says_that_the_others_moved() {
    let mut viewer = opened("/RBGroups [[5 0 R 6 0 R]]");
    assert_eq!(shown(&viewer), [(FIRST, true), (SECOND, false)]);
    let on = || Command::SetGroup {
        group: SECOND,
        on: true,
    };
    assert!(moves(&mut viewer, on()));
    assert_eq!(shown(&viewer), [(FIRST, false), (SECOND, true)]);
    assert!(!moves(&mut viewer, on()), "it is on already");
}

#[test]
fn an_action_that_moves_a_layer_says_so() {
    let mut viewer = opened("");
    assert!(moves(&mut viewer, Command::Activate(ITEM)));
    assert_eq!(shown(&viewer), [(FIRST, false), (SECOND, true)]);
    assert!(!moves(&mut viewer, Command::Activate(ITEM)));
}

/// A locked group is out of a person's reach where the reader's level has the lock stand, and the
/// level itself is what the panel offers the switch by.
#[test]
fn a_lock_says_so_when_the_readers_level_moves_it_and_not_when_it_holds() {
    let mut viewer = opened("/Locked [6 0 R]");
    let level =
        |level| Command::Restrict(RestrictionScope::Window(RestrictionPolicy::uniform(level)));
    let _ = moves(&mut viewer, level(RestrictionLevel::Off));
    assert!(moves(&mut viewer, level(RestrictionLevel::On)));
    let refused = Command::SetGroup {
        group: SECOND,
        on: true,
    };
    assert!(!moves(&mut viewer, refused));
    assert_eq!(shown(&viewer), [(FIRST, true), (SECOND, false)]);
}

/// Table 99's `/ListMode` `VisiblePages` lists the groups the pages on the screen refer to, so a
/// page turn is another list; under `AllPages` it is the same one.
#[test]
fn the_list_of_the_visible_pages_moves_with_them() {
    let mut viewer = opened("/ListMode /VisiblePages");
    assert_eq!(shown(&viewer), [(FIRST, true)]);
    assert!(moves(&mut viewer, Command::GoTo(PageTarget::Next)));
    assert_eq!(shown(&viewer), [(SECOND, false)]);

    let mut every = opened("");
    assert!(!moves(&mut every, Command::GoTo(PageTarget::Next)));
}
