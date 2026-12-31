#include "noting.h"

#include <algorithm>
#include <utility>

#include <QAbstractButton>
#include <QAbstractTextDocumentLayout>
#include <QApplication>
#include <QCheckBox>
#include <QHBoxLayout>
#include <QKeyEvent>
#include <QLabel>
#include <QLineEdit>
#include <QPalette>
#include <QPlainTextEdit>
#include <QPushButton>
#include <QScrollArea>
#include <QScrollBar>
#include <QTextEdit>
#include <QTextOption>
#include <QToolButton>
#include <QVBoxLayout>
#include <QWheelEvent>

#include "parts.h"
#include "viewer-qt/src/bridge.cxx.h"

namespace quorra_qt {

namespace {

/// How wide the box is, in logical pixels, where the window has the room.
constexpr int kWide = 320;
/// The least the page keeps free on each side of it.
constexpr int kMargin = 8;
/// The tallest its reading part grows before it scrolls.
constexpr int kTallest = 260;
/// The least it keeps in a window too low for the whole box.
constexpr int kLeast = 40;
/// How tall the field is that a note is written in.
constexpr int kField = 84;
/// How far one answer stands in from what it answers.
constexpr int kStep = 14;

/// Words of a comment: they break inside a word that is wider than the box, which a label does not do,
/// and can be marked and copied.
class Said : public QTextEdit
{
public:
    Said(const QString& words, bool dim, QWidget* parent) : QTextEdit(parent)
    {
        setReadOnly(true);
        setFrameShape(QFrame::NoFrame);
        setFocusPolicy(Qt::ClickFocus);
        setWordWrapMode(QTextOption::WrapAtWordBoundaryOrAnywhere);
        setVerticalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
        setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
        document()->setDocumentMargin(0);
        QPalette ink = palette();
        ink.setColor(QPalette::Base, Qt::transparent);
        ink.setColor(QPalette::Text, palette().color(dim ? QPalette::Disabled : QPalette::Active, QPalette::WindowText));
        setPalette(ink);
        viewport()->setAutoFillBackground(false);
        setPlainText(words);
        setAccessibleName(words);
        QSizePolicy policy(QSizePolicy::Ignored, QSizePolicy::Fixed);
        policy.setHeightForWidth(true);
        setSizePolicy(policy);
    }

    bool hasHeightForWidth() const override { return true; }

    int heightForWidth(int width) const override
    {
        const std::unique_ptr<QTextDocument> laid(document()->clone());
        laid->setTextWidth(width);
        return qCeil(laid->size().height());
    }

    QSize sizeHint() const override { return {kWide, heightForWidth(std::max(1, width()))}; }
    QSize minimumSizeHint() const override { return {0, 0}; }

protected:
    void wheelEvent(QWheelEvent* event) override { event->ignore(); }
};

/// Who, in bold, and when beside it.
QLayout* head(const QString& who, const QString& when, QWidget* parent)
{
    auto* row = new QHBoxLayout;
    auto* name = plainLabel(who, parent);
    QFont bold = name->font();
    bold.setBold(true);
    name->setFont(bold);
    name->setSizePolicy(QSizePolicy::Ignored, QSizePolicy::Preferred);
    row->addWidget(name, 1);
    if (!when.isEmpty()) {
        auto* time = plainLabel(when, parent);
        time->setEnabled(false);
        row->addWidget(time, 0);
    }
    return row;
}

/// Keys a button or a field of these has for itself, which the window has shortcuts on as well.
bool isOurs(const QKeyEvent* event)
{
    switch (event->key()) {
    case Qt::Key_Escape:
    case Qt::Key_Return:
    case Qt::Key_Enter:
    case Qt::Key_Space:
    case Qt::Key_Tab:
    case Qt::Key_Backtab:
        return !(event->modifiers() & (Qt::AltModifier | Qt::MetaModifier));
    default:
        return false;
    }
}

/// The keyboard given to the next or the last thing in `over` that takes it, round and round.
bool goesRound(QWidget* over, bool next)
{
    QList<QWidget*> takes;
    for (QWidget* child : over->findChildren<QWidget*>()) {
        if (child->isVisible() && child->isEnabled() && (child->focusPolicy() & Qt::TabFocus) != 0) {
            takes.append(child);
        }
    }
    if (takes.isEmpty()) {
        return false;
    }
    const qsizetype now = takes.indexOf(QApplication::focusWidget());
    const qsizetype to = now < 0 ? 0 : (now + (next ? 1 : takes.size() - 1)) % takes.size();
    takes[to]->setFocus(next ? Qt::TabFocusReason : Qt::BacktabFocusReason);
    return true;
}

/// Whether `event` is Enter on a button of `over`, which presses it: a button of Qt's takes Space
/// alone, and the same Enter would otherwise be the page's.
bool pressesAButton(const QWidget* over, const QEvent* event)
{
    if (event->type() != QEvent::KeyPress) {
        return false;
    }
    const int key = static_cast<const QKeyEvent*>(event)->key();
    if (key != Qt::Key_Return && key != Qt::Key_Enter) {
        return false;
    }
    auto* const button = qobject_cast<QAbstractButton*>(QApplication::focusWidget());
    if (button == nullptr || !over->isAncestorOf(button)) {
        return false;
    }
    button->click();
    return true;
}

/// Paper of the window's own colours with a line round it, over whatever the page shows.
void dress(QFrame* frame)
{
    frame->setFrameShape(QFrame::StyledPanel);
    frame->setFrameShadow(QFrame::Raised);
    // The page round about is dark whatever the window is.
    QPalette own;
    own.setBrush(QPalette::Window, QApplication::palette().window());
    own.setBrush(QPalette::WindowText, QApplication::palette().windowText());
    frame->setPalette(own);
    frame->setAutoFillBackground(true);
    frame->setCursor(Qt::ArrowCursor);
}

} // namespace

NoteBox::NoteBox(const QtNoteBox& shown, Tells tells, QWidget* parent) : QFrame(parent), tells_(std::move(tells))
{
    dress(this);
    setObjectName(QStringLiteral("noteBox"));
    setAccessibleName(text(shown.name));
    auto* column = new QVBoxLayout(this);
    column->setSpacing(6);
    if (!shown.who.empty() || !shown.when.empty()) {
        column->addLayout(head(text(shown.who), text(shown.when), this));
    }
    QWidget* const read = reading(shown);
    // An answer stands under what it answers; a note's own words where the note's words were.
    const bool answers = !shown.words.empty();
    if (answers && read != nullptr) {
        column->addWidget(read);
    }
    if (shown.has_field) {
        const QString named = text(shown.field_label);
        auto* label = plainLabel(named, this);
        label->setWordWrap(true);
        column->addWidget(label);
        if (shown.one_line) {
            auto* line = new QLineEdit(text(shown.field_text), this);
            connect(line, &QLineEdit::textChanged, this, [this](const QString& now) { tells_.typed(now); });
            field_ = line;
        } else {
            auto* lines = new QPlainTextEdit(this);
            lines->setPlainText(text(shown.field_text));
            lines->moveCursor(QTextCursor::End);
            lines->setFixedHeight(kField);
            lines->setTabChangesFocus(true);
            connect(lines, &QPlainTextEdit::textChanged, this,
                    [this, lines] { tells_.typed(typedIn(lines)); });
            field_ = lines;
        }
        field_->setAccessibleName(named);
        label->setBuddy(field_);
        field_->installEventFilter(this);
        column->addWidget(field_);
    }
    if (!answers && read != nullptr) {
        column->addWidget(read);
    }
    auto* row = new QHBoxLayout;
    row->setSpacing(4);
    for (const QtBoxButton& button : shown.buttons) {
        const unsigned char which = button.which;
        QAbstractButton* made = nullptr;
        if (button.ticks) {
            auto* tick = new QCheckBox(text(button.label), this);
            tick->setChecked(button.on);
            made = tick;
        } else {
            made = new QPushButton(text(button.label), this);
        }
        made->setToolTip(plainTip(text(button.tip)));
        made->setAccessibleDescription(text(button.tip));
        made->setEnabled(button.enabled);
        connect(made, &QAbstractButton::clicked, this, [this, which] { tells_.pressed(which); });
        if (first_ == nullptr && button.enabled) {
            first_ = made;
        }
        row->addWidget(made);
    }
    row->addStretch(1);
    column->addLayout(row);
}

QWidget* NoteBox::reading(const QtNoteBox& shown)
{
    if (shown.words.empty() && shown.states.empty() && shown.thread.empty()) {
        return nullptr;
    }
    auto* said = new QWidget;
    auto* column = new QVBoxLayout(said);
    column->setContentsMargins(0, 0, 0, 0);
    column->setSpacing(6);
    if (!shown.words.empty()) {
        column->addWidget(new Said(text(shown.words), false, said));
    }
    for (const rust::String& state : shown.states) {
        column->addWidget(new Said(text(state), true, said));
    }
    for (const QtAnswer& answer : shown.thread) {
        auto* under = new QVBoxLayout;
        under->setContentsMargins(kStep * (static_cast<int>(answer.depth) + 1), 0, 0, 0);
        under->setSpacing(2);
        under->addLayout(head(text(answer.who), text(answer.when), said));
        if (!answer.words.empty()) {
            under->addWidget(new Said(text(answer.words), false, said));
        }
        for (const rust::String& state : answer.states) {
            under->addWidget(new Said(text(state), true, said));
        }
        column->addLayout(under);
    }
    if (!shown.more.empty()) {
        column->addWidget(new Said(text(shown.more), true, said));
    }
    reads_ = new QScrollArea(this);
    reads_->setFrameShape(QFrame::NoFrame);
    reads_->setWidgetResizable(true);
    reads_->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    reads_->setFocusPolicy(Qt::NoFocus);
    reads_->viewport()->setAutoFillBackground(false);
    said->setAutoFillBackground(false);
    reads_->setWidget(said);
    return reads_;
}

QSize NoteBox::fitted(QSize room)
{
    const int wide = std::max(1, std::min(kWide, room.width() - 2 * kMargin));
    if (reads_ != nullptr) {
        const QMargins around = layout()->contentsMargins();
        const int inner = wide - around.left() - around.right() - 2 * frameWidth();
        const int bar = reads_->verticalScrollBar()->sizeHint().width();
        int tall = reads_->widget()->layout()->heightForWidth(inner);
        if (tall > kTallest) {
            tall = reads_->widget()->layout()->heightForWidth(std::max(1, inner - bar));
        }
        const int whole = tall;
        tall = std::clamp(tall, 1, kTallest);
        reads_->setFixedHeight(tall);
        // In a window too low for the whole, the part that is read gives way: it scrolls.
        const int over = layout()->totalHeightForWidth(wide) - (room.height() - 2 * kMargin);
        if (over > 0) {
            reads_->setFixedHeight(std::clamp(tall - over, std::min(tall, kLeast), tall));
        }
        // Qt lays the box out once before it has its size, with a bar. That bar takes width, the words
        // then need one line more, and so the bar would stay and hide the last line.
        reads_->setVerticalScrollBarPolicy(reads_->minimumHeight() < whole ? Qt::ScrollBarAsNeeded
                                                                           : Qt::ScrollBarAlwaysOff);
    }
    setFixedWidth(wide);
    const int tall = layout()->hasHeightForWidth() ? layout()->totalHeightForWidth(wide)
                                                   : layout()->totalSizeHint().height();
    setFixedHeight(tall);
    return {wide, tall};
}

void NoteBox::takeTheKeyboard()
{
    QWidget* const takes = field_ != nullptr ? field_ : first_;
    if (takes != nullptr) {
        // By Tab's reason a button shows that it has the keyboard.
        takes->setFocus(field_ != nullptr ? Qt::OtherFocusReason : Qt::TabFocusReason);
    }
}

bool NoteBox::focusNextPrevChild(bool next)
{
    return goesRound(this, next);
}

bool NoteBox::event(QEvent* event)
{
    if (event->type() == QEvent::ShortcutOverride && isOurs(static_cast<QKeyEvent*>(event))) {
        event->accept();
        return true;
    }
    if (event->type() == QEvent::KeyPress && static_cast<QKeyEvent*>(event)->key() == Qt::Key_Escape) {
        tells_.left();
        return true;
    }
    if (pressesAButton(this, event)) {
        return true;
    }
    return QFrame::event(event);
}

bool NoteBox::eventFilter(QObject* watched, QEvent* event)
{
    const bool key = event->type() == QEvent::ShortcutOverride || event->type() == QEvent::KeyPress;
    if (watched != field_ || !key) {
        return QFrame::eventFilter(watched, event);
    }
    const auto* pressed = static_cast<QKeyEvent*>(event);
    const bool enter = pressed->key() == Qt::Key_Return || pressed->key() == Qt::Key_Enter;
    const bool keeps = enter
                       && (pressed->modifiers().testFlag(Qt::ControlModifier)
                           || qobject_cast<QLineEdit*>(field_) != nullptr);
    const bool leaves = pressed->key() == Qt::Key_Escape;
    if (!keeps && !leaves) {
        return QFrame::eventFilter(watched, event);
    }
    event->accept();
    if (event->type() == QEvent::KeyPress) {
        keeps ? tells_.kept() : tells_.left();
    }
    return true;
}

// A press or a wheel on the box is not one on the page beneath it.
void NoteBox::mousePressEvent(QMouseEvent* event)
{
    event->accept();
}

void NoteBox::wheelEvent(QWheelEvent* event)
{
    event->accept();
}

MarkedBar::MarkedBar(const QString& name, QWidget* parent) : QFrame(parent), row_(new QHBoxLayout(this))
{
    dress(this);
    setObjectName(QStringLiteral("markedBar"));
    setAccessibleName(name);
    row_->setContentsMargins(2, 2, 2, 2);
    row_->setSpacing(0);
}

void MarkedBar::add(const QIcon& picture, const QString& name, const QString& tip, std::function<void()> pressed)
{
    auto* button = new QToolButton(this);
    button->setAutoRaise(true);
    if (picture.isNull()) {
        button->setText(name);
    } else {
        button->setIcon(picture);
    }
    // The page keeps the keyboard under a click; Tab brings it here.
    button->setFocusPolicy(Qt::TabFocus);
    button->installEventFilter(this);
    button->setAccessibleName(name);
    button->setToolTip(plainTip(tip));
    connect(button, &QToolButton::clicked, this, [pressed = std::move(pressed)] { pressed(); });
    row_->addWidget(button);
}

void MarkedBar::takeTheKeyboard()
{
    if (auto* first = findChild<QToolButton*>()) {
        first->setFocus(Qt::TabFocusReason);
    }
}

bool MarkedBar::eventFilter(QObject* watched, QEvent* event)
{
    // A flat button does not show that it has the keyboard, and one with its edge does.
    if (event->type() == QEvent::FocusIn || event->type() == QEvent::FocusOut) {
        if (auto* button = qobject_cast<QToolButton*>(watched)) {
            button->setAutoRaise(event->type() == QEvent::FocusOut);
        }
    }
    return QFrame::eventFilter(watched, event);
}

bool MarkedBar::focusNextPrevChild(bool next)
{
    return goesRound(this, next);
}

bool MarkedBar::event(QEvent* event)
{
    // Escape stays the window's, which takes the bar away.
    if (event->type() == QEvent::ShortcutOverride && isOurs(static_cast<QKeyEvent*>(event))
        && static_cast<QKeyEvent*>(event)->key() != Qt::Key_Escape) {
        event->accept();
        return true;
    }
    if (pressesAButton(this, event)) {
        return true;
    }
    return QFrame::event(event);
}

void MarkedBar::mousePressEvent(QMouseEvent* event)
{
    event->accept();
}

void MarkedBar::wheelEvent(QWheelEvent* event)
{
    event->accept();
}

} // namespace quorra_qt
