// The dialogue of settings (settings.h).

#include "settings.h"

#include <utility>

#include <QAbstractItemView>
#include <QCheckBox>
#include <QComboBox>
#include <QDialogButtonBox>
#include <QFileDialog>
#include <QFrame>
#include <QHBoxLayout>
#include <QLabel>
#include <QLineEdit>
#include <QListWidget>
#include <QPushButton>
#include <QResizeEvent>
#include <QScrollArea>
#include <QSignalBlocker>
#include <QStackedWidget>
#include <QTimer>
#include <QVBoxLayout>

#include "parts.h"

namespace quorra_qt {

namespace {

/// Under this width the pages' names stand in one list over the page, not beside it.
constexpr int kNarrow = 560;

/// The kinds of `QtSettingsRow::kind`.
constexpr unsigned char kChoice = 0;
constexpr unsigned char kSwitch = 1;
constexpr unsigned char kNumber = 3;
constexpr unsigned char kFolder = 4;

/// Words of the program, wrapped and never read as markup.
QLabel* words(const QString& says, QWidget* parent)
{
    auto* label = new QLabel(parent);
    label->setTextFormat(Qt::PlainText);
    label->setText(says);
    label->setWordWrap(true);
    return label;
}

/// `label` in the weaker of the two inks the style has for words.
QLabel* quiet(QLabel* label)
{
    label->setForegroundRole(QPalette::PlaceholderText);
    return label;
}

} // namespace

SettingsDialog::SettingsDialog(QWidget* parent, SettingsAsks asks, std::size_t page)
    : QDialog(parent), asks_(std::move(asks))
{
    showing_ = true;
    const QtSettings settings = asks_.now();
    setWindowTitle(text(settings.title));
    auto* whole = new QVBoxLayout(this);
    auto* beside = new QHBoxLayout();
    pages_ = new QStackedWidget(this);
    for (std::size_t index = 0; index < settings.pages.size(); ++index) {
        pages_->addWidget(pageOf(settings, index));
    }
    if (settings.pages.size() > 1) {
        names_ = new QListWidget(this);
        names_->setAccessibleName(QStringLiteral("Pages"));
        names_->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
        list_ = new QComboBox(this);
        list_->setAccessibleName(QStringLiteral("Page"));
        for (const QtSettingsPage& named : settings.pages) {
            names_->addItem(text(named.title));
            list_->addItem(text(named.title));
        }
        names_->setFixedWidth(names_->sizeHintForColumn(0) + 2 * names_->frameWidth() + 12);
        // The chosen line and not the current one: a screen reader chooses a line and leaves the current one.
        connect(names_, &QListWidget::itemSelectionChanged, this, [this] {
            const QList<QListWidgetItem*> chosen = names_->selectedItems();
            if (!chosen.isEmpty()) {
                turnTo(static_cast<std::size_t>(names_->row(chosen.first())));
            }
        });
        connect(list_, &QComboBox::currentIndexChanged, this, [this](int row) {
            if (row >= 0) {
                turnTo(static_cast<std::size_t>(row));
            }
        });
        whole->addWidget(list_);
        beside->addWidget(names_);
        list_->hide();
    }
    beside->addWidget(pages_, 1);
    whole->addLayout(beside, 1);

    auto* foot = new QHBoxLayout();
    auto* back = new QPushButton(text(settings.back), this);
    back->setToolTip(text(settings.back_tip));
    back->setAutoDefault(false);
    connect(back, &QPushButton::clicked, this, [this] {
        for (const Shown& shown : rows_) {
            if (shown.refused != nullptr) {
                shown.refused->hide();
            }
        }
        asks_.back(static_cast<std::size_t>(pages_->currentIndex()));
        showAgain();
    });
    foot->addWidget(back);
    foot->addStretch(1);
    if (!settings.leads.empty()) {
        auto* on = new QPushButton(text(settings.leads), this);
        on->setAutoDefault(false);
        const std::size_t to = settings.leads_to;
        connect(on, &QPushButton::clicked, this, [this, to] {
            const auto leads = asks_.leads;
            accept();
            leads(to);
        });
        foot->addWidget(on);
    }
    auto* close = new QPushButton(QStringLiteral("Close"), this);
    // Enter in an entry takes what is written there, and closes nothing.
    close->setAutoDefault(false);
    connect(close, &QPushButton::clicked, this, &QDialog::accept);
    foot->addWidget(close);
    whole->addLayout(foot);

    showing_ = false;
    showAgain();
    turnTo(page);
    resize(settings.pages.size() > 1 ? QSize(760, 620) : QSize(560, 620));
}

QWidget* SettingsDialog::pageOf(const QtSettings& settings, std::size_t page)
{
    auto* scrolled = new QScrollArea(this);
    scrolled->setWidgetResizable(true);
    scrolled->setFrameShape(QFrame::NoFrame);
    scrolled->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    // Its rows have the keyboard and bring themselves into sight.
    scrolled->setFocusPolicy(Qt::NoFocus);
    auto* inside = new QWidget(scrolled);
    auto* column = new QVBoxLayout(inside);
    column->setSpacing(12);
    for (std::size_t row = 0; row < settings.pages[page].rows.size(); ++row) {
        rowOf(column, settings, page, row);
    }
    column->addStretch(1);
    scrolled->setWidget(inside);
    return scrolled;
}

void SettingsDialog::rowOf(QVBoxLayout* column, const QtSettings& settings, std::size_t page,
                           std::size_t row)
{
    const QtSettingsRow& entry = settings.pages[page].rows[row];
    QWidget* inside = column->parentWidget();
    if (!entry.heading.empty()) {
        QLabel* heading = words(text(entry.heading), inside);
        QFont bold = heading->font();
        bold.setBold(true);
        bold.setPointSizeF(bold.pointSizeF() * 1.15);
        heading->setFont(bold);
        column->addWidget(heading);
        column->addWidget(quiet(words(text(entry.heading_sentence), inside)));
    }
    const std::size_t index = rows_.size();
    Shown shown{page, row};
    auto* line = new QHBoxLayout();
    line->setSpacing(18);
    auto* said = new QVBoxLayout();
    said->setSpacing(2);
    QLabel* title = words(text(entry.title), inside);
    said->addWidget(title);
    said->addWidget(quiet(words(text(entry.sentence), inside)));
    line->addLayout(said, 1);
    QWidget* control = nullptr;
    if (!entry.fixed.empty()) {
        QLabel* why = words(text(entry.fixed), inside);
        QFont bold = why->font();
        bold.setBold(true);
        why->setFont(bold);
        said->addWidget(why);
        // What cannot be changed is reached by the keyboard all the same, so that it is read out.
        shown.fixed = new QLabel(inside);
        shown.fixed->setTextFormat(Qt::PlainText);
        shown.fixed->setFocusPolicy(Qt::StrongFocus);
        shown.fixed->setTextInteractionFlags(Qt::TextSelectableByKeyboard | Qt::TextSelectableByMouse);
        control = shown.fixed;
        line->addWidget(control);
    } else if (entry.kind == kChoice) {
        shown.choice = new QComboBox(inside);
        for (const rust::String& word : entry.words) {
            shown.choice->addItem(text(word));
        }
        // A wheel that turns the page is not to turn a setting it passes over.
        shown.choice->setFocusPolicy(Qt::StrongFocus);
        connect(shown.choice, &QComboBox::activated, this, [this, index](int at) {
            give(index, static_cast<std::size_t>(at), QString());
        });
        control = shown.choice;
        line->addWidget(control);
    } else if (entry.kind == kSwitch) {
        shown.on = new QCheckBox(inside);
        connect(shown.on, &QCheckBox::toggled, this,
                [this, index](bool on) { give(index, on ? 1 : 0, QString()); });
        control = shown.on;
        line->addWidget(control);
    } else {
        shown.written = new QLineEdit(inside);
        shown.written->setPlaceholderText(text(entry.empty));
        shown.written->setMinimumWidth(150);
        if (entry.kind == kNumber) {
            shown.written->setInputMethodHints(Qt::ImhDigitsOnly);
        }
        // With Enter, and when the keyboard leaves it.
        connect(shown.written, &QLineEdit::editingFinished, this, [this, index] { write(index); });
        control = shown.written;
        line->addWidget(control);
        if (entry.kind == kFolder) {
            auto* find = new QPushButton(text(settings.choose), inside);
            find->setAutoDefault(false);
            find->setAccessibleName(QStringLiteral("%1 %2").arg(text(settings.choose), text(entry.title)));
            const QString called = text(settings.choose_title);
            connect(find, &QPushButton::clicked, this, [this, index, called] {
                QLineEdit* entry = rows_[index].written;
                const QString folder =
                    QFileDialog::getExistingDirectory(this, called, entry->text());
                if (!folder.isEmpty()) {
                    entry->setText(folder);
                    write(index);
                }
            });
            line->addWidget(find);
        }
        shown.refused = words(QString(), inside);
        QFont bold = shown.refused->font();
        bold.setBold(true);
        shown.refused->setFont(bold);
        shown.refused->hide();
        said->addWidget(shown.refused);
    }
    title->setBuddy(control);
    control->setAccessibleName(text(entry.title));
    control->setAccessibleDescription(text(entry.description));
    column->addLayout(line);
    rows_.push_back(shown);
}

void SettingsDialog::give(std::size_t index, std::size_t at, const QString& written)
{
    if (showing_) {
        return;
    }
    const QString refused = asks_.done(rows_[index].page, rows_[index].row, at, written);
    if (!refused.isEmpty()) {
        asks_.say(refused);
    }
    showAgain();
}

bool SettingsDialog::write(std::size_t index)
{
    if (showing_) {
        return true;
    }
    const Shown& shown = rows_[index];
    const QString refused = asks_.done(shown.page, shown.row, 0, shown.written->text());
    shown.refused->setText(refused);
    shown.refused->setVisible(!refused.isEmpty());
    // Read after the entry's name, which is what a screen reader has of a word not taken.
    const QtSettings settings = asks_.now();
    const QString about = text(settings.pages[shown.page].rows[shown.row].description);
    shown.written->setAccessibleDescription(refused.isEmpty() ? about
                                                              : QStringLiteral("%1 %2").arg(refused, about));
    if (refused.isEmpty()) {
        showAgain();
    }
    return refused.isEmpty();
}

void SettingsDialog::showAgain()
{
    showing_ = true;
    const QtSettings settings = asks_.now();
    for (const Shown& shown : rows_) {
        const QtSettingsRow& entry = settings.pages[shown.page].rows[shown.row];
        if (shown.choice != nullptr) {
            shown.choice->setCurrentIndex(static_cast<int>(entry.chosen));
        } else if (shown.on != nullptr) {
            shown.on->setChecked(entry.on);
        } else if (shown.fixed != nullptr) {
            shown.fixed->setText(text(entry.value));
        } else if (shown.refused->isHidden() && shown.written->text() != text(entry.text)
                   && !(shown.written->hasFocus() && shown.written->isModified())) {
            shown.written->setText(text(entry.text));
        }
    }
    showing_ = false;
}

void SettingsDialog::turnTo(std::size_t page)
{
    const int at = static_cast<int>(page);
    pages_->setCurrentIndex(at);
    if (names_ != nullptr) {
        const QSignalBlocker names(names_);
        const QSignalBlocker list(list_);
        names_->setCurrentRow(at);
        list_->setCurrentIndex(at);
    }
}

void SettingsDialog::done(int result)
{
    // A text being written when the dialogue goes is taken in too, and said where it is no value.
    for (std::size_t index = 0; index < rows_.size(); ++index) {
        if (rows_[index].written != nullptr && rows_[index].written->isModified() && !write(index)) {
            asks_.say(rows_[index].refused->text());
        }
    }
    QDialog::done(result);
}

void SettingsDialog::resizeEvent(QResizeEvent* event)
{
    QDialog::resizeEvent(event);
    if (names_ != nullptr) {
        const bool narrow = event->size().width() < kNarrow;
        names_->setVisible(!narrow);
        list_->setVisible(narrow);
    }
}

} // namespace quorra_qt
