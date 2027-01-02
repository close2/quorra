/*
 * open_a_page.c — the whole ABI exercised from C, with numbers rather than adjectives.
 *
 * The two Rust hosts prove the vocabulary; only a C program proves the ABI. This one opens a
 * document, checks that the library agrees with this header, prints every event it is given —
 * including any kind it has never heard of — draws the first page, turns to the second, asks two
 * queries, reads §12.3.3's outline, and copies the pixels out. Every number it prints is read off
 * the library rather than asserted here.
 *
 *   cc -I../include open_a_page.c -o open_a_page -lpdf_viewer_ffi -L<where the cdylib is>
 *   ./open_a_page <file.pdf> [<form.pdf>]
 *
 * The second argument is optional and is where §12.7's half runs: a form has to come from a
 * document that has one, and the five-page application note the first argument names does not.
 *
 * `tests/a_c_program_drives_the_abi.rs` builds and runs exactly this, and skips when there is no
 * C compiler on the machine.
 *
 * Exit status: 0 if every step succeeded, 1 otherwise, with the failing step named on stderr.
 */

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include "over_workers.h"
#include "quorra.h"

/* Microseconds. What a C host measures its own time to first page with — the viewer has no clock
 * of its own (rule 3), so every number below is the caller's.
 *
 * `timespec_get` rather than `clock_gettime`, which is POSIX and needs a feature macro under
 * `-std=c11`: this file is meant to compile as plain C11 anywhere, which is part of what it is
 * demonstrating. */
static double now_us(void)
{
    struct timespec at;
    if (timespec_get(&at, TIME_UTC) != TIME_UTC) {
        return 0.0;
    }
    return (double)at.tv_sec * 1e6 + (double)at.tv_nsec / 1e3;
}

/* Every call goes through this, so that no status is ever dropped: a C caller cannot see a
 * `Result`, and a program that ignored one would be exactly the silence this project forbids. */
static int check(const char *what, int32_t status)
{
    if (status != QUORRA_OK) {
        fprintf(stderr, "%s: %s (%d)\n", what, quorra_status_message(status), status);
        return 0;
    }
    return 1;
}

/* Reads a whole file. Returns NULL and says why on failure. */
static uint8_t *read_file(const char *path, size_t *len)
{
    FILE *file = fopen(path, "rb");
    if (file == NULL) {
        fprintf(stderr, "cannot open %s\n", path);
        return NULL;
    }
    if (fseek(file, 0, SEEK_END) != 0) {
        fclose(file);
        return NULL;
    }
    long size = ftell(file);
    if (size < 0) {
        fclose(file);
        return NULL;
    }
    rewind(file);
    uint8_t *bytes = malloc((size_t)size);
    if (bytes == NULL) {
        fclose(file);
        return NULL;
    }
    if (fread(bytes, 1, (size_t)size, file) != (size_t)size) {
        free(bytes);
        fclose(file);
        return NULL;
    }
    fclose(file);
    *len = (size_t)size;
    return bytes;
}

/* Prints every event, and returns the index of the first NeedsRender, or SIZE_MAX. */
static size_t say_and_find_render(quorra_events *events, const char *when)
{
    size_t found = (size_t)-1;
    size_t count = quorra_events_len(events);
    printf("%s: %zu event(s)\n", when, count);
    for (size_t index = 0; index < count; ++index) {
        uint32_t kind = 0;
        if (!check("quorra_events_kind", quorra_events_kind(events, index, &kind))) {
            return (size_t)-1;
        }
        /* The two-call idiom: ask for the size, then for the sentence. This is what a caller does
         * with an event kind it has never heard of, and it is why nothing is dropped in silence. */
        size_t needed = 0;
        (void)quorra_events_describe(events, index, NULL, 0, &needed);
        char *said = malloc(needed);
        if (said == NULL) {
            return (size_t)-1;
        }
        if (!check("quorra_events_describe", quorra_events_describe(events, index, said, needed, &needed))) {
            free(said);
            return (size_t)-1;
        }
        /* A kind above QUORRA_EVENT_KIND_COUNT is one this program was compiled before. It still
         * says what it is, which is the whole of what the design owes a caller here. */
        if (kind >= QUORRA_EVENT_KIND_COUNT) {
            printf("  [%zu] kind %u, which this program predates: %s\n", index, kind, said);
        } else {
            printf("  [%zu] %s: %s\n", index, quorra_event_kind_name(kind), said);
        }
        free(said);
        if (kind == QUORRA_EVENT_NEEDS_RENDER && found == (size_t)-1) {
            found = index;
        }
    }
    return found;
}

/* Draws whatever the batch asked for and hands the pixels back. Returns 1 on success. */
static int draw_what_was_asked(quorra_viewer *viewer, quorra_events *events, size_t at)
{
    quorra_render_request *request = NULL;
    if (!check("quorra_event_render_request", quorra_event_render_request(events, at, &request))) {
        return 0;
    }
    size_t page = 0;
    uint32_t width = 0;
    uint32_t height = 0;
    if (!check("quorra_render_request_page", quorra_render_request_page(request, &page, &width, &height))) {
        quorra_render_request_free(request);
        return 0;
    }
    printf("  rasterising page %zu at %ux%u\n", page + 1, width, height);

    quorra_raster *raster = NULL;
    int32_t drawn = quorra_render_request_rasterise(request, &raster);
    if (drawn != QUORRA_OK) {
        /* The refusal path, and it is a real path rather than a comment: the request goes back
         * saying why, so the viewer knows the page was not drawn instead of assuming it was. */
        quorra_events *told = NULL;
        (void)quorra_render_ready_failed(viewer, request, quorra_status_message(drawn), &told);
        quorra_events_free(told);
        fprintf(stderr, "quorra_render_request_rasterise: %s\n", quorra_status_message(drawn));
        return 0;
    }

    quorra_events *after = NULL;
    if (!check("quorra_render_ready_raster",
               quorra_render_ready_raster(viewer, request, raster, &after))) {
        return 0;
    }
    quorra_events_free(after);
    return 1;
}

/* §8.11.4.3's layers and §7.11.4's files, printed. Both are the same handle. */
static void say_panel(const char *what, quorra_panel *panel)
{
    size_t rows = quorra_panel_len(panel);
    printf("%s: %zu row(s)\n", what, rows);
    for (size_t row = 0; row < rows && row < 4; ++row) {
        size_t needed = 0;
        (void)quorra_panel_text(panel, row, 0, NULL, 0, &needed);
        char *label = malloc(needed);
        if (label == NULL) {
            return;
        }
        (void)quorra_panel_text(panel, row, 0, label, needed, &needed);
        uint32_t kind = 0;
        uint32_t number = 0;
        uint16_t generation = 0;
        bool on = false;
        bool locked = false;
        uint32_t depth = 0;
        bool expanded = false;
        (void)quorra_panel_action(panel, row, &kind, &number, &generation, &on, &locked);
        (void)quorra_panel_depth(panel, row, &depth, &expanded);
        printf("  [%zu] depth %u, %s, object %u %u, on %d, locked %d: %s\n", row, depth,
               quorra_row_kind_name(kind), number, generation, on ? 1 : 0, locked ? 1 : 0, label);
        free(label);
    }
}


/*
 * THE OTHER HALF OF THE QUERIES (ADR 0576).
 *
 * These are the eleven of the boundary's questions ADR 0576 gave a symbol. Every one of them
 * is asked here, on whatever document the first argument names — most will answer QUORRA_NO_ANSWER,
 * which is not a failure: a document that states no collection has none, and a page with no /Thumb
 * is most pages of most documents. What is being demonstrated is that a C caller can ASK.
 *
 * Nothing here is fatal, deliberately: this function reports and returns, because the shape of
 * these calls is what is under test and the corpus decides what they answer.
 */
/* ISO 19005: the profiles the library ships, a conversion asked for under one of them, and its
 * report read back line by line (ADR 1954). The file itself is the caller's to write. */
static void convert_to_pdfa(quorra_viewer *viewer)
{
    size_t profiles = 0;
    char name[64];
    size_t needed = 0;
    if (quorra_archive_profiles(&profiles) != QUORRA_OK ||
        quorra_archive_profile(1, name, sizeof name, &needed) != QUORRA_OK) {
        printf("archive: no profile list\n");
        return;
    }
    char sentence[256];
    if (quorra_archive_profile_sentence(1, sentence, sizeof sentence, &needed) != QUORRA_OK) {
        printf("archive: no sentence for %s\n", name);
        return;
    }
    printf("archive: %zu profile(s), the second %s: %s\n", profiles, name, sentence);
    quorra_events *events = NULL;
    if (quorra_archive(viewer, "2b", name, &events) != QUORRA_OK) {
        printf("archive: refused\n");
        return;
    }
    size_t granted = 0;
    for (size_t index = 0; index < quorra_events_len(events); ++index) {
        uint32_t kind = 0;
        if (quorra_events_kind(events, index, &kind) == QUORRA_OK &&
            kind == QUORRA_EVENT_ARCHIVING) {
            ++granted;
        }
    }
    quorra_events_free(events);
    size_t written = 0;
    size_t lines = 0;
    char line[512];
    if (ANSWERED(viewer, quorra_archived(viewer, &written, &lines)) != QUORRA_OK || lines == 0 ||
        ANSWERED(viewer, quorra_archived_line(viewer, 0, line, sizeof line, &needed)) != QUORRA_OK) {
        printf("archive: %zu grant(s) and no report\n", granted);
        return;
    }
    printf("archive: %zu grant(s), %zu line(s), the first: %s\n", granted, lines, line);
    /* The file and the JSON report, which the worker hands back across the broker (ADR 4553). */
    size_t json = 0;
    int32_t json_status = ANSWERED(viewer, quorra_archived_json(viewer, NULL, 0, &json));
    printf("archive: %zu byte(s) written, JSON report %s\n", written,
           json_status == QUORRA_BUFFER_TOO_SMALL && json > 1 ? "present" : "absent");
}

static void exercise_the_other_half(quorra_viewer *viewer)
{
    convert_to_pdfa(viewer);

    /* Table 29's two display entries. A caller that could set the arrangement could not ask what
     * the catalogue opens in. */
    uint32_t mode = 0;
    uint32_t layout = 0;
    if (ANSWERED(viewer, quorra_opening(viewer, &mode, &layout)) == QUORRA_OK) {
        printf("§7.7.2: /PageMode %s, /PageLayout %u\n", quorra_page_mode_name(mode), layout);
    }

    /* §12.2's Table 147, key by key, including the ones the document leaves open. */
    size_t stated = 0;
    for (uint32_t key = 0; key < quorra_preference_key_count(); ++key) {
        int64_t value = 0;
        int32_t asked = ANSWERED(viewer, quorra_preference(viewer, key, &value));
        if (asked == QUORRA_OK) {
            ++stated;
            if (stated <= 3) {
                printf("  Table 147 /%s = %lld\n", quorra_preference_key_name(key),
                       (long long)value);
            }
        }
    }
    size_t ranges = 0;
    (void)ANSWERED(viewer, quorra_preference_ranges(viewer, &ranges));
    printf("§12.2: %zu of %u entries answered, /PrintPageRange has %zu sub-range(s)\n", stated,
           quorra_preference_key_count(), ranges);
    /* The one entry that is a list refuses the scalar accessor BY NAME rather than answering
     * something plausible, which is trap 5 in the small. */
    int64_t refused = 0;
    if (ANSWERED(viewer, quorra_preference(viewer, QUORRA_PREF_PRINT_PAGE_RANGE, &refused)) != QUORRA_WRONG_KIND) {
        printf("  (a list answered the scalar accessor, which it should not)\n");
    }

    /* §14.3.3 and §12.4.3, both as panels — the shape this ABI already had. */
    quorra_panel *panel = NULL;
    if (ANSWERED(viewer, quorra_properties_read(viewer, &panel)) == QUORRA_OK) {
        say_panel("§14.3.3 properties", panel);
        quorra_panel_free(panel);
    }
    if (ANSWERED(viewer, quorra_articles_read(viewer, &panel)) == QUORRA_OK) {
        say_panel("§12.4.3 articles", panel);
        quorra_panel_free(panel);
    }

    /* §12.4.2's label and §12.3.4's miniature, asked SEPARATELY for one page — which is the whole
     * of how this ABI keeps thumbnails off a launch path. */
    size_t needed = 0;
    int32_t labelled = ANSWERED(viewer, quorra_page_label(viewer, 0, NULL, 0, &needed));
    if (labelled == QUORRA_BUFFER_TOO_SMALL) {
        char *label = malloc(needed);
        if (label != NULL && ANSWERED(viewer, quorra_page_label(viewer, 0, label, needed, &needed)) == QUORRA_OK) {
            printf("§12.4.2: page one is called %s\n", label);
        }
        free(label);
    } else {
        printf("§12.4.2: this document labels no page, so page one is page 1\n");
    }
    quorra_thumbnail *thumbnail = NULL;
    if (ANSWERED(viewer, quorra_thumbnail_read(viewer, 0, &thumbnail)) == QUORRA_OK) {
        uint32_t width = 0;
        uint32_t height = 0;
        uint32_t format = 0;
        size_t bytes = 0;
        uint32_t permitted = 0;
        if (quorra_thumbnail_info(thumbnail, &width, &height, &format, &bytes, &permitted)
            == QUORRA_OK) {
            uint8_t *samples = malloc(bytes);
            size_t written = 0;
            if (samples != NULL
                && quorra_thumbnail_copy(thumbnail, samples, bytes, &written) == QUORRA_OK) {
                printf("§12.3.4: page one's /Thumb is %ux%u, %zu byte(s) copied, flags %u\n",
                       width, height, written, permitted);
            }
            free(samples);
        }
        quorra_thumbnail_free(thumbnail);
    } else {
        printf("§12.3.4: page one states no /Thumb, which is most pages of most documents\n");
    }

    /* §9.10.2's counts, per page on the screen. Not reports — the clause says outright that
     * "there is no way to determine what the character code represents". */
    size_t readback = COUNTED(viewer, quorra_readback_pages(viewer));
    printf("§9.10.2: %zu page(s) answer\n", readback);
    for (size_t entry = 0; entry < readback && entry < 2; ++entry) {
        size_t page = 0;
        (void)ANSWERED(viewer, quorra_readback_page(viewer, entry, &page));
        printf("  page %zu:", page);
        for (uint32_t which = 0; which < quorra_shortfall_kind_count(); ++which) {
            size_t count = 0;
            if (ANSWERED(viewer, quorra_readback_count(viewer, entry, which, &count)) == QUORRA_OK && count > 0) {
                printf(" %s=%zu", quorra_shortfall_kind_name(which), count);
            }
        }
        printf("\n");
    }

    /* Every occurrence of a term on the page in front of the reader — the half a caller running
     * Annex O's document-wide search did not have. */
    quorra_matches *matches = NULL;
    if (ANSWERED(viewer, quorra_find_matches(viewer, "the", &matches)) == QUORRA_OK) {
        size_t found = quorra_matches_len(matches);
        size_t shapes = 0;
        for (size_t index = 0; index < found; ++index) {
            quorra_quads *quads = NULL;
            if (quorra_matches_quads(matches, index, &quads) == QUORRA_OK) {
                shapes += quorra_quads_len(quads);
                quorra_quads_free(quads);
            }
        }
        printf("find on this page: %zu occurrence(s) of \"the\" in %zu shape(s)\n", found, shapes);
        quorra_matches_free(matches);
    }

    /* §12.5.6.14's popup windows, which no host but the tier-2 one could draw before. */
    quorra_popups *popups = NULL;
    if (ANSWERED(viewer, quorra_popups_read(viewer, &popups)) == QUORRA_OK) {
        size_t windows = quorra_popups_len(popups);
        printf("§12.5.6.14: %zu open popup window(s)\n", windows);
        for (size_t index = 0; index < windows && index < 2; ++index) {
            uint32_t number = 0;
            uint16_t generation = 0;
            bool has_parent = false;
            uint32_t parent_number = 0;
            uint16_t parent_generation = 0;
            float quad[8] = {0};
            (void)quorra_popup_object(popups, index, &number, &generation, &has_parent,
                                    &parent_number, &parent_generation);
            (void)quorra_popup_quad(popups, index, quad);
            size_t said = 0;
            (void)quorra_popup_text(popups, index, QUORRA_NOTE_CONTENTS, NULL, 0, &said);
            printf("  [%zu] object %u %u, parent %d (%u), at %.1f,%.1f, %zu byte(s) of text\n",
                   index, number, generation, has_parent ? 1 : 0, parent_number, (double)quad[0],
                   (double)quad[1], said);
        }
        quorra_popups_free(popups);
    }

    /* §14.7's structure, one tree per page the arrangement is showing. */
    quorra_structure *structure = NULL;
    if (ANSWERED(viewer, quorra_structure_read(viewer, &structure)) == QUORRA_OK) {
        size_t pages = quorra_structure_pages(structure);
        printf("§14.7: %zu page(s) of structure\n", pages);
        for (size_t entry = 0; entry < pages && entry < 2; ++entry) {
            size_t page = 0;
            size_t nodes = 0;
            (void)quorra_structure_page(structure, entry, &page, &nodes);
            size_t unreached = 0;
            (void)quorra_structure_unreached(structure, entry, &unreached);
            printf("  %zu annotation(s) no element of page %zu names\n", unreached, page);
            printf("  page %zu: %zu node(s)", page, nodes);
            if (nodes > 0) {
                size_t parent = 0;
                bool has_parent = false;
                bool substituted = false;
                uint32_t scope = 0;
                bool has_scope = false;
                (void)quorra_structure_node(structure, entry, 0, &parent, &has_parent, &substituted,
                                          &scope, &has_scope);
                size_t said = 0;
                int32_t asked =
                    quorra_structure_text(structure, entry, 0, QUORRA_ELEMENT_ROLE, NULL, 0, &said);
                char *role = NULL;
                if (asked == QUORRA_BUFFER_TOO_SMALL) {
                    role = malloc(said);
                    if (role != NULL) {
                        (void)quorra_structure_text(structure, entry, 0, QUORRA_ELEMENT_ROLE, role,
                                                  said, &said);
                    }
                }
                float box[4] = {0};
                int32_t bounded =
                    quorra_structure_box(structure, entry, 0, QUORRA_BOX_STATED, box);
                size_t headers = 0;
                (void)quorra_structure_headers(structure, entry, 0, &headers);
                printf(", root is %s, root has a parent %d, /BBox %s, %zu header(s)",
                       role == NULL ? "(unnamed)" : role, has_parent ? 1 : 0,
                       bounded == QUORRA_OK ? "yes" : "no", headers);
                free(role);
            }
            /* Table 380's decoration and position, which a text interface sets on each node's own
             * lines; here only counted. */
            size_t decorated = 0;
            size_t shifted = 0;
            for (size_t node = 0; node < nodes; ++node) {
                uint32_t decoration = QUORRA_DECORATION_NONE;
                uint32_t position = QUORRA_POSITION_NORMAL;
                if (quorra_structure_style(structure, entry, node, &decoration, &position, NULL,
                                           NULL) == QUORRA_OK) {
                    decorated += decoration != QUORRA_DECORATION_NONE;
                    shifted += position != QUORRA_POSITION_NORMAL;
                }
            }
            printf(", %zu decorated, %zu raised or lowered", decorated, shifted);
            /* Table 379's alignment and Table 378's background, which a text interface sets on
             * the same lines; here counted, and a node past the last refused by name. */
            size_t laid_out = 0;
            size_t aligned = 0;
            size_t filled = 0;
            for (size_t node = 0; node < nodes; ++node) {
                uint32_t alignment = QUORRA_ALIGNMENT_NONE;
                float background[3] = {0};
                bool has_background = false;
                if (quorra_structure_layout(structure, entry, node, &alignment, background,
                                            &has_background) == QUORRA_OK) {
                    ++laid_out;
                    aligned += alignment != QUORRA_ALIGNMENT_NONE;
                    filled += has_background;
                }
            }
            printf(", %zu laid out, %zu aligned, %zu on a stated background, layout past the last "
                   "node %s",
                   laid_out, aligned, filled,
                   quorra_structure_layout(structure, entry, nodes, NULL, NULL, NULL) ==
                           QUORRA_OUT_OF_RANGE
                       ? "refused"
                       : "ANSWERED");
            /* §14.9.2.3's changes of language inside each name, which a speech synthesiser is
             * told run by run; here counted, and a node past the last refused by name. */
            size_t multilingual = 0;
            for (size_t node = 0; node < nodes; ++node) {
                size_t start = 0;
                size_t said = 0;
                int32_t first =
                    quorra_structure_language_run(structure, entry, node, 0, &start, NULL, 0, &said);
                multilingual += first == QUORRA_BUFFER_TOO_SMALL || first == QUORRA_OK;
            }
            printf(", %zu name(s) in more than one language, language run past the last node %s",
                   multilingual,
                   quorra_structure_language_run(structure, entry, nodes, 0, NULL, NULL, 0, NULL) ==
                           QUORRA_OUT_OF_RANGE
                       ? "refused"
                       : "ANSWERED");
            /* Which bounds cut this page's tree, which a client tells the person (ADR 8974); an
             * entry past the last is refused. */
            uint32_t cut = 0;
            int32_t asked = quorra_structure_cut(structure, entry, &cut);
            printf(", cut %s (0x%x), cut past the last entry %s",
                   asked == QUORRA_OK ? "answered" : "REFUSED", (unsigned) cut,
                   quorra_structure_cut(structure, pages, NULL) == QUORRA_OUT_OF_RANGE
                       ? "refused"
                       : "ANSWERED");
            printf("\n");
        }
        quorra_structure_free(structure);
    } else {
        printf("§14.7: this document states no structure, which §14.7 leaves it free to do\n");
    }

    /* §12.3.5's collection. Almost no document has one, so what is exercised on most files is the
     * refusal — and the key grammar below, which takes no viewer at all. */
    quorra_collection *collection = NULL;
    if (ANSWERED(viewer, quorra_collection_read(viewer, &collection)) == QUORRA_OK) {
        uint32_t view = 0;
        uint32_t initial = 0;
        size_t columns = 0;
        size_t folders = 0;
        (void)quorra_collection_view(collection, &view);
        size_t said = 0;
        (void)quorra_collection_initial(collection, &initial, NULL, 0, &said);
        (void)quorra_collection_columns(collection, &columns);
        (void)quorra_collection_folders(collection, &folders);
        printf("§12.3.5: view %u, initial %u, %zu column(s), %zu folder(s)\n", view, initial,
               columns, folders);
        quorra_collection_free(collection);
    } else {
        printf("§12.3.5: this document states no collection\n");
    }
    /* §12.3.5.2's own grammar for an /EmbeddedFiles key, which is the one piece of that clause a
     * caller could not work out for itself: a folder number in angle brackets, then the name. */
    uint32_t folder = 0;
    size_t said = 0;
    char inside[64];
    if (quorra_collection_folder_of("<7>report.pdf", &folder, inside, sizeof inside, &said)
        == QUORRA_OK) {
        printf("§12.3.5.2: <7>report.pdf is %s in folder %u\n", inside, folder);
    }
    if (quorra_collection_folder_of("loose.pdf", &folder, inside, sizeof inside, &said)
        != QUORRA_NO_ANSWER) {
        printf("  (a key naming no folder should say so)\n");
    }
}

/* One of a field's strings, printed inline. Returns 1 when there was one. */
static int say_field_string(const quorra_fields *fields, size_t field, uint32_t which,
                            const char *label)
{
    size_t needed = 0;
    int32_t asked = quorra_field_name(fields, field, which, NULL, 0, &needed);
    if (asked != QUORRA_BUFFER_TOO_SMALL && asked != QUORRA_OK) {
        return 0;
    }
    char *text = malloc(needed);
    if (text == NULL) {
        return 0;
    }
    if (quorra_field_name(fields, field, which, text, needed, &needed) == QUORRA_OK) {
        printf(" %s=%s", label, text);
    }
    free(text);
    return 1;
}

/*
 * A field's name rebuilt from its links, as a caller naming every field of a deep form would
 * (ADR 4741): climb from the field's link to the top, then write each partial name down with a
 * PERIOD between, as §12.7.4.2 joins them. Held to the qualified name the library spells, and
 * printed inline. Returns 1 when the two agree; this fixture's names are short and shallow.
 */
static int say_rebuilt_name(const quorra_fields *fields, size_t field)
{
    size_t link = 0;
    if (quorra_field_name_link(fields, field, &link) != QUORRA_OK
        || link >= quorra_field_links_len(fields)) {
        return 0;
    }
    size_t partials[16];
    size_t depth = 0;
    for (;;) {
        bool has_parent = false;
        size_t parent = 0;
        size_t partial = 0;
        if (depth == sizeof partials / sizeof partials[0]
            || quorra_field_link(fields, link, &has_parent, &parent, &partial) != QUORRA_OK) {
            return 0;
        }
        partials[depth++] = partial;
        if (!has_parent) {
            break;
        }
        if (parent >= link) {
            return 0;
        }
        link = parent;
    }
    char rebuilt[512];
    size_t at = 0;
    while (depth > 0) {
        size_t needed = 0;
        if (quorra_field_partial(fields, partials[--depth], rebuilt + at, sizeof rebuilt - at,
                                 &needed) != QUORRA_OK) {
            return 0;
        }
        at += needed - 1;
        if (depth > 0) {
            if (at + 1 >= sizeof rebuilt) {
                return 0;
            }
            rebuilt[at++] = '.';
        }
    }
    rebuilt[at] = '\0';
    char qualified[512];
    size_t needed = 0;
    if (quorra_field_name(fields, field, QUORRA_TEXT_QUALIFIED, qualified, sizeof qualified,
                          &needed) != QUORRA_OK
        || strcmp(rebuilt, qualified) != 0) {
        fprintf(stderr, "field %zu: rebuilt from its links as \"%s\"\n", field, rebuilt);
        return 0;
    }
    printf(" linked=%s", rebuilt);
    return 1;
}

/*
 * Table 172's /RC on the form's page, read as runs (ADR 1655): the paragraph's shape, then each
 * piece's struct, its characters and its first family. Returns 1 on success.
 */
static int read_the_rich_note(quorra_viewer *viewer)
{
    quorra_popups *popups = NULL;
    if (!check("quorra_popups_read (rich)", ANSWERED(viewer, quorra_popups_read(viewer, &popups)))) {
        return 0;
    }
    int ok = 0;
    size_t paragraphs = 0;
    size_t unapplied = 0;
    quorra_rich_paragraph paragraph;
    if (quorra_popups_len(popups) == 1
        && check("quorra_popup_rich", quorra_popup_rich(popups, 0, 0, &paragraphs, &unapplied))
        && check("quorra_popup_rich_paragraph",
                 quorra_popup_rich_paragraph(popups, 0, 0, 0, &paragraph))) {
        printf("rich: %zu paragraph(s), %zu unapplied; paragraph 0 align %u, %zu piece(s)\n",
               paragraphs, unapplied, paragraph.align, paragraph.pieces);
        ok = 1;
        for (size_t piece = 0; piece < paragraph.pieces; ++piece) {
            quorra_rich_run run;
            char text[64] = {0};
            char family[64] = {0};
            size_t needed = 0;
            if (!check("quorra_popup_rich_run", quorra_popup_rich_run(popups, 0, 0, 0, piece, &run))
                || !check("quorra_popup_rich_text",
                          quorra_popup_rich_text(popups, 0, 0, 0, piece, text, sizeof text,
                                                 &needed))) {
                ok = 0;
                break;
            }
            if (run.families > 0
                && !check("quorra_popup_rich_family",
                          quorra_popup_rich_family(popups, 0, 0, 0, piece, 0, family,
                                                   sizeof family, &needed))) {
                ok = 0;
                break;
            }
            printf("rich piece %zu: \"%s\" bold %d colour %.2f,%.2f,%.2f family %s spacing %.1fpt\n",
                   piece, text, run.bold ? 1 : 0, run.colour[0], run.colour[1], run.colour[2],
                   run.families > 0 ? family : "(the window's)", run.spacing_points);
        }
        /* The paragraph's tab stops, which a '\t' in its characters advances to (ADR 1667). */
        quorra_rich_tabs tabs;
        quorra_rich_tab tab;
        if (ok && check("quorra_popup_rich_tabs", quorra_popup_rich_tabs(popups, 0, 0, 0, &tabs))) {
            printf("rich tabs: %zu stated, interval %d at %.1fpt\n", tabs.stops,
                   tabs.has_interval ? 1 : 0, tabs.interval_points);
            if (tabs.stops > 0
                && check("quorra_popup_rich_tab", quorra_popup_rich_tab(popups, 0, 0, 0, 0, &tab))) {
                printf("rich tab 0: align %u at %.1fpt\n", tab.align, tab.at_points);
                /* The stop's leader, broken as the toolkit windows break it (ADR 1726). */
                quorra_rich_leader leader;
                float pieces[64];
                size_t floats = 0;
                if (check("quorra_popup_rich_leader",
                          quorra_popup_rich_leader(popups, 0, 0, 0, 0, &leader))
                    && check("quorra_rule_pieces",
                             quorra_rule_pieces(leader.rule_style, leader.thickness_points, 0.0f,
                                                tab.at_points, 0.0f, pieces,
                                                sizeof pieces / sizeof pieces[0], &floats))) {
                    printf("rich leader 0: pattern %u style %u thickness %d at %.1fpt; %zu float(s) "
                           "across %.0fpt\n",
                           leader.pattern, leader.rule_style, leader.has_thickness ? 1 : 0,
                           leader.thickness_points, floats, tab.at_points);
                } else {
                    ok = 0;
                }
            } else if (tabs.stops > 0) {
                ok = 0;
            }
        } else {
            ok = 0;
        }
    }
    quorra_popups_free(popups);
    return ok;
}

/*
 * §12.5.6.4's note retyped through its window (ADR 1726): the window names the note, the edit names
 * it back, and the window's text is read again rather than assumed. Returns 1 on success.
 */
static int retype_the_note(quorra_viewer *viewer)
{
    quorra_popups *popups = NULL;
    uint32_t number = 0;
    uint16_t generation = 0;
    if (!check("quorra_popups_read (note)", ANSWERED(viewer, quorra_popups_read(viewer, &popups)))) {
        return 0;
    }
    int named = quorra_popups_len(popups) == 1
                && check("quorra_popup_note", quorra_popup_note(popups, 0, &number, &generation));
    quorra_popups_free(popups);
    if (!named) {
        return 0;
    }
    quorra_events *events = NULL;
    if (!check("quorra_set_note_text",
               quorra_set_note_text(viewer, number, generation, "retyped", &events))) {
        return 0;
    }
    quorra_events_free(events);
    char text[64] = {0};
    size_t needed = 0;
    int ok = check("quorra_popups_read (retyped)", ANSWERED(viewer, quorra_popups_read(viewer, &popups)))
             && check("quorra_popup_text", quorra_popup_text(popups, 0, QUORRA_NOTE_CONTENTS, text,
                                                             sizeof text, &needed));
    if (ok) {
        printf("note %u %u retyped: \"%s\"\n", number, generation, text);
    }
    quorra_popups_free(popups);
    return ok;
}

/*
 * §12.7's form, walked and then *changed*, which a C caller does through the vocabulary ADR 0346
 * gave the boundary. Returns 1 on success.
 *
 * The interesting step is the last: a check box's value is the name Table 170's appearance
 * dictionary is keyed by, and those names are the file's own invention — so a caller has to be told
 * one, which is what `quorra_field_widget_text(QUORRA_TEXT_LABEL)` is for. Sending a guess would tick
 * nothing.
 */
/* Whether `needle` occurs in the `len` bytes at `bytes`: a saved file is not a string. */
static int contains(const uint8_t *bytes, size_t len, const char *needle)
{
    size_t want = strlen(needle);
    for (size_t at = 0; want <= len && at <= len - want; ++at) {
        if (memcmp(bytes + at, needle, want) == 0) {
            return 1;
        }
    }
    return 0;
}

/*
 * The eight commands a toolkit's own controls, its clock, its network and its scripts need (ADRs
 * 2060, 2061), on the form: each said once with its status checked, and the two whose effect is in
 * the document read back — the clock as Table 166's /M in a save, a server's answer as the field's
 * value.
 */
static int exercise_the_eight_commands(quorra_viewer *viewer)
{
    quorra_events *said = NULL;
    if (quorra_clock(viewer, true, 2026, 13, 1, 0, 0, 0, false, 0, &said)
        != QUORRA_NUMBER_OUT_OF_RANGE) {
        fprintf(stderr, "a thirteenth month was taken as a clock\n");
        return 0;
    }
    if (!check("quorra_clock",
               quorra_clock(viewer, true, 2026, 10, 20, 9, 30, 0, true, 120, &said))) {
        return 0;
    }
    quorra_events_free(said);
    if (!check("quorra_keys", quorra_keys(viewer, true, false, false, &said))) {
        return 0;
    }
    quorra_events_free(said);
    if (!check("quorra_set_field_text",
               quorra_set_field_text(viewer, "typed", "committed", &said))) {
        return 0;
    }
    quorra_events_free(said);
    if (!check("quorra_commit_field", quorra_commit_field(viewer, "typed", &said))) {
        return 0;
    }
    quorra_events_free(said);

    quorra_events *saved = NULL;
    if (!check("quorra_save", quorra_save(viewer, &saved))) {
        return 0;
    }
    int dated = 0;
    for (size_t index = 0; index < quorra_events_len(saved); ++index) {
        size_t needed = 0;
        if (quorra_event_bytes(saved, index, NULL, 0, &needed) != QUORRA_BUFFER_TOO_SMALL) {
            continue;
        }
        uint8_t *file = malloc(needed);
        if (file != NULL && quorra_event_bytes(saved, index, file, needed, &needed) == QUORRA_OK) {
            /* The writer spells strings in hexadecimal: D:20261020093000+02'00. */
            dated = contains(file, needed, "/M <443A32303236313032303039333030302B3032273030>");
        }
        free(file);
    }
    quorra_events_free(saved);
    printf("clock: the save writes /M as the caller's clock said: %d\n", dated);
    if (!dated) {
        return 0;
    }

    /* A server's FDF answer, in the format its media type names, into the document that sent. */
    uint32_t format = 99u;
    if (!check("quorra_data_format_of_media_type",
               quorra_data_format_of_media_type("application/vnd.fdf; charset=x", &format))
        || format != QUORRA_DATA_FDF) {
        return 0;
    }
    uint32_t named = 99u;
    if (!check("quorra_data_format_of_name",
               quorra_data_format_of_name("https://example.org/answer.xfdf", &named))
        || named != QUORRA_DATA_XFDF) {
        return 0;
    }
    static const char fdf[] = "%FDF-1.2\n1 0 obj\n<< /FDF << /Fields [<< /T (typed) /V (answered) "
                              ">>] >> >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n";
    if (!check("quorra_respond",
               quorra_respond(viewer, 2, QUORRA_ANSWERED_SUBMISSION, "https://example.org/form",
                              format, (const uint8_t *)fdf, sizeof fdf - 1, &said))) {
        return 0;
    }
    printf("respond: %zu event(s)\n", quorra_events_len(said));
    quorra_events_free(said);
    /* A submission that ended with no form data: the form's postSubmit events, of which this
     * document has none (ADR 2764). */
    if (!check("quorra_unanswered", quorra_unanswered(viewer, 2, &said))) {
        return 0;
    }
    printf("unanswered: %zu event(s)\n", quorra_events_len(said));
    quorra_events_free(said);
    quorra_fields *fields = NULL;
    int answered = 0;
    if (check("quorra_fields_read", ANSWERED(viewer, quorra_fields_read(viewer, &fields)))) {
        for (size_t field = 0; field < quorra_fields_len(fields); ++field) {
            char value[32] = {0};
            size_t needed = 0;
            if (quorra_field_value(fields, field, value, sizeof value, &needed) == QUORRA_OK
                && strcmp(value, "answered") == 0) {
                answered = 1;
            }
        }
        quorra_fields_free(fields);
    }
    printf("respond: the field holds the server's value: %d\n", answered);
    if (!answered) {
        return 0;
    }

    /* The scripts' level and its two answers. Nothing on this form asks, so both answers reach
     * nothing; a level this build does not define is refused by name. */
    if (!check("quorra_scripts", quorra_scripts(viewer, QUORRA_SCRIPTS_ASK, &said))) {
        return 0;
    }
    quorra_events_free(said);
    if (!check("quorra_answer_scripts", quorra_answer_scripts(viewer, 2, false, &said))) {
        return 0;
    }
    quorra_events_free(said);
    if (!check("quorra_answer_script",
               quorra_answer_script(viewer, 2, QUORRA_SCRIPT_ANSWER_PRESSED,
                                    QUORRA_ALERT_BUTTON_OK, NULL, &said))) {
        return 0;
    }
    printf("an answer to a script that is not waiting: %zu event(s)\n", quorra_events_len(said));
    quorra_events_free(said);
    if (quorra_answer_script(viewer, 2, QUORRA_SCRIPT_ANSWER_PRESSED, 9u, NULL, &said)
            != QUORRA_WRONG_KIND
        || quorra_scripts(viewer, 9u, &said) != QUORRA_WRONG_KIND) {
        fprintf(stderr, "a button or a level this build does not define was accepted\n");
        return 0;
    }
    if (!check("quorra_scripts", quorra_scripts(viewer, QUORRA_SCRIPTS_OFF, &said))) {
        return 0;
    }
    quorra_events_free(said);

    /* The document memo's budget: none, then back to the 64 MiB a host that never sends it keeps.
     * What a page draws is the same under either (ADR 4171). */
    if (!check("quorra_document_memo", quorra_document_memo(viewer, 0, &said))) {
        return 0;
    }
    quorra_events_free(said);
    if (!check("quorra_document_memo",
               quorra_document_memo(viewer, (size_t)64 << 20, &said))) {
        return 0;
    }
    quorra_events_free(said);
    return 1;
}

/* One press with nothing held, as the window stands: reading, no draw warned about. */
static int press(quorra_viewer *viewer, uint32_t key, bool command, uint32_t present, bool warned,
                 uint32_t *act, float *by, quorra_events **events)
{
    return check("quorra_key_press",
                 quorra_key_press(viewer, key, false, command, present, warned, act, by, events));
}

/*
 * viewer_host::keys' table through quorra_key_press (RFC 0010 step N1, ADR 2072): the counts, the
 * acts five of the windows' keys come to, the sentence a markup key owes with nothing selected,
 * and Space on the push-button the Tab key reached, whose submission carries its owed sentence.
 */
static int exercise_the_keyboard(quorra_viewer *viewer)
{
    printf("keys %u (header %u), acts %u (header %u), unknown is %s\n", quorra_key_count(),
           QUORRA_KEY_COUNT, quorra_act_count(), QUORRA_ACT_COUNT, quorra_act_name(999u));
    if (quorra_key_count() != QUORRA_KEY_COUNT || quorra_act_count() != QUORRA_ACT_COUNT) {
        return 0;
    }
    quorra_events *said = NULL;
    uint32_t act = 99u;
    float by = 0.0f;
    if (quorra_key_press(viewer, 99u, false, false, QUORRA_PRESENT_OFF, false, &act, &by, &said)
            != QUORRA_WRONG_KIND
        || quorra_key_press(viewer, QUORRA_KEY_F, false, false, 7u, false, &act, &by, &said)
               != QUORRA_WRONG_KIND) {
        fprintf(stderr, "a key or a presentation state this build does not define was accepted\n");
        return 0;
    }

    uint32_t acts[5] = {0};
    float scrolled = 0.0f;
    const struct {
        uint32_t key;
        bool command;
        uint32_t present;
        bool warned;
    } asked[5] = {
        {QUORRA_KEY_DOWN, false, QUORRA_PRESENT_OFF, false},
        {QUORRA_KEY_F, true, QUORRA_PRESENT_OFF, false},
        {QUORRA_KEY_F, false, QUORRA_PRESENT_ON, false},
        {QUORRA_KEY_T, true, QUORRA_PRESENT_OFF, false},
        {QUORRA_KEY_ESCAPE, false, QUORRA_PRESENT_OFF, true},
    };
    for (size_t at = 0; at < 5; ++at) {
        if (!press(viewer, asked[at].key, asked[at].command, asked[at].present, asked[at].warned,
                   &acts[at], at == 0 ? &scrolled : NULL, &said)) {
            return 0;
        }
        quorra_events_free(said);
    }
    printf("keyboard: Down scrolls %.1f, Control + F is %s, F presenting is %s, Control + T is %s, "
           "Escape warned is %s\n",
           (double)scrolled, quorra_act_name(acts[1]), quorra_act_name(acts[2]),
           quorra_act_name(acts[3]), quorra_act_name(acts[4]));
    if (acts[0] != QUORRA_ACT_SCROLL_BY || acts[1] != QUORRA_ACT_FIND
        || acts[2] != QUORRA_ACT_NOTHING || acts[3] != QUORRA_ACT_NOTHING
        || acts[4] != QUORRA_ACT_ABORT_DRAWING) {
        return 0;
    }

    /* §12.5.6.10's highlight over nothing: the windows' sentence, kept until the next press. */
    if (!press(viewer, QUORRA_KEY_H, false, QUORRA_PRESENT_OFF, false, &act, &by, &said)) {
        return 0;
    }
    quorra_events_free(said);
    char sentence[160] = {0};
    size_t needed = 0;
    if (act != QUORRA_ACT_SAY
        || !check("quorra_key_said", ANSWERED(viewer, quorra_key_said(viewer, sentence, sizeof sentence, &needed)))) {
        return 0;
    }
    printf("keyboard: H with nothing selected says \"%s\"\n", sentence);

    /* §12.5.1's tab key, until the focus is on the push-button, and Space presses it. */
    uint32_t number = 0;
    for (int tabs = 0; tabs < 8 && number != 11u; ++tabs) {
        if (!press(viewer, QUORRA_KEY_TAB, false, QUORRA_PRESENT_OFF, false, &act, &by, &said)) {
            return 0;
        }
        quorra_events_free(said);
        uint16_t generation = 0;
        float quad[8] = {0};
        (void)ANSWERED(viewer, quorra_focused_annotation(viewer, &number, &generation, quad));
    }
    if (ANSWERED(viewer, quorra_key_said(viewer, NULL, 0, &needed)) != QUORRA_NO_ANSWER) {
        fprintf(stderr, "a press that owed nothing left the last sentence standing\n");
        return 0;
    }
    if (number != 11u
        || !press(viewer, QUORRA_KEY_SPACE, false, QUORRA_PRESENT_OFF, false, &act, &by, &said)) {
        fprintf(stderr, "the Tab key did not reach the push-button: %u\n", number);
        return 0;
    }
    int submitted = 0;
    for (size_t index = 0; index < quorra_events_len(said); ++index) {
        size_t owed = 0;
        char url[64] = {0};
        char first[256] = {0};
        if (quorra_event_submit_owed_count(said, index, &owed) != QUORRA_OK
            || !check("quorra_event_submit_url",
                      quorra_event_submit_url(said, index, url, sizeof url, &needed))) {
            continue;
        }
        if (owed > 0
            && !check("quorra_event_submit_owed",
                      quorra_event_submit_owed(said, index, 0, first, sizeof first, &needed))) {
            continue;
        }
        if (quorra_event_submit_owed(said, index, owed, first, sizeof first, &needed)
            != QUORRA_OUT_OF_RANGE) {
            continue;
        }
        printf("keyboard: Space on the focused button %u submits to %s, owing %zu sentence(s): %s\n",
               number, url, owed, first);
        submitted = act == QUORRA_ACT_NOTHING && owed > 0;
    }
    quorra_events_free(said);
    return submitted;
}

/*
 * QUORRA_OVERSIZE_LISTED: a page zoomed past MAX_PIXELS is asked for whole rather than refused,
 * and this program draws the window of it the viewport shows — never the page (ADR 2060).
 */
static int draw_a_page_past_the_bound(quorra_viewer *viewer)
{
    quorra_viewing was;
    memset(&was, 0, sizeof was);
    if (!check("quorra_view", ANSWERED(viewer, quorra_view(viewer, &was)))) {
        return 0;
    }
    quorra_events *said = NULL;
    if (!check("quorra_oversize", quorra_oversize(viewer, QUORRA_OVERSIZE_LISTED, &said))) {
        return 0;
    }
    quorra_events_free(said);
    if (!check("quorra_zoom", quorra_zoom(viewer, QUORRA_ZOOM_SCALE, 40.0f, &said))) {
        return 0;
    }
    size_t at = say_and_find_render(said, "zoomed past the bound");
    quorra_render_request *request = NULL;
    if (at == (size_t)-1
        || !check("quorra_event_render_request", quorra_event_render_request(said, at, &request))) {
        quorra_events_free(said);
        return 0;
    }
    quorra_events_free(said);
    size_t page = 0;
    uint32_t width = 0;
    uint32_t height = 0;
    bool oversized = false;
    quorra_geometry geometry;
    memset(&geometry, 0, sizeof geometry);
    uint32_t x = 0, y = 0, w = 0, h = 0;
    quorra_raster *raster = NULL;
    int ok = check("quorra_render_request_page",
                   quorra_render_request_page(request, &page, &width, &height))
             && check("quorra_render_request_oversized",
                      quorra_render_request_oversized(request, 800, 1000, &oversized))
             && oversized
             && check("quorra_page_geometry", ANSWERED(viewer, quorra_page_geometry(viewer, page, &geometry)))
             && check("quorra_render_request_window",
                      quorra_render_request_window(request, geometry.origin_x, geometry.origin_y,
                                                   800, 1000, &x, &y, &w, &h))
             && check("quorra_render_request_rasterise_window",
                      quorra_render_request_rasterise_window(request, x, y, w, h, &raster));
    if (ok) {
        uint32_t rw = 0, rh = 0, format = 0;
        size_t bytes = 0;
        ok = check("quorra_raster_info", quorra_raster_info(raster, &rw, &rh, &format, &bytes))
             && rw == w && rh == h && format == QUORRA_FORMAT_RGBA8;
        uint8_t *pixels = ok ? malloc(bytes) : NULL;
        size_t written = 0;
        ok = ok && pixels != NULL
             && check("quorra_raster_copy", quorra_raster_copy(raster, pixels, bytes, &written))
             && written == bytes;
        free(pixels);
        printf("oversize: page %zu is %ux%u, a window %ux%u at %u,%u drawn of it\n", page + 1,
               width, height, w, h, x, y);
        /* What the window's draw declined goes back to the viewer, which keeps no window: a
         * missing raster is refused, and this page's window declines nothing (ADR 2316). */
        quorra_events *declined = NULL;
        ok = ok
             && quorra_raster_declined(viewer, request, NULL, &declined) == QUORRA_NULL_ARGUMENT
             && check("quorra_raster_declined",
                      quorra_raster_declined(viewer, request, raster, &declined));
        if (ok) {
            printf("oversize: what the window declined, told: %zu event(s)\n",
                   quorra_events_len(declined));
            quorra_events_free(declined);
        }
    }
    quorra_raster_free(raster);
    if (ok) {
        ok = check("quorra_render_ready_listed", quorra_render_ready_listed(viewer, request, &said));
        if (ok) {
            quorra_events_free(said);
        }
    }
    quorra_render_request_free(request);
    /* And back as it was: the page drawn whole again, under the default. */
    if (check("quorra_oversize", quorra_oversize(viewer, QUORRA_OVERSIZE_REFUSED, &said))) {
        quorra_events_free(said);
    }
    if (check("quorra_set_view", quorra_set_view(viewer, was, &said))) {
        size_t again = say_and_find_render(said, "back at the opening view");
        if (again != (size_t)-1 && !draw_what_was_asked(viewer, said, again)) {
            ok = 0;
        }
        quorra_events_free(said);
    }
    return ok;
}

static int exercise_the_form(quorra_viewer *viewer, const char *path)
{
    size_t len = 0;
    uint8_t *bytes = read_file(path, &len);
    if (bytes == NULL) {
        return 0;
    }
    quorra_events *events = NULL;
    if (!check("quorra_open (form)", quorra_open(viewer, 2, bytes, len, NULL, NULL, &events))) {
        free(bytes);
        return 0;
    }
    free(bytes);
    quorra_events_free(events);

    if (!read_the_rich_note(viewer) || !retype_the_note(viewer)) {
        return 0;
    }

    quorra_fields *fields = NULL;
    if (!check("quorra_fields_read", ANSWERED(viewer, quorra_fields_read(viewer, &fields)))) {
        return 0;
    }
    size_t count = quorra_fields_len(fields);
    printf("form: %zu field(s)\n", count);

    /* The check box to tick, and the name that ticks it, both learned from the library. */
    char *ticks = NULL;
    char *ticked_field = NULL;
    for (size_t field = 0; field < count; ++field) {
        uint32_t kind = 0;
        uint32_t flags = 0;
        (void)quorra_field_control(fields, field, &kind, &flags);
        printf("  [%zu] %s flags %u", field, quorra_control_kind_name(kind), flags);
        (void)say_field_string(fields, field, QUORRA_TEXT_QUALIFIED, "name");
        (void)say_field_string(fields, field, QUORRA_TEXT_SHOWN, "shown");
        if (!say_rebuilt_name(fields, field)) {
            fprintf(stderr, "field %zu's links do not rebuild its qualified name\n", field);
            free(ticks);
            free(ticked_field);
            quorra_fields_free(fields);
            return 0;
        }
        size_t widgets = 0;
        (void)quorra_field_widget_count(fields, field, &widgets);
        size_t options = 0;
        (void)quorra_field_option_count(fields, field, &options);
        printf(" widgets=%zu options=%zu", widgets, options);
        size_t needed = 0;
        int32_t has_value = quorra_field_value(fields, field, NULL, 0, &needed);
        if (has_value == QUORRA_NO_ANSWER) {
            printf(" value=<none>");
        } else {
            char *value = malloc(needed);
            if (value != NULL) {
                if (quorra_field_value(fields, field, value, needed, &needed) == QUORRA_OK) {
                    printf(" value=%s", value);
                }
                free(value);
            }
        }
        printf("\n");
        for (size_t widget = 0; widget < widgets; ++widget) {
            uint32_t number = 0;
            uint16_t generation = 0;
            float quad[8] = {0};
            bool on = false;
            (void)quorra_field_widget(fields, field, widget, &number, &generation, quad, &on);
            printf("    widget %u %u at %.1f,%.1f on=%d\n", number, generation, (double)quad[0],
                   (double)quad[1], on ? 1 : 0);
            if (kind != QUORRA_CONTROL_CHECK || ticks != NULL || on) {
                continue;
            }
            size_t state_needed = 0;
            (void)quorra_field_widget_text(fields, field, widget, QUORRA_TEXT_LABEL, NULL, 0,
                                         &state_needed);
            char *state = malloc(state_needed);
            size_t name_needed = 0;
            (void)quorra_field_name(fields, field, QUORRA_TEXT_QUALIFIED, NULL, 0, &name_needed);
            char *name = malloc(name_needed);
            if (state == NULL || name == NULL) {
                free(state);
                free(name);
                continue;
            }
            if (quorra_field_widget_text(fields, field, widget, QUORRA_TEXT_LABEL, state,
                                       state_needed, &state_needed) == QUORRA_OK
                && quorra_field_name(fields, field, QUORRA_TEXT_QUALIFIED, name, name_needed,
                                   &name_needed) == QUORRA_OK) {
                ticks = state;
                ticked_field = name;
            } else {
                free(state);
                free(name);
            }
        }
    }
    quorra_fields_free(fields);

    if (ticks == NULL) {
        fprintf(stderr, "the form fixture has no check box to tick\n");
        return 0;
    }
    printf("ticking %s with the state %s\n", ticked_field, ticks);
    quorra_events *edited = NULL;
    int32_t sent = quorra_set_field_text(viewer, ticked_field, ticks, &edited);
    free(ticks);
    free(ticked_field);
    if (!check("quorra_set_field_text", sent)) {
        return 0;
    }
    quorra_events_free(edited);

    /* And read it back, which is the rule a host follows after every edit: the field's own answer
     * is the truth, never the string that was sent. */
    if (!check("quorra_fields_read (again)", ANSWERED(viewer, quorra_fields_read(viewer, &fields)))) {
        return 0;
    }
    size_t on_now = 0;
    for (size_t field = 0; field < quorra_fields_len(fields); ++field) {
        size_t widgets = 0;
        (void)quorra_field_widget_count(fields, field, &widgets);
        for (size_t widget = 0; widget < widgets; ++widget) {
            bool on = false;
            (void)quorra_field_widget(fields, field, widget, NULL, NULL, NULL, &on);
            if (on) {
                ++on_now;
            }
        }
    }
    quorra_fields_free(fields);
    printf("after the edit: %zu widget(s) on\n", on_now);

    bool dirty = false;
    (void)ANSWERED(viewer, quorra_dirty(viewer, &dirty));
    printf("dirty after the edit: %d\n", dirty ? 1 : 0);

    /* §7.5.6's incremental update: the producer's bytes with the edit appended. */
    quorra_events *saved = NULL;
    if (!check("quorra_save", quorra_save(viewer, &saved))) {
        return 0;
    }
    size_t written = 0;
    for (size_t index = 0; index < quorra_events_len(saved); ++index) {
        size_t needed = 0;
        if (quorra_event_bytes(saved, index, NULL, 0, &needed) == QUORRA_BUFFER_TOO_SMALL) {
            written = needed;
        }
    }
    quorra_events_free(saved);
    printf("saved %s than the file it came from: %zu against %zu byte(s)\n",
           written > len ? "more" : "no more", written, len);

    /* And the undo comes *after* the save above, which is why this says 1 rather than 0: the
       edit is in a file now, so taking it back is itself something the file does not have. What
       is unsaved is the distance between the log's cursor and the last save, in either
       direction. */
    quorra_events *undone = NULL;
    (void)quorra_undo(viewer, &undone);
    quorra_events_free(undone);
    (void)ANSWERED(viewer, quorra_dirty(viewer, &dirty));
    printf("dirty after the undo: %d\n", dirty ? 1 : 0);

    if (!exercise_the_eight_commands(viewer) || !exercise_the_keyboard(viewer)) {
        return 0;
    }

    quorra_events *closed = NULL;
    (void)quorra_close(viewer, 2, &closed);
    quorra_events_free(closed);
    return written > len;
}

int main(int argc, char **argv)
{
    if (argc < 2 || argc > 3) {
        fprintf(stderr, "usage: open_a_page <file.pdf> [<form.pdf>]\n");
        return 1;
    }

    /* Step one, before anything else: does the library agree with this header? This is what
     * stands in for "a new message fails to compile in every consumer". */
    printf("abi %u (header %u), %u event kind(s) (header %u)\n", quorra_abi_version(),
           QUORRA_ABI_VERSION, quorra_event_kind_count(), QUORRA_EVENT_KIND_COUNT);
    if (!check("quorra_abi_check", quorra_abi_check(QUORRA_ABI_VERSION, QUORRA_EVENT_KIND_COUNT))) {
        return 1;
    }
    if (!say_where_the_workers_are()) {
        return 1;
    }

    size_t len = 0;
    uint8_t *bytes = read_file(argv[1], &len);
    if (bytes == NULL) {
        return 1;
    }
    printf("%s: %zu byte(s)\n", argv[1], len);

    quorra_viewer *viewer = a_viewer(800, 1000, 1.0f);
    if (viewer == NULL) {
        free(bytes);
        return 1;
    }

    double began = now_us();
    quorra_events *events = NULL;
    if (!check("quorra_open", quorra_open(viewer, 1, bytes, len, NULL, NULL, &events))) {
        free(bytes);
        quorra_viewer_free(viewer);
        return 1;
    }
    double opened_at = now_us();
    free(bytes); /* the library copied them */

    size_t asked = say_and_find_render(events, "open");
    /* An `Opened` event says how many pages there are, and so does `quorra_page_count`; the two must
     * agree, and this program checks rather than trusting one of them. */
    for (size_t index = 0; index < quorra_events_len(events); ++index) {
        uint64_t document = 0;
        size_t pages = 0;
        if (quorra_event_opened(events, index, &document, &pages) == QUORRA_OK) {
            printf("  Opened says document %llu has %zu page(s)\n",
                   (unsigned long long)document, pages);
        }
    }
    /* A page whose pixels are smaller than what draws it comes drawn from its worker. */
    bool drawn = the_workers() != NULL && quorra_frame_count(viewer) > 0;
    if (asked == (size_t)-1 && !drawn) {
        fprintf(stderr, "opening a document asks for its first page, and did not\n");
        quorra_events_free(events);
        quorra_viewer_free(viewer);
        return 1;
    }
    if (!drawn && !draw_what_was_asked(viewer, events, asked)) {
        quorra_events_free(events);
        quorra_viewer_free(viewer);
        return 1;
    }
    double drawn_at = now_us();
    quorra_events_free(events);
    printf("open %.0f us, first page drawn and handed back at %.0f us\n", opened_at - began,
           drawn_at - began);

    char line[1024];
    say_the_confinement(ANSWERED(viewer, quorra_viewer_confinement(viewer, line, sizeof line, NULL)),
                        line);

    size_t pages = 0;
    if (!check("quorra_page_count", ANSWERED(viewer, quorra_page_count(viewer, &pages)))) {
        quorra_viewer_free(viewer);
        return 1;
    }
    size_t page = 0;
    size_t of = 0;
    (void)ANSWERED(viewer, quorra_current_page(viewer, &page, &of));
    printf("page %zu of %zu (%zu page(s) in the document)\n", page + 1, of, pages);

    /* What page one did not need — the outline and the page tree — read the way a host reads it
     * beside page one, then handed back. This program runs it on its own thread for brevity; the
     * call may be made on any thread. The page is announced again with its section (ADR 1553). */
    quorra_preparation *preparation = NULL;
    if (check("quorra_preparation_take", ANSWERED(viewer, quorra_preparation_take(viewer, &preparation)))
        && preparation != NULL) {
        quorra_prepared *prepared = NULL;
        quorra_events *announced = NULL;
        if (check("quorra_preparation_run", quorra_preparation_run(preparation, &prepared))
            && check("quorra_prepared_hand_back",
                     quorra_prepared_hand_back(viewer, prepared, &announced))) {
            for (size_t at = 0; at < quorra_events_len(announced); ++at) {
                size_t needed = 0;
                if (quorra_event_page_section(announced, at, NULL, 0, &needed)
                        != QUORRA_BUFFER_TOO_SMALL) {
                    continue;
                }
                char *section = malloc(needed);
                if (section != NULL
                    && quorra_event_page_section(announced, at, section, needed, &needed)
                           == QUORRA_OK) {
                    printf("prepared: page 1 is in \"%s\"\n", section);
                }
                free(section);
            }
            quorra_events_free(announced);
        }
    }

    /* Where the page sits and how large it is drawn — the other query a host asks per frame. */
    quorra_geometry geometry;
    memset(&geometry, 0, sizeof geometry);
    if (check("quorra_page_geometry", ANSWERED(viewer, quorra_page_geometry(viewer, page, &geometry)))) {
        printf("geometry: %.1fx%.1f user units at %.3f, %ux%u px, origin %.1f,%.1f\n",
               (double)geometry.page_width, (double)geometry.page_height, (double)geometry.scale,
               geometry.width, geometry.height, (double)geometry.origin_x,
               (double)geometry.origin_y);
    }

    /* Where the reader is looking, taken away and put back. A C caller keeps one of these across
     * anything that loses the viewer — which is what the confined window keeps it across — and
     * hands it back unchanged; the assertion is that it lands exactly where it was, which is what
     * replaying the zoom and the scroll could not promise.
     *
     * The magnification and the scroll are set FIRST, so that the value read back is one no
     * default could stand in for: a page that fits the window is scrolled by nothing at all.
     * The view this program was in is read first and put back afterwards, so that what follows
     * runs in the state it would have run in — which is itself a use of the pair. */
    quorra_viewing opening;
    memset(&opening, 0, sizeof opening);
    (void)check("quorra_view", ANSWERED(viewer, quorra_view(viewer, &opening)));
    quorra_events *shifted = NULL;
    if (check("quorra_zoom", quorra_zoom(viewer, QUORRA_ZOOM_SCALE, 2.5f, &shifted))) {
        quorra_events_free(shifted);
    }
    shifted = NULL;
    if (check("quorra_scroll", quorra_scroll(viewer, 40.0f, 120.0f, &shifted))) {
        quorra_events_free(shifted);
    }
    quorra_viewing was;
    memset(&was, 0, sizeof was);
    if (check("quorra_view", ANSWERED(viewer, quorra_view(viewer, &was)))) {
        printf("view: page %zu, zoom %u at %.3f, scroll %.1f,%.1f\n", was.page, was.zoom,
               (double)was.scale, (double)was.scroll_x, (double)was.scroll_y);
        shifted = NULL;
        if (check("quorra_zoom", quorra_zoom(viewer, QUORRA_ZOOM_FIT_PAGE, 0.0f, &shifted))) {
            quorra_events_free(shifted);
        }
        shifted = NULL;
        if (check("quorra_go_to_page", quorra_go_to_page(viewer, QUORRA_PAGE_LAST, 0, &shifted))) {
            quorra_events_free(shifted);
        }
        shifted = NULL;
        if (check("quorra_set_view", quorra_set_view(viewer, was, &shifted))) {
            quorra_events_free(shifted);
        }
        quorra_viewing again;
        memset(&again, 0, sizeof again);
        if (check("quorra_view", ANSWERED(viewer, quorra_view(viewer, &again)))) {
            printf("view restored: %s\n",
                   (again.page == was.page && again.zoom == was.zoom && again.scale == was.scale
                    && again.scroll_x == was.scroll_x && again.scroll_y == was.scroll_y
                    && again.turned == was.turned)
                       ? "exactly"
                       : "NOT exactly");
        }
        shifted = NULL;
        if (check("quorra_set_view", quorra_set_view(viewer, opening, &shifted))) {
            quorra_events_free(shifted);
        }
    }

    /* §12.3.3's outline, which is the answer ADR 0247 made owned. */
    quorra_outline *outline = NULL;
    int32_t read = ANSWERED(viewer, quorra_outline_read(viewer, &outline));
    if (read == QUORRA_OK) {
        size_t rows = quorra_outline_len(outline);
        printf("outline: %zu row(s)\n", rows);
        for (size_t row = 0; row < rows && row < 4; ++row) {
            size_t needed = 0;
            (void)quorra_outline_title(outline, row, NULL, 0, &needed);
            char *title = malloc(needed);
            if (title == NULL) {
                break;
            }
            uint32_t depth = 0;
            bool expanded = false;
            uint32_t number = 0;
            uint16_t generation = 0;
            (void)quorra_outline_title(outline, row, title, needed, &needed);
            (void)quorra_outline_depth(outline, row, &depth, &expanded);
            (void)quorra_outline_object(outline, row, &number, &generation);
            printf("  [%zu] depth %u, %s, object %u %u: %s\n", row, depth,
                   expanded ? "open" : "closed", number, generation, title);
            free(title);
        }
        quorra_outline_free(outline);
    } else {
        printf("outline: %s\n", quorra_status_message(read));
    }

    /* Annex O's `search`, driven the way a C find bar drives it: start, then pump one page at a
     * time until the library says nothing is remaining. The loop has a bound because a caller
     * that trusted `remaining` to reach zero would hang on a library that had a bug. */
    quorra_events *searching = NULL;
    if (!check("quorra_find_start", quorra_find_start(viewer, "black point", 0, &searching))) {
        quorra_viewer_free(viewer);
        return 1;
    }
    size_t steps = 1;
    int32_t hit = 0;
    size_t at_page = 0;
    size_t from = 0;
    size_t to = 0;
    size_t left = 0;
    int32_t wrapped = 0;
    for (;;) {
        int32_t status = QUORRA_WRONG_KIND;
        for (size_t index = 0; index < quorra_events_len(searching); ++index) {
            int32_t asked_about = quorra_event_searched(searching, index, &hit, &at_page, &from, &to,
                                                      &left, &wrapped);
            if (asked_about == QUORRA_OK) {
                status = QUORRA_OK;
            }
        }
        quorra_events_free(searching);
        searching = NULL;
        if (status != QUORRA_OK) {
            fprintf(stderr, "a find step said nothing about the search\n");
            quorra_viewer_free(viewer);
            return 1;
        }
        if (hit || left == 0 || steps > 4096) {
            break;
        }
        if (!check("quorra_find_continue", quorra_find_continue(viewer, &searching))) {
            quorra_viewer_free(viewer);
            return 1;
        }
        ++steps;
    }
    if (hit) {
        printf("search: found on page %zu, bytes %zu..%zu, after %zu step(s)\n", at_page + 1, from,
               to, steps);
    } else {
        printf("search: nothing in the document, after %zu step(s)\n", steps);
    }
    quorra_events *stopped = NULL;
    (void)quorra_find_stop(viewer, &stopped);
    quorra_events_free(stopped);
    (void)ANSWERED(viewer, quorra_current_page(viewer, &page, &of));
    printf("after the search: page %zu of %zu\n", page + 1, of);

    /* §9.10.1's text of each page on the screen, one entry per page: the readback the search above
     * read, so the bytes it named are, in the found page's own text, the term it was asked for. A
     * reading, answered at every level (ADR 2844); a copy is quorra_copy's. */
    size_t texts = COUNTED(viewer, quorra_text_pages(viewer));
    printf("§9.10.1: %zu page(s) answer with their text\n", texts);
    for (size_t entry = 0; entry < texts; ++entry) {
        size_t text_page = 0;
        size_t needed = 0;
        if (ANSWERED(viewer, quorra_text_page(viewer, entry, &text_page)) != QUORRA_OK || !hit
            || text_page != at_page
            || ANSWERED(viewer, quorra_page_text(viewer, entry, NULL, 0, &needed)) != QUORRA_BUFFER_TOO_SMALL) {
            continue;
        }
        char *text = malloc(needed);
        if (text != NULL && ANSWERED(viewer, quorra_page_text(viewer, entry, text, needed, &needed)) == QUORRA_OK
            && to <= needed - 1 && from <= to) {
            printf("  page %zu's text, bytes %zu..%zu: \"%.*s\"\n", text_page + 1, from, to,
                   (int)(to - from), text + from);
        }
        free(text);
    }

    /* A page turn, and the page that comes back must be the one turned to. */
    quorra_events *turned = NULL;
    if (!check("quorra_go_to_page", quorra_go_to_page(viewer, QUORRA_PAGE_NEXT, 0, &turned))) {
        quorra_viewer_free(viewer);
        return 1;
    }
    double turned_at = now_us();
    asked = say_and_find_render(turned, "page turn");
    if (asked != (size_t)-1 && !draw_what_was_asked(viewer, turned, asked)) {
        quorra_events_free(turned);
        quorra_viewer_free(viewer);
        return 1;
    }
    quorra_events_free(turned);
    (void)ANSWERED(viewer, quorra_current_page(viewer, &page, &of));
    printf("after the turn: page %zu of %zu, drawn in %.0f us\n", page + 1, of,
           now_us() - turned_at);

    /* And the pixels, into a buffer this program owns. Two calls: size, then copy. */
    quorra_frame info;
    memset(&info, 0, sizeof info);
    /* Table 29's arrangement, counted: one under QUORRA_LAYOUT_SINGLE_PAGE, which is what this
     * document opens in, and the index below is into that list. */
    size_t frames = quorra_frame_count(viewer);
    printf("frames on the screen: %zu\n", frames);
    if (frames != 1) {
        fprintf(stderr, "a single-page arrangement showing %zu page(s)\n", frames);
        quorra_viewer_free(viewer);
        return 1;
    }
    if (!check("quorra_frame_info", ANSWERED(viewer, quorra_frame_info(viewer, 0, &info)))) {
        quorra_viewer_free(viewer);
        return 1;
    }
    printf("frame: page %zu, %ux%u, format %u, %zu byte(s)\n", info.page + 1, info.width,
           info.height, info.format, info.bytes);
    if (info.format != QUORRA_FORMAT_RGBA8) {
        fprintf(stderr, "a pixel layout this program was not compiled for: %u\n", info.format);
        quorra_viewer_free(viewer);
        return 1;
    }

    /* The refusal half of the two-call idiom, checked rather than assumed. */
    uint8_t one = 0;
    if (ANSWERED(viewer, quorra_frame_copy(viewer, 0, &one, 1, NULL)) != QUORRA_BUFFER_TOO_SMALL) {
        fprintf(stderr, "a one-byte buffer took a whole page\n");
        quorra_viewer_free(viewer);
        return 1;
    }

    uint8_t *pixels = malloc(info.bytes);
    if (pixels == NULL) {
        quorra_viewer_free(viewer);
        return 1;
    }
    size_t written = 0;
    double copy_began = now_us();
    if (!check("quorra_frame_copy", ANSWERED(viewer, quorra_frame_copy(viewer, 0, pixels, info.bytes, &written)))) {
        free(pixels);
        quorra_viewer_free(viewer);
        return 1;
    }
    double copy_took = now_us() - copy_began;

    /* Something was drawn: count the pixels that are not the background, which is what says the
     * page arrived rather than a blank buffer. Four bytes per pixel, RGBA, straight alpha. */
    size_t inked = 0;
    for (size_t at = 0; at + 3 < written; at += 4) {
        if (pixels[at] != 0xFF || pixels[at + 1] != 0xFF || pixels[at + 2] != 0xFF) {
            ++inked;
        }
    }
    printf("copied %zu byte(s) in %.0f us (%.1f GB/s); %zu of %zu pixel(s) are not white\n",
           written, copy_took, (double)written / copy_took / 1e3, inked, written / 4);
    free(pixels);
    if (inked == 0) {
        fprintf(stderr, "the page copied out is blank\n");
        quorra_viewer_free(viewer);
        return 1;
    }

    /* --------------------------------------------------------------------------------------- */
    /* Everything ADR 0247's first cut of the ABI left out.                                      */
    /* --------------------------------------------------------------------------------------- */

    /* The two enumerations this library answers with but does not push, and the name it gives a
     * number it does not define — which is what a caller compiled before a variant gets. */
    printf("control kinds %u (header %u), row kinds %u (header %u), unknown is %s\n",
           quorra_control_kind_count(), QUORRA_CONTROL_KIND_COUNT, quorra_row_kind_count(),
           QUORRA_ROW_KIND_COUNT, quorra_control_kind_name(QUORRA_CONTROL_KIND_COUNT));

    /* §12.5.5's pointer, and the question a caller asks on every move of it. */
    quorra_events *moved = NULL;
    if (!check("quorra_pointer", quorra_pointer(viewer, 100.0f, 100.0f, QUORRA_POINTER_MOVED, &moved))) {
        quorra_viewer_free(viewer);
        return 1;
    }
    quorra_events_free(moved);
    bool over_a_link = false;
    (void)ANSWERED(viewer, quorra_link_at(viewer, 100.0f, 100.0f, &over_a_link));

    /* A selection, as text and as shapes. The shapes are what a caller draws in its own colour;
     * the whole reason they are not baked into the frame. */
    quorra_events *selected = NULL;
    if (!check("quorra_select", quorra_select(viewer, QUORRA_SELECT_ALL, &selected))) {
        quorra_viewer_free(viewer);
        return 1;
    }
    quorra_events_free(selected);
    size_t text_needed = 0;
    (void)ANSWERED(viewer, quorra_selection_text(viewer, NULL, 0, &text_needed));
    quorra_quads *quads = NULL;
    size_t shapes = 0;
    if (ANSWERED(viewer, quorra_selection_quads(viewer, &quads)) == QUORRA_OK) {
        shapes = quorra_quads_len(quads);
        float one[8] = {0};
        if (shapes > 0) {
            (void)quorra_quads_get(quads, 0, one);
        }
        printf("selection: %zu byte(s) over %zu shape(s), first at %.1f,%.1f; over a link: %d\n",
               text_needed > 0 ? text_needed - 1 : 0, shapes, (double)one[0], (double)one[1],
               over_a_link ? 1 : 0);
        quorra_quads_free(quads);
    }

    /* And what a caller would actually put on its own clipboard, which is a different string from
     * the one above whenever the document's structure tree can reorder it — §14.8.2.5 gives a page
     * two content orders and only recommends that they coincide. Table 22's bit 5 restricts
     * copying, so the text is what quorra_copy releases at the reader's level and nothing before
     * it: asked first, the readback has no answer. Then the copy, the event's own text, and the
     * readback of the same text in the two-call idiom with the order it is in — the part a caller
     * cannot work out for itself (ADR 2087). */
    size_t copy_needed = 0;
    uint32_t order = 0;
    printf("copy before quorra_copy: %s\n",
           quorra_status_message(ANSWERED(viewer, quorra_selection_copy_text(viewer, NULL, 0, &copy_needed, &order))));
    quorra_events *copied = NULL;
    char *from_event = NULL;
    if (check("quorra_copy", quorra_copy(viewer, &copied))) {
        for (size_t index = 0; index < quorra_events_len(copied); ++index) {
            uint32_t kind = 0;
            size_t event_needed = 0;
            bool logical = false;
            if (quorra_events_kind(copied, index, &kind) == QUORRA_OK && kind == QUORRA_EVENT_COPIED
                && quorra_event_copied(copied, index, &logical, NULL, 0, &event_needed)
                       == QUORRA_BUFFER_TOO_SMALL
                && (from_event = malloc(event_needed)) != NULL
                && quorra_event_copied(copied, index, &logical, from_event, event_needed,
                                       &event_needed) != QUORRA_OK) {
                free(from_event);
                from_event = NULL;
            }
        }
        quorra_events_free(copied);
    }
    int32_t sized = ANSWERED(viewer, quorra_selection_copy_text(viewer, NULL, 0, &copy_needed, &order));
    if (sized == QUORRA_BUFFER_TOO_SMALL && copy_needed > 0) {
        char *copy = malloc(copy_needed);
        if (copy != NULL
            && ANSWERED(viewer, quorra_selection_copy_text(viewer, copy, copy_needed, &copy_needed, &order))
                   == QUORRA_OK) {
            printf("copy: %zu byte(s) in %s content order, the event's own text: %d\n",
                   copy_needed - 1, order == QUORRA_ORDER_LOGICAL ? "logical" : "page",
                   from_event != NULL && strcmp(from_event, copy) == 0);
        }
        free(copy);
    } else {
        printf("copy: %s\n", quorra_status_message(sized));
    }
    free(from_event);

    /* The other two panels. A document stating neither answers an empty list rather than
     * QUORRA_NO_ANSWER — the question was answered — and QUORRA_NO_ANSWER is what comes back when no
     * document is focused at all. Both paths are printed, because a caller has to tell them
     * apart: one is a document with no layers and the other is no document. */
    quorra_panel *panel = NULL;
    int32_t layers = ANSWERED(viewer, quorra_layers_read(viewer, &panel));
    if (layers == QUORRA_OK) {
        say_panel("layers", panel);
        quorra_panel_free(panel);
    } else {
        printf("layers: %s\n", quorra_status_message(layers));
    }
    int32_t files = ANSWERED(viewer, quorra_attachments_read(viewer, &panel));
    if (files == QUORRA_OK) {
        say_panel("attachments", panel);
        quorra_panel_free(panel);
    } else {
        printf("attachments: %s\n", quorra_status_message(files));
    }

    /* What the pages on the screen could not draw, which every layer of this library says out
     * loud — one entry per page Table 29's arrangement is showing, because a column shows
     * several and a note about one of them is not a note about the others. */
    size_t reported = COUNTED(viewer, quorra_reported_pages(viewer));
    printf("reported pages: %zu\n", reported);
    for (size_t entry = 0; entry < reported; ++entry) {
        size_t page = 0;
        size_t reports = 0;
        (void)ANSWERED(viewer, quorra_reported_page(viewer, entry, &page));
        (void)ANSWERED(viewer, quorra_reports_len(viewer, entry, &reports));
        printf("reports on page %zu: %zu\n", page + 1, reports);
        for (size_t index = 0; index < reports && index < 3; ++index) {
            size_t needed = 0;
            (void)ANSWERED(viewer, quorra_report(viewer, entry, index, NULL, 0, &needed));
            char *note = malloc(needed);
            if (note == NULL) {
                break;
            }
            if (ANSWERED(viewer, quorra_report(viewer, entry, index, note, needed, &needed)) == QUORRA_OK) {
                printf("  %s\n", note);
            }
            free(note);
        }
    }

    /* The trusted lists the document's bound signature policies reference: the locations a caller
     * that fetches its own lists puts to the reader before it fetches them (ADR 2936). */
    size_t references = 0;
    if (check("quorra_trusted_list_references",
              ANSWERED(viewer, quorra_trusted_list_references(viewer, &references)))) {
        printf("trusted list references: %zu\n", references);
        for (size_t index = 0; index < references; ++index) {
            size_t needed = 0;
            (void)ANSWERED(viewer, quorra_trusted_list_reference(viewer, index, NULL, 0, &needed));
            char *location = malloc(needed);
            if (location == NULL) {
                break;
            }
            if (ANSWERED(viewer, quorra_trusted_list_reference(viewer, index, location, needed, &needed))
                == QUORRA_OK) {
                printf("  %s\n", location);
            }
            free(location);
        }
    }

    /* The three policy values and the clock, each of which only a host can supply. None of them
     * has to produce an event, and none of these is checked for one: what is being demonstrated is
     * that a C caller can *say* them. */
    quorra_events *said = NULL;
    if (!check("quorra_restrict", quorra_restrict(viewer, QUORRA_RESTRICT_OFF, &said))) {
        quorra_viewer_free(viewer);
        return 1;
    }
    quorra_events_free(said);
    if (!check("quorra_delegate", quorra_delegate(viewer, QUORRA_DELEGATE_DELEGATED, &said))) {
        quorra_viewer_free(viewer);
        return 1;
    }
    quorra_events_free(said);
    if (!check("quorra_present", quorra_present(viewer, QUORRA_PRESENT_ON, &said))) {
        quorra_viewer_free(viewer);
        return 1;
    }
    quorra_events_free(said);
    if (!check("quorra_tick", quorra_tick(viewer, 1000, &said))) {
        quorra_viewer_free(viewer);
        return 1;
    }
    /* A page with no /Dur swallows every tick — "[i]f no Dur entry is specified in the page
     * object, the page shall not advance automatically" — so the count printed here is the
     * clause's answer and not a defect. */
    printf("policy: restrict, delegate, present and one tick produced %zu event(s)\n",
           quorra_events_len(said));
    quorra_events_free(said);
    (void)quorra_present(viewer, QUORRA_PRESENT_OFF, &said);
    quorra_events_free(said);

    /* And a number this program refuses to invent: an enumeration this ABI *takes* says so. */
    quorra_events *refused = NULL;
    if (quorra_pointer(viewer, 0.0f, 0.0f, 99u, &refused) != QUORRA_WRONG_KIND) {
        fprintf(stderr, "a pointer action this build does not define was accepted\n");
        quorra_viewer_free(viewer);
        return 1;
    }
    printf("an undefined pointer action: %s\n", quorra_status_message(QUORRA_WRONG_KIND));

    /* A page past MAX_PIXELS, drawn a window at a time (ADR 2060). */
    if (!draw_a_page_past_the_bound(viewer)) {
        quorra_viewer_free(viewer);
        return 1;
    }

    /* And the other half of the queries, every one of which reached no symbol before ADR 0576. */
    exercise_the_other_half(viewer);

    /* §12.7's form, on the document that has one. */
    if (argc == 3 && !exercise_the_form(viewer, argv[2])) {
        quorra_viewer_free(viewer);
        return 1;
    }

    quorra_viewer_free(viewer);
    printf("ok\n");
    return 0;
}
