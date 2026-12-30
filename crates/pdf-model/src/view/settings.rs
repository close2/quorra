//! The settings a window states about how the document is read: widget appearances, magnification,
//! audience, purpose, paper, separation simulation, the print's press and the modification time.
//!
//! None of these is written back to the file. Each is one input to the next render, held beside the
//! document in [`ViewState`] (see this module's parent), and each setter says whether the setting
//! changed so that a host re-renders only when it must.

use crate::optional_content::{Audience, Purpose};

use super::{
    HiddenForms, Magnified, MaskText, OutputDevice, StructureReading, TargetMedia, ViewState,
    WidgetAppearances,
};

impl ViewState {
    /// Whether §12.7's form widgets are drawn on the page, or left to the host.
    #[must_use]
    pub fn widget_appearances(&self) -> WidgetAppearances {
        self.widget_appearances
    }

    /// Says who draws §12.7's form widgets.
    ///
    /// [`WidgetAppearances::Drawn`] until a host says otherwise, so a caller that never calls
    /// this draws the page §6.3.2.2 describes — which is what makes the corpus gate, the oracle
    /// and every other existing caller produce the display list they produced before this
    /// existed, by construction rather than by comparison.
    ///
    /// Returns whether the value changed, so a caller can decide whether the page has to be
    /// interpreted again — the same shape [`ViewState::set_magnification`] has, and for the same
    /// reason: this decides what is *drawn*, so a change invalidates a display list rather than
    /// only the pixels made from it.
    pub fn set_widget_appearances(&mut self, appearances: WidgetAppearances) -> bool {
        let changed = self.widget_appearances != appearances;
        self.widget_appearances = appearances;
        changed
    }

    /// How large the page is being drawn, where a caller has said.
    ///
    /// See [`ViewState::set_magnification`] for why `None` is not 1.0.
    #[must_use]
    pub fn magnification(&self) -> Option<f32> {
        self.magnification
    }

    /// Says how large the page is being drawn, in logical pixels per default user space unit.
    ///
    /// Two clauses read it. §12.5.3's `NoZoom` moves one annotation — which is why a host that
    /// never zooms need never call this and a host that does may call it on every frame, and
    /// `Interpretation::view_dependent` says whether this page has anything that would notice.
    /// And §8.11.4.4's `Zoom` category decides whether a layer is drawn at all, which §8.11.4.5
    /// requires to be asked again every time this moves: "\[w]henever there is a change to a
    /// factor that the usage application dictionaries with event type View depend on (such as
    /// zoom level), the corresponding dictionaries shall be reapplied".
    ///
    /// **The reapplication happens here rather than in a second call a caller has to remember**,
    /// which is what makes it a property of the magnification changing rather than of a host
    /// being diligent. It costs one empty-vector test on a document that states no `/AS`.
    ///
    /// The answer separates the two, because they oblige a caller differently; see
    /// [`Magnified`].
    pub fn set_magnification(&mut self, magnification: Option<f32>) -> Magnified {
        if self.magnification == magnification {
            return Magnified::Unchanged;
        }
        self.magnification = magnification;
        if self.reapply_usage() {
            Magnified::Visibility
        } else {
            Magnified::Placement
        }
    }

    /// §8.11.4.4's answers about this processor, as a host has given them.
    #[must_use]
    pub fn audience(&self) -> &Audience {
        &self.audience
    }

    /// Says who is reading and in what language, for Table 100's `/User` and `/Language`.
    ///
    /// Returns whether any group's state moved, which is what a caller needs: §8.11 decides
    /// what is *drawn*, so an answer that changes a state supersedes the ink the page already
    /// produced. A host that never calls this leaves both categories unanswered, which is the
    /// position every caller of [`ViewState::of`] is in.
    pub fn set_audience(&mut self, audience: Audience) -> bool {
        if self.audience == audience {
            return false;
        }
        self.audience = audience;
        self.reapply_usage()
    }

    /// What the output being produced is for; see [`Self::set_purpose`].
    #[must_use]
    pub fn purpose(&self) -> Purpose {
        self.purpose
    }

    /// Says what the output being produced is for, for the duration of producing it.
    ///
    /// Two clauses read it, and they are the two the answer exists for. §8.11.4.4's `Print` and
    /// `Export` usage application dictionaries are "applied over the current states of optional
    /// content groups" and their changes "persist only for the duration" of the operation; and
    /// §8.9.5.4 step c) selects an image's `/DefaultForPrinting` alternate when "the PDF is being
    /// printed".
    ///
    /// **An operation states it, holds it while it runs, and states [`Purpose::View`] again** —
    /// or, as `quorra-transform`'s writers do, works through a state of its own that never was a
    /// reader's. The revert the clause requires costs nothing either way, because the event is
    /// an overlay rather than a write: see [`crate::optional_content::OptionalContent::reapply`].
    /// Nothing in this crate infers the answer, which is `CLAUDE.md` principle 3's rule and
    /// [`Audience`]'s (ADR 1106): a renderer that decided for itself what a person was doing would
    /// be answering a question nobody asked it.
    ///
    /// Returns whether any §8.11 group's state moved, which is what a caller that shows a layer
    /// panel needs. **It is not the test for whether the page has to be drawn again**, and the
    /// second clause is why: §8.9.5.4's step c) selects a different image without any group's
    /// state moving, so a change of purpose supersedes the ink whatever this answers. ADR 1173.
    pub fn set_purpose(&mut self, purpose: Purpose) -> bool {
        if self.purpose == purpose {
            return false;
        }
        self.purpose = purpose;
        self.reapply_usage()
    }

    /// §12.5.6.22's target media, as the operation producing the output knows it.
    ///
    /// Table 193 makes the dimensions of that media the thing a fixed print watermark is placed
    /// against, and states what to do without them:
    ///
    /// > If the dimensions of the target media are not known at the time of drawing, drawing
    /// > shall be done relative to the dimensions specified by the page's MediaBox entry
    ///
    /// So `None` is *not known*, which is every caller that renders for a screen — §12.5.6.22
    /// requires that one by name, "\[w]hen displaying a watermark annotation on-screen,
    /// interactive PDF processors shall use the dimensions of the media box ... so that the
    /// scroll and zoom behaviour is the same as for other annotations" — and `Some` is a sheet
    /// somebody chose, in default user space units.
    ///
    /// **Stated beside [`Self::set_purpose`] and read only under [`Purpose::Print`]**, because
    /// the sentence the substitution comes from is about a printed page: a paper size stated
    /// while the purpose is still [`Purpose::View`] would move a mark on the screen that
    /// §12.5.6.22's on-screen sentence fixes to the media box. ADR 1179.
    ///
    /// Returns nothing to redraw by itself: the caller that states a paper size is the caller
    /// that is about to ask for the pages, and a change of purpose supersedes the ink already
    /// produced whatever this says.
    pub fn set_paper(&mut self, paper: Option<TargetMedia>) {
        self.paper = paper;
    }

    /// §12.5.6.22's target media, or `None` where nobody has stated one; see [`Self::set_paper`].
    #[must_use]
    pub fn paper(&self) -> Option<TargetMedia> {
        self.paper
    }

    /// Says whether §10.8.3's separation simulation is being asked for.
    ///
    /// **A person's request, which is what the clause conditions itself on**: the simulation is
    /// for when "it is important for the colours of the display for a PDF, on a device that
    /// normally would not be used to produce separations, to more closely match those produced
    /// when using separations", and no document states that. So it arrives the way
    /// [`Self::set_audience`] and [`Self::set_purpose`] do and never by inference here, which is
    /// `CLAUDE.md` principle 3's rule: the policy is asked once, in a place a host can supply.
    ///
    /// Returns whether the answer moved, which is what a caller needs — §10.8.3 decides what
    /// colour every mark on the page is, so an answer that changes supersedes the ink already
    /// produced. ADR 1228.
    pub fn set_separation_simulation(&mut self, simulate: bool) -> bool {
        if self.separation_simulation == simulate {
            return false;
        }
        self.separation_simulation = simulate;
        true
    }

    /// Whether §10.8.3's separation simulation is being asked for; see
    /// [`Self::set_separation_simulation`].
    #[must_use]
    pub fn separation_simulation(&self) -> bool {
        self.separation_simulation
    }

    /// Says which device the page is drawn for: the press its output intent describes, as the
    /// actual output device of a print that spools in that press's colourants (ADR 3909), or a
    /// device of three components.
    ///
    /// **A host's statement, because only a host knows the device.** ISO 32000-2 §11.4.7:
    ///
    /// > The page group's initial blending colour space is inherited from the native colour space
    /// > of the actual, assumed or simulated output device.
    ///
    /// A screen's native space is its three components, and so is a toolkit printer's; a press's
    /// is its four. So under [`OutputDevice::IntentPress`] a page that states no blending space
    /// composites in its output intent's press, where that intent describes four components, and
    /// a page whose group states a `/CS` keeps it — the clause's "unless". Nothing else reads it
    /// (ADR 9174).
    ///
    /// Returns whether the answer moved: it decides what space every mark on such a page
    /// composites in, so an answer that changes supersedes the lists already made.
    pub fn set_output_device(&mut self, device: OutputDevice) -> bool {
        if self.output_device == device {
            return false;
        }
        self.output_device = device;
        true
    }

    /// The device the page is drawn for; see [`Self::set_output_device`].
    #[must_use]
    pub fn output_device(&self) -> OutputDevice {
        self.output_device
    }

    /// Says whether §14.11.2.2's guidelines for the page boundaries are being asked for.
    ///
    /// **A person's request, and the clause's own condition**: "\[i\]nteractive PDF processors may
    /// offer the ability to display guidelines on the screen for the various page boundaries",
    /// so the offer is this program's and the asking is the reader's, and no document turns it
    /// on. It arrives the way [`Self::set_separation_simulation`] does, for that function's
    /// reason. Read only under [`Purpose::View`]: the clause's guidelines are "on the screen",
    /// so a page put onto paper carries none.
    ///
    /// Returns whether the answer moved, which is what a caller needs — a guideline is a mark
    /// over the page, so an answer that changes supersedes the ink already produced. ADR 2440.
    pub fn set_guidelines(&mut self, shown: bool) -> bool {
        if self.guidelines == shown {
            return false;
        }
        self.guidelines = shown;
        true
    }

    /// Whether §14.11.2.2's guidelines are being asked for; see [`Self::set_guidelines`].
    #[must_use]
    pub fn guidelines(&self) -> bool {
        self.guidelines
    }

    /// Says whether text shown under a `/Font` entry that is null is drawn in a substitute face.
    ///
    /// **A person's request, because the file has nothing to answer it with.** ISO 32000-2
    /// §9.3.1's Table 103 makes `Tf`'s operand "the name of a font resource in the Font
    /// subdictionary of the current resource dictionary", and §7.3.9 makes an entry there that is
    /// a reference to an object the file does not define the null object, which is no font
    /// dictionary:
    ///
    /// > An indirect object reference (see 7.3.10, "Indirect objects") to a nonexistent object
    /// > shall be treated the same as a null object.
    ///
    /// §9.5's substitution reads the font dictionary's own entries, and there is none, so a face
    /// drawn for such text is this program's guess at what the producer wrote. Whether to guess
    /// is the reader's to say and never decided here, which is `CLAUDE.md` principle 3's shape:
    /// the policy is asked once, in a place a host can supply (A35, A738).
    ///
    /// `false` until a host says otherwise, under which the text draws nothing; `true` draws it in
    /// §9.6.2.2's Helvetica at that face's own advances. The page's report names the entry at
    /// both answers, so a substituted line is never mistaken for the producer's.
    ///
    /// Returns whether the answer moved, which is what a caller needs: an answer that changes
    /// supersedes the ink already produced. ADR 2612.
    pub fn set_null_font_substitute(&mut self, substitute: bool) -> bool {
        if self.null_font_substitute == substitute {
            return false;
        }
        self.null_font_substitute = substitute;
        true
    }

    /// Whether text under a `/Font` entry that is null is drawn in a substitute face; see
    /// [`Self::set_null_font_substitute`].
    #[must_use]
    pub fn null_font_substitute(&self) -> bool {
        self.null_font_substitute
    }

    /// Says which players the host has — the hand-off alone, or also this program's own player
    /// for an embedded RIFF WAVE clip — which ISO 32000-2 §13.2.2's viability is judged for
    /// ([`crate::media::Processor::players`], ADR 3350). The hand-off alone until a host says
    /// otherwise. Nothing drawn depends on it.
    pub fn set_players(&mut self, players: crate::media::Players) {
        self.players = players;
    }

    /// The players the host has; see [`Self::set_players`].
    #[must_use]
    pub fn players(&self) -> crate::media::Players {
        self.players
    }

    /// Says what the host's windows can do for ISO 32000-2 Table 294's floating and full-screen
    /// windows, which §13.2.2's viability of a clip shown here is judged for
    /// ([`crate::media::Processor::screens`], ADR 3585). None until a host says otherwise. Nothing
    /// drawn depends on it.
    pub fn set_screens(&mut self, screens: crate::media::Screens) {
        self.screens = screens;
    }

    /// What the host's windows can do; see [`Self::set_screens`].
    #[must_use]
    pub fn screens(&self) -> crate::media::Screens {
        self.screens
    }

    /// Defers the reading of §14.9's statements a structure element makes over the content it
    /// encloses, for an interpretation wanted for its marks before its text.
    ///
    /// §14.9.4's `/ActualText` is "a replacement, not a description, for the content", and the
    /// content it replaces is what a reader copies, searches and hears; §14.9.3's `/Alt`, §14.9.5's
    /// `/E` and §14.9.2's `/Lang` are what it is spoken as. None of the four changes a mark, so a
    /// reading that only draws can leave the structure element unread — and on a tagged document
    /// that is the walk up `/P` to the structure root, whose top-level elements may each list
    /// thousands of kids (ADR 3285). A marked-content sequence's own property list is still read,
    /// because it is in hand.
    ///
    /// Where this is set and a sequence named an element the reading did not ask, the
    /// interpretation says so in [`crate::content::Interpretation::structure_deferred`], and its
    /// readback — text, placements, spans, descriptions — is provisional: interpreting the page
    /// again with this unset is the readback. The marks are the same either way, but for a page
    /// whose readback alone would carry it past the display list's byte bound (ADR 1507).
    ///
    /// `false` until a host says otherwise. Returns whether the answer moved.
    pub fn set_structure_deferred(&mut self, deferred: bool) -> bool {
        let structure = if deferred {
            StructureReading::Deferred
        } else {
            StructureReading::Asked
        };
        if self.structure == structure {
            return false;
        }
        self.structure = structure;
        true
    }

    /// Bounds how many nested content streams one page may enter — each form, glyph description,
    /// tiling cell, soft-mask group and appearance stream, once per placement that reads it — for
    /// a host with no person to stop a run.
    ///
    /// ADR 1809 leaves a page whose author wants it slow to the person who can stop it. A fan-out
    /// of forms that keep nothing (ADR 6109) is exponential in its depth and flat in memory, so no
    /// memory bound ends it, and a redaction, a render to files or a mounted file system has no
    /// person watching. Such a host states an allowance here, and a page past it is refused by
    /// [`crate::content::Unsupported::FormEntryAllowance`] (the owner's `doc/questions/A2239`, ADR
    /// 6709). It is the host's setting, never a document's: no entry of any file reaches it.
    ///
    /// `None`, no allowance, until a host says otherwise. Returns whether the answer moved.
    pub fn set_form_entry_allowance(&mut self, allowance: Option<u64>) -> bool {
        if self.form_entry_allowance == allowance {
            return false;
        }
        self.form_entry_allowance = allowance;
        true
    }

    /// The host's allowance of nested content streams per page; see
    /// [`Self::set_form_entry_allowance`].
    #[must_use]
    pub fn form_entry_allowance(&self) -> Option<u64> {
        self.form_entry_allowance
    }

    /// Keeps the codes a soft mask's group shows in the page's text and its layer, where they are
    /// otherwise not the page's text (ISO 32000-2 §11.6.5.1, ADR 7821).
    ///
    /// For a host that reads the content streams beside the interpreter and holds the two to one
    /// count of codes: a redaction walks a mask's group because the marks it shows are traces of
    /// what the region held (§12.5.6.23), and takes each code's box from the layer. It is the
    /// host's setting, never a document's. `false` until a host says otherwise. Returns whether
    /// the answer moved.
    pub fn count_mask_text(&mut self, counted: bool) -> bool {
        let wanted = if counted {
            MaskText::Counted
        } else {
            MaskText::Dropped
        };
        if self.mask_text == wanted {
            return false;
        }
        self.mask_text = wanted;
        true
    }

    /// Whether a mask group's codes stay in the text layer; see [`Self::count_mask_text`].
    #[must_use]
    pub fn mask_text_counted(&self) -> bool {
        self.mask_text == MaskText::Counted
    }

    /// Enters a form `XObject` that §8.11 hides — by its own `/OC` or by the marked-content
    /// sequence it is invoked in — with nothing drawn, rather than skipping it, so that its codes
    /// are in the page's text layer as a hidden section's are (ISO 32000-2 §8.11.3.3, ADR 9423).
    ///
    /// For a host that reads the content streams beside the interpreter and holds the two to one
    /// count of codes: a redaction enters every form, because a layer is a reader's setting and a
    /// hidden form's text is still in the file (§12.5.6.23). §8.11.3.1 permits the skip, and the
    /// page draws the same either way. It is the host's setting, never a document's. `false` until
    /// a host says otherwise. Returns whether the answer moved.
    pub fn enter_hidden_forms(&mut self, entered: bool) -> bool {
        let wanted = if entered {
            HiddenForms::Entered
        } else {
            HiddenForms::Skipped
        };
        if self.hidden_forms == wanted {
            return false;
        }
        self.hidden_forms = wanted;
        true
    }

    /// Whether a hidden form is entered rather than skipped; see [`Self::enter_hidden_forms`].
    #[must_use]
    pub fn hidden_forms_entered(&self) -> bool {
        self.hidden_forms == HiddenForms::Entered
    }

    /// Whether §14.9's structure-element statements are left unread; see
    /// [`Self::set_structure_deferred`].
    #[must_use]
    pub fn structure_deferred(&self) -> bool {
        self.structure == StructureReading::Deferred
    }

    /// Makes this the state of a page's first look; [`crate::content::first_look::read`]'s alone.
    pub(crate) fn set_first_look(&mut self, looking: crate::content::first_look::Looking) {
        self.first_look = Some(looking);
    }

    /// The first look a reading under this state is, where it is one.
    pub(crate) fn first_look(&self) -> Option<&crate::content::first_look::Looking> {
        self.first_look.as_ref()
    }

    /// What a host's clock says, for Table 166's `/M` on what [`Self::save`] writes.
    ///
    /// The entry is "\[t]he date and time when the annotation was most recently modified", and
    /// `CLAUDE.md`'s rule 3 is why it arrives this way rather than being read: a renderer with no
    /// clock cannot know when anything happened, and an instant invented here would be a claim
    /// about a machine dressed as a fact about a document.
    ///
    /// **The instant written is the one last stated, and that is the whole of the contract.** So a
    /// host reads its clock immediately before the save and states what it read; a host that
    /// states nothing writes no `/M` at all, which is what every caller of [`Self::of`] does until
    /// one does otherwise. Nothing is derived from it, nothing expires, and no page is drawn
    /// differently for it. ADR 1160.
    pub fn set_modification_time(&mut self, at: Option<pdf_syntax::Date>) {
        self.modified = at;
    }

    /// The instant a host last stated, for Table 166's `/M`.
    #[must_use]
    pub fn modification_time(&self) -> Option<pdf_syntax::Date> {
        self.modified
    }

    /// The name a reader asked to be known by, for Table 172's `/T` on what [`Self::save`] writes.
    ///
    /// ISO 32000-2 §12.5.6.2, Table 172's entry for it:
    ///
    /// > The text label that shall be displayed in the title bar of the annotation's popup window
    /// > when open and active. This entry shall identify the user who added the annotation.
    ///
    /// It arrives the way [`Self::set_modification_time`]'s instant does, as a host's statement
    /// this crate writes and never invents: a name read from the machine would be a claim about a
    /// person nobody asked. **An empty name is no name**, so a host passing its preference
    /// unchanged — empty by default (`doc/questions/A1346`) — writes nothing. The entry is
    /// Optional, and a save under `None` writes the annotations the reader added without it. It is
    /// written on what the reader made and never over an imported comment, whose author is the
    /// other file's to state ([`super::Added::imported`]). ADR 4175.
    pub fn set_annotation_author(&mut self, author: Option<String>) {
        self.author = author.filter(|name| !name.is_empty());
    }

    /// The name a host last stated for Table 172's `/T`, where it stated a non-empty one.
    #[must_use]
    pub fn annotation_author(&self) -> Option<&str> {
        self.author.as_deref()
    }

    /// The language a host says its person types in, for the text a save writes from what they
    /// typed into a document that claims PDF/UA.
    ///
    /// ISO 14289-1 section 7.2 asks that the natural language of text "shall be determined", and
    /// ISO 32000-2 §14.9.2.2 lets a structure element state it for "all text in the structure
    /// element". A save files every annotation a person added under an element of its own
    /// ([`crate::pdfua::file_annotation`]), and that element states this language as `/Lang`
    /// where what it inherits says another or none; without it, a `/Contents` in a document whose
    /// catalog states no `/Lang` is text whose language nothing determines, and the save takes
    /// the claim and says so ([`crate::pdfua::Unshown::LanguageUndetermined`]).
    ///
    /// The language comes from whoever took the text from the person — a host's setting, or what
    /// the host's platform says text is entered in — and is never guessed from the document nor
    /// read from the language the person's menus are shown in (ADRs 4603, 4957). ADR 4941.
    ///
    /// A host states the tag through [`LanguageTag::stated`], which is where a tag of the wrong
    /// shape is refused, so nothing here can fail.
    pub fn set_typing_language(&mut self, language: Option<LanguageTag>) {
        self.typing_language = language;
    }

    /// The language a host last stated for what its person types, where it stated one.
    #[must_use]
    pub fn typing_language(&self) -> Option<&str> {
        self.typing_language.as_ref().map(LanguageTag::as_str)
    }

    /// Whether a save now would read the language a host states for what its person types: the
    /// document claims ISO 14289 ([`crate::pdfua::Claim::of`]) and the save writes text the person
    /// typed — an addition of their own whose `/Contents` states something, a note of the file's
    /// they retyped to say something, or a field whose value they entered as text.
    ///
    /// The question a host asks before a save, to put its own question to the person only where
    /// the answer is written (`doc/questions/A2092`, ADR 5125). It does not ask whether the
    /// language *differs* from what the text inherits — that depends on the language, which is
    /// what the person is about to be asked — so a save this answers `true` for may state nothing
    /// once the language is known to be the one the document already declares.
    #[must_use]
    pub fn save_reads_typing_language(&self, document: &pdf_syntax::Document) -> bool {
        use pdf_syntax::Object;
        if crate::pdfua::Claim::of(document).is_none() {
            return false;
        }
        let added = self
            .added
            .iter()
            .any(|added| !added.imported && self.typed_text(added));
        let retyped = self.retyped.values().any(|text| !text.is_empty());
        let entered = self
            .edited
            .values()
            .any(|entry| matches!(&entry.value, Some(Object::String(text)) if !text.is_empty()));
        added || retyped || entered
    }
}

/// A language identifier as a host states one for what its person types: ISO 32000-2 §14.9.2.2's
/// "Language-Tag as defined in BCP 47", held to the tag's shape ([`crate::pdfua::is_language_tag`])
/// when it is made, so that whatever carries one — a command, a message between processes, a call
/// across the C ABI — carries a tag already read (ADR 4957).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LanguageTag(String);

impl LanguageTag {
    /// The tag `text` states: `None` for an empty text, **an empty tag being no tag** (§14.9.2.2's
    /// empty identifier says the language is unknown, which is what stating nothing says here).
    ///
    /// # Errors
    ///
    /// [`NotALanguageTag`] where `text` is not a tag's shape: BCP 47's subtags of one to eight
    /// letters or digits joined by hyphens, the first of letters alone.
    pub fn stated(text: &str) -> Result<Option<Self>, NotALanguageTag> {
        if text.is_empty() {
            return Ok(None);
        }
        if crate::pdfua::is_language_tag(text) {
            Ok(Some(Self(text.to_owned())))
        } else {
            Err(NotALanguageTag(text.to_owned()))
        }
    }

    /// The tag as it was stated, case kept: §14.9.2.2 compares tags without it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for LanguageTag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// A host's language for what its person types that is not §14.9.2.2's language tag: BCP 47's
/// subtags of one to eight letters or digits joined by hyphens ([`LanguageTag::stated`]).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "{0:?} is not a language tag, which reads like de-AT (ISO 32000-2 §14.9.2.2 makes a language \
     identifier a BCP 47 tag)"
)]
pub struct NotALanguageTag(pub String);
