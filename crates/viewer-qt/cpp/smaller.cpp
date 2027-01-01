// The dialogue of *Make Smaller…* and of the archive's three steps (smaller.h).

#include "smaller.h"

#include <algorithm>
#include <utility>

#include <QAccessible>
#include <QButtonGroup>
#include <QCheckBox>
#include <QHBoxLayout>
#include <QImage>
#include <QKeyEvent>
#include <QLabel>
#include <QLineEdit>
#include <QMouseEvent>
#include <QPainter>
#include <QPushButton>
#include <QRadioButton>
#include <QScrollArea>
#include <QSignalBlocker>
#include <QStyle>
#include <QStyleOptionFocusRect>
#include <QToolButton>
#include <QVBoxLayout>

#include "parts.h"

namespace quorra_qt {

namespace {

// `viewer_host::smaller::Kind::number`'s.
constexpr unsigned char kBar = 0;
constexpr unsigned char kPart = 1;
constexpr unsigned char kRest = 2;
constexpr unsigned char kOne = 3;
constexpr unsigned char kChoice = 4;
constexpr unsigned char kLine = 5;
constexpr unsigned char kTick = 6;
constexpr unsigned char kMore = 7;
constexpr unsigned char kWords = 8;
constexpr unsigned char kBarred = 9;
constexpr unsigned char kOpens = 10;
constexpr unsigned char kPicture = 11;

/// How far one of the largest and the line for a size stand in from the left.
constexpr int kIn = 26;

QLabel* words(QWidget* parent)
{
    QLabel* label = plainLabel(QString(), parent);
    label->setWordWrap(true);
    return label;
}

/// What a row comes to. It stands on one line as long as there is room for that, and on more where the letters
/// are large and the window is not; a label of Qt's that may wrap wraps early.
class ValueLabel : public QLabel
{
public:
    explicit ValueLabel(QWidget* parent) : QLabel(parent)
    {
        setTextFormat(Qt::PlainText);
        setWordWrap(true);
        setAlignment(Qt::AlignRight | Qt::AlignVCenter);
    }

    QSize sizeHint() const override
    {
        // A dot more than the words: a width that is rounded down would break them.
        return QSize(fontMetrics().horizontalAdvance(text()) + 2, fontMetrics().height());
    }
};

void bold(QLabel* label)
{
    QFont font = label->font();
    font.setBold(true);
    label->setFont(font);
}

/// A row whose words press its button, as the words of a button do.
class RowOfAButton : public QWidget
{
public:
    explicit RowOfAButton(QWidget* parent) : QWidget(parent) {}

    QAbstractButton* button = nullptr;

    /// Tab reaches it though it has nothing to press, so that a keyboard scrolls to it and a screen reader
    /// says it.
    void isRead() { setFocusPolicy(Qt::StrongFocus); }

protected:
    void paintEvent(QPaintEvent*) override
    {
        if (!hasFocus()) {
            return;
        }
        QPainter painter(this);
        QStyleOptionFocusRect ring;
        ring.initFrom(this);
        ring.backgroundColor = palette().color(QPalette::Window);
        style()->drawPrimitive(QStyle::PE_FrameFocusRect, &ring, &painter, this);
    }
    void mousePressEvent(QMouseEvent* event) override
    {
        if (event->button() == Qt::LeftButton && button != nullptr) {
            button->setFocus(Qt::MouseFocusReason);
        }
    }
    void mouseReleaseEvent(QMouseEvent* event) override
    {
        if (event->button() == Qt::LeftButton && button != nullptr
            && rect().contains(event->position().toPoint())) {
            button->click();
        }
    }
};

} // namespace

/// Colours beside each other. The rows say the same in words, so a screen reader passes over it.
class SmallerBar : public QWidget
{
public:
    SmallerBar(QWidget* parent, QSize size) : QWidget(parent)
    {
        setFixedHeight(size.height());
        if (size.width() > 0) {
            setFixedWidth(size.width());
        }
    }

    void show(const QtSmallerRow& row)
    {
        wide_.assign(row.wide.begin(), row.wide.end());
        shades_.assign(row.shades.begin(), row.shades.end());
        update();
    }

protected:
    void paintEvent(QPaintEvent*) override
    {
        QPainter painter(this);
        if (shades_.size() == 1 && wide_.front() == 0) {
            painter.fillRect(rect(), QColor::fromRgb(shades_.front()));
            return;
        }
        double from = 0;
        for (std::size_t part = 0; part < shades_.size(); ++part) {
            const double across = width() * wide_[part] / 1000.0;
            painter.fillRect(QRectF(from, 0, across, height()), QColor::fromRgb(shades_[part]));
            from += across;
        }
    }

private:
    std::vector<std::uint16_t> wide_;
    std::vector<std::uint32_t> shades_;
};

/// A page drawn twice, of which one drawing is in sight. The space bar and the pointer show the other for as
/// long as they are held, and a row that loses the keyboard meanwhile lets go.
class SmallerPage : public QWidget
{
public:
    SmallerPage(QWidget* parent, std::function<void(bool down)> holds)
        : QWidget(parent), holds_(std::move(holds))
    {
        setFocusPolicy(Qt::StrongFocus);
        QSizePolicy policy(QSizePolicy::Expanding, QSizePolicy::Preferred);
        policy.setHeightForWidth(true);
        setSizePolicy(policy);
    }

    void show(const QtSmallerRow& row, const std::function<QtDrawing(bool original)>& drawing)
    {
        if (row.drawing != number_) {
            number_ = row.drawing;
            will_ = number_ == 0 ? QImage() : imageOf(drawing(false));
            now_ = number_ == 0 ? QImage() : imageOf(drawing(true));
            updateGeometry();
        }
        original_ = row.on;
        update();
    }

    bool hasHeightForWidth() const override { return true; }
    int heightForWidth(int width) const override { return placeOf(width).height() + 2 * kAbout; }
    QSize sizeHint() const override { return QSize(200, heightForWidth(200)); }

protected:
    void paintEvent(QPaintEvent*) override
    {
        QPainter painter(this);
        painter.setRenderHint(QPainter::SmoothPixmapTransform);
        painter.drawImage(QRect(QPoint(kAbout, kAbout), placeOf(width())), original_ ? now_ : will_);
        if (hasFocus()) {
            // A line about the page and not the style's own ring, which lays a tint over what is in it.
            painter.setPen(QPen(palette().color(QPalette::Highlight), 2));
            painter.drawRect(QRect(QPoint(1, 1), placeOf(width()) + QSize(2 * kAbout - 2, 2 * kAbout - 2)));
        }
    }
    void keyPressEvent(QKeyEvent* event) override
    {
        if (event->key() != Qt::Key_Space) {
            QWidget::keyPressEvent(event);
            return;
        }
        hold(true);
    }
    void keyReleaseEvent(QKeyEvent* event) override
    {
        if (event->key() != Qt::Key_Space) {
            QWidget::keyReleaseEvent(event);
            return;
        }
        // A key that is held is told again and again.
        if (!event->isAutoRepeat()) {
            hold(false);
        }
    }
    void mousePressEvent(QMouseEvent* event) override
    {
        if (event->button() == Qt::LeftButton) {
            hold(true);
        }
    }
    void mouseReleaseEvent(QMouseEvent* event) override
    {
        if (event->button() == Qt::LeftButton) {
            hold(false);
        }
    }
    void focusInEvent(QFocusEvent* event) override
    {
        QWidget::focusInEvent(event);
        update();
    }
    void focusOutEvent(QFocusEvent* event) override
    {
        QWidget::focusOutEvent(event);
        update();
        // A page that is taken out lets go of nothing.
        if (isVisible()) {
            hold(false);
        }
    }

private:
    /// The room about the page, which its focus ring stands in.
    static constexpr int kAbout = 3;

    static QImage imageOf(const QtDrawing& drawing)
    {
        const int width = static_cast<int>(drawing.width);
        // The bytes belong to the answer, and the picture outlives it.
        return QImage(drawing.dots.data(), width, static_cast<int>(drawing.height), width * 4,
                      QImage::Format_RGBA8888)
            .copy();
    }

    /// How large it stands where there is `width`: no larger than it was drawn.
    QSize placeOf(int width) const
    {
        if (will_.isNull()) {
            return QSize(0, 0);
        }
        const QSize whole = will_.size() / devicePixelRatioF();
        const int wide = std::clamp(width - 2 * kAbout, 1, std::max(whole.width(), 1));
        return QSize(wide, std::max(1, whole.height() * wide / std::max(whole.width(), 1)));
    }

    void hold(bool down)
    {
        if (down_ != down) {
            down_ = down;
            holds_(down);
        }
    }

    std::function<void(bool down)> holds_;
    std::uint64_t number_ = 0;
    QImage now_;
    QImage will_;
    bool original_ = false;
    bool down_ = false;
};

SmallerDialog::SmallerDialog(QWidget* parent, SmallerAsks asks, const QtSmaller& now)
    : QDialog(parent), asks_(std::move(asks))
{
    setWindowTitle(text(now.title));
    auto* whole = new QVBoxLayout(this);
    area_ = new QScrollArea(this);
    area_->setWidgetResizable(true);
    area_->setFrameShape(QFrame::NoFrame);
    area_->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    // Its rows take the keyboard, and it scrolls to them.
    area_->setFocusPolicy(Qt::NoFocus);
    auto* inside = new QWidget(area_);
    auto* over = new QVBoxLayout(inside);
    for (const rust::String& says : now.about) {
        QLabel* label = words(inside);
        label->setText(text(says));
        over->addWidget(label);
        about_.push_back(label);
    }
    held_ = new QWidget(inside);
    column_ = new QVBoxLayout(held_);
    column_->setContentsMargins(0, 0, 0, 0);
    column_->setSpacing(8);
    over->addWidget(held_);
    over->addStretch(1);
    area_->setWidget(inside);
    whole->addWidget(area_, 1);
    says_ = words(this);
    whole->addWidget(says_);

    auto* foot = new QHBoxLayout();
    foot->addStretch(1);
    close_ = new QPushButton(text(now.close), this);
    close_->setAutoDefault(false);
    connect(close_, &QPushButton::clicked, this, &QDialog::reject);
    foot->addWidget(close_);
    stop_ = new QPushButton(text(now.stop), this);
    stop_->setAutoDefault(false);
    connect(stop_, &QPushButton::clicked, this, [this] { asks_.stopped(); });
    foot->addWidget(stop_);
    go_ = new QPushButton(text(now.go), this);
    go_->setDefault(true);
    connect(go_, &QPushButton::clicked, this, [this] { asks_.on(); });
    foot->addWidget(go_);
    whole->addLayout(foot);

    show(now);
    // Not wider than the window it stands over, down to what its buttons need.
    resize(std::clamp(parent->width(), 280, 560), std::clamp(parent->height() * 4 / 5, 360, 640));
    keyboardTo(now.first);
}

void SmallerDialog::show(const QtSmaller& now)
{
    showing_ = true;
    makeRoom(now);
    // A page that is looked at has nothing said over it.
    for (std::size_t at = 0; at < about_.size(); ++at) {
        const bool said = at < now.about.size();
        about_[at]->setVisible(said);
        if (said) {
            about_[at]->setText(text(now.about[at]));
        }
    }
    const QWidget* had = focusWidget();
    const bool inARow = had != nullptr && held_->isAncestorOf(had);
    showTheRows(now);
    const QString says = text(now.says);
    if (says_->text() != says) {
        says_->setText(says);
        says_->setVisible(!says.isEmpty());
        if (isVisible() && !says.isEmpty()) {
#if QT_VERSION >= QT_VERSION_CHECK(6, 8, 0)
            QAccessibleAnnouncementEvent said(this, says);
#else
            QAccessibleEvent said(says_, QAccessible::Alert);
#endif
            QAccessible::updateAccessibility(&said);
        }
    }
    // Qt hands the keyboard of a row that is hidden to whatever comes next, so it is asked of the row that had it.
    const bool went = inARow && !had->isVisibleTo(this);
    if (went || (!now.works && stop_->hasFocus()) || (!now.good && go_->hasFocus())) {
        // The keyboard on a row that went, or on a button that is not to be pressed, would be nowhere.
        keyboardTo(now.first);
    }
    go_->setText(text(now.go));
    stop_->setEnabled(now.works);
    go_->setEnabled(now.good);
    showing_ = false;
}

void SmallerDialog::makeRoom(const QtSmaller& now)
{
    const bool looks = std::any_of(now.rows.begin(), now.rows.end(),
                                   [](const QtSmallerRow& row) { return row.kind == kPicture; });
    if (looks && !beforeAPage_.isValid()) {
        beforeAPage_ = size();
        resize(size().expandedTo(parentWidget()->size()));
    } else if (!looks && beforeAPage_.isValid()) {
        resize(beforeAPage_);
        beforeAPage_ = QSize();
    }
}

void SmallerDialog::keyboardTo(std::uint32_t id)
{
    for (const Shown& shown : rows_) {
        if (shown.id != id) {
            continue;
        }
        if (shown.page != nullptr) {
            shown.page->setFocus(Qt::OtherFocusReason);
        } else if (shown.button != nullptr) {
            shown.button->setFocus(Qt::OtherFocusReason);
        }
    }
}

void SmallerDialog::showTheRows(const QtSmaller& now)
{
    // Those that stay are changed where they stand, so that the keyboard and the place scrolled to stay too.
    const auto isOf = [](const Shown& shown, const QtSmallerRow& row) {
        return shown.id == row.id && shown.kind == row.kind;
    };
    std::vector<Shown> before;
    before.swap(rows_);
    std::size_t next = 0;
    for (const QtSmallerRow& row : now.rows) {
        const auto from = before.begin() + static_cast<std::ptrdiff_t>(next);
        const auto stays = std::find_if(from, before.end(),
                                        [&](const Shown& shown) { return isOf(shown, row); });
        if (stays != before.end()) {
            for (auto went = from; went != stays; ++went) {
                takeOut(*went);
            }
            next = static_cast<std::size_t>(stays - before.begin()) + 1;
            rows_.push_back(*stays);
        } else {
            rows_.push_back(rowOf(row));
            column_->insertWidget(next < before.size() ? column_->indexOf(before[next].whole) : -1,
                                  rows_.back().whole);
        }
        change(rows_.back(), row);
    }
    for (; next < before.size(); ++next) {
        takeOut(before[next]);
    }
    // Tab goes from the top down, whichever row came last, and then to the buttons.
    QWidget* last = nullptr;
    const auto then = [&last](QWidget* control) {
        if (last != nullptr) {
            setTabOrder(last, control);
        }
        last = control;
    };
    for (const Shown& shown : rows_) {
        if (shown.button != nullptr) {
            then(shown.button);
        } else if (shown.line != nullptr) {
            then(shown.line);
        } else if (shown.page != nullptr) {
            then(shown.page);
        } else if (shown.whole->focusPolicy() != Qt::NoFocus) {
            then(shown.whole);
        }
    }
    for (QPushButton* button : {close_, stop_, go_}) {
        then(button);
    }
}

void SmallerDialog::takeOut(const Shown& shown)
{
    // One of its controls may be what called.
    shown.whole->hide();
    column_->removeWidget(shown.whole);
    shown.whole->deleteLater();
}

SmallerDialog::Shown SmallerDialog::rowOf(const QtSmallerRow& row)
{
    auto* whole = new RowOfAButton(held_);
    auto* across = new QHBoxLayout(whole);
    // A share with nothing to show stands under those that have an arrow.
    const bool in = row.kind == kOne || row.kind == kLine || row.kind == kRest || row.kind == kBarred;
    across->setContentsMargins(in ? kIn : 0, 0, 0, 0);
    Shown shown{row.id, row.kind, whole, words(whole), new ValueLabel(whole), words(whole)};
    const std::uint32_t id = row.id;
    if (row.kind == kPart || row.kind == kMore) {
        auto* arrow = new QToolButton(whole);
        arrow->setAutoRaise(true);
        arrow->setCheckable(true);
        arrow->setFocusPolicy(Qt::StrongFocus);
        connect(arrow, &QToolButton::clicked, this, [this, id] { asks_.pressed(id); });
        shown.button = arrow;
    } else if (row.kind == kOpens) {
        auto* arrow = new QToolButton(whole);
        arrow->setAutoRaise(true);
        arrow->setArrowType(row.on ? Qt::LeftArrow : Qt::RightArrow);
        arrow->setFocusPolicy(Qt::StrongFocus);
        connect(arrow, &QToolButton::clicked, this, [this, id] { asks_.pressed(id); });
        shown.button = arrow;
    } else if (row.kind == kChoice) {
        auto* choice = new QRadioButton(whole);
        QButtonGroup*& several = several_[row.of];
        if (several == nullptr) {
            several = new QButtonGroup(held_);
        }
        several->addButton(choice);
        connect(choice, &QRadioButton::toggled, this, [this, id](bool on) {
            if (on && !showing_) {
                asks_.pressed(id);
            }
        });
        shown.button = choice;
    } else if (row.kind == kTick) {
        auto* tick = new QCheckBox(whole);
        connect(tick, &QCheckBox::toggled, this, [this, id] {
            if (!showing_) {
                asks_.pressed(id);
            }
        });
        shown.button = tick;
    } else if (row.kind == kOne || row.kind == kBarred) {
        whole->isRead();
    }
    if (shown.button != nullptr) {
        whole->button = shown.button;
        across->addWidget(shown.button, 0, row.kind == kPart ? Qt::AlignVCenter : Qt::AlignTop);
    }
    shown.sentence->setForegroundRole(QPalette::PlaceholderText);
    if (row.kind == kBarred) {
        shown.title->setForegroundRole(QPalette::PlaceholderText);
    }
    if (row.kind == kWords) {
        across->addWidget(shown.sentence);
        return shown;
    }
    auto* said = new QVBoxLayout();
    said->setSpacing(2);
    auto* line = new QHBoxLayout();
    if (row.kind == kPart || row.kind == kRest) {
        auto* swatch = new SmallerBar(whole, QSize(12, 12));
        swatch->show(row);
        line->addWidget(swatch);
        line->addSpacing(4);
    }
    line->addWidget(shown.title, 1);
    line->addWidget(shown.value);
    if (row.kind == kLine) {
        shown.line = new QLineEdit(text(row.typed), whole);
        shown.line->setMaximumWidth(120);
        line->addWidget(shown.line);
        connect(shown.line, &QLineEdit::textEdited, this,
                [this, id](const QString& typed) { asks_.typed(id, typed); });
    }
    said->addLayout(line);
    if (row.kind == kBar) {
        shown.bar = new SmallerBar(whole, QSize(0, 18));
        said->addWidget(shown.bar);
    }
    said->addWidget(shown.sentence);
    if (row.kind == kPicture) {
        shown.page = new SmallerPage(whole, [this, id](bool down) { asks_.held(id, down); });
        said->addWidget(shown.page);
    }
    across->addLayout(said, 1);
    if (row.kind == kBar || row.kind == kChoice || row.kind == kTick
        || row.kind == kPicture) {
        bold(shown.title);
    }
    return shown;
}

void SmallerDialog::change(const Shown& shown, const QtSmallerRow& row)
{
    const QString title = text(row.title);
    const QString value = text(row.value);
    const QString sentence = text(row.sentence);
    const std::pair<QLabel*, const QString&> labels[] = {
        {shown.title, title}, {shown.value, value}, {shown.sentence, sentence}};
    for (const auto& [label, says] : labels) {
        label->setText(says);
        label->setVisible(!says.isEmpty());
    }
    if (shown.bar != nullptr) {
        shown.bar->show(row);
    }
    if (shown.button != nullptr) {
        shown.button->setChecked(row.on);
        if (auto* arrow = qobject_cast<QToolButton*>(shown.button); arrow != nullptr && row.kind != kOpens) {
            arrow->setArrowType(row.on ? Qt::DownArrow : Qt::RightArrow);
        }
    }
    if (shown.page != nullptr) {
        shown.page->show(row, asks_.drawing);
    }
    QWidget* control = shown.line != nullptr ? static_cast<QWidget*>(shown.line) : shown.button;
    if (shown.page != nullptr) {
        control = shown.page;
    }
    if (control == nullptr && shown.whole->focusPolicy() != Qt::NoFocus) {
        control = shown.whole;
    }
    if (control != nullptr) {
        control->setAccessibleName(value.isEmpty() ? title : QStringLiteral("%1, %2").arg(title, value));
        control->setAccessibleDescription(sentence);
    }
}

void SmallerDialog::keepInSight()
{
    QWidget* at = focusWidget();
    if (at != nullptr && held_->isAncestorOf(at)) {
        area_->ensureWidgetVisible(at);
    }
}

void SmallerDialog::resizeEvent(QResizeEvent* event)
{
    QDialog::resizeEvent(event);
    keepInSight();
}

void SmallerDialog::keyPressEvent(QKeyEvent* event)
{
    if (event->key() == Qt::Key_Escape && asks_.back()) {
        event->accept();
        return;
    }
    // Enter follows a row that leads somewhere.
    if (event->key() == Qt::Key_Return || event->key() == Qt::Key_Enter) {
        for (const Shown& shown : rows_) {
            if (shown.kind == kOpens && shown.button->hasFocus()) {
                event->accept();
                shown.button->click();
                return;
            }
        }
    }
    // Enter while nothing is ready waits; the dialogue stays.
    if ((event->key() == Qt::Key_Return || event->key() == Qt::Key_Enter) && !go_->isEnabled()) {
        event->accept();
        return;
    }
    QDialog::keyPressEvent(event);
}

void SmallerDialog::goes()
{
    ended_ = true;
    close();
}

void SmallerDialog::done(int result)
{
    if (!ended_) {
        ended_ = true;
        asks_.closed();
    }
    QDialog::done(result);
}

} // namespace quorra_qt
