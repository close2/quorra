//! What a document says it needs: ISO 32000-2 §12.11's requirements and §7.12's extensions.
//!
//! Two clauses, one question. §12.11's `/Requirements` is a document naming "feature(s) of PDF
//! beyond those commonly expected … required for correct handling in accordance with this
//! document"; §7.12's `/Extensions` is a document naming the *developer* extensions it was
//! written against. Neither draws anything. Both let a reader say, before a page is on the
//! screen, that this file wants something this program does not do.
//!
//! # Why neither becomes a page report
//!
//! Principle 3's reflex is to report an unmet requirement as unsupported input. §12.11.6 is
//! explicit that it is not one:
//!
//! > If the reader encounters an unsupported feature (whether or not that feature was declared
//! > as a requirement), it shall take the normal fallback actions.
//!
//! and its NOTE 1 adds that "there is no formal connection between the requirement type and the
//! operation of the associated feature(s)". So the declaration is a *statement about the
//! document*, and the place a missing feature is reported is where the feature is used — which
//! is what every other report in this tree already does. A page whose content stream is
//! perfectly drawable does not become incomplete because the catalog said the document wants
//! form interaction.
//!
//! What the declaration is good for is the thing a page report cannot do: telling a person
//! *before* they trust what they are looking at. `viewer-ui` prints it once when the document
//! opens, in the same voice as `--no-sandbox`'s line about what it gave up.
//!
//! # What the clause asks for and this program does not do
//!
//! §12.11.6 says that when requirements cannot be met "then the processing of the document shall
//! not continue", against a penalty computed as §12.11.3 describes. **§12.11.3 states a threshold**
//! — the clause's last paragraph, quoted verbatim under [`penalty_total`]. So the computation is a
//! comparison the clause *does* complete, and this program performs it: the total is a fact about
//! the document, said out loud beside the requirements it is a total of.
//!
//! What is done about it is the *reader's*, which is `CLAUDE.md` principle 3's shape for a
//! restriction a document asserts over its reader: this crate computes and reports, and
//! `crate::restriction::Operation::Process` is where the four levels — off, on, ask, warn — reach
//! the total. `off` is the default, so what a reader who has said nothing gets is the document
//! drawn with its limits named; `on` is the clause obeyed. The clause's own wording is what makes
//! that default cheap: "should not attempt to display", not `shall`. ADR 1167.
//!
//! **0 of the 974 corpus documents state a `/Requirements` array**; 9 state an `/Extensions`
//! dictionary, all of them Adobe's `/ADBE` prefix at extension level 3 or 8 over a base version
//! of 1.7.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Dictionary, Document, Object};

/// Most requirement dictionaries read from one `/Requirements` array.
///
/// Table 275 defines twenty-five types and a document states the ones it uses; an array longer
/// than this is a file making a reader work rather than a document asking for something.
const MAX_REQUIREMENTS: usize = 256;

/// One entry of §12.11's `/Requirements` array. Table 273.
#[derive(Debug, Clone, PartialEq)]
pub struct Requirement {
    /// Table 273's `/S`: which feature the document needs.
    pub kind: Kind,
    /// Table 273's `/V`, the version of that feature, as the name the file states.
    ///
    /// Kept as written. §12.11.4 makes it "a name that specifies a version number, represented
    /// as two or more decimal integers separated by a period", and its NOTE says the name form
    /// exists "in order to avoid any ambiguities caused by inexact internal representation of
    /// decimal fractions" — so parsing it to a float here would reintroduce exactly what the
    /// clause avoided. `None` where the entry is absent, which the clause makes meaningful:
    /// "determining if the requirement is satisfied shall be done without regard to version
    /// number".
    pub version: Option<String>,
    /// Table 273's `/Penalty`, **default 100**, clamped to the range §12.11 states for it.
    ///
    /// > An integer value that shall be between 0 and 100 (inclusive) that represents the
    /// > penalty value to be applied when this requirement cannot be met by a PDF processor.
    ///
    /// §12.11.3 gives the two ends their meanings: 0 says "although the document uses this
    /// feature the need is optional", and 100 that "this document will not produce the author's
    /// intent unless the PDF processor can fully support this feature".
    ///
    /// The clamp costs nothing that §12.11.3's threshold needs, and it is worth saying why
    /// rather than assuming it: the threshold is on a *total* ([`penalty_total`]), and a file
    /// stating an entry above 100 has already broken the "shall" quoted above, so the clamp
    /// bounds a value the standard had bounded first.
    ///
    /// **What the clause says about the middle of the range is not addressed to a reader**, and
    /// it is the only sentence of §12.11.3 nothing here carries out:
    ///
    /// > Values between 0 and 100 are available to weight the value of this feature among other
    /// > features in the same document requirements array as well as when contributing to the
    /// > total penalty points to weigh against other documents in the choosing process if
    /// > alternatives are available.
    ///
    /// It states no modal verb, so it says what the values are *for* rather than what a
    /// processor shall do with them; the weighting among features of one array is the sum
    /// [`penalty_total`] takes, and the weighing against other documents is conditioned on
    /// alternatives, which a reader opening one document does not have. ADR 1220.
    pub penalty: u8,
}

impl Requirement {
    /// Why this program cannot meet this requirement, where it cannot.
    ///
    /// [`Kind::unmet`]'s answer about the feature, and then Table 273's `/V` about its version,
    /// ISO 32000-2 §12.11.1:
    ///
    /// > The minimum version level of support needed to satisfy the requirement.
    ///
    /// The value "shall represent the PDF version" unless Table 275 says otherwise, and it says
    /// so for `U3D` and `PRC` alone, whose `/V` is the version of that format; neither is a
    /// feature this program meets in the first place. A PDF version past
    /// [`pdf_syntax::Version::SUPPORTED`], the version this reader implements, is a minimum it
    /// does not reach (ADR 2966). A name that is not §12.11.4's dotted number — the extensions
    /// dictionary's prefix, which [`Requirement::version`] keeps — states no version to compare,
    /// and the requirement is judged by its feature alone.
    #[must_use]
    pub fn unmet(&self) -> Option<&'static str> {
        self.kind.unmet().or_else(|| {
            if matches!(self.kind, Kind::U3d | Kind::Prc) {
                return None;
            }
            self.version
                .as_deref()
                .and_then(|version| pdf_syntax::Version::parse(version.as_bytes()))
                .filter(|version| *version > pdf_syntax::Version::SUPPORTED)
                .map(|_| {
                    "the minimum PDF version Table 273's /V states is later than the one this \
                     reader implements (§12.11.4)"
                })
        })
    }
}

/// Table 275's requirement types.
///
/// The table is closed as of PDF 2.0 and open in principle — "\[a]dditional requirement types,
/// including ones identifying vendor-specific features, may be registered" — so an unrecognised
/// name is kept rather than dropped: a document that needs something this reader cannot even
/// name is exactly the case a person wants to be told about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// `OCInteract`: an optional content panel and set-OCG-state actions.
    OcInteract,
    /// `OCAutoStates`: §8.11.4.4's usage application dictionaries.
    OcAutoStates,
    /// `AcroFormInteract`: interacting with forms, and trigger events.
    AcroFormInteract,
    /// `Navigation`: links, outlines, and the `GoTo`, `GoToR` and `URI` actions.
    Navigation,
    /// `Markup`: creating, modifying and deleting markup annotations.
    Markup,
    /// `3DMarkup`: the same for notes on 3D objects.
    ThreeDMarkup,
    /// `Multimedia`: §13.2's multimedia framework.
    Multimedia,
    /// `U3D`: 3D streams conforming to the U3D specification.
    U3d,
    /// `PRC`: 3D streams conforming to the PRC specification.
    Prc,
    /// `Action`: §12.6's actions in general.
    Action,
    /// `EnableJavaScripts`: executing ECMAScript.
    EnableJavaScripts,
    /// `Attachment`: listing and extracting embedded files.
    Attachment,
    /// `AttachmentEditing`: adding and removing them, and changing their names and descriptions.
    AttachmentEditing,
    /// `Collection`: §12.3.5's collections.
    Collection,
    /// `CollectionEditing`: editing them.
    CollectionEditing,
    /// `DigSigValidation`: validating signatures.
    DigSigValidation,
    /// `DigSig`: applying one.
    DigSig,
    /// `DigSigMDP`: §12.8.2.2.2's modification detection.
    DigSigMdp,
    /// `RichMedia`: §13.7.2's rich media annotations.
    RichMedia,
    /// `Geospatial2D`: §12.10's geospatial information in page content.
    Geospatial2D,
    /// `Geospatial3D`: the same in 3D annotations.
    Geospatial3D,
    /// `DPartInteract`: navigating §14.12's document part hierarchy.
    DPartInteract,
    /// `SeparationSimulation`: §10.8.3's separation simulation, "sometimes referred to as
    /// 'Overprint Preview'".
    SeparationSimulation,
    /// `Transitions`: §12.4.4's presentations.
    Transitions,
    /// `Encryption`: the specific encryption parameters the requirement's own `/Encrypt` states.
    Encryption,
    /// A registered type this reader does not know, kept by name.
    Other(String),
}

impl Kind {
    /// The name Table 275 gives this type.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::OcInteract => "OCInteract",
            Self::OcAutoStates => "OCAutoStates",
            Self::AcroFormInteract => "AcroFormInteract",
            Self::Navigation => "Navigation",
            Self::Markup => "Markup",
            Self::ThreeDMarkup => "3DMarkup",
            Self::Multimedia => "Multimedia",
            Self::U3d => "U3D",
            Self::Prc => "PRC",
            Self::Action => "Action",
            Self::EnableJavaScripts => "EnableJavaScripts",
            Self::Attachment => "Attachment",
            Self::AttachmentEditing => "AttachmentEditing",
            Self::Collection => "Collection",
            Self::CollectionEditing => "CollectionEditing",
            Self::DigSigValidation => "DigSigValidation",
            Self::DigSig => "DigSig",
            Self::DigSigMdp => "DigSigMDP",
            Self::RichMedia => "RichMedia",
            Self::Geospatial2D => "Geospatial2D",
            Self::Geospatial3D => "Geospatial3D",
            Self::DPartInteract => "DPartInteract",
            Self::SeparationSimulation => "SeparationSimulation",
            Self::Transitions => "Transitions",
            Self::Encryption => "Encryption",
            Self::Other(name) => name,
        }
    }

    /// Reads one of Table 275's names.
    fn read(name: &[u8]) -> Self {
        match name {
            b"OCInteract" => Self::OcInteract,
            b"OCAutoStates" => Self::OcAutoStates,
            b"AcroFormInteract" => Self::AcroFormInteract,
            b"Navigation" => Self::Navigation,
            b"Markup" => Self::Markup,
            b"3DMarkup" => Self::ThreeDMarkup,
            b"Multimedia" => Self::Multimedia,
            b"U3D" => Self::U3d,
            b"PRC" => Self::Prc,
            b"Action" => Self::Action,
            b"EnableJavaScripts" => Self::EnableJavaScripts,
            b"Attachment" => Self::Attachment,
            b"AttachmentEditing" => Self::AttachmentEditing,
            b"Collection" => Self::Collection,
            b"CollectionEditing" => Self::CollectionEditing,
            b"DigSigValidation" => Self::DigSigValidation,
            b"DigSig" => Self::DigSig,
            b"DigSigMDP" => Self::DigSigMdp,
            b"RichMedia" => Self::RichMedia,
            b"Geospatial2D" => Self::Geospatial2D,
            b"Geospatial3D" => Self::Geospatial3D,
            b"DPartInteract" => Self::DPartInteract,
            b"SeparationSimulation" => Self::SeparationSimulation,
            b"Transitions" => Self::Transitions,
            b"Encryption" => Self::Encryption,
            other => Self::Other(String::from_utf8_lossy(other).into_owned()),
        }
    }

    /// Whether this program meets the requirement, and what it can say about it if not.
    ///
    /// **A claim about this tree rather than about the standard**, which is why every arm names
    /// its reason and why the answer is a sentence rather than a boolean. It decays exactly as a
    /// ledger row does: a change that builds a capability an arm names has to come back and change
    /// that arm, and nothing fires when it does. So this method is read against the tree, not
    /// against §12.11.2's ledger row.
    ///
    /// `None` means met. The three shapes of "not met" are all here on purpose — a feature this
    /// project *excludes* (`CLAUDE.md`'s closed list), a feature that is a viewer's rather than a
    /// renderer's and is not built, and a feature nobody has written yet.
    ///
    /// **A reason names what is missing, never a clause as unread** — "§12.8 is unread" is a claim
    /// a later change makes false without noticing. Table 275's own wording is the discipline:
    /// several of its types say "in addition to the requirements of" another, so a reason has to
    /// name the *increment* rather than the whole.
    #[must_use]
    pub fn unmet(&self) -> Option<&'static str> {
        Some(match self {
            // Met: the pieces each of these three clauses names are all here — §8.11.4.4's
            // usage application dictionaries for the `View` event (ADR 0044), §12.5.6.5's
            // links with §12.3.3's outline and the three actions §12.11's own table lists
            // (ADR 0070), and §7.6's encryption at every revision and method (ADR 0031).
            //
            // `Encryption` is answered *by type* while Table 274's `/Encrypt` states "the
            // specific set of encryption parameters" the document needs, and that is sound
            // rather than lucky: §7.6.4.2 implements every `/V` and `/R` the standard defines,
            // and the one value refused is `/R` 5, which Table 21 itself calls "Shall not be
            // used". A parameter set outside that does not exist to be asked about.
            //
            // `OCInteract`: `Query::Layers` answers with §8.11.4.3's list and `Command::SetGroup`
            // switches one unless Table 99's `/Locked` forbids it, drawn in `viewer_ui::chrome`
            // (ADR 0143). `AcroFormInteract`: `ViewState::set_field` (ADR 0120), saved by §7.5.6's
            // incremental update (ADR 0121). `Attachment`: `Command::Extract` writes an embedded
            // file's decoded bytes with Table 45's checksum checked against them, and the sidebar
            // lists them (ADR 0145).
            //
            // **The claim is about the program this crate is part of and not about the crate**,
            // which is what makes it decay: the capability is two crates away in every one of
            // these three cases, and no compiler notices when it arrives.
            //
            // **`Collection` is met for the same reason** — ADR 0202's collection view is two
            // crates away.
            // Table 275 asks for two things and both are here: "displaying the embedded files
            // referenced from the document's collection dictionary (12.3.5, "Collections") along
            // with any associated metadata", which is `Query::Collection` and the columns
            // `viewer_ui::chrome` builds from Table 153's `/Schema` and each file's Table 46
            // collection item dictionary; and "that the user can extract or otherwise view the
            // contents of each item in the collection", which is `Command::Extract` — a
            // collection's items *are* the `/EmbeddedFiles` tree's entries, which is the key that
            // command takes.
            //
            // **`Transitions` is met too**, on Table 275's two halves: every one of Table 164's
            // twelve styles is drawn by `viewer_core::transition` — four of them at a quantity
            // this program chose and says so, which is the owner's ruling in `doc/questions/A72`
            // (ADR 1299) — and §12.6.4.15's `Trans` action is read and performed.
            //
            // **`SeparationSimulation` is met**, on Table 275's own words, "support for simulation
            // separations as described in 10.8": §10.8.3 is performed when a reader asks for it —
            // `ViewState`'s separation simulation (ADR 1228), and a requirement executed under a
            // control a host supplies is executed (`doc/questions/A100`) — and what the request
            // reaches is all four steps: a page naming a spot colourant is separated into a plane
            // per ink (ADR 1311), whatever its group composites in (ADR 1329), and drawn by
            // multiplying the planes' flat XYZ (ADR 1317); where a page's separation is given up
            // its report says so and one painting operation's colourants take the same steps (ADR
            // 1229). The GPU backend refuses a separated page by name and the CPU backend draws
            // it, which is the job `CLAUDE.md` keeps that backend for.
            //
            // **`EnableJavaScripts` is met**, on Table 275's words, "support for execution of
            // ECMAScripts appearing in ECMAScript actions and in the ECMAScript name tree for
            // document-level ECMAScripts": both are executed (`view::script_sites`, RFC 0008),
            // in the confined `pdf-script-worker` at the level the reader sets, which is `off`
            // until a host says otherwise (ADR 1616). A level the reader chose is the reader's
            // restriction on a capability the program has, as with `SeparationSimulation` above
            // (`doc/questions/A100`), and what a script may not reach — every call that leaves
            // the process — is an API Table 275 does not name (ADR 3666).
            Self::OcAutoStates
            | Self::Navigation
            | Self::Encryption
            | Self::OcInteract
            | Self::AcroFormInteract
            | Self::Attachment
            | Self::Collection
            | Self::Transitions
            | Self::SeparationSimulation
            | Self::EnableJavaScripts => return None,
            // **Each reason below says the part that is genuinely missing**, never a clause as
            // *unread*: that is the cheapest of `doc/todo/01`'s shapes to check and the one
            // nothing fires on.
            Self::Markup => {
                // Table 275 asks for "the creation, modification and deletion of markup
                // annotations (12.5.6.2, "Markup annotations") including text annotations". Table 171
                // marks more subtypes than `Edit` creates, and `Edit` changes where an annotation
                // stands and what it says, not its colour or its line.
                "notes, replies, free text, text markup and attached files are added, moved, resized, \
                 rewritten and deleted, but no line, shape, ink, stamp or caret is drawn, and the \
                 colour of an annotation in the file is not changed"
            }
            Self::AttachmentEditing => {
                // Table 275 asks for adding, for deleting, "as well as modification of attachment
                // attributes (e.g., name & description)", and `Edit::Attach` and `Edit::Detach` are
                // the first two.
                "attachments are added and deleted, but the name and the description of one in the \
                 file are not changed"
            }
            Self::CollectionEditing => {
                // Likewise "in addition to the requirements of the Collection value".
                "no collection editing: §12.3.5's collection is displayed, never added to or \
                 changed"
            }
            Self::Action => {
                // Table 275 subsumes `GoTo` and `URI` under `Navigation` and `Attachment`,
                // `SetOCGState` under `OCInteract`, and `JavaScript` under `EnableJavaScripts`,
                // leaving 16 of Table 201's 20 types. Eight are performed — `GoToE`, `GoToDp`,
                // `Thread`, `Hide`, `Named`, `ResetForm`, `ImportData` and `Trans` — and eight
                // are refused by name in `action::refused`.
                "eight of the sixteen §12.6.4 action types this requirement covers are performed \
                 and eight are refused by name"
            }
            Self::DPartInteract => {
                // Table 275 asks for two things. §12.6.4.5's `GoToDp` navigates to a part
                // (`document_part::first_page`, §14.12.4.1); the hierarchy is not displayed.
                "no document part panel: a GoToDp action navigates §14.12's parts, and the DPart \
                 hierarchy is not displayed"
            }
            // **Three types, three reasons.** One arm for all three would name the *whole* where
            // Table 275 words two of the three as increments — "[i]n addition to the validation
            // requirements of DigSigValidation" and "[i]n addition to the requirements of DigSig
            // and DigSigValidation" — and a signature *is* verified here, under the key in the
            // certificate the file itself carries (ADR 0229), which is what
            // `Authenticity::Verified` says.
            Self::DigSigValidation => {
                // "the validation of digital signatures (both document and certifying) that have
                // been applied to the PDF including the handling of supplied revocation
                // information". Two of ADR 0215's three questions are answered — the byte range
                // digest is recomputed, and the signature value verifies under the signer's own
                // certificate — and the third is what the word *validation* adds to them.
                // §12.8.3.3.2's supplied material is named where a file carries it and never
                // read, which is the same missing thing said about the same certificates.
                "no trust decision: a signature's digest and its value are both checked, and \
                 believing the signer's certificate — or the revocation information supplied \
                 beside it — needs a certificate store this program has not got"
            }
            Self::DigSig => {
                // "In addition to the validation requirements of DigSigValidation , this
                // specifies the requirements to support the application of a digital signature to
                // a document (also known as signing)." The increment is signing, and nothing here
                // signs: `CLAUDE.md` permits §7.5.6's incremental update for what a *user* adds,
                // and a signature is a key this program does not hold.
                "no signing: signatures are read and checked, and none is applied"
            }
            Self::DigSigMdp => {
                // "In addition to the requirements of DigSig and DigSigValidation , this also
                // requires support for modification detection analysis to determine if only
                // allowable modifications have been made." The increment is §12.8.2.2.2's, and
                // §12.8.2.2's ledger row records exactly it as what is left there: Table 257's
                // `/P` level is read and enforced against what a *reader* may do, and the
                // object-by-object comparison of the signed revision with the current one is not
                // performed.
                "no modification detection analysis: Table 257's /P level is read and enforced, \
                 and §12.8.2.2.2's comparison of the signed revision with the current one is not \
                 performed"
            }
            Self::Geospatial2D => {
                // "Requires support for processing provided geospatial information in the page
                // content and associated resources." A point in a `GEO` viewport, or in an image
                // or a form drawn with its own measure, is answered with a latitude and a
                // longitude (`crate::geospatial`, `viewer_core::located`) for a system stated in
                // ISO 19162's WKT. Two of Table 270's statements are not processed: a system
                // named by its `/EPSG` code alone, because no registry is carried, and a
                // projection or datum method outside those `geospatial::system` carries; each is
                // refused by name (`geospatial::Refusal`).
                "a geographic position is answered for a system stated in WKT; a system named \
                 by its EPSG code alone, or by a projection or datum method this program does \
                 not carry, is refused by name"
            }
            Self::Geospatial3D => {
                // "This type requires provision within the 3D Annotation, and also applies 3D
                // requirements to Geospatial information" — and rendering 3D artwork is on the
                // closed list of exclusions.
                "rendering 3D artwork is excluded by this project's scope, and with it the \
                 geospatial information 3D annotations carry"
            }
            Self::Multimedia => {
                // "Requires support for multimedia ( Screen ) annotations", and "[t]he support
                // that is required is for the general multimedia framework". Rendition actions are
                // performed, §13.2.2's viability is judged with `MH` and `BE` (ADR 1960), audio
                // is played (A946) and H.264 video in an MP4 file is played in the screen
                // annotation's rectangle (A1006); a media clip that is a form `XObject`, whose
                // "associated player is implicitly the interactive PDF processor" (Table 285), is
                // named and not presented.
                "the multimedia framework's renditions are judged and played, audio and H.264 \
                 video by this program; a media clip that is a form XObject is named and not \
                 presented"
            }
            Self::RichMedia => {
                // "Requires support for playing rich media annotations as specified in 13.7.2".
                // An annotation's assets are listed and saved as attachments (ADR 2399); its
                // configurations are not played.
                "rich media annotations are not played: their assets are listed and saved as \
                 attachments"
            }
            // On the closed list of exclusions in `CLAUDE.md`: the rendering of 3D artwork.
            Self::ThreeDMarkup | Self::U3d | Self::Prc => {
                "rendering 3D artwork is excluded by this project's scope"
            }
            Self::Other(_) => "a requirement type this reader does not recognise",
        })
    }
}

/// Reads §12.11's `/Requirements` array from the document catalog.
///
/// Empty for a document that states none, which is every one of the 974 corpus documents.
#[must_use]
pub fn read(document: &Document) -> Vec<Requirement> {
    let Ok(catalog) = document.catalog() else {
        return Vec::new();
    };
    let array = document.get_key(&catalog, "Requirements");
    let Some(items) = array.as_array() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items.iter().take(MAX_REQUIREMENTS) {
        let resolved = document.resolve(item);
        let Some(dict) = resolved.as_dict() else {
            continue;
        };
        // "(Required) The type of requirement that this dictionary describes": a dictionary
        // with no `/S` has not stated a requirement at all.
        let Some(kind) = document
            .get_key(dict, "S")
            .as_name()
            .map(|name| Kind::read(name.as_bytes()))
        else {
            continue;
        };
        out.push(Requirement {
            kind,
            version: version(document, dict),
            penalty: penalty(
                document,
                dict,
                item.as_reference()
                    .map_or(pdf_syntax::Site::WholeFile, pdf_syntax::Site::Object),
            ),
        });
    }
    out
}

/// Every requirement this program cannot meet, with the reason, in the document's own order.
///
/// A penalty of 0 is still listed: §12.11.3 says it means "although the document uses this
/// feature the need is optional", which is a statement about how much it matters and not about
/// whether it was met. [`penalty_total`] is what weighs them.
#[must_use]
pub fn unmet(document: &Document) -> Vec<(Requirement, &'static str)> {
    read(document)
        .into_iter()
        .filter_map(|requirement| {
            requirement
                .unmet()
                .map(|reason| (requirement.clone(), reason))
        })
        .collect()
}

/// The total §12.11.3 states a threshold on, over the requirements this program cannot meet.
///
/// # The computation, and the two clauses it is split across
///
/// The consequence is §12.11.6's, and it defines no arithmetic of its own:
///
/// > If requirements cannot be met, as determined by the computation of the penalty value as
/// > described in 12.11.3, "Requirement penalty values", then the processing of the document
/// > shall not continue.
///
/// The arithmetic it points at is one sentence, the last of §12.11.3:
///
/// > In the situation where the penalty values are being used to evaluate the presentation of
/// > the base PDF document, and there exist no other alternates, if the penalty value exceeds
/// > 100 then the PDF processor should not attempt to display or process the document.
///
/// # Why the sum, and why over the unmet ones only
///
/// Two sentences fix both halves, and neither is an inference this crate made up.
///
/// A *sum* rather than any single entry, because Table 273 bounds each entry at "between 0 and
/// 100 (inclusive)" — so a threshold on one entry could never fire and the sentence above would
/// be dead text — while the paragraph before it says the values contribute "to the total penalty
/// points". The threshold sentence is the case that paragraph leaves over: no alternates, so the
/// total has nothing to be weighed against except the number 100.
///
/// Over the *unmet* ones, because Table 273 says what a penalty is the penalty for: "the penalty
/// value to be applied when this requirement cannot be met by a PDF processor". A requirement
/// this program meets costs nothing, whatever the file priced it at.
///
/// # What is done with it
///
/// Nothing, here. It is reported beside the requirements it totals, and what §12.11.6 asks a
/// processor to do about it is a level a reader sets — `crate::restriction::Operation::Process`,
/// which `crate::restriction::asserted` answers from this function. See this module's own header.
///
/// Zero for the 974 corpus documents, every one of which states no `/Requirements` array at all.
#[must_use]
pub fn penalty_total(document: &Document) -> u32 {
    // Each penalty is a `u8` and [`MAX_REQUIREMENTS`] bounds the count, so the sum is under
    // 26 000 and the widening is what makes the addition exact rather than saturating.
    unmet(document)
        .iter()
        .map(|(requirement, _)| u32::from(requirement.penalty))
        .sum()
}

/// The names of the document-level scripts §12.11.5 disables: every `/Script` of a `JS`
/// alternative requirement handler, under a requirement whose `/S` this processor can check.
///
/// §12.11.1's Table 273 states the condition under `/RH`, and what follows from it:
///
/// > Each dictionary identifies a requirement handler that shall be disabled (not invoked) if the
/// > interactive PDF processor can check the requirement specified in the S entry (whether or not
/// > it can satisfy that requirement).
///
/// and §12.11.5's Table 276 the handler, under `/Script`:
///
/// > If the PDF processor understands the parent document requirements dictionary and can verify
/// > the requirement specified in that dictionary, it shall disable execution of the requirement
/// > handler identified in this dictionary.
///
/// **This processor checks every type Table 275 names**: [`Kind::unmet`] answers each of the
/// twenty-five, met or not, so a handler under any of them is disabled. A type outside the table,
/// [`Kind::Other`], is one this reader cannot check, and its handler stays the document's to run —
/// it is the case the handler exists for. A handler dictionary of `/S /NoOp` names no script, and
/// one of any other type is passed over, as the clause's last sentence has it:
///
/// > If an alternative requirement handler dictionary has an S entry with an unrecognised type, it
/// > shall be ignored.
///
/// The name is the text string §7.9.2.2 decodes, the same decoding a name tree's key gets where
/// the scripts are run, so that a handler is matched by what both say rather than by their bytes.
/// ADR 1923.
#[must_use]
pub fn disabled_handlers(document: &Document) -> BTreeSet<String> {
    let Ok(catalog) = document.catalog() else {
        return BTreeSet::new();
    };
    let array = document.get_key(&catalog, "Requirements");
    let Some(items) = array.as_array() else {
        return BTreeSet::new();
    };
    let mut disabled = BTreeSet::new();
    for item in items.iter().take(MAX_REQUIREMENTS) {
        let resolved = document.resolve(item);
        let Some(requirement) = resolved.as_dict() else {
            continue;
        };
        let checked = document
            .get_key(requirement, "S")
            .as_name()
            .is_some_and(|name| !matches!(Kind::read(name.as_bytes()), Kind::Other(_)));
        if !checked {
            continue;
        }
        let handlers = document.get_key(requirement, "RH");
        let listed: Vec<Object> = match &handlers {
            Object::Array(items) => items.iter().take(MAX_REQUIREMENTS).cloned().collect(),
            Object::Dictionary(_) => vec![handlers.clone()],
            _ => Vec::new(),
        };
        for handler in &listed {
            let resolved = document.resolve(handler);
            let Some(handler) = resolved.as_dict() else {
                continue;
            };
            let is_script = document
                .get_key(handler, "S")
                .as_name()
                .is_some_and(|name| name.as_bytes() == b"JS");
            if !is_script {
                continue;
            }
            if let Some(name) = document.get_key(handler, "Script").as_string() {
                disabled.insert(pdf_syntax::text_string(name));
            }
        }
    }
    disabled
}

/// The number §12.11.3's threshold is stated against: "if the penalty value exceeds 100".
pub const PENALTY_LIMIT: u32 = 100;

/// Table 273's `/V`, in the name form §12.11.4 defines.
fn version(document: &Document, dict: &Dictionary) -> Option<String> {
    match document.get_key(dict, "V") {
        Object::Name(name) => Some(String::from_utf8_lossy(name.as_bytes()).into_owned()),
        // "An extensions dictionary that specifies a vendor-specific extension to a PDF
        // version": a version this reader cannot compare against anything, since the extension
        // is the developer's. The prefix it names is the useful part.
        Object::Dictionary(inner) => inner
            .iter()
            .find(|(key, _)| key.as_bytes() != b"Type")
            .map(|(key, _)| String::from_utf8_lossy(key.as_bytes()).into_owned()),
        _ => None,
    }
}

/// Table 273's `/Penalty`: "An integer value that shall be between 0 and 100 (inclusive)" whose
/// "Default value is 100". One past the range is read as its nearer end, and one of another type
/// as the default, each logged at the requirement (`REQUIREMENT_ENTRY_UNUSABLE`).
fn penalty(document: &Document, dict: &Dictionary, at: pdf_syntax::Site) -> u8 {
    let stated = document.read_as_integer(document.get_key(dict, "Penalty"), at);
    let (read, usable) = match stated {
        Object::Null => return 100,
        Object::Integer(value) => (value.clamp(0, 100), (0..=100).contains(&value)),
        _ => (100, false),
    };
    if !usable {
        document.record_repair(&crate::repair::REQUIREMENT_ENTRY_UNUSABLE, at);
    }
    // not a repair: `read` is within 0 to 100 on every arm above, so the conversion cannot fail.
    u8::try_from(read).unwrap_or(100)
}

/// §7.12's extensions dictionary: the developer extensions a document was written against.
///
/// Keyed by the registered prefix name — `/ADBE` for Adobe's, `/ISO_` for ISO's — because that
/// is what §7.12.1 makes the key: "\[t]he remaining keys shall be names consisting of registered
/// prefix names of the developer extensions used". A prefix may name several extensions, which
/// is PDF 2.0's array form and is why the value is a list.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Extensions {
    /// The developer extensions, by registered prefix.
    pub by_prefix: BTreeMap<String, Vec<DeveloperExtension>>,
}

/// One developer extensions dictionary. Table 49.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeveloperExtension {
    /// `/BaseVersion`: "\[t]he name of the PDF version to which this extension applies".
    ///
    /// A name, and compared as one: §7.12.4's NOTE says "\[t]he value of `BaseVersion` is not to
    /// be interpreted as a real number but as two integers with a PERIOD (2Eh) between them".
    pub base_version: String,
    /// `/ExtensionLevel`: "\[a]n integer defined by the developer to denote the extension being
    /// used", which §7.12.5 says increases over time within one base version.
    pub level: i64,
    /// `/URL`: where the developer documents the extension.
    pub url: Option<String>,
    /// `/ExtensionRevision`: PDF 2.0's optional further revision information.
    pub revision: Option<String>,
}

impl Extensions {
    /// Reads the catalog's `/Extensions`.
    ///
    /// Every part of this is a direct object by §7.12.1 — "this information shall be nested
    /// directly within the catalog dictionary with no indirect objects used" — and each is
    /// resolved anyway, because a file that writes an indirect reference has broken a rule that
    /// costs a reader nothing to survive.
    ///
    /// 9 of the 974 corpus documents state one, all of them `/ADBE`.
    #[must_use]
    pub fn read(document: &Document) -> Self {
        let Ok(catalog) = document.catalog() else {
            return Self::default();
        };
        let extensions = document.get_key(&catalog, "Extensions");
        let Some(dict) = extensions.as_dict() else {
            return Self::default();
        };
        let mut by_prefix: BTreeMap<String, Vec<DeveloperExtension>> = BTreeMap::new();
        for (key, value) in dict.iter() {
            if key.as_bytes() == b"Type" {
                continue;
            }
            let prefix = String::from_utf8_lossy(key.as_bytes()).into_owned();
            let mut read_one = |object: &Object| {
                if let Some(inner) = document.resolve(object).as_dict()
                    && let Some(extension) = DeveloperExtension::read(document, inner)
                {
                    by_prefix.entry(prefix.clone()).or_default().push(extension);
                }
            };
            match document.resolve(value) {
                // PDF 2.0's array form: several extensions under one prefix.
                Object::Array(items) => {
                    for item in items.iter().take(MAX_REQUIREMENTS) {
                        read_one(item);
                    }
                }
                other => read_one(&other),
            }
        }
        Self { by_prefix }
    }

    /// Whether the document states any extension at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_prefix.is_empty()
    }
}

impl DeveloperExtension {
    /// Reads Table 49, or `None` where either required entry is missing.
    ///
    /// Both `/BaseVersion` and `/ExtensionLevel` are required, and together they are the whole
    /// statement: an extension dictionary without them names no extension, and a reader that
    /// invented a level would be claiming to know which of a developer's extensions this is.
    ///
    /// **`/URL` is required too since Errata Collection 3** — Issue #732, `/State` `Review`
    /// `Accepted`, which replaces Table 49's "Optional; PDF 2.0; shall be a direct object if
    /// present" with "Required" and adds that the URL "should be unique for each extension".
    /// `doc/md/` still shows it optional (ADR 0252, ADR 0253). It is **deliberately not** made a
    /// third condition here, and the asymmetry with the other two is the argument: the first two
    /// are the extension's identity, so a dictionary missing one has said nothing this reader can
    /// report; the URL is where a human goes to read about it, so a dictionary missing it has
    /// still said which extension is in the file. Refusing it would lose that for a `shall` whose
    /// whole force is on the producer. The fixture at the foot of this module writes an extension
    /// with no `/URL` for exactly this case, and it is now a malformed file rather than a sparse
    /// one.
    fn read(document: &Document, dict: &Dictionary) -> Option<Self> {
        let base = document.get_key(dict, "BaseVersion");
        let base_version = String::from_utf8_lossy(base.as_name()?.as_bytes()).into_owned();
        let level = document.integer_key(dict, "ExtensionLevel")?;
        Some(Self {
            base_version,
            level,
            url: match document.get_key(dict, "URL") {
                Object::String(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
                _ => None,
            },
            revision: match document.get_key(dict, "ExtensionRevision") {
                Object::String(bytes) => Some(pdf_syntax::text_string(&bytes)),
                _ => None,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Extensions, Kind, disabled_handlers, penalty_total, read, unmet};
    use pdf_syntax::Document;

    fn document(catalog: &str) -> Document {
        use std::fmt::Write as _;
        let mut out = String::from("%PDF-2.0\n");
        let mut offsets = Vec::new();
        for (index, body) in [catalog, "<< /Type /Pages /Count 0 /Kids [] >>"]
            .iter()
            .enumerate()
        {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
        }
        let xref_at = out.len();
        let _ = write!(out, "xref\n0 3\n0000000000 65535 f \n");
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size 3 /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
        );
        Document::open(out.into_bytes()).expect("a valid file")
    }

    /// Table 273's entries, with the defaults the clause states.
    #[test]
    fn a_requirement_states_a_type_a_version_and_a_penalty() {
        let doc = document(
            "<< /Type /Catalog /Pages 2 0 R /Requirements [ \
             << /Type /Requirement /S /EnableJavaScripts /Penalty 100 >> \
             << /S /U3D /V /1.0.0 >> \
             << /S /Navigation /Penalty 0 >> \
             << /S /Reticulation >> \
             << /Type /Requirement >> ] >>",
        );
        let requirements = read(&doc);
        assert_eq!(
            requirements.len(),
            4,
            "the dictionary with no /S states no requirement: {requirements:?}"
        );
        assert_eq!(
            requirements.first().map(|r| r.kind.clone()),
            Some(Kind::EnableJavaScripts)
        );
        assert_eq!(
            requirements.get(1).and_then(|r| r.version.clone()),
            Some("1.0.0".to_owned()),
            "kept as the name the file wrote, per §12.11.4's NOTE"
        );
        assert_eq!(
            requirements.get(1).map(|r| r.penalty),
            Some(100),
            "Table 273's default"
        );
        assert_eq!(requirements.get(2).map(|r| r.penalty), Some(0));
        assert_eq!(
            requirements.get(3).map(|r| r.kind.clone()),
            Some(Kind::Other("Reticulation".to_owned())),
            "a type outside Table 275 is kept by name, because the table is open"
        );
    }

    /// What this program cannot meet is named, and what it can is not.
    ///
    /// `Navigation`, `AcroFormInteract`, `EnableJavaScripts` and `SeparationSimulation` are met —
    /// links, outlines and the three actions the clause names, a field a person can type into and
    /// save (`ViewState::set_field`, ADR 0120), document scripts run at the reader's level (ADR
    /// 3666) — and `Markup` and `U3D` are not, for the two different reasons the strings say: a
    /// verb not built, and an exclusion.
    #[test]
    fn the_requirements_this_program_cannot_meet_are_named() {
        let doc = document(
            "<< /Type /Catalog /Pages 2 0 R /Requirements [ \
             << /S /Navigation >> << /S /EnableJavaScripts >> << /S /AcroFormInteract >> \
             << /S /Markup >> << /S /SeparationSimulation >> << /S /U3D >> ] >>",
        );
        let unmet = unmet(&doc);
        let kinds: Vec<&str> = unmet.iter().map(|(r, _)| r.kind.as_str()).collect();
        assert_eq!(kinds, vec!["Markup", "U3D"]);
        assert!(
            unmet
                .last()
                .is_some_and(|(_, reason)| reason.contains("excluded by this project's scope")),
            "an exclusion says so: {unmet:?}"
        );
    }

    /// §12.11.3's threshold, over the total §12.11.6 asks a processor to compute.
    ///
    /// The fixture prices four requirements and this program meets two of them, so the two that
    /// decide the total are `Multimedia` at 60 and `Markup` at 55. Three things are
    /// pinned at once and each is a sentence of the clause rather than a convenience:
    ///
    /// - the total is a **sum**, so 115 rather than 60 — Table 273 bounds one entry at 100 and
    ///   §12.11.3 speaks of "the total penalty points";
    /// - it is over the **unmet** ones, so `Navigation`'s 100 and `Collection`'s 100 are not in
    ///   it even though the file priced them highest — Table 273 makes a penalty "the penalty
    ///   value to be applied when this requirement cannot be met";
    /// - and 115 **exceeds** [`PENALTY_LIMIT`], which is the one condition §12.11.3 states.
    ///
    /// The second document is the same file with the two unpriced, which takes Table 273's
    /// default of 100 each and lands on 200 — the case a producer creates by saying nothing.
    #[test]
    fn the_penalty_total_sums_the_requirements_this_program_cannot_meet() {
        let doc = document(
            "<< /Type /Catalog /Pages 2 0 R /Requirements [ \
             << /S /Navigation /Penalty 100 >> << /S /Multimedia /Penalty 60 >> \
             << /S /Collection /Penalty 100 >> << /S /Markup /Penalty 55 >> ] >>",
        );
        assert_eq!(penalty_total(&doc), 115);
        assert!(penalty_total(&doc) > super::PENALTY_LIMIT);

        let defaulted = document(
            "<< /Type /Catalog /Pages 2 0 R /Requirements [ \
             << /S /Navigation /Penalty 100 >> << /S /Multimedia >> \
             << /S /Collection /Penalty 100 >> << /S /Markup >> ] >>",
        );
        assert_eq!(
            penalty_total(&defaulted),
            200,
            "Table 273's default is 100, so an unpriced requirement is priced at the maximum"
        );

        // The other side of the threshold, so that "exceeds" is not asserted by a test that
        // could not have seen a document under it: one unmet requirement at 100 is *not* over.
        let met = document(
            "<< /Type /Catalog /Pages 2 0 R /Requirements [ \
             << /S /Navigation /Penalty 100 >> << /S /Markup /Penalty 100 >> ] >>",
        );
        assert_eq!(penalty_total(&met), 100);
        assert!(penalty_total(&met) <= super::PENALTY_LIMIT);

        // And a document that states no requirements at all owes nothing, which is every one of
        // the 974.
        let none = document("<< /Type /Catalog /Pages 2 0 R >>");
        assert_eq!(penalty_total(&none), 0);
    }

    /// A collection this program displays and can extract from is a requirement it meets.
    ///
    /// Table 275's `Collection` states two conditions and both are answered two crates away:
    /// "displaying the embedded files referenced from the document's collection dictionary
    /// (12.3.5, "Collections") along with any associated metadata" is `Query::Collection` drawn
    /// by `viewer_ui::chrome` (ADR 0202), and "that the user can extract or otherwise view the
    /// contents of each item in the collection" is `Command::Extract`, whose key is the
    /// `/EmbeddedFiles` name a collection's items are filed under.
    ///
    /// `CollectionEditing` is *not* met, and the pair is what this test is for: Table 275 words
    /// the second as "[i]n addition to the requirements of the Collection value", so the two
    /// answers must differ and the second's reason must name the increment rather than repeat
    /// the first, and a collection view exists (ADR 0202).
    #[test]
    fn a_collection_is_met_and_editing_one_is_not() {
        let doc = document(
            "<< /Type /Catalog /Pages 2 0 R /Requirements [ \
             << /S /Collection >> << /S /CollectionEditing >> ] >>",
        );
        let unmet = unmet(&doc);
        let kinds: Vec<&str> = unmet.iter().map(|(r, _)| r.kind.as_str()).collect();
        assert_eq!(kinds, vec!["CollectionEditing"]);
        assert!(
            unmet
                .first()
                .is_some_and(|(_, reason)| reason.contains("never added to or changed")),
            "the reason names the increment the type asks for: {unmet:?}"
        );
    }

    /// Table 275's three signature types state three increments, so they give three reasons.
    ///
    /// Table 275 words `DigSig` and `DigSigMDP` as strict additions to `DigSigValidation` — "[i]n
    /// addition to the validation requirements of `DigSigValidation`" and "[i]n addition to the
    /// requirements of `DigSig` and `DigSigValidation`". A single sentence for three types cannot
    /// name three increments, which is what the doc comment on [`Kind::unmet`] asks of a reason;
    /// and a signature's value *is* verified here (ADR 0229). This is the pair test
    /// [`a_collection_is_met_and_editing_one_is_not`] is, over a triple.
    #[test]
    fn the_three_signature_requirements_name_three_different_increments() {
        let doc = document(
            "<< /Type /Catalog /Pages 2 0 R /Requirements [ \
             << /S /DigSigValidation >> << /S /DigSig >> << /S /DigSigMDP >> ] >>",
        );
        let unmet = unmet(&doc);
        let reasons: Vec<&str> = unmet.iter().map(|(_, reason)| *reason).collect();
        assert_eq!(reasons.len(), 3, "none of the three is met: {unmet:?}");
        let distinct: std::collections::BTreeSet<&str> = reasons.iter().copied().collect();
        assert_eq!(
            distinct.len(),
            3,
            "each increment is named by its own sentence: {reasons:?}"
        );
        assert!(
            reasons
                .first()
                .is_some_and(|r| r.contains("trust decision")),
            "validation is missing the trust decision and nothing else: {reasons:?}"
        );
        assert!(
            reasons.get(1).is_some_and(|r| r.contains("no signing")),
            "DigSig's increment is signing: {reasons:?}"
        );
        assert!(
            reasons
                .get(2)
                .is_some_and(|r| r.contains("§12.8.2.2.2's comparison")),
            "DigSigMDP's increment is §12.8.2.2.2's analysis: {reasons:?}"
        );
        // This program *does* verify a signature value under the certificate the file carries,
        // so no reason here may say it does not.
        for reason in &reasons {
            assert!(
                !reason.contains("no signature validation"),
                "a signature's value is verified here: {reason}"
            );
        }
    }

    /// Table 275's two editing requirements ask for more than this program does, and each reason names
    /// that part alone: a sentence that denied what `Edit` does would tell a person their document asks
    /// for more than it does.
    #[test]
    fn an_editing_requirement_names_only_what_is_missing() {
        let markup = Kind::Markup.unmet().expect("no shape is drawn");
        assert!(markup.contains("deleted") && markup.contains("no line, shape"));
        let attachments = Kind::AttachmentEditing.unmet().expect("no renaming");
        assert!(attachments.contains("added and deleted") && attachments.contains("the name"));
    }

    /// No reason says a clause is unread, because that is the claim that decays.
    ///
    /// "§12.8 is unread" would be false with §12.8 read, "§12.10 is unread" false with every
    /// dictionary of it read, "§14.12 is unread" false with `GoToDp` navigating parts. A reason
    /// that names a *clause* as absent is a claim about the tree that no compiler and no gate
    /// watches; a reason that names the missing *capability* stays true until that capability
    /// arrives.
    #[test]
    fn no_reason_claims_a_clause_is_unread() {
        for kind in [
            Kind::Markup,
            Kind::AttachmentEditing,
            Kind::Collection,
            Kind::CollectionEditing,
            Kind::Action,
            Kind::Transitions,
            Kind::DPartInteract,
            Kind::DigSigValidation,
            Kind::DigSig,
            Kind::DigSigMdp,
            Kind::Geospatial2D,
            Kind::Geospatial3D,
            Kind::SeparationSimulation,
            Kind::EnableJavaScripts,
            Kind::Multimedia,
            Kind::RichMedia,
            Kind::ThreeDMarkup,
            Kind::U3d,
            Kind::Prc,
            Kind::Other("Reticulation".to_owned()),
        ] {
            let Some(reason) = kind.unmet() else { continue };
            assert!(
                !reason.contains("is unread") && !reason.contains("are unread"),
                "{}: a reason names what is missing, not a clause as unread — {reason}",
                kind.as_str()
            );
        }
    }

    /// §7.12's own EXAMPLE 3: both the dictionary form and PDF 2.0's array form.
    ///
    /// > /Extensions << /Type /Extensions /ISO_ [ … ] /GLGR << … >> >>
    ///
    /// Two prefixes, one of which states two extensions, and `/Type` is not a prefix.
    #[test]
    fn extensions_are_read_under_their_registered_prefixes() {
        let doc = document(
            "<< /Type /Catalog /Pages 2 0 R /Extensions << /Type /Extensions \
             /ISO_ [ << /Type /DeveloperExtensions /BaseVersion /2.0 /ExtensionLevel 24064 \
             /URL (https://www.iso.org/standard/77686.html) >> \
             << /Type /DeveloperExtensions /BaseVersion /2.0 /ExtensionLevel 24654 >> ] \
             /GLGR << /BaseVersion /1.7 /ExtensionLevel 1002 >> >> >>",
        );
        let extensions = Extensions::read(&doc);
        assert_eq!(extensions.by_prefix.len(), 2, "{extensions:?}");
        let iso = extensions.by_prefix.get("ISO_").expect("the ISO_ prefix");
        assert_eq!(iso.len(), 2);
        assert_eq!(iso.first().map(|e| e.level), Some(24064));
        assert_eq!(
            iso.first().and_then(|e| e.url.clone()),
            Some("https://www.iso.org/standard/77686.html".to_owned())
        );
        assert_eq!(
            iso.get(1).map(|e| e.base_version.clone()),
            Some("2.0".to_owned())
        );
        assert_eq!(
            extensions
                .by_prefix
                .get("GLGR")
                .and_then(|entries| entries.first())
                .map(|e| e.level),
            Some(1002)
        );
    }

    /// An extension missing either required entry names no extension.
    #[test]
    fn an_extension_without_a_level_is_not_read() {
        let doc = document(
            "<< /Type /Catalog /Pages 2 0 R /Extensions << /ADBE << /BaseVersion /1.7 >> >> >>",
        );
        assert!(Extensions::read(&doc).is_empty());
    }

    /// Table 273's `/RH` and Table 276: a `JS` handler under a type this processor checks is
    /// disabled, as one dictionary or in an array; under a type outside Table 275 it is not, and a
    /// `NoOp` handler or one of an unrecognised type names nothing to disable.
    #[test]
    fn a_handler_is_disabled_where_its_requirement_is_one_this_processor_checks() {
        let doc = document(
            "<< /Type /Catalog /Pages 2 0 R /Requirements [ \
             << /S /EnableJavaScripts /RH << /Type /ReqHandler /S /JS /Script (checkScripts) >> >> \
             << /S /U3D /RH [ << /S /NoOp >> << /S /JS /Script <FEFF003300640043006800650063006B> >> \
                             << /S /Shell /Script (unrecognised) >> ] >> \
             << /S /Reticulation /RH << /S /JS /Script (vendorCheck) >> >> ] >>",
        );
        let disabled: Vec<String> = disabled_handlers(&doc).into_iter().collect();
        assert_eq!(
            disabled,
            ["3dCheck", "checkScripts"],
            "a UTF-16 name decodes as a name tree's key does, and the vendor type's handler is kept"
        );
    }
}
