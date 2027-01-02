/*
 * quorra.h — the C ABI over viewer-core's vocabulary.
 *
 * `viewer-ffi`, ADR 0247. The argument for every shape here is in `src/lib.rs`; what follows is
 * the declaration and the one-line reason where a reason is not obvious.
 *
 * HAND-WRITTEN, AND CHECKED. No `cbindgen`: a generated header is a derivative of Rust types that
 * a C programmer then has to read anyway, and this one is the artefact rather than a by-product.
 * What a generator buys is that it cannot drift, and that is bought back by
 * `tests/header_and_library_agree.rs`, which reads this file and `src/abi.rs` and asserts that
 * every entry point is declared exactly once in each and that every QUORRA_ constant is the number
 * the Rust enumeration gives it.
 *
 * THREADS. No handle may be used from two threads at once. A `quorra_render_request *` may be MOVED
 * to another thread and rasterised there — which is what the render round trip is for — and a
 * `quorra_viewer *` may not be shared.
 *
 * TEXT. Every string this library writes is UTF-8 and NUL-terminated, in the two-call idiom:
 * `needed` is its length in bytes plus one for the NUL, so `strlen(out) + 1 == needed`. A U+0000
 * inside a document's own text (a UTF-16BE title, a mapped glyph) is written as U+001A
 * SUBSTITUTE, the byte 0x1A, one byte for one: the string you read is the whole text, and every
 * byte offset this header hands out into the same text still holds (ADR 9030). The way back is the
 * reverse for a field's value, a note's words and `quorra_window_set_free_text`: hand back the text
 * you read with a person's change in it, and what they did not change is the document's own
 * characters again, each U+0000 among them (ADR 10547). `quorra_set_free_text` takes the text as it is.
 *
 * MEMORY. Every handle this library returns is owned by the caller and is released with its own
 * `_free`, except where a function is documented as consuming it. Nothing hands out a pointer into
 * the viewer's own memory: pixels are copied into a buffer the caller owns.
 */

#ifndef PDF_VIEWER_H
#define PDF_VIEWER_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* ------------------------------------------------------------------------------------------- */
/* The identity of this ABI.                                                                     */
/* ------------------------------------------------------------------------------------------- */

/*
 * The revision of everything below that is passed BY VALUE: `quorra_geometry`, `quorra_frame` and
 * `quorra_viewing`, and nothing else. A function added later is a symbol an old caller never looks
 * up; a status or an event kind added later is a number an old caller has a `default:` arm for;
 * a whole struct added later is a shape an old caller never passes. A FIELD added to one of those
 * structs is a size an old caller has already compiled, and no diagnostic anywhere would catch
 * it — so this number moves when one of them does.
 */
#define QUORRA_ABI_VERSION 3u

/*
 * How many event kinds the header below declares. Pass it to `quorra_abi_check` in main().
 *
 * This is what stands in for the Rust rule that a new message fails to compile in every consumer.
 * It cannot fail a build, so it fails a startup instead, once, naming the number that moved.
 */
#define QUORRA_EVENT_KIND_COUNT 40u

/* What an entry point returns. `QUORRA_OK` is zero; everything else is a refusal.
 *
 * Two refusals hold for every entry point that takes the argument: a string that is not UTF-8 is
 * QUORRA_NOT_UTF8, never repaired, and a float position, distance, scale or colour that is not
 * finite is QUORRA_NUMBER_OUT_OF_RANGE, and nothing happens.
 *
 * Nothing is refused for having no bytes. Where bytes come IN with a length, NULL beside a length
 * of 0 is the empty file some malloc(0) gives, and NULL beside any other length is
 * QUORRA_NULL_ARGUMENT; quorra_supply and quorra_recipient_key alone take NULL to mean none. Where
 * a file goes OUT by the two-call idiom, one of 0 bytes is QUORRA_OK whatever the buffer is
 * (ADR 10549).
 *
 * A handle an entry point CONSUMES is consumed only when it answers QUORRA_OK: on any refusal it
 * stays the caller's, to pass again or to free. Handles are checked for NULL and for nothing else,
 * so passing one again after it was freed or consumed is undefined behaviour. */
#define QUORRA_OK                 0
#define QUORRA_NULL_ARGUMENT      1
#define QUORRA_OUT_OF_RANGE       2
#define QUORRA_WRONG_KIND         3
#define QUORRA_BUFFER_TOO_SMALL   4
#define QUORRA_NO_ANSWER          5
#define QUORRA_NOT_UTF8           6
#define QUORRA_RENDER_REFUSED     7
#define QUORRA_NUMBER_OUT_OF_RANGE 8
#define QUORRA_UNREADABLE         9
#define QUORRA_NO_WORKER          10 /* a worker was to read the document and is not there */
#define QUORRA_NOT_YET            11 /* the worker has still to answer this: ask again once it was heard */
#define QUORRA_WORKER_ENDED       12 /* the worker ended, and answers nothing more of the document */
#define QUORRA_NOT_THE_DOCUMENT   13 /* a save that does not begin with the document opened: nothing to write */

/* ISO 32000-2 events, as `viewer_core::Event` names them. */
#define QUORRA_EVENT_OPENED             0u
#define QUORRA_EVENT_OPEN_FAILED        1u
#define QUORRA_EVENT_PASSWORD_REQUIRED  2u
#define QUORRA_EVENT_CLOSED             3u
#define QUORRA_EVENT_PAGE_CHANGED       4u
#define QUORRA_EVENT_NEEDS_RENDER       5u
#define QUORRA_EVENT_DAMAGE             6u
#define QUORRA_EVENT_OPEN_URI           7u
#define QUORRA_EVENT_NEEDS_FILE         8u
#define QUORRA_EVENT_TRANSITION         9u
#define QUORRA_EVENT_DIRTY             10u
#define QUORRA_EVENT_SAVED             11u
#define QUORRA_EVENT_EXTRACTED         12u
#define QUORRA_EVENT_REFUSED           13u
#define QUORRA_EVENT_REPORTED          14u
/* PDF 2.0 Annex O's `search`, and the kind that moved the count from 15 to 16. */
#define QUORRA_EVENT_SEARCHED          15u
/* The two levels of the reader's restriction policy that need a person, and the list of embedded
 * files moving — the three kinds that moved the count from 16 to 19 (ADR 0814). ASKING waits on
 * quorra_answer; WARNED follows an edit that went ahead; ATTACHMENTS_CHANGED means ask
 * quorra_attachments_read again. */
#define QUORRA_EVENT_ASKING            16u
#define QUORRA_EVENT_WARNED            17u
#define QUORRA_EVENT_ATTACHMENTS_CHANGED 18u

/* ISO 32000-2 §12.7.6.2's submit-form action, composed and handed over: a caller with a network
 * sends it and one without says so. `quorra_events_describe` gives the URL and the field count,
 * and `quorra_event_bytes` gives the body. */
#define QUORRA_EVENT_SUBMIT            19u

/* quorra_copy went ahead: §7.6.4.2 bit 5's operation, granted. quorra_event_copied gives the text
 * and says which of §14.8.2.5's two orders it is in. */
#define QUORRA_EVENT_COPIED            20u

/* quorra_print went ahead: §7.6.4.2 bit 3's operation, granted. Every page of the document is
 * interpreted for paper until quorra_print_finish — §12.5.3's Table 167 bit 3 decides which
 * annotations are drawn, §8.11.4.5's Print event which layers are, and §12.5.6.22's watermarks
 * go against the sheet. `quorra_events_describe` gives the page count. */
#define QUORRA_EVENT_PRINTING          21u

/* RFC 0008 section 6.3's one question per document before its scripts run, sent at
 * QUORRA_SCRIPTS_ASK and answered with quorra_answer_scripts (ADRs 1616, 2061). */
#define QUORRA_EVENT_ASKING_TO_RUN_SCRIPTS 22u

/* A document's script asks the person something: app.alert or app.response. Read it with
 * quorra_event_script_question and quorra_event_script_text; answer with quorra_answer_script
 * (ADRs 1628, 2061). */
#define QUORRA_EVENT_SCRIPT_ASKING     23u

/* The question QUORRA_EVENT_SCRIPT_ASKING put is withdrawn: its wait ran out and the script was
 * answered as a closed dialogue answers, so drop the dialogue (ADR 1643). */
#define QUORRA_EVENT_SCRIPT_QUESTION_WITHDRAWN 24u

/* A document's script asked for a sound: app.beep. Playing one is the caller's; one with no sound
 * says so rather than staying silent (ADR 1702). */
#define QUORRA_EVENT_BEEP 25u

/* ISO 32000-2 §12.8.3.4.4: a signature names a server where a copy of its policy's document is
 * published (ETSI EN 319 122-1 clause 5.2.9.2). `quorra_events_describe` gives each URL and policy
 * identifier. Fetching one tells that server the document is being validated, which is the
 * caller's decision; quorra_event_policy_bind compares the copy with the digest the signer signed,
 * and quorra_policy_copy hands it to the document's validation (ADRs 1738, 3169). */
#define QUORRA_EVENT_SIGNATURE_POLICIES_PUBLISHED 26u

/* A document's script asked something of the host's console: console.show, hide or clear, as
 * quorra_events_describe words it (ADR 1771). */
#define QUORRA_EVENT_CONSOLE 27u

/* ISO 32000-2 §13.2.2 judged a rendition's clip viable and the reader's level let it through:
 * quorra_events_describe says what it is, and quorra_event_bytes gives an embedded clip's data.
 * Starting a player is the caller's decision; this library plays nothing (ADR 1961). */
#define QUORRA_EVENT_MEDIA 28u

/* quorra_archive was granted: Table 22's bit 11 let it through at the reader's level and the
 * conversion to ISO 19005 has run, in the confined worker, before the call that released it
 * returned. quorra_archived says how it went (ADRs 1954, 4553). */
#define QUORRA_EVENT_ARCHIVING 29u

/* quorra_opening_list was granted: display the choice field's drop-down list now, and call
 * quorra_opened_list once it is shown or could not be. quorra_events_describe gives the field's
 * fully qualified name. An XFA form's preOpen script may have declined the opening, and the
 * reader's level for fill decided (XFA 3.3 pages 392 and 399; ADR 2791). */
#define QUORRA_EVENT_LIST_OPENS 30u

/* §7.6.5.1: the document is encrypted to recipients and no recipient list names the certificate
 * quorra_recipient_key supplied, or none was supplied. Supply another and open again; a key that
 * matches and does not open the envelope is a QUORRA_EVENT_OPEN_FAILED instead (ADR 2822). */
#define QUORRA_EVENT_RECIPIENT_REQUIRED 31u

/* §12.6.4.14: a rendition action asks to stop, pause or resume the rendition associated with a
 * screen annotation (Table 218's /OP 1, 2, 3). quorra_events_describe names the operation and the
 * annotation; a caller that handed the clip to a player it can command may do it there (ADR 3433). */
#define QUORRA_EVENT_OPERATE_MEDIA 32u

/* §13.4: Table 306's /Poster true on a movie annotation of a page that came onto the screen.
 * quorra_event_bytes is the movie file. A window this library drives decodes its first picture
 * itself and hands it through quorra_window_picture where no clip plays (ADR 3609). */
#define QUORRA_EVENT_POSTER 33u

/* §7.5.6's update refused for a file encrypted on an identifier it does not state (ADR 4172), or
 * for one whose cross-reference table was rebuilt (ADR 10241). quorra_events_describe gives the
 * refusal and, of the second, what a copy holds; quorra_save_fresh_copy writes the copy offered. */
#define QUORRA_EVENT_FRESH_COPY_OFFERED 34u

/* The whole copy, encrypted afresh under the document's own handler where it has one (ADR 4219).
 * quorra_event_bytes is the file, for the caller to write where the person chose. */
#define QUORRA_EVENT_FRESH_COPY 35u

/* A layer's state moved, or the list of layers did with the pages on the screen: ask
 * quorra_layers_read again. A switch turned in one group may have turned another off, as
 * §8.11.4.3's Table 99 /RBGroups has it, and an action or a script may have moved any (ADR 9769). */
#define QUORRA_EVENT_LAYERS_CHANGED 36u

/* A save of a document the viewer reads from DISK. quorra_event_bytes is what the update appends and
 * NOT a file: it goes after a copy of the document's own file, whose whole length
 * quorra_event_appended gives (ADR 10158). A document opened with quorra_open is bytes the viewer
 * holds, and its save is a SAVED; a quorra_window writes its own saves. */
#define QUORRA_EVENT_APPENDED 37u

/* An undo or a redo took back or gave back what the document did to its own fields, or nothing: no
 * edit of the person's was crossed. A caller that keeps the person's edits to make them again in
 * another viewer leaves that undo out (ADR 10167). */
#define QUORRA_EVENT_PASSED_NO_EDIT 38u

/* The pages are in another order, or are others: one was deleted, moved, turned or duplicated, or that
 * was undone. What was read of a page by its number is of another page now, so the outline and the
 * list of pages are read again. The page in front follows in a PAGE_CHANGED (ADR 11675). */
#define QUORRA_EVENT_PAGES_REARRANGED 39u

/* §12.5.5's three situations, of which a press is two. What `quorra_pointer` takes. */
#define QUORRA_POINTER_MOVED     0u
#define QUORRA_POINTER_PRESSED   1u
#define QUORRA_POINTER_DRAGGED   2u
#define QUORRA_POINTER_RELEASED  3u

/* What `quorra_select` asks for. A drag is `quorra_pointer`'s business. */
#define QUORRA_SELECT_ALL   0u
#define QUORRA_SELECT_NONE  1u

/* Which way §12.5.1's tab key moves the focus. */
#define QUORRA_FOCUS_NEXT      0u
#define QUORRA_FOCUS_PREVIOUS  1u
#define QUORRA_FOCUS_NONE      2u

/* How much of what a document asserts about its reader this viewer obeys. OFF is the default for
 * every operation but two, QUORRA_RESTRICTED_ENFORCE at WARN and QUORRA_RESTRICTED_READ_ONLY at ON,
 * each the owner's choice beside its constant: CLAUDE.md says a document's restrictions are low
 * priority and that turning them off shall always be possible, because this program is the
 * reader's (ADR 1144). */
#define QUORRA_RESTRICT_ON   0u
#define QUORRA_RESTRICT_OFF  1u
/* ASK holds the edit behind a QUORRA_EVENT_ASKING until quorra_answer; WARN does it and then sends a
 * QUORRA_EVENT_WARNED. CLAUDE.md's four levels, all four (ADR 0814). */
#define QUORRA_RESTRICT_ASK  2u
#define QUORRA_RESTRICT_WARN 3u
/* INHERIT is not a level: it is the absence of one, taken by quorra_restrict_document_operation
 * alone, and it gives that operation back to the window's own policy (ADR 1145). */
#define QUORRA_RESTRICT_INHERIT 4u

/* Which operation a level is being set for: CLAUDE.md's four levels, per restriction (ADR 1144).
 * Table 22 states eight positions with eight different subjects, and a reader who wants to be
 * asked before text leaves the program has said nothing about form filling. ASSEMBLE is
 * what quorra_archive asks. */
#define QUORRA_RESTRICTED_COPY     0u
#define QUORRA_RESTRICTED_ANNOTATE 1u
#define QUORRA_RESTRICTED_FILL     2u
#define QUORRA_RESTRICTED_PRINT    3u
#define QUORRA_RESTRICTED_MODIFY   4u
#define QUORRA_RESTRICTED_ASSEMBLE 5u
/* §12.11.6: going on with a document at all, where the requirements it states and this library
 * cannot meet total more penalty than §12.11.3 admits. Not one of Table 22's positions — a
 * security handler says nothing about it — and it is answered where quorra_open is, so a caller
 * at QUORRA_RESTRICT_ON gets QUORRA_EVENT_REFUSED and no QUORRA_EVENT_OPENED, and one at
 * QUORRA_RESTRICT_ASK gets QUORRA_EVENT_ASKING and answers it with quorra_answer (ADR 1167). */
#define QUORRA_RESTRICTED_PROCESS  6u
/* Bit 12: printing at a quality a copy of the document could be rebuilt from. A second operation
 * beside QUORRA_RESTRICTED_PRINT and not a second answer to it — Table 22 states two
 * consequences, and bit 12 clear limits a print that bit 3 let through (ADR 1203). */
#define QUORRA_RESTRICTED_PRINT_QUALITY 7u
/* ISO 32000-2 §13.2.4.2's Table 286 /TF: handing an embedded media clip to a player, which needs the
 * temporary file the entry governs. Asked where a rendition action is activated (ADR 1961). */
#define QUORRA_RESTRICTED_MEDIA 8u
/* XFA 3.3 page 402's $event.cancelAction under a hybrid form's preSave event: the document's script
 * declining its reader's save. Asked where the save is (ADR 2763). */
#define QUORRA_RESTRICTED_SAVE  9u
/* ISO 32000-2 §12.2's Table 147 /Enforce: changing, in the host's interface, a viewer preference
 * the document enforces — today the print scaling quorra_print's dialogue offers. Its default level
 * is QUORRA_RESTRICT_WARN, the owner's (doc/questions/A834, ADR 2840). */
#define QUORRA_RESTRICTED_ENFORCE 10u
/* ISO 32000-2 §12.7.4.1's Table 227 bit 1 and §12.5.3's Table 167 bit 7, ReadOnly: filling in a
 * field or retyping an annotation the document marks read-only. Its default level is
 * QUORRA_RESTRICT_ON, the owner's (doc/questions/A1156, ADR 4007). */
#define QUORRA_RESTRICTED_READ_ONLY 11u
/* ISO 32000-2 §8.11.4.3's Table 99 /Locked: switching a group the configuration locks with
 * quorra_set_group. quorra_panel_action's locked is set only where this level is
 * QUORRA_RESTRICT_ON (ADR 4008). */
#define QUORRA_RESTRICTED_LOCKED_LAYER 12u
/* A change that whoever certified the document does not allow (12.8.2.2's Table 257), asked beside the
 * change's own operation and once in a document. Its default level is QUORRA_RESTRICT_ASK (ADR 11520). */
#define QUORRA_RESTRICTED_CERTIFIED 13u

/* §12.8.1's third question: what a reader does where the document's own §12.8.4 material settles
 * nothing about revocation. Nothing computes a clean answer out of an absent one either way — RFC
 * 5280 section 6.3.3 returns UNDETERMINED and this library says so — and this decides only whether
 * a verdict resting on one is acted on. MUST_BE_GOOD is the default. */
#define QUORRA_ACCEPT_REVOCATION_MUST_BE_GOOD 0u
#define QUORRA_ACCEPT_UNKNOWN_REVOCATION      1u

/* Where quorra_attach puts a file: §7.7.4's /EmbeddedFiles tree, or §12.5.6.15's annotation on the
 * page under a point. */
#define QUORRA_ATTACH_DOCUMENT 0u
#define QUORRA_ATTACH_PAGE     1u

/* Table 29's /PageLayout: how the pages are arranged. SINGLE_PAGE is the table's default, and
 * the document's own value is what a session opens in — this is how a reader changes it. */
#define QUORRA_LAYOUT_SINGLE_PAGE      0u
#define QUORRA_LAYOUT_ONE_COLUMN       1u
#define QUORRA_LAYOUT_TWO_COLUMN_LEFT  2u
#define QUORRA_LAYOUT_TWO_COLUMN_RIGHT 3u
#define QUORRA_LAYOUT_TWO_PAGE_LEFT    4u
#define QUORRA_LAYOUT_TWO_PAGE_RIGHT   5u

/* §14.8.2.5's two content orders, which is what quorra_selection_copy_text says about its text.
 * There is no third and no _COUNT: the clause defines exactly these two. LOGICAL is "a
 * depth-first traversal of the document's logical structure"; PAGE_CONTENT is "the sequencing of
 * graphics objects within a page's content stream", which is also what a selection is measured
 * in and what quorra_selection_quads covers. */
#define QUORRA_ORDER_LOGICAL       0u
#define QUORRA_ORDER_PAGE_CONTENT  1u

/* Whether §12.4.4's presentation is running. OFF is the default. */
#define QUORRA_PRESENT_OFF  0u
#define QUORRA_PRESENT_ON   1u

/* §6.3.2.2's "unless otherwise instructed": who draws §12.7's widget appearances. */
#define QUORRA_DELEGATE_DRAWN      0u
#define QUORRA_DELEGATE_DELEGATED  1u

/* Which of §12.5.6.10's four text markups `quorra_markup` adds over what is selected. */
#define QUORRA_MARKUP_HIGHLIGHT   0u
#define QUORRA_MARKUP_UNDERLINE   1u
#define QUORRA_MARKUP_STRIKE_OUT  2u
#define QUORRA_MARKUP_SQUIGGLY    3u

/* What a file the document asks for is wanted for. */
#define QUORRA_PURPOSE_IMPORT_DATA  0u
#define QUORRA_PURPOSE_TARGET_ROOT  1u
#define QUORRA_PURPOSE_REMOTE_DOCUMENT  2u
#define QUORRA_PURPOSE_NAMED_PAGE  3u
#define QUORRA_PURPOSE_THREAD_DOCUMENT  4u
#define QUORRA_PURPOSE_LAUNCH_DOCUMENT  5u

/* What the eight commands below take (ADR 2060). */
/* `quorra_oversize`: what this caller does with a page past MAX_PIXELS, or whose window keeps an
 * eighth fewer of its commands. REFUSED is the default; LISTED asks for it whole, and the caller
 * answers with quorra_render_ready_listed and draws windows of it. */
#define QUORRA_OVERSIZE_REFUSED  0u
#define QUORRA_OVERSIZE_LISTED   1u
/* `quorra_respond`: which request the bytes answer — §12.7.6.2's submission, or an import named by
 * an absolute URI that the caller fetched. */
#define QUORRA_ANSWERED_SUBMISSION  0u
#define QUORRA_ANSWERED_IMPORT      1u
/* §12.7.8's form data as an answer arrives in it. OTHER is any other format, which §12.7.6.4
 * permits and this library reads none of: it is said, not imported. */
#define QUORRA_DATA_FDF    0u
#define QUORRA_DATA_XFDF   1u
#define QUORRA_DATA_OTHER  2u
/* §12.7.6.2's Table 240 bit 4, as quorra_event_submit answers it. */
#define QUORRA_METHOD_GET   0u
#define QUORRA_METHOD_POST  1u
/* `quorra_scripts`: the reader's level for a document's scripts (RFC 0008 section 6.3, ADR 2061).
 * OFF is the default. The others start `pdf-script-worker` at a document's first trigger, found
 * beside the running executable or where PDF_SCRIPT_WORKER names it. */
#define QUORRA_SCRIPTS_OFF   0u
#define QUORRA_SCRIPTS_ASK   1u
#define QUORRA_SCRIPTS_WARN  2u
#define QUORRA_SCRIPTS_ON    3u
/* A QUORRA_EVENT_SCRIPT_ASKING's question: app.alert or app.response. */
#define QUORRA_SCRIPT_QUESTION_ALERT     0u
#define QUORRA_SCRIPT_QUESTION_RESPONSE  1u
/* Which of its strings quorra_event_script_text copies. TITLE and LABEL are QUORRA_NO_ANSWER where
 * the script gave none; DEFAULT is "" where it gave none. */
#define QUORRA_SCRIPT_TEXT_MESSAGE  0u
#define QUORRA_SCRIPT_TEXT_TITLE    1u
#define QUORRA_SCRIPT_TEXT_DEFAULT  2u
#define QUORRA_SCRIPT_TEXT_LABEL    3u
/* app.alert's nIcon and nType, in Adobe's own numbers. */
#define QUORRA_ALERT_ICON_ERROR     0u
#define QUORRA_ALERT_ICON_WARNING   1u
#define QUORRA_ALERT_ICON_QUESTION  2u
#define QUORRA_ALERT_ICON_STATUS    3u
#define QUORRA_ALERT_BUTTONS_OK             0u
#define QUORRA_ALERT_BUTTONS_OK_CANCEL      1u
#define QUORRA_ALERT_BUTTONS_YES_NO         2u
#define QUORRA_ALERT_BUTTONS_YES_NO_CANCEL  3u
/* The button pressed, in the numbers app.alert returns. */
#define QUORRA_ALERT_BUTTON_OK      1u
#define QUORRA_ALERT_BUTTON_CANCEL  2u
#define QUORRA_ALERT_BUTTON_NO      3u
#define QUORRA_ALERT_BUTTON_YES     4u
/* `quorra_answer_script`: how the person answered. PRESSED takes `button`; TYPED takes `text`, a
 * NULL `text` being app.response's null (cancelled); UNANSWERABLE is a caller with no dialogue. */
#define QUORRA_SCRIPT_ANSWER_PRESSED       0u
#define QUORRA_SCRIPT_ANSWER_TYPED         1u
#define QUORRA_SCRIPT_ANSWER_UNANSWERABLE  2u

/*
 * The keys this program binds, as quorra_key_press takes them (viewer_host::keys, ADR 0526; RFC
 * 0010 step N1, ADR 2072). A letter is the letter, not the keystroke: fold case before asking. PLUS
 * is whichever key produces `+`, and EQUALS is bound as its equal. New keys are appended.
 *
 * QUORRA_KEY_COUNT is not part of quorra_abi_check: a key is a number the caller passes and one
 * this build does not define is QUORRA_WRONG_KIND. A quorra_key_count() larger than it is a key
 * this caller does not translate yet.
 */
#define QUORRA_KEY_A          0u
#define QUORRA_KEY_C          1u
#define QUORRA_KEY_F          2u
#define QUORRA_KEY_H          3u
#define QUORRA_KEY_K          4u
#define QUORRA_KEY_L          5u
#define QUORRA_KEY_M          6u
#define QUORRA_KEY_O          7u
#define QUORRA_KEY_P          8u
#define QUORRA_KEY_R          9u
#define QUORRA_KEY_S          10u
#define QUORRA_KEY_T          11u
#define QUORRA_KEY_W          12u
#define QUORRA_KEY_Y          13u
#define QUORRA_KEY_Z          14u
#define QUORRA_KEY_ZERO       15u
#define QUORRA_KEY_PLUS       16u
#define QUORRA_KEY_MINUS      17u
#define QUORRA_KEY_EQUALS     18u
#define QUORRA_KEY_SLASH      19u
#define QUORRA_KEY_QUESTION   20u
#define QUORRA_KEY_ESCAPE     21u
#define QUORRA_KEY_TAB        22u
#define QUORRA_KEY_SPACE      23u
#define QUORRA_KEY_ENTER      24u
#define QUORRA_KEY_HOME       25u
#define QUORRA_KEY_END        26u
#define QUORRA_KEY_LEFT       27u
#define QUORRA_KEY_RIGHT      28u
#define QUORRA_KEY_UP         29u
#define QUORRA_KEY_DOWN       30u
#define QUORRA_KEY_PAGE_UP    31u
#define QUORRA_KEY_PAGE_DOWN  32u
#define QUORRA_KEY_B          33u
#define QUORRA_KEY_E          34u
#define QUORRA_KEY_DELETE     35u
#define QUORRA_KEY_D          36u
#define QUORRA_KEY_G           37u
#define QUORRA_KEY_U           38u
#define QUORRA_KEY_ONE         39u
#define QUORRA_KEY_TWO         40u
#define QUORRA_KEY_NINE        41u
#define QUORRA_KEY_COMMA       42u
#define QUORRA_KEY_F3          43u
#define QUORRA_KEY_F4          44u
#define QUORRA_KEY_F5          45u
#define QUORRA_KEY_F7          46u
#define QUORRA_KEY_F9          47u
#define QUORRA_KEY_Q           48u
#define QUORRA_KEY_N           49u
#define QUORRA_KEY_J           50u
#define QUORRA_KEY_V           51u
#define QUORRA_KEY_COUNT 52u

/*
 * What is left for the window once quorra_key_press has acted: NOTHING (the events are the whole
 * answer), SAY (quorra_key_said's sentence, where this window says things), or a job only a window
 * can do — the same jobs, and in each window the same keys, as the three windows of this tree.
 * SCROLL_BY moves the view by its `by`, in logical pixels; COPY is quorra_copy and then the
 * platform's clipboard. quorra_act_name answers for any number, "unknown" for one this build does
 * not define.
 */
#define QUORRA_ACT_NOTHING            0u
#define QUORRA_ACT_SAY                1u
#define QUORRA_ACT_SCROLL_BY          2u
#define QUORRA_ACT_COPY               3u
#define QUORRA_ACT_FIND               4u
#define QUORRA_ACT_PANEL              5u
#define QUORRA_ACT_RESTRICTIONS       6u /* what the document in front may do put up: quorra_window_list_read */
#define QUORRA_ACT_NOTICES            7u
#define QUORRA_ACT_PRESENT            8u
#define QUORRA_ACT_PRINT              9u
#define QUORRA_ACT_ARCHIVE            10u
#define QUORRA_ACT_CHOOSE_ARCHIVE     11u
#define QUORRA_ACT_LEAVE_FULL_SCREEN  12u
#define QUORRA_ACT_NEXT_LAYOUT        13u
#define QUORRA_ACT_FIT_CONTROLS       14u
#define QUORRA_ACT_FREE_TEXT          15u
#define QUORRA_ACT_MEASURE            16u
#define QUORRA_ACT_ABORT_DRAWING      17u
#define QUORRA_ACT_NEXT_DOCUMENT      18u
#define QUORRA_ACT_CLOSE_DOCUMENT     19u
#define QUORRA_ACT_OPEN_DOCUMENT      20u
#define QUORRA_ACT_SEPARATIONS        21u
#define QUORRA_ACT_GUIDELINES         22u
#define QUORRA_ACT_TRUSTED_LISTS      23u
#define QUORRA_ACT_SIGNED_REVISION    24u
#define QUORRA_ACT_PREFERENCES        25u /* the caller's preferences dialogue */
#define QUORRA_ACT_FETCH_REVOCATION   26u /* each quorra_revocation_location, fetched and handed
                                             back with quorra_revocation_material */
#define QUORRA_ACT_SAVE_REVOCATION    27u /* quorra_save_revocation */
#define QUORRA_ACT_STOP_ARCHIVE       28u
#define QUORRA_ACT_ARRANGE            29u
#define QUORRA_ACT_DELETE_HELD        30u
#define QUORRA_ACT_ATTACH_TO_DOCUMENT 31u
#define QUORRA_ACT_ATTACH_TO_PAGE     32u
#define QUORRA_ACT_DETACH             33u
#define QUORRA_ACT_FIND_NEXT          34u
#define QUORRA_ACT_FIND_PREVIOUS      35u
#define QUORRA_ACT_SHOW_PANEL         36u /* `by` is the QUORRA_TAB_* */
#define QUORRA_ACT_LAYOUT             37u        /* `by` is Table 29's arrangement, counted in its order */
#define QUORRA_ACT_FIND_COMMAND       38u
#define QUORRA_ACT_SAVE_COPY          39u /* the caller's save dialogue, then quorra_window_save_copy */
#define QUORRA_ACT_SAID               40u /* the caller's list of what was said, quorra_notices_read */
#define QUORRA_ACT_GO_TO_PAGE         41u /* the keyboard into the field with the page's number */
#define QUORRA_ACT_SHOW_CHANGES       42u /* the panel in `by`, a QUORRA_TAB_*, the keyboard on its first quorra_panel_change row */
#define QUORRA_ACT_CLEAN_COPY         43u /* the list of what to leave out put up: quorra_window_list_read */
#define QUORRA_ACT_EARLIER_STATES     44u /* the list of a file's earlier states put up, by the same call */
#define QUORRA_ACT_LOCKED_COPY        45u /* the lines for a copy's password put up, by the same call */
#define QUORRA_ACT_UNLOCKED_COPY      46u /* what a copy without one means put up, by the same call */
#define QUORRA_ACT_OPEN_RECENT        47u /* the list of the last files put up, by the same call */
#define QUORRA_ACT_COPY_FOR_PEOPLE    49u /* whom a copy is for put up, step by step, by the same call */
#define QUORRA_ACT_MAKE_SMALLER       50u /* the dialogue of *Make Smaller* put up: quorra_window_smaller_open */
#define QUORRA_ACT_NEXT_ERRAND        48u /* what is next with the file that was written put up: quorra_window_list_read */
#define QUORRA_ACT_PAGE_RANGE         51u /* the line a range of pages is typed in put up, by the same call */
#define QUORRA_ACT_COUNT 52u

/* What quorra_menu_text reads of a row of the menus (ADR 11172). */
#define QUORRA_MENU_HEADING     0u
#define QUORRA_MENU_LABEL       1u
#define QUORRA_MENU_TIP         2u
#define QUORRA_MENU_SUBMENU     3u
#define QUORRA_MENU_SUBMENU_TIP 4u
#define QUORRA_MENU_CHORD       5u
#define QUORRA_MENU_PICTURE     6u
#define QUORRA_MENU_LARGE_PICTURE         7u
#define QUORRA_MENU_LINES                 8u
#define QUORRA_MENU_SUBMENU_PICTURE       9u
#define QUORRA_MENU_SUBMENU_LARGE_PICTURE 10u
#define QUORRA_MENU_SUBMENU_LINES         11u
/* The bits of a row's shape: a line above it, a tick it can wear, a button that shows its words, a
 * tool it takes up, which a double click keeps in the hand, and a button that can stand as on. */
#define QUORRA_MENU_LINE   1u
#define QUORRA_MENU_SWITCH 2u
#define QUORRA_MENU_WORDS  4u
#define QUORRA_MENU_TOOL   8u
#define QUORRA_MENU_HOLDS  16u
#define QUORRA_MENU_STEPS   32u /* its name in a menu and its tip say what it would do: quorra_window_menu_text */
/* The bits of its state: it can do nothing now, it wears its tick, a button for it is shown as on. */
#define QUORRA_MENU_DIMMED 1u
#define QUORRA_MENU_TICKED 2u
#define QUORRA_MENU_LIT    4u

/* The lists of buttons (ADR 11173): the row above the page, the bar of a task beneath it, what
 * stands behind that bar's *more*, and the window's foot. */
#define QUORRA_TOOLS_ROW    0u
#define QUORRA_TOOLS_BAR    1u
#define QUORRA_TOOLS_BEHIND 2u
#define QUORRA_TOOLS_FOOT   3u
/* What a place in a list holds: a command's button, a button that opens a submenu, the page's field,
 * the size's, the choice of the task, the tool in the hand, a line, room, the ribbon's *File*, its
 * tabs, and the field in which a command is looked for. */
#define QUORRA_PLACE_COMMAND 0u
#define QUORRA_PLACE_MENU    1u
#define QUORRA_PLACE_PAGE    2u
#define QUORRA_PLACE_SIZE    3u
#define QUORRA_PLACE_TASK    4u
#define QUORRA_PLACE_HAND    5u
#define QUORRA_PLACE_LINE    6u
#define QUORRA_PLACE_SPACE   7u
#define QUORRA_PLACE_FILE    8u
#define QUORRA_PLACE_TABS    9u
#define QUORRA_PLACE_SEARCH  10u
/* What quorra_tools_text reads. */
#define QUORRA_TOOLS_TEXT_PAGE_TIP   0u
#define QUORRA_TOOLS_TEXT_SIZE_TIP   1u
#define QUORRA_TOOLS_TEXT_TASK_TIP   2u
#define QUORRA_TOOLS_TEXT_TASK_NAME  3u
#define QUORRA_TOOLS_TEXT_TASK_MEANS 4u
#define QUORRA_TOOLS_TEXT_SIZE_NAME  5u
/* What quorra_window_tools_text reads: the page, what stands beside it, the size, and why what was
 * typed last into either field meant nothing. */
#define QUORRA_FIELD_PAGE    0u
#define QUORRA_FIELD_OF      1u
#define QUORRA_FIELD_SIZE    2u
#define QUORRA_FIELD_REFUSED 3u

/* The ribbon's lists (ADR 11204): the line of tabs, what its *File* opens, and of a group its large
 * pictures, its small ones, what its name opens, and all of it as one menu. */
#define QUORRA_RIBBON_LINE   0u
#define QUORRA_RIBBON_FILE   1u
#define QUORRA_RIBBON_LARGE  2u
#define QUORRA_RIBBON_SMALL  3u
#define QUORRA_RIBBON_BEHIND 4u
#define QUORRA_RIBBON_WHOLE  5u
/* What quorra_ribbon_text reads: a tab's name, its meaning and the letters that open it with Alt,
 * of which the first is the one to show, a group's name on one line and on the one or two it has
 * beneath a large picture, and the same three of *File*. */
#define QUORRA_RIBBON_TEXT_TAB_NAME    0u
#define QUORRA_RIBBON_TEXT_TAB_MEANS   1u
#define QUORRA_RIBBON_TEXT_TAB_LETTERS 2u
#define QUORRA_RIBBON_TEXT_GROUP_NAME  3u
#define QUORRA_RIBBON_TEXT_GROUP_LINES 4u
#define QUORRA_RIBBON_TEXT_FILE_NAME   5u
#define QUORRA_RIBBON_TEXT_FILE_MEANS  6u
#define QUORRA_RIBBON_TEXT_FILE_LETTERS 7u
/* The shape of a group: with large pictures, with small ones, as one button, or behind *more*. */
#define QUORRA_SHAPE_LARGE 0u
#define QUORRA_SHAPE_SMALL 1u
#define QUORRA_SHAPE_ONE   2u
#define QUORRA_SHAPE_MORE  3u
/* What a letter reaches: a command, a submenu's button, or what the group at a place opens. */
#define QUORRA_REACH_COMMAND 0u
#define QUORRA_REACH_MENU    1u
#define QUORRA_REACH_GROUP   2u
/* The steps the ribbon takes by itself: a tab pressed, one reached with an arrow or its letter, the
 * groups folded away or back, what stands over the page put away, and a window that goes on where the
 * one without a document stood. */
#define QUORRA_STEP_PRESS_TAB 0u
#define QUORRA_STEP_REACH_TAB 1u
#define QUORRA_STEP_FOLD      2u
#define QUORRA_STEP_PUT_AWAY  3u
#define QUORRA_STEP_BEGIN     4u

/* What quorra_commands_text reads (ADR 11205): what stands beneath a line's name, what an empty list
 * says, what stands in the empty field, and what the keys do. */
#define QUORRA_COMMANDS_BENEATH 0u
#define QUORRA_COMMANDS_NOTHING 1u
#define QUORRA_COMMANDS_PROMPT  2u
#define QUORRA_COMMANDS_KEYS    3u
/* How a menu under the pointer is asked for (ADR 11232): at a point of the page, with the keyboard at
 * what has the focus, at the tab of a document, or in a field whose control has a menu of its own, for
 * the lines to put beneath that one's; or in the list of pages, for the pages chosen there. */
#define QUORRA_ASKED_AT_POINT          0u
#define QUORRA_ASKED_WITH_THE_KEYBOARD 1u
#define QUORRA_ASKED_AT_TAB            2u
#define QUORRA_ASKED_IN_A_FIELD        3u
#define QUORRA_ASKED_IN_THE_PAGES      4u

/*
 * Which platform control a §12.7 field is — `viewer_host::ControlKind`, which is one variant per
 * control a toolkit has for the job rather than one per §12.7.5 type. `quorra_control_kind_name`
 * answers for any number, "unknown" for one this build does not define.
 *
 * NOT part of `quorra_abi_check`, deliberately: an event arrives whether or not the caller asked, so
 * its count has to be right before the first one turns up; a control kind is the answer to a call
 * the caller wrote. `quorra_control_kind_count()` is there for a caller that wants to check anyway.
 */
#define QUORRA_CONTROL_ENTRY      0u
#define QUORRA_CONTROL_CHECK      1u
#define QUORRA_CONTROL_RADIO      2u
#define QUORRA_CONTROL_PUSH       3u
#define QUORRA_CONTROL_COMBO      4u
#define QUORRA_CONTROL_LIST       5u
#define QUORRA_CONTROL_SIGNATURE  6u
#define QUORRA_CONTROL_UNSTATED   7u
#define QUORRA_CONTROL_KIND_COUNT 8u

/* What acting on a panel row does. `quorra_row_kind_name` answers for any number. */
#define QUORRA_ROW_ACTIVATE  0u
#define QUORRA_ROW_TOGGLE    1u
#define QUORRA_ROW_EXTRACT   2u
#define QUORRA_ROW_INERT     3u
/* The four of What I Changed, all for quorra_window_change (ADR 11322). */
#define QUORRA_ROW_SHOW_CHANGE  4u /* to where the change was made */
#define QUORRA_ROW_BACK_TO      5u /* everything after that line taken back, or up to it done again */
#define QUORRA_ROW_TAKE_OUT     6u /* that line taken out by itself */
#define QUORRA_ROW_COPY_CHANGES 7u /* the list written out: a QUORRA_OWED_CLIPBOARD record */
#define QUORRA_ROW_TYPE         8u /* a field of About: a line to type in, beginning with quorra_panel_name's words */
#define QUORRA_ROW_SAY          9u /* one thing to do about a field: an answer it offers, or its own words taken out */
#define QUORRA_ROW_SAVE_KNOWN   10u /* what the file is known by written beside it */
#define QUORRA_ROW_KIND_COUNT 11u

/*
 * Which string a `which` argument asks for. One argument rather than a function per string,
 * because they are the same two-call idiom over the same handle and index.
 *
 * QUALIFIED, SHOWN and PARTIAL name a field; LABEL and EXPORT name an option or a widget's state.
 * Asking for one of a kind the accessor does not carry answers QUORRA_WRONG_KIND.
 */
#define QUORRA_TEXT_QUALIFIED  0u
#define QUORRA_TEXT_SHOWN      1u
#define QUORRA_TEXT_PARTIAL    2u
#define QUORRA_TEXT_LABEL      3u
#define QUORRA_TEXT_EXPORT     4u

/* --------------------------------------------------------------------------------------------
 * The numbers the OTHER HALF OF THE QUERIES answers with (ADR 0576).
 *
 * `QUORRA_EVENT_KIND_COUNT` is the right instrument for a message that ARRIVES and no instrument
 * at all for a QUESTION. What counts the questions is a test on the library side that matches
 * exhaustively over `Query`, so a question added to the boundary fails to compile there rather
 * than leaving a caller with no symbol and no signal.
 * -------------------------------------------------------------------------------------------- */

/* Table 29's /PageMode: "how the document shall be displayed when opened". `quorra_opening` answers
 * this beside a QUORRA_LAYOUT_*, because §7.7.2 states the two entries separately and a window obeys
 * them separately. COUNTED, unlike the two-valued enumerations below: the table gained /UseOC in
 * PDF 1.5 and /UseAttachments in PDF 1.6. `quorra_page_mode_name` answers for any number. */
#define QUORRA_PAGE_MODE_USE_NONE         0u
#define QUORRA_PAGE_MODE_USE_OUTLINES     1u
#define QUORRA_PAGE_MODE_USE_THUMBS       2u
#define QUORRA_PAGE_MODE_FULL_SCREEN      3u
#define QUORRA_PAGE_MODE_USE_OC           4u
#define QUORRA_PAGE_MODE_USE_ATTACHMENTS  5u
#define QUORRA_PAGE_MODE_COUNT            6u

/*
 * §12.2's Table 147, as keys rather than as a struct or as nineteen symbols.
 *
 * A struct passed by value would put Table 147's SIZE in this ABI, so an entry added by a later
 * part of ISO 32000 would change a type every caller has already compiled — the one hazard
 * QUORRA_ABI_VERSION exists for, and this header has as few as it can. A key is a number:
 * an entry added later is a new constant beside `quorra_preference`, which every compiled caller
 * already links, and `quorra_preference_key_name` prints a key this build did not have.
 *
 * Every value answers as an int64_t: a boolean is 0 or 1, an enumerated name is its own QUORRA_*
 * number, and a count is itself. QUORRA_NO_ANSWER is the three entries Table 147 leaves genuinely
 * open — /Duplex, /PickTrayByPDFSize and /NumCopies — where the document states none, because "the
 * document says nothing" and "the document says the default" are different facts and only the
 * first leaves the choice to you. QUORRA_PREF_PRINT_PAGE_RANGE is a LIST and answers
 * QUORRA_WRONG_KIND: `quorra_preference_ranges` and `quorra_preference_range` read it.
 */
#define QUORRA_PREF_HIDE_TOOLBAR               0u  /* boolean */
#define QUORRA_PREF_HIDE_MENUBAR               1u  /* boolean */
#define QUORRA_PREF_HIDE_WINDOW_UI             2u  /* boolean */
#define QUORRA_PREF_FIT_WINDOW                 3u  /* boolean */
#define QUORRA_PREF_CENTER_WINDOW              4u  /* boolean */
#define QUORRA_PREF_DISPLAY_DOC_TITLE          5u  /* boolean */
#define QUORRA_PREF_NON_FULL_SCREEN_PAGE_MODE  6u  /* QUORRA_PAGE_MODE_* */
#define QUORRA_PREF_DIRECTION                  7u  /* QUORRA_DIRECTION_* */
#define QUORRA_PREF_VIEW_AREA                  8u  /* QUORRA_BOUNDARY_* */
#define QUORRA_PREF_VIEW_CLIP                  9u  /* QUORRA_BOUNDARY_* */
#define QUORRA_PREF_PRINT_AREA                10u  /* QUORRA_BOUNDARY_* */
#define QUORRA_PREF_PRINT_CLIP                11u  /* QUORRA_BOUNDARY_* */
#define QUORRA_PREF_PRINT_SCALING             12u  /* QUORRA_PRINT_SCALING_* */
#define QUORRA_PREF_DUPLEX                    13u  /* QUORRA_DUPLEX_*, optional */
#define QUORRA_PREF_PICK_TRAY_BY_PDF_SIZE     14u  /* boolean, optional */
#define QUORRA_PREF_NUM_COPIES                15u  /* a count, optional */
#define QUORRA_PREF_ENFORCE_PRINT_SCALING     16u  /* boolean */
#define QUORRA_PREF_PRINT_PAGE_RANGE          17u  /* a list — see quorra_preference_ranges */
#define QUORRA_PREF_KEY_COUNT                 18u

/* Table 147's /Direction, "[t]he predominant reading order for text". Two values and no _COUNT,
 * for QUORRA_ORDER_*'s reason: the entry states exactly these two names. */
#define QUORRA_DIRECTION_L2R  0u
#define QUORRA_DIRECTION_R2L  1u

/* Table 147's four page-boundary entries, as one of Table 31's five boxes. /CropBox is the
 * default of all four. */
#define QUORRA_BOUNDARY_MEDIA  0u
#define QUORRA_BOUNDARY_CROP   1u
#define QUORRA_BOUNDARY_BLEED  2u
#define QUORRA_BOUNDARY_TRIM   3u
#define QUORRA_BOUNDARY_ART    4u

/* Table 147's /PrintScaling and /Duplex. */
#define QUORRA_PRINT_SCALING_APP_DEFAULT  0u
#define QUORRA_PRINT_SCALING_NONE         1u
#define QUORRA_DUPLEX_SIMPLEX             0u
#define QUORRA_DUPLEX_FLIP_SHORT_EDGE     1u
#define QUORRA_DUPLEX_FLIP_LONG_EDGE      2u
/* No side: quorra_print_job_set_duplex's word for the document's own /Duplex, else the queue's. Valid
 * there and nowhere else, and no preference is answered with it (ADR 10549). */
#define QUORRA_DUPLEX_INHERIT             3u

/*
 * A page's readback counts, which `quorra_readback_count` answers and which are DELIBERATELY NOT
 * REPORTS. §9.10.2's, except the last, which is §9.7.5.1's.
 *
 * That clause's own closing sentence is "there is no way to determine what the character code
 * represents", so a code this route ends at is an answer the standard states rather than something
 * this program failed to do — and folding them into `quorra_report` would say the opposite. What
 * they are for is the thing a person needs: saying that a search found nothing on a page whose
 * text cannot be read, or that a copied selection is short.
 */
#define QUORRA_SHORTFALL_EMPTY_MAPPING         0u
#define QUORRA_SHORTFALL_INCOMPLETE_TO_UNICODE 1u
#define QUORRA_SHORTFALL_UNLISTED_NAME         2u
#define QUORRA_SHORTFALL_UNNAMED_CID           3u
#define QUORRA_SHORTFALL_UNADDRESSABLE_CID     4u
#define QUORRA_SHORTFALL_UNNAMED_GLYPH         5u
#define QUORRA_SHORTFALL_UNNAMED_TOTAL         6u  /* the six above, which is what a status bar shows */
#define QUORRA_SHORTFALL_WITHOUT_A_GLYPH       7u
#define QUORRA_SHORTFALL_BLANK_GLYPH           8u
#define QUORRA_SHORTFALL_UPRIGHT_VERTICAL_FORM 9u  /* §9.7.5.1's NOTE, not §9.10.2's: a mark made
                                                  * in the shape the substituted face had */
#define QUORRA_SHORTFALL_KIND_COUNT            10u

/* §12.3.4's two producer-side constraints, as bits `quorra_thumbnail_info` sets when the FILE breaks
 * one. Carried rather than enforced: such a file is wrong and its picture is still what the file
 * says, so the image is decoded either way. Zero is a conformant thumbnail. */
#define QUORRA_THUMBNAIL_COLOUR_SPACE_UNPERMITTED  1u
#define QUORRA_THUMBNAIL_SUBTYPE_UNPERMITTED       2u

/* Which of a §12.5.6.14 popup window's three strings `quorra_popup_text` answers. Table 166 makes
 * none of them required, and one the annotation does not state is an empty string. */
#define QUORRA_NOTE_TITLE     0u  /* §12.5.6.2's /T, "displayed in the title bar" */
#define QUORRA_NOTE_CONTENTS  1u  /* Table 166's /Contents */
#define QUORRA_NOTE_MODIFIED  2u  /* Table 166's /M, as the file spells it */

/* Chapter 27's text-align for a paragraph of Table 172's /RC, as quorra_rich_paragraph carries it.
 * NONE states none: start the paragraph at its own start edge, the right for one UAX #9 finds
 * reading right to left. */
#define QUORRA_RICH_ALIGN_NONE     0u
#define QUORRA_RICH_ALIGN_LEFT     1u
#define QUORRA_RICH_ALIGN_CENTRE   2u
#define QUORRA_RICH_ALIGN_RIGHT    3u
#define QUORRA_RICH_ALIGN_JUSTIFY  4u  /* and justify-all */

/* How the text after a tab stands at its stop, as quorra_rich_tab carries it (ADR 1667). */
#define QUORRA_RICH_TAB_LEFT     0u
#define QUORRA_RICH_TAB_CENTRE   1u
#define QUORRA_RICH_TAB_RIGHT    2u
#define QUORRA_RICH_TAB_DECIMAL  3u  /* the first full stop at the stop, the right edge without one */
#define QUORRA_RICH_TAB_AFTER    4u  /* the edge the text starts from */
#define QUORRA_RICH_TAB_BEFORE   5u  /* the edge it ends at */

/* What fills the room before a stated stop, as quorra_rich_leader carries it (ADR 1726): chapter 2's
 * Tab Leader Pattern. NONE is a stop with no leader or a blank one. */
#define QUORRA_RICH_LEADER_NONE     0u
#define QUORRA_RICH_LEADER_DOTS     1u  /* the run's own full stop, repeated */
#define QUORRA_RICH_LEADER_RULE     2u  /* a rule in the text's colour, centred on the baseline */
#define QUORRA_RICH_LEADER_CONTENT  3u  /* quorra_popup_rich_leader_text's characters, repeated */

/* How a rule leader is broken (double, groove and ridge are read as solid, which the chapter permits). */
#define QUORRA_RICH_RULE_SOLID   0u
#define QUORRA_RICH_RULE_DASHED  1u  /* a dash of two thicknesses every four */
#define QUORRA_RICH_RULE_DOTTED  2u  /* a square dot every two thicknesses */

/* Which of a §14.7 structure element's three strings `quorra_structure_text` answers. ROLE is
 * §14.7.4's /S AFTER §14.7.3's role map, which is a `shall` on us; mapping it onto YOUR platform's
 * vocabulary is a different mapping and is yours. */
#define QUORRA_ELEMENT_ROLE      0u
#define QUORRA_ELEMENT_NAME      1u
#define QUORRA_ELEMENT_LANGUAGE  2u

/* Which of an element's two rectangles `quorra_structure_box` answers. STATED is what the DOCUMENT
 * says the extent is; DRAWN is where this program drew the element's text. An element whose
 * content is a picture has the first and not the second. */
#define QUORRA_BOX_STATED  0u
#define QUORRA_BOX_DRAWN   1u

/* Table 384's /Scope: which of a table's axes a header cell describes. */
#define QUORRA_SCOPE_ROW     0u
#define QUORRA_SCOPE_COLUMN  1u
#define QUORRA_SCOPE_BOTH    2u

/* Table 380's /TextDecorationType as it reaches an element's own text, which
 * `quorra_structure_style` answers with. */
#define QUORRA_DECORATION_NONE          0u
#define QUORRA_DECORATION_UNDERLINE     1u  /* "A line below the text" */
#define QUORRA_DECORATION_OVERLINE      2u  /* "A line above the text" */
#define QUORRA_DECORATION_LINE_THROUGH  3u  /* "A line through the middle of the text" */

/* Whether that text sits raised or lowered off its line: Table 380's /TextPosition, or the sign of
 * /BaselineShift where no /TextPosition is nearer — the second a reading this program chose,
 * because the entry states a distance and not a meaning (ADR 2384). */
#define QUORRA_POSITION_NORMAL       0u
#define QUORRA_POSITION_SUPERSCRIPT  1u
#define QUORRA_POSITION_SUBSCRIPT    2u

/* Table 379's /TextAlign as a side of the page, which `quorra_structure_layout` answers with: the
 * start and end edges turned by Table 378's /WritingMode (ADR 3191). */
#define QUORRA_ALIGNMENT_NONE     0u
#define QUORRA_ALIGNMENT_LEFT     1u
#define QUORRA_ALIGNMENT_RIGHT    2u
#define QUORRA_ALIGNMENT_CENTER   3u
#define QUORRA_ALIGNMENT_JUSTIFY  4u

/* Which of this reader's bounds cut a page's structure, as `quorra_structure_cut` answers: zero is a
 * page read whole. Each is ours and not §14.7.2's, so a page with a bit set holds more than its
 * nodes say — TELL THE PERSON. RECOVERED is a recovery rather than a cut: the parent tree and the
 * /K chain disagree, and the page was read from the whole tree (ADR 8974). */
#define QUORRA_STRUCTURE_CUT_DEPTH       1u  /* an element 64 deep still had children */
#define QUORRA_STRUCTURE_CUT_NODES       2u  /* the page's tree stopped at 8192 elements */
#define QUORRA_STRUCTURE_CUT_CHILDREN    4u  /* an element's /K held more than was read */
#define QUORRA_STRUCTURE_CUT_PAGE_ROUTE  8u  /* a route from the page to its elements, cut */
#define QUORRA_STRUCTURE_CUT_RECOVERED  16u  /* read from the whole tree: the two chains disagree */
#define QUORRA_STRUCTURE_CUT_OPTIONS    32u  /* the page's choice fields: options past 65536 left out */
#define QUORRA_STRUCTURE_CUT_TABLE_ROWS 64u  /* a long table's later cells state no row or column */
#define QUORRA_STRUCTURE_CUT_FIELD_TEXT 128u /* the page's fields: text past 1048576 bytes left out */
#define QUORRA_STRUCTURE_CUT_CELL_HEADERS 256u /* table cells after 131072 headers name none */
#define QUORRA_STRUCTURE_CUT_STATED_TEXT 512u /* descriptions, titles, languages past 8388608 bytes */

/* Which order quorra_structure_drawn's text is in. NONE is a page its structure reaches, a page not
 * yet read, or one that drew no text; PAGE_CONTENT is §14.8.2.5.1's order of the content stream;
 * ARTICLE_THREADS is §12.4.3's beads on the page thread by thread, then what no bead covers. */
#define QUORRA_DRAWN_NONE             0
#define QUORRA_DRAWN_PAGE_CONTENT     1
#define QUORRA_DRAWN_ARTICLE_THREADS  2

/* Table 153's /View: how §12.3.5's collection is first presented. HIDDEN is the one value that is
 * load-bearing rather than a preference — §7.6.7's unencrypted wrapper requires it, because the
 * wrapper's own page says the payload is encrypted and a file browser over it would hide that. */
#define QUORRA_COLLECTION_DETAILS    0u
#define QUORRA_COLLECTION_TILE       1u
#define QUORRA_COLLECTION_HIDDEN     2u
#define QUORRA_COLLECTION_NAVIGATOR  3u

/* §12.3.5.1's four outcomes for /D, RESOLVED against the /EmbeddedFiles tree — the tree is the
 * document's, so turning a byte string into one of these is not yours to do. EMBEDDED is the only
 * one that names a file, and `quorra_collection_initial` answers its key beside the number. */
#define QUORRA_INITIAL_CONTAINER   0u
#define QUORRA_INITIAL_EMBEDDED    1u
#define QUORRA_INITIAL_FIRST_FILE  2u
#define QUORRA_INITIAL_EMPTY       3u

/* Table 155's /Subtype. The first three "identify the types of fields in the collection item …
 * dictionary" and the rest "identify the types of file-related fields" — which is what
 * `quorra_collection_column`'s `in_the_item` says, so you do not have to derive it from the number.
 * OTHER is a subtype this standard does not define, and QUORRA_COLUMN_SUBTYPE is its name. */
#define QUORRA_COLLECTION_FIELD_TEXT             0u
#define QUORRA_COLLECTION_FIELD_DATE             1u
#define QUORRA_COLLECTION_FIELD_NUMBER           2u
#define QUORRA_COLLECTION_FIELD_FILE_NAME        3u
#define QUORRA_COLLECTION_FIELD_DESCRIPTION      4u
#define QUORRA_COLLECTION_FIELD_MODIFICATION_DATE 5u
#define QUORRA_COLLECTION_FIELD_CREATION_DATE    6u
#define QUORRA_COLLECTION_FIELD_SIZE             7u
#define QUORRA_COLLECTION_FIELD_COMPRESSED_SIZE  8u
#define QUORRA_COLLECTION_FIELD_OTHER            9u

/* Which of a collection column's three strings `quorra_collection_column_text` answers, and the two
 * booleans `quorra_collection_column` packs into its flag word. */
#define QUORRA_COLUMN_NAME      0u  /* Table 155's /N, shown to a person */
#define QUORRA_COLUMN_KEY       1u  /* the /Schema key §7.11.6's item addresses values by */
#define QUORRA_COLUMN_SUBTYPE   2u  /* Table 155's /Subtype as the file spells it */
#define QUORRA_COLUMN_VISIBLE   1u  /* Table 155's /V, "[t]he initial visibility of the field" */
#define QUORRA_COLUMN_EDITABLE  2u  /* Table 155's /E */

/* Table 160's named layouts, which §12.3.6's navigator presents a collection with. The whole list
 * crosses rather than one selection, because the clause's rule is "the first one it is capable of
 * displaying" and what this caller can display is the caller's own fact. CUSTOM carries the name
 * the file wrote; the seven the table defines carry none, their number being the name (ADR 1168). */
#define QUORRA_NAVIGATOR_DETAILS    0u
#define QUORRA_NAVIGATOR_TILE       1u
#define QUORRA_NAVIGATOR_HIDDEN     2u
#define QUORRA_NAVIGATOR_FILM_STRIP 3u
#define QUORRA_NAVIGATOR_FREE_FORM  4u
#define QUORRA_NAVIGATOR_LINEAR     5u
#define QUORRA_NAVIGATOR_TREE       6u
#define QUORRA_NAVIGATOR_CUSTOM     7u

/* Which of a §12.3.5.2 folder's two strings `quorra_collection_folder_text` answers. */
#define QUORRA_FOLDER_NAME         0u
#define QUORRA_FOLDER_DESCRIPTION  1u

/*
 * `quorra_field_control`'s flags: one bit per boolean Tables 227, 229, 231 and 233 state.
 *
 * A word rather than a field apiece, because sixteen accessors would be sixteen symbols saying one
 * thing and a struct passed by value is the one change this ABI cannot make cheaply. A bit added
 * later is a bit an old caller does not read, which costs it nothing.
 */
#define QUORRA_FIELD_READ_ONLY            1u  /* Table 227 bit 1 */
#define QUORRA_FIELD_REQUIRED             2u  /* Table 227 bit 2 */
#define QUORRA_FIELD_NO_EXPORT            4u  /* Table 227 bit 3 */
#define QUORRA_FIELD_MULTILINE            8u  /* Table 231 bit 13 */
#define QUORRA_FIELD_PASSWORD            16u  /* Table 231 bit 14 */
#define QUORRA_FIELD_FILE_SELECT         32u  /* Table 231 bit 21 */
#define QUORRA_FIELD_DO_NOT_SPELL_CHECK  64u  /* Table 231 bit 23, Table 233 bit 23 */
#define QUORRA_FIELD_DO_NOT_SCROLL      128u  /* Table 231 bit 24 */
#define QUORRA_FIELD_COMB               256u  /* Table 231 bit 25 */
#define QUORRA_FIELD_RICH_TEXT          512u  /* Table 231 bit 26 */
#define QUORRA_FIELD_NO_TOGGLE_TO_OFF  1024u  /* Table 229 bit 15 */
#define QUORRA_FIELD_RADIOS_IN_UNISON  2048u  /* Table 229 bit 26 */
#define QUORRA_FIELD_ON                4096u  /* §12.7.5.2: the field is in its on state */
#define QUORRA_FIELD_EDITABLE          8192u  /* Table 233 bit 19 */
#define QUORRA_FIELD_MULTI_SELECT     16384u  /* Table 233 bit 22 */
#define QUORRA_FIELD_COMMIT_ON_SEL    32768u  /* Table 233 bit 27 */
#define QUORRA_FIELD_OBSCURED         65536u  /* the value is bit 14's echo, not the characters */
#define QUORRA_FIELD_MAX_LEN         131072u  /* Table 232: the field states a /MaxLen, 0 among them */
/* The person's last change to the field waits for a page's read, so the values read here, a widget's
 * `on` among them, are from before it (ADR 10263). Move the control and write nothing into it: what it
 * shows is the newer. Written back, the older value would lose the letters typed since, and a click
 * made from it would be the last one again. QUORRA_OWED_CONTROLS says when to read again. Of
 * quorra_window_fields_read's fields only. */
#define QUORRA_FIELD_CHANGE_WAITS    262144u

/* Table 164's `/Dm` and `/M`, which `quorra_event_transition` answers with. */
#define QUORRA_DIMENSION_HORIZONTAL  0u
#define QUORRA_DIMENSION_VERTICAL    1u
#define QUORRA_MOTION_INWARD         0u
#define QUORRA_MOTION_OUTWARD        1u

/* Which page `quorra_go_to_page` means. INDEX and RELATIVE read the argument; the rest ignore it. */
#define QUORRA_PAGE_INDEX     0u
#define QUORRA_PAGE_FIRST     1u
#define QUORRA_PAGE_LAST      2u
#define QUORRA_PAGE_NEXT      3u
#define QUORRA_PAGE_PREVIOUS  4u
#define QUORRA_PAGE_RELATIVE  5u

/* How large the page is drawn. SCALE reads the argument; the rest ignore it. */
#define QUORRA_ZOOM_FIT_PAGE    0u
#define QUORRA_ZOOM_FIT_WIDTH   1u
#define QUORRA_ZOOM_FIT_HEIGHT  2u
#define QUORRA_ZOOM_SCALE       3u
#define QUORRA_ZOOM_IN          4u
#define QUORRA_ZOOM_OUT         5u

/*
 * The pixel layout of a frame. One value, and it is a number rather than an assumption because
 * `pdf_render::RasterFormat` stopped being `#[non_exhaustive]` in ADR 0247 so that a second layout
 * would fail to compile in every consumer — a C caller being the consumer that could not.
 */
#define QUORRA_FORMAT_RGBA8 0u

/* ------------------------------------------------------------------------------------------- */
/* Opaque handles. Each is released with its own `_free`.                                        */
/* ------------------------------------------------------------------------------------------- */

typedef struct quorra_viewer quorra_viewer;
typedef struct quorra_events quorra_events;
typedef struct quorra_render_request quorra_render_request;
typedef struct quorra_raster quorra_raster;
typedef struct quorra_outline quorra_outline;
/* §8.11.4.3's layers and §7.11.4's files. One handle for both, because they differ only in what
 * acting on a row does — which `quorra_panel_action` says. The outline keeps its own three
 * accessors because a C entry point cannot change shape once it is compiled against. */
typedef struct quorra_panel quorra_panel;
/* §12.7's fields on the page being shown. */
typedef struct quorra_fields quorra_fields;
/* A list of quadrilaterals in device pixels: a selection, a field's selection. */
typedef struct quorra_quads quorra_quads;
/* Every occurrence of a search term on the page being shown. A LIST OF LISTS: one occurrence is
 * several quadrilaterals, because a term wrapped across a line is merged per run of a line — so
 * "next match" is an index into this and never the next shape. `quorra_matches_quads` hands each
 * occurrence over as a quorra_quads you free. */
typedef struct quorra_matches quorra_matches;
/* §12.3.4's miniature for ONE page, decoded. There is deliberately no list-valued form of this:
 * the clause's NOTE says thumbnails "are not required, and can be included for some pages and not
 * for others", Table 29's /PageMode /UseThumbs opens that panel AS THE DOCUMENT OPENS, and a
 * thousand-page document stating one per page would decode a thousand images to draw eight. Ask
 * for the rows you are about to draw. */
typedef struct quorra_thumbnail quorra_thumbnail;
/* §12.5.6.14's open popup windows. The one annotation subtype whose picture is NOT the page's:
 * the clause makes a popup "a window … for entry and editing" with "no appearance stream", so you
 * draw it as chrome in your platform's own window furniture. */
typedef struct quorra_popups quorra_popups;
/* §14.7's logical structure, ONE TREE PER PAGE the arrangement is showing. Two indices, and the
 * standard is why: §14.7.5.2's marked-content identifier is unique "within its content stream"
 * and §14.7.5.4 keys the route in from that page's /StructParents, so two pages' trees share no
 * numbering and there is no order between them to renumber by. Every index a node carries — its
 * parent, its header cells — is into THAT PAGE's list. */
typedef struct quorra_structure quorra_structure;
/* §12.3.5's portable collection: Table 153's view, §12.3.5.1's resolved initial document, Table
 * 155's columns in /O order and §12.3.5.2's folder tree. The files themselves are
 * `quorra_attachments_read`'s, and `quorra_collection_folder_of` is what puts one inside the other. */
typedef struct quorra_collection quorra_collection;
/* What a document reads after page one — §12.3.3's outline and §7.7.3's page tree — and what that
 * read. Both may be MOVED to another thread: quorra_preparation_run touches only the immutable
 * file, never the viewer (ADR 1553). */
typedef struct quorra_preparation quorra_preparation;
typedef struct quorra_prepared quorra_prepared;

/* ------------------------------------------------------------------------------------------- */
/* The structs passed by value.                                                                  */
/* ------------------------------------------------------------------------------------------- */

/* Where a page sits on the screen and how large it is drawn. */
typedef struct quorra_geometry {
    float    page_width;   /* the page's extent in user space units, after §7.7.3.3's /Rotate */
    float    page_height;
    float    scale;        /* device pixels per user space unit: zoom and display scale together */
    uint32_t width;        /* the rasterised page, in device pixels */
    uint32_t height;
    float    origin_x;     /* where the raster's top-left corner sits in the viewport */
    float    origin_y;
} quorra_geometry;

/*
 * What the viewer is holding, without the pixels. Ask this, size a buffer, then copy.
 *
 * `quorra_frame` and not `quorra_frame_info`: C puts a struct tag and a function in one namespace, so
 * the obvious name collides with `quorra_frame_info()` below. Found by compiling this header.
 */
typedef struct quorra_frame {
    size_t   page;         /* zero-based */
    uint32_t width;
    uint32_t height;
    uint32_t format;       /* QUORRA_FORMAT_RGBA8 */
    size_t   bytes;        /* exactly what quorra_frame_copy writes */
    float    origin_x;
    float    origin_y;
} quorra_frame;

/*
 * Where the reader is looking: the page, the magnification and the scroll, together.
 *
 * READ ONE, HAND IT BACK. `quorra_view` answers with one and `quorra_set_view` takes it, and that is
 * the whole point of the type: the commands that make a view are relative and the viewer clamps
 * them, so a caller that issued every one of them still cannot say where the reader ended up.
 * Composing one from numbers of your own is a guess about where that clamp would have left them.
 */
typedef struct quorra_viewing {
    size_t page;           /* zero-based */
    uint32_t zoom;         /* QUORRA_ZOOM_* */
    float    scale;        /* logical pixels per user space unit, for QUORRA_ZOOM_SCALE only */
    float    scroll_x;     /* device pixels; positive has moved the content up and left */
    float    scroll_y;
    uint32_t turned;       /* the view turned clockwise, in degrees: 0, 90, 180 or 270 (ADR 11273) */
} quorra_viewing;

/* A paragraph's tab stops (ADR 1667): how many it states, and its tab-interval where it states one.
 * A '\t' in a run's characters advances to the next stop past the cursor — a stated one, then a
 * default one every interval beyond the last stated, aligned QUORRA_RICH_TAB_AFTER — and by NOTHING
 * where no stop lies past it: chapter 27 sets no stop where nothing states one. Positions are from
 * the paragraph's left margin and resolve as a run's lengths do; sort them once resolved. */
typedef struct quorra_rich_tabs {
    size_t stops;             /* stated stops, quorra_popup_rich_tab reads each */
    bool   has_interval;
    float  interval_per_base;
    float  interval_points;
} quorra_rich_tabs;

/* One stated stop: how the text after the tab stands at it (QUORRA_RICH_TAB_*; AFTER and BEFORE
 * are the edges the text starts from and ends at, which turn with the paragraph's direction), and
 * where it is. */
typedef struct quorra_rich_tab {
    uint32_t align;
    float    at_per_base;
    float    at_points;
} quorra_rich_tab;

/* A stated stop's leader (ADR 1726), in the units the stop's position crosses in. A rule with no
 * thickness takes your underline's; a leader with no width repeats at the pattern's own width as you
 * set it. Paint it over your own line from the tab's extent there, as the two toolkit windows do,
 * whole repetitions only, on quorra_leader_cycles' grid; quorra_rule_pieces breaks a rule. */
typedef struct quorra_rich_leader {
    uint32_t pattern;     /* QUORRA_RICH_LEADER_* */
    uint32_t rule_style;  /* QUORRA_RICH_RULE_*, for a rule */
    bool     has_thickness;
    float    thickness_per_base;
    float    thickness_points;
    bool     has_width;
    float    width_per_base;
    float    width_points;
} quorra_rich_leader;

/* One paragraph of a popup's rich note (ADR 1655). Its pieces are its list tag first, where
 * `has_tag` says it has one, then its runs; quorra_popup_rich_run reads each. */
typedef struct quorra_rich_paragraph {
    uint32_t align;    /* QUORRA_RICH_ALIGN_* */
    uint16_t level;    /* how many lists it is nested in, one indent each */
    bool     has_tag;  /* piece 0 is the item's number or bullet */
    size_t   pieces;
} quorra_rich_paragraph;

/* One run of a rich paragraph: what the note's producer specified about its characters, read by
 * the same walk every window of this program takes (ADR 1655). Its characters and its family names
 * are read beside it with the two-call idiom.
 *
 * LENGTHS ARE YOURS TO RESOLVE. §12.5.6.4 gives the window's text size to the processor, so each
 * length is so many of YOUR base size plus so many points:
 *     em      = size_per_base  * base + size_points  * points
 *     rise    = rise_per_base  * base + rise_points  * points           (negative is lowered)
 *     spacing = spacing_per_base * base + spacing_points * points
 *               + spacing_of_space * (a space's width in the face you set the run in) * em
 * Chapter 27's percentage spacing is of a space in a face only you pick, so it crosses as a share.
 * This program holds an em between half and three times the base and a rise and a spacing within
 * the run's own em; the bounds are a choice (ADR 1642), and yours to make again. Each glyph's
 * advance is (width * em + spacing) * horizontal_scale; its height is em * vertical_scale. */
typedef struct quorra_rich_run {
    bool    tag;          /* a list item's generated tag rather than the note's characters */
    bool    bold;
    bool    italic;
    bool    has_colour;   /* colour is stated; your window's text colour where not */
    float   colour[3];    /* sRGB, 0 to 1 */
    float   size_per_base;
    float   size_points;
    float   rise_per_base;
    float   rise_points;
    float   spacing_per_base;
    float   spacing_points;
    float   spacing_of_space;
    float   horizontal_scale;  /* xfa-font-horizontal-scale, a factor */
    float   vertical_scale;    /* xfa-font-vertical-scale */
    uint8_t underlines;        /* 0, 1 or 2 */
    bool    underline_by_word;
    bool    line_through;
    size_t  families;          /* font-family's search path, nearest first */
} quorra_rich_run;

/* ------------------------------------------------------------------------------------------- */
/* The identity of the ABI.                                                                      */
/* ------------------------------------------------------------------------------------------- */

uint32_t quorra_abi_version(void);
uint32_t quorra_event_kind_count(void);

/*
 * Whether this library agrees with the header the caller compiled against. Pass QUORRA_ABI_VERSION
 * and QUORRA_EVENT_KIND_COUNT. QUORRA_NUMBER_OUT_OF_RANGE means a number moved.
 */
int32_t quorra_abi_check(uint32_t version, uint32_t event_kinds);

/* One sentence about a status, and the name of an event kind. Static; never freed. */
const char *quorra_status_message(int32_t status);
const char *quorra_event_kind_name(uint32_t kind);

/* The same pair for the two enumerations this library answers with but does not push. */
uint32_t    quorra_control_kind_count(void);
const char *quorra_control_kind_name(uint32_t kind);
uint32_t    quorra_row_kind_count(void);
const char *quorra_row_kind_name(uint32_t kind);

/* ------------------------------------------------------------------------------------------- */
/* The viewer.                                                                                   */
/* ------------------------------------------------------------------------------------------- */

/* `scale` is device pixels per logical pixel: 1.0f ordinarily, 2.0f on a doubled display. One that is
 * not finite and positive is taken as 1.0f, for there is no status here to refuse it with. */
quorra_viewer *quorra_viewer_new(uint32_t width, uint32_t height, float scale);
void quorra_viewer_free(quorra_viewer *viewer);

/* Who reads the documents (ADRs 11806, 11807, 11808). quorra_viewer_new's are read in this process. A
 * viewer over workers has each read by a program of its own, pdf-view-worker, which the system keeps
 * from files and network, and whose end is not this program's.
 *
 * quorra_workers_in says where this library's worker programs are, for the whole process: in `folder` and
 * nowhere else, or beside this program where folder is null, which is also so before the first call.
 * QUORRA_NO_WORKER where pdf-view-worker is not in it, and then nothing has changed. Call it before
 * the first document is opened.
 *
 * quorra_viewer_new_confined is QUORRA_NO_WORKER where the worker is missing: nothing is ever read in
 * this process instead. `machine_faces` lends the workers this machine's fonts for those a document does
 * not carry, as open files and never as paths; without it such words are drawn in a built-in face.
 *
 * A worker answers after a while. Each command waits up to `wait_ms` milliseconds for what comes of it,
 * and hands over the events heard by then. A caller with no loop gives it a long wait, and has what it
 * would have of a viewer in its own process; one with a window gives 0, and calls quorra_viewer_hear from
 * its loop for as long as quorra_viewer_waits says so. No worker ever calls the caller.
 *
 * A question the worker has still to answer is QUORRA_NOT_YET, which QUORRA_NO_ANSWER is not: that is an
 * answer. Asked once, it is on its way: hear, and ask again. What is drawn (the frames, and what the
 * calls on a window and a viewer alike read) is answered as it was heard last until there is a newer
 * answer. A count that is a return value is 0 until it was heard. QUORRA_WORKER_ENDED is for good: close
 * the document. */
int32_t quorra_workers_in(const char *folder);
int32_t quorra_viewer_new_confined(uint32_t width, uint32_t height, float scale, bool machine_faces,
                                   uint32_t wait_ms, quorra_viewer **viewer);
/* What was said since the last call, waiting up to `wait_ms` for everything to be answered; `events` may
 * be null. An empty batch at once of a viewer that reads in this process. */
int32_t quorra_viewer_hear(quorra_viewer *viewer, uint32_t wait_ms, quorra_events **events);
int32_t quorra_viewer_waits(const quorra_viewer *viewer, bool *waits);
/* One line saying what confines the reading of the document in front, and what does not.
 * QUORRA_NO_ANSWER before one is opened, QUORRA_NOT_YET until its worker runs. */
int32_t quorra_viewer_confinement(const quorra_viewer *viewer, char *out, size_t cap, size_t *needed);

/* ------------------------------------------------------------------------------------------- */
/* Commands. One function each: a union's size is part of an ABI and a symbol is not.             */
/* ------------------------------------------------------------------------------------------- */

/*
 * Opens a document. The bytes are copied, so the caller may free them at once. `password` is
 * §7.6.4.1's and `fragment` is Annex O's; either may be NULL.
 */
int32_t quorra_open(quorra_viewer *viewer, uint64_t document, const uint8_t *bytes, size_t len,
                  const char *password, const char *fragment, quorra_events **events);
int32_t quorra_close(quorra_viewer *viewer, uint64_t document, quorra_events **events);
int32_t quorra_focus(quorra_viewer *viewer, uint64_t document, quorra_events **events);

/* Width and height are DEVICE pixels: a page is rasterised at the resolution it is shown at. */
int32_t quorra_resize(quorra_viewer *viewer, uint32_t width, uint32_t height, float scale,
                    quorra_events **events);

int32_t quorra_go_to_page(quorra_viewer *viewer, uint32_t target, int64_t argument,
                        quorra_events **events);
int32_t quorra_zoom(quorra_viewer *viewer, uint32_t zoom, float scale, quorra_events **events);

/* Positive `dy` moves the content up, which is what a wheel scrolling down does. */
int32_t quorra_scroll(quorra_viewer *viewer, float dx, float dy, quorra_events **events);

/* Puts the reader back where `quorra_view` said they were. QUORRA_WRONG_KIND for a `zoom` this
 * build does not define, QUORRA_NUMBER_OUT_OF_RANGE for a scroll that is not finite, or for such a
 * `scale` under QUORRA_ZOOM_SCALE, or for a `turned` that is no quarter turn, and the view is then as
 * it was (ADR 10549). */
int32_t quorra_set_view(quorra_viewer *viewer, quorra_viewing view, quorra_events **events);

/*
 * Annex O's `search`, and a find bar's next/previous. `needle` is NUL-terminated UTF-8.
 *
 * ONE PAGE PER STEP: quorra_find_start takes the first, then pump quorra_find_continue until
 * quorra_event_searched reports `remaining` of zero. A sweep of ISO 32000-2's own 1023 pages is
 * 5.84 s, and this library does not block your event loop for it.
 */
int32_t quorra_find_start(quorra_viewer *viewer, const char *needle, int32_t backward,
                        quorra_events **events);
int32_t quorra_find_continue(quorra_viewer *viewer, quorra_events **events);
int32_t quorra_find_stop(quorra_viewer *viewer, quorra_events **events);

/* §12.3.3: activates an object shown outside the page — an outline row — or a widget on it that no
 * pointer pressed: a push button's key or your own control's click.
 *
 * A WIDGET IS PRESSED AND RELEASED (ADR 10108), so it does all a click on it does. The widget that
 * had the focus commits what was typed there and loses it, which is a step of its own to undo; then
 * Table 197's /E, /D, /Fo, /A or /U, and /X run, the first and the last only where the pointer is
 * not over it already; and the widget has the focus. A widget that is hidden or read-only does
 * nothing, and a QUORRA_EVENT_REPORTED says which field and why. A check box or a radio button
 * gets no value from this: set it first, and where that asked the reader, or was refused, what
 * turning the box does waits for the answer, or is not done, with it (ADR 10147). */
int32_t quorra_activate(quorra_viewer *viewer, uint32_t number, uint16_t generation,
                      quorra_events **events);

/* Both handles are CONSUMED on QUORRA_OK. A stale token is dropped by the viewer, never drawn. */
int32_t quorra_render_ready_raster(quorra_viewer *viewer, quorra_render_request *request,
                                 quorra_raster *raster, quorra_events **events);
/* The request is CONSUMED on QUORRA_OK. `why` may be NULL. */
int32_t quorra_render_ready_failed(quorra_viewer *viewer, quorra_render_request *request,
                                 const char *why, quorra_events **events);

/*
 * §12.5.5: the pointer, in device pixels from the viewport's top-left corner. `action` is one of
 * QUORRA_POINTER_*. One button, because that is all the clause assumes — "the term mouse denotes a
 * generic pointing device … [with] at least one button".
 */
int32_t quorra_pointer(quorra_viewer *viewer, float x, float y, uint32_t action,
                     quorra_events **events);
/* Select everything the page reads back as, or nothing. QUORRA_SELECT_*. */
int32_t quorra_select(quorra_viewer *viewer, uint32_t what, quorra_events **events);
/* §12.5.1's tab key. The order is the document's (Table 31's /Tabs); the key is yours. */
int32_t quorra_focused(quorra_viewer *viewer, uint32_t direction, quorra_events **events);

/* §12.7.4: the four edits. A name and not a widget: a field's value belongs to the field. */
int32_t quorra_set_field_text(quorra_viewer *viewer, const char *field, const char *text,
                            quorra_events **events);
/* §12.7.5.4: which of Table 234's options are selected, as indices into /Opt. */
int32_t quorra_set_field_options(quorra_viewer *viewer, const char *field, const size_t *options,
                               size_t count, quorra_events **events);
/* §12.7.6.3's "its V entry shall be removed" — not the same state as never having touched it. */
int32_t quorra_clear_field(quorra_viewer *viewer, const char *field, quorra_events **events);
/* §12.5.6.10: mark up WHAT IS SELECTED. Nothing happens where nothing is. Colour in DeviceRGB. */
int32_t quorra_markup(quorra_viewer *viewer, uint32_t kind, float red, float green, float blue,
                    quorra_events **events);
/* §12.5.6.6: a free text annotation over a rectangle DRAWN — that subtype has no text under it. */
int32_t quorra_free_text(quorra_viewer *viewer, float from_x, float from_y, float to_x, float to_y,
                       float red, float green, float blue, quorra_events **events);
/* §12.5.6.6: what a free text annotation says, the file's own or one added since: the object
 * quorra_free_text_at names. */
int32_t quorra_set_free_text(quorra_viewer *viewer, uint32_t number, uint16_t generation,
                           const char *text, quorra_events **events);
/* §12.5.6.4: what a text note says, as a person typing into its window does; the note is the one
 * quorra_popup_note names, the icon appearance is kept and a save writes /Contents (ADR 1726). */
int32_t quorra_set_note_text(quorra_viewer *viewer, uint32_t number, uint16_t generation,
                           const char *text, quorra_events **events);
/* §7.11.4: put a file into the document (QUORRA_ATTACH_*; x,y are the page point under PAGE), or
 * take one out by the /EmbeddedFiles key quorra_panel_name answered with. Both are edits: undone
 * by quorra_undo, written by quorra_save, and answered by the policy like every other edit. */
int32_t quorra_attach(quorra_viewer *viewer, const uint8_t *bytes, size_t len, const char *name,
                    const char *description, const char *mime, uint32_t home, float x, float y,
                    quorra_events **events);
int32_t quorra_detach(quorra_viewer *viewer, const char *name, quorra_events **events);
/* The answer to a QUORRA_EVENT_ASKING, for the document the event named.
 *
 * A document id outlives the file under it: a link may put another file in its place, and an id may
 * be closed and used again. So an answer says which question it is to: read its number off the event
 * with quorra_event_question and pass it to quorra_answering just before quorra_answer,
 * quorra_answer_scripts, quorra_answer_script, quorra_supply or quorra_respond (to an import). An
 * answer whose question went with its file does nothing, and a QUORRA_EVENT_REPORTED says so.
 *
 * An answer given without a number is to the document's oldest question of its kind. Once a file has
 * gone from under the id with such a question unanswered, no yes says which file it was given to, so
 * every later answer of that kind for that id without a number is refused the same way (ADR 9837). */
int32_t quorra_answering(quorra_viewer *viewer, uint64_t question);
int32_t quorra_answer(quorra_viewer *viewer, uint64_t document, bool proceed, quorra_events **events);
int32_t quorra_undo(quorra_viewer *viewer, quorra_events **events);
int32_t quorra_redo(quorra_viewer *viewer, quorra_events **events);

/* §7.5.6's incremental update, and §7.11.4's embedded file. Both answer with bytes on an event. */
int32_t quorra_save(quorra_viewer *viewer, quorra_events **events);
/* A save that also writes what quorra_revocation_material handed in into the focused document's
 * §12.8.4.3 security store, its bytes on a QUORRA_EVENT_SAVED; every save after one that was
 * written writes the store too. QUORRA_ACT_SAVE_REVOCATION's function (ADRs 4215, 9202). */
int32_t quorra_save_revocation(quorra_viewer *viewer, quorra_events **events);
/* The caller's word that the bytes of a save are on disk: quorra_dirty stays true after a save until
 * one of these is called, and a caller whose write failed calls neither (ADR 8415).
 *
 * quorra_written_save names the save, by the number quorra_event_save read off the SAVED, APPENDED
 * or FRESH_COPY that handed its bytes over. The document is then unsaved where it changed after
 * those bytes were made, whatever was saved since; a number of no save that waits does nothing.
 * quorra_written is about the LAST save handed over for the document, so it is right for a caller
 * that writes each save before it asks for the next, and for no other: with two on their way, the
 * first one's word would call the second one's work written, and a disk that is full by then would
 * lose it without a question. Two new functions beside it, so QUORRA_ABI_VERSION did not move
 * (ADR 10548). */
int32_t quorra_written(quorra_viewer *viewer, uint64_t document, quorra_events **events);
int32_t quorra_written_save(quorra_viewer *viewer, uint64_t document, uint64_t save,
                            quorra_events **events);
/* The whole copy a QUORRA_EVENT_FRESH_COPY_OFFERED offers, on a
 * QUORRA_EVENT_FRESH_COPY: encrypted afresh under the document's own handler (ADR 4219), not
 * encrypted where the document is not (ADR 10241), or at revision 6, AES-256,
 * under the user and owner passwords typed for it (ADR 4331). The copy is of the document the
 * last offer named, whichever is focused now, and nothing is written with no offer standing
 * (ADR 8417). */
int32_t quorra_save_fresh_copy(quorra_viewer *viewer, quorra_events **events);
int32_t quorra_save_fresh_copy_revision6(quorra_viewer *viewer, const char *user, const char *owner,
                                         quorra_events **events);
int32_t quorra_extract(quorra_viewer *viewer, const char *name, quorra_events **events);
/* What the document says about *itself* — §12.8's signatures above all — on a QUORRA_EVENT_REPORTED
 * with no page. Ask once the reader has their page: it digests the signed part of the file. */
int32_t quorra_document_report(quorra_viewer *viewer, quorra_events **events);
/* The first frame is on the screen: the document's open sequence runs, once (ADR 1602). Call it
 * beside quorra_document_report. */
int32_t quorra_presented(quorra_viewer *viewer, quorra_events **events);
/* The answer to a QUORRA_EVENT_NEEDS_FILE. A NULL `bytes` is a refusal, which is a fair answer.
 *
 * The file supplied may itself want §7.6.4.1's password. A QUORRA_EVENT_PASSWORD_REQUIRED then
 * follows, and quorra_event_document names the id it is about: the name quorra_beside held out, or
 * the document the link was in where the file replaces it. Answer with quorra_open under THAT id and
 * with THAT file's bytes — the ones just supplied, never the document on show. A §12.7.8 named page
 * opens under no id: once its password is right, a QUORRA_EVENT_CLOSED gives the id back.
 * A person who will not give the password is answered with quorra_supply under the same purpose
 * and a NULL `bytes`: the file is declined with the reason, a named page's references let go, and
 * a QUORRA_EVENT_CLOSED gives back an id quorra_beside held out. */
int32_t quorra_supply(quorra_viewer *viewer, uint32_t purpose, const uint8_t *bytes, size_t len,
                    quorra_events **events);

/* §8.11: switch an optional content group on or off. Table 99's /Locked forbids some. */
int32_t quorra_set_group(quorra_viewer *viewer, uint32_t number, uint16_t generation, bool on,
                       quorra_events **events);

/* §12.4.4.1's clock. This library has none, so a presentation is advanced by being told. */
int32_t quorra_tick(quorra_viewer *viewer, uint32_t millis, quorra_events **events);
/* §12.4.4: whether a presentation is running. QUORRA_PRESENT_*. Only a host knows. */
int32_t quorra_present(quorra_viewer *viewer, uint32_t mode, quorra_events **events);
/* Table 29's arrangement, as the reader has chosen it. QUORRA_LAYOUT_*. */
int32_t quorra_layout(quorra_viewer *viewer, uint32_t layout, quorra_events **events);
/* The reader's policy about the document's restrictions. QUORRA_RESTRICT_*. Sets every
 * QUORRA_RESTRICTED_* operation at once. */
int32_t quorra_restrict(quorra_viewer *viewer, uint32_t level, quorra_events **events);
/* The same for one operation alone. QUORRA_RESTRICTED_* and QUORRA_RESTRICT_*; the others are
 * left where this caller last put them. */
int32_t quorra_restrict_operation(quorra_viewer *viewer, uint32_t operation, uint32_t level,
                       quorra_events **events);
/* The same for the focused document alone, which the window's policy cannot express: a level set to
 * catch one file catches every file opened afterwards. QUORRA_RESTRICT_INHERIT gives the operation
 * back to the window. A document's departures are forgotten when it is closed or opened again. */
int32_t quorra_restrict_document_operation(quorra_viewer *viewer, uint32_t operation,
                       uint32_t level, quorra_events **events);
/* A person pressed copy: §7.6.4.2 bit 5, asked as an operation and not as a readback. The text
 * arrives as a QUORRA_EVENT_COPIED, and quorra_selection_copy_text reads the same text back;
 * nothing selected sends nothing. */
int32_t quorra_copy(quorra_viewer *viewer, quorra_events **events);
/* A person asked to print: §7.6.4.2 bit 3, asked as an operation. `media` is the sheet in default
 * user space units, four floats, lower-left corner first; `scale` is pixels per unit at the
 * printer's resolution, so 300 dpi is 300.0f/72.0f. The grant arrives as a QUORRA_EVENT_PRINTING.
 * QUORRA_NUMBER_OUT_OF_RANGE where a corner is not finite, or `scale` is not finite and positive:
 * nothing is printed and no events are handed back. */
int32_t quorra_print(quorra_viewer *viewer, const float *media, float scale,
                       quorra_events **events);
/* The same, `media` four floats again, with §12.5.6.22's matrix B stated: `page_scale` is what the page is scaled by onto the
 * media, 1.0 being quorra_print. A caller that shrinks a page onto the paper or composes an n-up
 * sheet states the factor, and a fixed print watermark is drawn immune to it — the clause's two
 * post-EXAMPLE bullets both require the mark at the size the media was measured in (ADR 1204).
 * `page_scale` is held to the rule `scale` is: finite and positive. */
int32_t quorra_print_placed(quorra_viewer *viewer, const float *media, float scale,
                       float page_scale, quorra_events **events);
/* A QUORRA_EVENT_PRINTING's two facts: how many pages the job has, and whether §7.6.4.2's Table 22
 * bit 12 was withheld — in which case the job is drawn at the resolution floor and no destination
 * that writes a document may be offered (ADR 1203). */
int32_t quorra_event_printing(const quorra_events *events, size_t index, size_t *pages,
                       bool *degraded);
/* The same event's §12.2 /Enforce: whether the reader's level holds the print scaling — Table
 * 147's "shall not be overridden by subsequent selections in the application user interface" —
 * and the QUORRA_PRINT_SCALING_* the caller's dialogue keeps where it does, its scaling control
 * locked: NONE, the one value Table 148 lets /Enforce name. APP_DEFAULT where nothing is held,
 * the caller's own default and the reader's choice (ADR 2908). */
int32_t quorra_event_printing_scaling(const quorra_events *events, size_t index, bool *held,
                       uint32_t *scaling);
/* The end of that operation — §8.11.4.5's "then all groups shall revert to their prior states".
 * Sent whether the job finished or the person cancelled; harmless where none is running. */
int32_t quorra_print_finish(quorra_viewer *viewer, quorra_events **events);
/* How large one page of that operation is in user space units, before it is drawn: §12.2's
 * /PrintArea boundary after /Rotate and /UserUnit, from the page dictionary alone. Table 147's
 * /PickTrayByPDFSize chooses the sheet from it — state that sheet with quorra_print_placed before
 * quorra_print_page draws the page onto it (ADR 2919). QUORRA_NO_ANSWER where no print operation is
 * running or the document has no such page. */
int32_t quorra_print_size(const quorra_viewer *viewer, size_t page, float *width, float *height);
/* Draws one page of that operation with the processor rasteriser and says how large it is.
 * QUORRA_FORMAT_RGBA8, as every raster here is. QUORRA_NO_ANSWER where no print operation is
 * running or the document has no such page; QUORRA_RENDER_REFUSED where the page's marks will not
 * go onto a raster at the job's resolution. One page is held at a time. */
int32_t quorra_print_page(quorra_viewer *viewer, size_t page, uint32_t *width, uint32_t *height,
                       size_t *bytes);
/* Copies that page into a buffer the caller owns. Size it from quorra_print_page's `bytes`. */
int32_t quorra_print_page_copy(const quorra_viewer *viewer, size_t page, uint8_t *into, size_t cap,
                       size_t *written);
/* ADR 4337 point 5, after the caller's dialogue and before the job's first page is drawn: the
 * marks the job's `count` zero-based `pages` would leave out (an annotation Table 167 prints that
 * was not drawn, a field whose value is not on the page), counted, and the reader's `level` — a
 * QUORRA_LEVEL_*: REFUSE, ASK, WARN or PROCEED — applied by the decision every print route takes
 * (ADR 4797). `*verdict` is a QUORRA_PRINT_HOLD_*: PRINT draws and spools the job, saying
 * QUORRA_PRINT_HELD_SAID first where it has one; ASK puts HELD_TITLE, HELD_REASONS and HELD_CHOICE
 * to the person with "Go ahead" and "Do not", draws the job on the first, and on the second (or a
 * window closed unanswered) spools nothing and says HELD_DECLINED; REFUSE spools nothing and says
 * HELD_SAID. At ASK the question names the first fields whose value is not on the page and a mark that
 * is the only one of its kind, and counts the others by kind (ADRs 10555, 10656); HELD_EACH is every
 * mark, a line each with its page and object number, for a list the person can scroll. At the other
 * levels every mark is named.
 * QUORRA_WRONG_KIND for a level that is none; QUORRA_NO_ANSWER where no print operation is running, a
 * page is not its document's. QUORRA_NOT_YET at every level, PROCEED too, where a page has not been
 * answered for: the job is not over, and the caller asks again later (ADRs 10459, 11808). */
#define QUORRA_PRINT_HOLD_PRINT  0u
#define QUORRA_PRINT_HOLD_ASK    1u
#define QUORRA_PRINT_HOLD_REFUSE 2u
#define QUORRA_PRINT_HELD_SAID     0u
#define QUORRA_PRINT_HELD_REASONS  1u
#define QUORRA_PRINT_HELD_CHOICE   2u
#define QUORRA_PRINT_HELD_DECLINED 3u
#define QUORRA_PRINT_HELD_TITLE    4u
#define QUORRA_PRINT_HELD_EACH     5u
int32_t quorra_print_hold(quorra_viewer *viewer, const size_t *pages, size_t count, uint32_t level,
                       uint32_t *verdict);
/* One part of that decision, a QUORRA_PRINT_HELD_*; QUORRA_NO_ANSWER where it has no such part. */
int32_t quorra_print_held(const quorra_viewer *viewer, uint32_t part, char *out, size_t cap,
                       size_t *needed);
/* How many things could not be drawn on the page quorra_print_page drew, and each sentence. */
int32_t quorra_printed_reports(const quorra_viewer *viewer, size_t *count);
int32_t quorra_printed_report(const quorra_viewer *viewer, size_t index, char *out, size_t cap,
                       size_t *needed);
/* ISO 19005 (PDF/A): the profiles this library ships, by name — the command line's --profile list. */
int32_t quorra_archive_profiles(size_t *count);
int32_t quorra_archive_profile(size_t index, char *out, size_t cap, size_t *needed);
/* One shipped profile's sentence about itself, which the windows offer beside its name. */
int32_t quorra_archive_profile_sentence(size_t index, char *out, size_t cap, size_t *needed);
/* The targets the conversion writes, in the order every window's chooser offers them, each named
 * as the chooser names it (PDF/A-2b, ...), which quorra_archive also takes. */
int32_t quorra_archive_targets(size_t *count);
int32_t quorra_archive_target(size_t index, char *out, size_t cap, size_t *needed);
/* Asks for the focused document as ISO 19005 at `target` (2b, 2u, 2a, 4, 4f, 4e) under a shipped
 * profile. Table 22's bit 11 is asked at the reader's level; where it is granted the conversion
 * runs in quorra-transform-worker, confined, and is waited for on the calling thread before this
 * returns (inside quorra_answer at the ask level). Where the worker is missing the report's last
 * line says so and nothing is converted. QUORRA_OUT_OF_RANGE for a target this converter does not
 * write; a profile it does not ship is said in the report. The file is the caller's to write
 * (ADRs 1954, 4553). */
int32_t quorra_archive(quorra_viewer *viewer, const char *target, const char *profile,
                       quorra_events **events);
/* The last conversion: the file's length, zero where none was written, and its report's lines.
 * QUORRA_NO_ANSWER where none was granted. */
int32_t quorra_archived(const quorra_viewer *viewer, size_t *bytes, size_t *lines);
/* Copies the converted file. Size it from quorra_archived's `bytes`. */
int32_t quorra_archived_copy(const quorra_viewer *viewer, uint8_t *into, size_t cap,
                       size_t *written);
/* One line of the report: the profile once, then each site, then what the run declined. */
int32_t quorra_archived_line(const quorra_viewer *viewer, size_t index, char *out, size_t cap,
                       size_t *needed);
/* The report as RFC 0002 section 4.5's JSON, with its `profile` field. */
int32_t quorra_archived_json(const quorra_viewer *viewer, char *out, size_t cap, size_t *needed);
/* A QUORRA_EVENT_COPIED's text, with *logical set to whether it is §14.8.2.5's logical content
 * order rather than page content order. */
int32_t quorra_event_copied(const quorra_events *events, size_t index, bool *logical, char *out,
                       size_t cap, size_t *needed);
/* §6.3.2.2's "unless otherwise instructed". QUORRA_DELEGATE_*. Re-interprets the page. */
int32_t quorra_delegate(quorra_viewer *viewer, uint32_t appearances, quorra_events **events);
/* §7.6.5.1's reader identity: "the PDF reader shall scan the recipient list for which the
 * content is encrypted and shall attempt to find a match with a certificate that belongs to the
 * user." certificate is X.509's DER and key the private key's DER (PKCS #8, PKCS #1 or RFC 5915's
 * ECPrivateKey); this library reads no file for them. A NULL certificate withdraws the key held.
 * A document opened afterwards that no recipient list names raises QUORRA_EVENT_RECIPIENT_REQUIRED,
 * and one whose envelope the key does not open a QUORRA_EVENT_OPEN_FAILED saying so. The bytes are
 * copied before this returns (ADR 2822). */
int32_t quorra_recipient_key(quorra_viewer *viewer, const uint8_t *certificate,
                       size_t certificate_length, const uint8_t *key, size_t key_length,
                       quorra_events **events);
/* §12.8.1's third question: which certification authorities this reader will end a path at.
 *
 * This library ships no root list and reads no platform certificate store. RFC 5280 section 6.1.1
 * makes the trust anchors input (d) of nine and says whose choice they are — "The selection of a
 * trust anchor is a matter of policy" — so a caller that never calls this gets, for every signature
 * in every document, the answer that nobody named one. That is a statement about this program and
 * not about any document.
 *
 * certificates is count pointers to DER Certificate encodings and lengths their lengths. names may
 * be NULL, or count NUL-terminated strings naming each one — whatever the caller knows them by,
 * which is what a certificate this library will not read is reported against. source is the
 * sentence saying where they came from: a reader told a signature is valid is owed "according to
 * whom", and only the caller can say. at is section 6.1.1's input (b), seconds since the Unix
 * epoch, because this library asks no clock. acceptance is QUORRA_ACCEPT_*.
 *
 * A count of 0 clears the store. The bytes are copied before this returns. */
int32_t quorra_trust_anchors(quorra_viewer *viewer, const uint8_t *const *certificates,
                       const size_t *lengths, const char *const *names, size_t count,
                       const char *source, int64_t at, uint32_t acceptance,
                       quorra_events **events);

/* ETSI TS 119 612's trusted lists: whose services end a certification path, which qualification a
 * list confirms, and which time-stamping authorities it publishes. Off until called; this library
 * reads no file and opens no socket, so fetching the lists is the caller's.
 *
 * lists are count pointers to the files' octets and lengths their lengths. names are count
 * NUL-terminated strings and are required: a list is matched to the location naming it by that
 * location's last path segment, and the Official Journal's files by the names OJEU-Loc,
 * OJEU-LOTL-Loc and OJEU-LOTL-Certs-Set*. source says where they came from. at is the caller's
 * clock in seconds since the Unix epoch, used where quorra_trust_anchors supplied no anchor.
 *
 * A count of 0 withdraws the lists; the anchors stay as quorra_trust_anchors set them. The bytes
 * are copied before this returns. */
int32_t quorra_trusted_lists(quorra_viewer *viewer, const uint8_t *const *lists,
                       const size_t *lengths, const char *const *names, size_t count,
                       const char *source, int64_t at, quorra_events **events);

/* §8.10.4: which PDF files a reference XObject may import its page from.
 *
 * This library has no filesystem, so the files arrive here or not at all. §8.10.4.1 writes a shall
 * for a processor that imports the referenced page and a shall for one that draws the proxy the
 * producer put there instead, and which of the two this is depends entirely on what a caller hands
 * over. A caller that never calls this draws every proxy and reports nothing, which is the clause's
 * own answer for a reader with no target file.
 *
 * Which file a reference names is decided by §14.4's identifier and never by the path the document
 * writes: the permanent identifier decides which file, and a difference in the changing one means
 * "a different version of the correct PDF file has been found", which is drawn and said rather than
 * refused. Nothing a document writes selects a member of this list.
 *
 * files is count pointers to whole PDF files and lengths their lengths. names may be NULL, or count
 * NUL-terminated strings naming each one — whatever the caller knows them by, which is what a file
 * this library will not open is reported against. source is the sentence saying where they came
 * from: a reader shown a page out of another file is owed "which file, on whose say-so".
 *
 * A count of 0 withdraws the files. The bytes are copied before this returns. */
int32_t quorra_reference_files(quorra_viewer *viewer, const uint8_t *const *files,
                       const size_t *lengths, const char *const *names, size_t count,
                       const char *source, quorra_events **events);

/* §8.11.4.4: who is reading, and in what language — the two usage categories that ask about this
 * processor rather than about the document.
 *
 * Table 100 lets a document name "one or more users for whom this optional content group is
 * primarily intended" and the language of a group's content; §8.11.4.4 says what a processor does
 * with each — match the names "with the user's identification", and select "based on the language
 * and locale of the application". Neither is a fact a PDF holds, and a document that could assert
 * who is reading would be choosing its own audience. A caller that never calls this gets both
 * categories reported unanswered and every group left where the document's configuration put it.
 *
 * The three lists are Table 100's three /User /Type values and may not be merged: Ind is the
 * individual, Ttl the title or position, Org the organisation. Each may be NULL with a count of 0.
 *
 * language is a NUL-terminated BCP 47 tag as §14.9.2.2 defines one, such as "es-MX", or NULL,
 * which is "nobody has said". An empty string is read as NULL rather than as §14.9.2.2's "the
 * empty text string, to indicate that the language is unknown".
 *
 * Every count 0 with a NULL language withdraws the answer. The strings are copied before this
 * returns. */
int32_t quorra_audience(quorra_viewer *viewer, const char *const *names, size_t name_count,
                       const char *const *titles, size_t title_count,
                       const char *const *organisations, size_t organisation_count,
                       const char *language, quorra_events **events);

/* §10.8.3's separation simulation: which of two pictures of the same document this reader wants.
 *
 * A preference rather than one of the four restriction levels: §10.8.3 conditions itself on a
 * request no file makes, and §10.8.1 says "whether separations are produced is up to the
 * processing software". A caller that never calls this gets §10.8.2's alternate colour space and
 * tint transform, which is what a device that is not making separations does. Changing it
 * re-interprets every page. */
int32_t quorra_separations(quorra_viewer *viewer, bool simulate, quorra_events **events);

/* Table 172's /T: the name the reader asked to be known by on the annotations they add, which
 * "shall identify the user who added the annotation". The caller's preference, empty by default
 * and never seeded from the operating system's account: a name a save writes stays in every
 * later revision. `name` null or empty states none, and then no annotation a save writes carries
 * the entry; it is never written over an annotation an import carried. */
int32_t quorra_annotation_author(quorra_viewer *viewer, const char *name, quorra_events **events);

/* The language the reader types in (ISO 14289-1 section 7.2): a save states it as ISO 32000-2
 * section 14.9.2.2's /Lang on the element a typed note is filed under, where what that element
 * inherits says another language or none. The caller's to know: its own preference, or its
 * platform's input language, never the menus'. `tag` is a BCP 47 language tag; null or empty
 * states none. QUORRA_OUT_OF_RANGE for a tag of the wrong shape, and nothing is stated. */
int32_t quorra_typing_language(quorra_viewer *viewer, const char *tag, quorra_events **events);

/* The name a document opened *beside* the one showing would be called by.
 *
 * Table 203's /NewWindow (12.6.4.3's remote go-to) and Table 204's (12.6.4.4's embedded one) each
 * say a destination in another file may be opened in a window of its own, and each defers the
 * absent case to the processor's preference. Whether this caller has a second place to put a
 * document is a fact about the caller and about no file.
 *
 * `reserved` false empties the reserve, which is what every caller had before this existed: the
 * destination replaces the document it was reached from, said out loud on a QUORRA_EVENT_REPORTED.
 * `reserved` true holds `name` out for the next action asking for a new window, ONCE — the moment
 * a document opens under it the reserve is empty again, so offer a fresh name per tab. A name
 * offered and not used opens nothing. The name is the caller's, as quorra_open's is, and which of
 * the two happened is the document on the QUORRA_EVENT_OPENED that comes back. */
int32_t quorra_beside(quorra_viewer *viewer, bool reserved, uint64_t name, quorra_events **events);

/* ------------------------------------------------------------------------------------------- */
/* The eight commands a toolkit's own controls, its clock, its network and its scripts need      */
/* (ADRs 2060, 2061; RFC 0010 section 3.1).                                                      */
/* ------------------------------------------------------------------------------------------- */

/* §12.7.4.3: a caller's own control lost the keyboard, or Enter in a single-line field — the moment
 * Table 199's /K in its commit form and /V wait for. A field nobody is typing into does nothing. */
int32_t quorra_commit_field(quorra_viewer *viewer, const char *field, quorra_events **events);
/* quorra_commit_field where the caller knows Enter made the commit, which XFA 3.3 page 402 numbers
 * as $event.commitKey 2 (ADR 2755). */
int32_t quorra_commit_field_on_enter(quorra_viewer *viewer, const char *field,
                                     quorra_events **events);
/* Escape in a caller's own control: what was typed into the field is abandoned, XFA 3.3 page 402's
 * example of a value "not committed" (ADR 2756). */
int32_t quorra_cancel_field(quorra_viewer *viewer, const char *field, quorra_events **events);
/* A person asked for a choice field's drop-down list, by its symbol or its key sequence and not by
 * Enter: an XFA form's preOpen runs, and the list is displayed at QUORRA_EVENT_LIST_OPENS and not
 * before. quorra_opened_list once it is shown or could not be: the form's postOpen (XFA 3.3 page
 * 392; ADR 2791). */
int32_t quorra_opening_list(quorra_viewer *viewer, const char *field, quorra_events **events);
int32_t quorra_opened_list(quorra_viewer *viewer, const char *field, quorra_events **events);
/* §7.9.4's instant, from the caller's clock: what Table 166's /M is written as on every annotation a
 * save writes. Read the clock just before quorra_save. `known` false withdraws it (no /M at all,
 * the default). `zoned` false is a date that states no zone; `offset_minutes` is minutes east of
 * UT. A field outside the clause's range is QUORRA_NUMBER_OUT_OF_RANGE and nothing changes. */
int32_t quorra_clock(quorra_viewer *viewer, bool known, int32_t year, uint8_t month, uint8_t day,
                     uint8_t hour, uint8_t minute, uint8_t second, bool zoned,
                     int16_t offset_minutes, quorra_events **events);
/* §12.7.8's form data a server answered with: a QUORRA_EVENT_SUBMIT's answer, or an import named
 * by an absolute URI (QUORRA_ANSWERED_*). `source` is where it went, named in the sentences;
 * `format` is QUORRA_DATA_* — quorra_data_format_of_media_type for a submission's answer,
 * quorra_data_format_of_name for an import's. A document no longer open takes nothing. */
int32_t quorra_respond(quorra_viewer *viewer, uint64_t document, uint32_t answers,
                       const char *source, uint32_t format, const uint8_t *bytes, size_t len,
                       quorra_events **events);
/* A QUORRA_EVENT_SUBMIT's submission that ended with no form data for quorra_respond: declined,
 * not sent, not answered, refused, or answered with something else. It runs the XFA form's
 * postSubmit events, which XFA 3.3 page 447 runs whether or not the submit succeeded (ADR 2764).
 * A document no longer open takes nothing. */
int32_t quorra_unanswered(quorra_viewer *viewer, uint64_t document, quorra_events **events);
/* A copy of policy `policy`'s document, fetched by the caller from the URL the
 * SIGNATURE_POLICIES_PUBLISHED at `index` of `published` names, handed to the validation of the
 * document that event is about: §12.8.3.4.4's constraints are enforced from it where a digest the
 * signer signed binds it, and `events` says what they came to (ADR 3169). `published` is read, not
 * consumed. A NULL `bytes` with a zero `len` is an empty copy. */
int32_t quorra_policy_copy(quorra_viewer *viewer, const quorra_events *published, size_t index,
                           size_t policy, const uint8_t *bytes, size_t len,
                           quorra_events **events);
/* A CRL or an OCSP response the caller fetched from `url`, one of the locations
 * quorra_revocation_location named, handed to `document`'s validation: kept beside the document,
 * written into it only by quorra_save_revocation, and verified under its issuer's key as stored
 * material is (ADR 4201).
 * `events` says what is new; a `url` no certificate names is said and not read. A NULL `bytes`
 * with a zero `len` is an empty answer. */
int32_t quorra_revocation_material(quorra_viewer *viewer, uint64_t document, const char *url,
                                   const uint8_t *bytes, size_t len, quorra_events **events);
/* What this caller does with a page past MAX_PIXELS: QUORRA_OVERSIZE_*. Under LISTED a
 * request quorra_render_request_oversized names is answered with quorra_render_ready_listed and
 * drawn a window at a time with quorra_render_request_rasterise_window. */
int32_t quorra_oversize(quorra_viewer *viewer, uint32_t how, quorra_events **events);
/* What the keyboard holds, for a script's event.shift and event.modifier and a choice field's
 * arrow-key selection. Send it whenever it changes, before the pointer or key that raises an
 * event. `modifier` is the platform's command modifier: Control here, Command on macOS. */
int32_t quorra_keys(quorra_viewer *viewer, bool shift, bool modifier, bool arrows,
                    quorra_events **events);
/* The reader's level for every document's scripts: QUORRA_SCRIPTS_*. Applies to every open
 * document and every one opened afterwards, until sent again. */
int32_t quorra_scripts(quorra_viewer *viewer, uint32_t level, quorra_events **events);
/* What each open document may keep, in bytes, of the images it decoded and the colour profiles it
 * parsed, so that the pages after do not read them again, and in what those leave, of the pages
 * just left and read ahead: 64 MiB in all until this is sent, 0 for none. Applies to every open
 * document and every one opened afterwards, until sent again; a lowered budget gives up what no
 * longer fits at once (ADRs 4171, 9201). */
int32_t quorra_document_memo(quorra_viewer *viewer, size_t bytes, quorra_events **events);
/* The answer to a QUORRA_EVENT_ASKING_TO_RUN_SCRIPTS: true runs what was withheld, false keeps
 * every script withheld until the document closes. A document that is not asking does nothing. */
int32_t quorra_answer_scripts(quorra_viewer *viewer, uint64_t document, bool proceed,
                              quorra_events **events);
/* The answer to a QUORRA_EVENT_SCRIPT_ASKING: QUORRA_SCRIPT_ANSWER_*, with `button`
 * (QUORRA_ALERT_BUTTON_*) for PRESSED and `text` for TYPED; the other is ignored. A dialogue closed
 * without a press answers with the `dismissed` button quorra_event_script_question gave. An answer
 * after QUORRA_EVENT_SCRIPT_QUESTION_WITHDRAWN reaches nothing. */
int32_t quorra_answer_script(quorra_viewer *viewer, uint64_t document, uint32_t how,
                             uint32_t button, const char *text, quorra_events **events);
/* Which QUORRA_DATA_* a server's answer is in, by its media type (§12.7.8.1's application/vnd.fdf
 * and the registry's names), or by the name an import's URI ends in. OTHER where neither. */
int32_t quorra_data_format_of_media_type(const char *media_type, uint32_t *format);
int32_t quorra_data_format_of_name(const char *name, uint32_t *format);

/* ------------------------------------------------------------------------------------------- */
/* The keyboard: what a press means once it reached the page (RFC 0010 step N1, ADR 2072).        */
/* ------------------------------------------------------------------------------------------- */

/*
 * A key press that reached the page — a field being typed into, an open find bar and a modal card
 * take the keyboard first, and which has it is the caller's. `key` is QUORRA_KEY_*; `shift` and
 * `command` are what was held, `command` being the platform's command modifier: Control here,
 * Command on macOS. `present` is QUORRA_PRESENT_ON while the window is full screen for §12.4.4's
 * presentation, and `warned` is true while the window is saying that a draw is taking long.
 *
 * Asked as every window asks: Space and Enter press a push-button §12.5.1's focus is on, then the
 * shared table decides. A command it means is sent here, and `events` is what that produced; what
 * only the window can do is `act`, QUORRA_ACT_*, with SCROLL_BY's distance or SHOW_PANEL's tab in `by`
 * (0 otherwise; `by` may be NULL). A Control the table does not bind means nothing (ADR 1192). A key or a
 * `present` this build does not define is QUORRA_WRONG_KIND and nothing is sent.
 */
int32_t quorra_key_press(quorra_viewer *viewer, uint32_t key, bool shift, bool command,
                         uint32_t present, bool warned, uint32_t *act, float *by,
                         quorra_events **events);
/* The sentence the last quorra_key_press answered QUORRA_ACT_SAY for, two-call idiom: a markup key
 * with nothing selected, a push-button the document locked. QUORRA_NO_ANSWER where it owed none. */
int32_t quorra_key_said(const quorra_viewer *viewer, char *out, size_t cap, size_t *needed);
/* The counts this library has, against QUORRA_KEY_COUNT and QUORRA_ACT_COUNT, and an act's name.
 * Static; never freed. */
uint32_t    quorra_key_count(void);
uint32_t    quorra_act_count(void);
const char *quorra_act_name(uint32_t act);

/* ------------------------------------------------------------------------------------------- */
/* Events. Owned, so that the viewer's borrow ends before the caller sees anything.               */
/* ------------------------------------------------------------------------------------------- */

void   quorra_events_free(quorra_events *events);
size_t quorra_events_len(const quorra_events *events);
int32_t quorra_events_kind(const quorra_events *events, size_t index, uint32_t *kind);

/*
 * One sentence about the event at `index`, WHATEVER KIND IT IS — including a kind added after this
 * caller was compiled. Two-call idiom: pass out=NULL to learn `needed` (which counts the NUL),
 * then call again. Nothing is written unless the whole sentence fits.
 */
int32_t quorra_events_describe(const quorra_events *events, size_t index, char *out, size_t cap,
                             size_t *needed);

/* Typed accessors. Any out-parameter may be NULL. QUORRA_WRONG_KIND rather than zeroes. */
int32_t quorra_event_opened(const quorra_events *events, size_t index, uint64_t *document,
                          size_t *pages);
int32_t quorra_event_page_changed(const quorra_events *events, size_t index, size_t *page,
                                size_t *of);
/* The title of §12.3.3's outline item the page falls under, two-call idiom. QUORRA_NO_ANSWER where
 * it falls under none, or where the outline was not yet read when the page was announced. */
int32_t quorra_event_page_section(const quorra_events *events, size_t index, char *out, size_t cap,
                                size_t *needed);
/*
 * A step of a document-wide search. `found` says whether `page`, `from` and `to` mean anything;
 * `remaining` says whether to call quorra_find_continue again. `from` and `to` are byte offsets
 * into the page's readback, which is by then also the selection.
 */
int32_t quorra_event_searched(const quorra_events *events, size_t index, int32_t *found, size_t *page,
                            size_t *from, size_t *to, size_t *remaining, int32_t *wrapped);
/* An owning handle: hand it back, or release it with quorra_render_request_free. */
int32_t quorra_event_render_request(const quorra_events *events, size_t index,
                                  quorra_render_request **request);

/* Which document the event is about. QUORRA_WRONG_KIND for DAMAGE, which is about the viewport. */
int32_t quorra_event_document(const quorra_events *events, size_t index, uint64_t *document);
/* Which question a NEEDS_FILE, an ASKING, an ASKING_TO_RUN_SCRIPTS or a SCRIPT_ASKING is, for
 * quorra_answering. QUORRA_WRONG_KIND for an event that asks nothing. */
int32_t quorra_event_question(const quorra_events *events, size_t index, uint64_t *question);
/*
 * The bytes of a SAVED, a FRESH_COPY or an EXTRACTED, what an APPENDED appends, an embedded MEDIA
 * clip, a POSTER's movie file, or a SUBMIT's body. A BYTE buffer, not a string: none of them is
 * text — the NUL-terminated idiom would cut any of them at its first zero byte. `needed` counts no
 * terminator, and nothing is written unless the whole of it fits. An embedded file may be empty:
 * QUORRA_OK and `needed` 0, whatever `out` is (ADR 10549). QUORRA_NOT_THE_DOCUMENT for a SAVED that does
 * not begin with every byte of the document: a worker made it, and its word is not taken (ADR 11720).
 */
int32_t quorra_event_bytes(const quorra_events *events, size_t index, uint8_t *out, size_t cap,
                         size_t *needed);
/* Which save a SAVED, an APPENDED or a FRESH_COPY hands over, for quorra_written_save once its bytes
 * are on disk (ADR 10548). No save has the number 0. QUORRA_WRONG_KIND for any other event. */
int32_t quorra_event_save(const quorra_events *events, size_t index, uint64_t *save);
/* How many bytes of the document's own file an APPENDED's go after, which is the whole of it. */
int32_t quorra_event_appended(const quorra_events *events, size_t index, size_t *after);
/* An EXTRACTED's file name, and whether a PERSON asked for it — §O.2.1's own distinction. */
int32_t quorra_event_extracted(const quorra_events *events, size_t index, bool *asked, char *out,
                             size_t cap, size_t *needed);
/*
 * A SIGNATURE_POLICIES_PUBLISHED's published policy copies: how many, the URL of each, and a copy
 * the caller fetched from one bound against the digest its signer signed. Fetching is the caller's
 * decision at its reader's network level. `opens` is true only where the copy is the signer's and
 * a PDF, which the caller may open beside the document; the sentence says which it is (ADR 1753).
 * quorra_policy_copy hands the copy to the document's validation, which enforces it (ADR 3169).
 */
int32_t quorra_event_policy_count(const quorra_events *events, size_t index, size_t *count);
int32_t quorra_event_policy_url(const quorra_events *events, size_t index, size_t policy, char *out,
                                size_t cap, size_t *needed);
int32_t quorra_event_policy_bind(const quorra_events *events, size_t index, size_t policy,
                                 const uint8_t *bytes, size_t len, bool *opens, char *out,
                                 size_t cap, size_t *needed);
/* §12.6.4.8's resolved URI. Handed over rather than opened: the string is the document's. */
int32_t quorra_event_open_uri(const quorra_events *events, size_t index, char *out, size_t cap,
                            size_t *needed);
/* What a file is wanted for and the document's own words for it. Answer with quorra_supply. */
int32_t quorra_event_needs_file(const quorra_events *events, size_t index, uint32_t *purpose,
                              char *out, size_t cap, size_t *needed);
/* Whether that file opens BESIDE the document that asked (Table 203's and Table 204's /NewWindow
 * true) or in place of it — false for every other purpose. A question put to a person about the
 * file says which. */
int32_t quorra_event_needs_file_beside(const quorra_events *events, size_t index, bool *beside);
/* `into` takes four floats, [x0, y0, x1, y1] in device pixels: a bound on what changed, not a promise
 * that all of it did. */
int32_t quorra_event_damage(const quorra_events *events, size_t index, float *into);
int32_t quorra_event_dirty(const quorra_events *events, size_t index, bool *dirty);
/* §12.4.4's Table 164, without /S. `dimension` is QUORRA_DIMENSION_*, `motion` QUORRA_MOTION_*. */
int32_t quorra_event_transition(const quorra_events *events, size_t index, float *seconds,
                              uint32_t *dimension, uint32_t *motion, bool *directed,
                              float *degrees, float *scale, bool *opaque);
/* Table 164's /S as the table spells it — a NAME, because its thirteenth case is one it does not
 * define, "kept as the file wrote it". A number would have had to lose that one. */
int32_t quorra_event_transition_style(const quorra_events *events, size_t index, char *out,
                                    size_t cap, size_t *needed);
/* A SUBMIT's request, which quorra_respond answers: QUORRA_METHOD_*, how many fields the body
 * names, the URL (the form data in its query for a GET) and the media type to send the body under.
 * The body is quorra_event_bytes'. */
int32_t quorra_event_submit(const quorra_events *events, size_t index, uint32_t *method,
                            size_t *fields);
int32_t quorra_event_submit_url(const quorra_events *events, size_t index, char *out, size_t cap,
                                size_t *needed);
int32_t quorra_event_submit_media_type(const quorra_events *events, size_t index, char *out,
                                       size_t cap, size_t *needed);
/* A SUBMIT's owed sentences: what the action asked for that its composition does not do, one each,
 * to print beside the request. QUORRA_EVENT_REPORTED carries them too, named by the button. */
int32_t quorra_event_submit_owed_count(const quorra_events *events, size_t index, size_t *count);
int32_t quorra_event_submit_owed(const quorra_events *events, size_t index, size_t owed, char *out,
                                 size_t cap, size_t *needed);
/* A SCRIPT_ASKING's question: QUORRA_SCRIPT_QUESTION_*, and for an alert its QUORRA_ALERT_ICON_*,
 * QUORRA_ALERT_BUTTONS_* and the QUORRA_ALERT_BUTTON_* a dialogue closed without a press answers
 * with; for a response `password` says the entry is a password's (shown as bullets, never said
 * back). Fields that do not apply are written 0. */
int32_t quorra_event_script_question(const quorra_events *events, size_t index, uint32_t *kind,
                                     uint32_t *icon, uint32_t *buttons, uint32_t *dismissed,
                                     bool *password);
/* One of its strings, QUORRA_SCRIPT_TEXT_*. */
int32_t quorra_event_script_text(const quorra_events *events, size_t index, uint32_t part,
                                 char *out, size_t cap, size_t *needed);

/* ------------------------------------------------------------------------------------------- */
/* Rendering. The display list stays opaque; what crosses is "draw this" and the pixels.          */
/* ------------------------------------------------------------------------------------------- */

void quorra_render_request_free(quorra_render_request *request);
int32_t quorra_render_request_page(const quorra_render_request *request, size_t *page,
                                 uint32_t *width, uint32_t *height);
/* Draws it with the processor rasteriser. May be called on a thread of the caller's own. */
int32_t quorra_render_request_rasterise(const quorra_render_request *request, quorra_raster **raster);
void quorra_raster_free(quorra_raster *raster);
/* QUORRA_OVERSIZE_LISTED's half of the round trip (ADR 2060). */
/* Whether this request is a page to draw a window at a time in a viewport this size: its whole
 * raster is past MAX_PIXELS, or the largest window of it is half its area or less, or keeps seven
 * eighths of its commands or fewer (ADRs 1892, 1930, 1994). */
int32_t quorra_render_request_oversized(const quorra_render_request *request,
                                        uint32_t viewport_width, uint32_t viewport_height,
                                        bool *oversized);
/* The window of the request's target to draw for a page whose top-left corner sits at `origin`
 * in a viewport this size: what it shows, with a margin round it. QUORRA_NO_ANSWER where none of
 * the page is in the viewport. */
int32_t quorra_render_request_window(const quorra_render_request *request, float origin_x,
                                     float origin_y, uint32_t viewport_width,
                                     uint32_t viewport_height, uint32_t *x, uint32_t *y,
                                     uint32_t *width, uint32_t *height);
/* Draws that window of the request's target with the processor rasteriser. Any thread. */
int32_t quorra_render_request_rasterise_window(const quorra_render_request *request, uint32_t x,
                                               uint32_t y, uint32_t width, uint32_t height,
                                               quorra_raster **raster);
/* What drawing that window declined — marks left to the library's converter — told to the viewer,
 * which says each condition once for the page as a QUORRA_EVENT_REPORTED; the events are empty
 * where it declined nothing. Neither handle is consumed: call it for every window drawn, since a
 * window is never handed back as a page's raster is (ADRs 2290, 2316). */
int32_t quorra_raster_declined(quorra_viewer *viewer, const quorra_render_request *request,
                               const quorra_raster *raster, quorra_events **events);
/* Tells the viewer this caller took the request's list and holds the page itself. The request is
 * NOT consumed: it is the list a window is drawn from, freed with quorra_render_request_free. */
int32_t quorra_render_ready_listed(quorra_viewer *viewer, const quorra_render_request *request,
                                   quorra_events **events);
/* A raster's size and pixels, for one the viewer will not hold: a window. One copy. */
int32_t quorra_raster_info(const quorra_raster *raster, uint32_t *width, uint32_t *height,
                           uint32_t *format, size_t *bytes);
int32_t quorra_raster_copy(const quorra_raster *raster, uint8_t *into, size_t cap,
                           size_t *written);

/* ------------------------------------------------------------------------------------------- */
/* What page one does not need, read on a thread you choose (ADRs 1543, 1553).                     */
/* ------------------------------------------------------------------------------------------- */

/*
 * The open reads neither the outline nor the whole page tree, so the page it announces has no
 * section. Ask for this once page one is on its way: NULL where there is nothing left to read. Run
 * it on any thread (it is CONSUMED on QUORRA_OK), then hand the answer back on the viewer's
 * thread, which announces the page again with its section. A caller that never asks loses only
 * the timing.
 */
int32_t quorra_preparation_take(const quorra_viewer *viewer, quorra_preparation **preparation);
int32_t quorra_preparation_run(quorra_preparation *preparation, quorra_prepared **prepared);
void    quorra_preparation_free(quorra_preparation *preparation);
/* CONSUMES `prepared`. An answer for a document closed since is dropped: the events are empty. */
int32_t quorra_prepared_hand_back(quorra_viewer *viewer, quorra_prepared *prepared,
                                  quorra_events **events);
void    quorra_prepared_free(quorra_prepared *prepared);

/* ------------------------------------------------------------------------------------------- */
/* Queries. Synchronous, and they produce no events.                                              */
/* ------------------------------------------------------------------------------------------- */

int32_t quorra_page_count(const quorra_viewer *viewer, size_t *pages);
int32_t quorra_current_page(const quorra_viewer *viewer, size_t *page, size_t *of);
int32_t quorra_page_geometry(const quorra_viewer *viewer, size_t page, quorra_geometry *geometry);

/* Where the reader is looking. QUORRA_NO_ANSWER when no document is focused. */
int32_t quorra_view(const quorra_viewer *viewer, quorra_viewing *view);
/* How many pages Table 29's arrangement is showing: 1 under QUORRA_LAYOUT_SINGLE_PAGE, more under
 * a column or a spread, 0 where the viewer holds no pixels. `frame` below indexes this. */
size_t  quorra_frame_count(const quorra_viewer *viewer);
int32_t quorra_frame_info(const quorra_viewer *viewer, size_t frame, quorra_frame *info);
/* One copy — what tier 1 costs everywhere in this project. Size `into` from info.bytes. */
int32_t quorra_frame_copy(const quorra_viewer *viewer, size_t frame, uint8_t *into, size_t cap,
                        size_t *written);
int32_t quorra_dirty(const quorra_viewer *viewer, bool *dirty);
/* Whether a save of the focused document would now read the language quorra_typing_language
 * states: the document claims ISO 14289 and the save writes text the person typed. A caller asks
 * its person the language before such a save, once (ADR 5125). QUORRA_NO_ANSWER where no document
 * is focused. */
int32_t quorra_save_reads_typing_language(const quorra_viewer *viewer, bool *reads);
/* How many milliseconds of quorra_tick may pass before a script's timer is owed: *held is false
 * where no document holds one, which is every session at QUORRA_SCRIPTS_OFF (ADRs 1702, 2061). */
int32_t quorra_timer_due(const quorra_viewer *viewer, bool *held, uint32_t *millis);
/* §12.5.6.5: whether activating here would follow a link. Asked on every pointer move. */
int32_t quorra_link_at(const quorra_viewer *viewer, float x, float y, bool *link);
/* Whether a glyph of the page's text is here: a text cursor where no link is. Asked on every
 * pointer move (ADR 2856). */
int32_t quorra_text_at(const quorra_viewer *viewer, float x, float y, bool *text);
/* What the pages on the screen could not draw — the same sentences a REPORTED carried, kept so a
 * caller that cleared its status bar can ask again rather than remembering. ONE ENTRY PER PAGE
 * Table 29's arrangement is showing: `entry` below indexes this, and quorra_reported_page says
 * which page an entry is about. A caller that showed one page's sentences for a column of four
 * would be silent about three pages and talkative about a page nobody is looking at. */
size_t  quorra_reported_pages(const quorra_viewer *viewer);
int32_t quorra_reported_page(const quorra_viewer *viewer, size_t entry, size_t *page);
int32_t quorra_reports_len(const quorra_viewer *viewer, size_t entry, size_t *count);
int32_t quorra_report(const quorra_viewer *viewer, size_t entry, size_t index, char *out, size_t cap,
                    size_t *needed);
/* The location of every trusted list the focused document's bound signature policies reference
 * (ETSI TS 119 172-2 clause 4.22.2.1 b)'s TLReference), each once. A caller that supplies its lists
 * through quorra_trusted_lists fetches them itself (ADR 2879): it puts these locations to the
 * reader at their network level and fetches them beside the Commission's list. A quorra_window
 * does this inside QUORRA_ACT_TRUSTED_LISTS (ADR 2936). NO_ANSWER where nothing is focused. */
int32_t quorra_trusted_list_references(const quorra_viewer *viewer, size_t *count);
int32_t quorra_trusted_list_reference(const quorra_viewer *viewer, size_t index, char *out, size_t cap,
                                      size_t *needed);
/* Every location the focused document's certificates name for a status the material does not
 * answer as good (RFC 5280 sections 4.2.1.13 and 4.2.2.1), each OCSP responder's URL carrying RFC
 * 6960 Appendix A.1's GET request, certificate by certificate, the CRLs first. A caller puts them to
 * the reader at their network level, fetches each, and hands the answer back with
 * quorra_revocation_material; a document never starts it (ADR 4197). NO_ANSWER where nothing is
 * focused. */
int32_t quorra_revocation_locations(const quorra_viewer *viewer, size_t *count);
int32_t quorra_revocation_location(const quorra_viewer *viewer, size_t index, char *out, size_t cap,
                                   size_t *needed);
/* The focused document's signatures, each named in one sentence (its place, Table 255's /Name and
 * /M), in the order QUORRA_ACT_SIGNED_REVISION opens their signed revisions (ISO 32000-2 §12.8.1
 * NOTE 1, ADR 3992). NO_ANSWER where nothing is focused. */
int32_t quorra_signatures(const quorra_viewer *viewer, size_t *count);
int32_t quorra_signature(const quorra_viewer *viewer, size_t index, char *out, size_t cap,
                         size_t *needed);

/* ------------------------------------------------------------------------------------------- */
/* Geometry: what a caller draws over the page in its own colours.                               */
/*                                                                                               */
/* Interactive chrome crosses as SHAPES rather than as pixels, so that a selection is drawn in    */
/* macOS's selection colour, KDE's accent or the Windows highlight brush — and so that a drag     */
/* never forces the page to be drawn again.                                                      */
/* ------------------------------------------------------------------------------------------- */

/* What is selected, as the pages read back. A drag across a continuous /PageLayout may cross a
   page boundary, in which case this is each page's part in page order, joined by a newline. */
int32_t quorra_selection_text(const quorra_viewer *viewer, char *out, size_t cap, size_t *needed);
int32_t quorra_selection_quads(const quorra_viewer *viewer, quorra_quads **quads);
/* What to put on YOUR clipboard, which is not the same string as quorra_selection_text: §14.8.2.5
   gives a page a logical content order as well as a page content order and only recommends that
   they coincide, so a copy off a two-column page wants the first and a highlight wants the
   second. It is the text the last quorra_copy released at the reader's level for Table 22's
   bit 5 — the QUORRA_EVENT_COPIED's own string — so call quorra_copy first. `order` receives
   QUORRA_ORDER_* and may be null; it is written only on QUORRA_OK. QUORRA_NO_ANSWER where that
   copy released nothing: refused, asked and not yet answered yes, or nothing selected — a copy
   with nothing to copy must not empty your clipboard. The clipboard itself is yours: this ABI has
   no idea what platform you are on. */
int32_t quorra_selection_copy_text(const quorra_viewer *viewer, char *out, size_t cap, size_t *needed,
                                 uint32_t *order);
/* Annex O's `highlight`: the rectangles the URI's fragment asked to be shown highlighted, on the
   page being shown. Empty unless a fragment named one — the annex leaves the look to you. */
int32_t quorra_highlight_quads(const quorra_viewer *viewer, quorra_quads **quads);
void    quorra_quads_free(quorra_quads *quads);
size_t  quorra_quads_len(const quorra_quads *quads);
/* `into` takes eight floats: [x0, y0, … x3, y3], device pixels of the viewport, y downwards. */
int32_t quorra_quads_get(const quorra_quads *quads, size_t index, float *into);
/* §12.5.1's focus ring: which annotation has it, and where. The ring itself is yours to draw. `quad`
 * takes eight floats, as quorra_quads_get's; each of the three may be NULL. */
int32_t quorra_focused_annotation(const quorra_viewer *viewer, uint32_t *number,
                                uint16_t *generation, float *quad);
/* Where a screen annotation is on the window: Table 294's rectangle a clip plays in. QUORRA_NO_ANSWER
   where no page now placed carries it. `quad` takes eight floats, as quorra_quads_get's. */
int32_t quorra_screen_quad(const quorra_viewer *viewer, uint32_t number, uint16_t generation,
                         float *quad);
/* The annotation a person takes hold of to delete, move or resize: the one on top under (x, y),
   on the screen for a person and not a popup or a widget, with its /Rect as shown. QUORRA_NO_ANSWER
   where none is there. `quad` takes eight floats, as quorra_quads_get's; the other two may be NULL. */
int32_t quorra_annotation_at(const quorra_viewer *viewer, float x, float y, uint32_t *number,
                           uint16_t *generation, float *quad);
/* Where the annotation a person holds now is, after an edit or a scroll. QUORRA_NO_ANSWER where it
 * is on no page now placed. `quad` takes eight floats, as quorra_quads_get's. */
int32_t quorra_annotation_quad(const quorra_viewer *viewer, uint32_t number, uint16_t generation,
                             float *quad);

/* ------------------------------------------------------------------------------------------- */
/* §12.7's form, as controls a caller builds rather than as pixels off the raster.                */
/* ------------------------------------------------------------------------------------------- */

/* Walks §12.7.4.1's field tree, so ask it when a page appears and after an edit — not on a click,
 * which asks quorra_field_at. */
int32_t quorra_fields_read(const quorra_viewer *viewer, quorra_fields **fields);
void    quorra_fields_free(quorra_fields *fields);
size_t  quorra_fields_len(const quorra_fields *fields);
/* QUORRA_TEXT_QUALIFIED addresses the field; QUORRA_TEXT_SHOWN is what §14.9.3 says to display. */
int32_t quorra_field_name(const quorra_fields *fields, size_t field, uint32_t which, char *out,
                        size_t cap, size_t *needed);
/* A field's name as a link, for a caller naming every field: each link is a parent link and a
 * partial name, a parent always below its child, and a partial name the fields share is one index.
 * Rebuild each name from the one before it rather than asking every field's QUORRA_TEXT_QUALIFIED,
 * which for a chain d deep is d*d/2 partial names (ADR 4741). `has_parent` is false for a top. */
int32_t quorra_field_name_link(const quorra_fields *fields, size_t field, size_t *link);
size_t  quorra_field_links_len(const quorra_fields *fields);
int32_t quorra_field_link(const quorra_fields *fields, size_t link, bool *has_parent, size_t *parent,
                        size_t *partial);
int32_t quorra_field_partial(const quorra_fields *fields, size_t partial, char *out, size_t cap,
                           size_t *needed);
/* QUORRA_CONTROL_* and a word of QUORRA_FIELD_* bits. */
int32_t quorra_field_control(const quorra_fields *fields, size_t field, uint32_t *kind,
                           uint32_t *flags);
/* Table 232's /MaxLen, in Unicode characters, and Table 231 bit 25's cell count; zero where the
 * field states none. A /MaxLen of 0 is a limit too, which QUORRA_FIELD_MAX_LEN tells from none (ADR
 * 9753). Both are the file's numbers as it states them: bound what you allocate for the cells. */
int32_t quorra_field_limits(const quorra_fields *fields, size_t field, uint32_t *max_len,
                          uint32_t *comb_cells);
/* QUORRA_NO_ANSWER for a field with no text value AT ALL, which differs from the empty string. */
int32_t quorra_field_value(const quorra_fields *fields, size_t field, char *out, size_t cap,
                         size_t *needed);
/* The value through Table 199's /F, which a control without the keyboard shows (ADR 1604). */
int32_t quorra_field_displayed(const quorra_fields *fields, size_t field, char *out, size_t cap,
                             size_t *needed);
int32_t quorra_field_option_count(const quorra_fields *fields, size_t field, size_t *count);
/* QUORRA_TEXT_LABEL or QUORRA_TEXT_EXPORT, in /Opt's own order, which Table 233 bit 20 requires. */
int32_t quorra_field_option(const quorra_fields *fields, size_t field, size_t option, uint32_t which,
                          char *out, size_t cap, size_t *needed);
int32_t quorra_field_option_selected(const quorra_fields *fields, size_t field, size_t option,
                                   bool *selected);
int32_t quorra_field_widget_count(const quorra_fields *fields, size_t field, size_t *count);
/* `quad` takes eight floats, as quorra_quads_get's does. */
int32_t quorra_field_widget(const quorra_fields *fields, size_t field, size_t widget, uint32_t *number,
                          uint16_t *generation, float *quad, bool *on);
/* Whether the widget shows words that lie turned on the screen, which the page draws itself. Keep
 * your control over them unseen until it has the keyboard (ADR 11251). */
int32_t quorra_field_widget_words_turned(const quorra_fields *fields, size_t field, size_t widget,
                                         bool *turned);
/* QUORRA_TEXT_LABEL is the /AP /N on-state name — what quorra_set_field_text sends to check the box.
 * QUORRA_TEXT_EXPORT is Table 230's /Opt entry, which may differ: §12.7.5.2.3 lets /AP use the
 * widget's numerical position instead, so /AP may say `0` while /Opt says `Rot`. */
int32_t quorra_field_widget_text(const quorra_fields *fields, size_t field, size_t widget,
                               uint32_t which, char *out, size_t cap, size_t *needed);

/* What the field at a point is called. QUORRA_TEXT_QUALIFIED or QUORRA_TEXT_SHOWN. */
int32_t quorra_field_at(const quorra_viewer *viewer, float x, float y, uint32_t which, char *out,
                      size_t cap, size_t *needed);
/* Two points, because a caret has no width: how thick one is drawn is your platform's business. */
int32_t quorra_caret(const quorra_viewer *viewer, float x, float y, size_t offset, float *from_x,
                   float *from_y, float *to_x, float *to_y);
/* The caret's inverse: `x`,`y` name the field and `point_x`,`point_y` the place to measure. */
int32_t quorra_offset(const quorra_viewer *viewer, float x, float y, float point_x, float point_y,
                    size_t *offset);
int32_t quorra_field_selection(const quorra_viewer *viewer, float x, float y, size_t from, size_t to,
                             quorra_quads **quads);
/* §12.5.6.6: the free text annotation at a point and what it says now, the file's own or one
 * added since, the topmost where several are; quorra_set_free_text names it back. */
int32_t quorra_free_text_at(const quorra_viewer *viewer, float x, float y, uint32_t *number,
                          uint16_t *generation, char *out, size_t cap, size_t *needed);

/* ------------------------------------------------------------------------------------------- */
/* §8.11.4.3's layers and §7.11.4's files, flattened as the outline is.                           */
/* ------------------------------------------------------------------------------------------- */

int32_t quorra_layers_read(const quorra_viewer *viewer, quorra_panel **panel);
int32_t quorra_attachments_read(const quorra_viewer *viewer, quorra_panel **panel);
void    quorra_panel_free(quorra_panel *panel);
size_t  quorra_panel_len(const quorra_panel *panel);
/* `detail` non-zero asks for the second line, where the answer carries one. */
int32_t quorra_panel_text(const quorra_panel *panel, size_t row, int32_t detail, char *out,
                        size_t cap, size_t *needed);
int32_t quorra_panel_depth(const quorra_panel *panel, size_t row, uint32_t *depth, bool *expanded);
/* QUORRA_ROW_* and everything the action carries. `on` and `locked` mean something for TOGGLE. */
int32_t quorra_panel_action(const quorra_panel *panel, size_t row, uint32_t *kind, uint32_t *number,
                          uint16_t *generation, bool *on, bool *locked);
/* Whether the row is the name of those after it, which a caller sets apart by its look. */
int32_t quorra_panel_heading(const quorra_panel *panel, size_t row, bool *heading);
/* The /EmbeddedFiles key quorra_extract takes, for a QUORRA_ROW_EXTRACT row; the words the line to type in
 * begins with, for a QUORRA_ROW_TYPE row; and empty for any other. */
int32_t quorra_panel_name(const quorra_panel *panel, size_t row, char *out, size_t cap,
                        size_t *needed);
/* One run of the languages a row's label is in: the byte it starts at into `start` (may be
 * NULL) and its BCP 47 tag, in the same idiom. A layer row's runs are §14.9.2.1's catalog /Lang
 * and each §7.9.2.2.2 escape in the group's name; QUORRA_OUT_OF_RANGE past the last run. */
int32_t quorra_panel_language_run(const quorra_panel *panel, size_t row, size_t run, size_t *start,
                                char *out, size_t cap, size_t *needed);

/* ------------------------------------------------------------------------------------------- */
/* §12.3.3's outline, flattened: a tree is the one shape a C ABI cannot hand over as itself.       */
/* ------------------------------------------------------------------------------------------- */

int32_t quorra_outline_read(const quorra_viewer *viewer, quorra_outline **outline);
void    quorra_outline_free(quorra_outline *outline);
size_t  quorra_outline_len(const quorra_outline *outline);
/* Table 151's /Title, in the same two-call idiom quorra_events_describe uses. */
int32_t quorra_outline_title(const quorra_outline *outline, size_t row, char *out, size_t cap,
                           size_t *needed);
/* The BCP 47 tag of the language the title is in (§14.9.2.1: the catalog's /Lang), or "" where
 * the document states none, in the same idiom. */
int32_t quorra_outline_language(const quorra_outline *outline, size_t row, char *out, size_t cap,
                              size_t *needed);
/* One run of the languages the title is in, as quorra_panel_language_run reads a panel row's:
 * the catalog's /Lang from the start and each §7.9.2.2.2 escape from where it stands. */
int32_t quorra_outline_language_run(const quorra_outline *outline, size_t row, size_t run,
                                  size_t *start, char *out, size_t cap, size_t *needed);
/* `depth` is zero at the top level; `expanded` is the sign of §12.3.3's /Count. */
int32_t quorra_outline_depth(const quorra_outline *outline, size_t row, uint32_t *depth,
                           bool *expanded);
/* §7.3.10's two numbers, which quorra_activate takes. */
int32_t quorra_outline_object(const quorra_outline *outline, size_t row, uint32_t *number,
                            uint16_t *generation);
/* Table 151's /C as 0xRRGGBB (the table's default black is 0) and Table 152's italic and bold
 * flags: how the row's text is drawn. Any out-parameter may be null. */
int32_t quorra_outline_style(const quorra_outline *outline, size_t row, uint32_t *rgb,
                           bool *italic, bool *bold);

/* ------------------------------------------------------------------------------------------- */
/* THE OTHER HALF OF THE QUERIES (ADR 0576).                                                     */
/*                                                                                               */
/* Everything below answers a question `viewer_core::Query` had and this header did not. None of  */
/* it takes or returns a struct by value, so QUORRA_ABI_VERSION did not move.                      */
/* ------------------------------------------------------------------------------------------- */

/* Every occurrence of a string on the page in front of the reader, out of a readback that already
 * exists — microseconds, so a find bar may ask on every repaint. `quorra_find_start` is the other
 * half and searches the DOCUMENT one page per step; a caller had that one and not this, so it
 * could run Annex O's search and not draw a single match. */
int32_t quorra_find_matches(const quorra_viewer *viewer, const char *needle, quorra_matches **matches);
void    quorra_matches_free(quorra_matches *matches);
size_t  quorra_matches_len(const quorra_matches *matches);
/* One occurrence's shapes, as a quorra_quads you free with quorra_quads_free. */
int32_t quorra_matches_quads(const quorra_matches *matches, size_t index, quorra_quads **quads);

/* Table 29's /PageMode and /PageLayout: what the CATALOGUE asks of the window opening it.
 * `quorra_layout` sets the arrangement a reader chose; this is the one the document opens in. */
int32_t quorra_opening(const quorra_viewer *viewer, uint32_t *mode, uint32_t *layout);
uint32_t    quorra_page_mode_count(void);
const char *quorra_page_mode_name(uint32_t mode);

/* §12.2's Table 147, one entry at a time. See QUORRA_PREF_* above for what each answers with and
 * for why this is a key rather than a struct. */
int32_t quorra_preference(const quorra_viewer *viewer, uint32_t key, int64_t *value);
/* /PrintPageRange, the one entry of that table that is a list: "[t]he first and last pages in a
 * sub-range", one-based as the entry states them. */
int32_t quorra_preference_ranges(const quorra_viewer *viewer, size_t *count);
int32_t quorra_preference_range(const quorra_viewer *viewer, size_t index, int64_t *first,
                              int64_t *last);
uint32_t    quorra_preference_key_count(void);
const char *quorra_preference_key_name(uint32_t key);

/* §14.3.3's Table 349 with §14.3.2's metadata stream under it, and §12.4.3's article threads —
 * both as quorra_panel, read with the quorra_panel_* accessors and released with quorra_panel_free.
 * Both tables of the first are shown rather than merged: §14.3.4 leaves a disagreement between
 * them "at the discretion of the PDF processor", so merging would hide one rather than resolve
 * it. Every article row is a QUORRA_ROW_ACTIVATE, which is the same message an outline row sends —
 * the DOCUMENT decides what activating a thread means, and following one lands on Table 163's /R
 * rather than on the page its first bead sits on. */
int32_t quorra_properties_read(const quorra_viewer *viewer, quorra_panel **panel);
int32_t quorra_articles_read(const quorra_viewer *viewer, quorra_panel **panel);

/* §12.4.2's label for one page. QUORRA_NO_ANSWER for a page that states none, which is most pages
 * of most documents: the clause makes the integer index what identifies a page and the label an
 * addition, so fall back to the number rather than to nothing.
 *
 * SEPARATE from the thumbnail on purpose. A page list needs a name per row and a picture only for
 * the rows it is showing; one call answering both would make listing a thousand pages decode a
 * thousand images — which is the launch-path defect the host that drew its own rows had. */
int32_t quorra_page_label(const quorra_viewer *viewer, size_t page, char *out, size_t cap,
                        size_t *needed);

/* The line of the first page set in the largest letters, to offer as a title. QUORRA_NO_ANSWER where
 * the first page is not in sight or holds no letters. */
int32_t quorra_title_on_the_page(const quorra_viewer *viewer, char *out, size_t cap, size_t *needed);

/* ISO 32000-2 §12.9's measurement of a path a person traced. `points` is `count` pairs of device
 * pixels of the viewport, in the order they were put down. `part` chooses what comes back:
 * QUORRA_MEASURE_SENTENCE is the whole thing, and is the only form §12.10's geospatial reading
 * crosses in, because every part of that reading is a STATEMENT about the map rather than a
 * quantity. QUORRA_NO_ANSWER where no viewport's /BBox contains the first point — §12.9.1 chooses
 * "the viewport of the first point" and no other — where the path leaves the page it started on,
 * and where the document states nothing for the part asked for. */
#define QUORRA_MEASURE_SENTENCE 0u
#define QUORRA_MEASURE_VIEWPORT 1u
#define QUORRA_MEASURE_RATIO    2u
#define QUORRA_MEASURE_LENGTH   3u
#define QUORRA_MEASURE_AREA     4u
#define QUORRA_MEASURE_ANGLE    5u
#define QUORRA_MEASURE_SLOPE    6u
int32_t quorra_measure(const quorra_viewer *viewer, const float *points, size_t count,
                        uint32_t part, char *out, size_t cap, size_t *needed);

/* §12.3.4's miniature for one page. QUORRA_NO_ANSWER for a page with no /Thumb and for one this
 * reader could not decode. `permitted` is a word of QUORRA_THUMBNAIL_* bits, zero for a conformant
 * one; `format` is QUORRA_FORMAT_RGBA8. Size `into` from `bytes`. */
int32_t quorra_thumbnail_read(const quorra_viewer *viewer, size_t page, quorra_thumbnail **thumbnail);
void    quorra_thumbnail_free(quorra_thumbnail *thumbnail);
int32_t quorra_thumbnail_info(const quorra_thumbnail *thumbnail, uint32_t *width, uint32_t *height,
                            uint32_t *format, size_t *bytes, uint32_t *permitted);
int32_t quorra_thumbnail_copy(const quorra_thumbnail *thumbnail, uint8_t *into, size_t cap,
                            size_t *written);

/* §9.10.2's counts, ONE ENTRY PER PAGE the arrangement is showing, exactly as the reports above
 * are. `entry` indexes this and quorra_readback_page says which page an entry is about. */
size_t  quorra_readback_pages(const quorra_viewer *viewer);
int32_t quorra_readback_page(const quorra_viewer *viewer, size_t entry, size_t *page);
int32_t quorra_readback_count(const quorra_viewer *viewer, size_t entry, uint32_t which,
                            size_t *count);
uint32_t    quorra_shortfall_kind_count(void);
const char *quorra_shortfall_kind_name(uint32_t which);

/* §9.10.1's text of each page on the screen, ONE ENTRY PER PAGE as the counts above are, in the
 * order the content stream showed it: the characters quorra_find_matches searches. A READING, so it
 * answers at every restriction level (ADR 2844); text bound for a clipboard or a file is Table 22
 * bit 5's copy, asked by quorra_copy and read back by quorra_selection_copy_text. quorra_page_text
 * is the two-call idiom: size with out = NULL, then copy. */
size_t  quorra_text_pages(const quorra_viewer *viewer);
int32_t quorra_text_page(const quorra_viewer *viewer, size_t entry, size_t *page);
int32_t quorra_page_text(const quorra_viewer *viewer, size_t entry, char *out, size_t cap,
                         size_t *needed);

/* §12.5.6.14's open popup windows on the page being shown, in /Annots order. Only the OPEN ones:
 * Table 186's /Open says which start that way, and quorra_activate on the parent annotation changes
 * it — §12.5.1's "[w]hen the user activates the annotation by clicking it, it exhibits its
 * associated object, such as by opening a popup window displaying a text note". */
int32_t quorra_popups_read(const quorra_viewer *viewer, quorra_popups **popups);
void    quorra_popups_free(quorra_popups *popups);
size_t  quorra_popups_len(const quorra_popups *popups);
/* The popup, and Table 186's /Parent where it names one — the first is what quorra_activate closes
 * the window with, the second is the markup annotation the note belongs to. */
int32_t quorra_popup_object(const quorra_popups *popups, size_t index, uint32_t *number,
                          uint16_t *generation, bool *has_parent, uint32_t *parent_number,
                          uint16_t *parent_generation);
/* The text note a person retypes this window's text into — §12.5.6.14's popup "shall be used for
 * editing the parent's text" — which quorra_set_note_text names back. QUORRA_NO_ANSWER for a window
 * whose text this program does not retype: offer that one no keyboard (ADR 1726). */
int32_t quorra_popup_note(const quorra_popups *popups, size_t index, uint32_t *number,
                        uint16_t *generation);
/* Eight floats, [x0, y0, … x3, y3], y downwards, in device pixels of the viewport. */
int32_t quorra_popup_quad(const quorra_popups *popups, size_t index, float *into);
int32_t quorra_popup_text(const quorra_popups *popups, size_t index, uint32_t which, char *out,
                        size_t cap, size_t *needed);
/* Table 166's /C, "[t]he title bar of the annotation's popup window", as three floats, its DeviceRGB
 * components. QUORRA_NO_ANSWER where none is stated, which is not the same as black. */
int32_t quorra_popup_colour(const quorra_popups *popups, size_t index, float *into);
/* §12.5.6.2's threaded replies. Table 172 makes it a `shall` that replies are not displayed
 * "individually but together in the form of threaded comments", so a reply has no window of its
 * own: it is a comment under the note it answers, and these three are where it is. `depth` is 1
 * for a reply to the window's own note, 2 for a reply to that reply. `which` takes the same
 * QUORRA_NOTE_* codes as quorra_popup_text. */
int32_t quorra_popup_reply_count(const quorra_popups *popups, size_t index, size_t *into);
int32_t quorra_popup_reply_object(const quorra_popups *popups, size_t index, size_t reply,
                                  uint32_t *number, uint16_t *generation, size_t *depth);
int32_t quorra_popup_reply_text(const quorra_popups *popups, size_t index, size_t reply,
                                uint32_t which, char *out, size_t cap, size_t *needed);
/* Table 172's /RC — "[a] rich text string ... that shall be displayed in the popup window when the
 * annotation is opened" — as RUNS, not as the XHTML (ADR 1655): the string is the document's, and
 * a caller handed it would parse chapter 27 again with a cascade of its own. `note` is 0 for the
 * window's own and reply + 1 for a reply's, so walk 0..=reply_count. QUORRA_NO_ANSWER is a note you
 * draw from quorra_popup_text alone. `unapplied` counts what this program does not carry out: say
 * each phrase under the note, and add what your own toolkit cannot set. Characters and family
 * names are the document's and NEVER markup — escape them before a toolkit that reads markup. */
int32_t quorra_popup_rich(const quorra_popups *popups, size_t index, size_t note,
                          size_t *paragraphs, size_t *unapplied);
int32_t quorra_popup_rich_paragraph(const quorra_popups *popups, size_t index, size_t note,
                                    size_t paragraph, quorra_rich_paragraph *into);
int32_t quorra_popup_rich_run(const quorra_popups *popups, size_t index, size_t note,
                              size_t paragraph, size_t piece, quorra_rich_run *into);
int32_t quorra_popup_rich_tabs(const quorra_popups *popups, size_t index, size_t note,
                               size_t paragraph, quorra_rich_tabs *into);
int32_t quorra_popup_rich_tab(const quorra_popups *popups, size_t index, size_t note,
                              size_t paragraph, size_t stop, quorra_rich_tab *into);
int32_t quorra_popup_rich_leader(const quorra_popups *popups, size_t index, size_t note,
                                 size_t paragraph, size_t stop, quorra_rich_leader *into);
/* A use-content leader's characters; QUORRA_NO_ANSWER for any other pattern. */
int32_t quorra_popup_rich_leader_text(const quorra_popups *popups, size_t index, size_t note,
                                      size_t paragraph, size_t stop, char *out, size_t cap,
                                      size_t *needed);
/* Where each whole repetition of a leader starts across the room a tab advanced, from..to, on a grid
 * from the paragraph's left margin so that leaders on different lines line up; `cycle` is the larger
 * of the leader's width and the pattern's own as you measure it. Two-call idiom over floats:
 * `needed` is the count. A rule's (left, width) pieces come in pairs, `needed` twice their count. */
int32_t quorra_leader_cycles(float from, float to, float margin, float cycle, float *out,
                             size_t cap, size_t *needed);
int32_t quorra_rule_pieces(uint32_t style, float thickness, float from, float to, float margin,
                           float *out, size_t cap, size_t *needed);
/* A piece's characters; a '\n' is XHTML's br, where the line ends whatever the width, and a '\t'
 * advances one tab stop (quorra_rich_tabs). */
int32_t quorra_popup_rich_text(const quorra_popups *popups, size_t index, size_t note,
                               size_t paragraph, size_t piece, char *out, size_t cap,
                               size_t *needed);
int32_t quorra_popup_rich_family(const quorra_popups *popups, size_t index, size_t note,
                                 size_t paragraph, size_t piece, size_t family, char *out,
                                 size_t cap, size_t *needed);
int32_t quorra_popup_rich_unapplied(const quorra_popups *popups, size_t index, size_t note,
                                    size_t which, char *out, size_t cap, size_t *needed);

/* §14.7's logical structure for every page the arrangement is showing. Zero nodes for an untagged
 * page is an ANSWER rather than a silence: §14.7 leaves a producer free to state no structure, and
 * inventing a reading order for one would be a guess where a person is entitled to the author's
 * answer. */
int32_t quorra_structure_read(const quorra_viewer *viewer, quorra_structure **structure);
void    quorra_structure_free(quorra_structure *structure);
size_t  quorra_structure_pages(const quorra_structure *structure);
int32_t quorra_structure_page(const quorra_structure *structure, size_t entry, size_t *page,
                            size_t *nodes);
/* How many annotations a person can reach on this page that no element names: every field, link and
 * note of an untagged page, and what a tagged page's structure left out. They are nodes as well,
 * numbered from quorra_structure_page's `nodes` on, in §12.5.1's tab order: a loop to
 * `nodes + count` reads them with the functions below. A new function, so QUORRA_ABI_VERSION did
 * not move (ADR 10055). */
int32_t quorra_structure_unreached(const quorra_structure *structure, size_t entry, size_t *count);
/* QUORRA_STRUCTURE_CUT_* bits: which bounds cut this entry's tree, zero where it was read whole. A
 * new function, so QUORRA_ABI_VERSION did not move (ADR 8974). */
int32_t quorra_structure_cut(const quorra_structure *structure, size_t entry, uint32_t *cut);
/* `has_parent` is false for a root. `substituted` is the one to ACT on rather than display:
 * §14.9.3 makes /Alt "a complete (or whole) word or phrase substitution for the current element"
 * and §14.9.5 says the same of /E, so an element stating one has said what to speak INSTEAD of its
 * content — descend anyway and it is read twice. `has_scope` is false for everything that is not a
 * TH, and for a TH this reader could place in no grid, which is us saying we do not know. */
int32_t quorra_structure_node(const quorra_structure *structure, size_t entry, size_t node,
                            size_t *parent, bool *has_parent, bool *substituted, uint32_t *scope,
                            bool *has_scope);
int32_t quorra_structure_text(const quorra_structure *structure, size_t entry, size_t node,
                            uint32_t which, char *out, size_t cap, size_t *needed);
/* Where the element's own text was drawn, as a quorra_quads you free. Empty for an element whose
 * content drew no text — a figure, a table cell holding an image — which is a statement about our
 * text layer rather than about the element, and is why quorra_structure_box is beside it. */
int32_t quorra_structure_quads(const quorra_structure *structure, size_t entry, size_t node,
                             quorra_quads **quads);
/* Four floats, [x0, y0, x1, y1]. QUORRA_NO_ANSWER where the node has no rectangle of that kind. */
int32_t quorra_structure_box(const quorra_structure *structure, size_t entry, size_t node,
                           uint32_t which, float *into);
/* §14.8.4.8.3's header cells for this element, as indices into THIS PAGE's node list. */
int32_t quorra_structure_headers(const quorra_structure *structure, size_t entry, size_t node,
                               size_t *count);
int32_t quorra_structure_header(const quorra_structure *structure, size_t entry, size_t node,
                              size_t header, size_t *cell);
/* The element's own text again, one line at a time, with each character code's place — which is
 * what AT-SPI's org.a11y.atspi.Text asks for and what QUORRA_ELEMENT_NAME cannot answer. A name is
 * one string for a whole paragraph, so a client can read it or not read it; moving a caret through
 * it by character, by word or by line needs to know where each character begins and which
 * characters share a line.
 *
 * NOT §14.9's substitutions, and that is the point: QUORRA_ELEMENT_NAME applies /Alt and /E, and
 * these do not — a caret moves over what is on the page, and a phrase that replaces the content has
 * no glyphs whose positions could be reported. So an element stating one has zero lines here, which
 * is the same thing quorra_structure_node's `substituted` says. */
int32_t quorra_structure_lines(const quorra_structure *structure, size_t entry, size_t node,
                             size_t *count);
/* One line's text and how many character codes produced it, in one call: the character byte counts
 * below sum to the length of this string, so an offset into the text and an index into the
 * characters convert into each other without either side guessing. */
int32_t quorra_structure_line(const quorra_structure *structure, size_t entry, size_t node, size_t line,
                            size_t *characters, char *out, size_t cap, size_t *needed);
/* One character code's share of a line: how many bytes of the line's text it produced, and where
 * its glyph is, `into`'s four floats, [x0, y0, x1, y1] in the viewport's device pixels. THE UNIT IS THE CODE, not the
 * character: a code mapped through /ToUnicode to a several-character string — a ligature read back
 * as "ffi" — drew one glyph in one place, and splitting its box into thirds would invent positions
 * the file does not state. */
int32_t quorra_structure_character(const quorra_structure *structure, size_t entry, size_t node,
                                 size_t line, size_t character, size_t *bytes, float *into);
/* An untagged page's text — or a page the document's structure does not reach — which is what a
 * host reads to a person where quorra_structure_page answers zero nodes: its order as a
 * QUORRA_DRAWN_*, and how many lines. Either out-parameter may be NULL. (ADRs 3993, 4464, 9401.) */
int32_t quorra_structure_drawn(const quorra_structure *structure, size_t entry, int32_t *order,
                             size_t *lines);
/* One line of that text, under quorra_structure_line's convention. */
int32_t quorra_structure_drawn_line(const quorra_structure *structure, size_t entry, size_t line,
                                  size_t *characters, char *out, size_t cap, size_t *needed);
/* Table 380's decoration and position as they reach the element's own text: a QUORRA_DECORATION_*,
 * a QUORRA_POSITION_*, and /TextDecorationColor as three floats in 0..1 where the element or an
 * ancestor states one. `has_colour` false writes nothing into `colour`: the entry's default is "the
 * current fill colour in effect at the start of its associated content", which our readback does
 * not carry, so you are told we do not know rather than handed a colour we made up. SET THEM ON THE
 * ELEMENT'S OWN LINES AND NOWHERE ELSE: each entry was resolved by its own reach — a decoration
 * "shall not apply to nested BLSEs" — and a platform that inherits text attributes down its own
 * tree would carry a paragraph's underline into the block inside it. A new function rather than a
 * wider quorra_structure_node, so QUORRA_ABI_VERSION did not move (ADR 2422). */
int32_t quorra_structure_style(const quorra_structure *structure, size_t entry, size_t node,
                             uint32_t *decoration, uint32_t *position, float *colour,
                             bool *has_colour);
/* Table 379's alignment and Table 378's background as they reach the element's own text: a
 * QUORRA_ALIGNMENT_*, and /BackgroundColor as three floats in 0..1. ALIGNMENT_NONE is nothing
 * stated on the way up, not the cell's Start default, which parameterises a layout process we do
 * not run; it is also an edge a vertical writing mode leaves with no page side. The background is
 * the element's own fill or the nearest stated above it, which shows through an element "treated
 * as if its background were transparent"; `has_background` false writes nothing into `background`
 * and means the page shows through. SET THEM ON THE ELEMENT'S OWN LINES, as
 * quorra_structure_style's (ADRs 3191, 3278). */
int32_t quorra_structure_layout(const quorra_structure *structure, size_t entry, size_t node,
                              uint32_t *alignment, float *background, bool *has_background);
/* One run of the languages inside a node's name (ISO 32000-2 §14.9.2.3: a marked-content sequence
 * inside the element may state its own): the byte of the name it starts at into `start` (may be
 * NULL) and its BCP 47 tag in the two-call idiom, "" for the unknown language. QUORRA_OUT_OF_RANGE
 * past the last run, and at the first where the whole name is in QUORRA_ELEMENT_LANGUAGE's language;
 * otherwise the first run starts at 0. New functions, so QUORRA_ABI_VERSION did not move (ADR 8950). */
int32_t quorra_structure_language_run(const quorra_structure *structure, size_t entry, size_t node,
                                    size_t run, size_t *start, char *out, size_t cap,
                                    size_t *needed);
/* The same runs over one line of quorra_structure_line, `start` a byte of the line's text: set each
 * as the language of the characters it covers, which is what a speech synthesiser reads. */
int32_t quorra_structure_line_language_run(const quorra_structure *structure, size_t entry,
                                         size_t node, size_t line, size_t run, size_t *start,
                                         char *out, size_t cap, size_t *needed);

/* §12.3.5's portable collection, where the catalogue states one — QUORRA_NO_ANSWER otherwise, which
 * is every document in this project's corpora. The clause is a `shall` on a viewer: "[i]f this
 * dictionary is present in a PDF document, the interactive PDF processor shall present the
 * document as a portable collection." */
int32_t quorra_collection_read(const quorra_viewer *viewer, quorra_collection **collection);
void    quorra_collection_free(quorra_collection *collection);
int32_t quorra_collection_view(const quorra_collection *collection, uint32_t *view);
/* §12.3.5.1's outcome, and the /EmbeddedFiles key for QUORRA_INITIAL_EMBEDDED — which is what
 * quorra_extract takes. Empty for the three outcomes that name no file. */
int32_t quorra_collection_initial(const quorra_collection *collection, uint32_t *kind, char *out,
                                size_t cap, size_t *needed);
/* Table 155's columns, already in /O order — "[t]he relative order of the field name in the user
 * interface" — with a field stating none after every field that states one. Zero columns is a
 * PERMISSION rather than a gap: Table 153 says an absent schema lets a processor "choose useful
 * defaults that are known to exist in a file specification dictionary". */
int32_t quorra_collection_columns(const quorra_collection *collection, size_t *count);
int32_t quorra_collection_column(const quorra_collection *collection, size_t index, uint32_t *kind,
                               bool *in_the_item, int64_t *order, bool *has_order,
                               uint32_t *flags);
int32_t quorra_collection_column_text(const quorra_collection *collection, size_t index,
                                    uint32_t which, char *out, size_t cap, size_t *needed);
/* §12.3.5.2's folder tree, flattened depth first with a depth on each row, exactly as the outline
 * is. The /ID is "a non-negative integer value representing the unique folder identification
 * number". */
int32_t quorra_collection_folders(const quorra_collection *collection, size_t *count);
int32_t quorra_collection_folder(const quorra_collection *collection, size_t index, uint32_t *id,
                               uint32_t *depth, bool *has_thumbnail);
int32_t quorra_collection_folder_text(const quorra_collection *collection, size_t index,
                                    uint32_t which, char *out, size_t cap, size_t *needed);
/* Which folder an /EmbeddedFiles key names, and the file name inside it — §12.3.5.2's own grammar,
 * and the one piece of the clause you could not compute for yourself: holding a folder tree and a
 * file list is no use without it. A key naming no folder is a file at the root: QUORRA_NO_ANSWER,
 * with the key copied out unchanged so that one loop does for both. Takes no viewer, because it is
 * a fact about a string. */
/* Table 153's /Sort applied: how many /EmbeddedFiles keys it put in an order, and the key at one
 * place in it. Zero keys is a document stating no /Sort, and the /EmbeddedFiles tree's own order
 * — which is quorra_attachments_read's — then stands. The key is the tree's, folder number and
 * all, so it matches a quorra_attachments_read row's label and quorra_extract by string (ADR 1168). */
int32_t quorra_collection_ordered(const quorra_collection *collection, size_t *count);
int32_t quorra_collection_order_key(const quorra_collection *collection, size_t index, char *out,
                       size_t cap, size_t *needed);
/* Table 158's /Direction N: whether the entire window region is the file navigation view's.
 * Non-zero where the document asked for it, zero otherwise — including where /View is H, since a
 * view the document asked to hide is not one a window is dedicated to. The rest of the split
 * dictionary does not cross: H, V and /Position place a splitter bar in an initial view this
 * library draws nothing of (ADRs 1168, 1252). */
int32_t quorra_collection_whole_window(const quorra_collection *collection, uint32_t *whole);
/* §12.3.6's preview picture for one attachment, by its /EmbeddedFiles key: that file's own first
 * page's §12.3.4 /Thumb, which is the one picture of a document's page the standard defines. The
 * same handle quorra_thumbnail_read produces, so quorra_thumbnail_info, _copy and _free serve
 * both. QUORRA_NO_ANSWER where the tree holds no such key, and where the attachment states no
 * /Thumb — which is most attachments (ADR 1251). */
int32_t quorra_attachment_preview_read(const quorra_viewer *viewer, const char *name,
                       quorra_thumbnail **thumbnail);
/* §12.3.6's navigator: how many named layouts it states, and each in the document's own order of
 * preference. Zero layouts is a collection stating no /Navigator. */
int32_t quorra_collection_layouts(const quorra_collection *collection, size_t *count);
int32_t quorra_collection_layout(const quorra_collection *collection, size_t index, uint32_t *kind,
                       char *out, size_t cap, size_t *needed);
int32_t quorra_collection_folder_of(const char *key, uint32_t *id, char *out, size_t cap,
                                  size_t *needed);

/*
 * quorra_window: a native window's toolkit-free half, driven from C (RFC 0010 section 3.2a, ADR
 * 2088). Where the calls above hand a caller viewer-core's messages and leave the loop to it, a
 * window holds the loop the three toolkit windows share: the document opened on a thread of its
 * own and joined at the first resize, every page drawn on the drawing thread, a tick at the
 * interval the window states, a key acted on as every window acts on it, §7.6.4.1's prompt and the
 * one question at the reader's ask level put and answered.
 *
 * NOTHING CALLS BACK. What the window owes its caller — a sentence for the status line, the page
 * area drawn again, the title, a prompt, a question, the clipboard — is a record in an owned batch
 * the caller takes after every other quorra_window_* call, acts on in order, and frees. A record
 * that only says "again" appears once per batch, and a later title replaces an earlier one where
 * it stood.
 *
 * The loop, whole:
 *   quorra_window_open(path, NULL, &window), or quorra_window_open_under with the levels the
 *   host states;
 *   on every resize:   quorra_window_resize(window, width, height, scale);
 *   on every key:      quorra_window_press(window, QUORRA_KEY_*, shift, command, &act, &by), or
 *                      quorra_window_press_held where the system tells of Alt,
 *                      and do `act` where it is not QUORRA_ACT_NOTHING;
 *   on the pointer:    quorra_window_keys(window, shift, command, false), then
 *                      quorra_window_pointer(window, x, y, QUORRA_POINTER_*, &over_link);
 *   on the wheel:      quorra_window_wheel(window, dx, dy, x, y, NULL) (a scroll bar:
 *                      quorra_window_scroll(window, dx, dy)), and with Control held
 *                      quorra_window_zoom_wheel(window, travel, QUORRA_WHEEL_*, x, y, &steps);
 *   on the timer:      quorra_window_tick(window);
 *   when the loop is idle: quorra_window_idle(window);
 *   on hiding, showing: quorra_window_shown(window, shown);
 *   on a resize and a move to another display: quorra_window_refresh(window, millihertz);
 *   after each of those: quorra_window_take_owed(window, &owed), act on each record,
 *                      quorra_owed_free(owed), and arm the timer at quorra_window_interval(window)
 *                      milliseconds, or stop it at -1;
 *   on a repaint:      quorra_owed_repaint says what changed: on QUORRA_REPAINT_FRAMES or
 *                      _PLACES quorra_window_frame_count and quorra_window_frame, and
 *                      quorra_window_frame_copy for each picture quorra_owed_repaint_fresh calls
 *                      fresh; on QUORRA_REPAINT_MARKS the marks over them —
 *                      quorra_window_selection_quads, quorra_window_find_matches,
 *                      quorra_window_highlight_quads, quorra_window_focused_annotation,
 *                      quorra_window_traced_path and quorra_window_held_annotation — and
 *                      quorra_window_presented once the pixels
 *                      are on the screen. A call that changed none of them owes no repaint;
 *                      on QUORRA_REPAINT_PICTURE a clip's picture, quorra_window_picture and
 *                      quorra_window_picture_copy, drawn over the pages, or taken down where
 *                      quorra_window_picture answers QUORRA_NO_ANSWER;
 *   on PANELS:         the rows again, quorra_window_outline_read and the four _read beside it;
 *   on CONTROLS:       the controls over the page rebuilt from quorra_window_fields_read, each
 *                      committed with quorra_window_set_field_text, _set_field_options,
 *                      _clear_field, _commit_field or _toggle_field; a push-button is the page's,
 *                      and a row's object is quorra_window_activate's; once they are placed or
 *                      moved, each one's size against its rectangle told with
 *                      quorra_window_controls_measured;
 *   on POPUPS:         quorra_window_popups_read; on STRIP: quorra_window_document_count;
 *   on ARCHIVE, SCRIPT and PRINT: the chooser, the script's dialogue and the print dialogue,
 *                      answered with quorra_window_archive, quorra_window_answer_script and
 *                      quorra_window_print_finish (ADR 2121).
 *
 * What a record says is "again"; what it changed to is read with the same handles the calls
 * above hand over — a quorra_outline, a quorra_panel, quorra_fields, quorra_popups, quorra_quads,
 * quorra_matches, a quorra_thumbnail — read and freed with their own accessors (ADR 2104).
 *
 * QUORRA_OWED_KIND_COUNT is not part of quorra_abi_check, whose signature is frozen; compare it
 * with quorra_owed_kind_count() at startup beside that call, and name a kind with no arm with
 * quorra_owed_kind_name rather than dropping it.
 */
typedef struct quorra_window quorra_window;
typedef struct quorra_owed quorra_owed;

#define QUORRA_OWED_SAID       0u  /* quorra_owed_text: a sentence for the status line */
#define QUORRA_OWED_REPAINT    1u  /* the page area, drawn again from the window's frames */
#define QUORRA_OWED_TITLE      2u  /* quorra_owed_text: the title bar */
#define QUORRA_OWED_PASSWORD   3u  /* §7.6.4.1's prompt for quorra_owed_document; the question, a
                                    * line feed, the attempt counted; quorra_window_password */
#define QUORRA_OWED_QUESTION   4u  /* the reasons, an empty line, the choice; its title and its
                                    * two buttons' words are quorra_owed_question_label's;
                                    * numbered by quorra_owed_question for
                                    * quorra_window_answer_question */
#define QUORRA_OWED_CLIPBOARD  5u  /* quorra_owed_text, for the platform's clipboard */
#define QUORRA_OWED_BEEP       6u  /* app.beep: the display's one system sound */
#define QUORRA_OWED_PANELS     7u  /* panels are built again: those
                                    * quorra_owed_panel_remade names, or all of them */
#define QUORRA_OWED_CHROME     8u  /* the chrome, as Table 29's /PageMode and §12.2 now permit */
#define QUORRA_OWED_PLACE      9u  /* Table 147's /FitWindow or /CenterWindow: quorra_window_place */
#define QUORRA_OWED_CONTROLS  10u  /* controls over the page are rebuilt, not moved: those
                                    * quorra_owed_control_remade names, or all of them. It names
                                    * none where a field holds another value, an undo's or a
                                    * script's among them, or where a change that waited is made
                                    * or given up (QUORRA_FIELD_CHANGE_WAITS): the fields are read
                                    * again and their values shown */
#define QUORRA_OWED_POPUPS    11u  /* §12.5.6.14's open popup windows changed, or one moved */
#define QUORRA_OWED_STRIP     12u  /* the strip of open documents: one added, closed, or brought
                                    * to the front */
#define QUORRA_OWED_ARCHIVE   13u  /* ISO 19005's chooser: its title, a line feed, its sentence;
                                    * quorra_owed_archive; quorra_window_archive, or the three steps
                                    * in its place by quorra_window_archive_steps_open */
#define QUORRA_OWED_SCRIPT    14u  /* app.alert or app.response for quorra_owed_document: the
                                    * dialogue's title; quorra_owed_script_question and
                                    * quorra_owed_script_text; quorra_window_answer_script */
#define QUORRA_OWED_SCRIPT_WITHDRAWN 15u  /* that document's script question was withdrawn
                                           * unanswered: close its dialogue */
#define QUORRA_OWED_PRINT     16u  /* §7.6.4.2's bit 3 let a print through: the sentence;
                                    * quorra_owed_print; quorra_window_print_finish. Owed only
                                    * once the job's losses are held at QUORRA_POLICY_PRINT_LOSSES'
                                    * level: a QUESTION first at ASK, nothing at REFUSE (ADR 4829) */
#define QUORRA_OWED_LIST_OPENS 17u  /* display that choice field's drop-down list now: the field's
                                     * name; quorra_window_opened_list once shown (ADR 2791) */
#define QUORRA_OWED_OPEN_FILE 18u   /* quorra_owed_text: a file's path, for the platform's opener;
                                     * quorra_window_open_failed where it was not opened (ADR 3217) */
#define QUORRA_OWED_OPEN_URI  19u   /* quorra_owed_text: a media clip's URL or a §12.6.4.8 link's
                                     * URI, for the platform's opener; quorra_window_open_failed
                                     * where not opened (ADRs 3217, 3280) */
#define QUORRA_OWED_PREFERENCES 20u /* quorra_owed_text: the annotation author, a line feed, the
                                     * memo budget in MiB, a line feed, the typing language's
                                     * BCP 47 tag (empty for none);
                                     * quorra_window_preferences_typing, or
                                     * quorra_window_preferences for the first two (ADRs 4191,
                                     * 4991, 5039). A caller that shows every setting reads
                                     * quorra_window_list_read(QUORRA_ACT_PREFERENCES) instead */
#define QUORRA_OWED_FRESH_COPY 21u /* quorra_owed_text: the default answer's label, a line feed,
                                   * the revision 6 answer's label, a line feed, the chooser's
                                   * words; quorra_window_fresh_copy and
                                   * quorra_window_fresh_copy_revision6 (ADRs 4219, 4331) */
#define QUORRA_OWED_TYPING_LANGUAGE 22u /* quorra_owed_text: the title, a line feed, the question,
                                        * a line feed, the entry's starting text, a line feed, why
                                        * it was put again (empty the first time); the first save
                                        * that would state the language is held for it;
                                        * quorra_window_typing_language (ADR 5125). Both empty:
                                        * the library read nothing, and a host starts the entry on
                                        * its platform's reading, on Windows the window thread's
                                        * keyboard layout (ADR 5181) */
#define QUORRA_OWED_FREE_TEXT 23u /* quorra_owed_text: what the free text annotation the person
                                  * drew or pressed on says now; quorra_window_set_free_text is the
                                  * answer, null where the editor was closed (ADRs 4148, 8430) */
#define QUORRA_OWED_CLOSE 24u /* close the window and free it: the person answered that work in no
                              * file is not to be saved (ADR 10054) */
#define QUORRA_OWED_SETTINGS 25u /* another window of this person's changed a setting: a list of
                                 * settings that is up is read again, quorra_window_list_again */
#define QUORRA_OWED_NOTE_BOX 26u /* the box of a note came, went, says something else or stands
                                 * elsewhere: quorra_window_note_box_read */
#define QUORRA_OWED_MARKED_BAR 27u /* the bar at the marked words: quorra_owed_marked_bar says what
                                   * becomes of it */
#define QUORRA_OWED_COMMENTS 28u /* the list of comments, while it is in sight, has something else to say:
                                 * quorra_window_comments_read */
#define QUORRA_OWED_FILE_OPENED 29u /* quorra_owed_text: the path of a file whose first page is up and which
                                    * the person wants remembered, for the list of files the caller's
                                    * system keeps. Owed only after their yes (ADR 11444) */
#define QUORRA_OWED_FILE_FORGOTTEN 30u /* quorra_owed_text: the path of a file to be gone from that list */
#define QUORRA_OWED_SIGNATURE_STRIP 31u /* the strip that says who signed, or what is drawn over the page for it,
                                   * is another: quorra_window_signature_strip_read */
#define QUORRA_OWED_FINDS 32u /* what the find bar says beside its words is another, or the list of finds has
                              * something else to say: quorra_window_find_standing and, while the list is in
                              * sight, quorra_window_finds_read */
#define QUORRA_OWED_SMALLER 33u /* the dialogue of *Make Smaller* came, went or says something else:
                                * quorra_window_smaller_read, QUORRA_NO_ANSWER for one that is to go */
#define QUORRA_OWED_SHOW_FILE 34u /* quorra_owed_text: the path of a file this window wrote, to be shown where it
                                  * lies. This and the next two are owed only for the bits of
                                  * quorra_window_hands (ADR 11659) */
#define QUORRA_OWED_SEND_FILE 35u /* quorra_owed_text: the path of one that is to go to the program for mail */
#define QUORRA_OWED_BEGIN_ERRAND 36u /* quorra_owed_text: the path of the file the errand quorra_owed_errand gives
                                     * begins with, in a window beside this one */
#define QUORRA_OWED_KIND_COUNT 37u

/* What a REPAINT record changed since the caller was last told, quorra_owed_repaint's bits
 * (ADR 2168). */
#define QUORRA_REPAINT_FRAMES  1u  /* a picture's pixels, or how many pictures there are */
#define QUORRA_REPAINT_PLACES  2u  /* where a picture is shown, or at what extent */
#define QUORRA_REPAINT_MARKS   4u  /* the selection, the occurrences, Annex O's highlight, §12.5.1's
                                    * focus or §12.9's traced path */
#define QUORRA_REPAINT_PICTURE 8u  /* a clip's picture came up, a new one is due, it moved, or it
                                    * came down (ADR 3578) */

/*
 * The reader's levels a window opens under (RFC 0010 section 5, ADR 2120), stated before it opens
 * on a handle built one call at a time — no struct crosses, so a policy added later is a constant
 * an old caller never passes. A new handle holds what a window with no command line holds: every
 * restriction off but QUORRA_RESTRICTED_ENFORCE at WARN and QUORRA_RESTRICTED_READ_ONLY at ON, a
 * link, a remote document, an embedded one, a submission and a print's losses at ASK, scripts at
 * REFUSE (off) and the separation simulation off.
 *
 * quorra_settings_take and quorra_settings_take_next read a command-line word as quorra,
 * quorra-gtk, quorra-qt and quorra-confined read theirs, so a host with a command line takes the
 * same words with the same refusals; quorra_settings_set and quorra_settings_restrict set the same
 * levels by number, and quorra_settings_reader, _accept_unknown_revocation,
 * _accept_phased_out_suites, _real_time_revocation and _archive state the
 * reader's other words — the anchors, the target documents, who is reading, the conversion the
 * archive key asks for (ADR 2156). A new handle states none of them.
 */
typedef struct quorra_settings quorra_settings;
/* Everything the program said, freed with quorra_notices_free. */
typedef struct quorra_notice_list quorra_notice_list;
/* The commands something typed may mean, freed with quorra_commands_free. */
typedef struct quorra_commands quorra_commands;
/* The box of a note, quorra_window_note_box_read's, freed with quorra_note_box_free. */
typedef struct quorra_note_box quorra_note_box;
/* The strip that says who signed, quorra_window_signature_strip_read's, freed with quorra_signature_strip_free. */
typedef struct quorra_signature_strip quorra_signature_strip;
/* What an assistive technology is told of the pages, quorra_window_accessible_read's, freed with
 * quorra_accessible_free. */
typedef struct quorra_accessible quorra_accessible;
/* The list of every comment, quorra_window_comments_read's, freed with quorra_comments_free, and one row
 * of it, quorra_window_comment_read's, freed with quorra_comment_free. */
typedef struct quorra_comments quorra_comments;
typedef struct quorra_comment quorra_comment;
/* The list of every find, quorra_window_finds_read's, freed with quorra_finds_free, and one row of it,
 * quorra_window_find_read's, freed with quorra_find_free. */
typedef struct quorra_finds quorra_finds;
typedef struct quorra_find quorra_find;
/* A dialogue that is a list, quorra_window_list_read's, released with quorra_list_free. */
typedef struct quorra_list quorra_list;
/* The dialogue of *Make Smaller*, quorra_window_smaller_read's, released with quorra_smaller_free. */
typedef struct quorra_smaller quorra_smaller;
/* What a window without a document shows, quorra_start_read's, freed with quorra_start_free. */
typedef struct quorra_start quorra_start;

/* The acts a document asks of this machine, each at a QUORRA_LEVEL_*. */
#define QUORRA_POLICY_LINKS              0u  /* §12.6.4.8: a URI handed to another program */
#define QUORRA_POLICY_REMOTE_DOCUMENTS   1u  /* §12.6.4.3: another PDF file opened beside */
#define QUORRA_POLICY_EMBEDDED_DOCUMENTS 2u  /* §O.2.1's ef: an embedded file opened */
#define QUORRA_POLICY_SUBMISSIONS        3u  /* §12.7.6.2: a form or a fetched fdf sent */
#define QUORRA_POLICY_SCRIPTS            4u  /* a document's scripts run */
#define QUORRA_POLICY_SEPARATIONS        5u  /* §10.8.3's simulation: REFUSE is off, PROCEED on */
#define QUORRA_POLICY_LAUNCHED_DOCUMENTS 6u  /* §12.6.4.6: a document handed to this machine's handler */
#define QUORRA_POLICY_MEDIA_FILES        7u  /* clause 13: a media file handed to this machine's player */
#define QUORRA_POLICY_IMPORT_DATA        8u  /* §12.7.6.4: a file beside the document read into its form */
#define QUORRA_POLICY_FULL_SCREEN        9u  /* Table 29: /PageMode /FullScreen obeyed when it opens */
#define QUORRA_POLICY_PRINT_LOSSES      10u  /* a print job that would leave out a mark (ADR 4829) */
/* Least permissive first, each policy's own four words in their order: refuse, ask, warn, open
 * for a link; refuse ... send for a submission; off, ask, warn, on for scripts, which are the
 * QUORRA_SCRIPTS_* numbers. */
#define QUORRA_LEVEL_REFUSE   0u
#define QUORRA_LEVEL_ASK      1u
#define QUORRA_LEVEL_WARN     2u
#define QUORRA_LEVEL_PROCEED  3u

int32_t quorra_settings_new(quorra_settings **settings);
void quorra_settings_free(quorra_settings *settings);
/* A QUORRA_POLICY_* at a QUORRA_LEVEL_*. QUORRA_WRONG_KIND for a number neither names, and for
 * SEPARATIONS at ASK or WARN; nothing changes. */
int32_t quorra_settings_set(quorra_settings *settings, uint32_t policy, uint32_t level);
/* A QUORRA_RESTRICTED_* operation at a QUORRA_RESTRICT_* level, as quorra_restrict_operation. */
int32_t quorra_settings_restrict(quorra_settings *settings, uint32_t operation, uint32_t level);
/* One command-line word: `*taken` is true where it was one that is whole in itself and is now in
 * force, false where it is none of them: --restrictions=, --ignore-restrictions, --links=,
 * --remote-documents=, --embedded-documents=, --launched-documents=, --media-files=,
 * --import-data=, --full-screen=, --submissions=, --separations=, --print-losses=,
 * --page-layout=, --accept-unknown-revocation, --accept-phased-out-suites and
 * --real-time-revocation. QUORRA_WRONG_KIND where it names no level its word takes, or wants the word after it, with the
 * sentence every window prints from quorra_settings_refusal. */
int32_t quorra_settings_take(quorra_settings *settings, const char *word, bool *taken);
/* One command-line word and the one after it (`next` null at the line's end): `*used` is how many
 * of the two were taken — 0 where `word` is none of the words, 1 where it takes no value, 2 where
 * `next` was its value: --trust-anchors, --reference-files, --reader-name, --reader-title,
 * --reader-organisation, --interface-language, --typing-language, --recipient-certificate,
 * --recipient-key, --trusted-lists, --proxy, --scripts, --archive, --archive-profiles,
 * --annotation-author and --document-memo.
 * QUORRA_WRONG_KIND where it is refused, with quorra_settings_refusal's sentence. */
int32_t quorra_settings_take_next(quorra_settings *settings, const char *word, const char *next,
                                  size_t *used);
/* Why the last word or value was refused; QUORRA_NO_ANSWER where it was not. */
int32_t quorra_settings_refusal(const quorra_settings *settings, char *out, size_t cap,
                                size_t *needed);

/* The reader's words that name a value, for quorra_settings_reader. */
#define QUORRA_READER_TRUST_ANCHORS   0u  /* a directory of PEM or DER certificates: §12.8.1 */
#define QUORRA_READER_REFERENCE_FILES 1u  /* a directory of PDF files: §8.10.4's targets */
#define QUORRA_READER_NAME            2u  /* one more of Table 100's Ind */
#define QUORRA_READER_TITLE           3u  /* one more of Table 100's Ttl */
#define QUORRA_READER_ORGANISATION    4u  /* one more of Table 100's Org */
#define QUORRA_READER_LANGUAGE        5u  /* §8.11.4.4's Language, replacing the last stated */
#define QUORRA_READER_RECIPIENT_CERTIFICATE 6u  /* a DER or PEM certificate: §7.6.5.1's match */
#define QUORRA_READER_RECIPIENT_KEY         7u  /* the DER or PEM private key belonging to it */
#define QUORRA_READER_ANNOTATION_AUTHOR     8u  /* Table 172's /T on annotations the reader adds */
#define QUORRA_READER_DOCUMENT_MEMO         9u  /* whole MiB a document keeps of what it decoded; 0 none */
/* A QUORRA_READER_* with its value. QUORRA_WRONG_KIND for a number that names none, and for a
 * directory that is not one, with quorra_settings_refusal's sentence; nothing changes. */
int32_t quorra_settings_reader(quorra_settings *settings, uint32_t word, const char *value);
/* Whether a revocation status nobody could establish is accepted (--accept-unknown-revocation). */
int32_t quorra_settings_accept_unknown_revocation(quorra_settings *settings, bool accept);
/* Whether a signature is called valid where ETSI TS 119 312 no longer admits its suite at its
 * best signature time (--accept-phased-out-suites); a new handle withholds the word. */
int32_t quorra_settings_accept_phased_out_suites(quorra_settings *settings, bool accept);
/* Whether the EU qualified level is decided under ETSI TS 119 172-4's 24-hour
 * id-etsi-sarc-realTimeReq rules (--real-time-revocation); a new handle uses realTimeNotReq. */
int32_t quorra_settings_real_time_revocation(quorra_settings *settings, bool required);
/* The conversion the archive key asks for (--archive), as indices into quorra_archive_target's
 * and quorra_archive_profile's lists; either negative for none, which puts up the chooser.
 * QUORRA_OUT_OF_RANGE past either list; nothing changes. */
int32_t quorra_settings_archive(quorra_settings *settings, int32_t target, int32_t profile);
/* Whether the host draws a clip's pictures itself, from quorra_window_picture (RFC 0015 section 6,
 * ADR 3578): a window opened under these settings plays a clip's sound through the sound helper
 * found beside the host's program and shows its pictures, where the helper is there, rather than
 * handing the clip to the host's opener (QUORRA_OWED_OPEN_FILE). Off in a new handle. */
int32_t quorra_settings_show_pictures(quorra_settings *settings, bool shows);
/* A window opened under these settings has each of its documents read by a worker, as
 * quorra_viewer_new_confined has it, with the same `machine_faces` and `wait_ms`; off in a new handle.
 * quorra_window_open_under is then QUORRA_NO_WORKER where the worker is missing. Such a window is looked
 * at as any is: quorra_window_interval asks for quorra_window_tick while a worker is waited for, and what
 * comes of it is owed then. */
int32_t quorra_settings_confined(quorra_settings *settings, bool workers, bool machine_faces,
                                 uint32_t wait_ms);

/* Opens a window on the file at `path`; nothing is drawn until the first quorra_window_resize,
 * which joins the open. `fragment` (Annex O) may be null. QUORRA_UNREADABLE where the file cannot
 * be opened for reading. The window opens at the levels a window with no command line holds. */
int32_t quorra_window_open(const char *path, const char *fragment, quorra_window **window);
/* The same, under what `settings` states: the levels and the reader's other words. The window
 * takes a copy; `settings` stays the caller's. A file in a named directory that is not an anchor
 * or a target document is a SAID record, as the toolkit windows say it. */
int32_t quorra_window_open_under(const char *path, const char *fragment,
                                 const quorra_settings *settings, quorra_window **window);
void quorra_window_free(quorra_window *window);
/* quorra_viewer_confinement of a window. */
int32_t quorra_window_confinement(const quorra_window *window, char *out, size_t cap, size_t *needed);
/* The viewport in device pixels, at `scale` device pixels per logical pixel.
 * QUORRA_NUMBER_OUT_OF_RANGE for an empty viewport or a scale that is not finite and positive. */
int32_t quorra_window_resize(quorra_window *window, uint32_t width, uint32_t height, float scale);
/* The refresh rate of the display the window is on, in millihertz, 0 where the platform states none
 * (a sixtieth of a second is assumed). It is how long a zoom command's old picture is kept before the
 * scaled stand-in takes its place: one refresh of the display. */
int32_t quorra_window_refresh(quorra_window *window, uint32_t millihertz);
/* One look at what runs beside the window, when quorra_window_interval said. */
int32_t quorra_window_tick(quorra_window *window);
/* Milliseconds until the window wants quorra_window_tick, or -1 while nothing runs beside it. */
int32_t quorra_window_interval(const quorra_window *window);
/* The caller's loop has nothing left to do: the page the person comes to next is read on a thread of
 * its own, and quorra_window_tick takes it in when quorra_window_interval says. Nothing is read before
 * the pages on the screen are drawn. A call that leaves the page wanted (a pointer moved, a scroll
 * toward it, a selection) lets the read run, and one that does not (an edit, a jump elsewhere, a
 * search) cancels it. While the person scrolls the window begins the next read itself, so a loop that
 * is never idle during a scroll owes nothing. */
int32_t quorra_window_idle(quorra_window *window);
/* The window was hidden (`shown` false) or shown again: a presentation parks while it is hidden,
 * and the time it was hidden is not time its page was displayed (ISO 32000-2 12.4.4.1). */
int32_t quorra_window_shown(quorra_window *window, bool shown);
/* A key, as a QUORRA_KEY_*, with Shift and the platform's command modifier (Ctrl here, ⌘ on
 * macOS). `*act` is what only the caller's window can do, QUORRA_ACT_NOTHING where the window did
 * all of it; `*by`, where not null, a scroll's distance in logical pixels. QUORRA_WRONG_KIND for a
 * key this build does not define. PRESENT and LEAVE_FULL_SCREEN already update library mode
 * and effective chrome; the returned act still asks the caller for physical window placement. */
int32_t quorra_window_press(quorra_window *window, uint32_t key, bool shift, bool command,
                            uint32_t *act, float *by);
/* A key was let go, or the window lost the keyboard: what a key does for as long as it is held ends.
 * Call it for every key of the page's; one that was not held is nothing. */
int32_t quorra_window_let_go(quorra_window *window);
/* The wheel or a scroll bar, in device pixels. QUORRA_NUMBER_OUT_OF_RANGE where not finite. */
int32_t quorra_window_scroll(quorra_window *window, float dx, float dy);
/* The wheel moved by (dx, dy) device pixels with the pointer at (x, y), device pixels of the
 * viewport: over a clip's picture that Table 291's /F 3 lets overflow its rectangle it scrolls
 * the part shown, the picture's scrolling interface (ISO 32000-2 13.2.5), and anywhere else it
 * moves the view as quorra_window_scroll does. `*picture`, where not null, says whether it was the
 * picture's. QUORRA_NUMBER_OUT_OF_RANGE where a number is not finite. */
int32_t quorra_window_wheel(quorra_window *window, float dx, float dy, float x, float y,
                            bool *picture);
/* Control and the wheel, which magnify in every window: whole zoom steps about (x, y), the
 * pointer in device pixels of the viewport, which stays where it is on the page. `travel` is the
 * wheel turned away from the person, in a QUORRA_WHEEL_* unit; the fraction of a step a
 * high-resolution wheel leaves is carried to the next call. `*steps`, where not null, is the steps
 * taken, positive in. QUORRA_WRONG_KIND for a unit this build does not define, and
 * QUORRA_NUMBER_OUT_OF_RANGE where a number is not finite. */
#define QUORRA_WHEEL_LINES  0u  /* lines, a mouse wheel's notch being one */
#define QUORRA_WHEEL_PIXELS 1u  /* a touchpad's drag, in device pixels */
int32_t quorra_window_zoom_wheel(quorra_window *window, float travel, uint32_t unit, float x,
                                 float y, int32_t *steps);
/* What the keyboard holds: Shift, the platform's command modifier (Control here, Command on
 * macOS) and whether an arrow key is making a choice field's selection, which a script reads at
 * its event. Send it before every pointer action and key; the window tells the core only what
 * changed. */
int32_t quorra_window_keys(quorra_window *window, bool shift, bool modifier, bool arrows);
/* The pointer at (x, y) in device pixels of the viewport, as a QUORRA_POINTER_*. `*over_link`,
 * where not null, is whether it is now over §12.5.6.5's activation region — the cursor to show.
 * §12.9's measuring takes a press, where it is on. A press on the controller bar of the clip whose
 * picture is shown — the bottom 20 pixels of its annotation's rectangle, its button the first 20
 * from the left — is the bar's, and pauses or resumes the clip (ADR 3610). */
int32_t quorra_window_pointer(quorra_window *window, float x, float y, uint32_t action,
                              bool *over_link);
/* Annex O's search for `needle` through the document, from the page in front; the pages after the
 * first are read on the window's tick, each step said. quorra_window_find_stop ends it. */
int32_t quorra_window_find(quorra_window *window, const char *needle, bool backward);
int32_t quorra_window_find_stop(quorra_window *window);
/* The strip of open documents: how many, what each is called, which is in front, and choosing one
 * (QUORRA_OUT_OF_RANGE for an index it does not hold). The fields changed in the document left are
 * committed in it first, so a caller sends no commit of its own for a control the change takes
 * away: by then the name is the other document's (ADR 9752). */
size_t quorra_window_document_count(const quorra_window *window);
int32_t quorra_window_document_label(const quorra_window *window, size_t index, char *out,
                                     size_t cap, size_t *needed);
size_t quorra_window_focused_document(const quorra_window *window);
int32_t quorra_window_choose_document(quorra_window *window, size_t index);
/* A file chooser's answer: the file at `path` opens in a tab of its own beside the others. */
int32_t quorra_window_open_beside(quorra_window *window, const char *path);
/* The same, behind the document in front, which stays there: the later of several files named at once. */
int32_t quorra_window_open_behind(quorra_window *window, const char *path);
/* Closes the document in front. `*last` is true where it was the only one, which is closing the
 * window: nothing is closed, and freeing the window is the caller's. Where it holds work that is in
 * no file, `*last` is false, nothing is closed, and a QUORRA_OWED_QUESTION is owed: its yes closes
 * the document, and the window as a QUORRA_OWED_CLOSE where it was the only one (ADR 10054). */
int32_t quorra_window_close_document(quorra_window *window, bool *last);
/* The window's own close button was pressed. `*may` is true where the caller closes the window now;
 * false where a document in any tab holds work that is in no file, and a QUORRA_OWED_QUESTION is
 * owed instead, whose yes is owed back as a QUORRA_OWED_CLOSE. A caller that must close, the
 * session ending, frees the window and asks nothing (ADR 10054). */
int32_t quorra_window_closing(quorra_window *window, bool *may);
/* The answer to a QUORRA_OWED_PASSWORD: the password typed, or null for a prompt closed without
 * one. QUORRA_NO_ANSWER where no prompt is out for `document`. */
int32_t quorra_window_password(quorra_window *window, uint64_t document, const char *password);
/* The answer to the QUORRA_OWED_QUESTION quorra_owed_question numbered `question`: true to go
 * ahead — for a print held on its losses, the QUORRA_OWED_PRINT then owed (ADR 4829).
 * QUORRA_NO_ANSWER where that question is not waiting: a second answer to one question never
 * answers the next, which is owed once this one is answered (ADR 9741). */
int32_t quorra_window_answer_question(quorra_window *window, uint64_t question, bool proceed);
/* The button QUORRA_QUESTION_LABEL_INSTEAD names was pressed under that question: what it is about is
 * left undone. `act`, which may be null, is what the caller does next, a QUORRA_ACT_*:
 * QUORRA_ACT_SAVE_COPY for a copy without signatures, whose place is asked for as that act asks for one.
 * QUORRA_NO_ANSWER where the question is not waiting, QUORRA_WRONG_KIND for one without the button
 * (ADR 11520). */
int32_t quorra_window_answer_question_instead(quorra_window *window, uint64_t question, uint32_t *act);
/* The answer to a QUORRA_OWED_ARCHIVE: the target and the profile at these indices into
 * quorra_archive_target's list and quorra_archive_profile's, or either negative for a chooser
 * closed with nothing chosen. The window keeps the choice for its life and converts.
 * QUORRA_NO_ANSWER where no chooser is out; QUORRA_OUT_OF_RANGE past a list, the chooser still
 * out. */
int32_t quorra_window_archive(quorra_window *window, int32_t target, int32_t profile);
/* The answer to a QUORRA_OWED_PREFERENCES, or a settings page's: the annotation author (empty for
 * none) and the memo budget in whole MiB (0 for none). Both reach every open document and every
 * later one; a budget that is not a number is said and changes neither. */
int32_t quorra_window_preferences(quorra_window *window, const char *author, const char *memo);
/* The answer to a QUORRA_OWED_PREFERENCES whose dialogue holds the record's third entry too: the
 * language the reader types in, a BCP 47 tag or empty for none, read as --typing-language's word
 * is, so a tag overrides what the platform says. Every save states it on the element a typed note
 * is filed under. A tag of the wrong shape, like a budget that is not a number, is said and
 * changes none of the three (ADRs 4991, 5039). */
int32_t quorra_window_preferences_typing(quorra_window *window, const char *author,
                                         const char *memo, const char *typing);
/* The default answer to a QUORRA_OWED_FRESH_COPY: the whole copy the refused save offered, under
 * the document's own handler or, of a document not encrypted, under none, is written beside the
 * document (ADRs 4219 and 10241). The other answer is the
 * copy at revision 6 under the user and owner passwords typed for it, each typed twice and the
 * owner password required (ADR 4331). */
int32_t quorra_window_fresh_copy(quorra_window *window);
/* The answer to a QUORRA_OWED_TYPING_LANGUAGE: the language the person types in, a BCP 47 tag, or
 * empty for none; the window keeps it while it is open and makes the save the question held. Null
 * where the question was closed: nothing is saved and the next save asks again. A tag of the wrong
 * shape is said and the question owed again (ADR 5125). */
int32_t quorra_window_typing_language(quorra_window *window, const char *answer);
int32_t quorra_window_fresh_copy_revision6(quorra_window *window, const char *user, const char *owner);
/* The answer to a QUORRA_OWED_SCRIPT, as quorra_answer_script takes it: QUORRA_SCRIPT_ANSWER_*,
 * `button` for PRESSED and `text` for TYPED. QUORRA_NO_ANSWER where no question from `document`
 * is out — answered already, or withdrawn. */
int32_t quorra_window_answer_script(quorra_window *window, uint64_t document, uint32_t how,
                                    uint32_t button, const char *text);
/* The print a QUORRA_OWED_PRINT let through is over, however it ended. QUORRA_NO_ANSWER where
 * none is standing. */
int32_t quorra_window_print_finish(quorra_window *window);
/* Every mark the print waiting on its question would leave out, a line each with its page and object
 * number, for a list under the question that the person can scroll: the question itself counts them by
 * kind (ADR 10656). QUORRA_NO_ANSWER where no such question waits. */
int32_t quorra_window_print_losses(const quorra_window *window, char *out, size_t cap, size_t *needed);
/* The page area is on the screen; the first call that shows a page is the launch's first frame. */
int32_t quorra_window_presented(quorra_window *window);
int32_t quorra_window_title(const quorra_window *window, char *out, size_t cap, size_t *needed);
/* Effective chrome after QUORRA_OWED_CHROME: zero hides, one shows. Window controls and
 * panels are independent. This resolves presentation mode as well as document preferences. */
typedef struct quorra_window_chrome_state {
    uint32_t menu_bar;
    uint32_t tool_bar;
    uint32_t window_ui;
    uint32_t other_windows;
} quorra_window_chrome_state;
/* Both pointers are required; QUORRA_NULL_ARGUMENT leaves the output untouched. */
int32_t quorra_window_chrome(const quorra_window *window, quorra_window_chrome_state *out);
/* Whether the window presents full screen now (Table 29's FullScreen: no menu bar, window
 * controls or other window), for the platform's own full-screen presentation; read after
 * QUORRA_OWED_CHROME or a PRESENT or LEAVE_FULL_SCREEN act. Both pointers are required. */
int32_t quorra_window_full_screen(const quorra_window *window, bool *full_screen);
/* Table 147's /FitWindow and /CenterWindow after QUORRA_OWED_PLACE, answered to the caller's
 * window in logical pixels: its inner size, what its frame adds, the available area of the screen
 * it is on (a width or height of zero for none yet), and `positions` one where the platform lets a
 * program move its own window. `resize` asks for the inner size and another QUORRA_OWED_PLACE
 * follows the frame it is drawn at; `move_to` asks for the outer top-left corner once the window
 * fits; all zeros is placed. A platform that cannot move a window is said and titled instead.
 * QUORRA_NO_ANSWER where nothing is owed, `out` untouched. Every pointer is required. */
typedef struct quorra_window_extents {
    int32_t window_width;
    int32_t window_height;
    int32_t frame_width;
    int32_t frame_height;
    int32_t screen_left;
    int32_t screen_top;
    int32_t screen_width;
    int32_t screen_height;
    uint32_t positions;
} quorra_window_extents;
typedef struct quorra_window_placement {
    uint32_t resize;
    int32_t width;
    int32_t height;
    uint32_t move_to;
    int32_t x;
    int32_t y;
} quorra_window_placement;
int32_t quorra_window_place(quorra_window *window, const quorra_window_extents *extents,
                            quorra_window_placement *out);
/* One-shot request attached to this CHROME record: -1 closes the panel, a nonnegative
 * QUORRA_TAB_* opens it. QUORRA_NO_ANSWER preserves the reader's pane choice. QUORRA_WRONG_KIND
 * for another record, QUORRA_OUT_OF_RANGE past the batch; failed reads leave *panel untouched.
 * The immutable payload lasts until quorra_owed_free, not until the next window update. */
int32_t quorra_owed_chrome_panel(const quorra_owed *owed, size_t index, int32_t *panel);


int32_t quorra_window_status(const quorra_window *window, char *out, size_t cap, size_t *needed);
/* The pictures the page area shows: the viewer's frames and the stand-ins every window paints
 * where a page has no frame yet. `origin_x` and `origin_y` are where the window shows one, and
 * `*shown_width` and `*shown_height`, where not null, the extent it is shown at — which differs
 * from the raster's for a frame from before a zoom. */
size_t quorra_window_frame_count(const quorra_window *window);
int32_t quorra_window_frame(const quorra_window *window, size_t frame, quorra_frame *info,
                            uint32_t *shown_width, uint32_t *shown_height);
int32_t quorra_window_frame_copy(const quorra_window *window, size_t frame, uint8_t *into,
                                 size_t cap, size_t *written);
/* A clip's picture over its screen annotation (Table 294's /W 3; ADR 3578): the part Table 291's
 * /F shows, *width by *height samples in *format (QUORRA_FORMAT_RGBA8), *bytes of them, drawn over
 * the pages with its top-left corner at *origin_x, *origin_y and scaled to *shown_width by
 * *shown_height, in device pixels of the viewport. QUORRA_NO_ANSWER where no picture is shown.
 * An RGBA buffer and never a texture: this window draws on the processor. The host's timer at
 * quorra_window_interval is what takes each picture in time, through quorra_window_tick. */
int32_t quorra_window_picture(const quorra_window *window, uint32_t *width, uint32_t *height,
                              uint32_t *format, size_t *bytes, float *origin_x, float *origin_y,
                              uint32_t *shown_width, uint32_t *shown_height);
int32_t quorra_window_picture_copy(const quorra_window *window, uint8_t *into, size_t cap,
                                   size_t *written);
/* Table 307's movie controller bar for the clip in hand (ADR 3595), as three facts a host draws
 * its own bar from, along the bottom of the clip's rectangle, over its picture or over the rich
 * media snapshot that stands in the picture's place (ADR 4080): *playing 1 while the clip runs and
 * 0 while it is paused or held at its start, *position_ms its place in its pass, and *length_ms
 * the pass's length, -1 where it is not known. QUORRA_NO_ANSWER where no clip is in hand on a
 * page now placed or the clip asks for no bar. quorra_window_press's Space pauses and resumes it. */
int32_t quorra_window_controller(const quorra_window *window, int32_t *playing,
                                 uint64_t *position_ms, int64_t *length_ms);
/* Everything owed since the last call, as a batch freed with quorra_owed_free. */
int32_t quorra_window_take_owed(quorra_window *window, quorra_owed **owed);
void quorra_owed_free(quorra_owed *owed);
size_t quorra_owed_count(const quorra_owed *owed);
int32_t quorra_owed_kind(const quorra_owed *owed, size_t index, uint32_t *kind);
/* The text of a SAID, TITLE, PASSWORD, QUESTION, CLIPBOARD, ARCHIVE, SCRIPT, PRINT, LIST_OPENS,
 * OPEN_FILE, OPEN_URI, PREFERENCES, FRESH_COPY, TYPING_LANGUAGE, FREE_TEXT, FILE_OPENED,
 * FILE_FORGOTTEN, SHOW_FILE, SEND_FILE or BEGIN_ERRAND record, whose
 * QUORRA_OWED_* line says what it holds; QUORRA_WRONG_KIND for others. A host that asks for every
 * record's text and takes QUORRA_WRONG_KIND for none needs no list of its own. */
int32_t quorra_owed_text(const quorra_owed *owed, size_t index, char *out, size_t cap,
                         size_t *needed);
/* A PASSWORD, SCRIPT or SCRIPT_WITHDRAWN record's document; QUORRA_WRONG_KIND for others. */
int32_t quorra_owed_document(const quorra_owed *owed, size_t index, uint64_t *document);
/* A QUESTION record's number, which quorra_window_answer_question names it by;
 * QUORRA_WRONG_KIND for others. */
int32_t quorra_owed_question(const quorra_owed *owed, size_t index, uint64_t *question);
/* What a QUESTION record's dialogue is called and what its two buttons say: a
 * QUORRA_QUESTION_LABEL_*. The record's text goes with these words, so a dialogue
 * shows them and none of its own (ADR 9793). QUORRA_WRONG_KIND for another record or a part that
 * is none of these. */
#define QUORRA_QUESTION_LABEL_TITLE    0u  /* what is asked: "Open this link?" */
#define QUORRA_QUESTION_LABEL_GO_AHEAD 1u  /* the button of true: "Go ahead", or what it does */
#define QUORRA_QUESTION_LABEL_DO_NOT   2u  /* the button of false, and a dialogue closed */
#define QUORRA_QUESTION_LABEL_INSTEAD  3u  /* a third button, for quorra_window_answer_question_instead;
                                            * empty where there is none (ADR 11520) */
int32_t quorra_owed_question_label(const quorra_owed *owed, size_t index, uint32_t part, char *out,
                                   size_t cap, size_t *needed);
/* An ARCHIVE record's starting target and profile, as indices into quorra_archive_target's and
 * quorra_archive_profile's lists. */
int32_t quorra_owed_archive(const quorra_owed *owed, size_t index, size_t *target,
                            size_t *profile);
/* A SCRIPT record's question and strings, as quorra_event_script_question and
 * quorra_event_script_text give an event's. */
int32_t quorra_owed_script_question(const quorra_owed *owed, size_t index, uint32_t *kind,
                                    uint32_t *icon, uint32_t *buttons, uint32_t *dismissed,
                                    bool *password);
int32_t quorra_owed_script_text(const quorra_owed *owed, size_t index, uint32_t part, char *out,
                                size_t cap, size_t *needed);
/* A PRINT record's pages, and whether §7.6.4.2's bit 12 limits the quality. */
int32_t quorra_owed_print(const quorra_owed *owed, size_t index, size_t *pages, bool *degraded);
/* A PRINT record's §12.2 /Enforce, as quorra_event_printing_scaling answers it: whether the
 * scaling is held, and the document's QUORRA_PRINT_SCALING_* the caller's dialogue locks its
 * scaling control to (ADR 2908). */
int32_t quorra_owed_print_scaling(const quorra_owed *owed, size_t index, bool *held,
                                  uint32_t *scaling);
/* A REPAINT record's QUORRA_REPAINT_* bits, and whether its picture `frame` has pixels the caller
 * has not been handed (QUORRA_OUT_OF_RANGE past the pictures shown): copy only those. */
int32_t quorra_owed_repaint(const quorra_owed *owed, size_t index, uint32_t *changed);
int32_t quorra_owed_repaint_fresh(const quorra_owed *owed, size_t index, size_t frame,
                                  bool *fresh);
/* Whether a CONTROLS record rebuilds control `control`: its place among the widgets the window's
 * fields answer whose kind a control is placed for. The others stay, with the keyboard and what was
 * typed in them; a caller that rebuilds them all takes the keyboard from a person typing. A new
 * function, so QUORRA_ABI_VERSION did not move (ADR 9750). QUORRA_OUT_OF_RANGE past the controls. */
int32_t quorra_owed_control_remade(const quorra_owed *owed, size_t index, size_t control,
                                   bool *remade);
/* Whether a PANELS record builds the panel `tab` again, a QUORRA_TAB_*. The others stay as the
 * person scrolled and folded them; a page turn that moves the files list builds that one alone. A
 * new function, so QUORRA_ABI_VERSION did not move (ADR 9827). QUORRA_OUT_OF_RANGE past the
 * panels. */
int32_t quorra_owed_panel_remade(const quorra_owed *owed, size_t index, size_t tab,
                                 bool *remade);
uint32_t quorra_owed_kind_count(void);
const char *quorra_owed_kind_name(uint32_t kind);

/* What the window shows over and beside the page, read through the handles the calls above hand
 * over and released with their own _free (ADR 2104). The document is the one in front. */
int32_t quorra_window_outline_read(const quorra_window *window, quorra_outline **outline);
int32_t quorra_window_layers_read(const quorra_window *window, quorra_panel **panel);
int32_t quorra_window_attachments_read(const quorra_window *window, quorra_panel **panel);
int32_t quorra_window_properties_read(const quorra_window *window, quorra_panel **panel);
/* WHAT I CHANGED stands beneath the information quorra_window_properties_read hands over: a heading, the
 * row that copies the list, a line for each change with what can be done about it one level in, and the
 * document as it was opened. A caller has it by saying when that panel is on the screen and turned to, and
 * when no longer; while it is not, nothing of the list is built. A list that moved is a QUORRA_OWED_PANELS
 * record as any panel is (ADR 11322). */
int32_t quorra_window_changes_in_sight(quorra_window *window, bool in_sight);
/* The list of files is on the screen and turned to, or is no longer. Until a caller says so,
 * quorra_window_attachments_read lists the document's own files and those of the page in view. From then on
 * every file the document carries is looked for beside the caller's thread, and a QUORRA_OWED_PANELS record
 * names the list again once they are found (ADR 11687). */
int32_t quorra_window_files_in_sight(quorra_window *window, bool in_sight);
/* Whether the document has what a line says; one that was taken back is shown pale, one that was taken
 * out struck through. */
#define QUORRA_STANDS_DONE       0u
#define QUORRA_STANDS_TAKEN_BACK 1u
#define QUORRA_STANDS_TAKEN_OUT  2u
/* What a row of the list is about, `*edits` and `*acts` together, by which a line is found again in a list
 * read anew; how it stands; and whether it is the point of a save. Each may be null. QUORRA_NO_ANSWER for
 * a row that is about no change. */
int32_t quorra_panel_change(const quorra_panel *panel, size_t row, uint32_t *edits, uint32_t *acts,
                            uint32_t *stands, bool *saved);
/* A SMALL PICTURE stands beside a line that has a place in the document: 72 by 48 logical pixels of the page
 * as it was right after the thing was done (ADR 11535). `*pictured` says whether a row has room for one. */
int32_t quorra_panel_pictured(const quorra_panel *panel, size_t row, bool *pictured);
/* Which lines a person sees now, from the top, each the `edits` and `acts` quorra_panel_change gives, on a
 * screen of `scale` pixels to a logical one. None is drawn before its line was named here, and one at a time,
 * beside the caller. Called when the list is scrolled or built, and again after `*again` milliseconds where
 * that is not 0. `*changed` says that another picture is there than was. */
int32_t quorra_window_steps_in_sight(quorra_window *window, const uint32_t *edits, const uint32_t *acts,
                                     size_t count, float scale, bool *changed, uint32_t *again);
/* The picture of one line, read and freed as a page's quorra_thumbnail is. QUORRA_NO_ANSWER while there is
 * none, and for a place that cannot be drawn. */
int32_t quorra_window_step_picture(const quorra_window *window, uint32_t edits, uint32_t acts,
                                   quorra_thumbnail **picture);
/* A row of the list was acted on: its QUORRA_ROW_*, and what it is about, which QUORRA_ROW_COPY_CHANGES
 * reads nothing of. QUORRA_WRONG_KIND for a row of another list. */
int32_t quorra_window_change(quorra_window *window, uint32_t kind, uint32_t edits, uint32_t acts);
/* The row at `row` of `panel` was acted on, one of QUORRA_ROW_TYPE, SAY and SAVE_KNOWN, which only
 * quorra_window_properties_read's panel has: ISO 32000-2 §14.3's title, author, subject and keywords. `typed`
 * is what a person typed for the first, which leaves the document without that field where it is empty, and is
 * NULL for the other two. Whether the document allows it is decided as for any change, and one that was made
 * is taken back by Undo. The panel is the caller's as before, and is out of date once this has answered (ADR
 * 11388). QUORRA_WRONG_KIND for a row of another kind. */
int32_t quorra_window_panel_act(quorra_window *window, const quorra_panel *panel, size_t row,
                                const char *typed);
int32_t quorra_window_articles_read(const quorra_window *window, quorra_panel **panel);
/* Choosing pages in the list a caller draws of them (ADR 11705). The caller says what was done, draws which
 * pages are chosen, and decides nothing: what a press, a key and a rectangle choose is every window's rule.
 * quorra_window_pages_seen first: a choice in a list nobody sees does nothing, and with one in sight the
 * commands about pages, *Delete Page* and the others, are for the pages chosen and say how many.
 *
 * The button went down on `page`, counted from zero, with these keys held; and it came up, `dragged` where it
 * had moved away meanwhile. A press alone goes to the page. QUORRA_OUT_OF_RANGE past the last page. */
int32_t quorra_window_pages_seen(quorra_window *window, bool seen);
int32_t quorra_window_page_press(quorra_window *window, size_t page, bool shift, bool ctrl);
int32_t quorra_window_page_release(quorra_window *window, bool dragged);
/* A rectangle dragged from a place between the pages touches these `count` now, and is finished where it
 * `ends`. With a key held they come to what was chosen before. QUORRA_OUT_OF_RANGE, and nothing is chosen,
 * where one of them is past the last page. */
int32_t quorra_window_pages_round(quorra_window *window, const size_t *pages, size_t count, bool shift,
                                  bool ctrl, bool ends);
/* Whose a key in the list was: not the list's, so that it goes to quorra_key_press's table as over
 * the page; the list's; the list's, and the keyboard goes back to the page. */
#define QUORRA_CAME_NOT_HERE         0u
#define QUORRA_CAME_HERE             1u
#define QUORRA_CAME_BACK_TO_THE_PAGE 2u
/* `key`, a QUORRA_KEY_*, went down in the list, whose pages stand `across` beside one another with `down`
 * whole rows in sight. QUORRA_WRONG_KIND for a key this build does not define. */
int32_t quorra_window_page_key(quorra_window *window, uint32_t key, bool shift, bool ctrl, size_t across,
                               size_t down, uint32_t *came);
/* Whether `page` is chosen; how many are, the page the keyboard is on, and a number that is another one
 * whenever what is to be drawn of the choice is, each of which may be null; and what stands under the list,
 * *3 of 12 pages chosen*, which is QUORRA_NO_ANSWER where one is chosen or none. */
int32_t quorra_window_page_is_chosen(const quorra_window *window, size_t page, bool *chosen);
int32_t quorra_window_pages_chosen(quorra_window *window, size_t *count, size_t *at, uint64_t *times);
int32_t quorra_window_pages_say(const quorra_window *window, char *out, size_t cap, size_t *needed);
/* Why the list of a panel is empty, `tab` a QUORRA_TAB_*: what its tab is dimmed for and says to who
 * rests on it, and what stands in the list. QUORRA_NO_ANSWER where it is not empty, or is not known to
 * be while the outline is still read; QUORRA_OUT_OF_RANGE past the panels (ADR 11274). A row whose
 * action is QUORRA_ROW_ACTIVATE leads to a place in the document, and so does one of the pages: a click
 * leaves the keyboard in the list, and Enter gives it to the page. */
int32_t quorra_window_panel_empty(const quorra_window *window, size_t tab, char *out, size_t cap,
                                  size_t *needed);
int32_t quorra_window_page_count(const quorra_window *window, size_t *pages);
/* Shows the zero-based page a thumbnail row names; QUORRA_NO_ANSWER without a document,
 * QUORRA_OUT_OF_RANGE past its page count. A refused index leaves the current page unchanged. */
int32_t quorra_window_go_to_page(quorra_window *window, size_t page);
/* The shared permissions menu, read only when opened. Depth 0: scope, 1: operation,
 * 2: selectable level. Part 0 is the label, part 1 the explanation. Null count is zero.
 * A heading cannot be chosen (WRONG_KIND); a missing row is OUT_OF_RANGE. */
size_t quorra_window_restriction_count(const quorra_window *window);
int32_t quorra_window_restriction_read(const quorra_window *window, size_t index, uint32_t part,
                                      uint32_t *depth, bool *chosen, char *out, size_t cap,
                                      size_t *needed);
int32_t quorra_window_restriction_choose(quorra_window *window, size_t index);
int32_t quorra_window_page_label(const quorra_window *window, size_t page, char *out, size_t cap,
                                 size_t *needed);
int32_t quorra_window_thumbnail_read(const quorra_window *window, size_t page,
                                     quorra_thumbnail **thumbnail);
int32_t quorra_window_fields_read(const quorra_window *window, quorra_fields **fields);
/* The open popups, less the one the box of a note stands for. */
int32_t quorra_window_popups_read(const quorra_window *window, quorra_popups **popups);
int32_t quorra_window_selection_quads(const quorra_window *window, quorra_quads **quads);
int32_t quorra_window_highlight_quads(const quorra_window *window, quorra_quads **quads);
/* The find bar's occurrences on the page shown, for the needle quorra_window_find or quorra_window_find_words
 * last gave. */
int32_t quorra_window_find_matches(const quorra_window *window, quorra_matches **matches);
/* quorra_focused_annotation's answer for the document in front: `quad` takes eight floats, as
 * quorra_quads_get's, and each of the three may be NULL. */
int32_t quorra_window_focused_annotation(const quorra_window *window, uint32_t *number,
                                         uint16_t *generation, float *quad);
/* The answer to a QUORRA_OWED_FREE_TEXT: what the annotation says next, or null where the editor
 * was closed. QUORRA_NO_ANSWER where no editor is owed or up (ADR 8430). */
int32_t quorra_window_set_free_text(quorra_window *window, const char *text);
/* The file at `path`, chosen in the caller's chooser, read to be attached: into the document, or
 * where `to_page` carried to the next press on the page, which puts §12.5.6.15's annotation there.
 * A path that names no file to attach is owed as a sentence (ADRs 4147, 8430). */
int32_t quorra_window_attach_chosen(quorra_window *window, const char *path, bool to_page);
/* The same for the document the chooser was opened over. quorra_window_document_shown answers which
 * file is in front, as a number no other file this program shows is given: take it as the chooser
 * opens and give it back with the path. Where another document is in front by then, the file is
 * attached to neither and that is owed as a sentence. A caller whose chooser lets the window go on
 * uses these two and not the one above. New functions, so QUORRA_ABI_VERSION did not move (ADR
 * 10011). */
int32_t quorra_window_document_shown(const quorra_window *window, uint64_t *shown);
int32_t quorra_window_attach_chosen_for(quorra_window *window, uint64_t shown, const char *path,
                                        bool to_page);
/* "Remove an Attached File…": the names a removal is chosen from, kept by the window, and their
 * count; none is said as a sentence and counted zero. Each name by the two-call idiom
 * (QUORRA_OUT_OF_RANGE past them); quorra_window_detach removes the one at `index` and closes the
 * offer, QUORRA_NO_ANSWER where nothing is offered (ADR 8494). */
int32_t quorra_window_offer_detach(quorra_window *window, size_t *count);
int32_t quorra_window_detachable_name(const quorra_window *window, size_t index, char *out,
                                      size_t cap, size_t *needed);
int32_t quorra_window_detach(quorra_window *window, size_t index);
/* The annotation held in QUORRA_KEY_E's mode, which the window carries out itself: a press holds,
 * a drag from inside moves, a drag from a corner resizes keeping the opposite corner, and
 * QUORRA_KEY_DELETE deletes. `quad` takes eight floats, as quorra_quads_get's: its outline in device
 * pixels of the viewport, where a drag would put it while one lasts, drawn with a square of side 10
 * device pixels at each corner. Each of the three may be NULL. QUORRA_NO_ANSWER where nothing is
 * held. */
int32_t quorra_window_held_annotation(const quorra_window *window, uint32_t *number,
                                      uint16_t *generation, float *quad);
/* §12.9's traced path while measuring, flat x, y pairs in device pixels of the viewport; none
 * while the mode is off. Two-call idiom over floats: `needed` is twice the points. */
int32_t quorra_window_traced_path(const quorra_window *window, float *out, size_t cap,
                                  size_t *needed);
/* Each placed control's size, four int32_t a control in logical pixels: the width and height it
 * was asked to occupy, then the least width and height the toolkit says it can be. `*magnification`
 * is where every control fits, which QUORRA_KEY_W's fit then sends, or 0 where they fit now
 * (ADR 2169). */
int32_t quorra_window_controls_measured(quorra_window *window, const int32_t *sizes, size_t count,
                                        float *magnification);

/* What a person did to a row or a control. A field is named by its qualified name and must have a
 * widget on the page shown (QUORRA_NO_ANSWER otherwise); a check box or radio button by its
 * widget annotation (QUORRA_WRONG_KIND for any other). A refusal the document's flags state is a
 * SAID record, not a status.
 *
 * quorra_window_activate performs an outline item's or a thread's row, or what the page's
 * annotation of that number does when it is clicked: a push button's actions, a link's. It gives a
 * field no value. A widget that is read-only or hidden does nothing, and a SAID record names its
 * field and why.
 *
 * quorra_window_toggle_field turns a box and performs its actions, as one step of the undo and as
 * one question where the reader is asked before a form is filled in: a box that is not turned
 * performs nothing. Send no quorra_window_activate beside it (ADR 10147). */
int32_t quorra_window_activate(quorra_window *window, uint32_t number, uint16_t generation);
int32_t quorra_window_set_field_text(quorra_window *window, const char *field, const char *text);
int32_t quorra_window_set_field_options(quorra_window *window, const char *field,
                                        const size_t *options, size_t count);
int32_t quorra_window_clear_field(quorra_window *window, const char *field);
int32_t quorra_window_commit_field(quorra_window *window, const char *field);
int32_t quorra_window_commit_field_on_enter(quorra_window *window, const char *field);
int32_t quorra_window_cancel_field(quorra_window *window, const char *field);
/* A person asked for a choice field's drop-down list: display it at QUORRA_OWED_LIST_OPENS and
 * not before, then call quorra_window_opened_list (XFA 3.3 page 392; ADR 2791). */
int32_t quorra_window_opening_list(quorra_window *window, const char *field);
int32_t quorra_window_opened_list(quorra_window *window, const char *field);
/* The platform's opener did not open what a QUORRA_OWED_OPEN_FILE or QUORRA_OWED_OPEN_URI record
 * named: that record's text and the opener's reason, said in the window (ADRs 3217, 3219). */
int32_t quorra_window_open_failed(quorra_window *window, const char *handed, const char *why);
int32_t quorra_window_toggle_field(quorra_window *window, uint32_t number, uint16_t generation,
                                   bool on);
int32_t quorra_window_set_group(quorra_window *window, uint32_t number, uint16_t generation,
                                bool on);
int32_t quorra_window_extract(quorra_window *window, const char *name);

/* The panels a window offers (RFC 0010 section 5): the outline is quorra_window_outline_read's, the
 * pages quorra_window_page_count's with a label and a thumbnail each, the comments
 * quorra_window_comments_read's, the finds quorra_window_finds_read's, and the other four quorra_panel's. QUORRA_TAB_COUNT against quorra_tab_count()
 * at startup says a panel was added; quorra_tab_label is the tab's one wording. */
#define QUORRA_TAB_CONTENTS 0u  /* §12.3.3's outline */
#define QUORRA_TAB_PAGES    1u  /* §12.3.4's pages */
#define QUORRA_TAB_LAYERS   2u  /* §8.11.4.3's /Order */
#define QUORRA_TAB_FILES    3u  /* §7.11.4's embedded files */
#define QUORRA_TAB_ARTICLES 4u  /* §12.4.3's article threads */
#define QUORRA_TAB_DOCUMENT 5u  /* §14.3's information and metadata */
#define QUORRA_TAB_COMMENTS 6u  /* §12.5.6.2's markup annotations, by page */
#define QUORRA_TAB_FINDS    7u  /* every place of the words in the find bar */
#define QUORRA_TAB_COUNT    8u
uint32_t quorra_tab_count(void);
int32_t quorra_tab_label(uint32_t tab, char *out, size_t cap, size_t *needed);

/* ---------------------------------------------------------------------------------------------
 * One document's print job (RFC 0017 section 4.1, ADR 4586): print_windows::job, the library the
 * quorra-print executable is a shell over. ADR 0247's shape: one function per setting, an owned
 * job handle, the losses as an owned batch, no callback, and progress read by polling.
 *
 * Each step's int32_t is a QUORRA_* status for the pointers; what the step did is written through
 * exit_status, the number quorra-print would exit with (QUORRA_PRINT_*), and the job's report
 * says why. A stopped job answers every later step with the same exit status. A delivered job
 * answers QUORRA_PRINT_USAGE to any but quorra_print_job_run, which answers its status, and keeps
 * its stage and its report: it is not to be printed again (ADR 10733). On every system
 * but Windows, a job prepares and hands over its package (quorra_print_job_set_package_only); its
 * printer, its dialog and its spool answer QUORRA_PRINT_UNSENT and say why.
 * ------------------------------------------------------------------------------------------- */
typedef struct quorra_print_job quorra_print_job;
typedef struct quorra_print_loss_batch quorra_print_loss_batch;
typedef struct quorra_print_document quorra_print_document;

/* RFC 0017 section 4.2's exit statuses. */
#define QUORRA_PRINT_PRINTED       0   /* spooled, or handed over, with no loss */
#define QUORRA_PRINT_WARNED        1   /* with losses said at warn or printed past by an answer, or sent
                                         * with its report incomplete (ADR 10613) */
#define QUORRA_PRINT_USAGE         2   /* a setting the job cannot take, no page, a step out of order */
#define QUORRA_PRINT_UNOPENED      3   /* the document does not open, or needs a password */
#define QUORRA_PRINT_RESTRICTED    4   /* refused by a restriction (Table 22), or by the level on */
#define QUORRA_PRINT_REFUSED       5   /* refused for losses, each named */
#define QUORRA_PRINT_SPOOL_TOO_LARGE 6 /* the package passes the spool budget, its figure said */
#define QUORRA_PRINT_UNSENT        7   /* no printer, the queue refused it, or the job failed there */
#define QUORRA_PRINT_CANCELLED     8   /* the print dialog was cancelled */
#define QUORRA_PRINT_NOT_BUILT     9   /* an option a later phase builds */
#define QUORRA_PRINT_STILL_QUEUED 10   /* the wait's ceiling passed with the job still queued */

/* How far a job has got: quorra_print_job_progress. */
#define QUORRA_PRINT_STAGE_OPENED    0u
#define QUORRA_PRINT_STAGE_CHOSEN    1u  /* the dialog answered */
#define QUORRA_PRINT_STAGE_ASKING    2u  /* prepared; the one question waits for quorra_print_job_answer */
#define QUORRA_PRINT_STAGE_READY     3u  /* prepared; quorra_print_job_deliver sends it */
#define QUORRA_PRINT_STAGE_DELIVERED 4u
#define QUORRA_PRINT_STAGE_STOPPED   5u

/* What an entry of a quorra_print_loss_batch is: a loss on a page (ADR 4337), or a Table 22
 * restriction and what the reader's level did with it. */
#define QUORRA_PRINT_FINDING_LOSS                0u
#define QUORRA_PRINT_FINDING_RESTRICTION_WARNED  1u
#define QUORRA_PRINT_FINDING_RESTRICTION_ASKED   2u
#define QUORRA_PRINT_FINDING_RESTRICTION_REFUSED 3u

/* Printing what a quorra_window shows, after its QUORRA_OWED_PRINT (ADR 11757). The dialogue is the
 * caller's: quorra_printers fills its list and quorra_window_print_wishes the rest. On its yes
 * quorra_window_print_document hands over the document as it stands, and quorra_print_document_job
 * opens the job, which is set, prepared and delivered with the calls below; quorra_window_print_finish
 * ends the print however it came out. All but the two on the window may be made on another thread than
 * the window's, one thread at a time for one handle.
 *
 * The document with everything done to it since it was opened, nothing of it saved, with the layers as
 * they are on the screen and the levels the person set. QUORRA_NO_ANSWER where no print is standing;
 * QUORRA_UNREADABLE where a change cannot be written into it, which the window says. */
int32_t quorra_window_print_document(quorra_window *window, quorra_print_document **document);
/* Its job. What the window asked before its PRINT record is not asked again; the one question is put
 * where preparing finds a loss the window did not know of. */
int32_t quorra_print_document_job(const quorra_print_document *document, quorra_print_job **job);
void quorra_print_document_free(quorra_print_document *document);
/* What a print dialogue opens with: at, the page on the screen, from one and 0 for none; and what the
 * document in front asks for (§12.2, Table 147): copies, 0 for no number; sides, a QUORRA_DUPLEX_*
 * or QUORRA_DUPLEX_INHERIT; scaling, a QUORRA_PRINT_SCALING_*, which quorra_owed_print_scaling says
 * is held or not; pages as quorra_print_job_set_pages reads them, empty for all. */
int32_t quorra_window_print_wishes(const quorra_window *window, size_t *at, uint32_t *copies,
                                   uint32_t *sides, uint32_t *scaling, char *pages, size_t cap,
                                   size_t *needed);
/* How many pages of a document of count pages the words name, 0 where they are of another form than
 * quorra_print_job_set_pages takes or name none. */
int32_t quorra_print_pages_named(const char *words, size_t count, size_t *named);
/* This machine's printers, one a line, the default one first; it can wait for a print server.
 * exit_status is 0 with the list, or QUORRA_PRINT_UNSENT with the sentence saying why there is none. */
int32_t quorra_printers(char *out, size_t cap, size_t *needed, int32_t *exit_status);

/* Opens bytes the caller owns (copied) as a job named name in the queue; password may be null. A
 * document that does not open is a job stopped at QUORRA_PRINT_UNOPENED. */
int32_t quorra_print_job_open(const uint8_t *bytes, size_t len, const char *name,
                              const char *password, quorra_print_job **job);
/* Where the document is read (ADR 5254): quorra_print_job_open holds the job on Windows in
 * quorra-print-worker beside the host's program, confined as quorra-print confines its own, and
 * elsewhere reads it in this process. quorra_print_job_open_in names the worker's path, or reads
 * the document in this process where worker is null. A worker that cannot start, or ends before
 * the queue has taken the job, stops the job at QUORRA_PRINT_UNOPENED, the report saying why. One
 * that ends after that leaves the job delivered: the status is QUORRA_PRINT_WARNED, or the queue's
 * own under a wait, and the report says that the rest is not known and that printing again prints
 * twice; quorra_print_losses then has only what was known before (ADR 10613). One that says nothing
 * for a minute after the queue has answered is ended and counts as one that ended (ADR 10730). In
 * the report of a job sent from a worker, what the print system answered is below a line that says
 * so, and what is above it is the worker's (ADR 10731).
 * quorra_print_job_confinement is the line saying what confines the reading and what does not; a
 * job keeps it when its worker is gone, and where none started it says that (ADR 10732). */
int32_t quorra_print_job_open_in(const uint8_t *bytes, size_t len, const char *name,
                                 const char *password, const char *worker,
                                 quorra_print_job **job);
int32_t quorra_print_job_confinement(const quorra_print_job *job, char *out, size_t cap,
                                     size_t *needed);
void    quorra_print_job_free(quorra_print_job *job);
/* The settings, one function each, and what gives each back to the job's own source (Table 147, the
 * queue, the printer): a null string for one that takes a string, a 0 for copies, n_up, dpi, wait
 * and max_spool, QUORRA_RESTRICT_INHERIT for restrictions and QUORRA_DUPLEX_INHERIT for sides, of
 * which 0 is one: it prints on one side (ADR 10549). A bool has no such value. pages is "1-3,7";
 * paper is A3, A4, A5, Letter, Legal or Tabloid, or auto for each page on paper of its own size;
 * dpi is 36 to 2400; sides is a QUORRA_DUPLEX_*. Where each page lands (ADRs 4869, 4870, 4903): scale
 * is actual, shrink or fit; n_up is 1, 2 or 4; collate is collated or uncollated; tray is auto,
 * manual, cassette, tractor or sheet-feeder — quorra-print's own words for each — or any other word
 * as a tray of the queue's own, by its label or its option's name (ADRs 4949, 4973), looked up when
 * the job is prepared: a name the queue does not offer stops the job at QUORRA_PRINT_USAGE.
 * QUORRA_OUT_OF_RANGE for a value the job does not take, and the setting is unchanged. */
int32_t quorra_print_job_set_printer(quorra_print_job *job, const char *printer);
int32_t quorra_print_job_set_copies(quorra_print_job *job, uint32_t copies);
int32_t quorra_print_job_set_duplex(quorra_print_job *job, uint32_t sides);
int32_t quorra_print_job_set_pages(quorra_print_job *job, const char *pages);
int32_t quorra_print_job_set_paper(quorra_print_job *job, const char *paper);
int32_t quorra_print_job_set_scale(quorra_print_job *job, const char *scale);
int32_t quorra_print_job_set_n_up(quorra_print_job *job, uint32_t n_up);
int32_t quorra_print_job_set_collate(quorra_print_job *job, const char *collate);
int32_t quorra_print_job_set_tray(quorra_print_job *job, const char *tray);
int32_t quorra_print_job_set_dpi(quorra_print_job *job, float dpi);
int32_t quorra_print_job_set_restrictions(quorra_print_job *job, uint32_t restriction);
int32_t quorra_print_job_set_wait(quorra_print_job *job, uint32_t seconds);
/* The spool budget in bytes (ADR 4709): a package past it stops at QUORRA_PRINT_SPOOL_TOO_LARGE
 * before anything is sent; 0 is the default, 512 MB. */
int32_t quorra_print_job_set_max_spool(quorra_print_job *job, uint64_t bytes);
int32_t quorra_print_job_set_jpeg_passthrough(quorra_print_job *job, bool passthrough);
/* true: an ICCBased colour goes under the document's own profile (ADR 4619); false is sRGB. */
int32_t quorra_print_job_set_native_colour(quorra_print_job *job, bool native);
/* true: a region XPS cannot hold stops the job at QUORRA_PRINT_REFUSED, each named, rather than
 * going as a raster (quorra-print --no-fallback, ADR 4710). */
int32_t quorra_print_job_set_no_fallback(quorra_print_job *job, bool refuse);
/* true: every page goes as one raster of the oracle's drawing (quorra-print --raster, ADR 4975);
 * with set_no_fallback too, preparing stops at QUORRA_PRINT_USAGE (ADR 4997). */
int32_t quorra_print_job_set_raster(quorra_print_job *job, bool raster);
/* The transport, quorra-print --route's word (ADR 5053): auto or xps, or gdi, which is asked with
 * set_raster — gdi alone stops at QUORRA_PRINT_USAGE when prepared; null gives back auto.
 * QUORRA_OUT_OF_RANGE for another word, ipp and raw among them, a later phase's (ADR 5082). */
int32_t quorra_print_job_set_route(quorra_print_job *job, const char *route);
/* true: the caller takes the package, and nothing is spooled (quorra-print --dry-run). */
int32_t quorra_print_job_set_package_only(quorra_print_job *job, bool package_only);
/* true: the caller has a person to ask, so preparing may stop at QUORRA_PRINT_STAGE_ASKING. */
int32_t quorra_print_job_set_interactive(quorra_print_job *job, bool interactive);
/* The trays the job's queue offers (the printer set, else the default), one a line: label, '\t',
 * option, '\t', Print Schema feature; either of the first two is a name set_tray takes. exit_status
 * is 0, or QUORRA_PRINT_UNSENT where the queue or its capabilities cannot be read, and the text is
 * then why (ADR 4973). The job is not changed. */
int32_t quorra_print_job_trays(const quorra_print_job *job, char *out, size_t cap, size_t *needed,
                               int32_t *exit_status);
/* The steps, in order: the system's print dialog (optional, Windows), prepare, answer where a
 * question waits, deliver. quorra_print_job_run takes every step not yet taken, putting a waiting
 * question as the system's own TaskDialog where the host's manifest names Common-Controls 6, and
 * as a MessageBox where it does not (ADR 4641). */
int32_t quorra_print_job_choose_printer(quorra_print_job *job, int32_t *exit_status);
int32_t quorra_print_job_prepare(quorra_print_job *job, int32_t *exit_status);
int32_t quorra_print_job_answer(quorra_print_job *job, bool yes, int32_t *exit_status);
int32_t quorra_print_job_deliver(quorra_print_job *job, int32_t *exit_status);
int32_t quorra_print_job_run(quorra_print_job *job, int32_t *exit_status);
int32_t quorra_print_job_progress(const quorra_print_job *job, uint32_t *stage);
/* The report, a line per '\n'; the question's line and its detail (QUORRA_NO_ANSWER where none
 * waits); the package, a byte buffer with no terminator (QUORRA_NO_ANSWER before it is prepared or
 * once the job has stopped). */
int32_t quorra_print_job_report(const quorra_print_job *job, char *out, size_t cap,
                                size_t *needed);
int32_t quorra_print_job_question(const quorra_print_job *job, char *out, size_t cap,
                                  size_t *needed);
int32_t quorra_print_job_question_detail(const quorra_print_job *job, char *out, size_t cap,
                                         size_t *needed);
int32_t quorra_print_job_package(const quorra_print_job *job, uint8_t *out, size_t cap,
                                 size_t *needed);
/* The job's losses and restrictions so far, as a batch that outlives the job: restrictions first,
 * then losses in page order. A restriction's page is QUORRA_WRONG_KIND. */
int32_t quorra_print_losses(const quorra_print_job *job, quorra_print_loss_batch **losses);
void    quorra_print_losses_free(quorra_print_loss_batch *losses);
int32_t quorra_print_losses_count(const quorra_print_loss_batch *losses, size_t *count);
int32_t quorra_print_losses_kind(const quorra_print_loss_batch *losses, size_t index,
                                 uint32_t *kind);
int32_t quorra_print_losses_page(const quorra_print_loss_batch *losses, size_t index,
                                 size_t *page);
int32_t quorra_print_losses_sentence(const quorra_print_loss_batch *losses, size_t index,
                                     char *out, size_t cap, size_t *needed);

/* ------------------------------------------------------------------------------------------------
 * The menus of a quorra_window's caller, its find bar and the place of a copy (ADR 11172).
 *
 * The rows are the library's one table, the same the Qt and the GTK window show, in the order of the
 * menus: heading by heading. A row is known by its index, which stands while the library is loaded.
 * A caller builds its menus from the words once, and afterwards reads only the states.
 */
size_t  quorra_menu_count(void);
/* The words of a row, `part` a QUORRA_MENU_HEADING to _SUBMENU_LINES, by the two-call idiom; empty where
 * the row has none: no submenu, no chord, no picture. The chord is as a person reads it,
 * "Ctrl+Shift+S"; what presses it is still quorra_window_press_held. The picture is path data as SVG
 * and XAML both read it, in a square of 20, filled by the nonzero rule, for the button's ink; the
 * large one is in a square of 32. The lines are the name as it stands beneath a large picture, broken
 * by a newline where it has two. */
int32_t quorra_menu_text(size_t index, uint32_t part, char *out, size_t cap, size_t *needed);
/* The same as it is now: the label and the tip of Undo and Redo say what they would do, and may be another
 * after every call that edits. `window` may be NULL, as for the states. */
int32_t quorra_window_menu_text(const quorra_window *window, size_t index, uint32_t part, char *out,
                                size_t cap, size_t *needed);
/* The letter that opens the row's heading with Alt, a character of ASCII, and the row's shape. */
int32_t quorra_menu_entry(size_t index, uint32_t *letter, uint32_t *flags);
/* The state of every row, a byte for each, by the two-call idiom with no terminator. `window` may be
 * NULL, for a window that shows no document yet: then only what opens one can be used. A caller
 * reads them where it shows them: as a menu opens, and after a call for the buttons in sight. */
int32_t quorra_window_menu_states(const quorra_window *window, uint8_t *states, size_t cap,
                                  size_t *needed);
/* Why the row can do nothing now, as a sentence a person can act on; QUORRA_NO_ANSWER where it can.
 * `window` may be NULL as above. */
int32_t quorra_window_menu_reason(const quorra_window *window, size_t index, char *out, size_t cap,
                                  size_t *needed);
/* A person chose the row, or pressed its button. `*act` and `*by` are quorra_window_press's: what
 * only the caller's window can do. A dimmed row chosen says why it can do nothing. `window` may be
 * NULL as above, and QUORRA_NO_ANSWER is then a row that needs a document. */
int32_t quorra_window_menu_choose(quorra_window *window, size_t index, uint32_t *act, float *by);
/* quorra_window_press with Alt. The window takes a press with Alt only where it is a chord of the
 * table's: `*taken` false leaves it to the caller's system, whose menus and window it moves. With
 * `window` NULL it takes only the chord of a row that can be used without a document. */
int32_t quorra_window_press_held(quorra_window *window, uint32_t key, bool shift, bool command,
                                 bool alt, uint32_t *act, float *by, bool *taken);
/* THE DIALOGUES THAT ARE A LIST. For QUORRA_ACT_CLEAN_COPY, QUORRA_ACT_EARLIER_STATES,
 * QUORRA_ACT_LOCKED_COPY, QUORRA_ACT_UNLOCKED_COPY, QUORRA_ACT_COPY_FOR_PEOPLE and QUORRA_ACT_OPEN_RECENT, for
 * QUORRA_OWED_PREFERENCES, which reads QUORRA_ACT_PREFERENCES, and for QUORRA_ACT_RESTRICTIONS a caller puts
 * up a dialogue with these words and these rows and decides nothing itself (ADRs 11330, 11332, 11346, 11389
 * 11419, 11420, 11442 and 11549). The first six have one answer, quorra_window_list_answer; one of them may
 * have words and no row, and the caller gives the keyboard to the words. The rows of the other two, the
 * settings and what the document in front may do until it closes, hold as they are changed, one at a time,
 * by quorra_window_list_give. quorra_window_list_read reads the list: QUORRA_WRONG_KIND for another act,
 * QUORRA_NO_ANSWER without a document for a list that is about one, where no file is remembered, where
 * nothing is marked to be taken out, and for that one and the three about who can open a copy where the document is not
 * to be changed and its reader obeys that. Each of these is said. */
#define QUORRA_LIST_TITLE            0u /* the dialogue's title */
#define QUORRA_LIST_ABOUT            1u /* the sentences over the list, one on a line */
#define QUORRA_LIST_GO               2u /* what the button says that takes the one answer; else empty */
#define QUORRA_LIST_ROW              3u /* a row's name */
#define QUORRA_LIST_ROW_SENTENCE     4u /* the sentence under it */
#define QUORRA_LIST_ROW_VALUE        5u /* what a setting holds, in words */
#define QUORRA_LIST_ROW_FIXED        6u /* why it cannot be changed: the row shows its value and this; else empty */
#define QUORRA_LIST_ROW_TEXT         7u /* what is written in a row of text */
#define QUORRA_LIST_ROW_EMPTY        8u /* what an empty text there means, to stand in the empty line */
#define QUORRA_LIST_HEADING          9u /* the heading that begins at the row; else empty */
#define QUORRA_LIST_HEADING_SENTENCE 10u /* the sentence under that heading */
#define QUORRA_LIST_REFUSED          11u /* why what was last given for the row was not taken; else empty */
#define QUORRA_LIST_PAGE             12u /* a page's name, by its number in place of the row's;
                                          * QUORRA_OUT_OF_RANGE past the last */
#define QUORRA_LIST_BACK             13u /* the button for quorra_window_list_back; empty without one */
#define QUORRA_LIST_BACK_TIP         14u /* what it does */
#define QUORRA_LIST_LEADS            15u /* the button for quorra_list_leads; empty without one */
#define QUORRA_LIST_CHOOSE           16u /* the button beside a QUORRA_LISTED_FOLDER */
#define QUORRA_LIST_CHOOSE_TITLE     17u /* what the chooser it opens is called; in a list with one answer the
                                          * second button opens it, empty where that does something else */
#define QUORRA_LIST_OTHER            18u /* the second button, for quorra_window_list_other; empty without one.
                                          * Where it opens a chooser for files, the caller gives the ticks as
                                          * they stand and then the files by quorra_window_list_give, and puts
                                          * the same list up again: also where no file was chosen */
#define QUORRA_LIST_CHOOSE_ENDINGS   19u /* the endings of the files that chooser is for, one on a line and without
                                          * the dot; empty where it is for none or for any */
/* What a row is. */
#define QUORRA_LISTED_CHOICE   0u /* one row of the list is chosen */
#define QUORRA_LISTED_TICK     1u /* a tick, answered with the others */
#define QUORRA_LISTED_PASSWORD 2u /* a line a password is typed in, which shows none of it */
#define QUORRA_LISTED_SHOWS    3u /* a tick that makes the passwords readable while it is set */
#define QUORRA_LISTED_MORE     4u /* what brings the rows that are further into sight, and puts them away */
#define QUORRA_LISTED_WORDS    5u /* one of some words, quorra_list_word */
#define QUORRA_LISTED_SWITCH   6u /* on or off */
#define QUORRA_LISTED_TEXT     7u /* a text a person writes */
#define QUORRA_LISTED_NUMBER   8u /* a whole number a person writes */
#define QUORRA_LISTED_FOLDER   9u /* a folder, written or found with a chooser */
#define QUORRA_LISTED_GONE     10u /* as a QUORRA_LISTED_CHOICE, of a thing that is gone: chosen, only the
                                    * second button takes it */
int32_t quorra_window_list_read(quorra_window *window, uint32_t act, quorra_list **list);
void quorra_list_free(quorra_list *list);
size_t quorra_list_len(const quorra_list *list);
/* A row's QUORRA_LISTED_*, the page it stands on, whether it is out of sight until the person asks for more,
 * what it holds — 1 for a tick or a switch that is on, the place of the word that stands — and how many words
 * it chooses from. */
int32_t quorra_list_row(const quorra_list *list, size_t row, uint32_t *kind, size_t *page, bool *further,
                        size_t *held, size_t *words);
/* `part` is a QUORRA_LIST_*, and `row` is read for those that are a row's or a page's. Two-call idiom. */
int32_t quorra_list_text(const quorra_list *list, uint32_t part, size_t row, char *out, size_t cap,
                         size_t *needed);
/* A word of a QUORRA_LISTED_WORDS. Two-call idiom; QUORRA_OUT_OF_RANGE past the last. */
int32_t quorra_list_word(const quorra_list *list, size_t row, size_t word, char *out, size_t cap,
                         size_t *needed);
/* Where QUORRA_LIST_LEADS' button leads: the act whose list is put up instead, and the page it is turned to.
 * QUORRA_NO_ANSWER in a list without that button. */
int32_t quorra_list_leads(const quorra_list *list, uint32_t *act, size_t *page);
/* What stands in a QUORRA_LISTED_PASSWORD row, told after every key; NULL for an empty line. The list holds
 * it until it is freed, prints none of it and wipes it. A caller wipes the bytes it handed over. */
int32_t quorra_list_type(quorra_list *list, size_t row, const char *typed);
/* What stands under the rows about the answer as it is, and in `good` whether the button takes it, asked after
 * every key and every tick; empty and true for a list that has nothing to say. `ticked` is as in
 * quorra_window_list_answer. Two-call idiom. */
int32_t quorra_list_judged(const quorra_list *list, const uint8_t *ticked, size_t count, bool *good, char *out,
                           size_t cap, size_t *needed);
/* A person changed a row of settings: to the word at `held`, on or off, or to `typed`, which is NULL for a
 * row that holds no text and is given when a person leaves the line or presses Enter in it. It holds and is
 * kept from now on, and the list is as it is afterwards: every row is read again. QUORRA_NO_ANSWER where it
 * was not taken, with QUORRA_LIST_REFUSED's reason, which stands until the row is changed again.
 * The list of QUORRA_ACT_COPY_FOR_PEOPLE takes a tick so too, 0 for no, and in `typed` the paths of the files
 * its chooser gave, one on a line, for which `row` is nothing. */
int32_t quorra_window_list_give(quorra_window *window, quorra_list *list, size_t row, size_t held,
                                const char *typed);
/* Every row on that page as it was before anybody changed it, save what is fixed. */
int32_t quorra_window_list_back(quorra_window *window, quorra_list *list, size_t page);
/* The rows of a list of settings as they are now, after a QUORRA_OWED_SETTINGS or anything else that may
 * have changed one while the list is up. All three are QUORRA_WRONG_KIND for a list with one answer, but the
 * first for the one named there. */
int32_t quorra_window_list_again(quorra_window *window, quorra_list *list);
/* What another window of this person's changes: a caller watches the folder of the settings for files that
 * end in .txt, by its own toolkit's means, and says so each time. What is different holds in this window
 * from then on, and QUORRA_OWED_SETTINGS is owed. The folder need not be there yet; QUORRA_NO_ANSWER for a
 * window that keeps no settings. */
int32_t quorra_window_settings_folder(const quorra_window *window, char *out, size_t cap, size_t *needed);
int32_t quorra_window_settings_heard(quorra_window *window);
/* The answer: a byte for each row of ticks, 0 for no, or the row chosen. `*act` is what the caller does
 * next: QUORRA_ACT_SAVE_COPY for the place of a copy that is made, which quorra_window_copy_name and
 * quorra_window_save_copy are then about, QUORRA_ACT_COPY_FOR_PEOPLE for the next step of that list, which
 * quorra_window_list_read reads, and else QUORRA_ACT_NOTHING. A state chosen opens in a tab of its
 * own, to be read. Where another document took the front since the list was read nothing is done, which is
 * said. QUORRA_OUT_OF_RANGE for an answer that is not one to this list, and QUORRA_NO_ANSWER for one that
 * quorra_list_judged calls not good. */
int32_t quorra_window_list_answer(quorra_window *window, const quorra_list *list, const uint8_t *ticked,
                                  size_t count, size_t row, uint32_t *act);
/* The button QUORRA_LIST_OTHER names, pressed while `row` is chosen: for the last files, that one is
 * forgotten. QUORRA_WRONG_KIND for a list without that button. */
int32_t quorra_window_list_other(quorra_window *window, const quorra_list *list, size_t row);
/* QUORRA_ACT_SAVE_COPY's answer: the document with its edits written as another file at `path`, the
 * place the person chose. The file it was opened from stays as it is, and its own path is refused.
 * `shown` is quorra_window_document_shown's as the dialogue opened; where another document is in
 * front by now nothing is written. Every refusal is owed as a sentence. quorra_window_copy_name is
 * the file name the dialogue starts with. NULL for a dialogue closed without a place: the password of a copy
 * that was to have one is wiped then. */
int32_t quorra_window_save_copy(quorra_window *window, uint64_t shown, const char *path);
int32_t quorra_window_copy_name(const quorra_window *window, char *out, size_t cap,
                                size_t *needed);
/*
 * *Make Smaller* (ADR 11588): what takes the room in the document in front, and the ways to take less, each
 * with the size it comes to. The sizes are worked out by another process, one after another, while the
 * dialogue is up; quorra_window_tick brings them as the other answers, and QUORRA_OWED_SMALLER says each time
 * that the dialogue is to be read again.
 */
#define QUORRA_SMALLER_TITLE    0u /* the dialogue's title */
#define QUORRA_SMALLER_ABOUT    1u /* the sentences over the rows, one on a line */
#define QUORRA_SMALLER_SAYS     2u /* what is said under them, read out as it changes */
#define QUORRA_SMALLER_GO       3u /* the button for quorra_window_smaller_goes, usable while `good` */
#define QUORRA_SMALLER_STOP     4u /* the button for quorra_window_smaller_stop, usable while `works` */
#define QUORRA_SMALLER_CLOSE    5u /* the button for quorra_window_smaller_close, which closing the dialogue is */
#define QUORRA_SMALLER_ROW      6u /* a row's name, and so on: `row` is read for these */
#define QUORRA_SMALLER_VALUE    7u /* what it comes to, at its right */
#define QUORRA_SMALLER_SENTENCE 8u /* the sentence under it */
#define QUORRA_SMALLER_TYPED    9u /* what stands in its line */
#define QUORRA_SMALLER_ALOUD   10u /* the row in one line, for a control that says nothing by itself */

/* What a row is, quorra_smaller_row's `kind`. */
#define QUORRA_SMALLER_KIND_BAR    0u /* a bar of `slices` parts, quorra_smaller_slice */
#define QUORRA_SMALLER_KIND_PART   1u /* a share, whose press shows its largest or puts them away: `on` */
#define QUORRA_SMALLER_KIND_REST   2u /* a share with nothing more to show */
#define QUORRA_SMALLER_KIND_ONE    3u /* one of the largest, under its share */
#define QUORRA_SMALLER_KIND_CHOICE 4u /* one of the several with this `of`; `on` for the one chosen */
#define QUORRA_SMALLER_KIND_LINE   5u /* a line to type a size in, quorra_window_smaller_type */
#define QUORRA_SMALLER_KIND_TICK   6u /* a tick, set where `on` */
#define QUORRA_SMALLER_KIND_MORE   7u /* what brings the rows after it into sight, and whether they are: `on` */
#define QUORRA_SMALLER_KIND_WORDS  8u /* the sentence alone */
#define QUORRA_SMALLER_KIND_BARRED 9u /* one of several that cannot be chosen here, greyed, its sentence the reason */
#define QUORRA_SMALLER_KIND_OPENS  10u /* a press goes to a page, or does at once what it says; `on` for the way back */
#define QUORRA_SMALLER_KIND_PICTURE 11u /* a page, quorra_smaller_picture; `on` while it is in sight as it is now */

/* The dialogue put up over the document in front. Where that is not to be made smaller a sentence is owed. */
int32_t quorra_window_smaller_open(quorra_window *window);
/* The three steps of an archive copy put up in the same dialogue (ADR 11667): for what, what may be lost, and
 * what will be lost, where the conversion runs. Each step is a QUORRA_SMALLER_KIND_MORE row, `on` while it is
 * open, and a press opens it. The document's level is asked first, so a question or a sentence can be owed
 * instead. A caller that has the steps calls this for a QUORRA_OWED_ARCHIVE, whose chooser is then gone; one
 * that does not has the chooser of quorra_window_archive as before. */
int32_t quorra_window_archive_steps_open(quorra_window *window);
int32_t quorra_window_smaller_read(const quorra_window *window, quorra_smaller **read);
void quorra_smaller_free(quorra_smaller *read);
/* Whether the button that goes on asks for the place of the file; otherwise quorra_window_smaller_goes opens
 * the next step and no place is to be asked for. */
int32_t quorra_smaller_asks_where(const quorra_smaller *read, bool *asks);
/* The `id` of the row that has the keyboard first: as the dialogue comes up, and where the row that had it has
 * gone, which coming back from a page is. */
int32_t quorra_smaller_first(const quorra_smaller *read, uint32_t *id);
int32_t quorra_smaller_stands(const quorra_smaller *read, size_t *rows, bool *good, bool *works);
/* `id` is the same for a row as long as it is there, so that a caller changes the controls it has and leaves
 * the keyboard where it is. */
int32_t quorra_smaller_row(const quorra_smaller *read, size_t row, uint32_t *id, uint32_t *kind, bool *on,
                           uint32_t *of, size_t *slices);
/* `wide` of a thousand, 0 for a share, whose one part is its colour in the bar; `colour` 0xRRGGBB. */
int32_t quorra_smaller_slice(const quorra_smaller *read, size_t row, size_t at, uint32_t *wide,
                             uint32_t *colour);
int32_t quorra_smaller_text(const quorra_smaller *read, uint32_t part, size_t row, char *out, size_t cap,
                            size_t *needed);
/* What a person did, by the row's `id`. QUORRA_NO_ANSWER where no dialogue is up. */
int32_t quorra_window_smaller_press(quorra_window *window, uint32_t id);
int32_t quorra_window_smaller_type(quorra_window *window, uint32_t id, const char *typed);
int32_t quorra_window_smaller_stop(quorra_window *window);
int32_t quorra_window_smaller_close(quorra_window *window);
/* The button that goes on was pressed. Where quorra_smaller_asks_where says so the file that is chosen is to
 * be saved: quorra_window_copy_name and quorra_window_save_copy are then about
 * it. The dialogue goes once it is written. QUORRA_NO_ANSWER while there is none to save. */
int32_t quorra_window_smaller_goes(quorra_window *window);
/* The page a QUORRA_SMALLER_KIND_PICTURE row shows (ADR 11695), which is the archive's or, while `on`, the
 * document's own: four bytes a dot, red, green, blue and opacity, row after row from the top. `drawing` is
 * another number for every other drawing, so that a caller makes a picture once of each and of `on`; its size
 * and `needed` are 0 while there is none. `needed` is as quorra_event_bytes says. QUORRA_WRONG_KIND for any other
 * row. */
int32_t quorra_smaller_picture(const quorra_smaller *read, size_t row, uint64_t *drawing, uint32_t *width,
                               uint32_t *height, uint8_t *out, size_t cap, size_t *needed);
/* The space bar or the pointer went down on that row, and was let go: the page is in sight as it is now as long
 * as it is held. */
int32_t quorra_window_smaller_hold(quorra_window *window, uint32_t id, bool held);
/* Escape. `went` is true where it went back from a page to the rows; where it is false the caller closes the
 * dialogue with quorra_window_smaller_close. */
int32_t quorra_window_smaller_back(quorra_window *window, bool *went);
/* The notices this program is distributed under, for QUORRA_ACT_NOTICES. */
int32_t quorra_notices(char *out, size_t cap, size_t *needed);
/* The find bar's words as they are typed: the places on the page shown that hold them are marked,
 * those of the whole document are counted, and the page stays; quorra_window_find goes to one. */
int32_t quorra_window_find_words(quorra_window *window, const char *needle);
/* What a find bar says beside its words: how many places in the document hold them and which of those is
 * marked, with "at least" before a number that pages still to be read may raise, or that there is none.
 * Empty for no words. A QUORRA_OWED_FINDS says that it is another. */
int32_t quorra_window_find_standing(const quorra_window *window, char *out, size_t cap,
                                    size_t *needed);

/* ------------------------------------------------------------------------------------------------
 * The row of buttons, the bar of the task beneath it, and the fields of the page and the size (ADR
 * 11173). What stands where is the library's, as the menus are, and is fixed while it is loaded.
 *
 * `list` is a QUORRA_TOOLS_* and `task` a task's place in the choice, which the row and the foot do
 * not read. QUORRA_OUT_OF_RANGE for a task or a place there is none of.
 */
int32_t quorra_tools_count(uint32_t list, uint32_t task, size_t *count);
/* What stands at a place: a QUORRA_PLACE_*, and the row of the menus it is about: a command's own,
 * and for a menu the first row of the submenu it opens. */
int32_t quorra_tools_place(uint32_t list, uint32_t task, size_t index, uint32_t *kind, size_t *row);
/* Which places stay in sight in `room`, one byte each, 1 for one that stays, where the place at an
 * index is `widths[index]` wide and a button *more* takes `more`. `count` is the list's own, and
 * `widths` and `shown` hold as many. Room is given the width 0. */
int32_t quorra_tools_fit(uint32_t list, uint32_t task, const int32_t *widths, size_t count,
                         int32_t room, int32_t more, uint8_t *shown);
/* The words no window changes, `part` a QUORRA_TOOLS_TEXT_*. The names and meanings of the tasks and
 * the names of the sizes are lists: QUORRA_OUT_OF_RANGE ends one. */
int32_t quorra_tools_text(uint32_t part, size_t index, char *out, size_t cap, size_t *needed);
/* Whether the tools show another thing than when this was last asked: asked after every call, with
 * whether the caller shows its side panel. A tool taken up since brings its bar with it. The two
 * calls below answer as this one last looked, and the states of the menus' rows with them. */
int32_t quorra_window_tools_moved(quorra_window *window, bool panel, bool *moved);
typedef struct quorra_window_tools {
    uint32_t task;   /* the task chosen, by its place in the choice */
    uint32_t hidden; /* 1 where the person hid the row and the bar */
    int32_t hand;    /* the row of the menus whose tool is in the hand with no button in sight, or -1 */
    uint32_t aim;    /* the pointer over the page: 0 what is under it, 1 a cross, 2 an open hand */
    int32_t size;    /* the size's place in its list, or -1 */
} quorra_window_tools;
int32_t quorra_window_tools_shown(const quorra_window *window, quorra_window_tools *shown);
/* What the fields show, `field` a QUORRA_FIELD_*. */
int32_t quorra_window_tools_text(const quorra_window *window, uint32_t field, char *out, size_t cap,
                                 size_t *needed);
/* A person chose a task, typed a page (a number, or the document's own name for it), or typed a size
 * or took one from the list. QUORRA_NO_ANSWER where what was typed means nothing: the reason is owed
 * as a sentence and read as QUORRA_FIELD_REFUSED. */
int32_t quorra_window_choose_task(quorra_window *window, uint32_t task);
int32_t quorra_window_type_page(quorra_window *window, const char *typed);
int32_t quorra_window_type_size(quorra_window *window, const char *typed);
/* The tool of a row of the menus stays in the hand after each use, for a double click on its button;
 * and whatever is in the hand put down, for a press on the button that shows it. */
int32_t quorra_window_keep_tool(quorra_window *window, size_t index);
int32_t quorra_window_put_tool_down(quorra_window *window);

/* ------------------------------------------------------------------------------------------------
 * The ribbon: the tools with large pictures and their words, a tab for each task (ADR 11204). It is
 * the other form of the row and holds every row of the menus. A person changes between the two with
 * two rows of the menus, and a caller shows the one quorra_window_ribbon names.
 *
 * `list` is a QUORRA_RIBBON_*, `tab` a tab's place and `group` a group's place in it; the line and
 * the *File* menu read neither. QUORRA_OUT_OF_RANGE for a tab, a group or a place there is none of.
 * What a place is about is quorra_tools_place's.
 */
int32_t quorra_ribbon_count(uint32_t list, uint32_t tab, size_t group, size_t *count);
int32_t quorra_ribbon_place(uint32_t list, uint32_t tab, size_t group, size_t index, uint32_t *kind,
                            size_t *row);
/* The words, `part` a QUORRA_RIBBON_TEXT_*. The tabs and the groups of one are lists:
 * QUORRA_OUT_OF_RANGE ends one. */
int32_t quorra_ribbon_text(uint32_t part, uint32_t tab, size_t group, char *out, size_t cap,
                           size_t *needed);
/* The letter at `index` among those of a tab, which a person types once the tab is open: a character
 * of ASCII, with a QUORRA_REACH_* and the row, or the group's place. QUORRA_OUT_OF_RANGE ends them.
 * A letter is the same in every width: that of a group is the button it is in a narrow window, and
 * else the menu its name opens. */
int32_t quorra_ribbon_letter(uint32_t tab, size_t index, uint32_t *letter, uint32_t *reach,
                             size_t *about);
/* The QUORRA_SHAPE_* of each of `groups` groups in `room`. `widths` holds three for each, one group
 * after another: with large pictures, with small ones, as one button. *more* takes `more`. */
int32_t quorra_ribbon_fit(const int32_t *widths, size_t groups, int32_t room, int32_t more,
                          uint8_t *shapes);
/* Which places of the line of tabs stay in `room`, one byte each, and in `*one` whether the tabs are
 * one button, `one_tab` wide, that names the open one. `count` is the line's own. A command that went
 * is offered in the *File* menu. */
int32_t quorra_ribbon_fit_line(const int32_t *widths, size_t count, int32_t one_tab, int32_t room,
                               bool *one, uint8_t *stays);
typedef struct quorra_ribbon {
    uint32_t form; /* 0 the row, 1 the ribbon */
    uint32_t tab;  /* the open tab */
    uint32_t body; /* where its groups are: 0 beneath the tabs, 1 folded away, 2 over the page */
} quorra_ribbon;
/* Which form the tools have and how the ribbon stands, asked after every call. With `window` NULL, how
 * a window that has no document begins on this system. */
int32_t quorra_window_ribbon(const quorra_window *window, quorra_ribbon *ribbon);
/* The ribbon takes a QUORRA_STEP_*, `tab` the tab a step of a tab is about, and `*ribbon` is how it
 * stands after it. A window without a document keeps its ribbon itself: with `window` NULL the step is
 * taken from `*ribbon`, and QUORRA_STEP_BEGIN gives that to the window of its first document. */
int32_t quorra_window_ribbon_step(quorra_window *window, quorra_ribbon *ribbon, uint32_t step,
                                  uint32_t tab);

/* ------------------------------------------------------------------------------------------------
 * The list of *Find a Command…*, for QUORRA_ACT_FIND_COMMAND and for a field beside the tools (ADR
 * 11205): the commands that what a person typed may mean, the likeliest first, and all of them for
 * nothing typed. `window` may be NULL, for one that has no document.
 */
int32_t quorra_commands_find(const quorra_window *window, const char *typed,
                             quorra_commands **commands);
void    quorra_commands_free(quorra_commands *commands);
int32_t quorra_commands_count(const quorra_commands *commands, size_t *count);
/* The row of the menus a line is about, whose name, chord and picture are read as a menu's, and
 * whether it can do nothing now, which the words beneath it then explain. */
int32_t quorra_commands_row(const quorra_commands *commands, size_t index, size_t *row,
                            bool *dimmed);
/* The words, `part` a QUORRA_COMMANDS_*; `index` is the line and read for what stands beneath one. */
int32_t quorra_commands_text(const quorra_commands *commands, uint32_t part, size_t index, char *out,
                             size_t cap, size_t *needed);
/* A row was chosen from the list and is done with quorra_window_menu_choose: the next list asked for
 * with nothing typed begins with it. */
int32_t quorra_window_command_used(quorra_window *window, size_t row);

/* ------------------------------------------------------------------------------------------------
 * The box of a note, where a person reads a comment with its answers and writes (ADR 11421). It comes
 * for a comment that is clicked, for *Note*, and for the commands about a comment, each of which the
 * window carries out; the caller draws it over the page and is owed a QUORRA_OWED_NOTE_BOX whenever it
 * is to look at it again.
 */
#define QUORRA_BOX_NAME          0u  /* what a screen reader calls it */
#define QUORRA_BOX_WHO           1u  /* who wrote the comment; empty where nobody says */
#define QUORRA_BOX_WHEN          2u  /* when it was last changed, or empty */
#define QUORRA_BOX_WORDS         3u  /* what it says; empty while its own words are in the field */
#define QUORRA_BOX_STATES        4u  /* what people marked it as, a line for each */
#define QUORRA_BOX_MORE          5u  /* the sentence for the answers not shown, or empty */
#define QUORRA_BOX_FIELD_LABEL   6u  /* what the field is for */
#define QUORRA_BOX_FIELD_TEXT    7u  /* what it holds as it is put up */
#define QUORRA_BOX_ANSWER_WHO    8u  /* the same four of the answer at `index` */
#define QUORRA_BOX_ANSWER_WHEN   9u
#define QUORRA_BOX_ANSWER_WORDS  10u
#define QUORRA_BOX_ANSWER_STATES 11u
#define QUORRA_BOX_BUTTON_LABEL  12u /* the button at `index` */
#define QUORRA_BOX_BUTTON_TIP    13u /* what it will do, or why it can do nothing now */
/* The field: under the answers where one is written, and in place of the words otherwise. */
#define QUORRA_BOX_FIELD_NONE  0u
#define QUORRA_BOX_FIELD_LINES 1u /* many lines, which Ctrl+Enter keeps */
#define QUORRA_BOX_FIELD_LINE  2u /* one, which Enter keeps */
/* The buttons. */
#define QUORRA_BOX_BUTTON_REPLY  0u
#define QUORRA_BOX_BUTTON_DONE   1u
#define QUORRA_BOX_BUTTON_CHANGE 2u
#define QUORRA_BOX_BUTTON_KEEP   3u
#define QUORRA_BOX_BUTTON_CLOSE  4u
#define QUORRA_BOX_BUTTON_SHOW_SIGNED 5u /* opens the document as the signature the box is about signed it */
/* The box as it is now; QUORRA_NO_ANSWER while none is up. */
int32_t quorra_window_note_box_read(const quorra_window *window, quorra_note_box **box);
void quorra_note_box_free(quorra_note_box *box);
/* The field it has, a QUORRA_BOX_FIELD_*, and how many answers and buttons. */
int32_t quorra_note_box_shape(const quorra_note_box *box, uint32_t *field, size_t *answers,
                              size_t *buttons);
/* `part` is one of the texts above, and `index` is read for an answer's and a button's. Two-call idiom. */
int32_t quorra_note_box_text(const quorra_note_box *box, uint32_t part, size_t index, char *out,
                             size_t cap, size_t *needed);
/* How far an answer stands in, 0 for one to the comment itself. */
int32_t quorra_note_box_depth(const quorra_note_box *box, size_t index, size_t *depth);
/* Which button, whether it can do something now, whether it is a tick, and whether that is on. */
int32_t quorra_note_box_button(const quorra_note_box *box, size_t index, uint32_t *which, bool *enabled,
                               bool *ticks, bool *on);
/* Whether `other` is the same box in the same stage saying the same: a caller then moves the one it shows
 * and leaves what is typed in it alone. */
bool quorra_note_box_stands_as(const quorra_note_box *box, const quorra_note_box *other);
/* Where a box of this size stands, all in device pixels of the viewport. `room` is four floats, the left,
 * the top, the width and the height of the part of the page nothing of the caller's lies over. */
int32_t quorra_window_note_box_place(const quorra_window *window, float wide, float tall,
                                     const float *room, float *x, float *y);
/* What the field holds, told after every key: a press beside the box keeps it. */
int32_t quorra_window_note_box_typed(quorra_window *window, const char *text);
int32_t quorra_window_note_box_press(quorra_window *window, uint32_t which);
/* Escape: an answer that is written is left first, then the box. Nothing is written, and the words are
 * there again when the box is opened next. */
int32_t quorra_window_note_box_leave(quorra_window *window);
/* The window of a comment was pressed, named by its popup: the box comes in its place. */
int32_t quorra_window_open_note(quorra_window *window, uint32_t number, uint16_t generation);

/* ------------------------------------------------------------------------------------------------
 * The strip beside the page that says who signed, and what is drawn over the page for it (ADRs 11427,
 * 11471): read anew at each QUORRA_OWED_SIGNATURE_STRIP. It stands between the page's area and the window's
 * edge, as tall as that area, and takes its width from it, so that the caller tells the window another
 * size (quorra_window_resize). A caller draws the lines it is given: what a plate is of is no part of
 * this interface, and a new kind of plate, or one with another edge, comes through the same calls.
 * The card a plate or a place on the page brings up is a quorra_note_box.
 */
#define QUORRA_SIGNATURE_STRIP_NAME     0u /* what a screen reader calls the strip */
#define QUORRA_SIGNATURE_STRIP_HEADING  1u /* the upper line of the plate at `index`, where there is room for words */
#define QUORRA_SIGNATURE_STRIP_UNDER    2u /* the lower one, two lines tall at most */
#define QUORRA_SIGNATURE_STRIP_SENTENCE 3u /* the whole of it: its tip, and what a screen reader says */
#define QUORRA_SIGNATURE_STRIP_NEWS     4u /* what came to it, for a screen reader to say wherever the keyboard is: in the
                                       * first read after it came and in no other, empty in the rest */
#define QUORRA_SIGNATURE_STRIP_LINES_EDGE   0u /* a plate's edge, in logical pixels from the strip's left side and
                                           * the plate's top */
#define QUORRA_SIGNATURE_STRIP_LINES_SYMBOL 1u /* the shape on a plate, in a square of one by one */
#define QUORRA_SIGNATURE_STRIP_LINES_OVER   2u /* over the page: the frames and what ties them to the strip, in
                                           * device pixels of the viewport */
/* How a line is drawn, all lengths in the unit of its points. */
typedef struct quorra_signature_strip_line {
    size_t   points; /* pairs of floats, x and y */
    float    width;
    float    dash;   /* how long a dash and a gap are; 0 for a line that is whole */
    uint32_t colour; /* 0xRRGGBB */
    uint32_t closed; /* 1 where the last point is joined to the first */
} quorra_signature_strip_line;
/* The whole as it is now, in the colours for a window that is dark or light; freed with
 * quorra_signature_strip_free. What lies over the page has one colour for both, since paper is light. */
int32_t quorra_window_signature_strip_read(const quorra_window *window, bool dark, quorra_signature_strip **read);
void quorra_signature_strip_free(quorra_signature_strip *read);
/* The strip's width in logical pixels, 0 where there is none; whether it has room for words; its plates,
 * from the top, in the order they are read out; and the lines over the page. Each may be NULL. */
int32_t quorra_signature_strip_shape(const quorra_signature_strip *read, float *width, bool *words, size_t *plates,
                                size_t *over);
/* While a card is up, how dark the page is but for the card, of 255, and the place left light: eight
 * floats, four corners in device pixels, written where has_place is true. QUORRA_NO_ANSWER while none is. */
int32_t quorra_signature_strip_shade(const quorra_signature_strip *read, uint32_t *dark, bool *has_place, float *quad);
/* Where the plate at `index` stands, in logical pixels from the strip's top, and how many lines its shape has. */
int32_t quorra_signature_strip_plate(const quorra_signature_strip *read, size_t index, float *top, float *height,
                                size_t *lines);
/* `part` is one of the texts above. Two-call idiom. */
int32_t quorra_signature_strip_text(const quorra_signature_strip *read, uint32_t part, size_t index, char *out,
                               size_t cap, size_t *needed);
/* A line, `of` a QUORRA_SIGNATURE_STRIP_LINES_*: `index` is the plate, or the line over the page, and `line` the
 * line of a shape, 0 for the others. `points` may be NULL, to ask how many there are; `cap` is in floats. */
int32_t quorra_signature_strip_line_read(const quorra_signature_strip *read, uint32_t of, size_t index, size_t line,
                                    quorra_signature_strip_line *drawn, float *points, size_t cap);
/* The plate at `index` of what was read was pressed: its card comes, and its place into sight. */
int32_t quorra_window_signature_strip_press(quorra_window *window, const quorra_signature_strip *read, size_t index);

/* ------------------------------------------------------------------------------------------------
 * What an assistive technology is told of the pages (ADRs 11633, 11634), for a caller that hands it to its
 * platform itself: the same elements, called the same and in the same order, as every other window of this
 * program publishes. Nothing is made until it is read, so a caller reads only where somebody asks it. What
 * was read is still so while quorra_window_accessible_stands says it is, which costs next to nothing to ask
 * after each call; then it is read again. An untagged page says that it is one, and has its text. Where there
 * is no element, its number is SIZE_MAX.
 */
#define QUORRA_ACCESSIBLE_KIND_GROUP         0u /* things that belong together, and what no other kind fits */
#define QUORRA_ACCESSIBLE_KIND_PAGE          1u /* a page, which has a text */
#define QUORRA_ACCESSIBLE_KIND_STATUS        2u /* what could not be drawn or read on the page before it */
#define QUORRA_ACCESSIBLE_KIND_REGION        3u /* a section with a title */
#define QUORRA_ACCESSIBLE_KIND_HEADING       4u /* `level` is its depth, 0 for a title */
#define QUORRA_ACCESSIBLE_KIND_PARAGRAPH     5u
#define QUORRA_ACCESSIBLE_KIND_WORDS         6u /* words in something else, or a sentence about the page */
#define QUORRA_ACCESSIBLE_KIND_LINK          7u
#define QUORRA_ACCESSIBLE_KIND_PICTURE       8u
#define QUORRA_ACCESSIBLE_KIND_FORMULA       9u
#define QUORRA_ACCESSIBLE_KIND_LIST          10u
#define QUORRA_ACCESSIBLE_KIND_LIST_ITEM     11u
#define QUORRA_ACCESSIBLE_KIND_TABLE         12u
#define QUORRA_ACCESSIBLE_KIND_ROW           13u
#define QUORRA_ACCESSIBLE_KIND_CELL          14u
#define QUORRA_ACCESSIBLE_KIND_ROW_HEADER    15u
#define QUORRA_ACCESSIBLE_KIND_COLUMN_HEADER 16u
#define QUORRA_ACCESSIBLE_KIND_BUTTON        17u
#define QUORRA_ACCESSIBLE_KIND_CHECK_BOX     18u
#define QUORRA_ACCESSIBLE_KIND_RADIO_BUTTON  19u
#define QUORRA_ACCESSIBLE_KIND_TEXT_FIELD    20u /* of one line or of many */
#define QUORRA_ACCESSIBLE_KIND_PASSWORD      21u
#define QUORRA_ACCESSIBLE_KIND_LIST_BOX      22u /* a list to choose in */
#define QUORRA_ACCESSIBLE_KIND_COMBO_BOX     23u /* a menu to choose in */
#define QUORRA_ACCESSIBLE_KIND_CHOICE        24u /* an entry of either */
#define QUORRA_ACCESSIBLE_KIND_COUNT         25u
#define QUORRA_ACCESSIBLE_IS_PLACED          1u /* `bounds` holds its place */
#define QUORRA_ACCESSIBLE_IS_PRESSES         2u /* a press on it does something */
#define QUORRA_ACCESSIBLE_IS_TICKS           4u /* it is a box that is ticked or not */
#define QUORRA_ACCESSIBLE_IS_TICKED          8u /* it is ticked */
#define QUORRA_ACCESSIBLE_IS_NEITHER         16u /* it is neither */
#define QUORRA_ACCESSIBLE_IS_READ_ONLY       32u /* a person cannot change it */
#define QUORRA_ACCESSIBLE_IS_REQUIRED        64u /* the form asks for it */
#define QUORRA_ACCESSIBLE_IS_MANY            128u /* more than one of its entries may be chosen */
#define QUORRA_ACCESSIBLE_IS_CHOICE          256u /* it can be chosen */
#define QUORRA_ACCESSIBLE_IS_CHOSEN          512u /* it is chosen */
#define QUORRA_ACCESSIBLE_IS_REPEATED        1024u /* its words are in the name of an element it stands in */
#define QUORRA_ACCESSIBLE_IS_ANNOTATION      2048u /* it is the annotation `number` and `generation` name */
#define QUORRA_ACCESSIBLE_NAME               0u /* what it is called */
#define QUORRA_ACCESSIBLE_VALUE              1u /* what a field holds */
#define QUORRA_ACCESSIBLE_DESCRIPTION        2u /* what is said about it beside its name; empty for most */
#define QUORRA_ACCESSIBLE_LANGUAGE           3u /* the language of its words, a BCP 47 tag */
#define QUORRA_ACCESSIBLE_ADDRESS            4u /* the address a link leads to */
#define QUORRA_ACCESSIBLE_TEXT               5u /* the whole text of the page it is on */
#define QUORRA_ACCESSIBLE_BY_WORD            0u
#define QUORRA_ACCESSIBLE_BY_LINE            1u
#define QUORRA_ACCESSIBLE_BY_PARAGRAPH       2u
#define QUORRA_ACCESSIBLE_ACT_PRESS          0u /* what a press on it does */
#define QUORRA_ACCESSIBLE_ACT_SHOW           1u /* it is scrolled into view, and no further */
/* One element. Places are in device pixels of the viewport. */
typedef struct quorra_accessible_element {
    uint64_t id;     /* the same from one reading to the next for the same element of a page */
    size_t   parent; /* the element it stands in, which is before it, or SIZE_MAX */
    uint32_t kind;   /* a QUORRA_ACCESSIBLE_KIND_* */
    uint32_t flags;  /* the QUORRA_ACCESSIBLE_IS_* that hold */
    uint32_t level;
    uint32_t number;
    uint32_t generation;
    float    bounds[4]; /* left, top, right, bottom */
    size_t   text_from; /* its characters in its page's text: the first */
    size_t   text_to;   /* and the one after the last */
    size_t   table;     /* the table it is a cell of, or SIZE_MAX */
    size_t   row;       /* from 0, as `column` is */
    size_t   column;
    size_t   row_span;
    size_t   column_span;
} quorra_accessible_element;
/* Everything there is to tell now, freed with quorra_accessible_free. */
/* QUORRA_NOT_YET where a worker has still to say some of it: read again after the next tick. */
int32_t quorra_window_accessible_read(const quorra_window *window, quorra_accessible **read);
void quorra_accessible_free(quorra_accessible *read);
/* Whether that is still what there is to tell. */
int32_t quorra_window_accessible_stands(const quorra_window *window, const quorra_accessible *read, bool *stands);
/* How many elements, each after the one it stands in, in the order a person meets them; and the one the
 * page's own keyboard focus is on, or SIZE_MAX. Either may be NULL. */
int32_t quorra_accessible_count(const quorra_accessible *read, size_t *count, size_t *focus);
int32_t quorra_accessible_element_read(const quorra_accessible *read, size_t index,
                                       quorra_accessible_element *element);
/* `part` is one of the six texts. Two-call idiom; QUORRA_NO_ANSWER where the element has no such text. */
int32_t quorra_accessible_text(const quorra_accessible *read, size_t index, uint32_t part, char *out, size_t cap,
                               size_t *needed);
/* The characters of the text of the page the element is on: how many bytes of it each is, and its place, four
 * floats as `bounds` is. `cap` and `needed` are in characters. What the page drew as one is one character. */
int32_t quorra_accessible_characters(const quorra_accessible *read, size_t index, uint32_t *bytes, float *places,
                                     size_t cap, size_t *needed);
/* The characters that each word, line or paragraph of it begins at, `unit` a QUORRA_ACCESSIBLE_BY_*. */
int32_t quorra_accessible_starts(const quorra_accessible *read, size_t index, uint32_t unit, size_t *starts,
                                 size_t cap, size_t *needed);
/* Does a QUORRA_ACCESSIBLE_ACT_* with the element, wherever the page has moved since it was read.
 * QUORRA_NO_ANSWER where it does no such thing, or is not in the window any more. */
int32_t quorra_window_accessible_act(quorra_window *window, const quorra_accessible *read, size_t index,
                                     uint32_t act);

/* The small bar that comes beside words once they are marked, with commands of the menus. It takes no
 * keyboard and is no more than a second way: any key, a scroll or the pointer gone away ends it. */
#define QUORRA_MARKED_BAR_GOES    0u /* it goes, if it is up */
#define QUORRA_MARKED_BAR_COMES   1u /* it is made anew and its place asked for */
#define QUORRA_MARKED_BAR_ENTERED 2u /* Tab was pressed: the keyboard goes to its first button */
int32_t quorra_owed_marked_bar(const quorra_owed *owed, size_t index, uint32_t *becomes);
/* Its commands, each a row of the menus, done with quorra_window_menu_choose, which ends the bar. */
int32_t quorra_window_marked_bar_count(const quorra_window *window, size_t *count);
int32_t quorra_window_marked_bar_line(const quorra_window *window, size_t index, size_t *row);
/* What a screen reader calls it. */
int32_t quorra_window_marked_bar_name(const quorra_window *window, char *out, size_t cap, size_t *needed);
/* Its place, as quorra_window_note_box_place's, `room` four floats; asked once each time it comes.
 * QUORRA_NO_ANSWER where it would cover a marked word, and then none is shown. */
int32_t quorra_window_marked_bar_place(quorra_window *window, float wide, float tall, const float *room,
                                       float *x, float *y);
/* Escape in it. */
int32_t quorra_window_marked_bar_leave(quorra_window *window);

/* ------------------------------------------------------------------------------------------------
 * The list of every comment of the document in front (ADR 11422): the panel QUORRA_TAB_COMMENTS. Its rows
 * are a page's name and beneath it that page's comments, and there may be a hundred thousand of them: a
 * caller has a list of as many rows, moves it by the changes, and asks for what a row says as it draws it.
 * Nothing is read before the caller says that the list is in sight. While it is, the window is owed a
 * QUORRA_OWED_COMMENTS whenever quorra_window_comments_read has something else to say.
 */
/* The panel is on the screen and turned to, or is no longer. */
int32_t quorra_window_comments_in_sight(quorra_window *window, bool in_sight);
/* The list, freed with quorra_comments_free. What moved of its rows since the last read is told once.
 * `anew`, the caller has no rows and wants them all; `typing`, a person is in the search, and the ways to
 * go on with it come too. */
int32_t quorra_window_comments_read(quorra_window *window, bool anew, bool typing,
                                    quorra_comments **comments);
void quorra_comments_free(quorra_comments *comments);
/* How many rows there are now, and how many changes, runs of chosen rows, ways to go on with the search and
 * acts are read below. `anew`, they are other rows than the caller had, as in another document: it takes
 * `rows` new ones and there are no changes. Each may be NULL. */
int32_t quorra_comments_shape(const quorra_comments *comments, size_t *rows, bool *anew, size_t *changes,
                              size_t *chosen, size_t *offers, size_t *acts);
/* The row the keyboard is on and the row to bring to the top now because the page did, -1 for none; and the
 * two switches. Each may be NULL. */
int32_t quorra_comments_stands(const quorra_comments *comments, int64_t *current, int64_t *top,
                               bool *pinned, bool *pale);
/* A change, carried out in their order: at `at`, `removed` rows go and `added` come. Where both are the
 * same the rows say something else and are the same rows. */
int32_t quorra_comments_change(const quorra_comments *comments, size_t index, size_t *at, size_t *removed,
                               size_t *added);
/* Chosen rows next to each other. */
int32_t quorra_comments_chosen(const quorra_comments *comments, size_t index, size_t *first, size_t *many);
/* What is done to the chosen rows, for one and for several. */
#define QUORRA_COMMENT_ACT_REPLY  0u /* in the comment's box */
#define QUORRA_COMMENT_ACT_DONE   1u /* a tick */
#define QUORRA_COMMENT_ACT_CHANGE 2u /* a note's own words, in its box */
#define QUORRA_COMMENT_ACT_DELETE 3u
#define QUORRA_COMMENT_ACT_ACCEPT 4u /* this and the rest for several alone */
#define QUORRA_COMMENT_ACT_REJECT 5u
#define QUORRA_COMMENT_ACT_YELLOW 6u
#define QUORRA_COMMENT_ACT_GREEN  7u
#define QUORRA_COMMENT_ACT_BLUE   8u
#define QUORRA_COMMENT_ACT_RED    9u
/* Which, whether it can do something now, whether it is a tick, whether that is on, and the colour it gives
 * as 0xFFRRGGBB, 0 for none. Each but `which` may be NULL. */
int32_t quorra_comments_act(const quorra_comments *comments, size_t index, uint32_t *which, bool *enabled,
                            bool *ticks, bool *on, uint32_t *colour);
#define QUORRA_COMMENTS_HINT        0u  /* what the search says while nothing is typed in it */
#define QUORRA_COMMENTS_PIN         1u  /* the switch that holds the list still, and what it does */
#define QUORRA_COMMENTS_PIN_TIP     2u
#define QUORRA_COMMENTS_PALE        3u  /* the switch for the page, and what it does */
#define QUORRA_COMMENTS_PALE_TIP    4u
#define QUORRA_COMMENTS_STATUS      5u  /* how many there are and how far the reading is */
#define QUORRA_COMMENTS_SOUGHT      6u  /* what is typed in the search */
#define QUORRA_COMMENTS_OFFER_LABEL 7u  /* the way to go on at `index` */
#define QUORRA_COMMENTS_OFFER_TEXT  8u  /* what the search holds once it is taken */
#define QUORRA_COMMENTS_ACT_LABEL   9u  /* the act at `index` */
#define QUORRA_COMMENTS_ACT_TIP     10u /* what it will do, or why it can do nothing now */
int32_t quorra_comments_text(const quorra_comments *comments, uint32_t part, size_t index, char *out,
                             size_t cap, size_t *needed);
/* One row, asked for as it is drawn and freed with quorra_comment_free. */
int32_t quorra_window_comment_read(const quorra_window *window, size_t row, quorra_comment **comment);
void quorra_comment_free(quorra_comment *comment);
/* Whether it is a page's name, which is passed over and never chosen; whether it is chosen; and the colour
 * of the comment as 0xFFRRGGBB, 0 for none. Each may be NULL. */
int32_t quorra_comment_shape(const quorra_comment *comment, bool *heading, bool *chosen, uint32_t *colour);
#define QUORRA_COMMENT_HEAD   0u /* who and when, or the page's name */
#define QUORRA_COMMENT_WORDS  1u /* what it says, or empty */
#define QUORRA_COMMENT_MARKED 2u /* the words it marks, shown pale and cut to two lines, or empty */
#define QUORRA_COMMENT_SAID   3u /* its states and answers, a line for each, shown pale, or empty */
#define QUORRA_COMMENT_SPOKEN 4u /* all of it as a screen reader says it */
int32_t quorra_comment_text(const quorra_comment *comment, uint32_t part, char *out, size_t cap,
                            size_t *needed);
/* What is typed in the search, told after every key. */
int32_t quorra_window_comments_seek(quorra_window *window, const char *text);
/* The switches. A person who scrolls the list has pressed in the first: the caller says so. */
int32_t quorra_window_comments_pin(quorra_window *window, bool on);
int32_t quorra_window_comments_pale(quorra_window *window, bool on);
/* The rows a person chose, `count` pairs of a first row and how many. One alone is where the keyboard is,
 * and the page goes there. */
int32_t quorra_window_comments_choose(quorra_window *window, const size_t *runs, size_t count);
/* The keyboard goes `by` comments on, over the pages' names, and the page with it; `extends` chooses all
 * between. A step too long ends at the first or the last; 0 goes to the first of the page in view where
 * the keyboard is on none. `row` is where it is then. QUORRA_NO_ANSWER in a list without a comment. */
int32_t quorra_window_comments_step(quorra_window *window, int32_t by, bool extends, size_t *row);
int32_t quorra_window_comments_act(quorra_window *window, uint32_t which);
/* The box of the comment the keyboard is on, quorra_window_note_box_read's. */
int32_t quorra_window_comments_open(quorra_window *window);
/* The outline of the comment the page has just gone to, `quad` eight floats as quorra_quads_get's, for the
 * seven tenths of a second in which it is ringed; QUORRA_NO_ANSWER at every other time. It is one of the
 * marks QUORRA_REPAINT_MARKS tells of. */
int32_t quorra_window_comment_ring(const quorra_window *window, float *quad);

/* ------------------------------------------------------------------------------------------------
 * How the words in the find bar are read, and the list of every place of them in the document in front (ADR
 * 11513): the panel QUORRA_TAB_FINDS. Its rows are a page's name and beneath it that page's finds, of which
 * there may be a hundred thousand: a caller keeps as many rows as it is told of and asks for the words of
 * those it draws. The pages are read while quorra_window_interval ticks.
 */
#define QUORRA_FIND_BAR_WHOLE_WORDS       0u /* the switch for whole words, and what it does */
#define QUORRA_FIND_BAR_WHOLE_WORDS_TIP   1u
#define QUORRA_FIND_BAR_SAME_CAPITALS     2u /* the switch for capitals, and what it does */
#define QUORRA_FIND_BAR_SAME_CAPITALS_TIP 3u
#define QUORRA_FIND_BAR_LIST              4u /* the button that opens the list, and what it does */
#define QUORRA_FIND_BAR_LIST_TIP          5u
int32_t quorra_find_bar_text(uint32_t part, char *out, size_t cap, size_t *needed);
/* The two switches, which count in every document of the window and for black out *everywhere* as well.
 * Each pointer may be NULL. */
int32_t quorra_window_find_switches(const quorra_window *window, bool *whole_words, bool *same_capitals);
int32_t quorra_window_find_switch(quorra_window *window, bool whole_words, bool same_capitals);
/* The list is on the caller's screen, or is no longer. While it is, what moves of its rows is kept. */
int32_t quorra_window_finds_in_sight(quorra_window *window, bool in_sight);
/* The list, freed with quorra_finds_free. What moved of its rows since the last read is told once. `anew`,
 * or another document in front since then: the caller drops its rows and takes `rows` new ones. */
int32_t quorra_window_finds_read(quorra_window *window, bool anew, quorra_finds **finds);
void quorra_finds_free(quorra_finds *finds);
/* How many rows there are, whether they are all new, how many changes there are, the row of the find a
 * person is on and the row to bring into sight now, each of the two -1 for none. Each may be NULL. */
int32_t quorra_finds_shape(const quorra_finds *finds, size_t *rows, bool *anew, size_t *changes,
                           int64_t *current, int64_t *top);
/* A change, carried out in the order of `index`: at `at`, `removed` rows go and `added` come. */
int32_t quorra_finds_change(const quorra_finds *finds, size_t index, size_t *at, size_t *removed,
                            size_t *added);
#define QUORRA_FINDS_STATUS    0u /* how many there are on how many pages, and how far the reading is */
#define QUORRA_FINDS_LAST_LINE 1u /* what could not be searched and why, or empty */
int32_t quorra_finds_text(const quorra_finds *finds, uint32_t part, char *out, size_t cap, size_t *needed);
/* One row, asked for as it is drawn and freed with quorra_find_free. */
int32_t quorra_window_find_read(const quorra_window *window, size_t row, quorra_find **find);
void quorra_find_free(quorra_find *find);
/* Whether it is a page's name, which no press and no key stops at. */
int32_t quorra_find_shape(const quorra_find *find, bool *heading);
#define QUORRA_FIND_BEFORE 0u /* the words before the find, or the page's name */
#define QUORRA_FIND_FOUND  1u /* the find, which no colour alone may tell from the rest */
#define QUORRA_FIND_AFTER  2u /* the words after it */
#define QUORRA_FIND_SPOKEN 3u /* all of it as a screen reader says it */
int32_t quorra_find_text(const quorra_find *find, uint32_t part, char *out, size_t cap, size_t *needed);
/* The page goes to the find in this row and marks it. */
int32_t quorra_window_finds_choose(quorra_window *window, size_t row);
/* The keyboard goes `by` finds on, over the pages' names, and the page with it; with none current, to the
 * first. `row` is where it is then. QUORRA_NO_ANSWER in a list without a find. */
int32_t quorra_window_finds_step(quorra_window *window, int32_t by, size_t *row);

/* ------------------------------------------------------------------------------------------------
 * The menu under the pointer: what a right click, a long press or the menu key offers for the thing it
 * was aimed at (ADR 11232). Asking for it changes nothing on the page, the marked words among it, and a
 * caller sends no pointer event for the press that asks. One is open at a time, and the next that is
 * asked for takes its place; one that closes with nothing chosen needs no call.
 */
/* Opens it. `asked` is a QUORRA_ASKED_*; `x` and `y`, device pixels of the viewport, are read for a
 * point, and `tab`, a place in the strip, for a tab. `*groups` is how many groups of lines it has, with
 * a line drawn between them, and the first `*pictured` of those are one row of small pictures where the
 * system's menus have such a row. QUORRA_NO_ANSWER where none opens. */
int32_t quorra_window_context_menu(quorra_window *window, uint32_t asked, float x, float y,
                                   size_t tab, size_t *groups, size_t *pictured);
/* The lines of a group, and the row of the menus a line is, whose words, chord and picture are read
 * as a menu's. A row that stands in a menu inside a menu says that one's name first here: "Rotate View
 * Left". What could not be done here is left out, so none is shown dimmed, and none has a tick:
 * each is something to do to the thing. QUORRA_NO_ANSWER
 * where no menu is open. */
int32_t quorra_window_context_menu_count(const quorra_window *window, size_t group, size_t *count);
int32_t quorra_window_context_menu_line(const quorra_window *window, size_t group, size_t index,
                                        size_t *row);
/* What a screen reader calls the menu. */
int32_t quorra_window_context_menu_name(const quorra_window *window, char *out, size_t cap,
                                        size_t *needed);
/* The thing the menu stands beside, a quadrilateral of eight floats in device pixels of the viewport,
 * where it was asked for with the keyboard; it can be out of sight. QUORRA_NO_ANSWER where it is
 * nowhere in particular. */
int32_t quorra_window_context_menu_beside(const quorra_window *window, float *quad);
/* The line of a row was chosen, and the menu is over. It is about the thing the menu was opened at, held
 * or focused or not. `*act` and `*by` are quorra_window_press's; with QUORRA_ACT_FIND the find bar opens
 * with the words of quorra_window_find_needle. QUORRA_NO_ANSWER where no menu is open, or another
 * document has come to the front since. */
int32_t quorra_window_context_menu_choose(quorra_window *window, size_t row, uint32_t *act,
                                          float *by);
/* The words that are looked for now; empty for none. */
int32_t quorra_window_find_needle(const quorra_window *window, char *out, size_t cap,
                                  size_t *needed);

/* ------------------------------------------------------------------------------------------------
 * The line above the page: what the program has to say in a person's words, and what to do about it
 * (ADRs 11213 and 11272). One line stands and the others wait behind it.
 *
 * WHERE IT STANDS. The page's area begins `*row` device pixels below the top of its room, and the line
 * is laid over that room from its top. Where no row is given yet the line lies over the top of the page
 * until the page next moves, so that a line that comes moves nothing. A document that will have
 * something to say has its row before page one is drawn.
 */
#define QUORRA_MESSAGE_SENTENCE 0u /* what it says */
#define QUORRA_MESSAGE_ALOUD    1u /* what a screen reader says: the kind in a word, and the sentence */
#define QUORRA_MESSAGE_PICTURE  2u /* the picture of its kind, as path data in a square of 20 */
#define QUORRA_MESSAGE_ACT      3u /* the words of a thing to do */
#define QUORRA_MESSAGE_MORE     4u /* "2 more", for the button that opens those behind it, or empty */
/* What a line is about, which decides its colour. */
#define QUORRA_MESSAGE_KIND_DECIDE       0u /* something the person has to decide */
#define QUORRA_MESSAGE_KIND_MAY_BE_WRONG 1u /* something on the page may be wrong or missing */
#define QUORRA_MESSAGE_KIND_CAN_BE_DONE  2u /* something that can be done with the document */
#define QUORRA_MESSAGE_KIND_DONE         3u /* something that was done; its line goes by itself */
/* The caller has such a line and it is `height` device pixels tall, or will be. Said before the first
 * quorra_window_resize, and again whenever a line was laid out. A window whose caller never says it has
 * none: its row stays 0, and everything is said in SAID records. */
int32_t quorra_window_message_measured(quorra_window *window, uint32_t height);
/* The caller's bar of a task stands over the same room, above the line, and is `height` device pixels
 * tall, or will be. Said when the line's height is. The room is for both, and comes and goes as the line's
 * does, so that taking up a task moves nothing; a caller whose bar has a row of its own never says it. */
int32_t quorra_window_bar_measured(quorra_window *window, uint32_t height);
/* Asked after every call. `*moved` is whether other lines stand than at the last asking, `*count` how
 * many there are, none in full screen, and `*row` how far down the page's area begins, in device pixels;
 * each may be null. An area that took its new size is told with quorra_window_resize, as any other. */
int32_t quorra_window_messages(quorra_window *window, bool *moved, size_t *count, uint32_t *row);
/* The line at `index`, the one to show first: the number it is known by, its QUORRA_MESSAGE_KIND_*, and
 * how many things there are to do about it, three at most. QUORRA_OUT_OF_RANGE past the lines. */
int32_t quorra_window_message(const quorra_window *window, size_t index, uint64_t *number,
                              uint32_t *kind, size_t *acts);
/* Its words, `part` a QUORRA_MESSAGE_*; `act` is read for a thing to do. */
int32_t quorra_window_message_text(const quorra_window *window, size_t index, uint32_t part,
                                   size_t act, char *out, size_t cap, size_t *needed);
/* Hide It. A line that has gone since is no fault, here and below. */
int32_t quorra_window_message_hide(quorra_window *window, uint64_t number);
/* The pointer or the keyboard is on the line, or has left it: one that goes by itself stays meanwhile. */
int32_t quorra_window_message_hold(quorra_window *window, bool held);
/* A thing to do was chosen. `*does` and `*by` are quorra_window_press's; QUORRA_ACT_SAID opens the list
 * of notices at the words of this line. */
int32_t quorra_window_message_act(quorra_window *window, uint64_t number, size_t act, uint32_t *does,
                                  float *by);
/* Everything the program said, the newest first, for QUORRA_ACT_SAID: one list for the process, as it
 * stood when it was read. `*at` is in seconds since 1970, -1 for the last entry of a list whose oldest
 * were let go, which says so; `*times` how often in a row it was said. */
#define QUORRA_NOTICE_DOCUMENT 0u /* the name of the document it is about, or empty */
#define QUORRA_NOTICE_SENTENCE 1u /* the line it stood as, or empty for what never stood there */
#define QUORRA_NOTICE_WORDS    2u /* the longer words */
int32_t quorra_notices_read(quorra_notice_list **notices);
/* Keeps words of the caller's own there: the inner words of something that went wrong in its window, whose
 * person is shown a plain sentence instead. */
int32_t quorra_notices_keep(const char *words);
void    quorra_notices_free(quorra_notice_list *notices);
int32_t quorra_notices_count(const quorra_notice_list *notices, size_t *count);
int32_t quorra_notices_when(const quorra_notice_list *notices, size_t index, int64_t *at,
                            uint32_t *times);
int32_t quorra_notices_text(const quorra_notice_list *notices, size_t index, uint32_t part, char *out,
                            size_t cap, size_t *needed);

/* ------------------------------------------------------------------------------------------------
 * The person's own settings, for a host whose window keeps how they had it (ADRs 11240 and 11275): one
 * file, read once before the first window, shared with this program's other windows. Under a handle of
 * quorra_settings_new nothing is read and nothing kept.
 */
/* The levels and words as the file has them, to be used as a handle of quorra_settings_new is and freed
 * the same. `width` and `height` are the inside of the window as delivered, in points. `as_delivered`,
 * for a command line that says so, neither reads the file nor writes it. The command line's words are
 * taken onto the handle afterwards, among them four a handle of quorra_settings_new does not know:
 * the window's size, the form of its tools, and the two about the file. */
int32_t quorra_settings_kept(bool as_delivered, uint32_t width, uint32_t height,
                             quorra_settings **settings);
/* Each setting, its value and where that is from, a line each, for a command line that asks for the
 * list rather than for a window. QUORRA_NO_ANSWER for a handle that reads no file. */
int32_t quorra_settings_list(const quorra_settings *settings, char *out, size_t cap, size_t *needed);
/* The size the person left the window at, or stated, in points: QUORRA_NO_ANSWER for none. Hold it to
 * the screen there is now, since it may have been another. */
int32_t quorra_settings_window_size(const quorra_settings *settings, uint32_t *width,
                                    uint32_t *height);
/* How the ribbon stands in a window opened under these that has no document yet. */
int32_t quorra_settings_ribbon(const quorra_settings *settings, quorra_ribbon *ribbon);
/* The inside of the window has this size now, in points, and is neither full screen nor maximised.
 * `window` is NULL while there is no document, and then this is said once, of the size it came up at. */
int32_t quorra_settings_takes_size(quorra_settings *settings, quorra_window *window, uint32_t width,
                                   uint32_t height);
/* The window closes, at the size it has or last had while neither full screen nor maximised: kept where
 * the person made it so. What is written is why it was not kept, or nothing. */
int32_t quorra_settings_closes_at(const quorra_settings *settings, const quorra_window *window,
                                  uint32_t width, uint32_t height, char *out, size_t cap,
                                  size_t *needed);
/* WHILE THERE IS NO DOCUMENT a caller's menus can still ask for the settings. The three calls are
 * quorra_window_list_read's, _give's and _back's for QUORRA_ACT_PREFERENCES, of what `settings` states: a
 * change is kept, and holds in every window opened under the handle afterwards. QUORRA_LIST_REFUSED then
 * also says of a change that holds why it could not be kept. QUORRA_NO_ANSWER from _read for a handle that
 * reads no file; the list is freed with quorra_list_free. */
int32_t quorra_settings_list_read(quorra_settings *settings, quorra_list **list);
int32_t quorra_settings_list_give(quorra_settings *settings, quorra_list *list, size_t row, size_t held,
                                  const char *typed);
int32_t quorra_settings_list_back(quorra_settings *settings, quorra_list *list, size_t page);

/* And the caller shows these words and, where the person wants their files remembered, the last of them, the
 * one opened last first (ADRs 11405 and 11443). Read once the window is up. What is listed is what the disk
 * says at that moment, and it is read again by asking again. QUORRA_NO_ANSWER for a handle that reads no
 * file of settings. */
#define QUORRA_START_OPEN         0u  /* the large button, which is QUORRA_ACT_OPEN_DOCUMENT */
#define QUORRA_START_DROP_HERE    1u  /* what stands beneath it, where a file can be dropped */
#define QUORRA_START_SAYS         2u  /* what a private window says of itself; else empty */
#define QUORRA_START_LAST_FILES   3u  /* the heading over the files; empty without one */
#define QUORRA_START_LAST_TIME    4u  /* the button for quorra_start_open_last_time; empty where nothing was */
#define QUORRA_START_FORGET_ONE   5u  /* the button beside a file */
#define QUORRA_START_FORGET_ALL   6u  /* the button for all of them; empty where none is kept */
#define QUORRA_START_ROW          7u  /* a file's name */
#define QUORRA_START_ROW_SENTENCE 8u  /* when it was opened, or that it is gone, and its folder */
#define QUORRA_START_ROW_PLACE    9u  /* its whole path */
#define QUORRA_START_SAID         10u /* the sentence about what was last forgotten, or that nothing more is remembered */
#define QUORRA_START_DO_NOT_REMEMBER 11u /* the button that ends the remembering; empty where there is none */
#define QUORRA_START_LOOK_FOR_IT  12u /* the button of a file that is gone */
#define QUORRA_START_LOOK_TITLE   13u /* what the chooser that looks for a row's file is called; empty for one that is there */
#define QUORRA_START_LOOK_FOLDER  14u /* the folder that chooser begins in; empty by the same rule */
#define QUORRA_START_SEARCH       15u /* the empty line that searches a long list; empty where the list is short */
#define QUORRA_START_NONE_FOUND   16u /* what stands in the list's place while a search finds none */
int32_t quorra_start_read(quorra_settings *settings, quorra_start **start);
/* Errands (ADRs 11657, 11659): what a person comes for with a file in the hand, each a tile of a window without
 * a document. `row` is the row of the menus that is its command, for quorra_menu_text's label and large picture;
 * one that is done `on_the_pages` opens the file as a document. */
#define QUORRA_ERRAND_SENTENCE 0u /* under its name */
#define QUORRA_ERRAND_ASKS_FOR 1u /* the title of the chooser for its file */
#define QUORRA_ERRAND_WORD     2u /* after --errand on a command line */
#define QUORRA_ERRAND_HEADING  3u /* over all of them */
#define QUORRA_ERRAND_WORKS    4u /* said while an archive copy is made */
#define QUORRA_ERRAND_STOP     5u /* the button that ends it */
#define QUORRA_ERRAND_ONE_AT_A_TIME 6u /* said of another that is begun meanwhile */
size_t quorra_errand_count(void);
int32_t quorra_errand_read(size_t errand, size_t *row, bool *on_the_pages);
int32_t quorra_errand_text(size_t errand, uint32_t part, char *out, size_t cap, size_t *needed);
/* `errand` begins with the file `window` was opened on. Called before its first quorra_window_resize, and not
 * followed by one unless the errand is done on the pages: no page is drawn, and the dialogue of the errand is
 * owed from quorra_window_tick once the file is read, QUORRA_OWED_SMALLER or QUORRA_OWED_ARCHIVE, after a
 * QUORRA_OWED_PASSWORD where it needs one. The line at its end is read as every line is. *Open* there opens the
 * new file in this window, which then wants a size. QUORRA_WRONG_KIND for a window that has one already. */
int32_t quorra_window_begin(quorra_window *window, size_t errand);
/* What the caller's program does with a file that was written, said before the first is: the line at the end
 * offers these beside *Open*, and each is owed when it is pressed. A window that is told of none offers *Open*
 * alone. */
#define QUORRA_HAND_SHOWS   1u /* shows it in its folder: QUORRA_OWED_SHOW_FILE */
#define QUORRA_HAND_SENDS   2u /* gives it to the program for mail: QUORRA_OWED_SEND_FILE */
#define QUORRA_HAND_GOES_ON 4u /* begins an errand with it: QUORRA_OWED_BEGIN_ERRAND */
int32_t quorra_window_hands(quorra_window *window, uint32_t hands);
/* What `window` is making, which ends with it. Escape with Shift, by quorra_window_press, stops it. */
#define QUORRA_WORK_NOTHING 0u
#define QUORRA_WORK_ARCHIVE 1u /* an archive copy: no line above the page speaks of it while it is made */
#define QUORRA_WORK_COPY    2u /* another copy, whose line has a button that stops it */
int32_t quorra_window_work(const quorra_window *window, uint32_t *work);
int32_t quorra_owed_errand(const quorra_owed *owed, size_t index, size_t *errand);
void quorra_start_free(quorra_start *start);
size_t quorra_start_len(const quorra_start *start);
/* Whether the file in `row` is gone: it can be looked for, or forgotten. What is found is opened by its path. */
int32_t quorra_start_gone(const quorra_start *start, size_t row, bool *gone);
/* The small picture of a file's first page, read and freed as a page's quorra_thumbnail is: one small file of
 * this program's own read from the disk, so a window asks once it stands without them, a row at a time (ADR
 * 11536). Shown at half its pixels, no wider than 54 logical ones and no higher than 72. QUORRA_NO_ANSWER
 * where there is none, as for an encrypted file and one that is gone. */
int32_t quorra_start_picture(const quorra_start *start, size_t row, quorra_thumbnail **picture);
/* `part` is a QUORRA_START_*, and `row` is read for those that are a row's. Two-call idiom. */
int32_t quorra_start_text(const quorra_start *start, uint32_t part, size_t row, char *out, size_t cap,
                          size_t *needed);
/* The file in `row`, or every one, is forgotten; the rows after it move up. A caller that told its system's
 * list of a file takes it out there. */
int32_t quorra_start_forget(quorra_start *start, size_t row);
int32_t quorra_start_forget_all(quorra_start *start);
/* No more files are remembered. What was remembered before is not listed any more and stays until
 * quorra_start_forget_all, whose button therefore stands without a list too (ADR 11488). */
int32_t quorra_start_do_not_remember(quorra_start *start);
/* Only the files are listed that have every word of `typed` in their name or folder, in any letters; NULL and
 * the empty text list all. The rows are other ones after it. */
int32_t quorra_start_search(quorra_start *start, const char *typed);
/* The window for the file in `row`, as quorra_window_open_under makes one: QUORRA_UNREADABLE where it cannot
 * be opened. */
int32_t quorra_start_open(quorra_start *start, const quorra_settings *settings, size_t row,
                          quorra_window **window);
/* The window for what was open the last time, each at the page it was left at: one in front, the others in
 * tabs behind it from quorra_window_resize on. QUORRA_NO_ANSWER where nothing was. */
int32_t quorra_start_open_last_time(quorra_start *start, const quorra_settings *settings,
                                    quorra_window **window);

#ifdef __cplusplus
}
#endif

#endif /* PDF_VIEWER_H */
