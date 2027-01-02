use std::cell::{Cell, RefCell};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use pdf_model::progress::Progress;
use viewer_confined::wire::Question;
use viewer_confined::{Answered as ByMethod, ConfinedError, Method, Reply, Traffic};
use viewer_core::{Command, DocumentId, Event, PageTarget, PointerAction, Query};

use super::{
    Answered, Ask, Batch, Beginning, Coming, Courier, Inbox, Keeper, Over, PACE, Questions, Said,
    Standing, Worker, gather,
};

/// A worker that says something each time it is asked to read on, for as many times as it is given, and
/// refuses the one question it is given to refuse.
#[derive(Default)]
struct Talking {
    reads: usize,
    read: Cell<usize>,
    refuses: Option<Query<'static>>,
    /// How many commands and questions each exchange had.
    exchanges: RefCell<Vec<(usize, usize)>>,
}

impl Worker for Talking {
    fn is_drawing(&self) -> bool {
        false
    }

    fn is_reading(&self) -> bool {
        self.read.get() < self.reads
    }

    fn perform(
        &mut self,
        commands: &[Command],
        questions: &[Query<'_>],
    ) -> Result<Vec<Event>, ConfinedError> {
        self.exchanges
            .borrow_mut()
            .push((commands.len(), questions.len()));
        Ok(Vec::new())
    }

    fn read_on(&mut self, _: &[Query<'_>]) -> Result<Vec<Event>, ConfinedError> {
        self.read.set(self.read.get().saturating_add(1));
        Ok(vec![Event::Dirty {
            document: DocumentId(1),
            dirty: true,
        }])
    }

    fn anticipate(&mut self) -> Result<Vec<Event>, ConfinedError> {
        Ok(Vec::new())
    }

    fn asks_methods(&mut self, _: &[Method]) {}

    fn by_method(&mut self, _: &Method) -> Result<ByMethod, ConfinedError> {
        Ok(ByMethod::Allowed(viewer_core::Allowed::Freely))
    }

    fn read_ahead(&mut self) -> Result<(), ConfinedError> {
        Ok(())
    }

    fn offer_machine_faces(&mut self) {}

    fn answer(&mut self, question: Query<'_>) -> Result<Reply, ConfinedError> {
        if self.refuses == Some(question) {
            return Err(ConfinedError::Refused {
                detail: "not this".to_owned(),
            });
        }
        Ok(Reply::Dirty(true))
    }

    fn traffic(&self) -> Traffic {
        Traffic::default()
    }
}

/// A courier of a document nothing is held of.
fn courier<'a>(asks: &'a mpsc::Receiver<Ask>, inbox: &'a Inbox, wake: &'a dyn Fn()) -> Courier<'a> {
    let beginning = Beginning {
        keeper: Keeper::of(DocumentId(1)),
        questions: Questions::default(),
        lends_faces: false,
        progress: Progress::new(),
    };
    Courier::new(asks, inbox, wake, beginning)
}

fn perform(command: Command, number: u64) -> Ask {
    Ask::Perform {
        command: Some(Box::new(command)),
        number,
        questions: vec![Question::of(Query::Dirty)],
        methods: Vec::new(),
    }
}

fn scroll(number: u64) -> Ask {
    perform(Command::Scroll { dx: 0.0, dy: 1.0 }, number)
}

/// **A window that takes nothing is told one thing and no more**, however long the worker goes on saying
/// something: a worker that a document has taken over cannot fill this process with it.
#[test]
fn at_most_one_thing_about_a_page_waits_for_the_window() {
    let mut worker = Talking {
        reads: usize::MAX,
        ..Talking::default()
    };
    let (ask, asks) = mpsc::channel();
    let inbox = Inbox::default();
    std::thread::scope(|scope| {
        scope.spawn(move || {
            std::thread::sleep(PACE.saturating_mul(10));
            drop(ask);
        });
        let ended = courier(&asks, &inbox, &|| {}).next(&mut worker);
        assert!(matches!(ended, Ok(None)));
    });
    assert_eq!(worker.read.get(), 1, "asked for no more while that waits");
    assert_eq!(inbox.take().map(|said| said.events.len()), Some(1));
}

/// A worker that answers at once is asked once in [`PACE`] and not in a circle.
#[test]
fn a_page_is_asked_for_at_a_pace() {
    let mut worker = Talking {
        reads: 6,
        ..Talking::default()
    };
    let (ask, asks) = mpsc::channel();
    let inbox = Inbox::default();
    let began = Instant::now();
    std::thread::scope(|scope| {
        let (inbox, ask) = (&inbox, ask);
        let (woken, wake) = mpsc::channel();
        scope.spawn(move || {
            // The window takes each thing it is woken for, and goes after the last.
            for _ in 0..6 {
                wake.recv_timeout(Duration::from_secs(60))
                    .expect("something is said");
                inbox.take();
            }
            drop(ask);
        });
        let wake = || {
            let _the_window_has_gone = woken.send(());
        };
        let ended = courier(&asks, inbox, &wake).next(&mut worker);
        assert!(matches!(ended, Ok(None)));
    });
    assert_eq!(worker.read.get(), 6);
    assert!(began.elapsed() >= PACE.saturating_mul(5), "a pace is kept");
}

/// What may go down together does, in order, with the questions among it; what may not begins the next.
#[test]
fn small_commands_go_down_together() {
    let mut standing = Standing::default();
    let mut waiting = vec![
        scroll(2),
        Ask::Answer(Question::of(Query::View)),
        perform(Command::GoTo(PageTarget::Next), 3),
        perform(Command::Report, 4),
        scroll(5),
    ]
    .into_iter();
    let (batch, left) = gather(scroll(1), &mut standing, || waiting.next());
    assert_eq!(batch.commands.len(), 3);
    assert_eq!(standing.through, 3);
    assert_eq!(standing.questions.len(), 2, "what was asked, and once");
    let left = left.expect("the report goes by itself");
    let (batch, left) = gather(left, &mut standing, || waiting.next());
    assert!(matches!(batch.commands[..], [Command::Report]));
    assert!(matches!(left, Some(Ask::Perform { number: 5, .. })));
}

/// A press may move the focus and what was typed is judged by itself, so neither goes with what is behind
/// it ([`crate::kept_edits::together`]).
#[test]
fn what_is_kept_can_be_told_from_what_goes_with_it() {
    let press = |action| Command::Pointer {
        at: (1.0, 1.0),
        action,
    };
    let mut standing = Standing::default();
    let mut waiting = vec![
        perform(press(PointerAction::Pressed), 2),
        perform(press(PointerAction::Moved), 3),
    ]
    .into_iter();
    let first = perform(press(PointerAction::Moved), 1);
    let (batch, left) = gather(first, &mut standing, || waiting.next());
    assert_eq!(batch.commands.len(), 2);
    assert_eq!(standing.through, 2);
    let left = left.expect("what comes behind the press waits");
    let (batch, _) = gather(left, &mut standing, || waiting.next());
    assert_eq!(batch.commands.len(), 1);
    assert_eq!(standing.through, 3);
}

/// No more go down in one exchange than the socket's buffer is sure to take.
#[test]
fn no_more_than_the_bound_go_down_together() {
    let mut sent = 1;
    let (batch, left) = gather(scroll(1), &mut Standing::default(), || {
        sent += 1;
        Some(scroll(sent))
    });
    assert_eq!(batch.commands.len(), super::MOST_TOGETHER);
    assert!(
        left.is_none(),
        "nothing is taken that would then have to wait"
    );
}

/// A question the worker refuses is refused in its words once, though it is asked behind every command.
#[test]
fn a_refusal_is_said_once() {
    let mut worker = Talking {
        refuses: Some(Query::Dirty),
        ..Talking::default()
    };
    let (ask, asks) = mpsc::channel();
    // The second does not go with the first, so there are two exchanges.
    ask.send(perform(Command::Report, 1)).expect("sent");
    ask.send(perform(Command::Report, 2)).expect("sent");
    drop(ask);
    let inbox = Inbox::default();
    let over = courier(&asks, &inbox, &|| {}).serve(&mut worker, None, None);
    assert!(matches!(over, Over::TheWindowWent), "{over:?}");
    assert_eq!(*worker.exchanges.borrow(), [(1, 1), (1, 1)]);
    let said = inbox.take().expect("something was said");
    assert_eq!(said.refusals.len(), 1, "{:?}", said.refusals);
    assert!(matches!(
        said.answers[..],
        [Answered {
            reply: Reply::None,
            ..
        }]
    ));
}

/// A question asked by itself brings no answer to those that stand: nothing has changed for them.
#[test]
fn a_question_alone_is_answered_alone() {
    let mut worker = Talking::default();
    let (_ask, asks) = mpsc::channel();
    let inbox = Inbox::default();
    let mut courier = courier(&asks, &inbox, &|| {});
    let mut answered = |ask| {
        let batch: Batch = gather(ask, &mut courier.standing, || None).0;
        courier.exchange(&mut worker, &batch).expect("done")
    };
    answered(perform(Command::Report, 1));
    let said = answered(Ask::Answer(Question::of(Query::View)));
    let [answer] = &said.answers[..] else {
        panic!("one answer: {:?}", said.answers)
    };
    assert_eq!(answer.question.as_query(), Query::View);
    assert_eq!(
        answer.through,
        Some(1),
        "after the command that was performed"
    );
}

/// Of two things said before the window took either, the later answer stands, an answer only the earlier
/// has keeps the command it was given after, and one of a page that has come since is of no command.
#[test]
fn what_is_said_later_takes_the_place_of_what_was() {
    let answered = |query, dirty, through| Answered {
        question: Question::of(query),
        reply: Reply::Dirty(dirty),
        through: Some(through),
    };
    let inbox = Inbox::default();
    inbox.put(Said {
        answers: vec![
            answered(Query::Dirty, false, 1),
            answered(Query::View, false, 1),
            answered(Query::Focus, false, 1),
        ],
        through: 1,
        coming: Coming::Page,
        ..Said::default()
    });
    inbox.put(Said {
        answers: vec![answered(Query::Dirty, true, 2)],
        through: 2,
        ..Said::default()
    });
    let said = inbox.take().expect("both");
    let through = |query| {
        said.answers
            .iter()
            .find(|answer| answer.question.as_query() == query)
            .map(|answer| answer.through)
    };
    assert_eq!(through(Query::Dirty), Some(Some(2)));
    assert_eq!(through(Query::View), Some(Some(1)));
    assert_eq!(through(Query::Focus), Some(None));
    assert_eq!(said.through, 2);
    assert!(inbox.take().is_none());
}
