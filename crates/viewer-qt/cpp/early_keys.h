// The keys a person types while the field they asked for by a key is not there yet (ADR 11457).

#pragma once

#include <memory>
#include <vector>

#include <QKeyEvent>
#include <QObject>
#include <QPointer>

class QWidget;

namespace quorra_qt {

/// Keeps every key that comes to a window until a field takes them, in the order they were typed.
///
/// A field that is made, or shown, by a function posted to the event loop comes after the keys that
/// already wait in it: a word typed at once behind its chord would be the page's shortcuts. This stands
/// from the chord until the field has the keyboard, and a field in a window of its own gets the keys
/// for as long as the desktop gives them to the window beneath.
class EarlyKeys : public QObject {
public:
    explicit EarlyKeys(QWidget* window);
    ~EarlyKeys() override;

    /// Gives `field` what was typed so far, and from now on each key as it comes.
    void giveTo(QWidget* field);

protected:
    bool eventFilter(QObject* watched, QEvent* event) override;

private:
    QPointer<QWidget> window_;
    QPointer<QWidget> field_;
    std::vector<std::unique_ptr<QKeyEvent>> kept_;
};

} // namespace quorra_qt
