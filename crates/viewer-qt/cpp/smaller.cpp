// The dialogue of *Make Smaller…* and of the archive's three steps (smaller.h).

#include "smaller.h"

#include <algorithm>
#include <utility>

#include <QAccessible>
#include <QButtonGroup>
#include <QCheckBox>
#include <QHBoxLayout>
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

/// How far one of the largest and the line for a size stand in from the left.
constexpr int kIn = 26;

QLabel* words(QWidget* parent)
{
    QLabel* label = plainLabel(QString(), parent);
    label->setWordWrap(true);
    return label;
}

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
    for (std::size_t at = 0; at < about_.size() && at < now.about.size(); ++at) {
        about_[at]->setText(text(now.about[at]));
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

void SmallerDialog::keyboardTo(std::uint32_t id)
{
    for (const Shown& shown : rows_) {
        if (shown.id == id && shown.button != nullptr) {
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
    Shown shown{row.id, row.kind, whole, words(whole), words(whole), words(whole)};
    const std::uint32_t id = row.id;
    if (row.kind == kPart || row.kind == kMore) {
        auto* arrow = new QToolButton(whole);
        arrow->setAutoRaise(true);
        arrow->setCheckable(true);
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
    // A size is short, and one that wrapped would take the room of its name.
    shown.value->setWordWrap(false);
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
    across->addLayout(said, 1);
    if (row.kind == kBar || row.kind == kChoice || row.kind == kTick) {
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
        if (auto* arrow = qobject_cast<QToolButton*>(shown.button)) {
            arrow->setArrowType(row.on ? Qt::DownArrow : Qt::RightArrow);
        }
    }
    QWidget* control = shown.line != nullptr ? static_cast<QWidget*>(shown.line) : shown.button;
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
