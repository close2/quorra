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
};
use viewer_host::answering::{Answering, NOT_ANSWERED_YET, NotYet};
use viewer_host::attaching::detachable;
use viewer_host::copying::copy_command;
use viewer_host::in_order::{Behind, key_waits};
use viewer_host::keys::SELECT_FIRST;
use viewer_host::panel::{Previews, attachment_preview};
use viewer_host::printing::{Held, PrintLosses, hold};
use viewer_host::revocation_fetch::revocation_locations;
use viewer_host::script_timers::Ticker;
use viewer_host::trusted_list_fetch::referenced_lists;
use viewer_host::{Decided, Key, Keyboard, Mode, Modifiers, System, Waiting, decide};
use viewer_seat::Seat;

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
    viewer: Seat,
    heard: Cell<bool>,
    /// The fields are not among what was heard: the larger answer comes last.
    without_the_fields: Cell<bool>,
}

impl Piped {
    /// [`a_check_box`] open, with nothing heard of it.
    fn opened() -> Self {
        let mut viewer = Seat::here(600, 400, 1.0);
        viewer
            .handle(Command::Open {
                id: DOCUMENT,
                bytes: a_check_box().into(),
                password: None,
                fragment: None,
            })
            .into_iter()
            .for_each(drop);
        Self {
            viewer,
            heard: Cell::new(false),
            without_the_fields: Cell::new(false),
        }
    }

    /// The same with the focus on the check box.
    fn on_the_box() -> Self {
        let mut piped = Self::opened();
        piped
            .viewer
            .handle(Command::Focused(FocusMove::Next))
            .into_iter()
            .for_each(drop);
        assert!(
            matches!(piped.viewer.query(Query::Focus), Answer::Focus { .. }),
            "the page's one control takes the focus"
        );
        piped
    }

    /// The same with a print granted, as a window's dialogue leaves it.
    fn printing() -> Self {
        let mut piped = Self::opened();
        let sheet = Sheet {
            media: None,
            scale: 1.0,
            page_scale: 1.0,
        };
        let granted = piped
            .viewer
            .handle(Command::Print(Printing::Start(sheet)))
            .into_iter()
            .any(|event| matches!(event, Event::Printing { .. }));
        assert!(granted, "the print is the document's to give");
        piped
    }

    /// What `key` comes to.
    fn key(&self, key: Key) -> Decided {
        decide(
            System::Plain,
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
    fn ask(&self, query: Query<'_>) -> Result<Answer<'_>, NotYet> {
        let the_fields = matches!(query, Query::Fields);
        if self.heard.get() && !(the_fields && self.without_the_fields.get()) {
            Ok(self.viewer.query(query))
        } else {
            Err(NotYet)
        }
    }
}

/// Space on a check box turns the box, and Space on the page turns the page. Which of the two it is
/// is not known until the focus is, so until then it is neither, and the window can tell that from a
/// sentence: the press is still owed.
#[test]
fn a_key_is_not_decided_out_of_an_answer_that_has_not_come() {
    let on_the_box = Piped::on_the_box();
    let on_the_page = Piped::opened();
    for piped in [&on_the_box, &on_the_page] {
        let decided = piped.key(Key::Space);
        assert!(matches!(decided, Decided::NotYet), "{decided:?}");
    }

    on_the_box.heard.set(true);
    on_the_page.heard.set(true);
    assert!(matches!(on_the_box.key(Key::Space), Decided::Fill(_)));
    assert!(matches!(
        on_the_page.key(Key::Space),
        Decided::Send(Command::GoTo(PageTarget::Next))
    ));
}

/// The focus alone does not decide it: the annotation it is on may be a check box or a link, and the
/// fields say which.
#[test]
fn a_focus_heard_before_the_fields_decides_nothing() {
    let piped = Piped::on_the_box();
    piped.heard.set(true);
    piped.without_the_fields.set(true);
    let decided = piped.key(Key::Space);
    assert!(matches!(decided, Decided::NotYet), "{decided:?}");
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
    let decided = piped.key(Key::H);
    assert!(matches!(decided, Decided::NotYet), "{decided:?}");
    piped.heard.set(true);
    let decided = piped.key(Key::H);
    assert!(
        matches!(&decided, Decided::Say(said) if said == SELECT_FIRST),
        "{decided:?}"
    );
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

/// What a page would leave out is not known until the page has been answered for, and the page is
/// answered for inside the print alone (ADR 4337 point 5). So the job is neither sent nor refused: the
/// same print is held again when the answer is there.
#[test]
fn a_print_whose_losses_are_not_counted_yet_waits_and_then_goes_on() {
    for level in [PrintLosses::Refuse, PrintLosses::Ask, PrintLosses::Warn] {
        let piped = Piped::printing();
        assert_eq!(hold(&piped, [0], level), Err(NotYet), "{level:?}");
        piped.heard.set(true);
        assert_eq!(
            hold(&piped, [0], level),
            Ok(Held::Print { said: None }),
            "{level:?}"
        );
    }
}

/// Finding 3404-C06. A reader who set this program to print whatever a page leaves out is asked nothing,
/// but the job reads its pages from then on, and one nobody has answered for would end it as a page that is
/// not to print. So the job stands until they are there.
#[test]
fn a_print_at_the_level_print_waits_for_its_pages() {
    let piped = Piped::printing();
    assert_eq!(hold(&piped, [0, 1], PrintLosses::Print), Err(NotYet));
    piped.heard.set(true);
    assert_eq!(
        hold(&piped, [0, 1], PrintLosses::Print),
        Ok(Held::Print { said: None })
    );
    assert!(matches!(
        piped.query(Query::PrintPage(0)),
        Answer::PrintPage(_)
    ));
}

/// "Nothing is selected" is only said where it is known.
#[test]
fn a_copy_is_not_refused_for_a_selection_nobody_has_heard_of() {
    let piped = Piped::opened();
    assert_eq!(copy_command(&piped).err(), Some(NOT_ANSWERED_YET));
    piped.heard.set(true);
    let said = copy_command(&piped).expect_err("nothing is selected");
    assert!(said.contains("nothing on the page is selected"), "{said}");
}

/// "There is none" is only said where the viewer said so: each of the four a window words that way.
#[test]
fn what_nobody_has_said_yet_is_not_none() {
    let piped = Piped::opened();
    assert_eq!(detachable(&piped), Err(NotYet));
    assert_eq!(referenced_lists(&piped), Err(NotYet));
    assert_eq!(revocation_locations(&piped).err(), Some(NotYet));
    assert_eq!(attachment_preview(&piped, "a").err(), Some(NotYet));
    piped.heard.set(true);
    assert_eq!(detachable(&piped), Ok(Vec::new()));
    assert_eq!(referenced_lists(&piped), Ok(Vec::new()));
    assert!(revocation_locations(&piped).is_ok_and(|named| named.urls.is_empty()));
    assert!(attachment_preview(&piped, "a").is_ok_and(|picture| picture.is_none()));
}

/// A preview not heard of is not held as "this file has none", which would stand as long as the
/// document is open.
#[test]
fn a_preview_not_heard_of_is_asked_about_again() {
    let mut held: Previews<u8> = Previews::new();
    assert_eq!(held.picture_heard("a", || Err(NotYet)), Err(NotYet));
    assert_eq!(held.picture_heard("a", || Ok(Some(1))), Ok(Some(&1)));
    assert_eq!(
        held.picture_heard("a", || Err(NotYet)),
        Ok(Some(&1)),
        "one held is not asked about"
    );
}

/// A script's timer, due this many milliseconds after it was set, or not heard of.
struct Timed(Option<u32>);

impl Answering for Timed {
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

/// Where a silence does move a timer: a first one is late by it, and one set in another's place is early by
/// what the other's count had run.
#[test]
fn a_silence_makes_a_first_timer_late_and_a_replaced_one_early() {
    let start = Instant::now();
    let after = |millis| start + Duration::from_millis(millis);
    let wait = |millis| Some(Duration::from_millis(millis));

    let mut first = Ticker::default();
    assert_eq!(first.wake(&Timed(None), start), None);
    assert_eq!(first.wake(&Timed(Some(300)), after(200)), wait(300));

    let mut replaced = Ticker::default();
    assert_eq!(replaced.wake(&Timed(Some(300)), start), wait(300));
    assert_eq!(replaced.wake(&Timed(None), after(100)), None);
    assert_eq!(replaced.wake(&Timed(Some(1000)), after(150)), wait(850));
}

/// What a window asks for before it fetches, answered out of nobody's hold.
struct Crossed;

impl Answering for Crossed {
    fn ask(&self, query: Query<'_>) -> Result<Answer<'_>, NotYet> {
        Ok(match query {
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
        })
    }
}

/// An answer that is owned is read as one that is lent.
#[test]
fn an_answer_nobody_else_holds_is_read_like_a_lent_one() {
    assert_eq!(
        referenced_lists(&Crossed),
        Ok(vec!["https://tl.example/a.xml".to_owned()])
    );
    let named = revocation_locations(&Crossed).expect("it is answered");
    assert_eq!(named.urls, ["http://crl.example.test/root.crl"]);
    assert!(matches!(
        decide(
            System::Plain,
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
