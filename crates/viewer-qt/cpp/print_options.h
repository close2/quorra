// What a person chose on the tabs Qt's own print dialogue adds for a CUPS queue.

#pragma once

#include <QtCore/QStringList>
#include <QtCore/QVariant>
#include <QtPrintSupport/QPrintEngine>
#include <QtPrintSupport/QPrinter>

/// The options Qt's print dialogue holds for the print system, names and values in turn: even or
/// odd pages, the pages a sheet, the tray.
///
/// No public accessor answers them. The print engine does, under the key Qt's own dialogue writes
/// them with, which is Qt's own and not documented (ADR 9680); an engine that keeps none answers
/// nothing. `tests/print_system_options.rs` fails where the installed Qt no longer answers it.
inline QStringList chosenPrintSystemOptions(const QPrinter& printer)
{
    constexpr auto key = static_cast<QPrintEngine::PrintEnginePropertyKey>(0xfe00);
    return printer.printEngine()->property(key).toStringList();
}
