// The window's menus and bars: the commands, the reader's levels, the row of buttons, the find bar.
//
// What stands in each is `viewer-host`'s and arrives over the bridge; what is here is the Qt objects
// that show it.

#include "parts.h"
#include "ribbon.h"
#include "tools.h"
#include "window.h"

#include <algorithm>
#include <optional>
#include <tuple>
#include <utility>

#include <QAction>
#include <QActionGroup>
#include <QApplication>
#include <QComboBox>
#include <QDialog>
#include <QFocusEvent>
#include <QFontMetrics>
#include <QFrame>
#include <QGuiApplication>
#include <QHBoxLayout>
#include <QIcon>
#include <QIconEngine>
#include <QLabel>
#include <QKeyEvent>
#include <QMouseEvent>
#include <QPainter>
#include <QPainterPath>
#include <QStyle>
#include <QStyleOptionToolButton>
#include <QStyledItemDelegate>
#include <QTimer>
#include <QKeyCombination>
#include <QKeySequence>
#include <QLineEdit>
#include <QListWidget>
#include <QMenu>
#include <QMenuBar>
#include <QToolBar>
#include <QVBoxLayout>

namespace quorra_qt {

namespace {

/// A picture as Qt draws one: the shape filled in the palette's colour for a button's words, so that
/// it follows a dark theme and a dimmed button by itself, and at whatever size and scale Qt asks for.
/// What takes something out for good has a second shape, which is red (ADR 11128 point 5).
class PictureEngine : public QIconEngine
{
public:
    PictureEngine(QPainterPath shape, QPainterPath red, int side)
        : shape_(std::move(shape)), red_(std::move(red)), side_(side)
    {
    }

    void paint(QPainter* painter, const QRect& rect, QIcon::Mode mode, QIcon::State) override
    {
        const QPalette::ColorGroup group =
            mode == QIcon::Disabled ? QPalette::Disabled : QPalette::Active;
        painter->save();
        painter->setRenderHint(QPainter::Antialiasing);
        painter->translate(rect.topLeft());
        painter->scale(static_cast<qreal>(rect.width()) / side_,
                       static_cast<qreal>(rect.height()) / side_);
        const QPalette palette = QGuiApplication::palette();
        const QColor words = palette.color(group, QPalette::ButtonText);
        painter->fillPath(shape_, words);
        if (!red_.isEmpty()) {
            // A light red where the words are light, and a dimmed one with them.
            QColor red = words.lightness() > 127 ? QColor(0xff, 0x66, 0x66) : QColor(0xc5, 0x0f, 0x1f);
            red.setAlphaF(mode == QIcon::Disabled ? 0.4F : 1.0F);
            painter->fillPath(red_, red);
        }
        painter->restore();
    }

    QPixmap pixmap(const QSize& size, QIcon::Mode mode, QIcon::State state) override
    {
        QPixmap drawn(size);
        drawn.fill(Qt::transparent);
        QPainter painter(&drawn);
        paint(&painter, QRect(QPoint(0, 0), size), mode, state);
        return drawn;
    }

    QIconEngine* clone() const override { return new PictureEngine(shape_, red_, side_); }

private:
    QPainterPath shape_;
    QPainterPath red_;
    /// The side of the square both are written in.
    int side_;
};

} // namespace

QString chordOf(const QtCommandEntry& entry)
{
    if (entry.key == 0) {
        return {};
    }
    Qt::KeyboardModifiers held;
    if (entry.shift) {
        held |= Qt::ShiftModifier;
    }
    if (entry.ctrl) {
        held |= Qt::ControlModifier;
    }
    if (entry.alt) {
        held |= Qt::AltModifier;
    }
    return QKeySequence(QKeyCombination(held, static_cast<Qt::Key>(entry.key)))
        .toString(QKeySequence::NativeText);
}

QIcon pictureOf(const rust::Vec<float>& steps, int side)
{
    if (steps.empty()) {
        return {};
    }
    QPainterPath shapes[2];
    shapes[0].setFillRule(Qt::WindingFill);
    shapes[1].setFillRule(Qt::WindingFill);
    std::size_t which = 0;
    const auto at = [&steps](std::size_t index) {
        return QPointF(static_cast<qreal>(steps[index]), static_cast<qreal>(steps[index + 1]));
    };
    std::size_t index = 0;
    while (index < steps.size()) {
        const int step = static_cast<int>(steps[index]);
        const std::size_t taken = step == 2 ? 7 : step >= 3 ? 1 : 3;
        if (index + taken > steps.size()) {
            break;
        }
        switch (step) {
        case 0:
            shapes[which].moveTo(at(index + 1));
            break;
        case 1:
            shapes[which].lineTo(at(index + 1));
            break;
        case 2:
            shapes[which].cubicTo(at(index + 1), at(index + 3), at(index + 5));
            break;
        case 4:
            which = 1;
            break;
        default:
            shapes[which].closeSubpath();
            break;
        }
        index += taken;
    }
    return QIcon(new PictureEngine(shapes[0], shapes[1], side));
}

namespace {

/// The keys of an entry in the row: Enter takes what was typed and Escape leaves it, and neither
/// reaches the page, where Enter presses a push-button and Escape clears what is marked.
class EntryKeys : public QObject
{
public:
    EntryKeys(QLineEdit* entry, std::function<void()> take, std::function<void()> leave,
              std::function<void()> left)
        : QObject(entry), entry_(entry), take_(std::move(take)), leave_(std::move(leave)),
          left_(std::move(left))
    {
        entry->installEventFilter(this);
    }

protected:
    bool eventFilter(QObject* watched, QEvent* event) override
    {
        const auto type = event->type();
        if (type == QEvent::ShortcutOverride || type == QEvent::KeyPress) {
            const int key = static_cast<QKeyEvent*>(event)->key();
            const bool enter = key == Qt::Key_Return || key == Qt::Key_Enter;
            if (enter || key == Qt::Key_Escape) {
                event->accept();
                if (type == QEvent::KeyPress) {
                    (enter ? take_ : leave_)();
                }
                return true;
            }
        } else if (type == QEvent::FocusIn
                   && static_cast<QFocusEvent*>(event)->reason() != Qt::PopupFocusReason) {
            // After the press that brought the keyboard here, which would put the cursor in the
            // middle of the old number: whoever comes here comes to type another.
            QTimer::singleShot(0, entry_, [entry = entry_] { entry->selectAll(); });
        } else if (type == QEvent::FocusOut
                   && static_cast<QFocusEvent*>(event)->reason() != Qt::PopupFocusReason) {
            left_();
        }
        return QObject::eventFilter(watched, event);
    }

private:
    QLineEdit* entry_;
    std::function<void()> take_;
    std::function<void()> leave_;
    std::function<void()> left_;
};

/// What a button's tooltip says: its name and its key, and beneath them what it does, or why it
/// can do nothing now.
QString tipOf(const QtCommandEntry& entry)
{
    const QString chord = chordOf(entry);
    const QString name = chord.isEmpty()
        ? text(entry.label)
        : QStringLiteral("%1 (%2)").arg(text(entry.label), chord);
    return QStringLiteral("%1\n%2").arg(name, text(entry.tip));
}

} // namespace

void light(ToolButton* button, const QtCommandEntry& entry)
{
    // A button that switches nothing is no switch to an assistive technology either, until its
    // tool is in the hand.
    if (entry.checkable || entry.checked) {
        button->setCheckable(true);
    }
    button->setChecked(entry.checked);
    button->setEnabled(entry.enabled);
    button->setToolTip(plainTip(tipOf(entry)));
}

namespace {

constexpr int kGap = 2;
constexpr int kMargin = 4;
constexpr int kLineRoom = 9;

} // namespace

void MainWindow::buildMenus()
{
    // CLAUDE.md's four restriction levels, in a bar of their own. Only the headings are asked
    // for here: what is under them is a function of a policy that changes while the window is up,
    // so `buildRestrictionsMenu` fills them in when one is opened (CLAUDE.md section 2's rule, and
    // ADR 1145's).
    menus_ = menuBar();
    // The key table's commands, ahead of the levels: a command a person can only reach by a key
    // they must already know is a command most people never find, and a keyboard whose layout
    // writes another script reaches none (review 2392-Q10, ADR 4140). Titles only here, for the
    // reason the levels below give.
    {
        const rust::Vec<rust::String> headings = host_->command_headings();
        for (std::size_t index = 0; index < headings.size(); ++index) {
            QMenu* menu = menus_->addMenu(text(headings[index]));
            connect(menu, &QMenu::aboutToShow, this, [this, index] { buildCommandMenu(index); });
            commands_.push_back(menu);
        }
    }
    for (const rust::String& heading : host_->restriction_scopes()) {
        QMenu* menu = menus_->addMenu(text(heading));
        connect(menu, &QMenu::aboutToShow, this, [this] { buildRestrictionsMenu(); });
        scopes_.push_back(menu);
    }
}

ToolButton::ToolButton(QWidget* parent) : QToolButton(parent)
{
    setAutoRaise(true);
    setIconSize(QSize(kPicture, kPicture));
}

void ToolButton::paintEvent(QPaintEvent* event)
{
    QToolButton::paintEvent(event);
    if (isChecked()) {
        QPainter painter(this);
        painter.fillRect(QRect(4, height() - 3, width() - 8, 3), palette().color(QPalette::Highlight));
    }
}

void ToolButton::initStyleOption(QStyleOptionToolButton* option) const
{
    QToolButton::initStyleOption(option);
    // The arrow says that a button with words opens a menu; the dots of *more* say it already.
    if (toolButtonStyle() == Qt::ToolButtonIconOnly) {
        option->features &= ~QStyleOptionToolButton::HasMenu;
    }
}

QSize ToolButton::sizeHint() const
{
    // The style draws the arrow over the end of the words, for which it leaves no room.
    const bool arrow = menu() != nullptr && toolButtonStyle() != Qt::ToolButtonIconOnly;
    return QToolButton::sizeHint() + QSize(arrow ? 14 : 0, 0);
}

void ToolButton::mouseDoubleClickEvent(QMouseEvent* event)
{
    if (kept && event->button() == Qt::LeftButton) {
        event->accept();
        kept();
        return;
    }
    QToolButton::mouseDoubleClickEvent(event);
}

ToolStrip::ToolStrip(QWidget* parent, int height, Fit fit, Fill fill)
    : QWidget(parent), fit_(std::move(fit)), more_(new ToolButton(this)), height_(height)
{
    setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Fixed);
    setFixedHeight(height);
    more_->setPopupMode(QToolButton::InstantPopup);
    more_->setAccessibleName(QStringLiteral("More Tools"));
    more_->setToolTip(plainTip(QStringLiteral("More Tools\nThe tools there is no room for here.")));
    more_->hide();
    auto* menu = new QMenu(more_);
    menu->setToolTipsVisible(true);
    connect(menu, &QMenu::aboutToShow, this, [this, menu, fill = std::move(fill)] {
        for (QMenu* inner : menu->findChildren<QMenu*>(Qt::FindDirectChildrenOnly)) {
            inner->deleteLater();
        }
        menu->clear();
        fill(menu, hidden_);
    });
    more_->setMenu(menu);
}

void ToolStrip::setItems(std::vector<Item> items, bool more)
{
    for (const Item& item : items_) {
        if (item.widget != nullptr) {
            item.widget->hide();
            item.widget->deleteLater();
        }
    }
    items_ = std::move(items);
    always_ = more;
    chain();
    arrange();
    updateGeometry();
}

void ToolStrip::adopt()
{
    for (const Item& item : items_) {
        if (item.widget != nullptr && !holds(item)) {
            item.widget->setParent(this);
        }
    }
    chain();
    arrange();
}

bool ToolStrip::holds(const Item& item) const
{
    return item.widget != nullptr && item.widget->parentWidget() == this;
}

void ToolStrip::chain()
{
    QWidget* before = nullptr;
    for (const Item& item : items_) {
        if (holds(item)) {
            if (before != nullptr) {
                setTabOrder(before, item.widget);
            }
            before = item.widget;
        }
    }
    if (before != nullptr) {
        setTabOrder(before, more_);
    }
}

void ToolStrip::setWanted(std::size_t index, bool wanted)
{
    if (index < items_.size() && items_[index].wanted != wanted) {
        items_[index].wanted = wanted;
        arrange();
    }
}

void ToolStrip::arrange()
{
    if (arranging_ || items_.empty()) {
        return;
    }
    arranging_ = true;
    std::vector<int> widths;
    widths.reserve(items_.size());
    for (const Item& item : items_) {
        const bool there = item.wanted && holds(item);
        widths.push_back(!there                    ? 0
                         : item.kind == Kind::Line ? kLineRoom
                                                   : item.widget->sizeHint().width() + kGap);
    }
    const int more = more_->sizeHint().width() + kGap;
    const int room = width() - 2 * kMargin - (always_ ? more : 0);
    const std::vector<std::size_t> before = hidden_;
    const std::vector<bool> stays = fit_(widths, room, always_ ? 0 : more);
    hidden_.clear();
    int taken = 0;
    for (std::size_t at = 0; at < items_.size() && at < stays.size(); ++at) {
        if (stays[at]) {
            taken += widths[at];
        } else if (items_[at].wanted && items_[at].kind != Kind::Line) {
            hidden_.push_back(at);
        }
    }
    const bool shows = !lost && (always_ || !hidden_.empty());
    int spare = std::max(0, room - taken - (shows && !always_ ? more : 0));
    int x = kMargin;
    const auto place = [this](QWidget* widget, int left, int wide, int tall) {
        const QRect at(left, (height() - tall) / 2, wide, tall);
        widget->setGeometry(QStyle::visualRect(layoutDirection(), rect(), at));
    };
    for (std::size_t at = 0; at < items_.size() && at < stays.size(); ++at) {
        const Item& item = items_[at];
        if (item.kind == Kind::Space) {
            x += std::exchange(spare, 0);
            continue;
        }
        if (!holds(item)) {
            continue;
        }
        const bool shown = stays[at] && item.wanted;
        if (shown && item.kind == Kind::Line) {
            place(item.widget, x + kLineRoom / 2, 1, height() - 14);
        } else if (shown) {
            const int wide = widths[at] - kGap;
            place(item.widget, x, wide, std::min(item.widget->sizeHint().height(), height() - 4));
        }
        item.widget->setVisible(shown);
        x += shown ? widths[at] : 0;
    }
    if (shows) {
        place(more_, x + (always_ ? 0 : spare), more - kGap,
              std::min(more_->sizeHint().height(), height() - 4));
    }
    more_->setVisible(shows);
    arranging_ = false;
    if (lost && before != hidden_) {
        lost(hidden_);
    }
}

QSize ToolStrip::sizeHint() const
{
    return {400, height_};
}

QSize ToolStrip::minimumSizeHint() const
{
    return {120, height_};
}

void ToolStrip::resizeEvent(QResizeEvent* event)
{
    QWidget::resizeEvent(event);
    arrange();
}

void ToolStrip::changeEvent(QEvent* event)
{
    QWidget::changeEvent(event);
    if (event->type() == QEvent::FontChange || event->type() == QEvent::StyleChange
        || event->type() == QEvent::LayoutDirectionChange) {
        arrange();
    }
}

void MainWindow::buildTools()
{
    // A right click on a bar would offer to hide it, and what brings it back is that same right
    // click on another bar: *Tool Bar* in the View menu is the way both go.
    setContextMenuPolicy(Qt::NoContextMenu);
    const int height = std::max(36, fontMetrics().height() + 18);
    const auto strip = [this, height](QToolBar* bar, bool row) {
        bar->setMovable(false);
        auto* held = new ToolStrip(
            bar, height,
            [this, row](std::vector<int>& widths, int room, int more) {
                const rust::Vec<bool> stays = host_->tools_fit(
                    row, rust::Slice<const std::int32_t>(widths.data(), widths.size()), room, more);
                return std::vector<bool>(stays.begin(), stays.end());
            },
            [this, row](QMenu* menu, const std::vector<std::size_t>& hidden) {
                fillMore(menu, row, hidden);
            });
        bar->addWidget(held);
        return std::pair(bar, held);
    };
    // The other form of the row and the bar, which one of the two is there at a time.
    ribbonBar_ = addToolBar(QStringLiteral("Ribbon"));
    ribbonBar_->setMovable(false);
    ribbonBar_->hide();
    addToolBarBreak();
    std::tie(navigate_, row_) = strip(addToolBar(QStringLiteral("Tools")), true);
    addToolBarBreak();
    // Among the window's own bars it would make the page's area shorter as it comes, and the page would
    // move: it lies above the page as the line does (ADR 11296).
    std::tie(taskBar_, bar_) = strip(new QToolBar(QStringLiteral("Task"), room_), false);
    room_->setBar(taskBar_);
    host_->bar_measured(static_cast<std::uint32_t>(taskBar_->sizeHint().height()));
    // The first page on the screen fills them (`arrive`); a document that shows none does not.
    QTimer::singleShot(1000, this, [this] { fillTools(); });
}

void MainWindow::fillTools()
{
    if (pageEntry_ != nullptr) {
        return;
    }
    const QIcon more = pictureOf(host_->tool_picture("more", false, false));
    row_->more()->setIcon(more);
    bar_->more()->setIcon(more);
    std::vector<ToolStrip::Item> items;
    for (const QtToolPlace& place : host_->tool_row()) {
        items.push_back({static_cast<Kind>(place.kind), toolWidget(place, row_)});
    }
    row_->setItems(std::move(items), false);
    qApp->installEventFilter(new ToolKeys(this));
    showTools();
}

void MainWindow::fillTaskBar()
{
    std::vector<ToolStrip::Item> items;
    for (const QtToolPlace& place : host_->tool_bar(false)) {
        items.push_back({static_cast<Kind>(place.kind), toolWidget(place, bar_)});
    }
    bar_->setItems(std::move(items), !host_->tool_bar(true).empty());
}

QWidget* MainWindow::toolWidget(const QtToolPlace& place, QWidget* parent, Face face)
{
    const Kind kind = static_cast<Kind>(place.kind);
    switch (kind) {
    case Kind::Page:
        return pageField(place, parent);
    case Kind::Size:
        return sizeField(place, parent);
    case Kind::Line: {
        auto* line = new QFrame(parent);
        line->setFrameShape(QFrame::VLine);
        line->setFrameShadow(QFrame::Plain);
        line->setForegroundRole(QPalette::Mid);
        return line;
    }
    case Kind::Space:
        return nullptr;
    default:
        break;
    }
    auto* button = new ToolButton(parent);
    const QString label = text(place.label);
    button->setAccessibleName(label);
    button->setToolTip(plainTip(QStringLiteral("%1\n%2").arg(label, text(place.tip))));
    const bool large = face == Face::Large;
    const int side = large ? kLargePicture : kPicture;
    const QIcon picture = pictureOf(
        host_->tool_picture(place.label, large, layoutDirection() == Qt::RightToLeft), side);
    button->setIcon(picture);
    button->setIconSize(QSize(side, side));
    button->setText(large ? text(in_two_lines(place.label)) : label);
    button->setToolButtonStyle(picture.isNull()                        ? Qt::ToolButtonTextOnly
                               : large                                 ? Qt::ToolButtonTextUnderIcon
                               : place.words || face == Face::Beside   ? Qt::ToolButtonTextBesideIcon
                                                                       : Qt::ToolButtonIconOnly);
    if (kind == Kind::Command) {
        const std::size_t index = place.entries.front().index;
        button->setProperty("quorraEntry", QVariant::fromValue<qulonglong>(index));
        light(button, place.entries.front());
        connect(button, &QToolButton::clicked, this, [this, index] {
            if (!busy_) {
                Busy guard(busy_);
                host_->choose_command(index);
                applyUpdates();
            }
            // Qt has turned a switch already, whatever came of the command.
            showTools();
        });
        if (place.label == "Text Box") {
            button->kept = [this, index] {
                if (busy_) {
                    return;
                }
                Busy guard(busy_);
                host_->keep_the_tool(index);
                applyUpdates();
            };
        }
        return button;
    }
    if (kind == Kind::Hand) {
        handButton_ = button;
        button->setToolButtonStyle(Qt::ToolButtonTextBesideIcon);
        button->setCheckable(true);
        connect(button, &QToolButton::clicked, this, [this] {
            if (!busy_) {
                Busy guard(busy_);
                host_->put_the_tool_down();
                applyUpdates();
            }
            showTools();
        });
        return button;
    }
    button->setPopupMode(QToolButton::InstantPopup);
    auto* menu = new QMenu(button);
    menu->setToolTipsVisible(true);
    if (kind == Kind::Task) {
        taskButton_ = button;
        connect(menu, &QMenu::aboutToShow, this, [this, menu] {
            menu->clear();
            addTasks(menu);
        });
    } else {
        // Read again as it opens: what can be done has changed since the button was made.
        button->setProperty("quorraMenu", label);
        connect(menu, &QMenu::aboutToShow, this, [this, menu, inside = place.label] {
            menu->clear();
            for (const QtCommandEntry& entry : host_->menu_inside(inside)) {
                addCommand(menu, entry);
            }
        });
    }
    button->setMenu(menu);
    return button;
}

QWidget* MainWindow::pageField(const QtToolPlace& place, QWidget* parent)
{
    auto* field = new QWidget(parent);
    auto* line = new QHBoxLayout(field);
    line->setContentsMargins(4, 0, 4, 0);
    line->setSpacing(6);
    pageEntry_ = new QLineEdit(field);
    pageEntry_->setAlignment(Qt::AlignCenter);
    // Six digits and the sign that a page is not there.
    pageEntry_->setFixedWidth(pageEntry_->fontMetrics().horizontalAdvance(QStringLiteral("000000")) + 30);
    pageEntry_->setAccessibleName(text(place.label));
    pageOf_ = plainLabel({}, field);
    line->addWidget(pageEntry_);
    line->addWidget(pageOf_);
    pageEntry_->setProperty("quorraTip", text(place.tip));
    new EntryKeys(
        pageEntry_, [this] { takeTyped(pageEntry_, true, pageEntry_->text()); },
        [this] { page_->setFocus(Qt::OtherFocusReason); },
        [this] { restoreTyped(pageEntry_, text(host_->tools_look().page)); });
    return field;
}

QWidget* MainWindow::sizeField(const QtToolPlace& place, QWidget* parent)
{
    sizeEntry_ = new QComboBox(parent);
    sizeEntry_->setEditable(true);
    sizeEntry_->setInsertPolicy(QComboBox::NoInsert);
    sizeEntry_->setCompleter(nullptr);
    sizeEntry_->setSizeAdjustPolicy(QComboBox::AdjustToMinimumContentsLengthWithIcon);
    sizeEntry_->setMinimumContentsLength(11);
    sizeEntry_->setMaxVisibleItems(20);
    for (const rust::String& size : host_->sizes()) {
        sizeEntry_->addItem(text(size));
    }
    sizeEntry_->setAccessibleName(text(place.label));
    QLineEdit* entry = sizeEntry_->lineEdit();
    entry->setAccessibleName(text(place.label));
    entry->setProperty("quorraTip", text(place.tip));
    connect(sizeEntry_, &QComboBox::activated, this,
            [this, entry](int index) { takeTyped(entry, false, sizeEntry_->itemText(index)); });
    new EntryKeys(
        entry, [this, entry] { takeTyped(entry, false, entry->text()); },
        [this] { page_->setFocus(Qt::OtherFocusReason); },
        [this, entry] { restoreTyped(entry, text(host_->tools_look().size)); });
    return sizeEntry_;
}

void MainWindow::takeTyped(QLineEdit* entry, bool page, const QString& typed)
{
    if (busy_) {
        return;
    }
    QString refused;
    {
        Busy guard(busy_);
        const QByteArray utf8 = typed.toUtf8();
        const rust::Str said(utf8.constData(), static_cast<std::size_t>(utf8.size()));
        refused = text(page ? host_->type_page(said) : host_->type_size(said));
        applyUpdates();
    }
    if (refused.isEmpty()) {
        // What was typed is done with, and the keys are the page's again.
        entry->setModified(false);
        page_->setFocus(Qt::OtherFocusReason);
        showTools();
        return;
    }
    // Kept as it was typed, to be mended rather than typed again (ADR 10757).
    restoreTyped(entry, typed);
    entry->setModified(true);
    QAction* wrong = entry->addAction(style()->standardIcon(QStyle::SP_MessageBoxWarning),
                                      QLineEdit::TrailingPosition);
    wrong->setObjectName(QStringLiteral("quorraWrong"));
    wrong->setToolTip(plainTip(refused));
    entry->setToolTip(plainTip(refused));
    entry->setAccessibleDescription(refused);
    entry->selectAll();
}

void MainWindow::restoreTyped(QLineEdit* entry, const QString& shown)
{
    for (QAction* wrong : entry->findChildren<QAction*>(QStringLiteral("quorraWrong"))) {
        entry->removeAction(wrong);
        delete wrong;
    }
    const QString tip = entry->property("quorraTip").toString();
    entry->setToolTip(plainTip(tip));
    entry->setAccessibleDescription(tip);
    if (entry->text() != shown) {
        entry->setText(shown);
        entry->setCursorPosition(0);
    }
    entry->setModified(false);
}

void MainWindow::showTools()
{
    if (pageEntry_ == nullptr) {
        return;
    }
    const QtTools look = host_->tools_look();
    showBars();
    const int task = static_cast<int>(look.task);
    if (task != taskShown_) {
        taskShown_ = task;
        fillTaskBar();
        const rust::Vec<rust::String> tasks = host_->tasks();
        taskButton_->setText(
            QStringLiteral("%1: %2").arg(taskButton_->accessibleName(), text(tasks[look.task * 2])));
        row_->arrange();
    }
    taskBar_->setVisible(!look.large && task != 0 && host_->chrome().tool_bar);
    room_->barMoved();
    std::vector<ToolStrip*> strips = {row_, bar_};
    if (ribbon_ != nullptr) {
        strips.push_back(ribbon_->line);
    }
    for (const ToolStrip* strip : strips) {
        for (const ToolStrip::Item& item : strip->items()) {
            if (item.kind != Kind::Command) {
                continue;
            }
            const auto index = item.widget->property("quorraEntry").toULongLong();
            for (const QtCommandEntry& entry : look.lit) {
                if (entry.index == index) {
                    light(static_cast<ToolButton*>(item.widget), entry);
                }
            }
        }
    }
    if (handButton_ != nullptr) {
        if (!look.apart.empty()) {
            const QtCommandEntry& held = look.apart.front();
            handButton_->setText(text(held.label));
            handButton_->setAccessibleName(text(held.label));
            handButton_->setIcon(pictureOf(
                host_->tool_picture(held.label, false, layoutDirection() == Qt::RightToLeft)));
            handButton_->setChecked(true);
            handButton_->setToolTip(plainTip(QStringLiteral("%1\nPuts this tool down.").arg(text(held.label))));
        }
        for (ToolStrip* strip : strips) {
            const std::vector<ToolStrip::Item>& items = strip->items();
            for (std::size_t at = 0; at < items.size(); ++at) {
                if (items[at].kind == Kind::Hand) {
                    strip->setWanted(at, !look.apart.empty());
                }
            }
        }
    }
    // What a person is typing stays theirs.
    if (!pageEntry_->isModified()) {
        restoreTyped(pageEntry_, text(look.page));
    }
    const QString of = text(look.of);
    if (pageOf_->text() != of) {
        pageOf_->setText(of);
        for (ToolStrip* strip : strips) {
            strip->arrange();
        }
    }
    QLineEdit* size = sizeEntry_->lineEdit();
    if (!size->isModified()) {
        sizeEntry_->setCurrentIndex(look.chosen);
        restoreTyped(size, text(look.size));
    }
    if (look.large) {
        showRibbon(look);
    }
}

void MainWindow::addPlace(QMenu* menu, const QtToolPlace& place)
{
    switch (static_cast<Kind>(place.kind)) {
    case Kind::Command:
        addCommand(menu, place.entries.front());
        break;
    case Kind::Menu: {
        QMenu* inner = menu->addMenu(text(place.label));
        inner->setToolTipsVisible(true);
        for (const QtCommandEntry& entry : place.entries) {
            addCommand(inner, entry);
        }
        break;
    }
    case Kind::Size:
        addSizes(menu->addMenu(text(place.label)));
        break;
    case Kind::Task: {
        QMenu* inner = menu->addMenu(text(place.label));
        inner->setToolTipsVisible(true);
        addTasks(inner);
        break;
    }
    case Kind::Line:
        menu->addSeparator();
        break;
    default:
        break;
    }
}

void MainWindow::fillMore(QMenu* menu, bool row, const std::vector<std::size_t>& hidden)
{
    const rust::Vec<QtToolPlace> places = row ? host_->tool_row() : host_->tool_bar(false);
    for (const std::size_t at : hidden) {
        if (at < places.size()) {
            addPlace(menu, places[at]);
        }
    }
    if (!row) {
        if (!hidden.empty()) {
            menu->addSeparator();
        }
        for (const QtToolPlace& place : host_->tool_bar(true)) {
            addPlace(menu, place);
        }
    }
}

void MainWindow::addSizes(QMenu* menu)
{
    for (const rust::String& size : host_->sizes()) {
        const QString name = text(size);
        connect(menu->addAction(name), &QAction::triggered, this,
                [this, name] { takeTyped(sizeEntry_->lineEdit(), false, name); });
    }
}

void MainWindow::addTasks(QMenu* menu)
{
    const rust::Vec<rust::String> tasks = host_->tasks();
    const std::size_t chosen = host_->tools_look().task;
    // One of them is chosen, never two or none.
    auto* one = new QActionGroup(menu);
    for (std::size_t at = 0; at * 2 + 1 < tasks.size(); ++at) {
        QAction* action = menu->addAction(text(tasks[at * 2]));
        action->setToolTip(plainTip(text(tasks[at * 2 + 1])));
        action->setCheckable(true);
        action->setChecked(at == chosen);
        one->addAction(action);
        connect(action, &QAction::triggered, this, [this, at] {
            if (busy_) {
                return;
            }
            Busy guard(busy_);
            host_->choose_task(at);
            applyUpdates();
        });
    }
}

QAction* MainWindow::commandLine(QMenu* menu, const QtCommandEntry& entry)
{
    // The chord is shown after a tab, which `QMenu` lays out as the shortcut column, and is
    // never installed with `setShortcut`: the key already reaches the table through
    // `keyPressEvent`, and a shortcut would take it from a placed field that has the keyboard
    // (ADR 4140).
    const QString chord = chordOf(entry);
    // What was undone may have an ampersand in it, which is no letter to press.
    const QString label = text(entry.label).replace(QLatin1Char('&'), QLatin1String("&&"));
    QAction* action = menu->addAction(chord.isEmpty() ? label : label + QLatin1Char('\t') + chord);
    action->setToolTip(plainTip(text(entry.tip)));
    action->setEnabled(entry.enabled);
    if (entry.checkable) {
        action->setCheckable(true);
        action->setChecked(entry.checked);
    }
    return action;
}

QAction* MainWindow::addCommand(QMenu* menu, const QtCommandEntry& entry)
{
    QAction* action = commandLine(menu, entry);
    const std::size_t index = entry.index;
    connect(action, &QAction::triggered, this, [this, index] {
        if (busy_) {
            return;
        }
        Busy guard(busy_);
        host_->choose_command(index);
        applyUpdates();
    });
    return action;
}

// The find bar, and every widget in it is Qt's: a `QLineEdit` with a clear button, two actions
// with the platform's own shortcuts, and a `QToolBar` that hides. Nothing here is drawn by this
// program — `doc/ui-boundary.md`'s rule applied to a find bar, which is that the geometry of the
// matches crosses and the *bar* belongs to the desktop.
void MainWindow::buildFindBar()
{
    find_ = addToolBar(QStringLiteral("Find"));
    find_->setMovable(false);
    find_->hide();

    needle_ = new QLineEdit(find_);
    needle_->setClearButtonEnabled(true);
    needle_->setPlaceholderText(QStringLiteral("Find in document"));
    needle_->setAccessibleName(QStringLiteral("Find in the Document"));
    needle_->setMaximumWidth(360);
    find_->addWidget(needle_);

    auto step = [this](bool backward) {
        if (busy_) {
            return;
        }
        Busy guard(busy_);
        host_->find(backward);
        applyUpdates();
    };
    QAction* previous = find_->addAction(QStringLiteral("Previous"));
    previous->setShortcut(QKeySequence::FindPrevious);
    connect(previous, &QAction::triggered, this, [step] { step(true); });
    QAction* next = find_->addAction(QStringLiteral("Next"));
    next->setShortcut(QKeySequence::FindNext);
    connect(next, &QAction::triggered, this, [step] { step(false); });

    // Typing highlights this page and searches nothing, which is the split `Query::Find` and
    // `Command::Find` make: one is free and one interprets pages.
    connect(needle_, &QLineEdit::textEdited, this, [this](const QString& typed) {
        if (busy_) {
            return;
        }
        Busy guard(busy_);
        const QByteArray utf8 = typed.toUtf8();
        host_->retype(rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size())));
        applyUpdates();
    });
    // Shift with Enter is the previous occurrence, as it is in the other two windows' find bars
    // (ADR 1453); QLineEdit signals both presses alike, so the modifier is read as it is signalled.
    connect(needle_, &QLineEdit::returnPressed, this, [step] {
        step(QGuiApplication::keyboardModifiers().testFlag(Qt::ShiftModifier));
    });

    auto* open = new QAction(this);
    open->setShortcuts({QKeySequence::Find, QKeySequence(Qt::Key_Slash)});
    connect(open, &QAction::triggered, this, [this] {
        // A shortcut of an action asks nobody whether the window presents, and the key table gives
        // these keys no meaning in full screen: Table 29's FullScreen is a page and nothing else.
        if (host_->chrome().full_screen) {
            return;
        }
        find_->show();
        needle_->setFocus();
        needle_->selectAll();
    });
    addAction(open);

    // **Escape means several things and the order is the Rust side's.** A `QAction` shortcut
    // consumes the key before `keyPressEvent` ever sees it, so this is the only place Escape
    // arrives in this window. Forwarding the key rather than deciding here is what keeps the three
    // hosts agreeing about what it means.
    //
    // **It is forwarded whether or not the window fills the screen**, because the table's other
    // rows — clearing the text selection (ADR 0526), and stopping a draw the window has warned
    // about — hold in an ordinary window too.
    // What this window legitimately owns is the *ordering* of the chrome over the page (keys.rs,
    // "What a host still owns"), which is the one case kept below.
    auto* close = new QAction(this);
    close->setShortcut(QKeySequence(Qt::Key_Escape));
    connect(close, &QAction::triggered, this, [this] {
        if (busy_) {
            return;
        }
        // The find bar takes the key before the page does — but only where Table 29 allows a find
        // bar at all, which is why full screen is asked about first.
        if (!host_->chrome().full_screen && find_->isVisible()) {
            find_->hide();
            // Back to the page, and not to whatever follows the hidden field in the window's order.
            page_->setFocus();
            needle_->clear();
            Busy guard(busy_);
            host_->find_stop();
            applyUpdates();
            return;
        }
        Busy guard(busy_);
        host_->key(static_cast<unsigned int>(Qt::Key_Escape), false, false, false);
        applyUpdates();
    });
    addAction(close);
}

void MainWindow::buildCommandMenu(std::size_t heading)
{
    if (busy_ || heading >= commands_.size()) {
        return;
    }
    QMenu* menu = commands_[heading];
    // An inner menu is a child of its heading's, which `QMenu::clear` leaves alive.
    for (QMenu* inner : menu->findChildren<QMenu*>(Qt::FindDirectChildrenOnly)) {
        inner->deleteLater();
    }
    menu->clear();
    menu->setToolTipsVisible(true);
    QMenu* inner = nullptr;
    QString within;
    for (const QtCommandEntry& entry : host_->command_menu(heading)) {
        // The entries of an inner menu follow one another in the table, so a changed name is a
        // changed menu; the line above an inner menu's first entry is above the menu itself.
        const QString wanted = text(entry.within);
        const bool opens = wanted != within;
        if (opens) {
            within = wanted;
            inner = nullptr;
        }
        if (opens && !wanted.isEmpty()) {
            if (entry.line) {
                menu->addSeparator();
            }
            inner = menu->addMenu(wanted);
            inner->setToolTipsVisible(true);
            inner->menuAction()->setToolTip(plainTip(text(entry.within_tip)));
        } else if (entry.line) {
            (inner != nullptr ? inner : menu)->addSeparator();
        }
        addCommand(inner != nullptr ? inner : menu, entry);
    }
}

void MainWindow::buildRestrictionsMenu()
{
    if (busy_ || scopes_.empty()) {
        return;
    }
    for (QMenu* menu : scopes_) {
        menu->clear();
    }
    // The list is flat and its depth says where each entry belongs: 0 opens a scope's menu, 1
    // opens an operation's submenu inside it, 2 is a level. The nesting is this toolkit's question
    // and the entries are the policy's, which is why the Rust side hands over one list and each
    // window nests it its own way (ADR 1145).
    QMenu* scope = nullptr;
    QMenu* operation = nullptr;
    QActionGroup* group = nullptr;
    std::size_t opened = 0;
    const rust::Vec<QtMenuEntry> entries = host_->restriction_menu();
    for (std::size_t index = 0; index < entries.size(); ++index) {
        const QtMenuEntry& entry = entries[index];
        const QString label = entry.note.empty()
            ? text(entry.label)
            : QStringLiteral("%1 (%2)").arg(text(entry.label), text(entry.note));
        switch (entry.depth) {
        case 0:
            scope = opened < scopes_.size() ? scopes_[opened] : nullptr;
            ++opened;
            operation = nullptr;
            // The bar carries the group's label alone, so its note — what the scope means — is
            // the first line inside the menu rather than a sentence-long title
            // (`viewer_host::Restrictions::headings`).
            if (scope != nullptr && !entry.note.empty()) {
                scope->addAction(text(entry.note))->setEnabled(false);
                scope->addSeparator();
            }
            break;
        case 1:
            operation = scope == nullptr ? nullptr : scope->addMenu(label);
            group = operation == nullptr ? nullptr : new QActionGroup(operation);
            break;
        default:
            if (operation == nullptr) {
                break;
            }
            QAction* action = operation->addAction(label);
            action->setCheckable(true);
            action->setChecked(entry.chosen);
            if (group != nullptr) {
                group->addAction(action);
            }
            connect(action, &QAction::triggered, this, [this, index] {
                if (busy_) {
                    return;
                }
                Busy guard(busy_);
                host_->chose_restriction(index);
                applyUpdates();
            });
            break;
        }
    }
}

namespace {

/// Where a line of *Find a Command…* keeps the command's place in the table, its key, what stands
/// beneath its name, and whether it can be done.
constexpr int kCommandIndex = Qt::UserRole;
constexpr int kCommandKey = Qt::UserRole + 1;
constexpr int kCommandBeneath = Qt::UserRole + 2;
constexpr int kCommandEnabled = Qt::UserRole + 3;

/// Draws a command: its picture, its name with its key at the end of the line, and beneath the name in
/// smaller letters the way to it, or why it can do nothing now.
class CommandDelegate : public QStyledItemDelegate
{
public:
    using QStyledItemDelegate::QStyledItemDelegate;

    QSize sizeHint(const QStyleOptionViewItem& option, const QModelIndex&) const override
    {
        return {kPicture * 10,
                QFontMetrics(option.font).height() + QFontMetrics(small(option.font)).height() + 12};
    }

    void paint(QPainter* painter, const QStyleOptionViewItem& given,
               const QModelIndex& index) const override
    {
        QStyleOptionViewItem option = given;
        initStyleOption(&option, index);
        const QString name = option.text;
        const QIcon picture = option.icon;
        option.text.clear();
        option.icon = {};
        // Whether it can be done is told by its colour, and a line that cannot is chosen like any
        // other, or the arrows would pass over the reason.
        const bool enabled = index.data(kCommandEnabled).toBool();
        const QWidget* widget = option.widget;
        const QStyle* style = widget != nullptr ? widget->style() : QApplication::style();
        style->drawControl(QStyle::CE_ItemViewItem, &option, painter, widget);

        const bool chosen = (option.state & QStyle::State_Selected) != 0;
        const QPalette::ColorRole role = chosen ? QPalette::HighlightedText : QPalette::Text;
        const QColor ink = option.palette.color(QPalette::Active, role);
        QColor faint = ink;
        faint.setAlphaF(0.72F);
        const auto drawn = [&option](const QRect& there) {
            return QStyle::visualRect(option.direction, option.rect, there);
        };
        const QRect line = option.rect.adjusted(8, 6, -8, -6);
        const QRect square(line.left(), line.top() + (line.height() - kPicture) / 2, kPicture,
                           kPicture);
        painter->save();
        painter->setOpacity(enabled ? 1.0 : 0.5);
        picture.paint(painter, drawn(square), Qt::AlignCenter,
                      chosen ? QIcon::Selected : QIcon::Normal);
        painter->setOpacity(1.0);
        const QRect words = line.adjusted(kPicture + 12, 0, 0, 0);
        const QFontMetrics metrics(option.font);
        const QString key = index.data(kCommandKey).toString();
        const int keyWide = metrics.horizontalAdvance(key);
        const QRect top(words.left(), words.top(), words.width(), metrics.height());
        painter->setFont(option.font);
        painter->setPen(faint);
        painter->drawText(drawn(top.adjusted(top.width() - keyWide, 0, 0, 0)), Qt::AlignCenter, key);
        painter->setPen(enabled ? ink : faint);
        const QRect named = top.adjusted(0, 0, -keyWide - 12, 0);
        const int start = option.direction == Qt::RightToLeft ? Qt::AlignRight : Qt::AlignLeft;
        painter->drawText(drawn(named), start | Qt::AlignVCenter,
                          metrics.elidedText(name, Qt::ElideRight, named.width()));
        const QFont lesser = small(option.font);
        painter->setFont(lesser);
        painter->setPen(faint);
        const QRect under(words.left(), top.bottom() + 1, words.width(),
                          QFontMetrics(lesser).height());
        painter->drawText(drawn(under), start | Qt::AlignVCenter,
                          QFontMetrics(lesser).elidedText(index.data(kCommandBeneath).toString(),
                                                          Qt::ElideRight, under.width()));
        painter->restore();
    }

private:
    static QFont small(QFont font)
    {
        font.setPointSizeF(font.pointSizeF() * 0.88);
        return font;
    }
};

/// Hands the keys that move a choice from the field to the list beneath it, so that the keyboard stays
/// where one types.
class MovesTheChoice : public QObject
{
public:
    MovesTheChoice(QListWidget* list, QObject* parent) : QObject(parent), list_(list) {}

    bool eventFilter(QObject* watched, QEvent* event) override
    {
        if (event->type() == QEvent::KeyPress) {
            switch (static_cast<QKeyEvent*>(event)->key()) {
            case Qt::Key_Up:
            case Qt::Key_Down:
            case Qt::Key_PageUp:
            case Qt::Key_PageDown:
                QCoreApplication::sendEvent(list_, event);
                return true;
            default:
                break;
            }
        }
        return QObject::eventFilter(watched, event);
    }

private:
    QListWidget* list_;
};

} // namespace

QListWidget* commandList(QWidget* parent)
{
    auto* list = new QListWidget(parent);
    list->setItemDelegate(new CommandDelegate(list));
    list->setUniformItemSizes(true);
    list->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    list->setAccessibleName(QStringLiteral("Commands"));
    return list;
}

std::optional<std::size_t> commandChosen(const QListWidget* list)
{
    const QListWidgetItem* item = list->currentItem();
    if (item == nullptr || !item->data(kCommandEnabled).toBool()) {
        return std::nullopt;
    }
    return static_cast<std::size_t>(item->data(kCommandIndex).toULongLong());
}

void MainWindow::listCommands(QListWidget* list, QLabel* none, const QString& typed)
{
    const QByteArray utf8 = typed.toUtf8();
    const rust::Str words(utf8.constData(), static_cast<std::size_t>(utf8.size()));
    list->clear();
    for (const QtCommandLine& line : host_->command_lines(words)) {
        auto* item = new QListWidgetItem(
            pictureOf(host_->tool_picture(line.name, false, layoutDirection() == Qt::RightToLeft)),
            text(line.name), list);
        const QString beneath = text(line.beneath);
        const QString key = text(line.key);
        item->setData(kCommandIndex, QVariant::fromValue<qulonglong>(line.index));
        item->setData(kCommandKey, key);
        item->setData(kCommandBeneath, beneath);
        item->setData(kCommandEnabled, line.enabled);
        item->setData(Qt::AccessibleTextRole,
                      QStringList{text(line.name), key, beneath}.join(QStringLiteral(". ")));
    }
    list->setCurrentRow(0);
    none->setText(text(command_not_found(words)));
    none->setVisible(list->count() == 0);
}

void MainWindow::typeAPage()
{
    if (pageEntry_ == nullptr || !pageEntry_->isVisible()) {
        sayWhenFree(text(no_page_field()));
        return;
    }
    pageEntry_->setFocus(Qt::ShortcutFocusReason);
}

void MainWindow::findACommand()
{
    if (busy_) {
        return;
    }
    if (ribbon_ != nullptr && ribbon_->search->isVisible()) {
        ribbon_->search->setFocus(Qt::ShortcutFocusReason);
        return;
    }
    QDialog dialog(this);
    dialog.setWindowTitle(QStringLiteral("Find a Command"));
    dialog.resize(540, 560);
    auto* field = new QLineEdit(&dialog);
    field->setPlaceholderText(text(command_prompt()));
    field->setAccessibleName(dialog.windowTitle());
    field->setClearButtonEnabled(true);
    QListWidget* list = commandList(&dialog);
    // Labels of this window's own words; what was typed is shown as the characters it is.
    QLabel* none = plainLabel({}, &dialog);
    none->setWordWrap(true);
    auto* layout = new QVBoxLayout(&dialog);
    layout->addWidget(field);
    layout->addWidget(none);
    layout->addWidget(list);

    const auto fill = [this, list, none](const QString& typed) { listCommands(list, none, typed); };
    fill({});
    connect(field, &QLineEdit::textChanged, &dialog, fill);
    std::optional<std::size_t> chosen;
    const auto choose = [&chosen, &dialog, list] {
        chosen = commandChosen(list);
        if (chosen.has_value()) {
            dialog.accept();
        }
    };
    connect(field, &QLineEdit::returnPressed, &dialog, choose);
    connect(list, &QListWidget::itemClicked, &dialog, choose);
    field->installEventFilter(new MovesTheChoice(list, field));
    field->setFocus();
    if (dialog.exec() != QDialog::Accepted || !chosen.has_value()) {
        return;
    }
    {
        Busy guard(busy_);
        host_->choose_found_command(*chosen);
        applyUpdates();
    }
    showTools();
}

} // namespace quorra_qt
