// quorra.h's numbers: every `#define QUORRA_…`, in the header's order and under its names. A number
// with a `u` suffix there is a `uint` here and one without is an `int`, which is the type of the
// argument or the result each is compared with.

namespace Quorra.Interop;

internal static partial class Native
{
    internal const uint QUORRA_ABI_VERSION = 3;

    internal const uint QUORRA_EVENT_KIND_COUNT = 40;

    internal const int QUORRA_OK = 0;
    internal const int QUORRA_NULL_ARGUMENT = 1;
    internal const int QUORRA_OUT_OF_RANGE = 2;
    internal const int QUORRA_WRONG_KIND = 3;
    internal const int QUORRA_BUFFER_TOO_SMALL = 4;
    internal const int QUORRA_NO_ANSWER = 5;
    internal const int QUORRA_NOT_UTF8 = 6;
    internal const int QUORRA_RENDER_REFUSED = 7;
    internal const int QUORRA_NUMBER_OUT_OF_RANGE = 8;
    internal const int QUORRA_UNREADABLE = 9;
    internal const int QUORRA_NO_WORKER = 10;
    internal const int QUORRA_NOT_YET = 11;
    internal const int QUORRA_WORKER_ENDED = 12;
    internal const int QUORRA_NOT_THE_DOCUMENT = 13;

    internal const uint QUORRA_EVENT_OPENED = 0;
    internal const uint QUORRA_EVENT_OPEN_FAILED = 1;
    internal const uint QUORRA_EVENT_PASSWORD_REQUIRED = 2;
    internal const uint QUORRA_EVENT_CLOSED = 3;
    internal const uint QUORRA_EVENT_PAGE_CHANGED = 4;
    internal const uint QUORRA_EVENT_NEEDS_RENDER = 5;
    internal const uint QUORRA_EVENT_DAMAGE = 6;
    internal const uint QUORRA_EVENT_OPEN_URI = 7;
    internal const uint QUORRA_EVENT_NEEDS_FILE = 8;
    internal const uint QUORRA_EVENT_TRANSITION = 9;
    internal const uint QUORRA_EVENT_DIRTY = 10;
    internal const uint QUORRA_EVENT_SAVED = 11;
    internal const uint QUORRA_EVENT_EXTRACTED = 12;
    internal const uint QUORRA_EVENT_REFUSED = 13;
    internal const uint QUORRA_EVENT_REPORTED = 14;

    internal const uint QUORRA_EVENT_SEARCHED = 15;

    internal const uint QUORRA_EVENT_ASKING = 16;
    internal const uint QUORRA_EVENT_WARNED = 17;
    internal const uint QUORRA_EVENT_ATTACHMENTS_CHANGED = 18;

    internal const uint QUORRA_EVENT_SUBMIT = 19;

    internal const uint QUORRA_EVENT_COPIED = 20;

    internal const uint QUORRA_EVENT_PRINTING = 21;

    internal const uint QUORRA_EVENT_ASKING_TO_RUN_SCRIPTS = 22;

    internal const uint QUORRA_EVENT_SCRIPT_ASKING = 23;

    internal const uint QUORRA_EVENT_SCRIPT_QUESTION_WITHDRAWN = 24;

    internal const uint QUORRA_EVENT_BEEP = 25;

    internal const uint QUORRA_EVENT_SIGNATURE_POLICIES_PUBLISHED = 26;

    internal const uint QUORRA_EVENT_CONSOLE = 27;

    internal const uint QUORRA_EVENT_MEDIA = 28;

    internal const uint QUORRA_EVENT_ARCHIVING = 29;
    internal const uint QUORRA_EVENT_LIST_OPENS = 30;
    internal const uint QUORRA_EVENT_RECIPIENT_REQUIRED = 31;
    internal const uint QUORRA_EVENT_OPERATE_MEDIA = 32;
    internal const uint QUORRA_EVENT_POSTER = 33;
    internal const uint QUORRA_EVENT_FRESH_COPY_OFFERED = 34;
    internal const uint QUORRA_EVENT_FRESH_COPY = 35;
    internal const uint QUORRA_EVENT_LAYERS_CHANGED = 36;
    internal const uint QUORRA_EVENT_APPENDED = 37;
    internal const uint QUORRA_EVENT_PASSED_NO_EDIT = 38;
    internal const uint QUORRA_EVENT_PAGES_REARRANGED = 39;

    internal const uint QUORRA_POINTER_MOVED = 0;
    internal const uint QUORRA_POINTER_PRESSED = 1;
    internal const uint QUORRA_POINTER_DRAGGED = 2;
    internal const uint QUORRA_POINTER_RELEASED = 3;

    internal const uint QUORRA_SELECT_ALL = 0;
    internal const uint QUORRA_SELECT_NONE = 1;

    internal const uint QUORRA_FOCUS_NEXT = 0;
    internal const uint QUORRA_FOCUS_PREVIOUS = 1;
    internal const uint QUORRA_FOCUS_NONE = 2;

    internal const uint QUORRA_RESTRICT_ON = 0;
    internal const uint QUORRA_RESTRICT_OFF = 1;

    internal const uint QUORRA_RESTRICT_ASK = 2;
    internal const uint QUORRA_RESTRICT_WARN = 3;

    internal const uint QUORRA_RESTRICT_INHERIT = 4;

    internal const uint QUORRA_RESTRICTED_COPY = 0;
    internal const uint QUORRA_RESTRICTED_ANNOTATE = 1;
    internal const uint QUORRA_RESTRICTED_FILL = 2;
    internal const uint QUORRA_RESTRICTED_PRINT = 3;
    internal const uint QUORRA_RESTRICTED_MODIFY = 4;
    internal const uint QUORRA_RESTRICTED_ASSEMBLE = 5;

    internal const uint QUORRA_RESTRICTED_PROCESS = 6;

    internal const uint QUORRA_RESTRICTED_PRINT_QUALITY = 7;

    internal const uint QUORRA_RESTRICTED_MEDIA = 8;

    internal const uint QUORRA_RESTRICTED_SAVE = 9;

    internal const uint QUORRA_RESTRICTED_ENFORCE = 10;

    internal const uint QUORRA_RESTRICTED_READ_ONLY = 11;

    internal const uint QUORRA_RESTRICTED_LOCKED_LAYER = 12;
    internal const uint QUORRA_RESTRICTED_CERTIFIED = 13;

    internal const uint QUORRA_ACCEPT_REVOCATION_MUST_BE_GOOD = 0;
    internal const uint QUORRA_ACCEPT_UNKNOWN_REVOCATION = 1;

    internal const uint QUORRA_ATTACH_DOCUMENT = 0;
    internal const uint QUORRA_ATTACH_PAGE = 1;

    internal const uint QUORRA_LAYOUT_SINGLE_PAGE = 0;
    internal const uint QUORRA_LAYOUT_ONE_COLUMN = 1;
    internal const uint QUORRA_LAYOUT_TWO_COLUMN_LEFT = 2;
    internal const uint QUORRA_LAYOUT_TWO_COLUMN_RIGHT = 3;
    internal const uint QUORRA_LAYOUT_TWO_PAGE_LEFT = 4;
    internal const uint QUORRA_LAYOUT_TWO_PAGE_RIGHT = 5;

    internal const uint QUORRA_ORDER_LOGICAL = 0;
    internal const uint QUORRA_ORDER_PAGE_CONTENT = 1;

    internal const uint QUORRA_PRESENT_OFF = 0;
    internal const uint QUORRA_PRESENT_ON = 1;

    internal const uint QUORRA_DELEGATE_DRAWN = 0;
    internal const uint QUORRA_DELEGATE_DELEGATED = 1;

    internal const uint QUORRA_MARKUP_HIGHLIGHT = 0;
    internal const uint QUORRA_MARKUP_UNDERLINE = 1;
    internal const uint QUORRA_MARKUP_STRIKE_OUT = 2;
    internal const uint QUORRA_MARKUP_SQUIGGLY = 3;

    internal const uint QUORRA_PURPOSE_IMPORT_DATA = 0;
    internal const uint QUORRA_PURPOSE_TARGET_ROOT = 1;
    internal const uint QUORRA_PURPOSE_REMOTE_DOCUMENT = 2;
    internal const uint QUORRA_PURPOSE_NAMED_PAGE = 3;
    internal const uint QUORRA_PURPOSE_THREAD_DOCUMENT = 4;
    internal const uint QUORRA_PURPOSE_LAUNCH_DOCUMENT = 5;

    internal const uint QUORRA_OVERSIZE_REFUSED = 0;
    internal const uint QUORRA_OVERSIZE_LISTED = 1;

    internal const uint QUORRA_ANSWERED_SUBMISSION = 0;
    internal const uint QUORRA_ANSWERED_IMPORT = 1;

    internal const uint QUORRA_DATA_FDF = 0;
    internal const uint QUORRA_DATA_XFDF = 1;
    internal const uint QUORRA_DATA_OTHER = 2;

    internal const uint QUORRA_METHOD_GET = 0;
    internal const uint QUORRA_METHOD_POST = 1;

    internal const uint QUORRA_SCRIPTS_OFF = 0;
    internal const uint QUORRA_SCRIPTS_ASK = 1;
    internal const uint QUORRA_SCRIPTS_WARN = 2;
    internal const uint QUORRA_SCRIPTS_ON = 3;

    internal const uint QUORRA_SCRIPT_QUESTION_ALERT = 0;
    internal const uint QUORRA_SCRIPT_QUESTION_RESPONSE = 1;

    internal const uint QUORRA_SCRIPT_TEXT_MESSAGE = 0;
    internal const uint QUORRA_SCRIPT_TEXT_TITLE = 1;
    internal const uint QUORRA_SCRIPT_TEXT_DEFAULT = 2;
    internal const uint QUORRA_SCRIPT_TEXT_LABEL = 3;

    internal const uint QUORRA_ALERT_ICON_ERROR = 0;
    internal const uint QUORRA_ALERT_ICON_WARNING = 1;
    internal const uint QUORRA_ALERT_ICON_QUESTION = 2;
    internal const uint QUORRA_ALERT_ICON_STATUS = 3;
    internal const uint QUORRA_ALERT_BUTTONS_OK = 0;
    internal const uint QUORRA_ALERT_BUTTONS_OK_CANCEL = 1;
    internal const uint QUORRA_ALERT_BUTTONS_YES_NO = 2;
    internal const uint QUORRA_ALERT_BUTTONS_YES_NO_CANCEL = 3;

    internal const uint QUORRA_ALERT_BUTTON_OK = 1;
    internal const uint QUORRA_ALERT_BUTTON_CANCEL = 2;
    internal const uint QUORRA_ALERT_BUTTON_NO = 3;
    internal const uint QUORRA_ALERT_BUTTON_YES = 4;

    internal const uint QUORRA_SCRIPT_ANSWER_PRESSED = 0;
    internal const uint QUORRA_SCRIPT_ANSWER_TYPED = 1;
    internal const uint QUORRA_SCRIPT_ANSWER_UNANSWERABLE = 2;

    internal const uint QUORRA_KEY_A = 0;
    internal const uint QUORRA_KEY_C = 1;
    internal const uint QUORRA_KEY_F = 2;
    internal const uint QUORRA_KEY_H = 3;
    internal const uint QUORRA_KEY_K = 4;
    internal const uint QUORRA_KEY_L = 5;
    internal const uint QUORRA_KEY_M = 6;
    internal const uint QUORRA_KEY_O = 7;
    internal const uint QUORRA_KEY_P = 8;
    internal const uint QUORRA_KEY_R = 9;
    internal const uint QUORRA_KEY_S = 10;
    internal const uint QUORRA_KEY_T = 11;
    internal const uint QUORRA_KEY_W = 12;
    internal const uint QUORRA_KEY_Y = 13;
    internal const uint QUORRA_KEY_Z = 14;
    internal const uint QUORRA_KEY_ZERO = 15;
    internal const uint QUORRA_KEY_PLUS = 16;
    internal const uint QUORRA_KEY_MINUS = 17;
    internal const uint QUORRA_KEY_EQUALS = 18;
    internal const uint QUORRA_KEY_SLASH = 19;
    internal const uint QUORRA_KEY_QUESTION = 20;
    internal const uint QUORRA_KEY_ESCAPE = 21;
    internal const uint QUORRA_KEY_TAB = 22;
    internal const uint QUORRA_KEY_SPACE = 23;
    internal const uint QUORRA_KEY_ENTER = 24;
    internal const uint QUORRA_KEY_HOME = 25;
    internal const uint QUORRA_KEY_END = 26;
    internal const uint QUORRA_KEY_LEFT = 27;
    internal const uint QUORRA_KEY_RIGHT = 28;
    internal const uint QUORRA_KEY_UP = 29;
    internal const uint QUORRA_KEY_DOWN = 30;
    internal const uint QUORRA_KEY_PAGE_UP = 31;
    internal const uint QUORRA_KEY_PAGE_DOWN = 32;
    internal const uint QUORRA_KEY_B = 33;
    internal const uint QUORRA_KEY_E = 34;
    internal const uint QUORRA_KEY_DELETE = 35;
    internal const uint QUORRA_KEY_D = 36;
    internal const uint QUORRA_KEY_G = 37;
    internal const uint QUORRA_KEY_U = 38;
    internal const uint QUORRA_KEY_ONE = 39;
    internal const uint QUORRA_KEY_TWO = 40;
    internal const uint QUORRA_KEY_NINE = 41;
    internal const uint QUORRA_KEY_COMMA = 42;
    internal const uint QUORRA_KEY_F3 = 43;
    internal const uint QUORRA_KEY_F4 = 44;
    internal const uint QUORRA_KEY_F5 = 45;
    internal const uint QUORRA_KEY_F7 = 46;
    internal const uint QUORRA_KEY_F9 = 47;
    internal const uint QUORRA_KEY_Q = 48;
    internal const uint QUORRA_KEY_N = 49;
    internal const uint QUORRA_KEY_J = 50;
    internal const uint QUORRA_KEY_V = 51;
    internal const uint QUORRA_KEY_COUNT = 52;

    internal const uint QUORRA_ACT_NOTHING = 0;
    internal const uint QUORRA_ACT_SAY = 1;
    internal const uint QUORRA_ACT_SCROLL_BY = 2;
    internal const uint QUORRA_ACT_COPY = 3;
    internal const uint QUORRA_ACT_FIND = 4;
    internal const uint QUORRA_ACT_PANEL = 5;
    internal const uint QUORRA_ACT_RESTRICTIONS = 6;
    internal const uint QUORRA_ACT_NOTICES = 7;
    internal const uint QUORRA_ACT_PRESENT = 8;
    internal const uint QUORRA_ACT_PRINT = 9;
    internal const uint QUORRA_ACT_ARCHIVE = 10;
    internal const uint QUORRA_ACT_CHOOSE_ARCHIVE = 11;
    internal const uint QUORRA_ACT_LEAVE_FULL_SCREEN = 12;
    internal const uint QUORRA_ACT_NEXT_LAYOUT = 13;
    internal const uint QUORRA_ACT_FIT_CONTROLS = 14;
    internal const uint QUORRA_ACT_FREE_TEXT = 15;
    internal const uint QUORRA_ACT_MEASURE = 16;
    internal const uint QUORRA_ACT_ABORT_DRAWING = 17;
    internal const uint QUORRA_ACT_NEXT_DOCUMENT = 18;
    internal const uint QUORRA_ACT_CLOSE_DOCUMENT = 19;
    internal const uint QUORRA_ACT_OPEN_DOCUMENT = 20;
    internal const uint QUORRA_ACT_SEPARATIONS = 21;
    internal const uint QUORRA_ACT_GUIDELINES = 22;
    internal const uint QUORRA_ACT_TRUSTED_LISTS = 23;
    internal const uint QUORRA_ACT_SIGNED_REVISION = 24;
    internal const uint QUORRA_ACT_PREFERENCES = 25;
    internal const uint QUORRA_ACT_FETCH_REVOCATION = 26;
    internal const uint QUORRA_ACT_SAVE_REVOCATION = 27;
    internal const uint QUORRA_ACT_STOP_ARCHIVE = 28;
    internal const uint QUORRA_ACT_ARRANGE = 29;
    internal const uint QUORRA_ACT_DELETE_HELD = 30;
    internal const uint QUORRA_ACT_ATTACH_TO_DOCUMENT = 31;
    internal const uint QUORRA_ACT_ATTACH_TO_PAGE = 32;
    internal const uint QUORRA_ACT_DETACH = 33;
    internal const uint QUORRA_ACT_FIND_NEXT = 34;
    internal const uint QUORRA_ACT_FIND_PREVIOUS = 35;
    internal const uint QUORRA_ACT_SHOW_PANEL = 36;
    internal const uint QUORRA_ACT_LAYOUT = 37;
    internal const uint QUORRA_ACT_FIND_COMMAND = 38;
    internal const uint QUORRA_ACT_SAVE_COPY = 39;
    internal const uint QUORRA_ACT_SAID = 40;
    internal const uint QUORRA_ACT_GO_TO_PAGE = 41;
    internal const uint QUORRA_ACT_SHOW_CHANGES = 42;
    internal const uint QUORRA_ACT_CLEAN_COPY = 43;
    internal const uint QUORRA_ACT_EARLIER_STATES = 44;
    internal const uint QUORRA_ACT_LOCKED_COPY = 45;
    internal const uint QUORRA_ACT_UNLOCKED_COPY = 46;
    internal const uint QUORRA_ACT_OPEN_RECENT = 47;
    internal const uint QUORRA_ACT_COPY_FOR_PEOPLE = 49;
    internal const uint QUORRA_ACT_MAKE_SMALLER = 50;
    internal const uint QUORRA_ACT_NEXT_ERRAND = 48;
    internal const uint QUORRA_ACT_PAGE_RANGE = 51;
    internal const uint QUORRA_ACT_COUNT = 52;

    internal const uint QUORRA_MENU_HEADING = 0;
    internal const uint QUORRA_MENU_LABEL = 1;
    internal const uint QUORRA_MENU_TIP = 2;
    internal const uint QUORRA_MENU_SUBMENU = 3;
    internal const uint QUORRA_MENU_SUBMENU_TIP = 4;
    internal const uint QUORRA_MENU_CHORD = 5;
    internal const uint QUORRA_MENU_PICTURE = 6;
    internal const uint QUORRA_MENU_LARGE_PICTURE = 7;
    internal const uint QUORRA_MENU_LINES = 8;
    internal const uint QUORRA_MENU_SUBMENU_PICTURE = 9;
    internal const uint QUORRA_MENU_SUBMENU_LARGE_PICTURE = 10;
    internal const uint QUORRA_MENU_SUBMENU_LINES = 11;
    internal const uint QUORRA_MENU_LINE = 1;
    internal const uint QUORRA_MENU_SWITCH = 2;
    internal const uint QUORRA_MENU_WORDS = 4;
    internal const uint QUORRA_MENU_TOOL = 8;
    internal const uint QUORRA_MENU_HOLDS = 16;
    internal const uint QUORRA_MENU_STEPS = 32;
    internal const uint QUORRA_MENU_DIMMED = 1;
    internal const uint QUORRA_MENU_TICKED = 2;
    internal const uint QUORRA_MENU_LIT = 4;
    internal const uint QUORRA_TOOLS_ROW = 0;
    internal const uint QUORRA_TOOLS_BAR = 1;
    internal const uint QUORRA_TOOLS_BEHIND = 2;
    internal const uint QUORRA_TOOLS_FOOT = 3;
    internal const uint QUORRA_PLACE_COMMAND = 0;
    internal const uint QUORRA_PLACE_MENU = 1;
    internal const uint QUORRA_PLACE_PAGE = 2;
    internal const uint QUORRA_PLACE_SIZE = 3;
    internal const uint QUORRA_PLACE_TASK = 4;
    internal const uint QUORRA_PLACE_HAND = 5;
    internal const uint QUORRA_PLACE_LINE = 6;
    internal const uint QUORRA_PLACE_SPACE = 7;
    internal const uint QUORRA_PLACE_FILE = 8;
    internal const uint QUORRA_PLACE_TABS = 9;
    internal const uint QUORRA_PLACE_SEARCH = 10;
    internal const uint QUORRA_TOOLS_TEXT_PAGE_TIP = 0;
    internal const uint QUORRA_TOOLS_TEXT_SIZE_TIP = 1;
    internal const uint QUORRA_TOOLS_TEXT_TASK_TIP = 2;
    internal const uint QUORRA_TOOLS_TEXT_TASK_NAME = 3;
    internal const uint QUORRA_TOOLS_TEXT_TASK_MEANS = 4;
    internal const uint QUORRA_TOOLS_TEXT_SIZE_NAME = 5;
    internal const uint QUORRA_FIELD_PAGE = 0;
    internal const uint QUORRA_FIELD_OF = 1;
    internal const uint QUORRA_FIELD_SIZE = 2;
    internal const uint QUORRA_FIELD_REFUSED = 3;
    internal const uint QUORRA_RIBBON_LINE = 0;
    internal const uint QUORRA_RIBBON_FILE = 1;
    internal const uint QUORRA_RIBBON_LARGE = 2;
    internal const uint QUORRA_RIBBON_SMALL = 3;
    internal const uint QUORRA_RIBBON_BEHIND = 4;
    internal const uint QUORRA_RIBBON_WHOLE = 5;
    internal const uint QUORRA_RIBBON_TEXT_TAB_NAME = 0;
    internal const uint QUORRA_RIBBON_TEXT_TAB_MEANS = 1;
    internal const uint QUORRA_RIBBON_TEXT_TAB_LETTERS = 2;
    internal const uint QUORRA_RIBBON_TEXT_GROUP_NAME = 3;
    internal const uint QUORRA_RIBBON_TEXT_GROUP_LINES = 4;
    internal const uint QUORRA_RIBBON_TEXT_FILE_NAME = 5;
    internal const uint QUORRA_RIBBON_TEXT_FILE_MEANS = 6;
    internal const uint QUORRA_RIBBON_TEXT_FILE_LETTERS = 7;
    internal const uint QUORRA_SHAPE_LARGE = 0;
    internal const uint QUORRA_SHAPE_SMALL = 1;
    internal const uint QUORRA_SHAPE_ONE = 2;
    internal const uint QUORRA_SHAPE_MORE = 3;
    internal const uint QUORRA_REACH_COMMAND = 0;
    internal const uint QUORRA_REACH_MENU = 1;
    internal const uint QUORRA_REACH_GROUP = 2;
    internal const uint QUORRA_STEP_PRESS_TAB = 0;
    internal const uint QUORRA_STEP_REACH_TAB = 1;
    internal const uint QUORRA_STEP_FOLD = 2;
    internal const uint QUORRA_STEP_PUT_AWAY = 3;
    internal const uint QUORRA_STEP_BEGIN = 4;
    internal const uint QUORRA_COMMANDS_BENEATH = 0;
    internal const uint QUORRA_COMMANDS_NOTHING = 1;
    internal const uint QUORRA_COMMANDS_PROMPT = 2;
    internal const uint QUORRA_COMMANDS_KEYS = 3;
    internal const uint QUORRA_ASKED_AT_POINT = 0;
    internal const uint QUORRA_ASKED_WITH_THE_KEYBOARD = 1;
    internal const uint QUORRA_ASKED_AT_TAB = 2;
    internal const uint QUORRA_ASKED_IN_A_FIELD = 3;
    internal const uint QUORRA_ASKED_IN_THE_PAGES = 4;

    internal const uint QUORRA_CONTROL_ENTRY = 0;
    internal const uint QUORRA_CONTROL_CHECK = 1;
    internal const uint QUORRA_CONTROL_RADIO = 2;
    internal const uint QUORRA_CONTROL_PUSH = 3;
    internal const uint QUORRA_CONTROL_COMBO = 4;
    internal const uint QUORRA_CONTROL_LIST = 5;
    internal const uint QUORRA_CONTROL_SIGNATURE = 6;
    internal const uint QUORRA_CONTROL_UNSTATED = 7;
    internal const uint QUORRA_CONTROL_KIND_COUNT = 8;

    internal const uint QUORRA_ROW_ACTIVATE = 0;
    internal const uint QUORRA_ROW_TOGGLE = 1;
    internal const uint QUORRA_ROW_EXTRACT = 2;
    internal const uint QUORRA_ROW_INERT = 3;
    internal const uint QUORRA_ROW_SHOW_CHANGE = 4;
    internal const uint QUORRA_ROW_BACK_TO = 5;
    internal const uint QUORRA_ROW_TAKE_OUT = 6;
    internal const uint QUORRA_ROW_COPY_CHANGES = 7;
    internal const uint QUORRA_ROW_TYPE = 8;
    internal const uint QUORRA_ROW_SAY = 9;
    internal const uint QUORRA_ROW_SAVE_KNOWN = 10;
    internal const uint QUORRA_ROW_KIND_COUNT = 11;

    internal const uint QUORRA_TEXT_QUALIFIED = 0;
    internal const uint QUORRA_TEXT_SHOWN = 1;
    internal const uint QUORRA_TEXT_PARTIAL = 2;
    internal const uint QUORRA_TEXT_LABEL = 3;
    internal const uint QUORRA_TEXT_EXPORT = 4;

    internal const uint QUORRA_PAGE_MODE_USE_NONE = 0;
    internal const uint QUORRA_PAGE_MODE_USE_OUTLINES = 1;
    internal const uint QUORRA_PAGE_MODE_USE_THUMBS = 2;
    internal const uint QUORRA_PAGE_MODE_FULL_SCREEN = 3;
    internal const uint QUORRA_PAGE_MODE_USE_OC = 4;
    internal const uint QUORRA_PAGE_MODE_USE_ATTACHMENTS = 5;
    internal const uint QUORRA_PAGE_MODE_COUNT = 6;

    internal const uint QUORRA_PREF_HIDE_TOOLBAR = 0;
    internal const uint QUORRA_PREF_HIDE_MENUBAR = 1;
    internal const uint QUORRA_PREF_HIDE_WINDOW_UI = 2;
    internal const uint QUORRA_PREF_FIT_WINDOW = 3;
    internal const uint QUORRA_PREF_CENTER_WINDOW = 4;
    internal const uint QUORRA_PREF_DISPLAY_DOC_TITLE = 5;
    internal const uint QUORRA_PREF_NON_FULL_SCREEN_PAGE_MODE = 6;
    internal const uint QUORRA_PREF_DIRECTION = 7;
    internal const uint QUORRA_PREF_VIEW_AREA = 8;
    internal const uint QUORRA_PREF_VIEW_CLIP = 9;
    internal const uint QUORRA_PREF_PRINT_AREA = 10;
    internal const uint QUORRA_PREF_PRINT_CLIP = 11;
    internal const uint QUORRA_PREF_PRINT_SCALING = 12;
    internal const uint QUORRA_PREF_DUPLEX = 13;
    internal const uint QUORRA_PREF_PICK_TRAY_BY_PDF_SIZE = 14;
    internal const uint QUORRA_PREF_NUM_COPIES = 15;
    internal const uint QUORRA_PREF_ENFORCE_PRINT_SCALING = 16;
    internal const uint QUORRA_PREF_PRINT_PAGE_RANGE = 17;
    internal const uint QUORRA_PREF_KEY_COUNT = 18;

    internal const uint QUORRA_DIRECTION_L2R = 0;
    internal const uint QUORRA_DIRECTION_R2L = 1;

    internal const uint QUORRA_BOUNDARY_MEDIA = 0;
    internal const uint QUORRA_BOUNDARY_CROP = 1;
    internal const uint QUORRA_BOUNDARY_BLEED = 2;
    internal const uint QUORRA_BOUNDARY_TRIM = 3;
    internal const uint QUORRA_BOUNDARY_ART = 4;

    internal const uint QUORRA_PRINT_SCALING_APP_DEFAULT = 0;
    internal const uint QUORRA_PRINT_SCALING_NONE = 1;
    internal const uint QUORRA_DUPLEX_SIMPLEX = 0;
    internal const uint QUORRA_DUPLEX_FLIP_SHORT_EDGE = 1;
    internal const uint QUORRA_DUPLEX_FLIP_LONG_EDGE = 2;
    internal const uint QUORRA_DUPLEX_INHERIT = 3;

    internal const uint QUORRA_SHORTFALL_EMPTY_MAPPING = 0;
    internal const uint QUORRA_SHORTFALL_INCOMPLETE_TO_UNICODE = 1;
    internal const uint QUORRA_SHORTFALL_UNLISTED_NAME = 2;
    internal const uint QUORRA_SHORTFALL_UNNAMED_CID = 3;
    internal const uint QUORRA_SHORTFALL_UNADDRESSABLE_CID = 4;
    internal const uint QUORRA_SHORTFALL_UNNAMED_GLYPH = 5;
    internal const uint QUORRA_SHORTFALL_UNNAMED_TOTAL = 6;
    internal const uint QUORRA_SHORTFALL_WITHOUT_A_GLYPH = 7;
    internal const uint QUORRA_SHORTFALL_BLANK_GLYPH = 8;
    internal const uint QUORRA_SHORTFALL_UPRIGHT_VERTICAL_FORM = 9;

    internal const uint QUORRA_SHORTFALL_KIND_COUNT = 10;

    internal const uint QUORRA_THUMBNAIL_COLOUR_SPACE_UNPERMITTED = 1;
    internal const uint QUORRA_THUMBNAIL_SUBTYPE_UNPERMITTED = 2;

    internal const uint QUORRA_NOTE_TITLE = 0;
    internal const uint QUORRA_NOTE_CONTENTS = 1;
    internal const uint QUORRA_NOTE_MODIFIED = 2;

    internal const uint QUORRA_RICH_ALIGN_NONE = 0;
    internal const uint QUORRA_RICH_ALIGN_LEFT = 1;
    internal const uint QUORRA_RICH_ALIGN_CENTRE = 2;
    internal const uint QUORRA_RICH_ALIGN_RIGHT = 3;
    internal const uint QUORRA_RICH_ALIGN_JUSTIFY = 4;

    internal const uint QUORRA_RICH_TAB_LEFT = 0;
    internal const uint QUORRA_RICH_TAB_CENTRE = 1;
    internal const uint QUORRA_RICH_TAB_RIGHT = 2;
    internal const uint QUORRA_RICH_TAB_DECIMAL = 3;
    internal const uint QUORRA_RICH_TAB_AFTER = 4;
    internal const uint QUORRA_RICH_TAB_BEFORE = 5;

    internal const uint QUORRA_RICH_LEADER_NONE = 0;
    internal const uint QUORRA_RICH_LEADER_DOTS = 1;
    internal const uint QUORRA_RICH_LEADER_RULE = 2;
    internal const uint QUORRA_RICH_LEADER_CONTENT = 3;

    internal const uint QUORRA_RICH_RULE_SOLID = 0;
    internal const uint QUORRA_RICH_RULE_DASHED = 1;
    internal const uint QUORRA_RICH_RULE_DOTTED = 2;

    internal const uint QUORRA_ELEMENT_ROLE = 0;
    internal const uint QUORRA_ELEMENT_NAME = 1;
    internal const uint QUORRA_ELEMENT_LANGUAGE = 2;

    internal const uint QUORRA_BOX_STATED = 0;
    internal const uint QUORRA_BOX_DRAWN = 1;

    internal const uint QUORRA_SCOPE_ROW = 0;
    internal const uint QUORRA_SCOPE_COLUMN = 1;
    internal const uint QUORRA_SCOPE_BOTH = 2;

    internal const uint QUORRA_DECORATION_NONE = 0;
    internal const uint QUORRA_DECORATION_UNDERLINE = 1;
    internal const uint QUORRA_DECORATION_OVERLINE = 2;
    internal const uint QUORRA_DECORATION_LINE_THROUGH = 3;

    internal const uint QUORRA_POSITION_NORMAL = 0;
    internal const uint QUORRA_POSITION_SUPERSCRIPT = 1;
    internal const uint QUORRA_POSITION_SUBSCRIPT = 2;

    internal const uint QUORRA_ALIGNMENT_NONE = 0;
    internal const uint QUORRA_ALIGNMENT_LEFT = 1;
    internal const uint QUORRA_ALIGNMENT_RIGHT = 2;
    internal const uint QUORRA_ALIGNMENT_CENTER = 3;
    internal const uint QUORRA_ALIGNMENT_JUSTIFY = 4;

    internal const uint QUORRA_STRUCTURE_CUT_DEPTH = 1;
    internal const uint QUORRA_STRUCTURE_CUT_NODES = 2;
    internal const uint QUORRA_STRUCTURE_CUT_CHILDREN = 4;
    internal const uint QUORRA_STRUCTURE_CUT_PAGE_ROUTE = 8;
    internal const uint QUORRA_STRUCTURE_CUT_RECOVERED = 16;
    internal const uint QUORRA_STRUCTURE_CUT_OPTIONS = 32;
    internal const uint QUORRA_STRUCTURE_CUT_TABLE_ROWS = 64;
    internal const uint QUORRA_STRUCTURE_CUT_FIELD_TEXT = 128;
    internal const uint QUORRA_STRUCTURE_CUT_CELL_HEADERS = 256;
    internal const uint QUORRA_STRUCTURE_CUT_STATED_TEXT = 512;

    internal const int QUORRA_DRAWN_NONE = 0;
    internal const int QUORRA_DRAWN_PAGE_CONTENT = 1;
    internal const int QUORRA_DRAWN_ARTICLE_THREADS = 2;

    internal const uint QUORRA_COLLECTION_DETAILS = 0;
    internal const uint QUORRA_COLLECTION_TILE = 1;
    internal const uint QUORRA_COLLECTION_HIDDEN = 2;
    internal const uint QUORRA_COLLECTION_NAVIGATOR = 3;

    internal const uint QUORRA_INITIAL_CONTAINER = 0;
    internal const uint QUORRA_INITIAL_EMBEDDED = 1;
    internal const uint QUORRA_INITIAL_FIRST_FILE = 2;
    internal const uint QUORRA_INITIAL_EMPTY = 3;

    internal const uint QUORRA_COLLECTION_FIELD_TEXT = 0;
    internal const uint QUORRA_COLLECTION_FIELD_DATE = 1;
    internal const uint QUORRA_COLLECTION_FIELD_NUMBER = 2;
    internal const uint QUORRA_COLLECTION_FIELD_FILE_NAME = 3;
    internal const uint QUORRA_COLLECTION_FIELD_DESCRIPTION = 4;
    internal const uint QUORRA_COLLECTION_FIELD_MODIFICATION_DATE = 5;
    internal const uint QUORRA_COLLECTION_FIELD_CREATION_DATE = 6;
    internal const uint QUORRA_COLLECTION_FIELD_SIZE = 7;
    internal const uint QUORRA_COLLECTION_FIELD_COMPRESSED_SIZE = 8;
    internal const uint QUORRA_COLLECTION_FIELD_OTHER = 9;

    internal const uint QUORRA_COLUMN_NAME = 0;
    internal const uint QUORRA_COLUMN_KEY = 1;
    internal const uint QUORRA_COLUMN_SUBTYPE = 2;
    internal const uint QUORRA_COLUMN_VISIBLE = 1;
    internal const uint QUORRA_COLUMN_EDITABLE = 2;

    internal const uint QUORRA_NAVIGATOR_DETAILS = 0;
    internal const uint QUORRA_NAVIGATOR_TILE = 1;
    internal const uint QUORRA_NAVIGATOR_HIDDEN = 2;
    internal const uint QUORRA_NAVIGATOR_FILM_STRIP = 3;
    internal const uint QUORRA_NAVIGATOR_FREE_FORM = 4;
    internal const uint QUORRA_NAVIGATOR_LINEAR = 5;
    internal const uint QUORRA_NAVIGATOR_TREE = 6;
    internal const uint QUORRA_NAVIGATOR_CUSTOM = 7;

    internal const uint QUORRA_FOLDER_NAME = 0;
    internal const uint QUORRA_FOLDER_DESCRIPTION = 1;

    internal const uint QUORRA_FIELD_READ_ONLY = 1;
    internal const uint QUORRA_FIELD_REQUIRED = 2;
    internal const uint QUORRA_FIELD_NO_EXPORT = 4;
    internal const uint QUORRA_FIELD_MULTILINE = 8;
    internal const uint QUORRA_FIELD_PASSWORD = 16;
    internal const uint QUORRA_FIELD_FILE_SELECT = 32;
    internal const uint QUORRA_FIELD_DO_NOT_SPELL_CHECK = 64;
    internal const uint QUORRA_FIELD_DO_NOT_SCROLL = 128;
    internal const uint QUORRA_FIELD_COMB = 256;
    internal const uint QUORRA_FIELD_RICH_TEXT = 512;
    internal const uint QUORRA_FIELD_NO_TOGGLE_TO_OFF = 1024;
    internal const uint QUORRA_FIELD_RADIOS_IN_UNISON = 2048;
    internal const uint QUORRA_FIELD_ON = 4096;
    internal const uint QUORRA_FIELD_EDITABLE = 8192;
    internal const uint QUORRA_FIELD_MULTI_SELECT = 16384;
    internal const uint QUORRA_FIELD_COMMIT_ON_SEL = 32768;
    internal const uint QUORRA_FIELD_OBSCURED = 65536;
    internal const uint QUORRA_FIELD_MAX_LEN = 131072;
    internal const uint QUORRA_FIELD_CHANGE_WAITS = 262144;

    internal const uint QUORRA_DIMENSION_HORIZONTAL = 0;
    internal const uint QUORRA_DIMENSION_VERTICAL = 1;
    internal const uint QUORRA_MOTION_INWARD = 0;
    internal const uint QUORRA_MOTION_OUTWARD = 1;

    internal const uint QUORRA_PAGE_INDEX = 0;
    internal const uint QUORRA_PAGE_FIRST = 1;
    internal const uint QUORRA_PAGE_LAST = 2;
    internal const uint QUORRA_PAGE_NEXT = 3;
    internal const uint QUORRA_PAGE_PREVIOUS = 4;
    internal const uint QUORRA_PAGE_RELATIVE = 5;

    internal const uint QUORRA_ZOOM_FIT_PAGE = 0;
    internal const uint QUORRA_ZOOM_FIT_WIDTH = 1;
    internal const uint QUORRA_ZOOM_FIT_HEIGHT = 2;
    internal const uint QUORRA_ZOOM_SCALE = 3;
    internal const uint QUORRA_ZOOM_IN = 4;
    internal const uint QUORRA_ZOOM_OUT = 5;

    internal const uint QUORRA_FORMAT_RGBA8 = 0;

    internal const uint QUORRA_MEASURE_SENTENCE = 0;
    internal const uint QUORRA_MEASURE_VIEWPORT = 1;
    internal const uint QUORRA_MEASURE_RATIO = 2;
    internal const uint QUORRA_MEASURE_LENGTH = 3;
    internal const uint QUORRA_MEASURE_AREA = 4;
    internal const uint QUORRA_MEASURE_ANGLE = 5;
    internal const uint QUORRA_MEASURE_SLOPE = 6;

    internal const uint QUORRA_OWED_SAID = 0;
    internal const uint QUORRA_OWED_REPAINT = 1;
    internal const uint QUORRA_OWED_TITLE = 2;
    internal const uint QUORRA_OWED_PASSWORD = 3;
    internal const uint QUORRA_OWED_QUESTION = 4;
    internal const uint QUORRA_OWED_CLIPBOARD = 5;
    internal const uint QUORRA_OWED_BEEP = 6;
    internal const uint QUORRA_OWED_PANELS = 7;
    internal const uint QUORRA_OWED_CHROME = 8;
    internal const uint QUORRA_OWED_PLACE = 9;
    internal const uint QUORRA_OWED_CONTROLS = 10;
    internal const uint QUORRA_OWED_POPUPS = 11;
    internal const uint QUORRA_OWED_STRIP = 12;
    internal const uint QUORRA_OWED_ARCHIVE = 13;
    internal const uint QUORRA_OWED_SCRIPT = 14;
    internal const uint QUORRA_OWED_SCRIPT_WITHDRAWN = 15;
    internal const uint QUORRA_OWED_PRINT = 16;
    internal const uint QUORRA_OWED_LIST_OPENS = 17;
    internal const uint QUORRA_OWED_OPEN_FILE = 18;
    internal const uint QUORRA_OWED_OPEN_URI = 19;
    internal const uint QUORRA_OWED_PREFERENCES = 20;
    internal const uint QUORRA_OWED_FRESH_COPY = 21;
    internal const uint QUORRA_OWED_TYPING_LANGUAGE = 22;
    internal const uint QUORRA_OWED_FREE_TEXT = 23;
    internal const uint QUORRA_OWED_CLOSE = 24;
    internal const uint QUORRA_OWED_SETTINGS = 25;
    internal const uint QUORRA_OWED_NOTE_BOX = 26;
    internal const uint QUORRA_OWED_MARKED_BAR = 27;
    internal const uint QUORRA_OWED_COMMENTS = 28;
    internal const uint QUORRA_OWED_FILE_OPENED = 29;
    internal const uint QUORRA_OWED_FILE_FORGOTTEN = 30;
    internal const uint QUORRA_OWED_SIGNATURE_STRIP = 31;
    internal const uint QUORRA_OWED_FINDS = 32;
    internal const uint QUORRA_OWED_SMALLER = 33;
    internal const uint QUORRA_OWED_SHOW_FILE = 34;
    internal const uint QUORRA_OWED_SEND_FILE = 35;
    internal const uint QUORRA_OWED_BEGIN_ERRAND = 36;
    internal const uint QUORRA_OWED_KIND_COUNT = 37;

    internal const uint QUORRA_ERRAND_SENTENCE = 0;
    internal const uint QUORRA_ERRAND_ASKS_FOR = 1;
    internal const uint QUORRA_ERRAND_WORD = 2;
    internal const uint QUORRA_ERRAND_HEADING = 3;
    internal const uint QUORRA_ERRAND_WORKS = 4;
    internal const uint QUORRA_ERRAND_STOP = 5;
    internal const uint QUORRA_ERRAND_ONE_AT_A_TIME = 6;
    internal const uint QUORRA_WORK_NOTHING = 0;
    internal const uint QUORRA_WORK_ARCHIVE = 1;
    internal const uint QUORRA_WORK_COPY = 2;
    internal const uint QUORRA_HAND_SHOWS = 1;
    internal const uint QUORRA_HAND_SENDS = 2;
    internal const uint QUORRA_HAND_GOES_ON = 4;

    internal const uint QUORRA_SMALLER_TITLE = 0;
    internal const uint QUORRA_SMALLER_ABOUT = 1;
    internal const uint QUORRA_SMALLER_SAYS = 2;
    internal const uint QUORRA_SMALLER_GO = 3;
    internal const uint QUORRA_SMALLER_STOP = 4;
    internal const uint QUORRA_SMALLER_CLOSE = 5;
    internal const uint QUORRA_SMALLER_ROW = 6;
    internal const uint QUORRA_SMALLER_VALUE = 7;
    internal const uint QUORRA_SMALLER_SENTENCE = 8;
    internal const uint QUORRA_SMALLER_TYPED = 9;
    internal const uint QUORRA_SMALLER_ALOUD = 10;
    internal const uint QUORRA_SMALLER_KIND_BAR = 0;
    internal const uint QUORRA_SMALLER_KIND_PART = 1;
    internal const uint QUORRA_SMALLER_KIND_REST = 2;
    internal const uint QUORRA_SMALLER_KIND_ONE = 3;
    internal const uint QUORRA_SMALLER_KIND_CHOICE = 4;
    internal const uint QUORRA_SMALLER_KIND_LINE = 5;
    internal const uint QUORRA_SMALLER_KIND_TICK = 6;
    internal const uint QUORRA_SMALLER_KIND_MORE = 7;
    internal const uint QUORRA_SMALLER_KIND_WORDS = 8;
    internal const uint QUORRA_SMALLER_KIND_BARRED = 9;
    internal const uint QUORRA_SMALLER_KIND_OPENS = 10;
    internal const uint QUORRA_SMALLER_KIND_PICTURE = 11;

    internal const uint QUORRA_BOX_NAME = 0;
    internal const uint QUORRA_BOX_WHO = 1;
    internal const uint QUORRA_BOX_WHEN = 2;
    internal const uint QUORRA_BOX_WORDS = 3;
    internal const uint QUORRA_BOX_STATES = 4;
    internal const uint QUORRA_BOX_MORE = 5;
    internal const uint QUORRA_BOX_FIELD_LABEL = 6;
    internal const uint QUORRA_BOX_FIELD_TEXT = 7;
    internal const uint QUORRA_BOX_ANSWER_WHO = 8;
    internal const uint QUORRA_BOX_ANSWER_WHEN = 9;
    internal const uint QUORRA_BOX_ANSWER_WORDS = 10;
    internal const uint QUORRA_BOX_ANSWER_STATES = 11;
    internal const uint QUORRA_BOX_BUTTON_LABEL = 12;
    internal const uint QUORRA_BOX_BUTTON_TIP = 13;
    internal const uint QUORRA_BOX_FIELD_NONE = 0;
    internal const uint QUORRA_BOX_FIELD_LINES = 1;
    internal const uint QUORRA_BOX_FIELD_LINE = 2;
    internal const uint QUORRA_BOX_BUTTON_REPLY = 0;
    internal const uint QUORRA_BOX_BUTTON_DONE = 1;
    internal const uint QUORRA_BOX_BUTTON_CHANGE = 2;
    internal const uint QUORRA_BOX_BUTTON_KEEP = 3;
    internal const uint QUORRA_BOX_BUTTON_CLOSE = 4;
    internal const uint QUORRA_BOX_BUTTON_SHOW_SIGNED = 5;
    internal const uint QUORRA_SIGNATURE_STRIP_NAME = 0;
    internal const uint QUORRA_SIGNATURE_STRIP_HEADING = 1;
    internal const uint QUORRA_SIGNATURE_STRIP_UNDER = 2;
    internal const uint QUORRA_SIGNATURE_STRIP_SENTENCE = 3;
    internal const uint QUORRA_SIGNATURE_STRIP_NEWS = 4;
    internal const uint QUORRA_SIGNATURE_STRIP_LINES_EDGE = 0;
    internal const uint QUORRA_SIGNATURE_STRIP_LINES_SYMBOL = 1;
    internal const uint QUORRA_SIGNATURE_STRIP_LINES_OVER = 2;
    internal const uint QUORRA_ACCESSIBLE_KIND_GROUP = 0;
    internal const uint QUORRA_ACCESSIBLE_KIND_PAGE = 1;
    internal const uint QUORRA_ACCESSIBLE_KIND_STATUS = 2;
    internal const uint QUORRA_ACCESSIBLE_KIND_REGION = 3;
    internal const uint QUORRA_ACCESSIBLE_KIND_HEADING = 4;
    internal const uint QUORRA_ACCESSIBLE_KIND_PARAGRAPH = 5;
    internal const uint QUORRA_ACCESSIBLE_KIND_WORDS = 6;
    internal const uint QUORRA_ACCESSIBLE_KIND_LINK = 7;
    internal const uint QUORRA_ACCESSIBLE_KIND_PICTURE = 8;
    internal const uint QUORRA_ACCESSIBLE_KIND_FORMULA = 9;
    internal const uint QUORRA_ACCESSIBLE_KIND_LIST = 10;
    internal const uint QUORRA_ACCESSIBLE_KIND_LIST_ITEM = 11;
    internal const uint QUORRA_ACCESSIBLE_KIND_TABLE = 12;
    internal const uint QUORRA_ACCESSIBLE_KIND_ROW = 13;
    internal const uint QUORRA_ACCESSIBLE_KIND_CELL = 14;
    internal const uint QUORRA_ACCESSIBLE_KIND_ROW_HEADER = 15;
    internal const uint QUORRA_ACCESSIBLE_KIND_COLUMN_HEADER = 16;
    internal const uint QUORRA_ACCESSIBLE_KIND_BUTTON = 17;
    internal const uint QUORRA_ACCESSIBLE_KIND_CHECK_BOX = 18;
    internal const uint QUORRA_ACCESSIBLE_KIND_RADIO_BUTTON = 19;
    internal const uint QUORRA_ACCESSIBLE_KIND_TEXT_FIELD = 20;
    internal const uint QUORRA_ACCESSIBLE_KIND_PASSWORD = 21;
    internal const uint QUORRA_ACCESSIBLE_KIND_LIST_BOX = 22;
    internal const uint QUORRA_ACCESSIBLE_KIND_COMBO_BOX = 23;
    internal const uint QUORRA_ACCESSIBLE_KIND_CHOICE = 24;
    internal const uint QUORRA_ACCESSIBLE_KIND_COUNT = 25;
    internal const uint QUORRA_ACCESSIBLE_IS_PLACED = 1;
    internal const uint QUORRA_ACCESSIBLE_IS_PRESSES = 2;
    internal const uint QUORRA_ACCESSIBLE_IS_TICKS = 4;
    internal const uint QUORRA_ACCESSIBLE_IS_TICKED = 8;
    internal const uint QUORRA_ACCESSIBLE_IS_NEITHER = 16;
    internal const uint QUORRA_ACCESSIBLE_IS_READ_ONLY = 32;
    internal const uint QUORRA_ACCESSIBLE_IS_REQUIRED = 64;
    internal const uint QUORRA_ACCESSIBLE_IS_MANY = 128;
    internal const uint QUORRA_ACCESSIBLE_IS_CHOICE = 256;
    internal const uint QUORRA_ACCESSIBLE_IS_CHOSEN = 512;
    internal const uint QUORRA_ACCESSIBLE_IS_REPEATED = 1024;
    internal const uint QUORRA_ACCESSIBLE_IS_ANNOTATION = 2048;
    internal const uint QUORRA_ACCESSIBLE_NAME = 0;
    internal const uint QUORRA_ACCESSIBLE_VALUE = 1;
    internal const uint QUORRA_ACCESSIBLE_DESCRIPTION = 2;
    internal const uint QUORRA_ACCESSIBLE_LANGUAGE = 3;
    internal const uint QUORRA_ACCESSIBLE_ADDRESS = 4;
    internal const uint QUORRA_ACCESSIBLE_TEXT = 5;
    internal const uint QUORRA_ACCESSIBLE_BY_WORD = 0;
    internal const uint QUORRA_ACCESSIBLE_BY_LINE = 1;
    internal const uint QUORRA_ACCESSIBLE_BY_PARAGRAPH = 2;
    internal const uint QUORRA_ACCESSIBLE_ACT_PRESS = 0;
    internal const uint QUORRA_ACCESSIBLE_ACT_SHOW = 1;
    internal const uint QUORRA_MARKED_BAR_GOES = 0;
    internal const uint QUORRA_MARKED_BAR_COMES = 1;
    internal const uint QUORRA_MARKED_BAR_ENTERED = 2;
    internal const uint QUORRA_COMMENT_ACT_REPLY = 0;
    internal const uint QUORRA_COMMENT_ACT_DONE = 1;
    internal const uint QUORRA_COMMENT_ACT_CHANGE = 2;
    internal const uint QUORRA_COMMENT_ACT_DELETE = 3;
    internal const uint QUORRA_COMMENT_ACT_ACCEPT = 4;
    internal const uint QUORRA_COMMENT_ACT_REJECT = 5;
    internal const uint QUORRA_COMMENT_ACT_YELLOW = 6;
    internal const uint QUORRA_COMMENT_ACT_GREEN = 7;
    internal const uint QUORRA_COMMENT_ACT_BLUE = 8;
    internal const uint QUORRA_COMMENT_ACT_RED = 9;
    internal const uint QUORRA_COMMENTS_HINT = 0;
    internal const uint QUORRA_COMMENTS_PIN = 1;
    internal const uint QUORRA_COMMENTS_PIN_TIP = 2;
    internal const uint QUORRA_COMMENTS_PALE = 3;
    internal const uint QUORRA_COMMENTS_PALE_TIP = 4;
    internal const uint QUORRA_COMMENTS_STATUS = 5;
    internal const uint QUORRA_COMMENTS_SOUGHT = 6;
    internal const uint QUORRA_COMMENTS_OFFER_LABEL = 7;
    internal const uint QUORRA_COMMENTS_OFFER_TEXT = 8;
    internal const uint QUORRA_COMMENTS_ACT_LABEL = 9;
    internal const uint QUORRA_COMMENTS_ACT_TIP = 10;
    internal const uint QUORRA_COMMENT_HEAD = 0;
    internal const uint QUORRA_COMMENT_WORDS = 1;
    internal const uint QUORRA_COMMENT_MARKED = 2;
    internal const uint QUORRA_COMMENT_SAID = 3;
    internal const uint QUORRA_COMMENT_SPOKEN = 4;
    internal const uint QUORRA_FIND_BAR_WHOLE_WORDS = 0;
    internal const uint QUORRA_FIND_BAR_WHOLE_WORDS_TIP = 1;
    internal const uint QUORRA_FIND_BAR_SAME_CAPITALS = 2;
    internal const uint QUORRA_FIND_BAR_SAME_CAPITALS_TIP = 3;
    internal const uint QUORRA_FIND_BAR_LIST = 4;
    internal const uint QUORRA_FIND_BAR_LIST_TIP = 5;
    internal const uint QUORRA_FINDS_STATUS = 0;
    internal const uint QUORRA_FINDS_LAST_LINE = 1;
    internal const uint QUORRA_FIND_BEFORE = 0;
    internal const uint QUORRA_FIND_FOUND = 1;
    internal const uint QUORRA_FIND_AFTER = 2;
    internal const uint QUORRA_FIND_SPOKEN = 3;
    internal const uint QUORRA_REPAINT_FRAMES = 1;
    internal const uint QUORRA_REPAINT_PLACES = 2;
    internal const uint QUORRA_REPAINT_MARKS = 4;
    internal const uint QUORRA_REPAINT_PICTURE = 8;
    internal const uint QUORRA_POLICY_LINKS = 0;
    internal const uint QUORRA_POLICY_REMOTE_DOCUMENTS = 1;
    internal const uint QUORRA_POLICY_EMBEDDED_DOCUMENTS = 2;
    internal const uint QUORRA_POLICY_SUBMISSIONS = 3;
    internal const uint QUORRA_POLICY_SCRIPTS = 4;
    internal const uint QUORRA_POLICY_SEPARATIONS = 5;
    internal const uint QUORRA_POLICY_LAUNCHED_DOCUMENTS = 6;
    internal const uint QUORRA_POLICY_MEDIA_FILES = 7;
    internal const uint QUORRA_POLICY_IMPORT_DATA = 8;
    internal const uint QUORRA_POLICY_FULL_SCREEN = 9;
    internal const uint QUORRA_POLICY_PRINT_LOSSES = 10;
    internal const uint QUORRA_LEVEL_REFUSE = 0;
    internal const uint QUORRA_LEVEL_ASK = 1;
    internal const uint QUORRA_LEVEL_WARN = 2;
    internal const uint QUORRA_LEVEL_PROCEED = 3;
    internal const uint QUORRA_PRINT_HOLD_PRINT = 0;
    internal const uint QUORRA_PRINT_HOLD_ASK = 1;
    internal const uint QUORRA_PRINT_HOLD_REFUSE = 2;
    internal const uint QUORRA_PRINT_HELD_SAID = 0;
    internal const uint QUORRA_PRINT_HELD_REASONS = 1;
    internal const uint QUORRA_PRINT_HELD_CHOICE = 2;
    internal const uint QUORRA_PRINT_HELD_DECLINED = 3;
    internal const uint QUORRA_PRINT_HELD_TITLE = 4;
    internal const uint QUORRA_PRINT_HELD_EACH = 5;
    internal const uint QUORRA_QUESTION_LABEL_TITLE = 0;
    internal const uint QUORRA_QUESTION_LABEL_GO_AHEAD = 1;
    internal const uint QUORRA_QUESTION_LABEL_DO_NOT = 2;
    internal const uint QUORRA_QUESTION_LABEL_INSTEAD = 3;
    internal const uint QUORRA_READER_TRUST_ANCHORS = 0;
    internal const uint QUORRA_READER_REFERENCE_FILES = 1;
    internal const uint QUORRA_READER_NAME = 2;
    internal const uint QUORRA_READER_TITLE = 3;
    internal const uint QUORRA_READER_ORGANISATION = 4;
    internal const uint QUORRA_READER_LANGUAGE = 5;
    internal const uint QUORRA_READER_RECIPIENT_CERTIFICATE = 6;
    internal const uint QUORRA_READER_RECIPIENT_KEY = 7;
    internal const uint QUORRA_READER_ANNOTATION_AUTHOR = 8;
    internal const uint QUORRA_READER_DOCUMENT_MEMO = 9;
    internal const uint QUORRA_WHEEL_LINES = 0;
    internal const uint QUORRA_WHEEL_PIXELS = 1;
    internal const uint QUORRA_TAB_CONTENTS = 0;
    internal const uint QUORRA_TAB_PAGES = 1;
    internal const uint QUORRA_TAB_LAYERS = 2;
    internal const uint QUORRA_TAB_FILES = 3;
    internal const uint QUORRA_TAB_ARTICLES = 4;
    internal const uint QUORRA_TAB_DOCUMENT = 5;
    internal const uint QUORRA_TAB_COMMENTS = 6;
    internal const uint QUORRA_TAB_FINDS = 7;
    internal const uint QUORRA_TAB_COUNT = 8;
    internal const uint QUORRA_MESSAGE_SENTENCE = 0;
    internal const uint QUORRA_MESSAGE_ALOUD = 1;
    internal const uint QUORRA_MESSAGE_PICTURE = 2;
    internal const uint QUORRA_MESSAGE_ACT = 3;
    internal const uint QUORRA_MESSAGE_MORE = 4;
    internal const uint QUORRA_MESSAGE_KIND_DECIDE = 0;
    internal const uint QUORRA_MESSAGE_KIND_MAY_BE_WRONG = 1;
    internal const uint QUORRA_MESSAGE_KIND_CAN_BE_DONE = 2;
    internal const uint QUORRA_MESSAGE_KIND_DONE = 3;
    internal const uint QUORRA_STANDS_DONE = 0;
    internal const uint QUORRA_STANDS_TAKEN_BACK = 1;
    internal const uint QUORRA_STANDS_TAKEN_OUT = 2;
    internal const uint QUORRA_CAME_NOT_HERE = 0;
    internal const uint QUORRA_CAME_HERE = 1;
    internal const uint QUORRA_CAME_BACK_TO_THE_PAGE = 2;
    internal const uint QUORRA_LIST_TITLE = 0;
    internal const uint QUORRA_LIST_ABOUT = 1;
    internal const uint QUORRA_LIST_GO = 2;
    internal const uint QUORRA_LIST_ROW = 3;
    internal const uint QUORRA_LIST_ROW_SENTENCE = 4;
    internal const uint QUORRA_LIST_ROW_VALUE = 5;
    internal const uint QUORRA_LIST_ROW_FIXED = 6;
    internal const uint QUORRA_LIST_ROW_TEXT = 7;
    internal const uint QUORRA_LIST_ROW_EMPTY = 8;
    internal const uint QUORRA_LIST_HEADING = 9;
    internal const uint QUORRA_LIST_HEADING_SENTENCE = 10;
    internal const uint QUORRA_LIST_REFUSED = 11;
    internal const uint QUORRA_LIST_PAGE = 12;
    internal const uint QUORRA_LIST_BACK = 13;
    internal const uint QUORRA_LIST_BACK_TIP = 14;
    internal const uint QUORRA_LIST_LEADS = 15;
    internal const uint QUORRA_LIST_CHOOSE = 16;
    internal const uint QUORRA_LIST_CHOOSE_TITLE = 17;
    internal const uint QUORRA_LIST_OTHER = 18;
    internal const uint QUORRA_LIST_CHOOSE_ENDINGS = 19;
    internal const uint QUORRA_LISTED_CHOICE = 0;
    internal const uint QUORRA_LISTED_TICK = 1;
    internal const uint QUORRA_LISTED_PASSWORD = 2;
    internal const uint QUORRA_LISTED_SHOWS = 3;
    internal const uint QUORRA_LISTED_MORE = 4;
    internal const uint QUORRA_LISTED_WORDS = 5;
    internal const uint QUORRA_LISTED_SWITCH = 6;
    internal const uint QUORRA_LISTED_TEXT = 7;
    internal const uint QUORRA_LISTED_NUMBER = 8;
    internal const uint QUORRA_LISTED_FOLDER = 9;
    internal const uint QUORRA_LISTED_GONE = 10;
    internal const uint QUORRA_START_OPEN = 0;
    internal const uint QUORRA_START_DROP_HERE = 1;
    internal const uint QUORRA_START_SAYS = 2;
    internal const uint QUORRA_START_LAST_FILES = 3;
    internal const uint QUORRA_START_LAST_TIME = 4;
    internal const uint QUORRA_START_FORGET_ONE = 5;
    internal const uint QUORRA_START_FORGET_ALL = 6;
    internal const uint QUORRA_START_ROW = 7;
    internal const uint QUORRA_START_ROW_SENTENCE = 8;
    internal const uint QUORRA_START_ROW_PLACE = 9;
    internal const uint QUORRA_START_SAID = 10;
    internal const uint QUORRA_START_DO_NOT_REMEMBER = 11;
    internal const uint QUORRA_START_LOOK_FOR_IT = 12;
    internal const uint QUORRA_START_LOOK_TITLE = 13;
    internal const uint QUORRA_START_LOOK_FOLDER = 14;
    internal const uint QUORRA_START_SEARCH = 15;
    internal const uint QUORRA_START_NONE_FOUND = 16;
    internal const uint QUORRA_NOTICE_DOCUMENT = 0;
    internal const uint QUORRA_NOTICE_SENTENCE = 1;
    internal const uint QUORRA_NOTICE_WORDS = 2;
}
