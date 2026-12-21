//! The host object model's refused members, by name: RFC 0008 section 4.3's Tier 2 with each row's
//! reason, what section 4.2 admits to Tier 1 that this program refuses with a reason of its own, and
//! what section 4.2 admits that this bridge does not yet carry.
//!
//! Data, so that a test can walk it and a later round can move a member from one list to the
//! bridge by deleting one line here. Each member throws a `NotAllowedError` naming it (ADR 1591),
//! where a script meets it: a method when it is called, so that `typeof` answers what the reference
//! has the member be, and a property when it is read ([`Member`], ADR 1957). A member in neither
//! list and not carried is simply not there, which is how the reference's surface ends — and
//! [`ABSENT`] names the one member the reference itself has not there in the form this processor
//! presents, so that no later reading lists it as a refusal again (ADR 1989).

/// The object a member is a property of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Holder {
    /// The document, `this` in a field script — the global object here, so `getField` and
    /// `this.getField` are one property.
    Doc,
    /// `app`.
    App,
    /// `event`.
    Event,
    /// A `Field`: `event.target`, and what `this.getField` answers.
    Field,
    /// `util`.
    Util,
    /// `console`.
    Console,
    /// A name of the global scope that is an object of its own: `Net`, `color`.
    Global,
    /// `global`, the document's own store of values (ADR 1626).
    Store,
    /// An `OCG`, what `this.getOCGs` answers.
    Layer,
    /// A `Bookmark`, what `this.bookmarkRoot` answers.
    Bookmark,
}

impl Holder {
    /// How a script spells the holder in front of a member, `app.` or `this.`; empty for
    /// [`Holder::Global`], whose members are names on their own.
    #[must_use]
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Doc => "this.",
            Self::App => "app.",
            Self::Event => "event.",
            Self::Field => "Field.",
            Self::Util => "util.",
            Self::Console => "console.",
            Self::Global => "",
            Self::Store => "global.",
            Self::Layer => "OCG.",
            Self::Bookmark => "Bookmark.",
        }
    }
}

/// What a refused member is in Adobe's reference: a method a script calls, or a property it reads.
///
/// **Where the refusal is met follows from it** (ADR 1957). A method is a function whose call
/// throws, so a script that asks `typeof print` before calling it — Emscripten's runtime does —
/// is told a function, as the reference's surface would tell it, and is refused only when it
/// calls; a property throws on read, because reading it *is* the use. Both throw on a write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Member {
    /// A function the holder has: refused when called.
    Method,
    /// A value the holder has, an object among them: refused when read.
    Property,
}

/// One row of RFC 0008 section 4.3's table: members excluded for one reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Excluded {
    /// The object the members are properties of.
    pub holder: Holder,
    /// The members.
    pub members: &'static [&'static str],
    /// What every member of the row is in the reference.
    pub kind: Member,
    /// The table's reason, as the clause after "because it".
    pub reason: &'static str,
}

/// RFC 0008 section 4.3's Tier 2, row by row.
pub const EXCLUDED: &[Excluded] = &[
    Excluded {
        holder: Holder::Global,
        members: &["Net", "SOAP"],
        kind: Member::Property,
        reason: "leaves the process: the confined worker has no network, and the host makes no \
                 transmission a person did not see",
    },
    Excluded {
        holder: Holder::Field,
        members: &["browseForFileToSubmit", "buttonImportIcon"],
        kind: Member::Method,
        reason: "opens a file chooser, which is a person's act",
    },
    Excluded {
        holder: Holder::Doc,
        members: &[
            "saveAs",
            "exportDataObject",
            "importDataObject",
            "createDataObject",
            "getDataObjectContents",
            "exportAsFDF",
            "exportAsXFDF",
            "exportAsText",
            "importAnFDF",
            "importAnXFDF",
            "importTextData",
            "importXFAData",
            "exportXFAData",
        ],
        kind: Member::Method,
        reason: "reaches the filesystem, which the confined worker does not have",
    },
    Excluded {
        holder: Holder::App,
        members: &["browseForDoc", "getPath"],
        kind: Member::Method,
        reason: "reaches the filesystem, which the confined worker does not have",
    },
    Excluded {
        holder: Holder::Util,
        members: &["readFileIntoStream"],
        kind: Member::Method,
        reason: "reaches the filesystem, which the confined worker does not have",
    },
    Excluded {
        holder: Holder::App,
        members: &["openDoc", "newDoc", "newFDF", "openFDF"],
        kind: Member::Method,
        reason: "reaches other documents in the window, which one document's script may not",
    },
    Excluded {
        holder: Holder::Doc,
        members: &["closeDoc"],
        kind: Member::Method,
        reason: "reaches other documents in the window, which one document's script may not",
    },
    Excluded {
        holder: Holder::Doc,
        members: &["print", "getPrintParams"],
        kind: Member::Method,
        reason: "prints, which `doc/questions/A193` keeps in Tier 2 with every call that leaves \
                 the process: a printer is another program (ADR 3991)",
    },
    Excluded {
        holder: Holder::Doc,
        members: &["mailDoc", "mailForm"],
        kind: Member::Method,
        reason: "starts a mail program, which nothing here starts",
    },
    Excluded {
        holder: Holder::App,
        members: &["mailMsg", "mailGetAddrs"],
        kind: Member::Method,
        reason: "starts a mail program, which nothing here starts",
    },
    Excluded {
        holder: Holder::App,
        members: &[
            "execMenuItem",
            "addMenuItem",
            "addSubMenu",
            "hideMenuItem",
            "addToolButton",
            "removeToolButton",
            "hideToolbarButton",
            "popUpMenu",
            "popUpMenuEx",
            "execDialog",
        ],
        kind: Member::Method,
        reason: "draws or drives the application's own chrome, which a document does not",
    },
    // Adobe's "FullScreen" page makes `app.fs` the application's full-screen preferences, and RFC
    // 0008 section 4.2 admits no member of it to `app`; the document's own request for full screen
    // is the catalog's `/PageMode`, which the host reads (ADR 1665).
    Excluded {
        holder: Holder::App,
        members: &["fs"],
        kind: Member::Property,
        reason: "sets the application's full-screen preferences, which a document does not; a \
                 document asks for full-screen mode through its catalog's /PageMode",
    },
    Excluded {
        holder: Holder::App,
        members: &[
            "trustedFunction",
            "trustPropagatorFunction",
            "beginPriv",
            "endPriv",
        ],
        kind: Member::Method,
        reason: "enters a privileged context, which a document's events do not have",
    },
    Excluded {
        holder: Holder::Global,
        members: &["Collab", "security", "SecurityHandler", "identity"],
        kind: Member::Property,
        reason: "reaches collaboration servers, credentials, the reader's identity or \
                 cryptography the document steers",
    },
    Excluded {
        holder: Holder::Doc,
        members: &["encryptUsingPolicy"],
        kind: Member::Method,
        reason: "reaches collaboration servers, credentials, the reader's identity or \
                 cryptography the document steers",
    },
    Excluded {
        holder: Holder::Field,
        members: &[
            "signatureSign",
            "signatureValidate",
            "signatureInfo",
            "signatureGetSeedValue",
            "signatureSetSeedValue",
            "signatureGetModifications",
            "setLock",
            "getLock",
        ],
        kind: Member::Method,
        reason: "reaches collaboration servers, credentials, the reader's identity or \
                 cryptography the document steers",
    },
    Excluded {
        holder: Holder::Doc,
        members: &[
            "addScript",
            "removeScript",
            "addField",
            "removeField",
            "addAnnot",
            "addLink",
            "insertPages",
            "deletePages",
            "replacePages",
            "extractPages",
            "flattenPages",
            "spawnPageFromTemplate",
            "addWatermarkFromFile",
            "addWatermarkFromText",
            "setPageAction",
            "setAction",
        ],
        kind: Member::Method,
        reason: "changes the document's structure or invents marks, and the document is \
                 immutable",
    },
    Excluded {
        holder: Holder::Field,
        members: &["setAction"],
        kind: Member::Method,
        reason: "changes the document's structure or invents marks, and the document is \
                 immutable",
    },
    Excluded {
        holder: Holder::Store,
        members: &["setPersistent", "subscribe"],
        kind: Member::Method,
        reason: "carries a value across documents and sessions, which is a channel between files",
    },
    Excluded {
        holder: Holder::Layer,
        members: &["setAction", "setIntent"],
        kind: Member::Method,
        reason: "changes the document's structure or invents marks, and the document is \
                 immutable",
    },
    Excluded {
        holder: Holder::Bookmark,
        members: &["createChild", "insertChild", "remove", "setAction"],
        kind: Member::Method,
        reason: "changes the document's structure or invents marks, and the document is \
                 immutable",
    },
    Excluded {
        holder: Holder::Doc,
        members: &["media"],
        kind: Member::Property,
        reason: "is multimedia, which clause 13's exclusion keeps out",
    },
    Excluded {
        holder: Holder::App,
        members: &["media"],
        kind: Member::Property,
        reason: "is multimedia, which clause 13's exclusion keeps out",
    },
    Excluded {
        holder: Holder::Global,
        members: &["XFA"],
        kind: Member::Property,
        reason: "is XFA's script model, which the JavaScript exclusion keeps out (XFA under \
                 Annex K, A286)",
    },
    Excluded {
        holder: Holder::Doc,
        members: &["dynamicXFAForm"],
        kind: Member::Property,
        reason: "is XFA's script model, which the JavaScript exclusion keeps out (XFA under \
                 Annex K, A286)",
    },
];

/// What RFC 0008 section 4.2 admits to Tier 1, or `A193`'s rule brings into it, and this program
/// refuses by name, each row with the reason, as the clause after "because it" (ADRs 1724, 1725).
///
/// Not Tier 2 — the RFC admits each — and not a member waiting to be bridged: each reaches
/// something this program keeps out of a document's realm, or that no reader's edit reaches, and
/// the row says which. A member moves from here to the bridge only by an argument that the reason
/// no longer holds.
pub const REFUSED: &[Excluded] = &[Excluded {
    holder: Holder::Doc,
    members: &["documentFileName"],
    kind: Member::Property,
    reason: "is the name of a file on the reader's machine, which the confined worker has no \
             business knowing; the document's own name for itself is this.info.Title",
}];

/// What Adobe's reference has absent from an Acrobat form, which is the form this processor makes of
/// every document: neither refused nor carried, so that `typeof` answers `undefined` (ADR 1989).
///
/// The reference's XFA page asks `typeof xfa == "object"` to tell an XML form from an Acrobat
/// form, with the comment "The xfa object is undefined in an Acrobat form". This processor takes
/// §K.1's permission not to implement XFA, and what it shows and fills is the form of the
/// document's interactive form dictionary, which §K.2 requires to be consistent with the XFA
/// resource — so the document a script here acts on *is* an Acrobat form, and the reference's own
/// answer for one is that the name is not there. A refusal would tell the script it stands in an
/// XML form whose object it may not reach, the one thing not true of it here. Nothing is said in
/// silence: a document that carries an XFA resource is said once where the viewer opens it
/// (`viewer_core`'s notes), and a script that uses the name rather than asking about it meets the
/// `ReferenceError` an Acrobat form would give it.
pub const ABSENT: &[(Holder, &str)] = &[(Holder::Global, "xfa")];

/// What RFC 0008 section 4.2 admits to Tier 1 and this bridge does not carry, by holder.
///
/// The bridge carries the document's realm and its fields (ADRs 1591, 1602, 1603), the viewer's
/// identity, `util.printd` and `util.printx`, a field's `getArray` and `setFocus` and its text
/// flags' writes (ADR 1615), and `global`, `event.commitKey`, `fieldFull` and `changeEx`,
/// `this.dirty`, `info` and `getOCGs`, `util.printf`, the button captions, `app.alert` and
/// `app.response` (ADRs 1626, 1627), one widget of a field (ADR 1664) and `Field.style` (ADR
/// 1665), a check box's `isBoxChecked` and `checkThisBox` (ADR 1689), `this.getAnnots` and
/// `getAnnot` with the `Annotation` object (ADR 1700), the document's pages, its named
/// destinations, `title`, `calculate` and `app.activeDocs` (ADR 1724), a field's options
/// read from `/Opt` (ADR 1725), the window's `zoom`, `zoomType`, `layout` and `scroll` (ADR
/// 1736), the four members that rewrite a field's `/Opt` (ADR 1737), and the last 21 (ADR 1762):
/// `event.shift`, `modifier`, `keyDown`, `richValue` and `richChange`, a field's `lineWidth`,
/// `textSize` and `textFont`, the page's words, `util`'s `scand`, `crackURL`, `spansToXML`,
/// `xmlToSpans`, `streamFromString`, `stringFromStream` and `iconStreamFromIcon` — the last refused
/// with its reason — `console`'s `show`, `hide` and `clear`, and `OCG.getIntent`, and
/// `this.bookmarkRoot` with the `Bookmark` object read from the document's outline (ADRs 1922,
/// 1934).
///
/// Empty: every member section 4.2 admits is carried, or refused by name in [`REFUSED`] or by its
/// own native with a reason. The list stays as the place an admitted member waits, each a property
/// that says so, should a later reading of the reference find one.
pub const NOT_BRIDGED: &[(Holder, &[&str])] = &[];
