//! Selecting and loading fonts: `Tf`, Table 57's `/Font`, and §9.6.2.2's standard fourteen.
//!
//! What a loaded [`Font`] *is* — an outline program or a Type 3 content stream — is decided
//! here once and cached by the object's identity; showing its glyphs is [`super::text`]'s.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Arc;

use pdf_font::Code;
use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId};
use sha2::{Digest as _, Sha256};

use super::report::Unsupported;
use super::{GraphicsState, Interpreter};
use crate::narrowing::finite;

/// The current font, which is one of the two kinds PDF has.
///
/// They differ in what a glyph *is*. Every font with a program hands out an outline, and the
/// interpreter fills it. A Type 3 font hands out a content stream, and the interpreter runs
/// it — see `crate::type3` for why that puts the two kinds in different crates.
#[derive(Debug, Clone)]
pub(super) enum Font {
    /// A font with a glyph program, read by `pdf-font`.
    Program(Arc<pdf_font::LoadedFont>),
    /// A Type 3 font, whose glyphs are content streams (§9.6.4).
    Type3(Arc<crate::type3::Type3Font>),
}

impl Font {
    /// Whether this font is shown in §9.2.4's writing mode 1.
    ///
    /// A Type 3 font is a *simple* font and §9.2.4 confines a second set of metrics to
    /// composite ones, so it is never vertical.
    pub(super) fn is_vertical(&self) -> bool {
        match self {
            Self::Program(font) => font.is_vertical(),
            Self::Type3(_) => false,
        }
    }

    /// Whether this font carries the document's metrics and no glyphs at all.
    ///
    /// True for a font `pdf-font` refused and [`pdf_font::LoadedFont::metrics_only`] then built
    /// from the dictionary's own widths, and for a Type 3 font `crate::type3` refused and
    /// [`crate::type3::Type3Font::metrics_only`] built the same way — its widths read through
    /// the glyph space its `/FontMatrix` defines rather than in the thousandths §9.2.4 states
    /// (ADR 8064).
    pub(super) fn is_metrics_only(&self) -> bool {
        match self {
            Self::Program(font) => font.is_metrics_only(),
            Self::Type3(font) => font.is_metrics_only(),
        }
    }

    /// Splits a PDF string into character codes.
    ///
    /// A Type 3 font is a simple font — Table 110 gives it `/FirstChar` and `/LastChar`,
    /// which are byte codes — so one byte is one code, always.
    pub(super) fn decode(&self, bytes: &[u8]) -> Vec<Code> {
        match self {
            Self::Program(font) => font.decode(bytes),
            Self::Type3(_) => bytes.iter().copied().map(Code::single_byte).collect(),
        }
    }

    /// A code's advance in text-space units, where one em is 1.0.
    pub(super) fn advance(&self, code: Code) -> f32 {
        match self {
            Self::Program(font) => font.advance(code),
            Self::Type3(font) => font.advance(code.value()),
        }
    }

    /// Appends what a code means to the page's extracted text.
    ///
    /// §9.10.2's methods first, and where every one of them has declined, the one code the
    /// standard names a character for outside that clause. §9.3.3 states it twice, and the
    /// first sentence is the naming:
    ///
    /// > Word spacing works the same way as character spacing but shall apply only to the
    /// > ASCII SPACE character (20h).
    ///
    /// > Word spacing shall be applied to every occurrence of the single-byte character code
    /// > 32 in a string when using a simple font (including Type 3) or a composite font that
    /// > defines code 32 as a single-byte code.
    ///
    /// Read together those say that a single-byte code 32 in a show string **is** the ASCII
    /// SPACE character — the clause identifies the code with the character in order to say
    /// which glyph `Tw` applies to, and identifying them is what it does. So a font whose
    /// encoding, `/ToUnicode` and program all decline to say what such a code means has not
    /// contradicted the clause; it has said nothing, and the clause has already said it.
    ///
    /// **This is last, not first**, because §9.10.2's methods are the producer's own
    /// statements about a code and this is the standard's about the encoding. A
    /// `/Differences` naming code 32 `/bullet`, or a `/ToUnicode` mapping it to U+2019, is
    /// answered by the earlier method and never reaches here.
    ///
    /// It is what [`pdf_font::LoadedFont`]'s own last resort excludes: §9.10.2's closing
    /// permission is taken there for 0x21 to 0x7E only, because reading a code *as* its byte
    /// is a choice about a producer's convention. This one is not that choice. Two corpus
    /// documents show the difference — `issue4304.pdf` is 895 bytes named after it, a
    /// `/Times-Roman` whose `/Differences` maps 32 to `/.notdef`, drawing
    /// *Words that should have spaces between them.* and reading it back with its spaces;
    /// and `Type3WordSpacing.pdf`, whose Type 3 font names no glyph at code 32 at all and
    /// whose six lines are drawn with `Tw` from 50 down to 0.
    pub(super) fn text(&self, code: Code, out: &mut String) -> bool {
        if match self {
            Self::Program(font) => font.text(code, out),
            Self::Type3(font) => font.text(code.value(), out),
        } {
            return true;
        }
        if code.takes_word_spacing() {
            out.push(' ');
            return true;
        }
        false
    }

    /// Which of §9.10.2's methods could have named a code and did not, for a code that read
    /// back as nothing.
    ///
    /// Both kinds of font answer it — a page mixes them freely — and what differs is which of the
    /// clause's methods could have applied, which is the question the answer is about. §9.3.3's
    /// code 32 is not consulted here: this is asked only where [`Self::text`] has already
    /// declined, and that rule is inside it.
    pub(super) fn naming_gap(&self, code: Code) -> Option<pdf_font::NamingGap> {
        match self {
            Self::Program(font) => font.naming_gap(code),
            Self::Type3(font) => font.naming_gap(code.value()),
        }
    }

    /// What this font holds now, in bytes: its program and everything built beside it, as
    /// `pdf-font` and [`crate::type3::Type3Font`] report it (the project owner's
    /// `doc/questions/A1719`, ADR 4487). What [`FONT_BUDGET`] charges.
    pub(super) fn resident_bytes(&self) -> usize {
        match self {
            Self::Program(font) => font.resident_bytes(),
            Self::Type3(font) => font.resident_bytes(),
        }
    }

    /// What this font's load made, in bytes: [`Self::resident_bytes`] less a program font's
    /// kept outlines, which depend on what earlier interpretations through the same
    /// [`FontCache`] drew (ADR 4487). What the page's resident account charges, so that its
    /// refusal is a function of the document.
    pub(super) fn loaded_bytes(&self) -> usize {
        match self {
            Self::Program(font) => font.loaded_bytes(),
            Self::Type3(font) => font.resident_bytes(),
        }
    }
}

/// What a loaded font is remembered by.
///
/// Two things select a font and they do not select it the same way, which is §8.4.1 NOTE 1's
/// "either way" with a twist: `Tf` names a resource, and §8.4.5's Table 57 `/Font` is an
/// array whose first element "shall be an indirect object reference instead of a resource
/// name". Both are cached, and a document that reaches one font both ways loads it twice —
/// which costs one parse and is the price of not pretending a name and an object identity are
/// the same key.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum FontKey {
    /// A font dictionary, by the object it is.
    ///
    /// The only kind a font the file states is kept under, because keying by the resource
    /// *name* conflates a page's `/F1` with a form `XObject`'s (ADR 0115). The two routes to a
    /// font — `Tf`'s resource name and Table 57's `/Font`, which §8.4.1's NOTE 1 makes
    /// alternatives — arrive here differently and only this says they are the same thing when
    /// they name the same object.
    Referenced(ObjectId),
    /// The face drawn for every `/Font` entry that is null, where a reader asked for one
    /// ([`Interpreter::null_font_substitute`]): one face whatever the entry, since nothing in the
    /// file tells two such entries apart. Page-scoped only. ADR 2612.
    NullSubstitute,
}

/// Which font of the file a text state's current font is.
///
/// What tells two fonts of one resource name apart, for an account kept of each font
/// ([`super::text::FontAccounts`]): the name is scoped to its resource dictionary by ISO 32000-2
/// §7.8.3, and the loaded font's address is another one after an eviction.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum FontOrigin {
    /// No font is selected.
    #[default]
    Unselected,
    /// A font this page keeps under a key.
    Keyed(FontKey),
    /// A font a resource dictionary states directly, which is no object and is known by its
    /// resource name and what it states: the digest [`FontOrigin::stated`] takes of the two.
    ///
    /// Shared, so that a saved graphics state holds one word of it.
    Stated(Arc<[u8; 32]>),
}

impl FontOrigin {
    /// The font's object, or `None` for one a resource dictionary states directly and for none at
    /// all.
    pub(super) const fn object(&self) -> Option<ObjectId> {
        match self {
            Self::Keyed(FontKey::Referenced(id)) => Some(*id),
            Self::Keyed(FontKey::NullSubstitute) | Self::Stated(_) | Self::Unselected => None,
        }
    }

    /// The font a resource dictionary states directly under `name`.
    ///
    /// The entries are read here, once for a `Tf`, so that the font is loaded once for the page and
    /// every show through it compares 32 bytes. Comparing the entries at each show
    /// would cost a file of N widths and M strings N times M (ADR 9925). `Debug` spells every
    /// byte and every number of an object, so two dictionaries that differ are spelled
    /// differently, and SHA-256 is what keeps a file from choosing two that share an account.
    pub(super) fn stated(name: &str, font: &Dictionary) -> Self {
        /// Hands what is written to it to the digest, so that no spelling is held.
        struct Spelled(Sha256);
        impl std::fmt::Write for Spelled {
            fn write_str(&mut self, text: &str) -> std::fmt::Result {
                self.0.update(text.as_bytes());
                Ok(())
            }
        }
        #[cfg(test)]
        super::text::read_stated_font();
        let mut spelled = Spelled(Sha256::new());
        // Infallible: the sink above answers `Ok` to every write.
        let _ = write!(spelled, "{name:?} {font:?}");
        Self::Stated(Arc::new(spelled.0.finalize().into()))
    }
}

/// What a `Tf` selects: the font, which one of the file's it is, and what its first show owes.
#[derive(Debug)]
pub(super) struct Selected {
    /// The font, or `None` where the name reached none this reader can use.
    pub(super) font: Option<Font>,
    /// Which font of the file that is.
    pub(super) origin: FontOrigin,
    /// The report a show under the name owes where it reaches no font dictionary.
    pub(super) owed: Option<String>,
}

/// How many bytes one open document's [`FontCache`] may hold, charged at each kept font's resident
/// size ([`pdf_font::LoadedFont::resident_bytes`], [`crate::type3::Type3Font::resident_bytes`]).
///
/// **What it charges is what a font holds** (the project owner's `doc/questions/A1719`, ADR 4487):
/// its program, its code tables, `CMap` and `/ToUnicode`, a Type 3 font's dictionaries, and the
/// outlines it keeps, charged again as they grow. It charged the program alone until review 2492's
/// U06 found the rest unbounded beside it — a Type 3 font was charged nothing and never evicted,
/// so a document of a million of them, each named once, kept a million.
///
/// **4 MiB of what is held, which is the 2 MiB of program the measurement below chose.** That
/// measurement charged programs and found the process paying about as much again beside them —
/// "+2.0 MB" of resident memory at 2 MiB of program, the widths, `CMap`s and outlines this
/// charge now counts — so 4 MiB of resident bytes holds the fonts 2 MiB of program held, and stays
/// inside the owner's band below. The table and its argument are the program charge's:
///
/// **2 MiB of program, and both halves of that are derived rather than chosen**, in the form
/// `pdf_syntax::DECODED_BUDGET` states its own. `examples/font_cache_budget` is the instrument
/// for both halves; it runs the real cache over a real page sequence at each budget rather than
/// simulating one, and prints the process's own high-water resident memory beside each row.
///
/// *The floor* is what a smaller bound gives up. ISO 32000-2's first hundred pages, which name
/// **32** distinct fonts between them; `misses` is the instrument's own column and roughly twice
/// the loads, because `Interpreter::font` and `Interpreter::load_font` each ask:
///
/// | budget | fonts held | charged | misses | evicted | peak resident |
/// |---|---|---|---|---|---|
/// | 0 — the cache off | 0 | 0 | 1398 | — | 61 684 kB |
/// | 1 MiB | 6 | 951 516 | 514 | 251 | 61 936 kB |
/// | **2 MiB** | **17** | **2 012 309** | **84** | **25** | **62 600 kB** |
/// | 4 MiB | 32 | 3 943 195 | 64 | 0 | 64 284 kB |
/// | 8 MiB | 32 | 3 943 195 | 64 | 0 | 64 228 kB |
///
/// A megabyte *thrashes* — 251 evictions to save two thirds of the loads — and two takes 94% of
/// what an unbounded cache gives on the largest document this project owns.
///
/// *The ceiling* is the project owner's band — "1 GB is definitely too much, below 10 MB is
/// definitely ok" (ADR 0256) — and this is the **third** per-document cache under it, after the
/// readback's 4 MiB and the decoded streams' 4 MiB. Three nominal budgets sum to 10 MiB, which
/// would be the whole band; what the process actually spends is smaller, and the difference is
/// the reason this is a measurement rather than an addition. **Holding 3.9 MB of font program
/// costs 2.6 MB of resident memory**, because an embedded program's bytes are the *same
/// allocation* the decoded-stream cache is already charged for — counted twice and spent once.
///
/// **And that is also the second reason not to take 4 MiB**, which the same instrument found by
/// being run over the whole document rather than a hundred pages of it. Over all 1023 pages the
/// budget holds 65 fonts at 4 MiB and costs **+6.3 MB** of resident memory against the cache
/// off — the widths, `CMap`s and built outlines that sit beside a program and that this budget
/// deliberately does not charge for. At 2 MiB the same sweep costs **+2.0 MB**, which is the
/// budget and nothing else: the charge tracks the process here and understates it by about half
/// one doubling later. A bound whose accounting stops being true above it is a bound to stay
/// below. ADR 0710.
pub const FONT_BUDGET: usize = 4 * 1024 * 1024;

/// Fonts loaded out of one open document, kept across interpretations of its pages.
///
/// # What it is for
///
/// A page names a handful of fonts and a *document* names the same handful on every page, so an
/// `Interpreter` that lives for one page pays §9.6's whole load again on the next: seven of
/// them on page 101 of ISO 32000-2, and 213 of the 240 loads in its first forty pages are of a
/// font an earlier page had already loaded. Twenty distinct pages of that document interpret in
/// **−14.86%** of the instructions with this than without (ADR 0710).
///
/// # What it changes, and what it does not
///
/// **It changes what an interpretation *costs* and never what it computes**, which is the
/// property `CLAUDE.md`'s exclusion list rests the oracle on — `interpret` is a pure function of
/// what the file says, the viewer state and what the user did. Three things make that true here
/// rather than hoped:
///
/// - **The key is the font's own identity in this document.** `pdf_font::LoadedFont::load` is a
///   function of the document and the font dictionary — the `name` it also takes reaches no
///   field of the result and appears only in a [`pdf_font::FontError`]'s wording — so an
///   [`ObjectId`], which names one dictionary in one file, names one loaded font.
/// - **The document is checked rather than assumed.** An object number means nothing across
///   files, so an entry is answered only while the cache is bound to the document it was loaded
///   from, and the binding is the identity of that document's own bytes (`Kept::bind`).
///   The cache *holds* that allocation, which is what stops a freed document's address being
///   handed to the next one — `doc/todo/41`'s own lesson, and the invariant ADR 0317 states for
///   the decoded-stream cache one crate down.
/// - **A failed load is not kept.** The interpreter caches those too, for one page, so that a
///   `Tf` naming an unloadable font on every line reports it once; keeping one *here* would
///   make the second page's `Interpretation::unsupported` depend on whether the first had been
///   interpreted, and would word the report with the first page's resource name. That is a
///   change to the answer, so it is declined — a failing document pays per page exactly what it
///   paid before.
///
/// The memos inside a kept `pdf_font::LoadedFont` — its outlines, its Adobe Glyph List cells —
/// come with it, and they are memos of pure functions of the glyph and the code, so a second
/// page reaching them gets what a first page would have built. That is where more than the load
/// itself comes back: fifty interpretations of one page fall **−31.32%**, which is the
/// population `Open::stale` re-interprets — a layer switched, a value typed — paying for fonts
/// that none of those moves can change.
///
/// # What it costs when it misses
///
/// Two prices, and the second is the one a caller that keeps nothing pays.
///
/// The lookups themselves are noise: a one-page document measured with the cache against
/// without, through one binary, moves **+15** instructions on `alphatrans.pdf` and **+221** on
/// `issue6127.pdf` — whose single page names fifty-one fonts and reuses none, so every lookup
/// misses and every load inserts. What is *not* noise is what making a font shareable cost the
/// whole tree: the `Send` conversion inside `pdf_font::LoadedFont` (its header has the split)
/// plus the insertions land at **+0.54%** on fifty keep-nothing interpretations of page 101 —
/// `callgrind_interpret` before this round's change against after, which is the arm the oracle
/// and the corpus gates run in. That is the trade, and it is taken because the reader's
/// workloads above are 12–31% and the gates' population is one page per document.
#[derive(Debug)]
pub struct FontCache {
    /// Behind a lock because `viewer_core`'s per-document state crosses a thread — ADR 0182
    /// opens the document beside the window and moves the viewer back — and because a page read
    /// on a thread of the host's (ADRs 2344, 4227) shares this cache with the window's thread,
    /// which may interpret beside it. The lock is held for a lookup or an insertion and never
    /// across a load, so the two wait on each other for no longer than one of those;
    /// `pdf_font::LoadedFont`'s own header says what making a font shareable cost.
    held: std::sync::Mutex<Kept>,
    /// The document's memo of rasters and profiles: a host keeps one of these per open document
    /// and hands it to every interpretation, which is exactly the lifetime review 2327's G1 asks
    /// for, so [`super::document_memo::DocumentMemo`] rides here rather than beside this in every
    /// signature that takes it — made the first time an interpretation asks for it, and bound
    /// like the fonts to the document it was filled from (ADR 3999).
    memo: std::sync::OnceLock<Arc<super::document_memo::DocumentMemo>>,
    /// What the memo may hold: [`super::document_memo::MEMO_BUDGET`] unless a host set another
    /// ([`Self::set_memo_budget`]). Shared with the memo once it is made, so that a host's
    /// setting reaches it whichever comes first, and kept here so that setting it makes nothing.
    memo_budget: Arc<std::sync::atomic::AtomicUsize>,
}

/// [`FontCache::new`]: a derived default would hold its fonts and its memo under budgets of zero.
impl Default for FontCache {
    fn default() -> Self {
        Self::new()
    }
}

/// What one [`FontCache`] holds, and the tally of what has happened to it.
#[derive(Debug, Default)]
struct Kept {
    /// The bytes of the document these keys name objects in, held rather than remembered.
    ///
    /// `None` before the first font of the first document. See [`Kept::bind`].
    document: Option<pdf_syntax::DocumentIdentity>,
    /// The fonts, by the object each one's dictionary is.
    fonts: BTreeMap<FontKey, Entry>,
    /// How many bytes of font program that is, counted as it changes.
    bytes: usize,
    /// The ceiling those bytes are held under.
    budget: usize,
    /// A counter that only goes up, which is what "least recently used" is ordered by.
    clock: u64,
    /// How many lookups were answered without a load.
    hits: u64,
    /// How many were not.
    misses: u64,
    /// How many entries the budget has dropped.
    evicted: u64,
    /// How many times a different document arrived and emptied it.
    rebound: u64,
}

/// One kept font, with what it is charged and when it was last used.
#[derive(Debug)]
struct Entry {
    font: Font,
    /// The font's resident size when it was last kept or found, which is what [`FONT_BUDGET`]
    /// bounds; taken again at every lookup, because its outlines grow after it is kept (ADR 4487).
    bytes: usize,
    used: u64,
}

/// What one open document's font cache is holding, and how it has been used.
///
/// The bound this project asks of a memory budget is that it be *legible* rather than small, so
/// the number can be read off — the same sentence `pdf_syntax::DecodedStreamCache` is written
/// under. Reported by [`FontCache::report`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontCacheReport {
    /// How many fonts are held.
    pub fonts: usize,
    /// How many bytes the fonts held, at their resident size (ADR 4487).
    pub bytes: usize,
    /// The ceiling those bytes are held under, which is [`FONT_BUDGET`] for every document.
    pub budget: usize,
    /// How many lookups were answered without a load.
    pub hits: u64,
    /// How many were not.
    pub misses: u64,
    /// How many entries the budget has dropped.
    pub evicted: u64,
    /// How many times a different document arrived and emptied it.
    pub rebound: u64,
}

impl FontCache {
    /// An empty cache under [`FONT_BUDGET`], bound to no document yet.
    #[must_use]
    pub fn new() -> Self {
        Self::with_budget(FONT_BUDGET)
    }

    /// An empty cache under a stated budget.
    ///
    /// The budget is a parameter for the reason `pdf_syntax::DecodedStreams::with_budget`'s is:
    /// so that eviction can be exercised on a budget of a few bytes, and so that a measurement
    /// can build the same tree with the cache off. Every document opens with [`FONT_BUDGET`].
    #[must_use]
    pub fn with_budget(budget: usize) -> Self {
        Self {
            held: std::sync::Mutex::new(Kept {
                budget,
                ..Kept::default()
            }),
            memo: std::sync::OnceLock::new(),
            memo_budget: Arc::new(std::sync::atomic::AtomicUsize::new(
                super::document_memo::MEMO_BUDGET,
            )),
        }
    }

    /// Sets what the document's memo of rasters and profiles may hold, in bytes: a host's setting,
    /// [`super::document_memo::MEMO_BUDGET`] until one is made, and zero for none at all
    /// (`doc/questions/A1283`, ADR 4171).
    ///
    /// **It makes nothing**: a memo no interpretation has asked for is still not made, so a host
    /// that states its setting before page one costs page one an atomic store. A memo already
    /// made evicts what no longer fits, least recently used first, before this returns.
    pub fn set_memo_budget(&self, bytes: usize) {
        // Relaxed: the value publishes no other memory; the memo reads it under its own lock.
        self.memo_budget
            .store(bytes, std::sync::atomic::Ordering::Relaxed);
        if let Some(memo) = self.memo.get() {
            memo.fit();
        }
    }

    /// What the document's memo of rasters and profiles may hold, as [`Self::set_memo_budget`]
    /// last set it.
    #[must_use]
    pub fn memo_budget(&self) -> usize {
        self.memo_budget.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The document's memo of rasters and profiles, made here the first time it is asked for
    /// ([`super::document_memo`]).
    pub(crate) fn memo(&self) -> &Arc<super::document_memo::DocumentMemo> {
        self.memo.get_or_init(|| {
            Arc::new(super::document_memo::DocumentMemo::new(Arc::clone(
                &self.memo_budget,
            )))
        })
    }

    /// What the document's memo of rasters and profiles holds and has done, or `None` where no
    /// interpretation has asked for it yet — which is what "made on first use" looks like from
    /// outside (ADR 3999).
    #[must_use]
    pub fn memo_report(&self) -> Option<super::document_memo::DocumentMemoReport> {
        self.memo.get().map(|memo| memo.report())
    }

    /// What this cache is holding, for a caller that wants to say so.
    #[must_use]
    pub fn report(&self) -> FontCacheReport {
        let kept = self.kept();
        FontCacheReport {
            fonts: kept.fonts.len(),
            bytes: kept.bytes,
            budget: kept.budget,
            hits: kept.hits,
            misses: kept.misses,
            evicted: kept.evicted,
            rebound: kept.rebound,
        }
    }

    /// Reads past a lock a panicking thread poisoned.
    ///
    /// The same argument `pdf_syntax::Document`'s caches are read under: this holds no
    /// invariant across fields, every write is one insertion into one map, and the worst a
    /// poisoned cache can cost is a font loaded twice.
    fn kept(&self) -> std::sync::MutexGuard<'_, Kept> {
        // not a repair: a poisoned lock of this reader's own cache, not a value the file states.
        self.held
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// What a previous interpretation of *this* document loaded under `key`.
    fn get(&self, document: &Document, key: &FontKey) -> Option<Font> {
        let mut kept = self.kept();
        kept.bind(document);
        kept.clock = kept.clock.saturating_add(1);
        let clock = kept.clock;
        // What a kept font holds grows as its outlines are drawn, so its charge is taken again
        // here and the cache evicts others, least recently used first, to hold it (ADR 4487).
        let found = kept.fonts.get_mut(key).map(|entry| {
            entry.used = clock;
            let grown = entry.font.resident_bytes();
            let before = std::mem::replace(&mut entry.bytes, grown);
            (entry.font.clone(), before, grown)
        });
        let Some((font, before, grown)) = found else {
            kept.misses = kept.misses.saturating_add(1);
            return None;
        };
        kept.hits = kept.hits.saturating_add(1);
        kept.bytes = kept.bytes.saturating_sub(before).saturating_add(grown);
        while kept.bytes > kept.budget && kept.fonts.len() > 1 {
            if !kept.evict() {
                break;
            }
        }
        Some(font)
    }

    /// Keeps a loaded font, dropping least-recently-used entries until it fits.
    ///
    /// A program larger than the whole budget is not kept at all, rather than emptying the
    /// cache to hold one entry the next insertion would drop — `pdf_syntax::DecodedStreams`
    /// declines an oversized decode for the same reason, and ADR 0586 argues it.
    fn keep(&self, document: &Document, key: FontKey, font: &Font) {
        let bytes = font.resident_bytes();
        let mut kept = self.kept();
        kept.bind(document);
        if bytes > kept.budget {
            return;
        }
        kept.clock = kept.clock.saturating_add(1);
        if let Some(previous) = kept.fonts.remove(&key) {
            kept.bytes = kept.bytes.saturating_sub(previous.bytes);
        }
        while kept.bytes.saturating_add(bytes) > kept.budget {
            if !kept.evict() {
                return;
            }
        }
        kept.bytes = kept.bytes.saturating_add(bytes);
        let used = kept.clock;
        kept.fonts.insert(
            key,
            Entry {
                font: font.clone(),
                bytes,
                used,
            },
        );
    }

    /// The glyph program a load of the font dictionary that object `font` is left here, for
    /// §12.7.4.3's layouts, which ask the cache the interpreter's `Tf` asks (ADR 1974).
    ///
    /// A layout reads a `/DA` font out of `/DR`, and the appearance it writes names the same
    /// object in its own `/Resources`, so without this the font was loaded once for the layout
    /// and once more for the stream's `Tf`. A Type 3 font is not a program a layout can set text
    /// in, so it answers nothing.
    pub(crate) fn program(
        &self,
        document: &Document,
        font: ObjectId,
    ) -> Option<Arc<pdf_font::LoadedFont>> {
        match self.get(document, &FontKey::Referenced(font))? {
            Font::Program(program) => Some(program),
            Font::Type3(_) => None,
        }
    }

    /// Keeps a glyph program a layout loaded out of object `font`, for the `Tf` that names it
    /// next and for the next interpretation (ADR 1974).
    ///
    /// The same entry `Interpreter::load_font` would keep from the same dictionary:
    /// `pdf_font::LoadedFont::load` is a function of the document and the dictionary, and the
    /// label it also takes words only its errors. A metrics-only font is not kept, for the reason
    /// `load_font` gives.
    pub(crate) fn keep_program(
        &self,
        document: &Document,
        font: ObjectId,
        program: &Arc<pdf_font::LoadedFont>,
    ) {
        let program = Font::Program(Arc::clone(program));
        if !program.is_metrics_only() {
            self.keep(document, FontKey::Referenced(font), &program);
        }
    }
}

impl Kept {
    /// Empties the cache where the document is not the one whose objects these keys name.
    ///
    /// **This is what makes an [`ObjectId`] a sound key.** Object number 12 is a different font
    /// in every file, so an entry may be answered only while the cache is bound to the file it
    /// came out of. The binding is the document's [`pdf_syntax::DocumentIdentity`] — its bytes,
    /// and the objects it stands with beside them (ADR 10082) — and the cache *holds* both
    /// allocations — an address is only a name for as long as something keeps it
    /// from being handed to somebody else, which is `doc/todo/41`'s lesson at 4 KB and ADR
    /// 0317's liveness invariant one crate down.
    ///
    /// A host that opens documents in turn through one cache therefore pays one comparison per
    /// lookup and one emptying per document, which is what `viewer_core`'s `Open` does not do —
    /// it holds a cache per open document, so this never fires there. It fires under a corpus
    /// walk, where it is the whole of what keeps the walk honest.
    fn bind(&mut self, document: &Document) {
        if self.document.as_ref().is_some_and(|held| held.is(document)) {
            return;
        }
        if self.document.is_some() {
            self.rebound = self.rebound.saturating_add(1);
        }
        self.document = Some(document.identity());
        self.fonts.clear();
        self.bytes = 0;
    }

    /// Drops the least recently used entry, answering whether there was one.
    ///
    /// A scan rather than a second index ordered by use, for the reason the decoded-stream
    /// cache's own eviction gives: two maps kept in step are more lines and one more thing to
    /// get wrong, and this walks a few dozen `u64`s against a font parse.
    fn evict(&mut self) -> bool {
        let Some(oldest) = self
            .fonts
            .iter()
            .min_by_key(|(_, entry)| entry.used)
            .map(|(key, _)| key.clone())
        else {
            return false;
        };
        if let Some(entry) = self.fonts.remove(&oldest) {
            self.bytes = self.bytes.saturating_sub(entry.bytes);
            self.evicted = self.evicted.saturating_add(1);
        }
        true
    }
}

/// The font a `Tf` names when the resource dictionary defines nothing under that name.
///
/// **A documented choice about a malformed file, and a narrow one.** §7.8.3 requires the writer
/// to supply the resources a stream uses — "a PDF writer shall include a Resources entry in the
/// stream's dictionary specifying the resource dictionary which contains all the resources used
/// by that content stream" — and a file that names `/F1` with nothing behind it has broken that
/// `shall`; nothing here invents a font for it, and the report stands.
///
/// The exception is the fourteen names §9.6.2.2 lists, and it is **a recovery heuristic, not a
/// reading the standard licenses** (ADR 2812 qualifies ADR 0183). A `Tf` operand is a key in the
/// `/Font` subdictionary, a label the producer chose, and §9.6.2.2's names are `/BaseFont` values:
/// no clause reserves `/Helvetica` as a resource key or says what a missing one means. What makes
/// the guess a good one is how little it needs — Table 109 makes `/FirstChar`, `/LastChar`,
/// `/Widths` and `/FontDescriptor` "(Required; optional in PDF 1.0-1.7 for the standard 14
/// fonts)", so a dictionary carrying only that `/BaseFont` is complete, and the compiled-in
/// fourteen (ADR 0133) draw it. (The clause used to add that the fonts "shall be available to the
/// PDF processor"; Errata Collection 3 struck that sentence and made its neighbour a NOTE, Issue
/// #47 and #48, [`pdf_font::standard`] carries the reading and ADR 0253 the reason `doc/md/`
/// cannot show it.)
///
/// So a stream whose `Tf` says `/Helvetica` with an empty resource dictionary is drawn as though
/// its producer had written the one-entry font dictionary that label suggests, which is a better
/// guess at that stream than drawing nothing. `issue17492.pdf` is the
/// witness: a text widget's stored appearance stream carries `/Resources <<>>` and sets its text
/// in `/Helvetica 12 Tf`, `mupdf` and `ghostscript` draw the three lines, `poppler` refuses with
/// *Unknown font tag 'Helvetica'*, and this tree drew nothing and said so.
///
/// **The same guess `variable_text`'s `STANDARD_ABBREVIATIONS` makes**, one clause over: there
/// the label is a four-letter convention for one of the fourteen, here it spells one of the
/// fourteen's names. `pdf_font::standard::is_standard_name` is deliberately exact — no case
/// folding, no families — so `/F1`, `/Arial` and `/helvetica` still name nothing and still
/// report. Two corpus documents naming `/F1` are unaffected, which is the narrowness
/// visible in the gate rather than argued in a comment.
fn standard_font_named(name: &str) -> Option<Object> {
    if !pdf_font::standard::is_standard_name(name) {
        return None;
    }
    let entry = |key: &str, value: &str| {
        (
            Name::new(key.as_bytes().to_vec()),
            Object::Name(Name::new(value.as_bytes().to_vec())),
        )
    };
    let mut dict = Dictionary::new();
    // The dictionary §9.6.2.2 allows for one of the fourteen: no `/FirstChar`, `/LastChar`,
    // `/Widths` or `/FontDescriptor`, which the same clause makes optional for these and only
    // these, so `pdf-font` reads the metrics from `standard_metrics` and the program from
    // `standard`.
    for (key, value) in [
        entry("Type", "Font"),
        entry("Subtype", "Type1"),
        entry("BaseFont", name),
    ] {
        dict.insert(key, value);
    }
    Some(Object::Dictionary(dict))
}

/// The face [`Interpreter::null_font_substitute`] draws text under a null `/Font` entry in.
///
/// One of §9.6.2.2's fourteen, which a reader is required to have, and the sans-serif upright of
/// them: a substitute is chosen for codes nothing in the file describes, so the face that guesses
/// least about the style is the one taken. ADR 2612.
const NULL_FONT_SUBSTITUTE: &str = "Helvetica";

/// Why a lookup that owed a font dictionary produced none.
///
/// **Two conditions wore one sentence until ADR 0779**, and `Font` was the last resource
/// category folding them together: `XObject` has told "is not in `/XObject`" from "is not a
/// stream" since ADR 0255, and `Shading` says "`/Sh0` is not in `/Shading`". §7.8.3 makes a
/// resource dictionary "enumerate the named resources needed by the operators in the content
/// stream", so a name it does not carry is a resource **the file never defines** — while a name
/// it *does* carry is defined, and what it names being no dictionary is §7.3.10 instead:
///
/// > An indirect reference to an undefined object shall not be considered an error by a PDF
/// > processor; it shall be treated as a reference to the null object.
///
/// The two send a reader to different clauses and to different producers, and the first
/// sentence said of the second is false about the file. `evince-1360-1.pdf` is the witness
/// (ADR 0779): a cairo page whose `/Resources
/// /Font` names six fonts by reference, none of whose objects survived the reduction the bug
/// report shipped, reported six times as fonts the file does not name.
#[derive(Debug, Clone, Copy)]
enum Absent {
    /// The resource dictionary states no entry under this name (§7.8.3).
    NoSuchResource,
    /// The entry is stated and what it names is not a font dictionary (§7.3.10, §7.3.9).
    NotAFontDictionary,
}

impl Absent {
    /// What to report, for a font the content stream called `name`, and what was drawn instead
    /// where the reader asked for [`Interpreter::null_font_substitute`]'s face.
    ///
    /// The sentence [`Self::detail`] says is kept whole at both answers, so the population it
    /// counts is the same population, and the substitute is named after it: text drawn in a face
    /// the file never named is the page's least checkable output, and the report is how a reader
    /// knows (A35).
    fn said(self, name: &str, substituted: bool) -> String {
        let detail = self.detail(name);
        if substituted {
            format!(
                "{detail}; its text is drawn in {NULL_FONT_SUBSTITUTE} at that face's own \
                 advances, as this reader asked"
            )
        } else {
            detail
        }
    }

    /// What to report, for a font the content stream called `name`.
    ///
    /// Table 57's route names an object rather than a resource, and takes the second arm with
    /// `name` reading `object 6 0`; the sentence is written so that both read.
    fn detail(self, name: &str) -> String {
        match self {
            // Unchanged wording, deliberately: ADR 0255's population is counted by it, and only
            // the documents that were never in it move.
            // §7.3.5 makes a lone `/` "a unique valid name defined by the empty sequence of
            // characters", which printed bare reads as no name at all.
            Self::NoSuchResource if name.is_empty() => {
                String::from("no /Font resource named / (the empty name, §7.3.5)")
            }
            Self::NoSuchResource => format!("no /Font resource named /{name}"),
            Self::NotAFontDictionary => format!(
                "the /Font entry {name} is stated and is not a font dictionary — §7.3.10 makes \
                 a reference to an object the file does not define the null object, which is \
                 not one"
            ),
        }
    }
}

impl Interpreter<'_> {
    /// Table 57's `/Font`, which is §8.4.5's other route to the two parameters `Tf` sets.
    ///
    /// > An array of the form [ font size ], where font shall be an indirect reference to a
    /// > font dictionary and size shall be a number expressed in text space units. These two
    /// > objects correspond to the operands of the Tf operator (see 9.3, "Text state
    /// > parameters and operators"); however, the first operand shall be an indirect object
    /// > reference instead of a resource name.
    ///
    /// So both text state parameters are set, exactly as `Tf` sets them, and the font is
    /// cached by the object it *is* rather than by a name it has none of: a cache keyed by
    /// resource name has nowhere to put a font that has none, and `extgstate.pdf` — whose page
    /// says "I should be courier!" — would be reported rather than drawn (ADR 0115).
    pub(super) fn apply_ext_gstate_font(&mut self, dict: &Dictionary, state: &mut GraphicsState) {
        let entry = self.document.get_key(dict, "Font");
        let Some(entry) = entry.as_array() else {
            return;
        };
        let reference = entry.first().cloned();
        let size = entry
            .get(1)
            .map(|item| self.document.resolve(item))
            .and_then(|item| item.as_number())
            .and_then(finite);
        if let (Some(Object::Reference(id)), Some(size)) = (reference, size) {
            let target = self.document.get(id);
            let font_dict = target.as_dict().cloned();
            let name = format!("object {} {}", id.number, id.generation);
            let substituted = self.substitutes_for(&target);
            // The survey files a show under the dictionary whichever route selected it (ADR 4685).
            if self.ledger.is_some_and(|ledger| ledger.borrow().surveys()) {
                state.text.surveyed_font = font_dict.clone().map(|dict| {
                    Arc::new(super::survey::SurveyedFont {
                        id: Some(id),
                        dict,
                        name: name.clone(),
                    })
                });
            }
            state.text.owed_font_report = font_dict
                .is_none()
                .then(|| Absent::NotAFontDictionary.said(&name, substituted));
            state.text.font_origin = FontOrigin::Keyed(if substituted {
                FontKey::NullSubstitute
            } else {
                FontKey::Referenced(id)
            });
            state.text.font = if substituted {
                self.null_font_substitute(&name)
            } else {
                self.load_font(Some(FontKey::Referenced(id)), font_dict.as_ref(), &name)
            };
            // Charged as a `Tf`'s font is (ADR 4487).
            if let Some(font) = state.text.font.clone() {
                let _refused = self.charge_font(&font);
            }
            // This route's reports call the font by its object, since no resource names it.
            state.text.font_name = name;
            state.text.size = size;
        } else {
            // A `/Font` this crate cannot read as the clause states it is reported rather
            // than half-applied: a size without a font would move every glyph the page
            // draws afterwards.
            self.note(Unsupported::Font {
                detail: "Table 57's /Font is not [indirect-reference size]".to_owned(),
            });
        }
    }

    /// Loads a font by resource name, caching the result including failures, and returns beside
    /// it which font of the file it is and the report a show under the name owes where the name
    /// reaches no font dictionary.
    ///
    /// A failure is cached too: a page that names an unloadable font on every `Tf` should
    /// pay for the attempt once, and should report it once.
    ///
    /// # Why a name that reaches no dictionary is reported by the show and not by `Tf`
    ///
    /// ISO 32000-2 §9.3.1's Table 103 makes `Tf` set two text state parameters and nothing
    /// else, and the font is what a later show draws with:
    ///
    /// > There is no initial value for either font or size; they shall be specified explicitly by
    /// > using Tf before any text is shown.
    ///
    /// So a `Tf` whose name the resources do not define costs a mark only where text is shown
    /// under it, and a text object that selects such a font and shows nothing — `BT / -1 Tf ET`,
    /// §7.3.5's empty name — is drawn as its producer wrote it. The report is the show's
    /// (`super::text::show`), made once per page as before, and a page that never shows under
    /// the name is not reported incomplete for it: trap 11's condition is the mark (`doc/adr/2550`).
    /// A dictionary that is there and whose program does not load is still reported at its load,
    /// because what it says is about the font and not about a show.
    ///
    /// Out of line because `Tf` is an arm of the operator loop, and what a load needs there costs
    /// every other operator the registers the loop keeps its place in.
    #[inline(never)]
    pub(super) fn font(&mut self, resources: &Dictionary, name: &Name) -> Selected {
        // **Keyed by the font's identity, never by the name the stream used.** A resource name
        // is scoped to the resource dictionary that defines it, and §8.10.1 gives a form
        // `XObject` a `/Resources` of its own — so a page's `/F1` and a form's `/F1` are two
        // fonts as often as they are one, and a cache keyed by `F1` hands the second the
        // first's glyphs with nothing reported. That is trap 1's archetype (ADR 0115).
        // `shading::Cache` has the same question and the
        // same answer (see `resource_entry`, whose whole reason for existing is this one).
        // §9.6.2.2's fourteen are ASCII names, so a resource name that is not text cannot be one
        // of them and `as_str` returning `None` is that answer rather than a lost lookup.
        let entry = self
            .resource_entry(resources, "Font", name)
            .or_else(|| name.as_str().and_then(standard_font_named));
        let key = entry
            .as_ref()
            .and_then(Object::as_reference)
            .map(FontKey::Referenced);

        // **Ask the cache before paying for what a load would need.** Everything below this
        // point exists only for a load: resolving the reference copies the font dictionary out
        // of `Document`'s cache, and `/Widths` alone is an array of up to 256 numbers. A page
        // states `Tf` once per text object and names the same few fonts throughout — 280 times
        // for seven fonts on page 101 of ISO 32000-2 — so the copy was made 273 times for a
        // load that did not happen. `load_font` asks again, because it is the authority and
        // Table 57's route reaches it without coming through here.
        let label = String::from_utf8_lossy(name.as_bytes());
        if let Some(cached) = self.cached_font(key.as_ref(), &label) {
            // A cached failure is either kind, and only the one with no dictionary is owed by a
            // show; the entry is resolved again on that path alone, which is a failure's.
            let owed = (cached.is_none()
                && entry
                    .as_ref()
                    .is_some_and(|entry| self.document.resolve(entry).as_dict().is_none()))
            .then(|| Absent::NotAFontDictionary.detail(&label));
            return Selected {
                font: cached,
                origin: key.map_or_else(FontOrigin::default, FontOrigin::Keyed),
                owed,
            };
        }

        // Which of §7.8.3's two failures this is has to be decided *here*, because it is the
        // only place that still holds the unresolved entry: a lookup that found nothing and one
        // that found a reference to an object the file never wrote both arrive at `load_font`
        // as `None`.
        let absent = if entry.is_some() {
            Absent::NotAFontDictionary
        } else {
            Absent::NoSuchResource
        };
        let resolved = entry.map(|object| self.document.resolve(&object));
        let substituted = resolved
            .as_ref()
            .is_some_and(|target| self.substitutes_for(target));
        let dict = resolved.as_ref().and_then(Object::as_dict);
        let owed = dict.is_none().then(|| absent.said(&label, substituted));
        if substituted {
            return Selected {
                font: self.null_font_substitute(&label),
                origin: FontOrigin::Keyed(FontKey::NullSubstitute),
                owed,
            };
        }
        let origin = match (&key, dict) {
            (Some(key), _) => FontOrigin::Keyed(key.clone()),
            (None, Some(dict)) => FontOrigin::stated(&label, dict),
            // No dictionary at all: what tells it apart is the name it was asked for by.
            (None, None) => FontOrigin::stated(&label, &Dictionary::new()),
        };
        let font = match (&origin, dict) {
            (FontOrigin::Stated(digest), Some(dict)) => self.stated_font(digest, dict, &label),
            _ => self.load_font(key, dict, &label),
        };
        Selected { font, origin, owed }
    }

    /// Whether a `/Font` entry that resolved to `target` is drawn in the reader's substitute.
    ///
    /// Only the null object, and only where a host asked ([`crate::view::ViewState::
    /// set_null_font_substitute`]). §7.3.9 makes a reference to a nonexistent object the null
    /// object, so this is the entry the producer wrote and the file lost; an entry that names
    /// something which is there and is not a font dictionary is a different fault, and nobody has
    /// asked for a guess at that one. ADR 2612.
    fn substitutes_for(&self, target: &Object) -> bool {
        matches!(target, Object::Null) && self.view.null_font_substitute()
    }

    /// The face text under a null `/Font` entry is drawn in, where the reader asked for one.
    ///
    /// §9.6.2.2's Helvetica, through the same dictionary [`standard_font_named`] builds for a
    /// name that is one of the fourteen: the program is compiled in, so the guess draws the same on
    /// every machine, and with no `/Widths` the advances are that face's own from
    /// `pdf_font::standard_metrics`. §9.5's route to a substitute reads the font dictionary's
    /// entries and there is none, so neither the face nor the advances is derived from the file;
    /// both are this program's choice, and ADR 2612 argues them.
    ///
    /// Kept in this page's cache under [`FontKey::NullSubstitute`] and never under the entry's
    /// own object, so a page that selects such a name on every line loads the face once while a
    /// `Tf` under any other name keeps its cached path, which resolves nothing, unchanged. Never in
    /// the cache that outlives the page, which only [`Self::load_font`] fills with a key.
    fn null_font_substitute(&mut self, name: &str) -> Option<Font> {
        if let Some(font) = self.fonts.get(&FontKey::NullSubstitute) {
            return font.clone();
        }
        let substitute = standard_font_named(NULL_FONT_SUBSTITUTE)?;
        let font = self.load_font(None, substitute.as_dict(), name);
        self.fonts.insert(FontKey::NullSubstitute, font.clone());
        font
    }

    /// What a previous load left under `key`, where there was one.
    ///
    /// The cache holds a *failure* as well as a font, so the answer is two levels deep: the
    /// outer `None` means nothing has been loaded under this key and the inner one means a load
    /// was tried and did not produce a font. Collapsing them would make a page that names an
    /// unloadable font on every `Tf` re-attempt the load and re-report it, which is what the
    /// note on [`Self::load_font`] is about.
    #[expect(
        clippy::option_option,
        reason = "the two levels are the two answers: nothing is cached under this key, and a \
                  load under it produced no font. The lint is right that they are usually one \
                  question wearing two shapes, and here they are two questions"
    )]
    fn cached_font(&mut self, key: Option<&FontKey>, name: &str) -> Option<Option<Font>> {
        let key = key?;
        if let Some(found) = self.fonts.get(key).cloned() {
            return Some(found);
        }
        // **The second level, and it is the one that outlives this page.** Only a *successful*
        // load is there — see [`FontCache`] for why keeping a failure would change the second
        // page's reports rather than only its cost — so a miss here falls through to the load,
        // which is exactly what an uncached font does.
        let font = self.across?.get(self.document, key)?;
        // A report is about **this page** rather than about the font, so a font served out of
        // the cache that outlives the page owes the same sentence a fresh load owes: a second
        // page drawing part of a damaged `/CharProcs` in silence is trap 5's own failure, and it
        // is the level above that keeps it from firing once per `Tf`.
        self.say_what_the_font_owes(&font, name, true);
        self.fonts.insert(key.clone(), Some(font.clone()));
        Some(Some(font))
    }

    /// Says every sentence a page owes for a font it selects that loaded as itself, whether it was
    /// loaded for this page or served from the cache that outlives the page: a report is about the
    /// page that draws the font, not about the load (ADR 3119, ADR 6261), so both routes say one
    /// list and cannot come to say two. Each sentence is said only where its own condition holds,
    /// which leaves a Type 3 font its `/CharProcs` and a font program the rest. A font standing
    /// for a refused program says what stood in where it is made, and never reaches the cache.
    fn say_what_the_font_owes(&mut self, font: &Font, name: &str, referenced: bool) {
        self.note_char_procs_damage(font, name);
        self.note_cmap_truncation(font);
        self.note_to_unicode_truncation(font);
        self.note_supplied_widths(font, name, referenced);
        self.note_missing_descriptor(font, name, referenced);
        self.say_font_repairs(font);
    }

    /// Says what a Type 3 font drawn from part of its `/CharProcs` is not drawing.
    ///
    /// ADR 0866: the entries are the producer's own and §9.6.4 step b) makes every name the
    /// damage took paint nothing, so what the page owes is the list of those names rather than
    /// a refusal. `crate::type3::CharProcsDamage::detail` words it.
    fn note_char_procs_damage(&mut self, font: &Font, name: &str) {
        if let Font::Type3(type3) = font
            && let Some(damage) = type3.char_procs_damage()
        {
            let detail = damage.detail(name);
            self.note(Unsupported::Font { detail });
        }
    }

    /// Says that a simple font outside §9.6.2.2's fourteen states no `/Widths`, and what laid it
    /// out instead.
    ///
    /// ISO 32000-2 §9.6.2.1's Table 109 makes the array "Required; optional in PDF 1.0-1.7 for the
    /// standard 14 fonts", so such a file states no layout, and the advances the page is drawn at
    /// are this reader's choice on its defect (`doc/questions/A859`, ADR 2898). The page is
    /// therefore not drawn as its producer specified, and says so out loud rather than drawing a
    /// plausible line in silence (trap 5). Said once per font per page, as the other notes here.
    ///
    /// **Not for this reader's own stand-in.** A construction (§12.7.4.3) whose `/DA` names a
    /// font `/DR` lacks carries a dictionary this program invented, written directly into the
    /// construction's resources (`appearance::with_stand_in_font`, ADR 0112): its want of widths is
    /// no statement of the file's, and the construction already says what stood in. So a font
    /// that is no object of the file, met in a stream nothing can name, is not reported here.
    /// The cost is a file's own direct font in `/DR` used by a construction, which goes unsaid; a
    /// file's direct font anywhere else is reported.
    fn note_supplied_widths(&mut self, font: &Font, name: &str, referenced: bool) {
        if !referenced && matches!(self.stream, super::report::ContentStream::Unnameable) {
            return;
        }
        if let Font::Program(program) = font
            && let Some(supplied) = program.supplied_widths()
        {
            self.note(Unsupported::Font {
                detail: supplied.detail(name),
            });
        }
    }

    /// Says that a simple font outside §9.6.2.2's fourteen states no `/FontDescriptor`, which
    /// ISO 32000-2 Table 109 requires of it, so the face it is drawn from was chosen without the
    /// metrics §9.8.1 gives a descriptor to inform that choice (ADR 3119). Said once per font per
    /// page, and not for this reader's own stand-in, as [`Self::note_supplied_widths`] argues.
    fn note_missing_descriptor(&mut self, font: &Font, name: &str, referenced: bool) {
        if !referenced && matches!(self.stream, super::report::ContentStream::Unnameable) {
            return;
        }
        if let Font::Program(program) = font
            && program.states_no_descriptor()
        {
            self.note(Unsupported::Font {
                detail: pdf_font::LoadedFont::missing_descriptor_detail(name),
            });
        }
    }

    /// Says which of `pdf-font`'s `CMap` bounds cut this font's mapping short.
    ///
    /// ADR 0963: a bound that discards a mapping the file stated makes §9.7.6.2's lookup fail
    /// for codes the producer mapped, and §9.7.6.3 then draws CID 0 — so the page shows
    /// `.notdef` where a glyph belongs and nothing else in the answer says why. Raised as a
    /// bound rather than as a font fault because the font loaded: what is missing is a limit
    /// this program set, which is what `Unsupported::LimitReached` is for.
    fn note_cmap_truncation(&mut self, font: &Font) {
        if let Font::Program(program) = font
            && let Some(limit) = program.cmap_truncated()
        {
            self.note(Unsupported::LimitReached { limit });
        }
    }

    /// Says in this page's report each class of repair `pdf-font` logged loading the font
    /// (review 2194's T04, ADR 6261).
    ///
    /// The document's channel heard of each once, where the font was loaded; the page that
    /// selects the font draws what was repaired, so it says so as well, once a page, as every
    /// other note here is said: at the first `Tf` of this page that selects the font, whether
    /// it was loaded for this page or served from the cache that outlives it. Not logged again,
    /// since the load logged it at the font's own site. One class is left out because the
    /// page already says its fault in words of its own (ADR 6213's decision 3): the unreadable
    /// program, as the refusal that names the substitute face. A bound that cut the font's
    /// `/ToUnicode` is no repair, and is [`Self::note_to_unicode_truncation`]'s limit.
    fn say_font_repairs(&mut self, font: &Font) {
        if let Font::Program(program) = font {
            for class in program.repaired() {
                if class.name != pdf_font::repair::PROGRAM_UNREADABLE.name {
                    self.unsupported.repair(class);
                }
            }
        }
    }

    /// Says which of `pdf-font`'s `/ToUnicode` bounds cut one of this font's Unicode tables
    /// short.
    ///
    /// ADR 0971: the sibling of [`Self::note_cmap_truncation`], over the second parser that
    /// reads the same carried files. A `/ToUnicode` mapping the bound discarded is a code
    /// §9.10.2 then cannot name — and where the font is a composite one whose program the
    /// document did not embed, §9.7.4.2 makes that map the *only* route to a glyph ("CIDs shall
    /// not participate in glyph selection"), so the page loses the mark as well as the text.
    /// Raised as a bound rather than as a font fault for the same reason its sibling is: the
    /// font loaded, and what is missing is a limit this program set.
    fn note_to_unicode_truncation(&mut self, font: &Font) {
        if let Font::Program(program) = font
            && let Some(limit) = program.to_unicode_truncated()
        {
            self.note(Unsupported::LimitReached { limit });
        }
    }

    /// The font a resource dictionary states directly, or one of §9.6.2.2's fourteen selected by
    /// its own name with no resource stated: one font wherever the page states it so, by the
    /// `digest` of what it states ([`FontOrigin::stated`]), and so loaded once for the page as an
    /// object is (ADR 10662).
    ///
    /// One selected in a stream nothing can name is kept apart. Such a stream is a construction of
    /// this reader's, where what the load has to say of the font is left unsaid
    /// ([`Self::note_supplied_widths`]), so the page's own stream loads it again and says it.
    ///
    /// Kept beside [`Interpreter::fonts`] and not in it: every saved graphics state and every show
    /// copies or compares a [`FontKey`], and one that shares an allocation costs each a branch.
    fn stated_font(
        &mut self,
        digest: &Arc<[u8; 32]>,
        dict: &Dictionary,
        name: &str,
    ) -> Option<Font> {
        let constructed = matches!(self.stream, super::report::ContentStream::Unnameable);
        let under = (Arc::clone(digest), constructed);
        if let Some(kept) = self.stated_fonts.get(&under) {
            return kept.clone();
        }
        let font = self.load_font(None, Some(dict), name);
        self.stated_fonts.insert(under, font.clone());
        font
    }

    /// Loads a font, caching it under `key`, which is what `Tf` and Table 57's `/Font` share.
    ///
    /// §8.4.1's NOTE 1 gives most graphics state parameters two routes, and this is the one
    /// where the two do not name the same thing: `Tf` names a *resource*, and Table 57's
    /// `/Font` is "an indirect reference to a font dictionary" instead. A cache keyed only by
    /// the resource name therefore has nowhere to put the second, and a document's
    /// `/ExtGState` font would be reported rather than loaded.
    /// `key` is `None` where there is no object to keep the font under: a font a resource
    /// dictionary states directly, which [`Self::stated_font`] keeps, and no dictionary at all.
    fn load_font(
        &mut self,
        key: Option<FontKey>,
        dict: Option<&Dictionary>,
        name: &str,
    ) -> Option<Font> {
        if let Some(cached) = self.cached_font(key.as_ref(), name) {
            return cached;
        }

        let loaded = dict.map(|dict| pdf_font::LoadedFont::load(self.document, dict, name));

        let result = match loaded {
            Some(Ok(font)) => {
                let font = Font::Program(Arc::new(font));
                self.say_what_the_font_owes(&font, name, key.is_some());
                Some(font)
            }
            // A Type 3 font has no program for `pdf-font` to read: its glyphs are content
            // streams, so it is this crate that draws them (§9.6.4). The refusal there is
            // the hand-off rather than a failure, which is why this is not a report.
            Some(Err(pdf_font::FontError::Type3 { .. })) => {
                match dict.map(|dict| crate::type3::Type3Font::read(self.document, dict, name)) {
                    Some(Ok(font)) => {
                        let font = Font::Type3(Arc::new(font));
                        self.say_what_the_font_owes(&font, name, key.is_some());
                        Some(font)
                    }
                    Some(Err(error)) => {
                        self.note(Unsupported::Font {
                            detail: error.to_string(),
                        });
                        // Refused, and still positioned: §9.4.4's displacement is the
                        // dictionary's `/Widths` through its `/FontMatrix`, which the refusals for
                        // want of `/CharProcs` or `/Encoding` leave stated, so the codes this font
                        // cannot draw still move the pen and the next font's glyphs stay where the
                        // producer put them (ADR 8064). A font with no usable matrix states no
                        // glyph space for its widths and keeps no advance.
                        dict.and_then(|dict| {
                            crate::type3::Type3Font::metrics_only(self.document, dict)
                        })
                        .map(|font| Font::Type3(Arc::new(font)))
                    }
                    None => None,
                }
            }
            Some(Err(error)) => {
                // **A program present and unreadable is drawn from a substitute face**, as a
                // font naming no program is (ADR 0007): ISO 32000-2 §9.5 says the dictionary
                // carries "information that can be used to provide a substitute when the font
                // program is not available", and §9.9 counts a program this reader cannot read as
                // none (ADR 2619). The refusal is said all the same, with what stood in, because
                // the producer's shapes are not what the page shows (`doc/questions/A837`, ADR
                // 2870).
                let substitute = dict.and_then(|dict| {
                    pdf_font::LoadedFont::substitute_for_unreadable(
                        self.document,
                        dict,
                        name,
                        &error,
                    )
                });
                if let Some(substitute) = substitute {
                    self.note(Unsupported::Font {
                        detail: format!("{error}; drawn from a substitute face instead"),
                    });
                    let font = Font::Program(Arc::new(substitute));
                    self.note_cmap_truncation(&font);
                    self.note_to_unicode_truncation(&font);
                    self.note_supplied_widths(&font, name, key.is_some());
                    self.say_font_repairs(&font);
                    return self.kept(key, Some(font), true);
                }
                self.note(Unsupported::Font {
                    detail: error.to_string(),
                });
                // **The refusal is about the glyph program and not about the file's
                // arithmetic.** §9.2.4 NOTE 2 — "[s]toring this information in the font
                // dictionary, although redundant, enables a PDF processor to determine glyph
                // positioning without having to look inside the font program" — so the codes
                // this font cannot draw still displace the pen by what the document states,
                // and §9.4.4 still requires the text matrix to be updated for each of them.
                // Dropping that moved the *next* font's glyphs, which is a page drawn wrong
                // for a fault the page already reported elsewhere (ADR 1094).
                let font = dict
                    .and_then(|dict| pdf_font::LoadedFont::metrics_only(self.document, dict, name))
                    .map(|font| Font::Program(Arc::new(font)));
                // Its codes still advance, and where the dictionary states no `/Widths` the
                // advances are this reader's layout, said like every other route's (ADR 2898).
                if let Some(font) = &font {
                    self.note_supplied_widths(font, name, key.is_some());
                    self.say_font_repairs(font);
                }
                font
            }
            // No dictionary: the caller hands the sentence to the text state, and the first show
            // under it says it (see `font`).
            None => None,
        };
        let refused = result.as_ref().is_some_and(Font::is_metrics_only);
        self.kept(key, result, refused)
    }

    /// Keeps `result` in this page's cache under `key`, and in the cache that outlives the page
    /// unless the font stands for a refusal.
    ///
    /// **Not across pages, and that is the report rather than the cost.** `across` outlives the
    /// page and `cached_font` serves what it holds without reporting, so a font standing for a
    /// refused program kept there — the metrics-only font that draws nothing, or the substitute
    /// that draws in place of an unreadable program — would let page two draw it in silence, trap
    /// 5's own failure. The page-scoped cache is where it belongs: within one page the refusal
    /// has already been said once.
    fn kept(&mut self, key: Option<FontKey>, result: Option<Font>, refused: bool) -> Option<Font> {
        if let Some(key) = key {
            if let Some((across, font)) = self.across.zip(result.as_ref().filter(|_| !refused)) {
                across.keep(self.document, key.clone(), font);
            }
            self.fonts.insert(key, result.clone());
        }
        result
    }
}
