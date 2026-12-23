// What a person chose on the tabs Qt's own print dialogue adds for a CUPS queue.

#pragma once

#include <cstddef>
#include <cstdint>

#include <QtCore/QStringList>
#include <QtCore/QVariant>
#include <QtGui/QPageRanges>
#include <QtPrintSupport/QPrintEngine>
#include <QtPrintSupport/QPrinter>
#include <QtWidgets/QComboBox>
#include <QtWidgets/QLineEdit>
#include <QtWidgets/QRadioButton>

/// The print engine's key for the options below, which is Qt's own and not documented (ADR 9680).
inline constexpr auto kPrintSystemOptions = static_cast<QPrintEngine::PrintEnginePropertyKey>(0xfe00);

/// The options Qt's print dialogue holds for the print system, names and values in turn: even or
/// odd pages, the pages a sheet, the tray.
///
/// No public accessor answers them. The print engine does, under the key Qt's own dialogue writes
/// them with; an engine that keeps none answers nothing. `tests/print_system_options.rs` fails where
/// the installed Qt does not answer it.
inline QStringList chosenPrintSystemOptions(const QPrinter& printer)
{
    return printer.printEngine()->property(kPrintSystemOptions).toStringList();
}

/// The pages Qt's dialogue left the print system to choose, by their numbers in the document.
struct PagesLeftToThePrintSystem {
    /// 0 every page, 1 the odd ones, 2 the even ones.
    std::uint8_t set = 0;
    /// The pages its "Pages" field names; none where that is not what was chosen.
    QPageRanges ranges;
    /// Whether the print system has nothing left to choose.
    bool taken = true;
    /// Whether the "Pages" field, where it is what was chosen, names pages.
    bool legible = true;
};

/// Takes the choice of pages out of `printer`'s options, for the caller to make itself.
///
/// The print system counts the pages of the spool and not the document's. The two differ in every
/// job whose spool is not the whole document from its first page: reversed, its odd places can hold
/// the even pages (ADR 9864). Qt's dialogue makes up for one such job alone: where a range starts
/// on an even page it asks for the even pages when the person asked for the odd, and the other way
/// round, which is undone here on the dialogue's own condition.
inline PagesLeftToThePrintSystem takePagesFromPrintSystem(QPrinter& printer)
{
    PagesLeftToThePrintSystem left;
    const QStringList options = chosenPrintSystemOptions(printer);
    QStringList kept;
    for (qsizetype at = 0; at + 1 < options.size(); at += 2) {
        const QString& name = options[at];
        const QString& value = options[at + 1];
        if (name == QLatin1String("page-set")) {
            left.set = value == QLatin1String("odd") ? 1 : value == QLatin1String("even") ? 2 : 0;
        } else if (name == QLatin1String("page-ranges")) {
            left.ranges = QPageRanges::fromString(value);
        } else {
            kept << name << value;
        }
    }
    if (kept.size() == options.size()) {
        return left;
    }
    if (left.set != 0 && printer.printRange() == QPrinter::PageRange && printer.fromPage() % 2 == 0) {
        left.set = left.set == 1 ? 2 : 1;
    }
    printer.printEngine()->setProperty(kPrintSystemOptions, kept);
    left.taken = chosenPrintSystemOptions(printer) == kept;
    return left;
}

/// The same choice as `dialogue` shows it, for a job written to a file.
///
/// Qt's engine for such a file keeps no options, so what a person chose for a printer is lost where
/// they then chose the file instead, and Qt leaves the choice standing on its dialogue, out of
/// their reach (ADR 9864). No accessor answers it: it is read off the dialogue's own controls by
/// the names Qt gave them, and a dialogue without them left nothing to lose.
inline PagesLeftToThePrintSystem pagesTheDialogueShows(const QWidget& dialogue)
{
    PagesLeftToThePrintSystem shown;
    if (const auto* set = dialogue.findChild<QComboBox*>(QStringLiteral("pageSetCombo"))) {
        const int at = set->currentIndex();
        shown.set = at == 1 ? 1 : at == 2 ? 2 : 0;
    }
    const auto* listed = dialogue.findChild<QRadioButton*>(QStringLiteral("pagesRadioButton"));
    const auto* pages = dialogue.findChild<QLineEdit*>(QStringLiteral("pagesLineEdit"));
    if (listed != nullptr && pages != nullptr && listed->isChecked()) {
        shown.ranges = QPageRanges::fromString(pages->text());
        shown.legible = !shown.ranges.isEmpty();
    }
    return shown;
}

/// Leaves the next side of the paper blank: a page asked for, with nothing painted on it. Answers
/// whether the print system took it.
inline bool leaveASideBlank(QPrinter& printer)
{
    return printer.newPage() && printer.printerState() != QPrinter::Error;
}

/// How many pages of the spool the print system puts on one side of the paper.
inline std::size_t pagesTheSystemPutsOnASide(const QPrinter& printer)
{
    const QStringList options = chosenPrintSystemOptions(printer);
    for (qsizetype at = 0; at + 1 < options.size(); at += 2) {
        if (options[at] == QLatin1String("number-up")) {
            const int pages = options[at + 1].toInt();
            return pages > 1 ? static_cast<std::size_t>(pages) : 1;
        }
    }
    return 1;
}
