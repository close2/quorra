// The Qt half of the second native host: four classes, and moc runs over this file.
//
// Everything here is a *widget* decision. What a key means, what a row does, which control a
// field is and what value a check box takes are all on the Rust side, in `src/keys.rs`,
// `src/host.rs` and `viewer-host` — so that the two native hosts can be seen to agree about the
// clauses and to differ only in the toolkit. ADR 0246.
#pragma once

#include <cstdint>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <vector>

#include <QAbstractItemModel>
#include <QAccessible>
#include <QHash>
#include <QAbstractListModel>
#include <QComboBox>
#include <QListView>
#include <QFileSystemWatcher>
#include <QFrame>
#include <QImage>
#include <QJsonObject>
#include <QMainWindow>
#include <QPixmap>
#include <QPoint>
#include <QPointer>
#include <QString>
#include <QStringList>
#include <QSyntaxHighlighter>
#include <QTextCharFormat>
#include <QVector>
#include <QWidget>

#include "early_keys.h"
#include "message_line.h"
#include "page_list.h"
#include "ribbon.h"
#include "settings.h"
#include "smaller.h"
#include "viewer-qt/src/bridge.cxx.h"

class QTextDocument;

class QLabel;
class QLineEdit;
class QPlainTextEdit;
class QProgressBar;
class QListView;
class QSlider;
class QSplitter;
class QStackedWidget;
class QTabWidget;
class QTimer;
class QBoxLayout;
class QToolBar;
class QTreeView;

namespace quorra_qt {

class NoteView;
class NoteBox;
class StripView;
class MarkedBar;
class ToolButton;
class ToolStrip;

/// A combo box whose drop-down list is displayed at the core's grant and not at the press
/// (ADR 2791).
///
/// **`showPopup` is Qt's moment before the list shows**, and the one the toolkit documents for
/// overriding: a click on the arrow and the key sequence (Alt + Down, F4) both reach it, while
/// Enter in an editable combo box commits its text and does not. So it is XFA 3.3 page 392's
/// `preOpen` moment exactly: the request goes to the core, which runs the form's `preOpen`
/// scripts, and the list is shown when `QtUpdate::list_opens` names this control, after which
/// `opened` runs page 392's `postOpen`. Plain C++ rather than a `Q_OBJECT`, because it adds no
/// signal.
class DropDown : public QComboBox
{
public:
    DropDown(QWidget* parent, std::function<void()> asking, std::function<void()> opened)
        : QComboBox(parent), asking_(std::move(asking)), opened_(std::move(opened))
    {
    }

    /// Displays the list the core granted.
    void showGranted()
    {
        granted_ = true;
        showPopup();
    }

    void showPopup() override
    {
        if (!granted_) {
            asking_();
            return;
        }
        granted_ = false;
        QComboBox::showPopup();
        opened_();
    }

private:
    std::function<void()> asking_;
    std::function<void()> opened_;
    bool granted_ = false;
};

class CommentsPanel;
class FindsPanel;

/// One of `viewer-core`'s three panel answers, as a Qt item model.
///
/// **This is the shape Qt demanded that GTK did not.** `GtkTreeListModel` asks a closure for a
/// row's children the moment a person opens it, so `viewer-gtk` never builds a subtree nobody
/// looked at. `QAbstractItemModel` must answer `index`, `parent` and `rowCount` for any node at
/// any moment and must give every node an identity that outlives a `QModelIndex`, so the whole
/// tree is built up front and every node keeps a stable slot in `nodes_`. The rows arrive
/// flattened for exactly that reason. ADR 0246.
class PanelModel : public QAbstractItemModel
{
    Q_OBJECT

public:
    explicit PanelModel(QObject* parent = nullptr);

    /// Replaces every row. The whole model resets, because a new document is a new tree.
    void setRows(const rust::Vec<QtRow>& rows);

    /// Moves the switches to the states these rows give them, and answers whether that was all it
    /// took: false for another list, which `setRows` replaces. The view keeps what a person opened
    /// and how far they scrolled, which a reset would lose. ADR 9769.
    bool follow(const rust::Vec<QtRow>& rows);

    /// Where §12.3.6's preview pictures come from, for the one panel that has them.
    ///
    /// A model asks `data` for the rows a view is laying out and no others, so this is what makes
    /// a collection's previews demand-driven: an embedded document is opened when its row is
    /// drawn, never in a loop over the collection. ADR 1251.
    void setHost(const Host* host);

    /// Which flattened row a model index names, or -1.
    int flatRow(const QModelIndex& index) const;

    /// Which model index a flattened row is at, so that §12.3.3's `/Count` can open it.
    QModelIndex indexOfFlatRow(int flat) const;

    /// The `/EmbeddedFiles` key of a flattened row, or empty for a row that is not a file.
    ///
    /// What §12.3.6's scatter places a thumbnail by, and the one thing about a collection's row
    /// that the view needs and the model's roles do not carry.
    QString keyOfFlatRow(int flat) const;

    /// Whether a flattened row is a line of *What I Changed*, or is beneath one: it has the panel's
    /// whole width, and its second line under the first.
    bool isBeneath(int flat) const;

    /// The flattened row of the line of that list called `key`, or -1.
    int flatRowOfKey(const QString& key) const;

    /// Whether a small picture of its place stands beside a flattened row.
    bool isPictured(int flat) const;

    /// Other pictures than before stand beside those rows: asks the host for them again.
    void stepsMoved();

    /// The name of the line of that list `index` is or is beneath, or empty.
    QString lineOf(const QModelIndex& index) const;

    QModelIndex index(int row, int column, const QModelIndex& parent) const override;
    QModelIndex parent(const QModelIndex& child) const override;
    int rowCount(const QModelIndex& parent) const override;
    int columnCount(const QModelIndex& parent) const override;
    QVariant data(const QModelIndex& index, int role) const override;
    QVariant headerData(int section, Qt::Orientation orientation, int role) const override;
    bool setData(const QModelIndex& index, const QVariant& value, int role) override;
    Qt::ItemFlags flags(const QModelIndex& index) const override;

Q_SIGNALS:
    /// §8.11.4.3: a person moved a group's switch.
    void switched(int flatRow, bool on);
    /// *About*: a person typed `words` into the line the row became, and pressed Enter or went on.
    void typed(int flatRow, const QString& words);

private:
    /// One node of the tree, holding its place rather than its data.
    struct Node
    {
        /// Which row of `rows_` this is; -1 for the invisible root.
        int flat;
        /// Which node is above it; -1 for the root.
        int parent;
        /// Which nodes are under it, in order.
        std::vector<int> children;
    };

    /// The node a model index names, or nullptr.
    const Node* nodeAt(const QModelIndex& index) const;

    /// The picture for one row: the attachment's own where §12.3.6 asks for one and the file
    /// states it, and the icon theme's for the kind otherwise.
    QPixmap pictureFor(const QtRow& row) const;

    /// The picture beside a line of *What I Changed*, or the empty room for it.
    QPixmap stepFor(int flat) const;

    /// Where the previews come from, and the pictures of what was changed; null for the other panels.
    const Host* host_ = nullptr;

    /// The previews already decoded, by `/EmbeddedFiles` key.
    ///
    /// Mutable because `data` is const and a cache is not part of what the model *says*; bounded
    /// by `kept_miniatures`, which is `viewer_host::KEPT_MINIATURES` asked for across the bridge
    /// rather than written down a second time. A file that states no picture is held as one, so
    /// the same embedded document is not opened again on the next paint.
    mutable QHash<QString, QPixmap> previews_;

    /// The pictures of what was changed, by row, as `data` asked for them since they last moved.
    mutable QHash<int, QPixmap> steps_;

    std::vector<Node> nodes_;
    std::vector<QtRow> rows_;
    std::vector<int> nodeOfFlat_;
    /// ISO 32000-2 Table 155's `/N` for each schema column, or empty for a panel with none.
    std::vector<QString> headings_;
};

/// ISO 32000-2 §12.3.4's panel as a Qt item model: one row per page, and the miniature it states.
///
/// > An interactive PDF processor may display these images on the screen, allowing the user to
/// > navigate to a page by clicking its thumbnail image
///
/// **The rows are virtual, and that is a requirement rather than a technique.** `CLAUDE.md` section 2
/// forbids thumbnail generation on the launch path by name, and `viewer_core::Query::Thumbnail`
/// answers one page at a time so that a host can obey it. A `QAbstractListModel` is asked for the
/// rows a view is laying out and no others, so the decode happens in `data` and nowhere else:
/// opening this tab on a thousand-page document asks for the dozen rows on the screen.
///
/// What is kept afterwards is bounded by `viewer_host::KEPT_MINIATURES`, asked for across the
/// bridge rather than written down here — a decoded miniature is tens of kilobytes and a reader
/// who scrolls a thousand pages would otherwise leave the window holding all of them. Eviction is
/// by distance from the row last asked for rather than by age, for the reason a panel is scrolled:
/// what a view wants next is next to what it just wanted.
/// ISO 32000-2 §12.3.6's `FreeForm` surface: a `QListView` whose item positions a program may set.
///
/// `QListView::setPositionForIndex` is protected, so placing an item is a thing only a subclass can
/// do — and placing items is the whole of what this layout is: "thumbnails for each item in the
/// collection contents are displayed at a random location on the view". Everything else about the
/// view is `QListView`'s. ADR 1251.
class ScatterView : public QListView
{
    Q_OBJECT

public:
    using QListView::QListView;

    /// Puts one item where `viewer_host::panel::scattered` said.
    void place(const QPoint& at, const QModelIndex& index) { setPositionForIndex(at, index); }
};

class PageModel : public QAbstractListModel
{
    Q_OBJECT

public:
    /// What one row needs, or nothing at all where the host could not be asked.
    ///
    /// The empty answer is the re-entrancy case and only that: `data` can be called while a call
    /// into the host is running, and a second one would be two borrows of one `rust::Box`. Such a
    /// row is drawn from its number and **not cached**, so the next lay-out asks again.
    using Fetch = std::function<std::optional<QtPage>(int)>;

    PageModel(Fetch fetch, int kept, QObject* parent = nullptr);

    /// How many pages the document has. Rows come and go at the end, so that the list stays where it is
    /// scrolled to, and every row is asked for again.
    void setCount(int count);

    /// The longer side of a page as it is shown, in logical pixels of a screen with `ratio` to one, where
    /// as many as `inSight` may be seen at once.
    void setSide(int side, qreal ratio, int inSight);

    /// There is another picture of each of these pages.
    void picturesCame(const std::vector<int>& rows);

    int rowCount(const QModelIndex& parent) const override;
    QVariant data(const QModelIndex& index, int role) const override;

private:
    /// The square every page is shown in, with `picture` in its middle, or with an empty sheet.
    QPixmap inASquare(const QImage& picture, int* wide) const;

    /// One row, once it has been asked for.
    struct Held
    {
        /// §12.4.2's label for the page.
        QString label;
        /// The page in the middle of its square, or an empty sheet while there is no picture of it.
        QPixmap picture;
        /// How wide the page is in it, in logical pixels.
        int wide = 0;
    };

    /// This row, asking for it if it is not held and dropping the furthest if that goes over the
    /// bound. `nullptr` where the host refused, which is the re-entrancy case above.
    const Held* held(int row) const;

    Fetch fetch_;
    int kept_;
    /// What `kept_` is at least.
    int least_;
    int side_ = 140;
    qreal ratio_ = 1.0;
    int count_ = 0;
    /// Ordered, so that the two ends are the two candidates for "furthest from here"; `mutable`
    /// because `data` is const and a demand-driven model is the reason this class exists.
    mutable std::map<int, Held> held_;
};

/// The layer the interactive chrome is drawn on: over the page, over the controls, under nothing.
///
/// `Qt::WA_TransparentForMouseEvents` is what keeps a click on a `QLineEdit` underneath from
/// landing here instead — the same job `gtk_widget_set_can_target(FALSE)` does in the other host,
/// and both toolkits have an answer for it because both need one.
class ChromeOverlay : public QWidget
{
    Q_OBJECT

public:
    explicit ChromeOverlay(QWidget* parent);

    /// What to draw, in device pixels of the viewport.
    ///
    /// `matches` is every occurrence of the find bar's string on this page and `selection` is the
    /// one a person is on — two lists rather than one, because they say different things and are
    /// drawn in different weights of the same platform colour. `highlights` is Annex O's, which
    /// says how the document was opened rather than what is being done to it now.
    void setShapes(QVector<QtQuad> selection, QVector<QtQuad> matches, QVector<QtQuad> highlights,
                   QVector<QtQuad> focus, QVector<QPointF> measuring, QVector<QtQuad> held,
                   qreal scale);
    /// The frames and leaders of the signature layer, and the shade while a card is open.
    void setOver(QtOver over);

protected:
    void paintEvent(QPaintEvent* event) override;

private:
    QVector<QtQuad> selection_;
    QVector<QtQuad> matches_;
    QVector<QtQuad> highlights_;
    QVector<QtQuad> focus_;
    /// ISO 32000-2 12.9's traced path — the points a person has put down while measuring.
    ///
    /// The rubber band. The clause states no state for a viewer to be in, so the points are the
    /// host's and what they look like is this platform's; Query::Measure answers what they mean
    /// and never sees a pixel of this. ADR 1264.
    QVector<QPointF> measuring_;
    /// The annotation a person holds to delete, move or resize, with a handle at each corner.
    QVector<QtQuad> held_;
    QtOver over_{};
    qreal scale_ = 1.0;
};

/// One of ISO 32000-2 §12.5.6.14's popup windows, as real Qt window furniture.
///
/// The clause gives a popup "no appearance stream or associated actions of its own", so there is
/// nothing of it in the page's pixels: what a window *looks* like is the platform's, which is why
/// `viewer-core` answers a rectangle and three strings and why this is a `QFrame` rather than
/// something painted on the chrome overlay. The three texts and the box are
/// `viewer_host::popup`'s, shared with the other two hosts; the frame, the fonts and the palette
/// are Qt's.
class PopupWindow : public QFrame
{
    Q_OBJECT

public:
    /// Builds one window from what the host answered. Placed by the caller with `setGeometry`.
    /// `pressed` runs when a person presses the window (ADR 11354).
    PopupWindow(const QtPopup& window, QWidget* parent, std::function<void()> pressed);

protected:
    /// The paper is the palette's; the one-pixel edge is drawn here, over it (ADR 1466).
    void paintEvent(QPaintEvent* event) override;
    /// A press puts the comment's box up.
    void mousePressEvent(QMouseEvent* event) override;

private:
    /// What a press does.
    std::function<void()> pressed_;
    /// The note's view, from Table 172's `/RC` or from `/Contents`, where the window's text is a
    /// note a person may retype or is drawn from runs.
    NoteView* note_ = nullptr;
    /// `viewer_host::popup::EDGE`.
    QColor edge_;
};

/// A note's text as a popup window draws it: Table 172's `/RC` as a `QTextDocument` built format
/// by format from the runs the host answered (ADR 1666), or Table 166's `/Contents` as a plain
/// one, laid out at the widget's width.
///
/// Not a `QLabel`, because a label takes rich text as markup and Qt's CSS reader states no font
/// scale — a document built through `QTextCursor` takes `QTextCharFormat::setFontStretch` — and
/// because a label answers no point for a character, where a document's layout says which
/// character a press is on, so a plain note's editor starts there too (ADR 1782).
class NoteView : public QWidget
{
public:
    /// Builds the document from `paragraphs`, set in `font` where a run states nothing.
    NoteView(const rust::Vec<QtRichParagraph>& paragraphs, const QFont& font, QWidget* parent);
    /// Builds the document from `plain`, set in `font`.
    NoteView(const QString& plain, const QFont& font, QWidget* parent);
    ~NoteView() override;

protected:
    /// Lays the document out at the widget's width, inside its padding, and draws it.
    void paintEvent(QPaintEvent* event) override;
    /// Hands each right-to-left paragraph its stops again for the new width (ADR 1690).
    void resizeEvent(QResizeEvent* event) override;

private:
    /// One paragraph read right to left whose tabs reach stops: Qt measures a stop in such a
    /// block from its start edge, the right, so the stops `viewer_host::popup::tab_stops` placed
    /// from the left margin are kept here and set as distances from that edge at each width.
    struct Leftward {
        /// The paragraph's block in `document_`.
        int block;
        /// Its indent from the right edge, in the document's pixels.
        qreal indent;
        /// Its stops from the left margin, nearest it first, in the document's pixels, each with
        /// `QtTab::side`.
        std::vector<std::pair<qreal, std::uint8_t>> stops;
    };

    /// One stop of a paragraph whose tabs reach a leader, as `QtTab` carried it, in the
    /// document's pixels.
    struct LeaderStop {
        /// Its distance from the paragraph's left margin.
        qreal at;
        /// `QtTab::leader`: 0 nothing, 1 full stops, 2 a rule, 3 `content`.
        std::uint8_t kind;
        /// `leaderPatternWidth`, 0 where none is stated.
        qreal width;
        /// `QtTab::rule_style`.
        std::uint8_t ruleStyle;
        /// A rule's thickness, below zero where none is stated.
        qreal ruleThickness;
        /// What a content leader repeats.
        QString content;
    };

    /// One paragraph with a leader before one of its stops, which Qt's tab list has no fill for:
    /// painted over the laid-out block by `paintLeaders` (ADR 1722).
    struct Leadered {
        /// The paragraph's block in `document_`.
        int block;
        /// Whether it reads right to left, the direction its tabs reach in.
        bool rightToLeft;
        /// Its stops, nearest the left margin first.
        std::vector<LeaderStop> stops;
    };

    /// Sets every `leftward_` paragraph's stops for a document `inner` pixels wide.
    void handLeftwardTabs(qreal inner);
    /// Paints each `leadered_` paragraph's leaders over the document as laid out, in the
    /// document's own coordinates.
    void paintLeaders(QPainter& painter) const;

    /// The note, owned here.
    QTextDocument* document_;
    /// The paragraphs whose stops depend on the width.
    std::vector<Leftward> leftward_;
    /// The paragraphs whose tabs may reach a leader.
    std::vector<Leadered> leadered_;
    /// The width they were last handed for, or below zero before the first.
    qreal handedFor_ = -1.0;
};

/// The page's pixels, the form's controls, and the chrome over both.
///
/// A plain `QWidget` with no layout is Qt's `GtkFixed`: children are placed by `setGeometry` at
/// the rectangles §12.7's widgets state, and the page is painted underneath them.
class PageArea : public QWidget
{
    Q_OBJECT

public:
    explicit PageArea(QWidget* parent = nullptr);

    /// The frames to paint, each with the rectangle of the viewport it fills.
    ///
    /// A list since Table 29's `/PageLayout` was obeyed: `OneColumn` puts several pages in one
    /// window, and each of them is a raster of its own placed by the viewer. The rectangle is the
    /// image's own size except where the image is a page's last frame from before a zoom, which
    /// fills the extent the page has now until its frame lands (`viewer_host::stand_in`, ADR 1843).
    void setFrames(QList<QPair<QImage, QRectF>> frames);

    /// The layer the chrome is drawn on, kept last in the child order.
    ChromeOverlay* chrome() const { return chrome_; }

    /// Optional diagnostic identity; no native window identifier or rendering state.
    void probeRecord(const char* kind, QJsonObject fields = {}) const;
    void probeGeometry();

    /// Says the viewport's size as it is now, whether or not it was said before — for a size the
    /// window could not tell the host when it changed (ADR 2345).
    void tellSize();

Q_SIGNALS:
    /// The viewport changed size, in device pixels.
    void resizedTo(unsigned int width, unsigned int height, float scale);
    /// The pointer moved or a button changed: 0 moved, 1 pressed, 2 dragged, 3 released.
    void pointerAt(float x, float y, unsigned char action, quint64 sequence);
    /// The wheel turned away from the person: in logical pixels where `pixels`, otherwise in
    /// notches, which the host carries until they complete one (ADR 2274).
    void scrolledBy(float dx, float dy, bool pixels, quint64 sequence);
    /// Control and the wheel: `amount` turned away from the person, in notches or — where
    /// `pixels` — in pixels, about the pointer at `(x, y)` in device pixels of the viewport.
    void wheelZoomed(float amount, bool pixels, float x, float y, quint64 sequence);
    /// A person asked for the menu of what is at `at`, in the page's own pixels, or `byKey` of what
    /// the keyboard is on.
    void menuAsked(const QPointF& at, const QPoint& global, bool byKey);

protected:
    void paintEvent(QPaintEvent* event) override;
    void resizeEvent(QResizeEvent* event) override;
    void mousePressEvent(QMouseEvent* event) override;
    void mouseMoveEvent(QMouseEvent* event) override;
    void mouseReleaseEvent(QMouseEvent* event) override;
    void wheelEvent(QWheelEvent* event) override;
    void contextMenuEvent(QContextMenuEvent* event) override;
    /// A device-pixel ratio that changes with no change of size is a new viewport too.
    bool event(QEvent* event) override;
    /// Declines Qt's own focus chain, so that Tab on the page — and in a control over it, which
    /// asks its parent — reaches the window's key handler and walks §12.5.1's annotations.
    bool focusNextPrevChild(bool next) override;

private:
    /// One pointer event, in the device pixels the boundary speaks.
    void report(const QPointF& at, unsigned char action, quint64 sequence = 0);

    QList<QPair<QImage, QRectF>> frames_;
    ChromeOverlay* chrome_;
    bool pressed_ = false;
    /// A finger's or a pen's press begins: the page is told of it once it is known not to be a long
    /// one, which asks for a menu and leaves the marked words marked. Answers whether it is one.
    bool restBegins(const QMouseEvent* event);
    /// The pointer went on to `to`, or was lifted there. Answers whether the page is told.
    bool restGoesOn(const QPointF& to, bool lifted);
    /// Where such a press waits.
    std::optional<QPointF> restsAt_;
    /// Whether the press became a menu, and is none of the page's.
    bool spent_ = false;
    /// Made at the first such press.
    QTimer* hold_ = nullptr;
    quint64 probeWindow_ = 0;
    quint64 probeSequence_ = 0;
    quint64 probeGeometrySequence_ = 0;
    /// Tells the core the viewport the widget has now, in device pixels, where it changed.
    void viewportChanged();
    /// Whether the viewport the core holds is the window's settled one: on Wayland the first
    /// size Qt states precedes the compositor's first configure, at the output's whole-number
    /// scale, and is held back until a later size or scale replaces it or the first paint shows
    /// it stands (ADR 2267).
    bool settled_ = false;
    /// A first Wayland size held back, and the scale it was stated at.
    bool held_ = false;
    QSize heldSize_;
    qreal heldScale_ = 0.0;
    /// What the core was last told, so a repeated statement is not sent twice.
    QSize toldDevice_;
    qreal toldScale_ = 0.0;
    /// Whether `PDFVIEWER_ZOOM_DRIVE`'s notches were scheduled, which the first frame does once.
    bool driveArmed_ = false;
    /// Posts one of `PDFVIEWER_ZOOM_DRIVE`'s notches and schedules the next while `left` remain.
    void driveNotch(int index, int left);
};

/// The line of the menu *View* that turns the view to the left, for the checks.
QAction* theLineToTurnLeft(QWidget& window);

/// The window: a splitter, `viewer_host::Tab`'s panels, a page, a status bar, and the host.
///
/// It observes whether an assistive technology is listening, because a placed control's name is
/// set as text for one only while one is (ADR 4762).
class MainWindow : public QMainWindow, public QAccessible::ActivationObserver
{
    Q_OBJECT

public:
    /// Takes the host. C++ owns it for the whole life of the event loop.
    explicit MainWindow(rust::Box<Host> host);
    /// Stops observing whether an assistive technology is listening.
    ~MainWindow() override;
    MainWindow(const MainWindow&) = delete;
    MainWindow& operator=(const MainWindow&) = delete;
    /// An assistive technology started or stopped listening: the controls already placed are
    /// given their names when one starts.
    void accessibilityActiveChanged(bool active) override;
    /// The window's own checks, which reach into it (`host.h`).
    friend rust::Vec<rust::String> window_checks(rust::Box<Host> host, rust::Str chosen);
    friend rust::Vec<rust::String> menu_bar_shown(rust::Box<Host> host);
    friend rust::Vec<rust::String> form_checks(rust::Box<Host> host);
    friend rust::Vec<rust::String> uncounted_print_checks(rust::Box<Host> host, bool cancel);
    friend rust::Vec<rust::String> message_checks(rust::Box<Host> host);
    friend rust::Vec<rust::String> strip_checks(rust::Box<Host> host);
    /// Watches the window's `QWindow` for exposure once it exists, which is after `show`: §12.4.4's
    /// presentation parks while the window is not exposed (ADR 2300).
    void watchExposure();

private:
    /// Asks the host what changed and does it.
    void applyUpdates();
    /// Puts the frame on the screen and reports what the copy cost.
    void showFrame();
    /// Rebuilds §12.7's controls, which happens only when the set of them changes.
    void rebuildControls();
    /// The control `index` of the page, made for what the host says of it, or null for a kind this
    /// window has none for. The caller puts it in `controls_`.
    QWidget* makeControl(std::size_t index, const QtControl& control);
    /// Makes the controls at these indices again, each in place of the one that stands there, with
    /// the characters, the caret and the keyboard that one had (ADR 9750).
    void makeControlsAgain(const rust::Vec<std::uint32_t>& places);
    /// Sets each placed control's §14.9.3 name as its accessible name, made by the host now.
    void nameControls();
    /// ISO 32000-2 §12.7.5.3's file-select chooser for `entry`: whether a chosen path was written.
    bool chooseFileInto(QPointer<QLineEdit> entry);
    /// Commits a line edit's field when Qt says a person finished with it (ADR 1592).
    void commitsWhenFinished(QLineEdit* entry, std::size_t index);
    /// Commits the field of the control `typedInto` is or is part of, once the host is free;
    /// `after` is when it is asked again where it is in use, in milliseconds.
    void commitControl(QPointer<QWidget> typedInto, bool enter, int after = 0);
    /// Moves the controls the page already has and writes their values back into them.
    void placeControls();
    /// Rebuilds the three trees.
    void rebuildPanels(std::uint8_t asked);

    /// What a person has opened, chosen and scrolled to among the lines of *What I Changed*, by the
    /// lines' names, which outlast the rows (ADR 11280).
    struct LinesInView
    {
        QStringList opened;
        QString chosen;
        int scrolled = 0;
    };

    /// That, of panel `which` as it stands.
    LinesInView linesInView(std::size_t which) const;

    /// The lines of panel `which` across its whole width, and as `lines` has them.
    void showTheLines(std::size_t which, const LinesInView& lines);

    /// The columns of a list that has such lines as wide as the panel, and no wider.
    static void fitTheLines(QTreeView* view);

    /// *What I Changed* in sight, with the keyboard on its newest line.
    void enterTheChanges();

    /// Has the pictures beside its lines looked at in a moment, where it is seen.
    void stepsSoon();

    /// Tells the host which of its lines are in sight, and shows the pictures that came.
    void lookAtTheSteps();

    /// Whether this press in a field, or in a note's editor, is one of the window's Alt chords, which
    /// the editor would type.
    bool altChordInAField(const QObject* watched, const QKeyEvent* event) const;

    /// Tells the host which of the panel's tabs is in front.
    void tellTheTab();
    /// Brings the strip of open documents level with what the host holds.
    ///
    /// One tab per document, and the one view this window has moved into whichever is current.
    /// The strip hides itself for a single document, so a window that opened one file looks
    /// exactly as it did before tabs existed. ADR 1264.
    void syncDocuments();
    /// Registers the machine faces the host has found for the strip's labels, and sets the strip
    /// in them, at whatever interval the host asks for.
    ///
    /// ADR 1406: Qt falls back by *family*, and on a machine where the face covering a label's
    /// characters shares its family name with Latin faces it picks one of those and draws boxes.
    /// The host asks `viewer_host::machine_faces` by *file* — the question `quorra`'s own chrome
    /// asks (ADR 1382) — on a thread of its own, and this hands the file it names to
    /// `QFontDatabase::addApplicationFontFromData`. `-1` means nothing is searched for, and it
    /// arms nothing.
    void pumpFaces();
    /// Rebuilds ISO 32000-2 §12.5.6.14's popup windows, which happens when the answer changes.
    ///
    /// Rebuilt rather than moved, which is the opposite of `placeControls`' rule and right for the
    /// opposite reason: a control holds the keyboard and a person's half-typed value, and a popup
    /// window holds neither — the clause gives it no actions of its own and
    /// `Qt::WA_TransparentForMouseEvents` means a press goes through it to the page.
    void rebuildPopups();
    /// The box of a note as the host has it now: built again where it says something else, moved where it
    /// stands, and taken away where there is none (ADR 11354).
    void placeNoteBox();
    /// The strip beside the page, and what ties it to the page.
    void showTheStrip();
    /// The bar at the marked words comes (1), goes (2) or takes the keyboard (3) (ADR 11355).
    void placeMarkedBar(unsigned char what);
    /// Tells the host the keyboard's Shift and Control before a pointer message (ADR 1771), and
    /// whether an arrow key is making a choice control's selection (ADR 1786).
    void keys(bool arrows = false);
    /// §7.6.4.1's prompt, in a window of the platform's own.
    void askForAPassword();
    /// Ctrl + O's `QFileDialog`, whose answer opens beside the document in front (ADR 1275).
    ///
    /// The dialogue decides nothing: it spells a path, and what the path becomes is the Rust
    /// side's `viewer_host::open_chosen`, which is ADR 1240's rule for the other chooser here.
    void chooseADocument();
    /// One of §7.11.4's file commands from the menus (`QtUpdate::files`): a `QFileDialog`
    /// whose file the Rust side attaches, or a list of the attached files' names whose choice it
    /// removes (ADR 4147).
    void chooseFiles(unsigned char files);
    // The place of a copy, asked in Qt's own dialogue, which asks before a file is written over.
    void chooseACopy();
    /// §12.5.6.6's text box typed into where it stands: an editor over it on the page, every change
    /// sent at once, so that Escape and a press beside it lose nothing (ADR 11313).
    /// The dialogue that is a list: ticks, or rows of which one is chosen (ADRs 11330, 11332).
    void askAList();
    void editFreeText();
    /// The editor put where its box is now, showing what the box says; taken away where the box is
    /// gone.
    void placeTextBox();
    /// Takes the editor away and gives the page the keyboard.
    void endTextBox();
    /// The dialogue of *Make Smaller…* as the host says it is: put up, changed or gone (ADR 11587).
    void showTheSmaller();
    /// The dialogue of settings at the page at `page`, or the one of what the document in front may do
    /// (ADR 11346).
    void openSettings(bool document, std::size_t page);
    /// Watches the folder of the settings for what another window writes into it (ADR 11347).
    void watchTheSettings();
    /// Something in that folder changed.
    void hearTheSettings();
    void offerFreshCopy();
    /// The language question (`QtUpdate::typing_language`): the words the Rust side gives, an
    /// entry holding its offered tag and two answers, which the Rust side reads as every window
    /// does (ADR 5125).
    void askTypingLanguage();
    /// The next document waiting to open beside this one, started from Qt's loop rather than
    /// from inside the update that found it due.
    void arrive();
    /// CLAUDE.md's *ask* level: the question, and the two answers, in a window of the platform's
    /// own.
    ///
    /// The same shape as `askForAPassword` one line up, minus the entry: both hold something until
    /// a person says a word, and a reader who has met one has met the other. A dialogue closed
    /// without an answer sends `false`, which is what a closed dialogue means everywhere else in
    /// this program (ADR 1145).
    void askAQuestion();
    void askForAScript();
    /// Fills the command menu under `heading` in, immediately before it is shown: the key table's
    /// commands, from `viewer_host::menu::ENTRIES`, each with its chord shown beside it (review
    /// 2392-Q10, ADR 4140). Built when opened (CLAUDE.md section 2's rule): a toggle's
    /// tick is the state it is in then.
    void buildCommandMenu(std::size_t heading);
    /// The third-party notices this binary is obliged to carry, in a window of their own.
    ///
    /// A licence obligation with a surface: `pdf-font` compiles the standard 14 font programs
    /// (ISO 32000-2 §9.6.2.2) into every binary in this tree and both of their licences require a
    /// *binary* distribution to reproduce their notices. `?` is the key, in all three hosts since
    /// ADR 0526; the text is `viewer_host::NOTICE`, so that two binaries of one program do not
    /// make two claims about one obligation.
    void showNotices();
    /// *Notices*: everything the program said (`QtUpdate::said`, ADR 11213).
    void showWhatWasSaid();
    /// Makes the line above the page anew, or takes it away.
    void showTheMessage();
    /// `message` in `line`: its picture, its sentence, its buttons where they are shown, and *Hide It*.
    void fillALine(QWidget* line, const QtMessage& message, bool buttons);
    /// The buttons of `message`, added to a layout of `parent`.
    void addTheActs(QBoxLayout* to, QWidget* parent, const QtMessage& message);
    /// The lines the one above the page has no room for, in a list under `beneath`.
    void showTheRest(QWidget* beneath, bool withoutTheFirst);
    /// The pointer or the keyboard came to the line, or left it.
    void holdTheLine(bool held);
    /// Sets the clock by which a line for something done goes.
    void lookAtTheLineAgain();
    /// Gives the line the row the host says.
    void placeTheLine();
    /// *Find a Command…* (`QtUpdate::find_command`): a list in which a person types what they want
    /// (ADR 11166).
    void findACommand();
    /// Puts the keyboard into the page's field, with the number marked.
    void typeAPage();
    /// Runs RFC 0004 §5's `QPrintDialog` and paints the job — ISO 32000-2 §7.6.4.2's bit 3,
    /// already granted by the time this is reached.
    ///
    /// **The whole of this window's print path, and it is the only place a `QPrinter` is named.**
    /// The dialogue's own tab adds RFC 0004 §6's two choices that no print system offers — the
    /// scale mode and how many pages go on a sheet — because those two decide where the page
    /// sits on the paper, which is ISO 32000-2 §12.5.6.22's matrix B and therefore a question
    /// about the *marks* rather than about the spooler (ADR 1204).
    ///
    /// Compiled only where QtPrintSupport is installed; `build.rs` asks the same question of the
    /// same directory, and a build without it keeps the preview and says the window has no
    /// printer (ADR 1203).
    void runThePrintDialogue();
    /// What the job on `pages` is held at once the viewer has answered for each of them, behind a
    /// progress dialogue while it has not (ADR 10459); nothing where a person pressed its Cancel.
    std::optional<QtPrintHold> holdOnceCounted(const rust::Vec<std::size_t>& pages);
    /// Puts one sentence in the status bar, with the tooltip a clipped `QLabel` needs.
    ///
    /// The window's own sentences — "the print job was sent" — rather than the viewer's, which
    /// arrive through `Host::status`. Both end in the same place, so both are said the same way.
    void say(const QString& what);
    /// `say`, once no call into the host is running: at once where none is, and otherwise put
    /// back in line, as `arrive` is, so that the host is never called while it is held.
    void sayWhenFree(const QString& what);
    /// Puts the menus on the bar, by title; each is filled when it opens.
    void buildMenus();
    /// Makes room for the row of buttons and for the bar beneath it, both empty.
    void buildTools();
    /// Puts the buttons and the two fields into that room, once: after the first page is on the
    /// screen, since no page waits for a button (CLAUDE.md section 2).
    void fillTools();
    /// Puts the buttons of the chosen task into the bar.
    void fillTaskBar();
    /// Shows in the buttons, the fields and the bar what `viewer_host::tools` says of them now.
    void showTools();
    /// The widget of one place in the row or in a bar.
    QWidget* toolWidget(const QtToolPlace& place, QWidget* parent, Face face = Face::Row);
    /// The entry with the page's number and what stands beside it, and the entry with the size.
    QWidget* pageField(const QtToolPlace& place, QWidget* parent);
    QWidget* sizeField(const QtToolPlace& place, QWidget* parent);
    /// What was typed into one of the two is taken, or refused in its place with the reason.
    void takeTyped(QLineEdit* entry, bool page, const QString& typed);
    /// `entry` shows `shown` again, and no refusal.
    void restoreTyped(QLineEdit* entry, const QString& shown);
    /// What has no room in the row, or in the bar with what the ribbon keeps behind an arrow.
    void fillMore(QMenu* menu, bool row, const std::vector<std::size_t>& hidden);
    /// One place as an entry of a menu.
    void addPlace(QMenu* menu, const QtToolPlace& place);
    /// Which of the two forms of the tools is there, and whether either is.
    void showBars();
    /// Makes the line of tabs and the room beneath it, once: when a person first chooses that form.
    void buildRibbon();
    /// Shows in the ribbon what `look` says.
    void showRibbon(const QtTools& look);
    /// One group with its large pictures, or with small ones only.
    QWidget* groupWidget(const QtGroup& group, bool large, QWidget* parent);
    /// The groups of the tab at `tab`, in every shape.
    std::vector<Shown> groupsOf(std::size_t tab, QWidget* parent);
    /// The letters that are shown now, over what they reach.
    void showLetters(const QtTools& look);
    /// The open tab of a folded ribbon stands right under the tabs, as wide as the window.
    void placeTheOpenTab();
    /// The button or the menu a letter reached is opened, or gets the keyboard.
    void openReached(const QtReach& reach);
    /// A key or a press before anything else in the window has it. Answers whether it is taken.
    bool toolEvent(QObject* watched, QEvent* event);
    /// The keys inside the tabs and the groups. Answers whether it is taken.
    bool keyInTheRibbon(QWidget* at, const QKeyEvent* event);
    /// F6: the keyboard goes to the next of the tools, the side panel, the page, the line above it and the
    /// strip beside it.
    void goRound(bool backwards);
    /// The first thing of the open tab, or the open tab itself, gets the keyboard.
    void focusTheOpenTab();
    /// Fills a list of commands for what was typed.
    void listCommands(QListWidget* list, QLabel* none, const QString& typed);
    /// One command as a menu's entry, which does nothing yet.
    QAction* commandLine(QMenu* menu, const QtCommandEntry& entry);
    /// The menu of what is at `at` on the page, or of what the keyboard is on.
    void openMenuOnThePage(const QPointF& at, const QPoint& global, bool byKey);
    /// Adds what `shown` holds to `menu`, which is its own from here, and opens it.
    void popUp(QMenu* menu, const QtContextMenu& shown, const QPoint& where);
    /// The menu of a tab of the documents, and that of a field that is typed into. Answers whether one
    /// was opened.
    bool contextMenuInside(QObject* watched, QContextMenuEvent* event);
    /// One command as a menu's entry.
    QAction* addCommand(QMenu* menu, const QtCommandEntry& entry);
    /// The sizes, and the tasks, as a menu's entries.
    void addSizes(QMenu* menu);
    void addTasks(QMenu* menu);
    /// Builds the find bar: a real `QLineEdit` and two buttons in a `QToolBar`.
    void buildFindBar();
    /// Posts one step of the search on a zero-delay timer, for as long as pages remain.
    ///
    /// Annex O's `search` and a find bar's *next* read one page per step, because `viewer-core`
    /// has no thread to read a thousand of them on. Pumping through the event loop rather than in
    /// a loop here is what keeps the window painting while a 1023-page document is searched.
    void pumpSearch();
    /// Gives the keyboard to the placed control a click or a key aimed it at, where one was.
    void leaveTheSize();
    void aimTheKeyboard();
    /// Runs ISO 32000-2 §12.4.4.1's clock at whatever interval the host asks for, or stops it.
    ///
    /// The interval is `viewer_host::Clock`'s and not this window's: a still page wants a tick
    /// every tenth of a second and a transition wants a frame every sixtieth, and which is which
    /// is a clause's question rather than a toolkit's. A `-1` stops the timer outright, so a
    /// window that is not presenting has nothing armed at all.
    void pumpPresentation();
    /// Tells the host whether the window is exposed now, read when the queued notice runs.
    void exposureChanged();
    /// Drains what an assistive technology has asked for, at whatever interval the host asks for.
    ///
    /// `pumpPresentation`'s shape and for a related reason: the interval is a *pull*, so this side
    /// owns the timer and Rust owns the decision. `accesskit_unix` calls the host back from its own
    /// D-Bus thread and there is no path from a foreign thread into `QApplication::exec` that would
    /// not cost `viewer-qt` a second hand-written `unsafe` token — so a request waits on a timer
    /// that does not exist until a client has attached. `-1` means nobody is listening, which is
    /// the overwhelmingly common case and arms nothing at all. ADR 0623.
    void pumpAccessibility();
    /// Asks the drawing thread whether a page has finished, at whatever interval the host asks for.
    ///
    /// `pumpAccessibility`'s shape a third time and for the same reason one layer over: since ADR
    /// 0668 a page is rasterised on a thread of its own, so that a document written to be expensive
    /// cannot take `QApplication::exec` with it — and there is no path from that thread into a Qt
    /// object that would not cost `viewer-qt` a second hand-written `unsafe` token. `-1` means
    /// nothing is being drawn, which is what a window showing a page answers, and it arms nothing.
    void pumpDrawing();
    /// Tells the host where this window is on the screen, which AT-SPI needs to place a node.
    ///
    /// `QWidget::frameGeometry` and `QWidget::geometry` are both in screen coordinates, which is
    /// the thing GTK4 exposes nowhere — so this is the one place the two native hosts genuinely
    /// differ about ISO 32000-2 §14.7, and it is a difference between two platforms rather than
    /// between two programs.
    void reportPlacement();
    /// Tells the host where the page area sits in this window's contents, which is the document
    /// node's transform on AT-SPI (ADR 1528).
    void reportPageArea();
    /// One tree, built once and filled thereafter.
    QTreeView* buildTree(unsigned char which);
    /// §12.3.6's `FreeForm`, which is a surface with places on it rather than a list of rows.
    ScatterView* buildScatter(unsigned char which);
    /// §12.3.6's `FreeForm` and Table 158's `/Direction` `N`, applied to the widgets.
    /// Dims the name of the panel at `place` where it has nothing in it, and says why.
    void dimTheEmpty(int place);
    void arrangeTheCollection();
    /// Whether the page has its half of the window beside the panel, which a collection may take.
    void shareTheWindow(bool panelShown);
    /// ISO 32000-2 §12.3.4's panel: a list of miniatures with the line under it that says how many are
    /// chosen, built once and filled on demand.
    QWidget* buildPages();
    /// Shows what is chosen in it, going to the page the keyboard is on where `follow`.
    void standTheGrid();
    /// A look at the pictures of the pages in sight, once what just came into sight has been laid out.
    void pagesSoon();
    void lookAtThePages();
    void showTheChosenPages(bool follow);
    /// Puts the window in the state Table 29 and ISO 32000-2 §12.2 ask for.
    ///
    /// Four sentences, four widgets: `/HideMenubar` is the command menus on `QMainWindow::menuBar`
    /// and never the levels' menus beside them (ADR 6189), `/HideToolbar` the navigate and find
    /// tool bars, `/HideWindowUI` the status bar, and Table 29's "any other window visible" the
    /// panel of three trees. Full screen is `showFullScreen`, which is a fifth thing rather than a
    /// fourth: the sentence names the window controls too. ADR 0470.
    void applyChrome();
    /// Table 147's `/FitWindow` and `/CenterWindow`, once, at the first frame (ADR 1429).
    void placeWindow();
    /// A pointer event one of §12.7's placed controls took, told to the core as the page's own
    /// and left for the control to handle as well (ADR 1752).
    void pointerThroughControl(QObject* watched, QEvent* event);

protected:
    /// What a key means is `src/keys.rs`'s, so this carries the `Qt::Key` number and no meaning.
    void keyPressEvent(QKeyEvent* event) override;
    void keyReleaseEvent(QKeyEvent* event) override;
    // What a key does while it is held ends.
    void letGo();
    // How many keys were pressed, and repeated.
    int presses_ = 0;
    void closeEvent(QCloseEvent* event) override;
    /// Takes Tab from the page before Qt's own focus chain can, for §12.5.1's walk (ADR 1357),
    /// and tells the core of the pointer over a placed control (ADR 1752).
    bool eventFilter(QObject* watched, QEvent* event) override;
    /// The panel's lists, which are what the keyboard can be in there.
    std::vector<QWidget*> panelLists() const;
    /// Enter pressed in one of them, and whether it was.
    bool enterInAList(QObject* watched, QKeyEvent* event);
    /// The window moved, so every node's screen coordinates moved with it.
    void moveEvent(QMoveEvent* event) override;
    /// The window's frame changed size, which moves the contents' origin inside it.
    void resizeEvent(QResizeEvent* event) override;
    /// The window gained or lost the keyboard, which a screen reader is told (ADR 1565).
    void changeEvent(QEvent* event) override;
    /// A drag carrying URIs is offered the drop: a file and a web address alike, so that what is
    /// not a file on this machine is refused by name when it lands rather than by a cursor.
    void dragEnterEvent(QDragEnterEvent* event) override;
    /// Each dropped URI goes to the Rust side, whose `viewer_host::dropped` decides it (ADR 4149).
    void dropEvent(QDropEvent* event) override;

private:
    /// Tells the host whether the window has the keyboard, once no other call into it is running.
    void reportActivation();

    rust::Box<Host> host_;
    /// Runs while a picture beside a line of *What I Changed* is waited for.
    QTimer* stepsTimer_ = nullptr;
    /// Looks at the small pictures of the pages in the list of them, or in its grid.
    QTimer* pagesTimer_ = nullptr;
    QTabWidget* tabs_;
    /// The strip of open documents, one tab apiece.
    ///
    /// A real `QTabWidget` rather than a row of buttons, because a tab strip is what this widget
    /// *is* — keyboard traversal, the overflow arrows, the style's own spacing. What it wants and
    /// this window cannot give it is a separate widget tree per page: there is one view here and
    /// it holds whichever document is in front, so every page but the current one is an empty
    /// `QWidget` and `split_` is moved into the page that becomes current. `viewer-gtk` does the
    /// same thing with a `GtkNotebook`, which is what keeps the two hosts level. ADR 1264.
    QTabWidget* documents_ = nullptr;
    /// One entry per `viewer_host::Tab`, in that list's own order, and **grown from the bridge
    /// rather than sized here**: the window asks `panel_label` until it runs out, so a panel added
    /// on the Rust side appears in this notebook without a line of C++ changing. §12.3.4's slot
    /// holds `nullptr` in both vectors, because that panel is a `QListView` and not a tree.
    std::vector<QTreeView*> trees_;
    std::vector<PanelModel*> models_;
    /// The list of all comments, which is a panel of its own.
    CommentsPanel* comments_ = nullptr;
    /// The list of every find, which is another, and what stands of it beside the words in the bar.
    FindsPanel* finds_ = nullptr;
    QLabel* foundLabel_ = nullptr;
    /// §12.3.4's panel, which is the one that is not a tree.
    PageListView* pageView_ = nullptr;
    /// The list with what stands under it, which is the grid where it stands in the page's place.
    QWidget* pagesList_ = nullptr;
    bool gridStands_ = false;
    QSlider* pagesSize_ = nullptr;
    /// It with the line under it, and that line.
    QWidget* pagesPanel_ = nullptr;
    QLabel* pagesSay_ = nullptr;
    /// The row the keyboard was on when the choice was last shown.
    int pageAt_ = -1;
    /// §12.3.5's panel, which is a tree or a scatter depending on what the document asked for.
    ///
    /// Two widgets over one model: §12.3.6's `FreeForm` is "thumbnails … displayed at a random
    /// location on the view", which a `QTreeView` cannot be, and its other six named layouts are
    /// lists of rows. ADR 1251.
    QStackedWidget* filesStack_ = nullptr;
    /// The scatter half of that stack — a `QListView` in icon mode with free movement, which is
    /// the one Qt view whose item positions a program may set.
    ScatterView* scatterView_ = nullptr;
    /// Which panel §12.3.5's is, from `files_panel`.
    unsigned char filesPanel_ = 0;
    /// The splitter the panels and the page sit in.
    ///
    /// Held because Table 158's `/Direction` `N` hides the page's half of it — "[t]he entire
    /// window region shall be dedicated to the file navigation view" — and puts it back for a
    /// document that asks for anything else. ADR 1252.
    QSplitter* split_ = nullptr;
    PageModel* pageModel_ = nullptr;
    PageArea* page_;
    /// The page's area with the line above it.
    PageRoom* room_ = nullptr;
    /// The strip beside the page, once a document has had something for it.
    StripView* strip_ = nullptr;
    /// By which a line for something done goes; none before there was one.
    QTimer* lineClock_ = nullptr;
    /// The number of the line that was read aloud.
    quint64 saidAloud_ = 0;
    /// Whether the line was made for a wide page's area.
    bool lineIsWide_ = true;
    /// Whether the pointer or the keyboard is on the line.
    bool lineIsHeld_ = false;
    /// The images the page area shows, by the serial of the pixels each was copied from: what the
    /// last `showFrame` used and no more, so an image goes with the frame that stops showing it.
    QHash<quint64, QImage> keptImages_;
    QLabel* status_;
    /// How far page one has got while the document is still opening past `WARN`, beside the
    /// sentence that says so; hidden otherwise. ADR 1811.
    QProgressBar* loading_ = nullptr;
    /// The find bar, hidden until Ctrl+F or `/`.
    QToolBar* find_;
    /// The navigate bar, which with the find bar is what §12.2's `/HideToolbar` names.
    QToolBar* navigate_ = nullptr;
    /// The bar of the task, beneath the row, and what stands in each.
    QToolBar* taskBar_ = nullptr;
    ToolStrip* row_ = nullptr;
    ToolStrip* bar_ = nullptr;
    /// The two fields, what stands beside the first, the choice of the task and the tool in the
    /// hand; none until `fillTools`.
    QLineEdit* pageEntry_ = nullptr;
    QLabel* pageOf_ = nullptr;
    QComboBox* sizeEntry_ = nullptr;
    ToolButton* taskButton_ = nullptr;
    ToolButton* handButton_ = nullptr;
    /// The task `bar_` was last filled for, or -1.
    int taskShown_ = -1;
    /// The other form of the tools, and what stands in it once a person has chosen it.
    QToolBar* ribbonBar_ = nullptr;
    std::unique_ptr<Ribbon> ribbon_;
    bool ribbonShown_ = false;
    friend class ToolKeys;
    /// The bar of the command menus.
    ///
    /// It is kept rather than found again, because §12.2's `/HideMenubar` hides only the
    /// command menus on it (`applyChrome`, ADR 6189) and Table 29's full screen hides all of it:
    /// two different sentences about one widget, and a `findChild` would have answered for both.
    QMenuBar* menus_ = nullptr;
    /// *What This Document May Do*, on the bar while a document has the menus hidden.
    QAction* levels_ = nullptr;
    /// The dialogue of settings while it is up, and what watches their folder.
    QPointer<SettingsDialog> settings_;
    /// The dialogue of *Make Smaller…* while it is up.
    QPointer<SmallerDialog> smaller_;
    QFileSystemWatcher* watch_ = nullptr;
    /// The command menus, in `viewer_host::menu::Heading::ALL`'s order.
    std::vector<QMenu*> commands_;
    /// The string in it.
    QLineEdit* needle_;
    /// What is typed while a field asked for by a key is on its way, and none is otherwise.
    std::unique_ptr<EarlyKeys> earlyKeys_;
    std::vector<QWidget*> controls_;
    /// ISO 32000-2 §12.5.6.14's open windows, in the order the host answered them.
    std::vector<QWidget*> popups_;
    /// The box of a note, while one is up.
    NoteBox* noteBox_ = nullptr;
    /// The bar at the marked words, while it is up.
    MarkedBar* markedBar_ = nullptr;
    /// The editor over the text box a person is typing into (ADR 11313).
    QPlainTextEdit* textBoxEditor_ = nullptr;
    /// §12.4.4.1's clock, as one repeating timer that is stopped whenever nothing is presenting.
    ///
    /// One timer rather than a chain of `singleShot`s, because `applyUpdates` runs after every
    /// key press as well as after every tick: a one-shot armed from there would multiply.
    QTimer* clock_ = nullptr;
    /// The timer draining an assistive technology's requests, stopped whenever nobody is listening.
    QTimer* access_ = nullptr;
    /// The timer asking the drawing thread for a finished page, stopped whenever none is being
    /// drawn.
    QTimer* drawing_ = nullptr;
    /// The timer asking for a machine face a tab's or a panel row's label is waiting on, stopped
    /// whenever none is.
    QTimer* faces_ = nullptr;
    /// The families `pumpFaces` has registered, in the order the host found their files.
    QStringList fallbackFamilies_;
    /// Set while this window is writing values into its own controls, so that the write is not
    /// mistaken for a person typing. The same flag `viewer-gtk` calls `suppress`.
    bool writing_ = false;
    /// Set while a list box or a combo box handles an up or down arrow, which is when Qt moves
    /// its selection: the field's Table 199 `/K` reads it as Adobe's `event.keyDown` (ADR 1786).
    bool arrowKey_ = false;
    /// Whether the `editingFinished` a line edit is about to emit is Enter's: `returnPressed`
    /// comes first for the same key, and XFA 3.3 page 402 numbers a commit by Enter (ADR 2755).
    bool enterPressed_ = false;
    /// Set while a call into the host is running, and refused rather than nested.
    ///
    /// **This is the one thing the C++ side has to promise that Rust's compiler used to check.**
    /// `viewer-gtk` holds its host as `Rc<RefCell<Host>>` and a callback arriving mid-write gets a
    /// failed `try_borrow_mut` and a printed note; here the host is a `rust::Box` and a nested
    /// call would be two `&mut Host` at once, which is undefined behaviour with nothing to say
    /// so. Qt delivers events from a nested event loop — `QDialog::exec` is one — so the case is
    /// real rather than theoretical, and `Busy` in `window.cpp` is what makes the promise
    /// mechanical. ADR 0246.
    bool busy_ = false;
    /// Whether a step of the search is on Qt's event queue, so that `pumpSearch` posts one at a time.
    bool searchPosted_ = false;
};

} // namespace quorra_qt
