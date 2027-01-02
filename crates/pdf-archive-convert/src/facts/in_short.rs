//! Every loss in a few words for a person who reads none of the standard's: what stands in the way, what is
//! lost, how often, and what that means for them.
//!
//! [`Loss::describe`] says the same to an operator, with the entries and the clauses. The table is a match
//! without a rest, so a loss that is added does not compile until it is said here too.

use crate::Loss;

/// One loss in a few words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InShort {
    /// What stands in the way, a sentence.
    pub stands: &'static str,
    /// The loss where it happened once, without a full stop.
    one: &'static str,
    /// The same with `{}` for how often.
    many: &'static str,
    /// What it means for the reader, in one sentence or a few.
    pub means: &'static str,
}

impl InShort {
    /// The loss where it happened `count` times.
    #[must_use]
    pub fn lost(&self, count: usize) -> String {
        if count <= 1 {
            self.one.to_owned()
        } else {
            self.many.replace("{}", &count.to_string())
        }
    }
}

impl Loss {
    /// This loss in a few words.
    #[expect(
        clippy::too_many_lines,
        reason = "one entry a loss, and a table in two halves is read twice"
    )]
    #[must_use]
    pub const fn in_short(self) -> InShort {
        let (stands, one, many, means) = match self {
            Self::ImageSmoothing => (
                "A picture asks to be smoothed when it is enlarged, which an archive does not allow.",
                "1 picture is no longer smoothed when enlarged",
                "{} pictures are no longer smoothed when enlarged",
                "A picture of few dots looks blockier when enlarged.",
            ),
            Self::MetadataProperty => (
                "The document says something about itself in a form its own rules do not allow.",
                "1 thing the document says about itself is taken out",
                "{} things the document says about itself are taken out",
                "The pages stay as they are. The report names what was taken out.",
            ),
            Self::MetadataPacket => (
                "What the document says about itself cannot be read.",
                "1 block of facts about the document is written anew",
                "{} blocks of facts about the document are written anew",
                "What its maker wrote there is no longer kept as facts about the document.",
            ),
            Self::AnnotationPrinting => (
                "A comment does not say whether it is printed, and in an archive each must be.",
                "1 comment is printed from now on",
                "{} comments are printed from now on",
                "Nothing changes on the screen.",
            ),
            Self::Jpeg2000ColourFallback => (
                "A picture names several ways to read its colours, and an archive allows one.",
                "1 picture keeps only the colours it uses",
                "{} pictures keep only the colours they use",
                "No dot of a picture changes.",
            ),
            Self::SignatureAssertion => (
                "The document is signed, and a signature cannot stay true once the file is written anew.",
                "1 signature no longer proves anything",
                "{} signatures no longer prove anything",
                "What can be seen of them stays on the page. Keep the signed file beside the archive.",
            ),
            Self::ForbiddenAnnotation => (
                "Something on a page, such as a film or a sound, may not be in an archive.",
                "1 film, sound or other such thing is taken off its page",
                "{} films, sounds or other such things are taken off their pages",
                "What they played or showed is gone. A file pinned to a page is kept as an attachment.",
            ),
            Self::InteractiveBehaviour => (
                "A button or a field does something an archive may not do.",
                "1 button or field no longer does anything",
                "{} buttons or fields no longer do anything",
                "Nothing on a page moves. A form no longer works out its own fields.",
            ),
            Self::Encryption => (
                "The document has a password or restrictions, and an archive must be open to everyone.",
                "The password and the restrictions are gone",
                "The password and the restrictions are gone",
                "Anyone who has the archive can open it, print it and copy from it.",
            ),
            Self::PageBoundary => (
                "A page states a size an archive does not allow.",
                "1 page loses a size it stated",
                "{} pages lose a size they stated",
                "What is on the page does not move. A printing works may trim it elsewhere.",
            ),
            Self::HiddenAnnotation => (
                "The document holds comments or fields that are hidden, and an archive hides nothing.",
                "1 hidden comment or field is taken out",
                "{} hidden comments or fields are taken out",
                "No page looks different.",
            ),
            Self::AppearanceStates => (
                "A button looks different under the pointer, which an archive does not allow.",
                "1 button looks the same under the pointer",
                "{} buttons look the same under the pointer",
                "The page looks as it does now.",
            ),
            Self::AutomaticStates => (
                "Layers switch by themselves, which an archive does not allow.",
                "Layers no longer switch by themselves",
                "Layers no longer switch by themselves",
                "The archive shows the layers that are shown when the document is opened.",
            ),
            Self::FieldAppearances => (
                "A form leaves it to the program to draw its fields, which an archive does not allow.",
                "The fields stay as the file draws them",
                "The fields stay as the file draws them",
                "A field the file does not draw is empty in the archive.",
            ),
            Self::XfaForm => (
                "The form has a second description beside the pages, which an archive does not allow.",
                "The form's second description is taken out",
                "The form's second description is taken out",
                "The fields and what is in them stay. The form no longer works anything out.",
            ),
            Self::EmbeddedFile => (
                "A file is attached that may not be in this kind of archive.",
                "1 attached file is taken out",
                "{} attached files are taken out",
                "The archive no longer holds them. Save them first if they matter.",
            ),
            Self::TransferFunction => (
                "The document adjusts its colours for one printer, which an archive does not allow.",
                "Colours are no longer adjusted for one printer",
                "Colours are no longer adjusted for one printer",
                "They may look a little lighter or darker than now.",
            ),
            Self::HalftoneName => (
                "The document names a printing screen, which an archive does not allow.",
                "The name of a printing screen is taken out",
                "The names of {} printing screens are taken out",
                "Nothing changes on a screen.",
            ),
            Self::Halftone => (
                "The document prescribes a printing screen an archive does not allow.",
                "A printing screen is left to the printer",
                "{} printing screens are left to the printer",
                "Nothing changes on a screen. In print the dots may differ.",
            ),
            Self::OverprintMode => (
                "The document prints one ink over another in a way an archive does not allow.",
                "In 1 place one ink no longer prints over another",
                "In {} places one ink no longer prints over another",
                "Nothing changes on a screen. On a press the colour under black text is left out.",
            ),
            Self::LanguageIdentifier => (
                "The document names a language in a way nobody can read.",
                "1 language that cannot be read is now unknown",
                "{} languages that cannot be read are now unknown",
                "A voice that reads aloud uses its own language there.",
            ),
            Self::MachineFace => (
                "A font of this computer stands in for a missing one and may not be put in the archive.",
                "1 font is replaced by the one this program brings",
                "{} fonts are replaced by those this program brings",
                "Every letter is there and at its place. The shapes differ a little.",
            ),
            Self::SubstituteStretch => (
                "A font is missing in the file, and the one that stands in for it has other widths.",
                "1 font is replaced, its letters at their own width",
                "{} fonts are replaced, their letters at their own width",
                "Every letter stands where it stood. Some are a little wider or narrower.",
            ),
            Self::GlyphsFromToUnicode => (
                "A font is missing in the file, and only what its letters mean is known.",
                "1 font is replaced, by what its letters mean",
                "{} fonts are replaced, by what their letters mean",
                "The page shows the letters the file names, which its maker may have drawn otherwise.",
            ),
            Self::UnknownCharacter => (
                "For some letters the file does not say which they are.",
                "1 letter cannot be found or copied",
                "{} letters cannot be found or copied",
                "The page looks the same. Searching and copying meet a sign for “unknown” there.",
            ),
            Self::CountedCharacter => (
                "For some letters the file does not quite say which they are.",
                "1 letter is taken for what this program reads it as",
                "{} letters are taken for what this program reads them as",
                "The page looks the same. Searching finds there what it finds here.",
            ),
            Self::NameRenamed => (
                "A name inside the file is longer than an archive allows, or cannot be read.",
                "1 name inside the file is changed",
                "{} names inside the file are changed",
                "Nothing on a page changes. A press looks for an ink under its new name.",
            ),
            Self::NameCut => (
                "A name inside the file is longer than an archive allows.",
                "1 name inside the file is cut short",
                "{} names inside the file are cut short",
                "Nothing on a page changes. The rest of the name is gone.",
            ),
            Self::StringMoved => (
                "A text inside the file is longer than an archive allows.",
                "1 long text is cut, and kept whole beside it",
                "{} long texts are cut, and kept whole beside them",
                "Nothing is gone, but other programs show only the beginning.",
            ),
            Self::StringCut => (
                "A text inside the file is longer than an archive allows.",
                "1 long text is cut short",
                "{} long texts are cut short",
                "The rest of the text is gone.",
            ),
            Self::NumberClamped => (
                "A number inside the file is larger or smaller than an archive allows.",
                "1 number is brought within the limits",
                "{} numbers are brought within the limits",
                "What is drawn with it may move a little.",
            ),
            Self::InkRenamed => (
                "One ink has two different looks in the document, which an archive does not allow.",
                "1 ink has a second name",
                "{} inks have a second name",
                "Nothing changes on a screen. A press prints the two apart.",
            ),
            Self::LayoutFromThisViewer => (
                "A font does not say how wide its letters are.",
                "1 font gets the widths it is shown with here",
                "{} fonts get the widths they are shown with here",
                "The page looks as it does here. Another program may have shown it otherwise.",
            ),
            Self::PressAssumed => (
                "The document has colours for a printing press and does not say for which.",
                "A usual printing press is assumed for its colours",
                "A usual printing press is assumed for its colours",
                "The colours may look a little different from now.",
            ),
            Self::RecoveredStructure => (
                "The list of pages in the file is broken.",
                "The list of pages is made anew",
                "The list of pages is made anew",
                "The archive has the pages this program found, in the order it shows them.",
            ),
            Self::TextAsImage => (
                "A page uses a font that is not in the file and that nobody can read.",
                "1 page becomes a picture, its text unread",
                "{} pages become pictures, their text unread",
                "The page looks the same, but is not sharp when enlarged. Its text could not be copied before either.",
            ),
            Self::PageAsImage => (
                "A page holds something that can only be kept as a picture.",
                "1 page becomes a picture of itself",
                "{} pages become pictures of themselves",
                "It looks the same, but is not sharp when enlarged. Its text can still be found and copied.",
            ),
            Self::TaggingOfPhotographedPages => (
                "A page that becomes a picture is described for reading aloud.",
                "1 page is no longer described for reading aloud",
                "{} pages are no longer described for reading aloud",
                "The other pages keep their description.",
            ),
            Self::OptionalContentOfPhotographedPages => (
                "A page that becomes a picture has layers.",
                "The layers of 1 page can no longer be switched",
                "The layers of {} pages can no longer be switched",
                "The page stays as it is shown now.",
            ),
            Self::PageNotHeld => (
                "The file counts more pages than it holds.",
                "A page the file does not hold is missing",
                "Pages the file does not hold are missing",
                "They could not be shown before either.",
            ),
            Self::ContentAsDrawn => (
                "The drawing of a page has a mistake an archive does not allow.",
                "1 mistake in the drawing of a page is mended",
                "{} mistakes in the drawing of pages are mended",
                "The page looks as it does here.",
            ),
            Self::UndecodableStream => (
                "A part of the file is packed in a way no program can read.",
                "1 part nobody can read is taken out",
                "{} parts nobody can read are taken out",
                "The page looks as it does here, where that part was missing already.",
            ),
            Self::UnreadableProgram => (
                "A font in the file is broken and its letters are not shown.",
                "The letters of 1 broken font stay invisible",
                "The letters of {} broken fonts stay invisible",
                "The page looks as it does here. The text can still be found and copied.",
            ),
            Self::StandInFace => (
                "A field or a comment names a font the document does not have.",
                "1 field or comment gets the font it is shown with here",
                "{} fields or comments get the font they are shown with here",
                "It looks as it does here. Another program may have shown another font.",
            ),
            Self::ActualTextPrivateUse => (
                "The document replaces a text with signs nobody can read.",
                "1 replacement nobody can read is taken out",
                "{} replacements nobody can read are taken out",
                "The text is read as it stands on the page.",
            ),
            Self::Type3WidthAsDrawn => (
                "A drawn letter states two different widths.",
                "1 drawn letter keeps the width it is shown with",
                "{} drawn letters keep the width they are shown with",
                "Nothing moves.",
            ),
            Self::AsciiDataAsDecoded => (
                "A part of the file stops too early.",
                "1 part that stops too early is kept as far as it goes",
                "{} parts that stop too early are kept as far as they go",
                "The page looks as it does here.",
            ),
            Self::TaggingOfPreservedMarks => (
                "What is kept on a page at the end is not described for reading aloud.",
                "1 thing kept at the end is not read aloud",
                "{} things kept at the end are not read aloud",
                "They can be seen on the page at the end.",
            ),
            Self::DamagedDataAsDecoded => (
                "A part of the file is damaged.",
                "1 damaged part is kept as far as it can be read",
                "{} damaged parts are kept as far as they can be read",
                "The page looks as it does here. What is past the damage is gone.",
            ),
            Self::FontMapsAsRead => (
                "A font describes its letters in a way an archive does not allow.",
                "The description of 1 font is written anew",
                "The descriptions of {} fonts are written anew",
                "The page looks as it does here.",
            ),
            Self::CmykByFormula => (
                "The colours are meant for a printing press an archive cannot name here.",
                "Colours for a press are turned into screen colours by a rough rule",
                "Colours for a press are turned into screen colours by a rough rule",
                "They can look clearly different from now.",
            ),
            Self::GreyAsThePressBlack => (
                "Grey is mixed with colours for a printing press.",
                "Grey becomes the black ink of the press",
                "Grey becomes the black ink of the press",
                "Grey and black may look a little different.",
            ),
            Self::PrintedRendition => (
                "A picture is one on the screen and another in print, and an archive keeps one.",
                "1 picture is printed as it is on the screen",
                "{} pictures are printed as they are on the screen",
                "The other picture, which only print showed, is gone.",
            ),
            Self::PostscriptForPrint => (
                "The document holds instructions for one kind of printer, which an archive does not allow.",
                "Instructions for one kind of printer are taken out",
                "Instructions for one kind of printer are taken out",
                "Nothing changes on a screen.",
            ),
            Self::UnmappedStructureType => (
                "A part is described for reading aloud in a way older programs do not know.",
                "1 description is not understood by older programs",
                "{} descriptions are not understood by older programs",
                "Newer programs read it as before.",
            ),
            Self::AssociatedFileRelationship => (
                "The document says what an attached file is for, in a way older programs do not know.",
                "What an attached file is for is not understood by older programs",
                "What attached files are for is not understood by older programs",
                "The files themselves stay.",
            ),
            Self::LaterConstruct => (
                "The document uses something newer than this kind of archive knows.",
                "1 newer thing is passed over by older programs",
                "{} newer things are passed over by older programs",
                "In a newer program it looks as before.",
            ),
            Self::UnselectedAppearance => (
                "A comment or field does not say which of its looks is shown.",
                "1 comment or field that shows nothing keeps showing nothing",
                "{} comments or fields that show nothing keep showing nothing",
                "The page looks as it does here.",
            ),
            Self::CidToGidMapAsRead => (
                "A font does not say which letter is which.",
                "1 font is described as it is shown here",
                "{} fonts are described as they are shown here",
                "The page looks as it does here.",
            ),
            Self::UnshownCodesReSplit => (
                "A text stops in the middle of a letter.",
                "1 font is described as it is shown here",
                "{} fonts are described as they are shown here",
                "The page looks as it does here.",
            ),
            Self::RefusedMapAsDrawn => (
                "A font is described in a way nobody can read, and its letters are not shown.",
                "The letters of 1 broken font stay invisible",
                "The letters of {} broken fonts stay invisible",
                "The page looks as it does here.",
            ),
            Self::CounterControlHint => (
                "A font has advice for small screens that an archive does not allow.",
                "1 font loses some advice for small screens",
                "{} fonts lose some advice for small screens",
                "Very small letters may look a little different.",
            ),
            Self::UnheldCmapEntries => (
                "A font counts more letters than it holds.",
                "1 font counts only the letters it has",
                "{} fonts count only the letters they have",
                "The page looks the same.",
            ),
            Self::UnshownDamagedProgram => (
                "A font nobody uses is broken.",
                "1 broken font nobody uses is taken out",
                "{} broken fonts nobody uses are taken out",
                "The pages look the same.",
            ),
            Self::DestinationProfileReplaced => (
                "The document names its colours in a way an archive does not allow.",
                "The description of its colours is replaced",
                "The description of its colours is replaced",
                "The colours may look a little different from now.",
            ),
            Self::ProgramRedrawn => (
                "A font in the file breaks the rules for an archive.",
                "1 font is made anew from its letters",
                "{} fonts are made anew from their letters",
                "Every page looks and reads the same. Letters no page uses are gone.",
            ),
            Self::StandInOutlines => (
                "A font is missing in the file or broken.",
                "1 font is replaced by the one it is shown with here",
                "{} fonts are replaced by those they are shown with here",
                "The page looks as it does here. The letters are not its maker's.",
            ),
            Self::PictureIncomplete => (
                "A page that becomes a picture holds something this program cannot draw.",
                "1 picture of a page lacks what this program cannot draw",
                "{} pictures of pages lack what this program cannot draw",
                "It is missing on the page here too.",
            ),
            Self::DocumentAsImages => (
                "The document cannot be made an archive in any way that keeps more.",
                "Every page becomes a picture of itself",
                "All {} pages become pictures of themselves",
                "They look the same, but are not sharp when enlarged. Text can still be found and copied. Layers, fields and the description for reading aloud are gone.",
            ),
            Self::UndrawnAnnotation => (
                "A comment does not say what it looks like.",
                "1 comment that shows nothing keeps showing nothing",
                "{} comments that show nothing keep showing nothing",
                "The page looks as it does here. Its text stays.",
            ),
        };
        InShort {
            stands,
            one,
            many,
            means,
        }
    }
}
