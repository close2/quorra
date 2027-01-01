// The dialogue that is a list and the one that chooses an archive file, in Qt's own controls.

#include "dialogues.h"

#include "parts.h"
#include "pressed_at.h"

#include <cstddef>
#include <cstdint>
#include <utility>
#include <vector>

#include <QCheckBox>
#include <QComboBox>
#include <QDialog>
#include <QDialogButtonBox>
#include <QFileDialog>
#include <QFormLayout>
#include <QLabel>
#include <QLineEdit>
#include <QListWidget>
#include <QPushButton>
#include <QScrollArea>
#include <QSignalBlocker>
#include <QStyle>
#include <QToolButton>
#include <QVBoxLayout>

namespace quorra_qt {

bool putUpAList(QWidget& over, AList& list, const QString& folder)
{
    QDialog dialog(&over);
    dialog.setWindowTitle(text(list.title()));
    dialog.setModal(true);
    auto* column = new QVBoxLayout(&dialog);
    for (const rust::String& words : list.about()) {
        auto* about = plainLabel(text(words), &dialog);
        about->setWordWrap(true);
        column->addWidget(about);
    }
    const rust::Vec<rust::String> names = list.rows();
    const rust::Vec<rust::String> sentences = list.sentences();
    const rust::Vec<std::uint8_t> roles = list.roles();
    const auto sentence = [&sentences](std::size_t row) {
        return row < sentences.size() ? text(sentences[row]) : QString();
    };
    // `list_roles`' numbers.
    constexpr std::uint8_t kChoice = 0;
    constexpr std::uint8_t kPassword = 2;
    constexpr std::uint8_t kShows = 3;
    constexpr std::uint8_t kMore = 4;
    constexpr std::uint8_t kGone = 5;
    constexpr std::uint8_t kFurther = 16;
    constexpr std::uint8_t kTicked = 32;
    QList<QCheckBox*> ticks;
    QList<QLineEdit*> lines;
    QListWidget* rows = nullptr;
    QCheckBox* shows = nullptr;
    QToolButton* more = nullptr;
    // Many rows scroll, with the sentences over them and the buttons under them in sight.
    constexpr std::size_t kMany = 10;
    QWidget* on = &dialog;
    QVBoxLayout* rowsColumn = column;
    const bool isAChoice =
        !roles.empty() && ((roles[0] & ~kFurther) == kChoice || (roles[0] & ~kFurther) == kGone);
    if (names.size() > kMany && !isAChoice) {
        auto* area = new QScrollArea(&dialog);
        area->setWidgetResizable(true);
        area->setFrameShape(QFrame::NoFrame);
        area->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
        // Its rows take the keyboard, and it scrolls to them.
        area->setFocusPolicy(Qt::NoFocus);
        constexpr int kTallest = 360;
        area->setMinimumHeight(qMin(kTallest, over.height() / 2));
        on = new QWidget(area);
        rowsColumn = new QVBoxLayout(on);
        rowsColumn->setContentsMargins(0, 0, 0, 0);
        area->setWidget(on);
        column->addWidget(area, 1);
    }
    // The rows that `more` brings into sight, in a widget of their own.
    auto* further = new QWidget(on);
    auto* furtherColumn = new QVBoxLayout(further);
    furtherColumn->setContentsMargins(0, 0, 0, 0);
    further->hide();
    for (std::size_t row = 0; row < names.size() && row < roles.size(); ++row) {
        const bool isFurther = (roles[row] & kFurther) != 0;
        QWidget* parent = isFurther ? further : on;
        QVBoxLayout* into = isFurther ? furtherColumn : rowsColumn;
        const auto role = static_cast<std::uint8_t>(roles[row] & ~(kFurther | kTicked));
        const QString below = sentence(row);
        int indent = 0;
        if (role == kChoice || role == kGone) {
            if (rows == nullptr) {
                rows = new QListWidget(&dialog);
                rows->setWordWrap(true);
                rows->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
                column->addWidget(rows, 1);
            }
            rows->addItem(text(names[row]) + QStringLiteral("\n") + below);
            if (role == kGone) {
                // Fainter and not disabled: it can still be chosen for the other button.
                rows->item(rows->count() - 1)
                    ->setForeground(over.palette().brush(QPalette::Disabled, QPalette::Text));
            }
            continue;
        }
        if (role == kMore) {
            more = new QToolButton(parent);
            more->setText(text(names[row]));
            more->setCheckable(true);
            more->setAutoRaise(true);
            more->setToolButtonStyle(Qt::ToolButtonTextBesideIcon);
            more->setArrowType(Qt::RightArrow);
            // A tool button takes no Tab by itself, and this one is on the way to what it hides.
            more->setFocusPolicy(Qt::StrongFocus);
            into->addWidget(more);
            into->addWidget(further);
            continue;
        }
        if (role == kPassword) {
            auto* name = plainLabel(text(names[row]), parent);
            auto* line = new QLineEdit(parent);
            line->setEchoMode(QLineEdit::Password);
            line->setInputMethodHints(Qt::ImhHiddenText | Qt::ImhNoPredictiveText |
                                      Qt::ImhNoAutoUppercase | Qt::ImhSensitiveData);
            line->setAccessibleName(text(names[row]));
            line->setAccessibleDescription(below);
            name->setBuddy(line);
            into->addWidget(name);
            into->addWidget(line);
            lines.append(line);
        } else {
            // An ampersand in a name is an ampersand, and not the mark of a key.
            auto* tick = new QCheckBox(text(names[row]).replace(QLatin1Char('&'), QLatin1String("&&")), parent);
            tick->setAccessibleDescription(below);
            tick->setChecked((roles[row] & kTicked) != 0);
            into->addWidget(tick);
            if (role == kShows) {
                shows = tick;
            } else {
                QFont bold = tick->font();
                bold.setBold(true);
                tick->setFont(bold);
                ticks.append(tick);
            }
            // Under the words of the tick, and not under its box.
            const QStyle* style = dialog.style();
            indent = style->pixelMetric(QStyle::PM_IndicatorWidth) +
                     style->pixelMetric(QStyle::PM_CheckBoxLabelSpacing);
        }
        if (!below.isEmpty()) {
            auto* words = plainLabel(below, parent);
            words->setWordWrap(true);
            words->setIndent(indent);
            into->addWidget(words);
        }
    }
    if (rows != nullptr) {
        rows->setCurrentRow(0);
    }
    auto* says = plainLabel(QString(), &dialog);
    says->setWordWrap(true);
    says->setVisible(!lines.isEmpty() || list.says_something());
    column->addWidget(says);
    auto* buttons = new QDialogButtonBox(&dialog);
    QPushButton* go = buttons->addButton(text(list.go()), QDialogButtonBox::AcceptRole);
    bool other = false;
    if (const QString says = text(list.other()); !says.isEmpty()) {
        auto* second = buttons->addButton(says, QDialogButtonBox::ActionRole);
        QObject::connect(second, &QPushButton::clicked, &dialog, [&other, &dialog] {
            other = true;
            dialog.accept();
        });
    }
    buttons->addButton(QDialogButtonBox::Cancel);
    go->setDefault(true);
    QObject::connect(buttons, &QDialogButtonBox::accepted, &dialog, &QDialog::accept);
    QObject::connect(buttons, &QDialogButtonBox::rejected, &dialog, &QDialog::reject);
    if (rows != nullptr) {
        QObject::connect(rows, &QListWidget::itemActivated, go, &QPushButton::click);
        QObject::connect(rows, &QListWidget::currentRowChanged, &dialog, [&list, go](int row) {
            list.on(row);
            go->setEnabled(list.good());
        });
    }
    column->addWidget(buttons);
    // A window narrower than this has the dialogue narrower too.
    constexpr int kNarrowest = 280;
    constexpr int kWide = 520;
    const int wide = qBound(kNarrowest, over.width(), kWide);
    const auto fit = [&dialog, column](int across) {
        column->activate();
        dialog.resize(across, column->hasHeightForWidth() ? column->totalHeightForWidth(across)
                                                          : dialog.sizeHint().height());
    };
    // What stands in the dialogue, told at every key: the sentence under the rows is about it.
    const auto tell = [&list, &ticks, &lines, says, go] {
        std::vector<std::uint8_t> ticked;
        for (const QCheckBox* tick : std::as_const(ticks)) {
            ticked.push_back(tick->isChecked() ? 1 : 0);
        }
        QByteArray typed;
        for (qsizetype line = 0; line < lines.size(); ++line) {
            if (line > 0) {
                typed.append('\n');
            }
            QByteArray one = lines[line]->text().toUtf8();
            typed.append(one);
            one.fill('\0');
        }
        list.typed(rust::Slice<const std::uint8_t>(ticked.data(), ticked.size()),
                          rust::Str(typed.constData(), static_cast<std::size_t>(typed.size())));
        typed.fill('\0');
        says->setText(text(list.says()));
        go->setEnabled(list.good());
    };
    for (QLineEdit* line : std::as_const(lines)) {
        QObject::connect(line, &QLineEdit::textChanged, &dialog, [&tell, &fit, &dialog] {
            tell();
            fit(dialog.width());
        });
    }
    for (QCheckBox* tick : std::as_const(ticks)) {
        QObject::connect(tick, &QCheckBox::toggled, &dialog, tell);
    }
    if (shows != nullptr) {
        QObject::connect(shows, &QCheckBox::toggled, &dialog, [&lines](bool shown) {
            for (QLineEdit* line : std::as_const(lines)) {
                line->setEchoMode(shown ? QLineEdit::Normal : QLineEdit::Password);
            }
        });
    }
    if (more != nullptr) {
        QObject::connect(more, &QToolButton::toggled, &dialog, [further, more, &fit, &dialog](bool open) {
            further->setVisible(open);
            more->setArrowType(open ? Qt::DownArrow : Qt::RightArrow);
            fit(dialog.width());
        });
    }
    tell();
    fit(wide);
    if (rows != nullptr) {
        rows->setFocus();
    } else if (!lines.isEmpty()) {
        lines.first()->setFocus();
    } else if (!ticks.isEmpty()) {
        ticks.first()->setFocus();
    }
    const PressedAt only(dialog);
    const bool answered = dialog.exec() == QDialog::Accepted;
    const int row = rows != nullptr ? rows->currentRow() : 0;
    // `askForAPassword`'s reason: what the widgets keep is emptied as far as a host can reach it.
    for (QLineEdit* line : std::as_const(lines)) {
        const QSignalBlocker untold(line);
        line->clear();
    }
    // The second button's files, chosen once the dialogue has gone; none is an answer too.
    QStringList files;
    if (const QString title = text(list.files_title()); answered && other && !title.isEmpty()) {
        files = QFileDialog::getOpenFileNames(
            &over, title, folder,
            QStringLiteral("Certificates (%1);;All files (*)").arg(text(list.files_shown())));
    }
    for (const QString& file : std::as_const(files)) {
        const QByteArray utf8 = file.toUtf8();
        list.file(rust::Str(utf8.constData(), static_cast<std::size_t>(utf8.size())));
    }
    list.answered(row, other);
    return answered;
}

bool putUpAnArchive(QWidget& over, AnArchive& choosing)
{
    QDialog dialog(&over);
    dialog.setWindowTitle(text(choosing.title()));
    dialog.setModal(true);
    auto* column = new QVBoxLayout(&dialog);
    auto* about = plainLabel(text(choosing.about()), &dialog);
    about->setWordWrap(true);
    column->addWidget(about);
    auto* form = new QFormLayout;
    auto* target = new QComboBox(&dialog);
    for (const rust::String& named : choosing.targets()) {
        target->addItem(text(named));
    }
    // On the window's held choice where it holds one, so Enter keeps it (ADR 2001).
    target->setCurrentIndex(choosing.target_start());
    form->addRow(QStringLiteral("Target"), target);
    column->addLayout(form);
    auto* profiles = new QListWidget(&dialog);
    const rust::Vec<rust::String> names = choosing.profiles();
    const rust::Vec<rust::String> sentences = choosing.sentences();
    for (std::size_t index = 0; index < names.size(); ++index) {
        const QString sentence = index < sentences.size() ? text(sentences[index]) : QString();
        profiles->addItem(text(names[index]) + QStringLiteral("\n") + sentence);
    }
    profiles->setCurrentRow(choosing.profile_start());
    // Every profile in view at once, its sentence wrapped rather than scrolled sideways: the
    // sentences are what a person chooses by, and a list that hid five of six would offer one.
    profiles->setWordWrap(true);
    profiles->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    column->addWidget(profiles);
    auto* buttons = new QDialogButtonBox(&dialog);
    QPushButton* convert = buttons->addButton(QStringLiteral("Convert"), QDialogButtonBox::AcceptRole);
    buttons->addButton(QDialogButtonBox::Cancel);
    convert->setDefault(true);
    QObject::connect(buttons, &QDialogButtonBox::accepted, &dialog, &QDialog::accept);
    QObject::connect(buttons, &QDialogButtonBox::rejected, &dialog, &QDialog::reject);
    // Enter on a profile is the convert button, whichever widget had the keyboard.
    QObject::connect(profiles, &QListWidget::itemActivated, &dialog, &QDialog::accept);
    column->addWidget(buttons);
    // The list is as tall as its rows laid out at the width the dialogue is shown at (ADR 1985). A
    // wrapped sentence is as tall as the width it wraps in, and a row's own size hint, asked before
    // the list has a width, is the sentence on one line: the last profile's sentence then sat at the
    // list's lower edge. So the dialogue takes its width first and the rows are laid out in it,
    // with no vertical bar to narrow them while they are measured.
    constexpr int kWide = 560;
    dialog.resize(kWide, dialog.sizeHint().height());
    profiles->setVerticalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    column->activate();
    profiles->doItemsLayout();
    const int rows = profiles->count();
    if (rows > 0) {
        const QRect last = profiles->visualItemRect(profiles->item(rows - 1));
        profiles->setMinimumHeight(last.bottom() + 1 + profiles->spacing() + 2 * profiles->frameWidth());
    }
    profiles->setVerticalScrollBarPolicy(Qt::ScrollBarAsNeeded);
    dialog.resize(kWide, dialog.sizeHint().height());
    profiles->setFocus();
    const PressedAt only(dialog);
    const bool chosen = dialog.exec() == QDialog::Accepted;
    if (chosen) {
        choosing.chosen(target->currentIndex(), profiles->currentRow());
    }
    return chosen;
}

} // namespace quorra_qt
