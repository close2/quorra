// The window of a program started without a document (ADR 11405): Open…, a place to drop a file, and
// the last documents. What it shows and what each press means is Rust's.

#include "errands.h"
#include "host.h"
#include "parts.h"
#include "recent.h"

#include <algorithm>
#include <cstddef>
#include <functional>
#include <utility>
#include <vector>

#include <QApplication>
#include <QDialog>
#include <QDragEnterEvent>
#include <QDropEvent>
#include <QFileDialog>
#include <QFont>
#include <QHBoxLayout>
#include <QIcon>
#include <QImage>
#include <QKeyEvent>
#include <QLabel>
#include <QLineEdit>
#include <QMimeData>
#include <QPixmap>
#include <QPushButton>
#include <QScrollArea>
#include <QShortcut>
#include <QStyle>
#include <QTimer>
#include <QToolButton>
#include <QUrl>
#include <QVBoxLayout>
#include <QWidget>

#include "viewer-qt/src/bridge.cxx.h"

namespace quorra_qt {

namespace {

/// Where each of `start_words()` stands.
enum Word : std::size_t {
    kTitle,
    kOpen,
    kDrop,
    kLastFiles,
    kLastTime,
    kForgetOne,
    kForgetAll,
    kDoNotRemember,
    kLookForIt,
    kSearch,
    kNoneFound,
    kErrands
};

/// How wide the column is where the window is wider.
constexpr int kColumn = 560;

rust::Str str(const QByteArray& utf8)
{
    return rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size()));
}

QLabel* wrapped(const QString& words, QWidget* parent)
{
    QLabel* label = plainLabel(words, parent);
    label->setWordWrap(true);
    return label;
}

/// A label whose words are fainter than those about it.
QLabel* faint(const QString& words, QWidget* parent)
{
    QLabel* label = wrapped(words, parent);
    label->setForegroundRole(QPalette::PlaceholderText);
    return label;
}

/// A button whose words break where they are longer than the page is wide, which Qt's own do not.
QPushButton* button(const QString& words, QWidget* parent)
{
    auto* made = new QPushButton(parent);
    made->setAccessibleName(words);
    made->setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Minimum);
    auto* within = new QHBoxLayout(made);
    within->setContentsMargins(10, 6, 10, 6);
    QLabel* label = wrapped(words, made);
    label->setAlignment(Qt::AlignCenter);
    label->setAttribute(Qt::WA_TransparentForMouseEvents);
    within->addWidget(label);
    return made;
}

/// A `QDialog` for what a dialogue does with keys: Enter presses the button that has them, Escape
/// closes.
class StartWindow : public QDialog
{
public:
    explicit StartWindow(Starting& start) : QDialog(nullptr, Qt::Window), start_(start), words_(start_words())
    {
        setWindowTitle(word(kTitle));
        setAcceptDrops(true);
        resize(720, 640);
        setMinimumWidth(300);
        auto* whole = new QVBoxLayout(this);
        whole->setContentsMargins(0, 0, 0, 0);
        auto* scrolled = new QScrollArea(this);
        scrolled->setFrameShape(QFrame::NoFrame);
        scrolled->setWidgetResizable(true);
        scrolled->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
        whole->addWidget(scrolled);
        auto* page = new QWidget(scrolled);
        scrolled->setWidget(page);
        page->installEventFilter(this);
        auto* across = new QHBoxLayout(page);
        across->setContentsMargins(24, 24, 24, 24);
        across->addStretch(1);
        auto* column = new QWidget(page);
        column->setMaximumWidth(kColumn);
        across->addWidget(column, 100);
        across->addStretch(1);
        auto* down = new QVBoxLayout(column);
        down->setContentsMargins(0, 0, 0, 0);
        down->setSpacing(12);

        auto* open = new QPushButton(QIcon::fromTheme(QStringLiteral("document-open")), word(kOpen), column);
        QFont large = open->font();
        large.setPointSizeF(large.pointSizeF() * 1.3);
        open->setFont(large);
        open->setMinimumHeight(56);
        open->setDefault(true);
        // As wide as it is made for, or as the window is where that is less.
        open->setMaximumWidth(std::max(240, open->sizeHint().width()));
        auto* middle = new QHBoxLayout;
        middle->addStretch(1);
        middle->addWidget(open, 1000);
        middle->addStretch(1);
        down->addLayout(middle);
        connect(open, &QPushButton::clicked, this, [this] { chooseAFile(); });
        auto* drop = faint(word(kDrop), column);
        drop->setAlignment(Qt::AlignHCenter);
        down->addWidget(drop);
        if (const QString about = text(start_.says()); !about.isEmpty()) {
            auto* label = wrapped(about, column);
            label->setAlignment(Qt::AlignHCenter);
            down->addWidget(label);
        }
        says_ = wrapped(QString(), column);
        says_->hide();
        down->addWidget(says_);
        errands_ = new Errands(*this, start_, {[this] { close(); }, [this](const QString& what) { say(what); }});
        down->addWidget(errands_->line());
        auto* overTiles = plainLabel(word(kErrands), column);
        QFont bold = overTiles->font();
        bold.setBold(true);
        overTiles->setFont(bold);
        down->addSpacing(12);
        down->addWidget(overTiles);
        down->addWidget(errands_->tiles(column));
        remembered_ = new QVBoxLayout;
        remembered_->setSpacing(4);
        down->addLayout(remembered_);
        down->addStretch(1);
        list();

        new QShortcut(QKeySequence::Open, this, [this] { chooseAFile(); });
        new QShortcut(QKeySequence::Close, this, [this] { close(); });
        open->setFocus();
        // One that the command line began is read already.
        QTimer::singleShot(0, this, [this] { errands_->show(); });
    }

protected:
    /// The first drawing of what lies over all of the window: it stands, and the pictures may be read.
    bool eventFilter(QObject* of, QEvent* event) override
    {
        if (event->type() == QEvent::Paint && !stands_) {
            stands_ = true;
            QTimer::singleShot(0, this, [this] { pictureOne(); });
        }
        return QDialog::eventFilter(of, event);
    }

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
        const QString refused = text(start_.dropped(str(named)));
        if (refused.isEmpty()) {
            close();
        } else {
            say(refused);
        }
    }

    /// Enter in the line that searches opens nothing, where a dialogue would press *Open…*, and Escape
    /// empties it before it closes the window.
    void keyPressEvent(QKeyEvent* event) override
    {
        if (search_ != nullptr && search_->hasFocus()) {
            if (event->key() == Qt::Key_Return || event->key() == Qt::Key_Enter) {
                return;
            }
            if (event->key() == Qt::Key_Escape && !search_->text().isEmpty()) {
                search_->clear();
                return;
            }
        }
        QDialog::keyPressEvent(event);
    }

private:
    [[nodiscard]] QString word(Word which) const { return text(words_[which]); }

    void say(const QString& what)
    {
        says_->setText(what);
        says_->setVisible(!what.isEmpty());
    }

    void chooseAFile()
    {
        chooseAFile(word(kOpen), QString());
    }

    void chooseAFile(const QString& title, const QString& folder)
    {
        const QString chosen = QFileDialog::getOpenFileName(
            this, title, folder, QStringLiteral("PDF documents (*.pdf *.PDF);;All files (*)"));
        if (chosen.isEmpty()) {
            return;
        }
        start_.open(str(chosen.toUtf8()));
        close();
    }

    /// Shows the last documents, or nothing where there are none.
    void list()
    {
        delete listed_;
        listed_ = nullptr;
        search_ = nullptr;
        rooms_.clear();
        pictured_ = 0;
        listed_ = new QWidget(this);
        auto* down = new QVBoxLayout(listed_);
        down->setContentsMargins(0, 12, 0, 0);
        down->setSpacing(4);
        if (start_.shows_a_list()) {
            files(down);
        }
        down->addSpacing(8);
        if (start_.has_a_last_time()) {
            auto* again = button(word(kLastTime), listed_);
            connect(again, &QPushButton::clicked, this, [this] {
                start_.open_last_time();
                close();
            });
            down->addWidget(again);
        }
        if (start_.has_a_list()) {
            auto* all = button(word(kForgetAll), listed_);
            all->setFlat(true);
            connect(all, &QPushButton::clicked, this, [this] {
                say(text(start_.forget_all()));
                forgotten();
            });
            down->addWidget(all);
        }
        if (start_.may_stop_remembering()) {
            auto* stop = button(word(kDoNotRemember), listed_);
            stop->setFlat(true);
            connect(stop, &QPushButton::clicked, this, [this] {
                say(text(start_.do_not_remember()));
                later();
            });
            down->addWidget(stop);
        }
        remembered_->addWidget(listed_);
    }

    /// Puts the next small picture there is into its room: one a turn of the loop, once the window stands.
    void pictureOne()
    {
        if (pictured_ >= rooms_.size()) {
            return;
        }
        QLabel* room = rooms_[pictured_];
        const QtPage page = start_.picture(pictured_);
        ++pictured_;
        const std::size_t bytes = static_cast<std::size_t>(page.width) * page.height * 4;
        if (page.width > 0 && page.height > 0 && page.pixels.size() == bytes) {
            const QImage image(page.pixels.data(), static_cast<int>(page.width), static_cast<int>(page.height),
                               static_cast<int>(page.width) * 4, QImage::Format_RGBA8888);
            QPixmap picture = QPixmap::fromImage(image.copy());
            picture.setDevicePixelRatio(std::max(static_cast<double>(page.width) / room->width(),
                                                 static_cast<double>(page.height) / room->height()));
            room->setPixmap(picture);
        }
        QTimer::singleShot(0, this, [this] { pictureOne(); });
    }

    /// The heading, the line to search in where the list is long, and the list.
    void files(QVBoxLayout* down)
    {
        auto* over = plainLabel(word(kLastFiles), listed_);
        QFont bold = over->font();
        bold.setBold(true);
        over->setFont(bold);
        down->addWidget(over);
        if (start_.is_long()) {
            search_ = new QLineEdit(text(start_.searched()), listed_);
            search_->setPlaceholderText(word(kSearch));
            search_->setAccessibleName(word(kSearch));
            search_->setClearButtonEnabled(true);
            connect(search_, &QLineEdit::textChanged, this, [this](const QString& typed) {
                start_.search(str(typed.toUtf8()));
                fill();
            });
            down->addWidget(search_);
        }
        rows_ = new QVBoxLayout;
        rows_->setSpacing(4);
        shown_ = nullptr;
        down->addLayout(rows_);
        fill();
    }

    /// The documents that are shown of the list.
    void fill()
    {
        delete shown_;
        rooms_.clear();
        pictured_ = 0;
        shown_ = new QWidget(listed_);
        auto* down = new QVBoxLayout(shown_);
        down->setContentsMargins(0, 0, 0, 0);
        down->setSpacing(4);
        const rust::Vec<rust::String> rows = start_.rows();
        for (std::size_t row = 0; row * 2 + 1 < rows.size(); ++row) {
            down->addLayout(line(row, text(rows[row * 2]), text(rows[row * 2 + 1])));
        }
        if (rows.empty()) {
            down->addWidget(wrapped(word(kNoneFound), shown_));
        }
        rows_->addWidget(shown_);
        if (stands_) {
            QTimer::singleShot(0, this, [this] { pictureOne(); });
        }
    }

    /// One document: a button as wide as the column that opens it, and one that forgets it.
    QHBoxLayout* line(std::size_t row, const QString& name, const QString& when)
    {
        auto* across = new QHBoxLayout;
        auto* open = new QPushButton(shown_);
        open->setFlat(true);
        open->setAccessibleName(name);
        open->setAccessibleDescription(when);
        open->setToolTip(plainTip(name));
        open->setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Minimum);
        auto* beside = new QHBoxLayout(open);
        beside->setContentsMargins(10, 6, 10, 6);
        beside->setSpacing(10);
        const auto extent = start_.picture_extent();
        const QSize large(static_cast<int>(extent[0]), static_cast<int>(extent[1]));
        auto* room = new QLabel(open);
        room->setFixedSize(large);
        room->setAlignment(Qt::AlignCenter);
        room->setAttribute(Qt::WA_TransparentForMouseEvents);
        room->setPixmap(QIcon::fromTheme(QStringLiteral("x-office-document"),
                                         style()->standardIcon(QStyle::SP_FileIcon)).pixmap(32, 32));
        beside->addWidget(room, 0, Qt::AlignVCenter);
        rooms_.push_back(room);
        auto* down = new QVBoxLayout;
        down->setSpacing(2);
        down->addStretch(1);
        beside->addLayout(down, 1);
        auto* title = wrapped(name, open);
        QFont bold = title->font();
        bold.setBold(true);
        title->setFont(bold);
        auto* below = faint(when, open);
        for (QLabel* label : {title, below}) {
            label->setAttribute(Qt::WA_TransparentForMouseEvents);
            down->addWidget(label);
        }
        down->addStretch(1);
        const int tall = beside->heightForWidth(kColumn - 60);
        open->setMinimumHeight(tall > 0 ? tall : beside->sizeHint().height());
        if (start_.gone(row)) {
            open->setEnabled(false);
        }
        connect(open, &QPushButton::clicked, this, [this, row] {
            if (start_.choose(row)) {
                close();
            } else {
                later();
            }
        });
        auto* left = new QVBoxLayout;
        left->addWidget(open);
        if (start_.gone(row)) {
            auto* look = new QPushButton(word(kLookForIt), shown_);
            look->setAccessibleName(QStringLiteral("%1 %2").arg(word(kLookForIt), name));
            connect(look, &QPushButton::clicked, this, [this, row] { lookFor(row); });
            auto* under = new QHBoxLayout;
            under->setContentsMargins(10, 0, 0, 6);
            under->addWidget(look);
            under->addStretch(1);
            left->addLayout(under);
        }
        across->addLayout(left, 1);
        auto* forget = new QToolButton(shown_);
        forget->setAutoRaise(true);
        forget->setIcon(QIcon::fromTheme(QStringLiteral("edit-delete-remove"),
                                         style()->standardIcon(QStyle::SP_TitleBarCloseButton)));
        forget->setToolTip(plainTip(word(kForgetOne)));
        forget->setAccessibleName(QStringLiteral("%1: %2").arg(word(kForgetOne), name));
        connect(forget, &QToolButton::clicked, this, [this, row] {
            say(text(start_.forget(row)));
            forgotten();
        });
        across->addWidget(forget);
        return across;
    }

    /// What is found is opened, and is known again by its sum.
    void lookFor(std::size_t row)
    {
        const rust::Vec<rust::String> sought = start_.sought(row);
        if (sought.size() == 2) {
            chooseAFile(text(sought[0]), text(sought[1]));
        }
    }

    void forgotten()
    {
        for (const rust::String& path : start_.take_forgotten()) {
            desktopForgets(text(path));
        }
        later();
    }

    /// `list`, once the button that asked for it has had its press.
    void later()
    {
        QTimer::singleShot(0, this, [this] { list(); });
    }

    Starting& start_;
    rust::Vec<rust::String> words_;
    QLabel* says_ = nullptr;
    Errands* errands_ = nullptr;
    QVBoxLayout* remembered_ = nullptr;
    QWidget* listed_ = nullptr;
    /// The room of each document's small picture, and how many were looked for.
    std::vector<QLabel*> rooms_;
    std::size_t pictured_ = 0;
    /// Whether the window was on the screen.
    bool stands_ = false;
    QLineEdit* search_ = nullptr;
    QVBoxLayout* rows_ = nullptr;
    QWidget* shown_ = nullptr;
};

} // namespace

void tell_the_desktop(rust::Str path, bool gone)
{
    const QString named = QString::fromUtf8(path.data(), static_cast<qsizetype>(path.size()));
    if (gone) {
        desktopForgets(named);
    } else {
        // Once the window has nothing more pressing: this is told as the first page goes up, and the
        // library is loaded for it.
        QTimer::singleShot(0, qApp, [named] { desktopRemembers(named); });
    }
}

void run_qt_start(Starting& start, std::int32_t quit_after)
{
    static char program[] = "pdf-viewer-qt";
    static char* argv[] = {program, nullptr};
    static int argc = 1;
    QApplication app(argc, argv);
    StartWindow window(start);
    window.show();
    if (quit_after > 0) {
        QTimer::singleShot(quit_after, &app, &QCoreApplication::quit);
    }
    QApplication::exec();
}

} // namespace quorra_qt
