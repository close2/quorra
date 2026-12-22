//! What a page's structure asks of its content, looked up rather than searched for.
//!
//! ISO 32000-2 §14.7.5.1.1 gives a structure element two kinds of content item, a marked-content
//! sequence and a whole object, and a page's interpretation records what each drew in the order it
//! was drawn. A reading of the structure asks after every item of every element, so asked of the
//! lists themselves it costs the page's items times the page's sequences (ADR 9760). This is the
//! same two lists put in the order of their keys, once a page.

use std::ops::Range;

use pdf_syntax::ObjectId;

use super::report::{ContentStream, MarkedSpan, ObjectSpan};

/// A page's content items by what a structure element names them by.
///
/// Built from [`super::Interpretation::marked`] and [`super::Interpretation::objects`]; answers
/// exactly what a search of the two would.
#[derive(Debug, Default)]
pub struct ContentIndex<'a> {
    /// The sequences by [`key`], those of one key in the order they were drawn.
    sequences: Vec<&'a MarkedSpan>,
    /// The objects by their identity, those of one object in the order they were drawn.
    objects: Vec<&'a ObjectSpan>,
    /// The bytes of the readback some sequence covers: sorted, disjoint, none empty.
    covered: Vec<Range<usize>>,
}

/// §14.7.5.2's whole key: the identifier, and the stream it is unique within.
fn key(mcid: i64, stream: ContentStream) -> (i64, u8, Option<ObjectId>) {
    match stream {
        ContentStream::Page => (mcid, 0, None),
        ContentStream::Object(id) => (mcid, 1, Some(id)),
        ContentStream::Unnameable => (mcid, 2, None),
    }
}

/// The run of `sorted` whose key lies from `from` to `to`, both included.
fn run<'s, T, K: PartialOrd>(sorted: &'s [T], key: impl Fn(&T) -> K, from: &K, to: &K) -> &'s [T] {
    let start = sorted.partition_point(|item| key(item) < *from);
    let end = sorted.partition_point(|item| key(item) <= *to);
    // not a repair: two places this search found in its own list, not a value the file states.
    sorted.get(start..end).unwrap_or_default()
}

impl<'a> ContentIndex<'a> {
    /// The index of one page's marked-content sequences and structural objects.
    #[must_use]
    pub fn of(marked: &'a [MarkedSpan], objects: &'a [ObjectSpan]) -> Self {
        let mut sequences: Vec<&MarkedSpan> = marked.iter().collect();
        sequences.sort_by_key(|span| key(span.mcid, span.stream));
        let mut objects: Vec<&ObjectSpan> = objects.iter().collect();
        objects.sort_by_key(|span| span.object);
        let mut ranges: Vec<Range<usize>> = marked
            .iter()
            .map(|span| span.range.clone())
            .filter(|range| range.start < range.end)
            .collect();
        ranges.sort_by_key(|range| range.start);
        let mut covered: Vec<Range<usize>> = Vec::new();
        for range in ranges {
            match covered.last_mut() {
                Some(last) if last.end >= range.start => last.end = last.end.max(range.end),
                _ => covered.push(range),
            }
        }
        Self {
            sequences,
            objects,
            covered,
        }
    }

    /// Every sequence carrying this identifier, in whatever stream.
    fn carrying(&self, mcid: i64) -> &[&'a MarkedSpan] {
        run(&self.sequences, |span| span.mcid, &mcid, &mcid)
    }

    /// Whether any interpreted sequence carries this identifier, in whatever stream.
    #[must_use]
    pub fn carries(&self, mcid: i64) -> bool {
        !self.carrying(mcid).is_empty()
    }

    /// The sequences a structure element's content item names, by §14.7.5.2's rule and its one
    /// recovery, which [`super::named_sequences`] states in full.
    #[must_use]
    pub fn named(&self, mcid: i64, stm: Option<ObjectId>) -> &[&'a MarkedSpan] {
        let stream = stm.map_or(ContentStream::Page, ContentStream::Object);
        let wanted = key(mcid, stream);
        let exact = run(
            &self.sequences,
            |span| key(span.mcid, span.stream),
            &wanted,
            &wanted,
        );
        if !exact.is_empty() || stm.is_some() {
            return exact;
        }
        // The clause's `shall` is broken: nothing in the page's own stream carries this
        // identifier. One stream carrying it is a reading; two is an ambiguity, and an ambiguity
        // answers nothing. The run is in its streams' order, so its two ends are of one stream
        // exactly where all of it is.
        let carried = self.carrying(mcid);
        match (carried.first(), carried.last()) {
            (Some(first), Some(last)) if first.stream == last.stream => carried,
            _ => &[],
        }
    }

    /// What the page recorded of one object, each time it drew it.
    #[must_use]
    pub fn object(&self, object: ObjectId) -> &[&'a ObjectSpan] {
        let wanted = Some(object);
        run(&self.objects, |span| span.object, &wanted, &wanted)
    }

    /// The parts of `range` no marked-content sequence covers, in order:
    /// [`crate::structure::outside_sequences`]' answer.
    #[must_use]
    pub fn outside(&self, range: Range<usize>) -> Vec<Range<usize>> {
        let mut out = Vec::new();
        let mut at = range.start;
        let first = self.covered.partition_point(|part| part.end <= range.start);
        for part in self
            .covered
            .iter()
            .skip(first)
            .take_while(|part| part.start < range.end)
        {
            if part.start > at {
                out.push(at..part.start);
            }
            at = at.max(part.end);
        }
        if at < range.end {
            out.push(at..range.end);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::report::{ContentStream, MarkedSpan, Presence};
    use super::ContentIndex;
    use pdf_syntax::ObjectId;
    use std::ops::Range;

    fn span(mcid: i64, stream: ContentStream, range: Range<usize>) -> MarkedSpan {
        MarkedSpan {
            mcid,
            stream,
            range,
            drawn: None,
            enclosed_a_refusal: false,
            presence: Presence::Shown,
        }
    }

    /// ISO 32000-2 §14.7.5.2's key is the identifier and its stream; an absent `/Stm` means the
    /// page's own stream, recovered from the one other stream carrying the identifier and from
    /// no two.
    #[test]
    fn a_content_item_is_named_by_its_identifier_and_its_stream() {
        let form = |number| ContentStream::Object(ObjectId::new(number, 0));
        let spans = [
            span(1, form(9), 0..2),
            span(0, ContentStream::Page, 2..4),
            span(0, form(9), 4..6),
            span(2, form(9), 6..8),
            span(2, form(8), 8..10),
            span(1, form(9), 10..12),
        ];
        let index = ContentIndex::of(&spans, &[]);
        let ranges = |mcid, stm: Option<u32>| -> Vec<Range<usize>> {
            index
                .named(mcid, stm.map(|number| ObjectId::new(number, 0)))
                .iter()
                .map(|span| span.range.clone())
                .collect()
        };
        assert_eq!(
            ranges(0, None),
            vec![2..4],
            "the page's own, not the form's"
        );
        assert_eq!(ranges(0, Some(9)), vec![4..6]);
        assert_eq!(ranges(1, None), [0..2, 10..12], "the one stream, in order");
        assert!(ranges(2, None).is_empty(), "two streams carry it");
        assert!(
            ranges(1, Some(8)).is_empty(),
            "a stated stream is not recovered"
        );
        assert!(index.carries(2) && !index.carries(3));
    }

    /// What is left of a range is what the search of every sequence leaves of it.
    #[test]
    fn what_no_sequence_covers_is_what_the_search_leaves() {
        let page = ContentStream::Page;
        let spans = [
            span(0, page, 12..15),
            span(1, page, 10..13),
            span(2, page, 20..20),
            span(3, page, 25..40),
            span(4, page, 0..5),
        ];
        let index = ContentIndex::of(&spans, &[]);
        for range in [0..50, 5..10, 11..14, 14..26, 20..20, 30..35, 41..50] {
            assert_eq!(
                index.outside(range.clone()),
                crate::structure::outside_sequences(range.clone(), &spans),
                "{range:?}"
            );
        }
        assert_eq!(index.outside(5..26), [5..10, 15..25]);
    }
}
