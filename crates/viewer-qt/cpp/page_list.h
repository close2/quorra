#pragma once

// The list of the document's pages, ISO 32000-2 §12.3.4's panel, as a person chooses in it (ADR 11705).
//
// What a press, a key and a rectangle choose is `viewer_host::page_choice`'s; this widget says what was done
// and shows the answer.

#include <functional>
#include <utility>
#include <vector>

#include <QListView>

class QRubberBand;
class QTimer;

namespace quorra_qt {

/// What `PageModel` answers beside Qt's own roles: how wide the page is within its square picture.
constexpr int kPageWidthRole = Qt::UserRole;

/// A `QListView` whose choice is the host's. Its selection is a picture of it.
class PageListView : public QListView
{
public:
    explicit PageListView(QWidget* parent = nullptr);

    /// The button went down on this row.
    std::function<void(int row, Qt::KeyboardModifiers held)> pressed;
    /// It went down there a second time at once.
    std::function<void(int row, Qt::KeyboardModifiers held)> pressedTwice;
    /// It came up again; `true` where it had moved away meanwhile.
    std::function<void(bool dragged)> released;
    /// The chosen pages are dragged and would stand beside this row, behind it or before it; nowhere where it is
    /// less than nought. How many they are, and none where nothing is dragged any more.
    std::function<int(int row, bool behind)> dragged;
    /// How far the list scrolls on with pages held at `y` of its height.
    std::function<int(int y, int height)> scrollsAt;
    /// A rectangle touches these rows now, and the last time `true`.
    std::function<void(const std::vector<int>& rows, Qt::KeyboardModifiers held, bool ends)> round;
    /// A key went down, where the pages stand as the numbers say. Whether it was the list's.
    std::function<bool(const QKeyEvent& event, int across, int down)> key;
    /// The list came on the screen, or went from it.
    std::function<void(bool seen)> seen;
    /// One step larger, or smaller: whether the list is the grid.
    std::function<bool(bool larger)> step;
    /// So many times larger, as two fingers make it.
    std::function<void(double times)> pinch;

    /// Shows what is chosen, with the keyboard on row `at`, which is brought into sight where `follow`.
    void showTheChoice(const std::vector<int>& rows, int at, bool follow);
    /// The rows whose pages are cut, which are paler.
    void showTheCut(const std::vector<int>& rows);
    /// Whether some of row `row` can be seen.
    bool isInSight(int row) const;
    /// The rows in sight, from the first to the one behind the last.
    std::pair<int, int> inSight() const;
    /// The list is the grid, or one page under another.
    void setGrid(bool grid);

protected:
    bool event(QEvent* event) override;
    void mousePressEvent(QMouseEvent* event) override;
    void mouseMoveEvent(QMouseEvent* event) override;
    void mouseReleaseEvent(QMouseEvent* event) override;
    void mouseDoubleClickEvent(QMouseEvent* event) override;
    void keyPressEvent(QKeyEvent* event) override;
    void paintEvent(QPaintEvent* event) override;
    void wheelEvent(QWheelEvent* event) override;
    void showEvent(QShowEvent* event) override;
    void hideEvent(QHideEvent* event) override;

private:
    /// Draws the rectangle to where the pointer is, and says which rows it touches.
    void stretch(bool ends);
    /// Says where the dragged pages would go, with the pointer where it is, and draws it.
    void carry();
    /// How many pages stand beside one another.
    int across() const;
    /// The row whose page stands at a point of the window, and whether the point is beside the page.
    std::pair<int, bool> rowAt(const QPoint& at) const;
    /// Where the list is scrolled to, which the rectangle's corner stays with.
    QPoint scrolledTo() const;

    /// Where the button went down, in the window's own pixels.
    QPoint from_;
    /// The corner of the rectangle, as the list would have it were it not scrolled.
    QPoint corner_;
    /// Whether the press was on a page, and whether one between pages has become a rectangle.
    bool onAPage_ = false;
    /// The row beside whose page it went down.
    int beside_ = -1;
    /// The row whose page was pressed last. The list may be scrolled under the pointer by it, and the second
    /// press of two is for the same page.
    int last_ = -1;
    bool rounding_ = false;
    /// The pages chosen are dragged, so many of them, and would stand beside this row.
    bool carrying_ = false;
    int many_ = 0;
    int dropRow_ = -1;
    bool dropBehind_ = false;
    std::vector<int> cut_;
    QRubberBand* band_ = nullptr;
    /// Scrolls on while the pointer stands over an edge with a rectangle, or near it with pages.
    QTimer* edge_ = nullptr;
};

} // namespace quorra_qt
