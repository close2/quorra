//! The list of commands a test gives two windows, and the picture that came of it.

use pdf_model::view::Entered;
use viewer_core::{
    Answer, Command, Edit, Find, FindDirection, FocusMove, PageTarget, PointerAction, Query,
    Selection, Zoom,
};

use super::support::Window;

/// Places a pointer goes to on every document, over the page and beside it.
pub(crate) const PLACES: [(f32, f32); 6] = [
    (300.0, 400.0),
    (120.0, 110.0),
    (200.0, 250.0),
    (450.0, 160.0),
    (90.0, 700.0),
    (2.0, 2.0),
];

/// The recorded list, but for what is done with the fields of the document.
pub(crate) fn recorded() -> Vec<Command> {
    let mut commands = Vec::new();
    for at in PLACES {
        for action in [
            PointerAction::Moved,
            PointerAction::Pressed,
            PointerAction::Released,
        ] {
            commands.push(Command::Pointer { at, action });
        }
    }
    let drag = |at, action| Command::Pointer { at, action };
    commands.extend([
        drag(PLACES[1], PointerAction::Pressed),
        drag(PLACES[3], PointerAction::Dragged),
        drag(PLACES[3], PointerAction::Released),
        Command::Select(Selection::All),
        Command::Select(Selection::None),
        Command::Focused(FocusMove::Next),
        Command::Focused(FocusMove::Next),
        Command::Focused(FocusMove::Previous),
        Command::Find(Find::Start {
            needle: "the".to_owned(),
            direction: FindDirection::Forward,
        }),
        Command::Find(Find::Continue),
        Command::Find(Find::Stop),
        Command::Zoom {
            zoom: Zoom::In,
            at: Some(PLACES[0]),
        },
        Command::Scroll { dx: 10.0, dy: 60.0 },
        Command::Scroll { dx: 0.0, dy: -20.0 },
        Command::GoTo(PageTarget::Next),
        Command::Zoom {
            zoom: Zoom::FitWidth,
            at: None,
        },
        Command::GoTo(PageTarget::Last),
        Command::GoTo(PageTarget::Previous),
        Command::GoTo(PageTarget::First),
        Command::Resize {
            width: 500,
            height: 640,
            scale: 1.0,
        },
        Command::Zoom {
            zoom: Zoom::FitPage,
            at: None,
        },
        Command::Undo,
        Command::Undo,
        Command::Redo,
        Command::Report,
    ]);
    commands
}

/// A command as it can be given twice.
pub(crate) type Recorded = Box<dyn Fn() -> Command>;

/// What is typed into and pressed on the fields that stand on `window`'s first page: the places are the
/// document's, and are given to both sides alike.
pub(crate) fn on_the_fields(window: &Window) -> Vec<Recorded> {
    let Answer::Fields(fields) = window.seat.query(Query::Fields) else {
        return Vec::new();
    };
    let mut commands: Vec<Recorded> = Vec::new();
    for field in fields.iter().take(4) {
        let Some(widget) = field.widgets.first() else {
            continue;
        };
        let [left, top, _, _, right, bottom, _, _] = widget.quad;
        let at = (f32::midpoint(left, right), f32::midpoint(top, bottom));
        for action in [PointerAction::Pressed, PointerAction::Released] {
            commands.push(Box::new(move || Command::Pointer { at, action }));
        }
        let field = field.name.qualified.clone();
        commands.push(Box::new(move || {
            Command::Edit(Edit::SetField {
                field: field.clone(),
                value: Entered::Text("7".to_owned()),
            })
        }));
    }
    commands
}

/// The pages of the frame: which, where, how large, and every pixel.
pub(crate) type Picture = Vec<(usize, (f32, f32), (u32, u32), Vec<u8>)>;

pub(crate) fn pixels(window: &Window) -> Picture {
    let Answer::Frame(frames) = window.seat.query(Query::Frame) else {
        return Vec::new();
    };
    frames
        .iter()
        .map(|frame| {
            (
                frame.page,
                frame.origin,
                (frame.raster.width, frame.raster.height),
                frame.raster.data.clone(),
            )
        })
        .collect()
}
