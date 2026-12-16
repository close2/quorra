//! Tab leaders aligned to the page: XFA 3.3 page 65's `leaderAlignment` of `page`, "used to
//! ensure that leaders on different lines of the page line up vertically". "For unrotated text the
//! leader is aligned as though it started at the right edge of the page", and the page's edge is
//! known to a leader only once every node is where it stays — after pagination has moved each
//! node onto its page (ADR 8013).
//!
//! So a leader aligned to the page is carried through the layout as one run across its room,
//! holding no text ([`PageLeader`]), and [`align`] lays its cycles after the last page is placed.
//! A leader that started at the page's right edge has a cycle start at that edge and at every
//! whole number of cycles from it: the room's whole cycles are laid on that grid, and a partial
//! cycle at either end of the room is left blank ("The XFA processor does not render these
//! partial cycles"). A rule's grid is moved to the same edge, and the host draws it as before.
//!
//! Rotated text "aligns with the edge that corresponds", and alignment "is not defined for other
//! text rotation angles". This layout lays rotated content unturned, so it has no corresponding
//! edge to take: a page-aligned leader in rotated content keeps its paragraph's margin grid and
//! is declined by name.

use super::{Decoration, Layout, Node, Remark, Source, TextMetrics, TextRun, named, tabs};
use crate::template::Template;

/// What a page-aligned leader in rotated content is declined by (page 65).
const ROTATED: &str = "aligns a tab leader to the page in rotated text, whose corresponding edge \
                       (page 65) this layout does not turn to; its cycles lie on the paragraph's \
                       margin instead";

/// A tab leader aligned to the page, carried by the run that is its room until the page is placed.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PageLeader {
    /// A rule: the run carries its [`super::LeaderRule`], whose grid [`align`] moves to the page's
    /// edge.
    Rule,
    /// A pattern of text: `pattern`, `own` wide in the run's font, repeated every `cycle`; the room
    /// starts `from_margin` from its paragraph's margin, whose grid is kept where the page's is
    /// not taken.
    Text {
        pattern: String,
        own: f64,
        cycle: f64,
        from_margin: f64,
    },
}

/// Lays every page-aligned leader of `layout` on its page's grid, measuring text leaders with
/// `metrics`; one in rotated content stays on its margin's and is declined by name.
pub(super) fn align(layout: &mut Layout, template: &Template, metrics: &dyn TextMetrics) {
    for page in &mut layout.pages {
        // not a repair: a page whose area states no medium is a sheet of no size, declined where
        //   it is laid out (pages 780–781); its edge is then its origin.
        let edge = page
            .nodes
            .iter()
            .find(|node| node.parent.is_none())
            .map_or(0.0, |sheet| sheet.extent.right());
        for at in 0..page.nodes.len() {
            let carries = page
                .nodes
                .get(at)
                .is_some_and(|node| node.text.iter().any(|run| run.page_leader.is_some()));
            if !carries {
                continue;
            }
            let turned = turned(template, &page.nodes, at);
            let Some(node) = page.nodes.get_mut(at) else {
                continue;
            };
            if turned {
                let remark = Remark {
                    object: named(template, node.source),
                    what: ROTATED,
                };
                if !layout.declined.contains(&remark) {
                    layout.declined.push(remark);
                }
            }
            let origin = (!turned).then_some(edge);
            let runs = std::mem::take(&mut node.text);
            node.text = runs
                .into_iter()
                .flat_map(|run| laid(run, origin, metrics))
                .collect();
        }
    }
}

/// Whether the node `at` of `nodes`, or one it lies in, is rotated (page 732's `rotate`).
fn turned(template: &Template, nodes: &[Node], at: usize) -> bool {
    let mut next = Some(at);
    let mut angle = 0.0;
    // A node's parent comes before it, so the chain is never longer than the page.
    for _ in 0..nodes.len() {
        let Some(node) = next.and_then(|at| nodes.get(at)) else {
            break;
        };
        let model = match node.source {
            Source::Container { template: at, .. } | Source::Laid(at) => {
                template.get(at).map(|container| &container.box_model)
            }
            Source::Draw(at) => template.draw(at).map(|draw| &draw.box_model),
            Source::PageArea(_) | Source::ContentArea(_) => None,
        };
        // not a repair: a page area or content area states no `rotate`, which page 732 makes zero.
        angle += model.map_or(0.0, |model| model.rotate);
        next = node.parent;
    }
    angle % 360.0 != 0.0
}

/// `run` with its page-aligned leader laid: a rule's grid moved to `origin`, a text leader's whole
/// cycles on the grid from `origin` as runs of their own; where `origin` is `None`, on the
/// paragraph's margin's grid.
fn laid(mut run: TextRun, origin: Option<f64>, metrics: &dyn TextMetrics) -> Vec<TextRun> {
    match run.page_leader.take() {
        None => vec![run],
        Some(PageLeader::Rule) => {
            if let (Some(origin), Some(rule)) = (origin, run.rule.as_mut()) {
                rule.from_grid = run.x - origin;
            }
            vec![run]
        }
        Some(PageLeader::Text {
            pattern,
            own,
            cycle,
            from_margin,
        }) => {
            // not a repair: with no page edge to take, the cycles lie on the margin's grid, as
            //   `none`'s do; the rotated text this answers is declined by name in `align`.
            let origin = origin.unwrap_or(run.x - from_margin);
            let (from, to) = (run.x - origin, run.x + run.advance - origin);
            let starts: Vec<f64> = tabs::cycles(from, to, cycle)
                .into_iter()
                .map(|at| origin + at)
                .collect();
            tabs::repetitions(&pattern, own, cycle, &starts)
                .into_iter()
                .map(|(x, text)| TextRun {
                    advance: metrics.advance(&run.font, &text),
                    text,
                    font: run.font.clone(),
                    x,
                    baseline: run.baseline,
                    decoration: Decoration::default(),
                    rule: None,
                    page_leader: None,
                })
                .collect()
        }
    }
}
