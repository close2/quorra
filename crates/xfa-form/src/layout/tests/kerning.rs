//! A font's pair kerning (page 742's `kerningMode`, page 1203's `kerning-mode`; ADR 8445): the
//! host kerns the text by its face's pairs or says why not, and is handed each run's direction,
//! which decides what a pair is. Measures are the fixed-pitch host's (every character 5 points
//! wide at the 10-point default).

use std::cell::RefCell;

use super::{Pitch, near};
use crate::layout::{Layout, LineMetrics, Neighbours, TextMetrics, UNKERNED_BY_HOST, lay_out};
use crate::locale::LocaleSet;
use crate::merge::FormDom;
use crate::template::{Font, Template};
use crate::xml::parse;

const XHTML: &str = "xmlns=\"http://www.w3.org/1999/xhtml\"";

/// A host that kerns: each run read right to left is a point narrower than the fixed pitch, so a
/// placed run shows which direction it was measured in, and every run handed to it is recorded
/// with its direction.
struct Kerns(RefCell<Vec<(String, bool)>>);

impl TextMetrics for Kerns {
    fn advance(&self, font: &Font, text: &str) -> f64 {
        self.advance_between(font, text, &Neighbours::default(), false)
    }

    fn advance_between(&self, font: &Font, text: &str, _: &Neighbours, right_to_left: bool) -> f64 {
        self.0.borrow_mut().push((text.to_owned(), right_to_left));
        Pitch.advance(font, text) - if right_to_left { 1.0 } else { 0.0 }
    }

    fn unkerned(&self, _: &Font, _: &str) -> Option<&'static str> {
        None
    }

    fn line(&self, font: &Font) -> LineMetrics {
        Pitch.line(font)
    }
}

/// `body`, a root subform's content, laid out with `metrics`.
fn laid_by(body: &str, metrics: &dyn TextMetrics) -> Layout {
    let xdp = format!(
        "<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\"><template><subform name=\"A\">\
         <pageSet><pageArea name=\"X\"><medium short=\"8.5in\" long=\"11in\"/>\
         <contentArea name=\"Y\" w=\"8in\" h=\"10in\"/></pageArea></pageSet>{body}\
         </subform></template></xdp:xdp>"
    );
    let tree = parse(xdp.as_bytes()).expect("well formed");
    let template = Template::read(&tree, tree.first("template").expect("a template"));
    let form = FormDom::from_xdp(xdp.as_bytes()).expect("merges");
    lay_out(&template, &form, &LocaleSet::default(), metrics).expect("lays out")
}

const PLAIN: &str = "<draw name=\"P\" w=\"4in\"><font kerningMode=\"pair\"/><value><text>AV</text>\
                     </value></draw>";

/// Page 742's "Pair kerning is applied" is the host's to carry out: a host that kerns is not
/// declined, plain or rich, and one that kerns nothing is, by the reason it gives.
#[test]
fn pair_kerning_is_declined_only_where_the_host_does_not_kern() {
    let rich = format!(
        "<draw name=\"R\" w=\"4in\"><font kerningMode=\"pair\"/><value><exData \
         contentType=\"text/html\"><body {XHTML}><p>AV</p></body></exData></value></draw>"
    );
    let span = format!(
        "<draw name=\"S\" w=\"4in\"><value><exData contentType=\"text/html\"><body {XHTML}><p>A\
         <span style=\"kerning-mode:pair\">V</span></p></body></exData></value></draw>"
    );
    for body in [PLAIN, &rich, &span] {
        let kerned = laid_by(body, &Kerns(RefCell::default()));
        assert!(kerned.declined.is_empty(), "{body}: {:?}", kerned.declined);
        let unkerned = laid_by(body, &Pitch);
        assert_eq!(
            unkerned
                .declined
                .iter()
                .map(|remark| remark.what)
                .collect::<Vec<_>>(),
            [UNKERNED_BY_HOST],
            "{body}"
        );
    }
}

/// The host is handed each run's direction (page 57, UAX #9's odd level): in a Hebrew draw the
/// Hebrew words, with the space UAX #9 resolves to their level, are measured right to left and the
/// Latin word between them left to right, and each run is placed as wide as it was measured.
#[test]
fn each_run_is_measured_in_its_own_direction() {
    let host = Kerns(RefCell::default());
    let layout = laid_by(
        "<draw name=\"P\" w=\"2in\" h=\"1in\" locale=\"he_IL\"><font kerningMode=\"pair\"/>\
         <value><text>\u{5D0}\u{5D1} cd \u{5D2}\u{5D3}</text></value></draw>",
        &host,
    );
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
    let measured = host.0.into_inner();
    assert!(
        measured.contains(&(" \u{5D2}\u{5D3}".to_owned(), true))
            && measured.contains(&("cd".to_owned(), false)),
        "{measured:?}"
    );
    let runs: Vec<_> = layout.pages[0]
        .nodes
        .iter()
        .flat_map(|node| &node.text)
        .map(|run| (run.text.as_str(), run.advance, run.right_to_left))
        .collect();
    let hebrew = runs
        .iter()
        .find(|run| run.0 == " \u{5D2}\u{5D3}")
        .expect("the last Hebrew word's run");
    assert!(hebrew.2 && near(hebrew.1, 14.0), "{runs:?}");
    let latin = runs
        .iter()
        .find(|run| run.0.contains("cd"))
        .expect("the Latin word's run");
    assert!(!latin.2, "{runs:?}");
}
