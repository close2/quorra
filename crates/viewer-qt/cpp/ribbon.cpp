// The tools in their large form, as Qt widgets (`ribbon.h`).

#include "ribbon.h"

#include "parts.h"
#include "signature_strip.h"
#include "window.h"

#include <algorithm>
#include <limits>
#include <optional>
#include <utility>

#include <QAccessible>
#include <QApplication>
#include <QBoxLayout>
#include <QContextMenuEvent>
#include <QFrame>
#include <QKeyEvent>
#include <QLabel>
#include <QLineEdit>
#include <QListWidget>
#include <QMenu>
#include <QMenuBar>
#include <QPainter>
#include <QStyle>
#include <QTabBar>
#include <QTabWidget>
#include <QTimer>
#include <QToolBar>

namespace quorra_qt {

namespace {

constexpr int kGap = 4;
constexpr int kMargin = 4;
/// How many small buttons stand in a column.
constexpr std::size_t kRows = 3;

/// `button` as the only thing that opens a menu, which is filled anew each time it opens: what can be
/// done has changed since it was made.
void opensMenu(ToolButton* button, std::function<void(QMenu*)> fill)
{
    button->setPopupMode(QToolButton::InstantPopup);
    auto* menu = new QMenu(button);
    menu->setToolTipsVisible(true);
    QObject::connect(menu, &QMenu::aboutToShow, menu, [menu, fill = std::move(fill)] {
        for (QMenu* inner : menu->findChildren<QMenu*>(Qt::FindDirectChildrenOnly)) {
            inner->deleteLater();
        }
        menu->clear();
        fill(menu);
    });
    button->setMenu(menu);
}

/// The buttons in `within`, in the order they were made.
std::vector<ToolButton*> buttonsIn(const QWidget* within)
{
    std::vector<ToolButton*> found;
    for (QToolButton* button : within->findChildren<QToolButton*>()) {
        if (auto* ours = dynamic_cast<ToolButton*>(button)) {
            found.push_back(ours);
        }
    }
    return found;
}

/// What the keyboard can go to in `within`, in the order it was made.
std::vector<QWidget*> stops(const QWidget* within)
{
    std::vector<QWidget*> found;
    for (ToolButton* button : buttonsIn(within)) {
        if (button->isVisible() && button->isEnabled()) {
            found.push_back(button);
        }
    }
    return found;
}

/// The first of them gets the keyboard; answers whether there was one.
bool enter(const QWidget* within)
{
    const std::vector<QWidget*> all = stops(within);
    if (all.empty()) {
        return false;
    }
    all.front()->setFocus(Qt::TabFocusReason);
    return true;
}

} // namespace

Tabs::Tabs(QWidget* parent) : QWidget(parent), bar(new QTabBar(this)), one(new ToolButton(this))
{
    bar->setDrawBase(false);
    bar->setDocumentMode(true);
    bar->setExpanding(false);
    bar->setUsesScrollButtons(false);
    bar->setElideMode(Qt::ElideNone);
    bar->setAccessibleName(QStringLiteral("Tools"));
    one->setToolButtonStyle(Qt::ToolButtonTextOnly);
    one->hide();
}

int Tabs::setOne(bool narrow)
{
    bar->setVisible(!narrow);
    one->setVisible(narrow);
    updateGeometry();
    return sizeHint().width();
}

QSize Tabs::sizeHint() const
{
    return one->isHidden() ? bar->sizeHint() : one->sizeHint();
}

void Tabs::resizeEvent(QResizeEvent* event)
{
    QWidget::resizeEvent(event);
    bar->setGeometry(rect());
    one->setGeometry(rect());
}

Letters::Letters(QWidget* parent) : QWidget(parent)
{
    setAttribute(Qt::WA_TransparentForMouseEvents);
    setAttribute(Qt::WA_NoSystemBackground);
    parent->installEventFilter(this);
    hide();
}

void Letters::show(std::vector<Sign> signs)
{
    signs_ = std::move(signs);
    setGeometry(parentWidget()->rect());
    setVisible(!signs_.empty());
    raise();
    update();
}

bool Letters::eventFilter(QObject* watched, QEvent* event)
{
    if (event->type() == QEvent::Resize && watched == parentWidget()) {
        setGeometry(parentWidget()->rect());
    }
    return QWidget::eventFilter(watched, event);
}

void Letters::paintEvent(QPaintEvent*)
{
    QPainter painter(this);
    QFont bold = font();
    bold.setBold(true);
    bold.setPointSizeF(bold.pointSizeF() * 0.88);
    painter.setFont(bold);
    const int side = QFontMetrics(bold).height();
    for (const Sign& sign : signs_) {
        if (sign.over == nullptr || !sign.over->isVisible()) {
            continue;
        }
        const QRect place(sign.over->mapTo(parentWidget(), QPoint(0, 0)), sign.over->size());
        // Beneath a tab's or a large picture's middle, and over a small button's picture.
        const bool middle = place.height() > 2 * side || place.width() < 3 * side;
        const bool rightwards = layoutDirection() == Qt::LeftToRight;
        const int x = middle ? place.center().x() - side / 2
            : rightwards     ? place.left() + side / 2
                             : place.right() - side - side / 2;
        const int y = std::min(place.bottom() - side + 1, place.top() + side * 19 / 10);
        const QRect square(x, y, side, side);
        painter.fillRect(square, palette().color(QPalette::Active, QPalette::WindowText));
        painter.setPen(palette().color(QPalette::Active, QPalette::Window));
        painter.drawText(square, Qt::AlignCenter, sign.letter);
    }
}

QWidget* Shown::seen() const
{
    switch (shape) {
    case Shape::Large:
        return large != nullptr ? large : one;
    case Shape::Small:
        return small != nullptr ? small : one;
    case Shape::One:
        return one;
    case Shape::More:
        break;
    }
    return nullptr;
}

RibbonBody::RibbonBody(QWidget* parent, Fit fit)
    : QWidget(parent), fit_(std::move(fit)), more_(new ToolButton(this)), letters_(new Letters(this))
{
    setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Fixed);
    setAutoFillBackground(true);
    more_->setAccessibleName(QStringLiteral("More Tools"));
    more_->setToolTip(plainTip(QStringLiteral("More Tools\nThe tools there is no room for here.")));
    more_->setToolButtonStyle(Qt::ToolButtonIconOnly);
    more_->hide();
}

void RibbonBody::setGroups(std::vector<Shown> groups)
{
    for (const Shown& old : groups_) {
        for (QWidget* widget : {old.large, old.small, static_cast<QWidget*>(old.one),
                                static_cast<QWidget*>(old.line)}) {
            if (widget != nullptr) {
                widget->hide();
                widget->deleteLater();
            }
        }
    }
    groups_ = std::move(groups);
    arrange();
}

void RibbonBody::arrange()
{
    if (arranging_ || groups_.empty()) {
        return;
    }
    arranging_ = true;
    // The line at its end, and the room before it and after.
    constexpr int end = 3 * kGap;
    std::vector<int> widths;
    for (const Shown& group : groups_) {
        const int one = group.one->sizeHint().width() + end;
        widths.push_back(group.large != nullptr ? group.large->sizeHint().width() + end : one);
        widths.push_back(group.small != nullptr ? group.small->sizeHint().width() + end : one);
        widths.push_back(one);
    }
    const int more = more_->sizeHint().width() + kGap;
    const std::vector<Shape> shapes = fit_(widths, width() - 2 * kMargin, more);
    int x = kMargin;
    bool behind = false;
    const auto place = [this](QWidget* widget, int left, int wide, int top, int tall) {
        widget->setGeometry(QStyle::visualRect(layoutDirection(), rect(), QRect(left, top, wide, tall)));
    };
    for (std::size_t at = 0; at < groups_.size() && at < shapes.size(); ++at) {
        Shown& group = groups_[at];
        group.shape = shapes[at];
        QWidget* seen = group.seen();
        if (seen != nullptr) {
            const int wide = seen->sizeHint().width();
            const bool button = seen == group.one;
            place(seen, x, wide, kMargin, button ? seen->sizeHint().height() : height() - kMargin - 2);
            place(group.line, x + wide + kGap, 1, kMargin, height() - 2 * kMargin);
            x += wide + end;
            // Shown before the others are hidden, since what is hidden loses the keyboard.
            seen->show();
        }
        for (QWidget* widget : {group.large, group.small, static_cast<QWidget*>(group.one)}) {
            if (widget != nullptr && widget != seen) {
                widget->hide();
            }
        }
        group.line->setVisible(seen != nullptr);
        behind = behind || seen == nullptr;
    }
    place(more_, x, more - kGap, kMargin, more_->sizeHint().height());
    more_->setVisible(behind);
    letters_->raise();
    letters_->update();
    arranging_ = false;
}

QSize RibbonBody::sizeHint() const
{
    return {400, minimumHeight()};
}

QSize RibbonBody::minimumSizeHint() const
{
    return {120, minimumHeight()};
}

void RibbonBody::resizeEvent(QResizeEvent* event)
{
    QWidget::resizeEvent(event);
    arrange();
}

void RibbonBody::changeEvent(QEvent* event)
{
    QWidget::changeEvent(event);
    if (event->type() == QEvent::StyleChange || event->type() == QEvent::LayoutDirectionChange) {
        arrange();
    }
}

void RibbonBody::paintEvent(QPaintEvent* event)
{
    QWidget::paintEvent(event);
    // Where it ends, which over a page of the window's own colour nothing else says.
    QPainter painter(this);
    painter.fillRect(QRect(0, height() - 1, width(), 1), palette().color(QPalette::Mid));
}

ToolKeys::ToolKeys(MainWindow* window) : QObject(window), window_(window) {}

bool ToolKeys::eventFilter(QObject* watched, QEvent* event)
{
    switch (event->type()) {
    case QEvent::ShortcutOverride:
    case QEvent::KeyPress:
    case QEvent::KeyRelease:
    case QEvent::MouseButtonPress:
        return window_->toolEvent(watched, event);
    default:
        return false;
    }
}

void MainWindow::showBars()
{
    const bool there = host_->chrome().tool_bar;
    const bool large = host_->tools_look().large;
    if (large && ribbon_ == nullptr && pageEntry_ != nullptr) {
        buildRibbon();
    }
    const bool ribbon = large && ribbon_ != nullptr;
    // The two fields and the tool in the hand are one thing each, in whichever form is there.
    if (ribbon != ribbonShown_) {
        ribbonShown_ = ribbon;
        (ribbon ? ribbon_->line : row_)->adopt();
        if (!ribbon) {
            ribbon_->body->hide();
            ribbon_->found->hide();
            ribbon_->where = -1;
        }
    }
    navigate_->setVisible(there && !ribbon);
    ribbonBar_->setVisible(there && ribbon);
    if (ribbon && !there) {
        ribbon_->body->hide();
        ribbon_->where = -1;
    }
    // Alt with a letter opens a menu of the bar, or a tab where there are tabs: never one of the two
    // as it happens. F10 opens the bar in both.
    const rust::Vec<rust::String> headings = host_->command_headings();
    for (std::size_t at = 0; at < commands_.size() && at < headings.size(); ++at) {
        QString title = text(headings[at]);
        if (ribbon && there) {
            title.remove(QLatin1Char('&'));
        }
        if (commands_[at]->title() != title) {
            commands_[at]->setTitle(title);
        }
    }
}

void MainWindow::buildRibbon()
{
    ribbon_ = std::make_unique<Ribbon>();
    Ribbon& made = *ribbon_;
    made.room = new QWidget(ribbonBar_);
    auto* column = new QVBoxLayout(made.room);
    column->setContentsMargins(0, 0, 0, 0);
    column->setSpacing(0);
    // `row_` was given the height a line of buttons has with this font.
    made.line = new ToolStrip(
        made.room, row_->height(),
        [this](std::vector<int>& widths, int room, int) {
            const std::vector<ToolStrip::Item>& items = ribbon_->line->items();
            const auto tabs = std::find_if(items.begin(), items.end(), [](const ToolStrip::Item& item) {
                return item.kind == Kind::Tabs;
            });
            const std::size_t at = static_cast<std::size_t>(tabs - items.begin());
            const int narrow = ribbon_->tabs->one->sizeHint().width() + kGap;
            widths[at] = ribbon_->tabs->bar->sizeHint().width() + kGap;
            const QtTabLine line = host_->ribbon_fit_line(
                rust::Slice<const std::int32_t>(widths.data(), widths.size()), narrow, room);
            ribbon_->tabs->setOne(line.one_tab);
            widths[at] = line.one_tab ? narrow : widths[at];
            return std::vector<bool>(line.stays.begin(), line.stays.end());
        },
        [](QMenu*, const std::vector<std::size_t>&) {});
    made.line->lost = [this](const std::vector<std::size_t>& lost) { ribbon_->lost = lost; };

    made.tabs = new Tabs(made.line);
    const rust::Vec<rust::String> tabs = host_->ribbon_tabs();
    for (std::size_t at = 0; at * 2 + 1 < tabs.size(); ++at) {
        const QString name = text(tabs[at * 2]);
        made.tabs->bar->addTab(name);
        made.tabs->bar->setTabToolTip(static_cast<int>(at),
            plainTip(QStringLiteral("%1\n%2").arg(name, text(tabs[at * 2 + 1]))));
    }
    const auto turned = [this](int tab, bool pressed) {
        if (busy_ || tab < 0) {
            return;
        }
        Busy guard(busy_);
        const auto at = static_cast<std::size_t>(tab);
        pressed ? host_->press_tab(at) : host_->reach_tab(at);
        applyUpdates();
    };
    // Said before the bar turns to the tab, and also for the open one, which folds the groups away.
    connect(made.tabs->bar, &QTabBar::tabBarClicked, this, [turned](int tab) { turned(tab, true); });
    connect(made.tabs->bar, &QTabBar::currentChanged, this, [turned](int tab) { turned(tab, false); });
    made.tabs->one->setAccessibleName(QStringLiteral("Tools"));
    opensMenu(made.tabs->one, [this, turned](QMenu* menu) {
        const QTabBar* bar = ribbon_->tabs->bar;
        for (int at = 0; at < bar->count(); ++at) {
            QAction* action = menu->addAction(bar->tabText(at));
            action->setToolTip(bar->tabToolTip(at));
            action->setCheckable(true);
            action->setChecked(at == ribbon_->tab);
            connect(action, &QAction::triggered, this, [turned, at] { turned(at, true); });
        }
    });

    made.found = new QFrame(this);
    made.found->setFrameShape(QFrame::StyledPanel);
    made.found->setAutoFillBackground(true);
    made.found->hide();
    auto* inside = new QVBoxLayout(made.found);
    inside->setContentsMargins(1, 1, 1, 1);
    QLabel* none = plainLabel({}, made.found);
    none->setWordWrap(true);
    none->setMargin(8);
    QListWidget* list = commandList(made.found);
    // The keyboard stays where one types, whatever is pressed here.
    list->setFocusPolicy(Qt::NoFocus);
    list->setFrameShape(QFrame::NoFrame);
    inside->addWidget(none);
    inside->addWidget(list);

    std::vector<ToolStrip::Item> items;
    const std::vector<ToolStrip::Item>& shared = row_->items();
    for (const QtToolPlace& place : host_->ribbon_line()) {
        const Kind kind = static_cast<Kind>(place.kind);
        switch (kind) {
        case Kind::Page:
        case Kind::Size:
        case Kind::Hand: {
            // The row's own, which goes over to the form that is there (`ToolStrip::adopt`).
            const auto own = std::find_if(shared.begin(), shared.end(),
                                          [kind](const ToolStrip::Item& item) { return item.kind == kind; });
            if (own != shared.end()) {
                items.push_back(*own);
            }
            continue;
        }
        case Kind::Tabs:
            items.push_back({kind, made.tabs});
            continue;
        case Kind::File: {
            made.file = new ToolButton(made.line);
            made.file->setText(text(place.label));
            made.file->setAccessibleName(text(place.label));
            made.file->setToolTip(
                plainTip(QStringLiteral("%1\n%2").arg(text(place.label), text(place.tip))));
            made.file->setToolButtonStyle(Qt::ToolButtonTextOnly);
            opensMenu(made.file, [this](QMenu* menu) {
                const std::vector<std::size_t>& lost = ribbon_->lost;
                for (const QtToolPlace& entry :
                     host_->ribbon_file(rust::Slice<const std::size_t>(lost.data(), lost.size()))) {
                    addPlace(menu, entry);
                }
            });
            items.push_back({kind, made.file});
            continue;
        }
        case Kind::Search:
            made.search = new QLineEdit(made.line);
            made.search->setPlaceholderText(text(place.tip));
            made.search->setAccessibleName(text(place.label));
            made.search->setClearButtonEnabled(true);
            made.search->setProperty("quorraSearch", true);
            items.push_back({kind, made.search});
            continue;
        default:
            items.push_back({kind, toolWidget(place, made.line)});
        }
    }
    connect(made.search, &QLineEdit::textEdited, this,
            [this, list, none](const QString& typed) {
                listCommands(list, none, typed);
                placeTheOpenTab();
            });
    const auto choose = [this, list] {
        const std::optional<std::size_t> chosen = commandChosen(list);
        if (!chosen.has_value() || busy_) {
            return;
        }
        page_->setFocus(Qt::OtherFocusReason);
        {
            Busy guard(busy_);
            host_->choose_found_command(*chosen);
            applyUpdates();
        }
        showTools();
    };
    connect(made.search, &QLineEdit::returnPressed, this, choose);
    connect(list, &QListWidget::itemClicked, this, choose);
    made.search->installEventFilter(this);

    made.body = new RibbonBody(made.room, [this](const std::vector<int>& widths, int room, int more) {
        const rust::Vec<std::uint8_t> said = host_->ribbon_fit(
            rust::Slice<const std::int32_t>(widths.data(), widths.size()), room, more);
        std::vector<Shape> shapes;
        for (const std::uint8_t shape : said) {
            shapes.push_back(static_cast<Shape>(shape));
        }
        return shapes;
    });
    made.body->more()->setIcon(pictureOf(host_->tool_picture("more", false, false)));
    opensMenu(made.body->more(), [this](QMenu* menu) {
        const rust::Vec<QtGroup> groups = host_->ribbon_groups(static_cast<std::size_t>(ribbon_->tab));
        const std::vector<Shown>& shown = ribbon_->body->groups();
        for (std::size_t at = 0; at < groups.size() && at < shown.size(); ++at) {
            if (shown[at].shape != Shape::More) {
                continue;
            }
            menu->addSection(text(groups[at].name));
            for (const QtToolPlace& place : groups[at].whole) {
                addPlace(menu, place);
            }
        }
    });
    column->addWidget(made.line);
    column->addWidget(made.body);
    made.lineLetters = new Letters(made.line);
    ribbonBar_->addWidget(made.room);
    made.line->setItems(std::move(items), false);
}

QWidget* MainWindow::groupWidget(const QtGroup& group, bool large, QWidget* parent)
{
    auto* whole = new QWidget(parent);
    whole->setAccessibleName(text(group.name));
    auto* column = new QVBoxLayout(whole);
    column->setContentsMargins(0, 0, 0, 0);
    column->setSpacing(0);
    auto* things = new QHBoxLayout;
    things->setSpacing(2);
    column->addLayout(things);
    column->addStretch(1);
    std::vector<const QtToolPlace*> beside;
    for (const QtToolPlace& place : group.large) {
        if (large) {
            things->addWidget(toolWidget(place, whole, Face::Large), 0, Qt::AlignTop);
        } else {
            beside.push_back(&place);
        }
    }
    for (const QtToolPlace& place : group.small) {
        beside.push_back(&place);
    }
    QVBoxLayout* stack = nullptr;
    for (std::size_t at = 0; at < beside.size(); ++at) {
        if (at % kRows == 0) {
            stack = new QVBoxLayout;
            stack->setSpacing(0);
            things->addLayout(stack);
        }
        stack->addWidget(toolWidget(*beside[at], whole, Face::Beside));
        if (at + 1 == beside.size()) {
            stack->addStretch(1);
        }
    }
    QFont lesser = font();
    lesser.setPointSizeF(lesser.pointSizeF() * 0.88);
    if (group.behind.empty()) {
        QLabel* name = plainLabel(text(group.name), whole);
        name->setFont(lesser);
        name->setAlignment(Qt::AlignCenter);
        column->addWidget(name);
        return whole;
    }
    auto* name = new ToolButton(whole);
    name->setFont(lesser);
    name->setText(text(group.name));
    name->setAccessibleName(QStringLiteral("More: %1").arg(text(group.name)));
    name->setToolTip(plainTip(
        QStringLiteral("%1\nWhat is seldom wanted of these tools.").arg(text(group.name))));
    name->setToolButtonStyle(Qt::ToolButtonTextOnly);
    name->setProperty("quorraBehind", true);
    opensMenu(name, [this, wanted = group.name](QMenu* menu) {
        for (const QtGroup& now : host_->ribbon_groups(static_cast<std::size_t>(ribbon_->tab))) {
            if (now.name == wanted) {
                for (const QtToolPlace& place : now.behind) {
                    addPlace(menu, place);
                }
            }
        }
    });
    column->addWidget(name, 0, Qt::AlignHCenter);
    return whole;
}

std::vector<Shown> MainWindow::groupsOf(std::size_t tab, QWidget* parent)
{
    std::vector<Shown> made;
    for (const QtGroup& group : host_->ribbon_groups(tab)) {
        Shown shown{};
        shown.name = text(group.name);
        // All of it seldom wanted: one button says so in every width.
        if (!group.large.empty() || !group.small.empty()) {
            shown.large = groupWidget(group, true, parent);
            shown.small = groupWidget(group, false, parent);
            shown.small->hide();
        }
        shown.one = new ToolButton(parent);
        shown.one->setIcon(pictureOf(
            host_->tool_picture(group.pictured, true, layoutDirection() == Qt::RightToLeft),
            kLargePicture));
        shown.one->setIconSize(QSize(kLargePicture, kLargePicture));
        shown.one->setText(text(in_two_lines(group.name)));
        shown.one->setAccessibleName(shown.name);
        shown.one->setToolTip(
            plainTip(QStringLiteral("%1\nOpens the rest of these tools.").arg(shown.name)));
        shown.one->setToolButtonStyle(Qt::ToolButtonTextUnderIcon);
        opensMenu(shown.one, [this, wanted = group.name](QMenu* menu) {
            for (const QtGroup& now : host_->ribbon_groups(static_cast<std::size_t>(ribbon_->tab))) {
                if (now.name == wanted) {
                    for (const QtToolPlace& place : now.whole) {
                        addPlace(menu, place);
                    }
                }
            }
        });
        shown.one->hide();
        shown.line = new QFrame(parent);
        shown.line->setFrameShape(QFrame::VLine);
        shown.line->setFrameShadow(QFrame::Plain);
        shown.line->setForegroundRole(QPalette::Mid);
        made.push_back(shown);
    }
    return made;
}

void MainWindow::showRibbon(const QtTools& look)
{
    if (ribbon_ == nullptr) {
        return;
    }
    Ribbon& shown = *ribbon_;
    const int tab = static_cast<int>(look.tab);
    if (shown.body->minimumHeight() == 0) {
        // As tall as the first tab's groups, whatever tab is open, so that the page stays where it is
        // when another is opened.
        int tall = 0;
        QWidget probe(this);
        for (const Shown& group : groupsOf(0, &probe)) {
            tall = std::max({tall, group.one->sizeHint().height(),
                             group.large != nullptr ? group.large->sizeHint().height() : 0});
        }
        shown.body->setFixedHeight(tall + kMargin + 4);
    }
    if (tab != shown.tab) {
        shown.tab = tab;
        const QSignalBlocker quiet(shown.tabs->bar);
        shown.tabs->bar->setCurrentIndex(tab);
        shown.tabs->one->setText(shown.tabs->bar->tabText(tab));
        shown.body->setGroups(groupsOf(look.tab, shown.body));
        shown.line->arrange();
    }
    if (host_->chrome().tool_bar && look.body != shown.where) {
        shown.where = look.body;
        if (look.body == 0) {
            shown.room->layout()->addWidget(shown.body);
        } else {
            shown.body->setParent(this);
        }
        shown.body->setVisible(look.body != 1);
        placeTheOpenTab();
        // The line of tabs is as low as it will be once the bar has been laid out.
        QTimer::singleShot(0, this, [this] { placeTheOpenTab(); });
    }
    for (ToolButton* button : buttonsIn(shown.body)) {
        const QVariant index = button->property("quorraEntry");
        for (const QtCommandEntry& entry : look.lit) {
            if (index.isValid() && entry.index == index.toULongLong()) {
                light(button, entry);
            }
        }
    }
    showLetters(look);
}

void MainWindow::placeTheOpenTab()
{
    if (ribbon_ == nullptr) {
        return;
    }
    if (ribbon_->where == 2) {
        const int top = ribbonBar_->geometry().bottom() + 1;
        ribbon_->body->setGeometry(0, top, width(), ribbon_->body->minimumHeight());
        ribbon_->body->raise();
    }
    if (ribbon_->found->isVisible()) {
        const QRect field(ribbon_->search->mapTo(this, QPoint(0, 0)), ribbon_->search->size());
        const int wide = std::min(460, width() - 8);
        const auto* list = ribbon_->found->findChild<QListWidget*>();
        const auto* none = ribbon_->found->findChild<QLabel*>();
        // As tall as what was found.
        const int lines = list->count() == 0 ? none->heightForWidth(wide)
                                             : list->count() * list->sizeHintForRow(0) + 6;
        const int tall = std::min({420, height() - field.bottom() - 8, lines});
        // Under the field, its end at the field's end.
        const int left = layoutDirection() == Qt::RightToLeft ? field.left() : field.right() + 1 - wide;
        ribbon_->found->setGeometry(std::clamp(left, 4, std::max(4, width() - wide - 4)),
                                    field.bottom() + 2, wide, tall);
        ribbon_->found->raise();
    }
}

void MainWindow::showLetters(const QtTools& look)
{
    std::vector<Letters::Sign> line;
    std::vector<Letters::Sign> body;
    const Tabs* tabs = ribbon_->tabs;
    const auto signOf = [](QWidget* over, const rust::String& letter) {
        return Letters::Sign{over, text(letter)};
    };
    if (look.letters == 1) {
        const rust::Vec<rust::String> letters = host_->ribbon_tab_letters();
        line.push_back(signOf(ribbon_->file, letters[0]));
        line.push_back(signOf(tabs->one, letters[look.tab + 1]));
        // A tab is a piece of its bar and no widget: a bare one in its place carries the letter.
        for (QWidget* old : tabs->bar->findChildren<QWidget*>(QStringLiteral("quorraPlace"))) {
            delete old;
        }
        for (int at = 0; at < tabs->bar->count(); ++at) {
            auto* place = new QWidget(tabs->bar);
            place->setObjectName(QStringLiteral("quorraPlace"));
            place->setAttribute(Qt::WA_TransparentForMouseEvents);
            place->setGeometry(tabs->bar->tabRect(at));
            place->show();
            line.push_back(signOf(place, letters[static_cast<std::size_t>(at) + 1]));
        }
    } else if (look.letters == 2) {
        const std::vector<Shown>& groups = ribbon_->body->groups();
        const std::vector<ToolButton*> buttons = buttonsIn(ribbon_->body);
        for (const QtReach& reach : host_->ribbon_letters()) {
            if (reach.kind == 1 && reach.index < groups.size()) {
                const Shown& group = groups[reach.index];
                body.push_back(signOf(group.one, reach.letter));
                for (const QWidget* half : {group.large, group.small}) {
                    if (half == nullptr) {
                        continue;
                    }
                    for (ToolButton* name : buttonsIn(half)) {
                        if (name->property("quorraBehind").toBool()) {
                            body.push_back(signOf(name, reach.letter));
                        }
                    }
                }
                continue;
            }
            for (ToolButton* button : buttons) {
                const QVariant index = button->property("quorraEntry");
                const bool command =
                    reach.kind == 0 && index.isValid() && index.toULongLong() == reach.index;
                const bool menu = reach.kind == 2
                    && button->property("quorraMenu").toString() == text(reach.menu);
                if (command || menu) {
                    body.push_back(signOf(button, reach.letter));
                }
            }
        }
    }
    ribbon_->lineLetters->show(std::move(line));
    ribbon_->body->letters()->show(std::move(body));
}

void MainWindow::openReached(const QtReach& reach)
{
    const std::vector<Shown>& groups = ribbon_->body->groups();
    const rust::Vec<QtGroup> said = host_->ribbon_groups(static_cast<std::size_t>(ribbon_->tab));
    for (std::size_t at = 0; at < groups.size() && at < said.size(); ++at) {
        const bool holds = reach.kind == 1
            ? at == reach.index
            : std::any_of(said[at].whole.begin(), said[at].whole.end(), [&reach](const QtToolPlace& place) {
                  return static_cast<Kind>(place.kind) == Kind::Menu && place.label == reach.menu;
              });
        if (!holds) {
            continue;
        }
        const QWidget* seen = groups[at].seen();
        ToolButton* opens = seen == nullptr ? ribbon_->body->more()
            : seen == groups[at].one        ? groups[at].one
                                            : nullptr;
        if (opens == nullptr) {
            for (ToolButton* button : buttonsIn(seen)) {
                if (reach.kind == 1 ? button->property("quorraBehind").toBool()
                                    : button->property("quorraMenu").toString() == text(reach.menu)) {
                    opens = button;
                }
            }
        }
        if (opens == nullptr) {
            // Nothing is behind its name: the keyboard goes there.
            enter(seen);
            return;
        }
        opens->setFocus(Qt::ShortcutFocusReason);
        // Once no call into the host is running: the menu asks it what can be done.
        QTimer::singleShot(0, opens, [opens] { opens->showMenu(); });
        return;
    }
}

bool MainWindow::toolEvent(QObject* watched, QEvent* event)
{
    if (busy_ || !watched->isWidgetType() || static_cast<QWidget*>(watched)->window() != this) {
        return false;
    }
    auto* at = static_cast<QWidget*>(watched);
    const bool ribbon = ribbonShown_ && ribbonBar_->isVisible();
    if (event->type() == QEvent::MouseButtonPress) {
        const bool own = ribbon && (ribbonBar_->isAncestorOf(at) || ribbon_->body->isAncestorOf(at)
                                    || at == ribbon_->body || ribbon_->found->isAncestorOf(at));
        if (ribbon && !own) {
            Busy guard(busy_);
            host_->put_the_ribbon_away();
            applyUpdates();
        }
        return false;
    }
    auto* key = static_cast<QKeyEvent*>(event);
    const Qt::KeyboardModifiers held = key->modifiers();
    const bool alt = key->key() == Qt::Key_Alt;
    const bool letters = ribbon && host_->tools_look().letters != 0;
    if (event->type() == QEvent::ShortcutOverride) {
        if (letters) {
            // Escape is a shortcut of the window's, and would never arrive here as a key.
            event->accept();
            return true;
        }
        // Some styles go to the menu bar when Alt is let go, which the bar learns here.
        return ribbon && alt;
    }
    if (event->type() == QEvent::KeyRelease) {
        if (!ribbon || !alt || key->isAutoRepeat()) {
            return false;
        }
        Busy guard(busy_);
        const bool taken = host_->ribbon_key(1, 0, false, 0, 0).taken;
        applyUpdates();
        return taken;
    }
    if (key->key() == Qt::Key_F6 && (held & (Qt::ControlModifier | Qt::AltModifier)) == 0) {
        goRound((held & Qt::ShiftModifier) != 0);
        return true;
    }
#ifndef Q_OS_WIN
    // The menu key's other half, which Qt knows on Windows alone (ADR 11212).
    if (key->key() == Qt::Key_F10
        && (held & (Qt::ShiftModifier | Qt::ControlModifier | Qt::AltModifier)) == Qt::ShiftModifier) {
        const QPoint middle = at->rect().center();
        QContextMenuEvent asked(QContextMenuEvent::Keyboard, middle, at->mapToGlobal(middle), held);
        QCoreApplication::sendEvent(at, &asked);
        return true;
    }
#endif
    if (!ribbon) {
        return false;
    }
    if (key->key() == Qt::Key_F1 && held == Qt::ControlModifier) {
        Busy guard(busy_);
        const bool taken = host_->ribbon_fold();
        applyUpdates();
        return taken;
    }
    const auto [place, position] = placeOf(key);
    const std::uint8_t press = alt                            ? 0
        : key->key() == Qt::Key_Escape                        ? 2
        : (held & Qt::ControlModifier) != 0                   ? 4
                                                              : 3;
    const QtRibbonStep step = [&] {
        Busy guard(busy_);
        QtRibbonStep said = host_->ribbon_key(press, static_cast<unsigned int>(key->key()),
                                              (held & Qt::AltModifier) != 0, place, position);
        if (said.taken || letters) {
            applyUpdates();
        }
        return said;
    }();
    if (step.file) {
        QTimer::singleShot(0, ribbon_->file, [file = ribbon_->file] { file->showMenu(); });
    }
    if (!step.opens.empty()) {
        openReached(step.opens.front());
    }
    return step.taken || keyInTheRibbon(at, key);
}

bool MainWindow::keyInTheRibbon(QWidget* at, const QKeyEvent* event)
{
    const int key = event->key();
    QTabBar* bar = ribbon_->tabs->bar;
    if (at == bar) {
        if (key == Qt::Key_Home || key == Qt::Key_End) {
            bar->setCurrentIndex(key == Qt::Key_Home ? 0 : bar->count() - 1);
            return true;
        }
        if (key == Qt::Key_Down) {
            for (const Shown& group : ribbon_->body->groups()) {
                if (group.seen() != nullptr && ribbon_->body->isVisible()
                    && (group.seen() == group.one || enter(group.seen()))) {
                    if (group.seen() == group.one) {
                        group.one->setFocus(Qt::TabFocusReason);
                    }
                    return true;
                }
            }
            return true;
        }
        return false;
    }
    if (!ribbon_->body->isAncestorOf(at)) {
        return false;
    }
    // Tab goes from group to group and the arrows within one, as in every toolbar.
    std::vector<QWidget*> there;
    for (const Shown& group : ribbon_->body->groups()) {
        if (group.seen() != nullptr) {
            there.push_back(group.seen());
        }
    }
    if (ribbon_->body->more()->isVisible()) {
        there.push_back(ribbon_->body->more());
    }
    const auto now = std::find_if(there.begin(), there.end(), [at](const QWidget* group) {
        return group == at || group->isAncestorOf(at);
    });
    if (now == there.end()) {
        return false;
    }
    const auto step = [](QWidget* group) {
        if (qobject_cast<QToolButton*>(group) != nullptr) {
            group->setFocus(Qt::TabFocusReason);
            return true;
        }
        return enter(group);
    };
    const bool back = key == Qt::Key_Backtab
        || (key == Qt::Key_Tab && (event->modifiers() & Qt::ShiftModifier) != 0);
    if (back) {
        for (auto group = now; group != there.begin();) {
            if (step(*--group)) {
                return true;
            }
        }
        focusTheOpenTab();
        return true;
    }
    if (key == Qt::Key_Tab && (event->modifiers() & Qt::ControlModifier) == 0) {
        for (auto group = std::next(now); group != there.end(); ++group) {
            if (step(*group)) {
                return true;
            }
        }
        page_->setFocus(Qt::TabFocusReason);
        return true;
    }
    const QPoint towards = key == Qt::Key_Left ? QPoint(-1, 0)
        : key == Qt::Key_Right                 ? QPoint(1, 0)
        : key == Qt::Key_Up                    ? QPoint(0, -1)
        : key == Qt::Key_Down                  ? QPoint(0, 1)
                                               : QPoint();
    if (towards.isNull()) {
        return false;
    }
    // The nearest that way, one aside counting for more than one ahead.
    const QPoint from = at->mapTo(ribbon_->body, at->rect().center());
    QWidget* nearest = nullptr;
    int least = std::numeric_limits<int>::max();
    for (QWidget* other : stops(*now)) {
        const QPoint to = other->mapTo(ribbon_->body, other->rect().center()) - from;
        const int ahead = QPoint::dotProduct(to, towards);
        const int aside = std::abs(to.x() * towards.y()) + std::abs(to.y() * towards.x());
        if (other != at && ahead > 0 && ahead + 2 * aside < least) {
            least = ahead + 2 * aside;
            nearest = other;
        }
    }
    if (nearest != nullptr) {
        nearest->setFocus(Qt::TabFocusReason);
    }
    // At the last one of a group the keyboard stays where it is.
    return true;
}

void MainWindow::focusTheOpenTab()
{
    const Tabs* tabs = ribbon_->tabs;
    (tabs->one->isVisible() ? static_cast<QWidget*>(tabs->one) : tabs->bar)
        ->setFocus(Qt::TabFocusReason);
}

void MainWindow::goRound(bool backwards)
{
    QWidget* tools = ribbonShown_ ? static_cast<QWidget*>(ribbonBar_) : navigate_;
    std::vector<QWidget*> all;
    for (QWidget* stop : {tools, static_cast<QWidget*>(taskBar_), static_cast<QWidget*>(tabs_), static_cast<QWidget*>(page_),
                          room_->line(), static_cast<QWidget*>(strip_)}) {
        if (stop != nullptr && stop->isVisible()) {
            all.push_back(stop);
        }
    }
    const QWidget* focused = focusWidget();
    const auto now = std::find_if(all.begin(), all.end(), [focused](const QWidget* stop) {
        return focused != nullptr && (stop == focused || stop->isAncestorOf(focused));
    });
    if (all.empty()) {
        return;
    }
    // A search that closed may leave the keyboard with nobody among them: a person is then at the page.
    const auto page = std::find(all.begin(), all.end(), static_cast<QWidget*>(page_));
    const auto at = now == all.end() ? page : now;
    const std::size_t from =
        at == all.end() ? all.size() - 1 : static_cast<std::size_t>(at - all.begin());
    QWidget* next = all[(from + (backwards ? all.size() - 1 : 1)) % all.size()];
    if (next == tools && ribbonShown_) {
        focusTheOpenTab();
    } else if (next == tools) {
        enter(row_);
    } else if (next == taskBar_) {
        enter(bar_);
    } else if (next == room_->line() || next == strip_) {
        if (auto* first = next->findChild<QAbstractButton*>()) {
            first->setFocus(Qt::TabFocusReason);
        }
    } else {
        next->setFocus(Qt::TabFocusReason);
    }
}

} // namespace quorra_qt
