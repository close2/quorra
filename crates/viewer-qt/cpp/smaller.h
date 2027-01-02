// The dialogue of *Make Smaller…* and of the archive's three steps in Qt's own controls (ADRs 11587, 11667). Which rows there are and what each
// says is `viewer_host::smaller`'s; the sizes arrive while it is up, and a row that stays is changed where
// it stands.

#pragma once

#include <cstdint>
#include <functional>
#include <map>
#include <vector>

#include <QDialog>
#include <QSize>
#include <QString>

#include "viewer-qt/src/bridge.cxx.h"

class QAbstractButton;
class QButtonGroup;
class QLabel;
class QLineEdit;
class QPushButton;
class QScrollArea;
class QVBoxLayout;

namespace quorra_qt {

class SmallerBar;
class SmallerPage;

/// What the dialogue tells the window it stands over.
struct SmallerAsks {
    /// The row was pressed or set.
    std::function<void(std::uint32_t id)> pressed;
    /// This stands in the row's line.
    std::function<void(std::uint32_t id, const QString& typed)> typed;
    /// The key or the pointer is held down on the row, or let go of.
    std::function<void(std::uint32_t id, bool down)> held;
    /// The person wants out of what is shown; whether there was a way back in it, and the dialogue stays.
    std::function<bool()> back;
    /// The page that is looked at, as it is now or as it will be.
    std::function<QtDrawing(bool original)> drawing;
    /// What is being worked out is not wanted.
    std::function<void()> stopped;
    /// The dialogue was closed.
    std::function<void()> closed;
    /// The button that goes on was pressed.
    std::function<void()> on;
};

class SmallerDialog : public QDialog
{
public:
    SmallerDialog(QWidget* parent, SmallerAsks asks, const QtSmaller& now);

    /// Shows what holds now.
    void show(const QtSmaller& now);
    /// Goes, where the window ended it and not the person.
    void goes();

protected:
    void done(int result) override;
    void keyPressEvent(QKeyEvent* event) override;
    void resizeEvent(QResizeEvent* event) override;

private:
    struct Shown {
        std::uint32_t id;
        unsigned char kind;
        QWidget* whole;
        QLabel* title;
        QLabel* value;
        QLabel* sentence;
        SmallerBar* bar = nullptr;
        QAbstractButton* button = nullptr;
        QLineEdit* line = nullptr;
        SmallerPage* page = nullptr;
    };

    void showTheRows(const QtSmaller& now);
    void keyboardTo(std::uint32_t id);
    void takeOut(const Shown& shown);
    Shown rowOf(const QtSmallerRow& row);
    void change(const Shown& shown, const QtSmallerRow& row);
    void keepInSight();
    void makeRoom(const QtSmaller& now);

    SmallerAsks asks_;
    std::vector<Shown> rows_;
    std::vector<QLabel*> about_;
    QScrollArea* area_;
    /// Holds the rows.
    QWidget* held_;
    QVBoxLayout* column_;
    /// The choices of each several, by its number.
    std::map<unsigned char, QButtonGroup*> several_;
    QLabel* says_;
    QPushButton* close_;
    QPushButton* go_;
    QPushButton* stop_;
    /// The size it had before a page was looked at, which takes the room of the window beneath it.
    QSize beforeAPage_;
    /// Whether the controls are being set to what holds, which is nothing a person did.
    bool showing_ = false;
    /// Whether the window ended it.
    bool ended_ = false;
};

} // namespace quorra_qt
