// The list of files KDE keeps for every program (ADR 11406), told of a document only where the person
// wants their files remembered.
#pragma once

#include <QString>

namespace quorra_qt {

/// Puts the document at `path` in the desktop's list, where this desktop is KDE's.
void desktopRemembers(const QString& path);

/// Takes it out again.
void desktopForgets(const QString& path);

} // namespace quorra_qt
