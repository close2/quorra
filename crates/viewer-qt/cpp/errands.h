// The errands of the window without a document (ADR 11657): a tile for each, the dialogue of the one that is
// done there, and the line at its end. Which there are and what comes next is Rust's.

#pragma once

#include <cstdint>
#include <functional>
#include <vector>

#include <QPointer>
#include <QString>
#include <QWidget>

#include "viewer-qt/src/bridge.cxx.h"

class QFrame;
class QLabel;

namespace quorra_qt {

class SmallerDialog;

/// Widgets of one width beside each other, in as many lines as the width they have asks for.
class Flow : public QWidget
{
public:
    /// Each at least `narrowest` wide, and no more than `most` in a line.
    Flow(int narrowest, int most, QWidget* parent);

    void put(QWidget* one);
    void clear();
    [[nodiscard]] QWidget* first() const { return all_.empty() ? nullptr : all_.front(); }

    [[nodiscard]] QSize sizeHint() const override;
    [[nodiscard]] QSize minimumSizeHint() const override;

protected:
    void resizeEvent(QResizeEvent* event) override;
    void changeEvent(QEvent* event) override;

private:
    void place();

    int narrowest_;
    int most_;
    std::vector<QWidget*> all_;
};

/// What the window does for an errand.
struct ErrandAsks {
    /// The window is done.
    std::function<void()> done;
    /// This is said of a press that did nothing.
    std::function<void(const QString& what)> say;
};

class Errands : public QObject
{
public:
    Errands(QWidget& window, Starting& start, ErrandAsks asks);

    /// The line: what is being done, and what came of it. Hidden while there is nothing to say.
    [[nodiscard]] QWidget* line() const;
    /// The tiles.
    [[nodiscard]] QWidget* tiles(QWidget* parent);

    /// Shows the errand as it is now, and looks again when it says so.
    void show();

private:
    void chooseFor(std::size_t row, const QString& title);
    void goesOn(bool done);
    void showTheLine();
    void press(std::size_t act);
    void putUp();
    void askWhere();

    QWidget& window_;
    Starting& start_;
    ErrandAsks asks_;
    QFrame* line_;
    QLabel* says_;
    QLabel* longer_;
    Flow* buttons_;
    std::vector<QString> acts_;
    std::uint64_t number_ = 0;
    QPointer<SmallerDialog> smaller_;
    bool waits_ = false;
};

} // namespace quorra_qt
