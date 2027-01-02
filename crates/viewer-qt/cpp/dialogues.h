// The dialogue that both the window of a document and the one without put up: a list. What it says is Rust's.

#pragma once

#include <QString>

#include "viewer-qt/src/bridge.cxx.h"

class QWidget;

namespace quorra_qt {

/// The dialogue that is a list, over `over`: whether it was answered, and `list` holds with what. A chooser
/// its second button opens begins in `folder`.
bool putUpAList(QWidget& over, AList& list, const QString& folder);

} // namespace quorra_qt
