//! Which forms a `Do` need not read: decided once per form, bottom-up over the forms each one
//! reaches, and held for the rest of the interpretation.
//!
//! # Why a form may go unread
//!
//! ISO 32000-2 §8.10.1 lists what `Do` performs on a form, and its first and last steps are a save
//! and a restore:
//!
//! > a) Saves the current graphics state, as if by invoking the q operator (see 8.4.4, "Graphics
//! > state operators")
//!
//! > e) Restores the saved graphics state, as if by invoking the Q operator
//!
//! So nothing a form sets outlives it, and what a reading of it leaves behind is only what it
//! painted. Two questions follow, and each is asked of a form's bytes rather than of one reading
//! of it, so that the answer holds in every state the form is invoked in — which is what lets it be
//! held for the rest of the interpretation and lets a fan-out of `Do`s be read in time linear in
//! its forms rather than in its paths through them (review 2307's S04, `doc/questions/A1135`).
//!
//! - **Does it mark at all?** ([`Question::Markless`], ADRs 4075, 11184.) A form whose operators only set
//!   state, build a path and end it unpainted, and invoke forms of which the same is true, leaves
//!   nothing — no mark, no text, no report entry — wherever it is invoked, and is not read. One
//!   whose reading leaves besides a report the file earns the same way at every invocation is
//!   read once a page to say it and not again ([`Reading::ReadOnce`], ADR 4103). Text shown under a
//!   font the form's own `Tf` set to none is such a report: §9.3.1's Table 103 has a show draw with
//!   the font `Tf` set, so it draws nothing and selects nothing in any state (ADR 4183).
//! - **Does it leave anything but marks?** ([`Question::MarksOnly`], ADR 4076.) Step c) of the same
//!   list clips the form to its `/BBox`, and §8.5.4 makes a clip an
//!   intersection, so where the box, where the CTM puts it, and the clip in force do not meet,
//!   nothing the form paints lands anywhere. A form whose only effects are marks is then not read;
//!   one that shows text, opens marked content or names a structure parent is, because its text
//!   and its structure are a reader's whether or not its ink is visible.
//!
//! # What "decided from the bytes" has to mean
//!
//! A form is not read where reading it could have left something, in any state. So every operator
//! [`Question::Markless`] admits is admitted only with the operands Table 50's own table gives it —
//! a number where a number is wanted and exactly as many as it takes — because the interpreter
//! reports anything else, and a report is something a reading leaves. Likewise the dictionary of
//! every form *reached* is held to what its `Do` reads without a report: a `/Matrix` of six
//! numbers, a `/BBox` of four, no `/Group`, `/Measure`, `/OC`, `/Ref` or structure entry. The form
//! a page invokes is read up to its content by its own `Do` as always — its dictionary's effects
//! are that `Do`'s — and only its content is what is not read. A stream ended short or damaged
//! answers no to both questions, and is read; one lexed with a repair answers no to the second, and
//! to the first as its operators do, the repair being one of the reports below. A form that reaches
//! itself answers no to the second, and to the first answers as the forms of its cycle do together:
//! a cycle among forms that mark nothing invokes the same forms in every state, so it is a chain
//! with no bottom, and every reading of it reaches [`MAX_FORM_DEPTH`] (ADR 4167).
//!
//! # Which reports a form decided once may leave
//!
//! A report is a statement about the file, and the page's report and repair log are sets, so a
//! report said at one invocation is said for every invocation that would say it again. What makes
//! a report safe to say once is that it would be said again: that it depends on the form's bytes
//! and on what names it, and on nothing the invocation brings. Five kinds are, and are admitted
//! (ADR 4103, ADR 4183):
//!
//! - a `Do` whose name the resources do not define, or define as something other than a stream
//!   (Table 86's operand, which `draw_xobject` reports whatever the state, since a form decided
//!   here opens no marked content and states no `/OC` that could hide it);
//! - a reached form whose `/Matrix` or `/BBox` is not the numbers Table 93 asks for, or whose
//!   `/Resources` is not a dictionary — a repair logged at the content that invoked it;
//! - a keyword Table 50 does not list, which §7.8.2 makes an error outside a compatibility section,
//!   and a compatibility section is the stream's own (`BX` and `EX` are not admitted here);
//! - a repair lexing the stream needed, which `Interpreter::run` logs at the stream's own site;
//! - a show under a font the stream's own `Tf` set to none: the font name it reaches no font by,
//!   and the count of such shows — a count of invocations, which the reading's caller carries to
//!   every invocation it leaves unread ([`Said`]), so the page counts what every reading would.
//!
//! The reports that do depend on the invocation are left to the reading: the nesting past
//! [`MAX_FORM_DEPTH`], which depends on where the form is invoked; a show under the font the
//! invoker left in force, which the form's bytes do not decide; and a marked-content
//! sequence's record that a refusal happened inside it, which belongs to the sequence that invokes
//! the form — so a form not read raises in the sequence what its one reading raised.
//!
//! # A form whose reading reaches the bound
//!
//! Where [`Answer::Yes`]'s depth says a reading would reach [`MAX_FORM_DEPTH`], `Interpreter::run`
//! refuses the stream at the bound, and names it a cycle where that stream is on the chain of
//! streams being run already and a depth where it is not (ADR 1411). That report depends on the
//! invocation in exactly two things: the depth the form is invoked at, and which of the forms the
//! reading can reach are on the chain above it — nothing else a form that marks nothing does can
//! differ, since its `Do`s look up names in dictionaries no state selects. So such a form is read
//! once a page for each depth and each such set ([`Bound`]), and left unread at every later `Do` that
//! would read it the same way, raising what the reading raised. A fan-out that reaches the bound,
//! and a cycle of forms that mark nothing, are then read in time linear in their forms times the
//! depth, not in their paths (ADR 4167).
//!
//! The same holds of a form invoked where the clip admits none of its box. Its marks land nowhere,
//! but a reading that reaches the bound leaves the refusal besides, which is a report and not a
//! mark; so such a form is read once for each [`Bound`] too, and says its depth as every reading
//! would (ADR 4204).
//!
//! # Every form, at any depth
//!
//! Whether a form is admitted depends on every form it reaches, however far below: a form below
//! [`MAX_FORM_DEPTH`] is never read, but whether it marks decides whether the forms above it are
//! read at every path. So the forms are decided by a walk with a stack of its own rather than by
//! recursion, and each is decided once whatever its depth (ADR 4203).
//!
//! What either answer misses is a form that is read: the price of a missed answer is time, and the
//! time a hostile file can spend that way is the reader's to stop (ADR 1809, ADR 4077).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId, Stream};

use super::reader::{NestedContent, Operator, Strings, inline_dictionary};
use super::run::{Step, next_step};
use super::{GraphicsState, Interpreter, MAX_FORM_DEPTH, MAX_OPERANDS, MAX_STATE_DEPTH};

/// Which of the two questions a scan answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Question {
    /// Whether a form leaves nothing at all wherever it is invoked (ADR 4075).
    Markless,
    /// Whether everything a form leaves is a mark its `/BBox` confines (ADR 4076).
    MarksOnly,
}

/// What deciding one form found, for one question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    /// Yes, and the longest chain of forms below it that a reading would have entered: a form
    /// reaching none is `0`. [`Interpreter::run`] reports a nesting past [`MAX_FORM_DEPTH`], so a
    /// reading at a depth that would have reached it is a reading that leaves a report.
    ///
    /// `reports` is whether a reading leaves a report the file earns the same way at every
    /// invocation (ADR 4103) — the module's kinds, here or in a form below.
    Yes { below: usize, reports: bool },
    /// No — or not decidable from the bytes, which is the same answer.
    No,
}

/// A form as it is remembered: the stream, held so that no other allocation can take its address
/// while the answer stands, and the dictionary its names were looked up in.
#[derive(Debug, Clone)]
struct Known {
    /// Held, not read: the key is this allocation's address.
    _stream: Arc<Stream>,
    /// Held for the same reason, where the form names the page's resources by omitting its own.
    _resources: Arc<Dictionary>,
    /// The answer.
    answer: Answer,
    /// The stream as `Interpreter::run`'s chain names it, the address of its bytes; `None` where
    /// it does not decode (a form that does not decode is never on the chain).
    identity: Option<usize>,
    /// The forms its `Do`s reach, as keys of the same table: what [`Bound`] follows.
    reaches: Vec<FormKey>,
}

/// A form's key in [`FormVerdicts`]: its stream's address and the page resources' address.
type FormKey = (usize, usize);

/// What the report a reading leaves of a chain that does not end depends on: the depth the form's
/// content is read at, and those of the streams on the chain above it that the form can reach —
/// sorted, as `Interpreter::run`'s question of the chain is one of membership (ADR 4167) — with
/// whether each was begun as the form is being begun, and whether the clip admits anything, which
/// decide where the chain is cut and where it ends (ADR 10506).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Bound {
    /// `Interpreter::nesting` at the `Do`.
    nesting: usize,
    /// The chain's streams the form reaches, as identities, and whether each was begun alike.
    reached_on_chain: Box<[(usize, bool)]>,
    /// Whether the clip the form is begun in admits nothing.
    clipped_away: bool,
}

/// The form a `Do` names, as the page's reports of its one reading know it: the question it was
/// decided under, the stream's address and the page resources' address, as [`FormVerdicts`] keys
/// them, the object the `Do` reached it through, which is the content site the reading's own `Do`s
/// log at, and — for a reading that reaches the bound — the [`Bound`] it reaches it under.
type SaidKey = (Question, usize, usize, Option<ObjectId>, Option<Bound>);

/// What the one reading of a form read once for its reports left: what an invocation left unread
/// adds to the page's tallies, so that the page's report is the one every reading would have made.
#[derive(Debug, Clone, Copy)]
pub(super) struct Said {
    /// The notes it raised, which the marked-content sequence enclosing the `Do` records.
    pub(super) notes: usize,
    /// The shows it counted with no font in force (ADR 4183): a count of operations, which
    /// §8.10.1's reading of the form at every `Do` makes once per invocation.
    pub(super) shows: usize,
}

/// What a `Do` does with a form's content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Reading {
    /// Read it, as every form not decided here is read.
    Read,
    /// Leave it unread: it leaves nothing, or nothing this page does not hold already.
    Unread,
    /// Read it this once: it leaves reports the file earns at every invocation and nothing else,
    /// and this page holds none of them yet. [`Interpreter::said`] records the reading.
    ReadOnce(SaidKey),
}

/// One interpretation's answers, one table per question.
///
/// A key is the stream's address and the page resources' address. The second is there because
/// a form that omits `/Resources` looks its names up in the page's dictionary (Table 93), and an
/// imported page (§8.10.4) is read under another one; both are held in the entry, so neither
/// address can be reused while the answer stands.
#[derive(Debug, Clone, Default)]
pub(super) struct FormVerdicts {
    /// Answers to [`Question::Markless`].
    markless: HashMap<FormKey, Known>,
    /// Answers to [`Question::MarksOnly`].
    marks_only: HashMap<FormKey, Known>,
    /// The forms read once for their reports (ADR 4103), each with what its reading left. No stream
    /// is held here: a key is in this table only once the question's table holds its stream and
    /// its resources under the same two addresses.
    said: HashMap<SaidKey, Said>,
    /// The identities each form whose reading reaches the bound can reach, found once a page.
    reached: HashMap<(Question, FormKey), Arc<HashSet<usize>>>,
}

impl FormVerdicts {
    /// The table for `question`.
    fn table(&mut self, question: Question) -> &mut HashMap<FormKey, Known> {
        match question {
            Question::Markless => &mut self.markless,
            Question::MarksOnly => &mut self.marks_only,
        }
    }
}

/// A form being decided: its own stream's scan, and what the forms it invokes have said so far.
///
/// [`Interpreter::decide`] walks the forms a form reaches depth first with a stack of these rather
/// than by recursion, so that no depth of forms ends the walk early (ADR 4203), and finds the
/// cycles among them as Tarjan's strongly connected components: `order` is when the form was
/// entered, and `low` the earliest form still open that it reaches.
struct Frame {
    /// The form.
    key: FormKey,
    /// Its stream, held for [`Known`].
    stream: Arc<Stream>,
    /// When it was entered, counting from the first form of this walk.
    order: usize,
    /// The earliest `order` of a form still open that this one reaches.
    low: usize,
    /// Whether it reaches a form still open: a cycle runs through it.
    cyclic: bool,
    /// Whether its own operators, and every form it invokes so far, are admitted.
    admitted: bool,
    /// Whether a reading leaves a report the file earns at every invocation (ADR 4103).
    reports: bool,
    /// The longest chain of forms below it so far.
    below: usize,
    /// Its stream's identity on `Interpreter::run`'s chain.
    identity: Option<usize>,
    /// The forms its `Do`s invoke, in the order they do.
    invoked: Vec<(FormKey, Arc<Stream>)>,
    /// How many of [`Self::invoked`] have been asked.
    next: usize,
    /// How long the walk's list of forms waiting on a component was when this one was entered.
    waiting_from: usize,
}

impl Frame {
    /// Takes in the answer of a form it invokes whose own component is decided.
    fn absorb(&mut self, answer: Answer) {
        match answer {
            Answer::Yes { below, reports } => {
                self.below = self.below.max(below.saturating_add(1));
                self.reports |= reports;
            }
            Answer::No => self.admitted = false,
        }
    }
}

/// A form whose answer waits on the component it belongs to: what [`Known`] will hold of it.
struct Waiting {
    /// The form.
    key: FormKey,
    /// Its stream.
    stream: Arc<Stream>,
    /// Its identity on the chain.
    identity: Option<usize>,
    /// The forms it reaches.
    reaches: Vec<FormKey>,
}

/// What one walk of [`Interpreter::decide`] carries besides its stack.
#[derive(Default)]
struct Walk {
    /// The forms entered and not yet decided, each with its `order`.
    open: HashMap<FormKey, usize>,
    /// The forms left, finished, whose component is still open.
    waiting: Vec<Waiting>,
    /// How many forms have been entered.
    entered: usize,
}

/// An operand that is a number, as Table 50's operators that take numbers want it.
const fn is_number(operand: &Object) -> bool {
    matches!(operand, Object::Integer(_) | Object::Real(_))
}

/// `operands` is exactly `count` numbers.
fn numbers(operands: &[Object], count: usize) -> bool {
    operands.len() == count && operands.iter().all(is_number)
}

/// Whether `operands` are what Table 107 gives the show `operator`: a string, two numbers and a
/// string, or one array of strings and numbers — which the content reader hands over between two
/// nulls (`run::operands::FlatArray`).
fn shows_operands(operator: Operator, operands: &[Object]) -> bool {
    match operator {
        Operator::ShowText | Operator::NextLineShowText => {
            matches!(operands, [Object::String(_)])
        }
        Operator::NextLineShowTextSpaced => {
            matches!(operands, [word, character, Object::String(_)]
                if is_number(word) && is_number(character))
        }
        Operator::ShowTextAdjusted => match operands {
            [Object::Null, elements @ .., Object::Null] => elements
                .iter()
                .all(|element| matches!(element, Object::String(_)) || is_number(element)),
            _ => false,
        },
        _ => false,
    }
}

/// Whether `operator` is one a path object that paints nothing is made of.
const fn is_of_a_path(operator: Operator) -> bool {
    matches!(
        operator,
        Operator::MoveTo
            | Operator::LineTo
            | Operator::CurveTo
            | Operator::CurveInitialReplicated
            | Operator::CurveFinalReplicated
            | Operator::ClosePath
            | Operator::Rectangle
            | Operator::EndPath
            | Operator::Clip
            | Operator::ClipEvenOdd
    )
}

/// Whether a `Tf` with `operands`, read under `resources`, sets no font in any state (ADR 4183).
///
/// `Tf` sets the font its name finds (§9.3.1's Table 103), through §7.8.3's `/Font` subdictionary
/// or as one of §9.6.2.2's fourteen, which this reader holds whatever the resources say
/// (`super::font`). So a name that neither reaches sets none — and an entry present that is not a
/// font dictionary is not taken here, because a host may draw it in a substitute face (ADR 2612).
fn sets_no_font(document: &Document, operands: &[Object], resources: &Dictionary) -> bool {
    let [Object::Name(name), size] = operands else {
        return false;
    };
    if !is_number(size) {
        return false;
    }
    if name
        .as_str()
        .is_some_and(pdf_font::standard::is_standard_name)
    {
        return false;
    }
    match document.get_key(resources, "Font") {
        Object::Null => true,
        Object::Dictionary(fonts) => fonts.get_by_name(name).is_none(),
        _ => false,
    }
}

/// What one scan carries from operator to operator.
#[derive(Debug, Default)]
struct Scan {
    /// `q` without its `Q` so far.
    saved: usize,
    /// Whether a path is being built: §8.5.2's path object, which `n` ends.
    in_path: bool,
    /// Whether `W` or `W*` waits for the operator that ends the path.
    clip_pending: bool,
    /// What the text state is known to be.
    text: TextScan,
    /// Whether a reading leaves a report the file earns at every invocation (ADR 4103).
    reports: bool,
    /// The forms its `Do`s invoke, in the order they do, a run of one form held once: decided
    /// after the scan, by [`Interpreter::decide`]'s walk.
    invoked: Vec<(FormKey, Arc<Stream>)>,
}

/// What one scan knows of §9.3's text state and §9.4.1's text object (ADR 4183).
#[derive(Debug, Default)]
struct TextScan {
    /// Whether a text object is open: `BT` without its `ET`.
    open: bool,
    /// Whether the font in force is one this stream's own `Tf` set to nothing, rather than the
    /// invoker's, which the scan cannot see.
    no_font: bool,
    /// [`Self::no_font`] at each `q` not yet restored, which its `Q` puts back.
    no_font_saved: Vec<bool>,
}

/// What a scan of one stream whose own operators are admitted found.
struct Scanned {
    /// Whether a reading leaves a report the file earns at every invocation (ADR 4103).
    reports: bool,
    /// The stream's identity on `Interpreter::run`'s chain.
    identity: Option<usize>,
    /// The forms its `Do`s invoke.
    invoked: Vec<(FormKey, Arc<Stream>)>,
}

impl Interpreter<'_> {
    /// Whether the content of `stream`, a form whose `Do` has read its dictionary and which the
    /// `Do` reached through `named`, is read at the current depth.
    ///
    /// Unread where it leaves nothing in any state it is invoked in (ADR 4075), or where it leaves
    /// besides only reports the file earns at every invocation and this page has read it once
    /// already, in which case the notes its reading raised are raised again for the sequence that
    /// encloses this `Do` (ADR 4103). A form whose reading reaches [`MAX_FORM_DEPTH`] is so for each
    /// [`Bound`] it is read under (ADR 4167).
    ///
    /// Always read wherever a ledger is kept: a ledger asks for every lookup every route makes,
    /// and a form not read makes none (ADR 1055).
    pub(super) fn form_reading(
        &mut self,
        stream: &Arc<Stream>,
        named: Option<ObjectId>,
        state: &GraphicsState,
    ) -> Reading {
        // A form `run` refuses before its content is read is refused in words that name the label
        // this `Do` invoked it by (ADR 4104): two labels for one stream are two reports, and the
        // refusal costs nothing to make again.
        if self.ledger.is_some() || self.run_refuses(stream, state) {
            return Reading::Read;
        }
        match self.decide(Question::Markless, stream) {
            Answer::Yes { below, reports } => {
                self.reading_once((Question::Markless, stream, named), state, below, reports)
            }
            Answer::No => Reading::Read,
        }
    }

    /// What a `Do` does with the content of `stream`, a form invoked where the clip admits none of
    /// its `/BBox`: `None` where it leaves more than marks and is read as any form is (ADR 4076).
    ///
    /// Its marks land nowhere, so a form that leaves nothing but marks is not read — except where a
    /// reading reaches [`MAX_FORM_DEPTH`], which `run` refuses with a report, and a report is not a
    /// mark. There it is read once for each [`Bound`], as [`Self::form_reading`] reads a form that
    /// marks nothing (ADR 4204): every form it invokes is invoked under the same empty clip, so the
    /// refusal at the bound is all a reading leaves that depends on the invocation.
    pub(super) fn culled_reading(
        &mut self,
        stream: &Arc<Stream>,
        named: Option<ObjectId>,
        state: &GraphicsState,
    ) -> Option<Reading> {
        if self.ledger.is_some() || self.run_refuses(stream, state) {
            return None;
        }
        match self.decide(Question::MarksOnly, stream) {
            Answer::Yes { below, .. } => {
                Some(self.reading_once((Question::MarksOnly, stream, named), state, below, false))
            }
            Answer::No => None,
        }
    }

    /// Whether `Interpreter::run` refuses the form before reading it: at the depth bound, where it
    /// closes a chain on itself, or where the page has had its rounds (`super::closed_chain`).
    fn run_refuses(&self, stream: &Arc<Stream>, state: &GraphicsState) -> bool {
        let identity = stream.data.as_ptr().addr();
        self.nesting >= MAX_FORM_DEPTH
            || (self.is_inside(identity)
                && (self.rounds.are_spent()
                    || self.closes_a_chain(identity, state, self.circumstance(None))))
    }

    /// How a form `question` answered yes of, `below` forms deep and leaving `reports`, is read at
    /// the current depth: not at all where it leaves nothing, and otherwise once a page for each
    /// label and each [`Bound`] its reading reaches (ADR 4103, ADR 4167).
    fn reading_once(
        &mut self,
        (question, stream, named): (Question, &Arc<Stream>, Option<ObjectId>),
        state: &GraphicsState,
        below: usize,
        reports: bool,
    ) -> Reading {
        let form = self.form_key(stream);
        // The form's own content is read at `self.nesting`, and the deepest form below it one
        // level per form further down; `run` reports a reading at `MAX_FORM_DEPTH`, and what it
        // reports there is the [`Bound`]'s to say (ADR 4167).
        let bound = if self.nesting.saturating_add(below) >= MAX_FORM_DEPTH {
            Some(Bound {
                nesting: self.nesting,
                reached_on_chain: self.reached_on_chain(question, form, state),
                clipped_away: self.is_clipped_away(state),
            })
        } else if reports {
            None
        } else {
            return Reading::Unread;
        };
        let key = (question, form.0, form.1, named, bound);
        match self.forms.said.get(&key) {
            Some(&Said { notes, shows }) => {
                self.notes_raised = self.notes_raised.saturating_add(notes);
                self.text_operations = self.text_operations.saturating_add(shows);
                Reading::Unread
            }
            None => Reading::ReadOnce(key),
        }
    }

    /// `stream`'s key in [`FormVerdicts`], under the page's resources now in force.
    fn form_key(&self, stream: &Arc<Stream>) -> FormKey {
        (
            Arc::as_ptr(stream) as usize,
            Arc::as_ptr(&self.page_resources) as usize,
        )
    }

    /// The streams on the chain above a `Do` that `form` can reach, sorted: what `run`'s question at
    /// the bound — is the stream there on the chain already — asks of the chain above the form.
    ///
    /// The forms `form` reaches are found once a page, by following [`Known::reaches`] through the
    /// table of the question it was decided under, which a form whose answer is yes has filled for
    /// every form below it.
    fn reached_on_chain(
        &mut self,
        question: Question,
        form: FormKey,
        state: &GraphicsState,
    ) -> Box<[(usize, bool)]> {
        let reached = if let Some(reached) = self.forms.reached.get(&(question, form)) {
            Arc::clone(reached)
        } else {
            let table = self.forms.table(question);
            let mut identities = HashSet::new();
            let mut visited = HashSet::new();
            let mut pending: Vec<FormKey> = table
                .get(&form)
                .map_or_else(Vec::new, |known| known.reaches.clone());
            while let Some(next) = pending.pop() {
                if !visited.insert(next) {
                    continue;
                }
                if let Some(known) = table.get(&next) {
                    identities.extend(known.identity);
                    pending.extend(known.reaches.iter().copied());
                }
            }
            let reached = Arc::new(identities);
            self.forms
                .reached
                .insert((question, form), Arc::clone(&reached));
            reached
        };
        let circumstance = self.circumstance(None);
        let mut on_chain: Vec<(usize, bool)> = self
            .chain
            .iter()
            .filter_map(|running| Some((running.stream?, running)))
            .filter(|(stream, _)| reached.contains(stream))
            .map(|(stream, running)| (stream, self.begins_alike(running, state, circumstance)))
            .collect();
        on_chain.sort_unstable();
        on_chain.dedup();
        on_chain.into_boxed_slice()
    }

    /// Records that the form [`Reading::ReadOnce`] named was read, leaving `left`: every later
    /// invocation on this page is left unread.
    pub(super) fn said(&mut self, key: SaidKey, left: Said) {
        self.forms.said.insert(key, left);
    }

    /// The answer to `question` for `stream`, found at most once per interpretation together with
    /// the answer of every form it reaches.
    ///
    /// The forms are walked depth first on a stack of [`Frame`]s rather than by recursion, so the
    /// walk's own depth costs heap and not the thread's stack, and every form is decided whatever
    /// its depth: [`MAX_FORM_DEPTH`] bounds a reading, and a scan that stopped there would leave the
    /// forms below it undecided and every path to them read (ADR 4203).
    ///
    /// A cycle is decided as one (ADR 4167). Every form of a cycle reaches every other, so whether
    /// it marks is one answer for all of them: the walk finds each cycle as a strongly connected
    /// component, and the form it entered the component by answers for every form of it when its
    /// own forms are all asked. Asked whether it marks, a cycle among forms that mark nothing
    /// invokes the same forms in every state (their names are looked up in dictionaries no state
    /// selects), so it is a chain with no bottom and every reading of it reaches
    /// [`MAX_FORM_DEPTH`]; asked whether it leaves only marks, it is read, where it is reported.
    fn decide(&mut self, question: Question, stream: &Arc<Stream>) -> Answer {
        let root = self.form_key(stream);
        if let Some(known) = self.forms.table(question).get(&root) {
            return known.answer;
        }
        let mut walk = Walk::default();
        let mut frames = vec![self.enter(question, root, Arc::clone(stream), &mut walk)];
        loop {
            let Some(frame) = frames.last_mut() else {
                // The root's frame is the last to leave, and it returns below.
                return Answer::No;
            };
            // A form already answered no needs no more of its forms asked.
            if frame.admitted
                && let Some((form, form_stream)) = frame.invoked.get(frame.next).cloned()
            {
                frame.next = frame.next.saturating_add(1);
                if let Some(known) = self.forms.table(question).get(&form) {
                    frame.absorb(known.answer);
                } else if let Some(&order) = walk.open.get(&form) {
                    frame.low = frame.low.min(order);
                    frame.cyclic = true;
                } else {
                    let entered = self.enter(question, form, form_stream, &mut walk);
                    frames.push(entered);
                }
                continue;
            }
            let Some(done) = frames.pop() else {
                return Answer::No;
            };
            let mut reaches: Vec<FormKey> = done.invoked.iter().map(|(form, _)| *form).collect();
            reaches.sort_unstable();
            reaches.dedup();
            if done.low < done.order {
                // A form of a component still open: the form that invoked it is of the same
                // component, and what this one found is that component's to answer with.
                walk.waiting.push(Waiting {
                    key: done.key,
                    stream: done.stream,
                    identity: done.identity,
                    reaches,
                });
                if let Some(parent) = frames.last_mut() {
                    parent.low = parent.low.min(done.low);
                    parent.cyclic = true;
                    parent.admitted &= done.admitted;
                    parent.reports |= done.reports;
                }
                continue;
            }
            let answer = match (done.admitted, done.cyclic, question) {
                (false, _, _) | (true, true, Question::MarksOnly) => Answer::No,
                (true, true, Question::Markless) => Answer::Yes {
                    below: MAX_FORM_DEPTH,
                    reports: done.reports,
                },
                (true, false, _) => Answer::Yes {
                    below: done.below,
                    reports: done.reports,
                },
            };
            let members = walk.waiting.split_off(done.waiting_from);
            let decided = std::iter::once(Waiting {
                key: done.key,
                stream: done.stream,
                identity: done.identity,
                reaches,
            })
            .chain(members);
            let resources = Arc::clone(&self.page_resources);
            for member in decided {
                walk.open.remove(&member.key);
                self.forms.table(question).insert(
                    member.key,
                    Known {
                        _stream: member.stream,
                        _resources: Arc::clone(&resources),
                        answer,
                        identity: member.identity,
                        reaches: member.reaches,
                    },
                );
            }
            match frames.last_mut() {
                Some(parent) => parent.absorb(answer),
                None => return answer,
            }
        }
    }

    /// Enters `form` on a walk of [`Self::decide`]: scans its stream and opens its frame.
    fn enter(
        &mut self,
        question: Question,
        form: FormKey,
        stream: Arc<Stream>,
        walk: &mut Walk,
    ) -> Frame {
        let order = walk.entered;
        walk.entered = walk.entered.saturating_add(1);
        walk.open.insert(form, order);
        let scanned = self.scan(question, &stream);
        Frame {
            key: form,
            stream,
            order,
            low: order,
            cyclic: false,
            admitted: scanned.is_some(),
            reports: scanned.as_ref().is_some_and(|scanned| scanned.reports),
            below: 0,
            identity: scanned.as_ref().and_then(|scanned| scanned.identity),
            invoked: scanned.map_or_else(Vec::new, |scanned| scanned.invoked),
            next: 0,
            waiting_from: walk.waiting.len(),
        }
    }

    /// Reads `stream`'s content once, as tokens, and answers `question` of its own operators:
    /// `None` where it is no, and otherwise what [`Scanned`] holds — among it the forms its `Do`s
    /// invoke, which [`Self::decide`] asks next.
    fn scan(&mut self, question: Question, stream: &Arc<Stream>) -> Option<Scanned> {
        // The dictionary `draw_shown_xobject` would look the form's names up in: its own
        // `/Resources`, or the page's where it states none (Table 93; ADR 0255).
        let stated = self.document.get_key(&stream.dict, "Resources");
        // not a repair: Table 93's own fallback, the one `draw_shown_xobject` takes, which that
        //   `Do` logs where the entry is malformed.
        let resources = stated
            .as_dict()
            .cloned()
            .unwrap_or_else(|| self.page_resources.as_ref().clone());
        // not a repair: a form that does not decode is not decided, and its `Do` reads it and says so.
        let Ok(content) = NestedContent::of(self.document, stream, String::new()) else {
            return None;
        };
        if content.stated_damage().is_some() || content.identity().is_none() {
            return None;
        }
        let mut reader = content.reader();
        let mut pending: Vec<Object> = Vec::new();
        let mut array_depth = 0usize;
        let empty_string: Arc<[u8]> = Arc::from(&[][..]);
        let mut scan = Scan::default();
        let decided = loop {
            match next_step::<true>(
                &mut reader,
                Strings::Read,
                &mut pending,
                &mut array_depth,
                &empty_string,
            ) {
                Step::End => break true,
                Step::Operand => {}
                Step::Dictionary => {
                    if pending.len() >= MAX_OPERANDS {
                        break false;
                    }
                    pending.push(Object::Dictionary(inline_dictionary(&mut reader)));
                }
                // A keyword Table 50 does not list is §7.8.2's error, reported where no `BX` of
                // the stream's own is open — and none is, since `BX` is not admitted — and the
                // interpreter drops it with its operands: a report the file earns at every reading.
                Step::Unknown(_) if question == Question::Markless => {
                    scan.reports = true;
                    pending.clear();
                }
                // One unknown where only marks are asked about, one inside an array, or one operand
                // too many: each is a report where the stream is read.
                Step::Unknown(_) | Step::InsideAnArray(_) | Step::TooManyOperands => break false,
                Step::Operator(operator) => {
                    let admitted = match question {
                        Question::Markless => {
                            self.admits_unmarked(operator, &pending, &resources, &mut scan)
                        }
                        Question::MarksOnly => {
                            self.admits_marks(operator, &pending, &resources, &mut scan)
                        }
                    };
                    if !admitted {
                        break false;
                    }
                    pending.clear();
                }
            }
        };
        // What a windowed read met on the way — a bound reached, a filter that failed — is a
        // reading's report, so a stream that met it is read. What lexing it repaired is a class
        // `run` logs at the stream's own site, whatever invoked it, and the log holds it once: the
        // module's third kind, where only whether a form marks is asked (ADR 4183).
        let repaired = !reader.lexical_repairs().is_empty()
            || reader.cuts(self.content_site()).next().is_some();
        if repaired {
            scan.reports = true;
        }
        let clean =
            reader.take_issues().is_empty() && (question == Question::Markless || !repaired);
        // A path the stream ends inside is left as `n` would leave it: §8.10.1 makes a form "a
        // self-contained description", so the path does not reach the stream that invoked it, and
        // `report_leftover` says nothing of it — unlike a pending clip or an open text object,
        // each of which it reports (ADR 6109).
        let ended = pending.is_empty() && !scan.clip_pending && !scan.text.open;
        let whole = match question {
            // The interpreter reports a `Q` with nothing saved, and a `q` it could not save.
            Question::Markless => ended && scan.saved == 0,
            Question::MarksOnly => true,
        };
        (decided && clean && whole).then(|| Scanned {
            reports: scan.reports,
            identity: content.identity(),
            invoked: scan.invoked,
        })
    }

    /// Whether `resources` name no colour space, so that a device colour is read without one of
    /// §8.6.5.6's defaults, whose own object can be refused or repaired and is then reported.
    fn names_no_space(&self, resources: &Dictionary) -> bool {
        self.document.get_key(resources, "ColorSpace").is_null()
    }

    /// Whether `operator` with `operands` leaves nothing behind a form's restore (ADR 4075).
    ///
    /// The operators admitted, each with Table 50's operands and nothing else: §8.4.4's `q`, `Q`
    /// and `cm`; Table 56's `w`, `J`, `j`, `M` and `i`; Table 58's path construction; Table 59's
    /// `n`, which ends a path and paints nothing; Table 60's `W` and `W*`, whose clip §8.5.4 applies
    /// only to what is painted after it; §9.4.1's `BT` and `ET`, Table 103's text state operators
    /// and Table 106's positioning, which set state a text object discards; a `Tf` that sets no
    /// font, and Table 107's shows after it (ADR 4183); Table 73's `g`, `rg` and `k` and their stroking
    /// three, which set a colour or, in §8.6.8's two uncoloured circumstances, are ignored
    /// ([`Self::names_no_space`]); and `Do` of a form of which all of this is
    /// true. What is left out is left out because it marks, because its reading can report
    /// something in some state (a colour in a space the resources name, a `gs`
    /// naming a resource), or because a reader can see it without ink (text in a font, marked
    /// content).
    fn admits_unmarked(
        &mut self,
        operator: Operator,
        operands: &[Object],
        resources: &Dictionary,
        scan: &mut Scan,
    ) -> bool {
        // §8.5.2's path object: once begun, only path construction, a clip and `n` may follow.
        if scan.in_path && !is_of_a_path(operator) {
            return false;
        }
        match operator {
            Operator::Save => {
                scan.saved = scan.saved.saturating_add(1);
                scan.text.no_font_saved.push(scan.text.no_font);
                operands.is_empty() && scan.saved < MAX_STATE_DEPTH
            }
            Operator::Restore => {
                scan.saved = scan.saved.saturating_sub(1);
                // Every `q` saved the font beside it, so a `Q` that finds none restores nothing,
                // which the interpreter reports.
                let Some(no_font) = scan.text.no_font_saved.pop() else {
                    return false;
                };
                scan.text.no_font = no_font;
                operands.is_empty()
            }
            Operator::Concatenate => numbers(operands, 6),
            Operator::LineWidth
            | Operator::MiterLimit
            | Operator::Flatness
            | Operator::CharSpacing
            | Operator::WordSpacing
            | Operator::HorizontalScaling
            | Operator::Leading
            | Operator::Rise => numbers(operands, 1),
            Operator::LineCap | Operator::LineJoin => {
                matches!(operands, [Object::Integer(_)])
            }
            Operator::MoveTo | Operator::LineTo => {
                scan.in_path = true;
                numbers(operands, 2)
            }
            Operator::CurveTo => {
                scan.in_path = true;
                numbers(operands, 6)
            }
            Operator::CurveInitialReplicated
            | Operator::CurveFinalReplicated
            | Operator::Rectangle => {
                scan.in_path = true;
                numbers(operands, 4)
            }
            Operator::ClosePath => scan.in_path && operands.is_empty(),
            Operator::Clip | Operator::ClipEvenOdd => {
                scan.clip_pending = true;
                scan.in_path && operands.is_empty()
            }
            Operator::EndPath => {
                let ended = scan.in_path;
                scan.in_path = false;
                scan.clip_pending = false;
                ended && operands.is_empty()
            }
            Operator::XObject => self.admits_form(Question::Markless, operands, resources, scan),
            Operator::BeginText => {
                let opened = !scan.text.open;
                scan.text.open = true;
                opened && operands.is_empty()
            }
            Operator::EndText => {
                let closed = scan.text.open;
                scan.text.open = false;
                closed && operands.is_empty()
            }
            Operator::Font => {
                scan.text.no_font = sets_no_font(self.document, operands, resources);
                scan.text.no_font
            }
            Operator::RenderMode => matches!(operands, [Object::Integer(0..=7)]),
            Operator::FillGray
            | Operator::StrokeGray
            | Operator::FillRgb
            | Operator::StrokeRgb
            | Operator::FillCmyk
            | Operator::StrokeCmyk => {
                let takes = operator.operand_count();
                takes.is_some_and(|takes| numbers(operands, takes))
                    && self.names_no_space(resources)
            }
            Operator::MoveText | Operator::MoveTextSetLeading => {
                scan.text.open && numbers(operands, 2)
            }
            Operator::TextMatrix => scan.text.open && numbers(operands, 6),
            Operator::NextLine => scan.text.open && operands.is_empty(),
            // §9.3.1's Table 103 has a show draw with the font `Tf` set, and this stream's own `Tf`
            // set none: the show draws nothing and selects nothing in any state, and is counted
            // (`text::show`) — a count the reading's caller carries to every invocation it leaves
            // unread ([`Said`]).
            Operator::ShowText
            | Operator::ShowTextAdjusted
            | Operator::NextLineShowText
            | Operator::NextLineShowTextSpaced => {
                scan.reports = true;
                scan.text.open && scan.text.no_font && shows_operands(operator, operands)
            }
            _ => false,
        }
    }

    /// Whether `operator` leaves nothing but marks (ADR 4076).
    ///
    /// Excluded: Table 107's four text-showing operators, whose text a reader selects and searches
    /// whatever ink it makes; §14.6's marked-content operators, which are structure and optional
    /// content; `gs` and the pattern-setting `scn` and `SCN`, which read a soft mask's group or a
    /// pattern's cell whose text is not decided here; `BI`, whose data is not tokens; and `Do` of
    /// anything but an image or a form of which this is true.
    fn admits_marks(
        &mut self,
        operator: Operator,
        operands: &[Object],
        resources: &Dictionary,
        scan: &mut Scan,
    ) -> bool {
        match operator {
            Operator::ShowText
            | Operator::ShowTextAdjusted
            | Operator::NextLineShowText
            | Operator::NextLineShowTextSpaced
            | Operator::MarkPoint
            | Operator::MarkPointProperties
            | Operator::BeginMarked
            | Operator::BeginMarkedProperties
            | Operator::EndMarked
            | Operator::ExtGState
            | Operator::FillColourN
            | Operator::StrokeColourN
            | Operator::BeginImage
            | Operator::ImageData
            | Operator::EndImage => false,
            Operator::XObject => self.admits_form(Question::MarksOnly, operands, resources, scan),
            _ => true,
        }
    }

    /// Whether a `Do` with `operands`, read under `resources`, invokes what `question` admits of
    /// its dictionary, with a form it invokes recorded in `scan` to be decided after it.
    ///
    /// The name is looked up as `draw_xobject` looks it up, without the ledger's record — no scan
    /// runs where a ledger is kept.
    fn admits_form(
        &mut self,
        question: Question,
        operands: &[Object],
        resources: &Dictionary,
        scan: &mut Scan,
    ) -> bool {
        let [Object::Name(name)] = operands else {
            return false;
        };
        // A name the resources do not define, or define as no stream, is Table 86's operand
        // missing, which `draw_xobject` reports in every state a form decided here is read in.
        let markless = question == Question::Markless;
        let Some(entry) = self.resource_entry_quietly(resources, name) else {
            scan.reports |= markless;
            return markless;
        };
        let object = self.document.resolve(&entry);
        let Some(stream) = object.as_stream().cloned() else {
            scan.reports |= markless;
            return markless;
        };
        let dict = &stream.dict;
        let subtype = self.document.get_key(dict, "Subtype");
        let subtype = subtype.as_name().map(Name::as_bytes);
        // A structure parent puts what the object draws into the structure tree (§14.7.5.3), and
        // a measure dictionary is recorded where the object lands (Table 95): both are a reading's
        // effects other than ink, and neither is one a scan may drop.
        let unclaimed = dict.get("StructParent").is_none() && dict.get("Measure").is_none();
        match (question, subtype) {
            (Question::MarksOnly, Some(b"Image")) => unclaimed,
            (_, Some(b"Form")) => {
                let read =
                    unclaimed && dict.get("StructParents").is_none() && dict.get("Ref").is_none();
                let repaired = match question {
                    Question::Markless => self.dictionary_repairs(dict),
                    Question::MarksOnly => Some(false),
                };
                let Some(repaired) = repaired.filter(|_| read) else {
                    return false;
                };
                // Asked after this scan, by `decide`'s walk: each form once, whatever its depth.
                scan.reports |= repaired;
                let invoked = (
                    Arc::as_ptr(&stream) as usize,
                    Arc::as_ptr(&self.page_resources) as usize,
                );
                if scan.invoked.last().map(|(form, _)| form) != Some(&invoked) {
                    scan.invoked.push((invoked, stream));
                }
                true
            }
            _ => false,
        }
    }

    /// Whether a form's `Do` reads its dictionary with a repair, where it reads it with nothing else
    /// of its own: the entries `draw_xobject` and `draw_shown_xobject` read before the content,
    /// each as they read it. `None` where the dictionary states an entry whose effect is not
    /// decided here.
    ///
    /// A `/Matrix` or a `/BBox` that is not Table 93's numbers, and a `/Resources` that is not a
    /// dictionary, are each read as far as they go and logged at the content that invoked the form
    /// (ADR 4103): the same content, and so the same log entry, at every invocation.
    fn dictionary_repairs(&self, dict: &Dictionary) -> Option<bool> {
        let numbers_of = |key: &str, count: usize| match self.document.get_key(dict, key) {
            Object::Array(items) => {
                items.len() == count
                    && items
                        .iter()
                        .all(|item| is_number(&self.document.resolve(item)))
            }
            _ => false,
        };
        let matrix = matches!(self.document.get_key(dict, "Matrix"), Object::Null)
            || numbers_of("Matrix", 6);
        let resources = matches!(
            self.document.get_key(dict, "Resources"),
            Object::Null | Object::Dictionary(_)
        );
        // §8.11.3.3's `/OC` is asked at the `Do`, and §11.6.6's `/Group` is a group to composite:
        // neither is decided here, so a form stating either is read.
        (dict.get("OC").is_none() && dict.get("Group").is_none())
            .then(|| !(matrix && numbers_of("BBox", 4) && resources))
    }
}
