// The menu of a right click, a long press or the menu key, as a `QMenu` (ADRs 10755, 11212). What it
// holds and what a line does are `viewer_host::context_menu`'s; made each time it opens, and gone when it
// closes.

#include "parts.h"
#include "tools.h"
#include "window.h"

#include <QContextMenuEvent>
#include <QLineEdit>
#include <QMenu>
#include <QMouseEvent>
#include <QPlainTextEdit>
#include <QPointingDevice>
#include <QStyleHints>
#include <QTabBar>
#include <QTabWidget>
#include <QTimer>
#include <QToolBar>

#include <algorithm>

namespace quorra_qt {

namespace {

/// How far a finger may stray, in logical pixels, and still be pressing rather than dragging.
constexpr qreal kStray = 12.0;

/// Whether a finger or a pen made it, which have no second button.
bool byTouch(const QMouseEvent* event)
{
    const auto kind = event->pointerType();
    return kind == QPointingDevice::PointerType::Finger || kind == QPointingDevice::PointerType::Pen;
}

} // namespace

bool PageArea::restBegins(const QMouseEvent* event)
{
    spent_ = false;
    if (!byTouch(event)) {
        return false;
    }
    restsAt_ = event->position();
    if (hold_ == nullptr) {
        hold_ = new QTimer(this);
        hold_->setSingleShot(true);
        connect(hold_, &QTimer::timeout, this, [this] {
            if (restsAt_) {
                const QPointF at = *restsAt_;
                restsAt_.reset();
                spent_ = true;
                Q_EMIT menuAsked(at, mapToGlobal(at).toPoint(), false);
            }
        });
    }
    hold_->start(QGuiApplication::styleHints()->mousePressAndHoldInterval());
    return true;
}

bool PageArea::restGoesOn(const QPointF& to, bool lifted)
{
    if (restsAt_) {
        if (!lifted && QLineF(*restsAt_, to).length() < kStray) {
            return false;
        }
        hold_->stop();
        report(*std::exchange(restsAt_, std::nullopt), 1);
    }
    return !spent_;
}

void PageArea::contextMenuEvent(QContextMenuEvent* event)
{
    event->accept();
    const bool byKey = event->reason() == QContextMenuEvent::Keyboard;
    Q_EMIT menuAsked(event->pos(), event->globalPos(), byKey);
}

void MainWindow::openMenuOnThePage(const QPointF& at, const QPoint& global, bool byKey)
{
    if (busy_) {
        return;
    }
    QtContextMenu shown;
    const qreal scale = page_->devicePixelRatioF();
    {
        Busy guard(busy_);
        shown = byKey ? host_->menu_by_key()
                      : host_->menu_at(static_cast<float>(at.x() * scale), static_cast<float>(at.y() * scale));
        applyUpdates();
    }
    QPoint where = global;
    if (byKey) {
        // Beneath the thing it is about, or in the upper middle where it is about the page.
        QPointF corner(page_->width() / 2.0, page_->height() / 3.0);
        for (const QtQuad& quad : shown.beside) {
            corner = QPointF(std::min({quad.x0, quad.x1, quad.x2, quad.x3}) / scale,
                             std::max({quad.y0, quad.y1, quad.y2, quad.y3}) / scale);
        }
        corner.setX(std::clamp<qreal>(corner.x(), 0.0, page_->width()));
        corner.setY(std::clamp<qreal>(corner.y(), 0.0, page_->height()));
        where = page_->mapToGlobal(corner).toPoint();
    }
    popUp(new QMenu(this), shown, where);
}

void MainWindow::popUp(QMenu* menu, const QtContextMenu& shown, const QPoint& where)
{
    menu->setAttribute(Qt::WA_DeleteOnClose);
    if (shown.places.empty()) {
        // A field's own menu opens all the same.
        if (menu->isEmpty()) {
            delete menu;
            return;
        }
    } else {
        menu->setObjectName(QStringLiteral("contextMenu"));
        menu->setAccessibleName(text(shown.name));
        menu->setToolTipsVisible(true);
        if (!menu->isEmpty()) {
            menu->addSeparator();
        }
    }
    for (const QtToolPlace& place : shown.places) {
        if (static_cast<Kind>(place.kind) == Kind::Line) {
            menu->addSeparator();
            continue;
        }
        const QtCommandEntry& entry = place.entries.front();
        QAction* action = commandLine(menu, entry);
        if (!entry.checkable) {
            action->setIcon(pictureOf(
                host_->tool_picture(place.label, false, layoutDirection() == Qt::RightToLeft)));
        }
        const std::size_t index = entry.index;
        connect(action, &QAction::triggered, this, [this, index] {
            if (busy_) {
                return;
            }
            QString words;
            {
                Busy guard(busy_);
                words = text(host_->choose_in_the_menu(index));
                applyUpdates();
            }
            if (!words.isEmpty()) {
                find_->show();
                needle_->setText(words);
                needle_->setFocus();
                needle_->selectAll();
            }
        });
    }
    menu->popup(where);
}

bool MainWindow::contextMenuInside(QObject* watched, QContextMenuEvent* event)
{
    if (busy_) {
        return false;
    }
    auto* widget = qobject_cast<QWidget*>(watched);
    if (widget != nullptr && widget == documents_->tabBar()) {
        QTabBar* bar = documents_->tabBar();
        const bool byKey = event->reason() == QContextMenuEvent::Keyboard;
        const int tab = byKey ? bar->currentIndex() : bar->tabAt(event->pos());
        if (tab < 0) {
            return false;
        }
        QtContextMenu shown;
        {
            Busy guard(busy_);
            shown = host_->menu_of_tab(static_cast<std::size_t>(tab));
            applyUpdates();
        }
        popUp(new QMenu(this), shown,
              byKey ? bar->mapToGlobal(bar->tabRect(tab).bottomLeft()) : event->globalPos());
        return true;
    }
    // A field that is typed into keeps Qt's own menu, with Cut, Copy and Paste, and has the lines for a
    // field beneath them.
    const bool placed = std::any_of(controls_.begin(), controls_.end(), [widget](QWidget* control) {
        return widget != nullptr && (control == widget || control->isAncestorOf(widget));
    });
    if (!placed) {
        return false;
    }
    QMenu* own = nullptr;
    if (auto* line = qobject_cast<QLineEdit*>(widget)) {
        own = line->createStandardContextMenu();
    } else if (auto* lines = qobject_cast<QPlainTextEdit*>(widget)) {
        own = lines->createStandardContextMenu();
    } else if (auto* around = qobject_cast<QPlainTextEdit*>(widget->parentWidget())) {
        own = around->createStandardContextMenu();
    }
    if (own == nullptr) {
        return false;
    }
    const QPoint middle = widget->mapTo(page_, widget->rect().center());
    const qreal scale = page_->devicePixelRatioF();
    QtContextMenu shown;
    {
        Busy guard(busy_);
        shown = host_->menu_at(static_cast<float>(middle.x() * scale), static_cast<float>(middle.y() * scale));
        applyUpdates();
    }
    popUp(own, shown, event->globalPos());
    return true;
}

} // namespace quorra_qt
