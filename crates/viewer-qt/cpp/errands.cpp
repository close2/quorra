// The errands of the window without a document, in Qt's own controls.

#include "errands.h"

#include "dialogues.h"
#include "parts.h"
#include "smaller.h"
#include "tools.h"

#include <algorithm>
#include <cstddef>
#include <utility>

#include <QClipboard>
#include <QDragEnterEvent>
#include <QDropEvent>
#include <QEvent>
#include <QFileDialog>
#include <QFont>
#include <QFontMetrics>
#include <QFrame>
#include <QGuiApplication>
#include <QKeyEvent>
#include <QLabel>
#include <QLayout>
#include <QMimeData>
#include <QPushButton>
#include <QTimer>
#include <QUrl>
#include <QVBoxLayout>

namespace quorra_qt {

namespace {

/// The room between two things that stand beside each other.
constexpr int kBetween = 8;

rust::Str str(const QByteArray& utf8)
{
    return rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size()));
}

QLabel* wrapped(const QString& words, QWidget* parent)
{
    QLabel* label = plainLabel(words, parent);
    label->setWordWrap(true);
    label->setAttribute(Qt::WA_TransparentForMouseEvents);
    return label;
}

QLabel* bold(QLabel* label)
{
    QFont font = label->font();
    font.setBold(true);
    label->setFont(font);
    return label;
}

/// A button that takes a file dropped on it. The tiles are one stop of Tab together, so that the last files
/// below stay one step further, and the arrows go between them.
class Tile : public QPushButton
{
public:
    Tile(std::function<void(const QByteArray& named)> dropped, QWidget* parent)
        : QPushButton(parent), dropped_(std::move(dropped))
    {
        setAcceptDrops(true);
    }

protected:
    void dragEnterEvent(QDragEnterEvent* event) override
    {
        if (event->mimeData()->hasUrls()) {
            event->acceptProposedAction();
        }
    }

    void dropEvent(QDropEvent* event) override
    {
        QByteArray named;
        for (const QUrl& url : event->mimeData()->urls()) {
            named += url.toString(QUrl::FullyEncoded).toUtf8() + '\n';
        }
        event->acceptProposedAction();
        dropped_(named);
    }

    void keyPressEvent(QKeyEvent* event) override
    {
        const bool mirrored = layoutDirection() == Qt::RightToLeft;
        int by = 0;
        switch (event->key()) {
        case Qt::Key_Down: by = 1; break;
        case Qt::Key_Up: by = -1; break;
        case Qt::Key_Right: by = mirrored ? -1 : 1; break;
        case Qt::Key_Left: by = mirrored ? 1 : -1; break;
        default: QPushButton::keyPressEvent(event); return;
        }
        const auto all = parentWidget()->findChildren<QPushButton*>(QString(), Qt::FindDirectChildrenOnly);
        const qsizetype to = all.indexOf(this) + by;
        if (to < 0 || to >= all.size()) {
            return;
        }
        all[to]->setFocusPolicy(Qt::StrongFocus);
        all[to]->setFocus(Qt::TabFocusReason);
        // Tab comes back to the one that has the keyboard.
        setFocusPolicy(Qt::ClickFocus);
    }

private:
    std::function<void(const QByteArray& named)> dropped_;
};

} // namespace

Flow::Flow(int narrowest, int most, QWidget* parent) : QWidget(parent), narrowest_(narrowest), most_(most)
{
    setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Fixed);
}

void Flow::put(QWidget* one)
{
    one->setParent(this);
    all_.push_back(one);
    one->show();
    place();
}

void Flow::clear()
{
    for (QWidget* one : all_) {
        one->hide();
        // It may be the one whose press this is.
        one->deleteLater();
    }
    all_.clear();
    place();
}

QSize Flow::sizeHint() const
{
    return {narrowest_ * most_ + kBetween * (most_ - 1), minimumHeight()};
}

QSize Flow::minimumSizeHint() const
{
    return {narrowest_, minimumHeight()};
}

void Flow::resizeEvent(QResizeEvent* event)
{
    QWidget::resizeEvent(event);
    place();
}

void Flow::changeEvent(QEvent* event)
{
    QWidget::changeEvent(event);
    if (event->type() == QEvent::LayoutDirectionChange || event->type() == QEvent::FontChange) {
        place();
    }
}

void Flow::place()
{
    const int narrowest = std::max({narrowest_, [this] {
        int widest = 0;
        for (const QWidget* one : all_) {
            widest = std::max(widest, one->layout() == nullptr ? one->sizeHint().width() : 0);
        }
        return widest;
    }()});
    const int across = std::clamp((width() + kBetween) / (narrowest + kBetween), 1, most_);
    const int wide = (width() - kBetween * (across - 1)) / across;
    const auto columns = static_cast<std::size_t>(across);
    int top = 0;
    for (std::size_t from = 0; from < all_.size(); from += columns) {
        const std::size_t to = std::min(all_.size(), from + columns);
        int tall = 0;
        for (std::size_t at = from; at < to; ++at) {
            const QLayout* inside = all_[at]->layout();
            tall = std::max(tall, inside != nullptr && inside->hasHeightForWidth()
                                      ? inside->totalHeightForWidth(wide)
                                      : all_[at]->sizeHint().height());
        }
        for (std::size_t at = from; at < to; ++at) {
            const int column = static_cast<int>(at - from);
            const int place = layoutDirection() == Qt::RightToLeft ? across - 1 - column : column;
            all_[at]->setGeometry(place * (wide + kBetween), top, wide, tall);
        }
        top += tall + kBetween;
    }
    const int tall = std::max(0, top - kBetween);
    if (minimumHeight() != tall) {
        setMinimumHeight(tall);
        updateGeometry();
    }
}

Errands::Errands(QWidget& window, Starting& start, ErrandAsks asks)
    : QObject(&window), window_(window), start_(start), asks_(std::move(asks)), line_(new QFrame(&window))
{
    line_->setFrameShape(QFrame::StyledPanel);
    auto* down = new QVBoxLayout(line_);
    says_ = bold(wrapped(QString(), line_));
    longer_ = wrapped(QString(), line_);
    buttons_ = new Flow(60, 4, line_);
    down->addWidget(says_);
    down->addWidget(longer_);
    down->addWidget(buttons_);
    line_->hide();
}

QWidget* Errands::line() const
{
    return line_;
}

QWidget* Errands::tiles(QWidget* parent)
{
    // As wide as the words in it need with the letters this window has.
    auto* all = new Flow(QFontMetrics(parent->font()).averageCharWidth() * 24, 3, parent);
    const rust::Vec<rust::String> words = start_.tiles();
    for (std::size_t row = 0; row * 3 + 2 < words.size(); ++row) {
        const QString name = text(words[row * 3]);
        const QString sentence = text(words[row * 3 + 1]);
        const QString title = text(words[row * 3 + 2]);
        auto* tile = new Tile(
            [this, row](const QByteArray& named) {
                const bool done = start_.dropped_on(row, str(named));
                const QString refused = text(start_.refusal());
                if (!refused.isEmpty()) {
                    asks_.say(refused);
                } else {
                    goesOn(done);
                }
            },
            all);
        tile->setFocusPolicy(row == 0 ? Qt::StrongFocus : Qt::ClickFocus);
        tile->setAccessibleName(name);
        tile->setAccessibleDescription(sentence);
        // Enter presses the one that has the keyboard, and *Open…* where none has.
        tile->setAutoDefault(true);
        auto* down = new QVBoxLayout(tile);
        down->setContentsMargins(10, 10, 10, 10);
        auto* picture = new QLabel(tile);
        picture->setAttribute(Qt::WA_TransparentForMouseEvents);
        const QIcon icon = pictureOf(start_.tile_picture(row, window_.isRightToLeft()), kLargePicture);
        picture->setPixmap(icon.pixmap(QSize(kLargePicture, kLargePicture), window_.devicePixelRatioF()));
        down->addWidget(picture);
        down->addWidget(bold(wrapped(name, tile)));
        auto* below = wrapped(sentence, tile);
        below->setForegroundRole(QPalette::PlaceholderText);
        down->addWidget(below);
        down->addStretch(1);
        QObject::connect(tile, &QPushButton::clicked, this, [this, row, title] { chooseFor(row, title); });
        all->put(tile);
    }
    return all;
}

void Errands::chooseFor(std::size_t row, const QString& title)
{
    const QString chosen = QFileDialog::getOpenFileName(
        &window_, title, QString(), QStringLiteral("PDF documents (*.pdf *.PDF);;All files (*)"));
    if (!chosen.isEmpty()) {
        goesOn(start_.takes_up(row, str(chosen.toUtf8())));
    }
}

/// Shows the errand as it is now, where the window is not done with it.
void Errands::goesOn(bool done)
{
    if (done) {
        asks_.done();
    } else {
        asks_.say(QString());
        show();
    }
}

void Errands::show()
{
    showTheLine();
    if (start_.stage_number() != number_) {
        number_ = start_.stage_number();
        // Not within the signal of a dialogue that is closing.
        QTimer::singleShot(0, this, [this] { putUp(); });
    } else if (smaller_ != nullptr) {
        if (const QtSmaller now = start_.smaller(); now.up) {
            smaller_->show(now);
        }
    }
    if (const int wait = start_.errand_interval(); wait >= 0 && !waits_) {
        waits_ = true;
        QTimer::singleShot(wait, this, [this] {
            waits_ = false;
            start_.errand_look();
            show();
        });
    }
}

void Errands::showTheLine()
{
    const auto said = start_.errand_says();
    says_->setText(text(said[0]));
    longer_->setText(text(said[1]));
    longer_->setVisible(!longer_->text().isEmpty());
    std::vector<QString> acts;
    for (const rust::String& act : start_.errand_acts()) {
        acts.push_back(text(act));
    }
    line_->setVisible(!says_->text().isEmpty());
    if (acts == acts_) {
        return;
    }
    acts_ = acts;
    buttons_->clear();
    for (std::size_t act = 0; act < acts.size(); ++act) {
        auto* button = new QPushButton(acts[act], buttons_);
        QObject::connect(button, &QPushButton::clicked, this, [this, act] { press(act); });
        buttons_->put(button);
    }
    buttons_->setVisible(!acts.empty());
    // The dialogue it came from is gone, and the next press is most likely one of these.
    if (QWidget* first = buttons_->first(); start_.errand_interval() < 0 && first != nullptr) {
        QTimer::singleShot(0, first, [first] { first->setFocus(Qt::OtherFocusReason); });
    }
}

void Errands::press(std::size_t act)
{
    switch (start_.errand_act(act)) {
    case 1:
        asks_.done();
        return;
    case 2: {
        rust::Box<AList> list = start_.next();
        if (putUpAList(window_, *list, QString())) {
            goesOn(start_.next_chosen(std::move(list)));
        }
        return;
    }
    default:
        show();
    }
}

/// Puts up the dialogue of the stage, in the place of the one before.
void Errands::putUp()
{
    if (smaller_ != nullptr) {
        smaller_->goes();
        smaller_ = nullptr;
    }
    switch (start_.stage()) {
    case 1: {
        rust::Box<AList> list = start_.errand_list();
        const bool answered = putUpAList(window_, *list, QString());
        start_.errand_answered(std::move(list), answered);
        show();
        return;
    }
    case 2: {
        const auto does = [this](auto call) {
            return [this, call](auto... what) {
                call(start_, what...);
                show();
            };
        };
        SmallerAsks asks;
        asks.pressed = does([](Starting& start, std::uint32_t id) {
            start.smaller_pressed(id);
            if (const QString copied = text(start.smaller_copied()); !copied.isEmpty()) {
                QGuiApplication::clipboard()->setText(copied);
            }
        });
        asks.typed = does([](Starting& start, std::uint32_t id, const QString& typed) {
            start.smaller_typed(id, str(typed.toUtf8()));
        });
        asks.held = does([](Starting& start, std::uint32_t id, bool down) { start.smaller_held(id, down); });
        asks.back = [this] {
            const bool went = start_.smaller_goes_back();
            show();
            return went;
        };
        asks.drawing = [this](bool original) { return start_.smaller_drawing(original); };
        asks.stopped = does([](Starting& start) { start.smaller_stopped(); });
        asks.closed = does([](Starting& start) { start.smaller_closed(); });
        asks.on = [this] {
            const bool ready = start_.smaller_goes_on();
            show();
            if (ready) {
                askWhere();
            }
        };
        auto* dialog = new SmallerDialog(&window_, std::move(asks), start_.smaller());
        dialog->setAttribute(Qt::WA_DeleteOnClose);
        dialog->setWindowModality(Qt::WindowModal);
        smaller_ = dialog;
        dialog->open();
        return;
    }
    default:
        return;
    }
}

/// Where the new file goes.
void Errands::askWhere()
{
    const auto asked = start_.asks_where();
    QWidget* over = smaller_ != nullptr ? static_cast<QWidget*>(smaller_.data()) : &window_;
    const QString chosen = QFileDialog::getSaveFileName(
        over, text(asked[0]), text(asked[1]), QStringLiteral("PDF documents (*.pdf *.PDF);;All files (*)"));
    if (!chosen.isEmpty()) {
        start_.save(str(chosen.toUtf8()));
        show();
    }
}

} // namespace quorra_qt
