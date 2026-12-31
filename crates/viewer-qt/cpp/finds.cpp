#include "finds.h"

#include <algorithm>
#include <climits>
#include <utility>

#include <QItemSelectionModel>
#include <QKeyEvent>
#include <QLabel>
#include <QPainter>
#include <QTextLayout>
#include <QTextOption>
#include <QtMath>
#include <QTimer>
#include <QTreeView>
#include <QVBoxLayout>

#include "comments.h"
#include "parts.h"
#include "viewer-qt/src/bridge.cxx.h"

namespace quorra_qt {

namespace {

/// How often finds that are still counted are looked at: `viewer_host::find_list::LOOK`.
constexpr int kLook = 100;
/// The space round the words.
constexpr int kGap = 8;
constexpr int kEdge = 4;

/// `label` shows `words`, and goes where there are none.
void say(QLabel* label, const QString& words)
{
    label->setText(words);
    label->setVisible(!words.isEmpty());
}

} // namespace

// FindDelegate

FindDelegate::FindDelegate(const Host& host, QTreeView* view)
    : QStyledItemDelegate(view), host_(host), view_(view)
{
}

int FindDelegate::lay(QPainter* painter, const QStyleOptionViewItem& option, int row,
                      const QRect& in) const
{
    const QtFindRow shown = host_.find_row(static_cast<std::size_t>(row));
    const bool chosen = (option.state & QStyle::State_Selected) != 0;
    const QString before = text(shown.before);
    const QString found = text(shown.found);
    QFont font = option.font;
    font.setBold(shown.heading);
    const int left = in.left() + (shown.heading ? kEdge : kGap);
    const int width = std::max(40, in.right() - kEdge - left);
    const int top = in.top() + (shown.heading ? 2 * kEdge : kEdge);
    QTextLayout layout(before + found + text(shown.after), font);
    QTextLayout::FormatRange word;
    word.start = static_cast<int>(before.size());
    word.length = static_cast<int>(found.size());
    // Which word it is must not hang on a colour.
    word.format.setFontWeight(QFont::Bold);
    word.format.setFontUnderline(true);
    layout.setFormats({word});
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
        painter->setPen(option.palette.color(chosen ? QPalette::HighlightedText : QPalette::Text));
        layout.draw(painter, QPointF(left, top));
    }
    return top + qCeil(tall) + kEdge - in.top();
}

void FindDelegate::paint(QPainter* painter, const QStyleOptionViewItem& option,
                         const QModelIndex& index) const
{
    painter->save();
    QStyleOptionViewItem ground = option;
    // The style draws the ground of the chosen row and where the keyboard is, and none of the words.
    initStyleOption(&ground, index);
    ground.text.clear();
    view_->style()->drawControl(QStyle::CE_ItemViewItem, &ground, painter, view_);
    lay(painter, option, index.row(), option.rect);
    painter->restore();
}

QSize FindDelegate::sizeHint(const QStyleOptionViewItem& option, const QModelIndex& index) const
{
    const int width = view_->viewport()->width();
    return {width, lay(nullptr, option, index.row(), QRect(0, 0, width, 0))};
}

// FindsPanel

FindsPanel::FindsPanel(Host& host, std::function<void(std::function<void()>)> act, QWidget* parent)
    : QWidget(parent), host_(host), act_(std::move(act))
{
    auto* column = new QVBoxLayout(this);
    column->setContentsMargins(4, 4, 0, 4);
    column->setSpacing(4);
    status_ = plainLabel(QString(), this);
    status_->setWordWrap(true);
    status_->setForegroundRole(QPalette::PlaceholderText);
    column->addWidget(status_);

    list_ = new QTreeView;
    list_->setAccessibleName(QStringLiteral("Finds"));
    list_->setFrameShape(QFrame::NoFrame);
    // A tree of one level that scrolls by the row asks how tall a row is only when it shows it, as
    // `CommentsPanel`'s does.
    list_->setVerticalScrollMode(QAbstractItemView::ScrollPerItem);
    list_->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    list_->setHeaderHidden(true);
    list_->setRootIsDecorated(false);
    list_->setIndentation(0);
    list_->setItemsExpandable(false);
    model_ = new RowModel(
        [this](int row) {
            const QtFindRow shown = host_.find_row(static_cast<std::size_t>(row));
            return RowName{text(shown.spoken), shown.heading};
        },
        list_);
    delegate_ = new FindDelegate(host_, list_);
    list_->setModel(model_);
    list_->setItemDelegate(delegate_);
    list_->installEventFilter(this);
    list_->viewport()->installEventFilter(this);
    column->addWidget(list_, 1);

    lastLine_ = plainLabel(QString(), this);
    lastLine_->setWordWrap(true);
    column->addWidget(lastLine_);

    timer_ = new QTimer(this);
    timer_->setSingleShot(true);
    connect(timer_, &QTimer::timeout, this, [this] { look(); });
    connect(list_->selectionModel(), &QItemSelectionModel::currentChanged, this,
            [this](const QModelIndex& now) {
                if (quiet_ || !now.isValid()) {
                    return;
                }
                act_([this, now] { host_.finds_choose(static_cast<std::size_t>(now.row())); });
                show(false);
            });
}

void FindsPanel::startOver()
{
    show(true);
    lookSoon();
}

void FindsPanel::lookSoon()
{
    if (!looking_ && !timer_->isActive() && (host_.finds_asked() || !beside_.isEmpty())) {
        timer_->start(0);
    }
}

void FindsPanel::look()
{
    bool changed = false;
    looking_ = true;
    act_([this, &changed] { changed = host_.finds_look(); });
    looking_ = false;
    const QString beside = text(host_.finds_beside());
    if (changed || beside != beside_) {
        show(false);
    }
    if (host_.finds_want_a_look()) {
        timer_->start(kLook);
    }
}

void FindsPanel::showEvent(QShowEvent* event)
{
    QWidget::showEvent(event);
    show(false);
}

void FindsPanel::choose(int row)
{
    const QModelIndex at = row >= 0 ? model_->index(row) : QModelIndex();
    if (list_->currentIndex() == at) {
        return;
    }
    if (at.isValid()) {
        list_->selectionModel()->setCurrentIndex(at, QItemSelectionModel::ClearAndSelect);
    } else {
        list_->selectionModel()->clear();
    }
}

void FindsPanel::show(bool whole)
{
    beside_ = text(host_.finds_beside());
    if (told) {
        told(beside_);
    }
    // Rows nobody sees are not made; what changed meanwhile is told as they are.
    if (!whole && !isVisible()) {
        return;
    }
    const QtFinds now = host_.finds(whole);
    quiet_ = true;
    const QPersistentModelIndex held = list_->indexAt(QPoint(1, 1));
    if (whole) {
        model_->startOver(static_cast<int>(now.rows));
    } else {
        for (const QtCommentChange& change : now.changes) {
            model_->replace(static_cast<int>(change.at), static_cast<int>(change.removed),
                            static_cast<int>(change.added));
        }
    }
    choose(now.current);
    quiet_ = false;
    say(status_, text(now.status));
    say(lastLine_, text(now.last_line));
    if (now.top >= 0) {
        list_->scrollTo(model_->index(now.top));
    } else if (!whole && !now.changes.empty() && held.isValid()) {
        // Rows came above: what a person was reading stays where it was.
        list_->scrollTo(held, QAbstractItemView::PositionAtTop);
    }
}

void FindsPanel::takeTheKeyboard()
{
    show(false);
    const int row = host_.finds_entrance();
    if (row >= 0) {
        quiet_ = true;
        choose(row);
        quiet_ = false;
        list_->scrollTo(model_->index(row));
    }
    list_->setFocus(Qt::OtherFocusReason);
}

bool FindsPanel::keyInTheList(QKeyEvent* event)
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
    case Qt::Key_Enter: break;
    default: return false;
    }
    event->accept();
    // The window's own table has a meaning for each, which is the page's: it is overridden here.
    if (event->type() != QEvent::KeyPress) {
        return true;
    }
    if (by == 0) {
        // Enter goes to the find as an arrow does, and the keyboard goes with it.
        const QModelIndex at = list_->currentIndex();
        if (at.isValid()) {
            act_([this, at] { host_.finds_choose(static_cast<std::size_t>(at.row())); });
            show(false);
            if (left) {
                left();
            }
        }
        return true;
    }
    int row = -1;
    act_([this, by, &row] { row = host_.finds_step(by); });
    show(false);
    if (row >= 0) {
        list_->scrollTo(model_->index(row));
    }
    return true;
}

bool FindsPanel::eventFilter(QObject* watched, QEvent* event)
{
    const QEvent::Type type = event->type();
    if (watched == list_ && (type == QEvent::KeyPress || type == QEvent::ShortcutOverride)) {
        return keyInTheList(static_cast<QKeyEvent*>(event)) || QWidget::eventFilter(watched, event);
    }
    if (watched == list_->viewport() && type == QEvent::Resize) {
        // Its words break elsewhere, so every row is as tall as it is now.
        Q_EMIT delegate_->sizeHintChanged(QModelIndex());
    }
    return QWidget::eventFilter(watched, event);
}

} // namespace quorra_qt
