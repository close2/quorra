// The line above the page and the room it stands in (ADR 11213). What is said and for how long is
// `viewer_host::message_line`'s; what is here is Qt's half, in the look of KDE's message widget.

#pragma once

#include <functional>

#include <QColor>
#include <QFrame>
#include <QWidget>

class QTimer;

namespace quorra_qt {

/// The page's area with what stands above it, the bar of the task and beneath it the line, and beside it
/// the signatures' strip.
///
/// They have a row of their own of the height the host says, and lie over the page's top for as long as
/// that row is less than they need (ADRs 11214, 11296).
class PageRoom : public QWidget {
public:
    explicit PageRoom(QWidget* page);

    /// The bar of the task, which this widget holds from then on.
    void setBar(QWidget* bar);
    /// The bar appeared, went or has another height.
    void barMoved() { place(); }
    /// The line, or none; the one before it is thrown away.
    void setLine(QWidget* line);
    /// The line that stands.
    QWidget* line() const { return line_; }
    /// How tall the row above the page is, for the bar and the line together.
    void setRow(int row);
    /// The strip beside the page, which this widget holds from then on.
    void setStrip(QWidget* strip);
    /// How wide the strip is: nothing where there is none.
    void setStripWidth(int width);
    /// What stands in the page's place, held by this widget from then on; with none the page does again.
    void setGrid(QWidget* grid);
    /// How tall the line is in this width.
    int lineHeight() const;

    QSize sizeHint() const override;
    QSize minimumSizeHint() const override;

    /// Called when the width has changed.
    std::function<void()> resized;

protected:
    void resizeEvent(QResizeEvent* event) override;

private:
    void place();

    QWidget* page_;
    QWidget* bar_ = nullptr;
    QWidget* line_ = nullptr;
    QWidget* strip_ = nullptr;
    QWidget* grid_ = nullptr;
    int row_ = 0;
    int stripWidth_ = 0;
};

/// The frame of a line: a rounded edge of its kind's colour round a ground with a little of it.
class MessageFrame : public QFrame {
public:
    MessageFrame(int kind, QWidget* parent);

    /// Called when the pointer or the keyboard comes to it, and when it leaves.
    std::function<void(bool)> held;

protected:
    void paintEvent(QPaintEvent* event) override;
    void enterEvent(QEnterEvent* event) override;
    void leaveEvent(QEvent* event) override;

private:
    QColor colour_;
};

} // namespace quorra_qt
