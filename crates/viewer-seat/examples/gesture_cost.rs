//! What a gesture costs the window's own process on either side of the seat, for callgrind to count.
//!
//! ```text
//! cargo build --release -p viewer-confined --bins && cargo build --release -p viewer-seat --example gesture_cost
//! for times in 0 20; do
//!     valgrind --tool=callgrind --callgrind-out-file=/dev/null \
//!         target/release/examples/gesture_cost across turn $times doc/PDF20_AN001-BPC.pdf
//! done
//! ```
//!
//! The first word is the side (`here`, `across`), the second the gesture (`move`, `key`, `scroll`,
//! `turn`). The difference between the two totals, divided by how often it was done, is one gesture: every
//! thread of this process, and nothing of the worker's, which is a process of its own. Each gesture is
//! followed by everything a window asks after one, as `behind_a_pipe`'s test of round trips has it, and
//! what is to be drawn is said to be on the window's surface, since the device's work is the same on both
//! sides. It prints the round trips and the bytes, which need no callgrind.

#![forbid(unsafe_code)]
#![expect(
    clippy::expect_used,
    reason = "a measuring program: what cannot be set up is a run that means nothing"
)]

use std::sync::mpsc::{Receiver, channel};

use pdf_model::view::{Entered, QualifiedName};
use viewer_core::{
    Answer, Command, DocumentId, Edit, Event, Holding, PageTarget, PointerAction, Query, Rendered,
};
use viewer_seat::Seat;

/// Where the pointer goes to, over the page.
const PLACES: [(f32, f32); 2] = [(300.0, 400.0), (310.0, 420.0)];

struct Window {
    seat: Seat,
    woken: Receiver<()>,
}

impl Window {
    fn did(&mut self, command: Command) {
        let events = self.seat.handle(command);
        self.draws(events);
        while self.seat.waits() {
            self.woken.recv().expect("the worker answers");
            let events = self.seat.hear();
            self.draws(events);
        }
        assert!(self.seat.ended().is_none(), "{:?}", self.seat.ended());
    }

    fn draws(&mut self, events: Vec<Event>) {
        for event in events {
            if let Event::NeedsRender(request) = event {
                let drawn = Command::RenderReady {
                    token: request.token,
                    rendered: Rendered::Presented,
                };
                let events = self.seat.handle(drawn);
                self.draws(events);
            }
        }
    }

    /// Asks `query`, and waits where the answer is not there.
    fn asks(&mut self, query: Query<'_>) {
        while !self.seat.knows(query) {
            self.woken.recv().expect("the worker answers");
            let events = self.seat.hear();
            self.draws(events);
        }
        drop(std::hint::black_box(self.seat.query(query)));
    }

    fn asks_all(&mut self, at: (f32, f32)) {
        for query in [
            Query::Frame,
            Query::View,
            Query::CurrentPage,
            Query::Selection,
            Query::Highlight,
            Query::Focus,
            Query::Fields,
            Query::Popups,
            Query::Dirty,
            Query::TimerDue,
            Query::LinkAt(at),
            Query::TextAt(at),
            Query::FieldAt(at),
            Query::Annotation(Holding::At(at)),
        ] {
            self.asks(query);
        }
    }

    /// The first text field on the screen, going on from page to page until there is one.
    fn field(&mut self) -> Option<QualifiedName> {
        let (_, pages) = self.seat.page_of(DocumentId(1))?;
        for _ in 0..pages {
            self.asks(Query::Fields);
            if let Answer::Fields(fields) = self.seat.query(Query::Fields)
                && let Some(field) = fields.first()
            {
                return Some(field.name.qualified.clone());
            }
            self.did(Command::GoTo(PageTarget::Next));
        }
        None
    }
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let [side, gesture, times, path] = words.as_slice() else {
        eprintln!("gesture_cost here|across move|key|scroll|turn TIMES FILE");
        std::process::exit(2);
    };
    let times: usize = times.parse().expect("how often is a number");
    let (wake, woken) = channel();
    let seat = if side == "here" {
        Seat::here(1200, 900, 1.0)
    } else {
        Seat::confined(1200, 900, 1.0, move || {
            let _the_window_has_gone = wake.send(());
        })
    };
    let mut window = Window { seat, woken };
    window.did(Command::Open {
        id: DocumentId(1),
        bytes: std::fs::read(path).expect("the file is there").into(),
        password: None,
        fragment: None,
    });
    let field = if gesture == "key" {
        window.field()
    } else {
        None
    };
    let command = |step: usize| {
        let odd = step % 2 == 1;
        match gesture.as_str() {
            "move" => Command::Pointer {
                at: if odd { PLACES[0] } else { PLACES[1] },
                action: PointerAction::Moved,
            },
            "key" => Command::Edit(Edit::SetField {
                field: field.clone().expect("the document has a field"),
                value: Entered::Text("a".repeat(step.saturating_add(1))),
            }),
            "scroll" => Command::Scroll {
                dx: 0.0,
                dy: if odd { 20.0 } else { -20.0 },
            },
            "turn" if odd => Command::GoTo(PageTarget::Previous),
            _ => Command::GoTo(PageTarget::Next),
        }
    };
    // What a window asks lately is learnt from the first, and both pages have been read.
    let at = |step: usize| match command(step) {
        Command::Pointer { at, .. } => at,
        _ => PLACES[0],
    };
    for step in 0..4 {
        window.did(command(step));
        window.asks_all(at(step));
    }
    let before = window.seat.traffic();
    for step in 4..times.saturating_add(4) {
        window.did(command(step));
        window.asks_all(at(step));
    }
    let crossed = window.seat.traffic().since(&before);
    println!(
        "{side} {gesture} {times}: {} round trips, {} bytes sent, {} received",
        crossed.round_trips, crossed.bytes_sent, crossed.bytes_received
    );
}
