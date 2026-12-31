// The strip beside the page (ADRs 11102, 11106, 11427). Nothing of it is made before a document has
// something for it.

#include "signature_strip.h"

#include "noting.h"
#include "parts.h"
#include "window.h"

#include <QAbstractButton>
#include <QAccessible>
#include <QApplication>
#include <QEventLoop>
#include <QKeyEvent>
#include <QPainter>
#include <QPainterPath>
#include <QTextLayout>
#include <QTextOption>
#include <QTimer>
#include <QtMath>

#include <algorithm>
#include <utility>

namespace quorra_qt {

namespace {

/// The room between a plate and the strip's edges, in logical pixels.
constexpr qreal kRound = 4.0;
/// How large a plate's shape is, in logical pixels.
constexpr qreal kShape = 22.0;

/// `words` in `room`, on two lines at most, the last one ended by an ellipsis where they go on.
void drawTwoLines(QPainter& painter, const QRectF& room, const QString& words)
{
    const QFontMetricsF metrics(painter.font(), painter.device());
    QTextLayout layout(words, painter.font());
    QTextOption breaks;
    breaks.setWrapMode(QTextOption::WrapAtWordBoundaryOrAnywhere);
    layout.setTextOption(breaks);
    layout.beginLayout();
    QTextLine first = layout.createLine();
    if (first.isValid()) {
        first.setLineWidth(room.width());
    }
    layout.endLayout();
    const int ends = first.isValid() ? first.textLength() : 0;
    const QString rest = words.mid(ends).trimmed();
    painter.drawText(QRectF(room.left(), room.top(), room.width(), metrics.height()),
                     static_cast<int>(Qt::AlignLeading | Qt::AlignTop), words.left(ends).trimmed());
    if (!rest.isEmpty()) {
        painter.drawText(
            QRectF(room.left(), room.top() + metrics.height(), room.width(), metrics.height()),
            static_cast<int>(Qt::AlignLeading | Qt::AlignTop),
            metrics.elidedText(rest, Qt::ElideRight, room.width()));
    }
}

} // namespace

void drawStrokes(QPainter& painter, const rust::Vec<QtStroke>& strokes, qreal times)
{
    painter.setBrush(Qt::NoBrush);
    for (const QtStroke& stroke : strokes) {
        if (stroke.points.size() < 2) {
            continue;
        }
        QPainterPath path(QPointF(stroke.points[0], stroke.points[1]) * times);
        for (std::size_t index = 2; index + 1 < stroke.points.size(); index += 2) {
            path.lineTo(QPointF(stroke.points[index], stroke.points[index + 1]) * times);
        }
        if (stroke.closed) {
            path.closeSubpath();
        }
        QPen pen(QColor(stroke.red, stroke.green, stroke.blue), stroke.width * times, Qt::SolidLine,
                 Qt::RoundCap, Qt::RoundJoin);
        if (stroke.dash > 0.0F && stroke.width > 0.0F) {
            // Qt counts a dash in pen widths, and a round cap would close the gaps.
            const qreal dash = stroke.dash / stroke.width;
            pen.setCapStyle(Qt::FlatCap);
            pen.setDashPattern({dash, dash});
        }
        painter.setPen(pen);
        painter.drawPath(path);
    }
}

/// One plate.
class PlateButton : public QAbstractButton
{
public:
    explicit PlateButton(QWidget* parent) : QAbstractButton(parent)
    {
        // A click leaves the keyboard with the page; Tab brings it here.
        setFocusPolicy(Qt::TabFocus);
        setAttribute(Qt::WA_Hover);
    }

    void say(const QtPlate& plate, bool wide)
    {
        const QString sentence = quorra_qt::text(plate.sentence);
        if (accessibleName() != sentence) {
            setAccessibleName(sentence);
            setToolTip(plainTip(sentence));
        }
        plate_ = plate;
        wide_ = wide;
        update();
    }

    /// Its top edge and height, in logical pixels.
    std::pair<qreal, qreal> stands() const { return {plate_.top, plate_.height}; }

protected:
    void paintEvent(QPaintEvent*) override
    {
        QPainter painter(this);
        painter.setRenderHint(QPainter::Antialiasing);
        const QPalette& colours = palette();
        QColor edge = colours.color(QPalette::Text);
        edge.setAlphaF(0.35F);
        QPen pen(edge, 1.0);
        if (plate_.dashed) {
            pen.setStyle(Qt::DashLine);
        }
        if (hasFocus()) {
            pen = QPen(colours.color(QPalette::Highlight), 2.0);
        }
        painter.setPen(pen);
        painter.setBrush(underMouse() ? colours.color(QPalette::AlternateBase) : colours.color(QPalette::Base));
        const QRectF edges = QRectF(rect()).adjusted(1, 1, -1, -1);
        const qreal round = plate_.flag ? 0.0 : 5.0;
        painter.drawRoundedRect(edges, round, round);
        if (plate_.flag && !plate_.picture.empty()) {
            // A flag has a pole at its left, which no plate has.
            const QtStroke& stroke = plate_.picture.front();
            painter.fillRect(QRectF(edges.left(), edges.top(), 3.0, edges.height()),
                             QColor(stroke.red, stroke.green, stroke.blue));
        }

        const qreal left = wide_ ? 6.0 : (width() - kShape) / 2.0;
        painter.save();
        painter.translate(left, (height() - kShape) / 2.0);
        drawStrokes(painter, plate_.picture, kShape);
        painter.restore();
        if (!wide_) {
            return;
        }
        painter.setPen(colours.color(QPalette::Text));
        const qreal from = left + kShape + 7.0;
        const qreal across = std::max(1.0, width() - from - 5.0);
        QFont small = font();
        small.setPointSizeF(std::max(1.0, small.pointSizeF() * 0.85));
        QFont strong = small;
        strong.setBold(true);
        const QFontMetricsF upper(strong, this);
        const QFontMetricsF lower(small, this);
        const QString under = quorra_qt::text(plate_.under);
        const bool two = lower.horizontalAdvance(under) > across;
        const qreal tall = upper.height() + lower.height() * (two ? 2.0 : 1.0);
        const qreal top = std::max(1.0, (height() - tall) / 2.0);
        painter.setFont(strong);
        painter.drawText(QRectF(from, top, across, upper.height()),
                         static_cast<int>(Qt::AlignLeading | Qt::AlignTop),
                         upper.elidedText(quorra_qt::text(plate_.heading), Qt::ElideRight, across));
        painter.setFont(small);
        drawTwoLines(painter, QRectF(from, top + upper.height(), across, lower.height() * 2.0), under);
    }

    void keyPressEvent(QKeyEvent* event) override
    {
        if (event->key() == Qt::Key_Return || event->key() == Qt::Key_Enter) {
            click();
            return;
        }
        QAbstractButton::keyPressEvent(event);
    }

private:
    QtPlate plate_{};
    bool wide_ = true;
};

StripView::StripView(std::function<void(std::size_t)> pressed, QWidget* parent)
    : QWidget(parent), pressed_(std::move(pressed))
{
}

void StripView::show(const QtStrip& strip)
{
    setAccessibleName(text(strip.name));
    while (plates_.size() > strip.plates.size()) {
        // A press on one of them may be what brought this about.
        plates_.back()->hide();
        plates_.back()->deleteLater();
        plates_.pop_back();
    }
    while (plates_.size() < strip.plates.size()) {
        auto* plate = new PlateButton(this);
        const std::size_t index = plates_.size();
        connect(plate, &QAbstractButton::clicked, this, [this, index] { pressed_(index); });
        if (index > 0) {
            QWidget::setTabOrder(plates_.back(), plate);
        }
        plates_.push_back(plate);
    }
    for (std::size_t index = 0; index < plates_.size(); ++index) {
        plates_[index]->say(strip.plates[index], strip.wide);
    }
    place();
    for (PlateButton* plate : plates_) {
        plate->show();
    }
    QWidget::show();
}

void StripView::tell(const QString& news)
{
    if (news.isEmpty() || !QAccessible::isActive()) {
        return;
    }
#if QT_VERSION >= QT_VERSION_CHECK(6, 8, 0)
    QAccessibleAnnouncementEvent event(this, news);
#else
    setAccessibleDescription(news);
    QAccessibleEvent event(this, QAccessible::DescriptionChanged);
#endif
    QAccessible::updateAccessibility(&event);
}

void StripView::resizeEvent(QResizeEvent* event)
{
    QWidget::resizeEvent(event);
    place();
}

void StripView::place()
{
    for (PlateButton* plate : plates_) {
        const auto [top, tall] = plate->stands();
        plate->setGeometry(qRound(kRound), qRound(top), std::max(1, width() - 2 * qRound(kRound)), qRound(tall));
    }
}

void StripView::paintEvent(QPaintEvent*)
{
    QPainter painter(this);
    painter.fillRect(rect(), palette().window());
    QColor edge = palette().color(QPalette::WindowText);
    edge.setAlphaF(0.2F);
    painter.fillRect(QRect(0, 0, 1, height()), edge);
}

rust::Vec<rust::String> strip_checks(rust::Box<Host> host)
{
    qputenv("QT_QPA_PLATFORM", "offscreen");
    qunsetenv("QT_QPA_PLATFORMTHEME");
    static char program[] = "pdf-viewer-qt-checks";
    static char* argv[] = {program, nullptr};
    static int argc = 1;
    QApplication app(argc, argv);

    rust::Vec<rust::String> failed;
    const auto fail = [&failed](const QString& sentence) {
        const QByteArray utf8 = sentence.toUtf8();
        failed.push_back(rust::String(utf8.constData(), static_cast<std::size_t>(utf8.size())));
    };
    const auto turn = [](int milliseconds) {
        QEventLoop loop;
        QTimer::singleShot(milliseconds, &loop, &QEventLoop::quit);
        loop.exec();
    };
    const auto press = [](QWidget* at, int key) {
        for (const QEvent::Type type : {QEvent::KeyPress, QEvent::KeyRelease}) {
            QKeyEvent event(type, key, Qt::NoModifier);
            QCoreApplication::sendEvent(at, &event);
        }
    };

    MainWindow window(std::move(host));
    window.resize(1200, 800);
    window.show();
    window.activateWindow();
    for (int look = 0; look < 1000 && (window.strip_ == nullptr || !window.strip_->isVisible()); ++look) {
        turn(5);
    }
    if (window.strip_ == nullptr || window.strip_->plates() != 2) {
        fail(QStringLiteral("no strip with two plates came"));
        return failed;
    }
    // Wide, narrow and wide again: the strip is the page's neighbour, and both fill the window.
    const auto stands = [&](const QString& when) {
        turn(100);
        const QRect page = window.page_->geometry();
        const QRect strip = window.strip_->geometry();
        if (strip.left() != page.right() + 1 || strip.right() + 1 != window.room_->width() || strip.top() != page.top()) {
            fail(QStringLiteral("%1 the page ends at %2 and the strip is from %3 to %4 of %5")
                     .arg(when)
                     .arg(page.right() + 1)
                     .arg(strip.left())
                     .arg(strip.right() + 1)
                     .arg(window.room_->width()));
        }
        return strip.width();
    };
    const int wide = stands(QStringLiteral("wide"));
    window.resize(700, 800);
    const int narrow = stands(QStringLiteral("narrow"));
    window.resize(1200, 800);
    if (narrow >= wide || stands(QStringLiteral("wide again")) != wide) {
        fail(QStringLiteral("the strip is %1 wide, and %2 in a narrow window").arg(wide).arg(narrow));
    }
    // F6 goes from the page to the line above it, and on to the strip.
    window.page_->setFocus();
    window.goRound(false);
    window.goRound(false);
    QWidget* plate = window.focusWidget();
    if (plate == nullptr || !window.strip_->isAncestorOf(plate)) {
        fail(QStringLiteral("F6 does not reach the strip"));
        return failed;
    }
    if (!plate->accessibleName().contains(QStringLiteral("Anna Berg"))) {
        fail(QStringLiteral("the first plate is read as \"%1\"").arg(plate->accessibleName()));
    }
    press(plate, Qt::Key_Return);
    turn(50);
    if (window.noteBox_ == nullptr) {
        fail(QStringLiteral("Enter on a plate opens no card"));
    }
    return failed;
}

} // namespace quorra_qt
