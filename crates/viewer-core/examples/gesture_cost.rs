//! What one gesture costs the thread that answers it: a letter typed into a field, the pointer
//! moved, a drag over the text, or the question which field is under the pointer.
//!
//! ```sh
//! cargo build --release -p viewer-core --example gesture_cost
//! perf stat -e instructions:u target/release/examples/gesture_cost <file.pdf> <page> type 20
//! perf stat -e instructions:u target/release/examples/gesture_cost <file.pdf> <page> type 40
//! ```
//!
//! **The figure is the difference between two runs, over the events between them**: the open and
//! the first reading of the page are in both, and an instruction count does not move with the
//! machine's load (ADR 0312). The program prints how many pages came back with a new list, how many
//! commands ask for the window to be repainted, and the median event's time, which a busy machine
//! makes no figure.

#![expect(
    clippy::print_stdout,
    reason = "an example whose entire output is the measurement"
)]

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pdf_render::DisplayList;
use viewer_core::{
    Answer, Command, DocumentId, Edit, Event, PageTarget, PointerAction, Query, Rendered, Viewer,
};

/// The document this run measures.
const DOCUMENT: DocumentId = DocumentId(1);

/// A window that draws every frame it is asked for at once.
struct Host {
    /// The viewer under measurement.
    viewer: Viewer,
    /// The list each page was last asked to be drawn from.
    lists: HashMap<usize, Arc<DisplayList>>,
    /// How many pages came back with a new list.
    read: usize,
    /// How many commands said that something of the window is to be painted again.
    damaged: usize,
}

impl Host {
    /// Handles one command.
    fn send(&mut self, command: Command) {
        let events: Vec<Event> = self.viewer.handle(command).collect();
        if events.iter().any(|event| matches!(event, Event::Damage(_))) {
            self.damaged = self.damaged.saturating_add(1);
        }
        for event in events {
            let Event::NeedsRender(request) = event else {
                continue;
            };
            let same = self
                .lists
                .insert(request.page, Arc::clone(&request.list))
                .is_some_and(|list| Arc::ptr_eq(&list, &request.list));
            if !same {
                self.read = self.read.saturating_add(1);
            }
            self.viewer
                .handle(Command::RenderReady {
                    token: request.token,
                    rendered: Rendered::Presented,
                })
                .for_each(drop);
        }
    }

    /// The first text field on the screen a person may fill, as the command that enters `value`.
    fn text_field(&self) -> Option<pdf_model::view::QualifiedName> {
        let Answer::Fields(fields) = self.viewer.query(Query::Fields) else {
            return None;
        };
        println!("{} field(s) on the screen", fields.len());
        fields
            .iter()
            .find(|field| {
                !field.read_only && matches!(field.control, pdf_model::form::Control::Text(_))
            })
            .map(|field| field.name.qualified.clone())
    }
}

/// Where the pointer is at `step`: on a path that crosses the middle of the window.
#[expect(
    clippy::cast_precision_loss,
    reason = "a step under 400, which an f32 holds exactly"
)]
fn at(step: usize) -> (f32, f32) {
    (200.0 + (step % 400) as f32, 300.0 + (step % 300) as f32)
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [path, page, mode, events] = arguments.as_slice() else {
        println!(
            "usage: gesture_cost <file.pdf> <page> type|move|drag|still|fieldat|none <events>"
        );
        return;
    };
    let (Ok(bytes), Ok(page), Ok(events)) = (
        std::fs::read(path),
        page.parse::<usize>(),
        events.parse::<usize>(),
    ) else {
        println!("cannot read {path}, or a number is none");
        return;
    };
    let mut host = Host {
        viewer: Viewer::new(1100, 1200, 1.0),
        lists: HashMap::new(),
        read: 0,
        damaged: 0,
    };
    host.send(Command::Open {
        id: DOCUMENT,
        bytes: bytes.into(),
        password: None,
        fragment: None,
    });
    host.send(Command::GoTo(PageTarget::Index(page.saturating_sub(1))));
    let commands: usize = host.lists.values().map(|list| list.commands().len()).sum();
    println!(
        "{} page(s) on the screen, {commands} commands",
        host.lists.len()
    );
    let field = host.text_field();
    if matches!(mode.as_str(), "drag" | "still") {
        host.send(Command::Pointer {
            at: at(0),
            action: PointerAction::Pressed,
        });
    }
    (host.read, host.damaged) = (0, 0);
    let mut spans: Vec<Duration> = Vec::new();
    for step in 0..events {
        let began = Instant::now();
        match mode.as_str() {
            "type" => {
                let Some(field) = &field else {
                    println!("no text field to type into");
                    return;
                };
                let letters = (step % 8).saturating_add(1);
                host.send(Command::Edit(Edit::SetField {
                    field: field.clone(),
                    value: pdf_model::view::Entered::Text("x".repeat(letters)),
                }));
            }
            "move" => host.send(Command::Pointer {
                at: at(step),
                action: PointerAction::Moved,
            }),
            "drag" => host.send(Command::Pointer {
                at: at(step),
                action: PointerAction::Dragged,
            }),
            // The button held and the pointer trembling inside one letter.
            "still" => host.send(Command::Pointer {
                at: at(0),
                action: PointerAction::Dragged,
            }),
            "fieldat" => {
                std::hint::black_box(host.viewer.query(Query::FieldAt(at(step))));
            }
            _ => {}
        }
        spans.push(began.elapsed());
    }
    spans.sort_unstable();
    println!(
        "{mode}: {events} events, {} page list(s) made, {} repaint(s), median {:.2?}",
        host.read,
        host.damaged,
        spans
            .get(spans.len().div_euclid(2))
            .copied()
            .unwrap_or_default(),
    );
}
