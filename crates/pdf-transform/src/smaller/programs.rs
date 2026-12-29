//! The content streams a drawn page is made of: what is drawn, and what stays.
//!
//! A run of paths is cut out of a page in two halves that must fit. **What is drawn** is the run
//! with everything in force where it begins, and nothing else that marks. **What stays** is the
//! page's own instructions, byte for byte outside the run; inside it, only what later marks rest
//! on: the clip and the parameters it leaves behind, the marked-content sequences a tag names.

use std::collections::BTreeSet;

use super::painting::{ALONE, Item, Kind, Painting, Setter, divides};

/// A matrix as §8.3.4 writes it.
pub(super) type Matrix = [f64; 6];

/// The matrix that changes nothing.
pub(super) const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// `first`, then `second` (§8.3.4's product, row vectors on the left).
#[expect(
    clippy::many_single_char_names,
    reason = "a to f are the specification's own names for a matrix's entries (§8.3.4)"
)]
pub(super) fn then(first: Matrix, second: Matrix) -> Matrix {
    let [a, b, c, d, e, f] = first;
    let [p, q, r, s, t, u] = second;
    [
        a.mul_add(p, b * r),
        a.mul_add(q, b * s),
        c.mul_add(p, d * r),
        c.mul_add(q, d * s),
        e.mul_add(p, f * r) + t,
        e.mul_add(q, f * s) + u,
    ]
}

/// What undoes a matrix, where something does.
#[expect(
    clippy::many_single_char_names,
    reason = "a to f are the specification's own names for a matrix's entries (§8.3.4)"
)]
pub(super) fn inverse(matrix: Matrix) -> Option<Matrix> {
    let [a, b, c, d, e, f] = matrix;
    let determinant = a.mul_add(d, -(b * c));
    if !determinant.is_finite() || determinant == 0.0 {
        return None;
    }
    let inverse = [
        d / determinant,
        -b / determinant,
        -c / determinant,
        a / determinant,
        c.mul_add(f, -(d * e)) / determinant,
        b.mul_add(e, -(a * f)) / determinant,
    ];
    inverse
        .iter()
        .all(|entry| entry.is_finite())
        .then_some(inverse)
}

/// A stretch of items at one level: every `q` in it is closed in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Run {
    /// The first item.
    pub(super) first: usize,
    /// The item after the last.
    pub(super) end: usize,
}

/// One item of a painting.
fn item(painting: &Painting, at: usize) -> Option<Item> {
    painting.items.get(at).copied()
}

/// The bytes of one item.
fn bytes<'a>(content: &'a [u8], item: &Item) -> &'a [u8] {
    content.get(item.start..item.end).unwrap_or_default()
}

/// The item that closes the group `at` opens, or the last before `end` where nothing does.
fn close_of(painting: &Painting, at: usize, end: usize) -> usize {
    painting
        .partner
        .get(at)
        .copied()
        .filter(|partner| *partner != ALONE)
        .unwrap_or(end)
        .min(end)
}

/// The stretches of a page that hold paths and nothing else that marks, longest possible, in order.
///
/// A `q` with nothing but paths up to its `Q` is part of the stretch around it; one with a letter
/// or a photograph in it ends that stretch, and is looked into for stretches of its own.
pub(super) fn runs(painting: &Painting) -> Vec<Run> {
    let mut found = Vec::new();
    // The levels being looked through: where each goes on, and where it ends.
    let mut levels = vec![(0usize, painting.items.len())];
    while let Some((mut at, end)) = levels.pop() {
        let mut run: Option<Run> = None;
        while at < end {
            let Some(here) = item(painting, at) else {
                break;
            };
            let next = at.saturating_add(1);
            match here.kind {
                Kind::Save | Kind::BeginText => {
                    let close = close_of(painting, at, end);
                    if painting.divided.get(at) == Some(&true) {
                        found.extend(run.take());
                        if here.kind == Kind::Save {
                            // The rest of this level waits until the inner one is done.
                            levels.push((close, end));
                            levels.push((next, close));
                            break;
                        }
                    } else if holds_paint(painting, next, close) {
                        let run = run.get_or_insert(Run { first: at, end: at });
                        run.end = close.saturating_add(1).min(end);
                    }
                    at = close.max(next);
                }
                kind if divides(kind) => {
                    found.extend(run.take());
                    at = next;
                }
                Kind::Path { paints: true, .. } | Kind::Shading { .. } | Kind::Form => {
                    let run = run.get_or_insert(Run { first: at, end: at });
                    run.end = next;
                    at = next;
                }
                _ => at = next,
            }
        }
        found.extend(run.take());
    }
    found.sort_by_key(|run| run.first);
    found
}

/// Whether anything between two items leaves a mark.
fn holds_paint(painting: &Painting, from: usize, to: usize) -> bool {
    painting
        .items
        .get(from..to)
        .unwrap_or_default()
        .iter()
        .any(|item| marks(item.kind))
}

/// Whether an item leaves a mark.
fn marks(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Path { paints: true, .. }
            | Kind::Shading { .. }
            | Kind::Form
            | Kind::Mixed
            | Kind::Picture
            | Kind::Show
    )
}

/// Whether an item is a path or a shading that may be drawn.
fn is_drawn(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Path { held: false, .. } | Kind::Shading { held: false } | Kind::Form
    )
}

/// Everything from the first path of a page on, as one stretch: the paths of it all drawn in the
/// place of the first, which is right where nothing between them covers any of them.
pub(super) fn all_from_the_first(painting: &Painting) -> Option<Run> {
    let end = painting.items.len();
    let mut at = 0;
    while at < end {
        let here = item(painting, at)?;
        let next = match here.kind {
            Kind::Save | Kind::BeginText => close_of(painting, at, end)
                .max(at)
                .saturating_add(1)
                .min(end),
            _ => at.saturating_add(1),
        };
        let within = painting.items.get(at..next).unwrap_or_default();
        if within
            .iter()
            .any(|item| marks(item.kind) && is_drawn(item.kind))
        {
            return Some(Run { first: at, end });
        }
        at = next;
    }
    None
}

/// What is in force where a run begins.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Prelude {
    /// The instructions that bring it about, less the clips: the picture is placed where they are
    /// still in force, and a clip's edge drawn twice is not the edge drawn once.
    pub(super) program: Vec<u8>,
    /// The current transformation matrix, over the page's own.
    pub(super) matrix: Matrix,
    /// Whether a parameter dictionary is in force, which could hold a transparency the picture
    /// has already.
    pub(super) parameters: bool,
    /// Whether anything was painted before.
    pub(super) beneath: bool,
}

/// What is in force where the item `at` stands.
pub(super) fn prelude(content: &[u8], painting: &Painting, at: usize) -> Prelude {
    let mut out = Prelude {
        program: Vec::new(),
        matrix: IDENTITY,
        parameters: false,
        beneath: holds_paint(painting, 0, at),
    };
    let mut here = 0;
    while here < at {
        let Some(one) = item(painting, here) else {
            break;
        };
        here = here.saturating_add(1);
        match one.kind {
            Kind::Save => {
                let close = close_of(painting, here.saturating_sub(1), usize::MAX);
                if close < at {
                    here = close.saturating_add(1);
                }
                continue;
            }
            Kind::Matrix(matrix) => out.matrix = then(matrix, out.matrix),
            Kind::Set(setter) => out.parameters |= setter == Setter::Dictionary,
            _ => continue,
        }
        line(&mut out.program, bytes(content, &one));
    }
    out
}

/// Appends one instruction on a line of its own.
fn line(out: &mut Vec<u8>, instruction: &[u8]) {
    out.extend_from_slice(instruction);
    out.push(b'\n');
}

/// The content that draws a run and nothing else.
pub(super) fn drawn(content: &[u8], painting: &Painting, prelude: &Prelude, run: Run) -> Vec<u8> {
    let mut out = prelude.program.clone();
    for one in painting.items.get(run.first..run.end).unwrap_or_default() {
        if !marks(one.kind) || is_drawn(one.kind) {
            line(&mut out, bytes(content, one));
        }
    }
    out
}

/// The page's content with each run taken out and, in its place, the instructions given for it.
///
/// `runs` are in order and apart.
pub(super) fn remaining(content: &[u8], painting: &Painting, runs: &[(Run, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut from = 0;
    for (run, instead) in runs {
        let start = item(painting, run.first).map_or(from, |item| item.start);
        out.extend_from_slice(content.get(from..start).unwrap_or_default());
        line(&mut out, instead);
        let mut lean = Lean::new(out);
        for one in painting.items.get(run.first..run.end).unwrap_or_default() {
            lean.left_by(content, one);
        }
        out = lean.finish();
        from = run
            .end
            .checked_sub(1)
            .and_then(|last| item(painting, last))
            .map_or(start, |item| item.end);
    }
    out.extend_from_slice(content.get(from..).unwrap_or_default());
    out
}

/// A writer that leaves out what no mark rests on: a `q` … `Q` with nothing in it, and a parameter
/// set again before anything used it.
struct Lean {
    /// What is written.
    out: Vec<u8>,
    /// The parameters set and not yet written.
    pending: Vec<(Setter, Vec<u8>)>,
    /// The groups open.
    groups: Vec<Group>,
}

/// One `q` that is written and may be taken back.
struct Group {
    /// How much was written before it and before the parameters it made due.
    before: usize,
    /// Those parameters.
    pending: Vec<(Setter, Vec<u8>)>,
    /// Whether something inside has to stay.
    stays: bool,
}

impl Lean {
    /// A writer that goes on after `out`.
    fn new(out: Vec<u8>) -> Self {
        Self {
            out,
            pending: Vec::new(),
            groups: Vec::new(),
        }
    }

    /// What an item of a run leaves behind when its marks are drawn.
    fn left_by(&mut self, content: &[u8], one: &Item) {
        let written = bytes(content, one);
        match one.kind {
            Kind::Path {
                clips: true, held, ..
            } if !held => {
                let mut clip = content
                    .get(one.start..one.operator)
                    .unwrap_or_default()
                    .to_vec();
                clip.extend_from_slice(b" n");
                line(&mut self.out, &clip);
            }
            kind if is_drawn(kind) => {}
            Kind::Save => self.save(written),
            Kind::Restore => self.restore(written),
            Kind::Set(setter) => self.set(setter, written),
            Kind::Mark { .. } | Kind::Unmark { .. } => self.stays(written),
            kind if marks(kind) => {
                self.write_pending();
                self.stays(written);
            }
            _ => line(&mut self.out, written),
        }
    }

    /// Opens a group.
    fn save(&mut self, written: &[u8]) {
        self.groups.push(Group {
            before: self.out.len(),
            pending: self.pending.clone(),
            stays: false,
        });
        self.write_pending();
        line(&mut self.out, written);
    }

    /// Closes a group, and takes it back where nothing in it has to stay.
    fn restore(&mut self, written: &[u8]) {
        let Some(group) = self.groups.pop() else {
            self.stays(written);
            return;
        };
        if group.stays {
            // What was set and not used is undone by this `Q`.
            self.pending.clear();
            self.stays(written);
        } else {
            self.out.truncate(group.before);
            self.pending = group.pending;
        }
    }

    /// Sets a parameter, in place of what it replaces.
    fn set(&mut self, setter: Setter, written: &[u8]) {
        let replaces = |earlier: Setter| match setter {
            Setter::Fill => matches!(earlier, Setter::Fill | Setter::FillWithin),
            Setter::Stroke => matches!(earlier, Setter::Stroke | Setter::StrokeWithin),
            // Two dictionaries need not name the same parameters.
            Setter::Dictionary => false,
            same => earlier == same,
        };
        let repeats = setter == Setter::Dictionary
            && self
                .pending
                .last()
                .is_some_and(|(earlier, bytes)| *earlier == setter && bytes == written);
        if repeats {
            return;
        }
        // A dictionary may set any of the others, so nothing before it is replaced by one after.
        let since = self
            .pending
            .iter()
            .rposition(|(earlier, _)| *earlier == Setter::Dictionary)
            .map_or(0, |at| at.saturating_add(1));
        let mut at = 0usize;
        self.pending.retain(|(earlier, _)| {
            let kept = at < since || !replaces(*earlier);
            at = at.saturating_add(1);
            kept
        });
        self.pending.push((setter, written.to_vec()));
    }

    /// Writes the parameters due.
    fn write_pending(&mut self) {
        for (_, written) in std::mem::take(&mut self.pending) {
            line(&mut self.out, &written);
        }
    }

    /// Writes something that has to stay, and with it every group around it.
    fn stays(&mut self, written: &[u8]) {
        line(&mut self.out, written);
        for group in &mut self.groups {
            group.stays = true;
        }
    }

    /// Everything written.
    fn finish(mut self) -> Vec<u8> {
        self.write_pending();
        self.out
    }
}

/// What is wanted of the letters of a page.
pub(super) enum Letters<'a> {
    /// To lie unseen over a picture of the page: §9.3.6's mode 3, less the items named, whose
    /// words nobody saw on the page either.
    Unseen(&'a BTreeSet<usize>),
    /// To be asked where each is: every item that shows text in a marked-content sequence of its
    /// own, whose identifier is the item's place.
    Numbered,
}

/// The content that shows a page's letters and paints nothing else.
///
/// `form` answers the name a form's own letters go by, where it has any; `sets_a_font` whether a
/// parameter dictionary states one (Table 57's `/Font`).
pub(super) fn letters(
    content: &[u8],
    painting: &Painting,
    wanted: &Letters<'_>,
    form: impl Fn(&[u8]) -> Option<Vec<u8>>,
    sets_a_font: impl Fn(&[u8]) -> bool,
) -> Vec<u8> {
    let mut lean = Lean::new(Vec::new());
    let unseen = matches!(wanted, Letters::Unseen(_));
    if unseen {
        lean.stays(b"3 Tr");
    }
    for (at, one) in painting.items.iter().enumerate() {
        let written = bytes(content, one);
        match one.kind {
            Kind::Save => lean.save(written),
            Kind::Restore => lean.restore(written),
            Kind::Matrix(_) | Kind::BeginText | Kind::EndText | Kind::Move | Kind::Other => {
                line(&mut lean.out, written);
            }
            Kind::Set(Setter::Dictionary) if sets_a_font(written) => {
                line(&mut lean.out, written);
            }
            Kind::Mark { .. } | Kind::Unmark { .. } if unseen => lean.stays(written),
            Kind::Mode(_) if !unseen => line(&mut lean.out, written),
            Kind::Mixed => {
                if let Some(name) = form(written) {
                    let mut place = b"/".to_vec();
                    place.extend_from_slice(&name);
                    place.extend_from_slice(b" Do");
                    lean.stays(&place);
                }
            }
            Kind::Show => match wanted {
                Letters::Unseen(hidden) if hidden.contains(&at) && moves_next(painting, at) => {
                    if written.ends_with(b"'") {
                        line(&mut lean.out, b"T*");
                    }
                }
                Letters::Unseen(_) => lean.stays(written),
                Letters::Numbered => {
                    lean.stays(format!("/Span <</MCID {at}>> BDC").as_bytes());
                    lean.stays(written);
                    lean.stays(b"EMC");
                }
            },
            _ => {}
        }
    }
    lean.finish()
}

/// Whether the text after an item states its own place, so that the item can be left out and
/// nothing moves.
fn moves_next(painting: &Painting, at: usize) -> bool {
    painting
        .items
        .get(at.saturating_add(1)..)
        .unwrap_or_default()
        .iter()
        .find_map(|item| match item.kind {
            Kind::Move | Kind::EndText => Some(true),
            Kind::Show => Some(false),
            _ => None,
        })
        .unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use pdf_syntax::object::Dictionary;
    use pdf_syntax::{Document, Limits};

    use super::super::painting::{Forms, Painting, read};
    use super::{
        IDENTITY, Run, all_from_the_first, drawn, inverse, prelude, remaining, runs, then,
    };

    /// A document with one empty page, which nothing here looks into.
    fn document() -> Document {
        let bytes = b"%PDF-1.7\n1 0 obj\n<</Type/Catalog/Pages 2 0 R>>\nendobj\n\
                      2 0 obj\n<</Type/Pages/Count 0/Kids[]>>\nendobj\n\
                      trailer\n<</Size 3/Root 1 0 R>>\n%%EOF\n";
        Document::open_with_limits(bytes.to_vec(), Limits::default()).expect("a file to open")
    }

    /// The content read with no resources.
    fn painting(content: &[u8]) -> Painting {
        read(
            &document(),
            content,
            &Dictionary::new(),
            &mut Forms::default(),
        )
    }

    /// What the instructions from the first to the last item of each run are.
    fn text_of(content: &[u8], runs: &[Run]) -> Vec<String> {
        let painting = painting(content);
        runs.iter()
            .map(|run| {
                let start = painting.items[run.first].start;
                let last = painting.items[run.first..run.end].last();
                let end = last.expect("a run holds an item").end;
                String::from_utf8(content[start..end].to_vec()).expect("the test's own text")
            })
            .collect()
    }

    /// §8.4.2: a `q` and its `Q` belong together, so a run never holds one without the other, and
    /// a letter between two paths divides them.
    #[test]
    fn a_run_ends_at_a_letter_and_keeps_its_groups_whole() {
        let content = b"q 0 0 m 9 9 l S Q 1 1 m 2 2 l S BT (a) Tj ET \
                        q 1 0 0 1 5 5 cm 3 3 m 4 4 l S BT (b) Tj ET 5 5 m 6 6 l S Q 7 7 m 8 8 l S";
        let found = runs(&painting(content));
        assert_eq!(
            text_of(content, &found),
            [
                "q 0 0 m 9 9 l S Q 1 1 m 2 2 l S",
                "3 3 m 4 4 l S",
                "5 5 m 6 6 l S",
                "7 7 m 8 8 l S",
            ]
        );
    }

    /// What a run is drawn under is what is in force where it begins (§8.4.1), without the clip:
    /// that one stays on the page, around the picture.
    #[test]
    fn a_run_is_drawn_under_the_state_it_began_in() {
        let content = b"q 5 w Q 2 w q 2 0 0 2 1 1 cm 0 0 9 9 re W n 1 0 0 rg 0 0 3 3 re f Q";
        let painting = painting(content);
        let run = Run { first: 8, end: 9 };
        let state = prelude(content, &painting, run.first);
        assert_eq!(state.matrix, [2.0, 0.0, 0.0, 2.0, 1.0, 1.0]);
        assert!(!state.beneath);
        assert_eq!(
            drawn(content, &painting, &state, run),
            b"2 w\n2 0 0 2 1 1 cm\n1 0 0 rg\n0 0 3 3 re f\n"
        );
    }

    /// A clip a run sets on its own level narrows what comes after it (§8.5.4), and so do the
    /// parameters it leaves: both stay when its marks go. A group left with nothing goes too.
    #[test]
    fn what_later_marks_rest_on_stays() {
        let content = b"1 w 0 0 m 1 1 l S q 1 g 0 0 1 1 re f Q 2 w 0 0 8 8 re W f 3 w 1 0 0 RG \
                        0 0 m 2 2 l S BT (a) Tj ET";
        let painting = painting(content);
        let found = runs(&painting);
        assert_eq!(found.len(), 1);
        let left = remaining(content, &painting, &[(found[0], b"PICTURE".to_vec())]);
        let left = String::from_utf8(left).expect("the test's own text");
        let words: Vec<&str> = left.split_whitespace().collect();
        assert_eq!(
            words.join(" "),
            "1 w PICTURE 0 0 8 8 re W n 3 w 1 0 0 RG BT (a) Tj ET"
        );
    }

    /// The tags of a run keep their place (§14.7.5.1.1): the sequence stays, with nothing in it.
    #[test]
    fn a_marked_content_sequence_stays_when_its_marks_are_drawn() {
        let content = b"/Figure <</MCID 3>> BDC q 0 0 m 1 1 l S Q EMC 1 1 m 2 2 l S";
        let painting = painting(content);
        let run = all_from_the_first(&painting).expect("two paths");
        let left = remaining(content, &painting, &[(run, Vec::new())]);
        let left = String::from_utf8(left).expect("the test's own text");
        assert!(left.contains("/Figure <</MCID 3>> BDC"), "{left}");
        assert!(left.contains("EMC"), "{left}");
        assert!(!left.contains('S'), "{left}");
    }

    /// Optional content is not drawn into the marks around it (§8.11.3.2): its edges divide.
    #[test]
    fn a_layer_divides_a_run() {
        let content = b"0 0 m 1 1 l S /OC /L BDC 1 1 m 2 2 l S EMC 2 2 m 3 3 l S";
        let painting = painting(content);
        assert!(painting.bars.optional);
        assert_eq!(runs(&painting).len(), 3);
    }

    /// §8.3.4's product and its inverse.
    #[test]
    fn a_matrix_and_what_undoes_it_change_nothing() {
        let matrix = [2.0, 1.0, -1.0, 4.0, 10.0, 20.0];
        let undone = then(matrix, inverse(matrix).expect("a determinant of 9"));
        for (entry, wanted) in undone.iter().zip(IDENTITY) {
            assert!((entry - wanted).abs() < 1e-12, "{undone:?}");
        }
        assert_eq!(inverse([1.0, 1.0, 1.0, 1.0, 0.0, 0.0]), None);
    }
}
