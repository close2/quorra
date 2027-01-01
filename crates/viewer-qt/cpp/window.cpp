// The Qt half of the second native host.
//
// Read this beside `crates/viewer-gtk/src/host.rs`: the two files do the same job for the same
// answers, and what differs between them is ADR 0246's subject.
#include "comments.h"
#include "finds.h"
#include "noting.h"
#include "parts.h"
#include "signature_strip.h"
#include "tools.h"
#include "window.h"

#include <algorithm>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <cstdint>
#include <cstdlib>
#include <limits>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include <QAction>
#include <QActionGroup>
#include <QApplication>
#include <QJsonDocument>
#include <QWindow>
#include <QByteArray>
#include <QCheckBox>
#include <QClipboard>
#include <QCloseEvent>
#include <QComboBox>
#include <QDialog>
#include <QDialogButtonBox>
#include <QEnterEvent>
#include <QElapsedTimer>
#include <QGraphicsOpacityEffect>
#include <QGuiApplication>
#include <QHelpEvent>
#include <QToolTip>
#include <QAccessible>
#include <QDragEnterEvent>
#include <QDropEvent>
#include <QEventLoop>
#include <QFileDialog>
#include <QFileInfo>
#include <QFileSystemWatcher>
#include <QInputDialog>
#include <QStyledItemDelegate>
#include <QMimeData>
#include <QUrl>
#include <QFontDatabase>
#include <QFontMetricsF>
#include <QFontInfo>
#include <QHBoxLayout>
#include <QHeaderView>
#include <QIcon>
#include <QKeyEvent>
#include <QKeySequence>
#include <QLabel>
#include <QLineEdit>
#include <QSignalBlocker>
#include <QToolButton>
#include <QListView>
#include <QListWidget>
#include <QMouseEvent>
#include <QMoveEvent>
#include <QPainter>
#include <QPageRanges>
#include <QPainterPath>
#include <QPalette>
#include <QPlainTextEdit>
#include <QProgressBar>
#include <QProgressDialog>
#include <QMessageBox>
#include <QPushButton>
#include <QRadioButton>
#include <QResizeEvent>
#include <QScreen>
#include <QScrollArea>
#include <QSizePolicy>
#include <QSyntaxHighlighter>
#include <QMap>
#include <QMenu>
#include <QPointingDevice>
#include <QContextMenuEvent>
#include <QMenuBar>
#include <QSplitter>
#include <QStackedWidget>
#include <QStatusBar>
#include <QTabBar>
#include <QTabWidget>
#include <QAbstractTextDocumentLayout>
#include <QScrollBar>
#include <QTextBlock>
#include <QTextEdit>
#include <QTextOption>
#include <QTextLayout>
#include <QTextCursor>
#include <QTextDocument>
#include <QPointer>
#include <QSet>
#include <QTimer>
#include <QToolBar>
#include <QTreeView>
#include <QValidator>
#include <QVBoxLayout>
#include <QtGlobal>
#include <QFormLayout>
#if __has_include(<QtPrintSupport/QPrintDialog>)
#define QUORRA_QT_HAS_PRINT_SUPPORT 1
#include <QtPrintSupport/QAbstractPrintDialog>
#include <QtPrintSupport/QPrintDialog>
#include <QtPrintSupport/QPrinter>
#include "print_options.h"
#endif

namespace quorra_qt {
namespace {

// Whether `bytes` holds a `width` x `height` RGBA8 picture with no row padding, asked before every
// `QImage` that borrows pixels which crossed the bridge. `QImage` trusts the dimensions it is given
// and reads `height` rows of `width * 4` bytes, so a buffer shorter than they say would be read past
// its end here, in unconfined C++ — and a thumbnail's or an attachment preview's dimensions are a
// document's (§12.3.4, §12.3.6). Both dimensions must be non-zero and fit `QImage`'s `int` with
// their stride, which also keeps the product below from overflowing. An empty picture is a page
// that states none and passes quietly; any other mismatch is refused by `what` on the terminal.
bool rgbaFits(const char* what, std::uint64_t width, std::uint64_t height, std::size_t bytes)
{
    constexpr std::uint64_t most = static_cast<std::uint64_t>(std::numeric_limits<int>::max());
    const bool fits = width > 0 && height > 0 && width <= most / 4 && height <= most
        && static_cast<std::uint64_t>(bytes) >= width * 4 * height;
    if (!fits && (width > 0 || height > 0 || bytes > 0)) {
        std::fprintf(stderr,
                     "refused: %s of %llux%llu samples arrived in %zu bytes, fewer than four a "
                     "sample or past a picture's size; it is not drawn\n",
                     what, static_cast<unsigned long long>(width),
                     static_cast<unsigned long long>(height), bytes);
    }
    return fits;
}

// Opt-in diagnostic timestamps use the monotonic clock. Paint completion is not scanout.
bool zoomProbe()
{
    static const bool enabled = qEnvironmentVariableIsSet("PDFVIEWER_ZOOM_PROBE");
    return enabled;
}
long long zoomMicros()
{
    return std::chrono::duration_cast<std::chrono::microseconds>(
        std::chrono::steady_clock::now().time_since_epoch()).count();
}

// Control+wheel notches delivered from inside the program, where no compositor admits synthetic
// pointer input (a Wayland session) and an X11 drive would measure Xwayland instead. Opt-in and
// diagnostic like `zoomProbe()`, read once, and only beside it: the notches are worth nothing
// without the records that time them. `PDFVIEWER_ZOOM_DRIVE=notches=8,every=133,after=3000`
// posts eight notches 133 ms apart, starting 3000 ms after the page's first frame; `angle` is
// Qt's eighths of a degree per event (120 a notch, 15 an eighth of one, as a high-resolution
// wheel sends them), a negative `notches` turns towards the person, and `x`, `y` place the
// pointer as fractions of the page area. A posted event is not spontaneous, and the wheel's own
// handler does not look (ADR 2266).
struct ZoomDrive
{
    int notches = 0;
    int every = 133;
    int after = 3000;
    int angle = 120;
    double x = 0.5;
    double y = 0.5;
};

const ZoomDrive* zoomDrive()
{
    static const std::optional<ZoomDrive> drive = []() -> std::optional<ZoomDrive> {
        if (!zoomProbe() || !qEnvironmentVariableIsSet("PDFVIEWER_ZOOM_DRIVE")) return std::nullopt;
        ZoomDrive parsed;
        const QString stated = qEnvironmentVariable("PDFVIEWER_ZOOM_DRIVE");
        for (const QString& pair : stated.split(QLatin1Char(','), Qt::SkipEmptyParts)) {
            const auto parts = pair.split(QLatin1Char('='));
            bool ok = parts.size() == 2;
            const QString key = ok ? parts[0].trimmed() : QString();
            if (ok && key == QLatin1String("notches")) parsed.notches = parts[1].toInt(&ok);
            else if (ok && key == QLatin1String("every")) parsed.every = parts[1].toInt(&ok);
            else if (ok && key == QLatin1String("after")) parsed.after = parts[1].toInt(&ok);
            else if (ok && key == QLatin1String("angle")) parsed.angle = parts[1].toInt(&ok);
            else if (ok && key == QLatin1String("x")) parsed.x = parts[1].toDouble(&ok);
            else if (ok && key == QLatin1String("y")) parsed.y = parts[1].toDouble(&ok);
            else ok = false;
            if (!ok || parsed.every < 0 || parsed.after < 0 || parsed.angle <= 0) {
                // Refused by name: a drive that silently posted nothing would read as a window
                // that received no wheel.
                std::fprintf(stderr, "note: PDFVIEWER_ZOOM_DRIVE's \"%s\" is not a drive; nothing is posted\n",
                             qPrintable(pair));
                return std::nullopt;
            }
        }
        if (parsed.notches == 0) return std::nullopt;
        return parsed;
    }();
    return drive ? &*drive : nullptr;
}

/// `said`, a document's words in a question, as tall as they are up to a height that leaves what stands
/// under them on any screen, and scrolled past it: what an answer does and the buttons are this program's,
/// and no document may push them out of sight (ADR 10555). A word of any length is broken, since an address
/// is one. It can take the keyboard, so that Page Down reads on; a dialogue puts the keyboard on its answer.
///
/// A person who hears the dialogue is told the first line as the dialogue itself goes up, which is where a
/// question says what it is about, and finds the rest under a name: a label's words are its name, and a
/// text edit has none of its own.
QTextEdit* scrolledWords(const QString& said, QWidget* parent)
{
    constexpr int kWide = 420;
    constexpr int kTallest = 320;
    auto* words = new QTextEdit(parent);
    words->setReadOnly(true);
    words->setTabChangesFocus(true);
    words->setAcceptRichText(false);
    words->setFrameStyle(QFrame::NoFrame);
    words->setWordWrapMode(QTextOption::WrapAtWordBoundaryOrAnywhere);
    words->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    // A label's ground, as the words of every other dialogue stand on.
    words->viewport()->setAutoFillBackground(false);
    words->setPlainText(said);
    words->setAccessibleName(QStringLiteral("What is asked"));
    if (parent != nullptr && parent->accessibleDescription().isEmpty()) {
        parent->setAccessibleDescription(said.section(QLatin1Char('\n'), 0, 0));
    }
    words->setMinimumWidth(kWide);
    words->document()->setTextWidth(kWide - words->verticalScrollBar()->sizeHint().width());
    const int tall = static_cast<int>(std::ceil(words->document()->size().height()));
    words->setMinimumHeight(std::min(tall, kTallest));
    words->setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Expanding);
    return words;
}

/// ISO 32000-2 12.7.5.3, Table 232's MaxLen on a one-line entry, counted as the model counts it.
///
/// Table 232: "The maximum length of the field's text, in characters". `pdf-model`'s
/// `held_to_max_len` counts code points, and so does the multiline control below; a `QLineEdit`'s
/// own `setMaxLength` counts UTF-16 units instead, which takes two characters outside the Basic
/// Multilingual Plane where `/MaxLen 4` allows four, and cuts a paste between the two halves of a
/// surrogate pair. So the cap is this validator's, which `QLineEdit` runs on every change before it
/// emits `textEdited`: the characters past the limit that the change put in front of the cursor
/// come out first, then any rest off the end, as the multiline control cuts (review 2392-Q06, ADR
/// 4128).
///
/// **The limit is on what a person puts in.** The file may state a `/V` longer than its `/MaxLen`,
/// and a Table 199 `/F` may display more than the field holds; a control that cut either would show
/// less than the field and differ from it at every refresh. So text the window writes is admitted
/// whole (`writeTheLine`), and an edit may shorten it and not lengthen it (ADR 9929).
class CharacterCap final : public QValidator {
public:
    CharacterCap(int cap, QObject* parent) : QValidator(parent), cap_(cap) {}

    State validate(QString& input, int& pos) const override
    {
        std::u32string points = input.toStdU32String();
        const auto cap = std::max(static_cast<std::size_t>(cap_), held_);
        held_ = std::min(points.size(), cap);
        if (points.size() <= cap) {
            return Acceptable;
        }
        const std::size_t excess = points.size() - cap;
        std::size_t before = QStringView(input).left(pos).toString().toStdU32String().size();
        const std::size_t taken = std::min(excess, before);
        points.erase(before - taken, taken);
        before -= taken;
        points.resize(cap);
        before = std::min(before, cap);
        input = QString::fromStdU32String(points);
        pos = static_cast<int>(QString::fromStdU32String(points.substr(0, before)).size());
        return Acceptable;
    }

    /// Admits text of the window's own writing, however long.
    void admit(const QString& written) const
    {
        held_ = written.toStdU32String().size();
    }

private:
    int cap_;
    /// How many characters the line holds, which `validate` learns of each edit; `mutable` because
    /// Qt validates through a const interface.
    mutable std::size_t held_ = 0;
};

/// Holds `entry` to `cap` characters, where the field states one (a negative `cap` states none).
void capInCharacters(QLineEdit* entry, int cap)
{
    if (cap >= 0) {
        entry->setValidator(new CharacterCap(cap, entry));
    }
}

/// Writes `text` into a line edit whole, past any limit on what a person may put in it.
void writeTheLine(QLineEdit* entry, const QString& text)
{
    if (const auto* cap = dynamic_cast<const CharacterCap*>(entry->validator()); cap != nullptr) {
        cap->admit(text);
    }
    entry->setText(text);
}

/// The line of text a control is typed into: the line edit itself, or an editable combo box's.
QLineEdit* lineOf(QWidget* control)
{
    if (auto* combo = qobject_cast<QComboBox*>(control); combo != nullptr) {
        return combo->lineEdit();
    }
    return qobject_cast<QLineEdit*>(control);
}

/// Shows `shows` in a line of text that shows something else.
///
/// Qt selects a line edit's whole text as a Tab gives it the keyboard; the characters that replace
/// the displayed string keep that, and otherwise the caret is after them, where `setText` leaves it.
void showTheLine(QLineEdit* line, const QString& shows, bool holds)
{
    if (line->text() == shows) {
        return;
    }
    const bool whole = line->hasSelectedText() && line->selectedText() == line->text();
    writeTheLine(line, shows);
    if (holds && whole) {
        line->selectAll();
    }
}

/// Shows what a choice field holds in its combo box: the option at `row`, or none where `row` is -1.
///
/// ISO 32000-2 §12.7.5.4: "The default value of V is null , indicating that no item is currently
/// selected", so none is written like any other answer. A box with Table 233 bit 19's text box shows
/// `shows` in it, which need not be an option at all. That box is left alone while the person is
/// typing what it shows: moving the index rewrites the text, and the caret and a completion's
/// selection go with it (ADR 9749).
void showTheChoice(QComboBox* combo, int row, const QString& shows, bool holds)
{
    QLineEdit* line = combo->lineEdit();
    if (line != nullptr && holds && line->text() == shows) {
        return;
    }
    if (line == nullptr && combo->placeholderText() != shows) {
        // What a box with no option current shows: a value the file states that is none of its
        // options, which an empty box would not tell of (ADR 9929). Before the index, because Qt
        // chooses the first option of a box whose placeholder is emptied while none is current.
        combo->setPlaceholderText(shows);
    }
    if (combo->currentIndex() != row) {
        combo->setCurrentIndex(row);
    }
    if (line != nullptr) {
        showTheLine(line, shows, holds);
    }
}

/// How many rows §12.3.3's `/Count` will open before the tree stops obeying it.
///
/// The same bound `viewer-gtk` sets, and for the same reason: ISO 32000-2's own outline is nine
/// hundred items, so "do what the file asked" has to have an end.
constexpr int kExpansionLimit = 4096;

/// How large ISO 32000-2 §12.3.4's miniatures are drawn, in logical pixels.
///
/// A choice, and the same one the other two hosts make: about 140 pixels of height shows a
/// portrait page's miniature at roughly the size a producer writes one — Table 87's examples are a
/// few score samples on a side — with room for the page's label under it.
constexpr int kMiniatureWidth = 120;
constexpr int kMiniatureHeight = 140;

/// How far ISO 32000-2 §12.5.6.14's text sits from the edge of its window, in logical pixels.
///
/// A choice, and the same one `viewer-gtk` makes: the clause states a rectangle and not one word
/// about what a window looks like inside it.
constexpr int kPopupPadding = 5;

/// How large a mark one of ISO 32000-2 §12.9's traced points gets, in logical pixels.
///
/// A choice, and the same one `viewer-gtk` makes: the clause states the arithmetic over a path
/// and not one word about what a person sees while they trace it. Small enough not to cover the
/// thing being measured, large enough to find on a dense page.
constexpr qreal kMeasuredPoint = 2.5;

/// One page of the document strip: an empty holder, or one already holding the view.
///
/// Every page but the current one is empty; see `MainWindow::documents_` for why.
static QWidget* newDocumentPage(QWidget* view)
{
    auto* holder = new QWidget;
    auto* layout = new QVBoxLayout(holder);
    layout->setContentsMargins(0, 0, 0, 0);
    if (view != nullptr) {
        layout->addWidget(view);
    }
    return holder;
}

/// Keeps from a dialogue every key and press that was not made at it, for as long as this stands (ADR
/// 10370): one that comes before the dialogue has painted was made at the window under it, and the repeats
/// of a key held down since before are no press of their own. An Enter typed into a form would otherwise
/// answer the question the form had just raised. `viewer_host::card_keys` states the rule for the windows
/// that draw their own cards.
///
/// **The second press of a double click is the first one's** (ADR 10658): made at the dialogue before, or
/// at the page, it answers nothing in the one that has gone up under the pointer since. The rule is
/// `viewer_host::card_keys::Presses`', kept here because every press reaches Qt's filter first.
class PressedAt final : public QObject {
public:
    explicit PressedAt(const QDialog& dialog)
        : dialog_(dialog), number_(++guarded_)
    {
        qApp->installEventFilter(this);
    }

    /// Notes a press on a window that is no dialogue of these.
    static void elsewhere(const QMouseEvent& press) { isOf(press, 0); }

    bool eventFilter(QObject* watched, QEvent* event) override
    {
        const auto* widget = qobject_cast<const QWidget*>(watched);
        if (widget == nullptr || !isTheDialogues(*widget)) {
            return false;
        }
        // What a list opened from the dialogue paints is not the dialogue's picture.
        if (event->type() == QEvent::Paint && widget->window() != &dialog_) {
            return false;
        }
        switch (event->type()) {
        case QEvent::Paint:
            painted_ = true;
            return false;
        case QEvent::MouseButtonPress:
        case QEvent::MouseButtonDblClick: {
            // A run that began before there was anything to see is nobody's answer, nor is its second press.
            const bool own = isOf(*static_cast<const QMouseEvent*>(event), painted_ ? number_ : 0);
            if (painted_ && !own) {
                // Heard, so that a button that does nothing is not taken for one that is broken.
                QApplication::beep();
            }
            return !own || !painted_;
        }
        case QEvent::ShortcutOverride:
        case QEvent::KeyPress: {
            const auto* key = static_cast<const QKeyEvent*>(event);
            if (!painted_) {
                return true;
            }
            if (key->isAutoRepeat()) {
                return !pressedHere_.contains(key->key());
            }
            pressedHere_.insert(key->key());
            return false;
        }
        default:
            return false;
        }
    }

private:
    /// Whether `widget` is in the dialogue or in a list one of its boxes opened, which is a window of its
    /// own and has the box for a parent.
    bool isTheDialogues(const QWidget& widget) const
    {
        const QWidget* window = widget.window();
        while (window != &dialog_ && window->windowType() == Qt::Popup && window->parentWidget() != nullptr) {
            window = window->parentWidget()->window();
        }
        return window == &dialog_;
    }

    /// Whether `press` is of the window `whose`: it is, unless it goes on with a run of presses, each
    /// within a double click's time of the one before, that began at another. One that is not does not
    /// lengthen the run, so a person who presses again is not put off again. A press reaches the filter once
    /// for each widget it is offered to, and is told the same each time.
    static bool isOf(const QMouseEvent& press, quint64 whose)
    {
        const quint64 at = press.timestamp();
        const auto within = static_cast<quint64>(QApplication::doubleClickInterval());
        const bool goesOn = pressed_ && at >= lastPress_ && at - lastPress_ <= within;
        if (goesOn && runBeganAt_ != whose) {
            return false;
        }
        pressed_ = true;
        runBeganAt_ = whose;
        lastPress_ = at;
        return true;
    }

    static inline quint64 guarded_ = 0;
    static inline bool pressed_ = false;
    static inline quint64 lastPress_ = 0;
    static inline quint64 runBeganAt_ = 0;

    const QDialog& dialog_;
    const quint64 number_;
    bool painted_ = false;
    QSet<int> pressedHere_;
};

/// Tells [`PressedAt`] of every press no dialogue has taken, for as long as the program runs: a link
/// clicked twice raises its question with the first press and would answer it with the second. A dialogue's
/// own filter was installed later, so it is asked first, and the press it has noted is not another's.
class PressesOnTheWindow final : public QObject {
public:
    using QObject::QObject;

    bool eventFilter(QObject* watched, QEvent* event) override
    {
        const auto type = event->type();
        if (type == QEvent::MouseButtonPress || type == QEvent::MouseButtonDblClick) {
            if (watched->isWidgetType()) {
                PressedAt::elsewhere(*static_cast<const QMouseEvent*>(event));
            }
        }
        return false;
    }
};

/// How long a question waits before it is put again where the host is in use: short enough not to be
/// seen, and not a spin while a nested event loop holds the host.
constexpr int kAskAgainMs = 50;

/// One quadrilateral as a closed path, in the logical pixels Qt paints in.
QPainterPath pathOf(const QtQuad& quad, qreal scale)
{
    QPainterPath path;
    path.moveTo(quad.x0 / scale, quad.y0 / scale);
    path.lineTo(quad.x1 / scale, quad.y1 / scale);
    path.lineTo(quad.x2 / scale, quad.y2 / scale);
    path.lineTo(quad.x3 / scale, quad.y3 / scale);
    path.closeSubpath();
    return path;
}

/// The desktop's accent colour, and the name of the palette role it actually came from.
struct Accented
{
    QColor colour;
    QString role;
};

/// §12.5.1's focus ring, in whichever of two palette roles this Qt has.
///
/// **`QPalette::Accent` is Qt 6.6's, and a long-term distribution ships older.** Asking for the
/// enumerator unconditionally is not a portable request but a version requirement, and this file
/// made it silently: on Ubuntu's LTS — which is what CI's `qt6-base-dev` is — `window.cpp` did
/// not compile at all, and the whole workspace's `clippy` and `test` failed behind it for weeks.
/// So the floor this crate builds against is the Qt 6 that is actually installed, and the accent
/// is asked for where the enumerator exists.
///
/// `Highlight` is what stands in, because it is the same idea one step less specific: it is the
/// selection brush, which on most colour schemes *is* the accent, and it is a colour from the
/// desktop rather than one invented here. What must not happen is the host reporting an accent it
/// did not get — `doc/ui-boundary.md`'s argument for chrome crossing as geometry rests on that
/// sentence being checkable — so the role's own name travels beside the colour and `MainWindow`
/// prints whichever one this build asked for. ADR 0246, ADR 0450.
Accented accentOf(const QPalette& colours)
{
#if QT_VERSION >= QT_VERSION_CHECK(6, 6, 0)
    return {colours.color(QPalette::Accent), QStringLiteral("QPalette::Accent")};
#else
    return {colours.color(QPalette::Highlight),
            QStringLiteral("QPalette::Highlight, this Qt being older than 6.6, which is where "
                           "QPalette::Accent begins")};
#endif
}

} // namespace

// ---------------------------------------------------------------------------------------------
// PanelModel
// ---------------------------------------------------------------------------------------------

PanelModel::PanelModel(QObject* parent) : QAbstractItemModel(parent)
{
    nodes_.push_back(Node{-1, -1, {}});
}

void PanelModel::setRows(const rust::Vec<QtRow>& rows)
{
    beginResetModel();
    // Kept by file name, and another document's file, or another page's, may have the same one.
    previews_.clear();
    steps_.clear();
    rows_.clear();
    nodes_.clear();
    nodeOfFlat_.clear();
    nodes_.push_back(Node{-1, -1, {}});

    // The rows arrive depth first with a depth on each, so one pass and a stack of open parents
    // rebuilds the tree. `open[d]` is the node that a row of depth `d + 1` belongs under.
    std::vector<int> open;
    open.push_back(0);
    headings_.clear();
    for (std::size_t i = 0; i < rows.size(); ++i) {
        const QtRow& row = rows[i];
        // ISO 32000-2 Table 153's `/View`: the schema "presented in a multi- column format", one
        // column per field. Every row of one panel carries the same headings in the same order —
        // `viewer_host::panel::collection_rows` builds them from one list — so the widest row is
        // the panel's header, and a row carrying none (every panel but the collection's) leaves
        // this empty and the model at its two columns.
        if (row.headings.size() > headings_.size()) {
            headings_.clear();
            for (const auto& heading : row.headings) {
                headings_.push_back(text(heading));
            }
        }
        rows_.push_back(row);
        const std::size_t depth = static_cast<std::size_t>(row.depth) + 1;
        // A malformed depth — one that skips a level — would index past the stack. Clamping is
        // the only answer that keeps a row visible, and the Rust side cannot produce it.
        while (open.size() > depth) {
            open.pop_back();
        }
        const int parent = open.empty() ? 0 : open.back();
        const int id = static_cast<int>(nodes_.size());
        nodes_.push_back(Node{static_cast<int>(i), parent, {}});
        nodes_[static_cast<std::size_t>(parent)].children.push_back(id);
        nodeOfFlat_.push_back(id);
        open.push_back(id);
    }
    endResetModel();
}

bool PanelModel::follow(const rust::Vec<QtRow>& rows)
{
    if (rows.size() != rows_.size()) {
        return false;
    }
    for (std::size_t i = 0; i < rows.size(); ++i) {
        QtRow shown = rows_[i];
        shown.on = rows[i].on;
        if (!(shown == rows[i])) {
            return false;
        }
    }
    for (std::size_t i = 0; i < rows.size(); ++i) {
        if (rows_[i].on != rows[i].on) {
            rows_[i].on = rows[i].on;
            const QModelIndex at = indexOfFlatRow(static_cast<int>(i));
            Q_EMIT dataChanged(at, at, {Qt::CheckStateRole});
        }
    }
    return true;
}

void PanelModel::setHost(const Host* host)
{
    host_ = host;
}

// ISO 32000-2 §12.3.6's picture for one row. The attachment's own first page's §12.3.4 `/Thumb`
// where the layout asks for a thumbnail or a preview and the file states one — "an image that
// shall be used as a thumbnail image representing the page", which is the picture that file's
// producer wrote — and the icon theme's picture for the kind otherwise, which is also what Table
// 153's `/View T` asks for outright. ADR 1251.
QPixmap PanelModel::pictureFor(const QtRow& row) const
{
    const QString key = text(row.key);
    if (row.picture >= 2 && host_ != nullptr && !key.isEmpty()) {
        const auto held = previews_.constFind(key);
        if (held != previews_.constEnd()) {
            if (!held.value().isNull()) {
                return held.value();
            }
        } else {
            const QByteArray utf8 = key.toUtf8();
            const QtPage preview = host_->attachment_preview(
                rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size())));
            QPixmap picture;
            if (rgbaFits("an attachment's preview", preview.width, preview.height,
                         preview.pixels.size())) {
                const QImage image(preview.pixels.data(), static_cast<int>(preview.width),
                                   static_cast<int>(preview.height),
                                   static_cast<int>(preview.width) * 4, QImage::Format_RGBA8888);
                picture = QPixmap::fromImage(image.copy());
            }
            // A file with no picture is held as one, so the same embedded document is not opened
            // again on the next paint; the bound is the bridge's, not a second number here. One the
            // viewer has not said yet is not held, and is asked again on that paint (ADR 10459).
            if (!preview.waiting) {
                if (previews_.size() >= static_cast<int>(host_->kept_miniatures())) {
                    previews_.clear();
                }
                previews_.insert(key, picture);
            }
            if (!picture.isNull()) {
                return picture;
            }
        }
    }
    const QIcon icon = QIcon::fromTheme(text(row.icon));
    const int side = row.picture >= 3 ? 128 : (row.picture == 2 ? 64 : 0);
    return side > 0 ? icon.pixmap(side, side) : QPixmap();
}

const PanelModel::Node* PanelModel::nodeAt(const QModelIndex& index) const
{
    const quintptr id = index.isValid() ? index.internalId() : 0;
    if (id >= nodes_.size()) {
        return nullptr;
    }
    return &nodes_[static_cast<std::size_t>(id)];
}

int PanelModel::flatRow(const QModelIndex& index) const
{
    const Node* node = nodeAt(index);
    return node == nullptr ? -1 : node->flat;
}

QModelIndex PanelModel::indexOfFlatRow(int flat) const
{
    if (flat < 0 || static_cast<std::size_t>(flat) >= nodeOfFlat_.size()) {
        return {};
    }
    const int id = nodeOfFlat_[static_cast<std::size_t>(flat)];
    const Node& node = nodes_[static_cast<std::size_t>(id)];
    const Node& parent = nodes_[static_cast<std::size_t>(node.parent)];
    for (std::size_t row = 0; row < parent.children.size(); ++row) {
        if (parent.children[row] == id) {
            return createIndex(static_cast<int>(row), 0, static_cast<quintptr>(id));
        }
    }
    return {};
}

QString PanelModel::keyOfFlatRow(int flat) const
{
    if (flat < 0 || static_cast<std::size_t>(flat) >= rows_.size()) {
        return {};
    }
    return text(rows_[static_cast<std::size_t>(flat)].key);
}

bool PanelModel::isBeneath(int flat) const
{
    return flat >= 0 && static_cast<std::size_t>(flat) < rows_.size()
        && rows_[static_cast<std::size_t>(flat)].beneath;
}

bool PanelModel::isPictured(int flat) const
{
    return flat >= 0 && static_cast<std::size_t>(flat) < rows_.size()
        && rows_[static_cast<std::size_t>(flat)].pictured;
}

void PanelModel::stepsMoved()
{
    steps_.clear();
    for (std::size_t flat = 0; flat < rows_.size(); ++flat) {
        if (rows_[flat].pictured) {
            const QModelIndex at = indexOfFlatRow(static_cast<int>(flat));
            Q_EMIT dataChanged(at, at, {Qt::DecorationRole});
        }
    }
}

QPixmap PanelModel::stepFor(int flat) const
{
    const auto held = steps_.constFind(flat);
    if (held != steps_.constEnd()) {
        return held.value();
    }
    const auto extent = host_->step_extent();
    const QtPage step = host_->step_picture(static_cast<std::size_t>(flat));
    QPixmap picture;
    if (step.width > 0
        && rgbaFits("a picture of what was changed", step.width, step.height, step.pixels.size())) {
        const QImage image(step.pixels.data(), static_cast<int>(step.width),
                           static_cast<int>(step.height), static_cast<int>(step.width) * 4,
                           QImage::Format_RGBA8888);
        picture = QPixmap::fromImage(image.copy());
        picture.setDevicePixelRatio(static_cast<double>(step.width) / extent[0]);
    } else {
        // The room for it, so that no line moves when it comes.
        picture = QPixmap(static_cast<int>(extent[0]), static_cast<int>(extent[1]));
        picture.fill(Qt::transparent);
    }
    steps_.insert(flat, picture);
    return picture;
}

int PanelModel::flatRowOfKey(const QString& key) const
{
    for (std::size_t flat = 0; flat < rows_.size() && !key.isEmpty(); ++flat) {
        if (rows_[flat].beneath && text(rows_[flat].key) == key) {
            return static_cast<int>(flat);
        }
    }
    return -1;
}

QString PanelModel::lineOf(const QModelIndex& index) const
{
    for (QModelIndex at = index.siblingAtColumn(0); at.isValid(); at = parent(at)) {
        const int flat = flatRow(at);
        if (isBeneath(flat) && !keyOfFlatRow(flat).isEmpty()) {
            return keyOfFlatRow(flat);
        }
    }
    return {};
}

QModelIndex PanelModel::index(int row, int column, const QModelIndex& parent) const
{
    const Node* node = nodeAt(parent);
    if (node == nullptr || row < 0 || static_cast<std::size_t>(row) >= node->children.size()) {
        return {};
    }
    return createIndex(row, column, static_cast<quintptr>(node->children[static_cast<std::size_t>(row)]));
}

QModelIndex PanelModel::parent(const QModelIndex& child) const
{
    const Node* node = nodeAt(child);
    if (node == nullptr || node->parent <= 0) {
        return {};
    }
    const Node& parent = nodes_[static_cast<std::size_t>(node->parent)];
    const Node& above = nodes_[static_cast<std::size_t>(parent.parent < 0 ? 0 : parent.parent)];
    for (std::size_t row = 0; row < above.children.size(); ++row) {
        if (above.children[row] == node->parent) {
            return createIndex(static_cast<int>(row), 0, static_cast<quintptr>(node->parent));
        }
    }
    return {};
}

int PanelModel::rowCount(const QModelIndex& parent) const
{
    if (parent.column() > 0) {
        return 0;
    }
    const Node* node = nodeAt(parent);
    return node == nullptr ? 0 : static_cast<int>(node->children.size());
}

int PanelModel::columnCount(const QModelIndex&) const
{
    // Two columns, which is Qt's own way of showing a second line and is where the two hosts
    // diverge in shape rather than in data: `viewer-gtk` stacks the label and the detail in a
    // `GtkBox` inside one column, because a `GtkListView` row is a widget.
    //
    // ISO 32000-2 Table 153's `/View D` asks for "all information in the Schema dictionary
    // presented in a multi- column format", so a collection's panel is the name column plus one
    // per schema field instead. ADR 1215.
    if (headings_.empty()) {
        return 2;
    }
    return 1 + static_cast<int>(headings_.size());
}

QVariant PanelModel::data(const QModelIndex& index, int role) const
{
    const int flat = flatRow(index);
    if (flat < 0 || static_cast<std::size_t>(flat) >= rows_.size()) {
        return {};
    }
    const QtRow& row = rows_[static_cast<std::size_t>(flat)];
    if (role == Qt::EditRole && row.action == 5) {
        return text(row.typed);
    }
    if (role == Qt::DisplayRole) {
        if (index.column() == 0) {
            // A line of What I Changed has the width of the panel, with its place beneath it.
            return row.beneath && !row.detail.empty() ? text(row.label) + QLatin1Char('\n') + text(row.detail)
                                                      : text(row.label);
        }
        if (headings_.empty()) {
            return text(row.detail);
        }
        // Table 153's schema columns, one field each. A row with fewer cells than the header has
        // columns is a folder rather than a file — §12.3.5.2's nodes carry no schema fields — and
        // an empty cell is what a tree shows for one.
        const std::size_t cell = static_cast<std::size_t>(index.column() - 1);
        return cell < row.values.size() ? text(row.values[cell]) : QVariant{};
    }
    // Table 153's `/View T`: "each file in the collection denoted by a small icon", and §12.3.6's
    // three further layouts, which are built out of thumbnails and previews of the attachments
    // themselves. The icon's name is `viewer_host::panel::Icon::theme_name`'s and its picture is
    // the running theme's, because the clause states no artwork at all. ADRs 1215, 1251.
    if (role == Qt::DecorationRole && index.column() == 0 && row.pictured && host_ != nullptr) {
        // The same picture in a chosen row, which a style would lay its own colour over.
        const QPixmap step = stepFor(flat);
        QIcon icon(step);
        icon.addPixmap(step, QIcon::Selected);
        return icon;
    }
    if (role == Qt::DecorationRole && index.column() == 0 && row.picture > 0) {
        if (row.picture == 1) {
            return QIcon::fromTheme(text(row.icon));
        }
        const QPixmap picture = pictureFor(row);
        if (!picture.isNull()) {
            return picture;
        }
        return QIcon::fromTheme(text(row.icon));
    }
    // §12.3.6's thumbnails and previews are pictures rather than icons, so the row is as tall as
    // the picture asks. The sizes are this toolkit's ink: the clause says "thumbnails" and "a
    // large size preview" and states no measurement. ADR 1251.
    if (role == Qt::SizeHintRole && row.picture >= 2) {
        const int side = row.picture >= 3 ? 128 : 64;
        return QSize(side, side + 4);
    }
    // §8.11.4.3's switch is a *role* here and a widget in the other host. Qt puts the check box
    // in the model; GTK4's list view puts a `GtkCheckButton` in the row. ADR 0246.
    if (role == Qt::CheckStateRole && index.column() == 0 && row.action == 2) {
        return row.on ? Qt::Checked : Qt::Unchecked;
    }
    // `viewer_host::PanelRow::emphasis` — §12.3.5.1's `/D`, "the document that shall be initially
    // presented in the user interface". The clause states no appearance for it, so this is Qt's
    // own way of setting one row before the others; GTK adds a `heading` class and `viewer-ui`
    // draws the label bold. Which row it is, is the one shared decision.
    // Table 152's flags, "display the item in italic" and "display the item in bold", set the
    // same `Qt::FontRole` §12.3.5.1's mark does; an outline row never carries that mark, so the
    // two never meet on one row, and bold is bold whichever asked.
    if (role == Qt::FontRole && (row.emphasis || row.bold || row.italic || row.stands == 2)) {
        QFont font;
        font.setStrikeOut(row.stands == 2);
        font.setBold(row.emphasis || row.bold);
        font.setItalic(row.italic);
        return font;
    }
    // Table 151's `/C`, "the colour that shall be used for the outline entry's text", in the
    // DeviceRGB components `viewer_host::ItemStyle::ink` rounded to eight bits.
    // What it is drawn in on this theme's ground is the shared half's to say (ADR 11165).
    if (role == Qt::ForegroundRole && row.inked) {
        const auto* view = qobject_cast<const QWidget*>(QObject::parent());
        const QPalette palette = view != nullptr ? view->palette() : QGuiApplication::palette();
        const std::uint32_t ink =
            outline_ink(row.ink, palette.color(QPalette::Base).rgb() & 0xFFFFFFU);
        return ink == 0 ? QVariant() : QBrush(QColor::fromRgb(static_cast<QRgb>(ink)));
    }
    // A sentence about the document is dimmed and still read, so it is in the palette's ink for a hint
    // and not in that of a thing that is switched off, which is hardly to be seen on some themes.
    if (role == Qt::ForegroundRole && (row.note || row.stands != 0)) {
        const auto* view = qobject_cast<const QWidget*>(QObject::parent());
        return QBrush((view != nullptr ? view->palette() : QGuiApplication::palette())
                          .color(QPalette::PlaceholderText));
    }
    if (role == Qt::AccessibleTextRole && row.beneath && !row.detail.empty()) {
        return QStringLiteral("%1, %2").arg(text(row.label), text(row.detail));
    }
    // The whole of what a narrow panel cuts short.
    if (role == Qt::ToolTipRole && row.beneath) {
        return plainTip(data(index.siblingAtColumn(0), Qt::DisplayRole).toString());
    }
    if (role == Qt::ToolTipRole && !row.detail.empty()) {
        return plainTip(text(row.detail));
    }
    return {};
}

QVariant PanelModel::headerData(int section, Qt::Orientation orientation, int role) const
{
    if (orientation != Qt::Horizontal || role != Qt::DisplayRole) {
        return {};
    }
    if (section == 0) {
        return QStringLiteral("Name");
    }
    // Table 155's `/N` is "[t]he textual field name that shall be presented to the user by the
    // interactive PDF processor", so a collection's header is the document's own words.
    const std::size_t heading = static_cast<std::size_t>(section - 1);
    if (heading < headings_.size()) {
        return headings_[heading];
    }
    return QStringLiteral("Detail");
}

bool PanelModel::setData(const QModelIndex& index, const QVariant& value, int role)
{
    if (role == Qt::EditRole && (flags(index) & Qt::ItemIsEditable) != 0) {
        Q_EMIT typed(flatRow(index), value.toString());
        return true;
    }
    if (role != Qt::CheckStateRole) {
        return false;
    }
    const int flat = flatRow(index);
    if (flat < 0 || static_cast<std::size_t>(flat) >= rows_.size()) {
        return false;
    }
    QtRow& row = rows_[static_cast<std::size_t>(flat)];
    if (row.action != 2 || row.locked) {
        return false;
    }
    row.on = value.toInt() == Qt::Checked;
    Q_EMIT dataChanged(index, index, {Qt::CheckStateRole});
    Q_EMIT switched(flat, row.on);
    return true;
}

Qt::ItemFlags PanelModel::flags(const QModelIndex& index) const
{
    Qt::ItemFlags flags = Qt::ItemIsEnabled | Qt::ItemIsSelectable;
    const int flat = flatRow(index);
    if (flat < 0 || static_cast<std::size_t>(flat) >= rows_.size()) {
        return flags;
    }
    const QtRow& row = rows_[static_cast<std::size_t>(flat)];
    // Table 99's `/Locked`: "[t]he state of a locked group cannot be changed through the user
    // interface of an interactive PDF processor." The check box stays visible and shows the
    // document's own answer; what it loses is `ItemIsUserCheckable`, which is Qt's own way of
    // saying the state is not a person's to change.
    if (row.action == 2 && index.column() == 0 && !row.locked) {
        flags |= Qt::ItemIsUserCheckable;
    }
    // A line to type in, where its value stands: beside the name, or across the row.
    if (row.action == 5 && index.column() == (row.beneath ? 0 : 1)) {
        flags |= Qt::ItemIsEditable;
    }
    // `viewer_host::PanelRow::note` — a sentence about the document rather than a thing in it,
    // such as §14.3.2's heading or "No articles in this document.". Clearing
    // `ItemIsEnabled` is Qt's own way of saying a row is not a thing to act on, and it draws it in
    // the disabled palette, which is what the other two hosts dim.
    if (row.note) {
        flags &= ~(Qt::ItemIsEnabled | Qt::ItemIsSelectable);
    }
    return flags;
}

// ---------------------------------------------------------------------------------------------
// PageModel
// ---------------------------------------------------------------------------------------------

PageModel::PageModel(Fetch fetch, int kept, QObject* parent)
    : QAbstractListModel(parent), fetch_(std::move(fetch)), kept_(kept > 0 ? kept : 1)
{
}

void PageModel::setCount(int count)
{
    beginResetModel();
    count_ = count > 0 ? count : 0;
    held_.clear();
    endResetModel();
}

int PageModel::rowCount(const QModelIndex& parent) const
{
    return parent.isValid() ? 0 : count_;
}

QVariant PageModel::data(const QModelIndex& index, int role) const
{
    if (!index.isValid() || index.row() < 0 || index.row() >= count_) {
        return {};
    }
    const Held* row = held(index.row());
    if (role == Qt::DisplayRole) {
        // A page whose row could not be asked for is still a page, and a blank cell in a list of
        // pages is a page a reader cannot navigate to. Its number is what the standard guarantees:
        // "[e]ach page in a PDF document shall be identified by an integer page index".
        return row != nullptr ? row->label : QStringLiteral("Page %1").arg(index.row() + 1);
    }
    if (role == Qt::DecorationRole && row != nullptr && !row->picture.isNull()) {
        return row->picture;
    }
    return {};
}

const PageModel::Held* PageModel::held(int row) const
{
    const auto found = held_.find(row);
    if (found != held_.end()) {
        return &found->second;
    }
    const std::optional<QtPage> answered = fetch_(row);
    if (!answered.has_value()) {
        return nullptr;
    }
    Held made;
    made.label = QString::fromUtf8(answered->label.data(),
                                   static_cast<qsizetype>(answered->label.size()));
    if (rgbaFits("a page's thumbnail", answered->width, answered->height,
                 answered->pixels.size())) {
        // The same layout a frame's pixels arrive in — row-major RGBA8, top row first, no row
        // padding — so this is a wrap and a copy, and no conversion at all. The copy is the
        // `QPixmap`'s: `QImage` here borrows the bridge's `rust::Vec`, which ends at this scope.
        const QImage borrowed(answered->pixels.data(), static_cast<int>(answered->width),
                              static_cast<int>(answered->height),
                              static_cast<qsizetype>(answered->width) * 4,
                              QImage::Format_RGBA8888);
        // **Fitted to the box rather than drawn at its own sample size**, which is a documented
        // choice and the one the other two hosts make: §12.3.4 says nothing about how large a
        // miniature is shown, and a producer's 76x99 thumbnail beside a `GtkPicture` scaled to the
        // same box would be two hosts disagreeing about a question the standard does not ask.
        // §8.9.5.3's `/Interpolate` is where a file gets a say in how that magnification looks.
        made.picture = QPixmap::fromImage(borrowed)
                           .scaled(kMiniatureWidth, kMiniatureHeight, Qt::KeepAspectRatio,
                                   Qt::SmoothTransformation);
    }
    const auto placed = held_.emplace(row, std::move(made)).first;
    while (static_cast<int>(held_.size()) > kept_) {
        // The two ends of an ordered map are the two candidates for "furthest from here". The same
        // policy `viewer_host::Miniatures` applies in the two hosts written in Rust, under the
        // same bound, asked for across the bridge.
        const int first = held_.begin()->first;
        const int last = held_.rbegin()->first;
        const int furthest = (row - first >= 0 ? row - first : first - row)
                                     >= (row - last >= 0 ? row - last : last - row)
                                 ? first
                                 : last;
        if (furthest == row) {
            break;
        }
        held_.erase(furthest);
    }
    return &placed->second;
}

// ---------------------------------------------------------------------------------------------
// ChromeOverlay
// ---------------------------------------------------------------------------------------------

ChromeOverlay::ChromeOverlay(QWidget* parent) : QWidget(parent)
{
    setAttribute(Qt::WA_TransparentForMouseEvents, true);
    setAttribute(Qt::WA_NoSystemBackground, true);
    setAttribute(Qt::WA_TranslucentBackground, true);
}

void ChromeOverlay::setShapes(QVector<QtQuad> selection, QVector<QtQuad> matches,
                              QVector<QtQuad> highlights, QVector<QtQuad> focus,
                              QVector<QPointF> measuring, QVector<QtQuad> held, qreal scale)
{
    selection_ = std::move(selection);
    matches_ = std::move(matches);
    highlights_ = std::move(highlights);
    focus_ = std::move(focus);
    measuring_ = std::move(measuring);
    held_ = std::move(held);
    scale_ = scale > 0.0 ? scale : 1.0;
    update();
}

void ChromeOverlay::setOver(QtOver over)
{
    over_ = std::move(over);
    update();
}

void ChromeOverlay::paintEvent(QPaintEvent*)
{
    if (selection_.isEmpty() && matches_.isEmpty() && highlights_.isEmpty() && focus_.isEmpty()
        && measuring_.isEmpty() && held_.isEmpty() && over_.strokes.empty() && over_.shade == 0) {
        return;
    }
    QPainter painter(this);
    painter.setRenderHint(QPainter::Antialiasing, true);

    // `doc/ui-boundary.md`: "[e]mitting them as quads and points lets a native host draw selection
    // in **macOS's selection colour, KDE's accent, the Windows highlight brush**".
    //
    // **On Qt that sentence is literally satisfiable, and on GTK4 it was not.** ADR 0244 had to
    // record that GTK 4.22 exposes no accent colour to application code at all and settle for the
    // theme's foreground. `QPalette::Accent` has existed since Qt 6.6 and is the desktop's own —
    // KDE writes it from the colour scheme — and `QPalette::Highlight` is the selection brush
    // beside it. Both are asked for here, which is the argument for chrome crossing as geometry
    // paying off rather than being defended. ADR 0246. Which of the two a build older than Qt 6.6
    // gets, and why it says so out loud, is `accentOf` above.
    const QPalette& colours = palette();
    painter.setPen(Qt::NoPen);

    // ISO 32000-2 Annex O's highlighted rectangle, under everything else: the annex leaves its
    // nature to a processor, and what this one has to offer is the platform's own colour at the
    // faintest of the three weights — it is a statement about how the document was opened rather
    // than about what a person is doing in it.
    QColor asked = colours.color(QPalette::Highlight);
    asked.setAlphaF(0.18f);
    painter.setBrush(asked);
    for (const QtQuad& quad : highlights_) {
        painter.drawPath(pathOf(quad, scale_));
    }

    // Every other occurrence of the find bar's string, under the selection and fainter. The
    // standard says nothing whatever about what a match looks like, so this is a choice: the same
    // platform colour at a third of the alpha, so that "where else the word is" and "which one you
    // are on" are the same hue and never the same weight.
    QColor other = colours.color(QPalette::Highlight);
    other.setAlphaF(0.12f);
    painter.setBrush(other);
    for (const QtQuad& quad : matches_) {
        painter.drawPath(pathOf(quad, scale_));
    }

    QColor selection = colours.color(QPalette::Highlight);
    selection.setAlphaF(0.35f);
    painter.setBrush(selection);
    for (const QtQuad& quad : selection_) {
        painter.drawPath(pathOf(quad, scale_));
    }

    // ISO 32000-2 12.9's traced path itself — the rubber band. Solid and on top, because every
    // other shape here is one the document or a search put on the page and this is the one a
    // person is drawing. Each press is marked as well as joined: the path between two points is a
    // straight line, so a third point put down on top of a second would otherwise show nothing.
    // The size is a choice, and written down as one: the clause states the arithmetic over a path
    // and not one word about what a person sees while they trace it. ADR 1264.
    if (!measuring_.isEmpty()) {
        QColor traced = accentOf(colours).colour;
        traced.setAlphaF(0.85f);
        painter.setBrush(Qt::NoBrush);
        painter.setPen(QPen(traced, 1.5));
        if (measuring_.size() > 1) {
            QPainterPath path(measuring_.first() / scale_);
            for (int index = 1; index < measuring_.size(); ++index) {
                path.lineTo(measuring_[index] / scale_);
            }
            painter.drawPath(path);
        }
        painter.setPen(Qt::NoPen);
        painter.setBrush(traced);
        for (const QPointF& point : measuring_) {
            painter.drawEllipse(point / scale_, kMeasuredPoint, kMeasuredPoint);
        }
    }

    // §12.5.1: an annotation with the input focus. What a focus ring looks like is the platform's,
    // which is why this crosses as one quadrilateral and not as pixels.
    painter.setBrush(Qt::NoBrush);
    painter.setPen(QPen(accentOf(colours).colour, 2.0));
    for (const QtQuad& quad : focus_) {
        painter.drawPath(pathOf(quad, scale_));
    }
    // The annotation a person holds: its outline and a square at each corner, where a drag
    // resizes it. The square's side is twice viewer_host::annotating::GRIP, in device pixels.
    painter.setPen(QPen(accentOf(colours).colour, 1.0));
    for (const QtQuad& quad : held_) {
        painter.setBrush(Qt::NoBrush);
        painter.drawPath(pathOf(quad, scale_));
        painter.setBrush(accentOf(colours).colour);
        const qreal side = 10.0 / scale_;
        const float corners[4][2] = {{quad.x0, quad.y0}, {quad.x1, quad.y1}, {quad.x2, quad.y2},
                                     {quad.x3, quad.y3}};
        for (const auto& corner : corners) {
            const QPointF at(corner[0] / scale_, corner[1] / scale_);
            painter.drawRect(QRectF(at.x() - side / 2.0, at.y() - side / 2.0, side, side));
        }
    }
    // The signature layer is over all of it: a page is dark but for the signature that is spoken of, and
    // the frames are drawn over the shade.
    if (over_.shade != 0) {
        QPainterPath dark;
        dark.setFillRule(Qt::OddEvenFill);
        dark.addRect(QRectF(rect()));
        for (const QtQuad& quad : over_.light) {
            dark.addPath(pathOf(quad, scale_));
        }
        painter.fillPath(dark, QColor(0, 0, 0, over_.shade));
    }
    drawStrokes(painter, over_.strokes, 1.0 / scale_);
}

// ---------------------------------------------------------------------------------------------
// PopupWindow
// ---------------------------------------------------------------------------------------------

PopupWindow::PopupWindow(const QtPopup& window, QWidget* parent, std::function<void()> pressed)
    : QFrame(parent), pressed_(std::move(pressed))
{
    // §12.5.6.14: a popup has "no appearance stream or associated actions of its own", so there is
    // nothing on it to activate. The one press a window takes is the one the same clause gives it, "for
    // entry and editing" of the comment, whose box then stands in its place (ADR 11354).
    setFocusPolicy(Qt::NoFocus);
    // The paper and the one-pixel edge are the three windows' one choice (ADR 1466): opaque, so
    // the page's words do not show through the note's, and not the page's white, so the window's
    // extent can be seen. The edge is painted rather than asked of a frame shape, because a
    // style's panel may draw no line at all and a plain box takes its colour from the text's.
    edge_ = QColor::fromRgb(window.edge);
    setAutoFillBackground(true);
    QPalette paper = palette();
    paper.setColor(QPalette::Window, QColor::fromRgb(window.paper));
    setPalette(paper);

    auto* column = new QVBoxLayout(this);
    // Inside the edge, so that the title bar does not paint over it.
    column->setContentsMargins(1, 1, 1, 1);
    column->setSpacing(0);

    // Table 166's `/C` is "[t]he title bar of the annotation's popup window", so the colour is the
    // bar's ground rather than the text's. A file stating none gets the platform's own, which is
    // what `coloured` distinguishes from a file stating black.
    auto* bar = new QWidget(this);
    bar->setAutoFillBackground(true);
    if (window.coloured) {
        QPalette bright = bar->palette();
        bright.setColor(QPalette::Window, QColor(window.red, window.green, window.blue));
        bar->setPalette(bright);
    } else {
        // The platform's own, rather than the paper the bar would inherit from the window.
        bar->setPalette(QApplication::palette());
    }
    auto* row = new QHBoxLayout(bar);
    row->setContentsMargins(kPopupPadding, kPopupPadding / 2, kPopupPadding, kPopupPadding / 2);
    // §12.5.6.2's `/T`: "[t]he text label that shall be displayed in the title bar of the
    // annotation's popup window when open and active."
    auto* title = plainLabel(text(window.title), bar);
    QFont heading = title->font();
    heading.setBold(true);
    title->setFont(heading);
    // Ignored rather than Preferred: a long author name may not decide how wide the window is,
    // because the window is the rectangle the *document* stated.
    title->setSizePolicy(QSizePolicy::Ignored, QSizePolicy::Preferred);
    row->addWidget(title, 1);
    // Table 166's `/M`, in the one format `viewer_host::stamp` gives every date this program
    // shows — so a popup and §14.3.3's panel do not spell one clause's answer two ways.
    if (!window.modified.empty()) {
        auto* stamp = plainLabel(text(window.modified), bar);
        stamp->setEnabled(false);
        row->addWidget(stamp, 0);
    }
    column->addWidget(bar, 0);

    // Table 166's `/Contents`: the text in the window, wrapped by Qt — which is the whole reason a
    // native host puts a label here instead of breaking lines for itself.
    //
    // Table 172's `/RC` where the note states one this program reads — "[a] rich text string ...
    // that shall be displayed in the popup window when the annotation is opened" — as the rich
    // text `viewer_host::popup::html` wrote: every character escaped and every element its own,
    // so `Qt::RichText` shows the note's formatting and nothing of the document's as markup.
    //
    // Both are a document rather than a label, so that a press finds the character it is on and
    // the editor that replaces the window starts there (ADRs 1770, 1782).
    if (!window.rich.empty()) {
        // Built format by format rather than handed over as markup, so that chapter 27's font
        // scales and a paragraph's tab stops are set (ADR 1666).
        note_ = new NoteView(window.rich, font(), this);
    } else {
        note_ = new NoteView(text(window.text), font(), this);
    }
    note_->setSizePolicy(QSizePolicy::Ignored, QSizePolicy::Ignored);
    column->addWidget(note_, 1);
    // What the window did not draw of the rich note, said rather than dropped (ADR 1642).
    if (!window.not_drawn.empty()) {
        auto* said = plainLabel(text(window.not_drawn), this);
        said->setWordWrap(true);
        said->setEnabled(false);
        said->setContentsMargins(kPopupPadding, 0, kPopupPadding, 0);
        column->addWidget(said, 0);
    }

    // ISO 32000-2 §12.5.6.2's thread, under the note it answers. Table 172: "[i]nteractive PDF
    // processors shall not display replies to an annotation individually but together in the form
    // of threaded comments" — so a reply has no window of its own and this is where its words are.
    // `viewer_host::popup::thread` composed the indentation, in the one place all three hosts
    // share, and it is empty for a window nobody replied to.
    if (!window.thread.empty()) {
        const bool richThread = !window.rich_thread.empty();
        // The one label in this window that is not `plainLabel`'s: where the thread is rich its
        // text is `thread_html`'s, every character of the document's escaped (ADR 4044).
        auto* thread = new QLabel(text(richThread ? window.rich_thread : window.thread), this);
        thread->setTextFormat(richThread ? Qt::RichText : Qt::PlainText);
        thread->setOpenExternalLinks(false);
        thread->setTextInteractionFlags(Qt::NoTextInteraction);
        thread->setWordWrap(true);
        thread->setAlignment(Qt::AlignLeft | Qt::AlignTop);
        thread->setContentsMargins(kPopupPadding, 0, kPopupPadding, kPopupPadding);
        thread->setSizePolicy(QSizePolicy::Ignored, QSizePolicy::Ignored);
        column->addWidget(thread, 1);
    }
}

void PopupWindow::mousePressEvent(QMouseEvent* event)
{
    event->accept();
    // Queued: the box replaces this window, which is still delivering the press.
    QTimer::singleShot(0, this, pressed_);
}

void PopupWindow::paintEvent(QPaintEvent* event)
{
    QFrame::paintEvent(event);
    QPainter painter(this);
    painter.setPen(QPen(edge_, 0));
    painter.drawRect(rect().adjusted(0, 0, -1, -1));
}

// ---------------------------------------------------------------------------------------------
// NoteView
// ---------------------------------------------------------------------------------------------

namespace {

/// Stops `(position, QtTab::side)` from the left margin as Qt's tab list takes them: as they are
/// for a paragraph read left to right, and for one read right to left as distances from `edge`,
/// where its line starts, nearest it first and only those left of it — the subtraction
/// `viewer_host::popup::from_start_edge` makes for `quorra-gtk` (ADR 1690). Qt names a kind by the
/// edge as drawn, not by the direction: measured, a `LeftTab` 100 px from a right-to-left line's
/// start in a document 400 px wide put the text after the tab with its left edge at 300 px, so a
/// side keeps its kind in both directions.
QList<QTextOption::Tab> tabs(const std::vector<std::pair<qreal, std::uint8_t>>& stops, qreal edge,
                             bool fromRight)
{
    QList<QTextOption::Tab> handed;
    const auto hand = [&handed](qreal at, std::uint8_t side) {
        switch (side) {
        case 1: handed.append(QTextOption::Tab(at, QTextOption::CenterTab)); break;
        case 2: handed.append(QTextOption::Tab(at, QTextOption::RightTab)); break;
        case 3: handed.append(QTextOption::Tab(at, QTextOption::DelimiterTab, QChar('.'))); break;
        default: handed.append(QTextOption::Tab(at, QTextOption::LeftTab)); break;
        }
    };
    if (!fromRight) {
        for (const auto& [at, side] : stops) {
            hand(at, side);
        }
        return handed;
    }
    for (auto stop = stops.rbegin(); stop != stops.rend(); ++stop) {
        if (stop->first < edge) {
            hand(edge - stop->first, stop->second);
        }
    }
    return handed;
}

/// One rich run's format: its face in `font`'s family where it names none, sized in points, its
/// colour, lines and rise — what the window sets a run in and what its editor sets over the run's
/// characters (ADR 1782). `device` measures a space for a spacing given as a share of one.
QTextCharFormat runFormat(const QtRichRun& run, const QFont& font, qreal pixelsPerPoint,
                          const QPaintDevice* device)
{
    QTextCharFormat format;
    QFont face = font;
    if (!run.family.empty()) {
        face.setFamilies({text(run.family)});
    }
    face.setPointSizeF(std::max<qreal>(run.points, 1.0));
    face.setBold(run.bold);
    face.setItalic(run.italic);
    // `QFont::setStretch` draws every glyph `stretch` percent of its face's own width: chapter
    // 27's horizontal scale over its vertical (ADR 1666). Qt also matches a stretch to a face of
    // another width where the family has one — a condensed design, not a scaled one — so the face
    // is pinned by its style name first, and the stretch scales it.
    if (run.stretch != 100) {
        face.setStyleName(QFontInfo(face).styleName());
        face.setStretch(run.stretch);
    }
    face.setUnderline(run.underlines > 0);
    face.setStrikeOut(run.line_through);
    qreal spacing = run.spacing * pixelsPerPoint;
    if (run.spacing_of_space != 0.0f) {
        spacing += QFontMetricsF(face, device).horizontalAdvance(QChar(' ')) * run.spacing_of_space;
    }
    const qreal bound = run.spacing_bound * pixelsPerPoint;
    spacing = std::clamp(spacing, -bound, bound);
    if (spacing != 0.0) {
        face.setLetterSpacing(QFont::AbsoluteSpacing, spacing);
    }
    format.setFont(face);
    if (run.coloured) {
        format.setForeground(QColor::fromRgb(run.colour));
    }
    if (run.rise > 0) {
        format.setVerticalAlignment(QTextCharFormat::AlignSuperScript);
    } else if (run.rise < 0) {
        format.setVerticalAlignment(QTextCharFormat::AlignSubScript);
    }
    return format;
}

} // namespace

NoteView::NoteView(const rust::Vec<QtRichParagraph>& paragraphs, const QFont& font,
                           QWidget* parent)
    : QWidget(parent), document_(new QTextDocument())
{
    setAttribute(Qt::WA_TransparentForMouseEvents);
    document_->setDefaultFont(font);
    document_->setDocumentMargin(0);
    // Points become the document's pixels at the screen's own resolution, which is what Qt sizes
    // a face in points by.
    const qreal pixelsPerPoint = logicalDpiX() / 72.0;
    QTextCursor cursor(document_);
    bool first = true;
    for (const QtRichParagraph& paragraph : paragraphs) {
        QTextBlockFormat block;
        // The start edge is the right for a paragraph UAX #9 reads right to left: an unaligned
        // paragraph begins there, its list tag stands there and its indent is taken from there.
        block.setLayoutDirection(paragraph.right_to_left ? Qt::RightToLeft : Qt::LeftToRight);
        switch (paragraph.align) {
        case 1: block.setAlignment(Qt::AlignLeft | Qt::AlignAbsolute); break;
        case 2: block.setAlignment(Qt::AlignHCenter); break;
        case 3: block.setAlignment(Qt::AlignRight | Qt::AlignAbsolute); break;
        case 4: block.setAlignment(Qt::AlignJustify); break;
        default: block.setAlignment(Qt::AlignLeading); break;
        }
        if (paragraph.right_to_left) {
            block.setRightMargin(paragraph.indent * pixelsPerPoint);
        } else {
            block.setLeftMargin(paragraph.indent * pixelsPerPoint);
        }
        // `viewer_host::popup::tab_stops`' stops; chapter 27's `after` and `before` are already
        // a side, so each is one of Qt's four kinds. A paragraph read right to left is handed its
        // stops by `handLeftwardTabs` once the width is known.
        Leftward leftward{0, paragraph.indent * pixelsPerPoint, {}};
        for (const QtTab& stop : paragraph.tabs) {
            leftward.stops.emplace_back(stop.at * pixelsPerPoint, stop.side);
        }
        if (!paragraph.right_to_left) {
            block.setTabPositions(tabs(leftward.stops, 0.0, false));
        }
        if (first) {
            cursor.setBlockFormat(block);
            first = false;
        } else {
            cursor.insertBlock(block);
        }
        if (paragraph.right_to_left && !leftward.stops.empty()) {
            leftward.block = cursor.block().blockNumber();
            leftward_.push_back(std::move(leftward));
        }
        // A leader is painted over the block once Qt has laid it out (ADR 1722).
        const bool leadered = std::any_of(paragraph.tabs.begin(), paragraph.tabs.end(),
                                          [](const QtTab& stop) { return stop.leader != 0; });
        if (leadered) {
            Leadered painted{cursor.block().blockNumber(), paragraph.right_to_left, {}};
            for (const QtTab& stop : paragraph.tabs) {
                painted.stops.push_back(LeaderStop{
                    stop.at * pixelsPerPoint, stop.leader, stop.leader_width * pixelsPerPoint,
                    stop.rule_style,
                    stop.rule_thickness < 0 ? -1.0 : stop.rule_thickness * pixelsPerPoint,
                    text(stop.content)});
            }
            leadered_.push_back(std::move(painted));
        }
        for (const QtRichRun& run : paragraph.runs) {
            cursor.insertText(text(run.text), runFormat(run, font, pixelsPerPoint, this));
        }
    }
}

NoteView::NoteView(const QString& plain, const QFont& font, QWidget* parent)
    : QWidget(parent), document_(new QTextDocument())
{
    setAttribute(Qt::WA_TransparentForMouseEvents);
    document_->setDefaultFont(font);
    document_->setDocumentMargin(0);
    document_->setPlainText(plain);
}

NoteView::~NoteView()
{
    delete document_;
}

void NoteView::resizeEvent(QResizeEvent* event)
{
    QWidget::resizeEvent(event);
    handLeftwardTabs(std::max(1, width() - 2 * kPopupPadding));
}

void NoteView::handLeftwardTabs(qreal inner)
{
    if (inner == handedFor_) {
        return;
    }
    handedFor_ = inner;
    for (const Leftward& paragraph : leftward_) {
        const QTextBlock block = document_->findBlockByNumber(paragraph.block);
        if (!block.isValid()) {
            continue;
        }
        QTextBlockFormat format = block.blockFormat();
        format.setTabPositions(tabs(paragraph.stops, inner - paragraph.indent, true));
        QTextCursor(block).setBlockFormat(format);
    }
}

void NoteView::paintEvent(QPaintEvent* /*event*/)
{
    QPainter painter(this);
    const qreal inner = std::max(1, width() - 2 * kPopupPadding);
    handLeftwardTabs(inner);
    document_->setTextWidth(inner);
    painter.translate(kPopupPadding, kPopupPadding);
    painter.setClipRect(QRectF(0, 0, inner, height() - 2 * kPopupPadding));
    QAbstractTextDocumentLayout::PaintContext context;
    context.palette = palette();
    context.palette.setColor(QPalette::Text, palette().color(QPalette::WindowText));
    document_->documentLayout()->draw(&painter, context);
    paintLeaders(painter);
}

void NoteView::paintLeaders(QPainter& painter) const
{
    // Chapter 2's *Tab Leader Pattern* (pages 63 to 65), as `quorra` draws it (ADR 1679):
    // `QTextOption::Tab` holds a position, a kind and a delimiter and no fill, so each tab's extent
    // is read off the laid-out line — `QTextLine::cursorToX` on either side of the tab character —
    // and the leader of the stop it reached is painted across it, on `viewer_host::popup`'s grid
    // from the paragraph's left margin, in the tab's run's face and colour (ADR 1722).
    for (const Leadered& paragraph : leadered_) {
        const QTextBlock block = document_->findBlockByNumber(paragraph.block);
        const QTextLayout* layout = block.isValid() ? block.layout() : nullptr;
        if (layout == nullptr) {
            continue;
        }
        const QPointF origin = layout->position();
        // Qt measures a stop from the line's start edge inside the block's margin; the left margin
        // is the paragraph's indent where it reads left to right and nothing where it does not.
        const qreal margin = block.blockFormat().leftMargin();
        std::vector<float> positions;
        positions.reserve(paragraph.stops.size());
        for (const LeaderStop& stop : paragraph.stops) {
            positions.push_back(static_cast<float>(stop.at));
        }
        const rust::Slice<const float> handed(positions.data(), positions.size());
        const QString characters = block.text();
        for (int at = 0; at < characters.size(); ++at) {
            if (characters.at(at) != QChar('\t')) {
                continue;
            }
            const QTextLine line = layout->lineForTextPosition(at);
            if (!line.isValid()) {
                continue;
            }
            const qreal one = line.cursorToX(at) - margin;
            const qreal other = line.cursorToX(at + 1) - margin;
            const float from = static_cast<float>(std::min(one, other));
            const float to = static_cast<float>(std::max(one, other));
            const int reached = reached_stop(handed, paragraph.rightToLeft ? to : from,
                                             paragraph.rightToLeft);
            if (reached < 0 || static_cast<std::size_t>(reached) >= paragraph.stops.size()) {
                continue;
            }
            const LeaderStop& stop = paragraph.stops[static_cast<std::size_t>(reached)];
            if (stop.kind == 0) {
                continue;
            }
            QTextCharFormat format = block.charFormat();
            for (auto fragment = block.begin(); !fragment.atEnd(); ++fragment) {
                const QTextFragment piece = fragment.fragment();
                const int start = piece.position() - block.position();
                if (piece.isValid() && at >= start && at < start + piece.length()) {
                    format = piece.charFormat();
                    break;
                }
            }
            QFont face = format.font();
            face.setUnderline(false);
            face.setStrikeOut(false);
            const QColor colour = format.hasProperty(QTextFormat::ForegroundBrush)
                                      ? format.foreground().color()
                                      : palette().color(QPalette::WindowText);
            const qreal left = origin.x() + margin;
            const qreal baseline = origin.y() + line.y() + line.ascent();
            if (stop.kind == 2) {
                const float em = static_cast<float>(QFontInfo(face).pixelSize());
                const float thick = rule_thickness(static_cast<float>(stop.ruleThickness), em);
                const rust::Vec<float> pieces = rule_pieces(stop.ruleStyle, thick, from, to, 0.0f);
                for (std::size_t piece = 0; piece + 1 < pieces.size(); piece += 2) {
                    painter.fillRect(QRectF(left + pieces[piece], baseline - thick / 2.0,
                                            pieces[piece + 1], thick),
                                     colour);
                }
                continue;
            }
            const QString shown = stop.kind == 3 ? stop.content : QStringLiteral(".");
            const QFontMetricsF metrics(face, this);
            const qreal cycle = std::max(metrics.horizontalAdvance(shown), stop.width);
            painter.setFont(face);
            painter.setPen(colour);
            for (const float x : leader_cycles(from, to, 0.0f, static_cast<float>(cycle))) {
                painter.drawText(QPointF(left + x, baseline), shown);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// PageArea
// ---------------------------------------------------------------------------------------------

PageArea::PageArea(QWidget* parent) : QWidget(parent), chrome_(new ChromeOverlay(this))
{
    if (zoomProbe()) {
        static quint64 nextWindow = 0;
        probeWindow_ = ++nextWindow;
    }

    setMouseTracking(true);
    setAutoFillBackground(true);
    setFocusPolicy(Qt::StrongFocus);
}

bool PageArea::focusNextPrevChild(bool /*next*/)
{
    // ISO 32000-2 §12.5.1 permits navigating "through the annotations on a page by using the
    // keyboard (in particular, the tab key)", and the order is the document's (Table 31's /Tabs),
    // which only the Rust side reads. Answering false sends the Tab on to keyPressEvent, and from
    // there to the key table, instead of letting Qt move between widgets in its own order — which
    // is also what keeps a push-button the page draws (ADR 1357) reachable from the keyboard.
    return false;
}

void PageArea::probeRecord(const char* kind, QJsonObject fields) const
{
    if (!zoomProbe()) return;
    fields.insert("v", 1);
    fields.insert("host", "qt");
    fields.insert("pid", QCoreApplication::applicationPid());
    fields.insert("window", static_cast<qint64>(probeWindow_));
    fields.insert("us", static_cast<qint64>(zoomMicros()));
    fields.insert("kind", QString::fromLatin1(kind));
    const auto bytes = QJsonDocument(fields).toJson(QJsonDocument::Compact);
    std::fprintf(stderr, "zoom-record %s\n", bytes.constData());
}

void PageArea::probeGeometry()
{
    if (!zoomProbe()) return;
    const QPoint origin = mapTo(window(), QPoint(0, 0));
    const auto scale = devicePixelRatioF();
    probeRecord("geometry", {
        {"geometry_sequence", static_cast<qint64>(++probeGeometrySequence_)},
        {"backend", QGuiApplication::platformName()},
        {"client_width_logical", window()->width()}, {"client_height_logical", window()->height()},
        {"content_x_logical", origin.x()}, {"content_y_logical", origin.y()},
        {"content_width_logical", width()}, {"content_height_logical", height()},
        {"scale", scale},
        {"surface_scale", window()->windowHandle() ? QJsonValue(window()->windowHandle()->devicePixelRatio()) : QJsonValue()},
        {"content_x_device_derived", origin.x() * scale}, {"content_y_device_derived", origin.y() * scale},
        {"content_width_device_derived", width() * scale}, {"content_height_device_derived", height() * scale}
    });
}

void PageArea::setFrames(QList<QPair<QImage, QRectF>> frames)
{
    if (zoomProbe()) {
        std::fprintf(stderr, "zoom-probe qt queued us=%lld count=%lld dpr=%.6f\n",
                     zoomMicros(), static_cast<long long>(frames.size()), devicePixelRatioF());
    }
    frames_ = std::move(frames);
    update();
    if (!driveArmed_ && !frames_.isEmpty() && zoomDrive() != nullptr) {
        driveArmed_ = true;
        const ZoomDrive* drive = zoomDrive();
        // One posted event per eighth-degree step, so that a high-resolution wheel's parts of a
        // notch arrive as it sends them.
        const int perNotch = std::max(1, 120 / drive->angle);
        const int events = std::abs(drive->notches) * perNotch;
        QTimer::singleShot(drive->after, this, [this, events] { driveNotch(0, events); });
    }
}

void PageArea::driveNotch(int index, int left)
{
    const ZoomDrive* drive = zoomDrive();
    if (drive == nullptr || left <= 0) return;
    const QPointF at(width() * drive->x, height() * drive->y);
    const int angle = drive->notches > 0 ? drive->angle : -drive->angle;
    probeRecord("drive-post", {{"index", index}, {"angle", angle},
        {"logical_x", at.x()}, {"logical_y", at.y()}});
    QCoreApplication::postEvent(this, new QWheelEvent(at, mapToGlobal(at), QPoint(), QPoint(0, angle),
        Qt::NoButton, Qt::ControlModifier, Qt::NoScrollPhase, false));
    const int perNotch = std::max(1, 120 / drive->angle);
    // The parts of one notch follow each other at once; the notches are `every` apart.
    const int wait = (index + 1) % perNotch == 0 ? drive->every : 0;
    QTimer::singleShot(wait, this, [this, index, left] { driveNotch(index + 1, left - 1); });
}

void PageArea::paintEvent(QPaintEvent*)
{
    probeGeometry();
    // The first paint follows the compositor's first configure: a first size still held is the
    // window's, and is told now — after this paint, so that the core's answer is not drawn inside
    // it (ADR 2267).
    if (!settled_) {
        settled_ = true;
        if (held_) {
            QTimer::singleShot(0, this, [this] { viewportChanged(); });
        }
    }
    const auto began = zoomProbe() ? zoomMicros() : 0;
    if (frames_.isEmpty()) {
        return;
    }
    QPainter painter(this);
    for (const QPair<QImage, QRectF>& frame : frames_) {
        if (frame.first.isNull()) {
            continue;
        }
        // A stand-in is scaled by the raster paint engine as it is painted, bilinearly and only
        // inside the region being repainted, so its cost is bounded by the window rather than by
        // the page's raster; at its own size the image is the copy it always was (ADR 1843).
        const bool scaled = frame.second.size() != frame.first.deviceIndependentSize();
        painter.setRenderHint(QPainter::SmoothPixmapTransform, scaled);
        painter.drawImage(frame.second, frame.first);
        if (zoomProbe()) {
            std::fprintf(stderr, "zoom-probe qt image us=%lld pixels=%dx%d origin=%.6f,%.6f extent=%.6f,%.6f dpr=%.6f scaled=%d\n",
                zoomMicros(), frame.first.width(), frame.first.height(), frame.second.x(),
                frame.second.y(), frame.second.width(), frame.second.height(), devicePixelRatioF(), scaled);
        }
    }
    painter.end();
    if (zoomProbe()) {
        std::fprintf(stderr, "zoom-probe qt paint-end us=%lld began=%lld\n", zoomMicros(), began);
    }
}

void PageArea::resizeEvent(QResizeEvent* event)
{
    QWidget::resizeEvent(event);
    chrome_->setGeometry(rect());
    chrome_->raise();
    // **The first Wayland size is the client's guess, not the window.** Qt states it before the
    // compositor's first configure, at the output's scale rounded up — 2 on the owner's 1.6 panel
    // — and the configure then brings the size and the fractional scale. Told to the core, that
    // guess was drawn: page one at the wrong scale, 27 to 88 ms of the device's time on the
    // owner's adapter, in front of the page at the right one (ADR 2267). So it is held until a
    // later size or scale replaces it, or until the first paint, which follows the configure and
    // says the guess stood. X11 states the window's own size first, and is told at once.
    // An empty size is the widget before its layout, which states no viewport at all.
    if (!settled_ && !event->size().isEmpty() && QGuiApplication::platformName() == QLatin1String("wayland")) {
        const qreal scale = devicePixelRatioF();
        if (!held_) {
            held_ = true;
            heldSize_ = event->size();
            heldScale_ = scale;
            if (zoomProbe()) probeRecord("viewport-held", {{"width_logical", heldSize_.width()},
                {"height_logical", heldSize_.height()}, {"scale", scale}});
            return;
        }
        if (event->size() == heldSize_ && scale == heldScale_) {
            return;
        }
        settled_ = true;
    }
    viewportChanged();
}

bool PageArea::event(QEvent* event)
{
    const bool handled = QWidget::event(event);
    // Qt 6.6's own notice that the ratio moved: a window taken to another output, or the
    // compositor's fractional scale arriving with no change of logical size, which no resize
    // states (the Qt half of what `viewer-gtk` reads on `notify::scale`, ADR 2250).
    // `QEvent::DevicePixelRatioChange` exists from Qt 6.6; CI's Qt is older, and there the hold is
    // released by the later size or the first paint alone, which ADR 2267 names as the other two
    // releases — nothing is drawn at the wrong scale, the ratio is read at the first paint instead.
#if QT_VERSION >= QT_VERSION_CHECK(6, 6, 0)
    if (event->type() == QEvent::DevicePixelRatioChange && (settled_ || held_)) {
        settled_ = true;
        viewportChanged();
    }
#endif
    return handled;
}

void PageArea::viewportChanged()
{
    const qreal scale = devicePixelRatioF();
    const int width = static_cast<int>(qRound(size().width() * scale));
    const int height = static_cast<int>(qRound(size().height() * scale));
    if (width <= 0 || height <= 0) {
        return;
    }
    if (QSize(width, height) == toldDevice_ && scale == toldScale_) {
        return;
    }
    toldDevice_ = QSize(width, height);
    toldScale_ = scale;
    if (zoomProbe()) {
        std::fprintf(stderr, "zoom-probe qt viewport us=%lld physical=%dx%d dpr=%.6f\n",
            zoomMicros(), width, height, scale);
    }
    Q_EMIT resizedTo(static_cast<unsigned int>(width), static_cast<unsigned int>(height),
                     static_cast<float>(scale));
}

void PageArea::tellSize()
{
    toldDevice_ = QSize();
    viewportChanged();
}

void PageArea::wheelEvent(QWheelEvent* event)
{
    // **The wheel, which this host had no binding for until Table 29's `/PageLayout` was
    // obeyed.** Qt states a wheel's travel in eighths of a degree, a hundred and twenty to a
    // notch, and from 6.12 on a Wayland wheel's pixel delta beside it (KWin's fifteen a notch);
    // a touchpad's gesture it marks by a scroll phase or by naming the system as the source. Which
    // unit an event counts in is `viewer_host::WheelTravel::of`'s one rule, asked across the
    // bridge, and a notch's distance and its carry are the Rust side's, so a notch moves this
    // window as far as it moves `viewer-gtk`'s (ADR 2274).
    const quint64 sequence = zoomProbe() ? ++probeSequence_ : 0;
    if (zoomProbe()) {
        probeRecord("wheel-entry", {{"sequence", static_cast<qint64>(sequence)},
            {"logical_x", event->position().x()}, {"logical_y", event->position().y()},
            {"dpr", devicePixelRatioF()}, {"pixel_dx", event->pixelDelta().x()}, {"pixel_dy", event->pixelDelta().y()},
            {"angle_dx", event->angleDelta().x()}, {"angle_dy", event->angleDelta().y()},
            {"modifiers", static_cast<int>(event->modifiers())},
            {"ctrl", event->modifiers().testFlag(Qt::ControlModifier)},
            {"phase", static_cast<int>(event->phase())}, {"source", static_cast<int>(event->source())},
            {"spontaneous", event->spontaneous()}, {"event_timestamp_ms", static_cast<qint64>(event->timestamp())}});
    }
    const QPoint pixels = event->pixelDelta();
    const QPoint degrees = event->angleDelta();
    const qreal scale = devicePixelRatioF();
    const bool gesture = event->phase() != Qt::NoScrollPhase
                         || event->source() == Qt::MouseEventSynthesizedBySystem;
    const bool inPixels = wheel_in_pixels(degrees.x(), degrees.y(), pixels.x(), pixels.y(), gesture);
    // Control is a magnification rather than a movement, as it is in the other two windows; the
    // steps are counted on the Rust side by the one accumulator all three share.
    if (event->modifiers().testFlag(Qt::ControlModifier)) {
        const QPointF at = event->position();
        const qreal amount = inPixels ? static_cast<qreal>(pixels.y())
                                      : static_cast<qreal>(degrees.y()) / 120.0;
        if (zoomProbe()) {
            std::fprintf(stderr, "zoom-probe qt wheel us=%lld amount=%.6f at=%.6f,%.6f dpr=%.6f\n",
                zoomMicros(), amount, at.x() * scale, at.y() * scale, scale);
        }
        if (zoomProbe()) probeRecord("wheel-branch", {{"sequence", static_cast<qint64>(sequence)},
            {"branch", "zoom"}, {"amount", amount}, {"pixels", inPixels}});
        event->accept();
        Q_EMIT wheelZoomed(static_cast<float>(amount), inPixels, static_cast<float>(at.x() * scale),
                           static_cast<float>(at.y() * scale), sequence);
        return;
    }
    // A phase's opening and closing events state no travel at all, and go on to the parent.
    if (pixels.isNull() && degrees.isNull()) {
        if (zoomProbe()) probeRecord("wheel-branch", {{"sequence", static_cast<qint64>(sequence)}, {"branch", "delegate"}});
        QWidget::wheelEvent(event);
        return;
    }
    // Turned away from the person, in the unit the rule chose; a fraction of a notch is accepted
    // and carried, so it is not the parent's either.
    const qreal dx = inPixels ? static_cast<qreal>(pixels.x()) : static_cast<qreal>(degrees.x()) / 120.0;
    const qreal dy = inPixels ? static_cast<qreal>(pixels.y()) : static_cast<qreal>(degrees.y()) / 120.0;
    event->accept();
    if (zoomProbe()) probeRecord("wheel-branch", {{"sequence", static_cast<qint64>(sequence)}, {"branch", "scroll"},
        {"amount_x", dx}, {"amount_y", dy}, {"pixels", inPixels}, {"gesture", gesture}});
    Q_EMIT scrolledBy(static_cast<float>(dx), static_cast<float>(dy), inPixels, sequence);
}

void PageArea::report(const QPointF& at, unsigned char action, quint64 sequence)
{
    const qreal scale = devicePixelRatioF();
    Q_EMIT pointerAt(static_cast<float>(at.x() * scale), static_cast<float>(at.y() * scale), action, sequence);
}

void PageArea::mousePressEvent(QMouseEvent* event)
{
    // The primary button only, as `pointerThroughControl` and `viewer-gtk`'s page already ask:
    // a press here follows a §12.5.6.5 link and pushes a §12.6.3 button, which a right or middle
    // click a person meant for nothing, or for a menu, must not do (review 2392-Q05, ADR 4046).
    if (event->button() != Qt::LeftButton) {
        event->ignore();
        return;
    }
    pressed_ = true;
    if (!restBegins(event)) {
        report(event->position(), 1);
    }
}

void PageArea::mouseMoveEvent(QMouseEvent* event)
{
    if (pressed_ && !restGoesOn(event->position(), false)) {
        return;
    }
    // §12.5.5's three appearances follow the pointer, and §12.5.6.19's `/H` with them — which is
    // why a move with no button down is a command and not only a cursor question.
    const quint64 sequence = zoomProbe() ? ++probeSequence_ : 0;
    if (zoomProbe()) probeRecord("motion-entry", {{"sequence", static_cast<qint64>(sequence)},
        {"logical_x", event->position().x()}, {"logical_y", event->position().y()},
        {"action", pressed_ ? "dragged" : "moved"}});
    report(event->position(), pressed_ ? 2 : 0, sequence);
}

void PageArea::mouseReleaseEvent(QMouseEvent* event)
{
    if (event->button() != Qt::LeftButton) {
        event->ignore();
        return;
    }
    pressed_ = false;
    if (restGoesOn(event->position(), true)) {
        report(event->position(), 3);
    }
}

// ---------------------------------------------------------------------------------------------
// MainWindow
// ---------------------------------------------------------------------------------------------

MainWindow::MainWindow(rust::Box<Host> host)
    : host_(std::move(host)), tabs_(new QTabWidget), page_(new PageArea), status_(plainLabel({}, nullptr))
{
    const QtFirstSize size = host_->window_size();
    QSize inside(size.width, size.height);
    // The size a person left may be a larger screen's (ADR 11240).
    if (size.kept && screen() != nullptr) {
        inside = inside.boundedTo(screen()->availableSize());
    }
    resize(inside);
    setWindowTitle(text(host_->title()));
    // A dropped file opens beside the document in front, as a chosen one does (ADR 4149).
    setAcceptDrops(true);
    QAccessible::installActivationObserver(this);
    qApp->installEventFilter(new PressesOnTheWindow(qApp));

    // The ground the pages are laid on. **Not ISO 32000-2 §11.4.7's 𝑊**, which is the page's own
    // colour and is composited by the rasteriser inside §14.11.2.1's crop box; what lies outside
    // every page is no clause's subject and is this program's documented choice. Read from the
    // Rust side (`pdf_render::SURROUND`, through `Host::surround`) rather than written here, so
    // that the three hosts and the three rasterisers state one fact once — and taken at all
    // because the toolkit's own window background is within a few levels of paper white, which
    // made the gap between two pages of a column as good as invisible.
    // Tab on the page is §12.5.1's key rather than Qt's focus chain's; see `eventFilter`.
    page_->installEventFilter(this);
    // A text control shows the field's characters while it holds the keyboard and what Table
    // 199's /F displays while it does not (ADR 1604), so the keyboard moving in or out of one is a
    // write. After the move rather than inside it, which is when `hasFocus` says where it went.
    connect(qApp, &QApplication::focusChanged, this, [this](QWidget* was, QWidget* now) {
        const auto ours = [this](QWidget* widget) {
            return widget != nullptr
                && std::any_of(controls_.begin(), controls_.end(), [widget](QWidget* control) {
                       return control == widget || control->isAncestorOf(widget);
                   });
        };
        if (ours(was) || ours(now)) {
            QTimer::singleShot(0, this, [this] {
                if (!busy_) {
                    placeControls();
                }
            });
        }
    });

    const rust::Vec<std::uint8_t> ground = host_->surround();
    if (ground.size() >= 3) {
        QPalette laid = page_->palette();
        laid.setColor(QPalette::Window, QColor(ground[0], ground[1], ground[2]));
        page_->setPalette(laid);
    }

    // §12.4.4.1's clock. Created stopped, and started only when a presentation is: a reader who
    // never presses `p` never has a timer, which is what `CLAUDE.md`'s second principle asks of
    // anything that would otherwise wake a processor for nothing.
    clock_ = new QTimer(this);
    connect(clock_, &QTimer::timeout, this, [this] {
        if (busy_) {
            return;
        }
        Busy guard(busy_);
        host_->presentation_tick();
        applyUpdates();
    });

    // The drain for what an assistive technology asks. Created stopped, exactly as the clock above
    // is: `accessibility_wait` answers `-1` until a client has attached to the accessibility bus,
    // so a window nobody is listening to never arms this at all. ADR 0623.
    access_ = new QTimer(this);
    connect(access_, &QTimer::timeout, this, [this] {
        if (busy_) {
            return;
        }
        Busy guard(busy_);
        host_->accessibility_pump();
        applyUpdates();
        aimTheKeyboard();
    });

    // The look at the drawing thread. Created stopped, exactly as the two above are:
    // `drawing_wait` answers `-1` while nothing is being drawn, which is a window showing a page.
    // ADR 0668.
    drawing_ = new QTimer(this);
    connect(drawing_, &QTimer::timeout, this, [this] {
        if (busy_) {
            return;
        }
        Busy guard(busy_);
        host_->drawing_pump();
        applyUpdates();
    });

    // The look for a machine face a tab's label waits on (ADR 1406). Created stopped, exactly as the
    // three above are: `faces_wait` answers `-1` until a label holds a character the compiled-in
    // face lacks, so a window whose labels it covers never arms this at all.
    faces_ = new QTimer(this);
    connect(faces_, &QTimer::timeout, this, [this] {
        if (busy_) {
            return;
        }
        Busy guard(busy_);
        pumpFaces();
    });

    // One tab per `viewer_host::Tab`, in that list's own order and with that list's own wording.
    // The words are asked for across the bridge rather than written here for `notices`' reason —
    // three hosts naming one panel three ways is three claims about one clause — and the loop ends
    // where the list does, so a panel added on the Rust side appears here with no line changing.
    // §12.3.4's is the one that is not a tree: a `QListView` of miniatures fetched a row at a time.
    // **Down the side rather than across the top**, and the screen is what decided it: eight tab
    // labels do not fit across a sidebar, and a `QTabWidget` that cannot fit its tabs puts the rest
    // behind scroll arrows — so most of `viewer_host::Tab`'s panels were reachable only by
    // pressing an arrow nobody would look for. `viewer-gtk` moved its `GtkNotebook` for the same
    // reason and in the same round, which is what "all three hosts stay level" costs when the
    // toolkits agree about a problem.
    tabs_->setTabPosition(QTabWidget::West);
    const unsigned char pages = host_->pages_panel();
    filesPanel_ = host_->files_panel();
    for (unsigned char which = 0;; ++which) {
        const QString label = text(host_->panel_label(which));
        if (label.isEmpty()) {
            break;
        }
        if (which == pages) {
            pageView_ = buildPages();
            trees_.push_back(nullptr);
            models_.push_back(nullptr);
            tabs_->addTab(pageView_, label);
        } else if (which == host_->comments_panel()) {
            comments_ = new CommentsPanel(
                *host_,
                [this](const std::function<void()>& done) {
                    if (!busy_) {
                        Busy guard(busy_);
                        done();
                        applyUpdates();
                    }
                },
                tabs_);
            comments_->told = [this] { dimTheEmpty(host_->comments_panel()); };
            comments_->left = [this] { page_->setFocus(Qt::OtherFocusReason); };
            trees_.push_back(nullptr);
            models_.push_back(nullptr);
            tabs_->addTab(comments_, label);
        } else if (which == host_->finds_panel()) {
            finds_ = new FindsPanel(
                *host_,
                [this](const std::function<void()>& done) {
                    if (!busy_) {
                        Busy guard(busy_);
                        done();
                        applyUpdates();
                    }
                },
                tabs_);
            finds_->told = [this](const QString& beside) {
                foundLabel_->setText(beside);
                foundLabel_->setToolTip(plainTip(beside));
                dimTheEmpty(host_->finds_panel());
            };
            finds_->left = [this] { page_->setFocus(Qt::OtherFocusReason); };
            trees_.push_back(nullptr);
            models_.push_back(nullptr);
            tabs_->addTab(finds_, label);
        } else {
            QTreeView* view = buildTree(which);
            if (which == filesPanel_) {
                // ISO 32000-2 §12.3.6's `FreeForm` is "thumbnails … displayed at a random
                // location on the view", which a `QTreeView` is not — so §12.3.5's panel is two
                // widgets over one model, and `rebuildPanels` picks the one the document asked
                // for. ADR 1251.
                filesStack_ = new QStackedWidget;
                filesStack_->addWidget(view);
                scatterView_ = buildScatter(which);
                filesStack_->addWidget(scatterView_);
                tabs_->addTab(filesStack_, label);
            } else {
                tabs_->addTab(view, label);
            }
        }
    }

    connect(tabs_, &QTabWidget::currentChanged, this, [this] { tellTheTab(); });
    // The pictures beside what was changed, for the lines a person sees and no others (ADR 11535).
    stepsTimer_ = new QTimer(this);
    stepsTimer_->setSingleShot(true);
    connect(stepsTimer_, &QTimer::timeout, this, &MainWindow::lookAtTheSteps);
    QTreeView* changes = trees_[host_->changes_panel()];
    // Its rows have no other picture.
    const auto step = host_->step_extent();
    changes->setIconSize(QSize(static_cast<int>(step[0]), static_cast<int>(step[1])));
    connect(changes->verticalScrollBar(), &QScrollBar::valueChanged, this, &MainWindow::stepsSoon);
    connect(changes, &QTreeView::expanded, this, &MainWindow::stepsSoon);
    connect(changes, &QTreeView::collapsed, this, &MainWindow::stepsSoon);

    for (QWidget* list : panelLists()) {
        list->installEventFilter(this);
    }

    split_ = new QSplitter(Qt::Horizontal);
    split_->addWidget(tabs_);
    room_ = new PageRoom(page_);
    room_->resized = [this] {
        const bool wide = room_->width() >= 620;
        if (room_->line() != nullptr && wide != lineIsWide_) {
            // From the loop: the line is not thrown away inside its own resize.
            QTimer::singleShot(0, this, [this] { showTheMessage(); });
        }
    };
    connect(qApp, &QApplication::focusChanged, this, [this] {
        if (room_->line() != nullptr) {
            holdTheLine(room_->line()->underMouse());
        }
    });
    split_->addWidget(room_);
    split_->setStretchFactor(1, 1);
    split_->setSizes({380, 620});

    // The strip of open documents. One tab until something opens a second — a /NewWindow true on
    // ISO 32000-2 12.6.4.3's remote go-to — and the bar hides itself for a strip of one, so a
    // window that opened one file is the window it was. ADR 1264.
    documents_ = new QTabWidget;
    documents_->setDocumentMode(true);
    documents_->addTab(newDocumentPage(split_), QString());
    documents_->tabBar()->setVisible(false);
    // For the menu of a tab, which no widget of this window is asked for otherwise.
    documents_->tabBar()->installEventFilter(this);
    connect(documents_, &QTabWidget::currentChanged, this, [this](int index) {
        if (busy_ || index < 0) {
            return;
        }
        Busy guard(busy_);
        host_->choose_document(static_cast<std::size_t>(index));
        applyUpdates();
    });
    setCentralWidget(documents_);
    syncDocuments();
    // The keys are the page's from the start: with nothing holding the keyboard, the first Tab would go
    // to the window's own rows in Qt's order.
    page_->setFocus(Qt::OtherFocusReason);

    status_->setTextInteractionFlags(Qt::TextSelectableByMouse);
    statusBar()->addWidget(status_, 1);
    // Qt's own bar, beside the sentence: in thousandths, so that a page of tens of millions of
    // operators moves it visibly, and hidden until the host says a document has outlasted `WARN`.
    loading_ = new QProgressBar;
    loading_->setRange(0, 1000);
    loading_->setTextVisible(false);
    loading_->setVisible(false);
    statusBar()->addPermanentWidget(loading_);

    buildMenus();
    buildTools();

    // Said out loud rather than assumed, because it is the one place `doc/ui-boundary.md`'s
    // argument for chrome crossing as geometry can be *checked*: the two colours below are the
    // desktop's own, and ADR 0244 had to record that GTK4 would part with neither.
    {
        const QPalette& colours = palette();
        const Accented accent = accentOf(colours);
        const QString said = QStringLiteral("chrome in the platform's colours: selection %1 "
                                            "(QPalette::Highlight), focus ring %2 (%3)")
                                 .arg(colours.color(QPalette::Highlight).name(),
                                      accent.colour.name(), accent.role);
        const QByteArray utf8 = said.toUtf8();
        host_->note(rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size())));
    }

    buildFindBar();

    connect(page_, &PageArea::resizedTo, this, [this](unsigned int width, unsigned int height, float scale) {
        // **A size that arrives inside another call into the host is told once that call has
        // returned**, never dropped: `placeWindow`'s own `resize`, run from `applyUpdates` inside
        // a call, is delivered there when the window is resized before the loop turns, and a
        // size dropped was a viewport the core never learnt — no frame followed, so `/FitWindow`
        // was not measured again and `/CenterWindow` never moved the window (ADR 2345).
        if (busy_) {
            QTimer::singleShot(0, this, [this] { page_->tellSize(); });
            return;
        }
        Busy guard(busy_);
        host_->resized(width, height, scale);
        if (zoomProbe()) page_->probeRecord("core-viewport", {{"width_device", static_cast<qint64>(width)},
            {"height_device", static_cast<qint64>(height)}, {"scale", scale}});
        reportPageArea();
        applyUpdates();
    });
    connect(page_, &PageArea::pointerAt, this, [this](float x, float y, unsigned char action, quint64 sequence) {
        if (busy_) {
            if (sequence) page_->probeRecord("motion-outcome", {{"sequence", static_cast<qint64>(sequence)}, {"outcome", "host-busy"}});
            return;
        }
        Busy guard(busy_);
        keys();
        host_->pointer(x, y, action);
        if (sequence) page_->probeRecord("motion-outcome", {{"sequence", static_cast<qint64>(sequence)},
            {"outcome", "accepted"}, {"core_x", x}, {"core_y", y}, {"scale", page_->devicePixelRatioF()}});
        applyUpdates();
    });
    connect(page_, &PageArea::scrolledBy, this, [this](float dx, float dy, bool pixels, quint64 sequence) {
        if (busy_) {
            if (sequence) page_->probeRecord("wheel-outcome", {{"sequence", static_cast<qint64>(sequence)}, {"outcome", "host-busy"}});
            return;
        }
        Busy guard(busy_);
        host_->scrolled(dx, dy, pixels);
        if (sequence) page_->probeRecord("wheel-outcome", {{"sequence", static_cast<qint64>(sequence)}, {"outcome", "accepted"}});
        applyUpdates();
    });
    connect(page_, &PageArea::menuAsked, this, &MainWindow::openMenuOnThePage);
    connect(page_, &PageArea::wheelZoomed, this, [this](float amount, bool pixels, float x, float y, quint64 sequence) {
        if (busy_) {
            if (sequence) page_->probeRecord("wheel-outcome", {{"sequence", static_cast<qint64>(sequence)}, {"outcome", "host-busy"}});
            return;
        }
        Busy guard(busy_);
        if (sequence) page_->probeRecord("dispatch-begin", {{"sequence", static_cast<qint64>(sequence)}, {"operation", "zoom"}});
        host_->wheel_zoom(amount, pixels, x, y);
        if (sequence) {
            page_->probeRecord("dispatch-end", {{"sequence", static_cast<qint64>(sequence)}, {"operation", "zoom"}});
            page_->probeRecord("wheel-outcome", {{"sequence", static_cast<qint64>(sequence)}, {"outcome", "accepted"}});
        }
        applyUpdates();
    });
}

void MainWindow::tellTheTab()
{
    // From the loop: the tab may have been turned to by an update of this window's, and what is told
    // may bring another.
    QTimer::singleShot(0, this, [this] {
        if (busy_) {
            QTimer::singleShot(50, this, [this] { tellTheTab(); });
            return;
        }
        Busy guard(busy_);
        host_->panel_turned_to(static_cast<std::size_t>(std::max(tabs_->currentIndex(), 0)));
        applyUpdates();
    });
}

// The line a row of *About* is typed into. Leaving it untouched says nothing: a title offered from the
// page is a guess, which only Enter takes.
class TypedLine final : public QStyledItemDelegate {
public:
    using QStyledItemDelegate::QStyledItemDelegate;

protected:
    bool eventFilter(QObject* watched, QEvent* event) override
    {
        auto* line = qobject_cast<QLineEdit*>(watched);
        if (line != nullptr && event->type() == QEvent::FocusOut && !line->isModified()) {
            Q_EMIT closeEditor(line, QAbstractItemDelegate::RevertModelCache);
            return false;
        }
        return QStyledItemDelegate::eventFilter(watched, event);
    }
};

QTreeView* MainWindow::buildTree(unsigned char which)
{
    auto* view = new QTreeView;
    auto* model = new PanelModel(view);
    trees_.push_back(view);
    models_.push_back(model);
    view->setModel(model);
    view->setUniformRowHeights(true);
    view->header()->setStretchLastSection(true);
    // A line to type in is opened by the row's own click and Enter, below.
    view->setEditTriggers(QAbstractItemView::NoEditTriggers);
    view->setItemDelegate(new TypedLine(view));

    // §12.3.3: "[c]licking the text of any visible item activates the item". `clicked` rather than
    // `activated`, because `activated` is a double click under most styles and the clause says a
    // click.
    connect(view, &QTreeView::clicked, this, [this, which, model, view](const QModelIndex& index) {
        if (busy_) {
            return;
        }
        Busy guard(busy_);
        const int flat = model->flatRow(index);
        // A row that is a line to type in becomes it at once, by a click and by Enter alike.
        for (int column = 0; column < 2; ++column) {
            const QModelIndex at = index.siblingAtColumn(column);
            if ((at.flags() & Qt::ItemIsEditable) != 0) {
                view->setCurrentIndex(at);
                view->edit(at);
                return;
            }
        }
        if (flat >= 0) {
            host_->activate_row(which, static_cast<std::size_t>(flat));
        }
        applyUpdates();
    });
    // From the loop: what is said builds these rows again, and the line is still closing.
    connect(
        model, &PanelModel::typed, this,
        [this, which](int flat, const QString& words) {
            if (busy_) {
                return;
            }
            Busy guard(busy_);
            const QByteArray utf8 = words.toUtf8();
            host_->say_row(which, static_cast<std::size_t>(flat),
                           rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size())));
            applyUpdates();
        },
        Qt::QueuedConnection);
    connect(model, &PanelModel::switched, this, [this, which](int flat, bool on) {
        if (busy_) {
            return;
        }
        Busy guard(busy_);
        host_->toggle_row(which, static_cast<std::size_t>(flat), on);
        applyUpdates();
    });
    return view;
}

// ISO 32000-2 §12.3.6's `FreeForm`:
//
//   The FreeForm layout provides a simple layout, in which thumbnails for each item in the
//   collection contents are displayed at a random location on the view.
//
// A `QListView` in icon mode with free movement is the one Qt view whose item positions a program
// may set, which is what makes this the clause's layout rather than a grid standing in for it. The
// places themselves are `viewer_host::panel::scattered`'s, so a person moving between the three
// windows finds the same file in the same spot. ADR 1251.
// How much room §12.3.6's `FreeForm` scatters its thumbnails over, in logical pixels.
//
// Ink rather than a reading: the clause asks for "a random location on the view" and states no
// extent. Six hundred is wider than the panel, so the scatter is a scatter and the view scrolls to
// the rest. ADR 1251.
constexpr float kScatterRoom = 600.0F;

ScatterView* MainWindow::buildScatter(unsigned char which)
{
    auto* view = new ScatterView;
    view->setViewMode(QListView::IconMode);
    view->setMovement(QListView::Free);
    view->setResizeMode(QListView::Fixed);
    view->setWordWrap(true);
    view->setIconSize(QSize(64, 64));
    view->setModel(models_[which]);
    connect(view, &QListView::clicked, this, [this, which](const QModelIndex& index) {
        if (busy_) {
            return;
        }
        Busy guard(busy_);
        PanelModel* model = models_[which];
        const int flat = model == nullptr ? -1 : model->flatRow(index);
        if (flat >= 0) {
            host_->activate_row(which, static_cast<std::size_t>(flat));
        }
        applyUpdates();
    });
    return view;
}

// ISO 32000-2 §12.3.4's panel. A `QListView` in icon mode flowing top to bottom is one column of
// miniatures with each page's §12.4.2 label under it, which is the shape the other two hosts draw
// for themselves — and `setUniformItemSizes` is what lets the view lay out a thousand rows without
// measuring any of them, which is the half that makes the model's demand-driven `data` worth
// having.
QListView* MainWindow::buildPages()
{
    auto* view = new QListView;
    view->setViewMode(QListView::IconMode);
    view->setFlow(QListView::TopToBottom);
    view->setWrapping(false);
    view->setResizeMode(QListView::Adjust);
    view->setUniformItemSizes(true);
    view->setIconSize(QSize(kMiniatureWidth, kMiniatureHeight));
    view->setSpacing(4);
    view->setSelectionMode(QAbstractItemView::SingleSelection);

    // The fetch is guarded rather than unconditional: `data` can be called from a lay-out that a
    // call into the host started, and a second borrow of one `rust::Box` is what `busy_` exists to
    // prevent. A refused row is drawn from its number and asked for again next time.
    pageModel_ = new PageModel(
        [this](int row) -> std::optional<QtPage> {
            if (busy_) {
                return std::nullopt;
            }
            Busy guard(busy_);
            return host_->page_row(static_cast<std::size_t>(row));
        },
        static_cast<int>(host_->kept_miniatures()), view);
    view->setModel(pageModel_);

    // §12.3.4's own sentence: "allowing the user to navigate to a page by clicking its thumbnail
    // image". A page index rather than a destination — the thumbnail *is* the page.
    connect(view, &QListView::clicked, this, [this](const QModelIndex& index) {
        if (busy_ || !index.isValid()) {
            return;
        }
        Busy guard(busy_);
        host_->show_page(static_cast<std::size_t>(index.row()));
        applyUpdates();
    });
    return view;
}

void MainWindow::closeEvent(QCloseEvent* event)
{
    // The host has said already that the window goes, or a nested event loop holds the host: a
    // dialogue of this window's is up, which is answered first.
    if (host_->closing_the_window()) {
        // Held where a nested event loop holds the host: that size is not kept, which costs less
        // than a second borrow of the host would.
        if (!busy_) {
            Busy guard(busy_);
            leaveTheSize();
        }
        QMainWindow::closeEvent(event);
        return;
    }
    if (busy_) {
        event->ignore();
        return;
    }
    Busy guard(busy_);
    if (host_->may_close_the_window()) {
        leaveTheSize();
        QMainWindow::closeEvent(event);
        return;
    }
    // Work in no file, in some tab: the question is on the update (ADR 10054).
    event->ignore();
    applyUpdates();
}

// The size the window goes with, for the next one; a maximised or full-screen window's is the one it
// had before (ADR 11240).
void MainWindow::leaveTheSize()
{
    const QRect inner = isMaximized() || isFullScreen() ? normalGeometry() : geometry();
    host_->window_closes_at(inner.width(), inner.height());
}

void MainWindow::aimTheKeyboard()
{
    // A client's click on a text field or a choice is a point under the control placed over it, and
    // a key that asks for a choice's options reached the page: the control is given the keyboard
    // here, where the controls are (ADRs 1566, 10053).
    const int aimed = host_->aimed_control();
    if (aimed >= 0 && static_cast<std::size_t>(aimed) < controls_.size()) {
        controls_[static_cast<std::size_t>(aimed)]->setFocus(Qt::OtherFocusReason);
    }
}

void MainWindow::pumpSearch()
{
    // One step is posted at a time: every update ends here, a pointer's move among them, so a step
    // posted by each would add a chain of steps per event. The mark is taken down before `busy_` is
    // asked, so that a step dropped by a busy window is posted again by the update that ends it.
    // ADR 9765.
    if (searchPosted_ || !host_->searching()) {
        return;
    }
    searchPosted_ = true;
    QTimer::singleShot(0, this, [this] {
        searchPosted_ = false;
        if (busy_) {
            return;
        }
        Busy guard(busy_);
        host_->find_continue();
        applyUpdates();
    });
}

// ISO 32000-2 §12.4.4.1's clock, as one `QTimer` whose interval the host decides.
//
// `viewer_host::Clock` answers how long to wait: a tenth of a second while a page is simply being
// shown, a sixtieth while one of Table 164's effects is in flight, and `-1` when nothing is
// presenting. The restart is guarded on the interval so that a key press — which also reaches
// `applyUpdates` — does not push the next tick out by a whole period every time. While nothing
// presents, the same timer wakes for a document's script timers, and the wait is then what is left
// of the soonest one's period (ADR 1702).
void MainWindow::pumpPresentation()
{
    const int wait = host_->presentation_wait();
    if (wait < 0) {
        clock_->stop();
        return;
    }
    if (!clock_->isActive() || clock_->interval() != wait) {
        clock_->setInterval(wait);
        clock_->start();
    }
}

// ISO 32000-2 §14.7's requests, drained on a timer the host decides the interval of.
//
// The same three lines `pumpPresentation` is, and the same argument: an interval that is pulled
// rather than pushed leaves the decision on the Rust side, where it is shared with the other two
// hosts. What differs is what the answer depends on — a clock's interval is §12.4.4.1's and this
// one is "has anybody attached to the accessibility bus", which is `Bridge::attended`.
void MainWindow::pumpAccessibility()
{
    const int wait = host_->accessibility_wait();
    if (wait < 0) {
        access_->stop();
        return;
    }
    if (!access_->isActive() || access_->interval() != wait) {
        access_->setInterval(wait);
        access_->start();
    }
}

// The page being drawn on a thread of its own, asked about on a timer the host decides.
//
// The same six lines the two above are, and the third instance of the argument: the interval is
// `viewer_host::Drawing`'s, shared with `viewer-gtk`, and what is Qt's is the timer. It answers
// `-1` the moment the thread goes idle, so a window at rest has nothing armed. ADR 0668.
void MainWindow::pumpDrawing()
{
    const int wait = host_->drawing_wait();
    if (wait < 0) {
        drawing_->stop();
        return;
    }
    if (!drawing_->isActive() || drawing_->interval() != wait) {
        drawing_->setInterval(wait);
        drawing_->start();
    }
}

// The machine's faces for the strip's and the panels' labels, registered by file (ADRs 1406, 1418).
//
// Registering the file is what mends a label: Qt's own fallback then finds a face under the family
// that states the characters. The strip's and every panel's font name that family too, after the
// platform's own, so that the answer does not rest on the order Qt happens to try families in.
void MainWindow::pumpFaces()
{
    bool registered = false;
    for (rust::Vec<std::uint8_t> bytes = host_->take_face(); !bytes.empty();
         bytes = host_->take_face()) {
        const int id = QFontDatabase::addApplicationFontFromData(
            QByteArray(reinterpret_cast<const char*>(bytes.data()), static_cast<qsizetype>(bytes.size())));
        if (id < 0) {
            // A file Qt will not read is one this strip cannot be set in; the label keeps whatever
            // the platform draws for it, and the reason is said once.
            std::fprintf(stderr, "note: Qt could not register a machine face for a tab's label\n");
            continue;
        }
        for (const QString& family : QFontDatabase::applicationFontFamilies(id)) {
            if (!fallbackFamilies_.contains(family)) {
                fallbackFamilies_.append(family);
                registered = true;
            }
        }
    }
    if (registered) {
        const auto fallBack = [this](QWidget* widget) {
            QFont font = QApplication::font(widget);
            QStringList families{font.family()};
            families.append(fallbackFamilies_);
            font.setFamilies(families);
            widget->setFont(font);
        };
        fallBack(documents_->tabBar());
        for (QTreeView* tree : trees_) {
            if (tree != nullptr) {
                fallBack(tree);
                // A column sized to the boxes is the wrong width for the characters.
                tree->resizeColumnToContents(0);
            }
        }
        if (pageView_ != nullptr) {
            fallBack(pageView_);
        }
        if (scatterView_ != nullptr) {
            fallBack(scatterView_);
        }
    }
    const int wait = host_->faces_wait();
    if (wait < 0) {
        faces_->stop();
        return;
    }
    if (!faces_->isActive() || faces_->interval() != wait) {
        faces_->setInterval(wait);
        faces_->start();
    }
}

// Where this window is on the screen, which is what AT-SPI adds to a node's own rectangle.
//
// **The one thing `viewer-gtk` cannot answer.** A node's extents cross this boundary in the
// viewport's device pixels and AT-SPI reports them in the screen's, so the adapter needs the
// window's origin; `QWidget::frameGeometry` is the window with its decoration and
// `QWidget::geometry` the contents inside it, both in screen coordinates. GTK4 exposes neither on
// `GtkWindow`, on `GdkSurface` or on `GdkToplevel`, and `gtk4-sys` has no symbol for one — so that
// host says so and this one answers. ADR 0623.
//
// Called from `moveEvent` and `resizeEvent` rather than per page: `viewer-ui` measured the same
// two questions at 1.8 to 3.2 ms of synchronous X11 round trips when it asked them on every page
// turn, for a number a page turn cannot change (ADR 0228).
void MainWindow::reportPlacement()
{
    if (busy_) {
        return;
    }
    Busy guard(busy_);
    const QRect outer = frameGeometry();
    const QRect inner = geometry();
    const auto place = [](const QRect& rect) {
        QtPlace at{};
        at.x = static_cast<float>(rect.x());
        at.y = static_cast<float>(rect.y());
        at.width = static_cast<float>(rect.width());
        at.height = static_cast<float>(rect.height());
        return at;
    };
    host_->window_placed(place(outer), place(inner));
    if (!isMaximized() && !isFullScreen()) {
        host_->window_takes(inner.width(), inner.height());
    }
    // The display's own refresh, which is how long a zoom command's old picture is held (ADR 2510).
    const QScreen* display = screen();
    host_->display_refreshed(display != nullptr ? static_cast<std::int32_t>(std::lround(display->refreshRate() * 1000.0)) : 0);
    reportPageArea();
    applyUpdates();
}

// Where the page area sits in this window's contents, which the document node's transform is: the
// contents' corner is what AccessKit adds, and the page is below the menu and the toolbar and beside
// the panel (ADR 1528). In device pixels, the space every node's bounds are in.
void MainWindow::reportPageArea()
{
    const QPoint at = page_->mapTo(this, QPoint(0, 0));
    const qreal ratio = page_->devicePixelRatioF();
    host_->page_placed(static_cast<float>(at.x() * ratio), static_cast<float>(at.y() * ratio));
}

void MainWindow::moveEvent(QMoveEvent* event)
{
    QMainWindow::moveEvent(event);
    reportPlacement();
}

// Whether this is the window a person is in, for a screen reader that follows the active window
// between applications. Told to the adapter whose tree the reader walks; before the first frame
// there is no adapter and the value waits on the Rust side (ADR 1565).
void MainWindow::changeEvent(QEvent* event)
{
    QMainWindow::changeEvent(event);
    if (event->type() == QEvent::ActivationChange) {
        reportActivation();
    }
}

// A change that arrives inside another call into the host — a dialogue's nested loop is where a
// window loses the keyboard most often — is told once that call has returned rather than dropped,
// and what is told is the state then, because the last word is the one a reader needs.
void MainWindow::reportActivation()
{
    if (busy_) {
        QTimer::singleShot(100, this, [this] { reportActivation(); });
        return;
    }
    if (!isActiveWindow()) {
        letGo();
    }
    Busy guard(busy_);
    host_->window_activated(isActiveWindow());
}

void MainWindow::resizeEvent(QResizeEvent* event)
{
    // The *frame* rather than the page area, whose own `resizeEvent` is what sends
    // `Command::Resize`: a window that grew moved the origin of everything inside it.
    QMainWindow::resizeEvent(event);
    placeTheOpenTab();
    reportPlacement();
}

// The notices, in a modal window with a read-only `QPlainTextEdit` in it.
//
// **Not re-wrapped**, deliberately and for the reason the other two hosts state: a BSD licence's
// paragraphs and a font list's columns are laid out by the file's own line breaks, and re-flowing
// text this program is obliged to reproduce would be editing it. Hence `NoWrap` and a fixed font.
void MainWindow::showNotices()
{
    auto* dialog = new QDialog(this);
    dialog->setWindowTitle(QStringLiteral("Third-Party Notices"));
    dialog->setAttribute(Qt::WA_DeleteOnClose);
    dialog->resize(760, 620);
    auto* view = new QPlainTextEdit(dialog);
    view->setReadOnly(true);
    view->setLineWrapMode(QPlainTextEdit::NoWrap);
    view->setFont(QFontDatabase::systemFont(QFontDatabase::FixedFont));
    view->setPlainText(text(host_->notices()));
    auto* layout = new QVBoxLayout(dialog);
    layout->addWidget(view);
    auto* buttons = new QDialogButtonBox(QDialogButtonBox::Close, dialog);
    connect(buttons, &QDialogButtonBox::rejected, dialog, &QDialog::reject);
    layout->addWidget(buttons);
    dialog->show();
}

void MainWindow::say(const QString& what)
{
    // Through the host, so that the terminal has the sentence too — a print job's refusals reached
    // only this label once, and a run under Xvfb reads the terminal (review 2392-Q03, ADR 4045).
    const QByteArray utf8 = what.toUtf8();
    host_->say_for_the_window(rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size())));
    status_->setText(what);
    // A QLabel in a status bar is clipped rather than elided, so the tail of a long sentence is
    // off the end of it — and a refusal's tail is the half that names the way out.
    status_->setToolTip(plainTip(what));
}

namespace {
/// How long the print loop waits for a page's draw before it turns the window's loop once more:
/// `viewer_host::printing::POLL`'s figure, short enough that a cancel is read within a frame or two.
constexpr int kPrintPoll = 20;
/// `QtPrintHold::verdict` of a job whose pages the viewer has not answered for yet.
constexpr std::uint8_t kPrintUncounted = 3;
/// How long a job draws before its progress dialogue is put up: a page that draws in less is
/// printed without one flashing over the window.
constexpr int kPrintProgressAfter = 400;
} // namespace

std::optional<QtPrintHold> MainWindow::holdOnceCounted(const rust::Vec<std::size_t>& pages)
{
    QtPrintHold hold = host_->print_hold(pages);
    if (hold.verdict != kPrintUncounted) {
        return hold;
    }
    // The pages are answered for inside this print and nowhere else, so it stands while the loop
    // turns and brings the answers, and the count is asked again (ADR 10459).
    QProgressDialog counting(text(hold.reasons), QStringLiteral("Cancel"), 0, 0, this);
    counting.setWindowModality(Qt::WindowModal);
    counting.setMinimumDuration(kPrintProgressAfter);
    // Its clock runs from the first value: without one it is put up after Qt's own four seconds,
    // however short the duration above.
    counting.setValue(0);
    while (hold.verdict == kPrintUncounted && !counting.wasCanceled()) {
        QEventLoop turn;
        QTimer::singleShot(kPrintPoll, &turn, &QEventLoop::quit);
        turn.exec();
        hold = host_->print_hold(pages);
    }
    if (hold.verdict == kPrintUncounted) {
        return std::nullopt;
    }
    return hold;
}

// RFC 0004 §5's Qt print path — the one place in this tree that names a `QPrinter`.
//
// Compiled only where QtPrintSupport's headers are installed. `build.rs` asks the same question of
// the same directory before it asks `cxx-qt-build` to link the module, so the two cannot disagree;
// a build without it keeps RFC 0004 §6's preview and says the window has no printer (ADR 1203).
void MainWindow::runThePrintDialogue()
{
#if defined(QUORRA_QT_HAS_PRINT_SUPPORT)
    // Queued behind whatever call into the host is running, and run once it has returned.
    if (busy_) {
        QTimer::singleShot(kPrintPoll, this, [this] { runThePrintDialogue(); });
        return;
    }
    // Held from the job's first question to its last word, the dialogue's nested loop included:
    // a key, a tab or a timer's page turn that reached the host while the dialogue is up would
    // change the document whose state is printed (ADRs 4363, 4379). The dialogue's own controls
    // are the input that does reach it.
    Busy guard(busy_);
    const QtPrintJob job = host_->print_job();
    if (job.pages == 0) {
        return;
    }
    if (!job.enforcement.empty()) {
        say(text(job.enforcement));
    }

    QPrinter printer(QPrinter::HighResolution);
    // The painter covers the whole sheet rather than its printable area, because ISO 32000-2
    // §12.5.6.22 measures Table 194's percentages from "the origin of the media (e.g., printed
    // page)" and an unprintable margin is not part of that measurement. NOTE 1 of that clause is
    // the reason a document may place a watermark away from the edge, and it says the *document*
    // does it with `/Matrix` — not the processor by shrinking the sheet.
    printer.setFullPage(true);
    // ISO 32000-2 §12.2, Table 147: every one of these is "the value that shall be selected when
    // a print dialogue is displayed", so each seeds the dialogue and a person changes it.
    if (job.copies > 0) {
        printer.setCopyCount(job.copies);
    }
    switch (job.duplex) {
    case 0:
        printer.setDuplex(QPrinter::DuplexNone);
        break;
    case 1:
        printer.setDuplex(QPrinter::DuplexLongSide);
        break;
    case 2:
        printer.setDuplex(QPrinter::DuplexShortSide);
        break;
    default:
        break;
    }
    const int pages = static_cast<int>(job.pages);
    printer.setFromTo(1, pages);
    // `/PrintPageRange`, every pair, one-based as the table's own NOTE insists, clamped to the
    // document rather than refused: a document naming a page it has not got has said nothing a
    // dialogue can open on, and the ranges it did name are still worth opening on.
    QPageRanges stated;
    for (std::size_t pair = 0; pair + 1 < job.page_ranges.size(); pair += 2) {
        const int from = job.page_ranges[pair];
        const int to = job.page_ranges[pair + 1];
        if (from > 0 && to >= from && from <= pages) {
            stated.addRange(qBound(1, from, pages), qBound(1, to, pages));
        }
    }
    if (!stated.isEmpty()) {
        printer.setPageRanges(stated);
    }

    QPrintDialog dialog(&printer, this);
    dialog.setOption(QAbstractPrintDialog::PrintPageRange, true);
    // RFC 0004 §6's two choices, which no print system offers and which decide where the page sits
    // on the paper — ISO 32000-2 §12.5.6.22's matrix B, and therefore a question about the marks
    // rather than about the spooler. A build whose dialogue does not show option tabs still has
    // these two values at their defaults, which is the arrangement every job had before this.
    auto* options = new QWidget;
    auto* form = new QFormLayout(options);
    auto* scaling = new QComboBox(options);
    scaling->addItem(QStringLiteral("Actual size"), 0);
    scaling->addItem(QStringLiteral("Shrink to fit"), 1);
    scaling->addItem(QStringLiteral("Fit to page"), 2);
    // `/PrintScaling` of `None` is "no page scaling", which is the first of the three.
    scaling->setCurrentIndex(job.no_scaling ? 0 : 1);
    // ISO 32000-2 §12.2's /Enforce, where the reader's level obeys it: the document's scaling
    // "shall not be overridden by subsequent selections in the application user interface", so
    // the control stays on it (ADR 2840).
    scaling->setEnabled(!job.scaling_held);
    auto* perSheet = new QComboBox(options);
    perSheet->addItem(QStringLiteral("1"), 1);
    perSheet->addItem(QStringLiteral("2"), 2);
    perSheet->addItem(QStringLiteral("4"), 4);
    form->addRow(QStringLiteral("Scaling"), scaling);
    form->addRow(QStringLiteral("Pages per sheet"), perSheet);
    // A page that shares its sheet is no larger than its part of it, at actual size too, and the
    // combo's word says otherwise (ADR 10039). The words are viewer_host's.
    auto* shared = plainLabel(text(job.shared_label), options);
    shared->setWordWrap(true);
    form->addRow(shared);
    const auto sayWhereShared = [scaling, perSheet, shared] {
        shared->setVisible(scaling->currentData().toInt() == 0 &&
                           perSheet->currentData().toInt() > 1);
    };
    connect(scaling, &QComboBox::currentIndexChanged, options, sayWhereShared);
    connect(perSheet, &QComboBox::currentIndexChanged, options, sayWhereShared);
    sayWhereShared();
    // ISO 32000-2 §12.2, Table 147's /PickTrayByPDFSize: "If PickTrayByPDFSize is true, the check
    // box in the print dialogue associated with input paper tray shall be checked". Qt's dialogue
    // has no such box, so this tab carries it; checked, each page goes onto paper of its own size,
    // which is what a print system picks a tray by (ADR 2919). The words are viewer_host's.
    auto* trayByPageSize = new QCheckBox(text(job.tray_label), options);
    trayByPageSize->setChecked(job.tray_by_page_size);
    form->addRow(trayByPageSize);
    // The press's route (ADR 8958): checked, a printer that is a CUPS queue taking PDF in colour is
    // sent each page in its output intent's colourants over IPP rather than through this QPrinter,
    // each at its own size, so the two combos above say nothing while it is checked. Any other
    // printer is told why and printed as before. Qt's dialogue says nothing as its printer
    // changes, so the queue is asked once the dialogue has closed. The words are viewer_host's.
    auto* press = new QCheckBox(text(job.press_label), options);
    const bool scalingHeld = job.scaling_held;
    const auto pressChecked = [scaling, perSheet, scalingHeld](bool checked) {
        scaling->setEnabled(!checked && !scalingHeld);
        perSheet->setEnabled(!checked);
    };
    connect(press, &QCheckBox::toggled, options, pressChecked);
    press->setChecked(true);
    pressChecked(true);
    form->addRow(press);
    options->setWindowTitle(QStringLiteral("Page"));
    dialog.setOptionTabs({options});

    const PressedAt only(dialog);
    if (dialog.exec() != QDialog::Accepted) {
        host_->print_finish();
        say(QStringLiteral("printing cancelled"));
        applyUpdates();
        return;
    }
    // ISO 32000-2 §7.6.4.2, Table 22 bit 12's other half, and the one a resolution cannot answer:
    // a job written to a file is a document a faithful copy could be generated from whatever it
    // was drawn at. Refused by name, with the job stopped before a page is drawn (ADR 1203).
    if (job.degraded && !printer.outputFileName().isEmpty()) {
        host_->print_finish();
        say(text(job.refusal));
        applyUpdates();
        return;
    }

    const bool byPageSize = trayByPageSize->isChecked();
    const QRectF paper = printer.pageLayout().fullRect(QPageLayout::Point);
    const float paperWidth = static_cast<float>(paper.width());
    const float paperHeight = static_cast<float>(paper.height());
    // Each page on paper of its own size is one page to a sheet at that page's own size, whatever
    // the two combos said: there is nothing to shrink it onto and no larger sheet to share.
    const auto mode = static_cast<std::uint8_t>(byPageSize ? 0 : scaling->currentData().toInt());
    const auto upCount =
        static_cast<std::uint8_t>(byPageSize ? 1 : perSheet->currentData().toInt());
    const auto resolution = static_cast<float>(printer.resolution());
    // A job written to a file: no printer marks it, so no edge of it is out of reach.
    const bool toAFile =
        printer.outputFormat() == QPrinter::PdfFormat || !printer.outputFileName().isEmpty();
    // What the printer cannot mark of the sheet it has in. Qt answers the upright paper's margins for a
    // landscape sheet where it asks CUPS or macOS (`printableMargins` leaves its orientation unused in
    // both), and the turned sheet's where it asks a Windows driver, whose device context is turned.
    const auto sayWhatIsOutOfReach = [&] {
        QPageLayout layout = printer.pageLayout();
        layout.setUnits(QPageLayout::Point);
        const QMarginsF hard = toAFile ? QMarginsF() : layout.minimumMargins();
#ifdef Q_OS_WIN
        const bool turned = false;
#else
        const bool turned = layout.orientation() == QPageLayout::Landscape;
#endif
        host_->print_margins(static_cast<float>(hard.top()), static_cast<float>(hard.bottom()),
                             static_cast<float>(hard.left()), static_cast<float>(hard.right()),
                             turned);
    };
    sayWhatIsOutOfReach();
    // The sheet ISO 32000-2 §12.5.6.22 places a watermark against, composed on the Rust side from
    // these same numbers so that the cells below and the media cannot disagree (ADR 1204).
    host_->print_paper(paperWidth, paperHeight, resolution, mode, upCount);
    const rust::Vec<QtPrintCell> cells = host_->print_cells(paperWidth, paperHeight, mode, upCount);
    if (cells.empty()) {
        host_->print_finish();
        say(QStringLiteral("this paper has no printable extent"));
        applyUpdates();
        return;
    }

    // Which pages print is chosen here and by nobody after: a page set or a range left to the print
    // system is counted over the spool, whose order is this job's own (ADR 9864).
    const PagesLeftToThePrintSystem left =
        toAFile ? pagesTheDialogueShows(dialog) : takePagesFromPrintSystem(printer);
    if (!left.taken || !left.legible) {
        host_->print_finish();
        say(left.taken
                ? QStringLiteral("nothing was printed: the dialogue's list of pages names none")
                : QStringLiteral("nothing was printed: this Qt keeps the choice of odd, even or "
                                 "listed pages for the print system, which counts them in the "
                                 "order they print"));
        applyUpdates();
        return;
    }
    // The ranges the dialogue settled on, several where the document or the person named
    // several; none means the whole document.
    const QPageRanges chosen = left.ranges.isEmpty() ? printer.pageRanges() : left.ranges;
    rust::Vec<std::size_t> chosenPages;
    for (int page = 1; page <= pages; ++page) {
        if (chosen.isEmpty() || chosen.contains(page)) {
            chosenPages.push_back(static_cast<std::size_t>(page - 1));
        }
    }
    // The one spool of this job, whichever route takes it, and each page's cell on its page of the
    // spool, which starts at every cell numbered zero (ADR 9864).
    QtPrintArrangement arrangement;
    arrangement.set = left.set;
    arrangement.per_sheet = upCount;
    arrangement.on_a_side = pagesTheSystemPutsOnASide(printer);
    arrangement.two_sided = printer.duplex() == QPrinter::DuplexLongSide ||
        printer.duplex() == QPrinter::DuplexShortSide;
    arrangement.last_first = printer.pageOrder() == QPrinter::LastPageFirst;
    const rust::Slice<const std::size_t> chosenSlice(chosenPages.data(), chosenPages.size());
    const rust::Vec<QtPrintPlace> places = host_->print_order(chosenSlice, arrangement);
    if (places.empty()) {
        host_->print_finish();
        say(QStringLiteral("nothing was printed: the document has none of the pages chosen"));
        applyUpdates();
        return;
    }
    rust::Vec<std::size_t> printed;
    for (const QtPrintPlace& place : places) {
        if (!place.blank) {
            printed.push_back(place.page);
        }
    }
    const std::size_t toDraw = printed.size();

    // ADR 4337 point 5, once the pages are known and before the first is drawn: the marks the job
    // would leave out are counted and the reader's level applied on the Rust side, by the one
    // decision every print route asks (viewer_host::printing::hold, ADR 4797). A question is put
    // here; a job declined or refused spools nothing, and print_finish's last word names its marks.
    const std::optional<QtPrintHold> counted = holdOnceCounted(printed);
    if (!counted) {
        host_->print_stop_uncounted();
        host_->print_finish();
        applyUpdates();
        return;
    }
    const QtPrintHold& hold = *counted;
    if (hold.verdict == 1) {
        QDialog question(this);
        question.setWindowTitle(text(hold.title));
        question.setModal(true);
        auto* column = new QVBoxLayout(&question);
        column->addWidget(scrolledWords(text(hold.reasons), &question), 1);
        auto* choice = plainLabel(text(hold.choice), &question);
        choice->setWordWrap(true);
        column->addWidget(choice);
        auto* buttons = new QDialogButtonBox(&question);
        buttons->addButton(text(host_->go_ahead()), QDialogButtonBox::AcceptRole);
        // The default is the one that prints nothing: a page missing a mark is what the question
        // is about, and Return pressed without reading should not send it.
        QPushButton* decline =
            buttons->addButton(text(host_->do_not()), QDialogButtonBox::RejectRole);
        decline->setDefault(true);
        decline->setFocus();
        connect(buttons, &QDialogButtonBox::accepted, &question, &QDialog::accept);
        connect(buttons, &QDialogButtonBox::rejected, &question, &QDialog::reject);
        column->addWidget(buttons);
        const PressedAt only(question);
        const bool proceed = question.exec() == QDialog::Accepted;
        host_->print_answered(proceed);
        if (!proceed) {
            host_->print_finish();
            applyUpdates();
            return;
        }
    } else if (hold.verdict != 0) {
        host_->print_finish();
        applyUpdates();
        return;
    }

    // The press's route, where its box was left checked and the job goes to a print queue rather
    // than a file: the Rust side asks the queue, and where it takes PDF in colour draws, spools and
    // sends each page off this thread while this loop turns, the reader's Cancel sending nothing.
    // Where it does not, the window has said why and the job goes on below (ADR 8958).
    if (press->isChecked() && printer.outputFormat() == QPrinter::NativeFormat &&
        printer.outputFileName().isEmpty()) {
        QtPressJob pressed;
        // One page a side on this route, whatever the arrangement above was.
        QtPrintArrangement single = arrangement;
        single.per_sheet = 1;
        pressed.pages = host_->print_order(chosenSlice, single);
        pressed.dpi = resolution;
        pressed.copies = printer.copyCount();
        pressed.duplex = -1;
        switch (printer.duplex()) {
        case QPrinter::DuplexNone:
            pressed.duplex = 0;
            break;
        case QPrinter::DuplexLongSide:
            pressed.duplex = 1;
            break;
        case QPrinter::DuplexShortSide:
            pressed.duplex = 2;
            break;
        default:
            break;
        }
        pressed.collate = printer.collateCopies();
        pressed.by_page_size = byPageSize;
        pressed.paper_width = paperWidth;
        pressed.paper_height = paperHeight;
        // Several pages a sheet, the tray, and what the queue itself offers, such as its output bin
        // and cover sheets, are choices Qt's dialogue makes on its own tabs and keeps as options for
        // the print system, names and values in turn. No public accessor answers them (ADRs 9680,
        // 9932).
        for (const QString& word : chosenPrintSystemOptions(printer)) {
            const QByteArray utf8 = word.toUtf8();
            pressed.options.push_back(
                rust::String(utf8.constData(), static_cast<std::size_t>(utf8.size())));
        }
        const QByteArray queue = printer.printerName().toUtf8();
        if (host_->print_press_start(
                rust::Str(queue.constData(), static_cast<std::size_t>(queue.size())),
                pressed)) {
            QProgressDialog progress(QStringLiteral("Printing in the press's colourants"),
                                     QStringLiteral("Cancel"), 0, 0, this);
            progress.setWindowModality(Qt::WindowModal);
            progress.setMinimumDuration(kPrintProgressAfter);
            progress.setAutoClose(false);
            progress.setAutoReset(false);
            bool cancelled = false;
            for (;;) {
                const std::int64_t at = host_->print_press_wait(kPrintPoll);
                if (at < 0) {
                    break;
                }
                if (at != std::numeric_limits<std::int64_t>::max()) {
                    progress.setLabelText(QStringLiteral("Drawing page %1 to print").arg(at + 1));
                }
                QCoreApplication::processEvents(QEventLoop::AllEvents, kPrintPoll);
                if (progress.wasCanceled() && !cancelled) {
                    cancelled = true;
                    host_->print_press_stop();
                }
            }
            applyUpdates();
            return;
        }
    }

    // ISO 32000-2 §12.2's /PickTrayByPDFSize, checked: the printer's page layout becomes this
    // page's own paper before the page is drawn — a size Qt names where it is one within its fuzzy
    // match, so that the print system finds the tray holding it — and the sheet is stated to the
    // core first, so the page is drawn against its own media (ADR 2919). Returns where the page
    // is painted, in points from the sheet's top-left corner.
    const auto paperFor = [&](std::size_t page) -> QRectF {
        const QtPagePaper own =
            host_->print_page_paper(page, static_cast<float>(printer.resolution()));
        if (!own.known) {
            return QRectF();
        }
        const QPageSize size(QSizeF(own.short_side, own.long_side), QPageSize::Point, QString(),
                             QPageSize::FuzzyMatch);
        printer.setPageLayout(QPageLayout(size,
                                          own.landscape ? QPageLayout::Landscape
                                                        : QPageLayout::Portrait,
                                          QMarginsF()));
        sayWhatIsOutOfReach();
        host_->print_page_on_its_paper(page);
        return printer.pageLayout().fullRect(QPageLayout::Point);
    };

    // A job written to a file is spoken of as a file: no printer has it, and there is no queue to
    // cancel it in.
    if (toAFile) {
        const QByteArray file = printer.outputFileName().toUtf8();
        host_->print_to_file(rust::Str(file.constData(), static_cast<std::size_t>(file.size())),
                             left.set, !left.ranges.isEmpty());
    }
    // Points to the printer's own dots, which is the only unit conversion in this function:
    // `setFullPage` put the painter's origin at the paper's top-left corner, and a cell's origin
    // is its *lower*-left one because that is where ISO 32000-2 §8.3.2.3 puts an origin.
    const qreal perPoint = static_cast<qreal>(printer.resolution()) / 72.0;
    const int toPrint = static_cast<int>(toDraw);
    // Each page is drawn on a thread of its own and this loop turns while it draws, so the window
    // repaints and the reader has a cancel: a page at a printer's resolution can draw for seconds,
    // and on this thread it would take the window with it (ADR 0668's argument; review 2392-Q04,
    // ADR 4127). Window-modal, and the window busy while it is up, so that nothing the loop turns
    // over — a key, a timer's page turn — reaches the host in the middle of a job; the dialogue's
    // Cancel and Escape are the input that does.
    QProgressDialog progress(QStringLiteral("Drawing the pages to print"), QStringLiteral("Cancel"), 0,
                             toPrint, this);
    progress.setWindowModality(Qt::WindowModal);
    progress.setMinimumDuration(kPrintProgressAfter);
    progress.setAutoClose(false);
    progress.setAutoReset(false);
    // The painter is begun, and each sheet after the first asked for, once there is a drawn page to
    // put on it: a job whose first page does not draw has then opened nothing at the print system,
    // and none leaves an empty sheet behind it (ADR 9684).
    QPainter painter;
    bool whole = true;
    int painted = 0;
    // The last page drawn, zero-based, which is the one a side left blank stands behind.
    std::size_t before = places[0].page;
    for (const QtPrintPlace& place : places) {
        // The blank back of a leaf: a sheet asked for and nothing painted on it. It never comes
        // first, so the painter is active and the layout is its front's.
        if (place.blank) {
            if (!leaveASideBlank(printer)) {
                host_->print_not_taken(before);
                whole = false;
                break;
            }
            continue;
        }
        before = place.page;
        const QRectF ownPaper = byPageSize ? paperFor(place.page) : QRectF();
        progress.setLabelText(QStringLiteral("Drawing page %1 (%2 of %3) to print")
                                  .arg(place.page + 1).arg(painted + 1).arg(toPrint));
        // Each page's cell is its own shape, from its own print extent, and the sheet it states
        // reaches the core before the page is drawn (ISO 32000-2 Table 31; ADR 5559).
        const QtPrintCell cell = byPageSize ? QtPrintCell{0.0F, 0.0F, 0.0F, 0.0F}
                                            : host_->print_page_cell(place.page, place.index);
        // The page's reports are said by `print_page_wait` itself, and one that did not print is
        // what the job's last word gives as its end.
        host_->print_page_start(place.page);
        rust::Vec<std::uint32_t> size = host_->print_page_wait(kPrintPoll);
        bool stopped = false;
        while (size.empty()) {
            QCoreApplication::processEvents(QEventLoop::AllEvents, kPrintPoll);
            if (progress.wasCanceled() && !stopped) {
                stopped = true;
                host_->print_stop();
            }
            size = host_->print_page_wait(kPrintPoll);
        }
        // A cancel read after the page's draw was over still ends the job there.
        if (progress.wasCanceled() && !stopped) {
            stopped = true;
            host_->print_stop();
        }
        const std::uint32_t width = size.size() > 0 ? size[0] : 0;
        const std::uint32_t height = size.size() > 1 ? size[1] : 0;
        if (stopped || width == 0 || height == 0) {
            whole = false;
            break;
        }
        const rust::Slice<const std::uint8_t> pixels = host_->print_page_pixels();
        const qsizetype stride = static_cast<qsizetype>(width) * 4;
        const QRectF into = byPageSize
            ? QRectF(0.0, 0.0, ownPaper.width() * perPoint, ownPaper.height() * perPoint)
            : QRectF(static_cast<qreal>(cell.x) * perPoint,
                     static_cast<qreal>(paperHeight - cell.y - cell.height) * perPoint,
                     static_cast<qreal>(cell.width) * perPoint,
                     static_cast<qreal>(cell.height) * perPoint);
        // Every answer the print system gives is read: a page it did not take ends the job at that
        // page, and is not said to have been sent. A page with nowhere to go opens no sheet.
        bool taken = false;
        if (!into.isEmpty() && rgbaFits("a printed page", width, height, pixels.size()) &&
            (painter.isActive() ? place.index != 0 || printer.newPage()
                                : painter.begin(&printer))) {
            const QImage borrowed(pixels.data(), static_cast<int>(width), static_cast<int>(height),
                                  static_cast<int>(stride), QImage::Format_RGBA8888);
            painter.drawImage(into, borrowed);
            taken = printer.printerState() != QPrinter::Error;
        }
        if (!taken) {
            host_->print_not_taken(place.page);
            whole = false;
            break;
        }
        progress.setValue(++painted);
    }
    progress.close();
    if (painter.isActive()) {
        // Where the print system can take a job back, nothing of it prints. Where it cannot, what
        // was painted is its to keep once the painter ends, and the last word says so: Qt's own
        // engine for CUPS answers false and hands its spool to the queue all the same.
        const bool takenBack = !whole && printer.abort();
        const bool ended = painter.end();
        if (whole && !ended) {
            host_->print_not_taken(places[places.size() - 1].page);
            whole = false;
        }
        if (!whole && !takenBack) {
            host_->print_kept(static_cast<std::size_t>(painted));
        }
    }
    // The job's last word is the host's: that it was sent, or what ended it and what the printer
    // still has.
    host_->print_finish();
    applyUpdates();
#else
    // §8.11.4.5's operation still runs — the pages on the screen are what would print — and the
    // same key ends it. What this build has not got is a printer to send them to.
    say(QStringLiteral("this build has no QtPrintSupport, so this window shows what would print "
                       "rather than printing it; press the key again to stop"));
#endif
}

// Under X11 the system repeats a held key as releases and presses. Qt knows them by the press that has
// come behind the release, and where it has not come yet takes the key for let go: so a release counts
// once no press has followed it.
void MainWindow::keyReleaseEvent(QKeyEvent* event)
{
    constexpr int longerThanARepeat = 50;
    QMainWindow::keyReleaseEvent(event);
    if (!event->isAutoRepeat()) {
        const int presses = presses_;
        QTimer::singleShot(longerThanARepeat, this, [this, presses] {
            if (presses == presses_) {
                letGo();
            }
        });
    }
}

// Told once the call the window is in has returned, as its activation is.
void MainWindow::letGo()
{
    if (busy_) {
        QTimer::singleShot(10, this, [this] { letGo(); });
        return;
    }
    Busy guard(busy_);
    host_->let_go();
    applyUpdates();
}

void MainWindow::keyPressEvent(QKeyEvent* event)
{
    ++presses_;
    if (busy_) {
        QMainWindow::keyPressEvent(event);
        return;
    }
    // Enter is the key that presses a push-button §12.5.1's focus is on (ADR 1357), and a
    // QLineEdit passes its Enter on after emitting returnPressed — so an Enter a placed control
    // had the keyboard for stops here rather than pressing a button the pointer focused earlier.
    const bool enter = event->key() == Qt::Key_Return || event->key() == Qt::Key_Enter;
    QWidget* focused = focusWidget();
    if (enter && focused != nullptr && focused != page_ && page_->isAncestorOf(focused)) {
        QMainWindow::keyPressEvent(event);
        return;
    }
    Busy guard(busy_);
    // ISO 32000-2 §12.5.1's tab key needs a direction, which Shift supplies; Control and
    // Alt select tables of their own, and a chord the table does not bind means nothing rather than
    // the unmodified row — so all three cross and none is decided here (ADR 1192).
    const auto [place, position] = placeOf(event);
    host_->key_at(static_cast<unsigned int>(event->key()),
                  (event->modifiers() & Qt::ShiftModifier) != 0,
                  (event->modifiers() & Qt::ControlModifier) != 0,
                  (event->modifiers() & Qt::AltModifier) != 0, place, position);
    applyUpdates();
    // §12.5.1's walk decides where the keyboard goes next: into the control placed over the
    // widget it landed on, or to the page, where Space and Enter press a push-button it draws.
    const bool tab = event->key() == Qt::Key_Tab || event->key() == Qt::Key_Backtab;
    if (tab && (event->modifiers() & Qt::ControlModifier) == 0) {
        const int at = host_->focused_control();
        if (at >= 0 && static_cast<std::size_t>(at) < controls_.size()) {
            controls_[static_cast<std::size_t>(at)]->setFocus(Qt::TabFocusReason);
        } else if (page_ != nullptr
                   && (markedBar_ == nullptr || !markedBar_->isAncestorOf(QApplication::focusWidget()))) {
            // The bar at marked words keeps the keyboard this key brought it.
            page_->setFocus(Qt::TabFocusReason);
        }
    }
    aimTheKeyboard();
}

// ISO 32000-2 §12.4.4.1's clock parks while nobody can see the window (ADR 2300). Qt says so to the
// window's `QWindow` as an expose event — an unmapped or minimised window is not exposed, and one
// mapped again is — so the platform's own word is read rather than a state inferred from it.
void MainWindow::watchExposure()
{
    if (QWindow* handle = windowHandle()) {
        handle->installEventFilter(this);
    }
}

// Queued from the event filter and read when it runs, so a notice that arrives while the host is
// borrowed is not lost and two in one turn of the loop are read in order; a busy host is asked
// again a little later rather than spun on.
void MainWindow::exposureChanged()
{
    QWindow* handle = windowHandle();
    if (handle == nullptr) {
        return;
    }
    if (busy_) {
        QTimer::singleShot(50, this, [this] { exposureChanged(); });
        return;
    }
    Busy guard(busy_);
    host_->exposure(handle->isExposed());
    applyUpdates();
}

std::vector<QWidget*> MainWindow::panelLists() const
{
    std::vector<QWidget*> lists = {pageView_, scatterView_};
    lists.insert(lists.end(), trees_.begin(), trees_.end());
    lists.erase(std::remove(lists.begin(), lists.end(), nullptr), lists.end());
    return lists;
}

// Enter in a list does what a click on its row does, and where that shows another place it gives the
// keyboard to the page; a click leaves it in the list (ADR 10758 point 5). The shortcut is overridden
// because the window's own table has a meaning for Enter, which is the page's.
bool MainWindow::enterInAList(QObject* watched, QKeyEvent* event)
{
    if (event->key() != Qt::Key_Return && event->key() != Qt::Key_Enter) {
        return false;
    }
    auto* view = qobject_cast<QAbstractItemView*>(watched);
    const auto lists = panelLists();
    if (view == nullptr || std::find(lists.begin(), lists.end(), view) == lists.end()) {
        return false;
    }
    event->accept();
    const QModelIndex at = view->currentIndex();
    if (event->type() != QEvent::KeyPress || event->isAutoRepeat() || busy_ || !at.isValid()) {
        return true;
    }
    const QVariant on = at.data(Qt::CheckStateRole);
    if (on.isValid()) {
        if ((at.flags() & Qt::ItemIsUserCheckable) != 0) {
            view->model()->setData(at, on.toInt() == Qt::Checked ? Qt::Unchecked : Qt::Checked,
                                   Qt::CheckStateRole);
        }
        return true;
    }
    bool goes = view == pageView_;
    for (std::size_t which = 0; which < models_.size() && !goes; ++which) {
        if (models_[which] != nullptr && models_[which] == view->model()) {
            const int flat = models_[which]->flatRow(at);
            goes = flat >= 0
                && host_->row_goes_there(static_cast<unsigned char>(which), static_cast<std::size_t>(flat));
        }
    }
    Q_EMIT view->clicked(at);
    if (goes) {
        page_->setFocus(Qt::OtherFocusReason);
    }
    return true;
}

bool MainWindow::eventFilter(QObject* watched, QEvent* event)
{
    // A placed control's tooltip is its field's §14.9.3 name, made when it is asked for (ADR 4762).
    // The filter sits on the control and on every widget it is built of, so the control is the
    // nearest ancestor carrying the index.
    if (event->type() == QEvent::ToolTip) {
        for (QObject* at = watched; at != nullptr && at != page_; at = at->parent()) {
            const QVariant named = at->property("quorraNamed");
            if (named.isValid()) {
                const auto* help = static_cast<QHelpEvent*>(event);
                QToolTip::showText(help->globalPos(),
                    plainTip(text(host_->control_name(named.toULongLong()))),
                    qobject_cast<QWidget*>(watched));
                return true;
            }
        }
    }
    if (event->type() == QEvent::ContextMenu
        && contextMenuInside(watched, static_cast<QContextMenuEvent*>(event))) {
        return true;
    }
    if ((event->type() == QEvent::ShortcutOverride || event->type() == QEvent::KeyPress)
        && enterInAList(watched, static_cast<QKeyEvent*>(event))) {
        return true;
    }
    if (event->type() == QEvent::Resize) {
        // Once the resize has reached the rows' own area.
        auto* view = qobject_cast<QTreeView*>(watched);
        if (view != nullptr && !view->uniformRowHeights()) {
            QTimer::singleShot(0, view, [view] { fitTheLines(view); });
        }
    }
    if (event->type() == QEvent::Expose && watched == windowHandle()) {
        QTimer::singleShot(0, this, [this] { exposureChanged(); });
        return QMainWindow::eventFilter(watched, event);
    }
    // A Tab that reaches the page — pressed there, or passed on by a control placed over it, whose
    // own focus chain asks the page and is declined by `PageArea::focusNextPrevChild` — would
    // otherwise go to the page's parents, and each of them moves Qt's focus in Qt's order. Handing
    // it to `keyPressEvent` here is what makes it §12.5.1's key, in the document's order.
    // The field in the line of tabs: its list is there while the keyboard is, the arrows move the
    // choice in it, and Escape gives the keyboard back to the page (ADR 11188).
    if (ribbon_ != nullptr && watched == ribbon_->search) {
        auto* list = ribbon_->found->findChild<QListWidget*>();
        const auto type = event->type();
        if (type == QEvent::FocusIn) {
            listCommands(list, ribbon_->found->findChild<QLabel*>(), ribbon_->search->text());
            ribbon_->found->show();
            placeTheOpenTab();
        } else if (type == QEvent::FocusOut
                   && static_cast<QFocusEvent*>(event)->reason() != Qt::PopupFocusReason) {
            ribbon_->found->hide();
            ribbon_->search->clear();
        } else if (type == QEvent::ShortcutOverride || type == QEvent::KeyPress) {
            const int key = static_cast<QKeyEvent*>(event)->key();
            if (key == Qt::Key_Escape) {
                event->accept();
                if (type == QEvent::KeyPress) {
                    page_->setFocus(Qt::OtherFocusReason);
                }
                return true;
            }
            const bool moves = key == Qt::Key_Up || key == Qt::Key_Down || key == Qt::Key_PageUp
                || key == Qt::Key_PageDown;
            if (type == QEvent::KeyPress && moves) {
                QCoreApplication::sendEvent(list, event);
                return true;
            }
        }
        return QMainWindow::eventFilter(watched, event);
    }
    // The text box's editor takes Escape before the window's own binding of the key does: accepting the
    // override is what delivers the press to the editor at all. What was typed is in the document already
    // (ADR 11313).
    if (watched == textBoxEditor_ && textBoxEditor_ != nullptr
        && (event->type() == QEvent::ShortcutOverride || event->type() == QEvent::KeyPress)
        && static_cast<QKeyEvent*>(event)->key() == Qt::Key_Escape) {
        event->accept();
        if (event->type() == QEvent::KeyPress) {
            QTimer::singleShot(0, this, [this] {
                host_->end_free_text();
                endTextBox();
            });
        }
        return true;
    }
    // A placed text control takes Escape as a text box's editor does, and abandons what was typed into
    // its field; the keyboard then goes back to the page, and the commit the control makes as it
    // loses it finds nothing typed (ADR 2756).
    if (watched->property("quorraControl").isValid()
        && (event->type() == QEvent::ShortcutOverride || event->type() == QEvent::KeyPress)
        && static_cast<QKeyEvent*>(event)->key() == Qt::Key_Escape) {
        event->accept();
        if (event->type() == QEvent::KeyPress && !busy_) {
            const auto index = static_cast<std::size_t>(watched->property("quorraControl").toULongLong());
            {
                Busy guard(busy_);
                host_->cancel_control(index);
                applyUpdates();
            }
            QTimer::singleShot(0, this, [this] {
                if (page_ != nullptr) {
                    page_->setFocus(Qt::OtherFocusReason);
                }
            });
        }
        return true;
    }
    // A control that says nothing of its own when the keyboard leaves it commits its field here:
    // Table 197's /Bl for a focus Qt moved (ADR 1592), which is where a choice whose Table 233
    // bit 27 is clear is committed too. Not for the keyboard going to its own list or its own
    // menu, which comes back.
    if (event->type() == QEvent::FocusOut && watched->property("quorraLeaves").toBool()
        && static_cast<QFocusEvent*>(event)->reason() != Qt::PopupFocusReason) {
        QWidget* left = static_cast<QWidget*>(watched);
        // By parent, because `isAncestorOf` stops at a window and a popup is one.
        const QObject* popup = QApplication::activePopupWidget();
        while (popup != nullptr && popup != left) {
            popup = popup->parent();
        }
        if (popup == nullptr) {
            commitControl(left, false);
        }
    }
    pointerThroughControl(watched, event);
    // A list box or a combo box moves its selection inside its own handling of an arrow, so the
    // press is marked before the control sees it and let go once Qt has finished with it; the
    // selection signal that runs in between says the arrow made it (ADR 1786).
    if (event->type() == QEvent::KeyPress
        && (qobject_cast<QListWidget*>(watched) != nullptr || qobject_cast<QComboBox*>(watched) != nullptr)) {
        const int pressed = static_cast<QKeyEvent*>(event)->key();
        if (pressed == Qt::Key_Up || pressed == Qt::Key_Down) {
            arrowKey_ = true;
            QTimer::singleShot(0, this, [this] { arrowKey_ = false; });
        }
    }
    if (event->type() == QEvent::KeyPress && altChordInAField(watched, static_cast<QKeyEvent*>(event))) {
        keyPressEvent(static_cast<QKeyEvent*>(event));
        return true;
    }
    if (watched == page_ && event->type() == QEvent::KeyPress) {
        auto* key = static_cast<QKeyEvent*>(event);
        const bool tab = key->key() == Qt::Key_Tab || key->key() == Qt::Key_Backtab;
        if (tab && (key->modifiers() & Qt::ControlModifier) == 0) {
            keyPressEvent(key);
            return true;
        }
    }
    return QMainWindow::eventFilter(watched, event);
}

// A letter pressed with Alt is a chord of the window's wherever the keyboard is. Qt's text editors put
// the letter into the text, where they leave the chords of Ctrl to the window. AltGr is another
// modifier, and what it types is typed.
bool MainWindow::altChordInAField(const QObject* watched, const QKeyEvent* event) const
{
    const auto held = event->modifiers() & (Qt::AltModifier | Qt::ControlModifier | Qt::MetaModifier | Qt::GroupSwitchModifier);
    if (held != Qt::AltModifier || event->text().isEmpty() || !event->text().at(0).isPrint()) {
        return false;
    }
    if ((noteBox_ != nullptr && watched == noteBox_->field() && watched != nullptr)
        || (watched == textBoxEditor_ && textBoxEditor_ != nullptr)) {
        return true;
    }
    for (const QObject* at = watched; at != nullptr && at != page_; at = at->parent()) {
        if (at == comments_ || at->property("quorraControl").isValid()) {
            return true;
        }
    }
    return false;
}

void MainWindow::pointerThroughControl(QObject* watched, QEvent* event)
{
    // A control placed over a §12.7 widget accepts the press the page would otherwise have had,
    // and a cursor moving over it is the control's too, so without this a field a person clicks
    // into would raise none of Table 197's events — the ones whose scripts a form runs there. The
    // primary button only, and a move only with no button down: a drag inside a line edit selects
    // its text, which is not the page's selection.
    unsigned char action = 0;
    QPointF at;
    switch (event->type()) {
    case QEvent::Enter:
        at = static_cast<QEnterEvent*>(event)->position();
        break;
    case QEvent::MouseMove:
    case QEvent::MouseButtonPress:
    case QEvent::MouseButtonRelease: {
        auto* mouse = static_cast<QMouseEvent*>(event);
        if (event->type() == QEvent::MouseMove) {
            if (mouse->buttons() != Qt::NoButton) {
                return;
            }
        } else if (mouse->button() != Qt::LeftButton) {
            return;
        } else {
            action = event->type() == QEvent::MouseButtonPress ? 1 : 3;
        }
        at = mouse->position();
        break;
    }
    default:
        return;
    }
    auto* widget = qobject_cast<QWidget*>(watched);
    if (widget == nullptr || page_ == nullptr || busy_ || !page_->isAncestorOf(widget)) {
        return;
    }
    QWidget* control = widget;
    while (control != nullptr && control != page_
           && std::find(controls_.begin(), controls_.end(), control) == controls_.end()) {
        control = control->parentWidget();
    }
    if (control == nullptr || control == page_) {
        return;
    }
    const QPointF onPage = widget->mapTo(page_, at);
    const qreal scale = page_->devicePixelRatioF();
    Busy guard(busy_);
    keys();
    const auto index = static_cast<std::size_t>(
        std::distance(controls_.begin(), std::find(controls_.begin(), controls_.end(), control)));
    const bool within = control->rect().contains(control->mapFromGlobal(widget->mapToGlobal(at)).toPoint());
    host_->pointer_on_control(index, static_cast<float>(onPage.x() * scale),
                              static_cast<float>(onPage.y() * scale), action, within);
    applyUpdates();
}

void MainWindow::syncDocuments()
{
    const rust::Vec<rust::String> labels = host_->documents();
    const int wanted = static_cast<int>(labels.size());
    if (wanted == 0) {
        return;
    }
    // The signal is this window's own bookkeeping from here on, not a person choosing a tab.
    Busy guard(busy_);
    while (documents_->count() < wanted) {
        documents_->addTab(newDocumentPage(nullptr), QString());
    }
    const int focused = std::min(static_cast<int>(host_->focused_document()), wanted - 1);
    // The view moves *before* any page is destroyed, because a page destroyed while holding it
    // would take the splitter — and with it the panels and the page area — down with it.
    if (auto* layout = qobject_cast<QVBoxLayout*>(documents_->widget(focused)->layout())) {
        if (split_->parentWidget() != documents_->widget(focused)) {
            layout->addWidget(split_);
        }
    }
    while (documents_->count() > wanted) {
        QWidget* spare = documents_->widget(documents_->count() - 1);
        documents_->removeTab(documents_->count() - 1);
        delete spare;
    }
    for (int index = 0; index < wanted; ++index) {
        documents_->setTabText(index, text(labels[static_cast<std::size_t>(index)]));
    }
    documents_->setCurrentIndex(focused);
    pumpFaces();
    // Table 29's FullScreen shows "no menu bar, window controls, or any other window visible",
    // and a tab bar holding the keyboard would turn the arrows that turn a presented page into a
    // change of document (ADR 1303).
    documents_->tabBar()->setVisible(wanted > 1 && !host_->chrome().full_screen);
}

void MainWindow::applyUpdates()
{
    // The last document was closed, so the window goes with it. Checked first, because everything
    // below asks the host about a document that is no longer there. ADR 1264.
    if (host_->closing_the_window()) {
        close();
        return;
    }
    const QtUpdate update = host_->take_update();
    if (comments_ != nullptr) {
        comments_->lookSoon();
    }
    if (finds_ != nullptr) {
        finds_->lookSoon();
    }
    if (update.panels != 0) {
        rebuildPanels(update.panels);
    }
    stepsSoon();
    // Taken whichever is done: a control that all of them are rebuilt with is not made again too.
    const rust::Vec<std::uint32_t> again = host_->controls_made_again();
    if (update.controls) {
        rebuildControls();
    } else if (!again.empty()) {
        makeControlsAgain(again);
    }
    if (update.frame) {
        showFrame();
        placeControls();
    }
    if (update.chrome) {
        QVector<QtQuad> selection;
        for (const QtQuad& quad : host_->selection()) {
            selection.push_back(quad);
        }
        QVector<QtQuad> matches;
        for (const QtQuad& quad : host_->matches()) {
            matches.push_back(quad);
        }
        QVector<QtQuad> highlights;
        for (const QtQuad& quad : host_->highlights()) {
            highlights.push_back(quad);
        }
        QVector<QtQuad> focus;
        for (const QtQuad& quad : host_->focus()) {
            focus.push_back(quad);
        }
        // ISO 32000-2 12.9's traced path, as flat x, y pairs.
        QVector<QPointF> measuring;
        const rust::Vec<float> traced = host_->measuring();
        for (std::size_t index = 0; index + 1 < traced.size(); index += 2) {
            measuring.push_back(QPointF(static_cast<qreal>(traced[index]),
                                        static_cast<qreal>(traced[index + 1])));
        }
        QVector<QtQuad> held;
        for (const QtQuad& quad : host_->held()) {
            held.push_back(quad);
        }
        page_->chrome()->setShapes(std::move(selection), std::move(matches), std::move(highlights),
                                   std::move(focus), std::move(measuring), std::move(held),
                                   page_->devicePixelRatioF());
        showTheStrip();
    }
    if (update.documents) {
        syncDocuments();
    }
    if (update.note_box) {
        placeNoteBox();
    }
    if (update.marked != 0) {
        placeMarkedBar(update.marked);
    }
    if (update.popups) {
        rebuildPopups();
    }
    if (update.tools) {
        showTools();
    }
    if (update.cursor) {
        // ISO 32000-2 12.5.6.5's activation region, then the page's text. The standard states no
        // cursor at all, so this is a convention rather than a requirement — and it is the
        // convention all three hosts keep (ADR 2856).
        // Over both stands the tool in the hand, whose press the page gets (ADR 10752).
        const unsigned char aim = host_->tools_look().aim;
        page_->setCursor(aim == 1               ? Qt::CrossCursor
                         : aim == 2             ? Qt::OpenHandCursor
                         : host_->over_link()   ? Qt::PointingHandCursor
                         : host_->over_text()   ? Qt::IBeamCursor
                                                : Qt::ArrowCursor);
    }
    if (update.title) {
        setWindowTitle(text(host_->title()));
    }
    if (update.status) {
        status_->setText(text(host_->status()));
        // A QLabel in a status bar is clipped by the window rather than elided, so the tail of a
        // long sentence is off the end of it — and the longest sentence this window says is the
        // refusal whose tail names the way out. The same tooltip `viewer-gtk` sets, for the same
        // reason and found on the same screenshot.
        status_->setToolTip(plainTip(text(host_->status())));
    }
    // Asked on every update rather than flagged, because it is one integer and the bar has to go
    // the moment the document is taken in, whatever update that happened inside.
    const int permille = host_->loading_permille();
    loading_->setVisible(permille >= 0);
    // Nothing of the page has been read yet, and how long that lasts is not known: an empty bar that
    // stands still looks like a window that has stopped, and Qt's bar without a range moves.
    const int range = permille == 0 ? 0 : 1000;
    if (loading_->maximum() != range) {
        loading_->setRange(0, range);
    }
    if (permille > 0 && loading_->value() != permille) {
        loading_->setValue(permille);
    }
    if (host_->messages_moved()) {
        showTheMessage();
    }
    placeTheLine();
    pumpSearch();
    pumpPresentation();
    pumpAccessibility();
    pumpDrawing();
    if (update.window) {
        applyChrome();
    }
    if (update.changes) {
        enterTheChanges();
    }
    if (update.placement) {
        placeWindow();
    }
    if (update.list_opens >= 0 && static_cast<std::size_t>(update.list_opens) < controls_.size()) {
        // Queued, so that the press that asked for the list unwinds before the list's own event
        // loop starts (ADR 2791).
        QPointer<QWidget> control = controls_[static_cast<std::size_t>(update.list_opens)];
        QTimer::singleShot(0, this, [control] {
            if (auto* drop = dynamic_cast<DropDown*>(control.data())) {
                drop->showGranted();
            }
        });
    }
    if (update.beep) {
        // A document's script asked for a sound, `app.beep` (ADR 1702): Qt has one, and plays it
        // for whichever of the reference's five was asked for.
        QApplication::beep();
    }
    if (update.clipboard) {
        // ISO 32000-2 §14.8.2.5's text leaving the program (ADR 0519). `QGuiApplication` owns the
        // clipboard and hands out a pointer it keeps, so there is nothing here to create, to store
        // or to delete — and nothing on the launch path, which is what `CLAUDE.md`'s second
        // principle asks of a surface page one does not need.
        //
        // **Which of the two content orders these characters are in was decided on the Rust
        // side**, by the function all three hosts share, because that is a reading of the standard
        // rather than a fact about Qt.
        QGuiApplication::clipboard()->setText(text(host_->take_clipboard()));
    }
    if (update.find_bar) {
        // `f` and `/`, which mean the find bar in all three hosts since ADR 0526. The key
        // reaches Rust and comes back as a flag for `clipboard`'s reason: a `QToolBar` is a Qt
        // object and Rust never calls one.
        find_->show();
        needle_->setFocus();
        needle_->selectAll();
    }
    if (update.notices) {
        showNotices();
    }
    if (update.said) {
        showWhatWasSaid();
    }
    if (update.print_dialogue) {
        // Queued for `update.password`'s reason below: `QPrintDialog::exec` runs a nested event
        // loop, and so does the job's own painting on some backends. This lets the handler that
        // received the key unwind first.
        QTimer::singleShot(0, this, [this] { runThePrintDialogue(); });
    }
    if (update.archive_dialogue) {
        // Queued for `update.password`'s reason below: the dialogue runs a nested event loop.
        QTimer::singleShot(0, this, [this] { chooseAnArchive(); });
    }
    if (update.question) {
        // Queued for `update.password`'s reason one line down: a modal dialogue runs a nested
        // event loop and starting one while the host is held is exactly the nesting `busy_`
        // refuses.
        QTimer::singleShot(0, this, [this] { askAQuestion(); });
    }
    if (update.script_question) {
        // Queued for `update.question`'s reason one line up (ADR 1628).
        QTimer::singleShot(0, this, [this] { askForAScript(); });
    }
    if (update.menu) {
        QTimer::singleShot(0, this, [this] { openSettings(true, 0); });
    }
    if (update.password) {
        // Queued rather than called: `QDialog::exec` runs a nested event loop, and starting one
        // from inside a handler that is holding the host would be exactly the nesting `busy_`
        // exists to refuse. This lets the current handler unwind first.
        QTimer::singleShot(0, this, [this] { askForAPassword(); });
    }
    if (update.choose_document) {
        // Queued for `update.password`'s reason: the dialogue runs a nested event loop.
        QTimer::singleShot(0, this, [this] { chooseADocument(); });
    }
    if (update.files != 0) {
        const unsigned char files = update.files;
        QTimer::singleShot(0, this, [this, files] { chooseFiles(files); });
    }
    placeTextBox();
    if (update.copy) {
        QTimer::singleShot(0, this, [this] { chooseACopy(); });
    }
    if (update.list) {
        QTimer::singleShot(0, this, [this] { askAList(); });
    }
    if (update.free_text) {
        QTimer::singleShot(0, this, [this] { editFreeText(); });
    }
    if (update.smaller) {
        QTimer::singleShot(0, this, [this] { showTheSmaller(); });
    }
    if (update.settings) {
        QTimer::singleShot(0, this, [this] { openSettings(false, 0); });
    }
    if (update.settings_moved && settings_ != nullptr) {
        QTimer::singleShot(0, settings_, [dialog = settings_.data()] { dialog->showAgain(); });
    }
    if (update.hears_settings) {
        watchTheSettings();
    }
    if (update.type_a_page) {
        // Once the tools are shown again, where they were hidden.
        earlyKeys_ = std::make_unique<EarlyKeys>(this);
        QTimer::singleShot(0, this, [this] { typeAPage(); });
    }
    if (update.find_command) {
        earlyKeys_ = std::make_unique<EarlyKeys>(this);
        QTimer::singleShot(0, this, [this] { findACommand(); });
    }
    if (update.fresh_copy) {
        QTimer::singleShot(0, this, [this] { offerFreshCopy(); });
    }
    if (update.typing_language) {
        QTimer::singleShot(0, this, [this] { askTypingLanguage(); });
    }
    // Read last and apart from the update, because the first frame's `painted` above is what
    // raises it and that happens after the update was taken (ADR 1275).
    if (host_->arrival_due()) {
        QTimer::singleShot(0, this, [this] { arrive(); });
    }
}

void MainWindow::chooseADocument()
{
    if (busy_) {
        return;
    }
    const QString chosen = QFileDialog::getOpenFileName(
        this, QStringLiteral("Open a document beside this one"), text(host_->chooser_directory()),
        QStringLiteral("PDF documents (*.pdf *.PDF);;All files (*)"));
    // A person who dismissed the chooser has asked for nothing.
    if (chosen.isEmpty()) {
        return;
    }
    Busy guard(busy_);
    const QByteArray utf8 = chosen.toUtf8();
    host_->open_chosen(rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size())));
    applyUpdates();
}

void MainWindow::chooseFiles(unsigned char files)
{
    if (busy_) {
        return;
    }
    const QString title = text(host_->files_title(files));
    if (files == 3) {
        QStringList names;
        for (const rust::String& name : host_->detach_names()) {
            names << text(name);
        }
        bool chose = false;
        const QString name = QInputDialog::getItem(this, title, QStringLiteral("The file to remove:"),
                                                   names, 0, false, &chose);
        if (!chose || name.isEmpty()) {
            return;
        }
        Busy guard(busy_);
        const QByteArray utf8 = name.toUtf8();
        host_->detach_chosen(rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size())));
        applyUpdates();
        return;
    }
    const QString chosen = QFileDialog::getOpenFileName(this, title, text(host_->chooser_directory()),
                                                        QStringLiteral("All files (*)"));
    // A person who dismissed the chooser has asked for nothing.
    if (chosen.isEmpty()) {
        return;
    }
    Busy guard(busy_);
    const QByteArray utf8 = chosen.toUtf8();
    host_->attach_chosen(rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size())), files == 2);
    applyUpdates();
}

void MainWindow::chooseACopy()
{
    if (busy_) {
        return;
    }
    const QString chosen = QFileDialog::getSaveFileName(
        this, text(host_->copy_title()), text(host_->copy_start()),
        QStringLiteral("PDF documents (*.pdf *.PDF);;All files (*)"));
    // An empty answer is a dialogue dismissed, which the host forgets the question for.
    Busy guard(busy_);
    const QByteArray utf8 = chosen.toUtf8();
    host_->copy_chosen(rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size())));
    applyUpdates();
}

void MainWindow::askAList()
{
    if (busy_) {
        return;
    }
    QDialog dialog(this);
    dialog.setWindowTitle(text(host_->list_title()));
    dialog.setModal(true);
    auto* column = new QVBoxLayout(&dialog);
    for (const rust::String& words : host_->list_about()) {
        auto* about = plainLabel(text(words), &dialog);
        about->setWordWrap(true);
        column->addWidget(about);
    }
    const rust::Vec<rust::String> names = host_->list_rows();
    const rust::Vec<rust::String> sentences = host_->list_sentences();
    const rust::Vec<std::uint8_t> roles = host_->list_roles();
    const auto sentence = [&sentences](std::size_t row) {
        return row < sentences.size() ? text(sentences[row]) : QString();
    };
    // `list_roles`' numbers.
    constexpr std::uint8_t kChoice = 0;
    constexpr std::uint8_t kPassword = 2;
    constexpr std::uint8_t kShows = 3;
    constexpr std::uint8_t kMore = 4;
    constexpr std::uint8_t kGone = 5;
    constexpr std::uint8_t kFurther = 16;
    constexpr std::uint8_t kTicked = 32;
    QList<QCheckBox*> ticks;
    QList<QLineEdit*> lines;
    QListWidget* rows = nullptr;
    QCheckBox* shows = nullptr;
    QToolButton* more = nullptr;
    // Many rows scroll, with the sentences over them and the buttons under them in sight.
    constexpr std::size_t kMany = 10;
    QWidget* on = &dialog;
    QVBoxLayout* rowsColumn = column;
    const bool isAChoice =
        !roles.empty() && ((roles[0] & ~kFurther) == kChoice || (roles[0] & ~kFurther) == kGone);
    if (names.size() > kMany && !isAChoice) {
        auto* area = new QScrollArea(&dialog);
        area->setWidgetResizable(true);
        area->setFrameShape(QFrame::NoFrame);
        area->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
        // Its rows take the keyboard, and it scrolls to them.
        area->setFocusPolicy(Qt::NoFocus);
        constexpr int kTallest = 360;
        area->setMinimumHeight(qMin(kTallest, height() / 2));
        on = new QWidget(area);
        rowsColumn = new QVBoxLayout(on);
        rowsColumn->setContentsMargins(0, 0, 0, 0);
        area->setWidget(on);
        column->addWidget(area, 1);
    }
    // The rows that `more` brings into sight, in a widget of their own.
    auto* further = new QWidget(on);
    auto* furtherColumn = new QVBoxLayout(further);
    furtherColumn->setContentsMargins(0, 0, 0, 0);
    further->hide();
    for (std::size_t row = 0; row < names.size() && row < roles.size(); ++row) {
        const bool isFurther = (roles[row] & kFurther) != 0;
        QWidget* parent = isFurther ? further : on;
        QVBoxLayout* into = isFurther ? furtherColumn : rowsColumn;
        const auto role = static_cast<std::uint8_t>(roles[row] & ~(kFurther | kTicked));
        const QString below = sentence(row);
        int indent = 0;
        if (role == kChoice || role == kGone) {
            if (rows == nullptr) {
                rows = new QListWidget(&dialog);
                rows->setWordWrap(true);
                rows->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
                column->addWidget(rows, 1);
            }
            rows->addItem(text(names[row]) + QStringLiteral("\n") + below);
            if (role == kGone) {
                // Fainter and not disabled: it can still be chosen for the other button.
                rows->item(rows->count() - 1)
                    ->setForeground(palette().brush(QPalette::Disabled, QPalette::Text));
            }
            continue;
        }
        if (role == kMore) {
            more = new QToolButton(parent);
            more->setText(text(names[row]));
            more->setCheckable(true);
            more->setAutoRaise(true);
            more->setToolButtonStyle(Qt::ToolButtonTextBesideIcon);
            more->setArrowType(Qt::RightArrow);
            // A tool button takes no Tab by itself, and this one is on the way to what it hides.
            more->setFocusPolicy(Qt::StrongFocus);
            into->addWidget(more);
            into->addWidget(further);
            continue;
        }
        if (role == kPassword) {
            auto* name = plainLabel(text(names[row]), parent);
            auto* line = new QLineEdit(parent);
            line->setEchoMode(QLineEdit::Password);
            line->setInputMethodHints(Qt::ImhHiddenText | Qt::ImhNoPredictiveText |
                                      Qt::ImhNoAutoUppercase | Qt::ImhSensitiveData);
            line->setAccessibleName(text(names[row]));
            line->setAccessibleDescription(below);
            name->setBuddy(line);
            into->addWidget(name);
            into->addWidget(line);
            lines.append(line);
        } else {
            // An ampersand in a name is an ampersand, and not the mark of a key.
            auto* tick = new QCheckBox(text(names[row]).replace(QLatin1Char('&'), QLatin1String("&&")), parent);
            tick->setAccessibleDescription(below);
            tick->setChecked((roles[row] & kTicked) != 0);
            into->addWidget(tick);
            if (role == kShows) {
                shows = tick;
            } else {
                QFont bold = tick->font();
                bold.setBold(true);
                tick->setFont(bold);
                ticks.append(tick);
            }
            // Under the words of the tick, and not under its box.
            const QStyle* style = dialog.style();
            indent = style->pixelMetric(QStyle::PM_IndicatorWidth) +
                     style->pixelMetric(QStyle::PM_CheckBoxLabelSpacing);
        }
        if (!below.isEmpty()) {
            auto* words = plainLabel(below, parent);
            words->setWordWrap(true);
            words->setIndent(indent);
            into->addWidget(words);
        }
    }
    if (rows != nullptr) {
        rows->setCurrentRow(0);
    }
    auto* says = plainLabel(QString(), &dialog);
    says->setWordWrap(true);
    says->setVisible(!lines.isEmpty() || host_->list_says_something());
    column->addWidget(says);
    auto* buttons = new QDialogButtonBox(&dialog);
    QPushButton* go = buttons->addButton(text(host_->list_go()), QDialogButtonBox::AcceptRole);
    bool other = false;
    if (const QString says = text(host_->list_other()); !says.isEmpty()) {
        auto* second = buttons->addButton(says, QDialogButtonBox::ActionRole);
        connect(second, &QPushButton::clicked, &dialog, [&other, &dialog] {
            other = true;
            dialog.accept();
        });
    }
    buttons->addButton(QDialogButtonBox::Cancel);
    go->setDefault(true);
    connect(buttons, &QDialogButtonBox::accepted, &dialog, &QDialog::accept);
    connect(buttons, &QDialogButtonBox::rejected, &dialog, &QDialog::reject);
    if (rows != nullptr) {
        connect(rows, &QListWidget::itemActivated, go, &QPushButton::click);
        connect(rows, &QListWidget::currentRowChanged, &dialog, [this, go](int row) {
            host_->list_on(row);
            go->setEnabled(host_->list_good());
        });
    }
    column->addWidget(buttons);
    // A window narrower than this has the dialogue narrower too.
    constexpr int kNarrowest = 280;
    constexpr int kWide = 520;
    const int wide = qBound(kNarrowest, width(), kWide);
    const auto fit = [&dialog, column](int across) {
        column->activate();
        dialog.resize(across, column->hasHeightForWidth() ? column->totalHeightForWidth(across)
                                                          : dialog.sizeHint().height());
    };
    // What stands in the dialogue, told at every key: the sentence under the rows is about it.
    const auto tell = [this, &ticks, &lines, says, go] {
        std::vector<std::uint8_t> ticked;
        for (const QCheckBox* tick : std::as_const(ticks)) {
            ticked.push_back(tick->isChecked() ? 1 : 0);
        }
        QByteArray typed;
        for (qsizetype line = 0; line < lines.size(); ++line) {
            if (line > 0) {
                typed.append('\n');
            }
            QByteArray one = lines[line]->text().toUtf8();
            typed.append(one);
            one.fill('\0');
        }
        host_->list_typed(rust::Slice<const std::uint8_t>(ticked.data(), ticked.size()),
                          rust::Str(typed.constData(), static_cast<std::size_t>(typed.size())));
        typed.fill('\0');
        says->setText(text(host_->list_says()));
        go->setEnabled(host_->list_good());
    };
    for (QLineEdit* line : std::as_const(lines)) {
        connect(line, &QLineEdit::textChanged, &dialog, [&tell, &fit, &dialog] {
            tell();
            fit(dialog.width());
        });
    }
    for (QCheckBox* tick : std::as_const(ticks)) {
        connect(tick, &QCheckBox::toggled, &dialog, tell);
    }
    if (shows != nullptr) {
        connect(shows, &QCheckBox::toggled, &dialog, [&lines](bool shown) {
            for (QLineEdit* line : std::as_const(lines)) {
                line->setEchoMode(shown ? QLineEdit::Normal : QLineEdit::Password);
            }
        });
    }
    if (more != nullptr) {
        connect(more, &QToolButton::toggled, &dialog, [further, more, &fit, &dialog](bool open) {
            further->setVisible(open);
            more->setArrowType(open ? Qt::DownArrow : Qt::RightArrow);
            fit(dialog.width());
        });
    }
    tell();
    fit(wide);
    if (rows != nullptr) {
        rows->setFocus();
    } else if (!lines.isEmpty()) {
        lines.first()->setFocus();
    } else if (!ticks.isEmpty()) {
        ticks.first()->setFocus();
    }
    const PressedAt only(dialog);
    const bool answered = dialog.exec() == QDialog::Accepted;
    const int row = rows != nullptr ? rows->currentRow() : 0;
    // `askForAPassword`'s reason: what the widgets keep is emptied as far as a host can reach it.
    for (QLineEdit* line : std::as_const(lines)) {
        const QSignalBlocker untold(line);
        line->clear();
    }
    // The second button's files, chosen once the dialogue has gone; none is an answer too.
    QStringList files;
    if (const QString title = text(host_->list_files_title()); answered && other && !title.isEmpty()) {
        files = QFileDialog::getOpenFileNames(
            this, title, text(host_->chooser_directory()),
            QStringLiteral("Certificates (%1);;All files (*)").arg(text(host_->list_files_shown())));
    }
    Busy guard(busy_);
    for (const QString& file : std::as_const(files)) {
        const QByteArray utf8 = file.toUtf8();
        host_->list_file(rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size())));
    }
    host_->list_answer(answered ? row : -1, other);
    applyUpdates();
}

void MainWindow::showTheSmaller()
{
    if (busy_) {
        // A call is running whose end shows it: what is asked for here is what holds then.
        QTimer::singleShot(0, this, [this] { showTheSmaller(); });
        return;
    }
    const QtSmaller now = [this] {
        Busy guard(busy_);
        return host_->smaller();
    }();
    if (!now.up) {
        if (smaller_ != nullptr) {
            smaller_->goes();
        }
        return;
    }
    if (smaller_ != nullptr) {
        smaller_->show(now);
        return;
    }
    const auto asks = [this](auto call) {
        return [this, call](auto... what) {
            {
                Busy guard(busy_);
                call(*host_, what...);
            }
            applyUpdates();
        };
    };
    SmallerAsks done;
    done.pressed = asks([](Host& host, std::uint32_t id) { host.smaller_pressed(id); });
    done.typed = asks([](Host& host, std::uint32_t id, const QString& typed) {
        const QByteArray utf8 = typed.toUtf8();
        host.smaller_typed(id, rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size())));
    });
    done.stopped = asks([](Host& host) { host.smaller_stopped(); });
    done.closed = asks([](Host& host) { host.smaller_closed(); });
    done.on = asks([](Host& host) { host.smaller_goes(); });
    auto* dialog = new SmallerDialog(this, std::move(done), now);
    dialog->setAttribute(Qt::WA_DeleteOnClose);
    dialog->setWindowModality(Qt::WindowModal);
    smaller_ = dialog;
    dialog->open();
}

void MainWindow::openSettings(bool document, std::size_t page)
{
    if (busy_) {
        return;
    }
    if (!document && settings_ != nullptr) {
        settings_->turnTo(page);
        settings_->raise();
        settings_->activateWindow();
        return;
    }
    {
        Busy guard(busy_);
        host_->settings_go_up(document);
    }
    SettingsAsks asks;
    asks.now = [this, document] {
        Busy guard(busy_);
        return host_->settings_dialogue(document);
    };
    asks.done = [this, document](std::size_t at, std::size_t row, std::size_t word, const QString& written) {
        const QByteArray utf8 = written.toUtf8();
        Busy guard(busy_);
        const QString refused = text(host_->setting_done(
            document, at, row, word,
            rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size()))));
        applyUpdates();
        return refused;
    };
    asks.back = [this, document](std::size_t at) {
        Busy guard(busy_);
        host_->settings_as_delivered(document, at);
        applyUpdates();
    };
    asks.leads = [this](std::size_t at) {
        QTimer::singleShot(0, this, [this, at] { openSettings(false, at); });
    };
    asks.say = [this](const QString& said) {
        const QByteArray utf8 = said.toUtf8();
        Busy guard(busy_);
        host_->settings_say(rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size())));
        applyUpdates();
    };
    auto* dialog = new SettingsDialog(this, std::move(asks), page);
    dialog->setAttribute(Qt::WA_DeleteOnClose);
    if (document) {
        // The levels of one document are asked for over that document.
        dialog->setWindowModality(Qt::WindowModal);
    } else {
        settings_ = dialog;
    }
    dialog->show();
}

void MainWindow::watchTheSettings()
{
    if (watch_ != nullptr) {
        return;
    }
    const QString folder = text(host_->settings_folder());
    if (folder.isEmpty()) {
        return;
    }
    watch_ = new QFileSystemWatcher(this);
    // Where nobody has changed a setting yet there is no folder, and the one it will stand in is
    // watched instead.
    const auto listen = [this, folder] {
        if (!watch_->addPath(folder) && !watch_->directories().contains(folder)) {
            watch_->addPath(QFileInfo(folder).path());
        }
    };
    listen();
    connect(watch_, &QFileSystemWatcher::directoryChanged, this, [this, listen] {
        listen();
        hearTheSettings();
    });
}

void MainWindow::hearTheSettings()
{
    if (busy_) {
        // Inside a turn of the window's own: a moment later.
        QTimer::singleShot(20, this, [this] { hearTheSettings(); });
        return;
    }
    Busy guard(busy_);
    host_->settings_folder_changed();
    applyUpdates();
}

void MainWindow::askTypingLanguage()
{
    // ADR 5125: the first save that would state the language the person types in is held until
    // this is answered. State it (the default, which Enter presses) sends the entry's text, State
    // none the empty text; Escape and the close button withdraw the question, and the save is not
    // made. A dialogue already up cannot hold a second, so the question is withdrawn and the next
    // save asks it again.
    if (busy_) {
        host_->typing_language_withdrawn();
        applyUpdates();
        return;
    }
    const QStringList words = text(host_->typing_question_words()).split(QLatin1Char('\n'));
    if (words.size() != 4) {
        return;
    }
    QDialog dialog(this);
    dialog.setWindowTitle(words[0]);
    auto* form = new QFormLayout(&dialog);
    auto* asked = plainLabel(words[1], &dialog);
    asked->setWordWrap(true);
    auto* entry = new QLineEdit(text(host_->typing_offered()), &dialog);
    // The label's buddy is the entry, so a screen reader names the entry by the question.
    form->addRow(asked);
    form->addRow(entry);
    asked->setBuddy(entry);
    const QString refused = text(host_->typing_refused());
    if (!refused.isEmpty()) {
        auto* why = plainLabel(refused, &dialog);
        why->setWordWrap(true);
        form->addRow(why);
    }
    auto* buttons = new QDialogButtonBox(&dialog);
    auto* stateIt = buttons->addButton(words[2], QDialogButtonBox::AcceptRole);
    auto* stateNone = buttons->addButton(words[3], QDialogButtonBox::RejectRole);
    form->addRow(buttons);
    // 1 states the entry's tag, 2 states none; `reject` is the close button and Escape.
    QObject::connect(stateIt, &QPushButton::clicked, &dialog, [&dialog]() { dialog.done(1); });
    QObject::connect(stateNone, &QPushButton::clicked, &dialog, [&dialog]() { dialog.done(2); });
    stateIt->setDefault(true);
    entry->setFocus();
    const PressedAt only(dialog);
    const int chosen = dialog.exec();
    Busy guard(busy_);
    if (chosen == 1 || chosen == 2) {
        const QByteArray answer = chosen == 1 ? entry->text().toUtf8() : QByteArray();
        host_->typing_language_answered(
            rust::Str(answer.constData(), static_cast<std::size_t>(answer.size())));
    } else {
        host_->typing_language_withdrawn();
    }
    applyUpdates();
}

void MainWindow::offerFreshCopy()
{
    if (busy_) {
        return;
    }
    // ADRs 4219 and 4331: the refusal and both copies. The copy under the document's own
    // handler is the default button, so one press writes it, and its label names the document's
    // cipher; the copy at revision 6 is enabled once its four entries pass the host's check, whose
    // reason shows beneath them. Cancel, Escape and the close button leave the document unsaved
    // and its edits in the window.
    QDialog dialog(this);
    dialog.setWindowTitle(QStringLiteral("This file cannot take an update"));
    auto* form = new QFormLayout(&dialog);
    auto* words = plainLabel(text(host_->fresh_copy_question()), &dialog);
    words->setWordWrap(true);
    form->addRow(words);
    auto* carried = new QPushButton(text(host_->fresh_copy_carried_label()), &dialog);
    form->addRow(carried);
    auto password = [&dialog]() {
        auto* entry = new QLineEdit(&dialog);
        entry->setEchoMode(QLineEdit::Password);
        return entry;
    };
    QLineEdit* user = password();
    QLineEdit* userAgain = password();
    QLineEdit* owner = password();
    QLineEdit* ownerAgain = password();
    // The labels' buddies are the entries, so a screen reader names each entry by its label.
    form->addRow(QStringLiteral("User password:"), user);
    form->addRow(QStringLiteral("User password again:"), userAgain);
    form->addRow(QStringLiteral("Owner password:"), owner);
    form->addRow(QStringLiteral("Owner password again:"), ownerAgain);
    auto* whyNot = plainLabel(QString(), &dialog);
    form->addRow(whyNot);
    auto* revision6 = new QPushButton(text(host_->fresh_copy_revision6_label()), &dialog);
    form->addRow(revision6);
    auto* buttons = new QDialogButtonBox(QDialogButtonBox::Cancel, &dialog);
    form->addRow(buttons);
    auto refusal = [this, user, userAgain, owner, ownerAgain]() {
        const QByteArray u = user->text().toUtf8();
        const QByteArray ua = userAgain->text().toUtf8();
        const QByteArray o = owner->text().toUtf8();
        const QByteArray oa = ownerAgain->text().toUtf8();
        return text(host_->fresh_copy_revision6_refusal(
            rust::Str(u.constData(), static_cast<std::size_t>(u.size())),
            rust::Str(ua.constData(), static_cast<std::size_t>(ua.size())),
            rust::Str(o.constData(), static_cast<std::size_t>(o.size())),
            rust::Str(oa.constData(), static_cast<std::size_t>(oa.size()))));
    };
    auto recheck = [refusal, whyNot, revision6]() {
        const QString why = refusal();
        whyNot->setText(why);
        revision6->setEnabled(why.isEmpty());
    };
    recheck();
    for (QLineEdit* entry : {user, userAgain, owner, ownerAgain}) {
        QObject::connect(entry, &QLineEdit::textChanged, &dialog, recheck);
    }
    // 1 is the copy under the document's own handler, 2 the copy at revision 6.
    QObject::connect(carried, &QPushButton::clicked, &dialog, [&dialog]() { dialog.done(1); });
    QObject::connect(revision6, &QPushButton::clicked, &dialog, [&dialog]() { dialog.done(2); });
    QObject::connect(buttons, &QDialogButtonBox::rejected, &dialog, &QDialog::reject);
    carried->setDefault(true);
    carried->setFocus();
    const PressedAt only(dialog);
    const int chosen = dialog.exec();
    if (chosen == 1) {
        Busy guard(busy_);
        host_->fresh_copy_accepted();
        applyUpdates();
    } else if (chosen == 2 && refusal().isEmpty()) {
        Busy guard(busy_);
        const QByteArray u = user->text().toUtf8();
        const QByteArray o = owner->text().toUtf8();
        for (QLineEdit* entry : {user, userAgain, owner, ownerAgain}) {
            entry->clear();
        }
        host_->fresh_copy_revision6_accepted(
            rust::Str(u.constData(), static_cast<std::size_t>(u.size())),
            rust::Str(o.constData(), static_cast<std::size_t>(o.size())));
        applyUpdates();
    }
}

// The least the text box's editor is, in logical pixels: a box on a page seen small is smaller than one
// line of this window's letters, and a person has to read what they type.
constexpr int kLeastTextBoxWidth = 160;
constexpr int kLeastTextBoxHeight = 48;

void MainWindow::editFreeText()
{
    endTextBox();
    const QtTextBox box = host_->free_text();
    if (!box.stands) {
        return;
    }
    auto* editor = new QPlainTextEdit(page_);
    editor->setAccessibleName(QStringLiteral("What the text box on the page says"));
    // Before the handler is connected, so that putting the text in sends no edit.
    editor->setPlainText(text(box.text));
    editor->moveCursor(QTextCursor::End);
    textBoxEditor_ = editor;
    connect(editor, &QPlainTextEdit::textChanged, this, [this, editor] {
        if (busy_) {
            return;
        }
        Busy guard(busy_);
        const QByteArray utf8 = typedIn(editor).toUtf8();
        host_->set_free_text(rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size())));
        applyUpdates();
    });
    // Escape is read off the editor's own key presses (`eventFilter`), since the window binds the
    // key for itself.
    editor->installEventFilter(this);
    placeTextBox();
    editor->show();
    editor->setFocus(Qt::MouseFocusReason);
}

// The editor in the page's paper and the box's ink, whatever the window's own colours are, with marked
// words that are seen on it. Every group alike: a box looks the same while another window is in front.
static void dressTextBox(QPlainTextEdit& editor, const QtTextBox& box)
{
    const QColor paper = QColor::fromRgb(box.paper);
    QPalette colours = editor.palette();
    for (const QPalette::ColorGroup group : {QPalette::Active, QPalette::Inactive, QPalette::Disabled}) {
        colours.setColor(group, QPalette::Base, paper);
        colours.setColor(group, QPalette::Text, QColor::fromRgb(box.ink));
        colours.setColor(group, QPalette::Highlight, QColor::fromRgb(box.mark));
        colours.setColor(group, QPalette::HighlightedText, paper);
    }
    if (editor.palette() != colours) {
        editor.setPalette(colours);
    }
}

void MainWindow::placeTextBox()
{
    if (textBoxEditor_ == nullptr) {
        return;
    }
    const QtTextBox box = host_->free_text();
    if (!box.stands) {
        endTextBox();
        return;
    }
    const qreal scale = page_->devicePixelRatioF() > 0.0 ? page_->devicePixelRatioF() : 1.0;
    textBoxEditor_->setGeometry(qRound(box.x / scale), qRound(box.y / scale),
                                std::max(qRound(box.width / scale), kLeastTextBoxWidth),
                                std::max(qRound(box.height / scale), kLeastTextBoxHeight));
    if (box.dressed) {
        dressTextBox(*textBoxEditor_, box);
    }
    const QString says = asPlainText(text(box.text));
    if (box.says && typedIn(textBoxEditor_) != says) {
        // An undo, a redo or a refusal: shown, and no change to send.
        const QSignalBlocker quiet(textBoxEditor_);
        const int caret = textBoxEditor_->textCursor().position();
        textBoxEditor_->setPlainText(says);
        QTextCursor put = textBoxEditor_->textCursor();
        put.movePosition(QTextCursor::End);
        put.setPosition(std::min(caret, put.position()));
        textBoxEditor_->setTextCursor(put);
    }
}

void MainWindow::endTextBox()
{
    if (textBoxEditor_ == nullptr) {
        return;
    }
    // Hidden first, since it is deleted only once its own key press has returned.
    textBoxEditor_->hide();
    textBoxEditor_->deleteLater();
    textBoxEditor_ = nullptr;
    page_->setFocus(Qt::OtherFocusReason);
}

void MainWindow::dragEnterEvent(QDragEnterEvent* event)
{
    if (event->mimeData()->hasUrls()) {
        event->acceptProposedAction();
    }
}

void MainWindow::dropEvent(QDropEvent* event)
{
    if (!event->mimeData()->hasUrls()) {
        event->ignore();
        return;
    }
    if (busy_) {
        // A call into the host is running, so the drop cannot reach it now (ADR 0246). It is
        // refused out loud rather than returned from unanswered, which lost the file without a
        // word (review 2473, W09): the drag is told it was not taken, and the status line says so
        // at once. The sentence goes through `say` — and so to the terminal — once the host is
        // free, as `arrive` waits for it.
        event->ignore();
        const QString refused =
            QStringLiteral("Nothing dropped was opened: the window is busy. Drop it again when it is free.");
        status_->setText(refused);
        status_->setToolTip(plainTip(refused));
        sayWhenFree(refused);
        return;
    }
    event->acceptProposedAction();
    Busy guard(busy_);
    for (const QUrl& url : event->mimeData()->urls()) {
        const QByteArray utf8 = url.toString(QUrl::FullyEncoded).toUtf8();
        host_->dropped(rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size())));
    }
    applyUpdates();
}

void MainWindow::sayWhenFree(const QString& what)
{
    if (busy_) {
        QTimer::singleShot(50, this, [this, what] { sayWhenFree(what); });
        return;
    }
    say(what);
}

void MainWindow::arrive()
{
    if (busy_) {
        // Something else is holding the host; it will read the flag again when it lets go, so
        // the next document is put back in line rather than lost.
        QTimer::singleShot(50, this, [this] { arrive(); });
        return;
    }
    fillTools();
    Busy guard(busy_);
    host_->arrive();
    applyUpdates();
}

// Table 29's `FullScreen` and ISO 32000-2 §12.2's three hide flags, in Qt widgets.
//
// Which sentence is in force is decided once on the Rust side and shared with the other two hosts
// (`viewer_host::Presenting`); what is here is the mapping from four booleans onto four widgets,
// which is the half that genuinely is a toolkit's. ADR 0470.
// Table 147's `/FitWindow` and `/CenterWindow`, once, at the first frame of a document opened in
// front. What to do is the Rust side's (`Host::place_window`, over `viewer_host::fitted` and
// `viewer_host::centred`, shared with the other two windows); what is here is handing it this
// window's extents and carrying out the answer. Both calls are requests: a window manager may
// refuse either, and on Wayland `move` places nothing, which is said instead. ADRs 1429, 2308.
void MainWindow::placeWindow()
{
    const QRect outer = frameGeometry();
    const QRect inner = geometry();
    const QScreen *on = screen();
    const QRect area = on != nullptr ? on->availableGeometry() : QRect();
    // A Wayland compositor places every window and ignores `move`, so the Rust side says the
    // centre was not given rather than asking for it (ADR 2308).
    const bool positions = QGuiApplication::platformName() != QLatin1String("wayland");
    const QtWindowExtents extents{inner.width(),  inner.height(), outer.width() - inner.width(),
                                  outer.height() - inner.height(), area.x(), area.y(),
                                  area.width(),   area.height(), positions};
    const rust::Vec<std::int32_t> placed = host_->place_window(extents);
    if (placed.size() < 6) {
        return;
    }
    if (placed[0] != 0) {
        resize(placed[1], placed[2]);
    }
    if (placed[3] != 0) {
        move(placed[4], placed[5]);
    }
}

void MainWindow::applyChrome()
{
    const QtChrome chrome = host_->chrome();
    // §12.2: "whether to hide the interactive PDF processor's tool bars when the document is
    // active" — both of them, and the find bar goes with its own string.
    showBars();
    showTools();
    if (!chrome.tool_bar && find_->isVisible()) {
        find_->hide();
        needle_->clear();
        host_->find_stop();
    }
    // §12.2: "user interface elements in the document's window (such as scroll bars and
    // navigation controls), leaving only the document's contents displayed".
    statusBar()->setVisible(chrome.window_ui);
    // Table 29: "or any other window visible".
    tabs_->setVisible(chrome.other_windows);
    shareTheWindow(chrome.other_windows);
    documents_->tabBar()->setVisible(documents_->count() > 1 && !chrome.full_screen);
    // §12.2's `/HideMenubar` takes the key table's command menus, every command still on its key
    // (ADR 4140), and **puts the way to the levels in their place**: those are the reader's own,
    // so a document that could hide them would be taking away the control over what that document
    // is allowed to do. CLAUDE.md: "a restriction a reader cannot switch off is a restriction
    // imposed on the reader by somebody else's file, and this program is the reader's". What is kept
    // is said rather than kept in silence, by `viewer_host::restriction::NOT_THE_DOCUMENTS_TO_HIDE`
    // on the Rust side (trap 5; A2234, ADR 6189). Full screen is a different sentence and does take
    // the whole bar: Table 29's FullScreen is "no menu bar, window controls, or any other window
    // visible", which is the *reader* asking for a slide show rather than the document asking for a
    // smaller window.
    for (QMenu* command : commands_) {
        command->menuAction()->setVisible(chrome.menu_bar);
    }
    if (levels_ != nullptr) {
        levels_->setVisible(!chrome.menu_bar);
    }
    if (menus_ != nullptr) {
        menus_->setVisible(!chrome.full_screen);
    }
    if (chrome.full_screen) {
        showFullScreen();
        return;
    }
    if (isFullScreen()) {
        showNormal();
    }
    // Table 29's `/PageMode` when the document opens and §12.2's `/NonFullScreenPageMode` when
    // full screen ends — one question, answered once for each, so that every other change of the
    // furniture leaves the reader on the tab they chose.
    const int wanted = host_->panel_wanted();
    if (wanted >= 0 && wanted < tabs_->count()) {
        tabs_->setCurrentIndex(wanted);
        // No document asks for this panel, so a person did, and goes on in it.
        if (comments_ != nullptr && tabs_->currentWidget() == comments_) {
            if (host_->comments_are_stepping()) {
                comments_->lookSoon();
            } else {
                comments_->takeTheKeyboard();
            }
        }
        if (finds_ != nullptr && tabs_->currentWidget() == finds_) {
            if (needle_->text().isEmpty()) {
                find_->show();
                needle_->setFocus();
            } else {
                finds_->takeTheKeyboard();
            }
        }
    }
}

// Value-only image storage: no Host/window pointer and no callback or event-loop access.
//
// **An image is made once for the pixels it shows** (ADR 10122). The window asks for its frames after
// every event, a pointer's move included, and copying them each time was 4 297 216 bytes an event
// over two still pages at 616 by 872 pixels. `shown` is the images of the frames before, by the
// serial the pixels state of themselves, and `kept` those of this one; a `QImage` taken from one
// into the other shares its pixels. What it costs to read is that `kept` has to go back to the
// window, which `MainWindow::showFrame` does.
class QtFrameSink {
public:
    QtFrameSink(qreal scale, const QHash<quint64, QImage>& shown)
        : shown(shown), scale(scale), measuring(zoomProbe()) {}
    QList<QPair<QImage, QRectF>> frames;
    const QHash<quint64, QImage>& shown;
    QHash<quint64, QImage> kept;
    // The bytes copied, and the copies they were copied in.
    std::size_t bytes = 0;
    qint64 copyNanos = 0;
    std::size_t copies = 0;
    qreal scale;
    bool measuring;
};

void append_frame(QtFrameSink& sink, QtFrame frame, rust::Slice<const std::uint8_t> pixels)
{
    if (!frame.present || frame.width == 0 || frame.height == 0) {
        return;
    }
    // Independent of Rust's page::describe: this length bounds the borrowed C++ read.
    if (!rgbaFits("a frame", frame.width, frame.height, pixels.size())) {
        return;
    }
    const qsizetype stride = static_cast<qsizetype>(frame.width) * 4;
    // A serial of 0 is pixels that state none, and nothing is ever kept under it.
    QImage owned = sink.shown.value(frame.serial);
    // An image whose ratio is another display's is made again: setting the ratio of an image the
    // page area still shares would copy its pixels without counting them.
    if (owned.isNull() || owned.devicePixelRatio() != sink.scale) {
        QElapsedTimer copyClock;
        if (sink.measuring) { copyClock.start(); }
        const QImage borrowed(pixels.data(), static_cast<int>(frame.width),
                              static_cast<int>(frame.height), static_cast<int>(stride),
                              QImage::Format_RGBA8888);
        // The only pixel copy; no borrowed slice or image escapes this call.
        owned = borrowed.copy();
        ++sink.copies;
        sink.bytes += static_cast<std::size_t>(stride) * static_cast<std::size_t>(frame.height);
        if (sink.measuring) { sink.copyNanos += copyClock.nsecsElapsed(); }
        owned.setDevicePixelRatio(sink.scale);
    }
    if (frame.serial != 0) {
        sink.kept.insert(frame.serial, owned);
    }
    sink.frames.append(qMakePair(std::move(owned),
                                QRectF(frame.origin_x / sink.scale, frame.origin_y / sink.scale,
                                       frame.shown_width / sink.scale, frame.shown_height / sink.scale)));
}

void MainWindow::showFrame()
{
    QElapsedTimer clock;
    clock.start();
    QtFrameSink sink(page_->devicePixelRatioF(), keptImages_);
    host_->collect_frames(sink, sink.measuring);
    // All Rust borrows ended on return; only owned QImages survive into widget/host calls.
    keptImages_ = std::move(sink.kept);
    if (sink.frames.isEmpty()) {
        return;
    }
    const qint64 nanos = clock.nsecsElapsed();
    page_->setFrames(std::move(sink.frames));
    if (zoomProbe()) {
        std::fprintf(stderr, "zoom-probe qt host-followup-begin us=%lld copy_ns=%lld bytes=%zu collection_ns=%lld copies=%zu\n",
            zoomMicros(), static_cast<long long>(sink.copyNanos), sink.bytes,
            static_cast<long long>(nanos), sink.copies);
    }
    host_->painted(sink.bytes, static_cast<std::uint64_t>(nanos));
    if (zoomProbe()) {
        std::fprintf(stderr, "zoom-probe qt host-followup-end us=%lld\n", zoomMicros());
    }
}

// How often a picture that is waited for is looked for: `viewer_host::step_pictures::LOOK`. The first
// look waits as long, by when the rows that just came have been laid out.
constexpr int kStepsLook = 100;

void MainWindow::stepsSoon()
{
    const std::size_t which = host_->changes_panel();
    if (stepsTimer_ == nullptr || which >= trees_.size() || stepsTimer_->isActive()
        || !trees_[which]->isVisible()) {
        return;
    }
    stepsTimer_->start(kStepsLook);
}

void MainWindow::lookAtTheSteps()
{
    const std::size_t which = host_->changes_panel();
    QTreeView* view = trees_[which];
    if (busy_) {
        stepsTimer_->start(kStepsLook);
        return;
    }
    Busy guard(busy_);
    if (!view->isVisible()) {
        host_->steps_leave();
        return;
    }
    const PanelModel* model = models_[which];
    std::vector<std::uint32_t> rows;
    const QRect seen = view->viewport()->rect();
    for (QModelIndex at = view->indexAt(QPoint(1, 1)); at.isValid(); at = view->indexBelow(at)) {
        if (!view->visualRect(at).intersects(seen)) {
            break;
        }
        const int flat = model->flatRow(at);
        if (model->isPictured(flat)) {
            rows.push_back(static_cast<std::uint32_t>(flat));
        }
    }
    const bool moved =
        host_->steps_look(rust::Slice<const std::uint32_t>(rows.data(), rows.size()),
                          static_cast<float>(view->devicePixelRatioF()));
    if (moved) {
        models_[which]->stepsMoved();
    }
    if (host_->steps_want_a_look()) {
        stepsTimer_->start(kStepsLook);
    }
}

MainWindow::LinesInView MainWindow::linesInView(std::size_t which) const
{
    const PanelModel* model = models_[which];
    const QTreeView* view = trees_[which];
    LinesInView lines;
    for (int row = 0; row < model->rowCount({}); ++row) {
        const QModelIndex at = model->index(row, 0, {});
        if (model->isBeneath(model->flatRow(at)) && view->isExpanded(at)) {
            lines.opened.push_back(model->lineOf(at));
        }
    }
    lines.chosen = model->lineOf(view->currentIndex());
    lines.scrolled = view->verticalScrollBar()->value();
    return lines;
}

namespace {

// Gives every line at `at` and beneath it that has its second half under it the width of the panel;
// whether there is one.
bool spanTheLines(QTreeView* view, const PanelModel& model, const QModelIndex& at)
{
    bool any = model.isBeneath(model.flatRow(at));
    if (any) {
        view->setFirstColumnSpanned(at.row(), at.parent(), true);
    }
    for (int under = 0; under < model.rowCount(at); ++under) {
        any = spanTheLines(view, model, model.index(under, 0, at)) || any;
    }
    return any;
}

} // namespace

void MainWindow::showTheLines(std::size_t which, const LinesInView& lines)
{
    const PanelModel* model = models_[which];
    QTreeView* view = trees_[which];
    bool any = false;
    for (int row = 0; row < model->rowCount({}); ++row) {
        const QModelIndex at = model->index(row, 0, {});
        if (spanTheLines(view, *model, at)) {
            any = true;
        }
        if (!model->isBeneath(model->flatRow(at))) {
            continue;
        }
        if (lines.opened.contains(model->lineOf(at))) {
            view->setExpanded(at, true);
        }
    }
    // Two lines are taller than one, and only the list that has them pays for measuring its rows.
    view->setUniformRowHeights(!any);
    view->header()->setStretchLastSection(!any);
    const QModelIndex chosen = model->indexOfFlatRow(model->flatRowOfKey(lines.chosen));
    if (chosen.isValid()) {
        view->setCurrentIndex(chosen);
    }
    if (lines.scrolled > 0) {
        // The rows have to be laid out before the bar has a range to stand in.
        view->doItemsLayout();
        view->verticalScrollBar()->setValue(lines.scrolled);
    }
}

// A long sentence is cut off and not scrolled to: with room to the right, the arrow keys that open a
// line would move the list sideways instead.
void MainWindow::fitTheLines(QTreeView* view)
{
    QHeaderView* header = view->header();
    const int wide = view->viewport()->width();
    // What the document says about itself is in two columns, and those lines are across both.
    const auto* model = qobject_cast<const PanelModel*>(view->model());
    int first = header->minimumSectionSize();
    for (int row = 0; model != nullptr && row < model->rowCount({}); ++row) {
        const QModelIndex at = model->index(row, 0, {});
        if (!model->isBeneath(model->flatRow(at))) {
            first = std::max(first, view->indentation() + view->sizeHintForIndex(at).width());
        }
    }
    first = std::min(first, std::max(wide - header->minimumSectionSize(), 0));
    header->setStretchLastSection(false);
    header->resizeSection(0, first);
    header->resizeSection(1, std::max(wide - first, 0));
}

void MainWindow::enterTheChanges()
{
    for (std::size_t which = 0; which < models_.size(); ++which) {
        const PanelModel* model = models_[which];
        for (int row = 0; model != nullptr && row < model->rowCount({}); ++row) {
            const QModelIndex at = model->index(row, 0, {});
            if (model->isBeneath(model->flatRow(at))) {
                trees_[which]->setCurrentIndex(at);
                // Its heading and what is done with the whole list stand above the newest line.
                trees_[which]->scrollTo(model->index(row > 1 ? row - 2 : 0, 0, {}),
                                        QAbstractItemView::PositionAtTop);
                trees_[which]->setFocus(Qt::OtherFocusReason);
                return;
            }
        }
    }
}

// `asked` holds one bit per place in `viewer_host::Tab::ALL`: a panel whose answer has not moved
// keeps its scroll and the rows a person opened.
void MainWindow::rebuildPanels(std::uint8_t asked)
{
    const bool everyPanel = asked == ((1u << models_.size()) - 1u);
    const auto isAsked = [asked](int place) { return place >= 0 && ((asked >> place) & 1) != 0; };
    // Timed, because it is on the launch path and it is the one thing Qt's model made *eager*:
    // `GtkTreeListModel` pulls a subtree when a person opens it, `QAbstractItemModel` must answer
    // for every node at any moment, so a document whose outline is a thousand items builds a
    // thousand nodes before the first frame. `CLAUDE.md` makes that a number to keep rather than a
    // decision to defend. ADR 0246.
    QElapsedTimer clock;
    clock.start();
    int built = 0;
    for (std::size_t which = 0; which < models_.size(); ++which) {
        // §12.3.4's slot is a `QListView` and holds no rows at all; its page count is set below and
        // its miniatures are asked for a row at a time.
        if (models_[which] == nullptr || !isAsked(static_cast<int>(which))) {
            continue;
        }
        const rust::Vec<QtRow> rows = host_->rows(static_cast<unsigned char>(which));
        if (which == static_cast<std::size_t>(filesPanel_)
            || which == static_cast<std::size_t>(host_->changes_panel())) {
            models_[which]->setHost(host_.operator->());
        }
        // One panel asked for alone, with no more of it moved than its switches: the layers. Every
        // panel at once is another document's, which starts from what that document states.
        if (!everyPanel && which != static_cast<std::size_t>(filesPanel_) &&
            models_[which]->follow(rows)) {
            continue;
        }
        const LinesInView lines = everyPanel ? LinesInView{} : linesInView(which);
        models_[which]->setRows(rows);
        showTheLines(which, lines);
        // §12.3.3 gives an outline item's `/Count` a sign for it — "[i]f the outline item is open,
        // Count is the sum of the number of visible descendent outline items" — so a tree that
        // opened everything, or nothing, would be discarding a statement the file made.
        const int limit = static_cast<int>(rows.size()) < kExpansionLimit
                              ? static_cast<int>(rows.size())
                              : kExpansionLimit;
        for (int flat = 0; flat < limit; ++flat) {
            if (rows[static_cast<std::size_t>(flat)].expanded) {
                trees_[which]->setExpanded(models_[which]->indexOfFlatRow(flat), true);
            }
        }
        trees_[which]->resizeColumnToContents(0);
        if (!trees_[which]->uniformRowHeights()) {
            fitTheLines(trees_[which]);
        }
        built += static_cast<int>(rows.size());
    }
    // §12.3.4's page count, which is all that is eager about that panel: the rows exist, the
    // miniatures do not until a row is laid out. `CLAUDE.md` section 2 names thumbnail generation on the
    // launch path as the thing not to do, and this is the line that keeps this panel off it.
    int pages = 0;
    if (pageModel_ != nullptr && isAsked(host_->pages_panel())) {
        pages = static_cast<int>(host_->page_count());
        pageModel_->setCount(pages);
    }
    if (isAsked(filesPanel_)) {
        arrangeTheCollection();
    }
    // A list with nothing in it keeps its place, dimmed, and its tip says why; it can still be turned
    // to, since a finger and a keyboard get no tip and read the reason in it (ADR 11250).
    for (int place = 0; place < tabs_->count(); ++place) {
        if (isAsked(place)) {
            dimTheEmpty(place);
        }
    }
    if (comments_ != nullptr && isAsked(host_->comments_panel())) {
        // From the loop: the list calls the host itself.
        QTimer::singleShot(0, comments_, [this] { comments_->startOver(); });
    }
    if (finds_ != nullptr && isAsked(host_->finds_panel())) {
        QTimer::singleShot(0, finds_, [this] { finds_->startOver(); });
    }
    // The rows asked the machine for any character the compiled-in face lacks; this arms the look
    // for the answer, and leaves it stopped where nothing was asked (ADR 1418).
    pumpFaces();
    const QString said = QStringLiteral("%1 tree row(s) into %2 model(s) and %3 page row(s) in %4 µs")
                             .arg(built)
                             .arg(models_.size())
                             .arg(pages)
                             .arg(clock.nsecsElapsed() / 1000);
    const QByteArray utf8 = said.toUtf8();
    host_->note(rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size())));
}

void MainWindow::dimTheEmpty(int place)
{
    const QString why = text(host_->panel_empty(static_cast<unsigned char>(place)));
    tabs_->tabBar()->setTabTextColor(
        place, why.isEmpty() ? QColor() : palette().color(QPalette::PlaceholderText));
    tabs_->setTabToolTip(place, why.isEmpty() ? QString() : plainTip(why));
}

// ISO 32000-2 §12.3.6's `FreeForm` and Table 158's `/Direction` `N`: the two things about a
// collection's presentation that are a *widget* rather than a row.
//
// The scatter is chosen over the tree where the document asked for it and each thumbnail is put
// where `viewer_host::panel::scattered` says. `N` — "[t]he entire window region shall be dedicated
// to the file navigation view" — hides the page's half of the splitter and opens the files panel,
// and both are put back for a document that asks for anything else, so nothing survives a second
// file. ADRs 1251, 1252.
void MainWindow::arrangeTheCollection()
{
    const std::size_t which = static_cast<std::size_t>(filesPanel_);
    if (filesStack_ == nullptr || which >= models_.size() || models_[which] == nullptr) {
        return;
    }
    PanelModel* model = models_[which];
    const bool scatters = host_->collection_scatters();
    filesStack_->setCurrentIndex(scatters ? 1 : 0);
    if (scatters && scatterView_ != nullptr) {
        const int rows = model->rowCount(QModelIndex());
        for (int row = 0; row < rows; ++row) {
            const QModelIndex index = model->index(row, 0, QModelIndex());
            const int flat = model->flatRow(index);
            if (flat < 0) {
                continue;
            }
            const QString key = model->keyOfFlatRow(flat);
            if (key.isEmpty()) {
                continue;
            }
            const QByteArray utf8 = key.toUtf8();
            const QtScatter place = host_->scatter_place(
                rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size())));
            scatterView_->place(QPoint(static_cast<int>(place.across * kScatterRoom),
                                       static_cast<int>(place.down * kScatterRoom)),
                                index);
        }
    }
    shareTheWindow(host_->chrome().other_windows);
}

void MainWindow::shareTheWindow(bool panelShown)
{
    // ISO 32000-2 Table 158's /Direction N takes the page out for the files, and only while the
    // files are on the screen: put away with `o` or by full screen, they leave the page, because a
    // window of neither shows nothing at all. Decided here for both callers. ADR 9772.
    if (page_ != nullptr) {
        room_->setVisible(!(panelShown && host_->collection_takes_the_window()));
    }
}

void MainWindow::commitsWhenFinished(QLineEdit* entry, std::size_t index)
{
    // `editingFinished` is Enter or the keyboard leaving the control: ISO 32000-2 Table 231 bit 13
    // keeps a single-line field's text to one line, so Enter is the commit rather than a
    // character, and the keyboard leaving is Table 197's /Bl for a focus Qt moved. Qt emits it
    // while this window is busy whenever a tab hands the keyboard to the next control, and
    // `commitControl` waits then.
    connect(entry, &QLineEdit::editingFinished, this, [this, entry] {
        const bool enter = enterPressed_;
        enterPressed_ = false;
        commitControl(entry, enter);
    });
    // Escape in the line edit abandons what was typed — XFA 3.3 page 402's example of a value
    // "not committed" — which `eventFilter` takes before the window's own binding of the key, by
    // the index this names (ADR 2756).
    entry->setProperty("quorraControl", QVariant::fromValue(static_cast<qulonglong>(index)));
    // Enter also gives the keyboard back to the page — Adobe's event model counts it among the
    // ways a field loses the focus — so that the control shows what the field displays rather
    // than the characters it was typed as (ADR 1604). After `editingFinished`, which Qt emits
    // for the same key once this returns.
    connect(entry, &QLineEdit::returnPressed, this, [this] {
        enterPressed_ = true;
        QTimer::singleShot(0, this, [this] {
            if (page_ != nullptr) {
                page_->setFocus(Qt::OtherFocusReason);
            }
        });
    });
}

void MainWindow::commitControl(QPointer<QWidget> typedInto, bool enter, int after)
{
    if (busy_) {
        // Asked again rather than dropped: the host may be in use for as long as a dialogue is up.
        QTimer::singleShot(after, this, [this, typedInto, enter] {
            commitControl(typedInto, enter, kAskAgainMs);
        });
        return;
    }
    // By the control and not by the index it had: while the commit waited, the controls may have
    // become another page's, and the index another field's.
    const auto at = std::find_if(controls_.begin(), controls_.end(), [&typedInto](QWidget* control) {
        return !typedInto.isNull()
            && (control == typedInto.data() || control->isAncestorOf(typedInto.data()));
    });
    if (at == controls_.end()) {
        return;
    }
    Busy guard(busy_);
    host_->commit_control(static_cast<std::size_t>(std::distance(controls_.begin(), at)), enter);
    applyUpdates();
}

bool MainWindow::chooseFileInto(QPointer<QLineEdit> entry)
{
    // `getOpenFileName` runs a loop of its own, and the window's timers run inside it: a /Dur
    // page turn or a script's timer there can change the placed fields, and `rebuildControls`
    // then deletes every control with `deleteLater` — which this loop, not the window's, carries
    // out. So the field may be gone when the chooser returns, and a raw pointer would be written
    // through after its widget was freed. The `QPointer` is cleared when the widget is destroyed;
    // a field that survived was not rebuilt, so its index still names the same control
    // (review 2392-Q01, ADR 4043).
    const QString chosen = QFileDialog::getOpenFileName(
        this, QStringLiteral("Choose the file this field submits"));
    // A person who dismissed the chooser has said nothing, so the field keeps
    // whatever it held; a field rebuilt meanwhile is not there to keep anything.
    if (chosen.isEmpty() || entry.isNull()) {
        return false;
    }
    entry->setText(chosen);
    Q_EMIT entry->textEdited(chosen);
    Q_EMIT entry->editingFinished();
    return true;
}

void MainWindow::rebuildControls()
{
    for (QWidget* control : controls_) {
        control->deleteLater();
    }
    controls_.clear();

    const rust::Vec<QtControl> wanted = host_->controls();
    for (std::size_t index = 0; index < wanted.size(); ++index) {
        if (QWidget* widget = makeControl(index, wanted[index]); widget != nullptr) {
            controls_.push_back(widget);
        }
    }
    if (QAccessible::isActive()) {
        nameControls();
    }
    host_->note("controls rebuilt");
}

QWidget* MainWindow::makeControl(std::size_t index, const QtControl& control)
{
    QWidget* widget = nullptr;
    switch (control.kind) {
    case 0: { // §12.7.5.3's single-line text field
        auto* entry = new QLineEdit(page_);
        capInCharacters(entry, control.max_len);
        // `textEdited` rather than `textChanged`: Qt emits the first only for what a person
        // typed, so writing the field's own value back cannot look like a second keystroke.
        // That is one flag `viewer-gtk` needs and this host does not — GTK4's `Entry` has no
        // signal that distinguishes the two.
        connect(entry, &QLineEdit::textEdited, this, [this, index](const QString& typed) {
            if (busy_) {
                return;
            }
            Busy guard(busy_);
            const QByteArray utf8 = typed.toUtf8();
            host_->set_control(index, rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size())));
            applyUpdates();
        });
        commitsWhenFinished(entry, index);
        // ISO 32000-2 12.7.5.3, Table 231 bit 21: the text "represents the pathname of a
        // file whose contents shall be submitted as the value of the field". So the control
        // stays an entry holding a path, and this only fills it in and commits it: a
        // chooser's answer is a commit in itself, and the file is read at the commit as a
        // typed path's is (viewer_host::TypedPaths, ADR 3041). An action inside the
        // line edit rather than a button beside it, because the widget's rectangle is the
        // document's own (12.5.2) and a second control would be this window resizing what
        // the file sized.
        if (control.choose_file) {
            QAction* choose = entry->addAction(
                QIcon::fromTheme(QStringLiteral("document-open")),
                QLineEdit::TrailingPosition);
            choose->setToolTip(plainTip(QStringLiteral("Choose the file this field submits")));
            connect(choose, &QAction::triggered, this, [this, entry] { chooseFileInto(entry); });
        }
        widget = entry;
        break;
    }
    case 1: { // Table 231 bit 13: "the field may contain multiple lines of text"
        auto* entry = new QPlainTextEdit(page_);
        const int cap = control.max_len;
        // How many characters the control held before the change, which a value the window wrote
        // may bring past the limit (`CharacterCap`).
        const auto held = std::make_shared<qsizetype>(0);
        connect(entry, &QPlainTextEdit::textChanged, this, [this, index, entry, cap, held] {
            if (busy_ || writing_) {
                *held = cap >= 0 ? typedIn(entry).toUcs4().size() : 0;
                return;
            }
            Busy guard(busy_);
            // ISO 32000-2 12.7.5.3, Table 232's MaxLen: "The maximum length of the field's
            // text, in characters", which no flag exempts a multiline field from. A
            // QPlainTextEdit has no length property, so the characters past the limit that
            // this change put in front of the cursor are taken out again before the field
            // hears of it; under `busy_`, so the removal is not a second change (ADR 2816).
            // Where the cursor has fewer characters before it than the excess, the rest
            // comes off the end, so the cap holds whatever the change was.
            if (cap >= 0) {
                const qsizetype most = std::max<qsizetype>(cap, *held);
                QTextCursor cursor = entry->textCursor();
                for (int pass = 0; pass < 2; ++pass) {
                    const qsizetype excess = typedIn(entry).toUcs4().size() - most;
                    if (excess <= 0) {
                        break;
                    }
                    if (pass == 1) {
                        cursor.movePosition(QTextCursor::End);
                    }
                    cursor.clearSelection();
                    cursor.movePosition(QTextCursor::PreviousCharacter, QTextCursor::KeepAnchor,
                        static_cast<int>(std::min<qsizetype>(excess, cursor.position())));
                    cursor.removeSelectedText();
                }
                entry->setTextCursor(cursor);
                *held = typedIn(entry).toUcs4().size();
            }
            const QByteArray utf8 = typedIn(entry).toUtf8();
            host_->set_control(index, rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size())));
            applyUpdates();
        });
        // Escape and the keyboard leaving it are this window's to hear (`eventFilter`): a
        // QPlainTextEdit has no `editingFinished`.
        entry->setProperty("quorraControl", QVariant::fromValue(static_cast<qulonglong>(index)));
        entry->setProperty("quorraLeaves", true);
        widget = entry;
        break;
    }
    case 2: { // Table 231 bit 14: "a secure password that should not be echoed visibly"
        // Qt's answer is an echo mode on the ordinary entry where GTK4 has a control of its
        // own. Either way it is the platform's own secure entry, which is what the flag asks
        // for — and it is the one control whose value this host never writes back, because
        // `Answer::Field` answers a password field with bullets (ADR 0244 finding 3).
        auto* entry = new QLineEdit(page_);
        entry->setEchoMode(QLineEdit::Password);
        capInCharacters(entry, control.max_len);
        connect(entry, &QLineEdit::textEdited, this, [this, index](const QString& typed) {
            if (busy_) {
                return;
            }
            Busy guard(busy_);
            const QByteArray utf8 = typed.toUtf8();
            host_->set_control(index, rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size())));
            applyUpdates();
        });
        commitsWhenFinished(entry, index);
        widget = entry;
        break;
    }
    case 3:   // §12.7.5.2.3's check box
    case 4: { // §12.7.5.2.4's radio button
        QAbstractButton* button = control.kind == 3 ? static_cast<QAbstractButton*>(new QCheckBox(page_))
                                                    : static_cast<QAbstractButton*>(new QRadioButton(page_));
        button->setParent(page_);
        // Qt would put every radio button of one parent into one exclusive group, which is not
        // §12.7.5.2.4's grouping: a PDF's set is the widgets of one *field*, and two fields'
        // buttons on one page are two sets. So exclusivity is off and the clause's own rule —
        // `/V` names the on state, Table 229 bit 15 decides what a second click does — is
        // enforced where it belongs, on the Rust side.
        button->setAutoExclusive(false);
        connect(button, &QAbstractButton::toggled, this, [this, index](bool on) {
            if (busy_ || writing_) {
                return;
            }
            Busy guard(busy_);
            host_->toggle_control(index, on);
            applyUpdates();
        });
        widget = button;
        break;
    }
    case 6: { // Table 233 bit 18 set: a combo box
        // Its list is asked for at `showPopup` and displayed at the core's grant, because XFA
        // 3.3 page 392's `preOpen` runs in between (ADR 2791).
        auto* combo = new DropDown(
            page_,
            [this, index] {
                host_->opening_list(index);
                applyUpdates();
            },
            [this, index] {
                host_->opened_list(index);
                applyUpdates();
            });
        for (const rust::String& option : host_->control_options(index)) {
            combo->addItem(text(option));
        }
        // Qt makes the first item added to an empty box the current one, and the field may hold
        // none: `placeControls` writes the one it holds.
        combo->setCurrentIndex(-1);
        // Bit 19: "the combo box shall include an editable text box as well as a drop-down
        // list; if clear, it shall include only a drop-down list". One property here because
        // Qt has one widget for both halves.
        combo->setEditable(control.editable);
        // The text box commits as a line edit's does — Enter, and the keyboard leaving it —
        // because what is typed there is characters held until the commit, and the field's
        // Table 199 /K in its commit form and /V wait for that moment (ADRs 1592, 1617).
        if (control.editable && combo->lineEdit() != nullptr) {
            commitsWhenFinished(combo->lineEdit(), index);
        }
        // The list is Table 234's /Opt and nothing else: Qt's own policy adds what is typed
        // before an Enter to it.
        combo->setInsertPolicy(QComboBox::NoInsert);
        const auto changed = [this](const std::function<void()>& tell) {
            if (busy_ || writing_) {
                return;
            }
            Busy guard(busy_);
            // A closed combo box takes the arrows as a new value (ADR 1786).
            const bool arrows = arrowKey_;
            if (arrows) {
                keys(true);
            }
            tell();
            if (arrows) {
                keys(false);
            }
            applyUpdates();
        };
        // An editable combo box's text need not be one of Table 234's options at all — bit 19
        // lets "the user … type a value other than the predefined choices" — so that one sends
        // characters and a plain drop-down sends the position it picked. The position and not
        // the text is what is listened to there: two options may have one label, and the first
        // may have an empty one, which is the text of a box with nothing chosen.
        if (control.editable) {
            connect(combo, &QComboBox::currentTextChanged, this, [this, index, changed](const QString& typed) {
                changed([this, index, &typed] {
                    const QByteArray utf8 = typed.toUtf8();
                    host_->set_control(index, rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size())));
                });
            });
        } else {
            connect(combo, &QComboBox::currentIndexChanged, this, [this, index, changed](int row) {
                if (row < 0) {
                    return;
                }
                changed([this, index, row] {
                    const std::uint32_t one = static_cast<std::uint32_t>(row);
                    host_->choose_control(index, rust::Slice<const std::uint32_t>(&one, 1));
                });
            });
        }
        // The text box says when it is left, and a plain drop-down does not.
        combo->setProperty("quorraLeaves", !control.editable);
        widget = combo;
        break;
    }
    case 7: { // Table 233 bit 18 clear: a list box
        auto* list = new QListWidget(page_);
        for (const rust::String& option : host_->control_options(index)) {
            list->addItem(text(option));
        }
        // Table 233 bit 22: "(PDF 1.4) If set, more than one of the field's option items may
        // be selected simultaneously; if clear, at most one item shall be selected." The
        // edit vocabulary carries a set of values, so this flag decides the selection mode
        // (ADR 0248).
        list->setSelectionMode(control.multi ? QAbstractItemView::ExtendedSelection
                                             : QAbstractItemView::SingleSelection);
        // Table 234's `/TI`, "the index in the Opt array of the first option visible in the
        // list": where a scrollable list *starts*, which is not where the selection is. The
        // page's own appearance has obeyed it since ADR 0407, and a control placed over that
        // picture showing a different first row is the same disagreement a mark would be.
        if (const int top = static_cast<int>(control.top); top > 0 && top < list->count()) {
            list->scrollToItem(list->item(top), QAbstractItemView::PositionAtTop);
        }
        connect(list, &QListWidget::itemSelectionChanged, this, [this, index, list] {
            if (busy_ || writing_) {
                return;
            }
            Busy guard(busy_);
            // The rows themselves, ascending, which is the order Table 234's `/I` wants and
            // the order `QListWidget::selectedIndexes` does not promise.
            std::vector<std::uint32_t> chosen;
            for (int row = 0; row < list->count(); ++row) {
                if (list->item(row)->isSelected()) {
                    chosen.push_back(static_cast<std::uint32_t>(row));
                }
            }
            // Table 199's /K runs when a person "modifies the selection in a scrollable list
            // box", and reads whether an arrow made it as Adobe's event.keyDown (ADR 1786).
            const bool arrows = arrowKey_;
            if (arrows) {
                keys(true);
            }
            host_->choose_control(index, rust::Slice<const std::uint32_t>(chosen.data(), chosen.size()));
            if (arrows) {
                keys(false);
            }
            applyUpdates();
        });
        list->setProperty("quorraLeaves", true);
        widget = list;
        break;
    }
    default:
        // §12.7.5.5's signature and Table 226's absent `/FT` never reach here — the Rust side
        // places no control for either — and a number this host does not know is said rather
        // than drawn as something else.
        host_->note("a control kind this window has no widget for was skipped");
        break;
    }
    if (widget == nullptr) {
        return nullptr;
    }
    // Table 227 bit 1: "the field shall not be modified by the user". The platform's own way
    // of saying so, rather than a refusal after the fact.
    widget->setEnabled(!control.read_only);
    // The name is made when it is shown (ADR 4762): `eventFilter` asks the host for it as the
    // pointer rests on the control, and `nameControls` while an assistive technology is
    // listening. A field's name joins every ancestor's, so text made for every control here
    // held `d²/2` partial names for a chain `d` deep.
    if (control.named) {
        widget->setProperty("quorraNamed", QVariant::fromValue(static_cast<qulonglong>(index)));
    }
    widget->show();
    // The control and every widget it is built of: an editable combo box takes a press in its
    // own line edit, which the box never sees.
    widget->installEventFilter(this);
    for (QWidget* inner : widget->findChildren<QWidget*>()) {
        inner->installEventFilter(this);
    }
    return widget;
}

void MainWindow::makeControlsAgain(const rust::Vec<std::uint32_t>& places)
{
    const rust::Vec<QtControl> wanted = host_->controls();
    if (wanted.size() != controls_.size()) {
        rebuildControls();
        return;
    }
    for (const std::uint32_t place : places) {
        const auto index = static_cast<std::size_t>(place);
        QWidget* was = index < controls_.size() ? controls_[index] : nullptr;
        QWidget* now = was != nullptr ? makeControl(index, wanted[index]) : nullptr;
        if (now == nullptr) {
            continue;
        }
        controls_[index] = now;
        // The person did not leave the field, so the old control says nothing more: not that the
        // keyboard left it, which is a commit, and not what it is made to show from here on. It may
        // be the one whose signal this runs in, so it is deleted when that has returned.
        const bool holds = was->hasFocus() || was->isAncestorOf(QApplication::focusWidget());
        was->removeEventFilter(this);
        was->disconnect(this);
        for (QWidget* inner : was->findChildren<QWidget*>()) {
            inner->removeEventFilter(this);
            inner->disconnect(this);
        }
        now->setGeometry(was->geometry());
        now->stackUnder(was);
        // The half-typed characters and the caret. `placeControls` writes the field's value
        // afterwards, except into a password field, whose answer is no characters.
        writing_ = true;
        if (QLineEdit *from = lineOf(was), *into = lineOf(now); from != nullptr && into != nullptr) {
            writeTheLine(into, from->text());
            into->setCursorPosition(from->cursorPosition());
        }
        if (auto *from = qobject_cast<QPlainTextEdit*>(was), *into = qobject_cast<QPlainTextEdit*>(now);
            from != nullptr && into != nullptr) {
            into->setPlainText(typedIn(from));
            QTextCursor caret = into->textCursor();
            caret.setPosition(from->textCursor().position());
            into->setTextCursor(caret);
        }
        writing_ = false;
        if (holds) {
            // A control that a script made read-only takes no keyboard, and the page then has it.
            (now->isEnabled() ? now : static_cast<QWidget*>(page_))->setFocus(Qt::OtherFocusReason);
        }
        was->hide();
        was->deleteLater();
    }
    if (QAccessible::isActive()) {
        nameControls();
    }
}

void MainWindow::nameControls()
{
    // §14.9.3's name is how the field is identified "in a user-interface", and an assistive
    // technology is one: Qt gives a tooltip to the description and nothing to the name, so the
    // name is set as the accessible name. It is set on every control at once, so it is the
    // bounded name (`Host::control_spoken`, ADR 4926), where a tooltip is the whole one.
    for (QWidget* control : controls_) {
        const QVariant named = control->property("quorraNamed");
        if (named.isValid()) {
            const QString spoken = text(host_->control_spoken(named.toULongLong()));
            control->setAccessibleName(spoken);
            // On this platform Qt answers a combo box's choice where its name is asked for, so
            // which field it is goes beside it.
            if (qobject_cast<QComboBox*>(control) != nullptr) {
                control->setAccessibleDescription(spoken);
            }
        }
    }
}

MainWindow::~MainWindow()
{
    QAccessible::removeActivationObserver(this);
    // The base class hides the window after `host_` is gone, and a control that has the keyboard
    // commits as it loses it (`commitControl`); with no control known there is nothing to commit.
    controls_.clear();
}

void MainWindow::accessibilityActiveChanged(bool active)
{
    if (active) {
        QTimer::singleShot(0, this, [this] { nameControls(); });
    }
}

// ISO 32000-2 §12.5.6.14's open windows, as widgets over the page.
//
// **A child of `PageArea` and not of a layout**, which is what keeps a window the document put
// *beside* the page from deciding how wide this window is: `PageArea` has no layout, so a child's
// size hint reaches nothing, and Qt clips a child to its parent's rectangle. `viewer-gtk` had to
// take an explicit answer to the same question — a `GtkFixed` measures its children, and placing
// six of `issue14438.pdf`'s windows in the one the page is in walked the page area from 509 to
// 1229 device pixels in nine frames.
void MainWindow::rebuildPopups()
{
    for (QWidget* window : popups_) {
        window->deleteLater();
    }
    popups_.clear();

    const qreal scale = page_->devicePixelRatioF() > 0.0 ? page_->devicePixelRatioF() : 1.0;
    const rust::Vec<QtPopup> wanted = host_->popups(static_cast<float>(page_->font().pointSizeF()));
    for (const QtPopup& window : wanted) {
        const QRect place(qRound(window.x / scale), qRound(window.y / scale),
                          qRound(window.width / scale), qRound(window.height / scale));
        auto* widget = new PopupWindow(window, page_,
                                       [this, number = window.number, generation = window.generation] {
                                           if (busy_) {
                                               return;
                                           }
                                           Busy guard(busy_);
                                           host_->open_note(number, generation);
                                           applyUpdates();
                                       });
        widget->setGeometry(place);
        widget->show();
        popups_.push_back(widget);
    }
    // Under the chrome layer: a selection, a match and §12.5.1's ring are marks *on the page*, and
    // a window that hid them would be furniture eating the document.
    page_->chrome()->raise();
    for (QWidget* over : {static_cast<QWidget*>(noteBox_), static_cast<QWidget*>(markedBar_)}) {
        if (over != nullptr) {
            over->raise();
        }
    }
}

void MainWindow::showTheStrip()
{
    page_->chrome()->setOver(host_->over_the_page());
    const QtStrip shown = host_->strip(palette().color(QPalette::Window).lightness() < 128);
    if (shown.width <= 0.0F) {
        if (strip_ != nullptr && strip_->isVisible()) {
            const bool had = strip_->isAncestorOf(QApplication::focusWidget());
            strip_->hide();
            room_->setStripWidth(0);
            if (had) {
                page_->setFocus(Qt::OtherFocusReason);
            }
        }
        return;
    }
    if (strip_ == nullptr) {
        strip_ = new StripView(
            [this](std::size_t index) {
                if (busy_) {
                    return;
                }
                Busy guard(busy_);
                host_->press_a_plate(index);
                applyUpdates();
            },
            room_);
        room_->setStrip(strip_);
        // Tab goes from the page to its strip.
        QWidget::setTabOrder(page_, strip_);
    }
    room_->setStripWidth(qRound(shown.width));
    strip_->show(shown);
    strip_->tell(text(host_->strip_news()));
}

void MainWindow::placeNoteBox()
{
    const QtNoteBox shown = host_->note_box();
    const bool had = noteBox_ != nullptr && noteBox_->isAncestorOf(QApplication::focusWidget());
    if (noteBox_ != nullptr && !(shown.up && shown.stands)) {
        noteBox_->hide();
        noteBox_->deleteLater();
        noteBox_ = nullptr;
    }
    if (!shown.up) {
        if (had) {
            page_->setFocus(Qt::OtherFocusReason);
        }
        return;
    }
    const bool built = noteBox_ == nullptr;
    if (built) {
        // From a timer: the box may be built again in answer to one of its own buttons.
        const auto later = [this](auto done) {
            QTimer::singleShot(0, this, [this, done] {
                if (!busy_) {
                    Busy guard(busy_);
                    done();
                    applyUpdates();
                }
            });
        };
        NoteBox::Tells tells;
        tells.typed = [this](const QString& now) {
            const QByteArray utf8 = now.toUtf8();
            host_->note_box_typed(rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size())));
        };
        tells.pressed = [this, later](unsigned char which) {
            later([this, which] { host_->note_box_press(which); });
        };
        tells.left = [this, later] { later([this] { host_->note_box_leave(); }); };
        tells.kept = [this, later] { later([this] { host_->note_box_press(3); }); };
        noteBox_ = new NoteBox(shown, std::move(tells), page_);
        noteBox_->ensurePolished();
    }
    const qreal scale = page_->devicePixelRatioF() > 0.0 ? page_->devicePixelRatioF() : 1.0;
    const QSize size = noteBox_->fitted(page_->size());
    const QtSpot spot = host_->note_box_place(static_cast<float>(size.width() * scale),
                                              static_cast<float>(size.height() * scale));
    noteBox_->move(qRound(spot.x / scale), qRound(spot.y / scale));
    noteBox_->show();
    noteBox_->raise();
    if (built) {
        noteBox_->takeTheKeyboard();
    }
}

void MainWindow::placeMarkedBar(unsigned char what)
{
    if (what == 3) {
        if (markedBar_ != nullptr) {
            markedBar_->takeTheKeyboard();
        }
        return;
    }
    if (markedBar_ != nullptr) {
        const bool had = markedBar_->isAncestorOf(QApplication::focusWidget());
        markedBar_->hide();
        markedBar_->deleteLater();
        markedBar_ = nullptr;
        if (had) {
            page_->setFocus(Qt::OtherFocusReason);
        }
    }
    if (what != 1) {
        return;
    }
    auto* bar = new MarkedBar(text(host_->marked_bar_name()), page_);
    for (const std::size_t index : host_->marked_bar()) {
        for (const QtCommandEntry& entry : host_->command_at(index)) {
            const QString key = chordOf(entry);
            const QString name = text(entry.label);
            bar->add(pictureOf(host_->tool_picture(entry.label, false, layoutDirection() == Qt::RightToLeft)),
                     name, key.isEmpty() ? name : QStringLiteral("%1 (%2)").arg(name, key), [this, index] {
                         QTimer::singleShot(0, this, [this, index] {
                             if (busy_) {
                                 return;
                             }
                             Busy guard(busy_);
                             placeMarkedBar(2);
                             host_->choose_command(index);
                             applyUpdates();
                         });
                     });
        }
    }
    bar->adjustSize();
    const qreal scale = page_->devicePixelRatioF() > 0.0 ? page_->devicePixelRatioF() : 1.0;
    const QtSpot spot = host_->marked_bar_place(static_cast<float>(bar->width() * scale),
                                                static_cast<float>(bar->height() * scale));
    if (!spot.stands) {
        delete bar;
        return;
    }
    bar->move(qRound(spot.x / scale), qRound(spot.y / scale));
    bar->show();
    bar->raise();
    markedBar_ = bar;
    // Words are marked on the page, by a key or the pointer, so the next key is the page's: Tab, which
    // goes into the bar, would leave a button of the window's rows for the one after it.
    if (qobject_cast<QAbstractButton*>(QApplication::focusWidget()) != nullptr
        || QApplication::focusWidget() == nullptr) {
        page_->setFocus(Qt::OtherFocusReason);
    }
}

void MainWindow::keys(bool arrows)
{
    // What the keyboard holds as the pointer message is sent, for a script that reads Shift or
    // Control at the event the message raises (ADR 1771).
    const Qt::KeyboardModifiers held = QGuiApplication::keyboardModifiers();
    host_->keys(held.testFlag(Qt::ShiftModifier), held.testFlag(Qt::ControlModifier), arrows);
}

// A control kept where it stands with nothing of it painted, or painted again. An effect rather than
// `hide`, because a hidden widget takes neither the press nor the keyboard.
static void showWords(QWidget* widget, bool shown)
{
    if (shown == (widget->graphicsEffect() == nullptr)) {
        return;
    }
    if (shown) {
        widget->setGraphicsEffect(nullptr);
        return;
    }
    auto* unseen = new QGraphicsOpacityEffect(widget);
    unseen->setOpacity(0.0);
    widget->setGraphicsEffect(unseen);
}

void MainWindow::placeControls()
{
    const rust::Vec<QtControl> wanted = host_->controls();
    if (wanted.size() != controls_.size()) {
        return;
    }
    const qreal scale = page_->devicePixelRatioF() > 0.0 ? page_->devicePixelRatioF() : 1.0;
    // ADR 0244's second finding, measured again on a second toolkit. A `/Rect` is whatever the
    // document says; a platform control has a *minimum* size its style decides, so a control whose
    // minimum exceeds its rectangle covers the page around it.
    //
    // What is taken here is only the pair of sizes: `minimumSizeHint` is a Qt style's opinion and
    // nothing else can ask it, and everything done *with* the pairs is `viewer_host::ControlFit`'s
    // on the Rust side, where `viewer-gtk`'s numbers go too (ADR 0346). This side used to count and
    // report by itself, which meant two hosts computing one finding twice and only one of them able
    // to offer the magnification that fixes it.
    std::vector<QtMeasure> measured;
    measured.reserve(wanted.size());
    writing_ = true;
    for (std::size_t index = 0; index < wanted.size(); ++index) {
        const QtControl& control = wanted[index];
        QWidget* widget = controls_[index];
        const bool holds = widget->hasFocus() || widget->isAncestorOf(QApplication::focusWidget());
        // Words that lie turned are the page's to draw, and the control is there for the keyboard:
        // seen while it has it, upright, as wide as the longer side (ADR 11251).
        const bool used = control.words_turned && holds;
        showWords(widget, !control.words_turned || holds);
        const float across = used ? std::max(control.width, control.height) : control.width;
        const float down = used ? std::min(control.width, control.height) : control.height;
        const int askedWidth = qRound(across / scale);
        const int askedHeight = qRound(down / scale);
        const int left = qRound(control.x / scale);
        const QSize least = widget->minimumSizeHint();
        measured.push_back(QtMeasure{askedWidth, askedHeight, least.width(), least.height()});
        widget->setGeometry(QRect(used ? std::max(0, std::min(left, page_->width() - askedWidth)) : left,
                                  qRound(control.y / scale), askedWidth, askedHeight));
        if (used) {
            widget->raise();
        }
        // A change made here that waits behind a page's read is not in `value` yet, and writing the
        // older one back would lose what was typed (ADR 10192).
        if (control.unanswered) {
            continue;
        }
        // ADR 0201: a host keeps the *point* it clicked and never the text, because §12.7.5.3's
        // truncation means the field can take less than was typed — so the control shows what the
        // field took. `obscured` is the exception, and since ADR 0247 it is the *answer* that says
        // so rather than this switch leaving the password entry out: Table 231 bit 14's field
        // answers with bullets, and writing those back would send them as the next value.
        if (control.obscured) {
            // The echo of nothing is a value the control can show: a password field reset or undone
            // to nothing empties its control (ADR 9749).
            if (auto* entry = qobject_cast<QLineEdit*>(widget);
                entry != nullptr && control.value.empty() && !entry->text().isEmpty()) {
                entry->setText(QString());
            }
            continue;
        }
        const QString value = text(control.value);
        // ADR 1604: a text control holding the keyboard shows the field's characters, so typing
        // starts from the value the format was made of, and one that does not shows what Table
        // 199's /F displays — what the page shows under it everywhere else.
        const QString shows = holds ? value : text(control.displayed);
        switch (control.kind) {
        case 0:
            if (auto* entry = qobject_cast<QLineEdit*>(widget); entry != nullptr) {
                showTheLine(entry, shows, holds);
            }
            break;
        case 1:
            if (auto* entry = qobject_cast<QPlainTextEdit*>(widget);
                entry != nullptr && typedIn(entry) != asPlainText(shows)) {
                const int caret = entry->textCursor().position();
                entry->setPlainText(shows);
                QTextCursor put = entry->textCursor();
                put.movePosition(QTextCursor::End);
                put.setPosition(std::min(caret, put.position()));
                entry->setTextCursor(put);
            }
            break;
        case 3:
        case 4:
            if (auto* button = qobject_cast<QAbstractButton*>(widget); button != nullptr) {
                button->setChecked(control.on);
            }
            break;
        case 6:
            if (auto* combo = qobject_cast<QComboBox*>(widget); combo != nullptr) {
                const rust::Vec<std::uint32_t> chosen = host_->control_selection(index);
                showTheChoice(combo, chosen.empty() ? -1 : static_cast<int>(chosen[0]), shows, holds);
            }
            break;
        case 7:
            if (auto* list = qobject_cast<QListWidget*>(widget); list != nullptr) {
                const rust::Vec<std::uint32_t> chosen = host_->control_selection(index);
                // Every selected row and not just the first: Table 233 bit 22's field may hold
                // several, so writing back one would silently drop what a person had chosen the
                // moment anything else redrew the controls.
                std::vector<bool> wantSelected(static_cast<std::size_t>(list->count()), false);
                for (const std::uint32_t row : chosen) {
                    if (static_cast<int>(row) < list->count()) {
                        wantSelected[static_cast<std::size_t>(row)] = true;
                    }
                }
                for (int row = 0; row < list->count(); ++row) {
                    const bool want = wantSelected[static_cast<std::size_t>(row)];
                    if (list->item(row)->isSelected() != want) {
                        list->item(row)->setSelected(want);
                    }
                }
            }
            break;
        default:
            break;
        }
    }
    writing_ = false;
    // One call rather than one per control: the answer is the worst ratio over the whole page, and
    // a bridge crossing per widget would be seventy-six of them on `160F-2019.pdf` to compute one
    // number. An empty page is still sent, because "nothing is placed" is what clears the previous
    // page's magnification.
    host_->measured(rust::Slice<const QtMeasure>(measured.data(), measured.size()));
}

void MainWindow::askAQuestion()
{
    if (busy_) {
        // Asked again rather than dropped: the host holds the question until it is answered, and
        // every later one waits behind it (ADR 9741).
        QTimer::singleShot(kAskAgainMs, this, [this] { askAQuestion(); });
        return;
    }
    QDialog dialog(this);
    dialog.setWindowTitle(text(host_->question_title()));
    dialog.setModal(true);
    auto* column = new QVBoxLayout(&dialog);
    column->addWidget(scrolledWords(text(host_->question_prompt()), &dialog), 1);
    auto* choice = plainLabel(text(host_->question_choice()), &dialog);
    choice->setWordWrap(true);
    column->addWidget(choice);
    // The words on the buttons are `viewer_host::restriction`'s, not Qt's standard Ok and Cancel:
    // three windows put one question and a person reading a status bar afterwards is told which
    // word they pressed.
    auto* buttons = new QDialogButtonBox(&dialog);
    QPushButton* proceed =
        buttons->addButton(text(host_->go_ahead()), QDialogButtonBox::AcceptRole);
    buttons->addButton(text(host_->do_not()), QDialogButtonBox::RejectRole);
    constexpr int kInstead = 2;
    if (const QString instead = text(host_->instead()); !instead.isEmpty()) {
        QPushButton* other = buttons->addButton(instead, QDialogButtonBox::ActionRole);
        connect(other, &QPushButton::clicked, &dialog, [&dialog] { dialog.done(kInstead); });
    }
    proceed->setDefault(true);
    proceed->setFocus();
    connect(buttons, &QDialogButtonBox::accepted, &dialog, &QDialog::accept);
    connect(buttons, &QDialogButtonBox::rejected, &dialog, &QDialog::reject);
    column->addWidget(buttons);
    // Closing the window without pressing anything rejects, so Escape and the close button are a
    // decline rather than silence — which is what the core, holding the operation, is waiting for.
    const PressedAt only(dialog);
    const int answered = dialog.exec();
    Busy guard(busy_);
    if (answered == kInstead) {
        host_->answer_question_instead();
    } else {
        host_->answer_question(answered == QDialog::Accepted);
    }
    applyUpdates();
}

void MainWindow::chooseAnArchive()
{
    if (busy_) {
        return;
    }
    QDialog dialog(this);
    dialog.setWindowTitle(text(host_->archive_title()));
    dialog.setModal(true);
    auto* column = new QVBoxLayout(&dialog);
    auto* about = plainLabel(text(host_->archive_about()), &dialog);
    about->setWordWrap(true);
    column->addWidget(about);
    auto* form = new QFormLayout;
    auto* target = new QComboBox(&dialog);
    for (const rust::String& named : host_->archive_targets()) {
        target->addItem(text(named));
    }
    // On the window's held choice where it holds one, so Enter keeps it (ADR 2001).
    target->setCurrentIndex(host_->archive_target_start());
    form->addRow(QStringLiteral("Target"), target);
    column->addLayout(form);
    auto* profiles = new QListWidget(&dialog);
    const rust::Vec<rust::String> names = host_->archive_profiles();
    const rust::Vec<rust::String> sentences = host_->archive_sentences();
    for (std::size_t index = 0; index < names.size(); ++index) {
        const QString sentence = index < sentences.size() ? text(sentences[index]) : QString();
        profiles->addItem(text(names[index]) + QStringLiteral("\n") + sentence);
    }
    profiles->setCurrentRow(host_->archive_profile_start());
    // Every profile in view at once, its sentence wrapped rather than scrolled sideways: the
    // sentences are what a person chooses by, and a list that hid five of six would offer one.
    profiles->setWordWrap(true);
    profiles->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    column->addWidget(profiles);
    auto* buttons = new QDialogButtonBox(&dialog);
    QPushButton* convert = buttons->addButton(QStringLiteral("Convert"), QDialogButtonBox::AcceptRole);
    buttons->addButton(QDialogButtonBox::Cancel);
    convert->setDefault(true);
    connect(buttons, &QDialogButtonBox::accepted, &dialog, &QDialog::accept);
    connect(buttons, &QDialogButtonBox::rejected, &dialog, &QDialog::reject);
    // Enter on a profile is the convert button, whichever widget had the keyboard.
    connect(profiles, &QListWidget::itemActivated, &dialog, &QDialog::accept);
    column->addWidget(buttons);
    // The list is as tall as its rows laid out at the width the dialogue is shown at (ADR 1985). A
    // wrapped sentence is as tall as the width it wraps in, and a row's own size hint, asked before
    // the list has a width, is the sentence on one line: the last profile's sentence then sat at the
    // list's lower edge. So the dialogue takes its width first and the rows are laid out in it,
    // with no vertical bar to narrow them while they are measured.
    constexpr int kWide = 560;
    dialog.resize(kWide, dialog.sizeHint().height());
    profiles->setVerticalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    column->activate();
    profiles->doItemsLayout();
    const int rows = profiles->count();
    if (rows > 0) {
        const QRect last = profiles->visualItemRect(profiles->item(rows - 1));
        profiles->setMinimumHeight(last.bottom() + 1 + profiles->spacing() + 2 * profiles->frameWidth());
    }
    profiles->setVerticalScrollBarPolicy(Qt::ScrollBarAsNeeded);
    dialog.resize(kWide, dialog.sizeHint().height());
    profiles->setFocus();
    const PressedAt only(dialog);
    const bool chosen = dialog.exec() == QDialog::Accepted;
    Busy guard(busy_);
    host_->archive_answer(chosen ? target->currentIndex() : -1, chosen ? profiles->currentRow() : -1);
    applyUpdates();
}

// RFC 0008 section 4.2's `app.alert` and `app.response`, as a dialogue titled with the document
// that asks: the script's text, the line under it, an entry holding a response's default, and the
// buttons the Rust side names, the affirming one last and the default. Closing it without a press
// answers -1, which the Rust side reads as a closed dialogue's answer (ADR 1628). The nested loop
// `exec` runs is this window's, never the script's: the script waits in its worker.
void MainWindow::askForAScript()
{
    if (busy_) {
        // For `askAQuestion`'s reason.
        QTimer::singleShot(kAskAgainMs, this, [this] { askForAScript(); });
        return;
    }
    if (host_->script_question_buttons().empty()) {
        // Withdrawn before this dialogue could go up; the host is told that it is not (ADR 9741).
        Busy guard(busy_);
        host_->answer_script_question(-1, rust::Str());
        applyUpdates();
        return;
    }
    QDialog dialog(this);
    dialog.setWindowTitle(text(host_->script_question_title()));
    dialog.setModal(true);
    auto* column = new QVBoxLayout(&dialog);
    column->addWidget(scrolledWords(text(host_->script_question_text()), &dialog), 1);
    const QString detail = text(host_->script_question_detail());
    if (!detail.isEmpty()) {
        column->addWidget(scrolledWords(detail, &dialog));
    }
    const QtScriptEntry asked = host_->script_question_entry();
    QLineEdit* entry = nullptr;
    if (asked.shown) {
        entry = new QLineEdit(text(asked.start), &dialog);
        if (asked.password) {
            entry->setEchoMode(QLineEdit::Password);
        }
        column->addWidget(entry);
    }
    auto* buttons = new QDialogButtonBox(&dialog);
    const rust::Vec<rust::String> labels = host_->script_question_buttons();
    int pressed = -1;
    for (std::size_t index = 0; index < labels.size(); ++index) {
        QPushButton* button = buttons->addButton(text(labels[index]), QDialogButtonBox::ActionRole);
        if (index + 1 == labels.size()) {
            button->setDefault(true);
            button->setFocus();
        }
        const int at = static_cast<int>(index);
        connect(button, &QPushButton::clicked, &dialog, [&dialog, &pressed, at] {
            pressed = at;
            dialog.accept();
        });
    }
    column->addWidget(buttons);
    if (entry != nullptr) {
        entry->setFocus();
    }
    // When the script's wait runs out the Rust side sends a tick of no time, after which the
    // viewer says whether the question was withdrawn; a withdrawn one closes this dialogue, and
    // the answer sent after `exec` then reaches nothing (ADR 1643).
    QTimer wake;
    wake.setSingleShot(true);
    connect(&wake, &QTimer::timeout, &dialog, [this, &dialog, &wake] {
        std::uint32_t again = 0;
        {
            Busy guard(busy_);
            again = host_->poll_script_question();
        }
        if (again == 0) {
            dialog.reject();
        } else {
            // The runner may be late to withdraw it, so it is looked for again (ADR 11124).
            wake.start(static_cast<int>(again));
        }
    });
    wake.start(static_cast<int>(host_->script_question_wait()));
    const PressedAt only(dialog);
    dialog.exec();
    wake.stop();
    const QString typed = entry != nullptr ? entry->text() : QString();
    const QByteArray bytes = typed.toUtf8();
    Busy guard(busy_);
    host_->answer_script_question(pressed, rust::Str(bytes.constData(), static_cast<std::size_t>(bytes.size())));
    applyUpdates();
}

void MainWindow::askForAPassword()
{
    if (busy_) {
        // For `askAQuestion`'s reason: the document waits for its password.
        QTimer::singleShot(kAskAgainMs, this, [this] { askForAPassword(); });
        return;
    }
    QDialog dialog(this);
    dialog.setWindowTitle(QStringLiteral("Password"));
    dialog.setModal(true);
    auto* column = new QVBoxLayout(&dialog);
    // The words are Rust's, for the reason `notices` is: `viewer_host::password` states one
    // question for three hosts, and a sentence written here would be this host's alone.
    const rust::String prompt = host_->password_prompt();
    column->addWidget(plainLabel(text(prompt), &dialog));
    dialog.setAccessibleDescription(text(prompt).section(QLatin1Char('\n'), 0, 0));
    auto* entry = new QLineEdit(&dialog);
    entry->setEchoMode(QLineEdit::Password);
    entry->setAccessibleName(QStringLiteral("Password"));
    column->addWidget(entry);
    auto* buttons = new QDialogButtonBox(QDialogButtonBox::Ok | QDialogButtonBox::Cancel, &dialog);
    column->addWidget(buttons);
    connect(buttons, &QDialogButtonBox::accepted, &dialog, &QDialog::accept);
    connect(buttons, &QDialogButtonBox::rejected, &dialog, &QDialog::reject);
    connect(entry, &QLineEdit::returnPressed, &dialog, &QDialog::accept);
    entry->setFocus();

    // A dialogue closed with Cancel, with Escape or with the window's own close button sends an
    // empty password rather than nothing at all: §7.6.4.1's default user password has already been
    // tried, so the empty string cannot be a password here and is free to mean *declined* — and a
    // document that is not on the screen has to say why (trap 5). `viewer_host::password::supplied`
    // is where that is decided, once, for all three hosts.
    QByteArray utf8;
    const PressedAt only(dialog);
    if (dialog.exec() == QDialog::Accepted) {
        utf8 = entry->text().toUtf8();
    }
    // Qt keeps what was typed in the `QLineEdit`'s own storage, which is not this program's to
    // clear; emptying the widget before it is destroyed is the part a host can reach, and
    // `viewer_core::Secret` documents the rest as best effort.
    entry->clear();
    Busy guard(busy_);
    host_->supply_password(rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size())));
    utf8.fill('\0');
    applyUpdates();
}

// ---------------------------------------------------------------------------------------------
// The entry point
// ---------------------------------------------------------------------------------------------

std::int32_t run_qt_host(rust::Box<Host> host, std::int32_t quit_after)
{
    // Qt wants an argument vector it can keep for the life of the application, and this host's own
    // arguments were read in Rust — so it is handed a program name and nothing else, which is the
    // same answer `pdf-viewer-gtk` gives GTK (`run_with_args::<&str>(&[])`).
    static char program[] = "pdf-viewer-qt";
    static char* argv[] = {program, nullptr};
    static int argc = 1;
    QApplication app(argc, argv);

    MainWindow window(std::move(host));
    window.show();
    window.watchExposure();
    if (quit_after > 0) {
        QTimer::singleShot(quit_after, &app, &QCoreApplication::quit);
    }
    return QApplication::exec();
}

rust::Vec<rust::String> menu_bar_shown(rust::Box<Host> host)
{
    // Offscreen, as `window_checks` is: what is read is `QAction::isVisible`, which a platform
    // with no screen answers as any other does.
    qputenv("QT_QPA_PLATFORM", "offscreen");
    qunsetenv("QT_QPA_PLATFORMTHEME");
    static char program[] = "pdf-viewer-qt-checks";
    static char* argv[] = {program, nullptr};
    static int argc = 1;
    QApplication app(argc, argv);

    MainWindow window(std::move(host));
    window.show();
    // Applied here rather than waited for: the host was opened before the window existed, so the
    // update that would have carried the document's chrome was taken before there was a bar.
    window.applyChrome();
    rust::Vec<rust::String> shown;
    for (const QAction* heading : window.menus_->actions()) {
        const QString line = QStringLiteral("%1: %2").arg(
            heading->text(), heading->isVisible() ? QStringLiteral("shown") : QStringLiteral("hidden"));
        const QByteArray utf8 = line.toUtf8();
        shown.push_back(rust::String(utf8.constData(), static_cast<std::size_t>(utf8.size())));
    }
    return shown;
}

rust::Vec<rust::String> window_checks(rust::Box<Host> host, rust::Str chosen)
{
    // Offscreen, and with no platform theme, so that a file dialogue is Qt's own widget and its
    // nested loop is the one these checks run inside — a portal's dialogue is another process.
    qputenv("QT_QPA_PLATFORM", "offscreen");
    qunsetenv("QT_QPA_PLATFORMTHEME");
    static char program[] = "pdf-viewer-qt-checks";
    static char* argv[] = {program, nullptr};
    static int argc = 1;
    QApplication app(argc, argv);

    rust::Vec<rust::String> failed;
    const auto fail = [&failed](const QString& sentence) {
        const QByteArray utf8 = sentence.toUtf8();
        failed.push_back(rust::String(utf8.constData(), static_cast<std::size_t>(utf8.size())));
    };
    // What a person reads where `shown` is displayed: rich text drawn as text, plain as written.
    const auto read = [](const QString& shown, bool plain) {
        if (plain || !Qt::mightBeRichText(shown)) {
            return shown;
        }
        QTextDocument document;
        document.setHtml(shown);
        return document.toPlainText();
    };

    MainWindow window(std::move(host));
    window.show();

    // 2392-Q02: a sentence that quotes a document is shown as the characters it is.
    const QString hostile = QStringLiteral("the field <b>x</b><!-- hidden --> has no control");
    window.say(hostile);
    const bool statusPlain = window.status_->textFormat() == Qt::PlainText;
    if (read(window.status_->text(), statusPlain) != hostile) {
        fail(QStringLiteral("the status line reads %1 as markup").arg(hostile));
    }
    if (read(window.status_->toolTip(), false) != hostile) {
        fail(QStringLiteral("the status line's tooltip reads %1 as markup").arg(hostile));
    }

    // 2392-Q05: only the primary button presses the page.
    int pressed = 0;
    QObject::connect(window.page_, &PageArea::pointerAt, &window,
                     [&pressed](float, float, unsigned char action, quint64) {
                         if (action == 1 || action == 3) {
                             ++pressed;
                         }
                     });
    const QPointF at(4.0, 4.0);
    for (const Qt::MouseButton button : {Qt::RightButton, Qt::MiddleButton}) {
        QMouseEvent press(QEvent::MouseButtonPress, at, window.page_->mapToGlobal(at), button, button,
                          Qt::NoModifier);
        QCoreApplication::sendEvent(window.page_, &press);
        QMouseEvent release(QEvent::MouseButtonRelease, at, window.page_->mapToGlobal(at), button,
                            Qt::NoButton, Qt::NoModifier);
        QCoreApplication::sendEvent(window.page_, &release);
    }
    if (pressed != 0) {
        fail(QStringLiteral("a right or middle button sent %1 presses and releases to the page").arg(pressed));
    }

    // 2392-Q11: each button of the row is named for what it does, and its tooltip begins with that
    // name; none is there before the first page is on the screen (ADR 11164).
    if (!window.row_->items().empty()) {
        fail(QStringLiteral("the row was filled before a page was shown"));
    }

    window.fillTools();

    // The menu of a right click is there once somebody asks for it and not before, with the lines for
    // what is under the point; it goes when it closes, and a right press put nothing on the page (ADR
    // 11212).
    {
        const auto open = [&window] {
            return window.findChildren<QMenu*>(QStringLiteral("contextMenu"), Qt::FindDirectChildrenOnly);
        };
        const auto lines = [](const QMenu* menu) {
            QStringList said;
            for (const QAction* line : menu->actions()) {
                said.push_back(line->isSeparator() ? QStringLiteral("|")
                                                   : line->text().section(QLatin1Char('\t'), 0, 0));
            }
            return said.join(QStringLiteral(", "));
        };
        if (!open().isEmpty()) {
            fail(QStringLiteral("a context menu was made before anybody asked"));
        }
        QContextMenuEvent asked(QContextMenuEvent::Mouse, QPoint(3, 3),
                                window.page_->mapToGlobal(QPoint(3, 3)));
        QCoreApplication::sendEvent(window.page_, &asked);
        const QString page = QStringLiteral("Select All, Note, Text Box, |, Fit Page, Fit Width, "
                                            "Rotate View Left, Rotate View Right");
        if (open().size() != 1 || lines(open().front()) != page) {
            fail(QStringLiteral("a right click on the page opened %1 menus, the first with \"%2\"")
                     .arg(open().size())
                     .arg(open().isEmpty() ? QString() : lines(open().front())));
            return failed;
        }
        QMenu* menu = open().front();
        if (menu->accessibleName() != QStringLiteral("For the page")) {
            fail(QStringLiteral("the menu is called \"%1\"").arg(menu->accessibleName()));
        }
        menu->actions().front()->trigger();
        menu->close();
        QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
        if (!open().isEmpty()) {
            fail(QStringLiteral("a context menu that closed is still there"));
        }
        // Everything is marked now, and Shift with F10 asks about that.
        QKeyEvent key(QEvent::KeyPress, Qt::Key_F10, Qt::ShiftModifier);
        QCoreApplication::sendEvent(window.page_, &key);
        const QString marked =
            QStringLiteral("Copy, |, Highlight, Underline, Wavy Underline, Strike Out, Note, |, Find…, Black Out…");
        if (open().size() != 1 || lines(open().front()) != marked) {
            fail(QStringLiteral("Shift with F10 on marked words opened \"%1\"")
                     .arg(open().isEmpty() ? QString() : lines(open().front())));
            return failed;
        }
        open().front()->close();
        QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
        // A finger that stays down asks for the menu and presses nothing; one that is lifted presses.
        const QPointingDevice finger(QStringLiteral("finger"), 77, QInputDevice::DeviceType::TouchScreen,
                                     QPointingDevice::PointerType::Finger, QInputDevice::Capability::Position,
                                     1, 0);
        const auto touch = [&window, &finger, &at](QEvent::Type type) {
            const Qt::MouseButtons down = type == QEvent::MouseButtonPress ? Qt::LeftButton : Qt::NoButton;
            QMouseEvent event(type, at, window.page_->mapToGlobal(at), Qt::LeftButton, down, Qt::NoModifier,
                              &finger);
            QCoreApplication::sendEvent(window.page_, &event);
        };
        pressed = 0;
        touch(QEvent::MouseButtonPress);
        if (pressed != 0) {
            fail(QStringLiteral("a finger's press reached the page before it was known to be one"));
        }
        touch(QEvent::MouseButtonRelease);
        if (pressed != 2) {
            fail(QStringLiteral("a finger's tap sent %1 presses and releases to the page").arg(pressed));
        }
        pressed = 0;
        touch(QEvent::MouseButtonPress);
        QElapsedTimer waited;
        waited.start();
        while (open().isEmpty() && waited.elapsed() < 30000) {
            QCoreApplication::processEvents(QEventLoop::AllEvents, 20);
        }
        touch(QEvent::MouseButtonRelease);
        if (open().size() != 1 || pressed != 0) {
            fail(QStringLiteral("a finger that stayed down opened %1 menus and sent %2 presses")
                     .arg(open().size())
                     .arg(pressed));
        }
        for (QMenu* left : open()) {
            left->close();
        }
        QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
        QObject::disconnect(window.page_, &PageArea::pointerAt, &window, nullptr);
    }
    int buttons = 0;
    for (const ToolStrip::Item& item : window.row_->items()) {
        auto* button = dynamic_cast<ToolButton*>(item.widget);
        if (button == nullptr || item.kind == Kind::Hand) {
            continue;
        }
        ++buttons;
        QAccessibleInterface* access = QAccessible::queryAccessibleInterface(button);
        const QString name = access != nullptr ? access->text(QAccessible::Name) : QString();
        if (name.size() < 3) {
            fail(QStringLiteral("a button of the row is named \"%1\"").arg(name));
        }
        if (!read(button->toolTip(), false).startsWith(name)) {
            fail(QStringLiteral("the button %1 has the tooltip \"%2\"").arg(name, button->toolTip()));
        }
        if (button->toolButtonStyle() == Qt::ToolButtonIconOnly && button->icon().isNull()) {
            fail(QStringLiteral("the button %1 shows nothing").arg(name));
        }
    }
    if (buttons < 12) {
        fail(QStringLiteral("the row has %1 buttons").arg(buttons));
    }

    // ADR 10757: a page that is not there is refused beside what was typed, which stays; and one
    // that is there leaves the field with nothing to say.
    {
        QLineEdit* entry = window.pageEntry_;
        const auto type = [entry](const QString& typed) {
            entry->setText(typed);
            QKeyEvent enter(QEvent::KeyPress, Qt::Key_Return, Qt::NoModifier);
            QCoreApplication::sendEvent(entry, &enter);
        };
        const auto marked = [entry] {
            return entry->findChild<QAction*>(QStringLiteral("quorraWrong")) != nullptr;
        };
        type(QStringLiteral("99999"));
        if (entry->text() != QStringLiteral("99999") || !marked()) {
            fail(QStringLiteral("a page that is not there left the field at \"%1\"").arg(entry->text()));
        }
        type(QStringLiteral("1"));
        if (marked()) {
            fail(QStringLiteral("the page's field still refuses what it took"));
        }
        // What the row has no room for is behind *more*, and the page's number is the last to go.
        window.row_->resize(320, window.row_->height());
        if (!entry->parentWidget()->isVisibleTo(window.row_) || !window.row_->more()->isVisibleTo(window.row_)) {
            fail(QStringLiteral("a narrow row lost the page's number or its More Tools"));
        }
    }

    // A task brings its bar and takes it away again (ADR 10752).
    for (const std::size_t task : {std::size_t{1}, std::size_t{0}}) {
        {
            Busy guard(window.busy_);
            window.host_->choose_task(task);
            window.applyUpdates();
        }
        if (window.taskBar_->isVisibleTo(&window) != (task != 0)) {
            fail(QStringLiteral("the bar of task %1 is wrong").arg(task));
        }
    }

    // The tools' large form (ADR 11188): nothing of it is made until a person chooses it, whatever is
    // on the screen; then it has every tab and every group, named, and the two fields go over to it and
    // come back with what stands in them.
    {
        if (window.ribbon_ != nullptr) {
            fail(QStringLiteral("the ribbon was made before anybody asked for it"));
        }
        const auto choose = [&window](const char* label) {
            for (std::size_t heading = 0; heading < window.commands_.size(); ++heading) {
                for (const QtCommandEntry& entry : window.host_->command_menu(heading)) {
                    if (entry.label == label) {
                        Busy guard(window.busy_);
                        window.host_->choose_command(entry.index);
                        window.applyUpdates();
                        return;
                    }
                }
            }
        };
        const auto press = [&window](int key, Qt::KeyboardModifiers held) {
            QKeyEvent down(QEvent::KeyPress, key, held);
            QCoreApplication::sendEvent(window.page_, &down);
        };
        const QString page = window.pageEntry_->text();
        window.resize(1300, 800);
        choose("Large with Words");
        if (window.ribbon_ == nullptr || !window.ribbonBar_->isVisible() || window.navigate_->isVisible()) {
            fail(QStringLiteral("\"Large with Words\" did not bring the ribbon in place of the row"));
            return failed;
        }
        const Ribbon& ribbon = *window.ribbon_;
        if (!ribbon.line->isAncestorOf(window.pageEntry_) || window.pageEntry_->text() != page) {
            fail(QStringLiteral("the page's field did not go over to the ribbon as it was"));
        }
        const std::size_t tabs = window.host_->ribbon_tabs().size() / 2;
        if (static_cast<std::size_t>(ribbon.tabs->bar->count()) != tabs) {
            fail(QStringLiteral("the ribbon has %1 tabs").arg(ribbon.tabs->bar->count()));
        }
        for (std::size_t tab = 0; tab < tabs; ++tab) {
            ribbon.tabs->bar->setCurrentIndex(static_cast<int>(tab));
            if (ribbon.tab != static_cast<int>(tab)
                || ribbon.body->groups().size() != window.host_->ribbon_groups(tab).size()) {
                fail(QStringLiteral("the tab %1 does not show its groups").arg(tab));
            }
            for (QToolButton* button : ribbon.body->findChildren<QToolButton*>()) {
                QAccessibleInterface* access = QAccessible::queryAccessibleInterface(button);
                const QString name = access != nullptr ? access->text(QAccessible::Name) : QString();
                if (name.size() < 3 || button->toolTip().isEmpty()) {
                    fail(QStringLiteral("a button of the tab %1 is named \"%2\"").arg(tab).arg(name));
                }
            }
        }
        // A letter with Alt opens its tab, Ctrl+F1 folds the groups away, and a tab then opens over
        // the page until Escape.
        press(Qt::Key_R, Qt::AltModifier);
        if (ribbon.tab != 0 || !ribbon.body->letters()->isVisible()) {
            fail(QStringLiteral("Alt+R did not open the tab Read with its letters"));
        }
        press(Qt::Key_Escape, Qt::NoModifier);
        press(Qt::Key_Escape, Qt::NoModifier);
        press(Qt::Key_F1, Qt::ControlModifier);
        if (ribbon.body->isVisible()) {
            fail(QStringLiteral("Ctrl+F1 did not fold the groups away"));
        }
        press(Qt::Key_C, Qt::AltModifier);
        if (!ribbon.body->isVisible() || ribbon.body->parentWidget() != &window) {
            fail(QStringLiteral("a folded ribbon did not open its tab over the page"));
        }
        press(Qt::Key_Escape, Qt::NoModifier);
        press(Qt::Key_Escape, Qt::NoModifier);
        press(Qt::Key_F1, Qt::ControlModifier);
        if (!ribbon.body->isVisible() || ribbon.body->parentWidget() != ribbon.room) {
            fail(QStringLiteral("Ctrl+F1 did not bring the groups back"));
        }
        // In a narrow window every group is there still, or behind *more*.
        press(Qt::Key_R, Qt::AltModifier);
        press(Qt::Key_Escape, Qt::NoModifier);
        press(Qt::Key_Escape, Qt::NoModifier);
        ribbon.body->resize(320, ribbon.body->height());
        ribbon.line->resize(320, ribbon.line->height());
        bool lost = false;
        for (const Shown& group : ribbon.body->groups()) {
            lost = lost || group.seen() == nullptr;
        }
        if (!lost || !ribbon.body->more()->isVisible() || !ribbon.tabs->one->isVisible()
            || !window.pageEntry_->isVisible()) {
            fail(QStringLiteral("a narrow ribbon lost its groups, its tabs or the page's number"));
        }
        choose("Small in One Row");
        if (!window.navigate_->isVisible() || window.ribbonBar_->isVisible()
            || !window.row_->isAncestorOf(window.pageEntry_) || window.pageEntry_->text() != page) {
            fail(QStringLiteral("\"Small in One Row\" did not bring the row back as it was"));
        }
    }

    // 2392-Q10: the key table's commands are on the menu bar, each with its
    // chord shown in the shortcut column and none installed as a shortcut; and the panel's entry,
    // chosen, does what its key does (ADR 4140).
    {
        const QStringList headings = {
            QStringLiteral("&File"), QStringLiteral("&Edit"),    QStringLiteral("&View"),
            QStringLiteral("&Go"),   QStringLiteral("&Comment"), QStringLiteral("&Pages"), QStringLiteral("&Sign"),
            QStringLiteral("&Document"), QStringLiteral("&Help")};
        const QList<QAction*> bar = window.menus_->actions();
        for (qsizetype at = 0; at < headings.size(); ++at) {
            const QString title = at < bar.size() ? bar[at]->text() : QString();
            if (title != headings[at]) {
                fail(QStringLiteral("the menu bar's heading %1 is \"%2\"").arg(headings[at], title));
            }
        }
        // Every entry of the headings and of the menus inside them, by what it says.
        QMap<QString, QAction*> entries;
        QStringList inner;
        qsizetype shortcuts = 0;
        for (std::size_t heading = 0; heading < window.commands_.size(); ++heading) {
            window.buildCommandMenu(heading);
            QList<QMenu*> open = {window.commands_[heading]};
            while (!open.isEmpty()) {
                for (QAction* entry : open.takeFirst()->actions()) {
                    if (entry->isSeparator()) {
                        continue;
                    }
                    if (read(entry->toolTip(), false) == entry->text()) {
                        fail(QStringLiteral("the entry \"%1\" has no tip").arg(entry->text()));
                    }
                    if (QMenu* below = entry->menu()) {
                        inner.push_back(entry->text());
                        open.push_back(below);
                        continue;
                    }
                    shortcuts += entry->shortcut().isEmpty() ? 0 : 1;
                    entries.insert(entry->text().section(QLatin1Char('\t'), 0, 0), entry);
                }
            }
        }
        if (shortcuts != 0) {
            fail(QStringLiteral("%1 command entries install a shortcut").arg(shortcuts));
        }
        const QStringList menusInside = {QStringLiteral("Remembered Files"), QStringLiteral("Save Goes"), QStringLiteral("Black Out With"),
                                         QStringLiteral("Page Layout"), QStringLiteral("Rotate View"),
                                         QStringLiteral("Panel"),
                                         QStringLiteral("Tools"),
                                         QStringLiteral("Print Preview Aids"),
                                         QStringLiteral("Mark As"),
                                         QStringLiteral("Rotate Pages"),
                                         QStringLiteral("Ask the Issuers")};
        if (inner != menusInside) {
            fail(QStringLiteral("the menus inside menus are %1").arg(inner.join(QStringLiteral(", "))));
        }
        // With nothing selected a markup is dimmed, and its tip says what it waits for.
        QAction* highlight = entries.value(QStringLiteral("Highlight"));
        if (highlight == nullptr || highlight->isEnabled() ||
            !read(highlight->toolTip(), false).contains(QStringLiteral("Select some text"))) {
            fail(QStringLiteral("\"Highlight\" is not dimmed with its reason while nothing is selected"));
        }
        QAction* panel = entries.value(QStringLiteral("Side Panel"));
        if (panel == nullptr || !panel->text().contains(QLatin1Char('\t'))) {
            fail(QStringLiteral("the View menu has no \"Side Panel\" entry showing its key"));
        } else {
            const bool before = window.host_->chrome().other_windows;
            panel->trigger();
            if (window.host_->chrome().other_windows == before) {
                fail(QStringLiteral("the \"Side Panel\" entry did not move the panel"));
            }
        }
        QAction* layers = entries.value(QStringLiteral("Layers"));
        if (layers == nullptr) {
            fail(QStringLiteral("the Panel menu has no \"Layers\" entry"));
        } else {
            layers->trigger();
            if (window.tabs_->tabText(window.tabs_->currentIndex()) != QStringLiteral("Layers")) {
                fail(QStringLiteral("the \"Layers\" entry left the panel on tab %1")
                         .arg(window.tabs_->currentIndex()));
            }
        }
        // ADR 11250: a list with nothing in it is dimmed in its place and its tip says why. The
        // document of this check has pages and states no layers.
        const QColor dimmed = window.palette().color(QPalette::PlaceholderText);
        if (window.tabs_->tabToolTip(3).isEmpty()
            || window.tabs_->tabBar()->tabTextColor(3) != dimmed || !window.tabs_->isTabEnabled(3)) {
            fail(QStringLiteral("the empty list of layers has the tip \"%1\"")
                     .arg(window.tabs_->tabToolTip(3)));
        }
        const int pagesAt = window.tabs_->indexOf(window.pageView_);
        if (!window.tabs_->tabToolTip(pagesAt).isEmpty()) {
            fail(QStringLiteral("the list of pages is dimmed: %1").arg(window.tabs_->tabToolTip(pagesAt)));
        }
        // ADR 10758 point 5: Enter goes to the row's page and gives the page the keyboard; a click
        // leaves it in the list.
        window.tabs_->setCurrentIndex(pagesAt);
        window.pageView_->setFocus();
        const QModelIndex first = window.pageView_->model()->index(0, 0);
        window.pageView_->setCurrentIndex(first);
        Q_EMIT window.pageView_->clicked(first);
        if (window.focusWidget() != window.pageView_) {
            fail(QStringLiteral("a click in the list of pages took the keyboard out of it"));
        }
        QKeyEvent enter(QEvent::KeyPress, Qt::Key_Return, Qt::NoModifier);
        QCoreApplication::sendEvent(window.pageView_, &enter);
        if (window.focusWidget() != window.page_) {
            fail(QStringLiteral("Enter in the list of pages left the keyboard there"));
        }
    }

    // 2392-Q06: a one-line entry and a password entry with Table 232's /MaxLen 3 take three
    // characters outside the Basic Multilingual Plane, as the model counts them, and no fourth;
    // a paste past the cap is cut between characters, never between a surrogate pair's halves.
    const QString grin = QString::fromUcs4(U"\U0001F600");
    for (const bool password : {false, true}) {
        QLineEdit capped(window.page_);
        if (password) {
            capped.setEchoMode(QLineEdit::Password);
        }
        capInCharacters(&capped, 3);
        QString typed;
        QObject::connect(&capped, &QLineEdit::textEdited, &app,
                         [&typed](const QString& edited) { typed = edited; });
        for (int key = 0; key < 4; ++key) {
            capped.insert(grin);
        }
        const QString three = grin + grin + grin;
        const QString kind = password ? QStringLiteral("password") : QStringLiteral("one-line");
        if (capped.text() != three || typed != three) {
            fail(QStringLiteral("a %1 entry with /MaxLen 3 holds \"%2\" and said \"%3\" after four U+1F600")
                     .arg(kind, capped.text(), typed));
        }
        capped.clear();
        capped.insert(QStringLiteral("ab") + grin + grin);
        if (capped.text() != QStringLiteral("ab") + grin) {
            fail(QStringLiteral("a %1 entry with /MaxLen 3 holds \"%2\" after a paste of four characters")
                     .arg(kind, capped.text()));
        }
    }

    // 2392-Q12: the window takes a drop; a dropped web address is refused by name and opens
    // nothing, and a dropped file opens beside the document (ADR 4149).
    {
        const QString path = QString::fromUtf8(chosen.data(), static_cast<qsizetype>(chosen.size()));
        const std::size_t before = window.host_->documents().size();
        const auto drop = [&window](const QUrl& url) {
            QMimeData carried;
            carried.setUrls({url});
            const QPointF middle(window.width() / 2.0, window.height() / 2.0);
            QDragEnterEvent enter(middle.toPoint(), Qt::CopyAction, &carried, Qt::NoButton, Qt::NoModifier);
            QCoreApplication::sendEvent(&window, &enter);
            const bool offered = enter.isAccepted();
            QDropEvent dropped(middle, Qt::CopyAction, &carried, Qt::NoButton, Qt::NoModifier);
            QCoreApplication::sendEvent(&window, &dropped);
            return offered;
        };
        if (!window.acceptDrops()) {
            fail(QStringLiteral("the window does not accept drops"));
        }
        if (!drop(QUrl(QStringLiteral("https://example.com/a.pdf")))) {
            fail(QStringLiteral("a dragged web address was not offered the drop"));
        }
        if (!window.status_->text().contains(QStringLiteral("fetches nothing"))) {
            fail(QStringLiteral("a dropped web address said \"%1\"").arg(window.status_->text()));
        }
        if (window.host_->documents().size() != before) {
            fail(QStringLiteral("a dropped web address opened a document"));
        }
        // 2473-W09: a drop while a call into the host runs is refused out loud, not lost unsaid.
        window.busy_ = true;
        drop(QUrl::fromLocalFile(path));
        window.busy_ = false;
        // The terminal's copy waits for the host to be free; let it be said before the next drop.
        {
            QEventLoop settle;
            QTimer::singleShot(200, &settle, &QEventLoop::quit);
            settle.exec();
        }
        if (!window.status_->text().contains(QStringLiteral("Nothing dropped was opened"))) {
            fail(QStringLiteral("a file dropped while busy said \"%1\"").arg(window.status_->text()));
        }
        if (window.host_->documents().size() != before) {
            fail(QStringLiteral("a file dropped while busy opened a document"));
        }
        drop(QUrl::fromLocalFile(path));
        if (window.host_->documents().size() != before + 1) {
            fail(QStringLiteral("a dropped file left %1 documents open, not %2")
                     .arg(static_cast<qulonglong>(window.host_->documents().size()))
                     .arg(static_cast<qulonglong>(before + 1)));
        }
    }

    // A dialogue whose turn comes while a call into the host runs goes up once the host is free: a
    // question dropped here would hold every later one behind it (ADR 9741). A script's question
    // withdrawn by then leaves no dialogue to put up.
    {
        const auto wentUp = [&window](void (MainWindow::*ask)()) {
            window.busy_ = true;
            (window.*ask)();
            window.busy_ = false;
            bool up = false;
            QTimer look;
            look.setInterval(10);
            QEventLoop waiting;
            QObject::connect(&look, &QTimer::timeout, &waiting, [&up] {
                if (auto* dialogue = qobject_cast<QDialog*>(QApplication::activeModalWidget())) {
                    up = true;
                    dialogue->reject();
                }
            });
            look.start();
            QTimer::singleShot(500, &waiting, &QEventLoop::quit);
            waiting.exec();
            return up;
        };
        if (!wentUp(&MainWindow::askAQuestion)) {
            fail(QStringLiteral("a question asked while the host was in use never went up"));
        }
        // **A question takes no key that was there before it** (ADR 10370): Return before its first
        // picture, Return's repeat after, and then Return pressed at it, which is its answer.
        {
            bool early = false;
            bool repeated = false;
            bool pressed = false;
            QPointer<QDialog> asked;
            QTimer hand;
            hand.setInterval(0);
            int stage = 0;
            const auto press = [&asked](bool repeat) {
                QKeyEvent down(QEvent::KeyPress, Qt::Key_Return, Qt::NoModifier, QString(), repeat);
                QCoreApplication::sendEvent(asked, &down);
                return asked == nullptr || !asked->isVisible();
            };
            QObject::connect(&hand, &QTimer::timeout, &window, [&] {
                switch (stage) {
                case 0:
                    asked = qobject_cast<QDialog*>(QApplication::activeModalWidget());
                    if (asked == nullptr) {
                        return;
                    }
                    // A dialogue made and not yet painted, as the one just up is.
                    {
                        const PressedAt unpainted(*asked);
                        early = press(false);
                    }
                    asked->repaint();
                    stage = 1;
                    return;
                case 1:
                    repeated = press(true);
                    pressed = !repeated && press(false);
                    if (!pressed) {
                        asked->reject();
                    }
                    stage = 2;
                    return;
                default:
                    return;
                }
            });
            hand.start();
            window.askAQuestion();
            hand.stop();
            if (early) {
                fail(QStringLiteral("a question was answered by a key from before it was painted"));
            }
            if (repeated) {
                fail(QStringLiteral("a question was answered by the repeat of a key held down"));
            }
            if (!pressed) {
                fail(QStringLiteral("a question was not answered by a key pressed at it"));
            }
        }
        // **The second press of a double click answers nothing in a dialogue that has gone up since the
        // first** (ADR 10658), and one made there after that does.
        {
            bool painted = false;
            bool second = false;
            bool later = false;
            const auto press = [](QWidget* at, QEvent::Type type, quint64 when) {
                const QPointF where(2, 2);
                const auto held = type == QEvent::MouseButtonRelease ? Qt::NoButton : Qt::LeftButton;
                QMouseEvent hand(type, where, at->mapToGlobal(where), Qt::LeftButton, held, Qt::NoModifier);
                hand.setTimestamp(when);
                QCoreApplication::sendEvent(at, &hand);
            };
            press(&window, QEvent::MouseButtonPress, 100000);
            QTimer hand;
            hand.setInterval(0);
            QObject::connect(&hand, &QTimer::timeout, &window, [&] {
                auto* asked = qobject_cast<QDialog*>(QApplication::activeModalWidget());
                if (asked == nullptr) {
                    return;
                }
                // Painted first, and pressed at the next turn of the loop.
                if (!painted) {
                    asked->repaint();
                    painted = true;
                    return;
                }
                hand.stop();
                const QPointer<QPushButton> button = asked->findChild<QPushButton*>();
                press(button, QEvent::MouseButtonDblClick, 100050);
                press(button, QEvent::MouseButtonRelease, 100060);
                second = !asked->isVisible();
                if (!second) {
                    press(button, QEvent::MouseButtonPress, 200000);
                    press(button, QEvent::MouseButtonRelease, 200010);
                    later = !asked->isVisible();
                    asked->reject();
                }
            });
            hand.start();
            window.askAQuestion();
            if (second) {
                fail(QStringLiteral("a question was answered by the second press of a double click"));
            } else if (!later) {
                fail(QStringLiteral("a question was not answered by a click made at it"));
            }
        }
        // A press in the list a box of the dialogue opened is the dialogue's, so the button pressed soon after
        // it is heard (3442-C09); and a press that is not taken puts off none after it (3442-C08).
        {
            QDialog dialog;
            QVBoxLayout column(&dialog);
            QComboBox box;
            box.addItems({QStringLiteral("1"), QStringLiteral("2")});
            QPushButton button(QStringLiteral("Print"));
            column.addWidget(&box);
            column.addWidget(&button);
            const PressedAt only(dialog);
            dialog.show();
            // Painted at a turn of the loop, as a dialogue somebody sees is: before that it takes no press.
            QCoreApplication::processEvents();
            dialog.repaint();
            int clicks = 0;
            QObject::connect(&button, &QPushButton::clicked, &dialog, [&clicks] { ++clicks; });
            const auto press = [](QWidget* at, quint64 when) {
                const QPointF where(2, 2);
                for (const auto type : {QEvent::MouseButtonPress, QEvent::MouseButtonRelease}) {
                    const auto held =
                        type == QEvent::MouseButtonRelease ? Qt::NoButton : Qt::LeftButton;
                    QMouseEvent hand(type, where, at->mapToGlobal(where), Qt::LeftButton, held,
                                     Qt::NoModifier);
                    hand.setTimestamp(when);
                    QCoreApplication::sendEvent(at, &hand);
                }
            };
            box.showPopup();
            press(box.view()->viewport(), 300000);
            box.hidePopup();
            press(&button, 300100);
            if (clicks != 1) {
                fail(QStringLiteral("a button was not heard after a choice from a list"));
            }
            const auto within = static_cast<quint64>(QApplication::doubleClickInterval());
            clicks = 0;
            press(&window, 400000);
            press(&button, 400000 + within * 2 / 3);
            if (clicks != 0) {
                fail(QStringLiteral("a button took the second press of a double click"));
            }
            press(&button, 400000 + within * 4 / 3);
            if (clicks != 1) {
                fail(QStringLiteral("a press that was not taken put off the next"));
            }
        }
        // A person who hears the dialogue is told what it asks, and its words have a name (3442-C10).
        {
            QDialog dialog;
            const auto* words =
                scrolledWords(QStringLiteral("The host this goes to: a.example\nmore"), &dialog);
            if (words->accessibleName().isEmpty() ||
                dialog.accessibleDescription() != QStringLiteral("The host this goes to: a.example")) {
                fail(QStringLiteral("a question's words are not told: %1").arg(dialog.accessibleDescription()));
            }
        }
        // A document's words of any length leave what stands under them on the screen (ADR 10555).
        {
            const std::unique_ptr<QTextEdit> words(
                scrolledWords(QStringLiteral("word ").repeated(20000), nullptr));
            if (words->minimumSizeHint().height() > 400 || words->minimumHeight() > 400) {
                fail(QStringLiteral("a long question asks for a height of %1").arg(words->minimumHeight()));
            }
        }
        if (!wentUp(&MainWindow::askForAPassword)) {
            fail(QStringLiteral("a password asked for while the host was in use never went up"));
        }
        if (wentUp(&MainWindow::askForAScript)) {
            fail(QStringLiteral("a script's question that was withdrawn went up empty"));
        }
    }

    // 2392-Q01: a field rebuilt while its chooser is open is not written to. The rebuild is
    // `rebuildControls`' `deleteLater`, run inside the dialogue's own loop as a /Dur page turn
    // runs it; then the dialogue is answered with a file, as a person answers it.
    auto* entry = new QLineEdit(window.page_);
    const QPointer<QLineEdit> watched(entry);
    const QString path = QString::fromUtf8(chosen.data(), static_cast<qsizetype>(chosen.size()));
    QTimer::singleShot(0, &app, [entry] { entry->deleteLater(); });
    bool answered = false;
    QTimer answer;
    answer.setInterval(50);
    // A bound, so that a field never destroyed, or a chooser that will not take the answer, ends
    // the dialogue rather than the test's patience.
    int ticks = 0;
    QObject::connect(&answer, &QTimer::timeout, &app, [&answered, &watched, &ticks, path] {
        auto* modal = qobject_cast<QDialog*>(QApplication::activeModalWidget());
        if (modal == nullptr) {
            return;
        }
        auto* dialogue = qobject_cast<QFileDialog*>(modal);
        if (dialogue != nullptr && watched.isNull() && !answered) {
            answered = true;
            // Typed, as a person types a path: `selectFile` waits for the dialogue's file model,
            // which loads on a thread of its own.
            if (auto* typed = dialogue->findChild<QLineEdit*>(QStringLiteral("fileNameEdit"))) {
                typed->setText(path);
            }
            // QDialog's, which is public, reaching QFileDialog's override, which is not.
            modal->accept();
        } else if (++ticks > 100) {
            modal->reject();
        }
    });
    answer.start();
    const bool wrote = window.chooseFileInto(entry);
    answer.stop();
    if (!answered) {
        fail(QStringLiteral("the chooser was not answered after its field was destroyed"));
    } else if (wrote) {
        fail(QStringLiteral("the chooser wrote into a field destroyed while it was open"));
    }
    return failed;
}

rust::Vec<rust::String> uncounted_print_checks(rust::Box<Host> host, bool cancel)
{
    qputenv("QT_QPA_PLATFORM", "offscreen");
    qunsetenv("QT_QPA_PLATFORMTHEME");
    static char program[] = "pdf-viewer-qt-checks";
    static char* argv[] = {program, nullptr};
    static int argc = 1;
    QApplication app(argc, argv);

    rust::Vec<rust::String> failed;
    const auto fail = [&failed](const char* sentence) { failed.push_back(rust::String(sentence)); };

    MainWindow window(std::move(host));
    window.show();
    // What a person sees of the wait, looked at by the window's own loop: that this runs at all is
    // that the window is not blocked.
    int seen = 0;
    QTimer looking;
    QObject::connect(&looking, &QTimer::timeout, &window, [&window, &seen, cancel] {
        auto* counting = window.findChild<QProgressDialog*>();
        if (counting == nullptr || !counting->isVisible()) {
            return;
        }
        ++seen;
        if (cancel) {
            counting->cancel();
        }
    });
    looking.start(5);
    rust::Vec<std::size_t> pages;
    pages.push_back(0);
    const std::optional<QtPrintHold> hold = window.holdOnceCounted(pages);
    looking.stop();
    if (seen == 0) {
        fail("no dialogue stood while the pages were counted");
    }
    if (cancel) {
        if (hold) {
            fail("the job goes on after its cancel");
        }
        window.host_->print_stop_uncounted();
    } else if (!hold) {
        fail("the job is given up though its pages were answered for");
    } else if (hold->verdict != 1) {
        fail("the job is not held for the question its losses put");
    }
    if (window.findChild<QProgressDialog*>() != nullptr) {
        fail("the dialogue stands after the count");
    }
    window.host_->print_finish();
    const QString last = text(window.host_->status());
    if (cancel && !last.startsWith(QStringLiteral("nothing was printed"))) {
        fail("a job that was cancelled does not say that nothing was printed");
    }
    return failed;
}

rust::Vec<rust::String> form_checks(rust::Box<Host> host)
{
    // Offscreen, as `window_checks` is. The form is `window_checks.rs`'s `choices_form`, and the
    // numbers below are its fields' places in the page's /Annots.
    qputenv("QT_QPA_PLATFORM", "offscreen");
    qunsetenv("QT_QPA_PLATFORMTHEME");
    static char program[] = "pdf-viewer-qt-checks";
    static char* argv[] = {program, nullptr};
    static int argc = 1;
    QApplication app(argc, argv);

    rust::Vec<rust::String> failed;
    const auto fail = [&failed](const QString& sentence) {
        const QByteArray utf8 = sentence.toUtf8();
        failed.push_back(rust::String(utf8.constData(), static_cast<std::size_t>(utf8.size())));
    };
    const auto turn = [](int milliseconds) {
        QEventLoop loop;
        QTimer::singleShot(milliseconds, &loop, &QEventLoop::quit);
        loop.exec();
    };

    MainWindow window(std::move(host));
    window.show();
    window.activateWindow();
    constexpr std::size_t fields = 11;
    for (int look = 0; look < 250 && window.controls_.size() != fields; ++look) {
        turn(20);
    }
    if (window.controls_.size() != fields) {
        fail(QStringLiteral("%1 controls stand over the form").arg(window.controls_.size()));
        return failed;
    }
    const auto held = [&window](std::size_t at) { return text(window.host_->controls()[at].value); };
    const auto undo = [&window] {
        Busy guard(window.busy_);
        window.host_->key_at(static_cast<unsigned int>(Qt::Key_Z), false, false, false, 0, 0);
        window.applyUpdates();
    };

    // 3206-W21, 3215-A02: a drop-down whose field holds nothing shows nothing; its first option can
    // be chosen; and an undo of that choice shows nothing again.
    auto* country = qobject_cast<QComboBox*>(window.controls_[0]);
    auto* city = qobject_cast<QComboBox*>(window.controls_[1]);
    auto* title = qobject_cast<QComboBox*>(window.controls_[2]);
    if (country == nullptr || city == nullptr || title == nullptr || city->lineEdit() == nullptr) {
        fail(QStringLiteral("the form's combo boxes are not combo boxes"));
        return failed;
    }
    if (country->currentIndex() != -1 || !country->currentText().isEmpty()) {
        fail(QStringLiteral("a drop-down of no value shows \"%1\", option %2")
                 .arg(country->currentText())
                 .arg(country->currentIndex()));
    }
    // *Undo* says what it would take back, in its menu and on its button, and is dimmed with nothing
    // to take back (ADR 11256).
    const auto undoSays = [&window]() -> QStringList {
        for (std::size_t heading = 0; heading < window.commands_.size(); ++heading) {
            for (const QtCommandEntry& entry : window.host_->command_menu(heading)) {
                const QString label = text(entry.label);
                if (label == QLatin1String("Undo") || label.startsWith(QLatin1String("Undo:"))) {
                    return {label, text(entry.tip), QString::number(entry.enabled)};
                }
            }
        }
        return {};
    };
    const QStringList nothing = undoSays();
    if (nothing.value(0) != QLatin1String("Undo") || nothing.value(2) != QLatin1String("0")
        || nothing.value(1) != QLatin1String("There is no change to take back.")) {
        fail(QStringLiteral("with nothing changed, the entry says %1").arg(nothing.join(QLatin1Char('|'))));
    }
    country->setCurrentIndex(0);
    if (held(0) != QStringLiteral("a")) {
        fail(QStringLiteral("the first option chosen left the field holding \"%1\"").arg(held(0)));
    }
    const QStringList afterwards = undoSays();
    if (!afterwards.value(0).startsWith(QLatin1String("Undo: \"a\" in "))
        || !afterwards.value(1).startsWith(QLatin1String("Takes back: \"a\" in "))
        || afterwards.value(2) != QLatin1String("1")) {
        fail(QStringLiteral("with an option afterwards, the entry says %1").arg(afterwards.join(QLatin1Char('|'))));
    }
    undo();
    if (!held(0).isEmpty() || country->currentIndex() != -1) {
        fail(QStringLiteral("the choice undone, the field holds \"%1\" and the drop-down shows option %2")
                 .arg(held(0))
                 .arg(country->currentIndex()));
    }

    // Table 233 bit 19: a value that is no option is the box's text, and what is typed there does
    // not become an option of the list.
    if (city->currentIndex() != -1 || city->currentText() != QStringLiteral("z")) {
        fail(QStringLiteral("an editable box holding z shows \"%1\", option %2")
                 .arg(city->currentText())
                 .arg(city->currentIndex()));
    }
    city->setCurrentIndex(0);
    if (held(1) != QStringLiteral("a")) {
        fail(QStringLiteral("the editable box's first option left the field holding \"%1\"").arg(held(1)));
    }
    QLineEdit* line = city->lineEdit();
    city->setFocus();
    turn(20);
    if (!line->hasFocus()) {
        fail(QStringLiteral("the offscreen window gave its text box no keyboard, so typing was not checked"));
    } else {
        line->setCursorPosition(0);
        line->insert(QStringLiteral("x"));
        if (held(1) != QStringLiteral("xa") || line->cursorPosition() != 1) {
            fail(QStringLiteral("x typed before a: the field holds \"%1\" and the caret is at %2")
                     .arg(held(1))
                     .arg(line->cursorPosition()));
        }
        // 3215-A06: made again under the person's hands, as it is when a script rewrites its
        // options, the box keeps the characters, the caret and the keyboard, and the one beside it
        // is not touched.
        rust::Vec<std::uint32_t> one;
        one.push_back(1);
        {
            Busy guard(window.busy_);
            window.makeControlsAgain(one);
            window.placeControls();
        }
        turn(20);
        auto* made = qobject_cast<QComboBox*>(window.controls_[1]);
        if (made == nullptr || made == city || window.controls_[0] != country) {
            fail(QStringLiteral("not the one control asked for was made again"));
            return failed;
        }
        city = made;
        line = city->lineEdit();
        if (line->text() != QStringLiteral("xa") || line->cursorPosition() != 1 || !line->hasFocus()) {
            fail(QStringLiteral("the box made again holds \"%1\", its caret at %2, the keyboard %3")
                     .arg(line->text())
                     .arg(line->cursorPosition())
                     .arg(line->hasFocus() ? QStringLiteral("there") : QStringLiteral("elsewhere")));
        }
        QKeyEvent enter(QEvent::KeyPress, Qt::Key_Return, Qt::NoModifier, QStringLiteral("\r"));
        QCoreApplication::sendEvent(line, &enter);
        turn(20);
        if (city->count() != 2) {
            fail(QStringLiteral("Enter after typing left %1 options in the list").arg(city->count()));
        }
    }

    // 3206-W24: a value whose lines a producer ended with carriage returns is what the editor
    // already shows, so an update leaves the caret where the person put it.
    auto* lines = qobject_cast<QPlainTextEdit*>(window.controls_[6]);
    if (lines == nullptr) {
        fail(QStringLiteral("the multi-line field's control is not a QPlainTextEdit"));
        return failed;
    }
    QTextCursor caret = lines->textCursor();
    caret.setPosition(5);
    lines->setTextCursor(caret);
    window.placeControls();
    if (lines->textCursor().position() != 5) {
        fail(QStringLiteral("an update moved the caret from 5 to %1").arg(lines->textCursor().position()));
    }

    // 3206-W25: each control that is left for the window's own furniture commits its field, whose
    // validation refuses a value outside 5 to 10 and puts the 5 back.
    auto* memo = qobject_cast<QPlainTextEdit*>(window.controls_[3]);
    auto* drop = qobject_cast<QComboBox*>(window.controls_[4]);
    auto* list = qobject_cast<QListWidget*>(window.controls_[5]);
    if (memo == nullptr || drop == nullptr || list == nullptr) {
        fail(QStringLiteral("the validated fields' controls are not the kinds they were written as"));
        return failed;
    }
    window.find_->show();
    const auto holds = [&window, &held](std::size_t at) {
        const rust::Vec<std::uint32_t> chosen = window.host_->control_selection(at);
        return at == 5 ? (chosen.size() == 1 && chosen[0] == 0) : held(at) == QStringLiteral("5");
    };
    const auto leaves = [&](std::size_t at, const QString& what, const std::function<void()>& change) {
        window.controls_[at]->setFocus();
        turn(20);
        change();
        if (holds(at)) {
            fail(QStringLiteral("a change to %1 did not reach its field").arg(what));
        }
        window.needle_->setFocus();
        turn(20);
        if (!holds(at)) {
            fail(QStringLiteral("%1 left for the find bar did not commit: it holds \"%2\"").arg(what, held(at)));
        }
    };
    leaves(3, QStringLiteral("a multi-line field"), [memo] { memo->setPlainText(QStringLiteral("1")); });
    leaves(4, QStringLiteral("a drop-down"), [drop] { drop->setCurrentIndex(2); });
    leaves(5, QStringLiteral("a list"), [list] { list->setCurrentRow(2); });

    // ADR 2756: Escape abandons what was typed, in a text of several lines as in one.
    memo->setFocus();
    turn(20);
    memo->setPlainText(QStringLiteral("7"));
    QKeyEvent escape(QEvent::KeyPress, Qt::Key_Escape, Qt::NoModifier);
    QCoreApplication::sendEvent(memo, &escape);
    turn(20);
    if (!holds(3) || memo->hasFocus()) {
        fail(QStringLiteral("Escape left the multi-line field holding \"%1\", the keyboard %2")
                 .arg(held(3))
                 .arg(memo->hasFocus() ? QStringLiteral("still in it") : QStringLiteral("on the page")));
    }

    // Two options of one text differ in their place, and the text of an unanswered box is empty: an
    // option with an empty label is chosen all the same.
    title->setCurrentIndex(0);
    const rust::Vec<std::uint32_t> chosen = window.host_->control_selection(2);
    if (chosen.size() != 1 || chosen[0] != 0) {
        fail(QStringLiteral("an option with an empty label was chosen and the field took nothing"));
    }

    // 3224-S02: a value the file states past its /MaxLen of 4 stands whole in its control, which
    // takes no fifth character of a person's, and the field keeps what it held.
    auto* code = qobject_cast<QLineEdit*>(window.controls_[7]);
    auto* note = qobject_cast<QPlainTextEdit*>(window.controls_[8]);
    if (code == nullptr || note == nullptr) {
        fail(QStringLiteral("the limited fields' controls are not the kinds they were written as"));
        return failed;
    }
    // The second states a carriage return, which its editor spells a line feed: the field keeps its
    // own, however the two are compared.
    const auto over = [&fail, &held](std::size_t at, const QString& shows, const QString& after) {
        const QString stated = at == 8 ? QStringLiteral("abc\rdefg") : QStringLiteral("abcdefgh");
        if (shows != asPlainText(stated) || held(at) != stated) {
            fail(QStringLiteral("past its /MaxLen, control %1 shows \"%2\" of \"%3\" %4")
                     .arg(at).arg(shows, held(at), after));
        }
    };
    over(7, code->text(), QStringLiteral("as opened"));
    over(8, typedIn(note), QStringLiteral("as opened"));
    code->setFocus();
    turn(20);
    code->setCursorPosition(2);
    code->insert(QStringLiteral("x"));
    over(7, code->text(), QStringLiteral("after a refused character"));
    QTextCursor inside = note->textCursor();
    inside.setPosition(2);
    note->setTextCursor(inside);
    note->insertPlainText(QStringLiteral("x"));
    over(8, typedIn(note), QStringLiteral("after a refused character"));

    // 3224-S05: a drop-down says a value that is none of its options, and chooses none.
    auto* size = qobject_cast<QComboBox*>(window.controls_[9]);
    if (size == nullptr || size->currentIndex() != -1
        || size->placeholderText() != QStringLiteral("z")) {
        fail(QStringLiteral("a drop-down holding z, which is no option, shows \"%1\", option %2")
                 .arg(size == nullptr ? QString() : size->placeholderText())
                 .arg(size == nullptr ? -2 : size->currentIndex()));
    }

    // The box of a note: its field holds the note's words, a no-break space and the file's own breaks
    // are still themselves after a key (3174-H24, 3419-C03), and an undo is shown in it.
    const auto keeps = [&fail](const QString& what, const QString& holds, const QString& expected) {
        if (holds != expected) {
            fail(QStringLiteral("after a key, %1 holds \"%2\"")
                     .arg(what, QString::fromLatin1(holds.toUtf8().toPercentEncoding())));
        }
    };
    const auto at = [&](auto done) {
        {
            Busy guard(window.busy_);
            done();
            window.applyUpdates();
        }
        turn(20);
    };
    const auto typing = [&]() -> QPlainTextEdit* {
        return window.noteBox_ == nullptr ? nullptr
                                          : qobject_cast<QPlainTextEdit*>(window.noteBox_->field());
    };
    const auto change = [&] { at([&] { window.host_->note_box_press(2); }); };
    std::vector<std::pair<std::uint32_t, std::uint16_t>> notes;
    for (const QtPopup& popup : window.host_->popups(9.0F)) {
        notes.emplace_back(popup.number, popup.generation);
    }
    const QStringList opened{QStringLiteral("a\u00A0b\rc"), QStringLiteral("a\u2028b\u2029c")};
    for (qsizetype nth = 0; nth < opened.size(); ++nth) {
        if (static_cast<std::size_t>(nth) >= notes.size()) {
            fail(QStringLiteral("the page has fewer notes than it states"));
            return failed;
        }
        const auto [number, generation] = notes[static_cast<std::size_t>(nth)];
        at([&, number = number, generation = generation] { window.host_->open_note(number, generation); });
        change();
        if (typing() == nullptr) {
            fail(QStringLiteral("the note's box has no field to change its words in"));
            return failed;
        }
        typing()->moveCursor(QTextCursor::End);
        typing()->insertPlainText(QStringLiteral("d"));
        at([&] { window.host_->note_box_press(3); });
        change();
        keeps(QStringLiteral("the note"), text(window.host_->note_box().field_text),
              opened[nth] + QStringLiteral("d"));
        at([&] { window.host_->note_box_leave(); });
        undo();
        change();
        keeps(QStringLiteral("the note after an undo"),
              text(window.host_->note_box().field_text), opened[nth]);
        at([&] { window.host_->note_box_leave(); });
        at([&] { window.host_->note_box_leave(); });
        if (window.noteBox_ != nullptr) {
            fail(QStringLiteral("the box stays up after Escape"));
        }
    }
    auto* breaks = qobject_cast<QPlainTextEdit*>(window.controls_[10]);
    if (breaks == nullptr) {
        fail(QStringLiteral("the last field's control is not a QPlainTextEdit"));
        return failed;
    }
    breaks->moveCursor(QTextCursor::End);
    breaks->insertPlainText(QStringLiteral("d"));
    keeps(QStringLiteral("the field"), held(10), QStringLiteral("a\u2028b\u2029c\u2028d"));

    // ADR 11251: on a page turned on its side the page draws the words, and a control over them is
    // seen while it has the keyboard, lying along the longer side of its field.
    QAction* left = theLineToTurnLeft(window);
    if (left == nullptr) {
        fail(QStringLiteral("no command turns the view to the left"));
        return failed;
    }
    left->trigger();
    turn(100);
    QWidget* field = window.controls_[7];
    window.page_->setFocus();
    turn(20);
    if (field->graphicsEffect() == nullptr || field->width() >= field->height()) {
        fail(QStringLiteral("a field on its side is %1 by %2 with its upright words in sight")
                 .arg(field->width())
                 .arg(field->height()));
    }
    field->setFocus();
    turn(20);
    if (field->graphicsEffect() != nullptr || field->width() <= field->height()) {
        fail(QStringLiteral("a field typed into on a turned page is %1 by %2, or unseen")
                 .arg(field->width())
                 .arg(field->height()));
    }
    // ADR 11457: a number typed at once behind the key for the page's field is whole in it, and a word
    // typed at once behind Alt and Q in the list of commands. The keys come to the window's own
    // `QWindow`, as the platform tells them, and none waits for the event loop.
    const auto types = [&window](int key, Qt::KeyboardModifiers held, const QString& text) {
        QKeyEvent press(QEvent::KeyPress, key, held, text);
        QCoreApplication::sendEvent(window.windowHandle(), &press);
        QKeyEvent let(QEvent::KeyRelease, key, held, text);
        QCoreApplication::sendEvent(window.windowHandle(), &let);
    };
    window.page_->setFocus();
    turn(20);
    types(Qt::Key_N, Qt::ControlModifier | Qt::ShiftModifier, {});
    types(Qt::Key_4, Qt::NoModifier, QStringLiteral("4"));
    types(Qt::Key_0, Qt::NoModifier, QStringLiteral("0"));
    turn(200);
    if (window.pageEntry_->text() != QStringLiteral("40")) {
        fail(QStringLiteral("40 typed at once left the page's field holding \"%1\"").arg(window.pageEntry_->text()));
    }
    window.page_->setFocus();
    turn(20);
    QString asked;
    QTimer::singleShot(300, &window, [&asked] {
        if (auto* dialogue = qobject_cast<QDialog*>(QApplication::activeModalWidget())) {
            asked = dialogue->findChild<QLineEdit*>()->text();
            dialogue->reject();
        }
    });
    types(Qt::Key_Q, Qt::AltModifier, QStringLiteral("q"));
    types(Qt::Key_Z, Qt::NoModifier, QStringLiteral("z"));
    types(Qt::Key_O, Qt::NoModifier, QStringLiteral("o"));
    turn(500);
    if (asked != QStringLiteral("zo")) {
        fail(QStringLiteral("\"zo\" typed at once left the list of commands holding \"%1\"").arg(asked));
    }
    // Alt and Q in a field opens the list of commands and types nothing.
    auto* typed = qobject_cast<QLineEdit*>(window.controls_[7]);
    typed->setFocus();
    turn(20);
    const QString before = typed->text();
    bool listed = false;
    QTimer::singleShot(200, &window, [&listed] {
        if (auto* dialogue = qobject_cast<QDialog*>(QApplication::activeModalWidget())) {
            listed = true;
            dialogue->reject();
        }
    });
    QKeyEvent commands(QEvent::KeyPress, Qt::Key_Q, Qt::AltModifier, QStringLiteral("q"));
    QCoreApplication::sendEvent(typed, &commands);
    turn(400);
    if (!listed || typed->text() != before) {
        fail(QStringLiteral("Alt and Q in a field %1 the list of commands, the field holding \"%2\"")
                 .arg(listed ? QStringLiteral("opened") : QStringLiteral("did not open"), typed->text()));
    }
    return failed;
}

} // namespace quorra_qt
