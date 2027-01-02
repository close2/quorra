// What keeps a dialogue from answering with a key or a press that was made at the window under it.

#pragma once

#include <QApplication>
#include <QDialog>
#include <QEvent>
#include <QKeyEvent>
#include <QMouseEvent>
#include <QObject>
#include <QSet>
#include <QWidget>

namespace quorra_qt {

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

} // namespace quorra_qt
