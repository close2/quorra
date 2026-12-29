//! Where the marks a removal took stood, as the operators beside them state it, ISO 32000-2
//! §12.5.6.23.
//!
//! A mark's place is stated by operators of its own: `cm` (§8.4.4), `Td`, `TD`, `T*` and `Tm` (§9.4.2),
//! a clipping path (§8.5.4), and the adjustment a removed run of text leaves in its `TJ`. One of them
//! says little. As many as a drawing has marks say the drawing, so the clause's "all traces of the
//! specified content" takes them in.
//!
//! **An operator goes where no mark that is left rests on it**, which is asked of three spans:
//!
//! - of a `q` and its `Q` with no mark left between them, every place goes: what they set ends with
//!   them (§8.4.2);
//! - of a text object with no text left after a removal, the places go: the text matrix ends with `ET`
//!   (§9.4.1);
//! - between two pieces of text that are left, a place that a later `Tm` replaces goes, and several
//!   `Td` become the one that is their sum.
//!
//! What sets anything else stays, because a later mark may rest on it: a font, a colour, a marked-content
//! sequence. A `cm` outside such a `q` stays too, since every later mark is placed through it (ADR
//! 11182). Nothing is asked of a stream no mark was taken from, which is written as it was.

use std::collections::BTreeSet;

use pdf_syntax::lexer::{Lexer, Token};

use super::kept::Corners;
use super::{Edits, Operand, Walk, plain_numbers};

/// What an operator is to the places of marks.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// `q`.
    Save,
    /// `Q`.
    Restore,
    /// `BT`.
    Begin,
    /// `ET`.
    End,
    /// `Td`, by this much.
    Move(f64, f64),
    /// `TD`, which sets the leading too.
    MoveAndLead(f64, f64),
    /// `T*`.
    NextLine,
    /// `Tm`, to this matrix.
    Matrix([f64; 6]),
    /// `cm`.
    Transform,
    /// An operator of a path that paints nothing: its construction, `W` and `W*`, and `n`.
    Outline,
    /// Shows text, from the next line where it is `'` or `"`.
    Text {
        /// Whether it moves to the next line first.
        moves: bool,
    },
    /// Makes any other mark.
    Mark,
    /// `Do`, which makes marks and hands a form the text state (§8.10.1).
    Draw,
}

impl Kind {
    /// Whether it makes a mark.
    const fn marks(self) -> bool {
        matches!(self, Self::Mark | Self::Draw | Self::Text { .. })
    }

    /// Whether it may read the leading, or hands it on.
    const fn reads_leading(self) -> bool {
        matches!(
            self,
            Self::NextLine | Self::Draw | Self::Text { moves: true }
        )
    }
}

/// One operator of the stream that is walked: its bytes, its operands among them, and what it is.
#[derive(Debug, Clone, Copy)]
struct Operator {
    from: usize,
    to: usize,
    kind: Kind,
}

/// A clip that shaped a mark: which operator painted the mark, the clip, and what is said of it.
type Shaped = (usize, Corners, Vec<u8>);

/// What a stream says of places, in its order.
#[derive(Debug, Default)]
pub(super) struct Positions {
    operators: Vec<Operator>,
    /// The clips noted of marks a region met, which go where the clip goes.
    shaped: Vec<Shaped>,
}

/// Which marks were taken and which places go with them.
struct Forgotten<'p> {
    operators: &'p [Operator],
    /// Of each, whether it is a mark that was taken whole.
    is_gone: Vec<bool>,
    /// Of each, whether it goes, and what stands for it.
    instead: Vec<Option<String>>,
    /// Whether an operator of the stream may read the leading.
    reads_leading: bool,
}

impl Walk<'_> {
    /// Notes the operator `keyword`, from `start` to `end`, and `operands`, what stands before it.
    pub(super) fn note_position(
        &mut self,
        keyword: &[u8],
        (start, end): (usize, usize),
        operands: &[(Operand, usize)],
    ) {
        if self.reading_back || self.in_cell {
            return;
        }
        let numbers = plain_numbers(operands);
        let (kind, takes) = match keyword {
            b"q" => (Kind::Save, 0),
            b"Q" => (Kind::Restore, 0),
            b"BT" => (Kind::Begin, 0),
            b"ET" => (Kind::End, 0),
            b"Td" | b"TD" => match numbers.as_slice() {
                [.., x, y] if keyword == b"Td" => (Kind::Move(*x, *y), 2),
                [.., x, y] => (Kind::MoveAndLead(*x, *y), 2),
                _ => return,
            },
            b"T*" => (Kind::NextLine, 0),
            b"Tm" => match numbers.last_chunk::<6>() {
                Some(matrix) => (Kind::Matrix(*matrix), 6),
                None => return,
            },
            b"cm" => (Kind::Transform, 6),
            b"m" | b"l" => (Kind::Outline, 2),
            b"c" => (Kind::Outline, 6),
            b"re" | b"v" | b"y" => (Kind::Outline, 4),
            b"h" | b"W" | b"W*" | b"n" => (Kind::Outline, 0),
            b"Tj" | b"TJ" => (Kind::Text { moves: false }, 1),
            b"'" => (Kind::Text { moves: true }, 1),
            b"\"" => (Kind::Text { moves: true }, 3),
            b"f" | b"F" | b"f*" | b"S" | b"s" | b"B" | b"B*" | b"b" | b"b*" | b"BI" => {
                (Kind::Mark, 0)
            }
            b"sh" => (Kind::Mark, 1),
            b"Do" => (Kind::Draw, 1),
            _ => return,
        };
        let from = operands
            .len()
            .checked_sub(takes)
            .and_then(|first| operands.get(first))
            .map_or(start, |(_, from)| *from);
        self.positions.operators.push(Operator {
            from,
            to: end,
            kind,
        });
    }

    /// Notes that the mark the operator now running paints had its shape from `clip`.
    pub(super) fn note_shaped(&mut self, clip: Corners, look: Vec<u8>) {
        // An operator is noted once it has run, so it is the next one.
        let at = self.positions.operators.len();
        self.positions.shaped.push((at, clip, look));
    }

    /// Takes out of the stream now walked the places of what the removal took from it, once all its
    /// other edits are made.
    pub(super) fn forget_positions(&mut self) {
        let Positions { operators, shaped } = std::mem::take(&mut self.positions);
        let unplaced = Forgotten::of(&operators, &mut self.edits).map_or_else(
            BTreeSet::new,
            |mut forgotten| {
                forgotten.of_groups();
                forgotten.of_text();
                forgotten.edits(&mut self.edits)
            },
        );
        for (at, clip, look) in shaped {
            // The mark and its clip go together or stay together: both stand in one `q`.
            if !unplaced.contains(&at) {
                self.left.clip_shaped(clip, look);
            }
        }
    }
}

impl<'p> Forgotten<'p> {
    /// The operators `operators` of a stream that `edits` change; `None` where no mark is gone.
    fn of(operators: &'p [Operator], edits: &mut Edits) -> Option<Self> {
        edits.sort_by_key(|(from, ..)| *from);
        let is_gone: Vec<bool> = operators
            .iter()
            .map(|operator| {
                operator.kind.marks()
                    && covering(edits, operator)
                        .and_then(|at| edits.get(at))
                        .is_some_and(|(_, _, instead)| !marks(instead))
            })
            .collect();
        is_gone.contains(&true).then(|| Self {
            operators,
            reads_leading: operators
                .iter()
                .any(|operator| operator.kind.reads_leading()),
            instead: vec![None; operators.len()],
            is_gone,
        })
    }

    /// Every place between a `q` and its `Q` that hold no mark any more.
    fn of_groups(&mut self) {
        // Of each `q` open: its place, and whether a mark was taken and one is left since.
        let mut open: Vec<(usize, bool, bool)> = Vec::new();
        for (at, operator) in self.operators.iter().enumerate() {
            match operator.kind {
                Kind::Save => open.push((at, false, false)),
                Kind::Restore => {
                    let Some((from, was_taken, is_left)) = open.pop() else {
                        continue;
                    };
                    if was_taken && !is_left {
                        for (operator, instead) in self
                            .operators
                            .iter()
                            .zip(&mut self.instead)
                            .take(at)
                            .skip(from.saturating_add(1))
                        {
                            // What places text is asked of its text object, which a `q` does not
                            // bound (§9.4.1).
                            if matches!(
                                operator.kind,
                                Kind::Transform | Kind::Outline | Kind::Mark | Kind::Draw
                            ) {
                                *instead = Some(String::new());
                            }
                        }
                    }
                    if let Some((_, outer_taken, outer_left)) = open.last_mut() {
                        *outer_taken |= was_taken;
                        *outer_left |= is_left;
                    }
                }
                Kind::Mark | Kind::Draw | Kind::Text { .. } => {
                    let is_gone = self.is_gone.get(at).copied().unwrap_or_default();
                    if let Some((_, was_taken, is_left)) = open.last_mut() {
                        *was_taken |= is_gone;
                        *is_left |= !is_gone;
                    }
                }
                _ => {}
            }
        }
    }

    /// The places in text objects that no text left rests on.
    fn of_text(&mut self) {
        // What stands since the last text that is left, or since `BT`: outside a text object, none.
        let mut since: Option<Vec<usize>> = None;
        for (at, operator) in self.operators.iter().enumerate() {
            match operator.kind {
                Kind::Begin => since = Some(Vec::new()),
                Kind::End => {
                    for at in self.with_a_removal(since.take()) {
                        self.forget(at);
                    }
                }
                Kind::Text { moves } if !self.is_gone.get(at).copied().unwrap_or_default() => {
                    let before = self.with_a_removal(since.take());
                    if !moves {
                        self.join(&before);
                    }
                    since = Some(Vec::new());
                }
                Kind::Move(..)
                | Kind::MoveAndLead(..)
                | Kind::NextLine
                | Kind::Matrix(_)
                | Kind::Text { .. } => {
                    if let Some(since) = &mut since {
                        since.push(at);
                    }
                }
                _ => {}
            }
        }
    }

    /// `since` where text was taken among it, and otherwise nothing.
    fn with_a_removal(&self, since: Option<Vec<usize>>) -> Vec<usize> {
        // not a repair: outside a text object there is no text position to forget (§9.4.1).
        let since = since.unwrap_or_default();
        if since
            .iter()
            .any(|at| self.is_gone.get(*at).copied().unwrap_or_default())
        {
            since
        } else {
            Vec::new()
        }
    }

    /// Takes the operator at `at` out, but for the leading it sets where that may be read.
    fn forget(&mut self, at: usize) {
        let instead = match self.operators.get(at).map(|operator| operator.kind) {
            Some(Kind::MoveAndLead(_, y)) if self.reads_leading => format!("{} TL", number(-y)),
            _ => String::new(),
        };
        if let Some(slot) = self.instead.get_mut(at)
            && slot.is_none()
        {
            *slot = Some(instead);
        }
    }

    /// Makes of the operators `before`, which stand between text that is left and more of it, those
    /// that say where the second begins and nothing of what stood between.
    fn join(&mut self, before: &[usize]) {
        let kind = |at: &usize| self.operators.get(*at).map(|operator| operator.kind);
        let is_text = |at: &usize| matches!(kind(at), Some(Kind::Text { .. }));
        // Up to the last place, what was taken stood at places of its own. After it, what was taken
        // moves the text that is left on its line, and stays.
        let Some(last) = before.iter().rposition(|at| !is_text(at)) else {
            return;
        };
        let (placed, _) = before.split_at(last.saturating_add(1));
        let matrix = placed.iter().enumerate().rev().find_map(|(at, operator)| {
            let Some(Kind::Matrix(matrix)) = kind(operator) else {
                return None;
            };
            Some((at, matrix))
        });
        let (over, rest) = placed.split_at(matrix.map_or(0, |(at, _)| at));
        let mut sum = Some((0.0_f64, 0.0_f64));
        for at in rest {
            let moved = match kind(at) {
                Some(Kind::Move(x, y)) => Some((x, y)),
                Some(Kind::MoveAndLead(x, y)) if !self.reads_leading => Some((x, y)),
                Some(Kind::Matrix(_) | Kind::Text { moves: false }) => Some((0.0, 0.0)),
                // Its move is by a leading this module does not follow.
                _ => None,
            };
            sum = sum
                .zip(moved)
                .map(|((x, y), (by_x, by_y))| (x + by_x, y + by_y));
        }
        let was_taken = rest.iter().any(is_text);
        for at in over {
            self.forget(*at);
        }
        if let (true, Some((x, y)), Some((last, earlier))) = (was_taken, sum, rest.split_last()) {
            for at in earlier {
                self.forget(*at);
            }
            let place = match matrix {
                // §9.4.2: `Td` puts its move before the line matrix.
                Some((_, [xx, xy, yx, yy, right, up])) => {
                    let (right, up) = (x * xx + y * yx + right, x * xy + y * yy + up);
                    let stated = [xx, xy, yx, yy, right, up].map(number);
                    format!("{} Tm", stated.join(" "))
                }
                None => format!("{} {} Td", number(x), number(y)),
            };
            if let Some(slot) = self.instead.get_mut(*last) {
                *slot = Some(place);
            }
        }
    }

    /// Makes `edits` say it too, and returns which operators made marks whose places went.
    fn edits(self, edits: &mut Edits) -> BTreeSet<usize> {
        let mut unplaced = BTreeSet::new();
        let mut new = Vec::new();
        for (at, (operator, instead)) in self.operators.iter().zip(self.instead).enumerate() {
            let Some(instead) = instead else { continue };
            if operator.kind.marks() {
                unplaced.insert(at);
            }
            match covering(edits, operator).and_then(|at| edits.get_mut(at)) {
                Some((_, _, stands)) => *stands = instead.into_bytes(),
                None => new.push((operator.from, operator.to, instead.into_bytes())),
            }
        }
        edits.extend(new);
        unplaced
    }
}

/// Which of `edits`, in the order of the stream, replaces `operator` whole.
fn covering(edits: &[(usize, usize, Vec<u8>)], operator: &Operator) -> Option<usize> {
    let after = edits.partition_point(|(from, ..)| *from <= operator.from);
    let at = after.checked_sub(1)?;
    let (_, to, _) = edits.get(at)?;
    (operator.to <= *to).then_some(at)
}

/// Whether `instead`, what a removal wrote for a mark, marks anything: it may be a clip or a move alone.
fn marks(instead: &[u8]) -> bool {
    let mut lexer = Lexer::new(instead);
    let mut has_text = false;
    while let Some(token) = lexer.next_token() {
        match token {
            Token::String(text) => has_text |= !text.is_empty(),
            Token::Keyword(b"Tj" | b"TJ" | b"'" | b"\"") if has_text => return true,
            Token::Keyword(
                b"f" | b"F" | b"f*" | b"S" | b"s" | b"B" | b"B*" | b"b" | b"b*" | b"sh" | b"Do"
                | b"BI",
            ) => return true,
            _ => {}
        }
    }
    false
}

/// `value` as a content stream states it.
fn number(value: f64) -> String {
    let text = format!("{value:.6}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0" } else { text }.to_owned()
}
