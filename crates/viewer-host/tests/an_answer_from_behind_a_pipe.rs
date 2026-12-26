//! The decisions of `viewer-host` taken from an answer that crossed a pipe: one nobody else holds
//! (ADR 10458), and one that has not come yet (ADR 10459).
//!
//! The first has to come to what the same answer lent comes to. The second must never be taken for
//! "there is nothing": a key would do something else, a print would go out without its warning, and a
//! timer would lose what it had counted.

use std::cell::Cell;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use pdf_signature::revocation::wanted::Wanted;
use viewer_core::{
    Answer, Command, DocumentId, Event, FocusMove, PageTarget, Printing, Query, Selected, Sheet,
    Viewer,
};
use viewer_host::answering::{Answering, NOT_ANSWERED_YET, NotYet};
use viewer_host::in_order::{Behind, key_waits};
use viewer_host::keys::SELECT_FIRST;
use viewer_host::printing::{Held, NOT_COUNTED_YET, PrintLosses, hold};
use viewer_host::revocation_fetch::revocation_locations;
use viewer_host::script_timers::Ticker;
use viewer_host::trusted_list_fetch::referenced_lists;
use viewer_host::{Decided, Key, Keyboard, Mode, Modifiers, Waiting, decide};

/// The identity the one document is opened under.
const DOCUMENT: DocumentId = DocumentId(1);

/// Two pages, the first with a check box.
fn a_check_box() -> Vec<u8> {
    use std::fmt::Write as _;
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] >> >>",
        "<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Annots [5 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Btn /T (box) /Rect [20 150 40 170] /F 4 \
         /AS /Off /V /Off /AP << /N << /Yes 6 0 R /Off 6 0 R >> >> >>",
        "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length 0 >>\nstream\n\nendstream",
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A viewer whose answers cross a pipe: until they are heard there are none.
struct Piped {
    viewer: Viewer,
    heard: Cell<bool>,
}

impl Piped {
    /// [`a_check_box`] open, with nothing heard of it.
    fn opened() -> Self {
        let mut viewer = Viewer::new(600, 400, 1.0);
        viewer
            .handle(Command::Open {
                id: DOCUMENT,
                bytes: a_check_box().into(),
                password: None,
                fragment: None,
            })
            .for_each(drop);
        Self {
            viewer,
            heard: Cell::new(false),
        }
    }

    /// The same with the focus on the check box.
    fn on_the_box() -> Self {
        let mut piped = Self::opened();
        piped
            .viewer
            .handle(Command::Focused(FocusMove::Next))
            .for_each(drop);
        assert!(
            matches!(piped.viewer.query(Query::Focus), Answer::Focus { .. }),
            "the page's one control takes the focus"
        );
        piped
    }

    /// What `key` comes to.
    fn key(&self, key: Key) -> Decided {
        decide(
            self,
            key,
            Modifiers::NONE,
            Mode::Reading,
            Waiting::Nothing,
            Keyboard::Page,
        )
    }
}

impl Answering for Piped {
    fn query(&self, query: Query<'_>) -> Answer<'_> {
        self.ask(query).unwrap_or(Answer::None)
    }

    fn ask(&self, query: Query<'_>) -> Result<Answer<'_>, NotYet> {
        if self.heard.get() {
            Ok(self.viewer.query(query))
        } else {
            Err(NotYet)
        }
    }
}

/// Space on a check box turns the box, and Space on the page turns the page. Which of the two it is
/// is not known until the focus is, so until then it is neither, and the person is told.
#[test]
fn a_key_is_not_decided_out_of_an_answer_that_has_not_come() {
    let on_the_box = Piped::on_the_box();
    let on_the_page = Piped::opened();
    for piped in [&on_the_box, &on_the_page] {
        match piped.key(Key::Space) {
            Decided::Say(said) => assert_eq!(said, NOT_ANSWERED_YET),
            other => panic!("Space came to {other:?} before anything was heard"),
        }
    }

    on_the_box.heard.set(true);
    on_the_page.heard.set(true);
    assert!(matches!(on_the_box.key(Key::Space), Decided::Fill(_)));
    assert!(matches!(
        on_the_page.key(Key::Space),
        Decided::Send(Command::GoTo(PageTarget::Next))
    ));
}

/// A key that operates no control is decided without asking, so nothing holds it up.
#[test]
fn a_key_that_names_its_own_work_needs_no_answer() {
    let piped = Piped::on_the_box();
    assert!(matches!(piped.key(Key::Z), Decided::Send(Command::Undo)));
}

/// "Select some text first" is only said where it is known that none is selected.
#[test]
fn a_markup_is_not_refused_for_a_selection_nobody_has_heard_of() {
    let piped = Piped::opened();
    let said = |piped: &Piped| match piped.key(Key::H) {
        Decided::Say(said) => said,
        other => panic!("a highlight with nothing heard or selected came to {other:?}"),
    };
    assert_eq!(said(&piped), NOT_ANSWERED_YET);
    piped.heard.set(true);
    assert_eq!(said(&piped), SELECT_FIRST);
}

/// While something waits, a key whose control is not known yet waits too: carrying out what is before
/// it is what brings the answer.
#[test]
fn a_key_on_a_control_not_heard_of_waits_in_its_turn() {
    let piped = Piped::opened();
    let turn = Command::GoTo(PageTarget::Next);
    let behind: VecDeque<Behind> = [Behind::new(turn, &piped.viewer, DOCUMENT)].into();
    let waits = |piped: &Piped| key_waits(piped, Key::Space, Modifiers::NONE, &behind);
    assert!(waits(&piped), "it may be a control's");
    piped.heard.set(true);
    assert!(!waits(&piped), "it is the page's");
}

/// What a page would leave out is not known until the page has been answered for, and a job is not
/// spooled on that at any level (ADR 4337 point 5).
#[test]
fn a_print_whose_losses_are_not_counted_yet_is_not_sent() {
    let mut piped = Piped::opened();
    let granted = piped
        .viewer
        .handle(Command::Print(Printing::Start(Sheet {
            media: None,
            scale: 1.0,
            page_scale: 1.0,
        })))
        .any(|event| matches!(event, Event::Printing { .. }));
    assert!(granted, "the print is the document's to give");
    for level in PrintLosses::ALL {
        assert_eq!(
            hold(&piped, [0], level),
            Held::Refuse(NOT_COUNTED_YET.to_owned()),
            "{level:?}"
        );
    }
    piped.heard.set(true);
    assert_eq!(
        hold(&piped, [0], PrintLosses::Ask),
        Held::Print { said: None }
    );
}

/// A script's timer, due this many milliseconds after it was set, or not heard of.
struct Timed(Option<u32>);

impl Answering for Timed {
    fn query(&self, query: Query<'_>) -> Answer<'_> {
        self.ask(query).unwrap_or(Answer::None)
    }

    fn ask(&self, query: Query<'_>) -> Result<Answer<'_>, NotYet> {
        match query {
            Query::TimerDue => self.0.map(|due| Answer::TimerDue(Some(due))).ok_or(NotYet),
            _ => Ok(Answer::None),
        }
    }
}

/// A silence in the middle of a wait takes nothing off what has been waited.
#[test]
fn a_timer_goes_on_counting_while_there_is_no_answer() {
    let start = Instant::now();
    let after = |millis| start + Duration::from_millis(millis);
    let mut ticker = Ticker::default();
    assert_eq!(
        ticker.wake(&Timed(Some(300)), start),
        Some(Duration::from_millis(300))
    );
    assert_eq!(ticker.wake(&Timed(None), after(100)), None);
    assert_eq!(
        ticker.wake(&Timed(Some(300)), after(200)),
        Some(Duration::from_millis(100))
    );
}

/// What a window asks for before it fetches, answered out of nobody's hold.
struct Crossed;

impl Answering for Crossed {
    fn query(&self, query: Query<'_>) -> Answer<'_> {
        match query {
            Query::TrustedListReferences => {
                Answer::TrustedListReferences(vec!["https://tl.example/a.xml".to_owned()].into())
            }
            Query::RevocationLocations => Answer::RevocationLocations(
                vec![Wanted {
                    position: 1,
                    serial_number: vec![0x10],
                    crls: vec!["http://crl.example.test/root.crl".to_owned()],
                    ocsp: Vec::new(),
                    certificates: Vec::new(),
                }]
                .into(),
            ),
            Query::Selection => Answer::Selected(Selected {
                text: "word".to_owned().into(),
                quads: vec![[0.0; 8]],
            }),
            _ => Answer::None,
        }
    }
}

/// An answer that is owned is read as one that is lent.
#[test]
fn an_answer_nobody_else_holds_is_read_like_a_lent_one() {
    assert_eq!(referenced_lists(&Crossed), ["https://tl.example/a.xml"]);
    assert_eq!(
        revocation_locations(&Crossed).urls,
        ["http://crl.example.test/root.crl"]
    );
    assert!(matches!(
        decide(
            &Crossed,
            Key::H,
            Modifiers::NONE,
            Mode::Reading,
            Waiting::Nothing,
            Keyboard::Page
        ),
        Decided::Send(Command::Edit(_))
    ));
}
