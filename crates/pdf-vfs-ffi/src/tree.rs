//! The safe half: `pdf_vfs::Vfs` with every value in a shape a C header can declare.
//!
//! Nothing here is `unsafe` and nothing here decides anything about the tree. Every path,
//! `errno`, sentence and listing comes out of [`pdf_vfs`]; what this module adds is the three
//! things a C boundary needs and a Rust API does not — an owned answer where the core lends one,
//! a small integer where the core has an enumeration, and a document opened from a path where
//! the core takes a [`pdf_vfs::generation::Backing`] somebody else made.

use pdf_vfs::layout::{Kind, Write};
use pdf_vfs::{Config, ConfinedWorkers, Consulted, Errno, FileBacking, Handle, MachineFaces, Vfs};

/// The environment name a face turns `doc/todo/59`'s resource port on with.
///
/// `on` turns it on; anything else, including absence, leaves it off. It is a poor interface and
/// it is the only channel a KIO worker has — ADR 0875 says the same about `PDF_KIO_RESTRICTIONS`,
/// and the two are the same shape for the same reason.
pub const MACHINE_FONTS_VARIABLE: &str = "PDF_VFS_MACHINE_FONTS";

/// Whether this process offers its confined workers the faces installed on this machine.
fn machine_faces() -> MachineFaces {
    match std::env::var(MACHINE_FONTS_VARIABLE).as_deref() {
        Ok("on" | "1" | "true" | "yes") => MachineFaces::Offered,
        _ => MachineFaces::Withheld,
    }
}

use crate::refusal::Refusal;
use crate::status::Status;

/// `CLAUDE.md` principle 3's four levels, as the numbers the header declares.
///
/// **The policy is asked once, where a host can supply it** — which is the principle's own words
/// and the reason this is an argument to [`Mount::open`] rather than a switch anywhere later.
/// `Off` is the default and stays the default: the program is the reader's.
///
/// `Ask` is askable since ADR 0874, and this is where a face reaches it: [`Mount::consult`] puts
/// the question and [`Mount::answer`] carries the person's answer back. A face that never calls
/// them still gets the level's honest degradation — `EACCES` with a sentence saying a question
/// went unanswered — because proceeding on a question nobody put would be *off* under another
/// name.
pub const LEVEL_OFF: u32 = 0;
/// The document's assertions are obeyed and the operation is refused. See [`LEVEL_OFF`].
pub const LEVEL_ON: u32 = 1;
/// The person is asked. See [`LEVEL_OFF`] for what this face can and cannot do with it.
pub const LEVEL_ASK: u32 = 2;
/// The operation proceeds and the reasons are said afterwards, as a commit's warnings.
pub const LEVEL_WARN: u32 = 3;

/// What a write to a path means, as the numbers the header declares.
///
/// [`pdf_vfs::layout::Write`], narrowed to a number and nothing else: the *reason* a refused row
/// gives is a sentence, and a sentence reaches a caller through [`Refusal`] rather than through
/// an enumeration it would have to translate.
pub const MEANS_NOTHING: u32 = 0;
/// RFC 0003 section 5.2's first verb: the copied document's pages, inserted at this position.
pub const MEANS_INSERT_PAGES: u32 = 1;
/// Deleting this page.
pub const MEANS_DELETE_PAGE: u32 = 2;
/// Embedding the copied file as a §7.11.4 embedded file.
pub const MEANS_EMBED_FILE: u32 = 3;
/// Removing this embedded file from §7.7.4's name tree.
pub const MEANS_REMOVE_ATTACHMENT: u32 = 4;
/// Setting the §14.3.3 entries the written file states.
pub const MEANS_SET_INFORMATION: u32 = 5;
/// Replacing this page with the copied document's pages: what an overwrite of a page that exists
/// means (RFC 0003 section 5.2 as A1532 amended it). No layout row states it, so
/// `quorra_vfs_write_meaning` never answers it; `quorra_vfs_overwrite_meaning` and a commit can
/// (ADR 4241).
pub const MEANS_REPLACE_PAGE: u32 = 6;

/// Reading a file out of the tree, or listing a directory that generates to list.
pub const VERB_READ: u32 = 0;
/// Creating or overwriting a path.
pub const VERB_WRITE: u32 = 1;
/// Deleting one.
pub const VERB_DELETE: u32 = 2;

/// Nothing to ask about: the document asserts nothing against the operation, or the mount's
/// level is [`LEVEL_OFF`]. The operation would proceed in silence.
pub const VERDICT_PROCEED: u32 = 0;
/// The operation would proceed and the reasons would be said afterwards, as a commit's warnings.
pub const VERDICT_WARN: u32 = 1;
/// **Ask the person.** [`Mount::answer`] is what their answer is, and the operation is issued
/// afterwards exactly as it always was.
pub const VERDICT_ASK: u32 = 2;
/// The mount's level refuses it outright, so there is nothing for a person to decide; putting a
/// dialogue in front of one here would be asking them to choose something already chosen.
pub const VERDICT_REFUSE: u32 = 3;

/// A directory, as [`Kind`] says.
pub const KIND_DIRECTORY: u32 = 0;
/// A file.
pub const KIND_FILE: u32 = 1;

/// The number a [`Write`] is.
#[must_use]
pub fn meaning_of(write: Write) -> u32 {
    match write {
        Write::InsertPages => MEANS_INSERT_PAGES,
        Write::DeletePage => MEANS_DELETE_PAGE,
        Write::EmbedFile => MEANS_EMBED_FILE,
        Write::RemoveAttachment => MEANS_REMOVE_ATTACHMENT,
        Write::SetInformation => MEANS_SET_INFORMATION,
        Write::ReplacePage => MEANS_REPLACE_PAGE,
        Write::Refused(_) => MEANS_NOTHING,
    }
}

/// The number a [`Kind`] is.
#[must_use]
pub fn kind_of(kind: Kind) -> u32 {
    match kind {
        Kind::Directory => KIND_DIRECTORY,
        Kind::File => KIND_FILE,
    }
}

/// The verb a number names, or `None` for a number this build does not define.
///
/// Refused rather than defaulted, for [`level_of`]'s reason: a caller asking about a verb this
/// build has never heard of has asked something, and answering about a different verb would be
/// this boundary deciding what they meant.
fn verb_of(number: u32) -> Option<pdf_vfs::Verb> {
    match number {
        VERB_READ => Some(pdf_vfs::Verb::Read),
        VERB_WRITE => Some(pdf_vfs::Verb::Write),
        VERB_DELETE => Some(pdf_vfs::Verb::Delete),
        _ => None,
    }
}

/// The number a consultation's verdict is, and the question to put where there is one.
fn verdict_of(consulted: &Consulted) -> (u32, Option<String>) {
    match consulted {
        Consulted::Proceed => (VERDICT_PROCEED, None),
        Consulted::Warn { .. } => (VERDICT_WARN, None),
        Consulted::Ask { .. } => (VERDICT_ASK, consulted.question()),
        Consulted::Refuse { .. } => (VERDICT_REFUSE, None),
    }
}

/// The level a number names, or `None` for a number this build does not define.
///
/// A number outside the four is **refused** rather than rounded to the nearest level: a host
/// asking for a level this build has never heard of has asked for something, and quietly giving
/// it `Off` would be the program deciding to ignore a document's assertions on the host's behalf.
fn level_of(number: u32) -> Option<pdf_model::restriction::Level> {
    match number {
        LEVEL_OFF => Some(pdf_model::restriction::Level::Off),
        LEVEL_ON => Some(pdf_model::restriction::Level::On),
        LEVEL_ASK => Some(pdf_model::restriction::Level::Ask),
        LEVEL_WARN => Some(pdf_model::restriction::Level::Warn),
        _ => None,
    }
}

/// Where in a URL's path the document ends and the tree inside it begins.
///
/// `pdf:/home/u/doc.pdf/pages/0007.pdf` has to become a file to open and a path to serve, and
/// **nothing but the file system can say where the boundary is**: `doc.pdf` is a file and
/// `pages` is not, and no rule about names could know that. So the longest prefix that names a
/// regular file wins, tried from the right — the same construction `kio_archive` uses to decide
/// where an archive stops and its contents start (RFC 0003 section 2).
///
/// Answers the *length* of that prefix rather than two strings, so nothing is allocated and no
/// buffer crosses: the caller already holds the path, and the tree inside is the rest of it.
///
/// A trailing solidus is not part of the document's name — `stat(2)` refuses a regular file
/// named with one, which would make `pdf:/home/u/doc.pdf/` a path with no document in it.
#[must_use]
pub fn split(url_path: &str) -> Option<usize> {
    let trimmed = url_path.trim_end_matches('/');
    let mut end = trimmed.len();
    loop {
        let candidate = trimmed.get(..end)?;
        if !candidate.is_empty() && std::fs::metadata(candidate).is_ok_and(|it| it.is_file()) {
            return Some(end);
        }
        match candidate.rfind('/') {
            None | Some(0) => return None,
            Some(at) => end = at,
        }
    }
}

/// One document, as a tree.
#[derive(Debug)]
pub struct Mount {
    /// The core. Every answer comes from here.
    vfs: Vfs,
}

/// What a `stat` answers, in the two numbers a C struct holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attributes {
    /// [`KIND_DIRECTORY`] or [`KIND_FILE`].
    pub kind: u32,
    /// The file's true size — never estimated, which is RFC 0003 section 5.5's rule — or `None`
    /// for a directory.
    pub size: Option<u64>,
}

impl Mount {
    /// Opens a document, at the restriction level the host states.
    ///
    /// **Nothing is parsed here.** The file is checked to be a regular file so that the mistake a
    /// caller is likeliest to make — a directory, or a path that has gone — is one sentence
    /// rather than a worker that starts and fails; the document itself is read by the confined
    /// generator on the first question, which is RFC 0003 section 5.1's rule that listing the
    /// root reads nothing but the page count.
    ///
    /// The workers are [`ConfinedWorkers`] and there is no switch beside them, for RFC 0003
    /// section 6's reason: a face is fed hostile bytes by anything that opens a folder.
    ///
    /// **What there *is* a switch for is `doc/todo/59`'s resource port**, and it is not that
    /// switch wearing another name: the worker's confinement is identical either way, and what
    /// the port adds is that *this* process may open a font file the worker described and hand
    /// the descriptor across. It is read from [`MACHINE_FONTS_VARIABLE`] rather than taken as a
    /// parameter, for ADR 0875's reason about the restriction level — the environment is the only
    /// channel a KIO worker has, and the C boundary's thirty-five functions are an ABI (ADR 0868).
    /// A word the variable does not define is *off*, never a guess.
    ///
    /// # Errors
    ///
    /// A [`Refusal`] carrying `ENOENT` for a path that is not there, `EISDIR` for a directory,
    /// `EINVAL` for a restriction level this build does not define.
    pub fn open(document: &str, restrictions: u32) -> Result<Self, Refusal> {
        let Some(level) = level_of(restrictions) else {
            return Err(Refusal::stated(
                Errno::Invalid,
                format!(
                    "{restrictions} is not one of this boundary's four restriction levels (off, \
                     on, ask, warn)"
                ),
            ));
        };
        match std::fs::metadata(document) {
            Ok(found) if found.is_file() => {}
            Ok(_) => {
                return Err(Refusal::stated(
                    Errno::IsADirectory,
                    format!("{document}: not a file, so there is no document to serve"),
                ));
            }
            Err(error) => {
                return Err(Refusal::stated(
                    match error.kind() {
                        std::io::ErrorKind::PermissionDenied => Errno::PermissionDenied,
                        std::io::ErrorKind::NotFound => Errno::NoSuchFile,
                        _ => Errno::InputOutput,
                    },
                    format!("{document}: {error}"),
                ));
            }
        }
        let config = Config {
            policy: pdf_vfs::Policy::uniform(level),
            ..Config::default()
        };
        Ok(Self {
            vfs: Vfs::new(
                Box::new(FileBacking::new(std::path::PathBuf::from(document))),
                Box::new(ConfinedWorkers {
                    faces: machine_faces(),
                    ..ConfinedWorkers::default()
                }),
                config,
            ),
        })
    }

    /// How many pages §7.7.3.2's tree holds.
    ///
    /// # Errors
    ///
    /// Whatever opening the document costs — a confined generator that will not start, a
    /// document that will not parse, §7.6.4.1's password.
    pub fn pages(&self) -> Result<u64, Refusal> {
        self.vfs
            .pages()
            .map(|count| u64::try_from(count).unwrap_or(u64::MAX))
            .map_err(|error| Refusal::of(&error))
    }

    /// A directory's entries.
    ///
    /// # Errors
    ///
    /// `ENOTDIR` for a file, `ENOENT` for a path the layout does not name, and the core's own.
    pub fn list(&self, path: &str) -> Result<Listing, Refusal> {
        self.vfs
            .list(path)
            .map(|entries| Listing { entries })
            .map_err(|error| Refusal::of(&error))
    }

    /// One path's kind and true size.
    ///
    /// # Errors
    ///
    /// As [`Mount::list`], plus whatever generating the file costs: RFC 0003 section 5.5 makes a
    /// `stat` generate, because a stated size that is not the true one truncates the file.
    pub fn stat(&self, path: &str) -> Result<Attributes, Refusal> {
        self.vfs
            .stat(path)
            .map(|attributes| Attributes {
                kind: kind_of(attributes.kind),
                size: attributes.size,
            })
            .map_err(|error| Refusal::of(&error))
    }

    /// Opens a file, materialising its bytes at the generation it was opened under.
    ///
    /// # Errors
    ///
    /// `EISDIR` for a directory, and whatever generating the file costs.
    pub fn open_file(&self, path: &str) -> Result<File, Refusal> {
        self.vfs
            .open(path)
            .map(|handle| File { handle })
            .map_err(|error| Refusal::of(&error))
    }

    /// **Would this operation be restricted, and why** — the first of ADR 0874's two round
    /// trips, and the reason this face can honour `CLAUDE.md`'s *ask* level at all.
    ///
    /// A face calls this before the verb it is about to perform, shows the question where the
    /// verdict is [`VERDICT_ASK`], calls [`Mount::answer`] with what the person said, and then
    /// performs the verb unchanged. Nothing else about the face moves.
    ///
    /// # Errors
    ///
    /// `EINVAL` for a verb this build does not define, `ENOENT` for a path the layout does not
    /// name, and the core's own where the document cannot be opened.
    pub fn consult(&self, path: &str, verb: u32) -> Result<Consultation, Refusal> {
        let Some(verb) = verb_of(verb) else {
            return Err(Refusal::stated(
                Errno::Invalid,
                format!("{verb} is not one of this boundary's three verbs (read, write, delete)"),
            ));
        };
        let consulted = self
            .vfs
            .consult(path, verb)
            .map_err(|error| Refusal::of(&error))?;
        let (verdict, question) = verdict_of(&consulted);
        Ok(Consultation { verdict, question })
    }

    /// The person's answer to the question [`Mount::consult`] last put.
    ///
    /// `true` releases the very next operation that performs the operation asked about, once,
    /// at the level `CLAUDE.md` says "shall always be possible". Answers whether there was a
    /// question outstanding for it to be an answer to.
    ///
    /// # Errors
    ///
    /// The core's, where the document's generation cannot be read.
    pub fn answer(&self, proceed: bool) -> Result<bool, Refusal> {
        self.vfs
            .answer(proceed)
            .map_err(|error| Refusal::of(&error))
    }

    /// What writing to and deleting this path would each mean, or `None` where the layout names
    /// no row at all.
    #[must_use]
    pub fn write_meaning(&self, path: &str) -> Option<(u32, u32)> {
        self.vfs
            .write_meaning(path)
            .map(|mapping| (meaning_of(mapping.on_write), meaning_of(mapping.on_delete)))
    }

    /// Whether a file manager should show `path` as writable, or `None` where the layout names
    /// no row at all.
    ///
    /// A file is writable where writing or deleting it means something. A directory is never
    /// written itself, so it is writable where a name *in* it can be written or deleted — which
    /// is what a file manager reads a directory's write bit as when it decides whether to offer
    /// paste and delete there (review 2395's F14, ADR 4157). Both answers are the layout table's,
    /// one row and its children, and generate nothing.
    #[must_use]
    pub fn writable(&self, path: &str) -> Option<bool> {
        let declares = |mapping: pdf_vfs::layout::WriteMapping| {
            meaning_of(mapping.on_write) != MEANS_NOTHING
                || meaning_of(mapping.on_delete) != MEANS_NOTHING
        };
        let (route, _) = pdf_vfs::path::resolve(path)?;
        if route.kind != Kind::Directory {
            return Some(declares(route.write));
        }
        let parent_of = |pattern: &str| match pattern.rsplit_once('/') {
            Some(("", _)) => String::from("/"),
            Some((parent, _)) => parent.to_owned(),
            None => String::new(),
        };
        Some(self.vfs.layout().iter().any(|child| {
            child.pattern != route.pattern
                && parent_of(child.pattern) == route.pattern
                && declares(child.write)
        }))
    }

    /// A whole write, as one transaction.
    ///
    /// RFC 0003 section 5.4: "a KIO `put` commits when the worker's `put` completes (KIO's verb is
    /// already transactional)". That is why this boundary states the transactional verb and not
    /// the staged four — `create`, `write_at`, `flush`, `release` are what a *kernel* hands a
    /// file system one call at a time, and the FUSE face reaches them in Rust.
    ///
    /// # Errors
    ///
    /// Every refusal the core states for a write: `EPERM` for a path whose shape is the
    /// document's, `EROFS` for a derived file, `EEXIST` for a name §7.7.4's tree already holds,
    /// `EIO` for bytes that are not a document, `EACCES` where the level said to obey the
    /// document's own restriction, `ESTALE` where the document changed underneath.
    pub fn write(&self, path: &str, bytes: &[u8]) -> Result<Commit, Refusal> {
        self.vfs
            .write(path, bytes)
            .map(Commit::of)
            .map_err(|error| Refusal::of(&error))
    }

    /// Begins a write whose bytes arrive a block at a time, and answers the token the rest of it
    /// is addressed by.
    ///
    /// `replace` is whether the caller was asked to replace a name the tree already holds —
    /// KIO's `Overwrite` flag (ADR 4155). Without it an existing name is `EEXIST`, which is what a
    /// file manager turns into its own "replace?" question. With it the name is replaced where
    /// the tree has a verb that replaces it, and refused by name where it has none rather than
    /// performed as some other thing, because a person who answered "replace" consented to a
    /// replacement:
    ///
    /// - onto `pages/NNNN.pdf`, the page is replaced by the copied document's pages, in one
    ///   §7.5.6 update (RFC 0003 section 5.2 as A1532 amended it, ADR 4233);
    /// - onto `meta/info.json`, a write is a replacement by nature;
    /// - onto `attachments/NAME`, §7.7.4's tree files the name already, and replacing an embedded
    ///   file is not one of section 5.2's verbs, so it is refused.
    ///
    /// # Errors
    ///
    /// `EEXIST` and `EPERM` as above, and every refusal [`pdf_vfs::Vfs::create`] and
    /// [`pdf_vfs::Vfs::create_replacing`] state.
    pub fn create(&self, path: &str, replace: bool) -> Result<u64, Refusal> {
        if self.holds(path)? {
            if !replace {
                return Err(Refusal::stated(
                    Errno::Exists,
                    format!("{path}: the tree holds this name already"),
                ));
            }
            self.no_replaced_attachment(path)?;
            // A page is replaced, `meta/info.json` is a replacement by nature, and a row the
            // layout refuses is refused by the core in its own words.
            return self
                .vfs
                .create_replacing(path)
                .map(pdf_vfs::StagedId::as_u64)
                .map_err(|error| Refusal::of(&error));
        }
        self.vfs
            .create(path)
            .map(pdf_vfs::StagedId::as_u64)
            .map_err(|error| Refusal::of(&error))
    }

    /// What [`Mount::create`] with `replace` would do with `path` now, as a `MEANS_*` number,
    /// without staging anything (ADR 4241).
    ///
    /// [`Mount::write_meaning`] is the layout's answer, the same for every document; this is the
    /// moment's, and the only one that can say [`MEANS_REPLACE_PAGE`], because whether a page
    /// name holds a page is a fact about the document and the last listing. It asks the same
    /// questions in the same order as the create it describes, so a face that offers what this
    /// says has offered what the write does.
    ///
    /// # Errors
    ///
    /// Exactly the refusal [`Mount::create`] with `replace` would give, `EEXIST` aside: asked to
    /// replace, there is no "already exists" to give.
    pub fn overwrite_meaning(&self, path: &str) -> Result<u32, Refusal> {
        if self.holds(path)? {
            self.no_replaced_attachment(path)?;
        }
        self.vfs
            .overwrite_meaning(path)
            .map(meaning_of)
            .map_err(|error| Refusal::of(&error))
    }

    /// The refusal for replacing an embedded file a name already files: replacing one is not one
    /// of section 5.2's verbs, and a person who answered "replace" consented to a replacement
    /// rather than to some other thing (ADR 4155).
    fn no_replaced_attachment(&self, path: &str) -> Result<(), Refusal> {
        if self.vfs.write_meaning(path).map(|mapping| mapping.on_write) == Some(Write::EmbedFile) {
            return Err(Refusal::stated(
                Errno::OperationNotPermitted,
                format!(
                    "{path}: the document files an embedded file under this name already, and \
                     this tree has no verb that replaces one; delete it, then copy the new file \
                     in"
                ),
            ));
        }
        Ok(())
    }

    /// Whether the tree holds `path` now.
    ///
    /// Asked of a `stat` rather than of the parent's listing, because a listing of `pages/` is
    /// the moment its names are renumbered (A1404) and a write must not move the names a person
    /// is still using. A `stat` of a name that is absent fails before anything is generated; of
    /// one that exists it generates, once, what the core's cache then keeps.
    ///
    /// # Errors
    ///
    /// The core's own, for a path that resolved and could not be answered.
    fn holds(&self, path: &str) -> Result<bool, Refusal> {
        match self.vfs.stat(path) {
            Ok(_) => Ok(true),
            Err(error) if error.errno() == Errno::NoSuchFile => Ok(false),
            Err(error) => Err(Refusal::of(&error)),
        }
    }

    /// Writes one block of a write [`Mount::create`] began, at `offset`.
    ///
    /// # Errors
    ///
    /// `EFBIG` past one write's ceiling and `ENOSPC` past every write in flight together —
    /// refused at the block that would pass it, so the face never holds more than the ceiling
    /// and one block (review 2395's F09).
    pub fn write_at(&self, token: u64, offset: u64, bytes: &[u8]) -> Result<usize, Refusal> {
        self.vfs
            .write_at(pdf_vfs::StagedId::from_u64(token), offset, bytes)
            .map_err(|error| Refusal::of(&error))
    }

    /// Commits a write [`Mount::create`] began.
    ///
    /// # Errors
    ///
    /// As [`Mount::write`].
    pub fn flush(&self, token: u64) -> Result<Commit, Refusal> {
        self.vfs
            .flush(pdf_vfs::StagedId::from_u64(token))
            .map(Commit::of)
            .map_err(|error| Refusal::of(&error))
    }

    /// Ends a write, committed or not; answers whether one never flushed was abandoned.
    pub fn release(&self, token: u64) -> bool {
        self.vfs
            .release(pdf_vfs::StagedId::from_u64(token))
            .is_some()
    }

    /// Every directory whose listing a commit can change, as paths from the root.
    ///
    /// The root, each directory it lists, and each directory those list — RFC 0003 section 4's
    /// tree is three levels of directory (`/images/0003`, `/renders/150dpi`). A directory is
    /// *listed* only where the layout puts directories beneath it, so `pages/` never is: its
    /// listing is the moment its names are renumbered (A1404), and announcing a commit must not
    /// move the names a person is still using. Listing generates nothing (RFC 0003 section 5.5),
    /// and the deepest level is named rather than listed, since listing one would read a page's
    /// resources.
    ///
    /// # Errors
    ///
    /// The core's own, where the root cannot be listed.
    pub fn directories(&self) -> Result<Listing, Refusal> {
        let directory = |name: String| pdf_vfs::DirEntry {
            name,
            kind: Kind::Directory,
        };
        let holds_directories = |path: &str| {
            self.vfs.layout().iter().any(|route| {
                route.kind == Kind::Directory
                    && route
                        .pattern
                        .strip_prefix(path)
                        .is_some_and(|rest| rest.starts_with('/'))
            })
        };
        let mut found = vec![directory(String::from("/"))];
        let root = self.vfs.list("/").map_err(|error| Refusal::of(&error))?;
        for child in root.iter().filter(|entry| entry.kind == Kind::Directory) {
            let path = format!("/{}", child.name);
            found.push(directory(path.clone()));
            if !holds_directories(&path) {
                continue;
            }
            // A directory the core will not list today still changes, and is named above; what
            // it holds is not, since the refusal says nothing about its children.
            if let Ok(grandchildren) = self.vfs.list(&path) {
                found.extend(
                    grandchildren
                        .iter()
                        .filter(|entry| entry.kind == Kind::Directory)
                        .map(|entry| directory(format!("{path}/{}", entry.name))),
                );
            }
        }
        Ok(Listing { entries: found })
    }

    /// Removing a name: a page deleted from §7.7.3.2's tree, or an embedded file from §7.7.4's.
    ///
    /// # Errors
    ///
    /// As [`Mount::write`].
    pub fn remove(&self, path: &str) -> Result<Commit, Refusal> {
        self.vfs
            .remove(path)
            .map(Commit::of)
            .map_err(|error| Refusal::of(&error))
    }

    /// Renaming, which RFC 0003 section 5.3 refuses in v1 whatever it names.
    ///
    /// Answers the refusal rather than a `Result`, because there is no other answer: the core
    /// states one, with the sentence saying why reorder belongs to the transform command line.
    #[must_use]
    pub fn rename(&self, from: &str, to: &str) -> Refusal {
        match self.vfs.rename(from, to) {
            Err(error) => Refusal::of(&error),
            // Unreachable through the core as it stands, and written rather than asserted for the
            // reason `pdf_vfs::Refused::WrongVerb` is written: a core that grew an answer this
            // code did not grow an arm for should be a sentence rather than a panic.
            Ok(()) => Refusal::stated(
                Errno::OperationNotPermitted,
                format!("{from} -> {to}: renaming within this tree is refused"),
            ),
        }
    }

    /// Creating a directory, which the core refuses: every directory here is the document's own
    /// shape.
    #[must_use]
    pub fn create_directory(&self, path: &str) -> Refusal {
        match self.vfs.create_directory(path) {
            Err(error) => Refusal::of(&error),
            Ok(()) => Refusal::stated(
                Errno::OperationNotPermitted,
                format!("{path}: this tree's directories are the document's own shape"),
            ),
        }
    }

    /// What the layout declares and the core does not do, one sentence each.
    ///
    /// Trap 5 across a boundary: a face prints these rather than a person discovering them.
    #[must_use]
    pub fn shortfalls(&self) -> Vec<String> {
        self.vfs
            .shortfalls()
            .into_iter()
            .map(|shortfall| format!("{}: {}", shortfall.pattern, shortfall.detail))
            .collect()
    }
}

/// What [`Mount::consult`] answered, owned.
///
/// The verdict as one of the four `VERDICT_*` numbers, and — for [`VERDICT_ASK`] alone — the
/// question to put in front of a person, worded once by `pdf_transform::Consulted::question` so
/// that this face and the viewer's cannot word it two ways.
#[derive(Debug)]
pub struct Consultation {
    /// One of [`VERDICT_PROCEED`], [`VERDICT_WARN`], [`VERDICT_ASK`], [`VERDICT_REFUSE`].
    verdict: u32,
    /// The question, where the verdict is [`VERDICT_ASK`].
    question: Option<String>,
}

impl Consultation {
    /// The verdict.
    #[must_use]
    pub const fn verdict(&self) -> u32 {
        self.verdict
    }

    /// The question to put to a person, empty where the verdict is not [`VERDICT_ASK`].
    #[must_use]
    pub fn question(&self) -> &str {
        self.question.as_deref().unwrap_or("")
    }
}

/// One directory listing, owned.
#[derive(Debug)]
pub struct Listing {
    /// The entries, in the order the core answered with.
    entries: Vec<pdf_vfs::DirEntry>,
}

impl Listing {
    /// How many entries there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether there are none, which an empty `attachments/` answers.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// One entry's name.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such entry.
    pub fn name(&self, index: usize) -> Result<&str, Status> {
        self.entries
            .get(index)
            .map(|entry| entry.name.as_str())
            .ok_or(Status::OutOfRange)
    }

    /// One entry's kind, [`KIND_DIRECTORY`] or [`KIND_FILE`].
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such entry.
    pub fn kind(&self, index: usize) -> Result<u32, Status> {
        self.entries
            .get(index)
            .map(|entry| kind_of(entry.kind))
            .ok_or(Status::OutOfRange)
    }
}

/// One open virtual file, at the generation it was opened under.
#[derive(Debug)]
pub struct File {
    /// The core's handle, which holds the bytes.
    handle: Handle,
}

impl File {
    /// How many bytes there are.
    #[must_use]
    pub fn len(&self) -> u64 {
        self.handle.len()
    }

    /// Whether it is empty, which a page with no text is.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.handle.is_empty()
    }

    /// Up to `count` bytes from `offset`, as `read(2)` answers: short at the end, empty past it.
    #[must_use]
    pub fn read(&self, offset: u64, count: usize) -> &[u8] {
        self.handle.read(offset, count)
    }
}

/// What a write did, owned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    /// How many pages the document has now, which is what a renumbered listing will show.
    pages: u64,
    /// What the transform said on the way, including principle 3's *warn* level.
    warnings: Vec<String>,
}

impl Commit {
    /// What the core answered, narrowed to what crosses.
    fn of(committed: pdf_vfs::Committed) -> Self {
        Self {
            pages: u64::try_from(committed.pages).unwrap_or(u64::MAX),
            warnings: committed.warnings,
        }
    }

    /// How many pages the document has now.
    #[must_use]
    pub fn pages(&self) -> u64 {
        self.pages
    }

    /// How many warnings there are.
    #[must_use]
    pub fn warnings(&self) -> usize {
        self.warnings.len()
    }

    /// One warning's sentence.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such warning.
    pub fn warning(&self, index: usize) -> Result<&str, Status> {
        self.warnings
            .get(index)
            .map(String::as_str)
            .ok_or(Status::OutOfRange)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        KIND_DIRECTORY, KIND_FILE, LEVEL_ASK, LEVEL_OFF, LEVEL_ON, LEVEL_WARN, MEANS_DELETE_PAGE,
        MEANS_NOTHING, Mount, kind_of, level_of, meaning_of, split,
    };
    use pdf_vfs::layout::{Kind, Reason, Write};

    /// The four levels are the four numbers, and a fifth is refused rather than rounded.
    #[test]
    fn the_restriction_levels_are_the_four_the_principle_states() {
        use pdf_model::restriction::Level;
        assert_eq!(level_of(LEVEL_OFF), Some(Level::Off));
        assert_eq!(level_of(LEVEL_ON), Some(Level::On));
        assert_eq!(level_of(LEVEL_ASK), Some(Level::Ask));
        assert_eq!(level_of(LEVEL_WARN), Some(Level::Warn));
        assert_eq!(level_of(4), None, "a fifth level is not silently `off`");
    }

    /// Every meaning is its own number, and a refused row is zero whatever its reason.
    #[test]
    fn every_write_meaning_has_its_own_number() {
        let mut numbers = vec![
            meaning_of(Write::InsertPages),
            meaning_of(Write::DeletePage),
            meaning_of(Write::EmbedFile),
            meaning_of(Write::RemoveAttachment),
            meaning_of(Write::SetInformation),
            meaning_of(Write::ReplacePage),
        ];
        numbers.sort_unstable();
        numbers.dedup();
        assert_eq!(numbers.len(), 6, "two verbs share a number");
        assert_eq!(meaning_of(Write::DeletePage), MEANS_DELETE_PAGE);
        for reason in [
            Reason::LayoutIsNotWritable,
            Reason::TextIsNotAByteStream,
            Reason::ImageReplacementNotDesigned,
            Reason::Derived,
            Reason::ReorderIsAmbiguous,
            Reason::NotOneOfTheWriteVerbs,
        ] {
            assert_eq!(
                meaning_of(Write::Refused(reason)),
                MEANS_NOTHING,
                "a refused row's number says nothing about which reason it is; the sentence does"
            );
        }
        assert_eq!(kind_of(Kind::Directory), KIND_DIRECTORY);
        assert_eq!(kind_of(Kind::File), KIND_FILE);
    }

    /// A URL's path splits at the longest prefix that is a file, whatever follows it.
    ///
    /// Driven against this crate's own manifest rather than a corpus document, because what is
    /// under test is `stat(2)` and a path, and a file that is always there is what makes the test
    /// always run (the same argument `viewer-ffi`'s C driver makes for its hand-written form).
    #[test]
    fn a_url_splits_at_the_longest_prefix_that_is_a_file() {
        let manifest = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
        assert_eq!(split(manifest), Some(manifest.len()));
        let inside = format!("{manifest}/pages/0001.pdf");
        assert_eq!(
            split(&inside),
            Some(manifest.len()),
            "the document is the prefix, and everything after it is the tree"
        );
        assert_eq!(
            split(&format!("{manifest}/")),
            Some(manifest.len()),
            "a trailing solidus is not part of the document's name"
        );
        assert_eq!(
            split(env!("CARGO_MANIFEST_DIR")),
            None,
            "a directory is not a document, and neither is anything above it"
        );
        assert_eq!(split("/"), None);
        assert_eq!(split(""), None);
    }

    /// A path that is not a file is refused with a sentence, before any worker is started.
    #[test]
    fn opening_something_that_is_not_a_document_is_one_sentence() {
        let refused = Mount::open(env!("CARGO_MANIFEST_DIR"), LEVEL_OFF)
            .err()
            .map(|refusal| (refusal.code(), refusal.sentence().to_owned()));
        assert_eq!(refused.as_ref().map(|(code, _)| *code), Some(21), "EISDIR");
        let missing = Mount::open("/nowhere/at/all.pdf", LEVEL_OFF)
            .err()
            .map(|refusal| refusal.code());
        assert_eq!(missing, Some(2), "ENOENT");
        let level = Mount::open(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"), 9)
            .err()
            .map(|refusal| refusal.code());
        assert_eq!(level, Some(22), "EINVAL for a level this build has not got");
    }
}
