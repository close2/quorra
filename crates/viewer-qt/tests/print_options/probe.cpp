// Chooses the odd pages as Qt's own print dialogue does, and prints what this host then reads.
// Built and run by tests/print_system_options.rs, against a stand-in for CUPS.

#include <cstdio>

#include <QtCore/QLibrary>
#include <QtGui/QGuiApplication>

#include "print_options.h"

int main(int argc, char** argv)
{
    QGuiApplication application(argc, argv);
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
    return 0;
}
