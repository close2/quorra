#include "early_keys.h"

#include <utility>

#include <QCoreApplication>
#include <QWidget>
#include <QWindow>

namespace quorra_qt {

EarlyKeys::EarlyKeys(QWidget* window) : window_(window)
{
    // Before the window: a key press is first told to its `QWindow`, and one beneath a dialogue is
    // thrown away there.
    QCoreApplication::instance()->installEventFilter(this);
}

EarlyKeys::~EarlyKeys() = default;

void EarlyKeys::giveTo(QWidget* field)
{
    field_ = field;
    for (const std::unique_ptr<QKeyEvent>& key : std::exchange(kept_, {})) {
        // Enter closes the field's dialogue; what was typed after it was meant for the window.
        QWidget* const to = field_ != nullptr && field_->isVisible() ? field_.data() : window_.data();
        if (to != nullptr) {
            QCoreApplication::sendEvent(to, key.get());
        }
    }
}

bool EarlyKeys::eventFilter(QObject* watched, QEvent* event)
{
    if (window_ == nullptr) {
        return false;
    }
    if (event->type() == QEvent::ShortcutOverride) {
        // Asked of the widget with the keyboard before a shortcut is looked for: taken, the key comes
        // as a press.
        auto* const asked = qobject_cast<QWidget*>(watched);
        const bool here = watched == window_->windowHandle()
            || (asked != nullptr && asked->window() == window_);
        if (here) {
            event->accept();
        }
        return here;
    }
    if (watched != window_->windowHandle()
        || (event->type() != QEvent::KeyPress && event->type() != QEvent::KeyRelease)) {
        return false;
    }
    auto* const key = static_cast<QKeyEvent*>(event);
    if (field_ == nullptr) {
        kept_.emplace_back(key->clone());
    } else if (field_->isVisible()) {
        QCoreApplication::sendEvent(field_, key);
    } else {
        return false;
    }
    return true;
}

} // namespace quorra_qt
