// The two dialogues that both the window of a document and the one without put up: a list, and the choice
// of an archive file. What they say is Rust's.

#pragma once

#include <QString>

#include "viewer-qt/src/bridge.cxx.h"

class QWidget;

namespace quorra_qt {

/// The dialogue that is a list, over `over`: whether it was answered, and `list` holds with what. A chooser
/// its second button opens begins in `folder`.
bool putUpAList(QWidget& over, AList& list, const QString& folder);

/// The choice of an archive file, over `over`: whether one was made, and `choosing` holds which.
bool putUpAnArchive(QWidget& over, AnArchive& choosing);

} // namespace quorra_qt
