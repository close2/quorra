//! The viewer: opens a PDF and shows it.
//!
//! ``text
//! cargo run --release -p viewer-ui --bin quorra -- document.pdf
//! ``
//!
//! `--page N` opens at a page, and so does ISO 32000-2 Annex O's fragment identifier —
//! `document.pdf#page=5`, `#nameddest=Chapter3`, `#zoom=150,0,792` — which this program splits off
//! the argument and `viewer-core` carries out, saying by name what it cannot.
//! Arrows, Page Up and Down or Space turn pages, Home and End jump,
//! `+` and `-` zoom and **Ctrl + the wheel zooms about the pointer**, the wheel alone scrolls
//! whatever is under it, `a` selects the whole page and dragging selects part of it, `o` shows
//! the sidebar — §12.3.3's outline, §8.11's layers and §7.11.4's embedded files — `s` saves what
//! was changed beside the document, `?` shows the third-party notices this binary carries,
//! Escape quits. The window title shows the page's own label where the document states one
//! (§12.4.2), the page number, and how many things on the page could not be drawn; the things
//! themselves are printed.
//!
//! # What is here and what is not
//!
//! This is **consumer #1 of `viewer-core`** and a **tier-2 host**: everything about documents,
//! pages, zoom, links and actions is in that crate, and what is left here is a window, a
//! keyboard, a GPU and the two decisions a host owns — which files a document may name, and what
//! to do when it asks for a password.
//!
//! And **chrome** (ADR 0142): `viewer_ui::chrome` draws a sidebar of this program's own — §12.3.3's
//! outline, §8.11.4.3's layers with their switches, and §7.11.4's embedded files — because winit is
//! a window and an event loop and there is no toolkit here to ask for a tree view. A native host
//! would use its platform's, from the same three queries; what is host-specific is the drawing, not
//! the data.
//!
//! Tier 2 means the pixels never cross the boundary: `viewer-core` hands over a display list and
//! a target, this draws it onto the surface with `render-raster`, and answers `Rendered::Presented`.
//! A tier-1 host would take the raster back instead; the protocol is otherwise identical, which
//! is the property that makes the interface worth having.
//!
//! # Reporting incomplete pages
//!
//! When the interpreter cannot draw something — an unsupported font, a shading — it is said out
//! loud. A viewer that renders a page missing half its content and looks confident about it is
//! worse than one that admits the gap, and the person looking at it is the only one in a
//! position to judge whether what is missing matters.
//!
//! # Where the rest of it is
//!
//! This file is the launch path and nothing else: the arguments, the two threads it starts, and
//! the event loop it hands them to. The window's state is [`app::App`] and every other module is
//! an `impl` block on it, one per thing a host does — because a host is a list of decisions
//! rather than a layer, and a reader looking for one of them should not have to read the others.
//!
//! | module | what it owns |
//! |---|---|
//! | [`arguments`] | the command line, and the settings that precede a document |
//! | [`trace`] | `--trace`'s topics, and the sentence each line says |
//! | [`timing`] | the launch timeline and what every frame cost |
//! | [`app`] | the window's state, its title, and the lists a document states once |
//! | [`dispatch`] | commands into `viewer-core` and what this window does about each event |
//! | [`files`] | the filesystem, which rule 2 leaves entirely to a host |
//! | [`sidebar`] | the panel this program draws, and where the pointer is with respect to it |
//! | [`typing`] | the keyboard inside a field's value, and the clipboard (its `impl App` in five children, ADR 2424) |
//! | [`find`] | Annex O's `search`: the bar, its steps, and the colour over what it found |
//! | [`overlays`] | the geometry drawn over the page, in colours no clause states |
//! | [`presentation`] | §12.4.4's clock and the transitions it draws |
//! | [`surface`] | the graphics device or the processor's window, and one frame on it |
//! | [`renderer`] | the graphics device on a thread of its own, and the frames that cross back |
//! | [`composer`] | the processor on a thread of its own, for the window that has no device |
//! | [`stale`] | the reprojection a slow view change shows until the real frame lands |
//! | [`access`] | §14.7's tree handed to AccessKit |
//! | [`window`] | winit's callbacks and the key table |
//!
//! [`arguments`]: mod@arguments

#![forbid(unsafe_code)]
#![expect(
    clippy::expect_used,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "a command-line application: stdout is a reporting channel and a panic on a \
              missing display is the intended failure"
)]

// **`#[path]` on every one of them, and cargo is why.** A binary's crate root resolves `mod x`
// against its *own* directory, which here is `src/bin` — where cargo also discovers one binary
// target per file. So the modules of this program would each become a program, and naming the
// directory explicitly is what keeps these modules from becoming as many binaries.
#[path = "quorra/access.rs"]
mod access;
#[path = "quorra/app.rs"]
mod app;
#[path = "quorra/arguments.rs"]
mod arguments;
#[path = "quorra/arrivals.rs"]
mod arrivals;
#[path = "quorra/blackout.rs"]
mod blackout;
#[path = "quorra/cadence.rs"]
mod cadence;
#[path = "quorra/choosing.rs"]
mod choosing;
#[path = "quorra/commands.rs"]
mod commands;
#[path = "quorra/comments.rs"]
mod comments;
#[path = "quorra/composer.rs"]
mod composer;
#[path = "quorra/context_menu.rs"]
mod context_menu;
#[path = "quorra/dispatch.rs"]
mod dispatch;
#[path = "quorra/files.rs"]
mod files;
#[path = "quorra/filing.rs"]
mod filing;
#[path = "quorra/find.rs"]
mod find;
#[path = "quorra/finds.rs"]
mod finds;
#[path = "quorra/lists.rs"]
mod lists;
#[path = "quorra/media_window.rs"]
mod media_window;
#[path = "quorra/message_line.rs"]
mod message_line;
#[path = "quorra/noting.rs"]
mod noting;
#[path = "quorra/overlays.rs"]
mod overlays;
#[path = "quorra/pictures.rs"]
mod pictures;
#[path = "quorra/presentation.rs"]
mod presentation;
#[path = "quorra/printer.rs"]
mod printer;
#[path = "quorra/remembering.rs"]
mod remembering;
#[path = "quorra/settings.rs"]
mod settings;
#[path = "quorra/sidebar.rs"]
mod sidebar;
#[path = "quorra/signatures.rs"]
mod signatures;
#[path = "quorra/smaller.rs"]
mod smaller;
#[path = "quorra/start.rs"]
mod start;
#[path = "quorra/surface.rs"]
mod surface;
#[path = "quorra/timing.rs"]
mod timing;
#[path = "quorra/title.rs"]
mod title;
#[path = "quorra/tools.rs"]
mod tools;
#[path = "quorra/trace.rs"]
mod trace;
#[path = "quorra/typing.rs"]
mod typing;
#[path = "quorra/unsaved_changes.rs"]
mod unsaved_changes;
#[path = "quorra/window.rs"]
mod window;

use viewer_core::{Command, DocumentId, Event, PageTarget, RestrictionPolicy};
use viewer_seat::Seat;
// The device renderer and the stand-in policy are `viewer-device`'s, named here so that every
// module of this window reaches them as `crate::renderer` and `crate::stale` (ADR 2052).
use viewer_device::{renderer, stale};
use viewer_ui::chrome::Chrome;
use winit::event_loop::{ControlFlow, EventLoop};

use crate::app::{App, Launching};
use crate::arguments::{Arguments, arguments, spawn_instancing};
use crate::timing::Launch;

/// The third-party notices this binary is obliged to carry, printed by `--licences`.
///
/// Both licences covering the compiled-in standard 14 fonts require a *binary* distribution to
/// reproduce their notices "in the documentation and/or other materials provided with the
/// distribution" (ADR 0133). `include_str!` rather than a path, for the same reason the fonts
/// themselves are `include_bytes!`d: a notice that can go missing between the binary and the file
/// system is not carried by the binary.
///
/// `--licenses` is accepted too. The project spells it the other way and a person typing the
/// other spelling wants the same thing.
///
/// **The text is [`viewer_host::NOTICE`]** and this is the same constant under this binary's own
/// name. The obligation is every host's — the two native ones ship the same font programs — and it
/// has a key in all three ([`viewer_host::WindowAct::Notices`], ADR 0526).
///
/// `--licences` prints the crates' notices after it, from the `THIRD-PARTY-NOTICES` file the release
/// archive puts beside this program (ADR 6934).
const NOTICE: &str = viewer_host::NOTICE;

/// The document this program opens first.
///
/// The names after it are `viewer_host::Documents`', which hands out the next one whenever a
/// second document is opened beside this one — a `/NewWindow true` on §12.6.4.3's remote go-to
/// (ADRs 1263, 1264).
const DOCUMENT: DocumentId = DocumentId(0);

/// The decisions `viewer_host::policy` says are a host's, as a person typed them.
///
/// One struct because they are one thing and they are all answered before any document is read:
/// a policy applied halfway through is not a policy. Every one of them defaults to what this
/// program did before the word for it existed.
struct Policies {
    /// How much of what a document asserts over its reader this run obeys (`CLAUDE.md`).
    restrictions: RestrictionPolicy,
    /// §12.8.1's anchors, §8.10.4's target documents and §8.11.4.4's reader, as typed.
    reader: viewer_host::ReaderWords,
    /// Whether §10.8.3's separation simulation is what this reader asked for.
    separations: bool,
    /// Whether this window plays a sound itself: `viewer_host::sound::Hearing::plays_here`.
    plays_here: bool,
}

/// What the opening thread hands the window: the viewer it made, the events the open produced, and
/// who plays this window's sounds, which that thread looked up before the open (ADR 9352).
type Opened = (Seat, Vec<Event>, viewer_host::sound::Hearing);

/// Text from outside this program — a document's, a worker's, a dropped or typed file's name — as
/// this host prints it: through the hosts' one escape, so that nothing a document says writes an
/// escape sequence to the reader's terminal (ADR 4040; review 2483's J04 and 2501's I03, ADR 4392).
fn said(text: &str) -> String {
    viewer_host::untrusted::said(text, viewer_host::untrusted::SENTENCE_BYTES)
}

/// Reads the file and opens it, wherever this is called from.
///
/// Split out of `main` because it is called on a thread of its own — see the comment at the call
/// site — so it returns the viewer it made and the events it produced rather than touching an
/// `App` that is being built on another thread at the same time.
///
/// **Rule 2 lives here**: the host owns the filesystem, and this is the only place a path becomes
/// bytes.
///
/// The policy values arrive as one [`Policies`] rather than one argument apiece, because they are
/// one thing — the decisions `viewer_host::policy` says are a host's — and because five of them
/// beside a path is past what a reader can hold in their head.
fn open_document(
    path: &std::path::Path,
    opens_at: Option<usize>,
    fragment: Option<&str>,
    policies: Policies,
) -> (Seat, Vec<Event>) {
    let Policies {
        restrictions,
        reader,
        separations,
        plays_here,
    } = policies;
    // Open on disk rather than read whole: the core reads the trailer, the table and the objects
    // page one needs through the handle, and a document's size stops being its cost (ADR 0809).
    let bytes = match pdf_syntax::FileBytes::on_disk(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            viewer_host::say!("cannot open {}: {error}", path.to_string_lossy());
            std::process::exit(1);
        }
    };
    // No viewport yet: the window does not exist and may not for another 50 ms. The core renders
    // nothing into one with no extent, which is exactly right — there is nothing to render into.
    let mut viewer = viewer_host::loading::viewer((0, 0));
    // Before the document rather than after it, for the same reason the sandbox decision is made
    // before anything opens: a policy applied halfway through is not a policy. Nothing an open
    // does is restricted, so this is about where the value *belongs* rather than about an
    // operation it would otherwise miss.
    drop(
        viewer.handle(Command::Restrict(viewer_core::RestrictionScope::Window(
            restrictions,
        ))),
    );
    // This window has no control of a toolkit's to lay over a check box, so the page shows one
    // where the file gives it no look (ADR 11363).
    drop(viewer.handle(Command::Delegate(
        pdf_model::view::WidgetAppearances::Operated,
    )));
    // **§12.8.1's third question, §8.10.4's target documents and §8.11.4.4's two categories about
    // the reader, answered by whoever started this program and by nobody else.** Rule 2: the core
    // has no filesystem and no clock, so the party that turns `--trust-anchors` into RFC 5280
    // section 6.1.1's inputs (d) and (b), and `--reference-files` into bytes, is this one — and
    // which of those bytes a reference names is decided in the core by §14.4's identifier, never
    // here by a path. Here rather than on the launch path because nothing about it is needed to
    // show page one (`CLAUDE.md` principle 2), and with no directory named it reads nothing at
    // all. The audience decides which layers the first interpretation draws, so it too goes
    // before the document (ADRs 1039, 1101, 1106, 1580).
    let supply = reader.commands();
    for command in supply.commands {
        drop(viewer.handle(command));
    }
    // This window plays a RIFF WAVE clip itself where its sound helper is there, so a rendition
    // is judged for that player, and for this machine's where it is not (ISO 32000-2 §13.2.2,
    // ADRs 3350, 3417).
    drop(viewer.handle(Command::PlaysHere(plays_here)));
    // And shows a clip's pictures itself, in its screen annotation, beside the clip's sound (RFC
    // 0015 section 6, ADRs 3538, 3545).
    drop(viewer.handle(Command::ShowsVideoHere(plays_here)));
    for refusal in supply
        .refused
        .into_iter()
        .chain(viewer.reference_refusals().iter().map(ToString::to_string))
    {
        // Said out loud rather than swallowed: a person who named six files and got four anchors
        // or four target documents would otherwise read verdicts and pages computed under a supply
        // they did not make (trap 5).
        viewer_host::say!("note: {refusal}");
    }
    // **§10.8.3's simulation, before the document for `Command::Restrict`'s reason**: it decides
    // what colour every mark of the first interpretation is, and a preference applied after the
    // page has been drawn would have drawn the other picture first (ADR 1228).
    drop(viewer.handle(Command::Separations(separations)));
    let mut events: Vec<Event> = viewer.handle(Command::Open {
        id: DOCUMENT,
        bytes,
        password: None,
        fragment: fragment.map(str::to_owned),
    });
    // After the fragment rather than before it: Annex O's parameters are what the *URI* asked
    // for and `--page` is what the person at the keyboard asked for a moment later, so where
    // both name a page the second one wins.
    if let Some(page) = opens_at {
        let turned: Vec<Event> =
            viewer.handle(Command::GoTo(PageTarget::Index(page.saturating_sub(1))));
        events.extend(turned);
    }
    (viewer, events)
}

/// The arrangement a page is drawn by while it is read (ADRs 1855, 1871): page one at launch, and
/// the page a turn brings on.
///
/// The window's frame of one page is the processor's composition of it onto the window's ground,
/// which is what the device window's processor lane and `--cpu`'s composing thread both draw, so
/// either window takes the same drawing.
pub(crate) fn drawing_ahead() -> viewer_host::Ahead {
    viewer_host::Ahead::new(
        render_cpu::CpuRasterizer::new().with_medium(pdf_render::Medium::WINDOW),
        Box::new(
            |foreseen: viewer_core::Foreseen, window: viewer_host::loading::Window| {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "a panel's width and a line's height in pixels, which are hundreds"
                )]
                let edge = (window.inset as f32, window.row as f32);
                surface::in_the_window(
                    foreseen.target,
                    foreseen.origin,
                    edge,
                    (window.width, window.height),
                )
            },
        ),
    )
}

#[expect(
    clippy::too_many_lines,
    reason = "the launch path in the order it runs, which a split into helpers would hide"
)]
fn main() {
    let mut launch = Launch::new();
    let Arguments {
        path,
        also,
        trace,
        processor,
        backend,
        backend_asked_for,
        opens_at,
        fragment,
        settings,
        reader,
        proxy_pages,
        supersample,
        coverage,
        mut keeper,
        errand,
    } = arguments(launch.began);
    // On the terminal, where this window says what it has to say.
    for owed in keeper.owed() {
        viewer_host::tell!("note: {owed}");
    }
    let look = reader.look;
    let viewer_host::Settings {
        restrictions,
        links,
        remote_documents,
        embedded_documents,
        submissions,
        separations,
        launched_documents,
        media_files,
        import_data,
        full_screen,
        print_losses,
        ..
    } = settings;
    // Copied rather than moved: the policy goes to the thread that opens the document *and* stays
    // with the window, which is what the menu edits and what the next document opened inherits
    // (ADR 1145).
    let standing = viewer_host::Restrictions::new(restrictions)
        .with(viewer_host::ActLevel::EmbeddedDocuments(embedded_documents))
        .with(viewer_host::ActLevel::Submissions(submissions))
        .with(viewer_host::ActLevel::Scripts(reader.scripts))
        .with(viewer_host::ActLevel::LaunchedDocuments(launched_documents))
        .with(viewer_host::ActLevel::MediaFiles(media_files))
        .with(viewer_host::ActLevel::ImportedData(import_data))
        .with(viewer_host::ActLevel::FullScreen(full_screen))
        .with(viewer_host::ActLevel::PrintLosses(print_losses))
        .with(viewer_host::ActLevel::Links(links))
        .with(viewer_host::ActLevel::RemoteDocuments(remote_documents));
    let archive = reader.archive.clone();
    let trusting = reader.trusting();
    let typing_language = reader.typing_language.clone();
    let words = reader.clone();
    let preferences = viewer_host::Preferences::stated(&reader);
    launch.mark("arguments");

    // **The document opens on a thread of its own, and this is the launch path's one lever that
    // is ours.** What the window needs is a chain of three steps that must happen in order and on
    // this thread — an event loop, a window, a graphics device — and on this machine that chain
    // costs 50 to 90 ms (ADR 0179, ADR 0182). Reading a document depends on none of it, and costs
    // 21 ms on ISO 32000-2's 101 318 objects. Done one after the other those are 110 ms; done side
    // by side they are the longer of the two.
    //
    // `viewer-core`'s rule 4 is "no threads the core was not handed", and this keeps it: the core
    // is *made* on that thread and moved back, so it is still single-threaded and still owns none
    // of its own scheduling. What crosses is a `Seat` and a `Vec<Event>`, both `Send`.
    //
    // **And the thread is a [`viewer_host::Loading`]**, so that page one's interpretation publishes
    // how far it has got, and a page that outlasts `WARN` is a bar in the title rather than a
    // window that waits for it (ADR 1811).
    // **And page one drawn while it is read** (ADR 1855): the read on the opening thread, its
    // list handed over in parts, and each part drawn on a thread of its own into the window's
    // target once the read has run `GLIMPSE_AFTER` — so a page that reads for seconds is on the
    // window as it stands, and its first frame is finished from that drawing rather than drawn.
    let ahead = Some(drawing_ahead());
    let opening = viewer_host::Loading::start({
        let path = path.clone();
        let fragment = fragment.clone();
        let ahead = ahead.clone();
        move || {
            // One look for the sound helper, which only the first sound starts (ADR 3417), and
            // on this thread rather than in front of it: an environment read, the program's own
            // path and up to three file lookups, which page one does not need and which `main`
            // made the opening wait for (review 2309's P07, ADR 9352). It is here, before the
            // open, because the core is told where a clip plays before any document is in it.
            let hearing = viewer_host::sound::Hearing::of_a_playing_window();
            let policies = Policies {
                restrictions,
                reader,
                separations,
                plays_here: hearing.plays_here(),
            };
            let (mut viewer, mut events) =
                open_document(&path, opens_at, fragment.as_deref(), policies);
            // **And page one interpreted on the same thread, before the window asks for it**
            // (ADR 1531). The device takes 24 to 33 ms to come up and the document is ready long
            // before it, so the page's interpretation — its fonts, its images, its display list —
            // is done in time this thread would otherwise spend waiting to be joined, and the
            // first `Resize` goes straight to the render.
            match &ahead {
                Some(ahead) => events.extend(ahead.anticipate(&mut viewer)),
                None => events.extend(viewer.anticipate()),
            }
            (viewer, events, hearing)
        }
    });

    // **And the graphics instance on a second thread** (ADR 0185): a `wgpu::Instance` is the driver
    // loader, it needs no window either, and raster measured it at roughly 80% of what bringing a
    // device up blocks for (their ADR 0014, answering `doc/QUORRA_FEEDBACK.md` section 8.2). Its
    // own thread rather than the document's, and the difference is not style: the device *needs*
    // the instance and does not need the document, so the instance is joined before the presenter
    // is built and the document after it — one thread for both would make the first join wait for
    // the second's work.
    //
    // **Not under `--cpu`, and that is the whole of the flag's meaning.** Creating the instance
    // *is* loading the driver, so a run that will not draw on the device must not make one: the
    // thread is not spawned, `resumed` builds no presenter, and nothing in the process opens an
    // ICD, so a driver that faults while loading cannot take `--cpu` down with it (ADR 0221).
    let instancing = spawn_instancing(processor, backend);

    let chrome = match Chrome::new() {
        Ok(chrome) => Some(chrome),
        Err(problem) => {
            viewer_host::say!("note: no panel: {problem}");
            None
        }
    };
    launch.mark("chrome fonts");

    let mut app = App::new(Launching {
        path,
        also,
        fragment,
        trace,
        processor,
        proxy_pages,
        supersample,
        coverage,
        backend,
        backend_asked_for,
        standing,
        archive,
        trusting,
        reader: words,
        typing_language,
        preferences,
        separations,
        chrome,
        opening: Some(opening),
        ahead,
        instancing,
        launch,
        look,
        keeper,
    });

    // Its own step, so that the event loop's below is `EventLoop::new` and nothing of this
    // program's (ADR 6238).
    app.errand = errand;
    app.launch.mark("window state");
    let event_loop = EventLoop::new().expect("an event loop requires a display server");
    // The proxy is the only way into this loop from another thread: the accessibility bridge, the
    // `submit-form` thread and the chrome's machine-face search each wake it with a clone. Taken here rather than where the bridge comes up, because
    // `ActiveEventLoop` — which is all a running loop hands its callbacks — cannot make one.
    app.waker = Some(event_loop.create_proxy());
    // A face the chrome asked the machine for lands on another thread, and the line that drew a
    // box for want of it is drawn again when the loop wakes (ADR 1406).
    if let (Some(chrome), Some(waker)) = (app.chrome.as_ref(), app.waker.clone()) {
        chrome.wake_with(move || {
            // A loop that has already exited has nothing left to draw the face into.
            let _ = waker.send_event(());
        });
    }
    app.launch.mark("event loop");
    // Redraw on request rather than continuously: a document viewer is idle almost all the time,
    // and a spinning loop would drain a battery for nothing.
    event_loop.set_control_flow(ControlFlow::Wait);
    event_loop.run_app(&mut app).expect("event loop failed");
    drop(app);
    if let Some(refused) = viewer_host::start::goes_back() {
        viewer_host::say!("{refused}");
        std::process::exit(2);
    }
}
