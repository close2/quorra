// Chooses pages as Qt's own print dialogue does, and prints what this host then reads and takes.
// Built and run by tests/print_system_options.rs, against a stand-in for CUPS.

#include <cstdio>
#include <cstdlib>

#include <QtCore/QLibrary>
#include <QtCore/QTimer>
#include <QtGui/QPainter>
#include <QtPrintSupport/QPrintDialog>
#include <QtWidgets/QApplication>
#include <QtWidgets/QMessageBox>

#include "print_options.h"

namespace {
/// Chooses the odd ones of pages 2 and 4 to 7 for the queue on Qt's own dialogue, then a file in the
/// queue's place, and prints what the options and what the dialogue then say.
int fileAfterAQueue(const QString& file)
{
    QPrinter printer(QPrinter::HighResolution);
    printer.setPrinterName(QStringLiteral("stand-in"));
    QPrintDialog dialog(&printer);
    dialog.setOption(QAbstractPrintDialog::PrintPageRange, true);
    auto* printers = dialog.findChild<QComboBox*>(QStringLiteral("printers"));
    auto* set = dialog.findChild<QComboBox*>(QStringLiteral("pageSetCombo"));
    auto* listed = dialog.findChild<QRadioButton*>(QStringLiteral("pagesRadioButton"));
    auto* pages = dialog.findChild<QLineEdit*>(QStringLiteral("pagesLineEdit"));
    auto* path = dialog.findChild<QLineEdit*>(QStringLiteral("filename"));
    if (printers == nullptr || set == nullptr || listed == nullptr || pages == nullptr ||
        path == nullptr) {
        std::fputs("Qt's dialogue no longer has the controls known here\n", stderr);
        return 5;
    }
    // Qt's dialogue settles its printer when it is shown.
    dialog.show();
    // The stand-in queue is the first the dialogue lists, and a file the last.
    printers->setCurrentIndex(0);
    set->setCurrentIndex(1);
    listed->setChecked(true);
    pages->setText(QStringLiteral("2,4-7"));
    printers->setCurrentIndex(printers->count() - 1);
    path->setText(file);
    // Before Qt 6.8.2 the dialogue looks for the listed pages on the printer, where it only puts them
    // once it is satisfied, and refuses every list a person types for the first time.
    printer.setPageRanges(QPageRanges::fromString(QStringLiteral("1")));
    dialog.accept();
    if (printer.outputFormat() != QPrinter::PdfFormat) {
        std::fputs("Qt's dialogue chose no file\n", stderr);
        return 6;
    }
    const PagesLeftToThePrintSystem shown = pagesTheDialogueShows(dialog);
    std::printf("a file: set %d, pages %s, options %s\n", static_cast<int>(shown.set),
                qPrintable(shown.ranges.toString()),
                qPrintable(chosenPrintSystemOptions(printer).join(QLatin1Char(' '))));
    pages->setText(QStringLiteral("none"));
    std::printf("a list that names none: %s\n",
                pagesTheDialogueShows(dialog).legible ? "read" : "not read");
    return 0;
}

/// Prints three sides to `file`, the second left blank, as the window's loop does.
int blankSide(const QString& file)
{
    QPrinter printer(QPrinter::HighResolution);
    printer.setOutputFormat(QPrinter::PdfFormat);
    printer.setOutputFileName(file);
    QPainter painter;
    const auto paint = [&painter] { painter.fillRect(QRectF(100, 100, 900, 900), Qt::black); };
    if (!painter.begin(&printer)) {
        return 7;
    }
    paint();
    if (!leaveASideBlank(printer) || !printer.newPage()) {
        return 8;
    }
    paint();
    return painter.end() ? 0 : 9;
}
} // namespace

int main(int argc, char** argv)
{
    QApplication application(argc, argv);
    // Nobody is there to answer a question of Qt's: its words are the test's failure.
    QTimer unanswered;
    QObject::connect(&unanswered, &QTimer::timeout, [] {
        if (const auto* asked = qobject_cast<QMessageBox*>(QApplication::activeModalWidget())) {
            std::fprintf(stderr, "Qt asks: %s\n", qPrintable(asked->text()));
            std::_Exit(10);
        }
    });
    unanswered.start(1000);
    const QStringList arguments = QCoreApplication::arguments();
    if (arguments.size() != 3) {
        std::fputs("two files to print to are asked for\n", stderr);
        return 1;
    }
    QPrinter printer(QPrinter::HighResolution);
    printer.setPrinterName(QStringLiteral("stand-in"));
    if (printer.outputFormat() != QPrinter::NativeFormat) {
        std::fputs("Qt made no printer of the stand-in queue\n", stderr);
        return 2;
    }
    if (!chosenPrintSystemOptions(printer).isEmpty()) {
        std::fputs("options nobody chose are answered\n", stderr);
        return 3;
    }
    // `QCUPSSupport::setPageSet(QPrinter*, PageSet)`, which the dialogue calls for its choice of
    // odd or even pages and whose second enumerator is the odd ones. It is in Qt's library and in
    // none of its public headers, so it is found by its name.
    using SetPageSet = void (*)(QPrinter*, int);
    const auto setPageSet = reinterpret_cast<SetPageSet>(
        QLibrary(QStringLiteral(PRINT_SUPPORT_LIBRARY))
            .resolve("_ZN12QCUPSSupport10setPageSetEP8QPrinterNS_7PageSetE"));
    if (setPageSet == nullptr) {
        std::fputs("Qt's dialogue no longer sets the page set by the function known here\n", stderr);
        return 4;
    }
    setPageSet(&printer, 1);
    for (const QString& word : chosenPrintSystemOptions(printer)) {
        std::printf("%s\n", qPrintable(word));
    }
    // What the window takes from those options, and what it leaves there.
    const auto takes = [&printer](const char* when) {
        const PagesLeftToThePrintSystem left = takePagesFromPrintSystem(printer);
        std::printf("%s: set %d, pages %s, %s, keeps %s\n", when, static_cast<int>(left.set),
                    qPrintable(left.ranges.toString()), left.taken ? "taken" : "not taken",
                    qPrintable(chosenPrintSystemOptions(printer).join(QLatin1Char(' '))));
    };
    takes("odd of every page");
    takes("nothing chosen");
    // A range that starts on an even page, with the set the dialogue then asks for in place of the
    // odd pages the person chose.
    printer.setFromTo(2, 5);
    printer.setPrintRange(QPrinter::PageRange);
    setPageSet(&printer, 2);
    takes("odd of pages 2 to 5");
    // The dialogue's "Pages" field beside a choice of another tab, which stays the print system's.
    printer.setPageRanges(QPageRanges());
    printer.setPrintRange(QPrinter::AllPages);
    printer.printEngine()->setProperty(
        kPrintSystemOptions,
        QStringList{QStringLiteral("number-up"), QStringLiteral("4"), QStringLiteral("page-ranges"),
                    QStringLiteral("1,3-4")});
    takes("listed pages");
    std::printf("on a side: %d\n", static_cast<int>(pagesTheSystemPutsOnASide(printer)));
    if (const int failed = fileAfterAQueue(arguments[1])) {
        return failed;
    }
    return blankSide(arguments[2]);
}
