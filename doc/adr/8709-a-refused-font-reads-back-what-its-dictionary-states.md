# 8709 — A refused font reads back what its dictionary states about its codes

Session 3064. Status: **accepted**. Finding 2368-X11. Amends ADR 1094 (a refused program keeps the document's metrics). Context:
ISO 32000-2 §9.10.1, §9.10.2, §9.3.6; ADR 8645 (a show's once-per-operator decisions).

ADR 1094 kept a refused font's displacements and deliberately read nothing back: "a code named here would be selectable text with
nothing under it". That sentence decides selection, not search. §9.10.1 gives extraction its own purpose — a need that "arises during
operations such as searching, indexing, and exporting of text to other file formats" — and two of §9.10.2's methods are statements of
the *dictionary* about a *code*: the `/ToUnicode` `CMap`, and for a composite font the registered collection its descendant's
`/CIDSystemInfo` names. Refusing the program leaves both standing.

**Decision.** `pdf_font::LoadedFont::metrics_only` keeps the font's `/ToUnicode` and collection, and `type3::Type3Font::metrics_only`
its `/ToUnicode`. `advance_through_a_refused_font` reads each code back through `read_back`, places its quadrilateral where `/W` or
`/Widths` puts it, word gaps and §14.8.2.5.3's reversal as the ordinary path, and paints under mode 3's painting: nothing.
Declined, each for a stated reason: the program's own statements (there is none); §9.10.2's second method, whose condition is that
"the glyph selection algorithm (see 9.6.5, "Character encoding") uses a glyph name" — no glyph was selected; and the closing
permission to choose a character, for a code no mark stands for. A refused code is not counted among `codes_without_a_character`: the
page's `Unsupported::Font` already reports the whole font, and the string is still counted as text the page could not draw.

**The quads are kept** (the finding's choice, stated): a search hit has to be shown somewhere, and the producer's position is the only
one the file states. Selecting it highlights blank paper beside a report saying why the paper is blank.

**Tests.** `refused_font_metrics::a_refused_composite_font_reads_back_what_its_to_unicode_states` (the finding's Identity-H shape,
through the constructor: whether a page refuses it depends on the machine's CJK faces) and
`a_refused_font_is_read_back_and_placed_where_its_widths_say` (a Type 3 font with no `/CharProcs`, refused by the file alone; its
control without `/ToUnicode` reads nothing, where the byte would have read `AB`).
