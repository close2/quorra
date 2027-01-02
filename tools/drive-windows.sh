#!/usr/bin/env bash
# Drives the three windows — `quorra`, `quorra-gtk`, `quorra-qt` — through what a reader does with an
# open document, headless under Xvfb, and photographs every step; then `quorra-confined` through its
# opening caption's section and the one thing only it can show, a device refusal of a page its
# sandboxed worker sent as marks.
#
#   tools/drive-windows.sh [--out DIR] [--window NAME]... [--step FUNCTION]... [--bin DIR] [--display :N] [--confined]
#
# With `--confined` the windows that can have their documents read by a locked-down worker, which is
# `quorra-gtk`, are started with that word, so that the same steps say what is otherwise there.
#
# The list is `doc/verify.md`'s **The drive list**, under its `tools/drive-windows.sh` line: open, §12.2's Table 147 entries, the
# outline, page turns by key and wheel, zoom, find (a Latin word, an Arabic word, a word typed
# without the marks printed on it, and one placed under a mirroring text matrix), a popup, a link,
# a markup, §7.5.6's save read back, the pages panel, the restrictions levels, print, §7.6.4's password, and a form's §12.5.1 tab order, check
# box, choice and push button saved and re-read, and Annex O's fragment — a page, a search, and form
# data fetched from the drive's own loopback server at three `--submissions=` levels, `ask` answered both ways. Each step's
# observable is a title, a line the window printed, the saved file's bytes, what AT-SPI reads off the window, or a count of pixels of
# a colour the step draws, and the verdict is printed as
# `step<TAB>window<TAB>works|wrong|not offered|manual<TAB>what was seen<TAB>seconds`, one line
# each, into `$OUT/results.tsv`, where `seconds` is the wall-clock since the verdict before it — the
# first step of a window carries that window's launch — so the column sums to the drive and
# `tools/state.sh drive` can say where its time goes; the photographs are `$OUT/shots/<window>/<step>.png`, and every other
# top-level window the program has up (a popup, a dialog) is photographed beside it, because with no
# window manager GTK's and Qt's popups are not on the root's picture. A title is a weaker witness
# than the picture (ADR 1453), so no step rests on one where the window says more.
#
# The reopened form is read off the bus in all three windows: the toolkits' widgets, and `quorra`'s
# own form nodes, which carry §12.7.4.3's value as a text run and a choice's options as selectable
# items (ADR 1489).
#
# The reader's three policy words are driven in all four windows, each launched with the word and
# without it: a signature this drive makes is valid only under `--trust-anchors`, a reference XObject
# draws the page `--reference-files` supplies, and a layer is drawn for the reader `--reader-name`
# names and not for another (ADR 1580).
#
# And in all four windows, §12.7.4.3's commit — a tab out of a field and Enter in one, a character a
# field's keystroke script refuses and a value its commit refuses, each said (ADR 1592) — and §12.10's
# position on a geographic map, with a projected map registered in its base system's degrees beside
# it (ADRs 1593, 1918). In the two
# toolkit windows the committed values are then read off each control's own text as the fields
# display them, and the field's characters once its control holds the keyboard (ADR 1604).
#
# A step waits for the window's own word wherever the window gives one — its first frame's line
# under `--trace=launch`, a command's line under `events`, a title, a node on the bus, a colour on a
# photograph — each with a ceiling, rather than for a fixed time; an input the window says nothing
# about keeps its settle, with the reason beside the number (ADR 1605).
#
# And in all four windows, RFC 0008 section 6.3's level for a document's scripts: a total computed
# by a script under `--scripts off`, `on` and `ask` answered both ways, and the confined window
# pinned to `off` (ADR 1616); and in the three, a push-button a script paints red, drawn so at `on`
# and not at `off` (ADR 1617).
# A script's alert left unanswered under a four-second wait is withdrawn and its dialogue comes down,
# and an open action's `this.pageNum = 2` shows the third page (ADR 1643); an interval and a
# timeout an open action sets each turn a page on the window's own ticks, and `app.beep` is played
# or refused by name (ADR 1702); and in the three, a note's popup draws its /RC's red run red and
# the same note with /Contents alone draws none (ADR 1642); a tab's dots, rule and content leader
# reach its stop in both directions (ADR 1722); and a text note with no /Popup opens a window of its
# own when a script's `popupOpen` or the file's /Open opens it, and none when closed (ADR 1723); a
# person types into that window and the saved /Contents holds it (ADR 1726), a press and the arrow
# keys place the caret inside a plain note's window (ADR 1739), and a reply stating no
# /Popup is a comment in its note's window (ADR 1727); and in all four, a signature's published
# policy copy is fetched from the loopback server at `send`, bound by its digest and opened beside,
# told apart where the digest is another's, and not asked for at `refuse` or in the confined window
# (ADR 1738). And in all four, a text field's six Table 197 pointer and focus events and a page
# turn's Table 198 pair each run their script — through a toolkit's own control in the two that
# place one — and none runs in the confined window (ADR 1752).
#
# And in the two toolkit windows a page that draws for seconds is shown as it is built: the drive's
# own slow page photographed part-way, its first half drawn and its last mark not, before the window
# says its first frame (ADR 1825); `--step page_as_built_heavy` times the same on `HEAVY_FILE`.
#
# And in the three windows, §12.4.4's transitions photographed frame by frame — `quorra` on the device
# and under `--cpu` — where every picture between two settled pages is one of them or a sweep across
# both, and nothing else (ADR 1853).
#
# And in all four windows, a start where no session bus is: eight launches with the bus taken out
# of the environment, on a page whose image the sandboxed worker decodes, each saying its first
# frame (ADR 1907).
#
# And in all four windows, ISO 19005's conversion: `--archive 2b:at-least-a-scan` and Shift+A, the
# report's lines and the file beside the document read back, and the confined window saying it
# converts nothing (ADR 1954); and in the three others its three steps by the keyboard, where nothing was
# chosen at launch (ADR 11667).
#
# And a question a window asks before it acts is answered, and that it was asked is judged: a media
# file or a sound before it is played or handed on (ADR 3201), an address on this machine before it is
# reached at every level but `refuse` (ADR 4436), a document that opens full screen before it does
# (ADR 3991).
#
# `--step FUNCTION` runs the named steps alone, in each window asked for; a step that window's list
# does not hold says `not offered` there, and a name in no list is refused (ADR 2045).
#
# And one step outside the list, run by `--step heavy_open` alone: a heavy document's window path
# timed in all four windows — the first frame, each process's peak memory, what the page crossed as,
# and how long a key waited while it loaded (ADR 1815); `tools/state.sh heavy` is its clock walk.
#
# And two things a screen reader does, through AT-SPI alone: it asks which window is the active one,
# whose frame says so with the keyboard in it and not without (ADR 1565), and it clicks a text field
# in the document's tree and types into it, which the saved file then holds (ADR 1566).
#
# Coordinates are ASKED of the window where it can answer: the drive runs on a private session bus
# with AT-SPI on it, and the outline rows, the pages tab and row, the check box and the choice are
# found by role and name and clicked at the centre of `Component.GetExtents` — so a change of layout
# moves the click with the widget; the popup's icon and the link are found on the
# photograph, by the colour each is drawn in. `quorra-gtk` and `quorra-qt` answer for all of them; `quorra`
# draws its own panels and publishes bounds (accesskit) only for the document's nodes, so its form
# controls are asked and its panel rows are not. What is not answered falls back to the coordinates
# measured on the fixtures this script writes, at Xvfb's 1400x1100, and `$OUT/coordinates.tsv` says
# which each click was. A step that clicks nothing says `wrong` with the title it saw. The release
# binaries are taken from `--bin` (default: this worktree's release directory); build them first:
#   cargo build --release -p viewer-ui --bin quorra --bin quorra-confined -p viewer-gtk \
#                         --bin quorra-gtk -p viewer-qt --bin quorra-qt
#   cargo build --release -p viewer-confined --bin pdf-view-worker
#   cargo build --release -p pdf-media-worker -p quorra-sound -p quorra-transform --bins
#   cargo build --release -p pdf-script-worker --features engine --bin pdf-script-worker
# the last in a run of its own, so that no window links the engine (ADR 1616). The sandbox worker is
# built as the drive's own `--build` (ADR 1710):
#   tools/bounded.sh --build '--release -p pdf-sandbox --bins' -- tools/drive-windows.sh
# The helpers are the
# programs a window starts beside itself, `HELPERS` below; the drive says at its start which are not
# there and what is not driven for want of each. `quorra-retrieve-worker` and `quorra-print-worker` are
# not among them: the first is the command line's and the second is Windows', and no window here
# starts either.
# Needs Xvfb, xdotool, xmodmap, xwd, ImageMagick's `magick` and python3 with pikepdf; the accessibility step
# and the asked coordinates need at-spi2-core and python3's `gi` Atspi (Debian's gir1.2-atspi-2.0; a
# typelib unpacked elsewhere is named by GI_TYPELIB_PATH), and what asks the toolkit windows anything
# is `not offered` without them (ADR 11120). Nothing here is a gate: a test that skipped silently
# would be worse than none (doc/environment.md).
set -u
# No `__pycache__` where the workspace's `tools/*` glob would read it as a member (trap 114).
export PYTHONDONTWRITEBYTECODE=1

ROOT=$(cd "$(dirname "$0")/.." && pwd)
# Under the agent's task budget, the figure `tools/bounded.sh` writes once (trap 116, ADR 1612); a
# limit already at or under it is kept.
task_budget=$("$ROOT/tools/bounded.sh" --task-budget) || exit 1
[ "$(ulimit -u)" != unlimited ] && [ "$(ulimit -u)" -le "$task_budget" ] || ulimit -u "$task_budget" || exit 1
OUT="$ROOT/scratchpad/drive-windows"
DISPLAY_NUMBER=":93"
TARGET=$(cargo metadata --format-version 1 --no-deps --manifest-path "$ROOT/Cargo.toml" 2>/dev/null \
    | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])' 2>/dev/null)
BIN="${TARGET:-$ROOT/target}/release"
WINDOWS=()
STEPS=()
CONFINED=
while [ $# -gt 0 ]; do
    case "$1" in
        --out) OUT=$2; shift 2 ;;
        --window) WINDOWS+=("$2"); shift 2 ;;
        --bin) BIN=$2; shift 2 ;;
        --display) DISPLAY_NUMBER=$2; shift 2 ;;
        --step) STEPS+=("$2"); shift 2 ;;
        --confined) CONFINED=1; shift ;;
        *) echo "drive-windows: unknown argument $1" >&2; exit 2 ;;
    esac
done
[ ${#WINDOWS[@]} -eq 0 ] && WINDOWS=(quorra quorra-gtk quorra-qt quorra-confined)
# The full drive's list in each window, which `--step` reads as well: a step a window's list does not
# hold is not offered there, rather than run where the window has nothing for it to drive and judged
# wrong (ADR 2045). `quorra-confined` has a list of its own; the other three share one.
CONFINED_STEPS=(confined reader_words field_commit combo_commit scripts_levels script_asks
    script_withdrawn script_goto script_timer script_timer_quiet script_beep script_triggers located
    located_displayed signature_policy loading_bar zoom_past_the_bound
    zoom_past_the_bound_uncrossable zoomed_window_processor rendition_click movie_click sound_click
    link_levels launch_levels launch_menu submission_levels bare_session_start archive_converted union_declined)
WINDOW_STEPS=(drive accessibility reader_words field_commit combo_commit scripts_levels
    script_painted script_asks script_withdrawn script_goto script_timer script_timer_quiet
    script_beep script_triggers script_keys list_arrows combo_arrows popup_rich popup_face popup_rtl
    popup_spacing popup_scale popup_tall popup_list_rtl popup_tab popup_tab_rtl popup_leader
    note_window note_typed note_caret reply_threaded located located_displayed signature_policy
    loading_bar page_as_built zoom_stand_in retained_page zoomed_window zoom_past_the_bound
    transition_frames rendition_click movie_click sound_click link_levels launch_levels launch_menu
    submission_levels bare_session_start archive_converted union_declined)
# Outside every list, run by `--step` alone: each opens `HEAVY_FILE`, a document the drive does not
# write, and two of the three verdicts are times (ADRs 1815, 1825); each says itself in which
# windows it is offered.
OUTSIDE_STEPS=(heavy_open page_as_built_heavy zoom_past_the_bound_heavy)
# §12.4.4's presentation pump, at the end of the windows' list (ADR 2300).
WINDOW_STEPS+=(presentation_advances presentation_hidden presentation_behind presentation_switched)
# §12.2's /FitWindow read back from the geometry record, and a question held while presenting (ADRs
# 2308, 2309).
WINDOW_STEPS+=(fit_window presentation_held)
# Table 29's /PageMode /FullScreen asked of the reader first, answered both ways (ADR 3991).
WINDOW_STEPS+=(presentation_asked)
# The everyday errands of ADR 11126, their steps counted (ADR 11298).
WINDOW_STEPS+=(errands)
# The list of the last files stays shut until page one is up, and is no file before a yes (ADR 11402).
WINDOW_STEPS+=(files_after_page_one)
# The find bar's number and *Whole words*, and the list of every find beside the page (ADRs 11479, 11481).
WINDOW_STEPS+=(finds_counted)
# A copy that takes less room: its sizes, the copy, the work stopped and closed over (ADRs 11587, 11588).
WINDOW_STEPS+=(made_smaller smaller_seen archive_in_steps archive_seen)
# Pages taken out, brought back, moved and turned, saved and opened again (ADR 11675).
WINDOW_STEPS+=(pages_in_order)
# Several pages chosen in the panel: taken out together, brought back, moved, saved (ADR 11705).
WINDOW_STEPS+=(pages_chosen)
# The list of pages in the document's place, and back (ADRs 11747, 11748).
WINDOW_STEPS+=(page_grid)
WINDOW_STEPS+=(page_moved)
# A tile of the window without a document, the line at its end and what is next (ADRs 11657, 11658).
WINDOW_STEPS+=(errand_tiles)
in_list() { # name item…
    local name=$1 item
    shift
    for item in "$@"; do [ "$item" = "$name" ] && return 0; done
    return 1
}
# A name in no list is refused before anything starts: a part of a step is run by its step, and a
# misspelt step would otherwise be judged in every window.
for step in "${STEPS[@]}"; do
    in_list "$step" "${CONFINED_STEPS[@]}" "${WINDOW_STEPS[@]}" "${OUTSIDE_STEPS[@]}" || {
        echo "drive-windows: --step $step is in no window's list and not one of the steps outside them (${OUTSIDE_STEPS[*]})" >&2
        exit 2
    }
done
for tool in Xvfb xdotool xmodmap xwd magick python3; do
    command -v "$tool" >/dev/null || { echo "drive-windows: $tool is not installed" >&2; exit 2; }
done
for window in "${WINDOWS[@]}"; do
    [ -x "$BIN/$window" ] || { echo "drive-windows: no $BIN/$window — build it first" >&2; exit 2; }
done

# The programs a window starts beside itself, each with what a person does without it: said before the
# first step, so that a verdict further down is read with it (ADR 11120).
HELPERS=("pdf-view-worker:quorra-confined opens nothing"
    "pdf-sandbox-worker:an image in a format that is decoded confined is not drawn"
    "pdf-media-worker:no sound and no clip is decoded"
    "quorra-sound:no sound is played"
    "quorra-transform-worker:a conversion to PDF/A asks whether to run unconfined"
    "pdf-script-worker:no document's script runs")
MISSING_HELPERS=()
for helper in "${HELPERS[@]}"; do
    [ -x "$BIN/${helper%%:*}" ] && continue
    MISSING_HELPERS+=("${helper%%:*}")
    echo "drive-windows: no $BIN/${helper%%:*} — ${helper#*:}" >&2
done

export DISPLAY=$DISPLAY_NUMBER
# Every window draws on software Vulkan, pinned by both halves (ADR 2663, review 2394's U05, ADR
# 4049). Unpinned, wgpu picks the shared RX 580, and a window holds the device it brought up for
# its whole life — minutes of a drive step — while the shipped binaries install no lock hook (ADR
# 2664); another process's allocation during that life corrupts a job and can reset the card (ADR
# 2675). Locking each window instead would hold the shared lock for every step's whole life, which
# is the hold the owner asked to end. And this drive judges what the windows do, not how fast the
# card draws it. A missing driver file is refused here: Vulkan with no driver falls back to OpenGL
# on the hardware card without a word, so a pin naming nothing would be a hardware run.
LAVAPIPE=/usr/share/vulkan/icd.d/lvp_icd.json
[ -f "$LAVAPIPE" ] || { echo "drive-windows: no $LAVAPIPE — the windows would draw on the shared card" >&2; exit 2; }
export WGPU_BACKEND=vulkan VK_ICD_FILENAMES=$LAVAPIPE
FIXTURES="$OUT/fixtures"
mkdir -p "$FIXTURES"
# Settings of the drive's own, as delivered but for where a save goes: the steps read the copy beside
# the file, and the question a first save asks (ADR 11288) would leave it unwritten.
export XDG_CONFIG_HOME="$OUT/config"
rm -rf "$XDG_CONFIG_HOME"
mkdir -p "$XDG_CONFIG_HOME/quorra"
# And no window asks whether to remember the files, whose line would stand over the page (ADR 11402):
# the errand that opens them again asks for it itself. What is remembered, and the desktop's own list,
# are the drive's own too.
printf 'save = beside\nremember-files = off\n' > "$XDG_CONFIG_HOME/quorra/settings-more.txt"
export XDG_STATE_HOME="$OUT/state" XDG_DATA_HOME="$OUT/data"
rm -rf "$XDG_STATE_HOME" "$XDG_DATA_HOME"
mkdir -p "$XDG_STATE_HOME" "$XDG_DATA_HOME"
RESULTS="$OUT/results.tsv"
: > "$RESULTS"
XVFB=""
APP=""
BUS=""        # the private session bus's daemon, when AT-SPI is up
A11Y=""       # the accessibility bus's address on it
SERVER=""     # the loopback server Annex O's fetched `fdf` is served from
PORT=""       # its port

# Every process either bus has, by the pid the bus names — a service D-Bus activated for a window
# (the registry, a portal) is nobody's child here — then the session bus itself.
atspi_down() {
    [ -z "$BUS" ] && return
    local pid
    for pid in $( { busctl --user list --no-legend; [ -n "$A11Y" ] && busctl --address="$A11Y" list --no-legend; } \
                  2>/dev/null | awk '$2 ~ /^[0-9]+$/ {print $2}' | sort -u); do
        [ "$pid" != $$ ] && [ "$pid" != "$BUS" ] && kill "$pid" 2>/dev/null
    done
    kill "$BUS" 2>/dev/null
    BUS=""
}

# x_free N: whether display N may be started on — its lock is absent, or is this user's and names
# a server that is gone, in which case the lock and the socket are removed first. Another user's
# lock, a live server's and one not yet written are passed over (ADR 2317).
x_free() {
    local lock="/tmp/.X$1-lock" pid
    [ -e "$lock" ] || return 0
    [ -O "$lock" ] || return 1
    pid=$(tr -d ' \n' 2>/dev/null < "$lock")
    [[ "$pid" =~ ^[0-9]+$ ]] || return 1
    [ -d "/proc/$pid" ] && return 1
    [ -O "/tmp/.X11-unix/X$1" ] && rm -f "/tmp/.X11-unix/X$1"
    rm -f "$lock"
}
# x_stop PID N: stops the drive's own server on display N with TERM, which is the signal on which
# Xvfb removes its lock and socket; two seconds, then KILL, and whatever still names PID removed.
x_stop() {
    local pid=$1 lock="/tmp/.X$2-lock" state
    kill -TERM "$pid" 2>/dev/null
    for _ in $(seq 1 20); do
        state=$(awk '{ print $3 }' "/proc/$pid/stat" 2>/dev/null)
        { [ -z "$state" ] || [ "$state" = Z ]; } && break
        sleep 0.1
    done
    kill -KILL "$pid" 2>/dev/null
    wait "$pid" 2>/dev/null
    if [ "$(tr -d ' \n' 2>/dev/null < "$lock")" = "$pid" ]; then
        [ -O "/tmp/.X11-unix/X$2" ] && rm -f "/tmp/.X11-unix/X$2"
        rm -f "$lock"
    fi
}

finish() {
    [ -n "$APP" ] && kill "$APP" 2>/dev/null
    [ -n "$SERVER" ] && kill "$SERVER" 2>/dev/null
    atspi_down
    [ -n "$XVFB" ] && x_stop "$XVFB" "${DISPLAY_NUMBER#:}"
    wait 2>/dev/null
}
trap finish EXIT

# --- the fixtures ----------------------------------------------------------------------------------
python3 - "$FIXTURES" <<'PY' || { echo "drive-windows: the fixtures need python3's pikepdf" >&2; exit 2; }
import random, sys, pikepdf
from pikepdf import Name, Dictionary, Array, String
out = sys.argv[1]

def helv(pdf):
    return pdf.make_indirect(Dictionary(Type=Name.Font, Subtype=Name.Type1, BaseFont=Name.Helvetica,
                                        Encoding=Name.WinAnsiEncoding))

def page(pdf, font, text, extra=b"", box=(612, 792)):
    stream = (b"BT /F1 36 Tf 72 %d Td (%s) Tj ET\nBT /F1 14 Tf 72 %d Td "
              b"(The quorra drive fixture, a word to find.) Tj ET\n"
              % (box[1] - 100, text.encode(), box[1] - 130)) + extra
    pdf.pages.append(pikepdf.Page(Dictionary(
        Type=Name.Page, MediaBox=[0, 0, box[0], box[1]],
        Resources=Dictionary(Font=Dictionary(F1=font, Helv=font)),
        Contents=pdf.make_stream(stream))))
    return pdf.pages[-1]

# drive.pdf: an outline in three scripts, Table 147's /FitWindow /CenterWindow /DisplayDocTitle,
# §12.5.6.5's link to page three, §12.5.6.4's text annotation with §12.5.6.14's popup.
pdf = pikepdf.new()
font = helv(pdf)
p1 = page(pdf, font, "Page one",
          b"0 0 1 RG 2 w 70 498 m 300 498 l S\nBT /F1 18 Tf 72 505 Td (Go to page three) Tj ET\n")
p2 = page(pdf, font, "Page two")
p3 = page(pdf, font, "Page three", box=(792, 612))
link = pdf.make_indirect(Dictionary(Type=Name.Annot, Subtype=Name.Link, Rect=[70, 495, 300, 530],
                                    Border=[0, 0, 1], C=[0, 0, 1], Dest=[p3.obj, Name.Fit]))
note = pdf.make_indirect(Dictionary(Type=Name.Annot, Subtype=Name.Text, Rect=[400, 600, 424, 624],
                                    Contents=String("A popup note: the reader opened it."),
                                    T=String("Drive"), Name=Name.Comment, C=[1, 0.9, 0.2], F=4))
popup = pdf.make_indirect(Dictionary(Type=Name.Annot, Subtype=Name.Popup, Rect=[430, 480, 600, 600],
                                     Parent=note, Open=False, F=4))
note.Popup = popup
p1.obj.Annots = Array([link, note, popup])
items = [pdf.make_indirect(Dictionary(Title=String(title), Dest=[pg.obj, Name.Fit]))
         for title, pg in [("Chapter one", p1), ("第二章 页面", p2), ("الفصل 3: السلام", p3)]]
outlines = pdf.make_indirect(Dictionary(Type=Name.Outlines, First=items[0], Last=items[-1],
                                        Count=len(items)))
for i, item in enumerate(items):
    item.Parent = outlines
    if i:
        item.Prev = items[i - 1]
    if i + 1 < len(items):
        item.Next = items[i + 1]
pdf.Root.Outlines = outlines
pdf.Root.PageMode = Name.UseOutlines
pdf.Root.ViewerPreferences = Dictionary(FitWindow=True, CenterWindow=True, DisplayDocTitle=True)
pdf.docinfo[Name.Title] = String("Drive 三窗口 عنوان")
pdf.save(f"{out}/drive.pdf")

# drive-errands.pdf: 42 pages of lines, so that page 40 is a page, and one word that is on page 7
# alone (ADR 11126's errands).
pdf = pikepdf.new()
lines = pdf.make_indirect(Dictionary(Type=Name.Font, Subtype=Name.Type1, BaseFont=Name.Helvetica))
for number in range(1, 43):
    leaf = pdf.add_blank_page(page_size=(595, 842))
    leaf.Resources = Dictionary(Font=Dictionary(F1=lines))
    text = [f"BT /F1 24 Tf 60 780 Td (Page {number}) Tj ET"]
    text += [f"BT /F1 12 Tf 60 {758 - 18 * row} Td (Line {row} of page {number}: the quick brown fox"
             + (" and the quince" if number == 7 and row == 21 else "") + ".) Tj ET" for row in range(1, 39)]
    leaf.Contents = pdf.make_stream("\n".join(text).encode())
pdf.save(f"{out}/drive-errands.pdf")

# drive-drawing.pdf and drive-drawings.pdf: words, and then a page of strokes whose numbers have places
# nobody sees, a few thousand of them for a copy that is soon made and many for work that lasts.
strokes = random.Random(1)
block = "".join(f"{strokes.random() * 600:.5f} {strokes.random() * 250:.5f} m"
                f" {strokes.random() * 600:.5f} {strokes.random() * 250:.5f} l S\n" for _ in range(1000))
for name, blocks in (("drive-drawing", 5), ("drive-drawings", 200)):
    pdf = pikepdf.new()
    words = pdf.add_blank_page(page_size=(700, 300))
    words.Resources = Dictionary(Font=Dictionary(F1=pdf.make_indirect(
        Dictionary(Type=Name.Font, Subtype=Name.Type1, BaseFont=Name.Helvetica))))
    words.Contents = pdf.make_stream(b"BT /F1 24 Tf 60 240 Td (harbour lights over the water) Tj ET")
    pdf.add_blank_page(page_size=(700, 300)).Contents = pdf.make_stream(
        "".join(f"q 1 0 0 1 {one % 40} {one // 40} cm\n{block}Q\n" for one in range(blocks)).encode())
    pdf.save(f"{out}/{name}.pdf")

# drive-note.pdf: drive-errands.pdf's first page with a note by Ada beside its lines.
pdf = pikepdf.open(f"{out}/drive-errands.pdf")
del pdf.pages[1:]
pdf.pages[0].Annots = pdf.make_indirect(pikepdf.Array([pdf.make_indirect(Dictionary(
    Type=Name.Annot, Subtype=Name.Text, Rect=[400, 640, 420, 660], F=28, T=String("Ada"), C=[1, 0.8, 0],
    M=String("D:20260102030405Z"), Contents=String("Is this right?")))]))
pdf.save(f"{out}/drive-note.pdf")

# drive-comments.pdf: a note by Ada on each of drive-errands.pdf's first three pages.
pdf = pikepdf.open(f"{out}/drive-errands.pdf")
del pdf.pages[3:]
for number, leaf in enumerate(pdf.pages, 1):
    leaf.Annots = pdf.make_indirect(pikepdf.Array([pdf.make_indirect(Dictionary(
        Type=Name.Annot, Subtype=Name.Text, Rect=[400, 640, 420, 660], F=28, T=String("Ada"), C=[1, 0.8, 0],
        M=String("D:20260102030405Z"), Contents=String(f"Is number {number} right?")))]))
pdf.save(f"{out}/drive-comments.pdf")

# drive-form.pdf: six widgets in two columns, page /Tabs /C and /Annots in reverse, so that §12.5.1's
# column order (A C E B D F), row order (A B C D E F) and array order (F E D C B A) all differ.
pdf = pikepdf.new()
font = helv(pdf)
f1 = page(pdf, font, "Form")
page(pdf, font, "Form page two")
def appearance(body, w, h):
    return pdf.make_stream(body, Type=Name.XObject, Subtype=Name.Form, BBox=[0, 0, w, h],
                           Resources=Dictionary(Font=Dictionary(Helv=font)))
fields = {}
def widget(name, rect, **entries):
    fields[name] = pdf.make_indirect(Dictionary(
        Type=Name.Annot, Subtype=Name.Widget, T=String(name), Rect=rect, F=4, P=f1.obj,
        MK=Dictionary(BC=[0, 0, 0], BG=[0.9, 0.95, 1]), **entries))
text = String("/Helv 14 Tf 0 g")
widget("A", [72, 560, 272, 590], FT=Name.Tx, DA=text, V=String(""))
widget("B", [340, 560, 540, 590], FT=Name.Tx, DA=text, V=String(""))
widget("C", [72, 460, 272, 490], FT=Name.Tx, DA=text, V=String(""))
widget("D", [340, 460, 370, 490], FT=Name.Btn, V=Name.Off, AS=Name.Off,
       AP=Dictionary(N=Dictionary(Yes=appearance(b"0 g 4 4 22 22 re f", 30, 30),
                                  Off=appearance(b"0 G 1 w 1 1 28 28 re S", 30, 30))))
widget("E", [72, 360, 272, 390], FT=Name.Ch, Ff=131072, DA=text, V=String("Red"),
       Opt=[String("Red"), String("Green"), String("Blue")])
widget("F", [340, 360, 540, 390], FT=Name.Btn, Ff=65536,
       AP=Dictionary(N=appearance(b"0.8 g 0 0 200 30 re f 0 g BT /Helv 14 Tf 50 9 Td (Next page) Tj ET",
                                  200, 30)),
       A=Dictionary(S=Name.Named, N=Name.NextPage))
f1.obj.Annots = Array([fields[n] for n in "FEDCBA"])
f1.obj.Tabs = Name.C
pdf.Root.AcroForm = Dictionary(Fields=Array([fields[n] for n in "ABCDEF"]), DA=text,
                               DR=Dictionary(Font=Dictionary(Helv=font)))
pdf.save(f"{out}/drive-form.pdf")

# served/values.fdf: §12.7.8's form data for drive-form.pdf's field A, which Table Annex O.4's `fdf`
# fetches from the drive's own loopback server (ADR 1527).
import os
os.makedirs(f"{out}/served", exist_ok=True)
with open(f"{out}/served/values.fdf", "wb") as fdf:
    fdf.write(b"%FDF-1.2\n1 0 obj\n<< /FDF << /Fields [<< /T (A) /V (Fetched) >>] >> >>\nendobj\n"
              b"trailer\n<< /Root 1 0 R >>\n%%EOF\n")

# drive-password.pdf: §7.6.4.1's user password, "drive".
pdf = pikepdf.new()
page(pdf, helv(pdf), "Behind a password")
pdf.save(f"{out}/drive-password.pdf", encryption=pikepdf.Encryption(user="drive", owner="owner", R=6))

# drive-vowelled.pdf: "كَتَبَ" with its three fathas, in reading order (each glyph placed leftwards of
# the one before by TJ), through a Type 3 font whose /ToUnicode names the letters and the marks; a
# letter is a box and a fatha a bar above it, of no width (ADR 1477).
pdf = pikepdf.new()
# The TJ's 1000 moves each fatha's origin back a whole em, so its bar is drawn 550 units on, over
# the letter shown before it.
glyphs = {"l": b"500 0 d0 0 0 450 700 re f", "m": b"0 0 d0 550 780 350 60 re f"}
procs = Dictionary({f"/{name}": pdf.make_stream(body) for name, body in glyphs.items()})
cmap = (b"/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /Vowelled def "
        b"/CMapType 2 def 1 begincodespacerange <00> <FF> endcodespacerange 4 beginbfchar "
        b"<01> <0643> <02> <062A> <03> <0628> <04> <064E> endbfchar endcmap "
        b"CMapName currentdict /CMap defineresource pop end end")
type3 = pdf.make_indirect(Dictionary(
    Type=Name.Font, Subtype=Name.Type3, FontBBox=[0, 0, 950, 840],
    FontMatrix=[0.001, 0, 0, 0.001, 0, 0], CharProcs=procs,
    Encoding=Dictionary(Type=Name.Encoding, Differences=[1, Name.l, Name.l, Name.l, Name.m]),
    FirstChar=1, LastChar=4, Widths=[500, 500, 500, 0], Resources=Dictionary(),
    ToUnicode=pdf.make_stream(cmap)))
vowelled = page(pdf, helv(pdf), "Vowelled",
                b"BT /F2 60 Tf 300 500 Td [<01> 1000 <04> <02> 1000 <04> <03> 1000 <04>] TJ ET\n")
vowelled.obj.Resources.Font.F2 = type3
pdf.save(f"{out}/drive-vowelled.pdf")

# drive-mirrored.pdf: "عرب" placed glyph by glyph by TJ in reading order, each adjustment moving the
# pen back against the advance, under a mirroring text matrix — §9.4.4's text space, which the
# readback's word gaps are measured in (ADR 1490). The same Type 3 boxes, mapped to the three letters.
pdf = pikepdf.new()
cmap = (b"/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /Mirrored def "
        b"/CMapType 2 def 1 begincodespacerange <00> <FF> endcodespacerange 3 beginbfchar "
        b"<01> <0628> <02> <0631> <03> <0639> endbfchar endcmap "
        b"CMapName currentdict /CMap defineresource pop end end")
boxes = pdf.make_indirect(Dictionary(
    Type=Name.Font, Subtype=Name.Type3, FontBBox=[0, 0, 950, 840],
    FontMatrix=[0.001, 0, 0, 0.001, 0, 0],
    CharProcs=Dictionary({"/l": pdf.make_stream(glyphs["l"])}),
    Encoding=Dictionary(Type=Name.Encoding, Differences=[1, Name.l, Name.l, Name.l]),
    FirstChar=1, LastChar=3, Widths=[500, 500, 500], Resources=Dictionary(),
    ToUnicode=pdf.make_stream(cmap)))
mirrored = page(pdf, helv(pdf), "Mirrored",
                b"BT /F2 60 Tf -1 0 0 1 612 0 Tm 220 500 Td [<03> 1000 <02> 1000 <01>] TJ ET\n")
mirrored.obj.Resources.Font.F2 = boxes
pdf.save(f"{out}/drive-mirrored.pdf")

# drive-field.pdf: one text field holding "123", whose characters §12.7.4.3's layout places (ADR 1501).
pdf = pikepdf.new()
font = helv(pdf)
f1 = page(pdf, font, "Field")
held = pdf.make_indirect(Dictionary(
    Type=Name.Annot, Subtype=Name.Widget, T=String("N"), Rect=[72, 500, 372, 540], F=4, P=f1.obj,
    FT=Name.Tx, DA=String("/Helv 18 Tf 0 g"), V=String("123"),
    MK=Dictionary(BC=[0, 0, 0], BG=[0.9, 0.95, 1])))
f1.obj.Annots = Array([held])
pdf.Root.AcroForm = Dictionary(Fields=Array([held]), DR=Dictionary(Font=Dictionary(Helv=font)))
pdf.save(f"{out}/drive-field.pdf")

# drive-coverage.pdf: a thousand fifteen-point stars over the whole page. A few kilobytes of marks,
# so a confined worker sends them as a list rather than as pixels (ADR 0607), and more coverage than
# a device's scratch sheet holds, so the device refuses the frame (ADR 1478).
import math
pdf = pikepdf.new()
stars = []
for i in range(1000):
    cx, cy = 306 + (i % 7) * 3, 396 + (i % 5) * 3
    points = [(cx + 700 * math.cos(2 * math.pi * k * 7 / 15 + i * 0.01),
               cy + 700 * math.sin(2 * math.pi * k * 7 / 15 + i * 0.01)) for k in range(15)]
    stars.append("%.3f %.3f %.3f rg " % ((i % 3) / 3, (i % 5) / 5, (i % 7) / 7)
                 + "%.1f %.1f m " % points[0]
                 + " ".join("%.1f %.1f l" % point for point in points[1:]) + " h f")
pdf.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 612, 792],
                                         Contents=pdf.make_stream("\n".join(stars).encode()))))
pdf.save(f"{out}/drive-coverage.pdf")

# The reader's three policy words (ADR 1580): a page for each that draws one thing with the word and
# another without it.
import os, subprocess
os.makedirs(f"{out}/targets", exist_ok=True)
# drive-target.pdf: one page filled blue, with §14.4's identifier a reference names.
ident = [String(bytes.fromhex("d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1")), String(bytes.fromhex("e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2"))]
pdf = pikepdf.new()
pdf.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 612, 792],
    Contents=pdf.make_stream(b"0 0 1 rg 72 72 468 648 re f"))))
pdf.trailer.ID = Array(ident)
pdf.save(f"{out}/targets/drive-target.pdf")
# The identifier as the file now states it: a writer replaces the second string at every save.
ident = [String(bytes(s)) for s in pikepdf.open(f"{out}/targets/drive-target.pdf").trailer.ID]
# drive-reference.pdf: a reference XObject (§8.10.4) naming that page, whose proxy is grey.
pdf = pikepdf.new()
form = pdf.make_stream(b"0.5 g 72 72 468 648 re f", Type=Name.XObject, Subtype=Name.Form,
    BBox=[0, 0, 612, 792], Ref=Dictionary(F=String("drive-target.pdf"), Page=0, ID=Array(ident)))
pdf.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 612, 792],
    Resources=Dictionary(XObject=Dictionary(R=form)), Contents=pdf.make_stream(b"/R Do"))))
pdf.save(f"{out}/drive-reference.pdf")
# drive-audience.pdf: a green square in a group §8.11.4.4's User category names Ada for.
pdf = pikepdf.new()
group = pdf.make_indirect(Dictionary(Type=Name.OCG, Name=String("For Ada"),
    Usage=Dictionary(User=Dictionary(Type=Name.Ind, Name=String("Ada")))))
pdf.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 612, 792],
    Resources=Dictionary(Properties=Dictionary(oc=group)),
    Contents=pdf.make_stream(b"/OC /oc BDC 0 1 0 rg 72 72 468 648 re f EMC"))))
pdf.Root.OCProperties = Dictionary(OCGs=Array([group]), D=Dictionary(
    AS=Array([Dictionary(Event=Name.View, Category=Array([Name.User]), OCGs=Array([group]))])))
pdf.save(f"{out}/drive-audience.pdf")

# drive-signed.pdf: §12.8.3.3.1's adbe.pkcs7.detached signature by a certificate a root this drive
# issues certified; the root alone is in anchors/, which `--trust-anchors` names (§12.8.1's third
# question), and signing/ holds the keys and is named by nothing. The keys have 3 072 bits: the windows judge
# by today's clock, and ETSI TS 119 312 Table 6 phases out a smaller RSA modulus than 3 000 bits with 2026
# (ADR 4011). Its Tables 2 and 4 phase out this padding after 31 December 2034.
keys = os.path.join(out, "signing")
anchors = os.path.join(out, "anchors")
os.makedirs(keys, exist_ok=True); os.makedirs(anchors, exist_ok=True)
def run(*args):
    subprocess.run(args, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
k = lambda name: os.path.join(keys, name)
run("openssl", "req", "-x509", "-newkey", "rsa:3072", "-nodes", "-keyout", k("root.key"),
    "-out", os.path.join(anchors, "root.pem"), "-days", "3650", "-subj", "/CN=Drive root",
    "-addext", "basicConstraints=critical,CA:TRUE", "-addext", "keyUsage=critical,keyCertSign,cRLSign")
run("openssl", "req", "-newkey", "rsa:3072", "-nodes", "-keyout", k("signer.key"), "-out", k("signer.csr"),
    "-subj", "/CN=Drive signer")
with open(k("signer.ext"), "w") as ext:
    ext.write("basicConstraints=CA:FALSE\nkeyUsage=critical,digitalSignature,nonRepudiation\n")
run("openssl", "x509", "-req", "-in", k("signer.csr"), "-CA", os.path.join(anchors, "root.pem"),
    "-CAkey", k("root.key"), "-CAcreateserial", "-CAserial", k("root.srl"), "-days", "3650", "-extfile", k("signer.ext"), "-out", k("signer.pem"))

SIZE = 8192
content = b"BT /F1 24 Tf 72 700 Td (Signed by the drive) Tj ET"
objs = [
    b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /SigFlags 3 >> >>",
    b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Annots [4 0 R] /Contents 6 0 R "
    b"/Resources << /Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >> >> >>",
    b"<< /Type /Annot /Subtype /Widget /FT /Sig /T (Drive) /Rect [0 0 0 0] /F 132 /P 3 0 R /V 5 0 R >>",
    None,
    b"<< /Length %d >>\nstream\n" % len(content) + content + b"\nendstream",
]
sig_head = b"<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached /Name (Drive signer) /ByteRange "
placeholder_range = b"[0 0000000000 0000000000 0000000000]"
sig_tail = b" /Contents <" + b"0" * (2 * SIZE) + b"> >>"
objs[4] = sig_head + placeholder_range + sig_tail
body = bytearray(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")
offsets = []
for number, obj in enumerate(objs, 1):
    offsets.append(len(body))
    body += b"%d 0 obj\n" % number + obj + b"\nendobj\n"
xref = len(body)
body += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objs) + 1)
for offset in offsets:
    body += b"%010d 00000 n \n" % offset
body += b"trailer\n<< /Size %d /Root 1 0 R /ID [<0123456789abcdef0123456789abcdef> <0123456789abcdef0123456789abcdef>] >>\nstartxref\n%d\n%%%%EOF\n" % (len(objs) + 1, xref)
at = body.index(b"/Contents <" + b"0" * 16) + len(b"/Contents ")
end = at + 2 + 2 * SIZE
ranges = b"[0 %010d %010d %010d]" % (at, end, len(body) - end)
start = body.index(placeholder_range)
body[start:start + len(placeholder_range)] = ranges
with open(k("signed-part.bin"), "wb") as part:
    part.write(bytes(body[:at]) + bytes(body[end:]))
run("openssl", "cms", "-sign", "-binary", "-in", k("signed-part.bin"), "-signer", k("signer.pem"),
    "-inkey", k("signer.key"), "-certfile", os.path.join(anchors, "root.pem"), "-outform", "DER", "-md", "sha256",
    "-nosmimecap", "-out", k("signature.der"))
der = open(k("signature.der"), "rb").read()
assert len(der) <= SIZE
body[at + 1:at + 1 + 2 * len(der)] = der.hex().encode()
open(os.path.join(out, "drive-signed.pdf"), "wb").write(body)

# drive-commit.pdf: three number fields under AFNumber_Format and AFNumber_Keystroke and a read-only
# total under AFSimple_Calculate that /CO names, in row order (ADR 1592) — the shape of
# crates/pdf-model/tests/aform.rs and crates/viewer-core/tests/field_commit.rs.
pdf = pikepdf.new()
font = helv(pdf)
f1 = page(pdf, font, "Commit")
currency = Dictionary(
    F=Dictionary(S=Name.JavaScript, JS=String('AFNumber_Format(2, 0, 0, 0, "$", true);')),
    K=Dictionary(S=Name.JavaScript, JS=String('AFNumber_Keystroke(2, 0, 0, 0, "$", true);')))
priced = {}
for name, top in [("Price1", 600), ("Price2", 540), ("Price3", 480)]:
    priced[name] = pdf.make_indirect(Dictionary(
        Type=Name.Annot, Subtype=Name.Widget, T=String(name), Rect=[72, top - 30, 272, top], F=4,
        P=f1.obj, FT=Name.Tx, DA=text, AA=currency, MK=Dictionary(BC=[0, 0, 0], BG=[0.9, 0.95, 1])))
priced["Total"] = pdf.make_indirect(Dictionary(
    Type=Name.Annot, Subtype=Name.Widget, T=String("Total"), Rect=[72, 390, 272, 420], F=4, Ff=1,
    P=f1.obj, FT=Name.Tx, DA=text, MK=Dictionary(BC=[0, 0, 0], BG=[0.95, 0.95, 0.95]),
    AA=Dictionary(
        C=Dictionary(S=Name.JavaScript,
                     JS=String('AFSimple_Calculate("SUM", ["Price1", "Price2", "Price3"]);')),
        F=Dictionary(S=Name.JavaScript, JS=String('AFNumber_Format(2, 0, 0, 0, "$", true);')))))
f1.obj.Annots = Array([priced[n] for n in ["Price1", "Price2", "Price3", "Total"]])
f1.obj.Tabs = Name.R
pdf.Root.AcroForm = Dictionary(Fields=Array(list(priced.values())), CO=Array([priced["Total"]]),
                               DA=text, DR=Dictionary(Font=Dictionary(Helv=font)))
pdf.save(f"{out}/drive-commit.pdf")

# drive-combo.pdf: two editable combo boxes — Table 233 bits 18 and 19 — under the same currency
# /K and /F, whose text box holds characters until the commit exactly as a text field does
# (ADR 1617 section 5): one committed by a tab and displayed through /F, one refused at its commit.
pdf = pikepdf.new()
font = helv(pdf)
f1 = page(pdf, font, "Combo")
combos = {}
for name, top in [("Amount", 600), ("Other", 540)]:
    combos[name] = pdf.make_indirect(Dictionary(
        Type=Name.Annot, Subtype=Name.Widget, T=String(name), Rect=[72, top - 30, 272, top], F=4,
        P=f1.obj, FT=Name.Ch, Ff=(1 << 17) | (1 << 18), Opt=Array([String("1.00"), String("2.00")]),
        DA=text, AA=currency, MK=Dictionary(BC=[0, 0, 0], BG=[0.9, 0.95, 1])))
f1.obj.Annots = Array([combos[n] for n in ["Amount", "Other"]])
f1.obj.Tabs = Name.R
pdf.Root.AcroForm = Dictionary(Fields=Array(list(combos.values())), DA=text,
                               DR=Dictionary(Font=Dictionary(Helv=font)))
pdf.save(f"{out}/drive-combo.pdf")

# drive-script.pdf: the same three priced lines, and a total whose Table 199 /C is a script rather
# than one call of the AF library, so Tier 0 does not run it and only the script worker can; its
# /F is the library's, so the total displays as currency whoever computed it (ADR 1616).
pdf = pikepdf.new()
font = helv(pdf)
f1 = page(pdf, font, "Scripts")
priced = {}
for name, top in [("Price1", 600), ("Price2", 540), ("Price3", 480)]:
    priced[name] = pdf.make_indirect(Dictionary(
        Type=Name.Annot, Subtype=Name.Widget, T=String(name), Rect=[72, top - 30, 272, top], F=4,
        P=f1.obj, FT=Name.Tx, DA=text, AA=currency, MK=Dictionary(BC=[0, 0, 0], BG=[0.9, 0.95, 1])))
priced["Total"] = pdf.make_indirect(Dictionary(
    Type=Name.Annot, Subtype=Name.Widget, T=String("Total"), Rect=[72, 390, 272, 420], F=4, Ff=1,
    P=f1.obj, FT=Name.Tx, DA=text, MK=Dictionary(BC=[0, 0, 0], BG=[0.95, 0.95, 0.95]),
    AA=Dictionary(
        C=Dictionary(S=Name.JavaScript, JS=String(
            'event.value = Number(this.getField("Price1").value) + '
            'Number(this.getField("Price2").value) + Number(this.getField("Price3").value);')),
        F=Dictionary(S=Name.JavaScript, JS=String('AFNumber_Format(2, 0, 0, 0, "$", true);')))))
f1.obj.Annots = Array([priced[n] for n in ["Price1", "Price2", "Price3", "Total"]])
f1.obj.Tabs = Name.R
pdf.Root.AcroForm = Dictionary(Fields=Array(list(priced.values())), CO=Array([priced["Total"]]),
                               DA=text, DR=Dictionary(Font=Dictionary(Helv=font)))
pdf.save(f"{out}/drive-script.pdf")

# drive-asks.pdf: a script that asks the person (ADR 1628) — the open action's `app.alert` with
# the question icon and Yes and No, and a field whose Table 199 /V puts an `app.response` with a
# default answer at its commit and writes what came back into a second field.
pdf = pikepdf.new()
font = helv(pdf)
f1 = page(pdf, font, "Asks")
asked = {}
for name, top in [("Who", 600), ("Name", 540)]:
    asked[name] = pdf.make_indirect(Dictionary(
        Type=Name.Annot, Subtype=Name.Widget, T=String(name), Rect=[72, top - 30, 272, top], F=4,
        P=f1.obj, FT=Name.Tx, DA=text, MK=Dictionary(BC=[0, 0, 0], BG=[0.9, 0.95, 1])))
asked["Who"].AA = Dictionary(V=Dictionary(S=Name.JavaScript, JS=String(
    'var answered = app.response("Who is filling this in?", "Drive", "Ada");'
    ' if (answered) this.getField("Name").value = answered;')))
f1.obj.Annots = Array([asked[n] for n in ["Who", "Name"]])
f1.obj.Tabs = Name.R
pdf.Root.AcroForm = Dictionary(Fields=Array(list(asked.values())), DA=text,
                               DR=Dictionary(Font=Dictionary(Helv=font)))
pdf.Root.OpenAction = Dictionary(S=Name.JavaScript,
                                 JS=String('app.alert("Welcome to the drive", 2, 2, "Drive");'))
pdf.save(f"{out}/drive-asks.pdf")

# drive-goto.pdf: three pages and an open action whose script turns to the third — Adobe's
# `this.pageNum = 2`, which a host performs as a page turn (ADR 1643).
pdf = pikepdf.new()
font = helv(pdf)
for name in ["Turn one", "Turn two", "Turn three"]:
    page(pdf, font, name)
pdf.Root.OpenAction = Dictionary(S=Name.JavaScript, JS=String('this.pageNum = 2;'))
pdf.save(f"{out}/drive-goto.pdf")

# drive-timer.pdf: three pages and an open action that sets an interval turning one page forward
# every 300 ms until it clears itself on the third, and a timeout that turns back to the first at
# 1.5 s — Adobe's `app.setInterval`, `clearInterval` and `setTimeOut`, which a window ticks for
# (ADR 1702). An interval that never stopped would carry the window off the first page again.
pdf = pikepdf.new()
font = helv(pdf)
for name in ["Timer one", "Timer two", "Timer three"]:
    page(pdf, font, name)
pdf.Root.OpenAction = Dictionary(S=Name.JavaScript, JS=String(
    'var t = app.setInterval("this.pageNum++; if (this.pageNum == 2) app.clearInterval(t);", 300);'
    ' app.setTimeOut("this.pageNum = 0;", 1500);'))
pdf.save(f"{out}/drive-timer.pdf")

# drive-timer-quiet.pdf: an open action whose interval logs at each of its first two runs and
# changes nothing a page draws, and at its third writes a field and clears itself — so a page is
# interpreted again after the third alone (ADR 1771): a timer's script that changes nothing leaves
# the page as it is, and the third run is the count's own control.
pdf = pikepdf.new()
font = helv(pdf)
quiet = page(pdf, font, "Timer quiet")
written = pdf.make_indirect(Dictionary(
    Type=Name.Annot, Subtype=Name.Widget, T=String("Written"), Rect=[72, 450, 540, 480], F=4, Ff=1,
    P=quiet.obj, FT=Name.Tx, DA=text, V=String(""), MK=Dictionary(BC=[0, 0, 0], BG=[0.95, 0.95, 0.95])))
quiet.obj.Annots = Array([written])
pdf.Root.AcroForm = Dictionary(Fields=Array([written]), DA=text,
                               DR=Dictionary(Font=Dictionary(Helv=font)))
pdf.Root.OpenAction = Dictionary(S=Name.JavaScript, JS=String(
    'var n = 0; var t = app.setInterval("n++; console.println(\\"tick \\" + n + \\" ran\\");'
    ' if (n == 3) { this.getField(\\"Written\\").value = \\"written\\"; app.clearInterval(t); }",'
    ' 500);'))
pdf.save(f"{out}/drive-timer-quiet.pdf")

# drive-beep.pdf: an open action asking for the warning's sound, `app.beep(1)` (ADR 1702).
pdf = pikepdf.new()
font = helv(pdf)
page(pdf, font, "Beep")
pdf.Root.OpenAction = Dictionary(S=Name.JavaScript, JS=String('app.beep(1);'))
pdf.save(f"{out}/drive-beep.pdf")

# drive-triggers.pdf: two pages, the first carrying a text field whose Table 197 /AA states all six
# pointer and focus events and a read-only field each of them writes its name into, so the log and
# the saved /V each witness which ran and in which order; and both pages stating Table 198's /O and
# /C, each logging its event (ADR 1752). A third field's /E only logs, which changes nothing the page
# draws, so the page is not interpreted again when the cursor enters it (ADR 1771); it is not read-only,
# whose widget does not answer the pointer (Table 227 bit 1, ADR 3413).
pdf = pikepdf.new()
font = helv(pdf)
t1 = page(pdf, font, "Triggers one")
page(pdf, font, "Triggers two")
def logs(name):
    return Dictionary(S=Name.JavaScript, JS=String(
        'console.println("%s ran"); var seen = this.getField("Seen");'
        ' seen.value = seen.value + "%s ";' % (name, name)))
triggers = {
    "Triggered": pdf.make_indirect(Dictionary(
        Type=Name.Annot, Subtype=Name.Widget, T=String("Triggered"), Rect=[72, 150, 540, 250], F=4,
        P=t1.obj, FT=Name.Tx, DA=text, V=String(""), MK=Dictionary(BC=[0, 0, 0], BG=[0.9, 0.95, 1]),
        AA=Dictionary(E=logs("E"), X=logs("X"), D=logs("D"), U=logs("U"), Fo=logs("Fo"),
                      Bl=logs("Bl")))),
    "Seen": pdf.make_indirect(Dictionary(
        Type=Name.Annot, Subtype=Name.Widget, T=String("Seen"), Rect=[72, 450, 540, 480], F=4, Ff=1,
        P=t1.obj, FT=Name.Tx, DA=text, V=String(""), MK=Dictionary(BC=[0, 0, 0], BG=[0.95, 0.95, 0.95]))),
    "Quiet": pdf.make_indirect(Dictionary(
        Type=Name.Annot, Subtype=Name.Widget, T=String("Quiet"), Rect=[72, 520, 540, 580], F=4,
        P=t1.obj, FT=Name.Tx, DA=text, V=String(""), MK=Dictionary(BC=[0, 0, 0], BG=[1, 0.95, 0.9]),
        AA=Dictionary(E=Dictionary(S=Name.JavaScript, JS=String(
            'global.quiet = (global.quiet || 0) + 1; console.println("Q ran, entry " + global.quiet);'
        ))))),
}
t1.obj.Annots = Array(list(triggers.values()))
for index, at in enumerate(pdf.pages):
    # The page's scripts log alone, since a page's scripts read the fields of that page (ADR 1653),
    # and each line carries a count: a view state says a sentence it has said before only once.
    at.obj.AA = Dictionary(**{key: Dictionary(S=Name.JavaScript, JS=String(
        'global.turns = (global.turns || 0) + 1; console.println("%s%d ran, turn " + global.turns);'
        % (key, index + 1))) for key in ["O", "C"]})
pdf.Root.AcroForm = Dictionary(Fields=Array(list(triggers.values())), DA=text,
                               DR=Dictionary(Font=Dictionary(Helv=font)))
pdf.save(f"{out}/drive-triggers.pdf")

# drive-keys.pdf: a text field whose /U logs `event.shift` and `event.modifier`, numbered so each
# line is new, and an open action asking the console to be shown, cleared and hidden (ADR 1771).
pdf = pikepdf.new()
font = helv(pdf)
k1 = page(pdf, font, "Keys")
keyed = pdf.make_indirect(Dictionary(
    Type=Name.Annot, Subtype=Name.Widget, T=String("Keyed"), Rect=[72, 150, 540, 250], F=4,
    P=k1.obj, FT=Name.Tx, DA=text, V=String(""), MK=Dictionary(BC=[0, 0, 0], BG=[0.9, 0.95, 1]),
    AA=Dictionary(U=Dictionary(S=Name.JavaScript, JS=String(
        'global.ups = (global.ups || 0) + 1; console.println("U " + global.ups + " shift "'
        ' + event.shift + " control " + event.modifier);')))))
k1.obj.Annots = Array([keyed])
pdf.Root.AcroForm = Dictionary(Fields=Array([keyed]), DA=text, DR=Dictionary(Font=Dictionary(Helv=font)))
pdf.Root.OpenAction = Dictionary(S=Name.JavaScript, JS=String(
    'console.show(); console.clear(); console.hide();'))
pdf.save(f"{out}/drive-keys.pdf")

# drive-arrows.pdf: a list box whose Table 199 /K logs the option it is handed and `event.keyDown`,
# numbered so each line is new: a selection a press made reads false and one an arrow made true
# (ADR 1786); and beside it a combo box, Table 233 bit 18 set and bit 19 clear, whose /K logs the
# same under its own letter, for an arrow in its open list (ADR 1799). The run a commit makes of the
# same script, when the keyboard leaves the box, is no selection and logs nothing.
pdf = pikepdf.new()
font = helv(pdf)
a1 = page(pdf, font, "Arrows")
picked = pdf.make_indirect(Dictionary(
    Type=Name.Annot, Subtype=Name.Widget, T=String("Picked"), TU=String("Picked"),
    Rect=[72, 360, 272, 440], F=4, P=a1.obj, FT=Name.Ch, DA=text,
    Opt=[String("Alpha"), String("Beta"), String("Gamma"), String("Delta")],
    MK=Dictionary(BC=[0, 0, 0], BG=[0.9, 0.95, 1]),
    AA=Dictionary(K=Dictionary(S=Name.JavaScript, JS=String(
        'if (!event.willCommit) { global.k = (global.k || 0) + 1;'
        ' console.println("K " + global.k + " " + event.change + " keyDown " + event.keyDown); }')))))
dropped = pdf.make_indirect(Dictionary(
    Type=Name.Annot, Subtype=Name.Widget, T=String("Dropped"), TU=String("Dropped"),
    Rect=[320, 400, 520, 430], F=4, P=a1.obj, FT=Name.Ch, Ff=1 << 17, DA=text,
    Opt=[String("One"), String("Two"), String("Three")], V=String("One"),
    MK=Dictionary(BC=[0, 0, 0], BG=[1, 0.95, 0.9]),
    AA=Dictionary(K=Dictionary(S=Name.JavaScript, JS=String(
        'if (!event.willCommit) { global.c = (global.c || 0) + 1;'
        ' console.println("C " + global.c + " " + event.change + " keyDown " + event.keyDown); }')))))
a1.obj.Annots = Array([picked, dropped])
pdf.Root.AcroForm = Dictionary(Fields=Array([picked, dropped]), DA=text,
                               DR=Dictionary(Font=Dictionary(Helv=font)))
pdf.save(f"{out}/drive-arrows.pdf")

# drive-rich.pdf and drive-rich-plain.pdf: a note whose popup opens with the page, its Table 172
# /RC colouring two words pure red and bold, and the same note with /Contents alone — the control,
# under which no red may be drawn (ADR 1642).
for rich in [True, False]:
    pdf = pikepdf.new()
    font = helv(pdf)
    p1 = page(pdf, font, "Rich")
    note = Dictionary(Type=Name.Annot, Subtype=Name.Text, Rect=[60, 600, 84, 624],
                      Contents=String("Plain words and a red word."), T=String("Drive"),
                      Name=Name.Comment, F=4)
    if rich:
        note.RC = String('<?xml version="1.0"?><body xmlns="http://www.w3.org/1999/xhtml">'
                         '<p>Plain words and a <span style="color:#ff0000;font-weight:bold;'
                         'font-size:20pt">red word</span>.</p></body>')
    note = pdf.make_indirect(note)
    popup = pdf.make_indirect(Dictionary(Type=Name.Annot, Subtype=Name.Popup,
                                         Rect=[100, 380, 500, 560], Parent=note, Open=True, F=4))
    note.Popup = popup
    p1.obj.Annots = Array([note, popup])
    pdf.save(f"{out}/drive-rich.pdf" if rich else f"{out}/drive-rich-plain.pdf")

# drive-rich-<name>.pdf: one note whose /RC sets its characters in one 20 pt run, the run's style
# the only difference between a pair — a face (Courier against Helvetica), a letter spacing, a
# horizontal scale — and a right-to-left sentence whose two words are coloured two ways, read in
# the order UAX #9 gives the paragraph across the runs (ADR 1654).
def rich_note(name, contents, spans):
    rich_body(name, contents, f'<p>{spans}</p>')

def rich_body(name, contents, body):
    pdf = pikepdf.new()
    font = helv(pdf)
    p1 = page(pdf, font, "Rich")
    note = Dictionary(Type=Name.Annot, Subtype=Name.Text, Rect=[60, 600, 84, 624],
                      Contents=String(contents), T=String("Drive"), Name=Name.Comment, F=4,
                      RC=String('<?xml version="1.0"?><body xmlns="http://www.w3.org/1999/xhtml">'
                                f'{body}</body>'))
    note = pdf.make_indirect(note)
    popup = pdf.make_indirect(Dictionary(Type=Name.Annot, Subtype=Name.Popup,
                                         Rect=[100, 380, 500, 560], Parent=note, Open=True, F=4))
    note.Popup = popup
    p1.obj.Annots = Array([note, popup])
    pdf.save(f"{out}/drive-rich-{name}.pdf")

red20 = "color:#ff0000;font-size:20pt"
for name, family in [("courier", "Courier"), ("helvetica", "Helvetica")]:
    rich_note(name, "iiiiiiiiii", f'<span style="{red20};font-family:{family}">iiiiiiiiii</span>')
rich_note("unspaced", "HHHH", f'<span style="{red20}">HHHH</span>')
rich_note("spaced", "HHHH", f'<span style="{red20};letter-spacing:8pt">HHHH</span>')
rich_note("scaled", "HHHH", f'<span style="{red20};xfa-font-horizontal-scale:200%">HHHH</span>')
rich_note("tall", "HHHH", f'<span style="{red20};xfa-font-vertical-scale:200%">HHHH</span>')
# A list item read right to left, its tag red and its words blue (ADR 1666); and a tab to a stop
# 150 points from the left margin, right-aligned, between a red H and a blue one (ADR 1666). The tab
# is a span of its own, empty: what an `xfa-tab-count` span holds is discarded (ADR 8517).
rich_body("rtl-list", "\u05e9\u05dc\u05d5\u05dd",
          f'<ol><li style="{red20}"><span style="color:#0000ff">\u05e9\u05dc\u05d5\u05dd</span>'
          '</li></ol>')
rich_body("tab", "HH", f'<p style="tab-stops:right 150pt"><span style="{red20}">H</span>'
          '<span style="xfa-tab-count:1"/><span style="color:#0000ff;font-size:20pt">H</span></p>')
# A tab in a paragraph read right to left (ADR 1690): an `after` stop 100 points from the left
# margin, which a green H in a paragraph of its own marks, so the blue word after the tab ends there
# wherever the window's right edge is.
rich_body("tab-rtl", "H\r\u05e9\u05dc\u05d5\u05dd\u05e2\u05d5\u05dc\u05dd",
          '<p><span style="color:#00ff00;font-size:20pt">H</span></p>'
          f'<p style="tab-stops:after 100pt"><span style="{red20}">\u05e9\u05dc\u05d5\u05dd</span>'
          '<span style="xfa-tab-count:1"/><span style="color:#0000ff;font-size:20pt">\u05e2\u05d5\u05dc\u05dd</span>'
          '</p>')
# Three leaders before a left stop 200 points from the left margin (ADR 1722): dots, a 3-point
# rule and a repeated plus sign, each in the colour of the run whose text holds the tab, before a
# blue H at the stop; and a paragraph read right to left whose cyan word's tab reaches leftward to
# an `after` stop 100 points from the margin, its dots cyan.
def leadered(leader, colour):
    return (f'<p style="tab-stops:left {leader} 200pt">'
            f'<span style="color:{colour};font-size:16pt">H</span>'
            f'<span style="color:{colour};font-size:16pt;xfa-tab-count:1"/>'
            '<span style="color:#0000ff;font-size:16pt">H</span></p>')
rich_body("leader", "HH\rHH\rHH\r\u05e9\u05dc\u05d5\u05dd\u05e2\u05d5\u05dc\u05dd",
          leadered("leader(dots)", "#ff0000") + leadered("leader(rule(solid 3pt))", "#00ff00")
          + leadered("leader(use-content('+'))", "#ff00ff")
          + '<p style="tab-stops:after leader(dots) 100pt">'
          '<span style="color:#00ffff;font-size:16pt">\u05e9\u05dc\u05d5\u05dd</span>'
          '<span style="color:#00ffff;font-size:16pt;xfa-tab-count:1"/>'
          '<span style="color:#000000;font-size:16pt">'
          '\u05e2\u05d5\u05dc\u05dd</span></p>')
rich_note("rtl", "\u05e9\u05dc\u05d5\u05dd \u05e2\u05d5\u05dc\u05dd",
          f'<span style="{red20}">\u05e9\u05dc\u05d5\u05dd</span> '
          '<span style="color:#0000ff;font-size:20pt">\u05e2\u05d5\u05dc\u05dd</span>')

# drive-note-<how>.pdf: a text note that states no /Popup, its /RC colouring a word pure red,
# whose own window §12.5.6.4 displays when the note is open (ADR 1723): opened by a script's
# `popupOpen` in an open action, opened by the file's Table 175 /Open, and closed — the control,
# under which no red may be drawn.
for how in ["script", "file", "closed"]:
    pdf = pikepdf.new()
    font = helv(pdf)
    p1 = page(pdf, font, "Note")
    note = Dictionary(Type=Name.Annot, Subtype=Name.Text, Rect=[60, 600, 84, 624], F=4,
                      Contents=String("A red word."), T=String("Drive"), NM=String("note"),
                      Name=Name.Comment, Open=(how == "file"),
                      RC=String('<?xml version="1.0"?><body xmlns="http://www.w3.org/1999/xhtml">'
                                '<p>A <span style="color:#ff0000;font-weight:bold;font-size:20pt">'
                                'red word</span>.</p></body>'))
    p1.obj.Annots = Array([pdf.make_indirect(note)])
    if how == "script":
        pdf.Root.OpenAction = Dictionary(S=Name.JavaScript, JS=String(
            'this.getAnnot(0, "note").popupOpen = true;'))
    pdf.save(f"{out}/drive-note-{how}.pdf")

# drive-note-plain.pdf: an open text note with no /Popup and no /RC, its /C a yellow title bar, whose
# window `quorra` lays out as plain lines and places a caret in (ADR 1739).
pdf = pikepdf.new()
font = helv(pdf)
p1 = page(pdf, font, "Note")
p1.obj.Annots = Array([pdf.make_indirect(Dictionary(
    Type=Name.Annot, Subtype=Name.Text, Rect=[60, 600, 84, 624], F=4, Open=True,
    Contents=String("Plain words."), T=String("Drive"), NM=String("plain"), Name=Name.Comment,
    C=Array([1, 0.9, 0.2])))])
pdf.save(f"{out}/drive-note-plain.pdf")

# drive-reply-<how>.pdf: a text note that states no /Popup, open or closed, and a text note replying
# to it by /IRT that states no /Popup either, its /RC colouring a word pure blue — shown in the note's
# own window as §12.5.6.2's threaded comment (ADR 1727), and nowhere while that window is closed.
for how in ["open", "closed"]:
    pdf = pikepdf.new()
    font = helv(pdf)
    p1 = page(pdf, font, "Reply")
    note = pdf.make_indirect(Dictionary(
        Type=Name.Annot, Subtype=Name.Text, Rect=[60, 600, 84, 624], F=4,
        Contents=String("A note."), T=String("Drive"), Name=Name.Comment, Open=(how == "open")))
    reply = Dictionary(Type=Name.Annot, Subtype=Name.Text, Rect=[90, 600, 114, 624], F=4,
                       Contents=String("A blue reply."), T=String("Second"), IRT=note,
                       Name=Name.Comment,
                       RC=String('<?xml version="1.0"?><body xmlns="http://www.w3.org/1999/xhtml">'
                                 '<p>A <span style="color:#0000ff;font-weight:bold;font-size:20pt">'
                                 'blue reply</span>.</p></body>'))
    p1.obj.Annots = Array([note, pdf.make_indirect(reply)])
    pdf.save(f"{out}/drive-reply-{how}.pdf")

# drive-painted.pdf: a push-button whose background the document's open action sets red by
# script — Table 192's /BG, which the appearance is constructed from once a script has changed it
# (ADR 1617); a push-button because every window draws its appearance and none covers it with a
# control of its own.
pdf = pikepdf.new()
font = helv(pdf)
f1 = page(pdf, font, "Painted")
painted = pdf.make_indirect(Dictionary(
    Type=Name.Annot, Subtype=Name.Widget, T=String("Painted"), Rect=[72, 300, 372, 500], F=4,
    P=f1.obj, FT=Name.Btn, Ff=65536, DA=text,
    MK=Dictionary(BG=[0.8, 0.8, 0.8], BC=[0, 0, 0], CA=String("Paint"))))
f1.obj.Annots = Array([painted])
pdf.Root.AcroForm = Dictionary(Fields=Array([painted]), DA=text,
                               DR=Dictionary(Font=Dictionary(Helv=font)))
pdf.Root.OpenAction = Dictionary(S=Name.JavaScript,
                                 JS=String('this.getField("Painted").fillColor = color.red;'))
pdf.save(f"{out}/drive-painted.pdf")

# drive-projected.pdf: a projected map whose /GPTS are degrees, the shape every projected map of the
# crawl takes; read as its base system's degrees and fitted in the system's plane (ADR 1918).
wkt = ('PROJCS["ETRS89_UTM_zone_32N",GEOGCS["GCS_ETRS_1989",DATUM["D_ETRS_1989",'
       'SPHEROID["GRS_1980",6378137,298.257222101]],PRIMEM["Greenwich",0],'
       'UNIT["Degree",0.017453292519943295]],PROJECTION["Transverse_Mercator"],'
       'PARAMETER["latitude_of_origin",0],PARAMETER["central_meridian",9],'
       'PARAMETER["scale_factor",0.9996],PARAMETER["false_easting",500000],'
       'PARAMETER["false_northing",0],UNIT["Meter",1]]')
pdf = pikepdf.new()
pdf.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 612, 792],
    Contents=pdf.make_stream(b"0.8 0.9 0.8 rg 0 0 612 792 re f"),
    VP=Array([Dictionary(Type=Name.Viewport, BBox=[0, 0, 612, 792], Measure=Dictionary(
        Type=Name.Measure, Subtype=Name.GEO, GCS=Dictionary(Type=Name.PROJCS, WKT=String(wkt)),
        GPTS=Array([47, 8, 48, 8, 48, 10, 47, 10]), LPTS=Array([0, 0, 0, 1, 1, 1, 1, 0])))]))))
pdf.save(f"{out}/drive-projected.pdf")

# drive-displayed.pdf: a geographic map whose /DCS is projected on the same datum, so a position is
# displayed as the projected system's easting and northing (Table 269, ADRs 1672, 1678).
gcs = ('GEOGCS["GCS_ETRS_1989",DATUM["D_ETRS_1989",SPHEROID["GRS_1980",6378137,298.257222101]],'
       'PRIMEM["Greenwich",0],UNIT["Degree",0.017453292519943295]]')
pdf = pikepdf.new()
pdf.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 612, 792],
    Contents=pdf.make_stream(b"0.8 0.8 0.9 rg 0 0 612 792 re f"),
    VP=Array([Dictionary(Type=Name.Viewport, BBox=[0, 0, 612, 792], Measure=Dictionary(
        Type=Name.Measure, Subtype=Name.GEO, GCS=Dictionary(Type=Name.GEOGCS, WKT=String(gcs)),
        DCS=Dictionary(Type=Name.PROJCS, WKT=String(wkt)),
        GPTS=Array([47, 8, 48, 8, 48, 10, 47, 10]), LPTS=Array([0, 0, 0, 1, 1, 1, 1, 0])))]))))
pdf.save(f"{out}/drive-displayed.pdf")
PY
ARABIC="$ROOT/doc/pdf.js/test/pdfs/ArabicCIDTrueType.pdf"
[ -f "$ARABIC" ] && cp "$ARABIC" "$FIXTURES/arabic.pdf"
# §12.10's one geographic map among the curated documents (ADR 1586's census): its four corners
# are a north-up rectangle of degrees from 9.43386 S to 17.71438 S and 165.52069 E to 176.86596 E.
GEOGRAPHIC="$ROOT/doc/pdf.js/test/pdfs/bug1146106.pdf"
[ -f "$GEOGRAPHIC" ] && cp "$GEOGRAPHIC" "$FIXTURES/drive-geographic.pdf"

# --- the instrument --------------------------------------------------------------------------------
# A loopback HTTP server for the fetched `fdf` (step 31), on a port the kernel chose; every request
# it answers is a line of `$SERVED`, which is how a `refuse` is checked to have sent nothing.
SERVED="$OUT/served.log"
: > "$SERVED"
python3 -u - "$FIXTURES/served" > "$OUT/server.port" 2>> "$SERVED" <<'PY' &
import functools, http.server, sys
handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=sys.argv[1])
server = http.server.HTTPServer(("127.0.0.1", 0), handler)
print(server.server_address[1])
server.serve_forever()
PY
SERVER=$!
for _ in $(seq 1 20); do PORT=$(head -1 "$OUT/server.port" 2>/dev/null); [ -n "$PORT" ] && break; sleep 0.2; done
# drive-policy.pdf: §12.8.3.4.3's ETSI.CAdES.detached signature by the drive's signer whose signed
# attributes carry §12.8.3.4.4's signature-policy-identifier (ETSI EN 319 122-1 clause 5.2.9.1) with
# clause 5.2.9.2's URL qualifier naming served/policy.pdf on the loopback server above, and SHA-256
# of that file as the digest the signer committed to; drive-policy-altered.pdf is the same signature
# committing to the digest of other octets, the control a bound copy is told apart by (ADR 1738).
# Written here rather than with the other fixtures because the URL carries the server's port.
python3 - "$FIXTURES" "$PORT" <<'PY'
import hashlib, os, sys
from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import padding
out, port = sys.argv[1], sys.argv[2]
def der(tag, body):
    n = len(body)
    if n < 0x80: head = bytes([n])
    elif n < 0x100: head = bytes([0x81, n])
    else: head = bytes([0x82]) + n.to_bytes(2, "big")
    return bytes([tag]) + head + body
def oid(dotted):
    arcs = [int(a) for a in dotted.split(".")]
    body = bytearray([40 * arcs[0] + arcs[1]])
    for arc in arcs[2:]:
        chunk = [arc & 0x7f]
        arc >>= 7
        while arc:
            chunk.insert(0, 0x80 | (arc & 0x7f)); arc >>= 7
        body += bytes(chunk)
    return der(0x06, bytes(body))
seq = lambda *parts: der(0x30, b"".join(parts))
def integer(value):
    body = value.to_bytes((value.bit_length() + 8) // 8 or 1, "big", signed=True)
    return der(0x02, body)
SHA256 = seq(oid("2.16.840.1.101.3.4.2.1"))
# served/policy.pdf: one magenta page, so that the copy opened beside the signed document is seen.
page = b"1 0 1 rg 0 0 612 792 re f"
policy = (b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n"
          b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n"
          b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>\nendobj\n"
          + b"4 0 obj\n<< /Length %d >>\nstream\n" % len(page) + page + b"\nendstream\nendobj\n")
offsets = [policy.index(b"%d 0 obj" % number) for number in range(1, 5)]
xref = len(policy)
policy += b"xref\n0 5\n0000000000 65535 f \n" + b"".join(b"%010d 00000 n \n" % o for o in offsets)
policy += b"trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % xref
os.makedirs(os.path.join(out, "served"), exist_ok=True)
open(os.path.join(out, "served", "policy.pdf"), "wb").write(policy)
keys = os.path.join(out, "signing")
signer = x509.load_pem_x509_certificate(open(os.path.join(keys, "signer.pem"), "rb").read())
root = x509.load_pem_x509_certificate(open(os.path.join(out, "anchors", "root.pem"), "rb").read())
key = serialization.load_pem_private_key(open(os.path.join(keys, "signer.key"), "rb").read(), None)
url = f"http://127.0.0.1:{port}/policy.pdf"
def signed(name, committed):
    SIZE = 8192
    content = b"BT /F1 24 Tf 72 700 Td (Signed under a policy) Tj ET"
    objs = [
        b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /SigFlags 3 >> >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Annots [4 0 R] /Contents 6 0 R "
        b"/Resources << /Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >> >> >>",
        b"<< /Type /Annot /Subtype /Widget /FT /Sig /T (Policy) /Rect [0 0 0 0] /F 132 /P 3 0 R /V 5 0 R >>",
        b"<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /ETSI.CAdES.detached /ByteRange "
        b"[0 0000000000 0000000000 0000000000] /Contents <" + b"0" * (2 * SIZE) + b"> >>",
        b"<< /Length %d >>\nstream\n" % len(content) + content + b"\nendstream",
    ]
    body = bytearray(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")
    offsets = []
    for number, obj in enumerate(objs, 1):
        offsets.append(len(body))
        body += b"%d 0 obj\n" % number + obj + b"\nendobj\n"
    xref = len(body)
    body += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objs) + 1)
    body += b"".join(b"%010d 00000 n \n" % o for o in offsets)
    body += b"trailer\n<< /Size %d /Root 1 0 R /ID [<00112233445566778899aabbccddeeff> <00112233445566778899aabbccddeeff>] >>\nstartxref\n%d\n%%%%EOF\n" % (len(objs) + 1, xref)
    placeholder = b"[0 0000000000 0000000000 0000000000]"
    at = body.index(b"/Contents <" + b"0" * 16) + len(b"/Contents ")
    end = at + 2 + 2 * SIZE
    start = body.index(placeholder)
    body[start:start + len(placeholder)] = b"[0 %010d %010d %010d]" % (at, end, len(body) - end)
    covered = bytes(body[:at]) + bytes(body[end:])
    # RFC 5652 section 5.4: the signed attributes, a DER SET OF in ascending order of encoding.
    attributes = sorted([
        seq(oid("1.2.840.113549.1.9.3"), der(0x31, oid("1.2.840.113549.1.7.1"))),
        seq(oid("1.2.840.113549.1.9.4"), der(0x31, der(0x04, hashlib.sha256(covered).digest()))),
        # ETSI EN 319 122-2 Table 1: signing-certificate-v2, which a CAdES signature carries.
        seq(oid("1.2.840.113549.1.9.16.2.47"), der(0x31, seq(seq(seq(
            der(0x04, hashlib.sha256(signer.public_bytes(serialization.Encoding.DER)).digest())))))),
        seq(oid("1.2.840.113549.1.9.16.2.15"), der(0x31, seq(
            oid("2.16.724.1.3.1.1.2.1.9"),
            seq(SHA256, der(0x04, committed)),
            seq(seq(oid("1.2.840.113549.1.9.16.5.1"), der(0x16, url.encode())))))),
    ])
    signed_attributes = b"".join(attributes)
    signature = key.sign(der(0x31, signed_attributes), padding.PKCS1v15(), hashes.SHA256())
    signer_info = seq(
        integer(1),
        seq(signer.issuer.public_bytes(), integer(signer.serial_number)),
        SHA256,
        der(0xa0, signed_attributes),
        seq(oid("1.2.840.113549.1.1.11"), der(0x05, b"")),
        der(0x04, signature))
    certificates = der(0xa0, signer.public_bytes(serialization.Encoding.DER)
                       + root.public_bytes(serialization.Encoding.DER))
    cms = seq(oid("1.2.840.113549.1.7.2"), der(0xa0, seq(
        integer(1), der(0x31, SHA256), seq(oid("1.2.840.113549.1.7.1")), certificates,
        der(0x31, signer_info))))
    assert len(cms) <= SIZE
    body[at + 1:at + 1 + 2 * len(cms)] = cms.hex().encode()
    open(os.path.join(out, name), "wb").write(body)
signed("drive-policy.pdf", hashlib.sha256(policy).digest())
signed("drive-policy-altered.pdf", hashlib.sha256(policy + b" ").digest())
PY
# A display somebody else has would put this run's windows beside theirs, and its photographs too.
if ! x_free "${DISPLAY_NUMBER#:}"; then
    echo "drive-windows: display $DISPLAY_NUMBER is in use; pass --display :N" >&2
    exit 2
fi
Xvfb "$DISPLAY_NUMBER" -screen 0 1400x1100x24 -nolisten tcp >/dev/null 2>&1 &
XVFB=$!
# The server answering a client is the condition, rather than a second (ADR 1605); `wait_for` is
# defined further down, so this is its loop written out.
for _ in $(seq 1 100); do xdotool getdisplaygeometry >/dev/null 2>&1 && break; sleep 0.1; done
# And the display is this drive's only where the lock names its own server (trap 181).
if [ "$(tr -d ' \n' 2>/dev/null < "/tmp/.X${DISPLAY_NUMBER#:}-lock")" != "$XVFB" ]; then
    echo "drive-windows: display $DISPLAY_NUMBER was taken by another server; pass --display :N" >&2
    exit 2
fi

# The letters of the Arabic searches, each on a key this keyboard leaves empty: xdotool would give each
# a key for the moment it types it, and a busy toolkit that reads the change late drops the letter
# (ADR 11120). Key 8 is the lowest a server has and is passed over.
keycode=8
for letter in Arabic_alef Arabic_lam Arabic_ain Arabic_ra Arabic_beh Arabic_yeh Arabic_tehmarbuta \
    Arabic_kaf Arabic_teh Arabic_damma Arabic_fatha; do
    keycode=$(xmodmap -pke | awk -v after="$keycode" 'NF == 3 && $2 + 0 > after + 0 {print $2; exit}')
    xmodmap -e "keycode $keycode = $letter" || echo "drive-windows: $letter has no key" >&2
done

# A private session bus with AT-SPI enabled on it, so that every window driven below publishes its
# widgets' extents (doc/verify.md's AT-SPI recipe, held for the whole drive).
# **Its settings are private too** (ADR 9572): at-spi-bus-launcher stores `IsEnabled` as the
# account's `org.gnome.desktop.interface toolkit-accessibility`, and dconf keeps one store for the
# account whatever bus it is asked over, so a drive that shared it would turn assistive technology
# on for every session after it, this machine's test runs among them.
export GSETTINGS_BACKEND=memory
COORDINATES="$OUT/coordinates.tsv"
: > "$COORDINATES"
# at-spi2-core's two programs are in /usr/lib on Arch and in /usr/libexec on Debian and Fedora.
AT_SPI=""
for directory in /usr/libexec /usr/lib /usr/lib/at-spi2-core; do
    [ -x "$directory/at-spi-bus-launcher" ] && [ -x "$directory/at-spi2-registryd" ] && { AT_SPI=$directory; break; }
done
# Why nothing can be asked of a window's widgets, or empty: the reason a step that would says.
NO_BUS=""
if ! command -v dbus-daemon >/dev/null; then
    NO_BUS="dbus-daemon is not installed"
elif [ -z "$AT_SPI" ]; then
    NO_BUS="at-spi2-core is not installed"
elif ! python3 -c 'import gi; gi.require_version("Atspi", "2.0")' 2>/dev/null; then
    NO_BUS="python3 finds no Atspi typelib (gir1.2-atspi-2.0, or GI_TYPELIB_PATH)"
fi
if [ -n "$NO_BUS" ]; then
    echo "drive-windows: nothing is asked of a widget: $NO_BUS" >&2
else
    read -r address BUS <<< "$(dbus-daemon --session --fork --print-address=1 --print-pid=1 | tr '\n' ' ')"
    export DBUS_SESSION_BUS_ADDRESS=$address
    "$AT_SPI/at-spi-bus-launcher" --launch-immediately >/dev/null 2>&1 < /dev/null &
    # Each service is waited for by its name on its bus, rather than for two seconds and one.
    for _ in $(seq 1 100); do busctl --user status org.a11y.Bus >/dev/null 2>&1 && break; sleep 0.1; done
    busctl --user set-property org.a11y.Bus /org/a11y/bus org.a11y.Status IsEnabled b true
    A11Y=$(busctl --user call org.a11y.Bus /org/a11y/bus org.a11y.Bus GetAddress | cut -d'"' -f2)
    "$AT_SPI/at-spi2-registryd" >/dev/null 2>&1 < /dev/null &
    for _ in $(seq 1 100); do
        busctl --address="$A11Y" status org.a11y.atspi.Registry >/dev/null 2>&1 && break
        sleep 0.1
    done
fi
cat > "$OUT/asked.py" <<'PY'
# asked.py PID ROLE NAME: the centre of the smallest showing widget of that role and name, in the
# coordinates of the window it is in ("x y"), or nothing. "*" matches any role or any name, but for
# what stands in a tool bar, which is found by its name alone: the row's own two fields are a text
# and a combo box in every document (ADR 11298). A toolkit's own widget is preferred to the node the
# document's tree (a DocumentFrame) publishes for the same field: the second is placed by this
# program's bridge and the first is what takes a click.
import sys
import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi
pid, role, name = int(sys.argv[1]), sys.argv[2], sys.argv[3]
WINDOW = Atspi.CoordType.WINDOW
def extents(node):
    component = node.get_component_iface()
    return component.get_extents(WINDOW) if component else None
best = None
def walk(node, depth, origin, document=False, tools=False):
    global best
    if node is None or depth > 40:
        return
    try:
        here = extents(node)
        document = document or node.get_role() == Atspi.Role.DOCUMENT_FRAME
        tools = tools or node.get_role() == Atspi.Role.TOOL_BAR
        if (role in ("*", node.get_role_name()) and (name == node.get_name() or name == "*" and not tools)
                and node.get_state_set().contains(Atspi.StateType.SHOWING)
                and here and 0 < here.width < 5000 and 0 < here.height < 5000):
            x, y = here.x + here.width // 2 - origin[0], here.y + here.height // 2 - origin[1]
            # A hidden widget can still say it is showing; one whose centre is off its window is not.
            if 0 <= x < origin[2] and 0 <= y < origin[3]:
                rank = (document, here.width * here.height)
                if best is None or rank < best[0]:
                    best = (rank, x, y)
        for index in range(node.get_child_count()):
            walk(node.get_child_at_index(index), depth + 1, origin, document, tools)
    except gi.repository.GLib.Error:
        return
desktop = Atspi.get_desktop(0)
for index in range(desktop.get_child_count()):
    application = desktop.get_child_at_index(index)
    if application is None or application.get_process_id() != pid:
        continue
    for at in range(application.get_child_count()):
        frame = application.get_child_at_index(at)
        whole = extents(frame) if frame else None
        # A frame with no extents is a tree published beside the window rather than the window.
        if whole and whole.width > 0 and whole.height > 0:
            walk(frame, 0, (whole.x, whole.y, whole.width, whole.height))
if best:
    print(best[1], best[2])
PY

cat > "$OUT/press.py" <<'PY'
# press.py PID ROLE NAME: performs the first action of the showing widget of that role and name in
# any window of the process, and fails where there is none — a dialogue's button is pressed the way
# an assistive technology presses it, without coordinates and without a window manager (ADR 1540).
import sys
import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi
pid, role, name = int(sys.argv[1]), sys.argv[2], sys.argv[3]
def find(node, depth):
    if node is None or depth > 40:
        return None
    try:
        # Older AT-SPI says "push button" where this one says "button"; either names the one role.
        said = node.get_role_name()
        if (role in ("*", said, "button" if said == "push button" else said) and node.get_name() == name
                and node.get_state_set().contains(Atspi.StateType.SHOWING)):
            return node
        for index in range(node.get_child_count()):
            found = find(node.get_child_at_index(index), depth + 1)
            if found is not None:
                return found
    except gi.repository.GLib.Error:
        return None
    return None
desktop = Atspi.get_desktop(0)
for index in range(desktop.get_child_count()):
    application = desktop.get_child_at_index(index)
    if application is None or application.get_process_id() != pid:
        continue
    button = find(application, 0)
    if button is not None and button.get_action_iface() is not None:
        Atspi.Action.do_action(button.get_action_iface(), 0)
        sys.exit(0)
sys.exit(1)
PY

cat > "$OUT/hold.py" <<'PY'
# hold.py PID NAME choose|held: chooses the showing line NAME of a list in any window of the process, or says
# whether the keyboard is in the showing control NAME. GTK 4 gives no control the keyboard over this bus, so
# the keyboard goes there by Tab and this is asked after each.
import sys
import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi
pid, name = int(sys.argv[1]), sys.argv[2]
def named(node):
    # Qt's list of choices is named by its value here and by its label in a relation.
    return [node.get_name()] + [
        relation.get_target(at).get_name() for relation in node.get_relation_set()
        if relation.get_relation_type() == Atspi.RelationType.LABELLED_BY
        for at in range(relation.get_n_targets())]
def find(node, depth, held):
    if node is None or depth > 40:
        return None
    try:
        states = node.get_state_set()
        if (states.contains(Atspi.StateType.SHOWING) and node.get_role_name() != "label"
                and name in named(node)
                and (not held or states.contains(Atspi.StateType.FOCUSED))):
            return node
        for index in range(node.get_child_count()):
            found = find(node.get_child_at_index(index), depth + 1, held)
            if found is not None:
                return found
    except gi.repository.GLib.Error:
        return None
    return None
desktop = Atspi.get_desktop(0)
for index in range(desktop.get_child_count()):
    application = desktop.get_child_at_index(index)
    if application is None or application.get_process_id() != pid:
        continue
    found = find(application, 0, sys.argv[3] == "held")
    if found is None:
        continue
    if sys.argv[3] == "held":
        sys.exit(0)
    rows = found.get_parent().get_selection_iface()
    sys.exit(0 if rows and rows.select_child(found.get_index_in_parent()) else 1)
sys.exit(1)
PY

WINDOW=""     # which of the three is being driven
LOG=""        # its standard output
STEP=0

# wait_for SECONDS COMMAND…: runs COMMAND every tenth of a second until it succeeds, and fails once
# SECONDS have passed without — the ceiling a condition gets in place of a fixed sleep (ADR 1605).
# A ceiling reached is said on standard error and judged by the step's own verdict, never here.
wait_for() {
    local until=$(( ${EPOCHREALTIME/[.,]/} + $1 * 1000000 ))
    shift
    until "$@"; do
        if [ "${EPOCHREALTIME/[.,]/}" -ge "$until" ]; then
            echo "drive-windows: $WINDOW: waited the ceiling for: $*" >&2
            return 1
        fi
        sleep 0.1
    done
}
# said_since N PATTERN: whether the window's log says PATTERN after its line N.
said_since() { tail -n "+$(($1 + 1))" "$LOG" 2>/dev/null | grep -q -- "$2"; }
# first_frame: whether the window has said, under `--trace=launch`, that its first frame is on the
# screen — each window's own sentence for it — and is mapped where xdotool can find it.
first_frame() {
    local line
    case "$WINDOW" in
        quorra) line='launch path, process start to first present' ;;
        quorra-confined) line='first frame presented' ;;
        *) line='first frame on the screen at' ;;
    esac
    grep -q -- "$line" "$LOG" 2>/dev/null && [ -n "$(main_window)" ]
}
# a_window: whether the process has any window mapped — a launch whose first frame waits behind a
# question (§7.6.4's password) is ready once the question is up.
a_window() { [ -n "$(main_window)" ]; }
# LAUNCHED is the condition `launch` waits for; LAUNCH_TRACE the topics the window prints.
LAUNCHED=first_frame
LAUNCH_TRACE=events,launch
launch() { # file|- [arguments], - for a program started without one
    local file=$1 named=()
    shift
    [ "$file" = - ] || named=("$file")
    [ -n "$APP" ] && { kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; }
    LOG="$OUT/$WINDOW.$(basename "$file" .pdf).log"
    # Off every window: a pointer left where the step before had it enters whatever opens under it.
    xdotool mousemove 1395 1095 2>/dev/null
    if [ "$WINDOW" = quorra-qt ]; then
        QT_XCB_NO_XI2=1 "$BIN/$WINDOW" "${SIDE[@]}" --trace="$LAUNCH_TRACE" "$@" "${named[@]}" > "$LOG" 2>&1 &
    else
        "$BIN/$WINDOW" "${SIDE[@]}" --trace="$LAUNCH_TRACE" "$@" "${named[@]}" > "$LOG" 2>&1 &
    fi
    APP=$!
    # The window's own word that its first frame is up, in place of five seconds (ADR 1605). The
    # ceiling is the slowest launch measured under a neighbour's build, with room.
    wait_for 30 "$LAUNCHED"
}
main_window() { xdotool search --onlyvisible --pid "$APP" 2>/dev/null | head -1; }
title() { xdotool getwindowname "$(main_window)" 2>/dev/null; }
off_the_origin() { ! xdotool getwindowgeometry "$(main_window)" 2>/dev/null | grep -q "Position: 0,0 "; }
origin() { xdotool getwindowgeometry --shell "$(main_window)" 2>/dev/null | awk -F= '/^[XY]=/{printf "%s ", $2}'; }
# `click` and `wheel` settle for the reason `key` gives below: nothing says when a press is done.
click() { # x y, in the main window's own coordinates
    local x y
    read -r x y <<< "$(origin)"
    xdotool mousemove $((x + $1)) $((y + $2)) click 1
    sleep 1.3
}
wheel() { # x y button [count]
    local x y
    read -r x y <<< "$(origin)"
    xdotool mousemove $((x + $1)) $((y + $2))
    for _ in $(seq "${4:-1}"); do xdotool click "$3"; done
    sleep 1.3
}
# The settle after an input with no line of its own to wait for: GTK and Qt move the keyboard and
# open popups from their event loops after the input's handler has returned, and nothing says when.
key() { xdotool windowfocus --sync "$(main_window)" 2>/dev/null; xdotool key --delay 300 "$@"; sleep 1.2; }
type_in() { xdotool windowfocus --sync "$(main_window)" 2>/dev/null; xdotool type --delay 300 "$1"; sleep 1.2; }
# key_then PATTERN KEY…, type_then PATTERN TEXT, click_then PATTERN X Y: the input, and then the
# window's own line for what it did with it, in place of the settle (ADR 1605). The lines are the
# core's commands as each window traces them under `events`: `Focused(Next)` and `focus Next
# annotation`, `SetField { field: "A", value: Text("1")` in all four, `saved N bytes to` from every
# save.
key_then() {
    local mark pattern=$1
    shift
    mark=$(lines)
    xdotool windowfocus --sync "$(main_window)" 2>/dev/null; xdotool key --delay 300 "$@"
    wait_for 10 said_since "$mark" "$pattern"
}
type_then() {
    local mark
    mark=$(lines)
    xdotool windowfocus --sync "$(main_window)" 2>/dev/null; xdotool type --delay 300 "$2"
    wait_for 10 said_since "$mark" "$1"
}
click_then() {
    local mark x y
    mark=$(lines)
    read -r x y <<< "$(origin)"
    xdotool mousemove $((x + $2)) $((y + $3)) click 1
    wait_for 10 said_since "$mark" "$1"
}
FOCUS_NEXT='Focused(Next)\|focus Next'
# mode_on KEY ON OFF: a key that toggles a mode, pressed until the window's own lines say the mode
# is ON. A toggle key under xdotool can land twice — `quorra`'s `m` said "measuring" and then
# "measuring off" before the click that followed (trap 120) — so the press waits for ON, then for
# the window's lines about the mode to stay quiet for longer than the X server's autorepeat delay,
# and the last of them decides; a mode found off is pressed again, three times at most.
mode_on() {
    local key=$1 on=$2 off=$3 mark _
    for _ in 1 2 3; do
        mark=$(lines)
        xdotool windowfocus --sync "$(main_window)" 2>/dev/null; xdotool key --delay 300 "$key"
        wait_for 10 said_since "$mark" "$on" || continue
        wait_for 5 mode_quiet "$mark" "$on" "$off"
        [ "$(mode_last "$mark" "$on" "$off")" = on ] && return 0
    done
    return 1
}
# mode_last N ON OFF: `on` or `off`, whichever of the two lines the window said last after line N.
mode_last() {
    tail -n "+$(($1 + 1))" "$LOG" 2>/dev/null | grep -e "$2" -e "$3" | tail -1 | grep -q -- "$3" \
        && echo off || echo on
}
# mode_quiet N ON OFF: whether the window has said nothing about the mode for 0.8 s — past the X
# server's 660 ms autorepeat delay, so a second landing of the same press has had time to show.
mode_quiet() {
    local count
    count=$(tail -n "+$(($1 + 1))" "$LOG" 2>/dev/null | grep -c -e "$2" -e "$3")
    sleep 0.8
    [ "$(tail -n "+$(($1 + 1))" "$LOG" 2>/dev/null | grep -c -e "$2" -e "$3")" = "$count" ]
}
MEASURING_ON='measuring (§12.9)'
MEASURING_OFF='measuring off'
SAVED='saved [0-9]* bytes to'
shot() { # name
    local dir="$OUT/shots/$WINDOW" w n=0
    mkdir -p "$dir"
    # The server refuses the picture while a window is changing size under it, so it is asked again.
    for _ in 1 2 3 4 5; do
        xwd -root -silent -out "$OUT/root.xwd" 2>/dev/null && break
        sleep 0.2
    done
    magick "xwd:$OUT/root.xwd" "$dir/$1.png"
    for w in $(xdotool search --onlyvisible --pid "$APP" 2>/dev/null | tail -n +2); do
        n=$((n + 1))
        xwd -id "$w" -silent -out "$OUT/window.xwd" 2>/dev/null \
            && magick "xwd:$OUT/window.xwd" "$dir/$1.window$n.png"
    done
    rm -f "$OUT/root.xwd" "$OUT/window.xwd"
}
verdict() { # step verdict what
    local now=${EPOCHREALTIME/[.,]/}   # microseconds; the radix is the locale's
    printf '%s\t%s\t%s\t%s\t%s\n' "$1" "$WINDOW" "$2" "$3" \
        "$(awk -v a="${CLOCK:-$now}" -v b="$now" 'BEGIN { printf "%.1f", (b - a) / 1e6 }')" | tee -a "$RESULTS"
    CLOCK=$now
}
title_has() { [[ "$(title)" == *"$1"* ]]; }
expect_title() { # step needle
    local seen
    # The title is the step's witness and the window writes it when its answer lands, so it is
    # waited for rather than read once (ADR 1605); a title that never comes is judged below.
    wait_for 10 title_has "$2"
    seen=$(title)
    case "$seen" in
        *"$2"*) verdict "$1" works "$seen" ;;
        *) verdict "$1" wrong "title: $seen (wanted $2)" ;;
    esac
}
said() { grep -c -- "$1" "$LOG" 2>/dev/null; }
# asked_fetch_up yes|no: whether the `ask` level's question about a fetched `fdf` is up and holding
# — no request at the server and no import-data line but the question's — and then answers it.
# `quorra` draws its card and is answered by its two keys, Enter and Escape; the two toolkits' card
# is a dialogue whose buttons AT-SPI finds by name and presses through their `Action` (ADR 1540).
# A card that is not up, or a fetch that ran before the answer, is a `wrong` said here.
asked_fetch_up() {
    local step="31-fragment-fdf-ask-$1" word
    if [ "$(grep -c 'GET /values.fdf' "$SERVED")" -ne "$served" ] \
            || grep -q 'import-data: fetching\|import-data: 1 field' "$LOG"; then
        verdict "$step" wrong "fetched before the question was answered"
        return 1
    fi
    local mark
    mark=$(lines)
    if [ "$WINDOW" = quorra ]; then
        # The card is drawn rather than published, so its picture is the witness that it is up.
        shot "$step-card"
        # The answer is done when the window says what became of the fetch (ADR 1605).
        if [ "$1" = yes ]; then key_then 'import-data:' Return; else key_then 'import-data:' Escape; fi
        return 0
    fi
    [ "$1" = yes ] && word="Go ahead" || word="Do not"
    if [ -z "$A11Y" ]; then
        verdict "$step" "not offered" "no button of the dialogue can be found: $NO_BUS"
        return 1
    fi
    # Pressed as soon as the dialogue's button is on the bus, and done once the window has said
    # what became of the fetch (ADR 1605).
    if ! wait_for 20 pressed "$word"; then
        shot "$step"
        verdict "$step" wrong "no showing \"$word\" button: the question is not up"
        return 1
    fi
    wait_for 10 said_since "$mark" 'import-data:'
}
# pressed WORD: press.py's press of the showing button WORD, which fails until it is up.
pressed() { timeout 20 python3 "$OUT/press.py" "$APP" button "$1" > /dev/null 2>&1; }
lines() { wc -l < "$LOG" 2>/dev/null || echo 0; }
# coloured PNG HEX: how many pixels are within 6% of that colour. Counted through the alpha channel
# rather than by painting them, because a photograph with no colour in it is stored as grey and a
# fill of red then reads as grey too.
coloured() {
    magick "$1" -alpha off -fuzz 6% -transparent "$2" -alpha extract -negate \
        -format "%[fx:round(mean*w*h)]" info: 2>/dev/null
}
# outside: a corner of the screen the main window does not cover, as "x y".
outside() {
    local x y w h X Y WIDTH HEIGHT
    eval "$(xdotool getwindowgeometry --shell "$(main_window)" 2>/dev/null | grep -E '^(X|Y|WIDTH|HEIGHT)=')"
    x=${X:-0}; y=${Y:-0}; w=${WIDTH:-0}; h=${HEIGHT:-0}
    if [ "$x" -gt 0 ] || [ "$y" -gt 0 ]; then echo "0 0"; else echo "$((x + w + 5)) $((y + h + 5))"; fi
}
# found_since N: whether the window said, after line N of its log, that a search found something —
# `quorra`'s trace of the core's answer, or the two native windows' "found" note, for a
# word typed or for one the document's address names.
found_since() { tail -n "+$(($1 + 1))" "$LOG" 2>/dev/null | grep -q 'searched: page\|^note: found \("\|what the document\)'; }
# What every window says once a search has ended, found or not: what `key_then` waits for.
SEARCHED='searched: page\|^note: found \("\|what the document\)\|not in this document'
# search_for WORD: types WORD into the find bar that has the keyboard and searches, leaving the log's
# length before it in `mark`. xdotool gives a letter this keyboard has not got a key of its own for the moment, and a
# toolkit that has not seen the change yet drops it, so the word is typed again where the window says
# it searched for another.
search_for() {
    # The trace writes a mark that combines with the letter before it by its number.
    local said=${1//$'\u064f'/\\\\u\{64f\}}
    for _ in 1 2 3; do
        mark=$(lines)
        type_in "$1"; key_then "$SEARCHED" Return
        said_since "$mark" "needle: \"$said\"" && return 0
        key Escape; key f
        xdotool key --delay 60 --repeat 24 BackSpace
    done
    return 1
}
# inside_the_field SEEN FX FY FW FH: whether the document node's box the extents probe appended
# ("… document x y w h") lies inside the field; true where it appended none.
inside_the_field() {
    [[ "$1" != *" document "* ]] && return 0
    local dx dy dw dh
    read -r dx dy dw dh <<< "${1##* document }"
    [ -n "$dh" ] && [ "$dw" -gt 0 ] && [ "$dx" -ge "$2" ] && [ $((dx + dw)) -le $(($2 + $4)) ] \
        && [ "$dy" -ge "$3" ] && [ $((dy + dh)) -le $(($3 + $5)) ]
}
# holds_colour NAME HEX: takes the photograph NAME and says whether it holds more than ten thousand
# pixels of that colour — a page of it has landed.
holds_colour() {
    shot "$1"
    [ "$(coloured "$OUT/shots/$WINDOW/$1.png" "$2")" -gt 10000 ] 2>/dev/null
}
# drawn_on_the_shot NAME: takes the photograph NAME and says whether it holds more than the three
# colours of an empty window — the page has landed on it.
drawn_on_the_shot() {
    local colours
    shot "$1"
    colours=$(magick "$OUT/shots/$WINDOW/$1.png" -unique-colors -format %w info: 2>/dev/null)
    [ "${colours:-0}" -gt 3 ]
}
# seen_at VARIABLE COLOUR SHOT: puts the middle of what is drawn in COLOUR on the photograph SHOT into
# VARIABLE, in the main window's own coordinates. The two toolkits lay their panels out by the
# platform's fonts and theme, so where the page's own marks stand is read rather than remembered; a
# photograph without the colour leaves the measured place.
seen_at() {
    local geometry x y png="$OUT/shots/$WINDOW/$3.png"
    read -r x y <<< "$(origin)"
    geometry=$(magick "$png" -alpha off -fuzz 20% -fill white +opaque "$2" -format %@ info: 2>/dev/null)
    if [[ "$geometry" =~ ^([0-9]+)x([0-9]+)\+([0-9]+)\+([0-9]+)$ ]] && [ "$(coloured "$png" "$2")" -gt 0 ]; then
        geometry="$((BASH_REMATCH[3] + BASH_REMATCH[1] / 2 - x)) $((BASH_REMATCH[4] + BASH_REMATCH[2] / 2 - y))"
        printf '%s\t%s\tseen\t%s at %s (measured %s)\n' "$WINDOW" "$1" "$2" "$geometry" "${!1}" >> "$COORDINATES"
        printf -v "$1" '%s' "$geometry"
    else
        printf '%s\t%s\tmeasured\t%s\n' "$WINDOW" "$1" "${!1}" >> "$COORDINATES"
    fi
}
# low_on_the_page: a point on the page of the main window, to the right of any panel and above the
# status line, as "x y".
low_on_the_page() {
    xdotool getwindowgeometry --shell "$(main_window)" 2>/dev/null \
        | awk -F= '/^WIDTH=/{w=$2} /^HEIGHT=/{h=$2} END {printf "%d %d", w * 3 / 4, h * 17 / 20}'
}
# differ ONE OTHER: how many pixels differ between two of this window's pictures, and the area of the smallest
# rectangle round them, since what covers white paper may be nearly white itself.
differ() {
    magick "$OUT/shots/$WINDOW/$1.png" "$OUT/shots/$WINDOW/$2.png" -alpha off -compose difference -composite \
        -colorspace gray -threshold 6% -format "%[fx:round(mean*w*h)] " -write info: \
        -trim -format "%[fx:maxima>0?w*h:0]" info: 2>/dev/null
}
# reopened PID WINDOW: the form's fields as AT-SPI reads them — each text field's text through
# `Text`, the check box's `checked` state and the combo box's choice — on one line, A C B D E. The
# two toolkits' are their own widgets, outside the document's frame, and a combo box says its choice
# as its name; `quorra`'s are the document's own form nodes, inside the frame, and its combo box says
# its choice as the item `Selection` holds (ADR 1489).
cat > "$OUT/reopened.py" <<'PY'
import sys
import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi
pid, seen = int(sys.argv[1]), {}
own = sys.argv[2] == "quorra"
def walk(node, depth, document=False, tools=False):
    if node is None or depth > 40:
        return
    try:
        role, name = node.get_role_name(), node.get_name()
        document = document or node.get_role() == Atspi.Role.DOCUMENT_FRAME
        tools = tools or node.get_role() == Atspi.Role.TOOL_BAR
        ours = document if own else not document and not tools
        if role in ("text", "entry") and name in "ABC" and len(name) == 1 and ours:
            text = node.get_text_iface()
            seen[name] = Atspi.Text.get_text(text, 0, Atspi.Text.get_character_count(text))
        elif role == "check box" and name == "D" and ours:
            seen.setdefault("D", node.get_state_set().contains(Atspi.StateType.CHECKED))
        elif role == "combo box" and ours and not own:
            seen["E"] = name
        elif role == "combo box" and ours and name == "E":
            chosen = Atspi.Selection.get_selected_child(node.get_selection_iface(), 0)
            seen["E"] = chosen.get_name() if chosen is not None else "-"
        for index in range(node.get_child_count()):
            walk(node.get_child_at_index(index), depth + 1, document, tools)
    except gi.repository.GLib.Error:
        return
desktop = Atspi.get_desktop(0)
for index in range(desktop.get_child_count()):
    application = desktop.get_child_at_index(index)
    if application is not None and application.get_process_id() == pid:
        walk(application, 0)
print(" ".join(str(seen.get(key, "-")) for key in "ACBDE"))
PY
# shown.py PID NAME…: what each named text control of a toolkit says through `Text`, in the order
# asked, one word each ("-" where there is none) — the toolkit's own widgets, outside the document's
# frame, which is where a committed value is shown as the field displays it (ADR 1604).
cat > "$OUT/shown.py" <<'PY'
import sys
import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi
pid, names, seen = int(sys.argv[1]), sys.argv[2:], {}
def walk(node, depth, document=False):
    if node is None or depth > 40:
        return
    try:
        document = document or node.get_role() == Atspi.Role.DOCUMENT_FRAME
        name = node.get_name()
        if not document and node.get_role_name() in ("text", "entry") and name in names:
            text = node.get_text_iface()
            seen.setdefault(name, Atspi.Text.get_text(text, 0, Atspi.Text.get_character_count(text)))
        for index in range(node.get_child_count()):
            walk(node.get_child_at_index(index), depth + 1, document)
    except gi.repository.GLib.Error:
        return
desktop = Atspi.get_desktop(0)
for index in range(desktop.get_child_count()):
    application = desktop.get_child_at_index(index)
    if application is not None and application.get_process_id() == pid:
        walk(application, 0)
print(" ".join(seen.get(name) or "-" for name in names))
PY
# active.py PID: whether the window that holds the document's tree is the active one, as AT-SPI's
# state set says — "active", "inactive", or "none" where no window of the process holds a
# DocumentFrame. In the two toolkits' windows the toolkit publishes a frame of its own beside the
# document's, so the frame asked is the one above the DocumentFrame (ADR 1565).
cat > "$OUT/active.py" <<'PY'
import sys
import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi
pid = int(sys.argv[1])
def holds_a_document(node, depth):
    if node is None or depth > 6:
        return False
    try:
        if node.get_role() == Atspi.Role.DOCUMENT_FRAME:
            return True
        return any(holds_a_document(node.get_child_at_index(index), depth + 1)
                   for index in range(node.get_child_count()))
    except gi.repository.GLib.Error:
        return False
desktop = Atspi.get_desktop(0)
for index in range(desktop.get_child_count()):
    application = desktop.get_child_at_index(index)
    if application is None or application.get_process_id() != pid:
        continue
    for nth in range(application.get_child_count()):
        window = application.get_child_at_index(nth)
        if window is not None and holds_a_document(window, 0):
            active = window.get_state_set().contains(Atspi.StateType.ACTIVE)
            print("active" if active else "inactive")
            sys.exit(0)
print("none")
PY
# aim.py PID NAME: performs the "click" action of the node of that name inside the document's tree
# — §14.7's tree, or the widgets an untagged page publishes (ADR 1369) — the way a screen reader
# activates a form field, without coordinates; fails where no such node declares the action.
cat > "$OUT/aim.py" <<'PY'
import sys
import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi
pid, name = int(sys.argv[1]), sys.argv[2]
def find(node, depth, document):
    if node is None or depth > 40:
        return None
    try:
        document = document or node.get_role() == Atspi.Role.DOCUMENT_FRAME
        if document and node.get_name() == name and node.get_action_iface() is not None:
            return node
        for index in range(node.get_child_count()):
            found = find(node.get_child_at_index(index), depth + 1, document)
            if found is not None:
                return found
    except gi.repository.GLib.Error:
        return None
    return None
desktop = Atspi.get_desktop(0)
for index in range(desktop.get_child_count()):
    application = desktop.get_child_at_index(index)
    if application is None or application.get_process_id() != pid:
        continue
    node = find(application, 0, False)
    if node is None:
        continue
    action = node.get_action_iface()
    for nth in range(Atspi.Action.get_n_actions(action)):
        if Atspi.Action.get_action_name(action, nth) == "click":
            Atspi.Action.do_action(action, nth)
            print("clicked %s, a %s" % (name, node.get_role_name()))
            sys.exit(0)
sys.exit(1)
PY
# extents PID WINDOW: where AT-SPI's `GetCharacterExtents` puts the second character of the text
# field N, and the field's own extents, both on the screen ("x y w h in X Y W H"), or "refused: …"
# where the widget answers the call with an error — GTK 4's own text widget does, in every
# coordinate space, so that window does not offer the step. `quorra`'s field is
# the document's own node, inside the frame, whose characters are §12.7.4.3's placed glyphs (ADR
# 1501); the two toolkits' are their own entries, outside it.
cat > "$OUT/extents.py" <<'PY'
import sys
import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi
pid, own = int(sys.argv[1]), sys.argv[2] == "quorra"
# The screen's coordinates first, which is what a client asks for; then the window's, because GTK 4
# answers text extents in no other space and gives a component's screen origin as 0, 0 (ADR 1516).
SPACES = ((Atspi.CoordType.SCREEN, ""), (Atspi.CoordType.WINDOW, " window"))
# The field "N" as the toolkit publishes it and as the document's tree does (ADR 1501), each the
# first answer in the first space that gave one, or the refusals.
fields = {}
def ask(node):
    text = node.get_text_iface()
    if text is None or Atspi.Text.get_character_count(text) < 2:
        return None
    refusals = []
    for space, said in SPACES:
        whole = node.get_component_iface().get_extents(space)
        try:
            box = Atspi.Text.get_character_extents(text, 1, space)
        except gi.repository.GLib.Error as error:
            refusals.append(error.message or "an error with no message")
            continue
        return ("%d %d %d %d" % (box.x, box.y, box.width, box.height), whole, said)
    whole = node.get_component_iface().get_extents(Atspi.CoordType.WINDOW)
    return ("refused: %s" % "; ".join(refusals), whole, " window")
def walk(node, depth, document=False):
    if node is None or depth > 40:
        return
    try:
        document = document or node.get_role() == Atspi.Role.DOCUMENT_FRAME
        key = "document" if document else "toolkit"
        if node.get_role_name() in ("text", "entry") and node.get_name() == "N" and key not in fields:
            asked = ask(node)
            if asked is not None:
                fields[key] = asked
        for index in range(node.get_child_count()):
            walk(node.get_child_at_index(index), depth + 1, document)
    except gi.repository.GLib.Error:
        return
desktop = Atspi.get_desktop(0)
for index in range(desktop.get_child_count()):
    application = desktop.get_child_at_index(index)
    if application is not None and application.get_process_id() == pid:
        walk(application, 0)
def place(whole):
    return "%d %d %d %d" % (whole.x, whole.y, whole.width, whole.height)
toolkit, document = fields.get("toolkit"), fields.get("document")
if own and document:
    print("%s in %s%s" % (document[0], place(document[1]), document[2]))
elif toolkit and not toolkit[0].startswith("refused"):
    # Qt's own field answers; the document's node for the same field is read beside it, in the same
    # space, because the bridge places that node and nothing else checks where (ADR 1528).
    beside = ""
    if document and not document[0].startswith("refused") and document[2] == toolkit[2]:
        beside = " document %s" % document[0]
    print("%s in %s%s%s" % (toolkit[0], place(toolkit[1]), toolkit[2], beside))
elif toolkit and document and not document[0].startswith("refused"):
    # The toolkit's own field answers nothing, and the document's node for the same field does:
    # its box is checked against the toolkit field's place in the window, which is where GTK puts
    # the widget over the field's /Rect and the one space both answer in (ADR 1516).
    print("%s in %s window, the document's node; the toolkit's %s" % (
        document[0], place(toolkit[1]), toolkit[0]))
elif toolkit:
    print(toolkit[0])
PY
# answered ROLE NAME: whether asked.py finds that widget, its centre left in ASKED.
answered() { ASKED=$(timeout 20 python3 "$OUT/asked.py" "$APP" "$1" "$2" 2>/dev/null); [ -n "$ASKED" ]; }
# controls_show SEEN NAME…: whether shown.py reads SEEN off the named controls.
controls_show() {
    local want=$1
    shift
    [ "$(timeout 20 python3 "$OUT/shown.py" "$APP" "$@" 2>/dev/null)" = "$want" ]
}
# bus_reads SEEN: whether reopened.py reads SEEN off the bus.
bus_reads() { [ "$(timeout 30 python3 "$OUT/reopened.py" "$APP" "$WINDOW" 2>/dev/null)" = "$1" ]; }
# named.py PID START [HOLDS]: fails unless something showing has a name or a text that begins with START
# and has HOLDS after it: GTK's status has its words as its text alone.
cat > "$OUT/named.py" <<'PY'
import sys
import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi
pid, start = int(sys.argv[1]), sys.argv[2]
holds = sys.argv[3] if len(sys.argv) > 3 else ""
def named(node, depth):
    if node is None or depth > 40:
        return False
    try:
        words = [node.get_name() or ""]
        if node.get_text_iface() is not None:
            words.append(Atspi.Text.get_text(node.get_text_iface(), 0, -1) or "")
        if any(said.startswith(start) and holds in said[len(start):] for said in words) and node.get_state_set().contains(Atspi.StateType.SHOWING):
            return True
        return any(named(node.get_child_at_index(at), depth + 1) for at in range(node.get_child_count()))
    except gi.repository.GLib.Error:
        return False
desktop = Atspi.get_desktop(0)
applications = [desktop.get_child_at_index(at) for at in range(desktop.get_child_count())]
sys.exit(not any(named(one, 0) for one in applications if one is not None and one.get_process_id() == pid))
PY
# named START [HOLDS]: whether named.py finds it.
named() { timeout 20 python3 "$OUT/named.py" "$APP" "$@" 2>/dev/null; }
# extents_answer: whether extents.py answers anything at all for the field N.
extents_answer() { [ -n "$(timeout 30 python3 "$OUT/extents.py" "$APP" "$WINDOW" 2>/dev/null)" ]; }
# activity_is STATE: whether active.py says STATE of the window.
activity_is() { [ "$(timeout 20 python3 "$OUT/active.py" "$APP" 2>/dev/null)" = "$1" ]; }
# aimed_at NAME: aim.py's click on the document's node NAME, which fails until the node is published.
aimed_at() { timeout 20 python3 "$OUT/aim.py" "$APP" "$1" > /dev/null 2>&1; }
# asked VARIABLE ROLE NAME: replaces the measured coordinates in VARIABLE with the widget's own
# centre where the window publishes it, and says which the click will be.
asked() {
    local seen=""
    # The two toolkits publish every widget asked for here, so they are asked until it is up — a
    # panel is built when the outline beside page one arrives; `quorra` publishes no panel row,
    # so it is asked once (ADR 1605).
    ASKED=""
    if [ -n "$BUS" ] && [ "$WINDOW" = quorra ]; then
        answered "$2" "$3"
    elif [ -n "$BUS" ]; then
        wait_for 10 answered "$2" "$3"
    fi
    seen=$ASKED
    if [ -n "$seen" ]; then
        printf '%s\t%s\tasked\t%s %s at %s (measured %s)\n' "$WINDOW" "$1" "$2" "$3" "$seen" "${!1}" >> "$COORDINATES"
        printf -v "$1" '%s' "$seen"
    else
        printf '%s\t%s\tmeasured\t%s\n' "$WINDOW" "$1" "${!1}" >> "$COORDINATES"
    fi
}

# --- per-window coordinates, measured on the fixtures above ----------------------------------------
# outline row 2, row 3; a point on the page; the popup icon; the link; the pages tab; pages row 3;
# check box D; choice E; option Blue (screen-absolute for the two toolkits' popups); push button F.
coordinates() {
    case "$WINDOW" in
        quorra)     ROW2="45 95";  ROW3="50 115"; PAGE="550 412"; ICON="635 185"; LINK="450 267"
                    PAGES_TAB="75 50"; PAGE_ROW3="150 438"
                    CHECK="461 438"; CHOICE="230 564"; BLUE="140 638"; BUTTON="568 564" ;;
        quorra-gtk) ROW2="145 85"; ROW3="160 108"; PAGE="690 600"; ICON="793 228"; LINK="570 330"
                    PAGES_TAB="48 121"; PAGE_ROW3="234 126"
                    CHECK="732 482"; CHOICE="556 583"; BLUE="480 699"; BUTTON="823 581" ;;
        quorra-qt)  ROW2="92 141"; ROW3="100 165"; PAGE="690 698"; ICON="796 251"; LINK="568 356"
                    PAGES_TAB="15 193"; PAGE_ROW3="56 146"
                    CHECK="735 494"; CHOICE="555 595"; BLUE="485 684"; BUTTON="825 596" ;;
    esac
}

drive() {
    coordinates
    local copy="$OUT/$WINDOW-drive.pdf" form="$OUT/$WINDOW-form.pdf" seen mark
    cp "$FIXTURES/drive.pdf" "$copy"
    rm -f "${copy%.pdf}.edited.pdf"

    # Table 147's /DisplayDocTitle, /FitWindow, /CenterWindow (ADR 1429).
    launch "$copy"
    shot 01-open
    expect_title 01-display-doc-title "Drive 三窗口 عنوان — page 1 of 3"
    # §12.3.3's section in the opening caption: the outline is read beside page one rather than by
    # the open, and the window says the page again once it has been (ADRs 1543, 1553).
    expect_title 01-section "page 1 of 3 — Chapter one"
    # The window centres itself after its first frame — the fit's resize, then the move at the
    # frame that measures it — and neither title waits for that, so the position is waited for
    # (ADR 2345). One still at 0,0 is judged with its own last placing decision beside it: under
    # Xvfb no window manager stands between the request and the position, so 0,0 is the window's.
    [ "$WINDOW" != quorra-gtk ] && wait_for 10 off_the_origin
    seen=$(xdotool getwindowgeometry "$(main_window)" | tr '\n' ' ')
    case "$WINDOW" in
        quorra-gtk) verdict 01-center-window "not offered" "GTK 4 places no window (ADR 1429): $seen" ;;
        *) case "$seen" in
               *"Position: 0,0 "*) verdict 01-center-window wrong "$seen; $(grep -o 'placing the window.*' "$LOG" | tail -1)" ;;
               *) verdict 01-center-window works "$seen" ;;
           esac ;;
    esac

    # §12.3.3: an outline item is activated by a click; a Chinese and an Arabic title.
    asked ROW2 '*' "第二章 页面"; asked ROW3 '*' "الفصل 3: السلام"
    # The icon's /C and the link's border, which is the one blue mark on page one, once the outline is up
    # beside the page and the page has its place.
    shot 01-placed
    seen_at ICON "#ffe633" 01-placed; seen_at LINK "#0000ff" 01-placed
    [ "$WINDOW" != quorra ] && PAGE=$(low_on_the_page)
    click $ROW2; shot 02-outline-chinese; expect_title 02-outline-chinese "page 2 of 3 — 第二章 页面"
    click $ROW3; shot 03-outline-arabic; expect_title 03-outline-arabic "page 3 of 3"

    # Page turns by key, after a click on the page (trap 57's shape: a toolkit's focus can swallow
    # a key a click elsewhere gave it).
    click $PAGE
    key Home; expect_title 04-key-home "page 1 of 3"
    key Right; expect_title 04-key-right "page 2 of 3"
    key End; expect_title 04-key-end "page 3 of 3"
    key Left; expect_title 04-key-left "page 2 of 3"
    # The press after an arrow key: GTK moves its focus on an arrow nobody claimed (ADR 1453).
    key Home; expect_title 04-key-home-after-left "page 1 of 3"

    # Zoom: keys, then Control and the wheel.
    # The second after the keys is the zoomed frame landing on the photograph, which says nothing.
    key plus; key plus; sleep 1; shot 05-zoom-keys
    [ "$(said 'Zoom\|zoom In')" -gt 0 ] && verdict 05-zoom-keys works "zoom in reached the core" \
        || verdict 05-zoom-keys wrong "no zoom in the trace"
    wheel $PAGE 5 4; shot 05-wheel-scroll
    key 0
    local before
    before=$(said 'Zoom\|zoom In')
    xdotool windowfocus --sync "$(main_window)"; xdotool keydown ctrl
    wheel $PAGE 4; xdotool keyup ctrl; sleep 1; shot 06-zoom-wheel  # the same second, for the same frame
    [ "$(said 'Zoom\|zoom In')" -gt "$before" ] && verdict 06-zoom-wheel works "Control and the wheel zoomed" \
        || verdict 06-zoom-wheel wrong "Control and the wheel scrolled"
    key 0

    # Find: a word, the next and the previous occurrence.
    key Home; key f
    local bar
    case "$WINDOW" in
        quorra-gtk) bar=entry ;;
        quorra-qt) bar=text ;;
        *) bar="" ;;
    esac
    # The find bar's field has its name in the two native windows; `quorra` draws its own and
    # publishes nothing of it.
    if [ -n "$bar" ] && [ -n "$BUS" ]; then
        FIND_BAR=""; asked FIND_BAR "$bar" "Find in the Document"
        [ -n "$FIND_BAR" ] && verdict 07-find-bar works "the bar is showing, at $FIND_BAR" \
            || verdict 07-find-bar wrong "f put no find bar on the accessibility bus"
    fi
    type_in drive; key Return
    shot 07-find; expect_title 07-find "page 1 of 3"
    key Return; expect_title 07-find-next "page 2 of 3"
    key shift+Return; shot 08-find-previous; expect_title 08-find-previous "page 1 of 3"
    key Escape; click $PAGE; key Home; key 0

    # §12.5.6.14: the popup opens and closes on its annotation; §12.5.6.5's link.
    # A click opens the program's own box over the page (ADR 11354), which has none of the file's colours,
    # so the picture with it differs from the one before by the whole of a box, and the one after the
    # second click by next to nothing.
    shot 09-no-popup
    click $ICON; shot 10-popup-open
    click $ICON; shot 11-popup-closed
    local open closed
    open=$(differ 09-no-popup 10-popup-open); open=${open#* }
    closed=$(differ 09-no-popup 11-popup-closed); closed=${closed% *}
    if [ "${open:-0}" -ge 10000 ] && [ "${closed:-10000}" -lt 1000 ]; then
        verdict 10-popup works "the box covers $open pixels, and $closed are another colour once it is closed"
    else
        verdict 10-popup wrong "pixels that differ: open ${open:-?}, closed ${closed:-?}"
    fi
    click $LINK; shot 12-link; expect_title 12-link "page 3 of 3"

    # §12.5.6.10's highlight over everything selected, then §7.5.6's save read back.
    click $PAGE; key Home; key a; key h; key Escape; shot 13-markup; key_then "$SAVED" ctrl+s
    seen=$(python3 -c "import pikepdf,sys; p=pikepdf.open(sys.argv[1]); print(' '.join(str(a.Subtype) for a in p.pages[0].Annots))" \
        "${copy%.pdf}.edited.pdf" 2>&1)
    case "$seen" in
        *Highlight*) verdict 13-markup-saved works "$seen" ;;
        *) verdict 13-markup-saved wrong "$seen" ;;
    esac

    # §12.3.4: "navigate to a page by clicking its thumbnail image".
    asked PAGES_TAB "page tab" Pages
    click $PAGES_TAB; asked PAGE_ROW3 '*' "Page 3"; click $PAGE_ROW3; shot 14-pages-panel; expect_title 14-pages-panel "page 3 of 3"

    # The four levels (CLAUDE.md principle 3), and print.
    # A toolkit's dialogue maps from its event loop and `quorra`'s card is drawn, and neither says when.
    click $PAGE; key r; sleep 1; shot 15-restrictions
    if [ "$WINDOW" = quorra ]; then
        # The card is drawn rather than published, so it is driven instead: the row for copying gets the
        # level after the setting's, which the core's trace states, and then the setting's again.
        key Down Down Down Down Right
        if wait_for 10 said_since 0 'restrictions for this document'; then
            verdict 15-restrictions works "a row of the card set a level of this document"
        else
            verdict 15-restrictions wrong "r put up no card that sets a level"
        fi
        key Left
    elif [ "$(xdotool search --onlyvisible --pid "$APP" | wc -l)" -gt 1 ]; then
        verdict 15-restrictions works "r put the dialogue up: look at 15-restrictions.window1.png"
        # Away again by its own keyboard, since what follows is the document window's.
        xdotool windowfocus --sync "$(xdotool search --onlyvisible --pid "$APP" | tail -1)" 2>/dev/null
        xdotool key Escape
    else
        verdict 15-restrictions wrong "r put no dialogue up"
    fi
    key Escape; key Escape
    # GTK's is the platform's print dialogue; `quorra` and Qt have no printer and say so (ADR 1180).
    click $PAGE; key shift+p
    local printing=""
    for _ in $(seq 1 100); do
        [ "$WINDOW" = quorra-gtk ] && printing=$(xdotool search --onlyvisible --pid "$APP" --name '^Print$' 2>/dev/null | head -1)
        [ "$WINDOW" != quorra-gtk ] && [ "$(said 'over 3 page(s)')" -gt 0 ] && printing=said
        [ -n "$printing" ] && break
        sleep 0.1
    done
    shot 16-print
    case "$WINDOW:$printing" in
        quorra-gtk:) verdict 16-print wrong "no print dialogue came up" ;;
        quorra-gtk:*) verdict 16-print works "the print dialogue is up: 16-print.window*.png" ;;
        *:said) verdict 16-print works "$(grep -m1 'over 3 page(s)' "$LOG")" ;;
        *) verdict 16-print wrong "print said nothing about three pages" ;;
    esac

    # A host that found itself borrowed dropped what a person asked for, and says so.
    if grep -q "was busy and an action was dropped" "$LOG"; then
        verdict 17-nothing-dropped wrong "$(grep -c 'was busy' "$LOG") action(s) dropped: $LOG"
    fi

    # §7.6.4.1's password.
    LAUNCHED=a_window launch "$FIXTURES/drive-password.pdf"
    # The prompt's entry takes the keyboard once it is mapped, from the toolkit's event loop.
    sleep 1
    shot 17-password-prompt
    local prompt
    prompt=$(xdotool search --onlyvisible --pid "$APP" | tail -1)
    xdotool windowraise "$prompt" 2>/dev/null
    [ "$WINDOW" = quorra-qt ] && { read -r px py <<< "$(xdotool getwindowgeometry --shell "$prompt" | awk -F= '/^[XY]=/{printf "%s ", $2}')"; xdotool mousemove $((px + 240)) $((py + 60)) click 1; }
    xdotool windowfocus --sync "$prompt" 2>/dev/null; xdotool type --delay 300 drive; xdotool key Return
    wait_for 10 title_has "page 1 of 1"
    shot 18-password-open; expect_title 18-password "page 1 of 1"

    # The form: §12.5.1's /Tabs /C, §12.7.4.3's typed value, §12.7.5.2.3's check box, §12.7.5.4's
    # choice, §12.7.5.2.2's push button; saved, and the saved values read back.
    cp "$FIXTURES/drive-form.pdf" "$form"; rm -f "${form%.pdf}.edited.pdf"
    launch "$form"
    click 690 850
    # Each input waits for the core's own line for it (ADR 1605). A Tab is said before GTK gives
    # the control the keyboard from its idle, hence the tenth of a second after it.
    key_then "$FOCUS_NEXT" Tab; sleep 0.1; type_then 'SetField { field: "A", value: Text("1")' 1
    key_then "$FOCUS_NEXT" Tab; sleep 0.1; type_then 'SetField { field: "C", value: Text("2")' 2
    key_then "$FOCUS_NEXT" Tab; key_then "$FOCUS_NEXT" Tab; sleep 0.1
    type_then 'SetField { field: "B", value: Text("3")' 3
    shot 20-tab-order
    local choice_measured="$CHOICE"
    asked CHECK "check box" '*'; asked CHOICE "combo box" '*'
    # The push-button is drawn by the page and no toolkit's control stands there: it is in the column of
    # field B and the row of the choice.
    if [ "$WINDOW" != quorra ]; then
        COLUMN="$BUTTON"; asked COLUMN "*" B
    else
        # `quorra` draws the list itself beneath the choice, so Blue is as far from it as it was measured.
        COLUMN="$BUTTON"
        BLUE="${BLUE% *} $((${BLUE#* } + ${CHOICE#* } - ${choice_measured#* }))"
    fi
    BUTTON="${COLUMN% *} ${CHOICE#* }"
    click_then 'SetField { field: "D"' $CHECK; click $CHOICE; shot 21-choice-open
    if [ "$WINDOW" = quorra ]; then
        click_then 'SetField { field: "E"' $BLUE
    else
        # The list is a window of its own, three options tall, and Blue is the last of them.
        mark=$(lines)
        read -r bx by <<< "$(xdotool getwindowgeometry --shell \
            "$(xdotool search --onlyvisible --pid "$APP" 2>/dev/null | tail -1)" 2>/dev/null \
            | awk -F= '{v[$1]=$2} END {printf "%d %d", v["X"] + v["WIDTH"] / 2, v["Y"] + v["HEIGHT"] * 4 / 5}')"
        xdotool mousemove "$bx" "$by" click 1
        wait_for 10 said_since "$mark" 'SetField { field: "E"'
    fi
    shot 22-choice-chosen
    click 690 850; key_then "$SAVED" ctrl+s
    click $BUTTON; wait_for 10 title_has "page 2 of 2"; shot 23-push-button
    expect_title 23-push-button "page 2 of 2"
    seen=$(python3 - "${form%.pdf}.edited.pdf" <<'PY'
import sys, pikepdf
p = pikepdf.open(sys.argv[1])
fields = {str(f.T): f for f in p.Root.AcroForm.Fields}
value = lambda n: str(fields[n].get("/V"))
print(value("A"), value("C"), value("B"), repr(fields["D"].get("/V")), repr(fields["D"].get("/AS")), value("E"))
PY
)
    case "$seen" in
        "1 2 3 pikepdf.Name(\"/Yes\") pikepdf.Name(\"/Yes\") Blue") verdict 20-tab-order-and-save works "$seen" ;;
        *) verdict 20-tab-order-and-save wrong "A C B D/V D/AS E: $seen" ;;
    esac
    # The saved values as the reopened window shows them, read off the bus in every window (ADR 1489).
    launch "${form%.pdf}.edited.pdf"
    # Read until the bus says what the file holds, which is the step's claim, or the ceiling
    # passes: the toolkit publishes its controls after page one is up (ADR 1605).
    [ -n "$BUS" ] && wait_for 20 bus_reads "1 2 3 True Blue"
    shot 24-reopened
    seen=""
    [ -n "$BUS" ] && seen=$(timeout 30 python3 "$OUT/reopened.py" "$APP" "$WINDOW" 2>/dev/null)
    if [ -z "$BUS" ]; then
        verdict 24-reopened "not offered" "$NO_BUS"
    elif [ "$seen" = "1 2 3 True Blue" ]; then
        verdict 24-reopened works "A C B D E on the bus: $seen"
    else
        verdict 24-reopened wrong "A C B D E on the bus: ${seen:-nothing}"
    fi

    # ADR 1501: a field's second character has a box, inside the field, where AT-SPI asks for it —
    # and where the toolkit's field answers and the document's node is read beside it (Qt), the
    # node's box is inside the toolkit's field too (ADR 1528).
    launch "$FIXTURES/drive-field.pdf"
    [ -n "$BUS" ] && wait_for 20 extents_answer
    shot 29-field-extents
    seen=""
    [ -n "$BUS" ] && seen=$(timeout 30 python3 "$OUT/extents.py" "$APP" "$WINDOW" 2>/dev/null)
    if [ -z "$BUS" ]; then
        verdict 29-field-extents "not offered" "$NO_BUS"
    elif [[ "$seen" == refused:* ]]; then
        verdict 29-field-extents "not offered" "the toolkit's own field answers GetCharacterExtents with an error: $seen"
    elif read -r cx cy cw ch _ fx fy fw fh _ <<< "$seen" && [ -n "$fh" ] && [ "$cw" -gt 0 ] \
            && [ "$cx" -ge "$fx" ] && [ $((cx + cw)) -le $((fx + fw)) ] \
            && [ "$cy" -ge "$fy" ] && [ $((cy + ch)) -le $((fy + fh)) ] \
            && inside_the_field "$seen" "$fx" "$fy" "$fw" "$fh"; then
        verdict 29-field-extents works "GetCharacterExtents(1): $seen"
    else
        verdict 29-field-extents wrong "GetCharacterExtents(1): ${seen:-nothing}"
    fi

    # AT-SPI's frame says whether the window is the active one, which is what a screen reader
    # follows between applications: active with the keyboard in it, inactive once the keyboard is
    # given to the root window — on two documents, an outline's and a form's (ADR 1565).
    if [ -z "$BUS" ]; then
        verdict 32-window-active "not offered" "$NO_BUS"
    else
        local active inactive file said=""
        for file in drive drive-form; do
            launch "$FIXTURES/$file.pdf"
            # The frame's state is the witness, so it is waited for in both directions rather than
            # read a second and a half after the keyboard moved (ADR 1605).
            xdotool windowfocus --sync "$(main_window)" 2>/dev/null; wait_for 10 activity_is active
            active=$(timeout 20 python3 "$OUT/active.py" "$APP" 2>/dev/null)
            # The pointer leaves the window first: with the keyboard given to the root, X sends
            # the keys to whatever window is under the pointer, and GTK counts that as having them.
            # shellcheck disable=SC2046
            xdotool mousemove $(outside) 2>/dev/null
            xdotool windowfocus --sync "$(xwininfo -root | awk '/Window id:/ {print $4}')" 2>/dev/null
            wait_for 10 activity_is inactive
            inactive=$(timeout 20 python3 "$OUT/active.py" "$APP" 2>/dev/null)
            [ "$file" = drive ] && shot 32-window-active
            said="$said $file.pdf: ${active:-nothing}, then ${inactive:-nothing};"
        done
        if [[ "$said" == " drive.pdf: active, then inactive; drive-form.pdf: active, then inactive;" ]]; then
            verdict 32-window-active works "active with the keyboard and inactive without it:$said"
        else
            verdict 32-window-active wrong "with the keyboard, then without it:$said"
        fi
    fi

    # §12.7.5.3's text field activated the way a screen reader activates it — the document's node's
    # "click", no coordinates — takes what is typed next, in every window: a caret in the field
    # `quorra` draws, the keyboard in the control a toolkit placed over it (ADR 1566). Two
    # documents, an empty field A and a field N holding "123"; the witness is each saved file's /V.
    if [ -z "$BUS" ]; then
        verdict 33-aimed-field "not offered" "$NO_BUS"
    else
        local aimed field said="" values=""
        for field in drive-form:A drive-field:N; do
            aimed="$OUT/$WINDOW-aimed-${field%%:*}.pdf"
            cp "$FIXTURES/${field%%:*}.pdf" "$aimed"; rm -f "${aimed%.pdf}.edited.pdf"
            # `access` too, for the line each window says as it gives the field the keyboard.
            LAUNCH_TRACE=events,launch,access launch "$aimed"
            mark=$(lines)
            # Asked until the document's tree is on the bus, which it is shortly after page one.
            if ! wait_for 20 aimed_at "${field##*:}"; then
                said="$said no node ${field##*:} declares a click;"
                continue
            fi
            wait_for 10 said_since "$mark" "keyboard goes to the field ${field##*:}\|typing into the field ${field##*:}"
            # GTK and Qt say it before their event loop gives the control the keyboard.
            sleep 0.2
            type_then "SetField { field: \"${field##*:}\"" z
            [ "${field##*:}" = A ] && shot 33-aimed-field
            click 690 850; key_then "$SAVED" ctrl+s
            seen=$(python3 -c "import pikepdf,sys; p=pikepdf.open(sys.argv[1]); print(str({str(f.T): f for f in p.Root.AcroForm.Fields}[sys.argv[2]].get('/V')))" \
                "${aimed%.pdf}.edited.pdf" "${field##*:}" 2>&1 | tail -1)
            said="$said ${field##*:} is $seen;"
            values="$values ${field##*:}=$seen"
        done
        # N's z replaces "123" where the control selects its text on taking the keyboard (GTK's
        # entry does) and goes in beside it where it does not.
        local typed="${values##* N=}"
        if [ "$values" = " A=z N=$typed" ] && [ "${typed//[^z]/}" = z ] \
                && { [ "${typed//z/}" = "" ] || [ "${typed//z/}" = 123 ]; }; then
            verdict 33-aimed-field works "clicked through AT-SPI, typed z, saved:$said"
        else
            verdict 33-aimed-field wrong "clicked through AT-SPI, typed z, saved:$said"
        fi
    fi

    # Annex O: the text after `#` in a command-line word is the URI's fragment (ADR 0209), carried
    # out left to right as §O.2 requires — `page` opens the page Table Annex O.3 names, and `search`
    # (quoted, as Table Annex O.4 asks of a writer) selects "the first matching word in the
    # document", which the window walks for page by page (ADR 0250).
    launch "$FIXTURES/drive.pdf#page=3"; shot 30-fragment-page
    expect_title 30-fragment-page "page 3 of 3"
    launch "$FIXTURES/drive.pdf#page=3&search=%22drive%22"; wait_for 10 found_since 0
    shot 30-fragment-search
    if found_since 0; then
        verdict 30-fragment-search works "the fragment's word was searched for and found"
    else
        verdict 30-fragment-search wrong "the fragment's search found nothing in the trace"
    fi

    # Table Annex O.4's `fdf` naming an absolute URI: "Open the document and then import the data
    # from the specified FDF or XFDF file", fetched from the drive's loopback server at
    # `--submissions=send` and imported into the form; at `refuse`, said and nothing sent (ADR 1527).
    if [ -n "$PORT" ]; then
        local fetched="http://127.0.0.1:$PORT/values.fdf" served
        served=$(grep -c 'GET /values.fdf' "$SERVED")
        launch "$FIXTURES/drive-form.pdf#fdf=$fetched" --submissions=send
        MARK=0
        if ! address_answered 31-fragment-fdf 'import-data: fetching GET' \
                "import-data: 1 field(s) from $fetched" 'GET /values.fdf' "$served" "$SERVED"; then
            :
        elif shot 31-fragment-fdf; [ "$(said "import-data: 1 field(s) from $fetched, into 1 widget(s)")" -gt 0 ]; then
            verdict 31-fragment-fdf works "$(grep -m1 "import-data: 1 field(s) from" "$LOG")"
        else
            verdict 31-fragment-fdf wrong "$(grep -m1 'import-data' "$LOG" || echo 'no import-data line')"
        fi
        served=$(grep -c 'GET /values.fdf' "$SERVED")
        launch "$FIXTURES/drive-form.pdf#fdf=$fetched" --submissions=refuse
        wait_for 10 said_since 0 "import-data: declined"; shot 31-fragment-fdf-refused
        if [ "$(said "import-data: declined — \"$fetched\" was not fetched")" -gt 0 ] \
                && [ "$(grep -c 'GET /values.fdf' "$SERVED")" -eq "$served" ]; then
            verdict 31-fragment-fdf-refused works "said, and the server was not asked"
        else
            verdict 31-fragment-fdf-refused wrong "$(grep -m1 'import-data' "$LOG" || echo 'no import-data line')"
        fi
        # And at `ask` (ADR 1540): the question is up and nothing has been sent while it stands;
        # answered yes, the server is asked once and the data lands in the form that asked;
        # answered no, nothing is sent and the window says so.
        local answer
        for answer in yes no; do
            served=$(grep -c 'GET /values.fdf' "$SERVED")
            launch "$FIXTURES/drive-form.pdf#fdf=$fetched" --submissions=ask
            asked_fetch_up "$answer" || continue
            MARK=0
            [ "$answer" = no ] || address_answered 31-fragment-fdf-ask-yes 'import-data: fetching GET' \
                "import-data: 1 field(s) from $fetched" 'GET /values.fdf' "$served" "$SERVED" || continue
            shot "31-fragment-fdf-ask-$answer"
            if [ "$answer" = yes ] && [ "$(said "import-data: 1 field(s) from $fetched, into 1 widget(s)")" -gt 0 ] \
                    && [ "$(grep -c 'GET /values.fdf' "$SERVED")" -eq $((served + 1)) ]; then
                verdict 31-fragment-fdf-ask-yes works "asked, held, answered yes: $(grep -m1 "import-data: 1 field(s) from" "$LOG")"
            elif [ "$answer" = no ] && [ "$(said "import-data: declined — \"$fetched\" was not fetched: you answered")" -gt 0 ] \
                    && [ "$(grep -c 'GET /values.fdf' "$SERVED")" -eq "$served" ]; then
                verdict 31-fragment-fdf-ask-no works "asked, answered no, and the server was not asked"
            else
                verdict "31-fragment-fdf-ask-$answer" wrong "$(grep 'import-data' "$LOG" | tr '\n' ' ')"
            fi
        done
    else
        verdict 31-fragment-fdf "not offered" "the loopback server did not start"
    fi

    # A right-to-left word on a page whose text runs in visual order through presentation forms.
    if [ -f "$FIXTURES/arabic.pdf" ]; then
        launch "$FIXTURES/arabic.pdf"
        click 400 600; key f; search_for "العربية"
        shot 25-find-arabic
        if found_since "$mark"; then
            verdict 25-find-arabic works "found"
        else
            verdict 25-find-arabic wrong "the word on the page is not found (doc/todo/27)"
        fi
    fi

    # ADR 1477: a word typed without its marks finds one printed with them, and a mark typed is
    # asked for — "كتب" finds "كَتَبَ", "كُتُب" (dammas) does not.
    launch "$FIXTURES/drive-vowelled.pdf"
    click 400 600; key f; search_for "كتب"; shot 25-find-vowelled
    if found_since "$mark"; then
        verdict 25-find-vowelled works "the bare word found the vowelled one"
    else
        verdict 25-find-vowelled wrong "the bare word did not find the vowelled one"
    fi
    launch "$FIXTURES/drive-vowelled.pdf"
    click 400 600; key f; search_for "كُتُب"
    if found_since "$mark"; then
        verdict 25-find-other-mark wrong "a word with dammas found one with fathas"
    else
        verdict 25-find-other-mark works "a word with dammas did not find one with fathas"
    fi
    # ADR 1490: a TJ in reading order under a mirroring Tm reads back as one word, and is found.
    launch "$FIXTURES/drive-mirrored.pdf"
    click 400 600; key f; search_for "عرب"; shot 25-find-mirrored
    if found_since "$mark"; then
        verdict 25-find-mirrored works "the word under a mirroring Tm is found"
    else
        verdict 25-find-mirrored wrong "the word under a mirroring Tm is not found (doc/todo/27)"
    fi

    # Principle 2: a frame the graphics device refuses is drawn on the processor, "reported out
    # loud" — on the terminal and in the window's title, the channel `quorra` reports what a page
    # could not draw through (ADR 1466). The two native windows draw on the device as well and say
    # a refusal in their own words, "drawn on the processor: …" (ADR 2070); this step reads
    # `quorra`'s words alone, so it is not offered there. The page is
    # `drive-coverage.pdf`, whose coverage outgrows the device's scratch sheet (ADR 1478) — the
    # corpus's Type 3 cycle was the page once, and since `MAX_LIST_BYTES` bounds its list the device
    # draws it (ADR 1507).
    REFUSED="$FIXTURES/drive-coverage.pdf"
    if [ -f "$REFUSED" ]; then
        if [ "$WINDOW" = quorra ]; then
            launch "$REFUSED"
            wait_for 120 said_since 0 'drawn on the processor instead'
            # The refusal is said before the processor's page lands off its thread, so the
            # photograph is retaken until the page is on it (ADR 1605).
            wait_for 20 drawn_on_the_shot 27-processor-fallback
            seen=$(title)
            [ -n "$seen" ] || seen=$(xdotool getwindowname \
                "$(xdotool search --name 'drawn on the processor' 2>/dev/null | head -1)" 2>/dev/null)
            colours=$(magick "$OUT/shots/$WINDOW/27-processor-fallback.png" -unique-colors \
                -format %w info: 2>/dev/null)
            if [ "$(said 'drawn on the processor instead')" -eq 0 ]; then
                verdict 27-processor-fallback wrong "no refusal on standard output: the device drew it?"
            elif [[ "$seen" != *"drawn on the processor"* ]]; then
                verdict 27-processor-fallback wrong "said on the terminal only; title: $seen"
            elif [ "${colours:-0}" -le 3 ]; then
                verdict 27-processor-fallback wrong "the page is blank ($colours colours)"
            else
                verdict 27-processor-fallback works "$seen"
            fi
        else
            verdict 27-processor-fallback "not offered" "this step reads quorra's words, not ADR 2070's"
        fi
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# frames_published FILE: how many DocumentFrame nodes the window has on the bus, into FILE, and
# whether there is one.
frames_published() {
    timeout 30 python3 - "$APP" > "$1" 2>/dev/null <<'PY'
import sys
import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi
pid, frames = int(sys.argv[1]), 0
def walk(node, depth):
    global frames
    if node is None or depth > 6:
        return
    if node.get_role() == Atspi.Role.DOCUMENT_FRAME:
        frames += 1
    for index in range(node.get_child_count()):
        walk(node.get_child_at_index(index), depth + 1)
desktop = Atspi.get_desktop(0)
for index in range(desktop.get_child_count()):
    application = desktop.get_child_at_index(index)
    if application is not None and application.get_process_id() == pid:
        walk(application, 0)
print(frames)
PY
    [ "$(tail -1 "$1" 2>/dev/null)" -gt 0 ] 2>/dev/null
}
# §14.7's tree on a real bus (doc/verify.md's AT-SPI recipe): a DocumentFrame per page shown.
# The answer goes through a file rather than the standard output, and every process either private
# bus started is stopped by the pid the bus names: a service D-Bus activated for the window (the
# registry, a portal) outlives `dbus-run-session` and holds any pipe it inherited open for ever.
accessibility() {
    if [ -z "$BUS" ]; then
        verdict 26-accessibility "not offered" "$NO_BUS"
        return
    fi
    local answer="$OUT/$WINDOW.accessibility" found
    rm -f "$answer"
    launch "$FIXTURES/drive.pdf"
    # Asked until a DocumentFrame is on the bus or the ceiling passes: the bridge publishes the tree
    # once page one is up (ADR 1605).
    wait_for 20 frames_published "$answer"
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
    found=$(tail -1 "$answer" 2>/dev/null)
    if [ "${found:-0}" -gt 0 ] 2>/dev/null; then
        verdict 26-accessibility works "$found DocumentFrame node(s) on the bus"
    else
        verdict 26-accessibility wrong "no DocumentFrame reached the bus (${found:-nothing})"
    fi
}

# `quorra-confined`, whose pages come from the sandboxed worker (ADR 0713): a frame its graphics
# device refuses is drawn on the processor and said in the title as well as on the terminal (ADR
# 1466). The page must cross as marks for its device to have anything to refuse — a page whose
# pixels are smaller crosses as pixels (ADR 0607) — so it is `drive-coverage.pdf`, a few kilobytes of
# stars whose coverage outgrows the device's scratch sheet (ADR 1478).
# The reader's three policy words, each launched with the word and without it, so that what the
# word changed is what is judged (ADR 1580). §12.8.1's third question: a signature by a certificate
# the drive's own root issued is called valid only where `--trust-anchors` names that root — and with
# `--accept-unknown-revocation`, because the file carries no §12.8.4 material to settle revocation.
# §8.10.4: a reference XObject draws the blue page `--reference-files` supplies, and its grey proxy
# where nothing is supplied. §8.11.4.4: a group whose /User names Ada is drawn for `--reader-name
# Ada` and not for `--reader-name Bob`.
reader_words() {
    local seen blue grey green
    # Every sentence the window ends §12.8.1's report with, valid or not (ADR 1580).
    local VERIFIED='that signature is\|It does not answer the third\|that signature is not called valid'
    launch "$FIXTURES/drive-signed.pdf" --trust-anchors "$FIXTURES/anchors" --accept-unknown-revocation
    # The window's report on the signature is the witness, and it is waited for (ADR 1605).
    wait_for 10 said_since 0 "$VERIFIED"; shot 34-trust-anchors
    seen=$(grep -o 'that signature is locally valid: .* reaches an authority your own trust setting names' "$LOG" | head -1)
    if [ -n "$seen" ] && [ "$(said '1 of 1 could be read as certificates (RFC 5280)')" -gt 0 ]; then
        launch "$FIXTURES/drive-signed.pdf"; wait_for 10 said_since 0 "$VERIFIED"
        if [ "$(said 'It does not answer the third')" -gt 0 ] && [ "$(said 'that signature is locally valid')" -eq 0 ]; then
            verdict 34-trust-anchors works "$seen; and without the word, the third question unasked"
        else
            verdict 34-trust-anchors wrong "valid without the word too, or no report: $LOG"
        fi
    else
        verdict 34-trust-anchors wrong "$(grep -m1 'that signature is not called valid[^.]*' "$LOG" || echo "no verdict: $LOG")"
    fi
    # Each page is photographed until its colour is on it or the ceiling passes (ADR 1605).
    launch "$FIXTURES/drive-reference.pdf" --reference-files "$FIXTURES/targets"
    wait_for 10 holds_colour 35-reference-files "#0000ff"
    blue=$(coloured "$OUT/shots/$WINDOW/35-reference-files.png" "#0000ff")
    launch "$FIXTURES/drive-reference.pdf"
    wait_for 10 holds_colour 35-reference-proxy "#808080"
    grey=$(coloured "$OUT/shots/$WINDOW/35-reference-proxy.png" "#808080")
    if [ "${blue:-0}" -gt 10000 ] && [ "${grey:-0}" -gt 10000 ]; then
        verdict 35-reference-files works "the target's page drawn ($blue blue pixels), the proxy without the word ($grey grey)"
    else
        verdict 35-reference-files wrong "blue with the word ${blue:-?}, grey without it ${grey:-?}"
    fi
    launch "$FIXTURES/drive-audience.pdf" --reader-name Ada
    wait_for 10 holds_colour 36-reader-name "#00ff00"
    green=$(coloured "$OUT/shots/$WINDOW/36-reader-name.png" "#00ff00")
    launch "$FIXTURES/drive-audience.pdf" --reader-name Bob
    # What is judged here is an absence, which no condition can wait for: the page's own frame is
    # what is waited for, and the two seconds are the processor's page landing behind it.
    sleep 2; shot 36-reader-name-other
    seen=$(coloured "$OUT/shots/$WINDOW/36-reader-name-other.png" "#00ff00")
    if [ "${green:-0}" -gt 10000 ] && [ "${seen:-1}" -eq 0 ]; then
        verdict 36-reader-name works "Ada's group drawn for Ada ($green green pixels) and not for Bob"
    else
        verdict 36-reader-name wrong "green for Ada ${green:-?}, for Bob ${seen:-?}"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# §12.7.4.3's commit, in all four windows (ADR 1592): a tab out of a field, and Enter in one, commit
# what was typed. 12.5 is accepted and saved under its format; the x of 7x is refused by Table 199's
# /K as it is typed, and said; a lone minus sign is refused at the commit, said, and put back — the
# step's proof that the commit ran, since a save draws every value through its format whether or not
# it was committed. The witnesses are the saved file and the window's own lines.
field_commit() {
    local form="$OUT/$WINDOW-commit.pdf" seen keyed committed
    cp "$FIXTURES/drive-commit.pdf" "$form"; rm -f "${form%.pdf}.edited.pdf"
    launch "$form"
    click 690 850
    # Each input waits for the window's own line for it: the core's command, or the refusal the
    # step judges, and a tenth of a second after a Tab for the form step's reason (ADR 1605).
    key_then "$FOCUS_NEXT" Tab; sleep 0.1; type_then 'SetField { field: "Price1", value: Text("12.5")' 12.5
    key_then "$FOCUS_NEXT" Tab; sleep 0.1; type_then 'AFNumber_Keystroke refused "7x"' 7x
    key_then "$FOCUS_NEXT" Tab; sleep 0.1; type_then 'SetField { field: "Price3", value: Text("-")' -
    key_then 'Price3: the value entered does not match the format of the field' Return
    shot 37-field-commit
    click 690 850; key_then "$SAVED" ctrl+s
    seen=$(python3 - "${form%.pdf}.edited.pdf" <<'PY' 2>&1 | tail -1
import re, sys, pikepdf
p = pikepdf.open(sys.argv[1])
fields = {str(f.T): f for f in p.Root.AcroForm.Fields}
def shown(name):
    ap = fields[name].get("/AP")
    drawn = re.findall(r"\((.*?)\) Tj", ap.N.read_bytes().decode("latin-1")) if ap is not None else []
    return drawn[0] if drawn else "nothing"
print(" ".join(str(fields[n].get("/V")) for n in ["Price1", "Price2", "Price3", "Total"]),
      shown("Price1"), shown("Price2"), shown("Total"))
PY
)
    keyed=$(said 'Price2: the field.s keystroke script AFNumber_Keystroke refused "7x"')
    committed=$(said 'Price3: the value entered does not match the format of the field')
    if [ "$seen" = '12.5 7 None 19.5 $12.50 $7.00 $19.50' ] && [ "${keyed:-0}" -gt 0 ] \
            && [ "${committed:-0}" -gt 0 ]; then
        verdict 37-field-commit works "saved: $seen; the x refused as typed and the minus refused at the commit, both said"
    else
        verdict 37-field-commit wrong "saved: ${seen:-nothing}; keystroke refusal said ${keyed:-0}, commit refusal said ${committed:-0}: $LOG"
    fi
    # ADR 1604: a toolkit's own control shows a committed value as the field displays it — Table
    # 199's /F applied, $12.50 where the field holds 12.5 — and the field's characters again once
    # it holds the keyboard, so that typing starts from them. `quorra` and the confined window
    # place no control and draw the appearance, which the saved file above already witnesses.
    if [ "$WINDOW" = quorra-gtk ] || [ "$WINDOW" = quorra-qt ]; then
        local shown held
        if [ -z "$BUS" ]; then
            verdict 39-field-shown "not offered" "$NO_BUS"
        else
            wait_for 10 controls_show '$12.50 $7.00 $19.50' Price1 Price2 Total
            shown=$(timeout 20 python3 "$OUT/shown.py" "$APP" Price1 Price2 Total 2>/dev/null)
            wait_for 20 aimed_at Price1 && wait_for 10 controls_show 12.5 Price1
            held=$(timeout 20 python3 "$OUT/shown.py" "$APP" Price1 2>/dev/null)
            if [ "$shown" = '$12.50 $7.00 $19.50' ] && [ "$held" = 12.5 ]; then
                verdict 39-field-shown works "Price1 Price2 Total committed: $shown; Price1 holding the keyboard: $held"
            else
                verdict 39-field-shown wrong "Price1 Price2 Total committed: ${shown:-nothing}; Price1 holding the keyboard: ${held:-nothing}"
            fi
        fi
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# §12.7.5.4's editable combo box commits like a text field, in all four windows (ADR 1617 section
# 5): a value typed into the first box's text and committed by a tab out of it is displayed through
# its /F, and a value its /K refuses in the commit form is refused when Enter commits the second
# box's text and said — each witnessed by the saved file and the window's own line.
combo_commit() {
    local form="$OUT/$WINDOW-combo.pdf" seen committed
    cp "$FIXTURES/drive-combo.pdf" "$form"; rm -f "${form%.pdf}.edited.pdf"
    launch "$form"
    click 690 850
    key_then "$FOCUS_NEXT" Tab; sleep 0.1; type_then 'SetField { field: "Amount", value: Text("12.5")' 12.5
    key_then "$FOCUS_NEXT" Tab; sleep 0.1; type_then 'SetField { field: "Other", value: Text("-")' -
    key_then 'Other: the value entered does not match the format of the field' Return
    shot 45-combo-commit
    click 690 850; key_then "$SAVED" ctrl+s
    seen=$(python3 - "${form%.pdf}.edited.pdf" <<'PY' 2>&1 | tail -1
import re, sys, pikepdf
p = pikepdf.open(sys.argv[1])
fields = {str(f.T): f for f in p.Root.AcroForm.Fields}
ap = fields["Amount"].get("/AP")
drawn = re.findall(r"\((.*?)\) Tj", ap.N.read_bytes().decode("latin-1")) if ap is not None else []
print(fields["Amount"].get("/V"), fields["Other"].get("/V"), drawn[0] if drawn else "nothing")
PY
)
    committed=$(said 'Other: the value entered does not match the format of the field')
    if [ "$seen" = '12.5 None $12.50' ] && [ "${committed:-0}" -gt 0 ]; then
        verdict 45-combo-commit works "saved: $seen; the minus refused when Enter committed the second box, said"
    else
        verdict 45-combo-commit wrong "saved: ${seen:-nothing}; commit refusal said ${committed:-0}: $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# RFC 0008 section 6.3's level, in all four windows (ADR 1616): the scripted total under `--scripts
# off`, `on` and `ask` answered both ways. Two prices are typed and committed by a tab each; the
# saved file is the witness of what the total became, and the window's own lines of what ran. At
# `off` the total stays empty and the window names the script that did not run; at `on` the script
# worker computes it; at `ask` the question is put at the first commit — `quorra` draws its card
# and is answered by Enter or Escape, the two toolkits' is a dialogue whose buttons AT-SPI presses
# (ADR 1540) — and a `yes` computes the total from what was typed, a `no` leaves it empty and says
# so. `quorra-confined` is pinned to `off`: `--scripts on` is said and declined, and nothing runs.
scripts_saved() { # form: the three values the saved file holds, and the total's drawn text
    python3 - "${1%.pdf}.edited.pdf" <<'PY' 2>&1 | tail -1
import re, sys, pikepdf
p = pikepdf.open(sys.argv[1])
fields = {str(f.T): f for f in p.Root.AcroForm.Fields}
ap = fields["Total"].get("/AP")
drawn = re.findall(r"\((.*?)\) Tj", ap.N.read_bytes().decode("latin-1")) if ap is not None else []
print(" ".join(str(fields[n].get("/V")) for n in ["Price1", "Price2", "Total"]),
      drawn[0] if drawn else "nothing")
PY
}
scripts_typed() { # form level: launches at the level, types the first price and tabs out of it
    cp "$FIXTURES/drive-script.pdf" "$1"; rm -f "${1%.pdf}.edited.pdf"
    launch "$1" --scripts "$2"
    click 690 850
    key_then "$FOCUS_NEXT" Tab; sleep 0.1; type_then 'SetField { field: "Price1", value: Text("12.5")' 12.5
    key_then "$FOCUS_NEXT" Tab
}
scripts_second() { # types the second price, tabs out of it and saves
    sleep 0.1; type_then 'SetField { field: "Price2", value: Text("7")' 7
    key_then "$FOCUS_NEXT" Tab
    click 690 850; key_then "$SAVED" ctrl+s
}
scripts_answer() { # step yes|no: answers the ask level's question, or says why it could not
    local word mark
    mark=$(lines)
    if [ "$WINDOW" = quorra ]; then
        if ! wait_for 10 said_since 0 'asking to run scripts'; then
            verdict "$1" wrong "no question: $LOG"; return 1
        fi
        shot "$1-card"
        if [ "$2" = yes ]; then key_then 'answer scripts true' Return; else key_then 'answer scripts false' Escape; fi
        return 0
    fi
    [ "$2" = yes ] && word="Go ahead" || word="Do not"
    if [ -z "$A11Y" ]; then
        verdict "$1" "not offered" "no button of the dialogue can be found: $NO_BUS"
        return 1
    fi
    if ! wait_for 20 pressed "$word"; then
        shot "$1"
        verdict "$1" wrong "no showing \"$word\" button: the question is not up"
        return 1
    fi
    wait_for 10 said_since "$mark" "scripts run until it closes\|none of this document.s scripts runs"
}
scripts_levels() {
    local form="$OUT/$WINDOW-script.pdf" seen
    if [ ! -x "$BIN/pdf-script-worker" ]; then
        verdict 40-scripts-off "not offered" "no $BIN/pdf-script-worker beside the windows — build it with --features engine"
        return
    fi
    if [ "$WINDOW" = quorra-confined ]; then
        scripts_typed "$form" on; scripts_second
        seen=$(scripts_saved "$form")
        if [ "$seen" = '12.5 7 None nothing' ] && [ "$(said 'runs none of a document.s scripts, and that cannot be changed here')" -gt 0 ]; then
            verdict 40-scripts-off works "pinned: --scripts on said and declined; saved $seen"
        else
            verdict 40-scripts-off wrong "saved ${seen:-nothing}; pinned said $(said 'runs none of a document.s scripts'): $LOG"
        fi
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    scripts_typed "$form" off; scripts_second; shot 40-scripts-off
    seen=$(scripts_saved "$form")
    if [ "$seen" = '12.5 7 None nothing' ] \
            && [ "$(said 'Total: the field.s calculate script is not run (RFC 0008, ADR 1579: a script this tier does not run')" -gt 0 ]; then
        verdict 40-scripts-off works "nothing ran and the window said which script: saved $seen"
    else
        verdict 40-scripts-off wrong "saved ${seen:-nothing}; not-run sentence said $(said 'this tier does not run'): $LOG"
    fi
    scripts_typed "$form" on; scripts_second; shot 41-scripts-on
    seen=$(scripts_saved "$form")
    if [ "$seen" = '12.5 7 19.5 $19.50' ]; then
        verdict 41-scripts-on works "the worker computed the total: saved $seen"
    else
        verdict 41-scripts-on wrong "saved ${seen:-nothing}: $LOG"
    fi
    scripts_typed "$form" ask
    if scripts_answer 42-scripts-ask-yes yes; then
        scripts_second; shot 42-scripts-ask-yes
        seen=$(scripts_saved "$form")
        if [ "$seen" = '12.5 7 19.5 $19.50' ] && [ "$(said 'scripts run until it closes')" -gt 0 ]; then
            verdict 42-scripts-ask-yes works "asked once, answered yes, total computed: saved $seen"
        else
            verdict 42-scripts-ask-yes wrong "saved ${seen:-nothing}: $LOG"
        fi
    fi
    scripts_typed "$form" ask
    if scripts_answer 43-scripts-ask-no no; then
        scripts_second; shot 43-scripts-ask-no
        seen=$(scripts_saved "$form")
        if [ "$seen" = '12.5 7 None nothing' ] && [ "$(said 'you declined to run this document.s scripts')" -gt 0 ]; then
            verdict 43-scripts-ask-no works "asked once, answered no, nothing ran and the window said so: saved $seen"
        else
            verdict 43-scripts-ask-no wrong "saved ${seen:-nothing}: $LOG"
        fi
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# What a script may change on the page (ADR 1617): the open action sets a push-button's
# fillColor, and at `on` the page draws the button red — counted on the photograph through the
# alpha channel (trap 115) — where at `off` it stays the grey the file states.
script_painted() {
    local red grey
    launch "$FIXTURES/drive-painted.pdf" --scripts on
    wait_for 10 holds_colour 44-script-fill "#ff0000"
    red=$(coloured "$OUT/shots/$WINDOW/44-script-fill.png" "#ff0000")
    launch "$FIXTURES/drive-painted.pdf" --scripts off
    wait_for 10 holds_colour 44-script-fill-off "#cccccc"
    grey=$(coloured "$OUT/shots/$WINDOW/44-script-fill-off.png" "#ff0000")
    if [ "${red:-0}" -gt 10000 ] && [ "${grey:-1}" -eq 0 ]; then
        verdict 44-script-fill works "fillColor drawn by the script: $red red pixels at on, none at off"
    else
        verdict 44-script-fill wrong "red at on ${red:-?}, at off ${grey:-?}: $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# RFC 0008 section 4.2's `app.alert` and `app.response`, in all four windows (ADR 1628): at
# `--scripts on` the open action's alert is put on the window's card or dialogue with its Yes and
# No and answered Yes; a commit of Who puts the response with its default, answered as it stands;
# and the saved file holds what the script wrote with the answer. The toolkits' buttons are pressed
# through AT-SPI (ADR 1540), `quorra`'s card by its keys. `quorra-confined` is pinned to `off` and
# puts nothing. A runner that refuses the call by name says so, and the step says it is not offered.
# script_title: the title of the window's dialogue that names the document a script asks in.
script_title() {
    local id
    for id in $(xdotool search --pid "$APP" 2>/dev/null); do
        xdotool getwindowname "$id" 2>/dev/null
    done | grep -im1 'a script in'
}
asked_titled() { [ -n "$(script_title)" ]; }
script_asks() {
    local form="$OUT/$WINDOW-asks.pdf" mark seen
    if [ ! -x "$BIN/pdf-script-worker" ]; then
        verdict 46-script-alert "not offered" "no $BIN/pdf-script-worker beside the windows"; return
    fi
    cp "$FIXTURES/drive-asks.pdf" "$form"; rm -f "${form%.pdf}.edited.pdf"
    launch "$form" --scripts on
    if [ "$WINDOW" = quorra-confined ]; then
        if [ "$(said 'its level for scripts is pinned to off')" -gt 0 ] && [ "$(said 'alerts (')" -eq 0 ]; then
            verdict 46-script-alert works "pinned: --scripts on said and declined, and no question put"
        else
            verdict 46-script-alert wrong "pinned said $(said 'pinned to off'), questions put $(said 'alerts ('): $LOG"
        fi
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    wait_for 20 said_since 0 'alerts (Question, No/Yes): Welcome to the drive\|app.alert is not allowed'
    if [ "$(said 'app.alert is not allowed')" -gt 0 ]; then
        verdict 46-script-alert "not offered" "$(grep -m1 -o 'app.alert is not allowed[^"]*' "$LOG")"
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    shot 46-script-alert
    # The dialogue's title names the document; `quorra` draws its card, whose title line is on the
    # photograph, and its put line names the document too.
    local titled=""
    if [ "$WINDOW" = quorra ]; then
        titled=$(grep -m1 -o "a script in \"$WINDOW-asks.pdf\" alerts" "$LOG")
    else
        wait_for 10 asked_titled
        titled=$(script_title)
    fi
    mark=$(lines)
    if [ "$WINDOW" = quorra ]; then
        key_then 'answer script Yes' y
    elif [ -n "$A11Y" ]; then
        wait_for 20 pressed Yes
    fi
    if wait_for 10 said_since "$mark" "you answered the script's alert: Yes" \
            && [[ "$titled" == *"$WINDOW-asks.pdf"* ]]; then
        verdict 46-script-alert works "titled \"$titled\"; $(grep -m1 -o 'a script in .* alerts.*' "$LOG"); answered Yes"
    else
        verdict 46-script-alert wrong "put $(said 'alerts ('), answered $(said "answered the script's alert"): $LOG"
    fi
    click 690 850
    key_then "$FOCUS_NEXT" Tab; sleep 0.1; type_then 'SetField { field: "Who", value: Text("x")' x
    mark=$(lines)
    key_then "$FOCUS_NEXT" Tab
    wait_for 20 said_since "$mark" 'asks for an answer: Who is filling this in?'
    shot 47-script-response
    if [ "$WINDOW" = quorra ]; then
        key_then 'answer script typed' Return
    elif [ -n "$A11Y" ]; then
        wait_for 20 pressed OK
    fi
    wait_for 10 said_since "$mark" "you answered the script's question: \"Ada\""
    click 690 850; key_then "$SAVED" ctrl+s
    seen=$(python3 - "${form%.pdf}.edited.pdf" <<'PY' 2>&1 | tail -1
import sys, pikepdf
p = pikepdf.open(sys.argv[1])
fields = {str(f.T): f for f in p.Root.AcroForm.Fields}
print(fields["Who"].get("/V"), fields["Name"].get("/V"))
PY
)
    if [ "$seen" = 'x Ada' ] && [ "$(said "you answered the script's question: \"Ada\"")" -gt 0 ]; then
        verdict 47-script-response works "the default answered as it stood; the script wrote it: saved $seen"
    else
        verdict 47-script-response wrong "saved ${seen:-nothing}; answered $(said "answered the script's question"): $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# A script's question nobody answers, in all four windows (ADR 1643): the open action's alert
# under a four-second wait, left alone until the window says it was withdrawn; then the dialogue
# is gone — `quorra`'s card takes no key, and the two toolkits' dialogue window has closed. The
# confined window answers every question as it arrives, so it has none to withdraw.
script_withdrawn() {
    local form="$OUT/$WINDOW-withdrawn.pdf" mark
    if [ ! -x "$BIN/pdf-script-worker" ]; then
        verdict 48-script-withdrawn "not offered" "no $BIN/pdf-script-worker beside the windows"; return
    fi
    if [ "$WINDOW" = quorra-confined ]; then
        verdict 48-script-withdrawn "not offered" "pinned to off: no question is put, so none is withdrawn"
        return
    fi
    cp "$FIXTURES/drive-asks.pdf" "$form"; rm -f "${form%.pdf}.edited.pdf"
    PDF_VIEWER_SCRIPT_ANSWER_WAIT_MS=4000 launch "$form" --scripts on
    wait_for 20 said_since 0 'alerts (Question, No/Yes): Welcome to the drive'
    if [ "$WINDOW" != quorra ]; then wait_for 10 asked_titled; fi
    shot 48-script-withdrawn-up
    wait_for 20 said_since 0 'was withdrawn: nobody answered it within 4 s'
    shot 48-script-withdrawn
    local gone=no
    if [ "$WINDOW" = quorra ]; then
        mark=$(lines)
        key y; sleep 0.5
        [ "$(tail -n "+$((mark + 1))" "$LOG" | grep -c "you answered the script's alert")" -eq 0 ] && gone=yes
    else
        wait_for 10 not_asked_titled && gone=yes
    fi
    if [ "$(said 'was withdrawn: nobody answered it within 4 s')" -gt 0 ] && [ "$gone" = yes ]; then
        verdict 48-script-withdrawn works "$(grep -m1 -o 'the question a script in .* was withdrawn' "$LOG"); and the dialogue is down"
    else
        verdict 48-script-withdrawn wrong "withdrawn said $(said 'was withdrawn'), dialogue gone $gone: $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}
not_asked_titled() { [ -z "$(script_title)" ]; }

# `this.pageNum = 2` in an open action, in all four windows (ADR 1643): the window turns to the
# third page, as a person's turn. The confined window is pinned to off, so its script does not run
# and it stays on the first page, which is the pinning's witness.
script_goto() {
    if [ ! -x "$BIN/pdf-script-worker" ]; then
        verdict 49-script-goto "not offered" "no $BIN/pdf-script-worker beside the windows"; return
    fi
    if [ "$WINDOW" = quorra-confined ]; then
        launch "$FIXTURES/drive-goto.pdf" --scripts on
        expect_title 49-script-goto "page 1 of 3"
    else
        launch "$FIXTURES/drive-goto.pdf" --scripts on
        expect_title 49-script-goto "page 3 of 3"
    fi
    shot 49-script-goto
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# `app.setInterval`, `clearInterval` and `setTimeOut` in an open action, in all four windows (ADR
# 1702): the interval turns to the third page and clears itself, and the timeout turns back to the
# first a second later — so the window must reach page 3 and then rest on page 1, which it can only
# do if it ticked for the timers and the interval stopped. The confined window is pinned to off, so
# no timer is set and it stays on the first page throughout.
script_timer() {
    if [ ! -x "$BIN/pdf-script-worker" ]; then
        verdict 60-script-timer "not offered" "no $BIN/pdf-script-worker beside the windows"; return
    fi
    launch "$FIXTURES/drive-timer.pdf" --scripts on
    if [ "$WINDOW" = quorra-confined ]; then
        sleep 2.5
        expect_title 60-script-timer "page 1 of 3"
    elif ! wait_for 10 title_has "page 3 of 3"; then
        verdict 60-script-timer wrong "the interval never reached the third page: $(title); $LOG"
    elif ! wait_for 10 title_has "page 1 of 3"; then
        verdict 60-script-timer wrong "the timeout never turned back to the first page: $(title)"
    else
        sleep 1
        local seen
        seen=$(title)
        if [[ "$seen" == *"page 1 of 3"* ]]; then
            verdict 60-script-timer works "page 3 by the interval, page 1 by the timeout, and still: $seen"
        else
            verdict 60-script-timer wrong "the interval did not stop: $seen"
        fi
    fi
    shot 60-script-timer
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# A timer whose script changes nothing a page draws leaves the page as it was interpreted (ADR
# 1771): drive-timer-quiet.pdf's interval logs twice and then writes a field, and the saved field
# holds what the third run wrote in every window that runs scripts. `quorra` traces every render a
# command asks for as `render ready`, so it also counts none between the first two runs' lines and
# at least one after the third's — the count's control; the confined window, pinned to `off`,
# logs none.
script_timer_quiet() {
    local step=72-script-timer-quiet form="$OUT/$WINDOW-timer-quiet.pdf" seen quiet="not counted" written="not counted"
    if [ ! -x "$BIN/pdf-script-worker" ]; then
        verdict "$step" "not offered" "no $BIN/pdf-script-worker beside the windows"; return
    fi
    cp "$FIXTURES/drive-timer-quiet.pdf" "$form"; rm -f "${form%.pdf}.edited.pdf"
    launch "$form" --scripts on
    if [ "$WINDOW" = quorra-confined ]; then
        sleep 2.5
        if [ "$(said 'tick 1 ran')" -eq 0 ]; then
            verdict "$step" works "pinned to off: no timer's script ran"
        else
            verdict "$step" wrong "a timer ran under off: $LOG"
        fi
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    wait_for 10 said_since 0 'tick 3 ran'
    sleep 1
    if [ "$WINDOW" = quorra ]; then
        quiet=$(sed -n '/tick 1 ran/,/tick 3 ran/p' "$LOG" | grep -c 'render ready')
        written=$(sed -n '/tick 3 ran/,$p' "$LOG" | grep -c 'render ready')
    fi
    click 690 850; key_then "$SAVED" ctrl+s
    seen=$(python3 - "${form%.pdf}.edited.pdf" <<'PY' 2>&1 | tail -1
import sys, pikepdf
p = pikepdf.open(sys.argv[1])
print(str(p.Root.AcroForm.Fields[0].V))
PY
)
    if [ "$seen" = written ] && [ "$(said 'tick 3 ran')" -ge 1 ] \
        && { [ "$WINDOW" != quorra ] || { [ "$quiet" = 0 ] && [ "$written" -ge 1 ]; }; }; then
        verdict "$step" works "three runs logged; renders after the two quiet runs: $quiet, after the writing run: $written; the saved field: $seen"
    else
        verdict "$step" wrong "renders after the two quiet runs: $quiet, after the writing run: $written; the saved field: ${seen:-nothing}: $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# `app.beep(1)` in an open action, in all four windows (ADR 1702): GTK and Qt play their system
# sound and say which of the reference's five was asked for; `quorra`'s toolkit has none, so it says
# none was played — never silence; the confined window runs no script, so it says nothing at all.
script_beep() {
    if [ ! -x "$BIN/pdf-script-worker" ]; then
        verdict 61-script-beep "not offered" "no $BIN/pdf-script-worker beside the windows"; return
    fi
    local wanted
    case "$WINDOW" in
        quorra-gtk) wanted='asked for the warning sound; GDK played its system sound' ;;
        quorra-qt) wanted='asked for the warning sound; Qt played its system sound' ;;
        quorra) wanted='asked for the warning sound, and none was played: this window has no system sound to play' ;;
        *) wanted='' ;;
    esac
    launch "$FIXTURES/drive-beep.pdf" --scripts on
    if [ -z "$wanted" ]; then
        sleep 1.5
        if [ "$(said 'warning sound')" -eq 0 ]; then
            verdict 61-script-beep works "pinned to off: no script ran and no sound was asked for"
        else
            verdict 61-script-beep wrong "a sound was asked for under off: $LOG"
        fi
    elif wait_for 10 said_since 0 "$wanted"; then
        verdict 61-script-beep works "$(grep -m1 -o 'a script in .* (ADR 1702)' "$LOG")"
    else
        verdict 61-script-beep wrong "no line for the sound: $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# Table 197's six pointer and focus events of a text field and Table 198's /O and /C, in all four
# windows (ADR 1752): the cursor enters the field, presses and releases in it, leaves it and presses
# on the page, then the page turns forward and back. Each event's script logs its name and each of
# the field's adds it to Seen, so the log says which ran and the saved /V the order. The toolkits
# place their own entry over the field, so this is the press a toolkit's control took and handed on.
# The confined window is pinned to off: nothing runs and nothing is logged. Before any of that the
# cursor enters a field whose /E only logs, three times: each entry logs, and `quorra`'s trace says
# no render came back ready after them, since nothing the page draws changed (ADR 1771) — where the
# triggered field's six events, which write Seen, are followed by at least one before the save, the
# count's own control. The
# toolkits' traces count a command's events without naming them, so the count is `quorra`'s.
script_triggers() {
    local step
    if [ ! -x "$BIN/pdf-script-worker" ]; then
        for step in 68-script-pointer 69-script-focus 70-script-page; do
            verdict "$step" "not offered" "no $BIN/pdf-script-worker beside the windows"
        done
        return
    fi
    local form="$OUT/$WINDOW-triggers.pdf" mark x y fx fy bx by qx qy seen missing quiet renders
    cp "$FIXTURES/drive-triggers.pdf" "$form"; rm -f "${form%.pdf}.edited.pdf"
    launch "$form" --scripts on
    # Measured on this fixture at Xvfb's 1400x1100; the window's own answer replaces it below. The
    # quiet field is 345 points above the triggered one, which is a third of the page's height.
    case "$WINDOW" in
        quorra-gtk) TRIGGERED="685 750" ;;
        quorra-qt) TRIGGERED="690 772" ;;
        *) TRIGGERED="399 747" ;;
    esac
    QUIET=""
    [ "$WINDOW" != quorra-confined ] && asked TRIGGERED "*" "Triggered"
    [ "$WINDOW" != quorra-confined ] && asked QUIET "*" "Quiet"
    read -r fx fy <<< "$TRIGGERED"
    bx=$fx; by=$((fy - 150))
    read -r x y <<< "$(origin)"
    quiet=0; renders="not counted"; written="not counted"
    if [ -n "$QUIET" ]; then
        read -r qx qy <<< "$QUIET"
        mark=$(lines)
        for _ in 1 2 3; do
            xdotool mousemove $((x + bx)) $((y + by)); sleep 0.3
            xdotool mousemove $((x + qx)) $((y + qy)); sleep 0.5
        done
        wait_for 10 said_since "$mark" 'Q ran, entry 3'
        sleep 0.5
        quiet=$(tail -n "+$((mark + 1))" "$LOG" | grep -c 'logged: Q ran')
        # Every render a pointer message asks for comes back as `render ready` under `events`.
        [ "$WINDOW" = quorra ] && renders=$(tail -n "+$((mark + 1))" "$LOG" \
            | sed -n '/Q ran, entry 1/,$p' | grep -c 'render ready')
    fi
    xdotool mousemove $((x + bx)) $((y + by)); sleep 0.5
    mark=$(lines)
    xdotool mousemove $((x + fx)) $((y + fy)); wait_for 10 said_since "$mark" 'logged: E ran'
    xdotool click 1; wait_for 10 said_since "$mark" 'logged: U ran'
    xdotool mousemove $((x + bx)) $((y + by)); wait_for 10 said_since "$mark" 'logged: X ran'
    xdotool click 1; wait_for 10 said_since "$mark" 'logged: Bl ran'
    sleep 0.5; shot 68-script-pointer
    if [ "$WINDOW" = quorra-confined ]; then
        key Right; key Left
        if [ "$(said 'the script logged')" -eq 0 ]; then
            for step in 68-script-pointer 69-script-focus 70-script-page; do
                verdict "$step" works "pinned to off: no trigger's script ran"
            done
        else
            for step in 68-script-pointer 69-script-focus 70-script-page; do
                verdict "$step" wrong "a script ran under off: $(grep -m1 'the script logged' "$LOG")"
            done
        fi
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    key_then "$SAVED" ctrl+s
    seen=$(python3 - "${form%.pdf}.edited.pdf" <<'PY' 2>&1 | tail -1
import sys, pikepdf
p = pikepdf.open(sys.argv[1])
print(next(str(f.V) for f in p.Root.AcroForm.Fields if str(f.T) == "Seen").strip())
PY
)
    missing=""
    for step in E D U X; do said_since "$mark" "logged: $step ran" || missing="$missing $step"; done
    [ "$WINDOW" = quorra ] && written=$(tail -n "+$((mark + 1))" "$LOG" \
        | sed -n '/logged: E ran/,$p' | grep -c 'render ready')
    if [ -z "$missing" ] && [[ "$seen" == "E D Fo U X Bl" ]] && [ "$quiet" -eq 3 ] \
        && { [ "$WINDOW" != quorra ] || { [ "$renders" = 0 ] && [ "$written" -ge 1 ]; }; }; then
        verdict 68-script-pointer works "/E /D /U /X logged at $fx,$fy ($(grep -c 'the script logged' "$LOG") lines); the saved Seen: $seen; renders after a logging /E entered $quiet times: $renders, after the writing /E: $written"
    else
        verdict 68-script-pointer wrong "at $fx,$fy, not logged:${missing:- none}; the saved Seen: ${seen:-nothing}; renders after a logging /E entered ${quiet:-0} times: $renders, after the writing /E: $written: $LOG"
    fi
    missing=""
    for step in Fo Bl; do said_since "$mark" "logged: $step ran" || missing="$missing $step"; done
    if [ -z "$missing" ] && [[ "$seen" == *"Fo"*"Bl" ]]; then
        verdict 69-script-focus works "/Fo at the press in the field and /Bl at the press beside it; the saved Seen: $seen"
    else
        verdict 69-script-focus wrong "not logged:${missing:- none}; the saved Seen: ${seen:-nothing}: $LOG"
    fi
    mark=$(lines)
    key Right; wait_for 10 said_since "$mark" 'logged: O2 ran'
    key Left; wait_for 10 said_since "$mark" 'logged: O1 ran'
    seen=$(tail -n "+$((mark + 1))" "$LOG" | grep -v '^trace:' | grep -o 'logged: [OC][12] ran' \
        | cut -d' ' -f2 | tr '\n' ' ')
    if [ "$seen" = "C1 O2 C2 O1 " ]; then
        verdict 70-script-page works "a turn forward and back ran, in order: $seen"
    else
        verdict 70-script-page wrong "the turns ran: ${seen:-nothing}: $LOG"
    fi
    shot 70-script-page
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# The keys a script reads and the console it asks of, in the three windows that run scripts (ADR
# 1771): an open action's console.show, clear and hide are each said by name, since every window's
# console is its log; a release in the field with Shift and Control held logs them true, and one
# without logs them false — the control that says the keys are the window's, not a constant.
script_keys() {
    local step=71-script-keys missing="" kx ky x y mark
    if [ ! -x "$BIN/pdf-script-worker" ]; then
        verdict "$step" "not offered" "no $BIN/pdf-script-worker beside the windows"; return
    fi
    if [ "$WINDOW" = quorra-confined ]; then
        verdict "$step" "not offered" "pinned to off: no script runs to read a key or ask a console"; return
    fi
    launch "$FIXTURES/drive-keys.pdf" --scripts on
    wait_for 10 said_since 0 'console to be hidden'
    for asked in shown cleared hidden; do
        [ "$(said "console to be $asked")" -gt 0 ] || missing="$missing $asked"
    done
    case "$WINDOW" in
        quorra-gtk) KEYED="685 750" ;;
        quorra-qt) KEYED="690 772" ;;
        *) KEYED="399 747" ;;
    esac
    asked KEYED "*" "Keyed"
    read -r kx ky <<< "$KEYED"
    read -r x y <<< "$(origin)"
    mark=$(lines)
    xdotool mousemove $((x + kx)) $((y + ky)); sleep 0.5
    # The window has the keyboard first: `quorra` hears a modifier from its own key events.
    xdotool windowfocus --sync "$(main_window)" 2>/dev/null
    xdotool keydown shift keydown ctrl; sleep 0.3
    xdotool click 1; wait_for 10 said_since "$mark" 'U 1 shift'
    xdotool keyup ctrl keyup shift; sleep 0.3
    xdotool click 1; wait_for 10 said_since "$mark" 'U 2 shift'
    shot "$step"
    if [ -z "$missing" ] && said_since "$mark" 'U 1 shift true control true' \
        && said_since "$mark" 'U 2 shift false control false'; then
        verdict "$step" works "console shown, cleared and hidden said by name; a release with Shift and Control held read both true, one without both false"
    else
        verdict "$step" wrong "console requests not said:${missing:- none}; $(grep -o 'U [12] shift [a-z]* control [a-z]*' "$LOG" | tr '\n' ';'): $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# Table 199's /K at a list box's selection, and `event.keyDown`, in the three windows that run
# scripts (ADR 1786): a selection a press made logs keyDown false and one the down arrow made logs
# it true — each control the other's. The toolkits' press lands on a row of their own list, and the
# arrow moves on from it; `quorra`'s press opens its drawn list, the arrow selects its first option
# and a press on the second row picks that one, Beta.
list_arrows() {
    local step=73-list-arrows picked mark
    if [ ! -x "$BIN/pdf-script-worker" ]; then
        verdict "$step" "not offered" "no $BIN/pdf-script-worker beside the windows"; return
    fi
    if [ "$WINDOW" = quorra-confined ]; then
        verdict "$step" "not offered" "pinned to off: no script runs a keystroke"; return
    fi
    launch "$FIXTURES/drive-arrows.pdf" --scripts on
    case "$WINDOW" in
        quorra-gtk) PICKED="556 558" ;;
        quorra-qt) PICKED="555 570" ;;
        *) PICKED="243 533" ;;
    esac
    asked PICKED "*" "Picked"
    # A toolkit's four rows are shorter than the field, so the last of them is at its middle: the press
    # is one row above it, which leaves the arrow a row to go to.
    [ "$WINDOW" != quorra ] && PICKED="${PICKED% *} $((${PICKED#* } - 15))"
    mark=$(lines)
    click $PICKED
    if [ "$WINDOW" != quorra ]; then
        wait_for 10 said_since "$mark" 'keyDown false'
    fi
    key Down; wait_for 10 said_since "$mark" 'keyDown true'
    if [ "$WINDOW" = quorra ]; then
        # The list is drawn under the field, rows of 20.4 from 5 below its edge, and the field is 80
        # points tall on a page that fits the window; it is asked for again, since the line above
        # the page has its row only once there is something to say.
        asked PICKED "*" "Picked"
        click "${PICKED% *}" $((${PICKED#* } + 82)); wait_for 10 said_since "$mark" 'Beta keyDown false'
    fi
    shot "$step"
    picked=$(tail -n "+$((mark + 1))" "$LOG" | grep -o 'K [0-9]* [A-Za-z]* keyDown [a-z]*' | tr '\n' ';')
    if said_since "$mark" ' keyDown true' && said_since "$mark" ' keyDown false' \
        && { [ "$WINDOW" != quorra ] || said_since "$mark" 'Beta keyDown false'; }; then
        verdict "$step" works "the list box's /K ran at a press and at the down arrow: $picked"
    else
        verdict "$step" wrong "the list box's /K lines: ${picked:-none}: $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# Table 199's /K at a combo box's selection, and `event.keyDown`, in the three windows that run
# scripts (ADR 1799): the down arrow in the combo box's list selects the option after the field's
# own and logs keyDown true, once. `quorra`'s press opens its drawn list and the arrow selects there;
# GTK's press opens the drop-down's popover, the arrow moves its list's selection and the drop-down
# takes it at once, and the Enter that closes the list sends nothing more; Qt's press opens the
# combo box's popup, Escape closes it with the keyboard left on the box, and the arrow is the closed
# box's new value (ADR 1786).
combo_arrows() {
    local step=74-combo-arrows picked mark runs
    if [ ! -x "$BIN/pdf-script-worker" ]; then
        verdict "$step" "not offered" "no $BIN/pdf-script-worker beside the windows"; return
    fi
    if [ "$WINDOW" = quorra-confined ]; then
        verdict "$step" "not offered" "pinned to off: no script runs a keystroke"; return
    fi
    launch "$FIXTURES/drive-arrows.pdf" --scripts on
    # Measured from the list box's place and the text field's in drive-keys.pdf, at Xvfb's
    # 1400x1100: the combo box's /Rect centre, (420, 415) in default user space.
    case "$WINDOW" in
        quorra-gtk) DROPPED="795 544" ;;
        quorra-qt) DROPPED="805 555" ;;
        *) DROPPED="543 475" ;;
    esac
    asked DROPPED "combo box" "*"
    mark=$(lines)
    click $DROPPED
    [ "$WINDOW" = quorra-qt ] && key Escape
    key Down; wait_for 10 said_since "$mark" 'C [0-9]* Two keyDown true'
    shot "$step"
    # The Enter that closes GTK's list activates what the arrow already selected.
    [ "$WINDOW" = quorra-gtk ] && key Return
    picked=$(tail -n "+$((mark + 1))" "$LOG" | grep -o 'C [0-9]* [A-Za-z]* keyDown [a-z]*' | tr '\n' ';')
    # A run is its number: `quorra` says each console line twice, once per log it keeps.
    runs=$(tail -n "+$((mark + 1))" "$LOG" | grep -o 'C [0-9]* [A-Za-z]* keyDown' | sort -u | wc -l)
    if said_since "$mark" 'C [0-9]* Two keyDown true' && [ "$runs" -eq 1 ]; then
        verdict "$step" works "the combo box's /K ran once at the down arrow: $picked"
    else
        verdict "$step" wrong "the combo box's /K lines (one expected, Two keyDown true): ${picked:-none}: $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# Table 172's /RC drawn formatted in the popup window, in the three windows that draw one (ADR
# 1642): pure red pixels on the photograph where the note colours two words, and none where the same
# note states /Contents alone — the control that says the red is the run's.
popup_rich() {
    local rich plain
    launch "$FIXTURES/drive-rich-plain.pdf"; sleep 0.5; shot 50-popup-plain
    plain=$(coloured "$OUT/shots/$WINDOW/50-popup-plain.png" "#ff0000")
    launch "$FIXTURES/drive-rich.pdf"; sleep 0.5; shot 50-popup-rich
    rich=$(coloured "$OUT/shots/$WINDOW/50-popup-rich.png" "#ff0000")
    if [ "${rich:-0}" -gt 40 ] && [ "${plain:-1}" -eq 0 ]; then
        verdict 50-popup-rich works "$rich red pixels with /RC, $plain with /Contents alone"
    else
        verdict 50-popup-rich wrong "red pixels: ${rich:-?} with /RC, ${plain:-?} without: $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# The box a colour's pixels fill on a photograph, as "width left": every other pixel turned white
# and the photograph's trim geometry read; nothing of that colour is "0 0".
box_of() { # png colour
    local geometry
    geometry=$(magick "$1" -alpha off -fuzz 6% -fill white +opaque "$2" -format %@ info: 2>/dev/null)
    [[ "$geometry" =~ ^([0-9]+)x[0-9]+\+([0-9]+)\+[0-9]+$ ]] || { echo "0 0"; return; }
    [ "$(coloured "$1" "$2")" -gt 0 ] || { echo "0 0"; return; }
    echo "${BASH_REMATCH[1]} ${BASH_REMATCH[2]}"
}
# rich_width name: how wide the red run of drive-rich-<name>.pdf is drawn in this window.
rich_width() {
    launch "$FIXTURES/drive-rich-$1.pdf"; sleep 0.5; shot "5x-popup-$1"
    box_of "$OUT/shots/$WINDOW/5x-popup-$1.png" "#ff0000" | cut -d' ' -f1
}

# A run set in the face its family names (ADR 1654), in the three windows that draw a popup:
# ten i's in Courier, which advances each six tenths of an em, against the same ten in Helvetica's
# two-ninths — more than twice the width wherever the face is the run's.
popup_face() {
    local wide narrow
    wide=$(rich_width courier); narrow=$(rich_width helvetica)
    if [ "${narrow:-0}" -gt 0 ] && [ "${wide:-0}" -gt $((narrow * 2)) ]; then
        verdict 51-popup-face works "ten i's: $wide px in Courier, $narrow px in Helvetica"
    else
        verdict 51-popup-face wrong "Courier ${wide:-?} px, Helvetica ${narrow:-?} px: $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# A right-to-left paragraph ordered across its runs (ADR 1654): the red word is stored first, so
# it is read first, so it stands to the right of the blue one.
popup_rtl() {
    local red blue
    launch "$FIXTURES/drive-rich-rtl.pdf"; sleep 1; shot 52-popup-rtl
    red=$(box_of "$OUT/shots/$WINDOW/52-popup-rtl.png" "#ff0000")
    blue=$(box_of "$OUT/shots/$WINDOW/52-popup-rtl.png" "#0000ff")
    local red_left=${red#* } blue_width=${blue% *} blue_left=${blue#* }
    if [ "${red% *}" -gt 0 ] && [ "$blue_width" -gt 0 ] && [ $((blue_left + blue_width)) -le "$red_left" ]; then
        verdict 52-popup-rtl works "the first word from x $red_left, the second ending at $((blue_left + blue_width))"
    else
        verdict 52-popup-rtl wrong "red (width left) $red, blue $blue: $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# `letter-spacing` drawn (ADR 1654): HHHH with eight points after each letter against HHHH with
# none — at least three gaps of eight points wider, 32 px at 96 to the inch, wherever it is drawn.
popup_spacing() {
    local spaced plain
    spaced=$(rich_width spaced); plain=$(rich_width unspaced)
    if [ "${plain:-0}" -gt 0 ] && [ "${spaced:-0}" -ge $((plain + 28)) ]; then
        verdict 53-popup-spacing works "HHHH: $spaced px spaced, $plain px not"
    else
        verdict 53-popup-spacing wrong "spaced ${spaced:-?} px, plain ${plain:-?} px: $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# Chapter 27's horizontal scale drawn (ADR 1654): HHHH at 200% against HHHH at its own width.
# `quorra-qt` builds its note format by format and sets `QFont::setStretch` (ADR 1666); Pango states
# no glyph scale per run — its `font_stretch` picks a face, it does not scale one — so `quorra-gtk`
# says so under the note and the step is not offered there.
popup_scale() {
    if [ "$WINDOW" = quorra-gtk ]; then
        verdict 54-popup-scale "not offered" "Pango states no per-run glyph scale; the window says so under the note (ADR 1666)"
        return
    fi
    local scaled plain
    scaled=$(rich_width scaled); plain=$(rich_width unspaced)
    if [ "${plain:-0}" -gt 0 ] && [ $((scaled * 10)) -ge $((plain * 18)) ]; then
        verdict 54-popup-scale works "HHHH: $scaled px at 200%, $plain px at 100%"
    else
        verdict 54-popup-scale wrong "scaled ${scaled:-?} px, plain ${plain:-?} px: $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# The box a colour's pixels fill on a photograph, as "height top"; nothing of that colour is "0 0".
tall_of() { # png colour
    local geometry
    geometry=$(magick "$1" -alpha off -fuzz 6% -fill white +opaque "$2" -format %@ info: 2>/dev/null)
    [[ "$geometry" =~ ^[0-9]+x([0-9]+)\+[0-9]+\+([0-9]+)$ ]] || { echo "0 0"; return; }
    [ "$(coloured "$1" "$2")" -gt 0 ] || { echo "0 0"; return; }
    echo "${BASH_REMATCH[1]} ${BASH_REMATCH[2]}"
}

# Chapter 27's vertical scale drawn (ADR 1666): HHHH at 200% is twice the height of HHHH at its own,
# and no wider. Not offered in `quorra-gtk`, for step 54's reason.
popup_tall() {
    if [ "$WINDOW" = quorra-gtk ]; then
        verdict 55-popup-tall "not offered" "Pango states no per-run glyph scale; the window says so under the note (ADR 1666)"
        return
    fi
    local tall plain wide narrow
    launch "$FIXTURES/drive-rich-tall.pdf"; sleep 0.5; shot 55-popup-tall
    tall=$(tall_of "$OUT/shots/$WINDOW/55-popup-tall.png" "#ff0000" | cut -d' ' -f1)
    wide=$(box_of "$OUT/shots/$WINDOW/55-popup-tall.png" "#ff0000" | cut -d' ' -f1)
    launch "$FIXTURES/drive-rich-unspaced.pdf"; sleep 0.5; shot 55-popup-short
    plain=$(tall_of "$OUT/shots/$WINDOW/55-popup-short.png" "#ff0000" | cut -d' ' -f1)
    narrow=$(box_of "$OUT/shots/$WINDOW/55-popup-short.png" "#ff0000" | cut -d' ' -f1)
    if [ "${plain:-0}" -gt 0 ] && [ $((tall * 10)) -ge $((plain * 18)) ] \
        && [ $((wide * 10)) -le $((narrow * 12)) ]; then
        verdict 55-popup-tall works "HHHH: $tall px tall at 200%, $plain px at 100%; $wide px wide against $narrow"
    else
        verdict 55-popup-tall wrong "tall ${tall:-?} px, plain ${plain:-?} px; wide ${wide:-?}, narrow ${narrow:-?}: $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# A list item's tag at its paragraph's start edge (ADR 1666): in a paragraph read right to left the
# red tag stands to the right of the blue words it numbers.
popup_list_rtl() {
    local red blue
    launch "$FIXTURES/drive-rich-rtl-list.pdf"; sleep 1; shot 56-popup-list-rtl
    red=$(box_of "$OUT/shots/$WINDOW/56-popup-list-rtl.png" "#ff0000")
    blue=$(box_of "$OUT/shots/$WINDOW/56-popup-list-rtl.png" "#0000ff")
    local red_left=${red#* } blue_width=${blue% *} blue_left=${blue#* }
    if [ "${red% *}" -gt 0 ] && [ "$blue_width" -gt 0 ] && [ $((blue_left + blue_width)) -le "$red_left" ]; then
        verdict 56-popup-list-rtl works "the tag from x $red_left, the words ending at $((blue_left + blue_width))"
    else
        verdict 56-popup-list-rtl wrong "tag (width left) $red, words $blue: $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# A tab to its stop (ADR 1666): a right-aligned stop 150 points from the left margin, so the blue H
# after the tab ends 200 px — 150 points at 96 to the inch — right of where the red H before it
# begins, give or take the two letters' side bearings.
popup_tab() {
    local red blue
    launch "$FIXTURES/drive-rich-tab.pdf"; sleep 1; shot 57-popup-tab
    red=$(box_of "$OUT/shots/$WINDOW/57-popup-tab.png" "#ff0000")
    blue=$(box_of "$OUT/shots/$WINDOW/57-popup-tab.png" "#0000ff")
    local red_left=${red#* } blue_width=${blue% *} blue_left=${blue#* }
    local reach=$((blue_left + blue_width - red_left))
    if [ "${red% *}" -gt 0 ] && [ "$blue_width" -gt 0 ] && [ "$reach" -ge 190 ] && [ "$reach" -le 206 ]; then
        verdict 57-popup-tab works "the blue H ends $reach px right of the red H's left edge"
    else
        verdict 57-popup-tab wrong "red (width left) $red, blue $blue, reach $reach px: $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# A tab in a paragraph read right to left reaches leftward to its stop (ADR 1690): an `after` stop
# 100 points from the left margin, so the blue word after the tab ends 133 px — 100 points at 96 to
# the inch — right of where the green H above it begins, give or take the letters' side bearings
# (127 to 129 px measured in the three windows). A stop measured from the right edge instead, which
# is where both toolkits put one in a line read right to left, ended it 305 px from the H in a
# window 400 px wide.
popup_tab_rtl() {
    local green blue
    launch "$FIXTURES/drive-rich-tab-rtl.pdf"; sleep 1; shot 59-popup-tab-rtl
    green=$(box_of "$OUT/shots/$WINDOW/59-popup-tab-rtl.png" "#00ff00")
    blue=$(box_of "$OUT/shots/$WINDOW/59-popup-tab-rtl.png" "#0000ff")
    local green_left=${green#* } blue_width=${blue% *} blue_left=${blue#* }
    local reach=$((blue_left + blue_width - green_left))
    if [ "${green% *}" -gt 0 ] && [ "$blue_width" -gt 0 ] && [ "$reach" -ge 122 ] && [ "$reach" -le 140 ]; then
        verdict 59-popup-tab-rtl works "the blue word ends $reach px right of the green H's left edge"
    else
        verdict 59-popup-tab-rtl wrong "green (width left) $green, blue $blue, reach $reach px: $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# A tab leader drawn in every window (ADR 1722): three paragraphs, each a coloured H, a tab whose
# stop 200 points from the left margin states a leader, and a blue H at the stop. Each leader is in
# its H's colour — the run holding the tab — so that colour reaches from the H across the room to
# within a cycle of the blue H (267 px from the margin at 96 to the inch) and not past it; without a
# leader it would be the H's own 11 px. The right-to-left paragraph's cyan reaches from its word at
# the right edge leftward across the room to its stop, well over the word's own 60 px.
popup_leader() {
    local blue colour box width left seen=""
    launch "$FIXTURES/drive-rich-leader.pdf"; sleep 1; shot 62-popup-leader
    blue=$(box_of "$OUT/shots/$WINDOW/62-popup-leader.png" "#0000ff")
    local blue_left=${blue#* }
    for colour in "#ff0000" "#00ff00" "#ff00ff"; do
        box=$(box_of "$OUT/shots/$WINDOW/62-popup-leader.png" "$colour")
        width=${box% *}; left=${box#* }
        if [ "${blue% *}" -le 0 ] || [ "$width" -lt 220 ] || [ $((left + width)) -gt $((blue_left + 3)) ]; then
            verdict 62-popup-leader wrong "$colour (width left) $box, blue $blue: $LOG"
            kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
            return
        fi
        seen="$seen $colour ${width} px to $((left + width));"
    done
    box=$(box_of "$OUT/shots/$WINDOW/62-popup-leader.png" "#00ffff")
    if [ "${box% *}" -lt 200 ]; then
        verdict 62-popup-leader wrong "right to left: #00ffff (width left) $box: $LOG"
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    verdict 62-popup-leader works "dots, rule and content:$seen the blue H from $blue_left; leftward dots ${box% *} px from ${box#* }"
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# A text note that states no /Popup opens a window of its own (ADR 1723): §12.5.6.4's "when open, it
# shall display a popup window", opened by a script's `popupOpen` and by the file's own Table 175
# /Open, its /RC's red word drawn red; the same note closed draws no red.
note_window() {
    if [ ! -x "$BIN/pdf-script-worker" ]; then
        verdict 63-note-window "not offered" "no $BIN/pdf-script-worker beside the windows"; return
    fi
    local scripted filed closed
    launch "$FIXTURES/drive-note-script.pdf" --scripts on; sleep 1; shot 63-note-window-script
    scripted=$(coloured "$OUT/shots/$WINDOW/63-note-window-script.png" "#ff0000")
    launch "$FIXTURES/drive-note-file.pdf"; sleep 1; shot 63-note-window-file
    filed=$(coloured "$OUT/shots/$WINDOW/63-note-window-file.png" "#ff0000")
    launch "$FIXTURES/drive-note-closed.pdf"; sleep 1; shot 63-note-window-closed
    closed=$(coloured "$OUT/shots/$WINDOW/63-note-window-closed.png" "#ff0000")
    if [ "${scripted:-0}" -gt 40 ] && [ "${filed:-0}" -gt 40 ] && [ "${closed:-1}" -eq 0 ]; then
        verdict 63-note-window works "red pixels: $scripted opened by popupOpen, $filed by /Open, $closed closed"
    else
        verdict 63-note-window wrong "red pixels: ${scripted:-?} by popupOpen, ${filed:-?} by /Open, ${closed:-?} closed: $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# A press at X, Y on an open note window, and *Change* in the box that comes for it (ADR 11354): the
# note's words are then in the box's editor, which has the keyboard. The button is asked for where
# the window publishes it; the measured places are those of the two fixtures below. The keys after
# it go where the keyboard is, never to a window named, as `by_typing` says.
note_changed() { # X Y PHOTO: the box is photographed as PHOTO before its button is pressed
    xdotool windowfocus --sync "$(main_window)" 2>/dev/null
    xdotool mousemove "$1" "$2" click 1
    sleep 1
    case "$WINDOW" in
        quorra-gtk) CHANGE="423 337" ;;
        quorra-qt) CHANGE="415 338" ;;
        *) CHANGE="313 318" ;;
    esac
    asked CHANGE "*" "Change"
    shot "$3"
    click $CHANGE
}
# note_kept: Ctrl and Enter keep the box's words, which is the one edit the box sends.
note_kept() {
    local mark
    mark=$(lines)
    xdotool key --delay 300 ctrl+Return
    wait_for 10 said_since "$mark" 'SetNoteText'
    kept=$(tail -n "+$((mark + 1))" "$LOG" | grep -c 'SetNoteText')
}
# note_contents FORM: the first annotation's /Contents in the file the window saved.
note_contents() {
    python3 - "${1%.pdf}.edited.pdf" <<'PY' 2>&1 | tail -1
import sys, pikepdf
p = pikepdf.open(sys.argv[1])
print(str(p.pages[0].Annots[0].Contents))
PY
}

# A person changes the words of a rich text note (ADRs 1726, 11354): §12.5.6.14's popup "shall be
# used for editing the parent's text", and a press on it puts up the box that stands for it, in which
# the words are read plain. drive-note-file.pdf's open window is drawn from its /RC with a red word,
# so red before the press and none under the box is that box; Home, Right, Right, Left and "|" put the
# "|" after the first letter only where each key moved the caret, and the keeping is one edit however
# much was typed. The saved /Contents is "A| red word.", and the note shows no red once its /RC no
# longer says what it says (ADR 1782).
note_typed() {
    local form="$OUT/$WINDOW-typed.pdf" box tall x y seen shown pressed after kept=0
    cp "$FIXTURES/drive-note-file.pdf" "$form"; rm -f "${form%.pdf}.edited.pdf"
    launch "$form"; sleep 1; shot 64-note-typed
    box=$(box_of "$OUT/shots/$WINDOW/64-note-typed.png" "#ff0000")
    tall=$(tall_of "$OUT/shots/$WINDOW/64-note-typed.png" "#ff0000")
    if [ "${box% *}" -le 0 ]; then
        verdict 64-note-typed wrong "no red word in the note's window to press: $LOG"
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    shown=$(coloured "$OUT/shots/$WINDOW/64-note-typed.png" "#ff0000")
    # The photograph is of the root window, so the press is placed there too: on the red word.
    x=$(( ${box#* } + ${box% *} / 16 + 1 )); y=$(( ${tall#* } + ${tall% *} / 2 ))
    note_changed "$x" "$y" 64-note-typed-pressed
    pressed=$(coloured "$OUT/shots/$WINDOW/64-note-typed-pressed.png" "#ff0000")
    xdotool key --delay 300 Home Right Right Left
    xdotool type --delay 300 '|'; sleep 0.5
    shot 64-note-typed-typing
    note_kept
    key Escape
    shot 64-note-typed-after
    after=$(coloured "$OUT/shots/$WINDOW/64-note-typed-after.png" "#ff0000")
    click 690 850; key_then "$SAVED" ctrl+s
    seen=$(note_contents "$form")
    if [ "$seen" = 'A| red word.' ] && [ "$kept" -eq 1 ] && [ "${shown:-0}" -gt 40 ] \
        && [ "${pressed:-1}" -eq 0 ] && [ "${after:-1}" -eq 0 ]; then
        verdict 64-note-typed works "pressed at $x,$y; red pixels: $shown in the note's window, $pressed under its box, $after once changed; one edit kept; the saved /Contents: $seen"
    else
        verdict 64-note-typed wrong "pressed at $x,$y; red pixels: ${shown:-?} in the note's window, ${pressed:-?} under its box, ${after:-?} once changed; edits kept: $kept; the saved /Contents: ${seen:-nothing}: $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# A caret moved from one end of a note to the other (ADRs 1739, 11354): *Change* in a plain note's box,
# then Home, "A ", End, Left and "!" — so the saved /Contents is "A Plain words!." only where the keys
# moved the caret inside the words rather than standing at their end.
note_caret() {
    local form="$OUT/$WINDOW-caret.pdf" photo paper tall line x y seen kept=0
    cp "$FIXTURES/drive-note-plain.pdf" "$form"; rm -f "${form%.pdf}.edited.pdf"
    launch "$form"; sleep 1; shot 67-note-caret
    photo="$OUT/shots/$WINDOW/67-note-caret.png"
    # The window's text is found on the photograph and pressed near its left end: the window is
    # where the paper (`viewer_host::popup::PAPER`) is, its first line is the band of dark pixels
    # under the yellow bar, and the note's icon beside it, which is paper and yellow too, has none
    # in that band.
    paper=$(magick "$photo" -alpha off -fuzz 2% -fill "#ff0000" -opaque "#fffce6" -fuzz 0 \
        -fill white +opaque "#ff0000" -format %@ info: 2>/dev/null)
    tall=$(tall_of "$photo" "#ffe633")
    if ! [[ "$paper" =~ ^([0-9]+)x[0-9]+\+([0-9]+)\+[0-9]+$ ]] || [ "${tall% *}" -le 0 ]; then
        verdict 67-note-caret wrong "no note window to press in: $LOG"
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    local width=${BASH_REMATCH[1]} left=${BASH_REMATCH[2]} top=$(( ${tall#* } + ${tall% *} + 2 ))
    line=$(magick "$photo" -crop "${width}x16+${left}+${top}" +repage -alpha off -fuzz 40% \
        -fill "#ff0000" -opaque black -fuzz 0 -fill white +opaque "#ff0000" -format %@ info: 2>/dev/null)
    if ! [[ "$line" =~ ^[0-9]+x([0-9]+)\+([0-9]+)\+([0-9]+)$ ]]; then
        verdict 67-note-caret wrong "no text under the note window's bar: $LOG"
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    x=$(( left + BASH_REMATCH[2] + 2 )); y=$(( top + BASH_REMATCH[3] + BASH_REMATCH[1] / 2 ))
    note_changed "$x" "$y" 67-note-caret-pressed
    xdotool key --delay 300 Home; xdotool type --delay 300 'A '
    xdotool key --delay 300 End Left; xdotool type --delay 300 '!'; sleep 0.5
    shot 67-note-caret-typing
    note_kept
    key Escape
    click 690 850; key_then "$SAVED" ctrl+s
    seen=$(note_contents "$form")
    if [ "$seen" = 'A Plain words!.' ] && [ "$kept" -eq 1 ]; then
        verdict 67-note-caret works "pressed at $x,$y; one edit kept; the saved /Contents: $seen"
    else
        verdict 67-note-caret wrong "pressed at $x,$y; edits kept: $kept; the saved /Contents: ${seen:-nothing}: $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# A reply that states no /Popup is a comment in the window of the note it answers (ADR 1727): Table
# 172's "shall not display replies to an annotation individually but together in the form of
# threaded comments". The reply's /RC word is blue in the open note's own window, and the same
# reply draws no blue while that window is closed — it has no window of its own.
reply_threaded() {
    local opened closed
    launch "$FIXTURES/drive-reply-open.pdf"; sleep 1; shot 65-reply-threaded
    opened=$(coloured "$OUT/shots/$WINDOW/65-reply-threaded.png" "#0000ff")
    launch "$FIXTURES/drive-reply-closed.pdf"; sleep 1; shot 65-reply-threaded-closed
    closed=$(coloured "$OUT/shots/$WINDOW/65-reply-threaded-closed.png" "#0000ff")
    if [ "${opened:-0}" -gt 40 ] && [ "${closed:-1}" -eq 0 ]; then
        verdict 65-reply-threaded works "blue pixels: $opened in the open note's window, $closed with it closed"
    else
        verdict 65-reply-threaded wrong "blue pixels: ${opened:-?} open, ${closed:-?} closed: $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# §12.10's position, in all four windows (ADR 1593): measuring on, one press on the geographic map,
# and the window's sentence carries a latitude and a longitude inside the map's own rectangle of
# degrees, six places each; and a press on a projected map whose /GPTS are its base system's degrees
# carries a latitude and a longitude inside that rectangle, 47° N to 48° N and 8° E to 10° E, read
# through the system's plane (ADR 1918).
located() {
    [ -f "$FIXTURES/drive-geographic.pdf" ] || {
        verdict 38-located "not offered" "doc/pdf.js is not checked out"; return; }
    local mark seen projected
    launch "$FIXTURES/drive-geographic.pdf"; mark=$(lines)
    mode_on m "$MEASURING_ON" "$MEASURING_OFF"; click 700 550; shot 38-located
    seen=$(tail -n "+$((mark + 1))" "$LOG" | grep -o 'geospatial.*' | head -1)
    launch "$FIXTURES/drive-projected.pdf"; mark=$(lines)
    mode_on m "$MEASURING_ON" "$MEASURING_OFF"; click 700 550; shot 38-located-projected
    projected=$(tail -n "+$((mark + 1))" "$LOG" | grep -o 'geospatial.*' | head -1)
    if [[ "$seen" =~ —\ (9|1[0-7])\.[0-9]{6}°\ S,\ 1(6[5-9]|7[0-6])\.[0-9]{6}°\ E ]] &&
        [[ "$projected" =~ —\ 4[78]\.[0-9]{6}°\ N,\ ([89]|10)\.[0-9]{6}°\ E ]]; then
        verdict 38-located works "$seen; and the projected map: $projected"
    else
        verdict 38-located wrong "geographic: ${seen:-nothing}; projected: ${projected:-nothing}"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# Table 269's /DCS, in all four windows (ADR 1678): one press on a geographic map of 47° N to 48° N
# and 8° E to 10° E whose display system is UTM zone 32N, and the sentence carries an easting and a
# northing in metres inside the map's own grid rectangle, two places each.
located_displayed() {
    local mark seen
    launch "$FIXTURES/drive-displayed.pdf"; mark=$(lines)
    mode_on m "$MEASURING_ON" "$MEASURING_OFF"; click 700 550; shot 58-located-displayed
    seen=$(tail -n "+$((mark + 1))" "$LOG" | grep -o 'geospatial.*' | head -1)
    if [[ "$seen" =~ in\ the\ map\'s\ own\ way\ of\ stating\ places\ easting\ (4[2-9]|5[0-7])[0-9]{4}\.[0-9]{2}\ Meter,\ northing\ 5(2[0-9]|3[01])[0-9]{4}\.[0-9]{2}\ Meter ]]; then
        verdict 58-located-displayed works "$seen"
    else
        verdict 58-located-displayed wrong "${seen:-nothing}: $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# policy_served: how many times the loopback server has been asked for served/policy.pdf.
policy_served() { grep -c 'GET /policy.pdf' "$SERVED"; }
# §12.8.3.4.4's published policy copy, in all four windows (ADR 1738). At `--submissions=send` a
# signature naming served/policy.pdf has the copy fetched from the loopback server, bound by the
# digest the signer signed, and its magenta page opened beside the document; the same signature
# committing to other octets is fetched and told apart, and nothing opens; at `refuse` the server is
# not asked and the window says so. `quorra-confined` holds one document and opens no copy beside it,
# so it declines at every level (ADR 2076 section 2.6).
signature_policy() {
    local before seen magenta
    if [ "$WINDOW" = quorra-confined ]; then
        before=$(policy_served)
        launch "$FIXTURES/drive-policy.pdf"
        wait_for 15 said_since 0 "was not fetched — this window holds one document"; shot 66-signature-policy
        seen=$(grep -o 'signature policy 2.16.724.1.3.1.1.2.1.9: its document at [^ ]* was not fetched — this window holds one document and opens no copy beside it, so it fetches none, at any level' "$LOG" | head -1)
        if [ -n "$seen" ] && [ "$(policy_served)" -eq "$before" ]; then
            verdict 66-signature-policy works "$seen; and the server was not asked"
        else
            verdict 66-signature-policy wrong "$(grep -m1 'signature policy' "$LOG" || echo "no policy line: $LOG")"
        fi
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    before=$(policy_served)
    launch "$FIXTURES/drive-policy.pdf" --submissions=send
    MARK=0
    address_answered 66-signature-policy 'signature policy' "It is opened beside this document" \
        'GET /policy.pdf' "$before" "$SERVED"
    wait_for 15 holds_colour 66-signature-policy "#ff00ff"
    magenta=$(coloured "$OUT/shots/$WINDOW/66-signature-policy.png" "#ff00ff")
    seen=$(grep -o 'is the document the signer committed to: it hashes to the [A-Z0-9-]* digest they signed over it' "$LOG" | head -1)
    if [ -n "$seen" ] && [ "${magenta:-0}" -gt 10000 ] && [ "$(policy_served)" -eq $((before + 1)) ]; then
        verdict 66-signature-policy works "$seen; $magenta magenta pixels of the copy opened beside"
    else
        verdict 66-signature-policy wrong "${seen:-no binding line}; ${magenta:-?} magenta pixels: $LOG"
    fi
    before=$(policy_served)
    launch "$FIXTURES/drive-policy-altered.pdf" --submissions=send
    MARK=0
    address_answered 66-signature-policy-altered 'signature policy' "does not hash to the" \
        'GET /policy.pdf' "$before" "$SERVED"
    shot 66-signature-policy-altered
    magenta=$(coloured "$OUT/shots/$WINDOW/66-signature-policy-altered.png" "#ff00ff")
    seen=$(grep -o 'does not hash to the [A-Z0-9-]* digest the signer signed over it, so it is not shown as their policy' "$LOG" | head -1)
    if [ -n "$seen" ] && [ "${magenta:-0}" -lt 1000 ] && [ "$(policy_served)" -eq $((before + 1)) ]; then
        verdict 66-signature-policy-altered works "$seen; ${magenta:-0} magenta pixels"
    else
        verdict 66-signature-policy-altered wrong "${seen:-no mismatch line}; ${magenta:-?} magenta pixels: $LOG"
    fi
    before=$(policy_served)
    launch "$FIXTURES/drive-policy.pdf" --submissions=refuse
    wait_for 15 said_since 0 "was not fetched — this reader is set to send nothing"; shot 66-signature-policy-refused
    if [ "$(said 'was not fetched — this reader is set to send nothing')" -gt 0 ] && [ "$(policy_served)" -eq "$before" ]; then
        verdict 66-signature-policy-refused works "said, and the server was not asked"
    else
        verdict 66-signature-policy-refused wrong "$(grep -m1 'signature policy' "$LOG" || echo "no policy line: $LOG")"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# loading_bar (75): a page whose interpretation outlasts `WARN` opens behind a bar (ADR 1811). The
# fixture is this step's own — fifty million `0 g` and a red page-sized fill, 200 MB of content in a
# 195 kB `FlateDecode` stream — so the drive does not depend on a file outside the tree. The window
# says it is reading, its bar is photographed twice a second apart and must have moved (the window
# answered its loop while the page was read; in `quorra` and `quorra-confined` the bar is the title,
# and the confined window's figure is the worker's, relayed across the pipe), and then the page
# arrives red. Last in each window's list, because it is a wait of seconds by construction.
loading_bar() {
    local heavy="$FIXTURES/drive-heavy.pdf" first second launched=$LAUNCHED
    [ -s "$heavy" ] || python3 - "$heavy" <<'PY'
import sys, zlib, pikepdf
from pikepdf import Name, Dictionary
pdf = pikepdf.new()
content = pikepdf.Stream(pdf, zlib.compress(b"0 g\n" * 50_000_000 + b"1 0 0 rg 0 0 612 792 re f\n", 9))
content.Filter = Name.FlateDecode
pdf.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 612, 792],
                                         Contents=pdf.make_indirect(content))))
# Written as it is filtered: a stream saved inflated is past `DIVIDE_FROM`, and a page read in pieces
# is another page than this step's.
pdf.save(sys.argv[1], compress_streams=False, stream_decode_level=pikepdf.StreamDecodeLevel.none)
PY
    # The first frame is the page, and the page is what is late: the step waits for the window.
    LAUNCHED=a_window
    launch "$heavy"
    LAUNCHED=$launched
    if ! wait_for 20 said_since 0 "^note: reading the"; then
        verdict 75-loading-bar wrong "no reading sentence: $(tail -n 2 "$LOG" | tr '\n' ' ')"
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    sleep 0.5
    shot 75-loading-bar
    first=$(title)
    sleep 1
    shot 75-loading-bar-later
    second=$(title)
    local moved
    # Both photographs must be of the wait: a page that arrived between them moved the picture for
    # a reason that is not the bar's.
    if [ "$(said '^note: the page has been read')" -gt 0 ]; then
        verdict 75-loading-bar wrong "the page was read before the bar could be seen to move: $second"
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    if [ "$WINDOW" = quorra ] || [ "$WINDOW" = quorra-confined ]; then
        [ "$first" != "$second" ] && moved=yes
    else
        [ "$(magick compare -metric AE "$OUT/shots/$WINDOW/75-loading-bar.png" \
            "$OUT/shots/$WINDOW/75-loading-bar-later.png" null: 2>&1 | cut -d' ' -f1)" != 0 ] && moved=yes
    fi
    local arrived=""
    wait_for 120 said_since 0 "^note: the page has been read" && wait_for 120 holds_colour 75-loading-bar-page "#ff0000" && arrived=yes
    if [ -z "${moved:-}" ]; then
        verdict 75-loading-bar wrong "the bar did not move in a second: $second"
    elif [ -z "$arrived" ]; then
        verdict 75-loading-bar wrong "the page never arrived: $(grep -m1 '^note: reading' "$LOG")"
    else
        verdict 75-loading-bar works "$(grep -m1 '^note: reading' "$LOG" | cut -c7-); moved, then the page; title: $second"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

confined() {
    [ -x "$BIN/quorra-confined" ] || { verdict 28-confined-refusal "not offered" "no $BIN/quorra-confined"; return; }
    # The worker reads the outline on a thread of its own after the open, and its next answer
    # carries page one's section to the caption (ADR 1553).
    launch "$FIXTURES/drive.pdf"
    expect_title 01-section "page 1 of 3 — Chapter one"
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
    launch "$FIXTURES/drive-coverage.pdf"
    wait_for 120 title_has "drawn on the processor"
    # The title is set when the device refuses, before the processor's page lands off its thread,
    # so the photograph is retaken until the page is on it or a minute has passed: a shot taken in
    # between is blank for a reason that is the clock's, not the window's.
    local seen colours
    wait_for 60 drawn_on_the_shot 28-confined-refusal
    colours=$(magick "$OUT/shots/$WINDOW/28-confined-refusal.png" -unique-colors -format %w info: 2>/dev/null)
    seen=$(title)
    if [ "$(said 'the graphics device refused the frame')" -eq 0 ]; then
        verdict 28-confined-refusal wrong "no refusal on standard error: the device drew it? $seen"
    elif [[ "$seen" != *"drawn on the processor"*"confined" ]]; then
        verdict 28-confined-refusal wrong "said on the terminal only; title: $seen"
    elif [ "${colours:-0}" -le 3 ]; then
        verdict 28-confined-refusal wrong "the page is blank ($colours colours)"
    else
        verdict 28-confined-refusal works "$seen"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# --- step 81: a page that draws for seconds is shown as it is built (ADR 1825) ----------------------
# page_as_built: the drive's own page — red over its top half, then the bottom half filled four
# hundred times with a half-transparent blue slant — opaque ones draw too soon for a page in progress
# to be seen — then a green band over the foot as its very last mark — drawn by
# `viewer_host::Drawing`, which glances at a draw past `GLIMPSE_AFTER`. The window's `frames` trace
# says `shown as it stands` for each picture of the page in flight and `first frame on the screen` only
# for the finished page; the step photographs the window once the first of those is said and the
# second is not, and that photograph must hold the red and no green — the page part-way, in the
# order it is drawn — and then the finished page must hold the green. `quorra` and
# `quorra-confined` draw elsewhere — the device, the worker — and are not offered. The toolkit
# windows are launched with `--cpu`: their device draws a page in one call that nothing can glance
# at, and a page is the drawing thread's only where the device refused it or was predicted slower
# (ADR 2070), which a seed does not predict of this page.
page_as_built() {
    local step=81-page-as-built file="$FIXTURES/drive-slow-draw.pdf" launched=$LAUNCHED traced=$LAUNCH_TRACE
    if [ "$WINDOW" = quorra ] || [ "$WINDOW" = quorra-confined ]; then
        verdict "$step" "not offered" "this window does not draw through viewer_host::Drawing"
        return
    fi
    [ -s "$file" ] || python3 - "$file" <<'PY'
import sys, zlib, pikepdf
from pikepdf import Name, Dictionary
pdf = pikepdf.new()
body = (b"1 0 0 rg 0 396 612 396 re f\nq /Half gs 0 0 1 rg\n"
        + b"0 0 m 612 9 l 612 396 l 0 387 l f\n" * 400 + b"Q 0 1 0 rg 0 0 612 60 re f\n")
content = pikepdf.Stream(pdf, zlib.compress(body, 9))
content.Filter = Name.FlateDecode
pdf.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 612, 792],
                                         Resources=Dictionary(ExtGState=Dictionary(Half=Dictionary(ca=0.5))),
                                         Contents=pdf.make_indirect(content))))
pdf.save(sys.argv[1], compress_streams=False)
PY
    LAUNCHED=a_window
    LAUNCH_TRACE=events,launch,frames
    launch "$file" --cpu
    LAUNCHED=$launched
    LAUNCH_TRACE=$traced
    if ! wait_for 60 said_since 0 "shown as it stands"; then
        verdict "$step" wrong "the page was never shown as it stood: $(grep -m1 -E 'rasterised|first frame' "$LOG")"
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    # The first picture may hold none of the marks yet, so it is photographed until the first is on it.
    wait_for 60 holds_colour "$step-built" "#ff0000"
    local before red green
    before=$(said 'first frame on the screen')
    red=$(coloured "$OUT/shots/$WINDOW/$step-built.png" "#ff0000")
    green=$(coloured "$OUT/shots/$WINDOW/$step-built.png" "#00ff00")
    local arrived=""
    wait_for 120 first_frame && wait_for 30 holds_colour "$step-page" "#00ff00" && arrived=yes
    local shown framed
    shown=$(grep -m1 'shown as it stands' "$LOG" | awk '{print $2}')
    framed=$(grep -m1 'first frame on the screen' "$LOG" | awk '{print $2}')
    if [ "${before:-0}" -gt 0 ]; then
        verdict "$step" wrong "the photograph was taken after the finished page: the draw ended too soon to be seen part-way"
    elif [ "${red:-0}" -le 10000 ] || [ "${green:-0}" -gt 1000 ]; then
        verdict "$step" wrong "part-way, the page held ${red:-0} red and ${green:-0} green pixels"
    elif [ -z "$arrived" ]; then
        verdict "$step" wrong "the finished page never held its last mark"
    else
        verdict "$step" works "shown as it stood at $shown s ($red red, $green green), finished at $framed s"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}
# --- step 82: a zoom shows the last frame scaled to the new extent until its own lands (ADR 1843) ---
# zoom_stand_in: the drive's own page, a red block and a blue one over a body that draws for most
# of a second, zoomed in by Control and the wheel about the window's middle. The window says
# `stands in at` when it shows the page's last frame scaled to the extent the zoom gives it; the
# step photographs it then — before the first part-way picture (`GLIMPSE_AFTER`, 0.5 s) and before
# the frame lands, both of which the log must not yet say — and again once the zoomed frame has
# landed, and the red block must fill the same box on both, to within the scale's blurred edge.
# Before the stand-in the photograph held the block at the old size at the new corner (round 1503).
# `quorra` stands in by its own reprojection (`stale.rs`, ADR 1832) and is not offered.
#
# **The window holds the picture it had for one refresh first** (A657, ADR 2510): the notch's first
# paint says `holds its` — the page's old frame, at the place it was — and `stands in at` follows
# at the first look after the display's period, so the step requires the first sentence before the
# second. And a second document, `zoom_stand_in_lands`, whose frame lands inside the refresh: the
# sentence must not appear there.
zoom_stand_in() {
    if [ "$WINDOW" = quorra ] || [ "$WINDOW" = quorra-confined ]; then
        verdict 82-zoom-stand-in "not offered" "this window stands in by its own reprojection, not viewer_host::stand_in"
        return
    fi
    zoom_stand_in_misses
    zoom_stand_in_lands
}
# zoom_stand_in_misses: the drive's slow page, whose frame misses the refresh.
zoom_stand_in_misses() {
    local step=82-zoom-stand-in file="$FIXTURES/drive-zoom-slow.pdf" traced=$LAUNCH_TRACE mark mid settled
    [ -s "$file" ] || python3 - "$file" <<'PY2'
import sys, zlib, pikepdf
from pikepdf import Name, Dictionary
pdf = pikepdf.new()
body = (b"1 0 0 rg 72 500 200 200 re f\n0 0 1 rg 340 92 200 200 re f\n"
        + b"1 1 1 rg 300 400 1 1 re f\n" * 600_000)
content = pikepdf.Stream(pdf, zlib.compress(body, 9))
content.Filter = Name.FlateDecode
pdf.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 612, 792],
                                         Contents=pdf.make_indirect(content))))
pdf.save(sys.argv[1], compress_streams=False)
PY2
    LAUNCH_TRACE=events,launch,frames
    launch "$file"
    LAUNCH_TRACE=$traced
    local x y w h X Y WIDTH HEIGHT
    eval "$(xdotool getwindowgeometry --shell "$(main_window)" | grep -E '^(X|Y|WIDTH|HEIGHT)=')"
    xdotool mousemove $((X + WIDTH / 2)) $((Y + HEIGHT / 2)); sleep 0.3
    mark=$(lines)
    xdotool keydown ctrl click 4 keyup ctrl
    if ! wait_for 2 said_since "$mark" "stands in at"; then
        verdict "$step" wrong "no stand-in was said after the notch: $(tail -n "+$((mark + 1))" "$LOG" | grep -m1 -E 'rasterised|shown as it stands')"
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    shot "$step-mid"
    # A worker has read the page before it says where it stands, so what is left of it is its drawing, which
    # may be over before the photograph is: what the window said is then judged for the photograph.
    if [ -n "$CONFINED" ]; then
        local stood landed
        stood=$(tail -n "+$((mark + 1))" "$LOG" | grep -m1 -oE 'stands in at [0-9]+x[0-9]+' | grep -oE '[0-9x]+$')
        wait_for 30 said_since "$mark" "page 1 rasterised $stood"
        landed=$(tail -n "+$((mark + 1))" "$LOG" | grep -oE 'page 1 rasterised [0-9]+x[0-9]+' | tail -1 | grep -oE '[0-9]+x[0-9]+$')
        if [ "$stood" = "$landed" ]; then
            verdict "$step" works "the page stood in at $stood, the size its frame then had"
        else
            verdict "$step" wrong "the page stood in at $stood, and its frame is $landed"
        fi
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    if said_since "$mark" "shown as it stands\\|rasterised"; then
        verdict "$step" wrong "the photograph was taken after a part-way picture or the frame had replaced the stand-in"
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    # The old picture was held first: `holds its` is said before `stands in at`.
    local held_at stood_at
    held_at=$(tail -n "+$((mark + 1))" "$LOG" | grep -n -m1 "holds its" | cut -d: -f1)
    stood_at=$(tail -n "+$((mark + 1))" "$LOG" | grep -n -m1 "stands in at" | cut -d: -f1)
    if [ -z "$held_at" ] || [ "$held_at" -ge "$stood_at" ]; then
        verdict "$step" wrong "the old picture was not held before the stand-in: holds its at line ${held_at:-none}, stands in at line $stood_at"
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    wait_for 30 said_since "$mark" "rasterised"
    sleep 0.7
    xdotool key shift; sleep 0.5
    shot "$step-settled"
    mid=$(magick "$OUT/shots/$WINDOW/$step-mid.png" -alpha off -fuzz 6% -fill white +opaque "#ff0000" -format %@ info: 2>/dev/null)
    settled=$(magick "$OUT/shots/$WINDOW/$step-settled.png" -alpha off -fuzz 6% -fill white +opaque "#ff0000" -format %@ info: 2>/dev/null)
    if python3 - "$mid" "$settled" <<'PY2'
import re, sys
boxes = [tuple(map(int, re.match(r"(\d+)x(\d+)\+(\d+)\+(\d+)$", b).groups())) if re.match(r"\d+x\d+\+\d+\+\d+$", b) else None for b in sys.argv[1:]]
sys.exit(0 if None not in boxes and all(abs(a - b) <= 3 for a, b in zip(*boxes)) else 1)
PY2
    then
        verdict "$step" works "the stand-in's red block $mid, the landed frame's $settled, held first (line $held_at before $stood_at)"
    else
        verdict "$step" wrong "the stand-in's red block $mid against the landed frame's $settled"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}
# zoom_stand_in_lands: a page whose frame lands inside the refresh — a red block and a blue one and
# nothing else to draw — zoomed by Control and the wheel about the window's middle. The window holds
# the old picture for one refresh and the zoomed frame replaces it, so `stands in at` must not be
# said after the notch (A657, ADR 2510). A frame that did miss the refresh on a loaded machine is
# the rule working and says the sentence, so a notch is tried again, in and out, up to five times. A
# stand-in said before a refresh had passed is `wrong`. Five notches whose every stand-in came after
# the refresh are a machine that drew no frame inside one, and the step is `not offered` with the
# shortest time a frame took: the window kept the rule, and the hold was not there to be seen.
zoom_stand_in_lands() {
    local step=82-zoom-held file="$FIXTURES/drive-zoom-fast.pdf" traced=$LAUNCH_TRACE mark landed="" tries=0 button took=""
    [ -s "$file" ] || python3 - "$file" <<'PY2'
import sys, zlib, pikepdf
from pikepdf import Name, Dictionary
pdf = pikepdf.new()
body = b"1 0 0 rg 72 500 200 200 re f\n0 0 1 rg 340 92 200 200 re f\n"
content = pikepdf.Stream(pdf, zlib.compress(body, 9))
content.Filter = Name.FlateDecode
pdf.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 612, 792],
                                         Contents=pdf.make_indirect(content))))
pdf.save(sys.argv[1], compress_streams=False)
PY2
    LAUNCH_TRACE=events,launch,frames
    launch "$file"
    LAUNCH_TRACE=$traced
    local X Y WIDTH HEIGHT
    eval "$(xdotool getwindowgeometry --shell "$(main_window)" | grep -E '^(X|Y|WIDTH|HEIGHT)=')"
    xdotool mousemove $((X + WIDTH / 2)) $((Y + HEIGHT / 2)); sleep 0.3
    while [ -z "$landed" ] && [ "$tries" -lt 5 ]; do
        button=$((4 + tries % 2))
        tries=$((tries + 1))
        mark=$(lines)
        xdotool keydown ctrl click "$button" keyup ctrl
        if ! wait_for 10 said_since "$mark" "RenderReady"; then
            verdict "$step" wrong "the zoomed frame never landed: $(tail -n "+$((mark + 1))" "$LOG" | grep -m1 -E 'rasterised|stands in|holds its')"
            kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
            return
        fi
        sleep 0.3
        said_since "$mark" "stands in at" || landed=yes
        # Milliseconds from the notch to its first stand-in and to its frame, as the window timed them.
        took+=$(tail -n "+$((mark + 1))" "$LOG" | awk '
            / Zoom \{/ && !began {began = $2}
            /stands in at/ && began && !stood {stood = $2}
            / RenderReady \{/ && began && !ready {ready = $2}
            END {if (stood && ready) printf "%d %d\\n", (stood - began) * 1000 + 0.5, (ready - began) * 1000 + 0.5}')
    done
    local soonest shortest
    read -r soonest shortest <<< "$(printf '%b' "$took" | awk '
        NR == 1 || $1 < s {s = $1} NR == 1 || $2 < f {f = $2} END {print s + 0, f + 0}')"
    if [ -z "$landed" ] && [ "$soonest" -ge 15 ]; then
        verdict "$step" "not offered" "no frame landed inside a refresh here: the quickest of $tries took $shortest ms, and each stand-in waited for the refresh ($soonest ms at the soonest)"
    elif [ -z "$landed" ]; then
        verdict "$step" wrong "a stand-in was said $soonest ms after a notch, before a refresh had passed: $(tail -n "+$((mark + 1))" "$LOG" | grep -m1 'stands in at')"
    else
        local held=no
        said_since "$mark" "holds its" && held=yes
        verdict "$step" works "no stand-in was said on notch $tries; the old picture was held first: $held"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}
# retained_page: step 82's second half (ADR 1866) — a page that comes back on the screen with no
# frame is shown from the window's retained picture of it until its own frame lands. The drive's own
# two pages, a red block on the first and a blue one on the second, each over a body that draws for
# most of a second, under Table 29's `SinglePage`: page one is drawn, `Right` turns to page two and
# its frame lands, and `Left` turns back, which leaves the viewer holding no pixels for page one.
# The window says `its retained` when it shows the retained picture; the step photographs it then,
# before page one's frame lands, and the red block must already be there, with no blue — before
# this the photograph held page two (`quorra-gtk`, whose pictures stayed up) or the ground
# (`quorra-qt`) — and must fill the box the landed frame gives it, to within the picture's blur.
#
# **The turn back is read on a thread of its own** (ADR 2344), so the key's handler returns at once
# and the window paints the retained picture for as long as the read takes: the sentence is waited
# for under two seconds, and the timeline the step prints — the key's arrival, its command handled,
# the retained picture said, the read taken in, the frame handed over — is the key trace. What spoils
# the photograph is the frame handed to the window (`RenderReady`, under `events`), not the drawing
# thread's `rasterised` line, which comes before the frame is on the screen. In `quorra-gtk` the
# window's own paint record (`PDFVIEWER_ZOOM_PROBE`'s `raster-paint`, ADR 2225) says what was painted
# first after the turn, which no camera's timing moves: page one's retained pixels at the extent of its
# landed frame (ADR 2328).
retained_page() {
    local step=82-retained-page file="$FIXTURES/drive-retained.pdf" traced=$LAUNCH_TRACE mark mid settled blue
    local late painted
    if [ "$WINDOW" = quorra-confined ]; then
        verdict "$step" "not offered" "this window retains pages of its own (ADR 0443), not viewer_host::stand_in::Retained"
        return
    fi
    [ -s "$file" ] || python3 - "$file" <<'PY2'
import sys, zlib, pikepdf
from pikepdf import Name, Dictionary
pdf = pikepdf.new()
for block in (b"1 0 0 rg 72 500 200 200 re f\n", b"0 0 1 rg 340 92 200 200 re f\n"):
    body = block + b"1 1 1 rg 300 400 1 1 re f\n" * 600_000
    content = pikepdf.Stream(pdf, zlib.compress(body, 9))
    content.Filter = Name.FlateDecode
    pdf.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 612, 792],
                                             Contents=pdf.make_indirect(content))))
pdf.save(sys.argv[1], compress_streams=False)
PY2
    if [ "$WINDOW" = quorra ]; then
        verdict "$step" "not offered" "this window retains pages of its own (ADR 0443), not viewer_host::stand_in::Retained"
        turn_off_the_loop "$file"
        return
    fi
    LAUNCH_TRACE=events,launch,frames
    PDFVIEWER_ZOOM_PROBE=1 launch "$file"
    LAUNCH_TRACE=$traced
    wait_for 30 said_since 0 "page 1 retained"
    xdotool windowfocus --sync "$(main_window)" 2>/dev/null
    mark=$(lines)
    xdotool key Right
    # Page two's frame handed to the window, which is after its drawing thread's `rasterised`.
    # A worker hands the frame over with its pixels, so there the one line says both.
    if ! wait_for 30 said_since "$mark" "page 2 rasterised" \
            || { [ -z "$CONFINED" ] && ! wait_for 10 said_since "$mark" "RenderReady"; }; then
        verdict "$step" wrong "page two never landed"
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    sleep 0.3
    mark=$(lines)
    xdotool key Left
    if ! wait_for 2 said_since "$mark" "its retained"; then
        # What the window showed instead, photographed for the record: the other page or the ground.
        shot "$step-mid"
        mid=$(magick "$OUT/shots/$WINDOW/$step-mid.png" -alpha off -fuzz 6% -fill black +opaque "#ff0000" -fill white -opaque "#ff0000" -format '%[fx:int(mean*w*h+0.5)]' info: 2>/dev/null)
        blue=$(magick "$OUT/shots/$WINDOW/$step-mid.png" -alpha off -fuzz 6% -fill black +opaque "#0000ff" -fill white -opaque "#0000ff" -format '%[fx:int(mean*w*h+0.5)]' info: 2>/dev/null)
        verdict "$step" wrong "no retained picture was said after the turn back; the window held ${mid:-?} red and ${blue:-?} blue pixels: $(tail -n "+$((mark + 1))" "$LOG" | grep -m1 -E 'rasterised|stands in')"
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    shot "$step-mid"
    late=""
    said_since "$mark" "RenderReady\\|shown as it stands" && late=yes
    if [ -n "$late" ] && [ "$WINDOW" != quorra-gtk ]; then
        verdict "$step" wrong "the photograph was taken after page one's frame or a part-way picture had replaced the retained one"
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    wait_for 30 said_since "$mark" "page 1 rasterised"
    sleep 0.7
    xdotool key shift; sleep 0.5
    shot "$step-settled"
    [ "$WINDOW" = quorra-gtk ] && painted=$(retained_paint "$mark")
    echo "drive-windows: $WINDOW: $step's key trace: $(turn_timeline "$mark")" >&2
    mid=$(magick "$OUT/shots/$WINDOW/$step-mid.png" -alpha off -fuzz 6% -fill white +opaque "#ff0000" -format %@ info: 2>/dev/null)
    blue=$(magick "$OUT/shots/$WINDOW/$step-mid.png" -alpha off -fuzz 6% -fill black +opaque "#0000ff" -fill white -opaque "#0000ff" -format '%[fx:int(mean*w*h+0.5)]' info: 2>/dev/null)
    settled=$(magick "$OUT/shots/$WINDOW/$step-settled.png" -alpha off -fuzz 6% -fill white +opaque "#ff0000" -format %@ info: 2>/dev/null)
    if [ "$WINDOW" = quorra-gtk ] && [ "${painted%% *}" != retained ]; then
        verdict "$step" wrong "the window's first paint of page one after the turn was not its retained picture: $painted"
    elif [ "${blue:-1}" != 0 ]; then
        verdict "$step" wrong "the photograph after the turn back held ${blue:-?} pixels of page two's blue"
    elif python3 - "$mid" "$settled" <<'PY2'
import re, sys
boxes = [tuple(map(int, re.match(r"(\d+)x(\d+)\+(\d+)\+(\d+)$", b).groups())) if re.match(r"\d+x\d+\+\d+\+\d+$", b) else None for b in sys.argv[1:]]
sys.exit(0 if None not in boxes and all(abs(a - b) <= 4 for a, b in zip(*boxes)) else 1)
PY2
    then
        verdict "$step" works "the retained picture's red block $mid, the landed frame's $settled${painted:+; painted first: $painted}${late:+ (photographed after the frame landed)}"
    else
        verdict "$step" wrong "the retained picture's red block $mid against the landed frame's $settled"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}
# turn_off_the_loop FILE: step 82's turn in `quorra` (ADR 2360). The retained page's fixture, whose
# pages each read for most of a second: `Right` to page two and its frame, then `Left` back to page
# one, whose read is handed off the event loop's thread, so the key's command is handled at once and
# the loop goes on answering while the page is read. The verdict: the command handled inside the
# toolkit windows' 2 s, the read said taken in off the event-loop thread, the frame after it, and the
# settled photograph page one's red block with none of page two's blue. The key trace is printed as
# the toolkit windows' is. HEAD read the page inside the key's handler and said no such read.
turn_off_the_loop() {
    local step=82-turn-off-the-loop file=$1 traced=$LAUNCH_TRACE mark timeline handled red blue
    LAUNCH_TRACE=events,launch,frames
    launch "$file"
    LAUNCH_TRACE=$traced
    wait_for 30 said_since 0 "launch path, process start to first present"
    xdotool windowfocus --sync "$(main_window)" 2>/dev/null
    mark=$(lines)
    xdotool key Right
    if ! wait_for 30 said_since "$mark" "render ready"; then
        verdict "$step" wrong "page two never landed"
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    sleep 0.3
    mark=$(lines)
    xdotool key Left
    wait_for 30 said_since "$mark" "read off the event-loop thread in"
    wait_for 30 said_since "$mark" "render ready"
    sleep 0.7
    xdotool key shift; sleep 0.5
    shot "$step-settled"
    timeline=$(turn_timeline "$mark")
    echo "drive-windows: $WINDOW: $step's key trace: $timeline" >&2
    handled=$(printf '%s\n' "$timeline" | grep -oE 'handled at [0-9.]+ s \([+-][0-9.]+ s\)' | grep -oE '\([+-][0-9.]+' | tr -d '(+')
    red=$(magick "$OUT/shots/$WINDOW/$step-settled.png" -alpha off -fuzz 6% -fill black +opaque "#ff0000" -fill white -opaque "#ff0000" -format '%[fx:int(mean*w*h+0.5)]' info: 2>/dev/null)
    blue=$(magick "$OUT/shots/$WINDOW/$step-settled.png" -alpha off -fuzz 6% -fill black +opaque "#0000ff" -fill white -opaque "#0000ff" -format '%[fx:int(mean*w*h+0.5)]' info: 2>/dev/null)
    if [ -z "$handled" ] || ! awk -v s="$handled" 'BEGIN { exit !(s < 2) }'; then
        verdict "$step" wrong "the key's command was not handled inside 2 s of the key: $timeline"
    elif ! said_since "$mark" "read off the event-loop thread in"; then
        verdict "$step" wrong "page one was not read off the event-loop thread: $timeline"
    elif [ "${blue:-1}" != 0 ] || [ "${red:-0}" -lt 1000 ]; then
        verdict "$step" wrong "the settled picture held ${red:-?} red and ${blue:-?} blue pixels: $timeline"
    else
        verdict "$step" works "$timeline; settled on $red red pixels and no blue"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}
# turn_timeline N: the seconds, on the window's trace clock and after the key, of a turn's moments
# after line N — the key's arrival, its command handled, the retained picture said, the read taken in
# off the toolkit thread, and the frame handed over — each the first line of its kind (ADR 2344);
# `quorra`'s command is `go to …`, its read is off the event loop's thread and its frame is told the
# core as `render ready` (ADR 2360).
turn_timeline() {
    tail -n "+$(($1 + 1))" "$LOG" 2>/dev/null | python3 -c '
import re, sys
kinds = [("key", r"key \w+ arrives"), ("handled", r"(GoTo\(|go to ).*-> \d+ event"),
         ("retained", r"its retained"), ("read", r"read off the (toolkit|event-loop) thread in"),
         ("frame", r"RenderReady|render ready")]
seen = {}
for line in sys.stdin:
    match = re.match(r"trace: +([0-9.]+) (.*)", line)
    if not match:
        continue
    for name, pattern in kinds:
        if name not in seen and re.search(pattern, match.group(2)):
            seen[name] = float(match.group(1))
key = seen.get("key")
print(", ".join("%s %s" % (name, ("at %.3f s" % seen[name]) + (" (%+.3f s)" % (seen[name] - key) if key is not None else ""))
                if name in seen else "%s -" % name for name, _ in kinds))'
}
# retained_paint N: in `quorra-gtk`, the first paint record of page one after line N, as "retained
# WxH at EXTENT" where its pixels are not its frame's and its extent is the extent page one's frame is
# then painted at, and "frame …", "none" or "other …" otherwise.
retained_paint() {
    tail -n "+$(($1 + 1))" "$LOG" 2>/dev/null | grep -o 'zoom-record {.*"kind":"raster-paint".*' | python3 -c '
import json, sys
paints = [json.loads(line.split(" ", 1)[1]) for line in sys.stdin if line.strip()]
paints = [p for p in paints if p.get("page") == 0]
if not paints:
    print("none")
    sys.exit()
first = paints[0]
pixels = (first["width"], first["height"])
extent = (first["extent_width"], first["extent_height"])
shape = "%dx%d at %dx%d" % (pixels + extent)
frames = [(p["width"], p["height"]) for p in paints if p.get("native_completed")]
if first.get("native_completed"):
    print("frame " + shape)
elif frames and extent == frames[0] and pixels != frames[0]:
    print("retained " + shape)
else:
    print("other " + shape)'
}
# zoomed_window: step 82's third part (ADRs 1930, 1994) — a page zoomed until its largest window, the
# viewport and a quarter of it on every side, is part of it and leaves out an eighth of its commands
# or half its pixels is drawn as the window shows it and not whole. The drive's own page: a red block
# of 60 points at its middle and a body of 2 400 000 fills at its foot, which no window about the
# middle reaches, so the window is cheap and the page is not, and it is drawn as its window at the
# first notch whose window is less than the page. Zoomed in by `=` about the window's middle, each
# notch waited for until its frame or its window lands, until a notch says `window … rasterised`:
# the window must be less than the page it is of, and the photograph taken then must hold the red
# block at the size the magnification gives it, 60 points of that page. HEAD's windows draw every such page whole and never say a window (the
# control). `quorra-confined` is judged as the toolkits: the page's list is larger than its pixels, so
# it crosses as pixels, and its worker draws the window where the toolkits' rule holds and says so in
# the frame, which the window prints as `crossed as the window shows it` (ADR 2016). `quorra` draws a
# window-sized frame and is not offered.
# zoom_framed N: whether a zoom has gone to the confined worker since line N and a frame crossed
# after it.
zoom_framed() {
    local from
    from=$(tail -n "+$(($1 + 1))" "$LOG" | grep -n -- '-> Zoom' | tail -1 | cut -d: -f1)
    [ -n "$from" ] && tail -n "+$(($1 + from))" "$LOG" | grep -q "frame: [0-9]* page"
}
zoomed_window() {
    local step=82-zoomed-window file="$FIXTURES/drive-band.pdf" traced=$LAUNCH_TRACE mark first notch box whole of
    local landed='window [0-9]*x[0-9]* at [0-9]*,[0-9]* rasterised' asked='asked as the window shows it'
    if [ "$WINDOW" = quorra ]; then
        verdict "$step" "not offered" "this window draws a window-sized frame, not a page raster"
        return
    fi
    if [ "$WINDOW" = quorra-confined ] || [ -n "$CONFINED" ]; then
        landed='crossed as the window shows it, [0-9]*x[0-9]* at [0-9]*,[0-9]*'
        asked='crossed as the window shows it'
    fi
    [ -s "$file" ] || python3 - "$file" <<'PY2'
import sys, zlib, pikepdf
from pikepdf import Name, Dictionary
pdf = pikepdf.new()
body = (b"1 0 0 rg 276 366 60 60 re f\n"
        + b"0.9 0.9 0.9 rg 300 40 1 1 re f\n" * 2_400_000)
content = pikepdf.Stream(pdf, zlib.compress(body, 9))
content.Filter = Name.FlateDecode
pdf.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 612, 792],
                                         Contents=pdf.make_indirect(content))))
pdf.save(sys.argv[1], compress_streams=False)
PY2
    LAUNCH_TRACE=events,launch,frames
    launch "$file"
    LAUNCH_TRACE=$traced
    local X Y WIDTH HEIGHT
    eval "$(xdotool getwindowgeometry --shell "$(main_window)" | grep -E '^(X|Y|WIDTH|HEIGHT)=')"
    xdotool mousemove $((X + WIDTH / 2)) $((Y + HEIGHT / 2)); sleep 0.3
    # With no window manager the confined window takes the keyboard only when given it, as
    # `zoom_past` gives it.
    [ "$WINDOW" = quorra-confined ] && xdotool windowfocus --sync "$(main_window)" 2>/dev/null
    first=$(lines)
    for notch in 1 2 3 4 5 6 7 8; do
        mark=$(lines)
        xdotool key equal
        if [ "$WINDOW" = quorra-confined ]; then
            # Its frame follows the notch's command; a notch held while the worker drew the last
            # is sent when it is free (ADR 1827), so the frame after it is waited for.
            wait_for 60 zoom_framed "$mark"
        else
            wait_for 30 said_since "$mark" "rasterised\\|crossed as the window shows it"
        fi
        said_since "$mark" "$landed" && break
        sleep 0.5
    done
    if ! said_since "$mark" "$landed"; then
        verdict "$step" wrong "no window was drawn after $notch notches: $(tail -n "+$((first + 1))" "$LOG" | grep -oE 'rasterised [0-9]+x[0-9]+|frame: [0-9]+ page.*' | tail -1)"
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    sleep 0.7
    xdotool key shift; sleep 0.5
    shot "$step"
    of=$(tail -n "+$((mark + 1))" "$LOG" | grep -m1 -oE "$asked, [0-9]+x[0-9]+ at [0-9]+,[0-9]+ of [0-9]+x[0-9]+")
    whole=$(tail -n "+$((first + 1))" "$LOG" | grep -oE 'page 1 rasterised [0-9]+x[0-9]+' | grep -oE '[0-9]+x[0-9]+$' | tail -1)
    box=$(magick "$OUT/shots/$WINDOW/$step.png" -alpha off -fuzz 6% -fill white +opaque "#ff0000" -format %@ info: 2>/dev/null)
    if python3 - "$of" "${whole:-0x0}" "$box" <<'PY2'
import re, sys
of, whole, box = sys.argv[1:]
m = re.search(r"(\d+)x(\d+) at \d+,\d+ of (\d+)x(\d+)$", of)
b = re.match(r"(\d+)x(\d+)\+\d+\+\d+$", box)
w = re.match(r"(\d+)x(\d+)$", whole)
if not (m and b and w):
    sys.exit(1)
window_w, window_h, page_w, page_h = map(int, m.groups())
side = 60 * page_h / 792
part_of_it = window_w * window_h < page_w * page_h
sys.exit(0 if part_of_it and all(abs(int(v) - side) <= 2 for v in b.groups()) else 1)
PY2
    then
        verdict "$step" works "a window drawn at notch $notch ($of), the page last drawn whole at ${whole:-none}; its red block $box"
    else
        verdict "$step" wrong "at notch $notch: ${of:-no window asked}, the page last drawn whole at ${whole:-none}, the red block ${box:-not found}"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}
# zoom_past_the_bound: step 82's fourth part (ADR 1892) — a page zoomed until its whole raster
# would be past `viewer_core::MAX_PIXELS` is drawn as the window shows it and not refused, and a
# refusal is said once for the view it is about rather than at every command that settles. The
# drive's own A1 page: white, a red square of 200 points at its middle and a black bar one point
# wide down the square's middle. Eighteen `=` notches 300 ms apart about the window's middle take it
# past the bound in Xvfb's window (fifteen cross it); then the pointer is moved twenty times across
# the window, which is what the owner's endless refusals followed. A toolkit window must say
# `window … rasterised`, the confined one must have handed its worker the eighteen notches and drawn
# a frame after them (its device draws the marks at the window's size, ADR 1944), and each,
# photographed then, must show the bar sharp — tens of pixels wide, where the retained picture
# standing in for a refused page shows it a pixel wide or not at all — and say no refusal. A window
# that refuses says it once for each view it is about (ADR 1892 §2.4) — never twice at one size, and
# never at a pointer move. What is counted is the window's own sentence, never the events trace's
# echo of the event it said it from (ADR 1921).
# `zoom_past_the_bound_heavy` is the same zoom on `HEAVY_FILE`, with the picture not judged.
zoom_past_the_bound() { zoom_past "$FIXTURES/drive-a1.pdf" 82-zoom-past-the-bound judged; }
zoom_past_the_bound_heavy() { zoom_past "$HEAVY_FILE" 82-zoom-past-the-bound-heavy counted; }
# zoom_past_the_bound_uncrossable: the same zoom, on the same page with §8.7.4.5.2's Type 1 shading
# in its bottom-left corner — a function of position, which the confined wire carries as no marks at
# all (`Uncodable::DeferredColours`), so past the bound the confined window was refused the page
# where the toolkit windows draw it. Its worker now draws the window and sends that (ADR 1986), and
# the step is judged as the plain page is: the bar sharp in the middle, and no refusal.
zoom_past_the_bound_uncrossable() {
    local file="$FIXTURES/drive-a1-shaded.pdf"
    [ -s "$file" ] || python3 - "$file" <<'PY2'
import sys, pikepdf
from pikepdf import Name, Dictionary, Array
pdf = pikepdf.new()
body = (b"1 0 0 rg 742 1092 200 200 re f\n0 0 0 rg 841.5 1092 1 200 re f\n"
        b"q 0 0 400 400 re W n /Sh0 sh Q\n")
function = pikepdf.Stream(pdf, b"{ pop dup 0 }")
function.FunctionType = 4
function.Domain = Array([0, 1, 0, 1])
function.Range = Array([0, 1, 0, 1, 0, 1])
shading = Dictionary(ShadingType=1, ColorSpace=Name.DeviceRGB, Domain=Array([0, 1, 0, 1]),
                     Matrix=Array([400, 0, 0, 400, 0, 0]), Function=pdf.make_indirect(function))
content = pikepdf.Stream(pdf, body)
pdf.pages.append(pikepdf.Page(Dictionary(
    Type=Name.Page, MediaBox=[0, 0, 1684, 2384], Contents=pdf.make_indirect(content),
    Resources=Dictionary(Shading=Dictionary(Sh0=pdf.make_indirect(shading))))))
pdf.save(sys.argv[1])
PY2
    zoom_past "$file" 82-zoom-past-the-bound-uncrossable judged
}
# zoomed_window_processor: step 82's fifth part (ADR 2026) — `quorra-confined --cpu`, whose pages'
# marks cross the pipe and are drawn on this side's processor, draws a page *under* the bound as the
# window shows it where the toolkit windows' rule holds, and not only past the bound. The drive's own
# A1 page (the fourth part's), whose few marks cross at every notch, zoomed by `=` about the window's
# middle, each notch's frame waited for and then its drawing, until the processor says `window …
# rasterised …, of W×H`: that page must be under `MAX_PIXELS` (2^28), the window less than it, and
# the photograph taken then must hold the red square at the size the magnification gives it, 200
# points of the page's 2 384. HEAD's processor screen windows a page only past the bound, so its
# first window is of a page past it (the control). The toolkit windows' processor is the third part.
zoomed_window_processor() {
    local step=82-zoomed-window-processor file="$FIXTURES/drive-a1.pdf" traced=$LAUNCH_TRACE
    local landed='window [0-9]*x[0-9]* at [0-9]*,[0-9]* rasterised in .*, of [0-9]*x[0-9]*'
    local mark first notch of box X Y WIDTH HEIGHT
    if [ "$WINDOW" != quorra-confined ]; then
        verdict "$step" "not offered" "the toolkit windows' processor is step 82's third part"
        return
    fi
    a1_page "$file"
    LAUNCH_TRACE=events,launch,frames
    launch "$file" --cpu
    LAUNCH_TRACE=$traced
    eval "$(xdotool getwindowgeometry --shell "$(main_window)" | grep -E '^(X|Y|WIDTH|HEIGHT)=')"
    xdotool mousemove $((X + WIDTH / 2)) $((Y + HEIGHT / 2)); sleep 0.3
    xdotool windowfocus --sync "$(main_window)" 2>/dev/null
    first=$(lines)
    for notch in $(seq 18); do
        mark=$(lines)
        xdotool key equal
        # The notch's frame follows its command (ADR 1827), and the processor draws after the frame:
        # the page whole, or the window, each said in the toolkit windows' words.
        wait_for 60 zoom_framed "$mark"
        wait_for 30 said_since "$mark" "page 1 rasterised\\|page 1 window"
        said_since "$first" "$landed" && break
        sleep 0.5
    done
    of=$(tail -n "+$((first + 1))" "$LOG" | grep -m1 -oE "window [0-9]+x[0-9]+ at [0-9]+,[0-9]+ rasterised in .*, of [0-9]+x[0-9]+$")
    if [ -z "$of" ]; then
        verdict "$step" wrong "no window was drawn after $notch notches"
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    sleep 0.7
    xdotool key shift; sleep 0.5
    shot "$step"
    box=$(magick "$OUT/shots/$WINDOW/$step.png" -alpha off -fuzz 6% -fill white +opaque "#ff0000" -format %@ info: 2>/dev/null)
    if python3 - "$of" "$box" <<'PY2'
import re, sys
of, box = sys.argv[1:]
m = re.match(r"window (\d+)x(\d+) at .*, of (\d+)x(\d+)$", of)
b = re.match(r"(\d+)x(\d+)\+\d+\+\d+$", box)
if not (m and b):
    sys.exit(1)
window_w, window_h, page_w, page_h = map(int, m.groups())
side = 200 * page_h / 2384
under = page_w * page_h <= 1 << 28
part_of_it = window_w * window_h < page_w * page_h
sys.exit(0 if under and part_of_it and all(abs(int(v) - side) <= 2 for v in b.groups()) else 1)
PY2
    then
        verdict "$step" works "at notch $notch the processor drew a $of, under the bound; its red square $box"
    else
        verdict "$step" wrong "at notch $notch: $of, the red square ${box:-not found}"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}
# media_asked STEP FILE WHAT: clicks the middle of FILE's page, whose one annotation is a clip's, at the
# default level: the window asks before it plays the clip or hands it on (`--media-files=ask`, ADR
# 3201), having done neither, and answered no it says so of WHAT, the clip as the file names it.
media_asked() {
    local step=$1 file=$2 what=$3 done='\(hands a media clip\|plays a sound\)'
    local declined="$done.*$what.*\\(declined\\|not played\\): you answered"
    link_clicked "$step" "$file" || return
    if said_since "$MARK" "$done"; then
        verdict "$step" wrong "acted before the question was answered: $(tail -n "+$((MARK + 1))" "$LOG" | grep -m1 "$done")"
    elif link_answer "$step" no "$declined"; then
        verdict "$step" works "asked, answered no: $(tail -n "+$((MARK + 1))" "$LOG" | grep -m1 -o "$declined.*")"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}
# rendition_click: a click on §12.5.6.18's screen annotation reaches its §12.6.4.14 rendition, and the
# window is given the clip as `Event::Media` — the confined window from its worker, which judges
# the clip (ADR 1987), and the other three from their own viewer, through the same
# `viewer_host::handed_media` (ADR 2045). The drive's own page: one screen annotation over the whole
# of it, playing a clip named by a URL, so a click at the window's middle is on it at any arrangement
# and no file is written for the hand-off.
rendition_click() {
    local step=89-rendition-click file="$FIXTURES/drive-rendition.pdf"
    [ -s "$file" ] || python3 - "$file" <<'PY2'
import sys, pikepdf
from pikepdf import Name, Dictionary, Array, String
pdf = pikepdf.new()
pdf.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 612, 792],
                                         Contents=pdf.make_indirect(pikepdf.Stream(pdf, b"")))))
page = pdf.pages[0]
screen = pdf.make_indirect(Dictionary(Type=Name.Annot, Subtype=Name.Screen,
                                      Rect=Array([0, 0, 612, 792]), P=page.obj, F=4))
clip = Dictionary(Type=Name.MediaClip, S=Name.MCD, CT=String("video/mp4"),
                  D=Dictionary(Type=Name.Filespec, FS=Name.URL,
                               F=String("https://example.org/clip.mp4")))
rendition = Dictionary(Type=Name.Rendition, S=Name.MR, C=clip)
screen.A = Dictionary(S=Name.Rendition, OP=0, AN=screen, R=rendition)
page.obj.Annots = Array([screen])
pdf.save(sys.argv[1])
PY2
    media_asked "$step" "$file" 'https://example.org/clip.mp4'
}
# movie_click: a click on §12.5.6.17's movie annotation hands its movie over as `Event::Media`, through
# the hand-off a rendition's clip uses and the same `viewer_host::handed_media` sentence (ADR 2382) —
# the confined window from its worker, the other three from their own viewer. The drive's own page:
# one movie annotation over the whole of it, its Table 306 `/F` a URL, so a click at the window's
# middle is on it at any arrangement and no file is written for the hand-off.
movie_click() {
    local step=89-movie-click file="$FIXTURES/drive-movie.pdf"
    [ -s "$file" ] || python3 - "$file" <<'PY2'
import sys, pikepdf
from pikepdf import Name, Dictionary, Array, String
pdf = pikepdf.new()
pdf.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 612, 792],
                                         Contents=pdf.make_indirect(pikepdf.Stream(pdf, b"")))))
page = pdf.pages[0]
movie = pdf.make_indirect(Dictionary(Type=Name.Annot, Subtype=Name.Movie,
                                     Rect=Array([0, 0, 612, 792]), P=page.obj, F=4,
                                     T=String("drive"),
                                     Movie=Dictionary(F=Dictionary(Type=Name.Filespec, FS=Name.URL,
                                                                   F=String("https://example.org/movie.mov")))))
page.obj.Annots = Array([movie])
pdf.save(sys.argv[1])
PY2
    media_asked "$step" "$file" 'https://example.org/movie.mov'
}
# sound_click: a click on §12.5.6.16's sound annotation whose sound object holds its own samples hands
# them over as a RIFF WAVE file this program wrote (ADR 2398) — eight µ-law codes, so the file is the
# 58-byte non-PCM header and the codes unchanged, 66 bytes — through the same `viewer_host::handed_media`
# sentence, the confined window's from its worker. One annotation over the whole page, as the movie's.
sound_click() {
    local step=89-sound-click file="$FIXTURES/drive-sound.pdf"
    [ -s "$file" ] || python3 - "$file" <<'PY2'
import sys, pikepdf
from pikepdf import Name, Dictionary, Array
pdf = pikepdf.new()
pdf.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 612, 792],
                                         Contents=pdf.make_indirect(pikepdf.Stream(pdf, b"")))))
page = pdf.pages[0]
samples = pikepdf.Stream(pdf, b"\x00\x10\x20\x30\x40\x50\x60\x70")
samples.Type = Name.Sound
samples.R = 8000
samples.E = Name.muLaw
sound = pdf.make_indirect(Dictionary(Type=Name.Annot, Subtype=Name.Sound,
                                     Rect=Array([0, 0, 612, 792]), P=page.obj, F=4,
                                     Sound=pdf.make_indirect(samples)))
page.obj.Annots = Array([sound])
pdf.save(sys.argv[1], compress_streams=False)
PY2
    # The samples alone where the window plays them itself, the WAVE file where it hands one on.
    media_asked "$step" "$file" '"sound.wav", \(66 bytes\|8 bytes of samples\)'
}
# --- steps 90 and 91: a link and a file a document names, at the reader's levels (ADR 2040) ---------
# link_levels: §12.6.4.8's link and §12.6.4.3's remote go-to, each one link over the whole of the
# drive's own page and clicked at the window's middle, at `--links=` `ask` answered both ways, `warn`
# and `refuse`, and at `--remote-documents=` `ask` answered both ways — judged in all four windows
# alike, each by the sentence `viewer_host` words for all four (a toolkit prints it after `note: `).
# The handler a link is handed to is the drive's own `xdg-open`, first on the windows' PATH,
# which writes down the URI it was given and starts nothing, so a `yes` is witnessed by that line
# and a `no` by its absence. The go-to names a two-page file beside the document, so a `yes` is a
# title that says "of 2" and a `no` the sentence saying it was declined. `quorra` and
# `quorra-confined` draw their card and are answered by its two keys; the toolkits' card is a
# dialogue whose buttons AT-SPI presses (ADR 1540).
link_fixtures() {
    [ -s "$FIXTURES/drive-uri.pdf" ] && [ -s "$FIXTURES/drive-remote.pdf" ] \
        && [ -s "$FIXTURES/drive-remote-target.pdf" ] && return
    python3 - "$FIXTURES" <<'PY2'
import sys, pikepdf
from pikepdf import Name, Dictionary, Array, String
def linked(path, action):
    pdf = pikepdf.new()
    pdf.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 612, 792],
                                             Contents=pdf.make_indirect(pikepdf.Stream(pdf, b"")))))
    link = pdf.make_indirect(Dictionary(Type=Name.Annot, Subtype=Name.Link,
                                        Rect=Array([0, 0, 612, 792]), Border=Array([0, 0, 0]),
                                        A=action))
    pdf.pages[0].obj.Annots = Array([link])
    pdf.save(path)
linked(sys.argv[1] + "/drive-uri.pdf",
       Dictionary(S=Name.URI, URI=String("https://example.org/linked")))
linked(sys.argv[1] + "/drive-remote.pdf",
       Dictionary(S=Name.GoToR, F=String("drive-remote-target.pdf"), D=Array([0, Name.Fit])))
target = pikepdf.new()
for _ in range(2):
    target.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 612, 792],
                                                Contents=target.make_indirect(pikepdf.Stream(target, b"")))))
target.save(sys.argv[1] + "/drive-remote-target.pdf")
PY2
}
# link_clicked STEP FILE [ARGUMENTS]: launches FILE and clicks the window's middle, settling as
# `click` does, since the four windows trace no common line for a question going up; the line before
# the click is left in MARK. A window that never came up is STEP's `wrong`, with its first line.
link_clicked() {
    local step=$1 file=$2 X Y WIDTH HEIGHT
    shift 2
    launch "$file" "$@"
    if [ -z "$(main_window)" ]; then
        verdict "$step" wrong "no window for $*: $(head -1 "$LOG")"
        return 1
    fi
    eval "$(xdotool getwindowgeometry --shell "$(main_window)" | grep -E '^(X|Y|WIDTH|HEIGHT)=')"
    MARK=$(lines)
    xdotool mousemove $((X + WIDTH / 2)) $((Y + HEIGHT / 2)) click 1
    sleep 1.3
}
# link_answer STEP yes|no [SAID]: answers the card or the dialogue and waits for the window to say
# SAID, where one is given, or says why it could not answer.
link_answer() {
    local word
    if [ "$WINDOW" = quorra ] || [ "$WINDOW" = quorra-confined ]; then
        # With no window manager the confined window takes the keyboard only when given it.
        xdotool windowfocus --sync "$(main_window)" 2>/dev/null
        shot "$1-card"
        local pressing=Escape
        [ "$2" = yes ] && pressing=Return
        if [ -z "${3:-}" ]; then key "$pressing"; return 0; fi
        key_then "$3" "$pressing" && return 0
        verdict "$1" wrong "answered $2 by key, and the window never said $3: $LOG"
        return 1
    fi
    [ "$2" = yes ] && word="Go ahead" || word="Do not"
    if [ -z "$A11Y" ]; then
        verdict "$1" "not offered" "no button of the dialogue can be found: $NO_BUS"
        return 1
    fi
    if ! wait_for 20 pressed "$word"; then
        shot "$1"
        verdict "$1" wrong "no showing \"$word\" button: the question is not up"
        return 1
    fi
    [ -z "${3:-}" ] || wait_for 10 said_since "$MARK" "$3" && return 0
    verdict "$1" wrong "pressed \"$word\", and the window never said $3: $LOG"
    return 1
}
# address_answered STEP SENT IMPORTED REQUEST BEFORE LOG: the question a loopback address is put to the
# reader under whatever the level is, `refuse` excepted (`doc/questions/A1755`, ADR 4436), answered yes.
# The window has said what it sends (SENT) and the server's LOG still counts BEFORE lines matching
# REQUEST; the answer lets it go, and IMPORTED is the window's own word that the reply came.
address_answered() {
    if ! wait_for 10 said_since "$MARK" "$2"; then
        shot "$1"
        verdict "$1" wrong "the window never said $2: $LOG"
        return 1
    fi
    # The address is resolved off the window's thread and nothing on the terminal says that the
    # question has gone up; the toolkits' is waited for by its button, `quorra`'s card gets this second.
    sleep 1
    if [ "$(grep -c "$4" "$6")" -ne "$5" ]; then
        verdict "$1" wrong "a loopback address was reached before the question about it was answered"
        return 1
    fi
    link_answer "$1" yes "$3"
}
link_levels() {
    local handed="$OUT/handler/handed.log" uri=https://example.org/linked step answer level before
    local said='^\(note: \)\?link: '
    local -x PATH="$OUT/handler:$PATH"
    link_fixtures
    mkdir -p "$OUT/handler"
    cat > "$OUT/handler/xdg-open" <<HANDLER
#!/bin/sh
printf '%s\n' "\$*" >> '$handed'
HANDLER
    chmod +x "$OUT/handler/xdg-open"
    for answer in yes no; do
        step=90-link-ask-$answer
        before=$(cat "$handed" 2>/dev/null | wc -l)
        link_clicked "$step" "$FIXTURES/drive-uri.pdf" --links=ask || continue
        if link_answer "$step" "$answer" "$said"; then
            sleep 0.5
            if [ "$answer" = yes ] && said_since "$MARK" "$said\"$uri\"\$" \
                    && [ "$(tail -n "+$((before + 1))" "$handed" 2>/dev/null)" = "$uri" ]; then
                verdict "$step" works "asked, answered yes, and $uri handed to the handler"
            elif [ "$answer" = no ] && said_since "$MARK" "${said}declined — you answered" \
                    && [ "$(cat "$handed" 2>/dev/null | wc -l)" -eq "$before" ]; then
                verdict "$step" works "asked, answered no: $(tail -n "+$((MARK + 1))" "$LOG" | grep -m1 -o 'link: declined — [^.]*')"
            else
                verdict "$step" wrong "handed $(tail -n "+$((before + 1))" "$handed" 2>/dev/null | tr '\n' ' '): $LOG"
            fi
        fi
    done
    for level in warn refuse; do
        step=90-link-$level
        before=$(cat "$handed" 2>/dev/null | wc -l)
        link_clicked "$step" "$FIXTURES/drive-uri.pdf" --links=$level || continue
        wait_for 10 said_since "$MARK" "$said"
        if [ "$level" = warn ] && said_since "$MARK" "$said\"$uri\" — it was" \
                && [ "$(tail -n "+$((before + 1))" "$handed" 2>/dev/null)" = "$uri" ]; then
            verdict "$step" works "not asked, handed over and said: $(tail -n "+$((MARK + 1))" "$LOG" | grep -m1 -o "link: \"$uri\" — [^,.]*")"
        elif [ "$level" = refuse ] && said_since "$MARK" "${said}declined" \
                && [ "$(cat "$handed" 2>/dev/null | wc -l)" -eq "$before" ]; then
            verdict "$step" works "not asked and not handed over: $(tail -n "+$((MARK + 1))" "$LOG" | grep -m1 -o 'link: declined — [^(]*')"
        else
            verdict "$step" wrong "handed $(tail -n "+$((before + 1))" "$handed" 2>/dev/null | tr '\n' ' '): $LOG"
        fi
    done
    for answer in yes no; do
        step=91-remote-ask-$answer
        link_clicked "$step" "$FIXTURES/drive-remote.pdf" --remote-documents=ask || continue
        if [ "$answer" = yes ]; then
            link_answer "$step" yes || continue
            wait_for 15 title_has "of 2"
            shot "$step"
            if title_has "of 2"; then
                verdict "$step" works "asked, answered yes, and the file opened: $(title)"
            else
                verdict "$step" wrong "title: $(title): $LOG"
            fi
        elif link_answer "$step" no "declined — you answered"; then
            shot "$step"
            if ! title_has "of 2" && said_since "$MARK" "declined — you answered"; then
                verdict "$step" works "asked, answered no: $(tail -n "+$((MARK + 1))" "$LOG" | grep -m1 -o '[A-Za-z-]*: declined — you answered "[^"]*"')"
            else
                verdict "$step" wrong "title: $(title): $LOG"
            fi
        fi
    done
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}
# --- step 94: a launched file that is not a PDF, at the reader's level (ADR 2171) ------------------
# launch_levels: §12.6.4.6's launch action, one link over the drive's own page naming a text file
# beside the document, and a second naming a `.desktop` entry, clicked at the window's middle under
# `--remote-documents=open` so that the only question is `--launched-documents=`'s — refused at the
# default, `ask` answered both ways, and `open`; and the `.desktop` file refused as a program at
# `open`. Judged in all four windows alike by the sentence `viewer_host::policy::launched` words and
# by the drive's own `xdg-open`, step 90's, which writes down what it was given and starts nothing.
launch_fixtures() {
    [ -s "$FIXTURES/drive-launch-text.pdf" ] && [ -s "$FIXTURES/drive-launch-program.pdf" ] && return
    printf 'a letter, not a PDF\n' > "$FIXTURES/drive-launched.txt"
    printf '[Desktop Entry]\nType=Application\nExec=true\n' > "$FIXTURES/drive-launched.desktop"
    chmod 644 "$FIXTURES/drive-launched.txt" "$FIXTURES/drive-launched.desktop"
    python3 - "$FIXTURES" <<'PY4'
import sys, pikepdf
from pikepdf import Name, Dictionary, Array, String
def launching(path, named):
    pdf = pikepdf.new()
    pdf.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 612, 792],
                                             Contents=pdf.make_indirect(pikepdf.Stream(pdf, b"")))))
    link = pdf.make_indirect(Dictionary(Type=Name.Annot, Subtype=Name.Link,
                                        Rect=Array([0, 0, 612, 792]), Border=Array([0, 0, 0]),
                                        A=Dictionary(S=Name.Launch, F=String(named))))
    pdf.pages[0].obj.Annots = Array([link])
    pdf.save(path)
launching(sys.argv[1] + "/drive-launch-text.pdf", "drive-launched.txt")
launching(sys.argv[1] + "/drive-launch-program.pdf", "drive-launched.desktop")
PY4
}
# A level changed in the settings must be the next launch action's, and not only the row's.
launch_menu() {
    local step=95-launch-menu X Y WIDTH HEIGHT
    if [ "$WINDOW" != quorra ] && [ "$WINDOW" != quorra-confined ] && [ -z "$A11Y" ]; then
        verdict "$step" "not offered" "no row of the settings can be found: $NO_BUS"
        return
    fi
    launch_fixtures
    launch "$FIXTURES/drive-launch-text.pdf" --remote-documents=open --launched-documents=refuse
    key ctrl+comma
    if [ "$WINDOW" = quorra ] || [ "$WINDOW" = quorra-confined ]; then
        # The third page's row for a file opened in another program: its last but six, before the
        # buttons under them, *As Delivered* and *Close*. Right goes from refuse to ask.
        key Next Next End
        xdotool key --clearmodifiers --delay 10 --repeat 8 Up
        key Right
        shot "$step"
        key Escape
    else
        # The page by its name, then Tab until assistive technology says that the keyboard is in the row's
        # list: its first word is refuse and its second ask.
        local dialogue
        dialogue=$(xdotool search --onlyvisible --pid "$APP" | tail -1)
        in_the_dialogue() {
            xdotool windowfocus --sync "$dialogue" 2>/dev/null
            xdotool key --delay 100 "$@"
        }
        reach_the_row() {
            for _ in $(seq 1 60); do
                timeout 20 python3 "$OUT/hold.py" "$APP" "Opening a file in another program" held && return 0
                in_the_dialogue Tab
            done
            return 1
        }
        if ! wait_for 10 timeout 20 python3 "$OUT/hold.py" "$APP" "What a Document May Do" choose \
                || ! reach_the_row; then
            shot "$step-unreached"
            verdict "$step" wrong "the settings have no row for a file in another program: $LOG"
            kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
            return
        fi
        # GTK's list opens; Qt's changes as it stands.
        if [ "$WINDOW" = quorra-gtk ]; then in_the_dialogue space Down Return; else in_the_dialogue Down; fi
        sleep 1
        shot "$step"
        in_the_dialogue Escape
    fi
    eval "$(xdotool getwindowgeometry --shell "$(main_window)" | grep -E '^(X|Y|WIDTH|HEIGHT)=')"
    MARK=$(lines)
    xdotool mousemove $((X + WIDTH / 2)) $((Y + HEIGHT / 2)) click 1
    sleep 1.3
    if link_answer "$step" no 'Launch: declined — you answered'; then
        verdict "$step" works "the settings changed refuse to ask; the next launch asked and obeyed no"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

launch_levels() {
    local handed="$OUT/handler/handed.log" step before said='^\(note: \)\?Launch: '
    local -x PATH="$OUT/handler:$PATH"
    launch_fixtures
    mkdir -p "$OUT/handler"
    cat > "$OUT/handler/xdg-open" <<HANDLER
#!/bin/sh
printf '%s\n' "\$*" >> '$handed'
HANDLER
    chmod +x "$OUT/handler/xdg-open"
    handed_since() { [ "$(cat "$handed" 2>/dev/null | wc -l)" -gt "$1" ]; }
    step=94-launch-refuse
    before=$(cat "$handed" 2>/dev/null | wc -l)
    if link_clicked "$step" "$FIXTURES/drive-launch-text.pdf" --remote-documents=open \
            --launched-documents=refuse; then
        wait_for 10 said_since "$MARK" "${said}declined — \"drive-launched.txt\" is a document"
        if said_since "$MARK" "${said}declined — \"drive-launched.txt\" is a document" \
                && ! handed_since "$before"; then
            verdict "$step" works "not asked and not handed over: $(tail -n "+$((MARK + 1))" "$LOG" | grep -m1 -o 'Launch: declined — [^(]*')"
        else
            verdict "$step" wrong "handed $(tail -n "+$((before + 1))" "$handed" 2>/dev/null | tr '\n' ' '): $LOG"
        fi
    fi
    for answer in yes no; do
        step=94-launch-ask-$answer
        before=$(cat "$handed" 2>/dev/null | wc -l)
        # No launched-documents override: A562 makes the fully supported ask level the default.
        link_clicked "$step" "$FIXTURES/drive-launch-text.pdf" --remote-documents=open || continue
        if [ "$answer" = yes ]; then
            link_answer "$step" yes "${said}\"drive-launched.txt\" was handed" || continue
            sleep 0.5
            if handed_since "$before" \
                    && tail -n "+$((before + 1))" "$handed" | grep -q 'drive-launched.txt$'; then
                verdict "$step" works "asked, answered yes, and $(tail -n 1 "$handed") handed to the handler"
            else
                verdict "$step" wrong "nothing handed: $LOG"
            fi
        elif link_answer "$step" no "${said}declined — you answered"; then
            if ! handed_since "$before"; then
                verdict "$step" works "asked, answered no: $(tail -n "+$((MARK + 1))" "$LOG" | grep -m1 -o 'Launch: declined — you answered "[^"]*"')"
            else
                verdict "$step" wrong "handed $(tail -n 1 "$handed") after a no: $LOG"
            fi
        fi
    done
    step=94-launch-open
    before=$(cat "$handed" 2>/dev/null | wc -l)
    if link_clicked "$step" "$FIXTURES/drive-launch-text.pdf" --remote-documents=open \
            --launched-documents=open; then
        wait_for 10 said_since "$MARK" "${said}\"drive-launched.txt\" was handed"
        if said_since "$MARK" "${said}\"drive-launched.txt\" was handed" && handed_since "$before"; then
            verdict "$step" works "not asked, handed over: $(tail -n 1 "$handed")"
        else
            verdict "$step" wrong "handed $(tail -n "+$((before + 1))" "$handed" 2>/dev/null | tr '\n' ' '): $LOG"
        fi
    fi
    step=94-launch-program
    before=$(cat "$handed" 2>/dev/null | wc -l)
    if link_clicked "$step" "$FIXTURES/drive-launch-program.pdf" --remote-documents=open \
            --launched-documents=open; then
        wait_for 10 said_since "$MARK" "${said}\"drive-launched.desktop\" is a program"
        if said_since "$MARK" "${said}\"drive-launched.desktop\" is a program" \
                && ! handed_since "$before"; then
            verdict "$step" works "refused at open: $(tail -n "+$((MARK + 1))" "$LOG" | grep -m1 -o 'Launch: "drive-launched.desktop" is a program — [^—]*')"
        else
            verdict "$step" wrong "handed $(tail -n "+$((before + 1))" "$handed" 2>/dev/null | tr '\n' ' '): $LOG"
        fi
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}
# --- steps 92 and 93: a form sent to a server and form data fetched from one (ADR 2076) -------------
# submission_levels: §12.7.6.2's submit-form and §12.7.6.4's import-data naming an absolute URI, each
# one link over the whole of the drive's own form page and clicked at the window's middle, at
# `--submissions=` `ask` answered both ways, `warn`, `send` and `refuse` — judged in all four windows
# alike. The server is the step's own, on this machine's loopback and a port the kernel chose: it
# writes a line for every request it reads and answers both with §12.7.8.1's media type and an FDF
# setting the form's one field, so a send is witnessed by the server's line and by the window saying
# the answer was imported, and a refusal or a `no` by the line's absence and the sentence that says
# so. `quorra` and `quorra-confined` are answered by the card's two keys and the toolkits' dialogue
# by AT-SPI, as in steps 90 and 91 (`link_answer`).
submission_fixtures() { # port
    python3 - "$FIXTURES" "$1" <<'PY3'
import sys, pikepdf
from pikepdf import Name, Dictionary, Array, String
out, port = sys.argv[1], sys.argv[2]
def form(path, action):
    pdf = pikepdf.new()
    pdf.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 612, 792],
                                             Contents=pdf.make_indirect(pikepdf.Stream(pdf, b"")))))
    field = pdf.make_indirect(Dictionary(Type=Name.Annot, Subtype=Name.Widget, FT=Name.Tx,
                                         T=String("name"), V=String("drive"),
                                         Rect=Array([50, 740, 300, 770]), F=4,
                                         DA=String("0 g /Helv 12 Tf"),
                                         P=pdf.pages[0].obj))
    link = pdf.make_indirect(Dictionary(Type=Name.Annot, Subtype=Name.Link,
                                        Rect=Array([0, 0, 612, 792]), Border=Array([0, 0, 0]),
                                        A=action))
    pdf.pages[0].obj.Annots = Array([link, field])
    helv = Dictionary(Type=Name.Font, Subtype=Name.Type1, BaseFont=Name.Helvetica)
    pdf.Root.AcroForm = Dictionary(Fields=Array([field]), DA=String("0 g /Helv 12 Tf"),
                                   DR=Dictionary(Font=Dictionary(Helv=helv)))
    pdf.save(path)
url = "http://127.0.0.1:%s/" % port
form(out + "/drive-submit.pdf",
     Dictionary(S=Name.SubmitForm, F=Dictionary(FS=Name.URL, F=String(url + "submit")), Flags=0))
form(out + "/drive-fetch.pdf",
     Dictionary(S=Name.ImportData, F=String(url + "values.fdf")))
PY3
}
submission_levels() {
    local log="$OUT/submitted.log" port="" server step answer level before url said
    : > "$log"
    python3 -u - "$log" > "$OUT/submit.port" 2>/dev/null <<'PY4' &
import http.server, sys
log = sys.argv[1]
ANSWER = (b"%FDF-1.2\n1 0 obj\n<< /FDF << /Fields [ << /T (name) /V (answered) >> ] >> >>\n"
          b"endobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n")
class Handler(http.server.BaseHTTPRequestHandler):
    def answer(self, body):
        with open(log, "a") as f:
            f.write("%s %s %d\n" % (self.command, self.path.split("?")[0], len(body)))
        self.send_response(200)
        self.send_header("Content-Type", "application/vnd.fdf")
        self.send_header("Content-Length", str(len(ANSWER)))
        self.end_headers()
        self.wfile.write(ANSWER)
    def do_POST(self):
        self.answer(self.rfile.read(int(self.headers.get("Content-Length", "0"))))
    def do_GET(self):
        self.answer(b"")
    def log_message(self, *arguments):
        pass
server = http.server.HTTPServer(("127.0.0.1", 0), Handler)
print(server.server_address[1])
server.serve_forever()
PY4
    server=$!
    for _ in $(seq 1 20); do port=$(head -1 "$OUT/submit.port" 2>/dev/null); [ -n "$port" ] && break; sleep 0.2; done
    if [ -z "$port" ]; then
        kill "$server" 2>/dev/null; wait "$server" 2>/dev/null
        verdict 92-submit "not offered" "the step's loopback server did not start"
        return
    fi
    submission_fixtures "$port"
    # The two acts, each its own file, the request line the server writes for it, and the sentence
    # the worker or the core says once the answer is imported.
    local act file request imported declined sent
    for act in submit fetch; do
        if [ "$act" = submit ]; then
            file="$FIXTURES/drive-submit.pdf" url="http://127.0.0.1:$port/submit"
            request="^POST /submit [1-9]" imported="submit-form answer: 1 field(s) imported from $url"
            declined="submit-form: declined — " sent="submit-form: POST \"$url\""
        else
            file="$FIXTURES/drive-fetch.pdf" url="http://127.0.0.1:$port/values.fdf"
            request="^GET /values.fdf " imported="import-data: 1 field(s) from $url"
            declined="import-data: declined — \"$url\" was not fetched: "
            sent="import-data: fetching GET \"$url\""
        fi
        local number=92
        [ "$act" = fetch ] && number=93
        for answer in yes no; do
            step=$number-$act-ask-$answer
            before=$(grep -c "$request" "$log")
            link_clicked "$step" "$file" --submissions=ask || continue
            if [ "$(grep -c "$request" "$log")" -ne "$before" ]; then
                verdict "$step" wrong "sent before the question was answered"
                continue
            fi
            if [ "$answer" = yes ]; then
                # Two questions: the level's, and then the loopback address's.
                link_answer "$step" yes "$sent" || continue
                address_answered "$step" "$sent" "$imported" "$request" "$before" "$log" || continue
            else
                link_answer "$step" no "${declined}you answered" || continue
            fi
            sleep 0.5
            shot "$step"
            if [ "$answer" = yes ] && said_since "$MARK" "$imported" \
                    && [ "$(grep -c "$request" "$log")" -eq $((before + 1)) ]; then
                verdict "$step" works "asked twice, held, answered yes: $(tail -n "+$((MARK + 1))" "$LOG" | grep -m1 -o "$imported[^.]*")"
            elif [ "$answer" = no ] && said_since "$MARK" "${declined}you answered" \
                    && [ "$(grep -c "$request" "$log")" -eq "$before" ]; then
                verdict "$step" works "asked, answered no, and the server was not asked"
            else
                verdict "$step" wrong "$(grep -c "$request" "$log") request(s) after $before: $(tail -n "+$((MARK + 1))" "$LOG" | grep -E 'submit-form|import-data' | tr '\n' ' ')"
            fi
        done
        for level in warn send refuse; do
            step=$number-$act-$level
            before=$(grep -c "$request" "$log")
            link_clicked "$step" "$file" --submissions=$level || continue
            said="$imported"
            if [ "$level" = refuse ]; then
                said="$declined"
            else
                address_answered "$step" "$sent" "$imported" "$request" "$before" "$log" || continue
            fi
            wait_for 10 said_since "$MARK" "$said"
            shot "$step"
            if [ "$level" = refuse ] && said_since "$MARK" "$declined" \
                    && [ "$(grep -c "$request" "$log")" -eq "$before" ]; then
                verdict "$step" works "not asked and not sent: $(tail -n "+$((MARK + 1))" "$LOG" | grep -m1 -o "${declined}[^;(]*")"
            elif [ "$level" = warn ] && said_since "$MARK" "$imported" && said_since "$MARK" "without asking you first" \
                    && [ "$(grep -c "$request" "$log")" -eq $((before + 1)) ]; then
                verdict "$step" works "asked of its loopback address alone, sent, said and imported: $(tail -n "+$((MARK + 1))" "$LOG" | grep -m1 -o "$imported[^.]*")"
            elif [ "$level" = send ] && said_since "$MARK" "$imported" \
                    && [ "$(grep -c "$request" "$log")" -eq $((before + 1)) ]; then
                verdict "$step" works "asked of its loopback address alone, sent and imported: $(tail -n "+$((MARK + 1))" "$LOG" | grep -m1 -o "$imported[^.]*")"
            else
                verdict "$step" wrong "$(grep -c "$request" "$log") request(s) after $before: $(tail -n "+$((MARK + 1))" "$LOG" | grep -E 'submit-form|import-data' | tr '\n' ' ')"
            fi
        done
    done
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
    kill "$server" 2>/dev/null; wait "$server" 2>/dev/null
}
# zoomed_eighteen N: whether eighteen zooms have gone to the confined worker since line N and a
# frame was drawn after the last of them, on the device or as a window on the processor.
zoomed_eighteen() {
    local from
    [ "$(tail -n "+$(($1 + 1))" "$LOG" | grep -c -- '-> Zoom')" -ge 18 ] || return 1
    from=$(grep -n -- '-> Zoom' "$LOG" | tail -1 | cut -d: -f1)
    tail -n "+$from" "$LOG" | grep -q "device frame in\\|window [0-9]*x[0-9]* at .* rasterised"
}
# a1_page FILE: the drive's own A1 page — white, a red square of 200 points at its middle and a black
# bar one point wide down the square's middle — written to FILE where nothing is there yet.
a1_page() {
    [ -s "$1" ] || python3 - "$1" <<'PY2'
import sys, pikepdf
from pikepdf import Name, Dictionary
pdf = pikepdf.new()
body = b"1 0 0 rg 742 1092 200 200 re f\n0 0 0 rg 841.5 1092 1 200 re f\n"
content = pikepdf.Stream(pdf, body)
pdf.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 1684, 2384],
                                         Contents=pdf.make_indirect(content))))
pdf.save(sys.argv[1])
PY2
}
zoom_past() { # file step judged|counted
    local file=$1 step=$2 how=$3 traced=$LAUNCH_TRACE mark moved said refusals sizes after black X Y WIDTH HEIGHT
    [ "$how" = counted ] || a1_page "$file"
    if [ ! -s "$file" ]; then
        verdict "$step" "not offered" "no $file to zoom into"
        return
    fi
    LAUNCH_TRACE=events,launch,frames
    launch "$file"
    LAUNCH_TRACE=$traced
    eval "$(xdotool getwindowgeometry --shell "$(main_window)" | grep -E '^(X|Y|WIDTH|HEIGHT)=')"
    xdotool mousemove $((X + WIDTH / 2)) $((Y + HEIGHT / 2)); sleep 0.3
    xdotool windowfocus --sync "$(main_window)" 2>/dev/null
    mark=$(lines)
    for _ in $(seq 18); do xdotool key equal; sleep 0.3; done
    if [ "$WINDOW" = quorra-gtk ] || [ "$WINDOW" = quorra-qt ]; then
        if ! wait_for 90 said_since "$mark" "window [0-9]*x[0-9]* at [0-9]*,[0-9]* rasterised"; then
            verdict "$step" wrong "no window was drawn after eighteen notches: $(tail -n "+$((mark + 1))" "$LOG" | grep -m1 -E 'cannot be drawn|rasterised [0-9]')"
            kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
            return
        fi
    elif [ "$WINDOW" = quorra-confined ]; then
        # The confined window holds a key while its worker is busy and hands it over when it is
        # free (ADR 1827): the zoom is done when the eighteenth notch has gone to the worker and a
        # frame has been drawn after it.
        wait_for 120 zoomed_eighteen "$mark"
    else
        wait_for 60 said_since "$mark" "rasterised\\|first frame\\|frame on the device\\|frame drawn"
    fi
    sleep 1
    moved=$(lines)
    for step_x in $(seq 20); do
        xdotool mousemove $((X + WIDTH / 4 + step_x * WIDTH / 40)) $((Y + HEIGHT / 2)); sleep 0.05
    done
    sleep 1
    xdotool mousemove $((X + WIDTH / 2)) $((Y + HEIGHT / 2)); sleep 0.5
    shot "$step"
    said=$(tail -n "+$((mark + 1))" "$LOG" | grep -v '^trace:' | grep "cannot be drawn at this size")
    refusals=$(printf '%s' "$said" | grep -c .)
    sizes=$(printf '%s' "$said" | grep -o 'target of [0-9]* pixels' | sort -u | grep -c .)
    after=$(tail -n "+$((moved + 1))" "$LOG" | grep -v '^trace:' | grep -c "cannot be drawn at this size")
    if [ "$refusals" -gt "$sizes" ] || [ "$after" -gt 0 ]; then
        verdict "$step" wrong "the refusal was said $refusals times at $sizes size(s) over eighteen notches, $after of them at twenty pointer moves"
    elif [ "$how" = counted ] || [ "$WINDOW" = quorra ]; then
        verdict "$step" works "$refusals refusal(s) said over eighteen notches, one a size, none at twenty pointer moves$(tail -n "+$((mark + 1))" "$LOG" | grep -c 'window [0-9]*x[0-9]* at' | sed 's/^/, windows drawn: /')"
    elif [ "$refusals" -ne 0 ]; then
        verdict "$step" wrong "a window that draws the page as it shows it was refused it"
    else
        black=$(magick "$OUT/shots/$WINDOW/$step.png" -alpha off -gravity center -crop 50%x50%+0+0 -fuzz 10% -fill white +opaque "#000000" -fill black -opaque "#000000" -negate -format '%[fx:int(mean*w*h+0.5)]' info: 2>/dev/null)
        if [ "${black:-0}" -gt 2000 ]; then
            verdict "$step" works "drawn as the window shows it, no refusal; ${black} black pixels of the bar in the window's middle"
        else
            verdict "$step" wrong "a window was drawn but the photograph holds ${black:-?} black pixels of the bar"
        fi
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}
# --- step 83: a transition's frames are the two pages and nothing else (ADR 1853) ----------------
# transition_frames: the drive's own slide show — red, blue and green slides, each with a white
# square at a corner of its own, the second and third moved to by Table 164's `Wipe` and an outward
# `Split` — presented with `p` and photographed for nine seconds as fast as `xwd` goes, each
# distinct picture of the window kept once. A picture held for 0.4 s is a settled page; every
# picture between two settled ones must be, channel by channel, between those two — one page, the
# other, or a sweep's antialiased edge across both — and a pixel outside that is a picture of
# neither, which is what the last frame of every transition was: the transition's own last frame
# reprojected by the arriving page's placement (round 1508's reproduction). Three settled pages and
# a moving picture in each transition say the camera saw the transitions at all; the window's
# rectangle only, because the frames are the window's. `quorra-confined` never fires a transition.
# The first slide is displayed for two seconds: the camera starts after `p`, a loaded machine takes
# most of a second to start it, and a first page seen for less than 0.4 s is no settled page.
transition_frames() {
    local step=83-transition-frames file="$FIXTURES/drive-transitions.pdf" judged
    if [ "$WINDOW" = quorra-confined ]; then
        verdict "$step" "not offered" "this window does not draw §12.4.4's transitions"
        return
    fi
    [ -s "$file" ] || python3 - "$file" <<'PY2'
import sys, pikepdf
from pikepdf import Name, Dictionary, Array
pdf = pikepdf.new()
slides = [(b"1 0 0", (40, 380), None, 2),
          (b"0 0 1", (520, 380), Dictionary(Type=Name.Trans, S=Name.Wipe, D=1.5, Di=0), 1),
          (b"0 0.6 0", (280, 20), Dictionary(Type=Name.Trans, S=Name.Split, D=1.5, Dm=Name.H,
                                             M=Name.O), None)]
for colour, (x, y), trans, dur in slides:
    body = colour + b" rg 0 0 640 480 re f 1 1 1 rg " + f"{x} {y} 80 80 re f".encode()
    page = Dictionary(Type=Name.Page, MediaBox=[0, 0, 640, 480],
                      Contents=pdf.make_stream(body))
    if trans is not None:
        page.Trans = trans
    if dur is not None:
        page.Dur = dur
    pdf.pages.append(pikepdf.Page(page))
pdf.save(sys.argv[1])
PY2
    cat > "$OUT/transition_watch.py" <<'PY2'
# transition_watch.py SECONDS X Y WIDTH HEIGHT KEPT: the step's camera and its judgement, one line out:
# settled pictures, the distinct moving pictures in each transition, how many are neither page. The
# first of those is kept as KEPT-neither.ppm, between the two pages it is neither of.
import sys, subprocess, time, zlib, struct
import numpy as np
seconds, x, y, width, height = float(sys.argv[1]), *map(int, sys.argv[2:6])
def keep(name, picture):
    with open(f'{sys.argv[6]}-{name}.ppm', 'wb') as out:
        out.write(f'P6 {width} {height} 255\n'.encode() + zlib.decompress(picture))
def grab():
    raw = subprocess.run(['xwd', '-root', '-silent'], capture_output=True, check=True).stdout
    fields = struct.unpack('>25I', raw[:100])
    size, order, bpp, line, ncolors, w, h = (fields[0], fields[7], fields[11], fields[12],
                                              fields[19], fields[4], fields[5])
    if bpp not in (24, 32):
        sys.exit(f'xwd wrote {bpp} bits a pixel')
    step = bpp // 8
    px = np.frombuffer(raw, dtype=np.uint8, count=line * h, offset=size + ncolors * 12)
    px = px.reshape(h, line)[:, :w * step].reshape(h, w, step)
    rgb = px[:, :, [2, 1, 0]] if order == 0 else px[:, :, [step - 3, step - 2, step - 1]]
    return np.ascontiguousarray(rgb[y:y + height, x:x + width])
seen = []
began = time.monotonic()
while time.monotonic() - began < seconds:
    t = time.monotonic() - began
    picture = zlib.compress(grab().tobytes(), 1)
    if seen and seen[-1][0] == picture:
        seen[-1][2] = t
    else:
        seen.append([picture, t, t])
def unpack(packed):
    return np.frombuffer(zlib.decompress(packed), dtype=np.uint8).reshape(height, width, 3)
settled = [i for i, (_, first, last) in enumerate(seen) if last - first >= 0.4]
# A tick the machine's load holds back keeps a transition's last frame up as long as a page, and that
# frame differs from the page it ends on by the image draw's rounding, inside the one unit the
# judgement below allows: two settled pictures with nothing between them that close are one page,
# the later kept.
merged = []
for i in settled:
    if merged and i == merged[-1] + 1 and np.abs(unpack(seen[i][0]).astype(int)
                                                 - unpack(seen[merged[-1]][0]).astype(int)).max() <= 1:
        merged[-1] = i
    else:
        merged.append(i)
settled = merged
moving, neither = [], []
for before, after in zip(settled, settled[1:]):
    a, b = unpack(seen[before][0]).astype(int), unpack(seen[after][0]).astype(int)
    lo, hi = np.minimum(a, b) - 1, np.maximum(a, b) + 1
    moving.append(after - before - 1)
    for i in range(before + 1, after):
        f = unpack(seen[i][0]).astype(int)
        outside = np.any((f < lo) | (f > hi), axis=2)
        if outside.any():
            # Where they are, so that a seam along the page's edge reads apart from a page moved.
            ys, xs = np.nonzero(outside)
            if not neither:
                for name, one in (('before', before), ('neither', i), ('after', after)):
                    keep(name, seen[one][0])
            neither.append(f'{int(outside.sum())} px at {seen[i][1]:.3f} s within '
                           f'x {xs.min()}..{xs.max()}, y {ys.min()}..{ys.max()}')
print(len(settled), ' '.join(map(str, moving)) or '-', len(neither), '; '.join(neither[:3]) or '-',
      sep='\t')
PY2
    # `quorra` twice, on the device and under `--cpu`: the reprojection went up only where the frame
    # after the transition was predicted to miss its refresh, which the processor's window always
    # was here and the device's only sometimes, so `--cpu` is the arm that caught it every time.
    local arms=("") arm X Y WIDTH HEIGHT settled moving neither which
    [ "$WINDOW" = quorra ] && arms=("" --cpu)
    for arm in "${arms[@]}"; do
        # shellcheck disable=SC2086 # an empty arm is no argument at all
        launch "$file" $arm
        eval "$(xdotool getwindowgeometry --shell "$(main_window)" | grep -E '^(X|Y|WIDTH|HEIGHT)=')"
        # The window's own line that it presents before the camera starts, so a `p` that did not
        # land, or landed twice, is said as itself (trap 120) rather than as a camera that saw one
        # picture; the first slide's two seconds cover the wait.
        if ! present_now; then
            verdict "$step$arm" wrong "no line said the window presents after p"
            kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
            continue
        fi
        mkdir -p "$OUT/shots/$WINDOW"
        judged=$(timeout 60 python3 "$OUT/transition_watch.py" 9 "$X" "$Y" "$WIDTH" "$HEIGHT" "$OUT/shots/$WINDOW/$step$arm")
        IFS=$'\t' read -r settled moving neither which <<< "$judged"
        if [ -z "$judged" ]; then
            verdict "$step$arm" wrong "the camera judged nothing"
        elif [ "${neither:-1}" != 0 ]; then
            verdict "$step$arm" wrong "$neither picture(s) of neither page: $which"
        elif [ "${settled:-0}" -lt 3 ] || [[ " $moving " == *" 0 "* ]] || [ "$moving" = - ]; then
            verdict "$step$arm" wrong "the camera did not see both transitions: $settled settled, moving $moving"
        else
            verdict "$step$arm" works "$settled pages settled, $moving distinct moving pictures, none of neither page"
        fi
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
    done
}
# page_as_built_heavy: `HEAVY_FILE` in a toolkit window or in `quorra`, with the window's stamps on
# the first picture of the page in flight and on the finished page, and whether that first picture
# held ink — figures `built<TAB>window<TAB>figure<TAB>value<TAB>unit` in `$OUT/built.tsv`. `quorra`
# shows the page as it is built where the processor draws it, refused by the device or predicted
# the faster lane (ADR 1831), and page one as it is read where the read outlasts `GLIMPSE_AFTER`
# (ADR 1855); its finished page is its launch summary. Outside the list, because its verdict is a
# time.
page_as_built_heavy() {
    local step=81-page-as-built-heavy shown framed inked=no finished='first frame on the screen'
    if [ "$WINDOW" = quorra-confined ]; then
        verdict "$step" "not offered" "this window draws in its worker or from crossed marks, and neither shows a page as it is built"
        return
    fi
    [ "$WINDOW" = quorra ] && finished='launch path, process start to first present'
    [ -r "$HEAVY_FILE" ] || { verdict "$step" "not offered" "no readable HEAVY_FILE at $HEAVY_FILE"; return; }
    [ -n "$APP" ] && { kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; }
    LOG="$OUT/$WINDOW.built.log"
    if [ "$WINDOW" = quorra-qt ]; then
        env -u RAYON_NUM_THREADS QT_XCB_NO_XI2=1 "$BIN/$WINDOW" "${SIDE[@]}" --trace=events,launch,frames "$HEAVY_FILE" > "$LOG" 2>&1 &
    else
        env -u RAYON_NUM_THREADS "$BIN/$WINDOW" "${SIDE[@]}" --trace=events,launch,frames "$HEAVY_FILE" > "$LOG" 2>&1 &
    fi
    APP=$!
    if wait_for "$HEAVY_CEILING" said_since 0 "shown as it stands\\|shown as it is read\\|$finished"; then
        if [ "$(said "$finished")" -eq 0 ] && drawn_on_the_shot "$step-built"; then
            inked=yes
        fi
    fi
    wait_for "$HEAVY_CEILING" first_frame
    shown=$(grep -m1 -E 'shown as it (stands|is read)' "$LOG" | awk '{print $2}')
    framed=$(grep -m1 "$finished" "$LOG" | awk '{print $2}')
    printf 'built\t%s\t%s\t%s\t%s\n' "$WINDOW" first-shown "${shown:-never}" s "$WINDOW" first-frame "${framed:-never}" s \
        "$WINDOW" read "$(grep -m1 -E '^trace: +[0-9.]+ document joined' "$LOG" | awk '{print $2}')" s \
        "$WINDOW" first-shown-inked "$inked" - | tee -a "$OUT/built.tsv"
    if [ -z "$framed" ]; then
        verdict "$step" wrong "no finished page within ${HEAVY_CEILING} s"
    else
        verdict "$step" works "first shown at ${shown:-never} s (inked: $inked), finished at $framed s"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# --- step 80: one heavy document through the window path, timed (ADR 1815) -------------------------
# heavy_open: `HEAVY_FILE` — by default the owner's one-page drawing of twenty-nine million operators
# that asked for this step — opened in the window and timed from the launch to the page on the
# screen, with what the window's process and its children peaked at, what the page crossed the
# confined boundary as, and how long a key waited for the window while the page was loading. Run by
# `--step heavy_open` alone and never in the default list, because its verdict is a set of times:
# `tools/state.sh heavy` runs it under a clock walk.
#
# Every figure is a line `heavy<TAB>window<TAB>figure<TAB>value<TAB>unit` on standard output and in
# `$OUT/heavy.tsv`, and the step's one verdict says whether the page reached the screen at all. What
# each figure is, and what it cannot see:
#
# - **launch-to-mapped** is the drive's clock from the launch to xdotool finding the window mapped;
# - **first-frame** is the window's own `--trace=launch` stamp on its first-frame sentence — the
#   words `first_frame` waits for — which in all four windows is said when a frame holding the page
#   is presented, not when the empty ground is or a loading bar;
# - **bar-shown** and **document-joined** are the window's stamps on its word that the document is
#   still opening past `WARN` (ADR 1811), and on the open's join, page one read — `never` for a
#   window that says neither;
# - **key-wait** is the longest a key waited between `xdotool key Right` and the window's trace line
#   that took it: the line handing that key's `GoTo(Next)` to the viewer, or in the confined window
#   the line holding the key behind a worker still performing a command (ADR 1827), the keys pressed
#   every half second from the window mapping to the page landing; the k-th key's answer is the k-th
#   such line, the stamps are the window's own seconds since its `main` against the drive's seconds
#   since the launch, so the two clocks differ by the process's exec, a few milliseconds. ArrowRight
#   is chosen because on a one-page document it is a command that changes nothing; a file of more
#   pages is refused rather than turned while it is timed;
# - **key-delivered** is the same longest wait to the line handing the key's `GoTo(Next)` to the
#   viewer, which is key-wait in the three windows whose viewer is in their own process, and in the
#   confined window the wait until the worker was free to be sent it — the figure key-wait was before
#   ADR 1827;
# - **peak-resident** is each process's `VmHWM`, the kernel's high-water mark, which counts mapped
#   libraries and the page cache's whims (trap 35), and **peak-anonymous** the largest `Anonymous`
#   of `smaps_rollup` sampled every tenth of a second, which is the program's own memory and can miss
#   a spike shorter than a tick; the window is `host`, each child by its command name;
# - **crossed-as** is the confined window's own `frame:` line — a page counted `as marks` crossed as
#   `Payload::List`, any other as `Payload::Raster` — and in the three windows that interpret in
#   their own process, `nothing crosses`; the bytes it would cross as are `tools/state.sh heavy`'s
#   second line, which runs ADR 0607's rule itself.
#
# The window traces `frames` beside the drive's two topics, because the confined window's crossing
# and the toolkits' draws are said there, and it runs with the rayon pool it would choose for
# itself: the lock's four threads are the walk's, and the environment would hand them to the window
# (trap 122).
HEAVY_FILE=${HEAVY_FILE:-/tmp/demo_heavy_engineering_A1.pdf}
# The ceiling is about ten times the slowest window on the owner's file when the step was written.
HEAVY_CEILING=${HEAVY_CEILING:-240}
heavy_figure() { # figure value unit
    printf 'heavy\t%s\t%s\t%s\t%s\n' "$WINDOW" "$1" "$2" "$3" | tee -a "$OUT/heavy.tsv"
}
# heavy_sample PID LABEL: folds one reading of a process's two figures into HEAVY_HWM and HEAVY_ANON.
heavy_sample() {
    local hwm anon
    hwm=$(awk '/^VmHWM:/ {print $2}' "/proc/$1/status" 2>/dev/null)
    anon=$(awk '/^Anonymous:/ {print $2}' "/proc/$1/smaps_rollup" 2>/dev/null)
    [ -n "$hwm" ] && [ "$hwm" -gt "${HEAVY_HWM[$2]:-0}" ] && HEAVY_HWM[$2]=$hwm
    [ -n "$anon" ] && [ "$anon" -gt "${HEAVY_ANON[$2]:-0}" ] && HEAVY_ANON[$2]=$anon
}
# heavy_descendants PID: every process under PID, one `pid name` a line.
heavy_descendants() {
    local child
    for child in $(pgrep -P "$1" 2>/dev/null); do
        printf '%s %s\n' "$child" "$(cat "/proc/$child/comm" 2>/dev/null)"
        heavy_descendants "$child"
    done
}
heavy_open() {
    local step=80-heavy-open pages start now mapped= landed= sent=() tick=0 line label answers
    if [ ! -r "$HEAVY_FILE" ]; then
        verdict "$step" "not offered" "no readable HEAVY_FILE at $HEAVY_FILE"
        return
    fi
    pages=$(python3 -c 'import sys, pikepdf; print(len(pikepdf.open(sys.argv[1]).pages))' "$HEAVY_FILE" 2>/dev/null)
    if [ "${pages:-0}" != 1 ]; then
        verdict "$step" "not offered" "$HEAVY_FILE has ${pages:-no readable} page(s): the timing key would turn a page of more than one"
        return
    fi
    [ -n "$APP" ] && { kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; }
    LOG="$OUT/$WINDOW.heavy.log"
    declare -gA HEAVY_HWM=() HEAVY_ANON=()
    start=${EPOCHREALTIME/[.,]/}
    if [ "$WINDOW" = quorra-qt ]; then
        env -u RAYON_NUM_THREADS QT_XCB_NO_XI2=1 "$BIN/$WINDOW" "${SIDE[@]}" --trace=events,launch,frames "$HEAVY_FILE" > "$LOG" 2>&1 &
    else
        env -u RAYON_NUM_THREADS "$BIN/$WINDOW" "${SIDE[@]}" --trace=events,launch,frames "$HEAVY_FILE" > "$LOG" 2>&1 &
    fi
    APP=$!
    while :; do
        now=${EPOCHREALTIME/[.,]/}
        [ $((now - start)) -ge $((HEAVY_CEILING * 1000000)) ] && break
        kill -0 "$APP" 2>/dev/null || break
        heavy_sample "$APP" host
        while read -r line label; do
            [ -n "$line" ] && heavy_sample "$line" "$label"
        done <<< "$(heavy_descendants "$APP")"
        if [ -z "$mapped" ] && a_window; then
            mapped=$now
            xdotool windowfocus --sync "$(main_window)" 2>/dev/null
        fi
        first_frame && { landed=$now; break; }
        # A key every fifth tick once there is a window to press it in.
        if [ -n "$mapped" ] && [ $((tick % 5)) -eq 0 ]; then
            xdotool key Right 2>/dev/null && sent+=("$(( ${EPOCHREALTIME/[.,]/} - start ))")
        fi
        tick=$((tick + 1))
        sleep 0.1
    done
    # The keys still queued when the page landed are answered once the window is free; a few seconds
    # for that, read off the answers' own count.
    wait_for 10 heavy_answered "${#sent[@]}"
    heavy_sample "$APP" host
    answers=$(heavy_taken "$LOG")
    heavy_figure launch-to-mapped "$( [ -n "$mapped" ] && awk -v a="$start" -v b="$mapped" 'BEGIN { printf "%.2f", (b - a) / 1e6 }' || echo never)" s
    line=$(grep -m1 -E 'launch path, process start to first present|first frame presented|first frame on the screen at' "$LOG" | awk '{print $2}')
    heavy_figure first-frame "${line:-never}" s
    # The bar, since ADR 1811: the window's word that the document is still opening past `WARN` — a
    # line of its own, or in `quorra` a row of the launch summary in milliseconds — and the open's
    # join, which is page one read.
    line=$(grep -m1 -E '^trace: +[0-9.]+ document still opening' "$LOG" | awk '{print $2}')
    [ -n "$line" ] || line=$(grep -m1 -E '^trace: +document still opening +[0-9.]+ ms' "$LOG" | awk '{printf "%.3f", $5 / 1000}')
    heavy_figure bar-shown "${line:-never}" s
    line=$(grep -m1 -E '^trace: +[0-9.]+ (document joined|opened on its own thread)' "$LOG" | awk '{print $2}')
    heavy_figure document-joined "${line:-never}" s
    printf '%s\n' "${sent[@]}" > "$OUT/$WINDOW.heavy.sent"
    heavy_waits "$answers" answered key-wait
    heavy_waits "$(heavy_delivered "$LOG")" delivered key-delivered
    for label in "${!HEAVY_HWM[@]}"; do
        heavy_figure "peak-resident $label" "$(awk -v k="${HEAVY_HWM[$label]}" 'BEGIN { printf "%.0f", k / 1024 }')" MiB
        heavy_figure "peak-anonymous $label" "$(awk -v k="${HEAVY_ANON[$label]:-0}" 'BEGIN { printf "%.0f", k / 1024 }')" MiB
    done
    if [ "$WINDOW" = quorra-confined ]; then
        line=$(grep -m1 -oE 'frame: [0-9]+ page\(s\), [0-9]+ as marks' "$LOG")
        case "$line" in
            '') heavy_figure crossed-as "no frame crossed" - ;;
            *', 0 as marks') heavy_figure crossed-as "Payload::Raster ($line)" - ;;
            *) heavy_figure crossed-as "Payload::List ($line)" - ;;
        esac
    else
        heavy_figure crossed-as "nothing crosses: this window interprets in its own process" -
    fi
    # Where the page was drawn, in the window's words: the device's refusal, or a processor's draw.
    line=$(grep -m1 -E 'drawn on the processor|graphics device refused|page 1 rasterised' "$LOG" | sed 's/^trace: *[0-9.]* //')
    heavy_figure drawn-by "${line:-the window said nothing of a refusal or a processor draw}" -
    if [ -z "$landed" ]; then
        verdict "$step" wrong "no first frame within ${HEAVY_CEILING} s; $LOG holds what the window said"
    elif ! drawn_on_the_shot "$step"; then
        verdict "$step" wrong "the first frame was said and the screen holds no page"
    else
        verdict "$step" works "the page on the screen at $(grep "	first-frame	" "$OUT/heavy.tsv" | tail -1 | cut -f4) s by the window's clock"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}
# heavy_answered N: whether the window's log holds N deliveries of the timing key — the later of
# the two lines a held key has, so that the wait covers what the confined window does with it.
heavy_answered() { [ "$(heavy_delivered "$LOG" | grep -c .)" -ge "$1" ]; }
# heavy_taken LOG: the stamps of the lines on which the window took the timing key — handed to the
# viewer, or held behind a busy worker (ADR 1827), and not the later line sending a held one.
heavy_taken() {
    grep -E 'GoTo\(Next\)|go to Next|held behind the worker: key Named\(ArrowRight\)' "$1" 2>/dev/null |
        grep -vE '\(held [0-9.]+ s\)' | awk '{print $2}'
}
# heavy_delivered LOG: the stamps of the lines handing the timing key's `GoTo(Next)` to the viewer.
heavy_delivered() { grep -E 'GoTo\(Next\)|go to Next' "$1" 2>/dev/null | awk '{print $2}'; }
# heavy_waits STAMPS COUNTED FIGURE: the k-th stamp against the k-th key sent, and the longest wait.
heavy_waits() {
    printf '%s\n' "$1" | awk -v sent="$OUT/$WINDOW.heavy.sent" -v window="$WINDOW" -v counted="$2" -v figure="$3" '
        BEGIN { while ((getline s < sent) > 0) if (s != "") at[++keys] = s / 1e6 }
        NF { answered++; if (answered <= keys) { wait = $1 - at[answered]; if (wait > worst) worst = wait } }
        END {
            if (counted == "answered") printf "heavy\t%s\tkeys-pressed\t%d\tkeys\n", window, keys
            printf "heavy\t%s\tkeys-%s\t%d\tkeys\n", window, counted, (answered > keys ? keys : answered)
            if (keys) printf "heavy\t%s\t%s\t%.2f\ts\n", window, figure, worst
            else printf "heavy\t%s\t%s\tno key pressed\t-\n", window, figure
        }' | tee -a "$OUT/heavy.tsv"
}

# --- step 84: a window started where no session bus is (ADR 1907) ----------------------------------
# bare_session_start: the window started eight times on this display with no session bus to find —
# `DBUS_SESSION_BUS_ADDRESS` and `XDG_RUNTIME_DIR` taken out of its environment, as a bare X server
# has them — on a page whose image is decoded in `pdf-sandbox-worker` (`bug1815476.pdf`'s CCITT
# image), each start given ten seconds to say its first frame. On an X server of its own, because
# the drive's display carries AT-SPI's bus, which spares GTK one of its requests for a session bus,
# and with the window's own rayon pool rather than the lock's four threads (trap 122), which made
# the race a twelfth as likely when it was measured. Where no bus is, GLib asks
# `dbus-launch` for one on GTK's thread while the page is read on another, and the pipes it captures
# that answer through are made without `O_CLOEXEC`; a worker started inside that window holds their
# write ends for as long as it lives, and GLib's wait for their end of file never returns. A start
# that does not come up is reported with the descriptors its children hold beyond the three
# standard ones, which is the mechanism's own trace. The drive's private bus is the reason no other
# step can see this.
BARE_STARTS=${BARE_STARTS:-8}
display_up() { xdotool getdisplaygeometry >/dev/null 2>&1; }
bare_session_start() {
    local step=84-bare-session-start file="$ROOT/doc/pdf.js/test/pdfs/bug1815476.pdf" start hung=0 held=""
    local child extra
    [ -f "$file" ] || { verdict "$step" "not offered" "doc/pdf.js is not checked out"; return; }
    [ -n "$APP" ] && { kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""; }
    local bare=$(( ${DISPLAY_NUMBER#:} + 50 ))
    local -x DISPLAY=":$bare"
    x_free "$bare" || { verdict "$step" wrong "display $DISPLAY is another server's"; return; }
    Xvfb "$DISPLAY" -screen 0 1400x1100x24 -nolisten tcp >/dev/null 2>&1 &
    local server=$!
    wait_for 10 display_up ||
        { x_stop "$server" "$bare"; verdict "$step" wrong "no X server came up on $DISPLAY"; return; }
    for start in $(seq 1 "$BARE_STARTS"); do
        LOG="$OUT/$WINDOW.bare-$start.log"
        if [ "$WINDOW" = quorra-qt ]; then
            env -u DBUS_SESSION_BUS_ADDRESS -u XDG_RUNTIME_DIR -u RAYON_NUM_THREADS QT_XCB_NO_XI2=1 \
                "$BIN/$WINDOW" "${SIDE[@]}" --trace="$LAUNCH_TRACE" "$file" > "$LOG" 2>&1 &
        else
            env -u DBUS_SESSION_BUS_ADDRESS -u XDG_RUNTIME_DIR -u RAYON_NUM_THREADS \
                "$BIN/$WINDOW" "${SIDE[@]}" --trace="$LAUNCH_TRACE" "$file" > "$LOG" 2>&1 &
        fi
        APP=$!
        if ! wait_for 10 first_frame; then
            hung=$((hung + 1))
            for child in $(pgrep -P "$APP"); do
                extra=$(find "/proc/$child/fd" -mindepth 1 -maxdepth 1 -printf '%f\n' 2>/dev/null |
                    awk '$1 > 2' | sort -n | paste -sd, -)
                [ -n "$extra" ] && held="$held $(cat "/proc/$child/comm" 2>/dev/null) holds $extra;"
            done
        fi
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
    done
    x_stop "$server" "$bare"
    if [ "$hung" -eq 0 ]; then
        verdict "$step" works "$BARE_STARTS of $BARE_STARTS starts with no session bus said their first frame"
    else
        verdict "$step" wrong "$hung of $BARE_STARTS starts with no session bus said no first frame in 10 s:${held:- no child held a descriptor beyond the standard three}"
    fi
}

# ISO 19005's conversion, in all four windows (ADR 1954): each launched with `--archive
# 2b:at-least-a-scan` and Shift+A pressed on the page, over two documents. The drive's own fixture
# names a standard 14 font with no descriptor, which the converter gives the face this reader draws
# it from and says so by name (ADR 2146); a one-page rectangle converts with nothing to say. The
# three that convert say the profile once, the report's lines per site, and the file written beside
# the document — read back here for its header and its `pdfaid:part`; the confined window says it
# converts nothing, because a conversion reads the whole document again outside its worker.
archive_fixture() { # path [entries]: one page, one filled rectangle, nothing PDF/A-2b refuses; entries for the catalog
    python3 - "$1" "${2:-}" <<'PY'
import sys
content = b"0 0 1 rg 10 10 50 50 re f"
objects = [b"<< /Type /Catalog /Pages 2 0 R %s >>" % sys.argv[2].encode(),
           b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
           b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>",
           b"<< /Length %d >>\nstream\n%s\nendstream" % (len(content), content)]
out = bytearray(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")
offsets = []
for number, body in enumerate(objects, 1):
    offsets.append(len(out))
    out += b"%d 0 obj\n%s\nendobj\n" % (number, body)
table = len(out)
out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objects) + 1)
for offset in offsets:
    out += b"%010d 00000 n \n" % offset
out += b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (len(objects) + 1, table)
open(sys.argv[1], "wb").write(out)
PY
}
# archive_in_steps: the archive's three steps by the keys of each window (ADR 11667), with nothing chosen at
# launch. Return goes through them, an arrow chooses in the second, what is lost is said before anything is
# written, and the file goes where it is offered; the next Shift+A is at the same choice and Escape leaves
# nothing. Then a document whose script no profile without a loss lets go: the third step asks, and the
# answer lets it go on.
archive_in_steps() {
    local step=archive-steps copy="$FIXTURES/drive-archive.pdfa-2b.pdf" from="$FIXTURES/drive-archive.pdf"
    local scripted="$FIXTURES/drive-archive-script.pdf" written
    if [ -z "$BUS" ]; then verdict "$step" manual "no accessibility bus"; return; fi
    press() { in_front; xdotool key --delay 300 "$@"; sleep 0.5; }
    # An arrow chooses in the two toolkits, and goes to what the space bar chooses in quorra's card.
    next_way() { if [ "$WINDOW" = quorra ]; then press Down space; else press Down; fi; }
    [ -f "$from" ] || archive_fixture "$from"
    archive_fixture "$scripted" "/OpenAction << /S /JavaScript /JS (a) >>"
    rm -f "$copy"
    launch "$from"
    coordinates
    click $PAGE
    key shift+a
    if ! wait_for 20 named "It looks the same in fifty years"; then
        shot "$step-what"; verdict "$step-what" wrong "the steps do not come up: $LOG"; return
    fi
    shot "$step-what"
    press Return
    if wait_for 10 named "No loss at all"; then
        verdict "$step-what" works "Return went on to what may be lost"
    else
        verdict "$step-what" wrong "Return did not go on"; return
    fi
    next_way
    shot "$step-may"
    press Return
    if wait_for 120 named "The archive is ready" && [ ! -e "$copy" ]; then
        verdict "$step-ready" works "converted, and nothing written yet"
    else
        shot "$step-ready"; verdict "$step-ready" wrong "no archive is ready, or a file is there already"; return
    fi
    shot "$step-ready"
    written=$(lines)
    press Return; sleep 1; shot "$step-place"; press Return
    if wait_for 30 said_since "$written" "Written: drive-archive.pdfa-2b.pdf, " && wait_for 10 test -s "$copy" && grep -aq 'pdfaid:part' "$copy"; then
        verdict "$step-saved" works "$(stat -c %s "$copy") bytes where it was offered"
    else
        shot "$step-saved"; verdict "$step-saved" wrong "no archive at $copy: $LOG"
    fi
    rm -f "$copy"
    key shift+a
    wait_for 20 named "It looks the same in fifty years"
    # The bus names the rows before the first paint, and a key before that is not the dialogue's (ADR 10370).
    sleep 1
    press Return Return
    if wait_for 120 named "The archive is ready" && named "2. What may be lost?" "As shown"; then
        press Escape
        if [ ! -e "$copy" ] && ! named "3. What will be lost"; then
            verdict "$step-again" works "the steps began on the last choice, and Escape wrote nothing"
        else
            verdict "$step-again" wrong "still up, or a file was written"
        fi
    else
        shot "$step-again"; verdict "$step-again" wrong "the last choice does not stand there"
    fi

    launch "$scripted"
    coordinates
    click $PAGE
    key shift+a
    wait_for 20 named "It looks the same in fifty years"
    # The bus names the rows before the first paint, and a key before that is not the dialogue's (ADR 10370).
    sleep 1
    press Return Return
    if ! wait_for 120 named "Something stands in the way"; then
        shot "$step-asks"; verdict "$step-asks" wrong "the third step does not ask"; return
    fi
    shot "$step-asks"
    if [ "$WINDOW" = quorra ]; then press Down Down space; else press Tab Tab space; fi
    if wait_for 120 named "The archive is ready"; then
        verdict "$step-asks" works "asked what to do, and the answer let it go on"
    else
        verdict "$step-asks" wrong "the answer did not let it go on"
    fi
    shot "$step-answered"
    # The step, what is lost, that no page looks different, the tick and the command, in this order.
    wait_for 60 named "No page looks different"
    if [ "$WINDOW" = quorra ]; then press Down Down Down Down space; else press Tab Tab Tab Tab space; fi
    # A toolkit's window publishes the sentence by itself, and quorra's card the whole row.
    told() { named "The command is copied" || named "Copy as a command" "The command is copied"; }
    if wait_for 10 told \
        && [ -s "$XDG_CONFIG_HOME/quorra/archive-profiles/no-data-loss-with-answers.toml" ]; then
        verdict "$step-command" works "the command is copied, and the answers it names are a profile"
    else
        verdict "$step-command" wrong "no command is copied, or the answers are in no profile"
    fi
    shot "$step-command"
    rm -rf "$XDG_CONFIG_HOME/quorra/archive-profiles"
}
seen_fixture() { # path: four pages, a small picture that is to be smoothed on the first and the third
    python3 - "$1" <<'PY'
import sys
picture = b"<< /Type /XObject /Subtype /Image /Width 2 /Height 2 /BitsPerComponent 8 /ColorSpace /DeviceGray " \
          b"/Interpolate true /Length 4 >>\nstream\n\x00\xff\xff\x00\nendstream"
pages = [b"q 300 0 0 300 50 400 cm /P Do Q", b"0 0 1 rg 50 50 200 200 re f"] * 2
kids = b" ".join(b"%d 0 R" % (4 + 2 * at) for at in range(len(pages)))
objects = [b"<< /Type /Catalog /Pages 2 0 R >>",
           b"<< /Type /Pages /Kids [%s] /Count %d /MediaBox [0 0 500 800] "
           b"/Resources << /XObject << /P 3 0 R >> >> >>" % (kids, len(pages)),
           picture]
for at, content in enumerate(pages):
    objects.append(b"<< /Type /Page /Parent 2 0 R /Contents %d 0 R >>" % (5 + 2 * at))
    objects.append(b"<< /Length %d >>\nstream\n%s\nendstream" % (len(content), content))
out = bytearray(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")
offsets = []
for number, body in enumerate(objects, 1):
    offsets.append(len(out))
    out += b"%d 0 obj\n%s\nendobj\n" % (number, body)
table = len(out)
out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objects) + 1)
for offset in offsets:
    out += b"%010d 00000 n \n" % offset
out += b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (len(objects) + 1, table)
open(sys.argv[1], "wb").write(out)
PY
}
# page_seen STEP: the row the keyboard is on opens page 1 as it will be, the space bar held down shows it as it
# is now, and Escape goes back to the list and not out of the dialogue.
page_seen() {
    local step=$1
    press space
    if ! wait_for 20 named "Page 1 as it will be"; then
        shot "$step-page"; verdict "$step-page" wrong "the loss does not open its page"; return 1
    fi
    sleep 1
    shot "$step-page"
    in_front; xdotool keydown space; sleep 1
    shot "$step-held"
    if named "Page 1 as it is now"; then
        verdict "$step-held" works "the key shows the page as it is now"
    else
        verdict "$step-held" wrong "the key shows nothing else"
    fi
    xdotool keyup space; sleep 1
    named "Page 1 as it will be" || verdict "$step-let-go" wrong "it stays as it is now"
    press Escape
    if named "2 of 4 pages look different"; then
        verdict "$step-back" works "Escape went back to the list"
    else
        shot "$step-back"; verdict "$step-back" wrong "Escape did not go back"; return 1
    fi
    shot "$step-back"
}
# archive_seen: a loss and a page that looks different opened in the third step (ADR 11695), by the keys
# alone, in a window as it is launched and in the narrowest. The page is drawn as it will be, the space bar
# held down shows it as it is now, and Escape goes back to the list and not out of the dialogue.
archive_seen() {
    local step=archive-seen from="$FIXTURES/drive-seen.pdf" size
    if [ -z "$BUS" ]; then verdict "$step" manual "no accessibility bus"; return; fi
    press() { in_front; xdotool key --delay 300 "$@"; sleep 0.5; }
    seen_fixture "$from"
    launch "$from"
    coordinates
    for size in wide narrow; do
        if [ "$size" = narrow ]; then
            xdotool windowsize --sync "$(main_window)" 360 560; sleep 1.5
        else
            click $PAGE
        fi
        key shift+a
        if ! wait_for 20 named "It looks the same in fifty years"; then
            shot "$step-$size"; verdict "$step-$size" wrong "the steps do not come up: $LOG"; return
        fi
        # The bus names the rows before the first paint, and a key before that is not the dialogue's.
        sleep 1
        shot "$step-$size-what"
        press Return
        # An arrow chooses in the two toolkits, and goes to what the space bar chooses in quorra's card.
        if [ "$size" = wide ]; then
            if [ "$WINDOW" = quorra ]; then press Down space; else press Down; fi
        fi
        shot "$step-$size-may"
        press Return
        if ! wait_for 120 named "2 of 4 pages look different"; then
            shot "$step-$size"; verdict "$step-$size" wrong "no list of what looks different"; return
        fi
        sleep 1
        shot "$step-$size-list"
        # After the step's own row comes the loss.
        if [ "$WINDOW" = quorra ]; then press Down; else press Tab; fi
        page_seen "$step-$size" || return
        press Escape
    done
}
# A document behind §7.6.4.1's password converts under the password its prompt was given (ADR
# 1967): the conversion gets past the open — the drive's fixture is then refused by name for its
# standard 14 font, as `drive.pdf` is — where before it stopped at the password.
archive_with_a_password() {
    local copy mark prompt said px py
    copy="$OUT/$WINDOW-drive-password.pdf"
    cp "$FIXTURES/drive-password.pdf" "$copy"
    rm -f "${copy%.pdf}.pdfa-2b.pdf"
    LAUNCHED=a_window launch "$copy" --archive 2b:at-least-a-scan
    sleep 1
    prompt=$(xdotool search --onlyvisible --pid "$APP" | tail -1)
    xdotool windowraise "$prompt" 2>/dev/null
    [ "$WINDOW" = quorra-qt ] && { read -r px py <<< "$(xdotool getwindowgeometry --shell "$prompt" | awk -F= '/^[XY]=/{printf "%s ", $2}')"; xdotool mousemove $((px + 240)) $((py + 60)) click 1; }
    xdotool windowfocus --sync "$prompt" 2>/dev/null; xdotool type --delay 300 drive; xdotool key Return
    wait_for 10 title_has "page 1 of 1"
    mark=$(lines)
    coordinates
    click $PAGE
    key shift+a
    wait_for 120 said_since "$mark" "under the profile \"at-least-a-scan\": wrote\|no PDF/A-2b file was written"
    shot 88-archive-password
    said=$(tail -n "+$((mark + 1))" "$LOG" | grep -o "refused: [a-z-]*/[a-z0-9/-]*\|converted to PDF/A-2b under the profile \"at-least-a-scan\": wrote [0-9]* bytes" | head -1)
    # ISO 19005-2 section 6.1.3's site is judged only on a file that was decrypted.
    if said_since "$mark" "cannot convert" || ! said_since "$mark" "file-structure/no-encryption"; then
        verdict 88-archive-password wrong "the conversion stopped before the report: $LOG"
    elif [ -n "$said" ]; then
        verdict 88-archive-password works "opened with the kept password; $said"
    else
        verdict 88-archive-password wrong "no verdict line: $LOG"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}
archive_converted() {
    local file copy written mark sites said step
    for file in "$FIXTURES/drive.pdf" "$FIXTURES/drive-archive.pdf"; do
        [ -f "$FIXTURES/drive-archive.pdf" ] || archive_fixture "$FIXTURES/drive-archive.pdf"
        copy="$OUT/$WINDOW-$(basename "$file")"
        written="${copy%.pdf}.pdfa-2b.pdf"
        step=88-archive; [ "$file" = "$FIXTURES/drive.pdf" ] && step=88-archive-substituted
        cp "$file" "$copy"
        rm -f "$written"
        launch "$copy" --archive 2b:at-least-a-scan
        mark=$(lines)
        coordinates
        [ "$WINDOW" != quorra-confined ] && click $PAGE
        key shift+a
        # The conversion validates the document twice in quorra-transform-worker, the confined
        # window's too (ADR 4444); the ceiling is far above the seconds either fixture takes, for a
        # neighbour's build.
        wait_for 120 said_since "$mark" "under the profile \"at-least-a-scan\": wrote\|no PDF/A-2b file was written"
        shot "$step"
        sites=$(tail -n "+$((mark + 1))" "$LOG" | grep -c "place(s)\|already met\|^note:       ")
        said=$(tail -n "+$((mark + 1))" "$LOG" | grep -o "converted to PDF/A-2b under the profile \"at-least-a-scan\": wrote [0-9]* bytes\|no PDF/A-2b file was written.*" | head -1)
        if ! said_since "$mark" "converting to PDF/A-2b under the profile \"at-least-a-scan\""; then
            verdict "$step" wrong "the profile was never said: $LOG"
        elif [ "$step" = 88-archive ] && [ -f "$written" ] && head -c 5 "$written" | grep -q '%PDF-' &&
            grep -aq 'pdfaid:part' "$written" && [ -n "$said" ]; then
            verdict "$step" works "$said, $sites report line(s) before it"
        elif [ "$step" = 88-archive-substituted ] && [ -f "$written" ] && head -c 5 "$written" | grep -q '%PDF-' &&
            grep -aq 'pdfaid:part' "$written" && [ -n "$said" ] &&
            said_since "$mark" "Helvetica (resource F1) is drawn from"; then
            verdict "$step" works "$(tail -n "+$((mark + 1))" "$LOG" | grep -o 'Helvetica (resource F1) is drawn from [A-Za-z ]*' | head -1); $said"
        else
            verdict "$step" wrong "${said:-no verdict line}: $LOG"
        fi
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
    done
    [ "$WINDOW" = quorra-confined ] && return
    archive_with_a_password
}

# --- steps 97–99: §12.4.4's presentation pump (ADR 2300) ------------------------------------------
# presentation_fixture FILE SECONDS MODE: three slides, red, blue and green, the first two displayed
# for SECONDS each (§12.4.4.1's `/Dur`) and the third with none, so a presentation ends on it; MODE
# `FullScreen` states Table 29's `/PageMode /FullScreen` in the catalog, and `-` states none.
presentation_fixture() {
    [ -s "$1" ] || python3 - "$1" "$2" "$3" <<'PY2'
import sys, pikepdf
from pikepdf import Name, Dictionary
pdf = pikepdf.new()
for colour, dur in ((b"1 0 0", float(sys.argv[2])), (b"0 0 1", float(sys.argv[2])), (b"0 0.6 0", None)):
    page = Dictionary(Type=Name.Page, MediaBox=[0, 0, 640, 480],
                      Contents=pdf.make_stream(colour + b" rg 0 0 640 480 re f"))
    if dur is not None:
        page.Dur = dur
    pdf.pages.append(pikepdf.Page(page))
if sys.argv[3] == "FullScreen":
    pdf.Root.PageMode = Name.FullScreen
pdf.save(sys.argv[1])
PY2
}
# page_of ID: the page the title of window ID says it shows — `page N of` — or 0; by the window's id
# rather than `title`'s search, because a window unmapped is not one `--onlyvisible` finds.
page_of() { xdotool getwindowname "$1" 2>/dev/null | grep -o 'page [0-9]* of' | head -1 | grep -o '[0-9]*' || echo 0; }
# pages_seen ID SECONDS: the pages window ID's title named over SECONDS, each change once, in order;
# a title naming no page yet — the file's name alone, before the first caption — is not a page.
pages_seen() {
    local id=$1 until=$(( ${EPOCHREALTIME/[.,]/} + $2 * 1000000 )) page last= seen=
    while [ "${EPOCHREALTIME/[.,]/}" -lt "$until" ]; do
        page=$(page_of "$id")
        [ "$page" != 0 ] && [ "$page" != "$last" ] && { seen="$seen $page"; last=$page; }
        [ "$page" = 3 ] && break
        sleep 0.1
    done
    echo "${seen# }"
}
# present_now: `p` pressed once, with no settle after it — the settle `key` takes is a second of a
# slide — and the window's own line that it presents (trap 120).
present_now() {
    local mark
    mark=$(lines)
    xdotool windowfocus --sync "$(main_window)" 2>/dev/null; xdotool key p
    wait_for 5 said_since "$mark" "[Tt]his is shown on the whole screen"
}
# --- step 97: a presentation advances on the pump's tick: `p`, and §12.4.4.1's `/Dur 1` turns the
# first two slides in about two seconds in every window (ADR 2300).
presentation_advances() {
    local step=97-presentation-advances file="$FIXTURES/drive-present.pdf" id seen began took
    presentation_fixture "$file" 1 -
    launch "$file"
    id=$(main_window)
    began=${EPOCHREALTIME/[.,]/}
    if ! present_now; then
        verdict "$step" wrong "no line said the window presents after p"
    else
        seen=$(pages_seen "$id" 8)
        took=$(( (${EPOCHREALTIME/[.,]/} - began) / 100000 ))
        if [ "$seen" = "1 2 3" ]; then
            verdict "$step" works "the title named pages $seen, page 3 at $((took / 10)).$((took % 10)) s after p"
        else
            verdict "$step" wrong "the title named pages ${seen:-none} in 8 s after p"
        fi
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}
# iconify ID, deiconify ID: hides window ID and shows it again. An unmap in every window; in
# `quorra` the unmap is preceded by `_NET_WM_STATE_HIDDEN` added to the window's `_NET_WM_STATE`,
# which is what a window manager states of a window it iconifies and what winit reads, and the state
# is put back as it was before the map (ADR 2317).
ICONIFIED_STATE=
iconify() {
    if [ "$WINDOW" = quorra ]; then
        ICONIFIED_STATE=$(xprop -id "$1" _NET_WM_STATE 2>/dev/null | sed -n 's/^_NET_WM_STATE(ATOM) = //p' | tr -d ' ')
        xprop -id "$1" -f _NET_WM_STATE 32a -set _NET_WM_STATE \
            "${ICONIFIED_STATE:+$ICONIFIED_STATE,}_NET_WM_STATE_HIDDEN"
    fi
    xdotool windowunmap --sync "$1"
}
deiconify() {
    if [ "$WINDOW" = quorra ]; then
        if [ -n "$ICONIFIED_STATE" ]; then
            xprop -id "$1" -f _NET_WM_STATE 32a -set _NET_WM_STATE "$ICONIFIED_STATE"
        else
            xprop -id "$1" -remove _NET_WM_STATE
        fi
    fi
    xdotool windowmap --sync "$1"
}
# --- step 98: a hidden window parks its presentation. `p` on slides of two seconds, the window
# unmapped at once for four seconds and mapped again: the title still names page 1 when it comes
# back, because a page nobody could see was not displayed (§12.4.4.1), and page 2 follows within
# its two seconds of display. Under no window manager an unmap is GDK's minimised state and Qt's
# unexposed window, so both toolkits are driven by it. `quorra`'s winit hears of no unmap, and reads
# X11's minimised state as `_NET_WM_STATE_HIDDEN` — so it is iconified the way a window manager
# iconifies a window: the state stated, then the unmap, and back in the other order (ADR 2317).
presentation_hidden() {
    local step=98-presentation-hidden file="$FIXTURES/drive-present-hidden.pdf" id hidden shown took
    if [ "$WINDOW" = quorra ] && ! command -v xprop >/dev/null; then
        verdict "$step" "not offered" "no xprop to state the window minimised, which is what this window reads"
        return
    fi
    presentation_fixture "$file" 2 -
    launch "$file"
    id=$(main_window)
    if ! present_now; then
        verdict "$step" wrong "no line said the window presents after p"
    else
        iconify "$id"
        sleep 4
        hidden=$(page_of "$id")
        deiconify "$id"
        local began=${EPOCHREALTIME/[.,]/}
        wait_for 6 eval '[ "$(page_of "$id")" = 2 ]'
        shown=$(page_of "$id")
        took=$(( (${EPOCHREALTIME/[.,]/} - began) / 100000 ))
        if [ "$hidden" = 1 ] && [ "$shown" = 2 ]; then
            verdict "$step" works "page 1 after four seconds hidden, page 2 $((took / 10)).$((took % 10)) s after the window came back"
        else
            verdict "$step" wrong "page $hidden after four seconds hidden, page $shown $((took / 10)).$((took % 10)) s after it came back"
        fi
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}
# --- step 99: a document opened behind a presentation leaves its clock running. A deck whose catalog
# states Table 29's `/PageMode /FullScreen` opens presenting, and a second file named after it opens
# beside it in a tab of its own, taking the front only to give it back (ADR 1303): the deck still
# turns its slides, in about two seconds.
presentation_behind() {
    local step=99-presentation-behind file="$FIXTURES/drive-present-deck.pdf" id seen beside
    presentation_fixture "$file" 1 FullScreen
    launch "$FIXTURES/drive.pdf" "$file" --full-screen=enter
    id=$(main_window)
    seen=$(pages_seen "$id" 8)
    beside=$(said "drive.pdf opened beside")
    if [ "$seen" = "1 2 3" ] && [ "${beside:-0}" -ge 1 ]; then
        verdict "$step" works "the deck's title named pages $seen with drive.pdf opened beside it"
    elif [ "${beside:-0}" -lt 1 ]; then
        verdict "$step" wrong "drive.pdf was not said to open beside the deck; pages ${seen:-none}"
    else
        verdict "$step" wrong "the deck's title named pages ${seen:-none} in 8 s with drive.pdf opened beside it"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}
# --- step 100: a tab changed while a presentation runs parks the one left (ADRs 2200, 2300 §3). No
# key changes the tab while presenting — Table 29's `FullScreen` shows no strip of documents, and
# `viewer_host::keys` takes Ctrl + Tab away with it — so the deck changes it itself: its first slide
# (`/Dur 4`) is one link over the page, §12.6.4.3's go-to with Table 203's `/NewWindow true`,
# clicked under `--remote-documents=open`. The file it names opens beside the deck in front, and
# under its own mode, which is not full screen; four seconds later Ctrl + Tab brings the deck back,
# full screen again, on the slide it left — the four seconds behind were not displayed, so that
# slide's remaining time is still owed, and its next slide follows no sooner than a second later.
presentation_switched_fixture() {
    [ -s "$1" ] && [ -s "$2" ] && return
    python3 - "$1" "$2" <<'PY2'
import os, sys, pikepdf
from pikepdf import Name, Dictionary, Array, String
deck, other = sys.argv[1], sys.argv[2]
pdf = pikepdf.new()
for colour, dur in ((b"1 0 0", 4.0), (b"0 0 1", 2.0), (b"0 0.6 0", None)):
    page = Dictionary(Type=Name.Page, MediaBox=[0, 0, 640, 480],
                      Contents=pdf.make_stream(colour + b" rg 0 0 640 480 re f"))
    if dur is not None:
        page.Dur = dur
    pdf.pages.append(pikepdf.Page(page))
link = pdf.make_indirect(Dictionary(
    Type=Name.Annot, Subtype=Name.Link, Rect=Array([0, 0, 640, 480]), Border=Array([0, 0, 0]),
    A=Dictionary(S=Name.GoToR, F=String(os.path.basename(other)), D=Array([0, Name.Fit]),
                 NewWindow=True)))
pdf.pages[0].obj.Annots = Array([link])
pdf.Root.PageMode = Name.FullScreen
pdf.save(deck)
target = pikepdf.new()
for _ in range(2):
    target.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 612, 792],
                                                Contents=target.make_stream(b""))))
target.save(other)
PY2
}
# PRESENTED_ON, PRESENTED_OFF: the line each window traces when the core is told the mode — the
# toolkits' `Present(On)` under `events`, `quorra`'s `presentation On`.
PRESENTED_ON='Present(On)\|presentation On '
PRESENTED_OFF='Present(Off)\|presentation Off '
presentation_switched() {
    local step=100-presentation-switched file="$FIXTURES/drive-present-switch.pdf"
    local other="$FIXTURES/drive-present-switch-target.pdf" id began turned=- seen X Y WIDTH HEIGHT
    local mark beside=presenting back=windowed
    presentation_switched_fixture "$file" "$other"
    launch "$file" --remote-documents=open --full-screen=enter
    id=$(main_window)
    if ! wait_for 5 eval '[ "$(page_of "$id")" = 1 ] && said_since 0 "$PRESENTED_ON"'; then
        verdict "$step" wrong "the deck did not open presenting on slide 1: $(title)"
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    mark=$(lines)
    eval "$(xdotool getwindowgeometry --shell "$id" | grep -E '^(X|Y|WIDTH|HEIGHT)=')"
    xdotool mousemove $((X + WIDTH / 2)) $((Y + HEIGHT / 2)) click 1
    if ! wait_for 10 title_has "of 2"; then
        shot "$step"
        verdict "$step" wrong "the link opened nothing in front of the deck: $(title)"
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    # The file in front states no page mode, so the core is told the presentation is off.
    wait_for 5 said_since "$mark" "$PRESENTED_OFF" && beside=windowed
    shot "$step-beside"
    sleep 4
    if ! title_has "of 2"; then
        verdict "$step" wrong "four seconds after the link the title is $(title)"
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    mark=$(lines)
    xdotool windowfocus --sync "$id" 2>/dev/null; xdotool key ctrl+Tab
    began=${EPOCHREALTIME/[.,]/}
    wait_for 5 eval '[ "$(page_of "$id")" != 0 ] && ! title_has "of 2"'
    wait_for 3 said_since "$mark" "$PRESENTED_ON" && back=presenting
    seen=$(page_of "$id")
    # The slide it left, and how long after its return the next one comes: the four seconds
    # behind were not displayed, so most of the slide's /Dur 4 is still owed.
    if wait_for 8 eval '[ "$(page_of "$id")" = 2 ]'; then
        turned=$(( (${EPOCHREALTIME/[.,]/} - began) / 100000 ))
        seen="$seen 2"
        wait_for 4 eval '[ "$(page_of "$id")" = 3 ]' && seen="$seen 3"
    fi
    shot "$step"
    if [ "$beside $back" = "windowed presenting" ] && [ "$seen" = "1 2 3" ] \
            && [ "$turned" != - ] && [ "$turned" -ge 10 ]; then
        verdict "$step" works "the file beside in front with the presentation off for four seconds; Ctrl + Tab brought the deck back presenting on slide 1, slide 2 $((turned / 10)).$((turned % 10)) s later, then 3"
    else
        verdict "$step" wrong "the file beside in front $beside; the deck back $back on pages ${seen:-none}, slide 2 at ${turned} tenths of a second"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}
# --- step 105: Table 147's /FitWindow, read back from what the window says of its page area (ADRs
# 1429, 2225, 2308). A page of 300 by 200 points, drawn at the width of the page area as every window
# opens a page, is three units wide for every two tall, so a page area fitted to it has that shape and
# the windows' default size does not. The toolkits' geometry record names the page area itself
# (`PDFVIEWER_ZOOM_PROBE`); `quorra`'s is the extent it last told the core, which is its window less the
# row of tools and the line above the page (ADR 11297).
# The control states no /FitWindow and is read the same way: a shape it shares would be no witness.
fit_fixture() { # FILE fit|-
    [ -s "$1" ] || python3 - "$1" "$2" <<'PY2'
import sys, pikepdf
from pikepdf import Name, Dictionary
pdf = pikepdf.new()
pdf.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 300, 200],
                                         Contents=pdf.make_stream(b"0 0 1 rg 0 0 300 200 re f"))))
if sys.argv[2] == "fit":
    pdf.Root.ViewerPreferences = Dictionary(FitWindow=True)
pdf.save(sys.argv[1])
PY2
}
# page_area: "WIDTH HEIGHT" of the page area in logical pixels, from the last geometry record the
# window wrote, or from the last `resize` `quorra` traced; "0 0" where there is none.
page_area() {
    if [ "$WINDOW" = quorra ]; then
        local said
        said=$(grep -o ' resize [0-9]*x[0-9]* at ' "$LOG" 2>/dev/null | tail -1 | grep -o '[0-9]*x[0-9]*')
        said=${said:-0x0}
        echo "${said/x/ }"
        return
    fi
    grep -o 'zoom-record {.*"kind":"geometry".*' "$LOG" 2>/dev/null | tail -1 | python3 -c '
import json, sys
line = sys.stdin.read().strip()
record = json.loads(line.split(" ", 1)[1]) if line else {}
print(round(record.get("content_width_logical", 0)), round(record.get("content_height_logical", 0)))'
}
# three_by_two WIDTH HEIGHT: whether the height is two thirds of the width, within two pixels.
three_by_two() { [ "$1" -gt 0 ] && [ $((3 * $2 - 2 * $1)) -le 6 ] && [ $((2 * $1 - 3 * $2)) -le 6 ]; }
fit_window() {
    local step=105-fit-window file="$FIXTURES/drive-fit.pdf" control="$FIXTURES/drive-fit-control.pdf"
    local fitted unfitted
    fit_fixture "$file" fit
    fit_fixture "$control" -
    PDFVIEWER_ZOOM_PROBE=1 launch "$control"
    sleep 2
    unfitted=$(page_area)
    PDFVIEWER_ZOOM_PROBE=1 launch "$file"
    wait_for 8 eval 'three_by_two $(page_area)'
    fitted=$(page_area)
    shot "$step"
    if three_by_two $fitted && ! three_by_two $unfitted; then
        verdict "$step" works "the page area ${fitted/ /x} for a 300 by 200 page, where the control's is ${unfitted/ /x}"
    else
        verdict "$step" wrong "the page area ${fitted/ /x} with /FitWindow and ${unfitted/ /x} without it"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}
# --- step 106: a question a document raises while the window presents waits until the presentation
# ends (Table 29's "or any other window visible", ADR 2309). A deck stating `/PageMode /FullScreen`
# whose slide is one link to a URI, under `--links=ask`: the click is said to wait, and Escape brings
# the question up, answered "Do not". `quorra` holds its card by the same rule (ADR 2329).
held_fixture() {
    [ -s "$1" ] || python3 - "$1" <<'PY2'
import sys, pikepdf
from pikepdf import Name, Dictionary, Array, String
pdf = pikepdf.new()
pdf.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 640, 480],
                                         Contents=pdf.make_stream(b"1 0 0 rg 0 0 640 480 re f"))))
link = pdf.make_indirect(Dictionary(
    Type=Name.Annot, Subtype=Name.Link, Rect=Array([0, 0, 640, 480]), Border=Array([0, 0, 0]),
    A=Dictionary(S=Name.URI, URI=String("https://example.org/held"))))
pdf.pages[0].obj.Annots = Array([link])
pdf.Root.PageMode = Name.FullScreen
pdf.save(sys.argv[1])
PY2
}
presentation_held() {
    local step=106-presentation-held file="$FIXTURES/drive-present-held.pdf" X Y WIDTH HEIGHT
    held_fixture "$file"
    launch "$file" --links=ask --full-screen=enter
    # The toolkits' trace of the core told its mode, under `events`, and `quorra`'s own line.
    if ! wait_for 5 said_since 0 "$PRESENTED_ON"; then
        verdict "$step" wrong "the deck did not open presenting: $(title)"
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    MARK=$(lines)
    eval "$(xdotool getwindowgeometry --shell "$(main_window)" | grep -E '^(X|Y|WIDTH|HEIGHT)=')"
    xdotool mousemove $((X + WIDTH / 2)) $((Y + HEIGHT / 2)) click 1
    if ! wait_for 5 said_since "$MARK" "a question waits until the presentation ends"; then
        shot "$step"
        verdict "$step" wrong "the click on the link said no question waits: $LOG"
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        return
    fi
    shot "$step-held"
    key Escape
    if link_answer "$step" no "declined — you answered"; then
        verdict "$step" works "held while presenting, put up after Escape and answered: $(tail -n "+$((MARK + 1))" "$LOG" | grep -m1 -o 'link: declined — [^.]*')"
    fi
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}
# union_fixture FILE: the drive's own folding strokes — five circles of radius one to three points
# stroked eight points wide with round joins, each bending more tightly than its half-width and so
# measured from the union of its pieces (ADR 1348) — written to FILE where nothing is there yet.
# Five rather than one because which of them the union measures moves with the magnification, and
# three or more are at every window width from 609 to 1300 device pixels.
# --- step 107: a document that opens full screen asks first (ADR 3991) ---------------------------
# presentation_asked: the held step's deck, whose catalog states Table 29's /PageMode /FullScreen,
# opened at the default level: nothing is presented until the question is answered, a yes presents
# and a no leaves the document in the window.
presentation_asked() {
    local file="$FIXTURES/drive-present-held.pdf" answer step wanted
    held_fixture "$file"
    for answer in yes no; do
        step=107-presentation-asked-$answer
        wanted="$PRESENTED_ON"
        [ "$answer" = no ] && wanted="the document stays in the window — you answered"
        launch "$file"
        MARK=0
        sleep 1.5
        if said_since 0 "$PRESENTED_ON"; then
            verdict "$step" wrong "the document took the screen before the question was answered"
        elif link_answer "$step" "$answer" "$wanted"; then
            verdict "$step" works "asked, held in the window, answered $answer: $(grep -m1 -o "$wanted" "$LOG")"
        fi
        kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
    done
}
union_fixture() {
    [ -s "$1" ] || python3 - "$1" <<'PY2'
import sys, pikepdf
from pikepdf import Name, Dictionary
def circle(cx, cy, r):
    k = 0.5523 * r
    return (f"{cx + r} {cy} m {cx + r} {cy + k} {cx + k} {cy + r} {cx} {cy + r} c "
            f"{cx - k} {cy + r} {cx - r} {cy + k} {cx - r} {cy} c "
            f"{cx - r} {cy - k} {cx - k} {cy - r} {cx} {cy - r} c "
            f"{cx + k} {cy - r} {cx + r} {cy - k} {cx + r} {cy} c h S\n")
body = "8 w 1 j 1 J 0 G\n" + "".join(circle(60 + 70 * i, 200, r)
                                     for i, r in enumerate((1.0, 1.3, 1.7, 2.2, 2.9)))
pdf = pikepdf.new()
pdf.pages.append(pikepdf.Page(Dictionary(Type=Name.Page, MediaBox=[0, 0, 400, 400],
                                         Contents=pdf.make_indirect(pikepdf.Stream(pdf, body.encode())))))
pdf.save(sys.argv[1])
PY2
}
# union_scan_fixture IN OUT: IN's page with a 2000 by 2000 white image under its strokes — twelve
# million decoded samples, past the four bytes a pixel of the page's raster at this window — written
# to OUT where nothing is there yet.
union_scan_fixture() {
    [ -s "$2" ] || python3 - "$1" "$2" <<'PY2'
import sys, zlib, pikepdf
from pikepdf import Name, Dictionary
pdf = pikepdf.open(sys.argv[1])
page = pdf.pages[0]
image = pikepdf.Stream(pdf, zlib.compress(b"\xff" * (2000 * 2000 * 3)))
image.Type, image.Subtype, image.Width, image.Height = Name.XObject, Name.Image, 2000, 2000
image.ColorSpace, image.BitsPerComponent, image.Filter = Name.DeviceRGB, 8, Name.FlateDecode
page.Resources = Dictionary(XObject=Dictionary(Im0=image))
under = pikepdf.Stream(pdf, b"q 400 0 0 400 0 0 cm /Im0 Do Q\n")
page.Contents = pdf.make_indirect(pikepdf.Array([pdf.make_indirect(under), page.Contents]))
pdf.save(sys.argv[2])
PY2
}
# A mark the union declines is said to the reader (ADR 2290): the drive's folding stroke, launched
# with ADR 2280's open row planted where the union checks it — a fault no input can produce, so it
# is planted, `PDFVIEWER_PLANT_OPEN_ROW` — and once without it, the control that must stay silent
# (trap 13). Planted, the window prints the condition's sentence for page 1 and its title names
# the page; unplanted, neither. Every window is launched under `--cpu`, since only the processor
# measures a mark by its union and the toolkit windows' device lane would take the page. The
# confined window is given the same strokes over a page-wide image whose samples outweigh the page's
# pixels, so its worker draws the page as pixels (ADR 0607) and the title names it from the frames
# that say the draw declined (ADR 2316); a page its own drawing thread drew it names as the others do.
union_declined() {
    local file="$FIXTURES/drive-union.pdf" step=89-union-declined said title control quiet=yes title_pattern
    local said_pattern="a row of its boundary did not close" arguments
    union_fixture "$file"
    if [ "$WINDOW" = quorra-confined ]; then
        file="$FIXTURES/drive-union-scan.pdf"
        union_scan_fixture "$FIXTURES/drive-union.pdf" "$file"
    fi
    arguments=(--cpu)
    export PDFVIEWER_PLANT_OPEN_ROW=1
    launch "$file" "${arguments[@]}"
    unset PDFVIEWER_PLANT_OPEN_ROW
    wait_for 20 said_since 0 "$said_pattern"
    case "$WINDOW" in
        quorra) title_pattern="incomplete: [0-9]* item(s) not drawn" ;;
        *) title_pattern="fine edges drawn a little coarser on page 1" ;;
    esac
    wait_for 5 eval 'title | grep -q -- "$title_pattern"'
    shot "$step"
    said=$(grep -o "a mark of [0-9]* pieces.*$said_pattern" "$LOG" | head -1)
    title=$(title)
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
    launch "$file" "${arguments[@]}"
    sleep 2
    control=$(title)
    grep -q -- "$said_pattern" "$LOG" && quiet=no
    printf '%s' "$control" | grep -q -- "coarser\|incomplete" && quiet=no
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
    if [ -z "$said" ]; then
        verdict "$step" wrong "planted, the window never said the decline: $LOG"
    elif [ "$quiet" != yes ]; then
        verdict "$step" wrong "unplanted, the window said a decline all the same (title \"$control\"): $LOG"
    elif printf '%s' "$title" | grep -q -- "$title_pattern"; then
        verdict "$step" works "said \"${said:0:90}…\"; title \"$title\"; unplanted, silent"
    else
        verdict "$step" wrong "said the decline, and the title \"$title\" does not name it"
    fi
}

# The adapter a window drew on, read from the window's own trace and judged: the pin above is the
# environment the drive gave it, and only the window's own line says which device it took (ADR 2663,
# ADR 4049; CLAUDE.md: "the adapter a gate prints is the record of which device it drew on, never the
# environment it was given"). `quorra` and `quorra-confined` say it under `launch` as "rendering
# with ADAPTER"; the two toolkit windows say it under `frames` as "graphics device up in TIME:
# ADAPTER; ...". The adapter's description ends in its kind and backend, `(Cpu, Vulkan)` for
# lavapipe (`viewer_device::lane::software_adapter`), so a pin that did not take — a driver the
# loader would not start, a hardware card chosen all the same — is a red `device` verdict here, and
# the verdicts after it are then drawn somewhere this drive did not mean.
adapter_of_the_log() {
    case "$WINDOW" in
        quorra|quorra-confined) sed -n 's/^.*rendering with //p' "$LOG" | head -1 ;;
        *) sed -n 's/^.*graphics device up in [^ ]*: \(.*\)$/\1/p' "$LOG" | sed 's/; .*$//' | head -1 ;;
    esac
}
adapter_said() { [ -n "$(adapter_of_the_log)" ]; }
device_drawn_on() {
    local adapter step=00-device
    local LAUNCH_TRACE=launch,frames
    launch "$FIXTURES/drive.pdf"
    wait_for 20 adapter_said
    adapter=$(adapter_of_the_log)
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
    case "$adapter" in
        "") verdict "$step" wrong "the window named no adapter, so the pin is unverified: $LOG" ;;
        *"(Cpu,"*) verdict "$step" works "$adapter" ;;
        *) verdict "$step" wrong "drew on $adapter, not on software Vulkan: $LOG" ;;
    esac
}

# The everyday errands of ADR 11126's table, each by mouse and by key, their steps counted (ADR
# 11298). A step is one click, one chord, or one thing typed with Enter; a drag is one too. An errand
# is `works` where its result is seen and it took no more steps than the table says, `wrong` where
# either fails, and `not offered` where this program has no command for it, so that a gap is a line.
STEPS_TAKEN=0
one_step() { STEPS_TAKEN=$((STEPS_TAKEN + 1)); }
by_click() { one_step; click "$1" "$2"; }
by_chord() { one_step; key "$1"; }
# Typed where the keyboard already is: a toolkit's search and its editor of a note are windows of
# their own, and giving the keyboard to the main window would take it from them.
by_typing() {
    one_step
    xdotool type --delay 300 "$1"
    xdotool key --delay 300 Return
    sleep 1.2
}
# Words typed into a note's box, and kept with Ctrl and Enter.
by_keeping() {
    one_step
    xdotool type --delay 300 "$1"
    xdotool key --delay 300 ctrl+Return
    sleep 1.2
}
by_drag() { # x y x y
    local x y
    one_step
    read -r x y <<< "$(origin)"
    xdotool mousemove $((x + $1)) $((y + $2)) mousedown 1
    sleep 0.2
    xdotool mousemove $((x + $3)) $((y + $4)) mouseup 1
    sleep 1.2
}
by_right_click() { # x y
    local x y
    one_step
    read -r x y <<< "$(origin)"
    xdotool mousemove $((x + $1)) $((y + $2)) click 3
    sleep 1.3
}
# in_front: the keyboard to the window that came up last, a dialogue where one is up, and its number in
# `asked_in`. A tooltip comes up last too, where the pointer rests on a button, and is no dialogue: it
# is a window the manager of windows is told to leave alone, which a dialogue is not.
in_front() {
    local window
    asked_in=$(main_window)
    for window in $(xdotool search --onlyvisible --pid "$APP" 2>/dev/null); do
        xwininfo -id "$window" 2>/dev/null | grep -q "Override Redirect State: no" && asked_in=$window
    done
    xdotool windowfocus --sync "$asked_in" 2>/dev/null; sleep 0.5
}
# begin: what follows is the errand, and what came before it was only the way to its start.
begin() { STEPS_TAKEN=0; ERRAND_MARK=$(lines); }
# done_in NAME MOST PATTERN: the errand's result, its line in the window's log, and its length.
done_in() {
    local step="errand-$1"
    if ! wait_for 10 said_since "$ERRAND_MARK" "$3"; then
        verdict "$step" wrong "no line \"$3\" after $STEPS_TAKEN steps: $LOG"
    elif [ "$STEPS_TAKEN" -gt "$2" ]; then
        verdict "$step" wrong "$STEPS_TAKEN steps, the table says $2"
    else
        verdict "$step" works "$STEPS_TAKEN steps of $2"
    fi
    shot "$step"
}
errands() {
    local -x XDG_CONFIG_HOME="$OUT/errands-config" XDG_STATE_HOME
    mkdir -p "$XDG_CONFIG_HOME/quorra"
    echo 'remember-files = off' > "$XDG_CONFIG_HOME/quorra/settings-more.txt"
    local field size width find command undo mark box line went found markup made typed
    local panel listed at ticked rows mark_them to_the_line blackened take_out where gone
    local undone fits go_to_page bar bar_note above ada reply noted answered
    local asked_in clean go="" signed state opens beside='(read-only)'
    # Where each control is in a window of 1380 by 900, measured, since the row stands still there.
    case "$WINDOW" in
        quorra)     field="160 18"; size="480 18"; width="535 82"; find="1161 18"; command="1360 18"
                    undo="551 18"; mark="629 18"; box="663 18"; line=138
                    bar_note=145; above=37; ada="800 230"; reply="860 300"
                    signed="1200 58"; state="490 441"; opens="454 535"
                    panel="18 18"; listed="112 50"
                    rows=("180 216" "75 252" "180 336" "75 346" "180 430" "75 440")
                    mark_them="1056 88"; to_the_line="F6 F6"
                    take_out="1148 88"; where="466 837"
                    go_to_page=ctrl+shift+n ;;
        quorra-gtk) field="45 874"; size="1308 874"; width="1301 583"; find="974 27"
                    command="1012 873"; undo="240 873"; mark="371 873"; box="329 873"; line=144
                    bar_note=185; above=52; ada="794 229"; reply="860 298"
                    signed="1150 71"; state="111 118"; opens="473 245"
                    panel="26 27"; listed="53 165"
                    rows=("200 200" "185 233" "200 319" "185 325" "200 410" "185 416")
                    mark_them="966 118"; to_the_line="F6"
                    take_out="1086 118"; where="434 292"
                    go_to_page=ctrl+l ;;
        quorra-qt)  field="157 41"; size="464 41"; width="368 74"; find="1001 41"; command="1090 41"
                    undo="531 41"; mark="600 41"; box="630 41"; line=157
                    bar_note=110; above=64; ada="795 244"; reply="864 298"
                    signed="1176 85"; state="104 87"; opens="383 254"
                    panel="20 41"; listed="15 240"
                    rows=("180 182" "102 216" "180 289" "102 300" "180 373" "102 384")
                    mark_them="1048 114"; to_the_line="F6"
                    take_out="1159 109"; where="358 231"
                    go_to_page=ctrl+shift+n ;;
    esac
    case "$WINDOW" in
        quorra) went='go to Index(39)'; fits='zoom FitWidth'; markup='edit Markup'; undone='undo ->'
                made='edit FreeText'; typed='text: "Look" }'; noted='edit Note'; answered='edit Reply'
                ticked='edit State'; blackened='edit Redact' ;;
        *)      went='GoTo(Index(39))'; fits='zoom: FitWidth'; markup='Edit(Markup'; undone='Undo ->'
                made='Edit(FreeText'; typed='text: "Look" }'; noted='Edit(Note'; answered='Edit(Reply'
                ticked='Edit(State'; blackened='Edit(Redact' ;;
    esac
    found='found "quince" on page 7'
    bar='the bar at the marked words is up at'
    # The bar says where it stands on the page: *Note* is so far from there, and the page so far down.
    note_of_the_bar() {
        local x y
        read -r x y < <(sed -n "s/^.*$bar \([0-9]*\) \([0-9]*\).*$/\1 \2/p" "$LOG" | tail -1)
        echo "$((x + bar_note)) $((y + above + 16))"
    }
    # Three comments are three edits, and the errand is done with the last of them.
    three_ticked() { [ "$(tail -n "+$((ERRAND_MARK + 1))" "$LOG" | grep -c "$ticked.*Completed")" -ge 3 ]; }
    all_ticked() { # NAME
        if wait_for 10 three_ticked; then
            done_in "$1" 8 "$ticked"
        else
            verdict "errand-$1" wrong "not every comment was ticked off: $LOG"
            shot "errand-$1"
        fi
    }
    # A state of its own each time: the window an errand before left with a change in it is stopped, and
    # the row that offers that change again would move the page down.
    begin_at() { XDG_STATE_HOME=$(mktemp -d "$OUT/errands-state.XXXXXX"); launch "$FIXTURES/$1" "${@:2}"
                 xdotool windowsize --sync "$(main_window)" 1380 900; sleep 1.5
                 xdotool windowfocus --sync "$(main_window)" 2>/dev/null; }

    # shellcheck disable=SC2086 # a place is two words
    {
    begin_at drive-errands.pdf
    begin; by_click $field; by_typing 40; done_in page-40-mouse 2 "$went"
    key Home
    begin; by_chord $go_to_page; by_typing 40; done_in page-40-key 2 "$went"
    key Home
    begin; by_click $find; by_typing quince; done_in find-mouse 2 "$found"
    begin_at drive-errands.pdf
    begin; by_chord ctrl+f; by_typing quince; done_in find-key 2 "$found"
    begin_at drive-errands.pdf
    begin; by_click $size; by_click $width; done_in whole-width-mouse 2 "$fits"
    key ctrl+9
    begin; by_chord ctrl+2; done_in whole-width-key 2 "$fits"

    begin_at drive-errands.pdf
    by_drag 470 $line 740 $line
    begin; by_click $mark; done_in highlight-mouse 1 "$markup"
    begin; by_click $undo; done_in take-back-mouse 1 "$undone"
    begin_at drive-errands.pdf
    by_drag 470 $line 740 $line
    begin; by_chord h; done_in highlight-key 1 "$markup"
    begin; by_chord ctrl+z; done_in take-back-key 1 "$undone"

    begin_at drive-errands.pdf
    key t
    begin; by_click $box; done_in put-down-mouse 1 'The tool is put down'
    key t
    begin; by_chord Escape; done_in put-down-key 1 'The tool is put down'

    # A note at a place is a text box, typed where it stands in all three windows (ADR 11313).
    begin; by_click $box; by_drag 800 560 960 620
    wait_for 10 said_since "$ERRAND_MARK" "$made"
    one_step; type_in Look
    done_in note-mouse 3 "$typed"
    # By key the box is put in the middle of the page that shows, by the tool's own key and *Enter*.
    begin_at drive-errands.pdf
    begin; by_chord t; by_chord Return
    wait_for 10 said_since "$ERRAND_MARK" "$made"
    one_step; type_in Look
    done_in note-key 3 "$typed"

    # Words marked with the pointer bring the bar, and with it *Note*; its box is typed into and
    # kept with Ctrl and Enter (ADRs 11354, 11355).
    begin_at drive-errands.pdf
    begin; by_drag 470 $line 740 $line
    wait_for 10 said_since "$ERRAND_MARK" "$bar"
    by_click $(note_of_the_bar)
    by_keeping Look
    done_in word-beside-mouse 3 "$noted"
    begin_at drive-errands.pdf
    begin; by_drag 470 $line 740 $line
    by_chord n; by_keeping Look
    done_in word-beside-key 3 "$noted"

    # A note is answered in its box. Whose answer it is, the program was told.
    begin_at drive-note.pdf --annotation-author Bert
    begin; by_click $ada; by_click $reply; by_keeping Yes
    done_in answer-mouse 3 "$answered"
    # By key: the tab key finds the note, Enter opens its box on *Reply*, and Enter presses it.
    begin_at drive-note.pdf --annotation-author Bert
    key Tab
    begin; by_chord Return; by_chord Return; by_keeping Yes
    done_in answer-key 3 "$answered"

    # Every comment gone through and ticked off: the list opened, then a row and its *Done* each.
    begin_at drive-comments.pdf --annotation-author Bert
    begin; by_click $panel; by_click $listed
    for at in "${rows[@]}"; do by_click $at; done
    all_ticked all-comments-mouse
    begin_at drive-comments.pdf --annotation-author Bert
    begin; by_chord alt+q; by_typing comments
    for row in 1 2 3; do by_chord Down; by_chord space; done
    all_ticked all-comments-key

    # A word marked to be blacked out wherever it stands: looked for, all its places counted, and then
    # marked in one step (ADR 11412). It stands on every line of every page.
    begin_at drive-errands.pdf
    begin; by_click $find; by_typing fox
    by_click $command; by_typing "every place"
    sleep 4 # the line with the number has no counterpart in the log
    by_click $mark_them
    done_in black-out-everywhere-mouse 5 "$blackened"
    begin_at drive-errands.pdf
    begin; by_chord ctrl+f; by_typing fox; by_chord Escape
    by_chord alt+q; by_typing "every place"
    sleep 4 # the line with the number has no counterpart in the log
    for at in $to_the_line; do by_chord $at; done
    by_chord space
    done_in black-out-everywhere-key 8 "$blackened"

    # And taken out into a new file, which is looked through for the word before the line says that it is
    # gone (ADRs 11451, 11452): from the line's button, through the dialogue and the place it offers.
    by_enter() { in_front; one_step; xdotool key --delay 300 Return; sleep 1.5; }
    # A dialogue's button is asked where it is: one more line in the dialogue moves it, and the place
    # measured beside it is for a window that publishes none.
    by_the_button() { in_front; asked "$1" button "$2"; one_step
                      xdotool mousemove --window "$asked_in" ${!1} click 1; sleep 1.5; }
    gone='their words are nowhere else in the new file'
    begin_at drive-errands.pdf
    rm -f "$FIXTURES/drive-errands.blacked-out.pdf"
    begin; by_click $find; by_typing fox
    by_click $command; by_typing "every place"
    sleep 4 # the line with the number has no counterpart in the log
    by_click $mark_them; sleep 1; shot errand-black-out-marked
    by_click $take_out
    # The file is made and its pages are compared before its place is asked for (ADR 11741).
    wait_for 60 named "" "look different" || verdict black-out-looked-at wrong "no page is said to look different"
    if named "" "something else changed"; then
        verdict black-out-looked-at wrong "something outside the boxes is said to have changed"
    fi
    # The list grows with the pages compared, and the button under it moves with the list.
    for _ in $(seq 60); do named "" "compared so far" || break; sleep 1; done
    sleep 1; in_front; shot errand-black-out-asked
    by_the_button where 'Choose Where…'
    by_enter
    done_in black-out-mouse 8 "$gone"
    begin_at drive-errands.pdf
    rm -f "$FIXTURES/drive-errands.blacked-out.pdf"
    begin; by_chord ctrl+f; by_typing fox; by_chord Escape
    by_chord alt+q; by_typing "every place"
    sleep 4 # the line with the number has no counterpart in the log
    for at in $to_the_line; do by_chord $at; done
    by_chord space
    by_chord alt+q; in_front; by_typing "take out"
    wait_for 60 named "" "look different"; sleep 1
    by_enter; by_enter
    done_in black-out-key 12 "$gone"
    rm -f "$FIXTURES/drive-errands.blacked-out.pdf"

    begin_at drive-errands.pdf
    begin; by_click $command; by_typing width; done_in a-command-mouse 2 "$fits"
    key ctrl+9
    begin; by_chord alt+q; by_typing width; done_in a-command-key 2 "$fits"

    # Sent without its past (ADR 11330): the command, the dialogue with nothing ticked, the place it
    # offers. GNOME's one menu has the headings a click deeper than a row of menus has.
    clean='The clean copy is written'
    begin_at drive-errands.pdf
    rm -f "$FIXTURES/drive-errands.clean.pdf"
    begin
    case "$WINDOW" in
        quorra)     by_click 1360 18; by_typing clean; go="488 610" ;;
        quorra-gtk) by_click 1182 27; by_click 1056 178; by_click 1115 329; go="435 437" ;;
        quorra-qt)  by_click 18 9; by_click 95 185; go="359 349" ;;
    esac
    sleep 1; shot errand-without-its-past-asked
    by_the_button go 'Choose Where…'
    by_enter
    done_in without-its-past-mouse "$([ "$WINDOW" = quorra-gtk ] && echo 5 || echo 4)" "$clean"
    begin_at drive-errands.pdf
    rm -f "$FIXTURES/drive-errands.clean.pdf"
    begin; by_chord alt+q; in_front; by_typing clean; by_enter; by_enter
    done_in without-its-past-key 4 "$clean"
    rm -f "$FIXTURES/drive-errands.clean.pdf"

    # Sent so that only one person can open it (ADR 11375): the command, the password twice, the
    # place it offers.
    locked='opens only with it'; secret='paper lantern seven moss'
    begin_at drive-errands.pdf
    rm -f "$FIXTURES/drive-errands.with-password.pdf"
    begin
    case "$WINDOW" in
        quorra)     by_click 1360 18; by_typing 'with a password' ;;
        quorra-gtk) by_click 1182 27; by_click 1056 178; by_click 1115 359 ;;
        quorra-qt)  by_click 18 9; by_click 95 207 ;;
    esac
    in_front; one_step; xdotool type --delay 100 "$secret"; xdotool key --delay 300 Tab
    by_typing "$secret"; by_enter
    done_in with-a-password-mouse "$([ "$WINDOW" = quorra-gtk ] && echo 6 || echo 5)" "$locked"
    begin_at drive-errands.pdf
    rm -f "$FIXTURES/drive-errands.with-password.pdf"
    begin; by_chord alt+q; in_front; by_typing 'with a password'
    in_front; one_step; xdotool type --delay 100 "$secret"; xdotool key --delay 300 Tab
    by_typing "$secret"; by_enter
    done_in with-a-password-key 5 "$locked"
    rm -f "$FIXTURES/drive-errands.with-password.pdf"

    # The file as a person signed it, and as an earlier save left it, each in a tab to be read (ADRs
    # 11339, 11332): from the line's own button and from the list, on a file that was signed and then
    # commented on.
    cp "$ROOT/crates/pdf-signature/tests/fixtures/signed/16-valid-then-comment-added.pdf" \
        "$FIXTURES/drive-commented.pdf"
    begin_at drive-commented.pdf; sleep 3
    begin; by_click $signed; done_in what-was-signed-mouse 1 "$beside"
    begin_at drive-commented.pdf; sleep 3
    begin; by_chord shift+o; done_in what-was-signed-key 1 "$beside"
    begin_at drive-commented.pdf
    begin; by_click $command; by_typing earlier
    if [ "$WINDOW" = quorra ]; then
        by_click $state; by_click $opens
    else
        in_front
        one_step; xdotool mousemove --window "$asked_in" $state click 1; sleep 0.5
        one_step; xdotool mousemove --window "$asked_in" $opens click 1; sleep 1.5
    fi
    done_in as-it-was-mouse 4 "$beside"
    begin_at drive-commented.pdf
    begin; by_chord alt+q; in_front; by_typing earlier
    in_front; one_step; xdotool key --delay 300 Down
    by_enter
    done_in as-it-was-key 4 "$beside"
    }

    # What was open yesterday (ADR 11405): the program started from its icon, and the first of the last
    # files in the window it opens with. `quorra`'s keys stand on that row already.
    export XDG_CONFIG_HOME="$OUT/errands-remembering"
    mkdir -p "$XDG_CONFIG_HOME/quorra"
    echo 'remember-files = on' > "$XDG_CONFIG_HOME/quorra/settings-more.txt"
    launch "$FIXTURES/drive-errands.pdf"; sleep 2
    local again open="125 549" opened='first frame on the screen at'
    case "$WINDOW" in
        quorra)     again="200 411"; opened='launch path, process start to first present' ;;
        quorra-gtk) again="306 426" ;;
        quorra-qt)  again="264 374" ;;
    esac
    # shellcheck disable=SC2086 # a place is two words
    {
    LAUNCHED=a_window launch -; sleep 1.5
    shot errand-yesterday-before
    begin; by_click $again; [ "$WINDOW" = quorra ] && by_the_button open 'Open'
    done_in yesterday-mouse 2 "$opened"
    }
    LAUNCHED=a_window launch -; sleep 1.5
    # In the two toolkits the tiles are a stop of Tab before the files (ADR 11657).
    begin; [ "$WINDOW" = quorra ] || { by_chord Tab; by_chord Tab; }
    by_chord Return; done_in yesterday-key 3 "$opened"
    # Closing it leads back to the window without a document (ADR 11488), which says the usage again.
    begin; by_chord ctrl+w; done_in back-to-the-files 1 '^usage: '
    sleep 1.5; shot errand-back-to-the-files
    export XDG_CONFIG_HOME="$OUT/errands-config"

    launch "$FIXTURES/drive-signed.pdf"
    ERRAND_MARK=0; STEPS_TAKEN=0
    done_in who-signed 0 'that signature is\|It does not answer the third\|that signature is not called valid'

    # Who signed this (ADRs 11102, 11106): a click on the signature opens its card, and by key the question
    # is asked by name. The box is where a fitted page has it in a window of 1380 by 900, measured.
    cp "$ROOT/crates/viewer-core/tests/fixtures/signature_marks/one-signed-one-drawn.pdf" \
        "$FIXTURES/drive-who-signed.pdf"
    begin_at drive-who-signed.pdf
    sleep 3
    begin; by_click 460 400; done_in who-signed-mouse 1 'a card is up: Anna Berg'
    begin_at drive-who-signed.pdf
    sleep 3
    begin; by_chord alt+q; by_typing "is this signed"; done_in who-signed-key 2 'a card is up: Is This Signed?'

    # What was changed after the signature (ADR 11463): a click on the changed words opens its card, and by
    # key the strip is reached, whose first flag is that change. The words stand where the window has them.
    cp "$ROOT/crates/viewer-core/tests/fixtures/signature_marks/signed-then-changed.pdf" \
        "$FIXTURES/drive-changed-since.pdf"
    local words
    case "$WINDOW" in
        quorra)     words="600 172" ;;
        quorra-gtk) words="600 182" ;;
        quorra-qt)  words="600 195" ;;
    esac
    begin_at drive-changed-since.pdf
    sleep 6
    # shellcheck disable=SC2086 # a place is two words
    { begin; by_click $words; done_in changed-since-mouse 1 'a card is up: Not as signed'; }
    begin_at drive-changed-since.pdf
    sleep 6
    # `quorra`'s round has its row of tools first.
    begin; [ "$WINDOW" = quorra ] && by_chord F6
    by_chord F6; by_chord F6; by_chord Return
    done_in changed-since-key 4 'a card is up: Not as signed'

    # The table's other half: what this program has no command for in a window.
    local gap
    for gap in "page-upright:a page the right way up, for good" "take-out-pages:three pages taken out" \
        "two-files:two files put together" \
        "scan-text:a scan's text read" "sign:signing with a file"; do
        verdict "errand-${gap%%:*}" "not offered" "no command yet: ${gap#*:}"
    done
    kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
}

# The calls a window makes with the name of a file, in their order, under strace: the list of the last
# files and its directory are first named after the line that says page one is on the screen; and a window
# that was given no yes makes neither.
files_after_page_one() {
    local step=files-after-page-one calls frame first list
    command -v strace >/dev/null || { verdict "$step" manual "strace is not installed"; return; }
    [ -n "$APP" ] && { kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""; }
    local -x XDG_CONFIG_HOME="$OUT/after-config" XDG_STATE_HOME="$OUT/after-state"
    local remember
    case "$WINDOW" in
        quorra) frame='launch path, process start to first present' ;;
        *)      frame='first frame on the screen at' ;;
    esac
    rm -rf "$XDG_STATE_HOME"
    mkdir -p "$XDG_CONFIG_HOME/quorra"
    # Asked first, with no list there; then with a yes and no list, and with the list of that start.
    for remember in ask on on; do
        echo "remember-files = $remember" > "$XDG_CONFIG_HOME/quorra/settings-more.txt"
        calls="$OUT/$WINDOW.$step.$remember.strace"
        LOG="$OUT/$WINDOW.$step.log"
        QT_XCB_NO_XI2=1 strace -f -qq -s 400 -o "$calls" -e trace=%file,write,writev \
            "$BIN/$WINDOW" "${SIDE[@]}" --trace=launch "$FIXTURES/drive.pdf" > "$LOG" 2>&1 &
        APP=$!
        if ! wait_for 90 grep -q "$frame" "$LOG"; then
            verdict "$step" wrong "no first frame under strace: $LOG"
            return
        fi
        sleep 4
        kill "$(pgrep -P "$APP" | head -1)" 2>/dev/null; wait "$APP" 2>/dev/null; APP=""
        first=$(grep -n -m1 -F "$frame" "$calls" | cut -d: -f1)
        # The lists of what was not saved lie in the same state directory, one directory further in.
        list=$(grep -n -E "\"$XDG_STATE_HOME(/quorra(/files[^\"]*)?)?\"" "$calls" | head -1 | cut -d: -f1)
        if [ -z "$first" ]; then
            verdict "$step" wrong "strace has no line of the first frame: $calls"; return
        elif [ "$remember" = ask ] && [ -e "$XDG_STATE_HOME/quorra/files.txt" ]; then
            verdict "$step" wrong "a list was written before a yes"; return
        elif [ "$remember" = on ] && [ -z "$list" ]; then
            verdict "$step" wrong "the list was never written, so nothing was seen: $calls"; return
        elif [ -n "$list" ] && [ "$list" -lt "$first" ]; then
            verdict "$step" wrong "the list or its directory named before page one: $calls line $list"; return
        fi
    done
    verdict "$step" works "nothing before a yes; with one, first named $((list - first)) calls after page one"
}

# finds_counted: part of a word that stands once on each of three pages is counted, is no whole word,
# and is listed by page; a row of the list is then gone to, which the title says.
finds_counted() {
    local step=finds-counted tabs=(Tab)
    if [ -z "$BUS" ]; then verdict "$step" manual "no accessibility bus"; return; fi
    # Qt's bar has *Previous* and *Next* between the words and the switches.
    [ "$WINDOW" = quorra-qt ] && tabs=(Tab Tab Tab)
    launch "$FIXTURES/drive.pdf"
    key Home; key f; type_in driv; key Return
    if ! wait_for 20 named "1 of 3"; then
        shot "$step"; verdict "$step" wrong "no \"1 of 3\" beside the words"; return
    fi
    key "${tabs[@]}"; key space
    if ! wait_for 20 named "Not in this document"; then
        shot "$step"; verdict "$step" wrong "*Whole words* still finds a part of one"; return
    fi
    key space; wait_for 20 named "1 of 3"
    key Tab Tab; key space
    if ! wait_for 20 named "Page 3: "; then
        shot "$step"; verdict "$step" wrong "the list has no row of page 3"; return
    fi
    key End; key Return; shot "$step"
    if wait_for 10 title_has "page 3 of 3"; then
        verdict "$step" works "counted, held to whole words, listed, and gone to from the list"
    else
        verdict "$step" wrong "the last row does not go to page 3: $(title)"
    fi
}

# pages_in_order: the page in front taken out and brought back, put one place down and turned, the last one
# taken out, and the whole saved. The title says how many pages there are and which is in front, and the
# file says by itself which page stands where.
pages_in_order() {
    local step=pages copy="$FIXTURES/drive-pages.pdf" seen
    local wanted="41 pages: 2/0 1/90 3/0 last 41/0"
    cp "$FIXTURES/drive-errands.pdf" "$copy"
    rm -f "${copy%.pdf}.edited.pdf"
    # A command found by its name, whichever window's menu it stands in.
    asked_for() { key alt+q; xdotool type --delay 100 "$1"; sleep 0.5; xdotool key --delay 300 Return; sleep 1.2; }
    launch "$copy"
    expect_title "$step-open" "page 1 of 42"
    key ctrl+shift+d; shot "$step-deleted"
    expect_title "$step-deleted" "page 1 of 41"
    key ctrl+z
    # The page that came in front stays there, and the one that is back stands before it.
    expect_title "$step-undone" "page 2 of 42"
    key Home
    asked_for "move page down"
    # The page in front stays in front, where it stands now.
    expect_title "$step-moved" "page 2 of 42"
    asked_for "quarter right"; shot "$step-turned"
    key End; key ctrl+shift+d
    expect_title "$step-last-deleted" "page 41 of 41"
    key_then "$SAVED" ctrl+s
    seen=$(python3 - "${copy%.pdf}.edited.pdf" 2>&1 <<'PY'
import re
import sys

import pikepdf

pdf = pikepdf.open(sys.argv[1])
def said(page):
    number = re.search(rb"Page (\d+)", page.Contents.read_bytes()).group(1).decode()
    return f"{number}/{int(page.get('/Rotate', 0))}"
print(len(pdf.pages), "pages:", *(said(page) for page in pdf.pages[:3]), "last", said(pdf.pages[-1]))
PY
    )
    if [ "$seen" = "$wanted" ]; then
        verdict "$step-saved" works "$seen"
    else
        verdict "$step-saved" wrong "$seen, wanted $wanted"
    fi
    launch "${copy%.pdf}.edited.pdf"
    expect_title "$step-opened-again" "page 1 of 41"
    shot "$step-opened-again"
    rm -f "$copy" "${copy%.pdf}.edited.pdf"
}

# page_grid: the list of pages in the document's place by command and by the edge of the panel, its pages
# larger and smaller, and back to reading by Escape and by a double click. The photographs say what is drawn.
page_grid() {
    local step=page-grid copy="$FIXTURES/drive-grid.pdf" GRID_PAGE EDGE
    cp "$FIXTURES/drive-errands.pdf" "$copy"
    command_typed() { key alt+q; xdotool type --delay 100 "$1"; sleep 0.5; xdotool key --delay 300 Return; sleep 2; }
    twice_at() {
        local x y
        read -r x y <<< "$(origin)"
        xdotool mousemove $((x + $1)) $((y + $2)); sleep 0.2
        xdotool click --repeat 2 --delay 80 1; sleep 2
    }
    case "$WINDOW" in
        quorra)     GRID_PAGE="330 220"; EDGE="358 500" ;;
        quorra-gtk) GRID_PAGE="330 260"; EDGE="382 500" ;;
        *)          GRID_PAGE="330 260"; EDGE="382 500" ;;
    esac
    launch "$copy"
    command_typed "all pages"; shot "$step-open"
    if [ -z "$BUS" ]; then
        verdict "$step-aloud" manual "no accessibility bus"
    elif [ "$WINDOW" = quorra ]; then
        verdict "$step-aloud" "not offered" "this window's slider has no node; the keys make the pages larger"
    elif wait_for 10 named "" "Size of the pages"; then
        verdict "$step-aloud" works "the slider has its name"
    else
        verdict "$step-aloud" wrong "the slider has no name on the accessibility bus"
    fi
    key ctrl+plus ctrl+plus; sleep 1; shot "$step-larger"
    key ctrl+minus ctrl+minus ctrl+minus ctrl+minus; sleep 1; shot "$step-smaller"
    key ctrl+plus ctrl+plus
    key End; sleep 1; shot "$step-end"
    key Home Right Right
    key Escape; shot "$step-escaped"
    expect_title "$step-escaped" "page 1 of 42"
    command_typed "all pages"
    key Home Right Right Return
    expect_title "$step-entered" "page 3 of 42"
    command_typed "all pages"
    asked GRID_PAGE '*' "Page 2"
    twice_at $GRID_PAGE; shot "$step-read"
    expect_title "$step-read" "page 2 of 42"
    key o; sleep 1; shot "$step-panel"
    twice_at $EDGE; shot "$step-edge"
    rm -f "$copy"
}

# page_moved: pages moved in the grid by the pointer, with the arrows and through the clipboard, turned and
# deleted by key, what led to the deleted one said once, and all of it in the file. The photographs say where
# the line is, how many are at the pointer and what is paler.
page_moved() {
    local step=page-moved copy="$FIXTURES/drive-moved.pdf" P2 P5 x y seen wanted="41 pages: 1/0 2/90 4/0 5/0"
    python3 - "$FIXTURES/drive-errands.pdf" "$copy" <<'PY'
import sys

import pikepdf

pdf = pikepdf.open(sys.argv[1])
there = pikepdf.Array([pdf.pages[2].obj, pikepdf.Name.Fit])
link = pikepdf.Dictionary(Type=pikepdf.Name.Annot, Subtype=pikepdf.Name.Link, Rect=[0, 0, 50, 50], Dest=there)
pdf.pages[0].Annots = pdf.make_indirect(pikepdf.Array([pdf.make_indirect(link)]))
with pdf.open_outline() as outline:
    outline.root.append(pikepdf.OutlineItem("The third", 2))
    outline.root.append(pikepdf.OutlineItem("The fifth", 4))
pdf.save(sys.argv[2])
PY
    rm -f "${copy%.pdf}.edited.pdf"
    command_typed() { key alt+q; xdotool type --delay 100 "$1"; sleep 0.5; xdotool key --delay 300 Return; sleep 2; }
    # The button goes down at the first place and stays down at the second.
    carried_to() {
        read -r x y <<< "$(origin)"
        xdotool mousemove $((x + $1)) $((y + $2)); sleep 0.3; xdotool mousedown 1; sleep 0.3
        xdotool mousemove_relative 12 4; sleep 0.2; xdotool mousemove $((x + $3 - 5)) $((y + $4)); sleep 0.2
        xdotool mousemove $((x + $3)) $((y + $4)); sleep 0.5
    }
    case "$WINDOW" in
        quorra)     P2="400 170"; P5="400 400" ;;
        quorra-gtk) P2="330 260"; P5="930 260" ;;
        *)          P2="330 260"; P5="930 260" ;;
    esac
    launch "$copy"
    command_typed "all pages"
    asked P2 '*' "Page 2"; asked P5 '*' "Page 5"
    carried_to $P2 $((${P5% *} + 30)) ${P5#* }; shot "$step-line"
    xdotool mouseup 1; sleep 1.5; shot "$step-dropped"
    carried_to $P2 $P5; key Escape; shot "$step-called-off"; xdotool mouseup 1; sleep 0.5
    key Home Right Right Right Right
    key alt+Left r; shot "$step-turned"
    key ctrl+x; shot "$step-cut"
    key Home ctrl+v; shot "$step-pasted"
    key ctrl+c ctrl+v; shot "$step-copied"
    expect_title "$step-copied" "of 43"
    key ctrl+z
    expect_title "$step-copy-undone" "of 42"
    carried_to $P2 ${P5% *} $(($(xdotool getwindowgeometry --shell "$(main_window)" | sed -n 's/^HEIGHT=//p') - 50))
    sleep 1.5; shot "$step-edge"; key Escape; xdotool mouseup 1; sleep 0.5
    key Home Right Right Delete; shot "$step-deleted"
    expect_title "$step-deleted" "of 41"
    if [ -z "$BUS" ]; then
        verdict "$step-led" manual "no accessibility bus"
    elif wait_for 10 named "" "1 link and 1 bookmark led there."; then
        verdict "$step-led" works "what led to the page is said"
    else
        verdict "$step-led" wrong "what led to the page is not on the accessibility bus"
    fi
    key_then "$SAVED" ctrl+s
    seen=$(python3 - "${copy%.pdf}.edited.pdf" 2>&1 <<'PY'
import re
import sys

import pikepdf

pdf = pikepdf.open(sys.argv[1])
def said(page):
    number = re.search(rb"Page (\d+)", page.Contents.read_bytes()).group(1).decode()
    return f"{number}/{int(page.get('/Rotate', 0))}"
print(len(pdf.pages), "pages:", *(said(page) for page in pdf.pages[:4]))
PY
    )
    if [ "$seen" = "$wanted" ]; then
        verdict "$step-saved" works "$seen"
    else
        verdict "$step-saved" wrong "$seen, wanted $wanted"
    fi
    launch "${copy%.pdf}.edited.pdf"
    expect_title "$step-opened-again" "of 41"
    rm -f "$copy" "${copy%.pdf}.edited.pdf"
}

# pages_chosen: several pages chosen in the panel by mouse, key and name, and what is done to them
# together. The title says how many pages are left, the photographs say what is marked and that the panel
# stays where it was, and the file says by itself which page stands where.
pages_chosen() {
    local step=pages-chosen copy="$FIXTURES/drive-chosen.pdf" seen row first third
    coordinates
    local wanted="39 pages: 1/0 5/0 6/0 last 42/0"
    cp "$FIXTURES/drive-errands.pdf" "$copy"
    rm -f "${copy%.pdf}.edited.pdf"
    asked_for() { key alt+q; xdotool type --delay 100 "$1"; sleep 0.5; xdotool key --delay 300 Return; sleep 1.2; }
    held_click() { xdotool keydown "$1"; click "$2" "$3"; xdotool keyup "$1"; sleep 0.5; }
    launch "$copy"
    # No outline and so no panel until it is asked for.
    key o; sleep 1
    asked PAGES_TAB "page tab" Pages
    click $PAGES_TAB; sleep 1
    asked PAGE_ROW3 '*' "Page 3"; third=$PAGE_ROW3
    case "$WINDOW" in quorra) row=143 ;; quorra-gtk) row=174 ;; *) row=161 ;; esac
    first="${third% *} $((${third#* } - row))"
    click $first
    expect_title "$step-clicked" "page 2 of 42"
    held_click shift ${third% *} $((${third#* } + row)); shot "$step-shift"
    if [ -z "$BUS" ]; then
        verdict "$step-aloud" manual "no accessibility bus"
    elif wait_for 10 named "" "3 of 42 pages chosen"; then
        verdict "$step-aloud" works "a screen reader has how many are chosen"
    else
        verdict "$step-aloud" wrong "how many are chosen is not on the accessibility bus"
    fi
    asked_for "delete 3 pages"; shot "$step-deleted"
    expect_title "$step-deleted" "of 39"
    key ctrl+z; shot "$step-undone"
    expect_title "$step-undone" "of 42"
    asked_for "even pages"; shot "$step-even"
    asked_for "delete 21 pages"; shot "$step-odd-left"
    expect_title "$step-odd-left" "of 21"
    key ctrl+z
    click $first; held_click ctrl ${third% *} $((${third#* } + row)); shot "$step-ctrl"
    key ctrl+a; shot "$step-all"
    asked_for "page range"; xdotool type --delay 60 "2-4"; xdotool key Return; sleep 1; shot "$step-range"
    asked_for "delete 3 pages"
    key_then "$SAVED" ctrl+s
    seen=$(python3 - "${copy%.pdf}.edited.pdf" 2>&1 <<'PY'
import re
import sys

import pikepdf

pdf = pikepdf.open(sys.argv[1])
def said(page):
    number = re.search(rb"Page (\d+)", page.Contents.read_bytes()).group(1).decode()
    return f"{number}/{int(page.get('/Rotate', 0))}"
print(len(pdf.pages), "pages:", *(said(page) for page in pdf.pages[:3]), "last", said(pdf.pages[-1]))
PY
    )
    if [ "$seen" = "$wanted" ]; then
        verdict "$step-saved" works "$seen"
    else
        verdict "$step-saved" wrong "$seen, wanted $wanted"
    fi
    launch "${copy%.pdf}.edited.pdf"
    expect_title "$step-opened-again" "of 39"
    rm -f "$copy" "${copy%.pdf}.edited.pdf"
}

striped_fixture() { # path: four pages, a picture of fine stripes at 300 dots an inch on the first and the third
    python3 - "$1" <<'PY'
import sys, zlib
# A stripe and the gap beside it are six dots each, a point and a half: two and a third of 110 to an inch.
side = 1200
data = zlib.compress((b"\x00" * 6 + b"\xff" * 6) * (side // 12) * side)
picture = b"<< /Type /XObject /Subtype /Image /Width %d /Height %d /BitsPerComponent 8 /ColorSpace /DeviceGray " \
          b"/Filter /FlateDecode /Length %d >>\nstream\n%s\nendstream" % (side, side, len(data), data)
pages = [b"q 288 0 0 288 50 400 cm /P Do Q " + b"% loosely written\n" * 200, b"0 0 1 rg 50 50 200 200 re f"] * 2
kids = b" ".join(b"%d 0 R" % (4 + 2 * at) for at in range(len(pages)))
objects = [b"<< /Type /Catalog /Pages 2 0 R >>",
           b"<< /Type /Pages /Kids [%s] /Count %d /MediaBox [0 0 500 800] "
           b"/Resources << /XObject << /P 3 0 R >> >> >>" % (kids, len(pages)),
           picture]
for at, content in enumerate(pages):
    objects.append(b"<< /Type /Page /Parent 2 0 R /Contents %d 0 R >>" % (5 + 2 * at))
    objects.append(b"<< /Length %d >>\nstream\n%s\nendstream" % (len(content), content))
out = bytearray(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")
offsets = []
for number, body in enumerate(objects, 1):
    offsets.append(len(out))
    out += b"%d 0 obj\n%s\nendobj\n" % (number, body)
table = len(out)
out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objects) + 1)
for offset in offsets:
    out += b"%010d 00000 n \n" % offset
out += b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (len(objects) + 1, table)
open(sys.argv[1], "wb").write(out)
PY
}
# smaller_seen: under the way that is chosen stand the pages that look different in its file (ADR 11739), in a
# window as it is launched and in the narrowest. The stripes get fewer dots as was said, so no page is marked as
# one nobody announced.
smaller_seen() {
    local step=smaller-seen from="$FIXTURES/drive-striped.pdf" size
    if [ -z "$BUS" ]; then verdict "$step" manual "no accessibility bus"; return; fi
    press() { in_front; xdotool key --delay 300 "$@"; sleep 0.5; }
    # An arrow chooses in the two toolkits, and goes to what the space bar chooses in quorra's card.
    next_way() { if [ "$WINDOW" = quorra ]; then press Down space; else press Down; fi; }
    striped_fixture "$from"
    launch "$from"
    for size in wide narrow; do
        if [ "$size" = narrow ]; then
            xdotool windowsize --sync "$(main_window)" 360 560; sleep 1.5
        fi
        key alt+q; xdotool type --delay 100 "make smaller"; sleep 0.5; xdotool key --delay 300 Return
        if ! wait_for 20 named "Lose nothing"; then
            shot "$step-$size"; verdict "$step-$size" wrong "the dialogue does not come up: $LOG"; return
        fi
        sleep 1
        next_way; next_way
        if ! wait_for 120 named "2 of 4 pages look different"; then
            shot "$step-$size"; verdict "$step-$size" wrong "no list of what looks different"; return
        fi
        sleep 1
        if named "Of 2 of them nothing above says so"; then
            verdict "$step-$size-announced" wrong "pictures with fewer dots are said to be a fault"
        fi
        shot "$step-$size-list"
        # Past the way for a size, which in the toolkits is of the same group, and the row with the sum.
        if [ "$WINDOW" = quorra ]; then press Down Down Down; else press Tab Tab; fi
        page_seen "$step-$size" || return
        press Escape
    done
}
# made_smaller: a copy that takes less room, by the keys of each window. Its sizes come and an arrow
# chooses among its ways, the copy is saved where it is offered, is smaller and opens; the work on a large
# drawing is stopped, and is closed over, and nothing goes on working either time.
made_smaller() {
    local step=made-smaller copy="$FIXTURES/drive-drawing.smaller.pdf" from="$FIXTURES/drive-drawing.pdf"
    local written
    if [ -z "$BUS" ]; then verdict "$step" manual "no accessibility bus"; return; fi
    at_work() { heavy_descendants "$APP" | grep -q quorra-transfor; }
    at_rest() { ! at_work; }
    # Words typed into the search of commands, and then a key given to the dialogue, which is a window of
    # its own in the two toolkits.
    asked_for() { key alt+q; xdotool type --delay 100 "make smaller"; sleep 0.5; xdotool key --delay 300 Return
                  wait_for 20 named "Lose nothing" && in_front; }
    press() { in_front; xdotool key --delay 300 "$@"; sleep 0.5; }

    # An arrow chooses in the two toolkits, and goes to what the space bar chooses in quorra's card.
    next_way() { if [ "$WINDOW" = quorra ]; then press Down space; else press Down; fi; }

    rm -f "$copy"
    launch "$from"
    asked_for || { shot "$step-sizes"; verdict "$step-sizes" wrong "the dialogue does not come up"; return; }
    next_way
    if wait_for 60 named "Good for the screen" "% less" && wait_for 60 named "" " becomes "; then
        verdict "$step-sizes" works "the way an arrow chose has its size"
    else
        verdict "$step-sizes" wrong "no size beside the way an arrow chose"
    fi
    shot "$step-sizes"
    written=$(lines)
    press Return; sleep 1; shot "$step-place"; press Return
    if ! wait_for 30 said_since "$written" "Written: drive-drawing.smaller.pdf, "; then
        shot "$step-saved"; verdict "$step-saved" wrong "no line that says it is written: $LOG"
    elif [ "$(stat -c %s "$copy" 2>/dev/null || echo 0)" -eq 0 ] || [ "$(stat -c %s "$copy")" -ge "$(stat -c %s "$from")" ]; then
        verdict "$step-saved" wrong "$(stat -c %s "$from") bytes became $(stat -c %s "$copy" 2>/dev/null || echo none)"
    else
        shot "$step-saved"
        verdict "$step-saved" works "$(stat -c %s "$from") bytes became $(stat -c %s "$copy")"
        launch "$copy"; key End
        expect_title "$step-opened" "page 2 of 2"
    fi
    rm -f "$copy"

    launch "$FIXTURES/drive-drawings.pdf"
    asked_for || { shot "$step-stopped"; verdict "$step-stopped" wrong "the dialogue does not come up"; return; }
    next_way
    if ! wait_for 20 at_work; then
        verdict "$step-stopped" wrong "nothing was at work, so nothing was seen"
    else
        if [ "$WINDOW" = quorra ]; then press s; else pressed Stop; fi
        if wait_for 10 named "Stopped." && wait_for 5 at_rest; then
            verdict "$step-stopped" works "the work has ended and the dialogue says so"
        else
            verdict "$step-stopped" wrong "still at work: $(heavy_descendants "$APP" | tr '\n' ' ')"
        fi
    fi
    shot "$step-stopped"
    next_way
    if ! wait_for 20 at_work; then
        verdict "$step-closed" wrong "nothing was at work, so nothing was seen"; return
    fi
    press Escape
    if wait_for 5 at_rest && ! named "Lose nothing"; then
        verdict "$step-closed" works "closed while it worked, and nothing goes on working"
    else
        verdict "$step-closed" wrong "still up or at work: $(heavy_descendants "$APP" | tr '\n' ' ')"
    fi
    shot "$step-closed"
}

# errand_tiles: a file made smaller with no document open, from its tile by mouse and by key and from a
# command line; the line at its end, and *Next…* to the document with the tool in the hand. Everything is
# asked of the window by name. A file dropped on a tile is not driven: xdotool can carry none.
errand_tiles() {
    local step=errand-tile copy="$FIXTURES/drive-drawing.smaller.pdf" from="$FIXTURES/drive-drawing.pdf"
    local -x XDG_CONFIG_HOME="$OUT/errand-tiles-config"
    local drawn way tile="233 240"
    if [ -z "$BUS" ]; then verdict "$step" manual "no accessibility bus"; return; fi
    mkdir -p "$XDG_CONFIG_HOME/quorra"
    echo 'remember-files = off' > "$XDG_CONFIG_HOME/quorra/settings-more.txt"
    drawn='first frame on the screen at\|launch path, process start to first present'
    press() { in_front; xdotool key --delay 300 "$@"; sleep 0.5; }
    # The file typed where the window asks for it, and the dialogue it leads to.
    gives_the_file() { in_front; xdotool type --delay 30 "$from"; sleep 0.5
                       # GTK's chooser may have added the end of a name it guessed while this was typed.
                       [ "$WINDOW" = quorra-gtk ] && xdotool key --delay 300 shift+End Delete
                       shot "$1-file"
                       xdotool key --delay 300 Return; wait_for 30 named "Lose nothing"; }
    goes_on_to_the_line() { # NAME
        if [ "$WINDOW" = quorra ]; then press Down space; else press Down; fi
        wait_for 60 named "Good for the screen" "% less" && wait_for 60 named "" " becomes " || return 1
        shot "$1-sizes"
        press Return; sleep 1; press Return
        wait_for 30 grep -q "note: Written: drive-drawing.smaller.pdf, " "$LOG"
    }

    for way in mouse key; do
        rm -f "$copy"
        LAUNCHED=a_window launch -; sleep 1.5
        [ "$way" = mouse ] && shot "$step-before"
        # shellcheck disable=SC2086 # a place is two words
        if [ "$way" = mouse ]; then
            asked tile button "Make Smaller…"; click $tile
        elif [ "$WINDOW" = quorra ]; then
            key Home; key Return
        else
            key Tab; key Return
        fi
        sleep 1
        if ! gives_the_file "$step-$way"; then
            shot "$step-$way"; verdict "$step-$way" wrong "the dialogue does not come up"; continue
        fi
        if ! goes_on_to_the_line "$step-$way"; then
            verdict "$step-$way" wrong "no line at the end: $LOG"
        elif grep -q "$drawn" "$LOG"; then
            verdict "$step-$way" wrong "a page was drawn for it: $LOG"
        else
            verdict "$step-$way" works "the file is written and no page was drawn"
        fi
        shot "$step-$way"
    done

    # What is next, with the file that was just written: a list, whose second is *Black Out…*.
    if [ "$WINDOW" = quorra ]; then press Home Down Down Down Return; else pressed "Next…"; fi
    sleep 1; press Down; shot "$step-next-asked"
    press Return
    # No window manager is here to hand the keyboard on when the chooser closes under the key that answered
    # it, so GTK's windows never hear it let go, and take the next press for that key held down.
    [ "$WINDOW" = quorra-gtk ] && named "With drive-drawing.smaller.pdf" && press Return
    if wait_for 20 grep -q "$drawn" "$LOG" && title_has "drive-drawing.smaller.pdf"; then
        verdict "$step-next" works "the written file is open: $(title)"
    else
        verdict "$step-next" wrong "the written file is not open: $(title)"
    fi
    shot "$step-next"

    LAUNCHED=a_window launch "$from" --errand smaller
    if wait_for 30 named "Lose nothing" && ! grep -q "$drawn" "$LOG"; then
        verdict "$step-named" works "--errand leads to the dialogue and no page was drawn"
    else
        verdict "$step-named" wrong "no dialogue, or a page: $LOG"
    fi
    shot "$step-named"
    rm -f "$copy"

    # The archive is made in the same three steps, and ends in the same line (ADR 11701).
    copy="$FIXTURES/drive-archive.pdfa-2b.pdf" from="$FIXTURES/drive-archive.pdf"
    [ -f "$from" ] || archive_fixture "$from"
    rm -f "$copy"
    LAUNCHED=a_window launch "$from" --errand archive
    if ! wait_for 30 named "It looks the same in fifty years"; then
        shot "$step-archive"; verdict "$step-archive" wrong "the steps do not come up: $LOG"; return
    fi
    sleep 1; press Return
    wait_for 10 named "No loss at all"; press Return
    wait_for 120 named "The archive is ready"; shot "$step-archive-ready"
    press Return; sleep 1; press Return
    if wait_for 30 grep -q "note: Written: drive-archive.pdfa-2b.pdf, " "$LOG" && [ -s "$copy" ] \
        && ! grep -q "$drawn" "$LOG"; then
        verdict "$step-archive" works "the three steps, the written line, and no page was drawn"
    else
        verdict "$step-archive" wrong "no archive, or a page was drawn: $LOG"
    fi
    shot "$step-archive"
    rm -f "$copy"
}

# A list can name a function that is not there; the drive stops before its first window rather
# than say `command not found` as a verdict (trap 25).
for step in "${CONFINED_STEPS[@]}" "${WINDOW_STEPS[@]}" "${OUTSIDE_STEPS[@]}"; do
    declare -F "$step" >/dev/null || { echo "drive-windows: the list names $step, which is no function here" >&2; exit 2; }
done
CLOCK=${EPOCHREALTIME/[.,]/}   # the drive's clock starts with the first window, after the fixtures
for WINDOW in "${WINDOWS[@]}"; do
    SIDE=()
    [ -n "$CONFINED" ] && [ "$WINDOW" = quorra-gtk ] && SIDE=(--confined)
    if [ "$WINDOW" = quorra-confined ]; then list=("${CONFINED_STEPS[@]}"); else list=("${WINDOW_STEPS[@]}"); fi
    device_drawn_on
    # `--step FUNCTION` runs the named step functions alone, in each window asked for, and says one
    # that is in neither this window's list nor the steps outside every list is not offered here.
    if [ ${#STEPS[@]} -gt 0 ]; then
        for step in "${STEPS[@]}"; do
            if in_list "$step" "${list[@]}" "${OUTSIDE_STEPS[@]}"; then
                "$step"
            else
                verdict "$step" "not offered" "not in $WINDOW's list: the full drive does not run it in this window"
            fi
        done
        continue
    fi
    for step in "${list[@]}"; do "$step"; done
done
echo "drive-windows: $(grep -c "	works	" "$RESULTS") works, $(grep -c "	wrong	" "$RESULTS") wrong," \
     "$(grep -c "	not offered	" "$RESULTS") not offered, $(grep -c "	manual	" "$RESULTS") to look at; $RESULTS and $OUT/shots"
