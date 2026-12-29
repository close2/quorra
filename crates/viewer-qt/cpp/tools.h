// The widgets of the row of buttons and of the bar beneath it: a button that draws its picture in
// the palette's colour, and a strip that puts behind *more* what its width has no room for.
//
// What stands where, what is lit and what a typed page means are `viewer_host::tools`'s; what is
// here is Qt's half (ADR 11164).

#pragma once

#include <cstdint>
#include <functional>
#include <vector>

#include <QToolButton>
#include <QWidget>

class QMenu;

namespace quorra_qt {

/// What stands at a place, as `QtToolPlace::kind` says it.
enum class Kind : std::uint8_t { Command, Menu, Page, Size, Task, Hand, Line, Space };

/// The side of the square a picture is drawn in, in logical pixels.
constexpr int kPicture = 20;

/// A button of a strip. What it switches being on is shown twice, by the style's own ground and by
/// a line beneath, since the ground alone is a shade few people see in every theme.
class ToolButton : public QToolButton
{
public:
    explicit ToolButton(QWidget* parent);

    /// What a double click does, for a tool that can stay in the hand; without it a second click is
    /// a click.
    std::function<void()> kept;

    QSize sizeHint() const override;

protected:
    void initStyleOption(QStyleOptionToolButton* option) const override;
    void paintEvent(QPaintEvent* event) override;
    void mouseDoubleClickEvent(QMouseEvent* event) override;
};

/// One line of things, from the start of the line to its end, never two: what has no room goes
/// behind a button at the end.
///
/// `QToolBar` hides what does not fit too, from the end alone, and the page's number has to be the
/// last thing to go (ADR 10757).
class ToolStrip : public QWidget
{
public:
    /// Which of the places stay, for their widths, the room and what *more* takes.
    using Fit = std::function<std::vector<bool>(const std::vector<int>&, int, int)>;
    /// Fills the menu of *more* with the places that were hidden, by their index.
    using Fill = std::function<void(QMenu*, const std::vector<std::size_t>&)>;

    struct Item
    {
        Kind kind;
        /// What is shown there; none for the room between.
        QWidget* widget;
        /// Whether it is there at all just now: the tool in the hand is not always.
        bool wanted = true;
    };

    ToolStrip(QWidget* parent, int height, Fit fit, Fill fill);

    /// Puts `items` in place of what stands here, whose widgets are let go. `more` where the button
    /// is there whatever fits.
    void setItems(std::vector<Item> items, bool more);

    /// Whether the place at `index` is there at all.
    void setWanted(std::size_t index, bool wanted);

    /// Lays the things out again, after a word in one of them changed.
    void arrange();

    const std::vector<Item>& items() const { return items_; }
    QToolButton* more() const { return more_; }

    QSize sizeHint() const override;
    QSize minimumSizeHint() const override;

protected:
    void resizeEvent(QResizeEvent* event) override;
    void changeEvent(QEvent* event) override;

private:
    std::vector<Item> items_;
    std::vector<std::size_t> hidden_;
    Fit fit_;
    ToolButton* more_;
    int height_;
    bool always_ = false;
    bool arranging_ = false;
};

} // namespace quorra_qt
