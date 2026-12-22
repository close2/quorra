//! Comparing a quotation in a doc comment against the standard's own words.
//!
//! `CLAUDE.md` principle 5 says quotation marks mean verbatim, and until this module existed
//! nothing checked it: of five quotations sampled by hand, three were paraphrases wearing
//! quotation marks. A paraphrase is often the clearer thing to write — what it must not do
//! is claim to be the standard's sentence, because a reader checking the code against the
//! clause then checks it against a summary someone made of the clause.
//!
//! # What "verbatim" is allowed to ignore
//!
//! The comparison is against a *Markdown conversion* of a PDF, read by a Rust doc comment,
//! so three differences are noise rather than signal and are normalised away:
//!
//! - **Layout.** Line breaks, indentation and runs of spaces carry nothing; the conversion
//!   reflows and a doc comment wraps at 96 columns. Whitespace is collapsed to one space.
//! - **Markup.** The conversion writes emphasis as `*` and escapes `_`; a doc comment writes
//!   `` `post` `` so that rustdoc renders a table name as code. Both are stripped, from both
//!   sides, so the comparison is of words.
//! - **Typography.** The conversion carries curly quotes and non-breaking spaces where a
//!   doc comment is typed with the ASCII forms — and a **quotation mark of any shape is
//!   dropped outright**, for the reason [`normalise`] gives with its witness.
//!
//! The conversion also inlines page images as base64 `![Image]` lines, which are megabytes
//! of noise no quotation can match; they are dropped.
//!
//! # Elision
//!
//! A quotation may drop the middle of a sentence with `…`, which is honest and often
//! necessary — the standard's sentences are long. The fragments either side must then occur
//! **in order**, so an elision cannot join two clauses' worth of text into a sentence the
//! standard does not contain.
//!
//! # Where a quotation *begins*
//!
//! [`quoted_spans`] is the other half of the same rule and the one nothing used to have: what
//! [`normalise`] compares, this finds. `CLAUDE.md` makes a pair of quotation marks a claim to
//! be verbatim wherever it is written, so a `"` … `"` **or** a `'` … `'` in a ledger note, a
//! doc comment or one of this project's own documents is a quotation whether or not any gate
//! reads it.

/// Reduces text to the words a quotation is compared by.
///
/// Applied to both sides, so it can only ever make the comparison *coarser* — it cannot
/// make a paraphrase pass unless the paraphrase differs in nothing but layout and markup.
///
/// # A quotation mark is markup, and the conversion proves it
///
/// Every shape of quotation mark — `'`, `"` and the four curly forms — is dropped rather than
/// folded onto one of them, which puts it in the same category as the `*` and the `` ` ``
/// above. The witness is §14.8.6, where the standard sets one glyph and `doc/md/` writes it
/// two ways on two pages: §14.8.6.1's namespace name comes out as `"http://iso.org/pdf2/ssn"`
/// and §14.8.6.3's as `' http://www.w3.org/1998/Math/MathML '`, from `“…”` in both places —
/// a different mark **and** a space inserted inside it. `pdftotext -layout` over the PDF in
/// `doc/` is what settles that, and a comparison that kept either the mark or the space would
/// call a verbatim quotation of §14.8.6.3 absent from the standard.
///
/// What it costs is a quotation that differs from the standard in nothing but its punctuation
/// marks and its apostrophes, which is a price this comparison already pays for emphasis.
///
/// It does **not** repair the conversion's other spacing habit — `14.8.6.3 , ' Other
/// namespaces '` has a space before the comma as well — because that one needs the whitespace
/// taken out altogether, which is [`crate::prose::folded`]'s coarsening and not a gate's.
#[must_use]
pub fn normalise(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        // A page image, inlined as base64 by the conversion. Megabytes, and never words.
        if line.trim_start().starts_with("![Image]") {
            continue;
        }
        for character in line.chars() {
            match character {
                character if dropped(character) => {}
                // Every dash the two renderings disagree about. The standard's table captions
                // are set with an en dash and `doc/md/` writes a hyphen — "Table 42 —Operators"
                // against "Table 42 -Operators" — and the difference is the conversion's, not a
                // misquotation. The minus sign is here for the same reason one line down in a
                // formula.
                '\u{2010}' | '\u{2011}' | '\u{2012}' | '\u{2013}' | '\u{2014}' | '\u{2015}'
                | '\u{2212}' => out.push('-'),
                character if character.is_whitespace() => out.push(' '),
                character => out.push(plain(character)),
            }
        }
        out.push(' ');
    }

    let mut collapsed = String::with_capacity(out.len());
    let mut in_space = true;
    for character in out.chars() {
        if character == ' ' {
            if !in_space {
                collapsed.push(' ');
            }
            in_space = true;
        } else {
            collapsed.push(character);
            in_space = false;
        }
    }
    collapsed.trim().to_owned()
}

/// Whether [`normalise`] drops `character` outright.
///
/// Markdown emphasis, inline code, the conversion's backslash escapes — and every quotation
/// mark, straight or curly, for the reason [`normalise`] gives.
///
/// Square brackets go with them, because in a quotation they are the writer's rather than the
/// standard's: `[a] semicircular arc` is §8.4.3.3's sentence with its opening letter lowercased
/// to sit inside another one, and `[…]` is an elision whose ellipsis this module already
/// understands. Dropping the brackets leaves both exactly what the standard wrote.
pub(crate) fn dropped(character: char) -> bool {
    matches!(
        character,
        '*' | '`'
            | '_'
            | '\\'
            | '#'
            | '\''
            | '"'
            | '\u{2018}'
            | '\u{2019}'
            | '\u{201c}'
            | '\u{201d}'
            | '['
            | ']'
    )
}

/// Whether `quotation` occurs in already-[`normalise`]d `haystack`.
///
/// The quotation is normalised here, and split on the ellipsis so that its fragments are
/// required in order rather than as one string.
///
/// # The second attempt, with the spaces gone
///
/// A match is tried twice: as written, and then with every space removed from both sides.
/// **The conversion breaks words**, and it does so silently — `doc/md/`'s §8.7.4.5.2 reads
/// "Points wi thin the shading's bounding box", where `doc/ISO_32000-2_sponsored_EC3.pdf`
/// reads "Points within". A quotation that is the standard's own words, checked against a
/// rendering of the standard that is not, is reported as a misquotation of the standard;
/// when `raster/`'s 283 files first entered this gate, **20 of the 43 divergences it
/// reported were this and nothing else**.
///
/// The cost, written down rather than hidden: with the spaces gone a quotation can match
/// across a word boundary the standard does not have — "the shape" would be found inside
/// "…of the shapes". It is bounded by the pass order (an exact match is always preferred),
/// by [`MIN_WORDS`], and by the length of anything a blockquote holds; and the alternative
/// is a gate whose findings are its own conversion's defects, which teaches a round to edit
/// correct comments until an incorrect file agrees with them.
///
/// # And the hyphens inside a word
///
/// **The conversion also loses the hyphen of a compound it finds broken across a line**:
/// `doc/md/` writes `crossreference`, `markedcontent` and `nonisolated` where the PDF sets
/// `cross-reference`, `marked-content` and `non-isolated`. `doc/todo/48`'s disagreement sweep
/// (`tools/pdf-retrieve/examples/disagreement_sweep.rs`) counts those losses over the whole
/// standard, and while the second attempt kept the hyphens, a quotation corrected to the PDF's
/// spelling failed here and the conversion's spelling passed — the gate required the loss. So
/// the second attempt also takes out every hyphen that stands between two letters. A hyphen
/// beside a digit is kept, because there it is a minus sign and changes a value (ADR 9286).
#[must_use]
pub fn occurs_in(haystack: &str, quotation: &str) -> bool {
    // Case is the writer's, not the standard's. A sentence quoted inside another one has its
    // opening letter changed by the convention this project's own `CLAUDE.md` uses — `[t]he
    // implementation of such a schema`, `[a] semicircular arc` — and the brackets are dropped one
    // step earlier by [`normalise`], which leaves only the case to fold. Nothing a blockquote
    // holds is short enough for case to have been what distinguished it.
    let haystack = haystack.to_lowercase();
    let quotation = normalise(quotation).to_lowercase();
    occurs_as_written(&haystack, &quotation)
        || occurs_as_written(&squeezed(&haystack), &squeezed(&quotation))
}

/// [`occurs_in`]'s ordered-fragment search over one pair of already-prepared strings.
fn occurs_as_written(haystack: &str, quotation: &str) -> bool {
    let mut rest = haystack;
    for fragment in quotation
        .split(['\u{2026}'])
        .flat_map(|part| part.split("..."))
    {
        let fragment = fragment.trim();
        if fragment.is_empty() {
            continue;
        }
        let Some(position) = rest.find(fragment) else {
            return false;
        };
        let after = position.saturating_add(fragment.len());
        rest = rest.get(after..).unwrap_or_default();
    }
    true
}

/// One character with the standard's typesetting taken off it.
///
/// **The standard sets its variables in a mathematical font and its indices below the line**, and
/// a comment quoting `Domain₀ = Bounds₀` writes `Domain0 = Bounds0` because a doc comment is
/// prose. Neither is a misquotation of the other: the letters are the same letters, and what
/// differs is the plane of Unicode the renderer reached for. Mathematical Alphanumeric Symbols
/// are laid out in blocks of fifty-two — twenty-six capitals then twenty-six minuscules — and
/// their digits in blocks of ten, so the fold is arithmetic rather than a table.
///
/// The cost: the *style* is lost, so bold `𝐁` and italic `𝐵` both become `B`. A quotation whose
/// meaning turned on the style would be one this comparison could not check, and the standard
/// distinguishes its variables by letter rather than by weight.
fn plain(character: char) -> char {
    let code = character as u32;
    // Every subtraction below is guarded by the range arm that reaches it, and the two additions
    // by the modulus above them; `saturating_*` is used anyway, because a guard and a proof are
    // different things and only one of them survives an edit.
    let folded = match code {
        // Subscript and superscript digits, which the conversion keeps where the PDF sets an
        // index below or above the line: `Bounds₀`, `𝛼ₛ`.
        0x2080..=0x2089 => Some(code.saturating_sub(0x2080)),
        0x2070 => Some(0),
        0x00b9 => Some(1),
        0x00b2 => Some(2),
        0x00b3 => Some(3),
        0x2074..=0x2079 => Some(code.saturating_sub(0x2074).saturating_add(4)),
        // The fraction slash, which §8.3.2.3's `1⁄72` is set with and a comment types as `/`.
        0x2044 => return '/',
        // Mathematical digits, in blocks of ten.
        0x1d7ce..=0x1d7ff => Some(code.saturating_sub(0x1d7ce) % 10),
        _ => None,
    };
    if let Some(digit) = folded {
        return char::from_digit(digit, 10).unwrap_or(character);
    }
    // Mathematical Latin letters, in blocks of fifty-two.
    if (0x1d400..=0x1d6a3).contains(&code) {
        let offset = code.saturating_sub(0x1d400) % 52;
        let letter = if offset < 26 {
            b'A'.saturating_add(u8::try_from(offset).unwrap_or(0))
        } else {
            b'a'.saturating_add(u8::try_from(offset.saturating_sub(26)).unwrap_or(0))
        };
        return char::from(letter);
    }
    character
}

/// A [`normalise`]d text with its spaces taken out, and then every hyphen that stands between
/// two letters, for [`occurs_in`]'s second attempt.
///
/// The spaces go first because the conversion also writes a compound as `block- progression`,
/// with its hyphen kept and a space after it; the hyphen is judged by the letters it joins once
/// the space has gone.
fn squeezed(text: &str) -> String {
    let characters: Vec<char> = text.chars().filter(|character| *character != ' ').collect();
    let letter = |position: Option<usize>| {
        position
            .and_then(|position| characters.get(position))
            .is_some_and(|neighbour| neighbour.is_alphabetic())
    };
    characters
        .iter()
        .enumerate()
        .filter(|&(at, character)| {
            *character != '-' || !(letter(at.checked_sub(1)) && letter(at.checked_add(1)))
        })
        .map(|(_, character)| *character)
        .collect()
}

/// The shortest span between two marks that is treated as a quotation at all.
///
/// A pair of quotation marks round three words is usually a term being named — "soft mask",
/// "the `post` table" — rather than a sentence being quoted, and the standard says four-word
/// phrases like "shall be the same" on many pages. Four is where a span starts carrying enough
/// of a sentence to be checkable.
pub const MIN_WORDS: usize = 4;

/// Which pair of marks delimits a quotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// `"` … `"`, straight or curly.
    Double,
    /// `'` … `'`, straight or curly — the population no sweep could see until this module
    /// collected it.
    Single,
}

/// Every quoted span of a piece of prose, in the order it makes them.
///
/// # The single-quoted half, and why it took until now
///
/// `CLAUDE.md` binds *quotation marks*, not one shape of them, and this project writes both:
/// `doc/conformance/ledger.toml` quotes the standard in single quotes wherever the note
/// already sits inside a TOML string that would have to escape a `"`. Three sweeps read the
/// double-quoted spans and none of them could see the others — §12.7.5.2.2's stale quotation
/// was in single quotes and was found through the source rather than by any instrument
/// (ADR 0254, `doc/todo/48`'s third owed item).
///
/// The reason it was left is real and is what the rule below is for: **an apostrophe is the
/// same character as a closing single quote**, so a scanner that pairs every `'` makes an
/// opening mark of every possessive. So a `'` opens a span only where nothing or a space or a
/// bracket precedes it, and closes one only where nothing or a space or ordinary punctuation
/// follows it. `Table 89's` and `don't` fail the first test; `elements'` and `processors'`
/// fail it too, because a plural possessive's mark also has a letter before it. A curly `‘`
/// is unambiguous and needs neither test.
///
/// The noise shape this rule cannot reason its way out of is the standard's own vocabulary:
/// §9.4.3 names two text-showing operators `'` and `"`, so a note listing them opens a span on
/// an operator. `closing_single` is what bounds the damage that does.
///
/// A mark inside a backticked code span is code and not a mark at all — `` `"` `` is the
/// operator's name, and read as an opening mark it took the prose up to the next quotation as a
/// quotation and lost the real one after it (`code_spans`, ADR 5893).
///
/// A mark that never closes is dropped rather than run to the end of the text: nothing closed
/// it, so there is no span. Both curly shapes are the same marks — these documents are typed
/// with both — and a span shorter than [`MIN_WORDS`] is not collected.
#[must_use]
pub fn quoted_spans(text: &str) -> Vec<(Mark, String)> {
    let characters: Vec<char> = text.chars().collect();
    let code = code_spans(&characters);
    let in_code = |index: usize| code.get(index).copied().unwrap_or(false);
    let mut found = Vec::new();
    let mut at = 0usize;
    while let Some(&character) = characters.get(at) {
        let opening = at.saturating_add(1);
        if in_code(at) {
            at = opening;
            continue;
        }
        if is_double(character) {
            let Some(close) = (opening..characters.len()).find(|index| {
                !in_code(*index) && characters.get(*index).copied().is_some_and(is_double)
            }) else {
                break;
            };
            collect(&mut found, Mark::Double, &characters, opening, close);
            at = close.saturating_add(1);
            continue;
        }
        let before = at.checked_sub(1).and_then(|back| characters.get(back));
        if opens_single(character, before.copied())
            && let Some(close) = closing_single(&characters, &code, opening)
        {
            collect(&mut found, Mark::Single, &characters, opening, close);
            at = close.saturating_add(1);
            continue;
        }
        at = opening;
    }
    found
}

/// Where the single-quoted span opened at `from` closes, if it does.
///
/// **A double quotation mark ends the search rather than being passed over**, and that is what
/// keeps a doubtful opener cheap: a `'` this rule reads as opening a quotation — §9.4.3's
/// operator, most often — would otherwise run to the next apostrophe with a space after it and
/// swallow every double-quoted span in between, taking real quotations out of the sweep to
/// report one that is not. What the bound costs is a single-quoted quotation that carries one
/// of the standard's own `(see 9.8, "Font descriptors")` cross-references, and it costs it
/// cheaply: the inner span is then collected as a quotation in its own right, so nothing goes
/// unread either way.
fn closing_single(characters: &[char], code: &[bool], from: usize) -> Option<usize> {
    for index in from..characters.len() {
        let character = characters.get(index).copied()?;
        if code.get(index).copied().unwrap_or(false) {
            continue;
        }
        if is_double(character) {
            return None;
        }
        if is_single(character) && closes_single(characters.get(index.saturating_add(1)).copied()) {
            return Some(index);
        }
    }
    None
}

/// Which characters sit inside a backticked code span, the backticks included.
///
/// Markdown's rule, which these notes are written in: a run of backticks opens a span that the
/// next run of the same length closes, so a span opened by two backticks may hold one. A run
/// nothing closes is literal backticks and opens nothing.
fn code_spans(characters: &[char]) -> Vec<bool> {
    let mut inside = vec![false; characters.len()];
    let run_at = |from: usize| {
        characters
            .get(from..)
            .unwrap_or_default()
            .iter()
            .take_while(|character| **character == '`')
            .count()
    };
    let mut at = 0usize;
    while at < characters.len() {
        let length = run_at(at);
        if length == 0 {
            at = at.saturating_add(1);
            continue;
        }
        let body = at.saturating_add(length);
        let mut search = body;
        let mut close = None;
        while search < characters.len() {
            let found = run_at(search);
            if found == length {
                close = Some(search);
                break;
            }
            search = search.saturating_add(found.max(1));
        }
        match close {
            Some(close) => {
                let end = close.saturating_add(length);
                for flag in inside.get_mut(at..end).unwrap_or_default() {
                    *flag = true;
                }
                at = end;
            }
            None => at = body,
        }
    }
    inside
}

/// Takes the span between two marks, where it is long enough to be a quotation.
fn collect(
    found: &mut Vec<(Mark, String)>,
    mark: Mark,
    characters: &[char],
    from: usize,
    to: usize,
) {
    let span: String = characters
        .get(from..to)
        .unwrap_or_default()
        .iter()
        .collect();
    if span.split_whitespace().count() >= MIN_WORDS {
        found.push((mark, span));
    }
}

/// A double quotation mark of either shape.
fn is_double(character: char) -> bool {
    matches!(character, '"' | '\u{201c}' | '\u{201d}')
}

/// A single quotation mark of either shape — which is also the apostrophe.
fn is_single(character: char) -> bool {
    matches!(character, '\'' | '\u{2018}' | '\u{2019}')
}

/// Whether a single mark opens a quotation, given the character before it.
///
/// A backtick and an asterisk are deliberately **not** openers: these documents write
/// `` `Tree::role`'s `` and `**the standard**'s` all the time, and admitting them would make
/// an opening mark of the commonest possessive in the tree.
fn opens_single(character: char, before: Option<char>) -> bool {
    if character == '\u{2018}' {
        return true;
    }
    character == '\''
        && before.is_none_or(|before| {
            before.is_whitespace()
                || matches!(
                    before,
                    '(' | '[' | '{' | '"' | '\u{201c}' | '\u{2014}' | '\u{2013}'
                )
        })
}

/// Whether a single mark closes a quotation, given the character after it.
fn closes_single(after: Option<char>) -> bool {
    after.is_none_or(|after| {
        after.is_whitespace()
            || matches!(
                after,
                '.' | ','
                    | ';'
                    | ':'
                    | '!'
                    | '?'
                    | ')'
                    | ']'
                    | '}'
                    | '"'
                    | '\u{201d}'
                    | '\u{2014}'
                    | '\u{2013}'
            )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The PDF's `cross-reference`, quoted, is found in the conversion's `crossreference`; a
    /// minus sign is not a hyphen and is not taken out (ADR 9286).
    #[test]
    fn a_compound_s_hyphen_the_conversion_lost_is_not_a_misquotation() {
        let conversion = normalise("However crossreference streams allow larger files");
        assert!(occurs_in(
            &conversion,
            "However cross-reference streams allow larger files"
        ));
        let broken = normalise("measured in the block- progression direction");
        assert!(occurs_in(
            &broken,
            "measured in the block-progression direction"
        ));
        let formula = normalise("the value shall be 1 at the start of the range");
        assert!(!occurs_in(
            &formula,
            "the value shall be -1 at the start of the range"
        ));
    }

    /// §8.3.2.3 sets `1⁄72` with U+2044 FRACTION SLASH; a comment types a solidus (ADR 9806).
    #[test]
    fn a_fraction_slash_is_a_solidus() {
        let printed = normalise("a default unit of 1\u{2044}72 inch");
        assert!(occurs_in(&printed, "a default unit of 1/72 inch"));
        assert!(!occurs_in(&printed, "a default unit of 1 72 inch"));
    }

    #[test]
    fn layout_markup_and_typography_are_noise() {
        let standard = normalise(
            "shall be looked up in the font\nprogram's *post* table (see 9.6.5.4, \u{201c}Encodings\u{201d})",
        );
        assert!(occurs_in(
            &standard,
            "looked up in the font program's `post` table"
        ));
    }

    #[test]
    fn a_paraphrase_does_not_pass() {
        let standard = normalise("shall represent the concentrations of these process colourants");
        assert!(!occurs_in(
            &standard,
            "concentrations of process colourants"
        ));
    }

    #[test]
    fn an_elision_requires_its_fragments_in_order() {
        let standard = normalise(
            "aligning the darkest colour of the source with the darkest colour of the display",
        );
        assert!(occurs_in(
            &standard,
            "aligning the darkest colour \u{2026} with the darkest colour"
        ));
        assert!(!occurs_in(
            &standard,
            "with the darkest colour \u{2026} aligning the darkest colour"
        ));
    }

    #[test]
    fn an_inlined_page_image_is_not_searchable_text() {
        let standard = normalise("before\n![Image](data:image/png;base64,AAAABBBB)\nafter");
        assert_eq!(standard, "before after");
    }

    /// §14.8.6.3's witness, as `doc/md/` writes it: the standard's `“…”` comes out as a single
    /// quote with a space inside it, and the space goes with the mark once the mark is gone.
    #[test]
    fn the_conversions_two_spellings_of_one_quotation_mark_are_the_same_mark() {
        let standard = normalise(
            "as would be identified by the NS entry in a namespace dictionary, shall have the \
             value:\n\n' http://www.w3.org/1998/Math/MathML '\n\nNOTE 1 MathML is the only",
        );
        assert!(occurs_in(
            &standard,
            "shall have the value: \u{201c}http://www.w3.org/1998/Math/MathML\u{201d}"
        ));
    }

    #[test]
    fn a_span_of_three_words_is_a_term_rather_than_a_quotation() {
        assert_eq!(
            quoted_spans("the \"soft mask\" entry"),
            [] as [(Mark, String); 0]
        );
        assert_eq!(
            quoted_spans("the \u{201c}four words go here\u{201d} entry"),
            vec![(Mark::Double, "four words go here".to_owned())]
        );
    }

    /// The whole reason the single-quoted half was left unread for eleven hundred spans.
    #[test]
    fn a_possessive_does_not_open_a_quotation() {
        assert_eq!(
            quoted_spans("`Tree::role`'s walk is what the clause states"),
            [] as [(Mark, String); 0]
        );
        assert_eq!(
            quoted_spans("the standard's own words about what a reader owes"),
            [] as [(Mark, String); 0]
        );
        assert_eq!(
            quoted_spans("PDF processors' handling of a flatness tolerance"),
            [] as [(Mark, String); 0]
        );
    }

    #[test]
    fn a_single_quoted_span_is_a_quotation() {
        assert_eq!(
            quoted_spans("the clause's own 'high-order overflow shall be ignored', read again"),
            vec![(
                Mark::Single,
                "high-order overflow shall be ignored".to_owned()
            )]
        );
    }

    /// A quotation that carries an apostrophe inside it: the inner mark has a letter after it,
    /// so it cannot be the closing one.
    #[test]
    fn an_apostrophe_inside_a_single_quoted_span_does_not_close_it() {
        assert_eq!(
            quoted_spans("Table 227 says 'the field's value shall be ignored' here"),
            vec![(
                Mark::Single,
                "the field's value shall be ignored".to_owned()
            )]
        );
    }

    #[test]
    fn a_mark_that_never_closes_opens_nothing() {
        assert_eq!(
            quoted_spans("a note that opens \"and never closes it again"),
            [] as [(Mark, String); 0]
        );
    }

    /// §9.4.3's operator names are quotation marks, and a note that lists them must not lose
    /// the quotations after it.
    #[test]
    fn a_doubtful_single_mark_does_not_swallow_the_quotation_after_it() {
        assert_eq!(
            quoted_spans(
                "Table 103 names the operator ' and the row goes on to say \
                 \"a sentence of the standard's own\" about it"
            ),
            vec![(Mark::Double, "a sentence of the standard's own".to_owned())]
        );
    }

    /// A single-quoted span inside a double-quoted one belongs to the quotation that encloses
    /// it, and is not reported twice.
    #[test]
    fn a_nested_span_is_the_outer_quotation() {
        assert_eq!(
            quoted_spans("a text annotation is \"a 'sticky note' attached to a point\" here"),
            vec![(
                Mark::Double,
                "a 'sticky note' attached to a point".to_owned()
            )]
        );
    }

    /// §9.4.3's `"` operator written as code — `` `"` `` — is code, not an opening mark: it
    /// opened a span that ran to the next real quotation mark and took the prose between as a
    /// quotation, and the real quotation after it was lost.
    #[test]
    fn a_mark_inside_a_code_span_is_code_and_not_a_quotation_mark() {
        assert_eq!(
            quoted_spans(
                "the operator `\"` sets Tw and Tc first, and `'` moves to the next line; the \
                 clause says \"the string shall be shown here\" of both"
            ),
            vec![(Mark::Double, "the string shall be shown here".to_owned())]
        );
        assert_eq!(
            quoted_spans("a run ``a`\"b`` of two backticks, then \"four words in quotes\""),
            vec![(Mark::Double, "four words in quotes".to_owned())]
        );
    }
}
