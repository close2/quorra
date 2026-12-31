// The strip beside the page: who really signed, and what only looks signed (ADRs 11102, 11106, 11427).
//
// What stands in it, where and in which colours is `viewer_host::signature_strip`'s; these are the
// widgets.

#pragma once

#include <functional>
#include <vector>

#include <QWidget>

#include "rust/cxx.h"

class QPainter;

namespace quorra_qt {

struct QtOver;
struct QtStrip;
struct QtStroke;
class PlateButton;

/// `strokes` drawn with every length and point times `times`.
void drawStrokes(QPainter& painter, const rust::Vec<QtStroke>& strokes, qreal times);

/// The strip. Its plates are buttons, so Tab reaches them, Enter opens one and a screen reader reads a
/// list of whole sentences.
class StripView : public QWidget
{
public:
    /// `pressed` is told the plate's place, from the top.
    StripView(std::function<void(std::size_t)> pressed, QWidget* parent);

    /// The strip as it is now; a plate that still stands keeps the keyboard.
    void show(const QtStrip& strip);
    /// Has a screen reader say `news`, when it has said what it is saying.
    void tell(const QString& news);
    /// How many plates there are.
    std::size_t plates() const { return plates_.size(); }

protected:
    void paintEvent(QPaintEvent* event) override;
    void resizeEvent(QResizeEvent* event) override;

private:
    void place();

    std::function<void(std::size_t)> pressed_;
    std::vector<PlateButton*> plates_;
};

} // namespace quorra_qt
