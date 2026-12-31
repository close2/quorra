#include "comments.h"

#include <algorithm>
#include <climits>
#include <utility>
#include <vector>

#include <QCheckBox>
#include <QHBoxLayout>
#include <QItemSelection>
#include <QKeyEvent>
#include <QLabel>
#include <QLayoutItem>
#include <QLineEdit>
#include <QTreeView>
#include <QPainter>
#include <QPixmap>
#include <QPushButton>
#include <QScrollBar>
#include <QTextLayout>
#include <QTextOption>
#include <QtMath>
#include <QTimer>
#include <QToolButton>
#include <QVBoxLayout>

#include "parts.h"
#include "viewer-qt/src/bridge.cxx.h"

namespace quorra_qt {

namespace {

/// How often a list that waits for something is looked at: `viewer_host::comment_list::LOOK`.
constexpr int kLook = 100;
/// The strip in the comment's colour, and the space round the words.
constexpr int kStrip = 5;
constexpr int kGap = 8;
constexpr int kEdge = 4;
/// The number of the act that is the tick, and of the one that takes away.
constexpr unsigned char kDone = 1;
constexpr unsigned char kDelete = 3;

rust::Str str(const QByteArray& utf8)
{
    return {utf8.constData(), static_cast<std::size_t>(utf8.size())};
}

void empty(QLayout* layout)
{
    while (QLayoutItem* item = layout->takeAt(0)) {
        if (item->widget() != nullptr) {
            // Not at once: it may be the one whose press this answers.
            item->widget()->hide();
            item->widget()->deleteLater();
        }
        delete item;
    }
}

/// `label` shows `words`, and goes where there are none.
void say(QLabel* label, const QString& words)
{
    label->setText(words);
    label->setVisible(!words.isEmpty());
}

} // namespace

// RowModel

RowModel::RowModel(std::function<RowName(int)> name, QObject* parent)
    : QAbstractListModel(parent), name_(std::move(name))
{
}

int RowModel::rowCount(const QModelIndex& parent) const
{
    return parent.isValid() ? 0 : rows_;
}

QVariant RowModel::data(const QModelIndex& index, int role) const
{
    if (!index.isValid()
        || (role != Qt::AccessibleTextRole && role != Qt::DisplayRole)) {
        return {};
    }
    return name_(index.row()).spoken;
}

Qt::ItemFlags RowModel::flags(const QModelIndex& index) const
{
    if (!index.isValid()) {
        return Qt::NoItemFlags;
    }
    // A page's name is passed over by the keyboard and chosen by nobody.
    return name_(index.row()).heading
        ? Qt::ItemFlags(Qt::ItemIsEnabled)
        : Qt::ItemIsEnabled | Qt::ItemIsSelectable;
}

void RowModel::startOver(int rows)
{
    beginResetModel();
    rows_ = rows;
    endResetModel();
}

void RowModel::replace(int at, int removed, int added)
{
    // As many as there were, which is a page read again: the rows stay, and what is chosen with them.
    if (removed == added) {
        Q_EMIT dataChanged(index(at), index(at + added - 1));
        return;
    }
    if (removed > 0) {
        beginRemoveRows({}, at, at + removed - 1);
        rows_ -= removed;
        endRemoveRows();
    }
    if (added > 0) {
        beginInsertRows({}, at, at + added - 1);
        rows_ += added;
        endInsertRows();
    }
}

// CommentDelegate

CommentDelegate::CommentDelegate(const Host& host, QTreeView* view)
    : QStyledItemDelegate(view), host_(host), view_(view)
{
}

void CommentDelegate::roomForActs(int row, int tall)
{
    const int before = row_;
    row_ = row;
    tall_ = tall;
    for (const int changed : {before, row}) {
        if (changed >= 0 && changed < view_->model()->rowCount()) {
            Q_EMIT sizeHintChanged(view_->model()->index(changed, 0));
        }
    }
}

int CommentDelegate::lay(QPainter* painter, const QStyleOptionViewItem& option, int row,
                         const QRect& in) const
{
    const QtCommentRow shown = host_.comment_row(static_cast<std::size_t>(row));
    const bool chosen = (option.state & QStyle::State_Selected) != 0;
    const QColor ink = option.palette.color(chosen ? QPalette::HighlightedText : QPalette::Text);
    QColor pale = ink;
    pale.setAlphaF(0.65F);
    const int left = shown.heading ? in.left() + kEdge : in.left() + kStrip + kGap;
    const int width = std::max(40, in.right() - kEdge - left);
    int top = in.top() + (shown.heading ? 2 * kEdge : kEdge);
    const auto part = [&](const rust::String& of, const QFont& font, const QColor& colour, int lines) {
        const QString words = text(of);
        if (words.isEmpty()) {
            return;
        }
        const QFontMetrics metrics(font);
        // The marked words are bounded in the host; here they are cut to two lines' worth.
        const QString fits =
            lines > 0 ? metrics.elidedText(words, Qt::ElideRight, (2 * width) - metrics.averageCharWidth() * 4)
                      : words;
        // `drawText` breaks inside every word or inside none; a word longer than the row is broken here
        // and no other is.
        QString lined = fits;
        lined.replace(u'\n', QChar::LineSeparator);
        QTextLayout layout(lined, font);
        QTextOption wrapped(Qt::AlignLeft | Qt::AlignAbsolute);
        wrapped.setWrapMode(QTextOption::WrapAtWordBoundaryOrAnywhere);
        layout.setTextOption(wrapped);
        qreal tall = 0;
        layout.beginLayout();
        for (QTextLine line = layout.createLine(); line.isValid(); line = layout.createLine()) {
            line.setLineWidth(width);
            line.setPosition(QPointF(0, tall));
            tall += line.height();
        }
        layout.endLayout();
        if (painter != nullptr) {
            painter->setPen(colour);
            layout.draw(painter, QPointF(left, top));
        }
        top += qCeil(tall) + 2;
    };
    QFont bold = option.font;
    bold.setBold(true);
    part(shown.head, bold, ink, 0);
    part(shown.words, option.font, ink, 0);
    part(shown.marked, option.font, pale, 2);
    part(shown.said, option.font, pale, 0);
    if (row == row_) {
        top += tall_;
    }
    if (painter != nullptr && !shown.heading && shown.colour != 0) {
        painter->fillRect(QRect(in.left(), in.top() + 2, kStrip, in.height() - 4),
                          QColor::fromRgb(shown.colour));
    }
    return top + kEdge - in.top();
}

void CommentDelegate::paint(QPainter* painter, const QStyleOptionViewItem& option,
                            const QModelIndex& index) const
{
    painter->save();
    QStyleOptionViewItem ground = option;
    // The style draws the ground of a chosen row and where the keyboard is, and none of the words.
    initStyleOption(&ground, index);
    ground.text.clear();
    view_->style()->drawControl(QStyle::CE_ItemViewItem, &ground, painter, view_);
    lay(painter, option, index.row(), option.rect);
    painter->restore();
}

QSize CommentDelegate::sizeHint(const QStyleOptionViewItem& option, const QModelIndex& index) const
{
    const int width = view_->viewport()->width();
    return {width, lay(nullptr, option, index.row(), QRect(0, 0, width, 0))};
}

// CommentsPanel

CommentsPanel::CommentsPanel(Host& host, std::function<void(std::function<void()>)> act,
                             QWidget* parent)
    : QWidget(parent), host_(host), act_(std::move(act))
{
    const rust::Vec<rust::String> words = host_.comments_words();
    const auto word = [&words](std::size_t at) {
        return at < words.size() ? text(words[at]) : QString();
    };
    auto* column = new QVBoxLayout(this);
    column->setContentsMargins(4, 4, 0, 0);
    column->setSpacing(4);
    search_ = new QLineEdit;
    search_->setPlaceholderText(word(0));
    search_->setAccessibleName(QStringLiteral("Search comments"));
    search_->setClearButtonEnabled(true);
    column->addWidget(search_);
    offers_ = new QVBoxLayout;
    offers_->setSpacing(0);
    column->addLayout(offers_);
    auto* switches = new QHBoxLayout;
    pale_ = new QCheckBox(word(3));
    pale_->setToolTip(plainTip(word(4)));
    pin_ = new QToolButton;
    pin_->setText(word(1));
    pin_->setCheckable(true);
    pin_->setToolTip(plainTip(word(2)));
    switches->addWidget(pale_, 1);
    switches->addWidget(pin_);
    column->addLayout(switches);
    status_ = new QLabel;
    status_->setTextFormat(Qt::PlainText);
    status_->setWordWrap(true);
    status_->setForegroundRole(QPalette::PlaceholderText);
    column->addWidget(status_);
    several_ = new QHBoxLayout;
    several_->setSpacing(0);
    column->addLayout(several_);

    list_ = new QTreeView;
    list_->setAccessibleName(QStringLiteral("Comments"));
    list_->setFrameShape(QFrame::NoFrame);
    list_->setSelectionMode(QAbstractItemView::ExtendedSelection);
    // A tree of one level that scrolls by the row asks how tall a row is only when it shows it. A
    // `QListView`, and a tree that scrolls by the pixel, ask for every row at every change, and a
    // document may have many thousand comments.
    list_->setVerticalScrollMode(QAbstractItemView::ScrollPerItem);
    list_->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    list_->setHeaderHidden(true);
    list_->setRootIsDecorated(false);
    list_->setIndentation(0);
    list_->setItemsExpandable(false);
    model_ = new RowModel(
        [this](int row) {
            const QtCommentRow shown = host_.comment_row(static_cast<std::size_t>(row));
            return RowName{text(shown.spoken), shown.heading};
        },
        list_);
    delegate_ = new CommentDelegate(host_, list_);
    list_->setModel(model_);
    list_->setItemDelegate(delegate_);
    search_->installEventFilter(this);
    list_->installEventFilter(this);
    list_->viewport()->installEventFilter(this);
    list_->verticalScrollBar()->installEventFilter(this);
    column->addWidget(list_, 1);

    timer_ = new QTimer(this);
    timer_->setSingleShot(true);
    connect(timer_, &QTimer::timeout, this, [this] { look(); });
    connect(search_, &QLineEdit::textChanged, this, [this](const QString& now) {
        if (quiet_) {
            return;
        }
        const QByteArray utf8 = now.toUtf8();
        act_([this, utf8] { host_.comments_seek(str(utf8)); });
        show(host_.comments(false, true), false);
    });
    connect(pin_, &QToolButton::toggled, this, [this](bool on) {
        if (!quiet_) {
            act_([this, on] { host_.comments_pin(on); });
            show(host_.comments(false, false), false);
        }
    });
    connect(pale_, &QCheckBox::toggled, this, [this](bool on) {
        if (!quiet_) {
            act_([this, on] { host_.comments_pale(on); });
        }
    });
    connect(list_->selectionModel(), &QItemSelectionModel::selectionChanged, this, [this] {
        if (quiet_) {
            return;
        }
        std::vector<std::uint32_t> rows;
        const QItemSelection chosen = list_->selectionModel()->selection();
        for (const QItemSelectionRange& range : chosen) {
            for (int row = range.top(); row <= range.bottom(); ++row) {
                rows.push_back(static_cast<std::uint32_t>(row));
            }
        }
        std::sort(rows.begin(), rows.end());
        act_([this, rows] {
            host_.comments_choose(rust::Slice<const std::uint32_t>(rows.data(), rows.size()));
        });
        show(host_.comments(false, false), false);
    });
    connect(list_, &QTreeView::doubleClicked, this,
            [this] { act_([this] { host_.comments_open(); }); });
}

void CommentsPanel::startOver()
{
    show(host_.comments(true, false), true);
    lookSoon();
}

void CommentsPanel::lookSoon()
{
    if (isVisible() && !looking_ && !timer_->isActive()) {
        timer_->start(0);
    }
}

void CommentsPanel::look()
{
    if (!isVisible()) {
        return;
    }
    bool changed = false;
    looking_ = true;
    act_([this, &changed] { changed = host_.comments_look(); });
    looking_ = false;
    if (changed) {
        show(host_.comments(false, search_->hasFocus()), false);
    }
    if (host_.comments_want_a_look()) {
        timer_->start(kLook);
    }
}

void CommentsPanel::showEvent(QShowEvent* event)
{
    QWidget::showEvent(event);
    lookSoon();
}

void CommentsPanel::hideEvent(QHideEvent* event)
{
    QWidget::hideEvent(event);
    timer_->stop();
    // From the loop: the panel may be put away from within something the host is doing.
    QTimer::singleShot(0, this, [this] {
        if (!isVisible()) {
            act_([this] { host_.comments_leave(); });
        }
    });
}

void CommentsPanel::show(const QtComments& now, bool whole)
{
    quiet_ = true;
    const QPersistentModelIndex held = list_->indexAt(QPoint(1, 1));
    if (whole) {
        model_->startOver(static_cast<int>(now.rows));
        const QString typed = text(now.text);
        if (search_->text() != typed) {
            search_->setText(typed);
        }
        actsIn_ = -1;
        acts_.clear();
        delegate_->roomForActs(-1, 0);
    } else {
        for (const QtCommentChange& change : now.changes) {
            model_->replace(static_cast<int>(change.at), static_cast<int>(change.removed),
                            static_cast<int>(change.added));
        }
    }
    // What was read again is chosen as it was, and what the search left out is not; a step from comment to
    // comment chooses another.
    const bool stepped = now.current >= 0 && list_->currentIndex().row() != now.current;
    if (whole || stepped || !now.changes.empty()) {
        QItemSelection chosen;
        if (now.many == 1 && now.current >= 0) {
            chosen.select(model_->index(now.current), model_->index(now.current));
        } else if (now.many > 0) {
            for (int row = 0; row < model_->rowCount(); ++row) {
                if (host_.comment_row(static_cast<std::size_t>(row)).chosen) {
                    chosen.select(model_->index(row), model_->index(row));
                }
            }
        }
        list_->selectionModel()->select(chosen, QItemSelectionModel::ClearAndSelect);
        if (now.current >= 0) {
            list_->selectionModel()->setCurrentIndex(model_->index(now.current),
                                                     QItemSelectionModel::NoUpdate);
        }
    }
    pin_->setChecked(now.pinned);
    pale_->setChecked(now.pales);
    quiet_ = false;
    say(status_, text(now.status));
    showOffers(now);
    showActs(now);
    if (now.top >= 0) {
        list_->scrollTo(model_->index(now.top), QAbstractItemView::PositionAtTop);
    } else if (!whole && !now.changes.empty() && held.isValid()) {
        // Rows came above: what a person was reading stays where it was.
        list_->scrollTo(held, QAbstractItemView::PositionAtTop);
    }
    if (told) {
        told();
    }
}

void CommentsPanel::showOffers(const QtComments& now)
{
    QString offered;
    for (const QtCommentOffer& offer : now.offers) {
        offered += text(offer.text) + QChar(0);
    }
    if (offered == offered_) {
        return;
    }
    offered_ = offered;
    empty(offers_);
    for (const QtCommentOffer& offer : now.offers) {
        auto* taken = new QPushButton(text(offer.label).replace(QLatin1Char('&'), QLatin1String("&&")));
        taken->setFlat(true);
        taken->setStyleSheet(QStringLiteral("text-align: left; padding: 2px 6px;"));
        taken->setSizePolicy(QSizePolicy::Ignored, QSizePolicy::Fixed);
        const QString then = text(offer.text);
        connect(taken, &QPushButton::clicked, this, [this, then] {
            search_->setFocus(Qt::OtherFocusReason);
            search_->setText(then);
        });
        offers_->addWidget(taken);
    }
}

QWidget* CommentsPanel::button(const QtCommentAct& act, QWidget* parent)
{
    const unsigned char which = act.which;
    const auto pressed = [this, which] {
        // From the loop: the button may be built again in answer to its own press.
        QTimer::singleShot(0, this, [this, which] {
            act_([this, which] { host_.comments_act(which); });
            show(host_.comments(false, false), false);
            lookSoon();
        });
    };
    QWidget* made = nullptr;
    if (act.tick) {
        auto* tick = new QCheckBox(text(act.label), parent);
        tick->setChecked(act.on);
        connect(tick, &QCheckBox::clicked, this, pressed);
        made = tick;
    } else {
        auto* push = new QToolButton(parent);
        push->setAutoRaise(true);
        if (act.colour != 0) {
            QPixmap swatch(16, 16);
            swatch.fill(QColor::fromRgb(act.colour));
            push->setIcon(swatch);
            push->setAccessibleName(text(act.label));
        } else {
            push->setText(text(act.label));
        }
        push->setFocusPolicy(Qt::TabFocus);
        connect(push, &QToolButton::clicked, this, pressed);
        made = push;
    }
    made->setToolTip(plainTip(text(act.tip)));
    made->setEnabled(!act.dimmed);
    return made;
}

void CommentsPanel::showActs(const QtComments& now)
{
    const bool one = now.many == 1 && now.current >= 0;
    QString acts = one ? QStringLiteral("one ") : QStringLiteral("many ");
    for (const QtCommentAct& act : now.acts) {
        acts += QString::number(act.which) + (act.on ? QLatin1Char('+') : QLatin1Char(' '))
            + (act.dimmed ? QLatin1Char('-') : QLatin1Char(' '));
    }
    const int row = one ? now.current : -1;
    const bool there = row < 0 || list_->indexWidget(model_->index(row)) != nullptr;
    if (acts == acts_ && row == actsIn_ && there) {
        return;
    }
    empty(several_);
    // The colours of a chosen row are the style's for that; the buttons stand on the same ground.
    if (actsIn_ >= 0 && actsIn_ < model_->rowCount()) {
        list_->setIndexWidget(model_->index(actsIn_), nullptr);
    }
    acts_ = acts;
    actsIn_ = row;
    if (row < 0) {
        delegate_->roomForActs(-1, 0);
        for (const QtCommentAct& act : now.acts) {
            several_->addWidget(button(act, nullptr));
        }
        if (!now.acts.empty()) {
            several_->addStretch(1);
        }
        return;
    }
    auto* holder = new QWidget;
    holder->setAttribute(Qt::WA_NoSystemBackground);
    auto* down = new QVBoxLayout(holder);
    down->setContentsMargins(kStrip + kGap, 0, 0, 2);
    down->addStretch(1);
    auto* across = new QHBoxLayout;
    across->setSpacing(2);
    for (const QtCommentAct& act : now.acts) {
        across->addWidget(button(act, holder));
    }
    across->addStretch(1);
    down->addLayout(across);
    // In the colours of the ground they stand on.
    QPalette palette = holder->palette();
    for (const QPalette::ColorRole role : {QPalette::WindowText, QPalette::ButtonText, QPalette::Text}) {
        palette.setColor(QPalette::Active, role, palette.color(QPalette::Active, QPalette::HighlightedText));
        palette.setColor(QPalette::Inactive, role,
                         palette.color(QPalette::Inactive, QPalette::HighlightedText));
    }
    holder->setPalette(palette);
    delegate_->roomForActs(row, across->sizeHint().height() + 2);
    list_->setIndexWidget(model_->index(row), holder);
}

void CommentsPanel::step(int by, bool extends)
{
    int row = -1;
    act_([this, by, extends, &row] { row = host_.comments_step(by, extends); });
    if (row < 0 || row >= model_->rowCount()) {
        return;
    }
    quiet_ = true;
    QItemSelection chosen;
    const QtComments now = host_.comments(false, false);
    for (const QtCommentChange& change : now.changes) {
        model_->replace(static_cast<int>(change.at), static_cast<int>(change.removed),
                        static_cast<int>(change.added));
    }
    if (extends) {
        for (int at = 0; at < model_->rowCount(); ++at) {
            if (host_.comment_row(static_cast<std::size_t>(at)).chosen) {
                chosen.select(model_->index(at), model_->index(at));
            }
        }
    } else {
        chosen.select(model_->index(row), model_->index(row));
    }
    list_->selectionModel()->select(chosen, QItemSelectionModel::ClearAndSelect);
    list_->selectionModel()->setCurrentIndex(model_->index(row), QItemSelectionModel::NoUpdate);
    quiet_ = false;
    list_->setFocus(Qt::OtherFocusReason);
    showActs(now);
    list_->scrollTo(model_->index(row));
    lookSoon();
}

void CommentsPanel::takeTheKeyboard()
{
    search_->setFocus(Qt::OtherFocusReason);
}

void CommentsPanel::hold()
{
    if (!pin_->isChecked()) {
        pin_->setChecked(true);
    }
}

bool CommentsPanel::keyInTheList(QKeyEvent* event)
{
    int by = 0;
    switch (event->key()) {
    case Qt::Key_Down: by = 1; break;
    case Qt::Key_Up: by = -1; break;
    case Qt::Key_PageDown: by = 8; break;
    case Qt::Key_PageUp: by = -8; break;
    case Qt::Key_Home: by = -INT_MAX; break;
    case Qt::Key_End: by = INT_MAX; break;
    case Qt::Key_Return:
    case Qt::Key_Enter:
    case Qt::Key_Space:
    case Qt::Key_Delete: break;
    default: return false;
    }
    event->accept();
    // The window's own table has a meaning for each, which is the page's: it is overridden here.
    if (event->type() != QEvent::KeyPress) {
        return true;
    }
    if (by != 0) {
        step(by, event->modifiers().testFlag(Qt::ShiftModifier));
    } else if (event->key() == Qt::Key_Return || event->key() == Qt::Key_Enter) {
        act_([this] { host_.comments_open(); });
    } else {
        const unsigned char which = event->key() == Qt::Key_Space ? kDone : kDelete;
        act_([this, which] { host_.comments_act(which); });
        show(host_.comments(false, false), false);
        lookSoon();
    }
    return true;
}

bool CommentsPanel::eventFilter(QObject* watched, QEvent* event)
{
    const QEvent::Type type = event->type();
    const bool key = type == QEvent::KeyPress || type == QEvent::ShortcutOverride;
    if (watched == list_ && key) {
        return keyInTheList(static_cast<QKeyEvent*>(event)) || QWidget::eventFilter(watched, event);
    }
    if (watched == search_ && key) {
        auto* pressed = static_cast<QKeyEvent*>(event);
        if (pressed->key() == Qt::Key_Down) {
            event->accept();
            if (type == QEvent::KeyPress) {
                step(0, false);
            }
            return true;
        }
        if (pressed->key() == Qt::Key_Escape) {
            event->accept();
            if (type == QEvent::KeyPress) {
                if (search_->text().isEmpty()) {
                    if (left) {
                        left();
                    }
                } else {
                    search_->clear();
                }
            }
            return true;
        }
    }
    if (watched == list_->viewport() && type == QEvent::Resize) {
        // Its words break elsewhere, so every row is as tall as it is now.
        Q_EMIT delegate_->sizeHintChanged(QModelIndex());
    }
    if ((watched == list_->viewport() && type == QEvent::Wheel)
        || (watched == list_->verticalScrollBar()
            && (type == QEvent::Wheel || type == QEvent::MouseButtonPress))) {
        hold();
    }
    return QWidget::eventFilter(watched, event);
}

} // namespace quorra_qt
