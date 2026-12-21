# 9199 — A yes that releases nothing says so

Session 3125. Status: **accepted, built** (`viewer-core`'s `viewer/editing.rs`: `extract_granted`;
`viewer/pointer.rs`: `press_granted`). Review 2470's V12. Context: ADRs 4177, 8416; 2316-R07;
`CLAUDE.md` trap 5.

## The question

Two held questions could be answered yes and then do nothing without a word: an extraction whose file
is no longer listed where it was asked (a page turned past the page's `/AF`, a collection folder
changed), and a press on a read-only annotation of a document no longer in front. The person was
asked, said yes, and heard nothing.

## The decision

Each says why the yes released nothing, as an `Event::Reported` on the document the question was
about: the extraction names the file and says to ask again from where it is listed now; the press
says the document is no longer in front and to press again where the annotation is shown. Neither
goes ahead on a guess: the question was about one file in one list and one click on one page, and
finding "the same" file elsewhere or pressing on another page would be doing what nobody agreed to
(`open.rs`'s `Held` resolves before it holds for that reason).

## What it costs

Two sentences. Tests: `attachment_offers.rs`'s
`a_yes_to_an_extraction_no_longer_listed_says_it_saved_nothing` (a two-page variant of its fixture)
and `read_only_and_locked_levels.rs`'s
`a_yes_to_a_press_on_a_document_turned_away_from_says_it_released_nothing`.
