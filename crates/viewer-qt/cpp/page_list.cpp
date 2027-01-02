#include "page_list.h"

#include <algorithm>
#include <cstdlib>

#include <QApplication>
#include <QItemSelection>
#include <QKeyEvent>
#include <QMouseEvent>
#include <QNativeGestureEvent>
#include <QPainter>
#include <QRubberBand>
#include <QScrollBar>
#include <QTimer>
#include <QWheelEvent>

namespace quorra_qt {

namespace {

// How often the list scrolls on while a rectangle is held over its edge, and how far.
constexpr int kEdgeEvery = 30;
constexpr int kEdgeStep = 24;

} // namespace

PageListView::PageListView(QWidget* parent) : QListView(parent)
{
    // Qt chooses nothing by itself; what the host says is shown all the same.
    setSelectionMode(QAbstractItemView::NoSelection);
    setSelectionRectVisible(false);
    setDragEnabled(false);
    edge_ = new QTimer(this);
    edge_->setInterval(kEdgeEvery);
    connect(edge_, &QTimer::timeout, this, [this] { carrying_ ? carry() : stretch(false); });
}

void PageListView::showTheChoice(const std::vector<int>& rows, int at, bool follow)
{
    if (model() == nullptr || selectionModel() == nullptr) {
        return;
    }
    const int count = model()->rowCount();
    QItemSelection chosen;
    for (std::size_t first = 0; first < rows.size();) {
        std::size_t last = first;
        while (last + 1 < rows.size() && rows[last + 1] == rows[last] + 1) {
            ++last;
        }
        if (rows[last] < count) {
            chosen.select(model()->index(rows[first], 0), model()->index(rows[last], 0));
        }
        first = last + 1;
    }
    selectionModel()->select(chosen, QItemSelectionModel::ClearAndSelect);
    const QModelIndex on = at >= 0 && at < count ? model()->index(at, 0) : QModelIndex();
    // Setting it would scroll to it whether it is to be followed or not.
    const bool scrolls = hasAutoScroll();
    setAutoScroll(false);
    selectionModel()->setCurrentIndex(on, QItemSelectionModel::NoUpdate);
    setAutoScroll(scrolls);
    if (follow && on.isValid()) {
        scrollTo(on, QAbstractItemView::EnsureVisible);
    }
}

bool PageListView::isInSight(int row) const
{
    return model() != nullptr && row >= 0 && row < model()->rowCount()
        && visualRect(model()->index(row, 0)).intersects(viewport()->rect());
}

std::pair<int, int> PageListView::inSight() const
{
    const int count = model() == nullptr ? 0 : model()->rowCount();
    const auto rect = [this](int row) { return visualRect(model()->index(row, 0)); };
    // The rows stand in order, so the first in sight is found in a few looks.
    const auto firstWhere = [&](const auto& is) {
        int from = 0;
        int to = count;
        while (from < to) {
            const int middle = from + (to - from) / 2;
            if (is(rect(middle))) {
                to = middle;
            } else {
                from = middle + 1;
            }
        }
        return from;
    };
    const int height = viewport()->height();
    return {firstWhere([](const QRect& at) { return at.bottom() >= 0; }),
            firstWhere([height](const QRect& at) { return at.top() >= height; })};
}

void PageListView::setGrid(bool grid)
{
    setFlow(grid ? QListView::LeftToRight : QListView::TopToBottom);
    setWrapping(grid);
}

std::pair<int, bool> PageListView::rowAt(const QPoint& at) const
{
    const QModelIndex on = indexAt(at);
    if (!on.isValid()) {
        return {-1, false};
    }
    const QRect cell = visualRect(on);
    const int wide = on.data(kPageWidthRole).toInt();
    const bool beside = std::abs(at.x() - cell.center().x()) > wide / 2
        && at.y() < cell.top() + iconSize().height();
    return {on.row(), beside};
}

bool PageListView::event(QEvent* event)
{
    if (event->type() == QEvent::NativeGesture && pinch) {
        auto* gesture = static_cast<QNativeGestureEvent*>(event);
        if (gesture->gestureType() == Qt::ZoomNativeGesture) {
            pinch(1.0 + gesture->value());
            event->accept();
            return true;
        }
    }
    // The window has meanings of its own for these, which are the page's.
    if (event->type() == QEvent::ShortcutOverride) {
        auto* press = static_cast<QKeyEvent*>(event);
        const Qt::KeyboardModifiers held = press->modifiers();
        const int letter = press->key();
        const bool every = held == Qt::ControlModifier
            && (letter == Qt::Key_A || letter == Qt::Key_X || letter == Qt::Key_C || letter == Qt::Key_V);
        const bool turns = letter == Qt::Key_R && !(held & ~Qt::KeyboardModifiers(Qt::ShiftModifier));
        const bool goes = held.testFlag(Qt::AltModifier)
            && (letter == Qt::Key_Up || letter == Qt::Key_Down || letter == Qt::Key_Left
                || letter == Qt::Key_Right);
        switch (press->key()) {
        case Qt::Key_Escape:
        case Qt::Key_Space:
        case Qt::Key_Return:
        case Qt::Key_Enter:
        case Qt::Key_Up:
        case Qt::Key_Down:
        case Qt::Key_Left:
        case Qt::Key_Right:
        case Qt::Key_PageUp:
        case Qt::Key_PageDown:
        case Qt::Key_Home:
        case Qt::Key_End:
        case Qt::Key_Delete:
            if (goes || !held.testFlag(Qt::AltModifier)) {
                event->accept();
                return true;
            }
            break;
        default:
            if (every || turns) {
                event->accept();
                return true;
            }
        }
    }
    return QListView::event(event);
}

QPoint PageListView::scrolledTo() const
{
    return {horizontalScrollBar()->value(), verticalScrollBar()->value()};
}

void PageListView::mousePressEvent(QMouseEvent* event)
{
    if (event->button() != Qt::LeftButton) {
        QListView::mousePressEvent(event);
        return;
    }
    from_ = event->position().toPoint();
    const auto [row, beside] = rowAt(from_);
    onAPage_ = row >= 0 && !beside;
    beside_ = beside ? row : -1;
    rounding_ = false;
    last_ = onAPage_ ? row : -1;
    if (onAPage_) {
        pressed(row, event->modifiers());
    } else {
        corner_ = from_ + scrolledTo();
    }
    event->accept();
}

void PageListView::mouseMoveEvent(QMouseEvent* event)
{
    if (!event->buttons().testFlag(Qt::LeftButton)) {
        QListView::mouseMoveEvent(event);
        return;
    }
    event->accept();
    const QPoint at = event->position().toPoint();
    if (carrying_) {
        carry();
        return;
    }
    if (!rounding_ && (at - from_).manhattanLength() < QApplication::startDragDistance()) {
        return;
    }
    if (onAPage_) {
        carrying_ = true;
        edge_->start();
        carry();
        return;
    }
    rounding_ = true;
    if (!edge_->isActive()) {
        edge_->start();
    }
    stretch(false);
}

void PageListView::mouseReleaseEvent(QMouseEvent* event)
{
    if (event->button() != Qt::LeftButton) {
        QListView::mouseReleaseEvent(event);
        return;
    }
    event->accept();
    if (rounding_) {
        stretch(true);
        rounding_ = false;
        edge_->stop();
        band_->hide();
    } else if (carrying_) {
        carry();
        carrying_ = false;
        edge_->stop();
        many_ = 0;
        dropRow_ = -1;
        viewport()->update();
        released(true);
    } else if (onAPage_) {
        released((event->position().toPoint() - from_).manhattanLength()
                 >= QApplication::startDragDistance());
    } else if (beside_ >= 0) {
        // Beside the page, and no rectangle came of it: as good as on the page.
        pressed(beside_, event->modifiers());
        released(false);
    }
    onAPage_ = false;
    beside_ = -1;
}

void PageListView::mouseDoubleClickEvent(QMouseEvent* event)
{
    const int row = last_;
    last_ = -1;
    if (event->button() == Qt::LeftButton && row >= 0 && row < model()->rowCount()) {
        // The button comes up over a list that may be the grid no more.
        onAPage_ = false;
        beside_ = -1;
        rounding_ = false;
        pressedTwice(row, event->modifiers());
        event->accept();
        return;
    }
    // The second press of two is a press like the first.
    mousePressEvent(event);
}

void PageListView::wheelEvent(QWheelEvent* event)
{
    const int turned = event->angleDelta().y();
    if (event->modifiers().testFlag(Qt::ControlModifier) && turned != 0 && step(turned > 0)) {
        event->accept();
        return;
    }
    QListView::wheelEvent(event);
}

void PageListView::stretch(bool ends)
{
    const QPoint at = viewport()->mapFromGlobal(QCursor::pos());
    const QRect inside = viewport()->rect();
    if (!ends && at.y() < inside.top()) {
        verticalScrollBar()->setValue(verticalScrollBar()->value() - kEdgeStep);
    } else if (!ends && at.y() > inside.bottom()) {
        verticalScrollBar()->setValue(verticalScrollBar()->value() + kEdgeStep);
    }
    const QPoint to(std::clamp(at.x(), inside.left(), inside.right()),
                    std::clamp(at.y(), inside.top(), inside.bottom()));
    const QRect drawn = QRect(corner_ - scrolledTo(), to).normalized();
    if (band_ == nullptr) {
        band_ = new QRubberBand(QRubberBand::Rectangle, viewport());
    }
    band_->setGeometry(drawn);
    band_->show();
    std::vector<int> rows;
    for (int row = 0; row < model()->rowCount(); ++row) {
        if (visualRect(model()->index(row, 0)).intersects(drawn)) {
            rows.push_back(row);
        }
    }
    round(rows, QGuiApplication::keyboardModifiers(), ends);
}

int PageListView::across() const
{
    const QRect one = visualRect(model()->index(0, 0));
    int beside = 1;
    while (beside < model()->rowCount() && visualRect(model()->index(beside, 0)).top() == one.top()) {
        ++beside;
    }
    return beside;
}

void PageListView::carry()
{
    const QPoint at = viewport()->mapFromGlobal(QCursor::pos());
    const QRect inside = viewport()->rect();
    if (const int on = scrollsAt(at.y(), inside.height()); on != 0) {
        verticalScrollBar()->setValue(verticalScrollBar()->value() + on);
    }
    int row = -1;
    bool behind = false;
    // Over the page beside the panel they are going nowhere.
    if (at.x() >= inside.left() && at.x() <= inside.right()) {
        const int y = std::clamp(at.y(), inside.top(), inside.bottom());
        // The row first, and then the page in it: what is right of the last page belongs to that row.
        std::pair<int, int> nearest;
        const auto off = [](int point, int from, int to) { return std::max({from - point, point - to, 0}); };
        const auto [first, last] = inSight();
        for (int one = first; one < last; ++one) {
            const QRect cell = visualRect(model()->index(one, 0));
            const std::pair<int, int> far(off(y, cell.top(), cell.bottom()),
                                          off(at.x(), cell.left(), cell.right()));
            if (row < 0 || far < nearest) {
                nearest = far;
                row = one;
                behind = across() > 1 ? at.x() > cell.center().x() : y > cell.center().y();
            }
        }
    }
    many_ = dragged(row, behind);
    dropRow_ = many_ > 0 ? row : -1;
    dropBehind_ = behind;
    viewport()->update();
}

void PageListView::showTheCut(const std::vector<int>& rows)
{
    if (cut_ != rows) {
        cut_ = rows;
        viewport()->update();
    }
}

void PageListView::paintEvent(QPaintEvent* event)
{
    QListView::paintEvent(event);
    if (cut_.empty() && many_ == 0) {
        return;
    }
    QPainter painter(viewport());
    painter.setRenderHint(QPainter::Antialiasing);
    QColor veil = palette().color(QPalette::Base);
    veil.setAlphaF(0.6F);
    for (const int row : cut_) {
        painter.fillRect(visualRect(model()->index(row, 0)), veil);
    }
    if (many_ == 0) {
        return;
    }
    const QColor colour = palette().color(QPalette::Highlight);
    constexpr int kThick = 4;
    if (dropRow_ >= 0) {
        const QRect cell = visualRect(model()->index(dropRow_, 0));
        QRect line;
        if (across() > 1) {
            const int x = dropBehind_ ? cell.right() + 1 : cell.left();
            line = QRect(std::clamp(x - kThick / 2, 0, viewport()->width() - kThick), cell.top(), kThick,
                         cell.height());
        } else {
            const int y = dropBehind_ ? cell.bottom() + 1 : cell.top();
            line = QRect(cell.left(), std::clamp(y - kThick / 2, 0, viewport()->height() - kThick),
                         cell.width(), kThick);
        }
        // It may stand between two pages that are chosen.
        painter.fillRect(line.adjusted(-1, -1, 1, 1), palette().color(QPalette::HighlightedText));
        painter.fillRect(line, colour);
    }
    // Right of the pointer and below it, as far as the list goes.
    const QString number = QString::number(many_);
    QFont bold = font();
    bold.setBold(true);
    painter.setFont(bold);
    const QFontMetrics letters(bold);
    const int high = letters.height() + 4;
    const QSize size(std::max(high, letters.horizontalAdvance(number) + 14), high);
    const QPoint at = viewport()->mapFromGlobal(QCursor::pos()) + QPoint(14, 14);
    const QRect round(QPoint(std::clamp(at.x(), 0, std::max(0, viewport()->width() - size.width())),
                             std::clamp(at.y(), 0, std::max(0, viewport()->height() - size.height()))),
                      size);
    painter.setPen(palette().color(QPalette::HighlightedText));
    painter.setBrush(colour);
    painter.drawRoundedRect(round, high / 2.0, high / 2.0);
    painter.setPen(palette().color(QPalette::HighlightedText));
    painter.drawText(round, Qt::AlignCenter, number);
}

void PageListView::keyPressEvent(QKeyEvent* event)
{
    int down = 1;
    const QModelIndex first = indexAt(QPoint(viewport()->width() / 2, viewport()->height() / 2));
    const QModelIndex one = first.isValid() ? first : model()->index(0, 0);
    const QRect cell = visualRect(one);
    if (cell.height() > 0) {
        down = std::max(1, viewport()->height() / (cell.height() + spacing()));
    }
    if (key(*event, across(), down)) {
        event->accept();
        if (carrying_) {
            // Escape calls it off; any other key may have moved the list under the pointer.
            carry();
        }
    } else {
        // The window's own table has the rest, which a list would search its rows by.
        event->ignore();
    }
}

void PageListView::showEvent(QShowEvent* event)
{
    QListView::showEvent(event);
    seen(true);
}

void PageListView::hideEvent(QHideEvent* event)
{
    QListView::hideEvent(event);
    seen(false);
}

} // namespace quorra_qt
