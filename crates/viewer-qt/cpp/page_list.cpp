#include "page_list.h"

#include <algorithm>
#include <cstdlib>

#include <QApplication>
#include <QItemSelection>
#include <QKeyEvent>
#include <QMouseEvent>
#include <QNativeGestureEvent>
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
    connect(edge_, &QTimer::timeout, this, [this] { stretch(false); });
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
        const bool every = press->key() == Qt::Key_A && press->modifiers() == Qt::ControlModifier;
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
            if (!press->modifiers().testFlag(Qt::AltModifier)) {
                event->accept();
                return true;
            }
            break;
        default:
            if (every) {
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
    if (onAPage_ || (!rounding_ && (at - from_).manhattanLength() < QApplication::startDragDistance())) {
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

void PageListView::keyPressEvent(QKeyEvent* event)
{
    int across = 1;
    int down = 1;
    const QModelIndex first = indexAt(QPoint(viewport()->width() / 2, viewport()->height() / 2));
    const QModelIndex one = first.isValid() ? first : model()->index(0, 0);
    const QRect cell = visualRect(one);
    if (cell.height() > 0) {
        down = std::max(1, viewport()->height() / (cell.height() + spacing()));
        for (int row = one.row() + 1;
             row < model()->rowCount() && visualRect(model()->index(row, 0)).top() == cell.top(); ++row) {
            ++across;
        }
        for (int row = one.row() - 1;
             row >= 0 && visualRect(model()->index(row, 0)).top() == cell.top(); --row) {
            ++across;
        }
    }
    if (key(*event, across, down)) {
        event->accept();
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
