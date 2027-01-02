#pragma once

// The list of the document's pages, ISO 32000-2 §12.3.4's panel, as a person chooses in it (ADR 11705).
//
// What a press, a key and a rectangle choose is `viewer_host::page_choice`'s; this widget says what was done
// and shows the answer.

#include <functional>
#include <vector>

#include <QListView>

class QRubberBand;
class QTimer;

namespace quorra_qt {

/// A `QListView` whose choice is the host's. Its selection is a picture of it.
class PageListView : public QListView
{
public:
    explicit PageListView(QWidget* parent = nullptr);

    /// The button went down on this row.
    std::function<void(int row, Qt::KeyboardModifiers held)> pressed;
    /// It came up again; `true` where it had moved away meanwhile.
    std::function<void(bool dragged)> released;
    /// A rectangle touches these rows now, and the last time `true`.
    std::function<void(const std::vector<int>& rows, Qt::KeyboardModifiers held, bool ends)> round;
    /// A key went down, where the pages stand as the numbers say. Whether it was the list's.
    std::function<bool(const QKeyEvent& event, int across, int down)> key;
    /// The list came on the screen, or went from it.
    std::function<void(bool seen)> seen;

    /// Shows what is chosen, with the keyboard on row `at`, which is brought into sight where `follow`.
    void showTheChoice(const std::vector<int>& rows, int at, bool follow);
    /// Whether some of row `row` can be seen.
    bool isInSight(int row) const;

protected:
    bool event(QEvent* event) override;
    void mousePressEvent(QMouseEvent* event) override;
    void mouseMoveEvent(QMouseEvent* event) override;
    void mouseReleaseEvent(QMouseEvent* event) override;
    void mouseDoubleClickEvent(QMouseEvent* event) override;
    void keyPressEvent(QKeyEvent* event) override;
    void showEvent(QShowEvent* event) override;
    void hideEvent(QHideEvent* event) override;

private:
    /// Draws the rectangle to where the pointer is, and says which rows it touches.
    void stretch(bool ends);
    /// Where the list is scrolled to, which the rectangle's corner stays with.
    QPoint scrolledTo() const;

    /// Where the button went down, in the window's own pixels.
    QPoint from_;
    /// The corner of the rectangle, as the list would have it were it not scrolled.
    QPoint corner_;
    /// Whether the press was on a page, and whether one between pages has become a rectangle.
    bool onAPage_ = false;
    bool rounding_ = false;
    QRubberBand* band_ = nullptr;
    /// Scrolls on while the pointer stands over an edge.
    QTimer* edge_ = nullptr;
};

} // namespace quorra_qt
