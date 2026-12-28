//! Clause 13's media in the confined window: the worker's viewer raises `Event::Media`, and this
//! side decides it at the reader's media-files level, plays §13.3's sound through the same player
//! the in-process window has, or hands the clip to this machine's player (ADR 5334).
//!
//! **The decision and the player are the in-process window's.** `viewer_host::handing_here` and
//! `viewer_host::handing_without_helper` decide, `viewer_host::sound::Sounds` plays — its media
//! worker, `pdf-media-worker`, decodes the samples in a confinement of its own and its helper is
//! the only program that links an audio library (ADRs 3301, 3317, 3329) — and
//! `viewer_host::policy::hand_over_media_to` hands a clip over through the desktop portal. What
//! this process is given is the clip the worker's viewer read out of the document and the samples
//! the media worker decoded, never the document's bytes.
//!
//! **A clip's pictures and §13.4's posters are the in-process window's too** (ADR 5357). The
//! opening tells the worker's viewer this window shows video and opens media windows, as the
//! in-process GTK window's launch does, so a clip is judged for the same player.
//! `viewer_host::video::Pictures` decodes the pictures and the posters in `pdf-media-worker`'s
//! confinement, and `crate::host::pictures`' functions hold them up over Table 294's `/W` 3
//! rectangle, with the controller bar, or in a floating or full-screen window. The one thing the
//! two windows do differently is where the rectangle comes from. The in-process window asks its
//! viewer `Query::Screen` at each placement. This window cannot ask on GTK's thread, so each batch
//! names the annotations a picture or poster is held up over, the courier asks `Query::Screen` of
//! each in the same exchange as the frame, and [`super::heard::Heard`] answers from that. A clip
//! that starts is placed by an exchange asked for at once, with no command in it.

use std::cell::RefCell;
use std::rc::Rc;

use viewer_core::{MediaOperation, SoundData};

use crate::host::pictures::ShowsPictures as _;

use super::{ConfinedWindow, DOCUMENT, Event};

/// A window's sounds: played here where the helper is beside this program, and handed on with the
/// reason where it is not (ADR 3417), heard by a window that shows a clip's pictures itself and
/// opens windows of its own for them, as the in-process GTK window is (ADRs 3545, 3587, 5357).
pub(super) fn sounds() -> viewer_host::sound::Sounds {
    viewer_host::sound::Sounds::new().heard_by(
        viewer_host::sound::Hearing::of_a_window_opening_windows(
            crate::host::media_window::SCREENS,
        ),
    )
}

impl ConfinedWindow {
    /// What the worker's viewer said that the event's own arms do not take: clause 13's clip,
    /// decided and played or handed over on this side, and otherwise a request this window does not
    /// yet serve, said once by the name `doc/todo/15` gives it.
    pub(super) fn media_or_unserved(&mut self, event: Event) {
        match event {
            Event::Media {
                content_type,
                media,
                sound,
                ..
            } => self.media(content_type.as_deref(), media, sound),
            Event::OperateMedia {
                annotation,
                operation,
                ..
            } => self.operate_media(annotation, operation),
            Event::Poster {
                document,
                annotation,
                movie,
                fit,
                quarter_turns,
            } => self.poster(viewer_host::video::poster::Asked {
                document,
                annotation,
                movie,
                fit,
                quarter_turns,
            }),
            other => {
                let what = super::unserved(&other);
                if self.unserved.insert(what) {
                    viewer_host::say!(
                        "note: the document asked for {what}, which the confined GTK window does \
                         not yet serve (doc/todo/15); open it without --confined for it"
                    );
                }
            }
        }
    }

    /// `Event::Media`: the clip decided at the reader's level by the in-process window's functions,
    /// and played here, handed over, asked about or refused.
    fn media(
        &mut self,
        content_type: Option<&str>,
        media: viewer_core::Media,
        sound: Option<Box<SoundData>>,
    ) {
        let label = self.file.name().to_owned();
        let hearing = self.sounds.hearing();
        let missing = hearing
            .missing()
            .map(str::to_owned)
            .filter(|_| viewer_host::is_a_sound(content_type, sound.is_some()));
        let plays_here = hearing.plays_here();
        let directory = self.file.path().parent().map(std::path::Path::to_owned);
        let level = self.confining.media_files;
        let decided = if let Some(missing) = &missing {
            // No helper to play it through: handed on as a window that plays nothing hands it, and
            // said (ADR 3417).
            viewer_host::handing_without_helper(
                &label,
                directory.as_deref(),
                content_type,
                media,
                missing,
                level,
                viewer_host::policy::DESKTOP_PORTAL,
            )
        } else {
            let sound = sound.filter(|_| plays_here).map(|sound| *sound);
            viewer_host::handing_here(
                &label,
                directory.as_deref(),
                content_type,
                media,
                sound,
                level,
                viewer_host::policy::DESKTOP_PORTAL,
            )
        };
        if missing.is_some() && matches!(decided, viewer_host::Handing::Hand { .. }) {
            self.sounds.handed_on();
            self.retitle();
        }
        match decided {
            viewer_host::Handing::Hand {
                handed: viewer_host::Handed::Here { name, sound },
                note,
            } => self.play_here(&name, sound, note.as_ref()),
            viewer_host::Handing::Hand { handed, note } => {
                self.hand_media_over(&handed, note.as_ref());
            }
            viewer_host::Handing::Ask { handed, question } => {
                self.ask_about_media(handed, &question);
            }
            viewer_host::Handing::Refuse(said) => self.say(&said),
        }
    }

    /// The level's question, in the in-process window's dialogue; the answer plays the sound or
    /// hands the clip over, or says the clip declined (`viewer_host::policy::media_declined`).
    fn ask_about_media(&mut self, handed: viewer_host::Handed, question: &viewer_host::Question) {
        let me = self.me.clone();
        let asker = self.asker();
        // The dialogue's answer is called once; the clip is taken out of its cell then.
        let handed = RefCell::new(Some(handed));
        self.put_the_question(
            viewer_host::Subject::Media.title(),
            question,
            Rc::new(move |proceed| {
                let (Some(this), Some(handed)) = (me.upgrade(), handed.borrow_mut().take()) else {
                    return;
                };
                let mut this = this.borrow_mut();
                if !proceed {
                    let said = viewer_host::policy::media_declined(this.file.name(), &handed);
                    this.say(&said);
                    return;
                }
                if !this.still_asks(asker) {
                    return;
                }
                match handed {
                    viewer_host::Handed::Here { name, sound } => {
                        this.play_here(&name, sound, None);
                    }
                    handed => this.hand_media_over(&handed, None),
                }
            }),
        );
    }

    /// §13.3's sound the level or the reader let through, played by this window's player, which the
    /// first sound makes with the courier's wake (ADR 3329). A sound in another tab stops, since
    /// one window plays one sound in place of whatever sounds, as the in-process window's single
    /// player does.
    ///
    /// A clip with pictures shows them here and sounds its sound through the same player, its
    /// sound and its pictures starting together (ADRs 3538, 3555), as in the in-process window.
    fn play_here(&mut self, name: &str, sound: SoundData, note: Option<&viewer_host::Said>) {
        self.strip.hush_all_but(&self.column);
        let named = pdf_model::quoting::quoted(name);
        let label = format!("{}: the sound {named}", self.file.name());
        let shown = viewer_host::video::Shown::of(
            DOCUMENT,
            format!("{}: the clip {named}", self.file.name()),
            &sound,
        );
        self.sounds.play(
            viewer_host::sound::Played {
                document: DOCUMENT,
                label: label.clone(),
                sound,
            },
            || Box::new(super::wake),
        );
        if let Some(shown) = shown {
            let wake = crate::host::pictures::wake(self.me.clone());
            let listening = self.sounds.listening();
            self.clips.play(shown, listening, || wake);
            self.show_the_pictures();
            self.place_after_an_exchange();
        }
        if let Some(note) = note {
            self.tell(&note.clone().after(&format!("{label} ")));
        }
        self.retitle();
    }

    /// `Event::Poster`: §13.4's poster retrieved from the movie file, decoded by the media worker
    /// in its confinement as the in-process window's is (ADR 3609), and held up once an exchange
    /// has said where its movie annotation is (ADR 5357).
    fn poster(&mut self, asked: viewer_host::video::poster::Asked) {
        let wake = crate::host::pictures::wake(self.me.clone());
        self.clips.poster(asked, || wake);
        self.show_the_pictures();
        self.place_after_an_exchange();
    }

    /// Asks for an exchange with no command in it, so that the courier asks where the annotations
    /// a picture or a poster is now held up over are (ADR 5357).
    fn place_after_an_exchange(&mut self) {
        self.reask = true;
        self.send_held();
    }

    /// The annotations a picture or a poster of this document is held up over, which each batch
    /// asks `Query::Screen` of (ADR 5357).
    pub(super) fn screens_held_up(&self) -> Vec<pdf_syntax::ObjectId> {
        let mut screens: Vec<_> = self
            .clips
            .screen()
            .map(|(_, screen)| screen)
            .into_iter()
            .chain(self.clips.posters().map(|poster| poster.annotation))
            .collect();
        screens.sort_unstable();
        screens.dedup();
        screens
    }

    /// The pictures put over the frame just placed, where there are any or a widget is still up.
    pub(super) fn place_the_pictures(&mut self) {
        if self.clips.screen().is_some()
            || self.clips.posters().next().is_some()
            || self.shown.holds_anything()
        {
            self.hold_up_the_picture();
        }
    }

    /// Escape's meaning while a clip is in hand: its pictures stop with its sound, and a silent
    /// clip's take the key alone (ADR 3545); answers whether either was.
    pub(super) fn stop_the_clip(&mut self) -> bool {
        let pictures = self.stop_the_pictures();
        let sound = self.stop_the_sound();
        if pictures && !sound {
            self.retitle();
        }
        pictures || sound
    }

    /// Space's meaning while a clip is held at its start or paused: it shows again, with its
    /// sound; answers whether it was.
    pub(super) fn resume_the_clip(&mut self) -> bool {
        let pictures = self.resume_the_pictures();
        let sound = self.sounds.resume();
        if pictures || sound {
            self.retitle();
        }
        pictures || sound
    }

    /// What the window says of a key or a click it refuses while a synchronous movie or sound
    /// holds the reader (Table 307's `/Synchronous`, Table 212's), the in-process window's
    /// sentences.
    pub(super) fn clip_holding(&self) -> Option<&'static str> {
        if self.clips.holds_the_reader() {
            Some(viewer_host::video::HELD)
        } else if self.sounds.holds_the_reader() {
            Some(viewer_host::sound::HELD)
        } else {
            None
        }
    }

    /// Hands a clip the level or the reader let through to this machine's player through the
    /// desktop portal, and says what became of it; a call that fails after it was made is said at
    /// the next look ([`Self::take_the_sounds`], ADR 3219).
    fn hand_media_over(&mut self, handed: &viewer_host::Handed, note: Option<&viewer_host::Said>) {
        let portal = self.portal_calls.portal();
        let said = viewer_host::policy::hand_over_media_to(self.file.name(), handed, note, &portal);
        self.tell(&said);
        self.keep_polling();
    }

    /// `Event::OperateMedia`: §12.6.4.14's stop, pause or resume of the rendition associated with
    /// `annotation`, by the player where it has that sound in hand, and the clause's "there is no
    /// effect" said otherwise (ADR 3433).
    fn operate_media(&mut self, annotation: pdf_syntax::ObjectId, operation: MediaOperation) {
        // The clip's pictures answer the operation beside its sound, and the clause's "there is
        // no effect" is said only where neither acted (ADR 3433).
        let pictures = self.clips.operate(DOCUMENT, annotation, operation);
        if pictures {
            self.show_the_pictures();
        }
        if let Some(said) = self
            .sounds
            .operate(DOCUMENT, annotation, operation)
            .filter(|_| !pictures)
        {
            let said = format!("{}: {said}", self.file.name());
            self.say(&said);
        }
    }

    /// What the player and the portal said since the last look: each sentence said, Table 294's
    /// `/W` 3 repaint sent to the worker's viewer, and the title brought up to date.
    pub(super) fn take_the_sounds(&mut self) {
        for failed in self.portal_calls.collect() {
            self.say(&failed);
        }
        let heard = self.sounds.heard();
        if heard.is_empty() {
            return;
        }
        for said in &heard {
            self.say(said.sentence());
        }
        for command in self.sounds.repainted() {
            self.dispatch(command);
        }
        self.retitle();
    }

    /// Escape's first meaning while a sound sounds: the sound stops, and the worker is kept.
    fn stop_the_sound(&mut self) -> bool {
        let stopped = self.sounds.stop();
        if stopped {
            self.retitle();
        }
        stopped
    }
}

impl crate::host::pictures::ShowsPictures for ConfinedWindow {
    fn pictures(&self) -> &viewer_host::video::Pictures {
        &self.clips
    }

    fn pictures_mut(&mut self) -> &mut viewer_host::video::Pictures {
        &mut self.clips
    }

    fn held(&self) -> &crate::host::pictures::HeldUp {
        &self.shown
    }

    fn held_mut(&mut self) -> &mut crate::host::pictures::HeldUp {
        &mut self.shown
    }

    /// The one document of this tab: a tab behind the front has its layer off the screen.
    fn in_front(&self) -> viewer_core::DocumentId {
        DOCUMENT
    }

    /// The rectangle the last exchange answered, where its batch asked about the annotation.
    fn screen_of(&self, annotation: pdf_syntax::ObjectId) -> Option<[f32; 8]> {
        use viewer_host::answering::Answering as _;
        match self.heard.query(viewer_core::Query::Screen(annotation)) {
            viewer_core::Answer::Screen(quad) => Some(quad),
            _ => None,
        }
    }

    fn page_layer(&self) -> gtk4::Fixed {
        self.fixed.clone()
    }

    fn device_scale(&self) -> f64 {
        f64::from(self.viewport.map_or(1.0, |(_, _, scale)| scale))
    }

    fn toplevel(&self) -> gtk4::Window {
        use gtk4::prelude::Cast as _;
        self.window.clone().upcast()
    }

    fn say_about_pictures(&mut self, what: &str) {
        self.say(what);
    }

    fn tell_the_viewer(&mut self, command: viewer_core::Command) {
        self.dispatch(command);
    }

    fn this(&self) -> std::rc::Weak<RefCell<Self>> {
        self.me.clone()
    }

    /// A poster is decoded on the media worker's thread, after the exchange its event came in, and
    /// a clip may start in the same way: where the annotations held up are not the ones the last
    /// batch asked about, an exchange asks again, so a picture never waits for the reader's next
    /// command to be placed.
    fn looked(&mut self) {
        if self.screens_held_up() != self.screens_asked {
            self.place_after_an_exchange();
        }
    }
}
