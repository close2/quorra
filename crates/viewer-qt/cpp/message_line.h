// The line above the page and the room it stands in (ADR 11213). What is said and for how long is
// `viewer_host::message_line`'s; what is here is Qt's half, in the look of KDE's message widget.

#pragma once

#include <functional>

#include <QColor>
#include <QFrame>
#include <QWidget>

class QTimer;

namespace quorra_qt {

/// The page's area with the line above it.
///
/// The line has a row of its own of the height the host says, and lies over the page's top for as long as
/// that row is less than it needs.
class PageRoom : public QWidget {
public:
    explicit PageRoom(QWidget* page);

    /// The line, or none; the one before it is thrown away.
    void setLine(QWidget* line);
    /// The line that stands.
    QWidget* line() const { return line_; }
    /// How tall the row above the page is.
    void setRow(int row);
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
    QWidget* line_ = nullptr;
    int row_ = 0;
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
