//! What a host asks of the viewer.
//!
//! One enum, and every variant is something a person did or something a worker finished. There
//! is deliberately no command that means "recompute": what has to be redrawn is this crate's
//! deduction, not the host's, because a host that had to know would be reimplementing the
//! scheduler.

use pdf_render::Raster;
use pdf_syntax::{FileBytes, ObjectId, Secret};

use crate::event::Screen;
use crate::recipient::RecipientSecret;
use crate::viewer::{DocumentId, RenderToken};

/// One thing a host asks the viewer to do.
#[derive(Debug)]
pub enum Command {
    /// Open a document from bytes, under a host-chosen identity.
    ///
    /// Bytes rather than a path, because rule 2 says the host owns the filesystem. The identity
    /// is the host's so that it can name the same document in a later command without waiting
    /// for an event to tell it what the document was called.
    ///
    /// The password is §7.6.4.1's, where the host already has one. A document that needs one
    /// and was given none — or the wrong one — produces [`crate::Event::PasswordRequired`] and
    /// no open document, which is the prompt this project has owed since encryption landed.
    ///
    /// The fragment is Annex O's, and it is the text after `#` in the URI the bytes came from,
    /// exactly as the URI spells it. **Undecoded**: percent-decoding is done per argument after
    /// the fragment is split on its own separators, because a `%26` inside a destination's name is
    /// data rather than a separator. Splitting the *URI* is the host's — RFC 3986 is not this
    /// crate's business and a host that opened a file from a path has no fragment to give.
    Open {
        /// What the host will call this document.
        id: DocumentId,
        /// The file, as the host holds it: whole in memory, or open on disk and read where
        /// its offsets point ([`FileBytes::on_disk`], ADR 0809). The host still owns the file
        /// system — it opened the file and chose how to hold it — and the core reads through
        /// what it was handed, never a path.
        bytes: FileBytes,
        /// §7.6.4.1's user or owner password, where one is already known.
        ///
        /// A [`Secret`] rather than a `String` because this enumeration derives [`Debug`] and two
        /// hosts trace a command by printing one — see [`pdf_syntax::secret`] for what that cost and
        /// what the type carries instead.
        password: Option<Secret>,
        /// Annex O's fragment identifier — the text after `#`, or nothing.
        fragment: Option<String>,
    },
    /// §12.4.4: the host has entered or left presentation mode.
    ///
    /// **The third host-supplied policy value, beside [`Self::Restrict`] and [`Self::Delegate`],
    /// and it is here because §12.4.4.2 makes a *state machine* depend on it.** That clause's
    /// NOTE 3 says an interactive processor "needs to respect navigation nodes only when in
    /// presentation mode", so whether an arrow key steps through a page's own states or turns the
    /// page is decided by something no state machine over a file can see: full screen is chrome
    /// and chrome is the host's (rule 5), so the host is the only party that knows.
    ///
    /// **This is not a second way to say something the host can already say.** A host that drives
    /// [`Self::Tick`] is running §12.4.4.1's clock, and this crate went on deducing "a
    /// presentation is running" from that until §12.4.4.2 was read properly (ADR 0135, amended by
    /// ADR 0316): a presentation a person steps through by hand sends no ticks at all, so the
    /// deduction answers *no* for exactly the case the clause is about.
    ///
    /// Two things happen when it arrives, both the clause's:
    ///
    /// - Entering makes the page's `/PresSteps` node current, in every open document, and saves
    ///   §8.11's group states. NOTE 2: "\[i]nteractive PDF processors need to save the state of
    ///   optional content groups when a user enters presentation mode and restore it when
    ///   presentation mode ends."
    /// - Leaving restores them and leaves no current node.
    ///
    /// Applies to every open document and to every one opened afterwards, until it is sent again,
    /// which is [`Self::Delegate`]'s rule and for [`Self::Delegate`]'s reason: it is a fact about
    /// the *window* rather than about any one file.
    Present(PresentationMode),
    /// Time has passed, in milliseconds — ISO 32000-2 §12.4.4.1's `/Dur`, driven by the host.
    ///
    /// **Rule 3: this crate has no clock.** A presentation advances by itself, and the only way
    /// a state machine with no clock can know that a second went by is to be told. A host
    /// showing a presentation sends these; a host reading a document sends none, and nothing
    /// advances. What a tick does *not* say is whether a presentation is running — that is
    /// [`Self::Present`], because a person stepping through a slide show by hand sends no ticks.
    ///
    /// > If no Dur entry is specified in the page object, the page shall not advance
    /// > automatically.
    ///
    /// So a page stating no `/Dur` swallows every tick, and NOTE 1's other half — "\[t]he user
    /// can advance the page manually before the specified time has expired" — is
    /// [`Self::GoTo`], which resets the clock because it changes the page.
    Tick {
        /// How long since the last tick, in milliseconds.
        millis: u32,
    },
    /// Close a document and forget everything derived from it.
    Close(DocumentId),
    /// Make an already-open document the one commands apply to.
    Focus(DocumentId),
    /// The viewport changed size, or moved to a display with a different scale.
    ///
    /// Width and height are **device** pixels and `scale` is the ratio of device pixels to
    /// logical ones — 2.0 on a doubled display. Both, rather than logical pixels alone, because
    /// a page must be rasterised at the resolution it will be shown at: rendering at the
    /// logical size and letting the compositor scale it up is exactly the blur this project's
    /// first principle exists to avoid.
    Resize {
        /// Viewport width in device pixels.
        width: u32,
        /// Viewport height in device pixels.
        height: u32,
        /// Device pixels per logical pixel.
        scale: f32,
    },
    /// Show another page of the focused document.
    GoTo(PageTarget),
    /// Change the magnification of the focused document, holding one point of the viewport still.
    ///
    /// `at` is a point of the viewport in device pixels, and it is what makes a wheel zoom feel
    /// like magnification rather than like a jump: the page grows about the thing being pointed
    /// at instead of about the middle of the window. `None` is the viewport's centre, which is
    /// what a keyboard `+` has to mean because it names no point.
    ///
    /// Nothing in the standard decides this — §12.3.2.1's magnification is a *document's*
    /// opinion about where to look (ADR 0162) and this is a reader's — so it is a documented
    /// choice, argued in ADR 0166.
    Zoom {
        /// How large the page is to be drawn.
        zoom: Zoom,
        /// The viewport point to keep still, in device pixels; `None` for its centre.
        at: Option<(f32, f32)>,
    },
    /// Move the page under the viewport by a device-pixel delta.
    ///
    /// Positive `dy` moves the *content* up, which is what a wheel scrolling down does. Clamped
    /// to the rendered page: a viewer that let a page be scrolled out of sight would be
    /// answering a question nobody asked.
    Scroll {
        /// Horizontal delta in device pixels.
        dx: f32,
        /// Vertical delta in device pixels.
        dy: f32,
    },
    /// Put the focused document back at a view [`crate::Query::View`] answered with.
    ///
    /// **The absolute half of a vocabulary that is otherwise relative, and it exists because a
    /// host cannot reconstruct a view out of the commands that made it.** [`Self::GoTo`] states a
    /// page and [`Self::Zoom`] states a magnification, but the third part of a view — how far the
    /// page is scrolled under the viewport — has only [`Self::Scroll`], which is a *delta* the
    /// viewer clamps. A host that had watched every scroll it sent still could not say where the
    /// reader is, because what it sent and what the clamp kept are two different numbers.
    ///
    /// **A host does not compose one of these; it echoes one.** The value comes from
    /// [`crate::Answer::View`] and goes back unchanged, which is what makes the restore exact
    /// rather than close: the same `f32`s in both directions, with no arithmetic in between to
    /// round. Replaying the three commands instead — the page, then the magnification, then a
    /// scroll of the difference — reaches the same place only to within a rounding of the
    /// subtraction, and it requires a host to know which of the three resets the others.
    ///
    /// The three parts are applied as one: the page moves first, because a turn is what zeroes
    /// the scroll; then the magnification, because it is what the scroll is measured in; then the
    /// scroll itself. A page that moved raises [`crate::Event::PageChanged`] exactly as
    /// [`Self::GoTo`] does, because the reader is looking at a different page and §12.6.3's
    /// notification does not care which command moved them.
    ///
    /// **What it is for**, and the reason it is a command rather than an instrument: a confined
    /// worker that dies is one page's breach rather than the document's end (ADR 0734), and the
    /// host that starts another one has to put the reader back where they were. Nothing on this
    /// boundary could say where that was.
    View(Viewing),
    /// Go back to the view the reader was at before their latest jump, or forward again after a
    /// step back (ADR 2805).
    ///
    /// The window's history of views is this crate's and not a host's, so that every host offers
    /// the same one and a script's `app.goBack` walks the history a person walks: a jump — a
    /// destination followed, or a page named outright — leaves a view behind, and a step along
    /// the history restores one exactly as [`Self::View`] does. A step with nowhere to go is said
    /// out loud and moves nothing.
    History(Retrace),
    /// How much of what a document asserts about its reader this viewer obeys.
    ///
    /// **The one policy value in this crate, and the host is the only place it can come from.**
    /// Rule 2's principle exactly: a document's restrictions — §7.6.4.2's Table 22, §12.8.2.2's
    /// `/DocMDP` — are the *reader's* to set, and how much a person's own program obeys somebody
    /// else's file is not something a state machine over the file can know. `CLAUDE.md` states
    /// it: "**it shall always be possible to turn them off**".
    ///
    /// Applies to every open document and to every operation after it, until it is sent again.
    /// [`RestrictionPolicy::default`] is what a host that never sends it gets, and every entry of
    /// that is [`RestrictionLevel::Off`] — the level `CLAUDE.md` says "shall always be possible",
    /// chosen as the default because the sentence before it is "\[t]hey are low priority" and the
    /// one after it is "this program is the reader's" (ADR 1144).
    ///
    /// **One level per operation** (ADR 1144), which is a variant's shape rather than a message
    /// added — `doc/ui-boundary.md`'s own preference, and the mechanism that makes every consumer
    /// fail to compile. A person who will be asked before a copy leaves the program is not thereby
    /// a person who wants to be asked before every keystroke into a form field, and one level for
    /// all five operations could not say so. [`RestrictionPolicy::uniform`] is that one level for
    /// all of them.
    ///
    /// **And one *scope* per policy**, which is
    /// the same mechanism a second time and for the same kind of reason. The paragraph above is
    /// about the window and stays true of [`RestrictionScope::Window`]; what it could not say is
    /// *for this document, ask before copying*, because a level set to catch one suspicious file
    /// caught every other file the window would ever open.
    /// [`RestrictionScope::Document`] is that sentence, as departures from the window's levels
    /// that last as long as the document does. ADR 1145.
    Restrict(RestrictionScope),
    /// A person pressed copy: §7.6.4.2's bit 5, asked as an operation rather than read as a
    /// readback.
    ///
    /// **The message `doc/todo/38` said this crate owed, and the reason it could not be a
    /// query.** [`crate::Query::Selection`] is what a drag asks sixty times a second in order to
    /// draw a highlight, and [`crate::Query::LogicalSelection`] is the same readback in
    /// §14.8.2.5's other order; refusing either would refuse the highlight, and neither can raise
    /// an event, so neither can carry [`RestrictionLevel::Ask`]. §7.6.4.2's Table 22 bit 5 is
    /// about taking text *out of* the document —
    ///
    /// > Copy or otherwise extract text and graphics from the document
    ///
    /// — and only a host can say that this is what is happening, because only a host owns a
    /// clipboard. So the gesture is a command, the policy is consulted exactly where every other
    /// operation's is, and what comes back is [`crate::Event::Copied`].
    ///
    /// **§14.9's tree is deliberately not on this path.** Table 22's own row carves it out — "for
    /// the limited purpose of providing this content to assistive technology, a PDF reader should
    /// behave as if this bit was set to 1" — and [`crate::Query::AccessibilityTree`] is therefore a
    /// query still, gated by nothing.
    Copy,
    /// A person asked to print: §7.6.4.2's bit 3, asked as an operation, and then the intent
    /// the pages are interpreted under.
    ///
    /// **A command for [`Self::Copy`]'s reason** — Table 22's bit 3 is "\[p]rint the document", so
    /// printing has to be refusable, askable and warnable at the four levels `CLAUDE.md` names,
    /// and a [`crate::Query`] can raise no event and so can carry none of them.
    ///
    /// **And a *mode* rather than a single message, because two clauses require the intent to be
    /// held and then let go.** §8.11.4.5 states the duration outright:
    ///
    /// > When a document is printed by an interactive PDF processor, usage application
    /// > dictionaries with an event type Print shall be applied over the current states of
    /// > optional content groups. These changes shall persist only for the duration of the print
    /// > operation; then all groups shall revert to their prior states.
    ///
    /// So a print operation has a beginning and an end, and [`Printing::Finish`] is the end the
    /// clause requires. §12.5.3's Table 167 asks the same of the annotations — bit 3 decides the
    /// printed page and bit 6 the screen — and §12.5.6.22 of a watermark's media.
    ///
    /// **What the window shows while it is held is the printed page**, which is RFC 0004's
    /// preview and costs nothing extra: the intent is stated on the document's own view state, so
    /// every page on the screen is re-interpreted under it and what a reader sees is what
    /// [`crate::Query::PrintPage`] will hand the printer.
    ///
    /// The pages themselves are pulled one at a time by [`crate::Query::PrintPage`], which
    /// answers nothing until this has been granted. ADR 1180.
    Print(Printing),
    /// A person asked for this document as ISO 19005 (PDF/A), at one target, under one profile.
    ///
    /// **A command for [`Self::Print`]'s reason**: the conversion is a whole new file made of the
    /// document's own pages, which is Table 22's bit 11 — "\[a]ssemble the document (insert,
    /// rotate, or delete pages …)" — the operation `pdf_archive_convert`'s conversion asks too, so
    /// it has to be refusable, askable and warnable at the reader's level and a [`crate::Query`]
    /// could carry none of them.
    ///
    /// **And a grant rather than the conversion**, because the converter is
    /// `pdf_archive_convert`'s, a crate the host links and this one does not: what comes back is
    /// [`crate::Event::Archiving`] carrying the file, and the host runs the verb through the one shared executor `doc/questions/A54`
    /// settled, writes the file and says the report's lines (`viewer_host::archiving`). A profile
    /// is named rather than typed for the same reason: the list is `pdf_archive_convert::profiles`'s,
    /// compiled in once, and the host that runs the conversion is the one that can refuse a name
    /// it does not hold. ADR 1954.
    Archive(Archiving),
    /// §12.8.1's third question: whom this reader believes, and what it will accept not knowing.
    ///
    /// **The sixth host-supplied policy value, and the one ADR 1039 named and left unbuilt.** That
    /// decision settled that a trust store is "an input to path validation, supplied by the host",
    /// priced a compiled-in root programme and the platform's certificate store, and refused both
    /// *as defaults* — "a host that wants either reads it and passes the anchors in". This is the
    /// passing in. RFC 5280 section 6.1.1 makes the anchors input (d) and says whose choice they
    /// are: "The selection of a trust anchor is a matter of policy."
    ///
    /// It passes `doc/ui-boundary.md`'s test for a message the same way [`Self::Restrict`] does,
    /// and for a sharper version of the same reason. A state machine over a file cannot know whom
    /// its reader believes; worse, a file that could name its own anchors would be vouching for
    /// itself, which is the one thing a trust store exists to prevent. So the value comes from
    /// outside the document, from the only party with a filesystem and a clock to read it with.
    ///
    /// **[`pdf_signature::trust::Supply::none`] is the default and nothing changes for a host that
    /// never sends this**: every signature answers [`pdf_signature::trust::Trust::NoAnchorSupplied`]
    /// and every sentence `crate::notes` prints about the third question is the one it prints
    /// with no anchor supplied (ADR 0215).
    ///
    /// Applies to every open document and to every one opened afterwards, until it is sent again,
    /// which is [`Self::Restrict`]'s rule and for [`Self::Restrict`]'s reason: it is a fact about
    /// the *reader* rather than about any one file. What a document already said about itself is
    /// worded again when it arrives, because the answer to the third question has changed.
    Trust(TrustPolicy),
    /// §7.6.5.1's reader identity: the certificate and private key that open a document encrypted
    /// by a public-key security handler, or `None` for no key.
    ///
    /// ISO 32000-2 §7.6.5.1: "the PDF reader shall scan the recipient list for which the content
    /// is encrypted and shall attempt to find a match with a certificate that belongs to the
    /// user." Which certificate belongs to the user is a question no file can answer, so it is
    /// [`Self::Trust`]'s shape for [`Self::Trust`]'s reason: the host reads the two files, in the
    /// unconfined process, and hands their bytes in (ADR 1134 decision 2, ADR 2822).
    ///
    /// **`None` is the default and nothing changes for a host that never sends this**: a document
    /// encrypted to recipients answers [`crate::Event::RecipientRequired`], which is what it
    /// answered before the command existed, said as a prompt rather than as a failure.
    ///
    /// Applies to every document opened afterwards, until it is sent again: it is a fact about
    /// the *reader*. A document already open was opened with the key it needed and keeps it.
    Recipient(Option<RecipientSecret>),
    /// ISO 32000-2 §8.10.4's target documents: the files a reference `XObject` may import from.
    ///
    /// **The seventh host-supplied policy value, and it is the same shape as [`Self::Trust`] for
    /// the same reason.** §8.10.4.1 addresses a `shall` to each of two classes of processor —
    /// one that draws the proxy, one that draws the referenced page — and which of the two this
    /// program is depends on whether the target file is in front of it. `CLAUDE.md` principle 3
    /// gives the renderer no filesystem, so it never is unless a host puts it there; and a
    /// *document* that could name arbitrary files to be read would be a document choosing what
    /// this machine opens, which is precisely what that principle exists to prevent. So the files
    /// come from outside, from the only party with a disk to read them off, and what decides
    /// which of them a reference names is §14.4's identifier rather than any path.
    ///
    /// **Nothing changes for a host that never sends this**, which is every host by default:
    /// every reference `XObject` draws §8.10.4.1's proxy and reports nothing, which is what this
    /// tree did for its whole life and what the clause writes for a processor in that position.
    ///
    /// Applies to every open document and to every one opened afterwards, until it is sent again,
    /// which is [`Self::Restrict`]'s rule and for [`Self::Restrict`]'s reason: it is a fact about
    /// the *reader* rather than about any one file. ADR 1101.
    References(ReferenceFiles),
    /// ISO 32000-2 §8.11.4.4's two categories about this *reader*: who they are, and what
    /// language this application is in.
    ///
    /// **The eighth host-supplied policy value, and the same shape as [`Self::Trust`] and
    /// [`Self::References`] for the same reason.** Table 100's `/User` names "one or more users
    /// for whom this optional content group is primarily intended" and its `/Language` "the
    /// language of the content controlled by this optional content group", and §8.11.4.4 says
    /// what a processor does with each: match the names "with the user's identification", and
    /// select "based on the language and locale of the application". Neither is a fact a
    /// document holds or a renderer may invent, and a file that could assert who is reading
    /// would be choosing its own audience.
    ///
    /// **Nothing changes for a host that never sends this**, which is every host by default:
    /// both categories are reported unanswered, the configuration's own state stands, and the
    /// page draws what this program drew before a host could answer at all.
    ///
    /// Applies to every open document and to every one opened afterwards, until it is sent
    /// again, which is [`Self::Restrict`]'s rule and for [`Self::Restrict`]'s reason: it is a
    /// fact about the *reader* rather than about any one file. ADR 1106.
    Audience(pdf_model::optional_content::Audience),
    /// What time it is, as the host's clock reads it — ISO 32000-2 Table 166's `/M`.
    ///
    /// **The ninth host-supplied policy value, and the same shape as [`Self::Trust`],
    /// [`Self::References`] and [`Self::Audience`] for the same reason.** Table 166's entry is
    /// "\[t]he date and time when the annotation was most recently modified", and rule 3 gives
    /// this crate no clock: an instant invented here would be a claim about a machine this crate
    /// cannot see, which is why ADR 0196 wrote no `/M` at all rather than guess one.
    ///
    /// **[`Self::Tick`] is the other half of rule 3 and answers a different question.** That one
    /// says how much time has *passed*, in milliseconds, because §12.4.4.1's `/Dur` needs a
    /// duration; this one says what time it *is*, because §7.9.4's date needs an instant. Neither
    /// can be derived from the other.
    ///
    /// **The instant last stated is the instant written**, on every annotation a save writes: one
    /// a person added, one whose note they retyped, and the widget of a field they typed into. So
    /// a host reads its clock immediately before [`Self::Save`] and sends what it read; `None`
    /// withdraws it again. Nothing here keeps a second value or lets one expire — a state machine
    /// with no clock cannot tell how stale a date it was given is, and pretending otherwise is
    /// the invention rule 3 forbids.
    ///
    /// **Nothing changes for a host that never sends this**, which is every host by default: no
    /// annotation carries the entry, which is what this tree wrote for its whole life and what
    /// Table 166 allows — the entry is Optional. Nothing drawn depends on it.
    ///
    /// Applies to every open document and to every one opened afterwards, until it is sent
    /// again, which is [`Self::Restrict`]'s rule and for [`Self::Restrict`]'s reason: it is a
    /// fact about the *reader's machine* rather than about any one file. ADR 1160.
    Clock(Option<pdf_syntax::Date>),
    /// The name the reader asked to be known by on the annotations they add — ISO 32000-2
    /// §12.5.6.2, Table 172's `/T`, "the text label that shall be displayed in the title bar of the annotation's
    /// popup window when open and active".
    ///
    /// **[`Self::Clock`]'s shape, for [`Self::Clock`]'s reason.** A person's name is a fact about
    /// the *reader* that nothing in this crate can know, so it is a host's statement that a save
    /// writes and never invents. It comes from a host preference the reader filled in, which is
    /// **empty by default** (`doc/questions/A1346`): a name, once written, stays in every later
    /// revision §7.5.6 appends, so a host never seeds it from the operating system's account.
    ///
    /// `None`, or an empty name, writes no `/T`, which is what every host that never sends this
    /// gets. The name is written on the annotations the reader made — never over one an FDF or
    /// XFDF file carried, whose author the other file states. Nothing drawn depends on it.
    ///
    /// Applies to every open document and to every one opened afterwards, until it is sent
    /// again — [`Self::Restrict`]'s rule. ADR 4175.
    Author(Option<String>),
    /// The language the reader types in, for the text a save writes from what they typed into a
    /// document that claims ISO 14289: ISO 14289-1 section 7.2's "Natural language shall be
    /// declared", stated as ISO 32000-2 §14.9.2.2's `/Lang` on the element the save files a typed
    /// annotation under, where what that element inherits says another language or none.
    ///
    /// **[`Self::Author`]'s shape, for its reason.** What a person types in is a fact about the
    /// reader that nothing in this crate can know, so it is a host's statement: a preference the
    /// reader set, or what the host's platform says text is entered in, read where it is first
    /// needed — never the language the menus are shown in, and never a guess from the document
    /// (ADRs 4603, 4957). The tag was read when it was made ([`pdf_model::view::LanguageTag`]),
    /// so nothing here refuses one.
    ///
    /// `None` states nothing, which is what every host that never sends this gets; a typed note
    /// in a document whose catalog states no `/Lang` then takes the claim, by name. Nothing drawn
    /// depends on it. Applies to every open document and to every one opened afterwards, until it
    /// is sent again — [`Self::Restrict`]'s rule. ADR 4941.
    TypingLanguage(Option<pdf_model::view::LanguageTag>),
    /// Whether ISO 32000-2 §10.8.3's separation simulation is what this reader is asking for.
    ///
    /// **The tenth host-supplied policy value, and the same shape as [`Self::Trust`],
    /// [`Self::References`], [`Self::Audience`] and [`Self::Clock`] for the same reason.**
    /// §10.8.3 conditions the whole simulation on a request no file makes — "\[i]f it is
    /// important for the colours of the display for a PDF, on a device that normally would not
    /// be used to produce separations, to more closely match those produced when using
    /// separations, then a simulation of the separation process can be performed" — and
    /// §10.8.1 says whose choice that is: "\[w]hether separations are produced is up to the
    /// processing software." Neither sentence is answerable from the bytes, so it arrives here.
    ///
    /// **A preference and not a restriction level.** `CLAUDE.md`'s four levels are for what a
    /// *document* asserts over its reader; this is the reader asking for a different picture of
    /// their own document, so it is one value with two states and no question to put.
    ///
    /// **Nothing changes for a host that never sends this**, which is every host by default:
    /// §10.8.2's alternate colour space and its tint transform are what a `Separation` or
    /// `DeviceN` colour is drawn through, which that clause states as the expected behaviour for
    /// a device that is not making separations.
    ///
    /// Applies to every open document and to every one opened afterwards, until it is sent
    /// again, which is [`Self::Restrict`]'s rule and for [`Self::Restrict`]'s reason: it is a
    /// fact about the *reader* rather than about any one file. ADR 1228.
    Separations(bool),
    /// Whether this reader is asking to see §14.11.2.2's guidelines for the page boundaries.
    ///
    /// The clause is a permission — "\[i\]nteractive PDF processors may offer the ability to
    /// display guidelines on the screen for the various page boundaries" — and this is the
    /// asking: a guideline is drawn over each crop, bleed, trim and art box a page defines, in
    /// the style its `/BoxColorInfo` states or in this program's own defaults
    /// (`pdf_model::guidelines`). **A preference and not a restriction level**, for
    /// [`Self::Separations`]' reason, and nothing changes for a host that never sends it.
    ///
    /// Applies to every open document and to every one opened afterwards, until it is sent
    /// again, which is [`Self::Separations`]' rule for its reason. ADR 2440.
    Guidelines(bool),
    /// Whether this reader is asking for text under a `/Font` entry that is null to be drawn in a
    /// substitute face.
    ///
    /// ISO 32000-2 §9.3.1's Table 103 makes `Tf`'s operand "the name of a font resource in the
    /// Font subdictionary of the current resource dictionary", and §7.3.9 makes an entry there
    /// that refers to an object the file does not define the null object — so there is no font
    /// dictionary, and §9.5 has nothing to choose a substitute from. Drawing the text at all is a
    /// guess, and whether to guess is the reader's to say (A35, A738): `true` draws it in
    /// §9.6.2.2's Helvetica at that face's own advances
    /// (`pdf_model::view::ViewState::set_null_font_substitute`). **A preference and not a
    /// restriction level**, for [`Self::Separations`]' reason, and nothing changes for a host
    /// that never sends it: such text draws nothing. The page's report names the entry at both
    /// answers.
    ///
    /// Applies to every open document and to every one opened afterwards, until it is sent
    /// again, which is [`Self::Separations`]' rule for its reason. ADR 2612.
    NullFontSubstitute(bool),
    /// Whether this host plays an embedded RIFF WAVE clip in its own window — the confined media
    /// worker decoding it and the window's sink sounding it — rather than handing every clip to
    /// this machine's player.
    ///
    /// **A value only a host has**: ISO 32000-2 §13.2.2's viability is relative to the player,
    /// and a rendition's `MH` play parameters are honourable by a player that is told them and by
    /// no player handed a file (ADR 3350). With `true`, a media rendition whose clip is an
    /// embedded WAVE file is judged for this program's player, and the clip it chooses carries
    /// the samples' file in [`crate::Event::Media`]'s `sound` and is never handed on. Nothing
    /// changes for a host that never sends this: every clip is judged for the hand-off.
    ///
    /// Applies to every open document and to every one opened afterwards, until it is sent
    /// again, which is [`Self::Separations`]' rule for its reason.
    PlaysHere(bool),
    /// Whether this host also shows video itself (RFC 0015 section 6; ADR 3538): with `true`
    /// beside [`Self::PlaysHere`]'s `true`, a media rendition whose clip is an embedded MP4 file of
    /// `video/` type is judged for this program's player too, and the clip it chooses carries the
    /// file in [`crate::Event::Media`]'s `sound` as [`crate::Recording::Mp4Video`] and is never
    /// handed on by the core. A host that never sends this — the C ABI's window whose host draws no
    /// pictures (ADR 3578) — hands every video clip on, as before.
    ///
    /// Applies to every open document and to every one opened afterwards, on
    /// [`Self::PlaysHere`]'s rule.
    ShowsVideoHere(bool),
    /// What this host's windows can do for ISO 32000-2 Table 294's floating and full-screen
    /// windows (`/W` 0 and 1) and §13.2.7.5's monitor specifier, for a clip whose pictures it
    /// shows itself (ADR 3585): a rendition asking for one is judged against it, and the clip it
    /// chooses carries the window in [`crate::SoundData::window`]. A host that never sends this
    /// opens no window, and such a rendition is judged as before.
    ///
    /// Applies to every open document and to every one opened afterwards, on
    /// [`Self::PlaysHere`]'s rule.
    OpensMediaWindows(pdf_model::media::Screens),
    /// A sound this host plays has started in a screen annotation's rectangle, or the one that
    /// played there has ended: the window's player knows both, and nothing else does.
    ///
    /// ISO 32000-2 Table 294's `/W` 3 plays a media object in "\[t]he rectangle occupied by the
    /// screen annotation", and its `/B` "shall be used if the media object does not entirely cover
    /// the rectangle" — all of it, for a sound. While `screen` is `Some`, the document's pages paint
    /// [`crate::Screen::background`] over that annotation's rectangle; `None` takes it away. Sent
    /// with the [`crate::SoundData::screen`] the sound arrived with, when the player says it
    /// sounds, and with `None` when it says it ended, was stopped or was refused (ADR 3407).
    PlayingIn {
        /// Which document's sound.
        document: DocumentId,
        /// Where it plays and what is painted there, or `None` once it has stopped.
        screen: Option<Screen>,
    },
    /// A clip associated with an annotation has been taken by one of this host's players, or has
    /// left its hands: each player knows both, and nothing else does.
    ///
    /// Sent with `in_hand` true when a player takes a clip whose [`crate::SoundData::rendition`]
    /// names `annotation`, and false when the clip leaves it — the reader's stop (ISO 32000-2
    /// Table 336's `XD`: Escape, or the controller bar), the clip's end, a later clip in its
    /// place, a rendition action's stop, the stop a deactivation condition (Table 336's `PC` or
    /// `PI`) asks for, or a refusal. A clip with sound and pictures is held by two players, which
    /// each send it (ADR 3889).
    ///
    /// While a clip associated with a rich media annotation is in hand, the annotation is active,
    /// and the snapshot of the view its activation invoked — Table 344's `/Snapshot`, "displayed
    /// in place of the current artwork" (§13.7.2.3.5) — is drawn in place of its appearance; once
    /// it has left every player's hands, the appearance is drawn again. **Nothing changes for a
    /// host that never sends this**: no snapshot is drawn, and that is said on the activation.
    InHand {
        /// Which document's clip.
        document: DocumentId,
        /// The annotation the clip is associated with.
        annotation: ObjectId,
        /// Whether the player holds it now.
        in_hand: bool,
    },
    /// What this host does with a page whose whole raster would be past [`crate::MAX_PIXELS`].
    ///
    /// **A statement about the host's drawing, and the same shape as [`Self::Delegate`].**
    /// [`crate::MAX_PIXELS`] bounds an allocation, so it applies where one happens: a host that
    /// holds whole-page rasters is refused such a page, and one that draws only the part of it its
    /// window shows allocates a window and nothing more. [`Oversize::Listed`] says this host is
    /// the second kind for those pages: the request is made at the page's whole target, the host
    /// takes its list ([`Rendered::Listed`]) and draws what its window shows of it — for a page past
    /// the bound, and for one under it whose largest window is half the page's area or less (ADR
    /// 1930); a page the host still draws whole is asked for and answered as before (ADR 1892).
    ///
    /// **Nothing changes for a host that never sends this**: [`Oversize::Refused`] is the default,
    /// and such a page is refused by name, once for each magnification it is refused at.
    Oversize(Oversize),
    /// A name held in reserve for a document this program opens **beside** the one showing.
    ///
    /// **The eleventh host-supplied policy value, and the same shape as [`Self::Trust`],
    /// [`Self::References`], [`Self::Audience`], [`Self::Clock`] and [`Self::Separations`] for
    /// the same reason.** Two tables state that a destination in another file may be opened in a
    /// window of its own, and both defer to a preference this crate does not hold. §12.6.4.3's
    /// Table 203, for the remote go-to:
    ///
    /// > If this entry is absent, the interactive PDF processor should behave in accordance with
    /// > its preference.
    ///
    /// §12.6.4.4's Table 204 says the same of its own entry in its own words, and states the
    /// `true` case with a `should` where Table 203 states it with none.
    ///
    /// Whether this program *has* a second place to put a document is a fact about the window and
    /// about no file: a host with tabs has one, a host confined to a single view (ADR 1190) does
    /// not, and neither is deducible from the bytes. And the name it would be called by can only
    /// come from out here, because [`DocumentId`] is the host's word — see its own documentation.
    ///
    /// **An offer rather than an instruction, and it is consumed.** The name is used only where an
    /// action states `/NewWindow true`; the moment one is opened under it the reserve is empty
    /// again, so a host that wants a third tab sends this again. That is deliberate: a name left
    /// standing would have the second remote go-to open under the identity of the first, which
    /// [`Self::Open`]'s own rule makes a *replacement* of the tab a person is reading.
    ///
    /// **Nothing changes for a host that never sends this**, which is every host that has one
    /// view: `None` is the reserve empty, the destination replaces the document it was reached
    /// from, and the difference is said out loud rather than passed over (trap 5).
    ///
    /// Sending it again replaces whatever was held, and [`Self::Close`] on the reserved name does
    /// nothing, because nothing is open under it. ADR 1263.
    Beside(Option<DocumentId>),
    /// The same offer by a host that gives each document a viewer of its own: a document another
    /// file holds is opened under this name by *that* viewer, and not by this one.
    ///
    /// Where a link that opens a second file ([`crate::Purpose::RemoteDocument`],
    /// [`crate::Purpose::LaunchDocument`]) would take the name, [`crate::Event::ReachedElsewhere`]
    /// says so, and nothing of the file is read here. The other viewer is told [`Self::ReachedBy`] and
    /// then opens it. Consumed by the supply it was made for, whether or not it was taken (ADR 11718).
    OpensElsewhere(DocumentId),
    /// The document `id`, which is opened next, was reached by `link` from a document in another
    /// viewer: it opens at the place the link names, as one this viewer followed the link to would,
    /// and its password is asked about under `id` (ADR 11718).
    ReachedBy {
        /// The name the document will open under.
        id: DocumentId,
        /// The link, out of [`crate::Event::ReachedElsewhere`].
        link: Box<pdf_model::action::RemoteGoTo>,
    },
    /// An answer, and which question it is to: the number the question's event carried.
    ///
    /// `answer` is [`Self::Answer`], [`Self::AnswerScripts`], [`Self::AnswerScript`],
    /// [`Self::SupplyFor`], a [`Self::Supply`], which then goes to the document that asked rather
    /// than the one in front, or a [`Self::Respond`] to an import, and is carried out where the
    /// question of that number still waits and is one that command answers. Where it is not — its
    /// file was replaced or closed, or it was answered before — nothing is done and
    /// [`crate::Event::Reported`] says so.
    ///
    /// **A host sends every answer in this**, because a document's name outlives the file under it
    /// and only the number says which file the person was asked about. A bare answer is taken for
    /// the oldest question of its kind, and is refused once a file has gone from under the name with
    /// a question of that kind unanswered, so leaving the number out can lose a yes and never lend
    /// it to another file (ADR 9837).
    /// [`Self::in_answer_to`] and [`crate::Wanted::supplied`] make one.
    InAnswerTo {
        /// The question's number.
        question: crate::QuestionNumber,
        /// The answer.
        answer: Box<Self>,
    },
    /// The person's answer to [`crate::Event::Asking`].
    ///
    /// **The command that makes [`RestrictionLevel::Ask`] a level rather than a variant nothing
    /// answers**, and it has the shape [`crate::Event::PasswordRequired`] answered by
    /// [`Self::Open`] has: the viewer holds the edit it was asked about — resolved, so that what
    /// goes ahead is what was asked for at the moment it was asked (see `open::Done`) — and this
    /// carries the one bit only a person can supply. `true` performs the edit exactly as
    /// [`RestrictionLevel::Off`] would have; `false` forgets it, and says nothing, because a
    /// question declined is not a document doing something and not this program refusing.
    ///
    /// One question is outstanding per document at a time: an operation that needs asking while
    /// one is held is refused with [`crate::Event::Reported`] naming the question that waits, and
    /// the held one stays, so this bit always answers what it was asked about (ADR 8416, after
    /// ADR 0814). A `No` to nothing outstanding does nothing.
    Answer {
        /// Which document the question was about.
        document: DocumentId,
        /// Whether to go ahead.
        proceed: bool,
    },
    /// RFC 0008 section 6.3: whether a document's scripts run, at the level the reader set.
    ///
    /// **A host-supplied policy value, and [`Self::Trust`]'s shape for its reason**: whether a
    /// file's scripts may run on this machine is a fact about the person reading it, and a file
    /// that could say so of itself would be choosing its own permission. What a host supplies is
    /// a maker of runners ([`crate::ScriptRunners`]), so that every document is handed a realm of
    /// its own; this crate starts no process (rule 2).
    ///
    /// **[`crate::Scripting::Off`] is the default and nothing changes for a host that never sends
    /// this**: every script a view state does not run itself is reported as not run (the owner's
    /// answer to RFC 0008's first question, `doc/questions/A193`).
    ///
    /// Applies to every open document and to every one opened afterwards, until it is sent again.
    /// A document that is handed a runner after its open sequence has run has the sequence run
    /// again and Table 224's `/CO` walked over its values, so that what the scripts would have
    /// computed is on the page; a document asked under [`crate::Scripting::Ask`] keeps its answer
    /// (ADR 1616).
    Scripts(crate::Scripting),
    /// How long one sequence of a document's scripts may run before the view state stops it: a
    /// commit's walk of Table 224's `/CO` (ISO 32000-2 §12.7.3), the open sequence, a document
    /// trigger's chain, an FDF file's scripts, an XFA form's activation
    /// (`pdf_model::view::ViewState::hold_sequences_to`).
    ///
    /// **A host-supplied value, because it is a measure of the machine**: each script is held to
    /// its runner's own budget, and this bounds how many a document runs back to back. The default
    /// is [`pdf_model::view::MAX_SEQUENCE_TIME`], one second, short enough that a person waiting on
    /// a commit reads a stop as one (ADR 1603); a host whose verdict must not depend on how loaded
    /// the machine is states a longer one (ADRs 3469, 7389). A document cannot send it. The time
    /// a runner spends starting its worker for the sequence's first script is counted in it
    /// (ADR 7389).
    ///
    /// Applies to every open document and to every one opened afterwards, until it is sent again.
    SequenceBudget(std::time::Duration),
    /// What each open document may keep, in bytes, of the rasters it decoded and the colour
    /// profiles it parsed for the pages after (`pdf_model::FontCache::set_memo_budget`), and in
    /// what those leave, of the pages just left and read ahead: one figure for both (ADR 9201).
    ///
    /// **A host-supplied value, because memory is the host's to spend**: the owner's answer to
    /// `doc/questions/Q1283` keeps [`pdf_model::content::MEMO_BUDGET`], 64 MiB, as the default and
    /// lets a low-memory host, or one holding many documents open, lower it or send zero, which
    /// keeps nothing (`doc/questions/A1283`, ADR 4171). What a page draws is the same under any
    /// budget; what a turn costs is not.
    ///
    /// Applies to every open document and to every one opened afterwards, until it is sent again,
    /// and a lowered budget evicts what no longer fits at once.
    MemoBudget(usize),
    /// What the window's keyboard holds: Adobe's `event.shift`, `event.modifier` and
    /// `event.keyDown`, which a script reads at the event it runs for (ADRs 1762, 1771).
    ///
    /// A fact only a host has — no state machine over a file knows which keys are down — so a
    /// host sends it whenever it changes, before the pointer or key that raises an event; every
    /// open document's view state and every one opened afterwards holds it until it is sent again.
    Keys(pdf_model::view::Keys),
    /// The person's answer to [`crate::Event::AskingToRunScripts`].
    ///
    /// [`Self::Answer`]'s shape, for a question about the document's scripts rather than about an
    /// operation it restricts: `true` hands the document a runner and runs what was withheld,
    /// `false` keeps every script withheld until the document closes, and either holds whatever
    /// level is sent afterwards. A document that is not asking does nothing (ADR 1616).
    AnswerScripts {
        /// Which document the question was about.
        document: DocumentId,
        /// Whether its scripts run.
        proceed: bool,
    },
    /// The person's answer to [`crate::Event::ScriptAsking`]: the button pressed, the text typed,
    /// or that the window could not ask.
    ///
    /// Handed to the document's script, which has been waiting on it; an answer for a document
    /// whose script is no longer waiting — its wait ran out, or it closed — does nothing
    /// (ADR 1628).
    AnswerScript {
        /// Which document's script asked.
        document: DocumentId,
        /// What the person answered.
        answer: crate::ScriptAnswer,
    },
    /// Table 29's `/PageLayout`: how the pages are arranged in the window.
    ///
    /// **The fourth host-supplied policy value, and it passes `doc/ui-boundary.md`'s test for the
    /// same reason [`Self::Present`] does.** The entry states the layout that "shall be used when
    /// the document is opened" — an *initial* state, which this crate reads for itself out of the
    /// catalog when a document opens and needs no host for. What no state machine over a file can
    /// know is what the person reading it has since chosen, and `CLAUDE.md`'s rule about a
    /// document's assertions over its reader applies with full force here: an arrangement a
    /// reader cannot leave is an arrangement somebody else's file imposed on them.
    ///
    /// **It is not a second way to say something a host can already say.** A layout decides which
    /// pages are interpreted, where each one's raster sits and what a point on the screen lands
    /// on, and every one of those is this crate's — a host holds no page sizes, no display lists
    /// and none of ADR 0118's arithmetic. It is exactly the division rule 5 draws.
    ///
    /// Applies to the **focused document** rather than to every one, which is where it differs
    /// from [`Self::Restrict`], [`Self::Present`] and [`Self::Delegate`]: those three are facts
    /// about the window and this is a way of looking at one file, which Table 29 makes a
    /// *document's* entry and which a person may reasonably want differently for two documents
    /// open side by side.
    Layout(pdf_model::viewer_preferences::PageLayout),
    /// The view turned by a quarter, or put back as the file has it: every page of the **focused
    /// document**, and nothing of its file (ADR 11248).
    ///
    /// The pages are drawn as if ISO 32000-2 §7.7.3.3's `/Rotate` stated the turn as well, so
    /// everything that maps between a page and the screen follows by the clause's own arithmetic.
    /// Nothing is written, printed or undone by it, and it ends when the document closes. What stood
    /// in the middle of the window stays there.
    RotateView(RotateView),
    /// The arrangement of a document whose catalog states no `/PageLayout` this program can read,
    /// where the reader prefers another than the table's default.
    ///
    /// Table 29 gives the entry a default, `SinglePage`, for a document that says nothing. The
    /// reader's own arrangement stands in the place of that default and never in the place of an
    /// arrangement a document asks for, `SinglePage` by name included.
    ///
    /// Applies to every document opened after it, which is [`Self::Separations`]' rule without its
    /// other half: a document that is open has its arrangement already, and [`Self::Layout`]
    /// changes that one. `SinglePage` for a host that never sends it. ADR 11241.
    LayoutWhereUnstated(pdf_model::viewer_preferences::PageLayout),
    /// Who draws §12.7's form widgets: this crate, or the host that placed real controls.
    ///
    /// **The second host-supplied policy value, and a different kind from [`Self::Restrict`].**
    /// That one says how much of what a *document* asserts over its reader this program obeys;
    /// this one says which half of the page the *host* has undertaken to draw. Both are asked
    /// once and answered by the only party that knows — §6.3.2.2's "unless otherwise instructed"
    /// is addressed to a processor, and only a host knows whether it has instructed.
    ///
    /// Applies to every open document and to every one opened afterwards, until it is sent again.
    /// [`pdf_model::view::WidgetAppearances::Drawn`] is the default, so a host that never sends
    /// this gets the page §6.3.2.2 describes and the display list this crate has always produced.
    ///
    /// **Not on [`Self::Open`] and not on [`crate::RenderRequest`]**, and neither is arbitrary. A
    /// render request is this crate's *output* — it carries a display list that has already been
    /// interpreted — so a flag there would arrive after the decision it governs. And a host may
    /// change its mind: `viewer-gtk` can show the same document with its controls or with the
    /// document's own pictures, which is how ADR 0245's evidence was taken.
    ///
    /// Changing it re-interprets the page, because §12.5.5's appearance streams are drawing
    /// commands and not pixels.
    Delegate(pdf_model::view::WidgetAppearances),
    /// Change something about the document, and add it to the log.
    ///
    /// The document itself is never changed — `CLAUDE.md`'s rule 1 makes it immutable — so an
    /// edit is an entry in a log beside it, which is what makes [`Command::Undo`] a matter of
    /// forgetting the entry rather than of restoring anything.
    Edit(Edit),
    /// Undo the last edit.
    Undo,
    /// Redo the last undone edit.
    ///
    /// A new edit after an undo discards what was undone, which is what a single log with a
    /// cursor means and what every editor does.
    Redo,
    /// Undo or redo as far as this moment of [`crate::Viewer::past`], in one step.
    ///
    /// A moment inside a typing that has ended goes to the end of that typing, as an undo does
    /// (ADR 7933).
    BackTo(crate::Moment),
    /// Take one entry of [`crate::Viewer::past`] out by itself and leave what came after it.
    ///
    /// An entry of the log like any edit, so [`Self::Undo`] puts back what it took out. Where
    /// something later rests on the entry nothing is done and [`crate::Event::HeldInPlace`] says
    /// what (ADR 11257).
    TakeOut(crate::Moment),
    /// Go to where one entry of [`crate::Viewer::past`] was made, in the middle of the window, and
    /// change nothing.
    ///
    /// A page and a place on it, which a window cannot give with [`Self::GoTo`]: where a field or a
    /// comment stands is the document's. Nothing for an entry that stands on no page (ADR 11281).
    ShowChange(crate::Moment),
    /// Show the comment `annotation` of page `page`, zero-based: its page, with the comment in the middle
    /// of the window where it is not in sight already. What a list of the comments sends as a person
    /// goes through it (ADR 11378).
    ShowComment {
        /// The comment.
        annotation: ObjectId,
        /// The page it is on.
        page: usize,
    },
    /// Draw these annotations pale and all others as they are: those a search of the comments left out.
    /// How the page looks for the moment, so nothing of it is saved, undone or printed (ADR 11379).
    DrawPale(Vec<ObjectId>),
    /// §7.11.4: take an embedded file's bytes out of the document.
    ///
    /// Answered with [`crate::Event::Extracted`] carrying the decoded bytes, or with
    /// [`crate::Event::Reported`] naming why not. The *host* writes them somewhere, for the same
    /// reason it writes [`Self::Save`]'s: rule 2 says this crate has no filesystem, and where a
    /// file taken out of a document should land is a policy rather than a rendering decision.
    ///
    /// The name is the key §7.11.4.1's `/EmbeddedFiles` tree filed the file under, which is
    /// [`pdf_model::attachment::Attachment::name`] and is what [`crate::Query::Attachments`]
    /// answered with. A name the tree does not hold extracts nothing and says so; a name it
    /// holds twice extracts the first, because the clause makes a name tree's keys unique and a
    /// file that broke that has not said which it meant.
    ///
    /// **The middle of that first sentence is a paraphrase, not a quotation.** The sentence of
    /// §7.11.4.1 it rests on was struck out with the two bullets around it by Errata Collection 3
    /// (Issue #481, `/State` `Review` `Completed`), and a paraphrase inside quotation marks would
    /// hide from `spec-errata check`, which matches a quotation against the struck text. Nothing
    /// about the command moves: what the key is stays what §7.7.4's name tree makes it.
    ///
    /// A file §12.5.6.15's annotation attaches is *not* named here and needs no command at all:
    /// it has no key in any tree, and a click on the annotation is what extracts it — the same
    /// [`crate::Event::Extracted`], reached through [`Self::Pointer`]. See
    /// [`crate::Query::Attachments`] for why the two routes are not one list.
    Extract {
        /// The `/EmbeddedFiles` key.
        name: String,
    },
    /// Open the revision signature `signature` of document `of` signed, as its own read-only
    /// document `id` (`doc/questions/A1198`, ADR 3992).
    ///
    /// ISO 32000-2 §12.8.1 NOTE 1 states what the signed prefix is for: "if the signature is
    /// valid, the state of the document can be recreated as it existed at the time of signing".
    /// `pdf_signature::revision::Comparison` already opens that prefix as an immutable
    /// `pdf_syntax::Document`; this opens the same bytes the way [`Self::Open`] opens any file, so
    /// it is drawn by the ordinary page path, and nothing is written.
    ///
    /// `signature` counts as [`crate::Query::Signatures`] lists them. Answered with
    /// [`crate::Event::Opened`] and a [`crate::Event::Reported`] note naming the signature, or
    /// with [`crate::Event::OpenFailed`] saying why the revision cannot be shown. Every edit and
    /// save on `id` is then [`crate::Event::Refused`].
    OpenSignedRevision {
        /// The identity the new document takes.
        id: DocumentId,
        /// The open document whose signature it is.
        of: DocumentId,
        /// Which of its signatures, from zero.
        signature: usize,
    },
    /// Show the document in front as this one of its signatures signed it, in its place and at the place
    /// the person is at; `None` shows it as it is again (ADR 11509).
    ///
    /// It lasts until `None`, or until any command that acts on the document or moves the view, which
    /// puts the present state back first and acts on that. No event names another document meanwhile,
    /// and none says that a page was turned. Where it cannot be shown, or the page was not there then,
    /// [`crate::Event::Reported`] says so and nothing changes. `signature` counts as
    /// [`crate::Query::Signatures`] lists them, and [`crate::Viewer::looks_as_signed`] says whether it is so
    /// now.
    AsSigned(Option<usize>),
    /// Open document `of` as it stood at one of its earlier ends, as its own read-only document `id`
    /// (ADR 11332).
    ///
    /// §7.5.6 leaves what an update found "intact", so each state a file was saved in is a prefix of
    /// it. Answered as [`Self::OpenSignedRevision`] is, and as little to be edited or saved.
    OpenEarlierState {
        /// The identity the new document takes.
        id: DocumentId,
        /// The open document whose state it is.
        of: DocumentId,
        /// Which of its states, from zero, the oldest first ([`crate::Viewer::earlier_states`]).
        state: usize,
    },
    /// Write §7.5.6's incremental update for everything the log holds.
    ///
    /// Answered with [`crate::Event::Saved`] carrying the bytes, or with
    /// [`crate::Event::Reported`] naming why not. The *host* writes them somewhere: rule 2 says
    /// this crate has no filesystem, which is also what lets a confined process with none still
    /// produce a saved file.
    ///
    /// A file §7.5.6's update cannot key the same way — one encrypted on an identifier it does not
    /// state (ADR 4172) — and one whose cross-reference table was rebuilt (ADR 10241) are answered
    /// with [`crate::Event::FreshCopyOffered`] instead, and [`Command::SaveFreshCopy`] is the save
    /// that can be made.
    Save,
    /// Write what a host fetched for the focused document's signatures
    /// ([`Self::RevocationMaterial`]) into §12.8.4.3's document security store, and then save.
    ///
    /// **A separate verb from [`Self::Save`], and [`Self::Save`] is what carries it out**: the
    /// fetched material is kept beside the document until a reader asks for it to be in the file,
    /// and from then on every save of the document appends one more §7.5.6 update after its own,
    /// extending the store the file holds with whatever it does not hold yet — so a later save
    /// cannot write a file without what the reader once put in it. The producer's bytes and the
    /// store's own entries stay as they were (ADR 4215).
    ///
    /// Answered as [`Self::Save`] is, with [`crate::Event::Saved`] and [`crate::Event::Reported`]
    /// saying what the store gained; with nothing fetched, a sentence saying so and nothing written.
    SaveRevocation,
    /// Write everything the log holds as a whole copy of `document` with a file identifier of its
    /// own: encrypted afresh under the document's security handler (ADR 4219), or not at all where
    /// the document is not (ADR 10241); or at revision 6 under passwords the person typed (ADR
    /// 4331), as `protection` says.
    ///
    /// The answer to [`crate::Event::FreshCopyOffered`], asked for by the person saving: the
    /// copy does not keep the producer's bytes under the edits as an update does, so it is never
    /// written in an update's place unasked. Answered with [`crate::Event::FreshCopy`] carrying
    /// the bytes, or with [`crate::Event::Reported`] naming why not; the host writes them to a
    /// file the person chooses.
    ///
    /// **Addressed by document, as [`Self::Answer`] is**: the offer names its document, and the
    /// reader may turn to another tab before answering, so the copy is made of the document the
    /// offer was for and never of whichever is focused by then (review 2470's V05, ADR 8417).
    SaveFreshCopy {
        /// The document [`crate::Event::FreshCopyOffered`] named.
        document: DocumentId,
        /// Which handler the copy is encrypted under.
        protection: CopyProtection,
    },
    /// The host's word that the bytes of one [`crate::Event::Saved`], [`crate::Event::Appended`]
    /// or [`crate::Event::FreshCopy`] of `document` are on disk.
    ///
    /// **The unsaved mark comes off here, not when the bytes are handed over**: rule 2 makes the
    /// host the writer, and a write it could not make — a directory not writable, a disk full at
    /// the sync — leaves the reader's work unsaved, which a mark already cleared would hide until
    /// the window closed without asking. Answered with [`crate::Event::Dirty`] where the mark
    /// changed; a host whose write failed sends nothing and says why itself. A host that never
    /// sends it keeps the mark on after every save (review 2470's V01, ADR 8415).
    ///
    /// **It names the save**, because another may have been handed over since: the work counted as
    /// written is the work of that save's bytes. A number of no save that waits changes nothing
    /// (ADR 10548).
    Written {
        /// The document whose bytes were written.
        document: DocumentId,
        /// The save, as the event that handed over its bytes named it.
        save: crate::SaveNumber,
    },
    /// The host's word that `document` as it now stands is what a file on disk already holds.
    ///
    /// [`Self::Written`] for a save this viewer never made: a host whose viewer ended makes the
    /// person's edits again in another ([`Self::Reopened`]), and says here where among them the
    /// last save was. From then on [`crate::Event::Dirty`] is right about what that file holds,
    /// whatever changes the document afterwards — an edit, an undo, or a button's own action that
    /// no host is told of (ADR 9937).
    OnDisk {
        /// The document whose work is on disk.
        document: DocumentId,
    },
    /// Ask the focused document what it says about *itself*, and be told in words.
    ///
    /// Answered with [`crate::Event::Reported`] carrying `crate::notes::about`'s clauses
    /// — §12.11's requirements, §12.8's signatures, §7.11.4's embedded files, §14.13.2's
    /// associated files that are not embedded, §7.5's rebuilt cross-reference table, Annex I's
    /// version, Annex K's XFA form, §14.8.6.2's namespaces and §14.8.6.3's unenclosed `MathML` —
    /// with no page on it,
    /// because not one of them is about a page. A document with nothing to say answers with
    /// nothing, which is a normal answer here as everywhere.
    ///
    /// **A command rather than something the open does for you, and that is `CLAUDE.md`
    /// principle 2 rather than a taste.** "Nothing eager … Anything not needed to show page one
    /// is deferred until first use": §12.8.1's byte range digest is read and hashed over the
    /// signed part of the *file*, and on a signed document of any size that is the largest single
    /// thing a `Command::Open` used to do — 1304 KiB read instead of 99, and 47.6 M instructions
    /// instead of 3.39 M, on a three-megabyte one-page document. `crates/viewer-ui/tests/
    /// launch_path.rs` measures it and `doc/checks/launch-path.toml`'s signed row bands it.
    ///
    /// **So a host asks once the reader has their page**, which is what every host here does at
    /// the point it acknowledges the first frame. Asking again is cheap and answers the same
    /// sentences — the work is kept — which is what a window that cleared its status bar needs,
    /// exactly as [`crate::Query::Reports`] is for the page's own sentences. ADR 1044.
    ///
    /// **A signed document's is made on the host's thread where it has one**
    /// ([`crate::Viewer::reports_beside`]): the answer is then
    /// [`crate::SIGNATURES_BEING_CHECKED`], once, and the report comes out of
    /// [`crate::Viewer::prepared`] (ADR 10232).
    Report,
    /// Select something, or stop selecting.
    ///
    /// A drag is [`Self::Pointer`]'s business; this is what a menu item or a keystroke asks for.
    Select(Selection),
    /// Take one step of a search across the whole document.
    ///
    /// **The document-wide half of a text search, and a command rather than a question for two
    /// reasons.** [`crate::Query::Find`] answers for the page being shown, from a readback that
    /// is already there, and that is what a highlight over the screen needs. Annex O asks the
    /// other one — Table Annex O.4's `search`, "\[o]pen the document and search for one or more
    /// words, **selecting the first matching word in the document**" — and answering it means
    /// interpreting pages that are not on the screen and then *changing the view*: the page it
    /// lands on is shown and the occurrence becomes the selection, which is the annex's own verb.
    /// A `&self` query could do neither.
    ///
    /// **One page per step**, and the count still to read comes back on
    /// [`crate::Event::Searched`]. Rule 4 forbids blocking and rule 3 leaves this crate no clock
    /// to spend a time budget with, so the unit of work is the smallest honest one and the host
    /// decides how many it takes before it repaints — the same division that makes
    /// [`crate::Event::NeedsRender`] a request rather than a finished page. On ISO 32000-2's own
    /// 1023 pages a whole sweep is 5.84 s, which is what a host would otherwise have blocked for.
    Find(Find),
    /// §12.5.1: move the input focus to the next or previous annotation on the page.
    ///
    /// > Interactive PDF processors may permit the user to navigate through the annotations on a
    /// > page by using the keyboard (in particular, the tab key).
    ///
    /// The *order* is the document's — Table 31's `/Tabs`, all five values, in
    /// `pdf_model::tab_order` — and the *key* is the host's, because the clause names a key and
    /// this crate has no keyboard. What crosses is the direction, which is the only part of it
    /// that is neither.
    ///
    /// Raises §12.6.3's `/Bl` on whatever held the focus and `/Fo` on whatever receives it, which
    /// is the same pair a press raises and in the same order — Table 197 states one thing losing
    /// the focus before the next receives it.
    ///
    /// **Widgets are not the only annotations this visits**, unlike a press. §12.5.1 says "the
    /// annotations on a page" without qualification and Table 31's `W` exists precisely to name
    /// the *narrower* order, so a tab that skipped a link would be reading a rule the clause does
    /// not state. Table 197's `/Fo` and `/Bl` still fire only for widgets, because that table
    /// says so.
    Focused(FocusMove),
    /// §12.7.4.3: a person has finished with what they typed into a field, which is the moment
    /// Table 199's `/K` in its commit form and `/V` wait for.
    ///
    /// What a host sends for Enter in a single-line text field and for a platform control losing
    /// the keyboard. Table 231 bit 13's clear flag says the field's text "shall be restricted to a
    /// single line", so Enter enters no character there, and Adobe's *JavaScript for Acrobat API
    /// Reference* ("Form event processing") names it as the key that commits. Table 197's `/Bl`,
    /// performed "when the annotation loses the input focus", commits without this message:
    /// wherever this crate moves the focus off a widget — a tab, a press elsewhere, a page turned —
    /// the widget's field is committed first (ADR 1592). The message is for the focus this crate
    /// does not see, a toolkit's own control taking and losing the keyboard.
    ///
    /// The field's scripts decide what the commit comes to
    /// ([`pdf_model::view::ViewState::commit_field`]): where one refuses the value the field shows
    /// what it showed before the typing began and the sentence arrives as
    /// [`crate::Event::Reported`]. A field nobody is typing into does nothing.
    CommitField {
        /// §12.7.4.2's fully qualified name.
        field: pdf_model::view::QualifiedName,
        /// Whether the host knows Enter committed the value, which a hybrid form's choice list
        /// reads in the `exit` events its selection commit fires as `$event.commitKey` 2 (XFA 3.3
        /// pages 392 and 402; ADR 2755).
        by: Committing,
    },
    /// A person abandoned what they typed into a field: Escape while the field has the
    /// keyboard, which XFA 3.3 page 402 names as its example of a value "not committed".
    ///
    /// The field shows again what it showed before the typing began, with no commit: neither
    /// Table 199's `/K` in its commit form nor `/V` runs, because nothing was committed. Where the
    /// keyboard focus this crate holds is on one of the field's widgets, it leaves it, raising
    /// Table 197's `/Bl` and, in a hybrid form, the field's `exit` events with `$event.commitKey`
    /// 0; a focus held elsewhere, a toolkit's own control, stays where the host put it. A field
    /// nobody is typing into is put back to nothing, and the focus still leaves (ADR 2756).
    CancelField {
        /// §12.7.4.2's fully qualified name.
        field: pdf_model::view::QualifiedName,
    },
    /// A person asked for a choice field's drop-down list to be displayed: a click on the symbol
    /// that drops it down, or the key sequence that does while the field has the focus — and not
    /// Enter, which XFA 3.3 page 392 says raises no `preOpen` (ADR 2791).
    ///
    /// The host does not display the list yet. In a hybrid form whose field is a drop-down
    /// choice list, the field's `preOpen` events run first, so that what a script changes is what
    /// the person sees; a script's `$event.cancelAction` is the document declining the opening,
    /// asked at the reader's level for `fill` as
    /// [`pdf_model::restriction::Restriction::OpeningCancelled`]. The grant is
    /// [`crate::Event::ListOpens`]; an opening the level declines fires the `postOpen` page 400's
    /// cleanup owes, and [`crate::Command::OpenedList`] is not sent.
    OpeningList {
        /// §12.7.4.2's fully qualified name.
        field: pdf_model::view::QualifiedName,
    },
    /// The list [`crate::Event::ListOpens`] granted has been displayed, or its display failed:
    /// XFA 3.3 page 392's `postOpen`, which "fires after the combo box is displayed" and "when
    /// the display of the combo box fails, to ensure that any cleanup code is executed" (ADR
    /// 2791).
    OpenedList {
        /// §12.7.4.2's fully qualified name.
        field: pdf_model::view::QualifiedName,
    },
    /// The host has put the focused document's first frame on its screen, so the document's open
    /// sequence runs now: RFC 0008 section 6.5 step 1, Table 32's `/JavaScript` name tree, the
    /// catalog's `/OpenAction` script, page one's Table 198 `/O` and its annotations' `/PO`
    /// ([`pdf_model::view::ViewState::run_open_scripts`]).
    ///
    /// **After the first present and not before it**, which is why a host says so rather than the
    /// open running it: *when opened* is not *before the first frame*, so the sequence costs page
    /// one nothing (ADR 1602, RFC 0008 section 6.6). It runs once a document; a second message for
    /// the same document does nothing. What the sequence says arrives as [`crate::Event::Reported`]
    /// — with no runner supplied, that no document-level script ran. A document holding a
    /// `PAdES` signature is verified here too, §12.8.3.4.5's open, and its report arrives as
    /// [`Command::Report`]'s does (ADR 2969) — unless that report was asked for already, which
    /// is not said a second time. A host that makes reports beside the document
    /// ([`crate::Viewer::reports_beside`]) is told here that the signatures are being checked, and
    /// the report when it has been made (ADR 10232).
    Presented,
    /// `document`, just opened, is one the host showed before in a viewer that has ended, so what
    /// was settled there holds here: a host sends it behind [`Self::Open`] and ahead of whatever
    /// it does again to the document.
    ///
    /// The open sequence runs as [`Self::Presented`] has it run, once, and ahead of the edits as
    /// it was the first time: run behind them, its scripts would write over them. **The signatures'
    /// report is not said**, because the person has read it, and a [`Self::Presented`] sent
    /// afterwards does nothing (ADRs 9939, 9942).
    Reopened {
        /// The document that is open again.
        document: DocumentId,
        /// Whether the ended viewer had been told [`Self::Presented`] about it.
        presented: bool,
        /// What the person answered to [`crate::Event::AskingToRunScripts`] about it, where they
        /// were asked: [`Self::AnswerScripts`]' answer, given before anything asks again.
        scripts: Option<bool>,
    },
    /// Activate an object the host is showing outside the page — §12.3.3's outline item — or a
    /// widget it operates without a pointer.
    ///
    /// The clause: "\[c]licking the text of any visible item activates the item, causing the
    /// interactive PDF processor to jump to a destination **or trigger an action** associated
    /// with the item." A panel row is not a point on a page, so [`Self::Pointer`] cannot express
    /// it; and a host cannot perform the action itself, because `/A` may be any of §12.6's
    /// types and a whole `/Next` chain of them. So it hands over the item's *object* and this
    /// crate reads what activating it means.
    ///
    /// An object that is not something this crate knows how to activate does nothing and says
    /// nothing, which is the right answer for a host that named the wrong thing —
    /// [`crate::Event::Reported`] is for what the *document* could not do, not for what a
    /// caller asked.
    ///
    /// **A widget is pressed and released** (ADR 10108), so it does all a click on it does: the
    /// widget that had §12.5.1's focus commits what was typed there and blurs, which is a step of
    /// its own to undo; then Table 197's `/E`, `/D`, `/Fo`, `/A` or `/U`, and `/X` are raised, the
    /// first and the last only where the pointer is not over it already, and the widget has the
    /// focus. One a click would not reach, hidden or read-only, does nothing and is reported by its
    /// field's name. A check box or a radio button is turned by [`Edit::Turn`], which activates it:
    /// this alone gives it no value.
    Activate(ObjectId),
    /// §8.11: switch an optional content group on or off.
    ///
    /// The group is named by object identity because that is what §8.11.2.2's `/OCGs` and Table
    /// 99's `/Order` hold; [`crate::Query::Layers`] is where a host gets the identities and the
    /// names to show beside them.
    SetGroup {
        /// The optional content group's object.
        group: ObjectId,
        /// Whether it is on.
        on: bool,
    },
    /// The pointer moved, or a button went down or up, at a point in the viewport.
    ///
    /// Device pixels, measured from the viewport's top-left corner — what a host has, rather
    /// than what the document uses; the viewer maps it back through the transform the frame on
    /// the screen was drawn with.
    ///
    /// One button, because that is all §12.5.5 assumes. NOTE 2 of that clause: "the term mouse
    /// denotes a generic pointing device that controls the location of a cursor on the screen
    /// and has at least one button". A host with several sends the primary one and keeps the
    /// rest for its own menus.
    Pointer {
        /// Where, in device pixels from the viewport's top-left corner.
        at: (f32, f32),
        /// What the pointer did.
        action: PointerAction,
    },
    /// The bytes the viewer asked for with [`crate::Event::NeedsFile`].
    ///
    /// `None` is a host that will not or cannot supply them, which is a legitimate answer and
    /// not an error: the policy about which files a document may name belongs to whoever owns
    /// the filesystem, and by rule 2 that is never this crate. The refusal is said out loud
    /// rather than swallowed.
    Supply {
        /// What the bytes were wanted for.
        purpose: Purpose,
        /// The file, or nothing.
        bytes: Option<Vec<u8>>,
    },
    /// The bytes `document` asked for with [`crate::Event::NeedsFile`], whichever document is in
    /// front by now.
    ///
    /// [`Self::Supply`]'s answer with the event's own name on it, for a host with more than one
    /// document open: a file is asked for at one moment and answered at another — at `CLAUDE.md`'s
    /// *ask* level after a person has read a question, and for a document opened behind the front
    /// after the front was given back — and a file answered to whichever document is in front is
    /// lost where that one asked for nothing, and is the wrong one's where it did (ADR 9742).
    ///
    /// Form data, a named page and a decline reach the document where it stands. A file that is a
    /// jump ([`Purpose::is_a_jump`]) brings the document to the front first, because what it
    /// changes is what the reader is looking at. A name no document is open under is answered with
    /// nothing, as [`Self::Respond`]'s is.
    SupplyFor {
        /// The document whose event asked.
        document: DocumentId,
        /// What the bytes were wanted for.
        purpose: Purpose,
        /// The file, or nothing, as [`Self::Supply`]'s.
        bytes: Option<Vec<u8>>,
    },
    /// §12.7.8's form data a server answered [`crate::Event::Submit`]'s request with.
    ///
    /// §12.7.8.1 says FDF "can be used when submitting form data to a server, receiving the
    /// response, and incorporating it into the interactive form", and the incorporating is the
    /// import §12.7.6.4's action already performs — so this is applied through the same reader, the
    /// same `/Status` display and the same `ViewState::import`, with the URL standing where the
    /// action's file name stands.
    ///
    /// **Named by document rather than applied to the one in front**, because an answer arrives
    /// when the server sends it and a person may have changed tabs in between: the form that was
    /// sent is the form the answer is about. A document no longer open takes nothing. What reaches
    /// the network, and whether, is a host's (rule 2, ADR 1291).
    ///
    /// **A file an import names by an absolute URI arrives here too** ([`Answered::Import`]): it is
    /// fetched over the network, so it arrives when the server answers, and the document that asked
    /// is the one it is about for the same reason (ADR 1527).
    Respond {
        /// The document whose submission this answers.
        document: DocumentId,
        /// Which request these bytes answer, which is the word the sentences begin with.
        answers: Answered,
        /// Where the submission went, which the sentences name as the file an import names.
        source: String,
        /// FDF or XFDF, as the answer's media type said.
        format: pdf_model::action::DataFormat,
        /// The answer's body.
        bytes: Vec<u8>,
    },
    /// A submission [`crate::Event::Submit`] asked for that ended with no form data to import:
    /// the host or the reader declined to send it, it could not be sent, it was not answered, the
    /// server refused it, or it answered with something other than §12.7.8's form data.
    ///
    /// **What it carries out is XFA 3.3's**, whose page 447 has the client, "after any attempted
    /// submit operation", run step 1 "\[w]hether or not the submit succeeded": the `postSubmit`
    /// events, which page 389 also fires "\[a]fter a cancelled or failed submit operation".
    /// [`Self::Respond`] fires them where an answer arrives, before it is imported; this is the
    /// end of every other submission, which only the host can see. Named by document
    /// for [`Self::Respond`]'s reason, and a document no longer open takes nothing. The events
    /// have lost the click that raised the submit, as [`Self::Respond`]'s have (ADR 2764).
    ///
    /// **It is also how the viewer learns that a request is held no longer.** What one document's
    /// unended submissions hold is bounded, so a host that ends one with neither command has its
    /// document compose no more once 64 MiB of them stand (ADR 10534).
    Unanswered {
        /// The document whose submission ended.
        document: DocumentId,
    },
    /// A copy of a signature policy's document, fetched from the URL a signature names and handed
    /// back, so that §12.8.3.4.4's "shall enforce signature policy constraints" is carried out over
    /// it as over a copy the file stores.
    ///
    /// **The answer to [`crate::Event::SignaturePoliciesPublished`]**, and named by document for
    /// [`Self::Respond`]'s reason: it arrives when the server answers. Whether to fetch, and over
    /// which network, is the host's under the reader's level (ADRs 1728, 1738); whose copy it is,
    /// is this crate's, from the signature's own identifier and never from `policy`, which only
    /// says which of the published copies this is. A copy whose octets do not digest to the value
    /// the signer signed, and whose own rules do not either, is said and never enforced.
    ///
    /// Answered by [`crate::Event::Reported`] with the sentences the report now has that it did
    /// not before — the constraints and their verdicts, and the signature's verdict where an anchor
    /// was supplied — and never by a second [`crate::Event::SignaturePoliciesPublished`], which
    /// would ask for the copy again. A `policy` the document's signatures do not publish is said
    /// and not kept; a document no longer open takes nothing (ADR 2624).
    PolicyCopy {
        /// The document whose signature named the copy.
        document: DocumentId,
        /// Which published copy this is, as the event listed it.
        policy: pdf_signature::policy::PublishedPolicy,
        /// What the server answered with.
        copy: Vec<u8>,
    },
    /// A CRL or an OCSP response a host fetched from a location [`crate::Query::RevocationLocations`]
    /// named, handed back so that the next verdict asks a certificate's status of it as well as of
    /// the material the file carries (RFC 5280 section 6.1.3 (a)(3), ISO 32000-2 §12.8.4.3).
    ///
    /// Named by document for [`Self::PolicyCopy`]'s reason: it arrives when the server answers.
    /// Whether to fetch is the host's under the reader's level (ADR 4197); whether what came back
    /// says anything is this crate's: a CRL is verified under its issuer's key and a response under
    /// its responder's, exactly as stored material is, so a server's answer can change a status
    /// only where its issuer signed it.
    ///
    /// **Kept beside the document and never written into it** — the document is immutable, and
    /// saving fetched material into §12.8.4.3's DSS is a separate act. At most one answer for each
    /// location the document's signatures name: a second replaces the first, and a `url` none of
    /// them names is said and not kept. Answered by [`crate::Event::Reported`] with the sentences
    /// the report has that it did not before (ADR 4201).
    RevocationMaterial {
        /// The document whose signatures named the location.
        document: DocumentId,
        /// The location, as the query answered it.
        url: String,
        /// What the server answered with.
        material: Vec<u8>,
    },
    /// A worker finished — or failed — the request it was handed.
    ///
    /// A token that does not match the request outstanding is **dropped**, which is the whole
    /// reason the token exists: a page turned while a render was in flight must not be
    /// overwritten by the frame the previous page produced.
    RenderReady {
        /// The token from [`crate::Event::NeedsRender`].
        token: RenderToken,
        /// What the worker did with it.
        rendered: Rendered,
    },
    /// A draw of `page` left marks to a coarser measure than the one the page is drawn by, and
    /// the backend that drew it said which and why (ADR 2280, ADR 2290).
    ///
    /// **A value only the host has**, which is the freeze's test for a message: the core hands
    /// out a display list and never sees the draw, and a draw at one magnification can decline
    /// what a draw at another measures exactly. Keyed by the page rather than by a
    /// [`RenderToken`] because a window of a page drawn past [`crate::MAX_PIXELS`] answers no
    /// token, and that is where the largest marks are drawn.
    ///
    /// Answered by [`crate::Event::Reported`] for the page, **once for each condition while the
    /// page's reading stands**: a zoom gesture draws the page at every magnification it stops at,
    /// and a person needs the sentence once rather than a frame's worth of them. What is said is
    /// kept with the page's other notes, so [`crate::Query::Reports`] says it again. A page that
    /// is not open, or whose reading has gone, takes nothing: the draw was of a page the reader is
    /// no longer looking at.
    ///
    /// **An empty list is a draw that declined nothing**, and is still worth sending by a host that
    /// draws after it answered [`crate::Command::RenderReady`]: each of these is where the page
    /// asks what its type 4 functions met in the draw (§7.10.5.3, ADR 2946), as each answer is.
    Declined {
        /// Which document the page belongs to.
        document: DocumentId,
        /// Which page, zero-based.
        page: usize,
        /// What the draw declined, as many as it named.
        declined: Vec<Declined>,
    },
}

/// One mark a draw left to a coarser measure than the one the page is drawn by, in the words of
/// the backend that drew it — [`Command::Declined`]'s value (ADR 2290).
///
/// **Words rather than the backend's own type**, because this crate names no backend: a draw is a
/// host's, by whichever of them the host chose, and what crosses here is what a person is told.
/// The condition is kept apart from the sentence because the sentence names the mark's pixels,
/// which move with every magnification, and a page is told each condition once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declined {
    /// Why the mark was declined, in the backend's words: what a page is told once by.
    pub condition: String,
    /// The sentence for a person: the condition, the mark, and where on the page it is.
    pub sentence: String,
}

impl Declined {
    /// A decline from what the backend says of its condition and of the whole.
    pub fn new(condition: impl std::fmt::Display, sentence: impl std::fmt::Display) -> Self {
        Self {
            condition: condition.to_string(),
            sentence: sentence.to_string(),
        }
    }
}

/// What the pointer did.
///
/// Three, because §12.5.5 names three situations and two of them are the ends of a press: "\[t]he
/// normal appearance shall be used when the annotation is not interacting with the user … \[t]he
/// rollover appearance shall be used when the user moves the cursor into the annotation's active
/// area without pressing the mouse button … \[t]he down appearance shall be used when the mouse
/// button is pressed or held down within the annotation's active area".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerAction {
    /// The pointer moved with no button down.
    Moved,
    /// The button went down.
    Pressed,
    /// The pointer moved with the button held.
    ///
    /// Distinct from [`Self::Moved`] because the two mean opposite things: a move is a person
    /// looking for something and a drag is a person choosing it. This one extends the selection
    /// and never changes an annotation's appearance.
    Dragged,
    /// The button came up.
    ///
    /// **This is what activates a link**, and only where the button went down on the same
    /// annotation it came up on. The clause states no rule for that — it describes appearances,
    /// not activation — so this is a choice, and it is the one every pointing interface makes:
    /// a press that is dragged away before release is a press the person changed their mind
    /// about.
    Released,
}

/// One change a person made.
///
/// The variants are the two halves of `CLAUDE.md`'s amended exclusion: a value put into
/// something the document already holds, and an object added to it — an annotation, or
/// §7.11.4's embedded file (ADR 0814). All are a log beside an
/// immutable document, and all leave through §7.5.6's incremental update.
///
/// **Two of them are one subtype's**, which is what §12.5.6.6 costs and nothing else here did:
/// a free text annotation's text *is* the annotation, so creating one and then saying what it says
/// are two different things, where [`Self::Markup`] takes its whole meaning from the selection it
/// arrives beside. [`Self::FreeText`] draws the box, [`Self::SetFreeText`] fills it, and the
/// second names its target by object for [`Self::SetField`]'s reason turned around: a field has
/// §12.7.4.2's qualified name and an annotation has none.
#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    /// §12.7.4: put a value into a field, by the fully qualified name §12.7.4.2 gives it.
    ///
    /// A name rather than a widget, because §12.7.4.1 lets one field own several widgets and
    /// "a field's value" is the field's: typing into one of them changes all of them.
    /// [`crate::Query::FieldAt`] is where a host gets the name from a point.
    ///
    /// [`pdf_model::view::Entered::Cleared`] clears the field, which is what a person deleting the
    /// contents of one does and is a different state from never having touched it.
    ///
    /// **The value is a list because of §12.7.5.4's list box.** Table 233 bit 22 — "(PDF 1.4) If
    /// set, more than one of the field's option items may be selected simultaneously" — lets a
    /// choice field hold several items at once, and one string could not say which several. The
    /// shape ADRs 0166, 0167 and 0247 established is that the variant changes and every consumer
    /// fails to compile until it says what it does. ADR 0248.
    SetField {
        /// §12.7.4.2's fully qualified name.
        field: pdf_model::view::QualifiedName,
        /// The new value: characters, §12.7.5.4's chosen options, or nothing.
        value: pdf_model::view::Entered,
    },
    /// §12.7.5.2.3, §12.7.5.2.4: turn a check box or a radio button by a key, by a control the host
    /// placed over the widget or for an assistive technology, and do what a click on it does.
    ///
    /// ISO 32000-2 §12.5.6.19 gives the widget
    ///
    /// > An action that shall be performed when the annotation is activated
    ///
    /// and a form shows the fields that depend on a box in it, so the value and the activation are
    /// one edit: the reader's level for filling in a form is asked once for both, a value that is
    /// refused activates nothing, and one undo takes back the box and what its action set. The
    /// activation is [`Command::Activate`]'s, after the value (ADR 10147).
    ///
    /// A `widget` that is not one of `field`'s turns nothing and says nothing, a host having named
    /// the wrong thing. A click on the page is [`Self::SetField`] and the pointer's own commands. A
    /// click on a control placed over the widget is this edit and **no** [`Command::Pointer`] press or
    /// release, which would do what the box does a second time.
    Turn {
        /// The widget turned.
        widget: ObjectId,
        /// §12.7.4.2's fully qualified name of its field.
        field: pdf_model::view::QualifiedName,
        /// The field's new value: the widget's on state, or `Off`.
        value: pdf_model::view::Entered,
        /// Where the mouse button came up, in device pixels of the viewport, where a mouse turned it:
        /// Table 240's `IncludeCoordinates` sends "the coordinates of the mouse click that caused the
        /// submit-form action".
        at: Option<(f32, f32)>,
    },
    /// §12.5.6.10: mark up **what is selected**, in one of the clause's four ways.
    ///
    /// The first edit that adds an object to a document rather than changing one it already
    /// holds, and `CLAUDE.md` permits exactly it: what a *user* does to an open document is not
    /// authoring, and §7.5.6's incremental update writes it back with the producer's bytes
    /// untouched underneath.
    ///
    /// **The selection is the target, and it is resolved when the command arrives.** The clause
    /// defines these four over *text* — "text markup annotations shall appear as highlights,
    /// underlines, strikeouts … in the text of a document" — and this crate already has that
    /// geometry: [`crate::Query::Selection`]'s quadrilaterals, one per run of a line. Nothing
    /// happens where nothing is selected, which is a host's mistake rather than a document's.
    ///
    /// The colour is Table 166's `/C`, in `DeviceRGB` because that is what the entry's three
    /// components mean. What is *not* carried: Table 166's `/M`, because rule 3 gives this crate
    /// no clock, and `/T`, because a person's name is not something this program knows.
    Markup {
        /// Which of §12.5.6.10's four.
        kind: pdf_model::view::Markup,
        /// Table 166's `/C`, as `DeviceRGB` components in 0..=1.
        colour: [f32; 3],
    },
    /// §12.5.6.6: put an empty free text annotation over a rectangle a person **drew**.
    ///
    /// > A free text annotation ( PDF 1.3 ) displays text directly on the page.
    ///
    /// The geometry is a drag rather than a selection, which is the whole difference from
    /// [`Self::Markup`] and follows from the clause: §12.5.6.10's four "appear as highlights,
    /// underlines, strikeouts … **in the text of a document**" and this one displays text of its
    /// own, so there is nothing on the page for it to be over.
    ///
    /// The two corners are in **device pixels of the viewport**, in either order, exactly as
    /// [`Command::Pointer`]'s point and [`crate::Query::Offset`]'s two are: what a host has is
    /// where the pointer went down and where it came up. The viewer maps them back through the
    /// transform the frame on the screen was drawn with and records what was *done* — the page and
    /// the rectangle in default user space — because the zoom and the scroll that made the mapping
    /// are not part of what a replay must reproduce.
    ///
    /// The colour is the text's, and it goes into Table 177's Required `/DA` rather than into
    /// Table 166's `/C`: that entry is an icon's background, a popup's title bar and a link's
    /// border, and this subtype has none of the three. Nothing happens for a rectangle with no
    /// area, which is a press that never moved.
    ///
    /// Answering *which* annotation it made is [`crate::Query::FreeTextAt`]'s, asked at a point
    /// inside the rectangle — an event carrying it would be a second way to say something a host
    /// can ask.
    FreeText {
        /// Where the drag began, in device pixels from the viewport's top-left corner.
        from: (f32, f32),
        /// Where it ended.
        to: (f32, f32),
        /// The colour of the text, as `DeviceRGB` components in 0..=1.
        colour: [f32; 3],
    },
    /// §12.5.6.6: say what a free text annotation says, as Table 166's `/Contents`.
    ///
    /// That entry is the text to be displayed for the annotation, and on this subtype the text is
    /// the whole of what there is to display. The annotation is named by object because it has no
    /// other name — §12.7.4.2 gives a *field* a qualified name and nothing gives an annotation one —
    /// and a host gets the object from [`crate::Query::FreeTextAt`], which is the same shape
    /// [`Command::Activate`] and [`Command::SetGroup`] already take.
    ///
    /// **Both kinds take it.** An annotation this session added has its text written into its own
    /// dictionary; one the file itself states is the producer's object, and the save writes it again
    /// under its own number with the new `/Contents`, §7.5.6's replacement, leaving the producer's
    /// bytes in the earlier revision (`pdf_model::view::ViewState::set_free_text`, ADR 0304). An
    /// object that is not a free text annotation of the document takes nothing, and the log stays
    /// as it was.
    SetFreeText {
        /// The object [`crate::Query::FreeTextAt`] answered with.
        annotation: ObjectId,
        /// What the annotation now says. Empty is an annotation with nothing in it, which is what
        /// one a person has just drawn is.
        text: String,
    },
    /// Say what the document's title, author, subject or keywords are, or that another of its entries is
    /// to go (ISO 32000-2 §14.3.3), in both places a file keeps them (ADR 11314).
    SetInformation {
        /// The entry, as the information dictionary names it: `Title`, `Author` and the rest.
        key: String,
        /// Its new value, or `None` to take it out.
        value: Option<String>,
    },
    /// Take one property out of the document's metadata packet (ISO 32000-2 §14.3.2, ADR 11314).
    TakeOutMetadata {
        /// The property, by its namespace and its name in it.
        name: pdf_model::xmp::Name,
    },
    /// §12.5.6.4: say what a text note says, as a person typing into its popup window does.
    ///
    /// ISO 32000-2 §12.5.6.14:
    ///
    /// > A popup annotation ( PDF 1.3 ) displays text in a popup window for entry and editing.
    ///
    /// and the note's window is where a person retypes its Table 166 `/Contents`. The annotation
    /// is the note [`crate::PopupWindow::note`] names — the window's own where a text note states no
    /// popup, Table 186's `/Parent` otherwise, a group's primary for its subordinate — because the
    /// text is the note's and a window is only where it is shown. Its icon appearance stays the
    /// producer's and the save writes `/Contents` alone (ADR 1721).
    ///
    /// **Only a note [`crate::PopupWindow::note`] names takes it**: any other annotation's text
    /// is not retyped here, and the edit is refused and said rather than logged as an entry that
    /// did nothing (ADR 1726).
    SetNoteText {
        /// The text note.
        annotation: ObjectId,
        /// What the note now says; empty is a note with nothing in it.
        text: String,
    },
    /// §12.7.5.3: fill a file-select control with a file a **person** chose.
    ///
    /// Table 231 bit 21 makes such a field two things at once:
    ///
    /// > If the FileSelect flag ( PDF 1.4 ) is set, the field shall function as a file-select
    /// > control. In this case, the field's text represents the pathname of a file whose contents
    /// > shall be submitted as the field's value
    ///
    /// — a pathname the field draws, and contents §12.7.6.2 submits. [`Self::SetField`] carries
    /// only the first, and a process `CLAUDE.md` principle 3 gives no filesystem cannot fetch the
    /// second, so the bytes cross the boundary the same way [`Self::Attach`]'s do: rule 2 says the
    /// host owns the filesystem, and what arrives here is the file rather than a path to read.
    ///
    /// **The host ran the chooser, which is what makes this safe.** A *document* naming a path
    /// would be a document asking to read an arbitrary file on this machine, and
    /// `pdf_model::submission` still refuses that by name; the path here is one a person picked,
    /// which is the division `viewer_host::policy::read_import` draws one clause over. A host asks
    /// `viewer_host::policy::may_choose_file` before it opens the chooser, so the four levels of
    /// `CLAUDE.md` principle 3 attach in one place (ADR 1216).
    ///
    /// **A field without Table 231 bit 21 takes nothing**: the flag is what makes a pathname a
    /// value at all, so the edit is reported rather than applied as ordinary text.
    ChooseFile {
        /// §12.7.4.2's fully qualified name of the field.
        field: pdf_model::view::QualifiedName,
        /// The pathname the field's text becomes, spelled as the person's own platform spells it.
        pathname: String,
        /// The file, whole. A [`pdf_model::attachment::filing::Payload`] for [`Self::Attach`]'s
        /// reason: this enumeration derives `Debug` and two hosts print a command.
        bytes: pdf_model::attachment::filing::Payload,
        /// The media type to submit under, where the host knows one.
        mime: Option<String>,
    },
    /// §7.11.4: put a file into the document, in one of §7.11.4.1's two homes.
    ///
    /// > Embedded file streams ( PDF 1.3 ) address this problem by allowing the contents of
    /// > referenced files to be embedded directly within the body of the PDF file.
    ///
    /// The bytes cross whole, for [`Command::Open`]'s reason: rule 2 says the host owns the
    /// filesystem, so what arrives here is the file and never a path. The name is what the file
    /// is filed under — §7.7.4's tree key where the home is the document, and Table 43's `/F`
    /// and `/UF` either way — and it is one namespace for both homes, so that [`Self::Detach`]
    /// by name is never ambiguous: a name already embedded, by the document or by this session,
    /// is refused with [`crate::Event::Reported`], because §7.9.6's keys "shall not overlap".
    ///
    /// What is done is an entry in the log like every other edit: the list
    /// [`crate::Query::Attachments`] answers with holds the file at once, the page draws its
    /// icon at once where the home is a page, [`Command::Undo`] forgets it, and the file on disk
    /// changes only when [`Command::Save`] writes §7.5.6's update — three objects and the tree,
    /// through the same writer `pdf-transform attachments --attach` uses. Which of Table 22's
    /// bits governs it depends on the home, and [`AttachHome`] says which. ADR 0814.
    Attach {
        /// The file, whole. A [`pdf_model::attachment::filing::Payload`] rather than a `Vec<u8>`
        /// for [`Secret`]'s reason one field up: this enumeration derives `Debug` and two hosts
        /// print a command, and a payload prints as its length.
        bytes: pdf_model::attachment::filing::Payload,
        /// The name it is filed under.
        name: String,
        /// Table 43's `/Desc` — and Table 166's `/Contents` where the home is a page, because
        /// §12.5.6.15 makes that the text a reader shows.
        description: Option<String>,
        /// Table 44's `/Subtype`, the media type, where the host knows one.
        mime: Option<String>,
        /// Which of §7.11.4.1's two homes.
        home: AttachHome,
    },
    /// §7.11.4: take an embedded file out of the document, by the name it is filed under.
    ///
    /// The name is [`pdf_model::attachment::Attachment::name`], which is what
    /// [`crate::Query::Attachments`] answered with. A file this session attached is forgotten —
    /// the same outcome as undoing its attach, reached from the list rather than from the log —
    /// and one the document's own `/EmbeddedFiles` tree names leaves the list at once and the
    /// tree when the next save rewrites it, with what the entry alone reached marked free in
    /// §7.5.6's new cross-reference section. A name nothing files is [`crate::Event::Reported`].
    ///
    /// **A file §12.5.6.15's annotation carries in the file's own `/Annots` is not among what
    /// this reaches**: taking it out would be deleting the producer's annotation, which is a
    /// different kind of writing from appending and is `doc/todo/33`'s.
    Detach {
        /// The `/EmbeddedFiles` key.
        name: String,
    },
    /// §12.5.6.4: place a text note — a "sticky note" — at a point, with its window.
    ///
    /// > A text annotation represents a "sticky note" attached to a point in the PDF document.
    ///
    /// The point is in **device pixels of the viewport**, as [`Self::FreeText`]'s corners are, and
    /// the page is the one under it, as [`AttachHome::Page`]'s is: the viewer records the page and
    /// the point in default user space, which is what a replay reproduces. The note's icon hangs
    /// from the point, and Table 172's `/Popup` is written beside it where the window of a note
    /// stating none would open (`pdf_model::view::ViewState::add_note`, ADR 8069). Nothing happens
    /// for a point on no page.
    Note {
        /// Where the note goes, in device pixels from the viewport's top-left corner.
        at: (f32, f32),
        /// Table 166's `/Contents`, the text the window shows.
        text: String,
    },
    /// Table 172's reply: a text annotation whose `/IRT` is the annotation answered, `/RT` left at
    /// its default `R`, shown in the answered annotation's thread rather than on its own
    /// (§12.5.6.2). An annotation on no page, or none Table 171 calls markup, is said rather than
    /// answered (ADR 8069).
    Reply {
        /// The annotation answered: the file's own, or one this session added.
        to: ObjectId,
        /// Table 166's `/Contents`.
        text: String,
    },
    /// §12.5.6.3: set Table 174's state on an annotation for the reader, as a reply carrying
    /// Table 175's `/State` and `/StateModel` and Table 172's `/T`.
    ///
    /// > The T entry … shall specify the user.
    ///
    /// The user is the reader's name, a host preference empty by default (ADR 4175): with none set
    /// the edit is said and refused rather than written without the entry the clause requires. The
    /// model is the state's own (Table 174 pairs each state with one), so it is not a second
    /// field that could disagree (ADR 8069).
    State {
        /// The annotation whose state is set.
        to: ObjectId,
        /// The state, which names its model.
        state: pdf_model::view::CommentState,
    },
    /// Deletes an annotation from its page, with its popup and every reply in its thread, written
    /// by §7.5.6's update as the page's `/Annots` without them and each object marked free
    /// (`pdf_model::view::ViewState::remove_annotation`, ADR 8125). Table 167's bit 8, `Locked`,
    /// is asked at the reader's level for annotating, never refused at the call; a popup, a widget
    /// or an annotation on no page is said rather than deleted. An annotation of a group takes the
    /// whole group (§12.5.6.2, ADR 9912), as it does in [`Edit::Move`] and [`Edit::Resize`].
    Delete {
        /// The annotation deleted: the file's own, or one this session added.
        annotation: ObjectId,
    },
    /// Moves an annotation by a pointer's drag, its appearance as it was: Table 166's `/Rect` and
    /// every other entry that places it, translated in default user space
    /// (`pdf_model::view::ViewState::move_annotation`, ADR 8126). Table 167's bit 8 is asked as
    /// for [`Edit::Delete`].
    Move {
        /// The annotation moved.
        annotation: ObjectId,
        /// Where the drag began, in device pixels from the viewport's top-left corner.
        from: (f32, f32),
        /// Where it ended, likewise.
        to: (f32, f32),
    },
    /// Resizes an annotation to the rectangle a pointer's drag spans, its appearance stream kept
    /// and drawn into the new rectangle by §12.5.5's Algorithm 8.1: Table 166's `/Rect` and every
    /// other entry that places it go through the one map that takes the old rectangle onto the new
    /// (`pdf_model::view::ViewState::resize_annotation`, ADR 8166). Table 167's bit 8 is asked as
    /// for [`Edit::Delete`].
    Resize {
        /// The annotation resized.
        annotation: ObjectId,
        /// One corner of the new rectangle, in device pixels from the viewport's top-left corner.
        from: (f32, f32),
        /// The opposite corner, likewise.
        to: (f32, f32),
    },
    /// Does one thing to several comments, as one step to undo (ADR 11380).
    ///
    /// What cannot be done to one of them is not done to it, and the others have it done. At most
    /// [`MOST_COMMENTS_AT_ONCE`].
    Comments {
        /// The comments.
        annotations: Vec<ObjectId>,
        /// What is done to each.
        deed: CommentDeed,
    },
    /// Deletes, turns, duplicates or moves pages of the document, as one step to undo (ADR 11675).
    ///
    /// The file's pages stay in memory as they are, and what is open has another order of them;
    /// [`crate::Event::PagesRearranged`] says that it has.
    Pages {
        /// Which pages.
        which: crate::WhichPages,
        /// What is done to them.
        work: crate::PageWork,
    },
    /// Marks places for removal, ISO 32000-2 §12.5.6.23's first step: a redaction annotation for each,
    /// and nothing taken out of the page (ADR 11410). One step to undo, however many there are, and at
    /// most [`crate::MOST_PLACES_AT_ONCE`]. A place marked so already is not marked again.
    Redact {
        /// Where.
        at: crate::Marking,
        /// What will be painted there.
        fill: pdf_model::view::MarkFill,
    },
    /// Takes back every mark [`Self::Redact`] set in this session, as one step to undo. A mark the file
    /// brought stays: it is somebody else's, and [`Edit::Delete`] takes it away by itself.
    DiscardRedactions,
}

/// The most comments one [`Edit::Comments`] changes: each is looked for on the document's pages, once
/// more at every undo.
pub const MOST_COMMENTS_AT_ONCE: usize = 500;

/// What is done to several comments at once ([`Edit::Comments`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CommentDeed {
    /// Another colour: Table 166's `/C`, red, green and blue from 0 to 1.
    Colour([f32; 3]),
    /// A state of §12.5.6.3, set by the reader ([`Edit::State`]).
    State(pdf_model::view::CommentState),
    /// Taken away, as [`Edit::Delete`] does.
    Delete,
}

/// Where [`Edit::Attach`] puts a file: one of §7.11.4.1's two homes.
///
/// > An embedded file stream shall be included in a PDF file in one of the following ways:
///
/// — "\[a]ny file specification dictionary in the document may have an EF entry", which "shall be
/// used for file attachment annotations … which associate the embedded file with a location on a
/// page in the document", or the `EmbeddedFiles` entry of the name dictionary, which associates
/// it "with the document as a whole".
///
/// **The two homes read different bits of §7.6.4.2's Table 22, and that is decided from the
/// table's text.** A file filed in the tree is bit 4's — "\[m]odify the contents of the document
/// by operations other than those controlled by bits 6, 9, and 11", the residual no other bit
/// carves out (ADR 0802). A file filed by an annotation is bit 6's, "\[a]dd or modify text
/// annotations": §12.5.6.15 makes the file part of the annotation — it "contains a reference to a
/// file, which typically shall be embedded" — and bit 4's own row hands whatever bit 6 controls
/// to bit 6, so the annotation and the file it carries are one act of annotating, exactly as a
/// markup and the appearance stream it carries are. The consequence is stated rather than hidden:
/// a certification at §12.8.2.2's level 3, or a Table 22 word granting bit 6 and not 4, permits a
/// file on a page and withholds one in the tree. ADR 0814.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AttachHome {
    /// §7.7.4's `/EmbeddedFiles` tree: the document as a whole. Bit 4,
    /// [`pdf_model::restriction::Operation::Modify`].
    Document,
    /// §12.5.6.15's annotation on the page under a point of the viewport, in device pixels from
    /// its top-left corner exactly as [`Command::Pointer`]'s point is. Bit 6,
    /// [`pdf_model::restriction::Operation::Annotate`].
    ///
    /// The icon is a 20-unit square centred on the point in the page's user space — a stated
    /// choice, `pdf_model::attachment::filing::rect_around` — with Table 187's default `PushPin`.
    /// A point on no page attaches nothing, which is a host's mistake rather than a document's.
    Page {
        /// Where, in device pixels from the viewport's top-left corner.
        at: (f32, f32),
    },
}

/// What this reader does with the restrictions a document asserts over it.
///
/// The project owner's statement, in `CLAUDE.md`, names four levels: `off`, `on`, *ask before the
/// operation*, and *warn before the operation*. **All four are here** (ADR 0814), and not as
/// variants nothing produces and nothing answers, but with the event a window receives and the
/// command that answers it —
/// [`crate::Event::Asking`] answered by [`Command::Answer`], and [`crate::Event::Warned`] after
/// an edit that went ahead — which is the shape [`crate::Event::PasswordRequired`] already had.
///
/// **What made them cheap to add is that nothing here is `#[non_exhaustive]`.** Every consumer
/// of this crate failed to compile until it said what it does about the two events, which is the
/// whole reason `doc/ui-boundary.md` keeps these enums exhaustive (ADR 0212, ADR 0814).
///
/// **The four levels themselves live in `pdf_model::restriction::Level`**, mapped by
/// [`RestrictionLevel::level`], and this
/// type exists so that a host names the level in this crate's vocabulary rather than in
/// `pdf-model`'s. `Viewer::standing` asks `pdf_model::restriction::decide` once per edit and
/// matches its verdict exhaustively. ADR 0803.
///
/// **Which level a person is at is the host's to supply and never asked here**, and the host
/// supplies one *per operation* ([`RestrictionPolicy`]) rather than one for all of them (ADR
/// 1144).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RestrictionLevel {
    /// Obey what the document asserts: the operation is refused and the reason is said, as
    /// [`crate::Event::Refused`].
    ///
    /// §7.6.4.1's `shall` — "PDF readers shall respect the intent of the document creator by
    /// restricting user access to an encrypted PDF file according to the permissions contained in
    /// the file" — is kept by a reader at this level.
    On,
    /// Ignore what the document asserts and perform the operation.
    ///
    /// **This does not make the file say something untrue.** §12.8.2.3's withdrawal of a `/UR3`
    /// whose grant a save exceeds still happens, because that is not a restriction on the reader
    /// — it is a statement the *file* would be making about bytes nobody signed. Turning a
    /// restriction off is the reader's; making the file lie is not.
    ///
    /// **The default**, and it is the project owner's sentence rather than a convenience:
    /// `CLAUDE.md` says a document's restrictions "are low priority" and that "it shall always be
    /// possible to turn them off", because "\[a] restriction a reader cannot switch off is a
    /// restriction imposed on the reader by somebody else's file, and this program is the
    /// reader's". §7.6.4.1's `shall` is not thereby unread: it is the level above, one command
    /// away, and a reader who wants it has it (ADR 1144).
    #[default]
    Off,
    /// Put what the document asserts to the person and wait: [`crate::Event::Asking`], answered
    /// by [`Command::Answer`], with the edit held in between and nothing done until a `yes`.
    Ask,
    /// Perform the operation and then say what the document asserted: [`crate::Event::Warned`],
    /// after the edit and after the [`crate::Event::Dirty`] it caused.
    Warn,
}

impl RestrictionLevel {
    /// The same level as `pdf_model::restriction` names it.
    #[must_use]
    pub const fn level(self) -> pdf_model::restriction::Level {
        match self {
            Self::On => pdf_model::restriction::Level::On,
            Self::Off => pdf_model::restriction::Level::Off,
            Self::Ask => pdf_model::restriction::Level::Ask,
            Self::Warn => pdf_model::restriction::Level::Warn,
        }
    }
}

/// One [`RestrictionLevel`] per operation a document can restrict — the reader's policy, whole.
///
/// **A level per operation rather than one for the window**, which is `CLAUDE.md` principle 3's
/// four levels applied where the principle's own subject lives: §7.6.4.2's Table 22 does not
/// state one permission, it states eight positions with eight different subjects, and a reader
/// who wants to be asked before text leaves the program has said nothing at all about whether
/// they want to be asked before each keystroke into a form field. One level could not tell those
/// apart, and a person forced to choose the stricter of the two would have had a restriction
/// imposed on them by the shape of this type (ADR 1144).
///
/// **Every entry but two is [`RestrictionLevel::Off`] by default.** See that variant for the
/// owner's sentence; the short form is that a restriction the reader did not ask for is somebody
/// else's file deciding what the reader may do with it. **The first is `OverridePreference`**,
/// §12.2's `/Enforce`, whose default the owner set at [`RestrictionLevel::Warn`]
/// (`doc/questions/A834`, item 2): the dialogue opens on the document's preference, the reader may
/// change it, and the document's request is said (ADR 2840). **The second is `ChangeReadOnly`**,
/// Table 227's and Table 167's `ReadOnly`, whose default the owner set at [`RestrictionLevel::On`]
/// so that a calculated field is not typed over by accident (`doc/questions/A1156`, ADR 4007).
///
/// **Total over `pdf_model::restriction::Operation`**, so that a reader states one policy for this
/// program rather than one per face, and so that an operation a window gains is already the
/// reader's to set: a policy with a hole in it would have to grow a message to fill it. `Print` is
/// asked at [`Command::Print`], which the GTK and Qt windows and the Windows print job send, and
/// `Assemble` at [`Command::Archive`], which every window sends; the batch tool `quorra-transform`
/// reads the same restriction list onto a policy of its own, one level per operation (ADR 6637).
///
/// **`Print` and `PrintFaithfully` are two entries because Table 22 states two consequences**:
/// bit 3 clear withholds printing and bit 12 clear withholds only the fidelity, with printing
/// going ahead at a quality the processor chooses. A reader may want to be asked about one and
/// not the other, which one level could not say (ADR 1203).
///
/// **One entry is not about a verb a person presses**: `Process` is §12.11.6's, and what its level
/// decides is whether a document whose unmet requirements pass §12.11.3's threshold is processed
/// at all. It is asked once, where the document opens, and never again (ADR 1167).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestrictionPolicy {
    copy: RestrictionLevel,
    annotate: RestrictionLevel,
    fill_in_form: RestrictionLevel,
    print: RestrictionLevel,
    print_faithfully: RestrictionLevel,
    modify: RestrictionLevel,
    assemble: RestrictionLevel,
    process: RestrictionLevel,
    hand_over_media: RestrictionLevel,
    save: RestrictionLevel,
    override_preference: RestrictionLevel,
    change_read_only: RestrictionLevel,
    switch_locked_layer: RestrictionLevel,
    break_certification: RestrictionLevel,
}

impl Default for RestrictionPolicy {
    /// [`RestrictionLevel::Off`] for every operation but three: [`RestrictionLevel::Warn`] for
    /// §12.2's `/Enforce` — the owner's default for it (`doc/questions/A834`, ADR 2840) —
    /// [`RestrictionLevel::On`] for a read-only field (`doc/questions/A1156`, ADR 4007), and
    /// [`RestrictionLevel::Ask`] for a change that ends a certification (ADR 11520).
    fn default() -> Self {
        Self::uniform(RestrictionLevel::Off)
            .with(
                pdf_model::restriction::Operation::OverridePreference,
                RestrictionLevel::Warn,
            )
            // Table 227's and Table 167's `ReadOnly`, `on` by the owner's choice so that a
            // calculated field stays out of reach until the reader says otherwise
            // (`doc/questions/A1156`, ADR 4007).
            .with(
                pdf_model::restriction::Operation::ChangeReadOnly,
                RestrictionLevel::On,
            )
            // `ask` as delivered, since the change ends somebody's signature (ADRs 10926 and 11520).
            .with(
                pdf_model::restriction::Operation::BreakCertification,
                RestrictionLevel::Ask,
            )
    }
}

impl RestrictionPolicy {
    /// Every operation a policy holds a level for, in one order:
    /// `pdf_model::restriction::Operation::ALL`.
    ///
    /// The order is what the wire, the C ABI and a command line all enumerate in, so that the
    /// three cannot drift: a policy is one level per operation and this says which operations and
    /// in what sequence.
    pub const OPERATIONS: [pdf_model::restriction::Operation; 14] =
        pdf_model::restriction::Operation::ALL;

    /// The same level for every operation — the one value [`Command::Restrict`] used to carry.
    #[must_use]
    pub const fn uniform(level: RestrictionLevel) -> Self {
        Self {
            copy: level,
            annotate: level,
            fill_in_form: level,
            print: level,
            print_faithfully: level,
            modify: level,
            assemble: level,
            process: level,
            hand_over_media: level,
            save: level,
            override_preference: level,
            change_read_only: level,
            switch_locked_layer: level,
            break_certification: level,
        }
    }

    /// The level this reader set for one operation.
    #[must_use]
    pub const fn level(self, operation: pdf_model::restriction::Operation) -> RestrictionLevel {
        use pdf_model::restriction::Operation as O;
        match operation {
            O::Extract => self.copy,
            O::Annotate => self.annotate,
            O::FillInForm => self.fill_in_form,
            O::Print => self.print,
            O::PrintFaithfully => self.print_faithfully,
            O::Modify => self.modify,
            O::Assemble => self.assemble,
            O::Process => self.process,
            O::HandOverMedia => self.hand_over_media,
            O::Save => self.save,
            O::OverridePreference => self.override_preference,
            O::ChangeReadOnly => self.change_read_only,
            O::SwitchLockedLayer => self.switch_locked_layer,
            O::BreakCertification => self.break_certification,
        }
    }

    /// The same policy with one operation's level replaced.
    #[must_use]
    pub const fn with(
        mut self,
        operation: pdf_model::restriction::Operation,
        level: RestrictionLevel,
    ) -> Self {
        use pdf_model::restriction::Operation as O;
        match operation {
            O::Extract => self.copy = level,
            O::Annotate => self.annotate = level,
            O::FillInForm => self.fill_in_form = level,
            O::Print => self.print = level,
            O::PrintFaithfully => self.print_faithfully = level,
            O::Modify => self.modify = level,
            O::Assemble => self.assemble = level,
            O::Process => self.process = level,
            O::HandOverMedia => self.hand_over_media = level,
            O::Save => self.save = level,
            O::OverridePreference => self.override_preference = level,
            O::ChangeReadOnly => self.change_read_only = level,
            O::SwitchLockedLayer => self.switch_locked_layer = level,
            O::BreakCertification => self.break_certification = level,
        }
        self
    }

    /// The word a person types for one operation, and the word a wire spells it as:
    /// `pdf_model::restriction::Operation::word`, the one vocabulary every window and the batch
    /// tool read a restriction list in (ADR 6637).
    #[must_use]
    pub const fn word(operation: pdf_model::restriction::Operation) -> &'static str {
        operation.word()
    }

    /// The operation a word names, if any — [`RestrictionPolicy::word`] read backwards, which is
    /// `pdf_model::restriction::Operation::named`.
    #[must_use]
    pub fn operation_named(word: &str) -> Option<pdf_model::restriction::Operation> {
        pdf_model::restriction::Operation::named(word)
    }

    /// This policy as one document sees it: the window's levels, with that document's departures
    /// over them.
    ///
    /// The whole of the layering, in one place, so that no consumer composes the two for itself:
    /// an operation the document said nothing about is the window's level, and an operation it did
    /// is the document's. `RestrictionOverride::NONE` gives the policy back unchanged, which is
    /// what makes a document that was never overridden cost nothing to ask about. ADR 1145.
    #[must_use]
    pub fn under(self, departures: RestrictionOverride) -> Self {
        let mut policy = self;
        for operation in Self::OPERATIONS {
            if let Some(level) = departures.level(operation) {
                policy = policy.with(operation, level);
            }
        }
        policy
    }
}

/// What a reader's levels apply to: the window, or the one document in front of them.
///
/// **The scope [`RestrictionPolicy`] could not express, and a menu is what found it.** A
/// viewer-wide policy is a statement about the *reader* — which is why every host-supplied value
/// in this crate applies to every document a window opens (ADR 0604) — and that is exactly what
/// makes it unable to say *for this document, ask before copying*. The document a reader is
/// unsure of is one file; setting the window to *ask* for it asks about every other file too, and
/// a reader who then turned the window back has silently changed the policy for documents they
/// were not thinking about.
///
/// Neither scope weakens the other: the window's levels are what a document inherits when it
/// opens, and an override is what one document departs from them in for as long as it is open.
/// ADR 1145.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestrictionScope {
    /// The window's own levels — every document it holds, and every one it opens afterwards.
    ///
    /// The whole policy, a level for each operation, which is what [`Command::Restrict`] has
    /// carried since ADR 1144 and what a command line still sets.
    Window(RestrictionPolicy),
    /// What the focused document departs from the window's levels in, until it closes.
    ///
    /// [`RestrictionOverride::NONE`] is a document back at the window's levels, which is what
    /// every document opens at and what a menu's *use the window's level* entry sends.
    Document(RestrictionOverride),
}

/// What one document departs from [`RestrictionPolicy`] in — one **optional** level per operation.
///
/// **Optional per operation rather than a second whole policy, and that is the decision rather
/// than a convenience** (ADR 1145). A menu sets one operation at a time, so an override carrying
/// every level would freeze the others at whatever the window held when the first was chosen: a
/// reader who asked to be questioned before copying *this* document would have detached its
/// annotating from the window's as well, and nothing on the screen would say so. An [`Option`] for
/// each says exactly what was departed from and nothing more.
///
/// `None` is not a fifth level. It is the absence of one — the operation follows the window — and
/// it is why [`Self::NONE`] is both what a document opens at and what puts one back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RestrictionOverride {
    copy: Option<RestrictionLevel>,
    annotate: Option<RestrictionLevel>,
    fill_in_form: Option<RestrictionLevel>,
    print: Option<RestrictionLevel>,
    print_faithfully: Option<RestrictionLevel>,
    modify: Option<RestrictionLevel>,
    assemble: Option<RestrictionLevel>,
    process: Option<RestrictionLevel>,
    hand_over_media: Option<RestrictionLevel>,
    save: Option<RestrictionLevel>,
    override_preference: Option<RestrictionLevel>,
    change_read_only: Option<RestrictionLevel>,
    switch_locked_layer: Option<RestrictionLevel>,
    break_certification: Option<RestrictionLevel>,
}

impl RestrictionOverride {
    /// A document that departs from the window's levels in nothing.
    ///
    /// What every document opens at, and what a reader sends to give one operation — or all six —
    /// back to the window's policy.
    pub const NONE: Self = Self {
        copy: None,
        annotate: None,
        fill_in_form: None,
        print: None,
        print_faithfully: None,
        modify: None,
        assemble: None,
        process: None,
        hand_over_media: None,
        save: None,
        override_preference: None,
        change_read_only: None,
        switch_locked_layer: None,
        break_certification: None,
    };

    /// The level this document departs to for one operation, if it departs at all.
    #[must_use]
    pub const fn level(
        self,
        operation: pdf_model::restriction::Operation,
    ) -> Option<RestrictionLevel> {
        use pdf_model::restriction::Operation as O;
        match operation {
            O::Extract => self.copy,
            O::Annotate => self.annotate,
            O::FillInForm => self.fill_in_form,
            O::Print => self.print,
            O::PrintFaithfully => self.print_faithfully,
            O::Modify => self.modify,
            O::Assemble => self.assemble,
            O::Process => self.process,
            O::HandOverMedia => self.hand_over_media,
            O::Save => self.save,
            O::OverridePreference => self.override_preference,
            O::ChangeReadOnly => self.change_read_only,
            O::SwitchLockedLayer => self.switch_locked_layer,
            O::BreakCertification => self.break_certification,
        }
    }

    /// The same override with one operation's departure replaced — `None` giving it back to the
    /// window.
    #[must_use]
    pub const fn with(
        mut self,
        operation: pdf_model::restriction::Operation,
        level: Option<RestrictionLevel>,
    ) -> Self {
        use pdf_model::restriction::Operation as O;
        match operation {
            O::Extract => self.copy = level,
            O::Annotate => self.annotate = level,
            O::FillInForm => self.fill_in_form = level,
            O::Print => self.print = level,
            O::PrintFaithfully => self.print_faithfully = level,
            O::Modify => self.modify = level,
            O::Assemble => self.assemble = level,
            O::Process => self.process = level,
            O::HandOverMedia => self.hand_over_media = level,
            O::Save => self.save = level,
            O::OverridePreference => self.override_preference = level,
            O::ChangeReadOnly => self.change_read_only = level,
            O::SwitchLockedLayer => self.switch_locked_layer = level,
            O::BreakCertification => self.break_certification = level,
        }
        self
    }

    /// Whether this document departs from the window's levels in anything at all.
    ///
    /// What a window asks in order to say so — a reader whose document is being treated
    /// differently from the rest is owed the sentence, which is trap 5 applied to a policy.
    #[must_use]
    pub fn departs(self) -> bool {
        self != Self::NONE
    }
}

/// Whether §12.4.4's presentation is running, as the host has said.
///
/// Two states rather than four, and unlike [`RestrictionLevel`] that is not an instalment: the
/// clause has two — "when a user enters presentation mode" and "when presentation mode ends" —
/// and a third would be a state no sentence of §12.4.4 produces and no host answers, which is
/// what `doc/todo/38` forbids.
///
/// What this crate does with it is §12.4.4.2's, and full screen is deliberately not part of it.
/// §12.4.4.1 says a processor "may allow a document to be displayed in the form of a presentation
/// or slide show" and says nothing whatever about a window; what the clause states is the advance
/// timing, the transition and the current navigation node, and those are what change here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PresentationMode {
    /// A document being read. The default, and what every host that never sends this gets.
    #[default]
    Off,
    /// A presentation is running: §12.4.4.2's nodes are respected and a page turn plays `/Trans`.
    On,
}

/// What [`Command::Select`] asks for.
///
/// Not in ISO 32000-2, which says nothing about selecting text. Every entry here is a choice
/// about a user interface, and the choices are in `viewer-core`'s `select` module rather than in
/// a host so that two hosts cannot make them differently.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Selection {
    /// Everything the page reads back as.
    All,
    /// The words between two points, as a drag from the first to the second marks them, and what lies
    /// under the points is not pressed: a tool in the hand marks words that are a link's too.
    ///
    /// In device pixels from the viewport's top-left corner. A point on no page leaves the selection as
    /// it is.
    Between {
        /// Where the drag began.
        from: (f32, f32),
        /// Where it is.
        to: (f32, f32),
    },
    /// Nothing.
    None,
}

/// What a step of [`Command::Find`] is doing.
///
/// Three verbs rather than one, because "look for this string" and "keep looking" and "stop
/// looking" are three different things a find bar does and a host that had to infer which from
/// the string alone could not tell a re-typed needle from a request for the next occurrence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Find {
    /// Look for a string, beginning at what is selected now, and take the first step.
    ///
    /// Sent again for every *next* and *previous*: the search starts from the current selection,
    /// so a second `Start` with the same string finds the occurrence after the one it is on.
    /// Whatever search was in progress is abandoned.
    Start {
        /// What to look for, read as [`crate::Viewer::match_as`] last said. Case is folded and a space matches whatever separated the words on
        /// the page — see [`crate::Query::Find`], which uses the same rule so that the page's
        /// highlights and the document's search cannot disagree.
        needle: String,
        /// Which way through the document.
        direction: FindDirection,
    },
    /// Read one more page of the search already in progress.
    ///
    /// What a host pumps until [`crate::Event::Searched`] says nothing is remaining. Nothing at
    /// all when no search is in progress, which is the right answer for a host that pumped once
    /// too often.
    Continue,
    /// Go to a place that a [`crate::WordsReader`] found, and select it, as a search does with the place
    /// it finds. What pressing a row of a list of finds sends (ADR 11481). The answer is a
    /// [`crate::Event::Searched`] with the place and nothing remaining.
    Show {
        /// The page, zero-based.
        page: usize,
        /// The range of its readback.
        range: (usize, usize),
    },
    /// Forget the search in progress.
    ///
    /// What closing a find bar sends. It does not clear the selection: what is selected is a
    /// separate statement and [`Command::Select`] is how a host clears it.
    Stop,
}

/// Which way through the document a [`Command::Find`] reads.
///
/// **Wrapping is this crate's choice and not the standard's**, which describes no find bar at
/// all: a search that runs off the end comes round to the beginning and stops where it started,
/// so every occurrence is reachable from anywhere and none is reported twice.
/// [`crate::Event::Searched`] says when it has wrapped, because a host that wants to tell a
/// person cannot work it out. Annex O's `search` does **not** wrap — it wants "the first matching
/// word in the document", so it begins at the beginning and stops at the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindDirection {
    /// Down the document from where the selection is.
    Forward,
    /// Up it.
    Backward,
}

/// How a host saw a field's value committed, for [`Command::CommitField`].
///
/// XFA 3.3 page 402 numbers four things that happen to a field's value as the field loses the
/// focus, and two of them a host's commit message can say: Enter, the 2, and nothing this crate
/// can number — a click on a list's item, which is within the field and so not page 402's click
/// outside it, or a toolkit's control losing the keyboard to a cause the toolkit does not report.
/// A tab and a press outside the field are this crate's own focus moves and are numbered where
/// they happen (ADR 2726).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Committing {
    /// The person pressed Enter.
    Enter,
    /// The host does not know which of page 402's ways it was.
    Unstated,
}

/// Which way [`Command::Focused`] moves through §12.5.1's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusMove {
    /// The next annotation, wrapping to the first at the end. What the tab key means.
    Next,
    /// The previous one, wrapping to the last. What shift-tab means.
    Previous,
    /// Nothing focused, which is what a click outside every annotation already does.
    None,
}

/// Which request the form data in [`Command::Respond`] answers.
///
/// Both end in §12.7.8's import; what differs is the word a person reads in front of every sentence
/// the import says, because a server's answer to a form they sent is not a file a document asked to
/// import (ADRs 1291, 1527).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answered {
    /// §12.7.6.2's submission, answered with FDF or XFDF.
    Submission,
    /// A file an import named by an absolute URI — Table Annex O.4's `fdf`, or §12.7.6.4's action
    /// naming one — fetched by the host and arriving when the server answered.
    Import,
}

/// What a file the viewer asks a host for is wanted for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// §12.7.6.4's import-data action: the file holds §12.7.8's form data.
    ImportData,
    /// §12.6.4.4's embedded go-to: Table 204's `/F`, "\[t]he root document of the target relative
    /// to the root document of the source".
    ///
    /// The bytes are a **PDF**, and the clause says so: "\[e]mbedded go-to actions work only for
    /// files of Type PDF". What comes back replaces the document on the screen, at the
    /// destination the action names inside it, so a host that supplies the wrong file has
    /// answered a different question rather than made a mistake this crate can see.
    TargetRoot,
    /// §12.6.4.3's remote go-to: Table 203's `/F`, "\[t]he file in which the destination shall be
    /// located".
    ///
    /// The bytes are a **PDF**: §12.6.4.3's own NOTE says a remote go-to "cannot be used with
    /// embedded files", and §12.3.2.2's NOTE says why the destination needs that file rather
    /// than this one — "the page parameter specifies an integer page number within the remote
    /// document instead of a page object in the current document". What comes back replaces the
    /// document on the screen, at the page the action names inside it. ADR 1227.
    RemoteDocument,
    /// §12.7.8's named page in a second file: Table 253's `/F`, "\[t]he file containing the named
    /// page".
    ///
    /// The bytes are a **PDF**, and one page of it becomes part of the document being read rather
    /// than replacing it: Table 249's `/APRef` makes that page a push-button's appearance and
    /// Table 252's `/TRef` adds it to the document. Both are raised *while* §12.7.6.4's import is
    /// being applied, which is the second question §12.6.4.4's suspended walk already has a shape
    /// for. ADR 1239.
    NamedPage,
    /// §12.6.4.7's thread in a second file: Table 209's `/F`, "\[t]he file containing the thread".
    ///
    /// The bytes are a **PDF**, and what comes back replaces the document on the screen at the
    /// page §12.4.3's bead is on — [`Self::RemoteDocument`]'s act reached through a different
    /// table. ADR 1239.
    ThreadDocument,
    /// §12.6.4.6's launch action: Table 207's `/F`, "\[t]he application that shall be launched or
    /// the document that shall be opened or printed".
    ///
    /// The bytes **may** be a PDF, and only they can say: a file specification's name is no
    /// evidence of what the file is. One whose §7.5.2 header says it is a PDF is opened as
    /// [`Self::RemoteDocument`]'s is, beside the one being read where Table 207's `/NewWindow` asks;
    /// anything else is not opened here, and the host says whether it was a program, started
    /// never, or a document handed to this machine's own handler at the reader's level (ADRs 1368,
    /// 1358, 2171).
    LaunchDocument,
}

impl Purpose {
    /// Whether a file supplied for this moves what the reader is looking at: every purpose but the
    /// two whose file is read *into* the document, §12.7.6.4's form data and §12.7.8's named page.
    #[must_use]
    pub const fn is_a_jump(self) -> bool {
        match self {
            Self::ImportData | Self::NamedPage => false,
            Self::TargetRoot
            | Self::RemoteDocument
            | Self::ThreadDocument
            | Self::LaunchDocument => true,
        }
    }
}

/// What a host does with a page whose whole raster would be past [`crate::MAX_PIXELS`] —
/// [`Command::Oversize`]'s value (ADR 1892).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Oversize {
    /// The page is refused at that size, by name: the host holds whole-page rasters.
    #[default]
    Refused,
    /// The page is asked for at its whole target and the host answers [`Rendered::Listed`],
    /// drawing from the list only the part of the page its window shows.
    Listed,
}

/// What a worker did with a [`crate::RenderRequest`].
///
/// Four outcomes rather than a `Result<Raster, E>`, because a host that draws straight to its
/// own surface has no raster to hand back and has not failed either. That is the difference
/// between tier 1 and tier 2 of this project's three pixel tiers, and it is the only place in
/// the protocol where the two differ.
///
/// **Two of the four say the viewer holds no pixels, and they are not the same statement.**
/// [`Self::Presented`] is about the *viewer* — this host draws every page onto its own surface,
/// for good, at whatever size its window is — and [`Self::Listed`] is about *this page*. The
/// difference is what [`crate::MAX_PIXELS`] is for: a host that has presented once is asking for
/// no allocation here ever again and the budget stops applying to it, while a host that took one
/// page's list may hand the next one back as pixels and must go on being bounded.
#[derive(Debug)]
pub enum Rendered {
    /// Tier 1: the pixels, for the viewer to hold and the host to blit when it is told to.
    ///
    /// The viewer keeps them, so scrolling and exposing repaint from memory rather than
    /// re-rendering. 1920×1080 RGBA is 8.3 MB; one frame per open document is the whole cost.
    Raster(Raster),
    /// Tier 2: the host drew the request onto its own surface and presented it.
    ///
    /// The viewer holds no pixels, so it cannot repaint on the host's behalf: a tier-2 host is
    /// told what changed by [`crate::Event::Damage`] and re-renders. It keeps its own display
    /// list to do that with — the request it was handed is enough.
    ///
    /// **A statement about the host and not about the page**, and it is remembered as one: after
    /// it, [`crate::Query::Frame`] answers [`crate::Answer::None`] for every page and
    /// [`crate::MAX_PIXELS`] stops bounding what this crate asks for, because nothing here will
    /// hold a whole-page raster again. A host that means it about one page wants [`Self::Listed`].
    Presented,
    /// The host took this request's own [`crate::RenderRequest::list`] and holds the page itself.
    ///
    /// **Per page, which is the whole of what distinguishes it from [`Self::Presented`].** The
    /// viewer keeps no pixels for this page and will not repaint it, exactly as for a presented
    /// one; what it does not do is conclude anything about the host. The page holds its place in
    /// the arrangement, so the scheduler does not ask for it again; [`crate::Query::Frame`] goes
    /// on answering for the pages whose pixels this crate *is* holding; and
    /// [`crate::MAX_PIXELS`] goes on bounding every request, because the next page may come back
    /// as [`Self::Raster`].
    ///
    /// It exists for a host that can afford the pixels of some pages and would rather have the
    /// marks of others — `viewer-confined`'s worker is the one in this tree, which compares the
    /// two byte counts per page and ships whichever is smaller. Answering [`Self::Presented`]
    /// there would take the raster budget off a process running under an address-space ceiling,
    /// where an unbounded allocation is a kill rather than a refusal (ADR 0640).
    ///
    /// [`crate::Event::Damage`] follows it, because taking a list is not the same as having
    /// drawn it: the host, or whoever the host is answering for, still has a page to put on a
    /// screen.
    Listed,
    /// The request could not be drawn, and this is why.
    ///
    /// Reported rather than swallowed: a viewer that silently shows the previous page when a
    /// render fails is telling the person something false about the document.
    Failed(String),
}

/// Which page to show.
///
/// Relative and absolute in one enum because they are one question — "which page next" — and a
/// host that had to turn a key press into an index would be doing the clamping itself.
///
/// **There is deliberately no `Destination` variant** (ADR 0144): §12.3.3 asks a click to "jump
/// to a destination **or** trigger an action", so what a panel row sends is
/// [`Command::Activate`] — the item's object, from which this crate reads `/Dest` *and* `/A`.
/// A variant carrying only the jump would have been a path nobody takes, and `CLAUDE.md` forbids
/// shipping one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageTarget {
    /// A zero-based index, which is the page tree's numbering and not a reader's.
    Index(usize),
    /// The first page.
    First,
    /// The last page.
    Last,
    /// The next page, or nowhere if this is the last.
    Next,
    /// The previous page, or nowhere if this is the first.
    Previous,
    /// A signed number of pages from here, clamped to the document.
    ///
    /// Clamped rather than wrapping: paging past the end and landing back at page one is
    /// disorienting, and the end of a document is information worth feeling.
    Relative(isize),
}

/// The two ends of §8.11.4.5's print operation — [`Command::Print`].
///
/// Two messages rather than one because the clause states a duration rather than an instant: the
/// `Print` usage application dictionaries' changes "shall persist only for the duration of the
/// print operation; then all groups shall revert to their prior states". A single message could
/// say when to apply them and never when to take them back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Printing {
    /// Ask §7.6.4.2's bit 3, and on a yes interpret this document's pages for paper.
    ///
    /// Answered by [`crate::Event::Printing`] where it goes ahead, and by
    /// [`crate::Event::Refused`], [`crate::Event::Asking`] or [`crate::Event::Warned`] where the
    /// document asserts something and this reader's level says to notice it.
    Start(Sheet),
    /// The person chose a different sheet in the dialogue the grant opened.
    ///
    /// **Asks nothing.** §7.6.4.2's bit 3 was asked by [`Self::Start`], and a different paper is
    /// not a second operation — a print dialogue that asked a person for permission again because
    /// they changed the tray would be asking about something the bit does not distinguish. Does
    /// nothing where no operation is running, which is what makes it safe for a dialogue that can
    /// be opened before the grant arrives.
    ///
    /// It exists because the two are known at different moments: the policy has to be asked
    /// before a dialogue appears, and the paper is what the dialogue is for.
    Paper(Sheet),
    /// The job spools in the colourants of the press each page's output intent describes (ADR
    /// 3909), so that press is the page's actual output device.
    ///
    /// **Asks nothing, for [`Self::Paper`]'s reason**, and is known at the same kind of moment:
    /// whether a job goes to a press is the printer's answer, which a host has after the grant.
    /// It decides what a page that states no blending space composites in — ISO 32000-2 §11.4.7:
    /// "The page group's initial blending colour space is inherited from the native colour space
    /// of the actual, assumed or simulated output device" — so such a page under a
    /// four-component intent is drawn in that press and printed as its own components (ADR 9174).
    /// Does nothing where no operation is running; [`Self::Finish`] takes it back.
    OntoPress,
    /// An annotation is hidden or shown in the window this print is of, by an action or a script
    /// ([`crate::Query::HiddenAnnotations`]), which the file does not say. Said before
    /// [`Self::Start`] by a job with a viewer of its own. §12.6.4.11's action works "by setting or
    /// clearing their Hidden flags", and Table 167's `Hidden` counts on paper as on the screen (ADR
    /// 11802).
    Hidden {
        /// The annotation.
        annotation: ObjectId,
        /// Whether it is hidden.
        hidden: bool,
    },
    /// The operation is over: §8.11.4.5's groups revert and the pages go back to the screen's
    /// reading of Table 167.
    ///
    /// Sent whether the job finished or the person cancelled — the clause's sentence is about the
    /// duration of the operation and says nothing about how it ended — and harmless where no job
    /// is running.
    Finish,
}

/// What [`Command::Archive`] asks for: the part and level, and the profile that answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Archiving {
    /// The part and level of ISO 19005 the file is to conform to.
    ///
    /// **No default, for the command line's reason**: which part and level an archive accepts
    /// is the one thing this program cannot work out for a person (`quorra-transform archive`'s
    /// `--to`, `doc/pdf-a-conversion-limits.md` section 9).
    pub target: pdf_archive::Target,
    /// The shipped profile whose rows answer the refusals, by the name it states for itself.
    ///
    /// A lower bound on what the conversion may lose and never an instruction to lose it (ADR
    /// 1942); one of `pdf_archive_convert::profiles::SHIPPED`'s names, refused by the host that runs
    /// the conversion where it is not.
    pub profile: String,
}

/// The paper a print operation is going onto.
///
/// **§12.5.6.22's target media, and the printer's resolution, which are the two things about a
/// print job that change what is drawn.** Everything else a print dialogue offers — copies,
/// collation, duplex, which tray — changes how many sheets come out and in what order, and no
/// clause makes any of it a question about the page's marks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sheet {
    /// The media rectangle in default user space units, positioned where the page sits on it.
    ///
    /// Table 194 measures `/H` and `/V` as percentages "of the width of the target media", and
    /// §12.5.6.22 translates "the origin of the media (e.g., printed page) to the origin of the
    /// default user space" — so this is a rectangle rather than a width and a height, and its
    /// lower-left corner is that origin. A host that prints a page at its own size onto a larger
    /// sheet states where the page's corner landed on it.
    ///
    /// **`None` is Table 193's own other branch and not a missing value**: "\[i]f the dimensions of
    /// the target media are not known at the time of drawing, drawing shall be done relative to
    /// the dimensions specified by the page's MediaBox entry". A window that shows what would
    /// print without having a printer is exactly in that position, and saying so is a truer answer
    /// than a sheet size it invented.
    #[expect(
        clippy::doc_markdown,
        reason = "verbatim quotation: Table 193 spells MediaBox without backticks"
    )]
    pub media: Option<[f32; 4]>,
    /// Pixels per default user space unit at the printer's resolution — 300 dpi is 300/72.
    ///
    /// A scale rather than a dots-per-inch figure for [`Zoom::Scale`]'s reason: this crate
    /// rasterises in pixels per unit and a second unit on the boundary is a second place to
    /// divide by 72. `viewer_host::printing::scale` is where a host turns what its print system
    /// reported into this number, clamped to a stated budget.
    pub scale: f32,
    /// What §12.5.6.22's matrix B scales the page by when it is placed on that media.
    ///
    /// `1.0` is the clause's "usual case where the PDF page size equals the media size" — a page
    /// printed at its own size, which is every job this program composed before scale modes
    /// existed. A page shrunk to fit the paper, or placed in an n-up cell, states the factor,
    /// and a fixed print watermark is drawn immune to it: the clause's two post-EXAMPLE bullets
    /// both require the mark "at the specified size" on a page that is no longer at its own.
    ///
    /// **Ignored where `media` is `None`**, because Table 193's *not known* leaves the page's
    /// own media box standing and there is then no B to cancel.
    /// `viewer_host::printing::placed` is where a host composes the pair. ADR 1204.
    pub page_scale: f32,
}

/// What Table 22 bit 12 leaves of a print job — [`crate::Event::Printing`].
///
/// § 7.6.4.2's Table 22 states the bit as a quality distinction inside a print that bit 3 has
/// already permitted:
///
/// > ( Security handlers of revision 3 or greater ) Print the document to a representation from
/// > which a faithful digital copy of the PDF content could be generated, based on an
/// > implementation- dependent algorithm. When this bit is clear (and bit 3 is set), printing
/// > shall be limited to a low- level representation of the appearance, possibly of degraded
/// > quality.
///
/// **The algorithm is the implementation's and this one is written down** rather than left as a
/// silence (ADR 1203): what leaves this program is a raster of the page, so the two things that
/// decide whether a faithful digital copy could be generated from it are the resolution it was
/// drawn at and whether the job produces a document at all. `viewer_host::printing` states both,
/// and a host that has neither a resolution to choose nor a destination to refuse is level with
/// the others by having nothing to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fidelity {
    /// The document withholds nothing, or the reader's level says not to obey it: the job is
    /// drawn at the resolution the print system asked for and may go anywhere.
    #[default]
    Faithful,
    /// Bit 12 is clear and this reader obeys it: "printing shall be limited to a low- level
    /// representation of the appearance, possibly of degraded quality".
    Degraded,
}

/// How large the page is drawn.
///
/// Two of these are *modes* rather than numbers — a page fitted to the viewport restays fitted
/// when the window is resized, which is the behaviour a fixed scale cannot express.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Zoom {
    /// The whole page, as large as fits.
    FitPage,
    /// The page's width, as large as fits, with the rest scrolled.
    FitWidth,
    /// The page's height, as large as fits, with the rest scrolled.
    ///
    /// Here because §12.3.2.2's `/FitV` asks for it — "the contents of the page magnified just
    /// enough to fit the entire height of the page within the window" — and a viewer that has
    /// fit-page and fit-width and not this one would have to answer that destination with a
    /// number rather than with a mode.
    FitHeight,
    /// A fixed magnification: logical pixels per PDF user space unit, where 1.0 is 72 dpi.
    Scale(f32),
    /// One step larger than whatever is showing now.
    In,
    /// One step smaller.
    Out,
}

/// What [`Command::RotateView`] asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotateView {
    /// A quarter turn counter-clockwise from how it stands.
    Left,
    /// A quarter turn clockwise from how it stands.
    Right,
    /// Back to how the file has its pages.
    AsInTheFile,
}

/// How far the view of a document is turned from what its file says, clockwise.
///
/// Quarters, because ISO 32000-2 §7.7.3.3's Table 31 has `/Rotate` "a multiple of 90" and the view's
/// turn is added to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewTurn {
    /// As the file has it.
    #[default]
    None,
    /// A quarter turn clockwise.
    Quarter,
    /// Upside down.
    Half,
    /// A quarter turn counter-clockwise.
    ThreeQuarters,
}

impl ViewTurn {
    /// How far the view stands turned once `asked` has been done.
    #[must_use]
    pub const fn then(self, asked: RotateView) -> Self {
        match (self, asked) {
            (_, RotateView::AsInTheFile)
            | (Self::ThreeQuarters, RotateView::Right)
            | (Self::Quarter, RotateView::Left) => Self::None,
            (Self::None, RotateView::Right) | (Self::Half, RotateView::Left) => Self::Quarter,
            (Self::Quarter, RotateView::Right) | (Self::ThreeQuarters, RotateView::Left) => {
                Self::Half
            }
            (Self::Half, RotateView::Right) | (Self::None, RotateView::Left) => Self::ThreeQuarters,
        }
    }

    /// The turn in degrees, clockwise, as `/Rotate` states one.
    #[must_use]
    pub const fn degrees(self) -> u16 {
        match self {
            Self::None => 0,
            Self::Quarter => 90,
            Self::Half => 180,
            Self::ThreeQuarters => 270,
        }
    }
}

/// Where the reader is looking: the page, the magnification, and the scroll.
///
/// **One fact rather than three**, and that is the whole reason it is a type. The scroll is
/// measured from the top of the current page's row, so a scroll paired with a different page is
/// not a smaller truth but a wrong one; and the magnification is what the scroll's device pixels
/// are pixels *of*. [`crate::Query::View`] answers with one and [`Command::View`] takes one back,
/// which is the only pair of directions this value is meant to travel in.
///
/// The fields are public because a host displays them — a window's title, a trace line, a
/// remembered position in a configuration file — and not so that a host can build one from
/// numbers of its own. A view composed rather than answered is a guess about where the clamp
/// would have left the reader.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewing {
    /// Which page, zero-based — the page every question about "the page being shown" is answered
    /// for, and the page the scroll below is measured from.
    pub page: usize,
    /// How the pages are arranged, which decides what a scroll is measured over: always stated in
    /// an answer, because the document's own scripts change it as well as a person (ADR 1736).
    /// `None` in a command leaves the arrangement as it is.
    pub layout: Option<pdf_model::viewer_preferences::PageLayout>,
    /// How far the view is turned ([`Command::RotateView`]): always stated in an answer. `None` in a
    /// command leaves it as it is.
    pub turned: Option<ViewTurn>,
    /// How large the page is drawn, as [`Command::Zoom`] would state it.
    ///
    /// A *mode* where the reader chose one, because [`Zoom::FitWidth`] and its two neighbours
    /// survive a resize and the magnification they resolve to does not: restoring the number
    /// would restore this window's picture and lose the next window's. [`Zoom::In`] and
    /// [`Zoom::Out`] are steps rather than places, so this crate never answers with one — and
    /// [`Command::View`] carrying one nonetheless steps from wherever it lands, which is what
    /// those two mean everywhere else rather than a second meaning here.
    pub zoom: Zoom,
    /// How far the page is scrolled under the viewport, in device pixels.
    ///
    /// Positive means the content has moved up and left — the same sense [`Command::Scroll`]'s
    /// delta has, and the same units. **Already clamped**: this is where the viewer put the
    /// reader, not where a host asked for them to be.
    pub scroll: (f32, f32),
}

/// Which way along the window's history of views [`Command::History`] steps (ADR 2805).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Retrace {
    /// To the view the latest jump left.
    Back,
    /// To the view the latest step back left.
    Forward,
}

/// ISO 32000-2 §8.10.4's target documents as a host holds them: bytes, each under a name.
///
/// The *bytes* rather than parsed documents, because the party that reads a file off a disk is
/// outside the confinement and the party that parses one is inside it — the same division
/// [`Command::Trust`] makes for a certificate, and for the sharper of its two reasons: parsing a
/// PDF is the largest untrusted-input surface this program has, and it belongs where every other
/// document is parsed.
///
/// `source` is the sentence saying where they came from — a directory a person named, say. It is
/// carried rather than derived because neither this crate nor `pdf-model` has a filesystem to
/// describe, and a reader shown a page from another file is owed *which file, on whose say-so*.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReferenceFiles {
    /// Each file's bytes, under the name the host knows it by.
    pub files: Vec<(String, Vec<u8>)>,
    /// Where the host says they came from.
    pub source: String,
}

impl ReferenceFiles {
    /// Whether a host supplied anything at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// How many files were supplied.
    #[must_use]
    pub fn len(&self) -> usize {
        self.files.len()
    }
}

/// Whom this reader believes, and how much of what it could not check it will act on.
///
/// Separate values rather than one because they are separate decisions and a host may reasonably make them
/// differently: *which* authorities end a certification path, and what to do where §12.8.4's
/// material in the document answers nothing about revocation. Both are `CLAUDE.md` principle 3's
/// shape — a policy asked once, in a place a host can supply — and both default to the answer this
/// program gave before either existed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrustPolicy {
    /// RFC 5280 section 6.1.1's inputs (d) and (b): the anchors, where they came from, and the
    /// instant to validate at. Empty by default.
    pub anchors: pdf_signature::trust::Supply,
    /// What to do where revocation is undetermined. [`pdf_signature::verdict::Acceptance::
    /// RevocationMustBeGood`] by default, which is the conservative answer.
    pub acceptance: pdf_signature::verdict::Acceptance,
    /// ETSI TS 119 612 trusted lists the host holds, beside [`Self::anchors`]: a path that ends at
    /// a service one of them lists is reported as such, and a path that ends at one of
    /// [`Self::anchors`] only is reported as *locally valid* (`doc/questions/A800` item 3, ADR
    /// 2834). Empty by default, and a host's to fill — never a document's.
    pub lists: pdf_signature::trusted_list::Lists,
    /// What to do with a signature whose own cryptographic suite ETSI TS 119 312 does not admit at
    /// its best signature time. [`pdf_signature::verdict::SuiteConstraint::PhasedOutWithheld`] by
    /// default, the owner's answer (`doc/questions/A1172`, ADR 4011); the assessment is reported
    /// beside every anchored signature whichever this is.
    pub suites: pdf_signature::verdict::SuiteConstraint,
}

/// How [`Command::SaveFreshCopy`]'s whole copy is encrypted: the two choices the owner's
/// `doc/questions/A1635` puts side by side in one question (ADR 4331).
///
/// [`Self::Carried`] is the one-press default, which keeps the passwords the document opened with
/// and the cipher it was encrypted under; a host names that cipher from
/// [`crate::Event::FreshCopyOffered`]'s `carried`, and says it is weak where ISO 32000-2 says it
/// is "deprecated in PDF 2.0". [`Self::Revision6`] is §7.6.4's undeprecated handler, `/V` 5 and
/// `/R` 6 with AES-256, under two passwords the person types for the copy (ADR 1161).
#[derive(Debug)]
pub enum CopyProtection {
    /// The document's own handler, keyed anew for the copy's file identifier (ADR 4219): both
    /// of the document's passwords open the copy. A document that is not encrypted gives a copy
    /// that is not.
    Carried,
    /// §7.6.4.4.7 to §7.6.4.4.9's Algorithms 8, 9 and 10 over these two passwords.
    Revision6 {
        /// §7.6.4.1's user password for the copy; empty opens it without a prompt.
        user_password: Secret,
        /// §7.6.4.1's owner password for the copy.
        owner_password: Secret,
    },
}

#[cfg(test)]
mod tests {
    use super::{Command, DocumentId};

    /// And through the command it is carried in, which is where the leak actually was.
    #[test]
    fn a_command_carrying_one_does_not_print_it_either() {
        let mut secret = pdf_syntax::Secret::new();
        secret.push_str("hunter2");
        let command = Command::Open {
            id: DocumentId(1),
            bytes: b"%PDF-1.7".to_vec().into(),
            password: Some(secret),
            fragment: None,
        };
        let printed = format!("{command:?}");
        assert!(
            !printed.contains("hunter2"),
            "the password reached a trace: {printed}"
        );
    }
}
