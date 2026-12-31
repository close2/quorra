//! The strip beside the page, who signed and what only looks signed, in the window that draws its own
//! controls (ADRs 11102, 11106 and 11427).
//!
//! What stands in it and what a press comes to are [`viewer_host::signature_strip`]'s, its look
//! [`viewer_ui::chrome::SignatureStrip`]'s. What is here is this window's half: the room it takes from
//! the page, which plate the keyboard is on, and which presses and keys are its own.

use viewer_core::{Command, DocumentId, PageTarget};
use viewer_host::signature_strip::{self, Look, NOTHING_TO_SHOW, Of, Room, Strip};
use viewer_host::signed_changes::{self, SignedChanges, Wake};
use viewer_host::{Hold, WindowAct, tell};
use viewer_ui::chrome::SignatureStrip;
use winit::keyboard::{Key, NamedKey};

use crate::app::App;

/// The strip, and what this window keeps of it.
#[derive(Debug, Default)]
pub(crate) struct Signatures {
    /// What stands in it.
    pub(crate) strip: Strip,
    /// What was changed after the signatures of each open document (ADR 11463).
    pub(crate) changes: SignedChanges,
    /// What a screen reader is told of the strip: the last thing that came.
    pub(crate) news: Option<String>,
    /// The plate the keyboard is on.
    chosen: Option<usize>,
    /// The plate the pointer is on.
    pointed: Option<usize>,
}

impl Signatures {
    /// Whether the keyboard is in the strip.
    pub(crate) const fn has_the_keyboard(&self) -> bool {
        self.chosen.is_some()
    }
}

impl App {
    /// How much of a window `width` device pixels wide is the page's, between the panel and the strip.
    pub(crate) fn page_width(&self, width: u32) -> u32 {
        width
            .saturating_sub(self.inset())
            .saturating_sub(self.signatures.strip.width())
            .max(1)
    }

    /// The strip brought up to the viewer as it stands. Whether its width is another one now.
    pub(crate) fn follow_the_signatures(&mut self) -> bool {
        self.window()
            .is_some_and(|window| self.follow_the_signatures_in(window))
    }

    /// [`Self::follow_the_signatures`] in a window of this extent and scale.
    pub(crate) fn follow_the_signatures_in(&mut self, window: (u32, u32, f32)) -> bool {
        let (width, height, scale) = window;
        if self.waits_for_its_document() {
            return false;
        }
        let was = self.signatures.strip.width();
        let room = Room {
            viewport: (
                self.page_width(width),
                height.saturating_sub(self.room.row()).max(1),
            ),
            scale,
            presents: self.presenting.full_screen(),
        };
        let document = self.documents.focused();
        let Signatures { strip, changes, .. } = &mut self.signatures;
        changes.in_view(document, self.viewer.pages_in_sight());
        let compared = changes.of(&self.viewer, document);
        let is_another = strip.follow(&mut self.viewer, room, compared);
        if let Some(news) = strip.take_news() {
            self.trace
                .say(crate::trace::Topic::Events, format_args!("told: {news}"));
            self.signatures.news = Some(news);
            self.spoken = None;
        }
        if is_another {
            let plates = self
                .signatures
                .strip
                .shown()
                .map_or(0, |shown| shown.plates.len());
            self.signatures.chosen = match (self.signatures.chosen, plates.checked_sub(1)) {
                (Some(chosen), Some(last)) => Some(chosen.min(last)),
                _ => None,
            };
            self.signatures.pointed = None;
            self.redraw();
        }
        signature_strip::card_follows(&self.signatures.strip, &mut self.noting);
        self.signatures.strip.width() != was
    }

    /// What the comparison wakes this window with: its loop's own waker, as every other answer's.
    fn comparison_waker(&self) -> Option<Wake> {
        self.waker.clone().map(|waker| -> Wake {
            // The loop's sender is for one thread at a time.
            let waker = std::sync::Mutex::new(waker);
            std::sync::Arc::new(move || {
                if let Ok(waker) = waker.lock() {
                    // A loop that has ended has nobody to wake.
                    let _ = waker.send_event(());
                }
            })
        })
    }

    /// Has `document` compared with what was signed: its signatures were just checked, which is after its
    /// first page was seen.
    pub(crate) fn ask_what_was_changed(&mut self, document: DocumentId) {
        let (password, wake) = (self.kept.lend(document), self.comparison_waker());
        self.signatures
            .changes
            .ask(&self.viewer, document, password, wake);
    }

    /// Has the file `document` was just saved as compared with what was signed; it is put together only
    /// where somebody signed.
    pub(crate) fn ask_of_the_saved(
        &mut self,
        document: DocumentId,
        saved: impl FnOnce() -> Result<pdf_syntax::FileBytes, String>,
    ) {
        if !self.viewer.was_signed(document) {
            return;
        }
        let Ok(saved) = saved() else {
            return;
        };
        let (password, wake) = (self.kept.lend(document), self.comparison_waker());
        self.signatures
            .changes
            .ask_of_the_saved(&self.viewer, document, saved, password, wake);
    }

    /// Takes in what the comparisons found: said above the page, and drawn beside it.
    pub(crate) fn look_for_what_was_changed(&mut self) {
        for document in self.signatures.changes.collect() {
            signed_changes::say(
                &self.signatures.changes,
                &self.viewer,
                &mut self.messages,
                document,
                &self.documents.label_of(document),
            );
            if let Some(why) = self.signatures.changes.why_ended(document) {
                self.trace.say(
                    crate::trace::Topic::Events,
                    format_args!("the comparison with what was signed ended: {why}"),
                );
            }
            self.redraw();
        }
    }

    /// Before a frame: the strip follows the page, and the page makes room for it or has it back.
    pub(crate) fn mind_the_signatures(&mut self) {
        if !self.viewer.looks_as_signed() {
            self.messages.looked_enough();
        }
        if self.follow_the_signatures() {
            self.resize_page();
        }
    }

    /// The strip as this window has it.
    fn signature_strip(&self) -> Option<SignatureStrip<'_>> {
        let (width, _, _) = self.window()?;
        let corner = self.corner();
        #[expect(
            clippy::cast_precision_loss,
            reason = "a page's width in pixels, which is thousands"
        )]
        let across = self.page_width(width) as f32;
        Some(SignatureStrip {
            shown: self.signatures.strip.shown()?,
            corner: (corner.0 + across, corner.1),
            chosen: self.signatures.chosen.or(self.signatures.pointed),
        })
    }

    /// The strip, drawn.
    pub(crate) fn signatures_list(&self) -> Option<pdf_render::DisplayList> {
        Some(
            self.signature_strip()?
                .draw(self.chrome.as_ref()?, self.over()?),
        )
    }

    /// The frames, leaders and shade over the page, drawn.
    pub(crate) fn over_the_page_list(&self) -> Option<pdf_render::DisplayList> {
        let (width, height, _) = self.window()?;
        let over = self.signatures.strip.over(self.noting.told());
        let corner = self.corner();
        #[expect(
            clippy::cast_precision_loss,
            reason = "a page's extent in pixels, which is thousands"
        )]
        let page = (
            corner.0,
            corner.1,
            self.page_width(width) as f32,
            height as f32 - corner.1,
        );
        viewer_ui::chrome::over_the_page(&over, page, self.over()?)
    }

    /// The strip as a screen reader is told it, while the keyboard is in it.
    pub(crate) fn signatures_aloud(&self) -> Option<viewer_accessibility::Asked> {
        self.signatures.chosen?;
        self.signature_strip().map(|strip| strip.aloud())
    }

    /// The first button was pressed at `at`, in device pixels of the window. Whether that was on the strip.
    pub(crate) fn pressed_the_signatures(&mut self, at: (f32, f32)) -> bool {
        let Some((_, _, scale)) = self.window() else {
            return false;
        };
        let Some(strip) = self.signature_strip().filter(|strip| strip.is_under(at)) else {
            return false;
        };
        let plate = strip.plate_at(at, scale);
        self.signatures.chosen = None;
        self.panel.leave_the_keyboard();
        if let Some(nth) = plate {
            self.press_a_plate(nth);
        }
        self.redraw();
        true
    }

    /// The pointer moved. Whether the strip is beneath it.
    pub(crate) fn pointed_at_the_signatures(&mut self, at: (f32, f32)) -> bool {
        let Some((_, _, scale)) = self.window() else {
            return false;
        };
        let (on, plate) = self
            .signature_strip()
            .filter(|strip| strip.is_under(at))
            .map_or((false, None), |strip| (true, strip.plate_at(at, scale)));
        if plate != self.signatures.pointed {
            self.signatures.pointed = plate;
            self.redraw();
        }
        if on {
            self.arrow_for_the_pointer();
        }
        on
    }

    /// A key while the keyboard is in the strip. Whether it was the strip's: one that is not is the
    /// page's, and the keyboard goes there with it.
    pub(crate) fn signatures_key(&mut self, key: &Key<&str>) -> bool {
        let Some(chosen) = self.signatures.chosen else {
            return false;
        };
        let last = self
            .signatures
            .strip
            .shown()
            .map_or(0, |shown| shown.plates.len().saturating_sub(1));
        let before = chosen.checked_sub(1).unwrap_or(last);
        let after = if chosen >= last {
            0
        } else {
            chosen.saturating_add(1)
        };
        self.redraw();
        self.signatures.chosen = match key {
            Key::Named(NamedKey::Tab) if self.shift => Some(before),
            Key::Named(NamedKey::Tab | NamedKey::ArrowDown) => Some(after),
            Key::Named(NamedKey::ArrowUp) => Some(before),
            Key::Named(NamedKey::Home) => Some(0),
            Key::Named(NamedKey::End) => Some(last),
            Key::Named(NamedKey::Escape | NamedKey::F6) => None,
            Key::Named(NamedKey::Enter | NamedKey::Space) => {
                self.press_a_plate(chosen);
                return true;
            }
            Key::Named(NamedKey::Shift) => return false,
            _ => {
                self.signatures.chosen = None;
                return false;
            }
        };
        true
    }

    /// F6 comes to the strip, after the tools and the line above the page. Whether there is one.
    pub(crate) fn enter_the_signatures(&mut self) -> bool {
        if self.signatures.strip.shown().is_none() {
            return false;
        }
        self.signatures.chosen = Some(0);
        self.redraw();
        true
    }

    /// The plate `nth` from the top was pressed: its card is put up, and its place brought into sight.
    fn press_a_plate(&mut self, nth: usize) {
        let of = self
            .signatures
            .strip
            .shown()
            .and_then(|shown| shown.plates.get(nth))
            .map(|plate| plate.of);
        if let Some(of) = of {
            self.press_what_is_of(of);
        }
    }

    /// What `of` names is brought into sight and its card put up, or the rest of the foot's plates shown.
    fn press_what_is_of(&mut self, of: Of) {
        if of == Of::More {
            self.signatures.strip.pass_on();
            self.mind_the_signatures();
            return;
        }
        let elsewhere = self
            .signatures
            .strip
            .place(of)
            .filter(|(_, quad)| quad.is_none())
            .and_then(|(page, _)| page);
        if let Some(page) = elsewhere {
            self.dispatch(Command::GoTo(PageTarget::Index(page)));
            self.mind_the_signatures();
        }
        if let Some(dy) = self.signatures.strip.way_to(of) {
            self.dispatch(Command::Scroll { dx: 0.0, dy });
            self.mind_the_signatures();
        }
        if let Some(card) = self.signatures.strip.card(of, self.viewer.signed(), None) {
            self.noting.tell(card);
            self.trace_the_card();
            self.mind_the_note();
        }
        self.redraw();
    }

    /// The card that was just put up, in the window's trace.
    pub(crate) fn trace_the_card(&self) {
        if let Some(card) = self.noting.card_traced() {
            self.trace
                .say(crate::trace::Topic::Events, format_args!("{card}"));
        }
    }

    /// The document in front shown as it was signed, or as it is again.
    pub(crate) fn look(&mut self, hold: Hold) {
        let open = self.noting.told();
        match self.signatures.strip.asks_to_look(&self.viewer, open, hold) {
            Look::Not => return,
            Look::AsItIs => {
                self.dispatch(Command::AsSigned(None));
                tell!("note: {}", signature_strip::AS_IT_IS);
            }
            Look::AsSigned(signature) => {
                self.dispatch(Command::AsSigned(Some(signature)));
                if self.viewer.looks_as_signed() {
                    let document = self.documents.focused();
                    let facts = self.viewer.facts(document);
                    let seen = signature_strip::what_is_seen(facts.as_ref(), signature, hold);
                    tell!("note: {seen}");
                    self.messages.looks(document, &seen);
                }
            }
            Look::Nowhere => self.say_why_no_change(),
        }
        self.mind_the_signatures();
        self.redraw();
    }

    /// Why there is no changed place to see.
    fn say_why_no_change(&mut self) {
        let document = self.documents.focused();
        let compared = self.signatures.changes.of(&self.viewer, document);
        let said = signature_strip::card::no_change(self.viewer.facts(document).as_ref(), compared);
        self.raise(viewer_host::message_line::about::why_not(said));
    }

    /// One of the commands about the signatures.
    pub(crate) fn about_the_signatures(&mut self, act: WindowAct) {
        if act == WindowAct::SignatureLayer {
            let said = signature_strip::turned(&mut self.signatures.strip);
            self.mind_the_signatures();
            let nothing = self.signatures.strip.is_on() && self.signatures.strip.shown().is_none();
            tell!("note: {}", if nothing { NOTHING_TO_SHOW } else { said });
        } else if let WindowAct::AsSigned(hold) = act {
            self.look(hold);
        } else if let WindowAct::ChangedPlace { backward } = act {
            self.mind_the_signatures();
            let open = self.noting.told();
            let next = self
                .signatures
                .strip
                .next_change(&self.viewer, open, backward);
            if let Some(of) = next {
                self.press_what_is_of(of);
            } else {
                self.say_why_no_change();
            }
        } else if !self.waits_for_its_document()
            && let Some(facts) = self.viewer.facts(self.documents.focused())
        {
            let document = self.documents.focused();
            let compared = self.signatures.changes.of(&self.viewer, document);
            let card = signature_strip::asked(&self.signatures.strip, &facts, compared);
            self.noting.tell(card);
            self.trace_the_card();
            self.mind_the_note();
        }
        self.redraw();
    }
}
