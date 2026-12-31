// KDE's list of files, through the library its own programs use for it (ADR 11406).
//
// It is looked for at run time and only on KDE's desktop: this program needs none of KDE's frameworks
// to build or to start, and on another desktop there is no such list to fill.

#include "recent.h"

#include <QCoreApplication>
#include <QLibrary>
#include <QUrl>

namespace quorra_qt {

namespace {

/// The program the desktop starts for a file in its list.
constexpr QLatin1String kProgram("quorra-qt");

/// `KRecentDocument`'s function called `symbol`, or null where this machine has none.
QFunctionPointer toldBy(const char* symbol)
{
    if (!qEnvironmentVariable("XDG_CURRENT_DESKTOP").split(QLatin1Char(':')).contains(QLatin1String("KDE"))) {
        return nullptr;
    }
    // `libKF6KIOCore.so.6`, the framework's one binary interface.
    return QLibrary::resolve(QStringLiteral("KF6KIOCore"), 6, symbol);
}

} // namespace

void desktopRemembers(const QString& path)
{
    // `KRecentDocument::add(const QUrl&, const QString&)`.
    using Add = void (*)(const QUrl&, const QString&);
    static const Add add = reinterpret_cast<Add>(toldBy("_ZN15KRecentDocument3addERK4QUrlRK7QString"));
    if (add != nullptr) {
        // Where no desktop entry of that name is installed, the library writes down the application's.
        QCoreApplication::setApplicationName(kProgram);
        add(QUrl::fromLocalFile(path), kProgram);
    }
}

void desktopForgets(const QString& path)
{
    // `KRecentDocument::removeFile(const QUrl&)`.
    using Remove = void (*)(const QUrl&);
    static const Remove remove = reinterpret_cast<Remove>(toldBy("_ZN15KRecentDocument10removeFileERK4QUrl"));
    if (remove != nullptr) {
        remove(QUrl::fromLocalFile(path));
    }
}

} // namespace quorra_qt
