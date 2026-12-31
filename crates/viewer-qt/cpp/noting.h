#pragma once

// The box of a note and the bar at the marked words, over the page (ADRs 11354, 11355).
//
// What they say and what a press on them does is `viewer_host::noting`'s and `viewer_host::marked_bar`'s;
// these are the widgets. Neither class has a signal of its own, so what a press does is handed in.

#include <functional>
#include <vector>

#include <QFrame>
#include <QIcon>
#include <QString>

#include "rust/cxx.h"

class QHBoxLayout;
class QScrollArea;

namespace quorra_qt {

struct QtNoteBox;

/// The box of one note: who wrote it, when, what, the answers to it, and a field where one writes.
class NoteBox : public QFrame
{
public:
    /// What the box tells the window.
    struct Tells
    {
        /// The field says this now.
        std::function<void(const QString&)> typed;
        /// The button of this number was pressed (`viewer_host::noting::Button`).
        std::function<void(unsigned char)> pressed;
        /// Escape.
        std::function<void()> left;
        /// Ctrl+Enter, or Enter where the field is one line.
        std::function<void()> kept;
    };

    NoteBox(const QtNoteBox& shown, Tells tells, QWidget* parent);

    /// As wide as `room` lets it be, and as tall as that makes it. Its size.
    QSize fitted(QSize room);
    /// Gives the keyboard to the field, or to the first button.
    void takeTheKeyboard();
    /// The field, where something is written.
    QWidget* field() const { return field_; }

protected:
    bool event(QEvent* event) override;
    /// Tab goes round what is in here; the page beneath has the key for its own annotations.
    bool focusNextPrevChild(bool next) override;
    bool eventFilter(QObject* watched, QEvent* event) override;
    void mousePressEvent(QMouseEvent* event) override;
    void wheelEvent(QWheelEvent* event) override;

private:
    /// The part that is read and scrolls, or nothing where there is nothing to read.
    QWidget* reading(const QtNoteBox& shown);

    Tells tells_;
    QWidget* field_ = nullptr;
    QWidget* first_ = nullptr;
    QScrollArea* reads_ = nullptr;
};

/// The bar at the marked words: a row of the window's own commands as pictures.
class MarkedBar : public QFrame
{
public:
    MarkedBar(const QString& name, QWidget* parent);

    /// One more button, which does `pressed`.
    void add(const QIcon& picture, const QString& name, const QString& tip, std::function<void()> pressed);
    /// Gives the keyboard to the first button.
    void takeTheKeyboard();

protected:
    bool event(QEvent* event) override;
    /// Tab goes round what is in here; the page beneath has the key for its own annotations.
    bool focusNextPrevChild(bool next) override;
    bool eventFilter(QObject* watched, QEvent* event) override;
    void mousePressEvent(QMouseEvent* event) override;
    void wheelEvent(QWheelEvent* event) override;

private:
    QHBoxLayout* row_;
};

} // namespace quorra_qt
