//! §12.5.6.6's free text and §7.11.4's files, reached from this window (review 2392-Q08), and a
//! file dropped on it (2392-Q12).
//!
//! What a press means while one is being put on the page is `viewer_host::Annotating`'s, and what
//! a chosen file becomes is `viewer_host::attaching`'s, so this window and `viewer-gtk` author
//! alike. What is Qt's is each dialogue, and a dialogue is a Qt object that Rust never calls
//! ([`crate::bridge`]): so each is a [`QtUpdate`](crate::bridge::ffi::QtUpdate) flag, and its answer
//! comes back through one of the calls below — the shape `choose_document` and `open_chosen` have
//! had since ADR 1275.
//!
//! **The free text editor is a dialogue rather than a caret on the page** (ADR 4148). `quorra`
//! draws its own page and lays the annotation's text out under a caret as it is typed; this window
//! shows the page as a picture the core drew, and the core draws the annotation from what it says.
//! So the text is typed into Qt's own multi-line editor and the page redraws when it is accepted.

use viewer_host::answering::NOT_ANSWERED_YET;
use viewer_host::attaching::{self, Files};
use viewer_host::native_window::{NativeWindow, saves};
use viewer_host::{OpenedOver, Pointed, Topic, annotating};

use super::Host;

/// [`QtUpdate::files`](crate::bridge::ffi::QtUpdate)'s numbers, one per [`Files`].
pub(crate) const fn files_code(files: Files) -> u8 {
    match files {
        Files::AttachToDocument => 1,
        Files::AttachToPage => 2,
        Files::Detach => 3,
    }
}

impl Host {
    /// A file command chosen from the menus or on its chord: its dialogue, or the sentence that there is
    /// nothing for one to offer.
    pub(super) fn ask_for_files(&mut self, files: Files) {
        if files == Files::Detach
            && self.keep_for_its_document(viewer_host::WindowAct::Files(files))
        {
            return;
        }
        let names = OpenedOver::now(self, |host| match files {
            Files::Detach => attaching::detachable(&host.state.viewer),
            Files::AttachToDocument | Files::AttachToPage => Ok(Vec::new()),
        });
        let Some(names) = names.known() else {
            self.say(NOT_ANSWERED_YET);
            return;
        };
        if files == Files::Detach && names.what().is_empty() {
            self.say(attaching::NOTHING_TO_DETACH);
            return;
        }
        self.files_of = Some(names);
        self.update.files = files_code(files);
    }

    /// *Save a Copy…*, or where `clean` says what goes *Save a Clean Copy…*: where to, for the document in front now and for no other that took the front
    /// while the dialogue was up (ADR 9993).
    pub(super) fn ask_for_a_copy(&mut self, clean: Option<viewer_host::clean::Without>) {
        self.copy_of = Some(OpenedOver::now(self, |_| clean));
        self.update.copy = true;
    }

    /// Whether that dialogue is for a clean copy.
    fn copy_is_clean(&self) -> bool {
        self.copy_of
            .as_ref()
            .is_some_and(|copy_of| copy_of.what().is_some())
    }

    /// What that dialogue is called.
    pub(crate) fn copy_title(&self) -> String {
        if self.copy_is_clean() {
            viewer_host::clean::PLACE_TITLE.to_owned()
        } else {
            saves::COPY_TITLE.to_owned()
        }
    }

    /// The file it starts on.
    pub(crate) fn copy_start(&self) -> String {
        let path = &self.state.showing.path;
        let (directory, name) = if self.copy_is_clean() {
            viewer_host::clean::begins(path)
        } else {
            saves::copy_begins(path)
        };
        directory
            .map_or_else(|| name.clone().into(), |directory| directory.join(&name))
            .to_string_lossy()
            .into_owned()
    }

    /// The place a person chose for the copy; empty for a dialogue dismissed, which asks for
    /// nothing. The dialogue asked about a file that is there already.
    pub(crate) fn copy_chosen(&mut self, path: &str) {
        let asked_of = self.copy_of.take();
        if path.is_empty() {
            return;
        }
        let place = std::path::PathBuf::from(path);
        match asked_of.and_then(|asked_of| asked_of.take(self, saves::COPY_OF_ANOTHER)) {
            Some(Some(without)) => self.save_a_clean_copy(place, without),
            Some(None) => self.save_a_copy(place),
            None => {}
        }
    }

    /// The title of the dialogue [`QtUpdate::files`](crate::bridge::ffi::QtUpdate) asked for.
    #[expect(
        clippy::unused_self,
        reason = "a method because the bridge declares every call into the window's `Host` on it"
    )]
    pub(crate) fn files_title(&self, files: u8) -> String {
        [Files::AttachToDocument, Files::AttachToPage, Files::Detach]
            .into_iter()
            .find(|each| files_code(*each) == files)
            .map_or_default(|each| each.title().to_owned())
    }

    /// The file a person chose in the attach dialogue: into the document, or carried to the next
    /// press on the page where `to_page`. Empty for a dialogue dismissed, which asks for nothing. The
    /// file goes into the document the dialogue was opened over, as [`Self::detach_chosen`]'s does.
    pub(crate) fn attach_chosen(&mut self, path: &str, to_page: bool) {
        let asked_of = self.files_of.take();
        if path.is_empty() {
            return;
        }
        if !asked_of.is_some_and(|asked_of| asked_of.still_shown(self)) {
            self.say(attaching::ASKED_OF_ANOTHER);
            return;
        }
        match attaching::read_to_attach(std::path::Path::new(path)) {
            Err(refused) => self.say(&refused),
            Ok(chosen) if to_page => {
                let said = self.state.showing.annotating.carry(chosen);
                self.say(&said);
            }
            Ok(chosen) => {
                self.dispatch(chosen.into_command(viewer_core::AttachHome::Document));
            }
        }
    }

    /// The names the removal dialogue offers, in the files panel's order: those read as it was asked
    /// for.
    pub(crate) fn detach_names(&self) -> Vec<String> {
        self.files_of
            .as_ref()
            .map_or_default(|names| names.what().clone())
    }

    /// The name a person chose in the removal dialogue, taken out of the file the dialogue was
    /// opened over: the dialogue runs an event loop of its own, in which another can take the front
    /// (ADR 9743).
    pub(crate) fn detach_chosen(&mut self, name: &str) {
        let asked_of = self.files_of.take();
        if name.is_empty() {
            return;
        }
        if asked_of.is_some_and(|asked_of| asked_of.still_shown(self)) {
            self.dispatch_to_the_shown(attaching::detach(name));
        } else {
            self.say(attaching::OFFERED_BY_ANOTHER);
        }
    }

    /// One pointer event, offered to the gesture first: answers whether the gesture took it.
    pub(super) fn annotating_pointer(
        &mut self,
        at: (f32, f32),
        action: viewer_core::PointerAction,
    ) -> bool {
        // A press beside the box being typed into ends the typing, and is about what is under it.
        if action == viewer_core::PointerAction::Pressed {
            self.free_text = None;
        }
        let pointed = annotating::pointed(self, at, action);
        self.after_the_gesture(pointed)
    }

    /// What the gesture made of an event of the pointer, shown; whether it took it.
    pub(super) fn after_the_gesture(&mut self, pointed: Pointed) -> bool {
        match pointed {
            Pointed::Page => return false,
            Pointed::Taken => {}
            Pointed::Arranged => self.update.chrome = true,
            Pointed::Type(annotation, text) => self.edit_free_text(annotation, text),
        }
        true
    }

    /// The annotation a person holds, outlined where it is or where the drag in progress would
    /// put it: one quadrilateral, or none. Its handles are the overlay's to draw (ADR 8389).
    pub(crate) fn held(&self) -> Vec<crate::bridge::ffi::QtQuad> {
        annotating::held_outline(&self.state)
            .map(super::quad)
            .into_iter()
            .collect()
    }

    /// Puts the free text editor up on `annotation`, holding what it says now.
    fn edit_free_text(&mut self, annotation: OpenedOver<pdf_syntax::ObjectId>, text: String) {
        let named = annotation.what();
        self.state.trace.say(
            Topic::Events,
            format_args!(
                "typing into the text box {} {}",
                named.number, named.generation
            ),
        );
        self.free_text = Some((annotation, text));
        self.update.free_text = true;
        self.say(annotating::TYPING);
    }

    /// The text box being typed into, where it stands on the page and what it says.
    pub(crate) fn free_text(&self) -> crate::bridge::ffi::QtTextBox {
        let gone = crate::bridge::ffi::QtTextBox {
            stands: false,
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
            says: false,
            text: String::new(),
            dressed: false,
            paper: 0,
            ink: 0,
            mark: 0,
        };
        let Some((annotation, began)) = self.free_text.as_ref() else {
            return gone;
        };
        if !annotation.still_shown(self) {
            return gone;
        }
        let Some(found) = annotating::text_box(&self.state.viewer, *annotation.what()) else {
            return gone;
        };
        let colours = annotating::colours_of(&self.state.viewer, &found);
        let named = |[red, green, blue]: [u8; 3]| u32::from_be_bytes([0, red, green, blue]);
        let (x, y, width, height) = found.place;
        crate::bridge::ffi::QtTextBox {
            stands: true,
            x,
            y,
            width,
            height,
            says: found.text.is_some() && !self.state.text_box_waits(*annotation.what()),
            text: found.text.unwrap_or_else(|| began.clone()),
            dressed: colours.is_some(),
            paper: colours.map_or(0, |colours| named(colours.paper)),
            ink: colours.map_or(0, |colours| named(colours.ink)),
            mark: colours.map_or(0, |colours| named(colours.mark)),
        }
    }

    /// The box being typed into says `text` (§12.5.6.6, Table 166's `/Contents`).
    pub(crate) fn set_free_text(&mut self, text: &str) {
        if let Some((annotation, _)) = self.free_text.clone()
            && let Some(annotation) = annotation.take(self, annotating::TYPED_FOR_ANOTHER)
        {
            self.dispatch_to_the_shown(annotating::set_free_text(annotation, text));
        }
    }

    /// The typing into the box ended. Its words are in the document already.
    pub(crate) fn end_free_text(&mut self) {
        self.free_text = None;
    }

    /// A drop of `uri` on the window: a file on this machine opens beside the document in front,
    /// through `viewer_host::open_chosen` as a chosen one does, and anything else is refused by
    /// name (`viewer_host::dropping`, ADR 4149).
    pub(crate) fn dropped(&mut self, uri: &str) {
        match viewer_host::dropped(uri) {
            Ok(path) => {
                self.state
                    .arrivals
                    .wait(viewer_host::Named::file(path), false);
                self.open_the_next();
            }
            Err(refused) => self.say(&refused),
        }
    }

    /// The annotation author the preferences dialogue starts on (ADR 4191).
    pub(crate) fn preference_author(&self) -> String {
        self.state.preferences.author_text()
    }

    /// The memo budget the preferences dialogue starts on, in mebibytes (ADR 4191).
    pub(crate) fn preference_memo(&self) -> String {
        self.state.preferences.memo_text()
    }

    /// The language the preferences dialogue starts on, as a tag a save would state (ADR 4991).
    pub(crate) fn preference_typing(&self) -> String {
        self.state.preferences.typing_text()
    }

    /// The preferences dialogue's three entries as the reader accepted them (ADRs 4191, 4991).
    pub(crate) fn preferences_set(&mut self, author: &str, memo: &str, typing: &str) {
        use viewer_host::native_window::NativeWindow;
        self.preferences_chosen_with_typing(author, memo, typing);
    }

    /// The language question's title, what it asks and its two answers' labels, a line each: the
    /// words every window puts (ADR 5125).
    #[expect(
        clippy::unused_self,
        reason = "the bridge declares it as a method on `Host` and cxx calls it as one; a free \
                  function could not cross"
    )]
    pub(crate) fn typing_question_words(&self) -> String {
        use viewer_host::typing::{QUESTION, QUESTION_TITLE, STATE_IT, STATE_NONE};
        format!("{QUESTION_TITLE}\n{QUESTION}\n{STATE_IT}\n{STATE_NONE}")
    }

    /// What the language question's entry starts on (ADR 5125).
    pub(crate) fn typing_offered(&self) -> String {
        self.typing_question.offered.clone()
    }

    /// Why the language question is put again, empty the first time (ADR 5125).
    pub(crate) fn typing_refused(&self) -> String {
        self.typing_question.refused.clone()
    }

    /// The language question's answer, read as every window reads it (ADR 5125).
    pub(crate) fn typing_language_answered(&mut self, answer: &str) {
        use viewer_host::native_window::NativeWindow;
        NativeWindow::typing_language_answered(self, answer);
    }

    /// The language question closed unanswered (ADR 5125).
    pub(crate) fn typing_language_withdrawn(&mut self) {
        use viewer_host::native_window::NativeWindow;
        NativeWindow::typing_language_withdrawn(self);
    }

    /// What the save chooser says (ADRs 4219 and 4331).
    pub(crate) fn fresh_copy_question(&self) -> String {
        self.fresh_copy_question.words.clone()
    }

    /// The save chooser's default answer, the copy under the document's own handler (ADR 4331).
    pub(crate) fn fresh_copy_carried_label(&self) -> String {
        self.fresh_copy_question.carried.clone()
    }

    /// The save chooser's other answer, the copy at revision 6 (ADR 4331).
    pub(crate) fn fresh_copy_revision6_label(&self) -> String {
        self.fresh_copy_question.revision6.clone()
    }

    /// [`viewer_host::saving::revision6_refusal`], or empty where the answer can be given.
    #[expect(
        clippy::unused_self,
        reason = "the bridge declares it as a method on `Host` and cxx calls it as one; a free \
                  function could not cross"
    )]
    pub(crate) fn fresh_copy_revision6_refusal(
        &self,
        user: &str,
        user_again: &str,
        owner: &str,
        owner_again: &str,
    ) -> String {
        viewer_host::saving::revision6_refusal(user, user_again, owner, owner_again)
            .unwrap_or_default()
            .to_owned()
    }

    /// The save chooser's copy under the document's own handler, answered as every window
    /// answers it.
    pub(crate) fn fresh_copy_accepted(&mut self) {
        use viewer_host::native_window::NativeWindow;
        self.fresh_copy_chosen();
    }

    /// The save chooser's copy at revision 6 under `user` and `owner`, answered as every window
    /// answers it (ADR 4331).
    pub(crate) fn fresh_copy_revision6_accepted(&mut self, user: &str, owner: &str) {
        use viewer_host::native_window::NativeWindow;
        self.fresh_copy_at_revision6_chosen(
            viewer_core::Secret::from(user.to_owned()),
            viewer_core::Secret::from(owner.to_owned()),
        );
    }
}
