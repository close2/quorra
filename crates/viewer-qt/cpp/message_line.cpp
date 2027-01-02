// The line above the page in the look of KDE's message widget, the list of the rest behind it, and
// *Notices* (ADRs 10759, 11213). Nothing of it is made before there is something to say, save the plain
// widget that holds the page's area.

#include "message_line.h"

#include "parts.h"
#include "tools.h"
#include "window.h"

#include <QAccessible>
#include <QAction>
#include <QApplication>
#include <QClipboard>
#include <QDateTime>
#include <QDialog>
#include <QDialogButtonBox>
#include <QEventLoop>
#include <QFontMetrics>
#include <QHBoxLayout>
#include <QLocale>
#include <QMenu>
#include <QPainter>
#include <QPainterPath>
#include <QPointer>
#include <QPushButton>
#include <QScrollArea>
#include <QScrollBar>
#include <QTimer>
#include <QToolButton>
#include <QVBoxLayout>

#include <algorithm>

namespace quorra_qt {

namespace {

/// The narrowest page's area in which the line shows its buttons; in a narrower one they stand in the
/// list its last button opens.
constexpr int kRoomForButtons = 620;

/// A label with `words` that breaks its lines.
QLabel* wrapped(const QString& words, QWidget* parent)
{
    QLabel* label = plainLabel(words, parent);
    label->setWordWrap(true);
    return label;
}

} // namespace

PageRoom::PageRoom(QWidget* page) : page_(page)
{
    page_->setParent(this);
}

void PageRoom::setBar(QWidget* bar)
{
    bar_ = bar;
    bar_->setParent(this);
    // It may lie over the page, so it has the window's own ground.
    bar_->setAutoFillBackground(true);
    bar_->hide();
}

void PageRoom::setLine(QWidget* line)
{
    if (line_ != nullptr) {
        line_->hide();
        // A press on one of its buttons may be what brought this about.
        line_->deleteLater();
    }
    line_ = line;
    place();
    if (line_ != nullptr) {
        line_->show();
        line_->raise();
    }
}

void PageRoom::setRow(int row)
{
    if (row_ != row) {
        row_ = row;
        place();
    }
}

void PageRoom::setStrip(QWidget* strip)
{
    strip_ = strip;
    strip_->setParent(this);
}

void PageRoom::setStripWidth(int width)
{
    if (stripWidth_ != width) {
        stripWidth_ = width;
        place();
    }
}

void PageRoom::setGrid(QWidget* grid)
{
    if (grid_ == grid) {
        return;
    }
    grid_ = grid;
    if (grid_ != nullptr) {
        grid_->setParent(this);
        place();
        grid_->show();
    }
    page_->setVisible(grid_ == nullptr);
    place();
}

int PageRoom::lineHeight() const
{
    if (line_ == nullptr) {
        return 0;
    }
    const int tall = line_->layout()->heightForWidth(width());
    return std::max(tall, line_->minimumSizeHint().height());
}

QSize PageRoom::sizeHint() const
{
    return page_->sizeHint();
}

QSize PageRoom::minimumSizeHint() const
{
    return page_->minimumSizeHint();
}

void PageRoom::resizeEvent(QResizeEvent* event)
{
    QWidget::resizeEvent(event);
    place();
    if (resized && event->oldSize().width() != event->size().width()) {
        resized();
    }
}

void PageRoom::place()
{
    const int across = std::max(1, width() - stripWidth_);
    if (strip_ != nullptr) {
        strip_->setGeometry(across, row_, stripWidth_, std::max(1, height() - row_));
    }
    // After the strip: the host is told of the page's new size from in here, and may answer with another
    // width of the strip.
    page_->setGeometry(0, row_, across, std::max(1, height() - row_));
    if (grid_ != nullptr) {
        grid_->setGeometry(0, row_, across, std::max(1, height() - row_));
    }
    int above = 0;
    if (bar_ != nullptr && !bar_->isHidden()) {
        above = bar_->sizeHint().height();
        bar_->setGeometry(0, 0, width(), above);
        bar_->raise();
    }
    if (line_ != nullptr) {
        line_->setGeometry(0, above, width(), std::max(row_ - above, lineHeight()));
        line_->raise();
    }
}

MessageFrame::MessageFrame(int kind, QWidget* parent) : QFrame(parent)
{
    // Breeze's neutral, information and positive colours, which its message widget takes too.
    colour_ = kind == 1 ? QColor(0xf6, 0x74, 0x00) : kind == 3 ? QColor(0x27, 0xae, 0x60) : QColor(0x3d, 0xae, 0xe9);
}

void MessageFrame::paintEvent(QPaintEvent*)
{
    QPainter painter(this);
    painter.fillRect(rect(), palette().window());
    painter.setRenderHint(QPainter::Antialiasing);
    QColor ground = colour_;
    ground.setAlphaF(0.2F);
    painter.setPen(QPen(colour_, 1));
    painter.setBrush(ground);
    painter.drawRoundedRect(QRectF(rect()).adjusted(2.5, 2.5, -2.5, -2.5), 3, 3);
}

void MessageFrame::enterEvent(QEnterEvent* event)
{
    QFrame::enterEvent(event);
    if (held) {
        held(true);
    }
}

void MessageFrame::leaveEvent(QEvent* event)
{
    QFrame::leaveEvent(event);
    if (held) {
        held(false);
    }
}

void MainWindow::showTheMessage()
{
    const bool wide = room_->width() >= kRoomForButtons;
    const rust::Vec<QtMessage> all = host_->messages();
    lineIsWide_ = wide;
    const QWidget* before = room_->line();
    const bool hadTheKeyboard =
        before != nullptr && focusWidget() != nullptr && before->isAncestorOf(focusWidget());
    MessageFrame* line = nullptr;
    if (!all.empty()) {
        const QtMessage& front = all.front();
        line = new MessageFrame(front.kind, room_);
        line->setObjectName(QStringLiteral("message"));
        line->setAccessibleName(text(front.aloud));
        fillALine(line, front, wide);
        auto* across = static_cast<QHBoxLayout*>(line->layout());
        const std::size_t more = all.size() - 1;
        if (more > 0 || (!wide && !front.acts.empty())) {
            auto* rest = new QToolButton(line);
            rest->setText(more > 0 ? QStringLiteral("%1 more").arg(more) : QStringLiteral("What to Do"));
            rest->setPopupMode(QToolButton::InstantPopup);
            rest->setToolButtonStyle(Qt::ToolButtonTextOnly);
            rest->setArrowType(Qt::NoArrow);
            rest->setFocusPolicy(Qt::StrongFocus);
            rest->setAutoRaise(false);
            connect(rest, &QToolButton::clicked, this, [this, rest, wide] { showTheRest(rest, wide); });
            across->insertWidget(across->count() - 1, rest);
        }
        line->held = [this](bool held) { holdTheLine(held); };
    }
    room_->setLine(line);
    if (hadTheKeyboard) {
        const QList<QAbstractButton*> buttons =
            line != nullptr ? line->findChildren<QAbstractButton*>() : QList<QAbstractButton*>();
        (buttons.isEmpty() ? static_cast<QWidget*>(page_) : buttons.front())->setFocus(Qt::OtherFocusReason);
    }
    if (line == nullptr) {
        saidAloud_ = 0;
        lookAtTheLineAgain();
        return;
    }
    host_->message_measured(static_cast<std::uint32_t>(
        std::max(0, qCeil(room_->lineHeight() * room_->devicePixelRatioF()))));
    if (saidAloud_ != all.front().number) {
        saidAloud_ = all.front().number;
        if (QAccessible::isActive()) {
#if QT_VERSION >= QT_VERSION_CHECK(6, 8, 0)
            QAccessibleAnnouncementEvent event(line, line->accessibleName());
#else
            QAccessibleEvent event(line, QAccessible::Alert);
#endif
            QAccessible::updateAccessibility(&event);
        }
    }
    lookAtTheLineAgain();
}

void MainWindow::fillALine(QWidget* line, const QtMessage& message, bool buttons)
{
    auto* across = new QHBoxLayout(line);
    across->setContentsMargins(12, 6, 8, 6);
    across->setSpacing(8);
    auto* picture = new QLabel(line);
    picture->setPixmap(pictureOf(host_->tool_picture(message.picture, false, false))
                           .pixmap(QSize(kPicture, kPicture), devicePixelRatioF()));
    across->addWidget(picture);
    const QString sentence = text(message.sentence);
    QLabel* words = wrapped(sentence, line);
    words->setToolTip(plainTip(sentence));
    across->addWidget(words, 1);
    if (buttons) {
        addTheActs(across, line, message);
    }
    auto* hide = new QToolButton(line);
    hide->setIcon(pictureOf(host_->tool_picture("Hide It", false, false)));
    hide->setAutoRaise(true);
    hide->setFocusPolicy(Qt::StrongFocus);
    hide->setToolTip(QStringLiteral("Hide It"));
    hide->setAccessibleName(QStringLiteral("Hide It"));
    const quint64 number = message.number;
    connect(hide, &QToolButton::clicked, this, [this, number] {
        if (busy_) {
            return;
        }
        Busy guard(busy_);
        host_->message_hide(number);
        applyUpdates();
    });
    across->addWidget(hide);
}

void MainWindow::addTheActs(QBoxLayout* to, QWidget* parent, const QtMessage& message)
{
    for (std::size_t act = 0; act < message.acts.size(); ++act) {
        auto* button = new QPushButton(text(message.acts[act]), parent);
        button->setAutoDefault(false);
        const quint64 number = message.number;
        connect(button, &QPushButton::clicked, this, [this, number, act] {
            // From the loop: a dialogue may follow, and the list this stands in closes first.
            QTimer::singleShot(0, this, [this, number, act] {
                if (busy_) {
                    return;
                }
                Busy guard(busy_);
                host_->message_act(number, act);
                applyUpdates();
            });
            if (QWidget* list = QApplication::activePopupWidget()) {
                list->close();
            }
        });
        to->addWidget(button);
    }
}

void MainWindow::showTheRest(QWidget* beneath, bool withoutTheFirst)
{
    auto* list = new QFrame(this, Qt::Popup);
    list->setAttribute(Qt::WA_DeleteOnClose);
    list->setObjectName(QStringLiteral("theRest"));
    list->setFrameShape(QFrame::StyledPanel);
    auto* down = new QVBoxLayout(list);
    const rust::Vec<QtMessage> all = host_->messages();
    for (std::size_t at = withoutTheFirst ? 1 : 0; at < all.size(); ++at) {
        auto* row = new QWidget(list);
        fillALine(row, all[at], false);
        for (QAbstractButton* hide : row->findChildren<QAbstractButton*>()) {
            connect(hide, &QAbstractButton::clicked, list, &QWidget::close);
        }
        down->addWidget(row);
        auto* acts = new QHBoxLayout;
        acts->setContentsMargins(0, 0, 8, 4);
        acts->addStretch(1);
        addTheActs(acts, list, all[at]);
        down->addLayout(acts);
    }
    list->setFixedWidth(std::min(420, std::max(300, room_->width() - 16)));
    list->adjustSize();
    const QPoint corner = beneath->mapToGlobal(QPoint(beneath->width() - list->width(), beneath->height()));
    list->move(std::max(corner.x(), mapToGlobal(QPoint(0, 0)).x()), corner.y());
    list->show();
    if (QAbstractButton* first = list->findChild<QAbstractButton*>()) {
        first->setFocus(Qt::PopupFocusReason);
    }
}

void MainWindow::holdTheLine(bool held)
{
    const QWidget* line = room_->line();
    // The keyboard on it holds it when the pointer leaves.
    const bool on = held || (line != nullptr && focusWidget() != nullptr && line->isAncestorOf(focusWidget()));
    if (busy_ || on == lineIsHeld_) {
        return;
    }
    lineIsHeld_ = on;
    host_->message_hold(on);
    lookAtTheLineAgain();
}

void MainWindow::lookAtTheLineAgain()
{
    const int again = host_->message_again();
    if (again < 0) {
        if (lineClock_ != nullptr) {
            lineClock_->stop();
        }
        return;
    }
    if (lineClock_ == nullptr) {
        lineClock_ = new QTimer(this);
        lineClock_->setSingleShot(true);
        connect(lineClock_, &QTimer::timeout, this, [this] {
            if (busy_) {
                lineClock_->start(20);
                return;
            }
            Busy guard(busy_);
            // What has had its time goes, and the update shows what stands then.
            host_->message_again();
            applyUpdates();
        });
    }
    lineClock_->start(again);
}

void MainWindow::placeTheLine()
{
    if (room_->line() == nullptr && host_->message_row() == 0) {
        room_->setRow(0);
        return;
    }
    room_->setRow(qRound(host_->message_row() / room_->devicePixelRatioF()));
}

namespace {

/// What stands beneath a notice's words: *Copy*, which takes all of it, and the facts folded under *Details*.
QWidget* beneathANotice(const QtNotice& notice, QWidget* list)
{
    auto* beneath = new QWidget(list);
    auto* down = new QVBoxLayout(beneath);
    down->setContentsMargins(0, 0, 0, 0);
    auto* row = new QHBoxLayout;
    down->addLayout(row);
    if (!notice.details.empty()) {
        QLabel* facts = wrapped(text(notice.details), beneath);
        facts->setTextInteractionFlags(Qt::TextSelectableByMouse);
        facts->hide();
        auto* fold = new QToolButton(beneath);
        fold->setText(QStringLiteral("Details"));
        fold->setCheckable(true);
        fold->setAutoRaise(true);
        fold->setToolButtonStyle(Qt::ToolButtonTextBesideIcon);
        fold->setArrowType(Qt::RightArrow);
        QObject::connect(fold, &QToolButton::toggled, facts, [fold, facts](bool open) {
            fold->setArrowType(open ? Qt::DownArrow : Qt::RightArrow);
            facts->setVisible(open);
        });
        row->addWidget(fold);
        down->addWidget(facts);
    }
    auto* copy = new QToolButton(beneath);
    copy->setText(QStringLiteral("Copy"));
    copy->setToolTip(QStringLiteral("Copy All of This Notice"));
    copy->setAutoRaise(true);
    QObject::connect(copy, &QToolButton::clicked, copy, [whole = text(notice.whole)] {
        QGuiApplication::clipboard()->setText(whole);
    });
    row->addWidget(copy);
    row->addStretch(1);
    return beneath;
}

} // namespace

void MainWindow::showWhatWasSaid()
{
    auto* dialog = new QDialog(this);
    dialog->setObjectName(QStringLiteral("notices"));
    dialog->setWindowTitle(QStringLiteral("Notices"));
    dialog->setAttribute(Qt::WA_DeleteOnClose);
    dialog->resize(640, 520);
    auto* area = new QScrollArea(dialog);
    area->setWidgetResizable(true);
    area->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    auto* list = new QWidget;
    auto* down = new QVBoxLayout(list);
    down->setSpacing(4);
    const rust::Vec<QtNotice> said = host_->said_so_far();
    QPointer<QWidget> asked;
    for (const QtNotice& notice : said) {
        QStringList head;
        if (notice.at >= 0) {
            head << QLocale().toString(QDateTime::fromSecsSinceEpoch(notice.at).time(), QLocale::ShortFormat);
        }
        if (!notice.document.empty()) {
            head << text(notice.document);
        }
        if (notice.times > 1) {
            head << QStringLiteral("%1 times").arg(notice.times);
        }
        if (!head.isEmpty()) {
            QLabel* when = wrapped(head.join(QStringLiteral(" · ")), list);
            when->setForegroundRole(QPalette::PlaceholderText);
            down->addWidget(when);
        }
        if (!notice.sentence.empty()) {
            QLabel* sentence = wrapped(text(notice.sentence), list);
            QFont bold = sentence->font();
            bold.setBold(true);
            sentence->setFont(bold);
            down->addWidget(sentence);
            if (notice.asked) {
                asked = sentence;
            }
        }
        QLabel* words = wrapped(text(notice.words), list);
        words->setTextInteractionFlags(Qt::TextSelectableByMouse);
        words->setVisible(!notice.words.empty());
        down->addWidget(words);
        down->addWidget(beneathANotice(notice, list));
        down->addSpacing(12);
    }
    if (said.empty()) {
        down->addWidget(wrapped(QStringLiteral("Nothing was said yet."), list));
    }
    down->addStretch(1);
    area->setWidget(list);
    auto* layout = new QVBoxLayout(dialog);
    layout->addWidget(area);
    auto* buttons = new QDialogButtonBox(QDialogButtonBox::Close, dialog);
    connect(buttons, &QDialogButtonBox::rejected, dialog, &QDialog::reject);
    layout->addWidget(buttons);
    dialog->show();
    area->setFocus();
    if (!asked.isNull()) {
        // Once the list has its height: the words asked for stand at the top.
        QTimer::singleShot(0, dialog, [area, asked] {
            if (!asked.isNull()) {
                area->verticalScrollBar()->setValue(std::max(0, asked->y() - asked->height()));
            }
        });
    }
}

QAction* theLineToTurnLeft(QWidget& window)
{
    // A menu's lines are made as it opens.
    for (const QString& name : {QStringLiteral("View"), QStringLiteral("Rotate View")}) {
        const QList<QMenu*> menus = window.findChildren<QMenu*>();
        for (QMenu* menu : menus) {
            if (menu->title().remove(QLatin1Char('&')) == name) {
                emit menu->aboutToShow();
                break;
            }
        }
    }
    for (QAction* action : window.findChildren<QAction*>()) {
        if (action->text().remove(QLatin1Char('&')).section(QLatin1Char('\t'), 0, 0) == QStringLiteral("Left")) {
            return action;
        }
    }
    return nullptr;
}

rust::Vec<rust::String> message_checks(rust::Box<Host> host)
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

    MainWindow window(std::move(host));
    window.show();
    window.activateWindow();
    const auto line = [&window] { return window.room_->line(); };
    const auto says = [&line] {
        QStringList words;
        if (line() != nullptr) {
            for (const QLabel* label : line()->findChildren<QLabel*>()) {
                words << label->text();
            }
        }
        return words.join(QLatin1Char('|'));
    };
    for (int look = 0; look < 250; ++look) {
        if (line() != nullptr) {
            break;
        }
        turn(5);
    }
    // The images of the page go with the update that makes the line, or went before it.
    if (line() != nullptr && window.keptImages_.isEmpty()) {
        fail(QStringLiteral("a line stands and page one does not"));
    }
    turn(100);
    if (!says().contains(QStringLiteral("This file is damaged"))) {
        fail(QStringLiteral("the line says \"%1\"").arg(says()));
        return failed;
    }
    if (window.page_->y() < line()->height() || line()->y() != 0) {
        fail(QStringLiteral("the line is %1 tall and the page begins at %2")
                 .arg(line()->height())
                 .arg(window.page_->y()));
    }
    if (!line()->accessibleName().contains(QStringLiteral("This file is damaged"))) {
        fail(QStringLiteral("the line is read as \"%1\"").arg(line()->accessibleName()));
    }
    const auto button = [&line](const QString& named) -> QAbstractButton* {
        for (QAbstractButton* one : line()->findChildren<QAbstractButton*>()) {
            if (one->text() == named || one->accessibleName() == named) {
                return one;
            }
        }
        return nullptr;
    };
    window.page_->setFocus();
    window.goRound(false);
    if (window.focusWidget() == nullptr || !line()->isAncestorOf(window.focusWidget())) {
        fail(QStringLiteral("F6 from the page does not reach the line"));
    }
    if (QAbstractButton* more = button(QStringLiteral("1 more"))) {
        more->click();
        QWidget* rest = QApplication::activePopupWidget();
        if (rest == nullptr || rest->findChildren<QLabel*>().isEmpty()) {
            fail(QStringLiteral("the rest did not open"));
        } else {
            rest->close();
        }
    } else {
        fail(QStringLiteral("no button leads to the other line"));
    }
    // Both hidden, and the page has not moved; it does with the next scroll.
    const int stood = window.page_->y();
    for (int hides = 0; hides < 2 && line() != nullptr; ++hides) {
        button(QStringLiteral("Hide It"))->click();
        turn(20);
    }
    if (line() != nullptr || window.page_->y() != stood) {
        fail(QStringLiteral("two lines hidden left \"%1\" and the page at %2").arg(says()).arg(window.page_->y()));
    }
    QKeyEvent down(QEvent::KeyPress, Qt::Key_Down, Qt::NoModifier);
    QCoreApplication::sendEvent(window.page_, &down);
    turn(100);
    if (window.page_->y() != 0) {
        fail(QStringLiteral("a scroll left the row of a line that is gone at %1").arg(window.page_->y()));
    }
    // A turned view moves the page, so its sentence has a row from the beginning (ADR 11248).
    QAction* left = theLineToTurnLeft(window);
    if (left == nullptr) {
        fail(QStringLiteral("no command turns the view to the left"));
    } else {
        left->trigger();
        turn(100);
        if (!says().contains(QStringLiteral("Only the view is turned")) || window.page_->y() == 0) {
            fail(QStringLiteral("a turned view says \"%1\" and the page begins at %2").arg(says()).arg(window.page_->y()));
        }
    }
    // Another size of the window moves the page too: a line that stands keeps its row, and one that was
    // hidden gives it back, whichever side grew (ADR 11214).
    for (const QSize& by : {QSize(-60, 0), QSize(0, -40)}) {
        window.resize(window.size() + by);
        turn(100);
        if (line() == nullptr || window.page_->y() < line()->height()) {
            fail(QStringLiteral("a window %1 wide took the row of the line that stands").arg(window.width()));
        }
    }
    while (line() != nullptr) {
        button(QStringLiteral("Hide It"))->click();
        turn(20);
    }
    if (window.page_->y() == 0) {
        fail(QStringLiteral("the page moved when the line was hidden"));
    }
    window.resize(window.size() + QSize(0, 40));
    turn(100);
    if (window.page_->y() != 0) {
        fail(QStringLiteral("another size left the row of a line that is gone at %1").arg(window.page_->y()));
    }
    window.showWhatWasSaid();
    auto* notices = window.findChild<QDialog*>(QStringLiteral("notices"));
    int copies = 0;
    for (const QToolButton* button : notices->findChildren<QToolButton*>()) {
        copies += button->text() == QStringLiteral("Copy") ? 1 : 0;
        if (button->isCheckable() && button->isChecked()) {
            fail(QStringLiteral("the facts of a notice stand open"));
        }
    }
    if (copies < 2) {
        fail(QStringLiteral("%1 notices can be copied").arg(copies));
    }
    QStringList kept;
    for (const QLabel* label : notices->findChildren<QLabel*>()) {
        kept << label->text();
    }
    for (const auto& sentence : {QStringLiteral("This file is damaged"), QStringLiteral("This document has fields")}) {
        if (kept.filter(sentence).isEmpty()) {
            fail(QStringLiteral("%1 is not among the notices").arg(sentence));
        }
    }
    delete notices;
    return failed;
}

} // namespace quorra_qt
