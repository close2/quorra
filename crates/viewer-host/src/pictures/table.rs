// Written by `tools/icons/make.py` at the family's commit acc9fdaa5aa29883ff9acf9b5c944c18d2eb7331; not edited by hand.

use super::{Outline, Picture};

/// Every command with a picture, sorted by its name.
pub(super) static TABLE: [Picture; 141] = [
    Picture { command: "Actual Size", mirrored: false, menu: &RATIO_ONE_TO_ONE_20, row: &RATIO_ONE_TO_ONE_20, ribbon: None },
    Picture { command: "Add Comments from Files…", mirrored: false, menu: &COMMENT_ADD_16, row: &COMMENT_ADD_20, ribbon: None },
    Picture { command: "Add Text to the Page", mirrored: false, menu: &TEXT_ADD_T_20, row: &TEXT_ADD_T_20, ribbon: Some(&TEXT_ADD_T_32) },
    Picture { command: "Add a Picture…", mirrored: false, menu: &IMAGE_ADD_20, row: &IMAGE_ADD_20, ribbon: Some(&IMAGE_ADD_32) },
    Picture { command: "All Pages", mirrored: false, menu: &GRID_16, row: &GRID_20, ribbon: None },
    Picture { command: "As Text", mirrored: false, menu: &TEXT_ALIGN_LEFT_16, row: &TEXT_ALIGN_LEFT_20, ribbon: None },
    Picture { command: "Ask the Issuers", mirrored: false, menu: &CERTIFICATE_16, row: &CERTIFICATE_20, ribbon: None },
    Picture { command: "Attach a File to a Page…", mirrored: false, menu: &ATTACH_16, row: &ATTACH_20, ribbon: None },
    Picture { command: "Attach a File…", mirrored: false, menu: &ATTACH_16, row: &ATTACH_20, ribbon: None },
    Picture { command: "Back", mirrored: true, menu: &ARROW_LEFT_16, row: &ARROW_LEFT_20, ribbon: None },
    Picture { command: "Black Out…", mirrored: false, menu: &OWN_BLACK_OUT_20, row: &OWN_BLACK_OUT_20, ribbon: Some(&OWN_BLACK_OUT_24) },
    Picture { command: "Build a Form", mirrored: false, menu: &FORM_MULTIPLE_20, row: &FORM_MULTIPLE_20, ribbon: Some(&FORM_MULTIPLE_24) },
    Picture { command: "Check Spelling…", mirrored: false, menu: &TEXT_PROOFING_TOOLS_20, row: &TEXT_PROOFING_TOOLS_20, ribbon: None },
    Picture { command: "Check…", mirrored: false, menu: &CLIPBOARD_TASK_LIST_LTR_20, row: &CLIPBOARD_TASK_LIST_LTR_20, ribbon: None },
    Picture { command: "Clear the Selection", mirrored: false, menu: &CIRCLE_HINT_DISMISS_16, row: &CIRCLE_HINT_DISMISS_20, ribbon: None },
    Picture { command: "Close Tab", mirrored: false, menu: &DISMISS_16, row: &DISMISS_20, ribbon: None },
    Picture { command: "Collect Form Data…", mirrored: false, menu: &TABLE_16, row: &TABLE_20, ribbon: None },
    Picture { command: "Combine…", mirrored: false, menu: &MERGE_16, row: &MERGE_20, ribbon: Some(&MERGE_24) },
    Picture { command: "Compare with…", mirrored: false, menu: &COLUMN_DOUBLE_COMPARE_20, row: &COLUMN_DOUBLE_COMPARE_20, ribbon: None },
    Picture { command: "Copy", mirrored: false, menu: &COPY_16, row: &COPY_20, ribbon: None },
    Picture { command: "Copy as", mirrored: false, menu: &COPY_SELECT_20, row: &COPY_SELECT_20, ribbon: None },
    Picture { command: "Copy the Full Report", mirrored: false, menu: &CLIPBOARD_TASK_16, row: &CLIPBOARD_TASK_20, ribbon: None },
    Picture { command: "Crop", mirrored: false, menu: &CROP_16, row: &CROP_20, ribbon: None },
    Picture { command: "Crop Pages…", mirrored: false, menu: &CROP_16, row: &CROP_20, ribbon: None },
    Picture { command: "Cut", mirrored: false, menu: &CUT_16, row: &CUT_20, ribbon: None },
    Picture { command: "Delete", mirrored: false, menu: &DELETE_16, row: &DELETE_20, ribbon: None },
    Picture { command: "Delete Pages", mirrored: false, menu: &DOCUMENT_DISMISS_16, row: &DOCUMENT_DISMISS_20, ribbon: Some(&DOCUMENT_DISMISS_24) },
    Picture { command: "Details…", mirrored: false, menu: &INFO_16, row: &INFO_20, ribbon: None },
    Picture { command: "Done", mirrored: false, menu: &CHECKMARK_CIRCLE_16, row: &CHECKMARK_CIRCLE_20, ribbon: None },
    Picture { command: "Draw", mirrored: false, menu: &INK_STROKE_20, row: &INK_STROKE_20, ribbon: Some(&INK_STROKE_24) },
    Picture { command: "Duplicate", mirrored: false, menu: &DOCUMENT_COPY_16, row: &DOCUMENT_COPY_20, ribbon: None },
    Picture { command: "Earlier States…", mirrored: false, menu: &DOCUMENT_TEXT_CLOCK_20, row: &DOCUMENT_TEXT_CLOCK_20, ribbon: None },
    Picture { command: "Edit Page Text", mirrored: false, menu: &TEXT_EDIT_STYLE_16, row: &TEXT_EDIT_STYLE_20, ribbon: Some(&TEXT_EDIT_STYLE_24) },
    Picture { command: "Export", mirrored: false, menu: &SHARE_16, row: &SHARE_20, ribbon: None },
    Picture { command: "Export Answers…", mirrored: false, menu: &ARROW_EXIT_16, row: &ARROW_EXIT_20, ribbon: None },
    Picture { command: "Fill a Form without Fields", mirrored: false, menu: &FORM_NEW_20, row: &FORM_NEW_20, ribbon: Some(&FORM_NEW_32) },
    Picture { command: "Find Next", mirrored: false, menu: &ARROW_DOWN_16, row: &ARROW_DOWN_20, ribbon: None },
    Picture { command: "Find Previous", mirrored: false, menu: &ARROW_UP_16, row: &ARROW_UP_20, ribbon: None },
    Picture { command: "Find a Command…", mirrored: false, menu: &LIGHTBULB_16, row: &LIGHTBULB_20, ribbon: None },
    Picture { command: "Find in a Folder…", mirrored: false, menu: &FOLDER_SEARCH_16, row: &FOLDER_SEARCH_20, ribbon: None },
    Picture { command: "Find the Fields", mirrored: false, menu: &SCAN_OBJECT_20, row: &SCAN_OBJECT_20, ribbon: None },
    Picture { command: "Find…", mirrored: false, menu: &SEARCH_16, row: &SEARCH_20, ribbon: Some(&SEARCH_32) },
    Picture { command: "First Page", mirrored: true, menu: &ARROW_PREVIOUS_16, row: &ARROW_PREVIOUS_20, ribbon: None },
    Picture { command: "Fit Page", mirrored: false, menu: &DOCUMENT_FIT_16, row: &DOCUMENT_FIT_20, ribbon: Some(&DOCUMENT_FIT_24) },
    Picture { command: "Fit Width", mirrored: false, menu: &AUTO_FIT_WIDTH_20, row: &AUTO_FIT_WIDTH_20, ribbon: Some(&AUTO_FIT_WIDTH_32) },
    Picture { command: "Forward", mirrored: true, menu: &ARROW_RIGHT_16, row: &ARROW_RIGHT_20, ribbon: None },
    Picture { command: "Full Screen", mirrored: false, menu: &FULL_SCREEN_MAXIMIZE_16, row: &FULL_SCREEN_MAXIMIZE_20, ribbon: None },
    Picture { command: "Help", mirrored: false, menu: &QUESTION_CIRCLE_16, row: &QUESTION_CIRCLE_20, ribbon: None },
    Picture { command: "Hide It", mirrored: false, menu: &DISMISS_16, row: &DISMISS_20, ribbon: None },
    Picture { command: "Highlight", mirrored: false, menu: &HIGHLIGHT_16, row: &HIGHLIGHT_20, ribbon: Some(&HIGHLIGHT_24) },
    Picture { command: "Highlight Fields", mirrored: false, menu: &FORM_20, row: &FORM_20, ribbon: Some(&FORM_32) },
    Picture { command: "Import Answers…", mirrored: false, menu: &ARROW_ENTER_16, row: &ARROW_ENTER_20, ribbon: None },
    Picture { command: "Insert", mirrored: false, menu: &DOCUMENT_ADD_16, row: &DOCUMENT_ADD_20, ribbon: Some(&DOCUMENT_ADD_24) },
    Picture { command: "Is This Signed?", mirrored: false, menu: &SHIELD_QUESTION_16, row: &SHIELD_QUESTION_20, ribbon: Some(&SHIELD_QUESTION_32) },
    Picture { command: "Keys", mirrored: false, menu: &KEYBOARD_16, row: &KEYBOARD_20, ribbon: None },
    Picture { command: "Large with Words", mirrored: false, menu: &PANEL_TOP_EXPAND_20, row: &PANEL_TOP_EXPAND_20, ribbon: None },
    Picture { command: "Last Page", mirrored: true, menu: &ARROW_NEXT_16, row: &ARROW_NEXT_20, ribbon: None },
    Picture { command: "Lay a Page Over…", mirrored: false, menu: &LAYER_20, row: &LAYER_20, ribbon: None },
    Picture { command: "Link…", mirrored: false, menu: &LINK_16, row: &LINK_20, ribbon: None },
    Picture { command: "Make Smaller…", mirrored: false, menu: &ARROW_MINIMIZE_16, row: &ARROW_MINIMIZE_20, ribbon: Some(&ARROW_MINIMIZE_24) },
    Picture { command: "Make an Archive Copy…", mirrored: false, menu: &ARCHIVE_16, row: &ARCHIVE_20, ribbon: Some(&ARCHIVE_32) },
    Picture { command: "Mark Every Page…", mirrored: false, menu: &OWN_MARK_EVERY_PAGE_20, row: &OWN_MARK_EVERY_PAGE_20, ribbon: None },
    Picture { command: "Measure", mirrored: false, menu: &RULER_16, row: &RULER_20, ribbon: None },
    Picture { command: "Move or Resize", mirrored: false, menu: &CURSOR_16, row: &CURSOR_20, ribbon: Some(&CURSOR_32) },
    Picture { command: "Move…", mirrored: false, menu: &ARROW_MOVE_20, row: &ARROW_MOVE_20, ribbon: None },
    Picture { command: "My Tasks", mirrored: false, menu: &FLASH_16, row: &FLASH_20, ribbon: None },
    Picture { command: "My Tools", mirrored: false, menu: &TOOLBOX_16, row: &TOOLBOX_20, ribbon: None },
    Picture { command: "New Window", mirrored: false, menu: &WINDOW_NEW_16, row: &WINDOW_NEW_20, ribbon: None },
    Picture { command: "Next Comment", mirrored: true, menu: &COMMENT_ARROW_RIGHT_16, row: &COMMENT_ARROW_RIGHT_20, ribbon: None },
    Picture { command: "Next Document", mirrored: false, menu: &TAB_DESKTOP_16, row: &TAB_DESKTOP_20, ribbon: None },
    Picture { command: "Next Field", mirrored: false, menu: &KEYBOARD_TAB_20, row: &KEYBOARD_TAB_20, ribbon: None },
    Picture { command: "Next Page", mirrored: false, menu: &CHEVRON_DOWN_16, row: &CHEVRON_DOWN_20, ribbon: Some(&CHEVRON_DOWN_32) },
    Picture { command: "Note", mirrored: false, menu: &NOTE_ADD_16, row: &NOTE_ADD_20, ribbon: Some(&NOTE_ADD_24) },
    Picture { command: "Notices", mirrored: false, menu: &ALERT_16, row: &ALERT_20, ribbon: None },
    Picture { command: "Open Recent…", mirrored: false, menu: &CLOCK_16, row: &CLOCK_20, ribbon: None },
    Picture { command: "Open as a Folder", mirrored: false, menu: &FOLDER_OPEN_VERTICAL_16, row: &FOLDER_OPEN_VERTICAL_20, ribbon: None },
    Picture { command: "Open…", mirrored: false, menu: &FOLDER_OPEN_16, row: &FOLDER_OPEN_20, ribbon: None },
    Picture { command: "Order of the Tab Key", mirrored: false, menu: &TEXT_NUMBER_LIST_LTR_16, row: &TEXT_NUMBER_LIST_LTR_20, ribbon: None },
    Picture { command: "Page Colours", mirrored: false, menu: &DARK_THEME_20, row: &DARK_THEME_20, ribbon: None },
    Picture { command: "Page Layout", mirrored: false, menu: &BOOK_OPEN_16, row: &BOOK_OPEN_20, ribbon: Some(&BOOK_OPEN_32) },
    Picture { command: "Page Numbers in the Panel…", mirrored: false, menu: &DOCUMENT_PAGE_NUMBER_20, row: &DOCUMENT_PAGE_NUMBER_20, ribbon: None },
    Picture { command: "Page Size…", mirrored: false, menu: &RESIZE_16, row: &RESIZE_20, ribbon: None },
    Picture { command: "Panel", mirrored: false, menu: &APPS_LIST_DETAIL_20, row: &APPS_LIST_DETAIL_20, ribbon: None },
    Picture { command: "Paste", mirrored: false, menu: &CLIPBOARD_PASTE_16, row: &CLIPBOARD_PASTE_20, ribbon: Some(&CLIPBOARD_PASTE_32) },
    Picture { command: "Place to Sign…", mirrored: false, menu: &DOCUMENT_SIGNATURE_16, row: &DOCUMENT_SIGNATURE_20, ribbon: None },
    Picture { command: "Present", mirrored: false, menu: &SLIDE_PLAY_20, row: &SLIDE_PLAY_20, ribbon: None },
    Picture { command: "Previous Page", mirrored: false, menu: &CHEVRON_UP_16, row: &CHEVRON_UP_20, ribbon: Some(&CHEVRON_UP_32) },
    Picture { command: "Print Preview Aids", mirrored: false, menu: &COLOR_16, row: &COLOR_20, ribbon: None },
    Picture { command: "Print Several…", mirrored: false, menu: &PRINT_ADD_20, row: &PRINT_ADD_20, ribbon: None },
    Picture { command: "Print…", mirrored: false, menu: &PRINT_16, row: &PRINT_20, ribbon: None },
    Picture { command: "Put My Handwriting Here…", mirrored: false, menu: &PEN_16, row: &PEN_20, ribbon: Some(&PEN_32) },
    Picture { command: "Read Aloud", mirrored: false, menu: &READ_ALOUD_16, row: &READ_ALOUD_20, ribbon: None },
    Picture { command: "Recognise Text…", mirrored: false, menu: &SCAN_TEXT_16, row: &SCAN_TEXT_20, ribbon: Some(&SCAN_TEXT_32) },
    Picture { command: "Redo", mirrored: true, menu: &ARROW_REDO_16, row: &ARROW_REDO_20, ribbon: None },
    Picture { command: "Remove an Attached File…", mirrored: false, menu: &OWN_REMOVE_AN_ATTACHED_FILE_20, row: &OWN_REMOVE_AN_ATTACHED_FILE_20, ribbon: None },
    Picture { command: "Reopen Closed Tab", mirrored: false, menu: &TAB_DESKTOP_ARROW_LEFT_20, row: &TAB_DESKTOP_ARROW_LEFT_20, ribbon: None },
    Picture { command: "Replace This Page…", mirrored: false, menu: &DOCUMENT_SYNC_16, row: &DOCUMENT_SYNC_20, ribbon: None },
    Picture { command: "Replace…", mirrored: false, menu: &ARROW_SWAP_16, row: &ARROW_SWAP_20, ribbon: None },
    Picture { command: "Reply", mirrored: true, menu: &ARROW_REPLY_16, row: &ARROW_REPLY_20, ribbon: None },
    Picture { command: "Reset the Form", mirrored: false, menu: &ARROW_RESET_20, row: &ARROW_RESET_20, ribbon: None },
    Picture { command: "Rotate Pages", mirrored: false, menu: &ARROW_ROTATE_CLOCKWISE_16, row: &ARROW_ROTATE_CLOCKWISE_20, ribbon: Some(&ARROW_ROTATE_CLOCKWISE_32) },
    Picture { command: "Rotate View", mirrored: false, menu: &ROTATE_RIGHT_20, row: &ROTATE_RIGHT_20, ribbon: None },
    Picture { command: "Running Head and Foot…", mirrored: false, menu: &DOCUMENT_HEADER_FOOTER_16, row: &DOCUMENT_HEADER_FOOTER_20, ribbon: None },
    Picture { command: "Save", mirrored: false, menu: &SAVE_16, row: &SAVE_20, ribbon: None },
    Picture { command: "Save My Comments…", mirrored: false, menu: &COMMENT_MULTIPLE_16, row: &COMMENT_MULTIPLE_20, ribbon: None },
    Picture { command: "Save These Pages as…", mirrored: false, menu: &DOCUMENT_ARROW_RIGHT_16, row: &DOCUMENT_ARROW_RIGHT_20, ribbon: Some(&DOCUMENT_ARROW_RIGHT_24) },
    Picture { command: "Save a Clean Copy…", mirrored: false, menu: &BROOM_16, row: &BROOM_20, ribbon: None },
    Picture { command: "Save a Copy for Certain People…", mirrored: false, menu: &PEOPLE_LOCK_16, row: &PEOPLE_LOCK_20, ribbon: None },
    Picture { command: "Save a Copy with a Password…", mirrored: false, menu: &LOCK_CLOSED_16, row: &LOCK_CLOSED_20, ribbon: None },
    Picture { command: "Save a Copy without a Password…", mirrored: false, menu: &LOCK_OPEN_16, row: &LOCK_OPEN_20, ribbon: None },
    Picture { command: "Save a Copy…", mirrored: false, menu: &SAVE_COPY_20, row: &SAVE_COPY_20, ribbon: None },
    Picture { command: "Select All", mirrored: false, menu: &SELECT_ALL_ON_16, row: &SELECT_ALL_ON_20, ribbon: None },
    Picture { command: "Settings…", mirrored: false, menu: &SETTINGS_16, row: &SETTINGS_20, ribbon: None },
    Picture { command: "Show in File Manager", mirrored: false, menu: &FOLDER_16, row: &FOLDER_20, ribbon: None },
    Picture { command: "Show the Signed Version", mirrored: false, menu: &DOCUMENT_CHECKMARK_16, row: &DOCUMENT_CHECKMARK_20, ribbon: None },
    Picture { command: "Side Panel", mirrored: true, menu: &PANEL_LEFT_16, row: &PANEL_LEFT_20, ribbon: Some(&PANEL_LEFT_32) },
    Picture { command: "Sign Several…", mirrored: false, menu: &OWN_SIGN_SEVERAL_20, row: &OWN_SIGN_SEVERAL_20, ribbon: None },
    Picture { command: "Sign…", mirrored: false, menu: &SIGNATURE_16, row: &SIGNATURE_20, ribbon: Some(&SIGNATURE_32) },
    Picture { command: "Small in One Row", mirrored: false, menu: &PANEL_TOP_CONTRACT_20, row: &PANEL_TOP_CONTRACT_20, ribbon: None },
    Picture { command: "Split", mirrored: false, menu: &SPLIT_VERTICAL_16, row: &SPLIT_VERTICAL_20, ribbon: None },
    Picture { command: "Split…", mirrored: false, menu: &DOCUMENT_SPLIT_HINT_16, row: &DOCUMENT_SPLIT_HINT_20, ribbon: Some(&DOCUMENT_SPLIT_HINT_24) },
    Picture { command: "Stamp", mirrored: false, menu: &OWN_STAMP_20, row: &OWN_STAMP_20, ribbon: Some(&OWN_STAMP_24) },
    Picture { command: "Stop Drawing", mirrored: false, menu: &DISMISS_CIRCLE_16, row: &DISMISS_CIRCLE_20, ribbon: None },
    Picture { command: "Stop the Conversion", mirrored: false, menu: &DISMISS_CIRCLE_16, row: &DISMISS_CIRCLE_20, ribbon: None },
    Picture { command: "Strike Out", mirrored: false, menu: &TEXT_STRIKETHROUGH_16, row: &TEXT_STRIKETHROUGH_20, ribbon: None },
    Picture { command: "Suggest Changes", mirrored: false, menu: &TEXT_GRAMMAR_WAND_16, row: &TEXT_GRAMMAR_WAND_20, ribbon: None },
    Picture { command: "Text Box", mirrored: false, menu: &TEXTBOX_16, row: &TEXTBOX_20, ribbon: Some(&TEXTBOX_32) },
    Picture { command: "Third-Party Notices", mirrored: false, menu: &SCALES_16, row: &SCALES_20, ribbon: None },
    Picture { command: "Underline", mirrored: false, menu: &TEXT_UNDERLINE_16, row: &TEXT_UNDERLINE_20, ribbon: None },
    Picture { command: "Undo", mirrored: true, menu: &ARROW_UNDO_16, row: &ARROW_UNDO_20, ribbon: None },
    Picture { command: "Wavy Underline", mirrored: false, menu: &OWN_WAVY_UNDERLINE_20, row: &OWN_WAVY_UNDERLINE_20, ribbon: None },
    Picture { command: "What Else Is in This File…", mirrored: false, menu: &DOCUMENT_SEARCH_16, row: &DOCUMENT_SEARCH_20, ribbon: None },
    Picture { command: "What I Changed", mirrored: false, menu: &CLIPBOARD_TEXT_EDIT_20, row: &CLIPBOARD_TEXT_EDIT_20, ribbon: None },
    Picture { command: "What This Document May Do…", mirrored: false, menu: &SHIELD_16, row: &SHIELD_20, ribbon: None },
    Picture { command: "Zoom In", mirrored: false, menu: &ZOOM_IN_16, row: &ZOOM_IN_20, ribbon: None },
    Picture { command: "Zoom Out", mirrored: false, menu: &ZOOM_OUT_16, row: &ZOOM_OUT_20, ribbon: None },
    Picture { command: "a hint", mirrored: false, menu: &INFO_16, row: &INFO_20, ribbon: None },
    Picture { command: "a question", mirrored: false, menu: &QUESTION_CIRCLE_16, row: &QUESTION_CIRCLE_20, ribbon: None },
    Picture { command: "a thing done", mirrored: false, menu: &CHECKMARK_CIRCLE_16, row: &CHECKMARK_CIRCLE_20, ribbon: None },
    Picture { command: "a warning", mirrored: false, menu: &WARNING_16, row: &WARNING_20, ribbon: None },
    Picture { command: "more", mirrored: false, menu: &MORE_HORIZONTAL_16, row: &MORE_HORIZONTAL_20, ribbon: None },
];

static ALERT_16: Outline = Outline {
    grid: 16,
    ink: &[0, 2048, 512, 2, 1412, 512, 896, 1028, 896, 1664, 1, 896, 2279, 1, 649, 2897, 2, 633, 2936, 638, 2981, 662, 3016, 2, 686, 3051, 726, 3072, 768, 3072, 1, 1536, 3072, 2, 1536, 3356, 1764, 3584, 2048, 3584, 2, 2332, 3584, 2560, 3356, 2560, 3072, 1, 3328, 3072, 2, 3370, 3072, 3410, 3051, 3434, 3016, 2, 3458, 2981, 3463, 2936, 3447, 2897, 1, 3200, 2279, 1, 3200, 1664, 2, 3200, 1028, 2684, 512, 2048, 512, 3, 0, 2304, 3072, 2, 2304, 3214, 2190, 3328, 2048, 3328, 2, 1906, 3328, 1792, 3214, 1792, 3072, 1, 2304, 3072, 3, 0, 1152, 1664, 2, 1152, 1169, 1553, 768, 2048, 768, 2, 2543, 768, 2944, 1169, 2944, 1664, 1, 2944, 2303, 2, 2944, 2320, 2947, 2336, 2953, 2351, 1, 3139, 2816, 1, 957, 2816, 1, 1143, 2351, 2, 1149, 2336, 1152, 2320, 1152, 2303, 1, 1152, 1664, 3],
    destructive: &[],
};

static ALERT_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2559, 512, 2, 3366, 512, 4030, 1110, 4091, 1883, 1, 4095, 1940, 1, 4096, 1997, 1, 4096, 2918, 1, 4333, 3487, 2, 4338, 3501, 4343, 3515, 4346, 3529, 1, 4350, 3552, 1, 4352, 3585, 2, 4352, 3700, 4276, 3799, 4161, 3832, 1, 4131, 3839, 1, 4096, 3841, 1, 3200, 3841, 1, 3199, 3882, 2, 3177, 4216, 2899, 4480, 2560, 4480, 2, 2221, 4480, 1943, 4216, 1921, 3882, 1, 1920, 3841, 1, 1024, 3841, 2, 1001, 3841, 979, 3838, 957, 3832, 1, 925, 3821, 2, 820, 3778, 758, 3671, 771, 3552, 1, 777, 3520, 1, 787, 3487, 1, 1024, 2919, 1, 1024, 1995, 1, 1025, 1937, 2, 1057, 1139, 1733, 512, 2559, 512, 3, 0, 2944, 3841, 1, 2176, 3841, 1, 2178, 3877, 2, 2195, 4060, 2341, 4205, 2523, 4222, 1, 2560, 4224, 2, 2760, 4224, 2924, 4072, 2942, 3877, 1, 2944, 3841, 3, 0, 2559, 768, 2, 1888, 768, 1338, 1260, 1284, 1891, 1, 1281, 1945, 1, 1280, 1997, 1, 1280, 2944, 1, 1270, 2993, 1, 1024, 3585, 1, 4085, 3586, 1, 4096, 3585, 1, 3850, 2993, 1, 3840, 2944, 1, 3840, 2000, 1, 3839, 1948, 2, 3812, 1289, 3250, 768, 2559, 768, 3],
    destructive: &[],
};

static APPS_LIST_DETAIL_20: Outline = Outline {
    grid: 20,
    ink: &[0, 896, 1024, 2, 684, 1024, 512, 1196, 512, 1408, 1, 512, 1920, 2, 512, 2132, 684, 2304, 896, 2304, 1, 1408, 2304, 2, 1620, 2304, 1792, 2132, 1792, 1920, 1, 1792, 1408, 2, 1792, 1196, 1620, 1024, 1408, 1024, 1, 896, 1024, 3, 0, 768, 1408, 2, 768, 1337, 825, 1280, 896, 1280, 1, 1408, 1280, 2, 1479, 1280, 1536, 1337, 1536, 1408, 1, 1536, 1920, 2, 1536, 1991, 1479, 2048, 1408, 2048, 1, 896, 2048, 2, 825, 2048, 768, 1991, 768, 1920, 1, 768, 1408, 3, 0, 2432, 1280, 2, 2361, 1280, 2304, 1337, 2304, 1408, 2, 2304, 1479, 2361, 1536, 2432, 1536, 1, 4480, 1536, 2, 4551, 1536, 4608, 1479, 4608, 1408, 2, 4608, 1337, 4551, 1280, 4480, 1280, 1, 2432, 1280, 3, 0, 2432, 1792, 2, 2361, 1792, 2304, 1849, 2304, 1920, 2, 2304, 1991, 2361, 2048, 2432, 2048, 1, 3968, 2048, 2, 4039, 2048, 4096, 1991, 4096, 1920, 2, 4096, 1849, 4039, 1792, 3968, 1792, 1, 2432, 1792, 3, 0, 896, 2816, 2, 684, 2816, 512, 2988, 512, 3200, 1, 512, 3712, 2, 512, 3924, 684, 4096, 896, 4096, 1, 1408, 4096, 2, 1620, 4096, 1792, 3924, 1792, 3712, 1, 1792, 3200, 2, 1792, 2988, 1620, 2816, 1408, 2816, 1, 896, 2816, 3, 0, 768, 3200, 2, 768, 3129, 825, 3072, 896, 3072, 1, 1408, 3072, 2, 1479, 3072, 1536, 3129, 1536, 3200, 1, 1536, 3712, 2, 1536, 3783, 1479, 3840, 1408, 3840, 1, 896, 3840, 2, 825, 3840, 768, 3783, 768, 3712, 1, 768, 3200, 3, 0, 2432, 3072, 2, 2361, 3072, 2304, 3129, 2304, 3200, 2, 2304, 3271, 2361, 3328, 2432, 3328, 1, 4480, 3328, 2, 4551, 3328, 4608, 3271, 4608, 3200, 2, 4608, 3129, 4551, 3072, 4480, 3072, 1, 2432, 3072, 3, 0, 2432, 3584, 2, 2361, 3584, 2304, 3641, 2304, 3712, 2, 2304, 3783, 2361, 3840, 2432, 3840, 1, 3968, 3840, 2, 4039, 3840, 4096, 3783, 4096, 3712, 2, 4096, 3641, 4039, 3584, 3968, 3584, 1, 2432, 3584, 3],
    destructive: &[],
};

static ARCHIVE_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1664, 2048, 2, 1593, 2048, 1536, 2105, 1536, 2176, 2, 1536, 2247, 1593, 2304, 1664, 2304, 1, 2432, 2304, 2, 2503, 2304, 2560, 2247, 2560, 2176, 2, 2560, 2105, 2503, 2048, 2432, 2048, 1, 1664, 2048, 3, 0, 256, 896, 2, 256, 684, 428, 512, 640, 512, 1, 3456, 512, 2, 3668, 512, 3840, 684, 3840, 896, 1, 3840, 1152, 2, 3840, 1319, 3733, 1461, 3584, 1514, 1, 3584, 2944, 2, 3584, 3297, 3297, 3584, 2944, 3584, 1, 1152, 3584, 2, 799, 3584, 512, 3297, 512, 2944, 1, 512, 1514, 2, 363, 1461, 256, 1319, 256, 1152, 1, 256, 896, 3, 0, 640, 768, 2, 569, 768, 512, 825, 512, 896, 1, 512, 1152, 2, 512, 1223, 569, 1280, 640, 1280, 1, 3456, 1280, 2, 3527, 1280, 3584, 1223, 3584, 1152, 1, 3584, 896, 2, 3584, 825, 3527, 768, 3456, 768, 1, 640, 768, 3, 0, 768, 1536, 1, 768, 2944, 2, 768, 3156, 940, 3328, 1152, 3328, 1, 2944, 3328, 2, 3156, 3328, 3328, 3156, 3328, 2944, 1, 3328, 1536, 1, 768, 1536, 3],
    destructive: &[],
};

static ARCHIVE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2176, 2560, 2, 2105, 2560, 2048, 2617, 2048, 2688, 2, 2048, 2759, 2105, 2816, 2176, 2816, 1, 2944, 2816, 2, 3015, 2816, 3072, 2759, 3072, 2688, 2, 3072, 2617, 3015, 2560, 2944, 2560, 1, 2176, 2560, 3, 0, 512, 1216, 2, 512, 969, 713, 768, 960, 768, 1, 4160, 768, 2, 4407, 768, 4608, 969, 4608, 1216, 1, 4608, 1600, 2, 4608, 1779, 4503, 1933, 4352, 2005, 1, 4352, 3584, 2, 4352, 4008, 4008, 4352, 3584, 4352, 1, 1536, 4352, 2, 1112, 4352, 768, 4008, 768, 3584, 1, 768, 2005, 2, 617, 1933, 512, 1779, 512, 1600, 1, 512, 1216, 3, 0, 960, 1024, 2, 854, 1024, 768, 1110, 768, 1216, 1, 768, 1600, 2, 768, 1706, 854, 1792, 960, 1792, 1, 4160, 1792, 2, 4266, 1792, 4352, 1706, 4352, 1600, 1, 4352, 1216, 2, 4352, 1110, 4266, 1024, 4160, 1024, 1, 960, 1024, 3, 0, 1024, 2048, 1, 1024, 3584, 2, 1024, 3867, 1253, 4096, 1536, 4096, 1, 3584, 4096, 2, 3867, 4096, 4096, 3867, 4096, 3584, 1, 4096, 2048, 1, 1024, 2048, 3],
    destructive: &[],
};

static ARCHIVE_32: Outline = Outline {
    grid: 32,
    ink: &[0, 3328, 3584, 2, 3187, 3584, 3072, 3699, 3072, 3840, 2, 3072, 3981, 3187, 4096, 3328, 4096, 1, 4864, 4096, 2, 5005, 4096, 5120, 3981, 5120, 3840, 2, 5120, 3699, 5005, 3584, 4864, 3584, 1, 3328, 3584, 3, 0, 768, 1536, 2, 768, 1112, 1112, 768, 1536, 768, 1, 6656, 768, 2, 7080, 768, 7424, 1112, 7424, 1536, 1, 7424, 2048, 2, 7424, 2275, 7325, 2480, 7168, 2620, 1, 7168, 6016, 2, 7168, 6794, 6538, 7424, 5760, 7424, 1, 2432, 7424, 2, 1654, 7424, 1024, 6794, 1024, 6016, 1, 1024, 2620, 2, 867, 2480, 768, 2275, 768, 2048, 1, 768, 1536, 3, 0, 1536, 2816, 1, 1536, 6016, 2, 1536, 6511, 1937, 6912, 2432, 6912, 1, 5760, 6912, 2, 6255, 6912, 6656, 6511, 6656, 6016, 1, 6656, 2816, 1, 1536, 2816, 3, 0, 1536, 1280, 2, 1395, 1280, 1280, 1395, 1280, 1536, 1, 1280, 2048, 2, 1280, 2189, 1395, 2304, 1536, 2304, 1, 6656, 2304, 2, 6797, 2304, 6912, 2189, 6912, 2048, 1, 6912, 1536, 2, 6912, 1395, 6797, 1280, 6656, 1280, 1, 1536, 1280, 3],
    destructive: &[],
};

static ARROW_DOWN_16: Outline = Outline {
    grid: 16,
    ink: &[0, 2176, 640, 2, 2176, 569, 2119, 512, 2048, 512, 2, 1977, 512, 1920, 569, 1920, 640, 1, 1920, 3122, 1, 991, 2090, 2, 944, 2038, 863, 2034, 810, 2081, 2, 758, 2128, 754, 2209, 801, 2262, 1, 1953, 3542, 2, 1977, 3569, 2012, 3584, 2048, 3584, 2, 2084, 3584, 2119, 3569, 2143, 3542, 1, 3295, 2262, 2, 3342, 2209, 3338, 2128, 3286, 2081, 2, 3233, 2034, 3152, 2038, 3105, 2090, 1, 2176, 3122, 1, 2176, 640, 3],
    destructive: &[],
};

static ARROW_DOWN_20: Outline = Outline {
    grid: 20,
    ink: &[0, 4318, 2774, 2, 4366, 2722, 4362, 2641, 4310, 2593, 2, 4257, 2546, 4176, 2549, 4129, 2602, 1, 2687, 4181, 1, 2687, 640, 2, 2687, 569, 2630, 512, 2559, 512, 2, 2489, 512, 2431, 569, 2431, 640, 1, 2431, 4180, 1, 991, 2602, 2, 943, 2549, 862, 2546, 810, 2593, 2, 757, 2641, 754, 2722, 801, 2774, 1, 2418, 4545, 2, 2451, 4581, 2493, 4601, 2538, 4606, 2, 2545, 4607, 2552, 4608, 2559, 4608, 2, 2566, 4608, 2573, 4607, 2580, 4606, 2, 2625, 4602, 2668, 4581, 2701, 4545, 1, 4318, 2774, 3],
    destructive: &[],
};

static ARROW_ENTER_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1664, 512, 2, 1593, 512, 1536, 569, 1536, 640, 2, 1536, 711, 1593, 768, 1664, 768, 1, 2944, 768, 2, 3156, 768, 3328, 940, 3328, 1152, 1, 3328, 2944, 2, 3328, 3156, 3156, 3328, 2944, 3328, 1, 1664, 3328, 2, 1593, 3328, 1536, 3385, 1536, 3456, 2, 1536, 3527, 1593, 3584, 1664, 3584, 1, 2944, 3584, 2, 3297, 3584, 3584, 3297, 3584, 2944, 1, 3584, 1152, 2, 3584, 799, 3297, 512, 2944, 512, 1, 1664, 512, 3, 0, 2523, 1957, 1, 1755, 1189, 2, 1705, 1140, 1623, 1140, 1573, 1189, 2, 1524, 1239, 1524, 1321, 1573, 1371, 1, 2123, 1920, 1, 384, 1920, 2, 313, 1920, 256, 1977, 256, 2048, 2, 256, 2119, 313, 2176, 384, 2176, 1, 2123, 2176, 1, 1573, 2725, 2, 1524, 2775, 1524, 2857, 1573, 2907, 2, 1623, 2956, 1705, 2956, 1755, 2907, 1, 2523, 2139, 2, 2572, 2089, 2572, 2007, 2523, 1957, 3],
    destructive: &[],
};

static ARROW_ENTER_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1920, 4352, 2, 1849, 4352, 1792, 4295, 1792, 4224, 2, 1792, 4153, 1849, 4096, 1920, 4096, 1, 3584, 4096, 2, 3867, 4096, 4096, 3867, 4096, 3584, 1, 4096, 1536, 2, 4096, 1253, 3867, 1024, 3584, 1024, 1, 1920, 1024, 2, 1849, 1024, 1792, 967, 1792, 896, 2, 1792, 825, 1849, 768, 1920, 768, 1, 3584, 768, 2, 4008, 768, 4352, 1112, 4352, 1536, 1, 4352, 3584, 2, 4352, 4008, 4008, 4352, 3584, 4352, 1, 1920, 4352, 3, 0, 1957, 1573, 2, 2007, 1524, 2089, 1524, 2139, 1573, 1, 3035, 2469, 2, 3084, 2519, 3084, 2601, 3035, 2651, 1, 2139, 3547, 2, 2089, 3596, 2007, 3596, 1957, 3547, 2, 1908, 3497, 1908, 3415, 1957, 3365, 1, 2635, 2688, 1, 384, 2688, 2, 313, 2688, 256, 2631, 256, 2560, 2, 256, 2489, 313, 2432, 384, 2432, 1, 2635, 2432, 1, 1957, 1755, 2, 1908, 1705, 1908, 1623, 1957, 1573, 3],
    destructive: &[],
};

static ARROW_EXIT_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1152, 512, 2, 799, 512, 512, 799, 512, 1152, 1, 512, 2944, 2, 512, 3297, 799, 3584, 1152, 3584, 1, 2688, 3584, 2, 2759, 3584, 2816, 3527, 2816, 3456, 2, 2816, 3385, 2759, 3328, 2688, 3328, 1, 1152, 3328, 2, 940, 3328, 768, 3156, 768, 2944, 1, 768, 1152, 2, 768, 940, 940, 768, 1152, 768, 1, 2688, 768, 2, 2759, 768, 2816, 711, 2816, 640, 2, 2816, 569, 2759, 512, 2688, 512, 1, 1152, 512, 3, 0, 3035, 1189, 2, 2985, 1140, 2903, 1140, 2853, 1189, 2, 2804, 1239, 2804, 1321, 2853, 1371, 1, 3403, 1920, 1, 1664, 1920, 2, 1593, 1920, 1536, 1977, 1536, 2048, 2, 1536, 2119, 1593, 2176, 1664, 2176, 1, 3403, 2176, 1, 2853, 2725, 2, 2804, 2775, 2804, 2857, 2853, 2907, 2, 2903, 2956, 2985, 2956, 3035, 2907, 1, 3803, 2139, 2, 3852, 2089, 3852, 2007, 3803, 1957, 1, 3035, 1189, 3],
    destructive: &[],
};

static ARROW_EXIT_20: Outline = Outline {
    grid: 20,
    ink: &[0, 3200, 4352, 2, 3271, 4352, 3328, 4295, 3328, 4224, 2, 3328, 4153, 3271, 4096, 3200, 4096, 1, 1536, 4096, 2, 1253, 4096, 1024, 3867, 1024, 3584, 1, 1024, 1536, 2, 1024, 1253, 1253, 1024, 1536, 1024, 1, 3200, 1024, 2, 3271, 1024, 3328, 967, 3328, 896, 2, 3328, 825, 3271, 768, 3200, 768, 1, 1536, 768, 2, 1112, 768, 768, 1112, 768, 1536, 1, 768, 3584, 2, 768, 4008, 1112, 4352, 1536, 4352, 1, 3200, 4352, 3, 0, 3493, 1573, 2, 3543, 1524, 3625, 1524, 3675, 1573, 1, 4571, 2469, 2, 4620, 2519, 4620, 2601, 4571, 2651, 1, 3675, 3547, 2, 3625, 3596, 3543, 3596, 3493, 3547, 2, 3444, 3497, 3444, 3415, 3493, 3365, 1, 4171, 2688, 1, 1920, 2688, 2, 1849, 2688, 1792, 2631, 1792, 2560, 2, 1792, 2489, 1849, 2432, 1920, 2432, 1, 4171, 2432, 1, 3493, 1755, 2, 3444, 1705, 3444, 1623, 3493, 1573, 3],
    destructive: &[],
};

static ARROW_LEFT_16: Outline = Outline {
    grid: 16,
    ink: &[0, 3456, 2176, 2, 3527, 2176, 3584, 2119, 3584, 2048, 2, 3584, 1977, 3527, 1920, 3456, 1920, 1, 974, 1920, 1, 2006, 991, 2, 2058, 944, 2062, 863, 2015, 810, 2, 1968, 758, 1887, 754, 1834, 801, 1, 554, 1953, 2, 527, 1977, 512, 2012, 512, 2048, 2, 512, 2084, 527, 2119, 554, 2143, 1, 1834, 3295, 2, 1887, 3342, 1968, 3338, 2015, 3286, 2, 2062, 3233, 2058, 3152, 2006, 3105, 1, 974, 2176, 1, 3456, 2176, 3],
    destructive: &[],
};

static ARROW_LEFT_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2345, 4318, 2, 2397, 4366, 2478, 4362, 2526, 4310, 2, 2573, 4257, 2569, 4176, 2517, 4129, 1, 938, 2687, 1, 4479, 2687, 2, 4550, 2687, 4607, 2630, 4607, 2559, 2, 4607, 2489, 4550, 2431, 4479, 2431, 1, 939, 2431, 1, 2517, 991, 2, 2569, 943, 2573, 862, 2526, 810, 2, 2478, 757, 2397, 754, 2345, 801, 1, 574, 2418, 2, 538, 2451, 518, 2493, 513, 2538, 2, 512, 2545, 511, 2552, 511, 2559, 2, 511, 2566, 512, 2573, 513, 2580, 2, 517, 2625, 538, 2668, 574, 2701, 1, 2345, 4318, 3],
    destructive: &[],
};

static ARROW_MINIMIZE_16: Outline = Outline {
    grid: 16,
    ink: &[0, 3547, 731, 2, 3596, 681, 3596, 599, 3547, 549, 2, 3497, 500, 3415, 500, 3365, 549, 1, 2560, 1355, 1, 2560, 896, 2, 2560, 825, 2503, 768, 2432, 768, 2, 2361, 768, 2304, 825, 2304, 896, 1, 2304, 1638, 2, 2304, 1723, 2373, 1792, 2458, 1792, 1, 3200, 1792, 2, 3271, 1792, 3328, 1735, 3328, 1664, 2, 3328, 1593, 3271, 1536, 3200, 1536, 1, 2741, 1536, 1, 3547, 731, 3, 0, 1664, 3328, 2, 1593, 3328, 1536, 3271, 1536, 3200, 1, 1536, 2741, 1, 731, 3547, 2, 681, 3596, 599, 3596, 549, 3547, 2, 500, 3497, 500, 3415, 549, 3365, 1, 1355, 2560, 1, 896, 2560, 2, 825, 2560, 768, 2503, 768, 2432, 2, 768, 2361, 825, 2304, 896, 2304, 1, 1638, 2304, 2, 1723, 2304, 1792, 2373, 1792, 2458, 1, 1792, 3200, 2, 1792, 3271, 1735, 3328, 1664, 3328, 3],
    destructive: &[],
};

static ARROW_MINIMIZE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2176, 2816, 2, 2247, 2816, 2304, 2873, 2304, 2944, 1, 2304, 4224, 2, 2304, 4295, 2247, 4352, 2176, 4352, 2, 2105, 4352, 2048, 4295, 2048, 4224, 1, 2048, 3253, 1, 731, 4570, 2, 681, 4620, 599, 4620, 550, 4570, 2, 500, 4521, 500, 4440, 550, 4390, 1, 1867, 3072, 1, 896, 3072, 2, 825, 3072, 768, 3015, 768, 2944, 2, 768, 2873, 825, 2816, 896, 2816, 1, 2176, 2816, 3, 0, 4390, 550, 2, 4440, 500, 4521, 500, 4570, 550, 2, 4620, 599, 4620, 681, 4570, 731, 1, 3253, 2048, 1, 4224, 2048, 2, 4295, 2048, 4352, 2105, 4352, 2176, 2, 4352, 2247, 4295, 2304, 4224, 2304, 1, 2944, 2304, 2, 2873, 2304, 2816, 2247, 2816, 2176, 1, 2816, 896, 2, 2816, 825, 2873, 768, 2944, 768, 2, 3015, 768, 3072, 825, 3072, 896, 1, 3072, 1867, 1, 4390, 550, 3],
    destructive: &[],
};

static ARROW_MINIMIZE_24: Outline = Outline {
    grid: 24,
    ink: &[0, 2624, 3328, 2, 2730, 3328, 2816, 3414, 2816, 3520, 1, 2816, 5440, 2, 2816, 5546, 2730, 5632, 2624, 5632, 2, 2518, 5632, 2432, 5546, 2432, 5440, 1, 2432, 3983, 1, 840, 5576, 2, 765, 5651, 643, 5651, 568, 5576, 2, 493, 5501, 493, 5379, 568, 5304, 1, 2160, 3712, 1, 704, 3712, 2, 598, 3712, 512, 3626, 512, 3520, 2, 512, 3414, 598, 3328, 704, 3328, 1, 2624, 3328, 3, 0, 5304, 568, 2, 5379, 493, 5501, 493, 5576, 568, 2, 5651, 643, 5651, 765, 5576, 840, 1, 3983, 2432, 1, 5440, 2432, 2, 5546, 2432, 5632, 2518, 5632, 2624, 2, 5632, 2730, 5546, 2816, 5440, 2816, 1, 3520, 2816, 2, 3414, 2816, 3328, 2730, 3328, 2624, 1, 3328, 704, 2, 3328, 598, 3414, 512, 3520, 512, 2, 3626, 512, 3712, 598, 3712, 704, 1, 3712, 2160, 1, 5304, 568, 3],
    destructive: &[],
};

static ARROW_MOVE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2651, 549, 2, 2627, 525, 2594, 512, 2560, 512, 2, 2526, 512, 2493, 525, 2469, 549, 1, 1829, 1189, 2, 1780, 1239, 1780, 1321, 1829, 1371, 2, 1879, 1420, 1961, 1420, 2011, 1371, 1, 2432, 949, 1, 2432, 1920, 2, 2432, 1991, 2489, 2048, 2560, 2048, 2, 2631, 2048, 2688, 1991, 2688, 1920, 1, 2688, 949, 1, 3109, 1371, 2, 3159, 1420, 3241, 1420, 3291, 1371, 2, 3340, 1321, 3340, 1239, 3291, 1189, 1, 2651, 549, 3, 0, 549, 2469, 2, 525, 2493, 512, 2526, 512, 2560, 2, 512, 2594, 525, 2627, 549, 2651, 1, 1189, 3291, 2, 1239, 3340, 1321, 3340, 1371, 3291, 2, 1420, 3241, 1420, 3159, 1371, 3109, 1, 949, 2688, 1, 1920, 2688, 2, 1991, 2688, 2048, 2631, 2048, 2560, 2, 2048, 2489, 1991, 2432, 1920, 2432, 1, 949, 2432, 1, 1371, 2011, 2, 1420, 1961, 1420, 1879, 1371, 1829, 2, 1321, 1780, 1239, 1780, 1189, 1829, 1, 549, 2469, 3, 0, 2560, 4608, 2, 2526, 4608, 2493, 4595, 2469, 4571, 1, 1829, 3931, 2, 1780, 3881, 1780, 3799, 1829, 3749, 2, 1879, 3700, 1961, 3700, 2011, 3749, 1, 2432, 4171, 1, 2432, 3200, 2, 2432, 3129, 2489, 3072, 2560, 3072, 2, 2631, 3072, 2688, 3129, 2688, 3200, 1, 2688, 4171, 1, 3109, 3749, 2, 3159, 3700, 3241, 3700, 3291, 3749, 2, 3340, 3799, 3340, 3881, 3291, 3931, 1, 2651, 4571, 2, 2627, 4595, 2594, 4608, 2560, 4608, 3, 0, 4571, 2651, 2, 4595, 2627, 4608, 2594, 4608, 2560, 2, 4608, 2526, 4595, 2493, 4571, 2469, 1, 3931, 1829, 2, 3881, 1780, 3799, 1780, 3749, 1829, 2, 3700, 1879, 3700, 1961, 3749, 2011, 1, 4171, 2432, 1, 3200, 2432, 2, 3129, 2432, 3072, 2489, 3072, 2560, 2, 3072, 2631, 3129, 2688, 3200, 2688, 1, 4171, 2688, 1, 3749, 3109, 2, 3700, 3159, 3700, 3241, 3749, 3291, 2, 3799, 3340, 3881, 3340, 3931, 3291, 1, 4571, 2651, 3],
    destructive: &[],
};

static ARROW_NEXT_16: Outline = Outline {
    grid: 16,
    ink: &[0, 933, 987, 2, 884, 937, 884, 855, 933, 805, 2, 983, 756, 1065, 756, 1115, 805, 1, 2267, 1957, 2, 2316, 2007, 2316, 2089, 2267, 2139, 1, 1115, 3291, 2, 1065, 3340, 983, 3340, 933, 3291, 2, 884, 3241, 884, 3159, 933, 3109, 1, 1995, 2048, 1, 933, 987, 3, 0, 3072, 896, 2, 3072, 825, 3015, 768, 2944, 768, 2, 2873, 768, 2816, 825, 2816, 896, 1, 2816, 3200, 2, 2816, 3271, 2873, 3328, 2944, 3328, 2, 3015, 3328, 3072, 3271, 3072, 3200, 1, 3072, 896, 3],
    destructive: &[],
};

static ARROW_NEXT_20: Outline = Outline {
    grid: 20,
    ink: &[0, 3456, 1280, 2, 3519, 1280, 3571, 1325, 3582, 1385, 1, 3584, 1408, 1, 3584, 3712, 2, 3584, 3783, 3527, 3840, 3456, 3840, 2, 3393, 3840, 3341, 3795, 3330, 3735, 1, 3328, 3712, 1, 3328, 1408, 2, 3328, 1337, 3385, 1280, 3456, 1280, 3, 0, 1445, 1317, 2, 1490, 1273, 1559, 1268, 1609, 1303, 1, 1627, 1317, 1, 2779, 2469, 2, 2823, 2514, 2828, 2583, 2793, 2633, 1, 2779, 2651, 1, 1627, 3803, 2, 1577, 3852, 1495, 3852, 1445, 3803, 2, 1401, 3758, 1396, 3689, 1431, 3639, 1, 1445, 3621, 1, 2507, 2560, 1, 1445, 1499, 2, 1396, 1449, 1396, 1367, 1445, 1317, 3],
    destructive: &[],
};

static ARROW_PREVIOUS_16: Outline = Outline {
    grid: 16,
    ink: &[0, 3163, 987, 2, 3212, 937, 3212, 855, 3163, 805, 2, 3113, 756, 3031, 756, 2981, 805, 1, 1829, 1957, 2, 1780, 2007, 1780, 2089, 1829, 2139, 1, 2981, 3291, 2, 3031, 3340, 3113, 3340, 3163, 3291, 2, 3212, 3241, 3212, 3159, 3163, 3109, 1, 2101, 2048, 1, 3163, 987, 3, 0, 1024, 896, 2, 1024, 825, 1081, 768, 1152, 768, 2, 1223, 768, 1280, 825, 1280, 896, 1, 1280, 3200, 2, 1280, 3271, 1223, 3328, 1152, 3328, 2, 1081, 3328, 1024, 3271, 1024, 3200, 1, 1024, 896, 3],
    destructive: &[],
};

static ARROW_PREVIOUS_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1536, 1280, 2, 1473, 1280, 1421, 1325, 1410, 1385, 1, 1408, 1408, 1, 1408, 3712, 2, 1408, 3783, 1465, 3840, 1536, 3840, 2, 1599, 3840, 1651, 3795, 1662, 3735, 1, 1664, 3712, 1, 1664, 1408, 2, 1664, 1337, 1607, 1280, 1536, 1280, 3, 0, 3547, 1317, 2, 3502, 1273, 3433, 1268, 3383, 1303, 1, 3365, 1317, 1, 2213, 2469, 2, 2169, 2514, 2164, 2583, 2199, 2633, 1, 2213, 2651, 1, 3365, 3803, 2, 3415, 3852, 3497, 3852, 3547, 3803, 2, 3591, 3758, 3596, 3689, 3561, 3639, 1, 3547, 3621, 1, 2485, 2560, 1, 3547, 1499, 2, 3596, 1449, 3596, 1367, 3547, 1317, 3],
    destructive: &[],
};

static ARROW_REDO_16: Outline = Outline {
    grid: 16,
    ink: &[0, 3328, 640, 2, 3328, 569, 3271, 512, 3200, 512, 2, 3129, 512, 3072, 569, 3072, 640, 1, 3072, 1624, 1, 2260, 812, 2, 1860, 412, 1212, 412, 812, 812, 2, 412, 1212, 412, 1860, 812, 2260, 1, 2098, 3547, 2, 2148, 3596, 2229, 3596, 2279, 3547, 2, 2329, 3497, 2329, 3415, 2279, 3365, 1, 993, 2079, 2, 693, 1779, 693, 1293, 993, 993, 2, 1293, 693, 1779, 693, 2079, 993, 1, 2878, 1792, 1, 1920, 1792, 2, 1849, 1792, 1792, 1849, 1792, 1920, 2, 1792, 1991, 1849, 2048, 1920, 2048, 1, 3174, 2048, 2, 3259, 2048, 3328, 1979, 3328, 1894, 1, 3328, 640, 3],
    destructive: &[],
};

static ARROW_REDO_20: Outline = Outline {
    grid: 20,
    ink: &[0, 3841, 640, 2, 3841, 569, 3898, 512, 3969, 512, 2, 4039, 512, 4097, 569, 4097, 640, 1, 4097, 1894, 2, 4097, 1979, 4028, 2048, 3943, 2048, 1, 2689, 2048, 2, 2618, 2048, 2561, 1991, 2561, 1920, 2, 2561, 1849, 2618, 1792, 2689, 1792, 1, 3609, 1792, 1, 2720, 1019, 2, 2293, 648, 1646, 693, 1275, 1120, 2, 904, 1547, 949, 2194, 1376, 2565, 1, 3468, 4383, 2, 3522, 4430, 3527, 4511, 3481, 4564, 2, 3434, 4617, 3354, 4623, 3300, 4577, 1, 1208, 2758, 2, 675, 2294, 618, 1486, 1082, 952, 2, 1546, 419, 2354, 362, 2888, 826, 1, 3841, 1654, 1, 3841, 640, 3],
    destructive: &[],
};

static ARROW_REPLY_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1627, 933, 2, 1676, 983, 1676, 1065, 1627, 1115, 1, 949, 1792, 1, 2176, 1792, 2, 2954, 1792, 3584, 2422, 3584, 3200, 2, 3584, 3271, 3527, 3328, 3456, 3328, 2, 3385, 3328, 3328, 3271, 3328, 3200, 2, 3328, 2564, 2812, 2048, 2176, 2048, 1, 949, 2048, 1, 1627, 2725, 2, 1676, 2775, 1676, 2857, 1627, 2907, 2, 1577, 2956, 1495, 2956, 1445, 2907, 1, 549, 2011, 2, 500, 1961, 500, 1879, 549, 1829, 1, 1445, 933, 2, 1495, 884, 1577, 884, 1627, 933, 3],
    destructive: &[],
};

static ARROW_REPLY_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1883, 933, 2, 1932, 983, 1932, 1065, 1883, 1115, 1, 949, 2048, 1, 2688, 2048, 2, 3748, 2048, 4608, 2908, 4608, 3968, 2, 4608, 4039, 4551, 4096, 4480, 4096, 2, 4409, 4096, 4352, 4039, 4352, 3968, 2, 4352, 3049, 3607, 2304, 2688, 2304, 1, 949, 2304, 1, 1883, 3237, 2, 1932, 3287, 1932, 3369, 1883, 3419, 2, 1833, 3468, 1751, 3468, 1701, 3419, 1, 549, 2267, 2, 500, 2217, 500, 2135, 549, 2085, 1, 1701, 933, 2, 1751, 884, 1833, 884, 1883, 933, 3],
    destructive: &[],
};

static ARROW_RESET_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1499, 677, 2, 1548, 727, 1548, 809, 1499, 859, 1, 1077, 1280, 1, 2816, 1280, 2, 3664, 1280, 4352, 1968, 4352, 2816, 2, 4352, 3664, 3664, 4352, 2816, 4352, 2, 1968, 4352, 1280, 3664, 1280, 2816, 2, 1280, 2745, 1337, 2688, 1408, 2688, 2, 1479, 2688, 1536, 2745, 1536, 2816, 2, 1536, 3523, 2109, 4096, 2816, 4096, 2, 3523, 4096, 4096, 3523, 4096, 2816, 2, 4096, 2109, 3523, 1536, 2816, 1536, 1, 1077, 1536, 1, 1499, 1957, 2, 1548, 2007, 1548, 2089, 1499, 2139, 2, 1449, 2188, 1367, 2188, 1317, 2139, 1, 677, 1499, 2, 628, 1449, 628, 1367, 677, 1317, 1, 1317, 677, 2, 1367, 628, 1449, 628, 1499, 677, 3],
    destructive: &[],
};

static ARROW_RIGHT_16: Outline = Outline {
    grid: 16,
    ink: &[0, 640, 1920, 2, 569, 1920, 512, 1977, 512, 2048, 2, 512, 2119, 569, 2176, 640, 2176, 1, 3122, 2176, 1, 2090, 3105, 2, 2038, 3152, 2034, 3233, 2081, 3286, 2, 2128, 3338, 2209, 3342, 2262, 3295, 1, 3542, 2143, 2, 3569, 2119, 3584, 2084, 3584, 2048, 2, 3584, 2012, 3569, 1977, 3542, 1953, 1, 2262, 801, 2, 2209, 754, 2128, 758, 2081, 810, 2, 2034, 863, 2038, 944, 2090, 991, 1, 3122, 1920, 1, 640, 1920, 3],
    destructive: &[],
};

static ARROW_RIGHT_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2774, 801, 2, 2722, 754, 2641, 757, 2593, 810, 2, 2546, 862, 2549, 943, 2602, 991, 1, 4181, 2432, 1, 640, 2432, 2, 569, 2432, 512, 2489, 512, 2560, 2, 512, 2631, 569, 2688, 640, 2688, 1, 4180, 2688, 1, 2602, 4129, 2, 2549, 4176, 2546, 4257, 2593, 4310, 2, 2641, 4362, 2722, 4366, 2774, 4318, 1, 4545, 2701, 2, 4581, 2669, 4601, 2626, 4606, 2582, 2, 4607, 2575, 4608, 2567, 4608, 2560, 2, 4608, 2553, 4607, 2546, 4606, 2540, 2, 4602, 2495, 4581, 2451, 4545, 2418, 1, 2774, 801, 3],
    destructive: &[],
};

static ARROW_ROTATE_CLOCKWISE_16: Outline = Outline {
    grid: 16,
    ink: &[0, 2048, 768, 2, 1341, 768, 768, 1341, 768, 2048, 2, 768, 2119, 711, 2176, 640, 2176, 2, 569, 2176, 512, 2119, 512, 2048, 2, 512, 1200, 1200, 512, 2048, 512, 2, 2896, 512, 3584, 1200, 3584, 2048, 2, 3584, 2507, 3383, 2919, 3064, 3200, 1, 3328, 3200, 2, 3399, 3200, 3456, 3257, 3456, 3328, 2, 3456, 3399, 3399, 3456, 3328, 3456, 1, 2688, 3456, 2, 2617, 3456, 2560, 3399, 2560, 3328, 1, 2560, 3305, 2, 2560, 3303, 2560, 3302, 2560, 3300, 1, 2560, 2688, 2, 2560, 2617, 2617, 2560, 2688, 2560, 2, 2759, 2560, 2816, 2617, 2816, 2688, 1, 2816, 3072, 2, 3127, 2838, 3328, 2467, 3328, 2048, 2, 3328, 1341, 2755, 768, 2048, 768, 3, 0, 1536, 2048, 2, 1536, 1765, 1765, 1536, 2048, 1536, 2, 2331, 1536, 2560, 1765, 2560, 2048, 2, 2560, 2331, 2331, 2560, 2048, 2560, 2, 1765, 2560, 1536, 2331, 1536, 2048, 3, 0, 2048, 1792, 2, 1907, 1792, 1792, 1907, 1792, 2048, 2, 1792, 2189, 1907, 2304, 2048, 2304, 2, 2189, 2304, 2304, 2189, 2304, 2048, 2, 2304, 1907, 2189, 1792, 2048, 1792, 3],
    destructive: &[],
};

static ARROW_ROTATE_CLOCKWISE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2560, 768, 2, 3550, 768, 4352, 1570, 4352, 2560, 2, 4352, 3212, 4003, 3783, 3482, 4096, 1, 4096, 4096, 2, 4167, 4096, 4224, 4153, 4224, 4224, 2, 4224, 4295, 4167, 4352, 4096, 4352, 1, 3200, 4352, 2, 3129, 4352, 3072, 4295, 3072, 4224, 1, 3072, 3328, 2, 3072, 3257, 3129, 3200, 3200, 3200, 2, 3271, 3200, 3328, 3257, 3328, 3328, 1, 3328, 3889, 2, 3787, 3623, 4096, 3128, 4096, 2560, 2, 4096, 1712, 3408, 1024, 2560, 1024, 2, 1712, 1024, 1024, 1712, 1024, 2560, 2, 1024, 2631, 967, 2688, 896, 2688, 2, 825, 2688, 768, 2631, 768, 2560, 2, 768, 1570, 1570, 768, 2560, 768, 3, 0, 2560, 2048, 2, 2843, 2048, 3072, 2277, 3072, 2560, 2, 3072, 2843, 2843, 3072, 2560, 3072, 2, 2277, 3072, 2048, 2843, 2048, 2560, 2, 2048, 2277, 2277, 2048, 2560, 2048, 3, 0, 2560, 2304, 2, 2419, 2304, 2304, 2419, 2304, 2560, 2, 2304, 2701, 2419, 2816, 2560, 2816, 2, 2701, 2816, 2816, 2701, 2816, 2560, 2, 2816, 2419, 2701, 2304, 2560, 2304, 3],
    destructive: &[],
};

static ARROW_ROTATE_CLOCKWISE_32: Outline = Outline {
    grid: 32,
    ink: &[0, 4096, 768, 2, 5934, 768, 7424, 2258, 7424, 4096, 2, 7424, 5282, 6803, 6323, 5869, 6912, 1, 6912, 6912, 2, 7053, 6912, 7168, 7027, 7168, 7168, 2, 7168, 7309, 7053, 7424, 6912, 7424, 1, 5376, 7424, 2, 5235, 7424, 5120, 7309, 5120, 7168, 1, 5120, 5632, 2, 5120, 5491, 5235, 5376, 5376, 5376, 2, 5517, 5376, 5632, 5491, 5632, 5632, 1, 5632, 6455, 2, 6402, 5953, 6912, 5084, 6912, 4096, 2, 6912, 2541, 5651, 1280, 4096, 1280, 2, 2541, 1280, 1280, 2541, 1280, 4096, 2, 1280, 4237, 1165, 4352, 1024, 4352, 2, 883, 4352, 768, 4237, 768, 4096, 2, 768, 2258, 2258, 768, 4096, 768, 3, 0, 4096, 3072, 2, 4662, 3072, 5120, 3530, 5120, 4096, 2, 5120, 4662, 4662, 5120, 4096, 5120, 2, 3530, 5120, 3072, 4662, 3072, 4096, 2, 3072, 3530, 3530, 3072, 4096, 3072, 3, 0, 4096, 3584, 2, 3813, 3584, 3584, 3813, 3584, 4096, 2, 3584, 4379, 3813, 4608, 4096, 4608, 2, 4379, 4608, 4608, 4379, 4608, 4096, 2, 4608, 3813, 4379, 3584, 4096, 3584, 3],
    destructive: &[],
};

static ARROW_SWAP_16: Outline = Outline {
    grid: 16,
    ink: &[0, 2651, 421, 2, 2601, 372, 2519, 372, 2469, 421, 2, 2420, 471, 2420, 553, 2469, 603, 1, 2891, 1024, 1, 896, 1024, 2, 825, 1024, 768, 1081, 768, 1152, 2, 768, 1223, 825, 1280, 896, 1280, 1, 2891, 1280, 1, 2469, 1701, 2, 2420, 1751, 2420, 1833, 2469, 1883, 2, 2519, 1932, 2601, 1932, 2651, 1883, 1, 3291, 1243, 2, 3340, 1193, 3340, 1111, 3291, 1061, 1, 2651, 421, 3, 0, 1627, 2395, 2, 1676, 2345, 1676, 2263, 1627, 2213, 2, 1577, 2164, 1495, 2164, 1445, 2213, 1, 805, 2853, 2, 756, 2903, 756, 2985, 805, 3035, 1, 1445, 3675, 2, 1495, 3724, 1577, 3724, 1627, 3675, 2, 1676, 3625, 1676, 3543, 1627, 3493, 1, 1205, 3072, 1, 3200, 3072, 2, 3271, 3072, 3328, 3015, 3328, 2944, 2, 3328, 2873, 3271, 2816, 3200, 2816, 1, 1205, 2816, 1, 1627, 2395, 3],
    destructive: &[],
};

static ARROW_SWAP_20: Outline = Outline {
    grid: 20,
    ink: &[0, 3109, 805, 2, 3159, 756, 3241, 756, 3291, 805, 1, 4059, 1573, 2, 4108, 1623, 4108, 1705, 4059, 1755, 1, 3291, 2523, 2, 3241, 2572, 3159, 2572, 3109, 2523, 2, 3060, 2473, 3060, 2391, 3109, 2341, 1, 3659, 1792, 1, 1152, 1792, 2, 1081, 1792, 1024, 1735, 1024, 1664, 2, 1024, 1593, 1081, 1536, 1152, 1536, 1, 3659, 1536, 1, 3109, 987, 2, 3060, 937, 3060, 855, 3109, 805, 3, 0, 2011, 2597, 2, 2060, 2647, 2060, 2729, 2011, 2779, 1, 1461, 3328, 1, 3968, 3328, 2, 4039, 3328, 4096, 3385, 4096, 3456, 2, 4096, 3527, 4039, 3584, 3968, 3584, 1, 1461, 3584, 1, 2011, 4133, 2, 2060, 4183, 2060, 4265, 2011, 4315, 2, 1961, 4364, 1879, 4364, 1829, 4315, 1, 1061, 3547, 2, 1012, 3497, 1012, 3415, 1061, 3365, 1, 1829, 2597, 2, 1879, 2548, 1961, 2548, 2011, 2597, 3],
    destructive: &[],
};

static ARROW_UNDO_16: Outline = Outline {
    grid: 16,
    ink: &[0, 768, 640, 2, 768, 569, 825, 512, 896, 512, 2, 967, 512, 1024, 569, 1024, 640, 1, 1024, 1624, 1, 1836, 812, 2, 2236, 412, 2884, 412, 3284, 812, 2, 3684, 1212, 3684, 1860, 3284, 2260, 1, 1998, 3547, 2, 1948, 3596, 1866, 3596, 1816, 3547, 2, 1767, 3497, 1767, 3415, 1816, 3365, 1, 3103, 2079, 2, 3403, 1779, 3403, 1293, 3103, 993, 2, 2803, 693, 2317, 693, 2017, 993, 1, 1218, 1792, 1, 2176, 1792, 2, 2247, 1792, 2304, 1849, 2304, 1920, 2, 2304, 1991, 2247, 2048, 2176, 2048, 1, 922, 2048, 2, 837, 2048, 768, 1979, 768, 1894, 1, 768, 640, 3],
    destructive: &[],
};

static ARROW_UNDO_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1280, 640, 2, 1280, 569, 1223, 512, 1152, 512, 2, 1081, 512, 1024, 569, 1024, 640, 1, 1024, 1894, 2, 1024, 1979, 1093, 2048, 1178, 2048, 1, 2432, 2048, 2, 2503, 2048, 2560, 1991, 2560, 1920, 2, 2560, 1849, 2503, 1792, 2432, 1792, 1, 1512, 1792, 1, 2401, 1019, 2, 2828, 648, 3475, 693, 3846, 1120, 2, 4217, 1547, 4171, 2194, 3745, 2565, 1, 1653, 4383, 2, 1599, 4430, 1594, 4511, 1640, 4564, 2, 1686, 4617, 1767, 4623, 1821, 4577, 1, 3913, 2758, 2, 4446, 2294, 4503, 1486, 4039, 952, 2, 3575, 419, 2767, 362, 2233, 826, 1, 1280, 1654, 1, 1280, 640, 3],
    destructive: &[],
};

static ARROW_UP_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1920, 3456, 2, 1920, 3527, 1977, 3584, 2048, 3584, 2, 2119, 3584, 2176, 3527, 2176, 3456, 1, 2176, 974, 1, 3105, 2006, 2, 3152, 2058, 3233, 2062, 3286, 2015, 2, 3338, 1968, 3342, 1887, 3295, 1834, 1, 2143, 554, 2, 2119, 527, 2084, 512, 2048, 512, 2, 2012, 512, 1977, 527, 1953, 554, 1, 801, 1834, 2, 754, 1887, 758, 1968, 810, 2015, 2, 863, 2062, 944, 2058, 991, 2006, 1, 1920, 974, 1, 1920, 3456, 3],
    destructive: &[],
};

static ARROW_UP_20: Outline = Outline {
    grid: 20,
    ink: &[0, 802, 2345, 2, 754, 2397, 758, 2478, 810, 2526, 2, 862, 2574, 943, 2570, 991, 2518, 1, 2432, 939, 1, 2432, 4479, 2, 2432, 4550, 2490, 4607, 2561, 4607, 2, 2631, 4607, 2689, 4550, 2689, 4479, 1, 2689, 940, 1, 4129, 2518, 2, 4177, 2570, 4258, 2574, 4310, 2526, 2, 4362, 2478, 4366, 2397, 4318, 2345, 1, 2702, 575, 2, 2669, 539, 2626, 518, 2582, 513, 2, 2575, 512, 2568, 512, 2561, 512, 2, 2554, 512, 2547, 512, 2540, 513, 2, 2495, 518, 2452, 538, 2418, 575, 1, 802, 2345, 3],
    destructive: &[],
};

static ATTACH_16: Outline = Outline {
    grid: 16,
    ink: &[0, 584, 2042, 2, 584, 2112, 642, 2170, 712, 2170, 2, 745, 2170, 778, 2157, 803, 2132, 1, 1979, 955, 2, 2104, 830, 2268, 768, 2432, 768, 2, 2786, 768, 3072, 1054, 3072, 1408, 2, 3072, 1572, 3010, 1736, 2885, 1861, 1, 1527, 3218, 2, 1477, 3268, 1412, 3293, 1346, 3293, 2, 1205, 3293, 1090, 3178, 1090, 3037, 2, 1090, 2972, 1115, 2906, 1165, 2856, 1, 2523, 1499, 2, 2548, 1474, 2560, 1441, 2560, 1408, 2, 2560, 1337, 2503, 1280, 2432, 1280, 2, 2399, 1280, 2367, 1293, 2341, 1317, 1, 984, 2675, 2, 884, 2775, 834, 2906, 834, 3037, 2, 834, 3320, 1063, 3549, 1346, 3549, 2, 1477, 3549, 1608, 3499, 1708, 3399, 1, 3065, 2042, 2, 3240, 1867, 3328, 1637, 3328, 1408, 2, 3328, 913, 2927, 512, 2432, 512, 2, 2202, 512, 1973, 600, 1798, 774, 1, 622, 1951, 2, 597, 1976, 584, 2009, 584, 2042, 3],
    destructive: &[],
};

static ATTACH_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1236, 2684, 1, 2684, 1236, 2, 2984, 936, 3470, 936, 3770, 1236, 2, 4070, 1536, 4070, 2022, 3770, 2322, 1, 2051, 4042, 2, 1901, 4192, 1658, 4192, 1508, 4042, 2, 1358, 3892, 1358, 3649, 1508, 3499, 1, 3046, 1960, 2, 3096, 1910, 3096, 1829, 3046, 1779, 2, 2996, 1729, 2915, 1729, 2865, 1779, 1, 1327, 3318, 2, 1077, 3568, 1077, 3973, 1327, 4223, 2, 1576, 4473, 1982, 4473, 2232, 4223, 1, 3951, 2503, 2, 4351, 2103, 4351, 1455, 3951, 1055, 2, 3551, 655, 2903, 655, 2503, 1055, 1, 1055, 2503, 2, 1005, 2553, 1005, 2634, 1055, 2684, 2, 1105, 2734, 1186, 2734, 1236, 2684, 3],
    destructive: &[],
};

static AUTO_FIT_WIDTH_20: Outline = Outline {
    grid: 20,
    ink: &[0, 4608, 1024, 2, 4608, 953, 4551, 896, 4480, 896, 2, 4409, 896, 4352, 953, 4352, 1024, 1, 4352, 3840, 2, 4352, 3911, 4409, 3968, 4480, 3968, 2, 4551, 3968, 4608, 3911, 4608, 3840, 1, 4608, 1024, 3, 0, 768, 1024, 2, 768, 953, 711, 896, 640, 896, 2, 569, 896, 512, 953, 512, 1024, 1, 512, 3840, 2, 512, 3911, 569, 3968, 640, 3968, 2, 711, 3968, 768, 3911, 768, 3840, 1, 768, 1024, 3, 0, 3803, 2341, 2, 3852, 2391, 3852, 2473, 3803, 2523, 1, 3291, 3035, 2, 3241, 3084, 3159, 3084, 3109, 3035, 2, 3060, 2985, 3060, 2903, 3109, 2853, 1, 3403, 2560, 1, 1717, 2560, 1, 2011, 2853, 2, 2060, 2903, 2060, 2985, 2011, 3035, 2, 1961, 3084, 1879, 3084, 1829, 3035, 1, 1317, 2523, 2, 1268, 2473, 1268, 2391, 1317, 2341, 1, 1829, 1829, 2, 1879, 1780, 1961, 1780, 2011, 1829, 2, 2060, 1879, 2060, 1961, 2011, 2011, 1, 1717, 2304, 1, 3403, 2304, 1, 3109, 2011, 2, 3060, 1961, 3060, 1879, 3109, 1829, 2, 3159, 1780, 3241, 1780, 3291, 1829, 1, 3803, 2341, 3],
    destructive: &[],
};

static AUTO_FIT_WIDTH_32: Outline = Outline {
    grid: 32,
    ink: &[0, 1024, 1536, 2, 1165, 1536, 1280, 1651, 1280, 1792, 1, 1280, 6400, 2, 1280, 6541, 1165, 6656, 1024, 6656, 2, 883, 6656, 768, 6541, 768, 6400, 1, 768, 1792, 2, 768, 1651, 883, 1536, 1024, 1536, 3, 0, 7168, 1536, 2, 7309, 1536, 7424, 1651, 7424, 1792, 1, 7424, 6400, 2, 7424, 6541, 7309, 6656, 7168, 6656, 2, 7027, 6656, 6912, 6541, 6912, 6400, 1, 6912, 1792, 2, 6912, 1651, 7027, 1536, 7168, 1536, 3, 0, 4939, 2891, 2, 5039, 2791, 5201, 2791, 5301, 2891, 1, 6325, 3915, 2, 6419, 4009, 6424, 4157, 6343, 4258, 1, 6325, 4277, 1, 5301, 5301, 1, 5282, 5319, 2, 5181, 5400, 5033, 5395, 4939, 5301, 2, 4845, 5207, 4840, 5059, 4921, 4958, 1, 4939, 4939, 1, 5526, 4352, 1, 2666, 4352, 1, 3253, 4939, 2, 3353, 5039, 3353, 5201, 3253, 5301, 2, 3153, 5401, 2991, 5401, 2891, 5301, 1, 1867, 4277, 1, 1850, 4258, 2, 1813, 4213, 1792, 4155, 1792, 4096, 2, 1792, 4028, 1819, 3963, 1867, 3915, 1, 2891, 2891, 1, 2910, 2873, 2, 3011, 2792, 3159, 2797, 3253, 2891, 2, 3347, 2985, 3352, 3133, 3271, 3234, 1, 3253, 3253, 1, 2666, 3840, 1, 5526, 3840, 1, 4939, 3253, 2, 4839, 3153, 4839, 2991, 4939, 2891, 3],
    destructive: &[],
};

static BOOK_OPEN_16: Outline = Outline {
    grid: 16,
    ink: &[0, 640, 512, 2, 428, 512, 256, 684, 256, 896, 1, 256, 3200, 2, 256, 3412, 428, 3584, 640, 3584, 1, 1536, 3584, 2, 1745, 3584, 1931, 3483, 2048, 3328, 2, 2165, 3483, 2351, 3584, 2560, 3584, 1, 3456, 3584, 2, 3668, 3584, 3840, 3412, 3840, 3200, 1, 3840, 896, 2, 3840, 684, 3668, 512, 3456, 512, 1, 2560, 512, 2, 2351, 512, 2165, 613, 2048, 768, 2, 1931, 613, 1745, 512, 1536, 512, 1, 640, 512, 3, 0, 1920, 1152, 1, 1920, 2944, 2, 1920, 3156, 1748, 3328, 1536, 3328, 1, 640, 3328, 2, 569, 3328, 512, 3271, 512, 3200, 1, 512, 896, 2, 512, 825, 569, 768, 640, 768, 1, 1536, 768, 2, 1748, 768, 1920, 940, 1920, 1152, 3, 0, 2176, 2944, 1, 2176, 1152, 2, 2176, 940, 2348, 768, 2560, 768, 1, 3456, 768, 2, 3527, 768, 3584, 825, 3584, 896, 1, 3584, 3200, 2, 3584, 3271, 3527, 3328, 3456, 3328, 1, 2560, 3328, 2, 2348, 3328, 2176, 3156, 2176, 2944, 3],
    destructive: &[],
};

static BOOK_OPEN_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2560, 4096, 2, 2443, 4251, 2257, 4352, 2048, 4352, 1, 896, 4352, 2, 684, 4352, 512, 4180, 512, 3968, 1, 512, 1152, 2, 512, 940, 684, 768, 896, 768, 1, 2048, 768, 2, 2257, 768, 2443, 869, 2560, 1024, 2, 2677, 869, 2863, 768, 3072, 768, 1, 4224, 768, 2, 4436, 768, 4608, 940, 4608, 1152, 1, 4608, 3968, 2, 4608, 4180, 4436, 4352, 4224, 4352, 1, 3072, 4352, 2, 2863, 4352, 2677, 4251, 2560, 4096, 3, 0, 768, 1152, 1, 768, 3968, 2, 768, 4039, 825, 4096, 896, 4096, 1, 2048, 4096, 2, 2260, 4096, 2432, 3924, 2432, 3712, 1, 2432, 1408, 2, 2432, 1196, 2260, 1024, 2048, 1024, 1, 896, 1024, 2, 825, 1024, 768, 1081, 768, 1152, 3, 0, 2688, 3712, 2, 2688, 3924, 2860, 4096, 3072, 4096, 1, 4224, 4096, 2, 4295, 4096, 4352, 4039, 4352, 3968, 1, 4352, 1152, 2, 4352, 1081, 4295, 1024, 4224, 1024, 1, 3072, 1024, 2, 2860, 1024, 2688, 1196, 2688, 1408, 1, 2688, 3712, 3],
    destructive: &[],
};

static BOOK_OPEN_32: Outline = Outline {
    grid: 32,
    ink: &[0, 4096, 6740, 2, 3885, 7001, 3562, 7168, 3200, 7168, 1, 1024, 7168, 2, 741, 7168, 512, 6939, 512, 6656, 1, 512, 1536, 2, 512, 1253, 741, 1024, 1024, 1024, 1, 3200, 1024, 2, 3562, 1024, 3885, 1191, 4096, 1452, 2, 4307, 1191, 4630, 1024, 4992, 1024, 1, 7168, 1024, 2, 7451, 1024, 7680, 1253, 7680, 1536, 1, 7680, 6656, 2, 7680, 6939, 7451, 7168, 7168, 7168, 1, 4992, 7168, 2, 4630, 7168, 4307, 7001, 4096, 6740, 3, 0, 4352, 2176, 1, 4352, 6016, 2, 4352, 6369, 4639, 6656, 4992, 6656, 1, 7168, 6656, 1, 7168, 1536, 1, 4992, 1536, 2, 4639, 1536, 4352, 1823, 4352, 2176, 3, 0, 3840, 2176, 2, 3840, 1823, 3553, 1536, 3200, 1536, 1, 1024, 1536, 1, 1024, 6656, 1, 3200, 6656, 2, 3553, 6656, 3840, 6369, 3840, 6016, 1, 3840, 2176, 3],
    destructive: &[],
};

static BROOM_16: Outline = Outline {
    grid: 16,
    ink: &[0, 3803, 293, 2, 3753, 244, 3671, 244, 3622, 293, 1, 2426, 1489, 2, 2054, 1207, 1528, 1249, 1191, 1585, 1, 1016, 1748, 1, 331, 2059, 2, 293, 2077, 266, 2112, 258, 2153, 2, 251, 2194, 264, 2237, 293, 2267, 1, 1829, 3803, 2, 1859, 3832, 1902, 3845, 1943, 3838, 2, 1984, 3830, 2019, 3803, 2037, 3765, 1, 2347, 3082, 1, 2522, 2907, 2, 2862, 2567, 2890, 2040, 2607, 1670, 1, 3803, 475, 2, 3852, 425, 3852, 343, 3803, 293, 3, 0, 1060, 2009, 1, 2087, 3036, 1, 1880, 3491, 1, 605, 2216, 1, 1060, 2009, 3, 0, 2240, 2827, 1, 1272, 1859, 1, 1367, 1770, 1, 1370, 1767, 2, 1643, 1495, 2074, 1487, 2341, 1755, 2, 2611, 2024, 2611, 2456, 2341, 2726, 1, 2240, 2827, 3],
    destructive: &[],
};

static BROOM_20: Outline = Outline {
    grid: 20,
    ink: &[0, 4585, 558, 2, 4635, 608, 4635, 690, 4585, 740, 1, 3222, 2102, 2, 3585, 2554, 3556, 3217, 3137, 3636, 1, 2967, 3806, 1, 2432, 4697, 2, 2412, 4731, 2377, 4754, 2338, 4758, 2, 2299, 4763, 2260, 4750, 2232, 4722, 1, 421, 2912, 2, 394, 2884, 380, 2845, 385, 2806, 2, 390, 2766, 412, 2732, 446, 2711, 1, 1338, 2177, 1, 1508, 2007, 2, 1927, 1587, 2589, 1559, 3041, 1921, 1, 4404, 558, 2, 4454, 509, 4535, 509, 4585, 558, 3, 0, 1598, 2278, 1, 2865, 3545, 1, 2956, 3455, 2, 3306, 3105, 3306, 2538, 2956, 2188, 2, 2606, 1838, 2039, 1838, 1689, 2188, 1, 1598, 2278, 3, 0, 1397, 2439, 1, 718, 2847, 1, 2297, 4425, 1, 2704, 3746, 1, 1397, 2439, 3],
    destructive: &[],
};

static CERTIFICATE_16: Outline = Outline {
    grid: 16,
    ink: &[0, 256, 1024, 2, 256, 741, 485, 512, 768, 512, 1, 3328, 512, 2, 3611, 512, 3840, 741, 3840, 1024, 1, 3840, 2560, 2, 3840, 2843, 3611, 3072, 3328, 3072, 1, 1792, 3072, 1, 1792, 2981, 2, 1837, 2930, 1877, 2875, 1911, 2816, 1, 3328, 2816, 2, 3469, 2816, 3584, 2701, 3584, 2560, 1, 3584, 1024, 2, 3584, 883, 3469, 768, 3328, 768, 1, 768, 768, 2, 627, 768, 512, 883, 512, 1024, 1, 512, 1417, 2, 416, 1473, 329, 1544, 256, 1627, 1, 256, 1024, 3, 0, 1701, 1536, 2, 1543, 1396, 1341, 1305, 1119, 1284, 2, 1129, 1282, 1141, 1280, 1152, 1280, 1, 2944, 1280, 2, 3015, 1280, 3072, 1337, 3072, 1408, 2, 3072, 1479, 3015, 1536, 2944, 1536, 1, 1701, 1536, 3, 0, 2176, 2048, 2, 2105, 2048, 2048, 2105, 2048, 2176, 2, 2048, 2247, 2105, 2304, 2176, 2304, 1, 2944, 2304, 2, 3015, 2304, 3072, 2247, 3072, 2176, 2, 3072, 2105, 3015, 2048, 2944, 2048, 1, 2176, 2048, 3, 0, 1792, 2304, 2, 1792, 2728, 1448, 3072, 1024, 3072, 2, 600, 3072, 256, 2728, 256, 2304, 2, 256, 1880, 600, 1536, 1024, 1536, 2, 1448, 1536, 1792, 1880, 1792, 2304, 3, 0, 512, 3185, 1, 512, 3712, 2, 512, 3735, 518, 3758, 530, 3778, 2, 542, 3798, 559, 3814, 580, 3825, 2, 598, 3835, 619, 3840, 640, 3840, 2, 665, 3840, 690, 3832, 711, 3818, 1, 1024, 3610, 1, 1337, 3818, 2, 1356, 3831, 1379, 3839, 1402, 3840, 2, 1425, 3841, 1448, 3836, 1468, 3825, 2, 1489, 3814, 1506, 3798, 1518, 3778, 2, 1530, 3758, 1536, 3735, 1536, 3712, 1, 1536, 3185, 2, 1385, 3273, 1211, 3328, 1024, 3328, 2, 837, 3328, 663, 3273, 512, 3185, 3],
    destructive: &[],
};

static CERTIFICATE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1024, 768, 2, 741, 768, 512, 997, 512, 1280, 1, 512, 2220, 2, 585, 2130, 671, 2051, 768, 1986, 1, 768, 1280, 2, 768, 1139, 883, 1024, 1024, 1024, 1, 4096, 1024, 2, 4237, 1024, 4352, 1139, 4352, 1280, 1, 4352, 3328, 2, 4352, 3469, 4237, 3584, 4096, 3584, 1, 2366, 3584, 2, 2347, 3613, 2326, 3641, 2304, 3668, 1, 2304, 3840, 1, 4096, 3840, 2, 4379, 3840, 4608, 3611, 4608, 3328, 1, 4608, 1280, 2, 4608, 997, 4379, 768, 4096, 768, 1, 1024, 768, 3, 0, 1280, 1664, 2, 1280, 1593, 1337, 1536, 1408, 1536, 1, 3712, 1536, 2, 3783, 1536, 3840, 1593, 3840, 1664, 2, 3840, 1735, 3783, 1792, 3712, 1792, 1, 1408, 1792, 2, 1337, 1792, 1280, 1735, 1280, 1664, 3, 0, 1408, 3840, 2, 913, 3840, 512, 3439, 512, 2944, 2, 512, 2449, 913, 2048, 1408, 2048, 2, 1903, 2048, 2304, 2449, 2304, 2944, 2, 2304, 3439, 1903, 3840, 1408, 3840, 3, 0, 768, 3902, 2, 951, 4025, 1171, 4096, 1408, 4096, 2, 1645, 4096, 1865, 4025, 2048, 3902, 1, 2048, 4608, 2, 2048, 4713, 1928, 4774, 1843, 4710, 1, 1485, 4442, 2, 1439, 4407, 1377, 4407, 1331, 4442, 1, 973, 4710, 2, 888, 4774, 768, 4713, 768, 4608, 1, 768, 3902, 3, 0, 2688, 2560, 2, 2617, 2560, 2560, 2617, 2560, 2688, 2, 2560, 2759, 2617, 2816, 2688, 2816, 1, 3712, 2816, 2, 3783, 2816, 3840, 2759, 3840, 2688, 2, 3840, 2617, 3783, 2560, 3712, 2560, 1, 2688, 2560, 3],
    destructive: &[],
};

static CHECKMARK_CIRCLE_16: Outline = Outline {
    grid: 16,
    ink: &[0, 512, 2048, 2, 512, 1200, 1200, 512, 2048, 512, 2, 2896, 512, 3584, 1200, 3584, 2048, 2, 3584, 2896, 2896, 3584, 2048, 3584, 2, 1200, 3584, 512, 2896, 512, 2048, 3, 0, 2048, 256, 2, 1058, 256, 256, 1058, 256, 2048, 2, 256, 3038, 1058, 3840, 2048, 3840, 2, 3038, 3840, 3840, 3038, 3840, 2048, 2, 3840, 1058, 3038, 256, 2048, 256, 3, 0, 2779, 1755, 2, 2828, 1705, 2828, 1623, 2779, 1573, 2, 2729, 1524, 2647, 1524, 2597, 1573, 1, 1856, 2315, 1, 1499, 1957, 2, 1449, 1908, 1367, 1908, 1317, 1957, 2, 1268, 2007, 1268, 2089, 1317, 2139, 1, 1765, 2587, 2, 1815, 2636, 1897, 2636, 1947, 2587, 1, 2779, 1755, 3],
    destructive: &[],
};

static CHECKMARK_CIRCLE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2560, 512, 2, 3691, 512, 4608, 1429, 4608, 2560, 2, 4608, 3691, 3691, 4608, 2560, 4608, 2, 1429, 4608, 512, 3691, 512, 2560, 2, 512, 1429, 1429, 512, 2560, 512, 3, 0, 2560, 768, 2, 1570, 768, 768, 1570, 768, 2560, 2, 768, 3550, 1570, 4352, 2560, 4352, 2, 3550, 4352, 4352, 3550, 4352, 2560, 2, 4352, 1570, 3550, 768, 2560, 768, 3, 0, 3420, 1957, 2, 3464, 2002, 3469, 2071, 3435, 2121, 1, 3420, 2139, 1, 2395, 3164, 2, 2350, 3208, 2281, 3213, 2231, 3179, 1, 2213, 3164, 1, 1701, 2652, 2, 1652, 2602, 1652, 2521, 1701, 2471, 2, 1746, 2426, 1815, 2421, 1865, 2456, 1, 1883, 2471, 1, 2304, 2892, 1, 3239, 1957, 2, 3289, 1908, 3370, 1908, 3420, 1957, 3],
    destructive: &[],
};

static CHEVRON_DOWN_16: Outline = Outline {
    grid: 16,
    ink: &[0, 805, 1445, 2, 855, 1396, 937, 1396, 987, 1445, 1, 2048, 2507, 1, 3109, 1445, 2, 3159, 1396, 3241, 1396, 3291, 1445, 2, 3340, 1495, 3340, 1577, 3291, 1627, 1, 2139, 2779, 2, 2089, 2828, 2007, 2828, 1957, 2779, 1, 805, 1627, 2, 756, 1577, 756, 1495, 805, 1445, 3],
    destructive: &[],
};

static CHEVRON_DOWN_20: Outline = Outline {
    grid: 20,
    ink: &[0, 4059, 1957, 2, 4109, 2007, 4109, 2088, 4059, 2138, 1, 2660, 3542, 2, 2605, 3598, 2515, 3598, 2460, 3542, 1, 1061, 2138, 2, 1011, 2088, 1012, 2007, 1062, 1957, 2, 1112, 1907, 1193, 1908, 1243, 1958, 1, 2560, 3280, 1, 3878, 1958, 2, 3927, 1908, 4008, 1907, 4059, 1957, 3],
    destructive: &[],
};

static CHEVRON_DOWN_32: Outline = Outline {
    grid: 32,
    ink: &[0, 1355, 2891, 2, 1455, 2791, 1617, 2791, 1717, 2891, 1, 4096, 5270, 1, 6475, 2891, 2, 6575, 2791, 6737, 2791, 6837, 2891, 2, 6937, 2991, 6937, 3153, 6837, 3253, 1, 4277, 5813, 2, 4177, 5913, 4015, 5913, 3915, 5813, 1, 1355, 3253, 2, 1255, 3153, 1255, 2991, 1355, 2891, 3],
    destructive: &[],
};

static CHEVRON_UP_16: Outline = Outline {
    grid: 16,
    ink: &[0, 805, 2651, 2, 855, 2700, 937, 2700, 987, 2651, 1, 2048, 1589, 1, 3109, 2651, 2, 3159, 2700, 3241, 2700, 3291, 2651, 2, 3340, 2601, 3340, 2519, 3291, 2469, 1, 2139, 1317, 2, 2089, 1268, 2007, 1268, 1957, 1317, 1, 805, 2469, 2, 756, 2519, 756, 2601, 805, 2651, 3],
    destructive: &[],
};

static CHEVRON_UP_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1062, 3162, 2, 1012, 3113, 1011, 3032, 1061, 2981, 1, 2460, 1577, 2, 2515, 1522, 2605, 1522, 2660, 1577, 1, 4059, 2981, 2, 4109, 3032, 4109, 3113, 4059, 3162, 2, 4008, 3212, 3927, 3212, 3878, 3162, 1, 2560, 1840, 1, 1243, 3162, 2, 1193, 3212, 1112, 3212, 1062, 3162, 3],
    destructive: &[],
};

static CHEVRON_UP_32: Outline = Outline {
    grid: 32,
    ink: &[0, 1355, 5301, 2, 1455, 5401, 1617, 5401, 1717, 5301, 1, 4096, 2922, 1, 6475, 5301, 2, 6575, 5401, 6737, 5401, 6837, 5301, 2, 6937, 5201, 6937, 5039, 6837, 4939, 1, 4277, 2379, 2, 4177, 2279, 4015, 2279, 3915, 2379, 1, 1355, 4939, 2, 1255, 5039, 1255, 5201, 1355, 5301, 3],
    destructive: &[],
};

static CIRCLE_HINT_DISMISS_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1065, 550, 2, 1129, 507, 1214, 538, 1243, 609, 2, 1268, 669, 1244, 737, 1190, 774, 2, 1026, 885, 884, 1027, 773, 1191, 2, 737, 1245, 668, 1269, 608, 1244, 2, 537, 1215, 507, 1130, 549, 1066, 2, 684, 861, 859, 685, 1065, 550, 3, 0, 1598, 461, 2, 1623, 521, 1688, 553, 1752, 540, 2, 1848, 522, 1947, 512, 2048, 512, 2, 2149, 512, 2247, 522, 2342, 540, 2, 2406, 553, 2472, 521, 2497, 461, 2, 2526, 390, 2487, 309, 2412, 293, 2, 2295, 269, 2173, 256, 2048, 256, 2, 1923, 256, 1800, 269, 1682, 293, 2, 1607, 309, 1568, 390, 1598, 461, 3, 0, 3323, 1190, 2, 3359, 1244, 3428, 1268, 3488, 1244, 2, 3559, 1214, 3589, 1129, 3547, 1065, 2, 3412, 860, 3235, 684, 3030, 549, 2, 2966, 507, 2881, 537, 2852, 608, 2, 2827, 668, 2851, 737, 2905, 773, 2, 3069, 884, 3212, 1026, 3323, 1190, 3, 0, 773, 2905, 2, 737, 2851, 668, 2827, 608, 2852, 2, 537, 2881, 507, 2966, 549, 3031, 2, 684, 3236, 860, 3411, 1065, 3546, 2, 1129, 3589, 1214, 3558, 1243, 3487, 2, 1268, 3427, 1244, 3359, 1190, 3322, 2, 1026, 3211, 884, 3070, 773, 2905, 3, 0, 540, 1754, 2, 553, 1690, 521, 1624, 461, 1599, 2, 390, 1570, 309, 1608, 293, 1684, 2, 269, 1801, 256, 1923, 256, 2048, 2, 256, 2173, 269, 2295, 293, 2413, 2, 309, 2488, 390, 2527, 461, 2497, 2, 521, 2472, 553, 2407, 540, 2343, 2, 522, 2247, 512, 2149, 512, 2048, 2, 512, 1947, 522, 1849, 540, 1754, 3, 0, 4096, 2944, 2, 4096, 3580, 3580, 4096, 2944, 4096, 2, 2308, 4096, 1792, 3580, 1792, 2944, 2, 1792, 2308, 2308, 1792, 2944, 1792, 2, 3580, 1792, 4096, 2308, 4096, 2944, 3, 0, 3419, 2651, 2, 3468, 2601, 3468, 2519, 3419, 2469, 2, 3369, 2420, 3287, 2420, 3237, 2469, 1, 2944, 2763, 1, 2651, 2469, 2, 2601, 2420, 2519, 2420, 2469, 2469, 2, 2420, 2519, 2420, 2601, 2469, 2651, 1, 2763, 2944, 1, 2469, 3238, 2, 2420, 3287, 2420, 3369, 2469, 3419, 2, 2519, 3468, 2601, 3468, 2651, 3419, 1, 2944, 3125, 1, 3237, 3419, 2, 3287, 3468, 3369, 3468, 3419, 3419, 2, 3468, 3369, 3468, 3287, 3419, 3238, 1, 3125, 2944, 1, 3419, 2651, 3],
    destructive: &[],
};

static CIRCLE_HINT_DISMISS_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1601, 916, 2, 1571, 844, 1485, 815, 1421, 858, 2, 1198, 1007, 1007, 1199, 857, 1421, 2, 814, 1486, 844, 1572, 916, 1602, 2, 975, 1627, 1043, 1604, 1079, 1551, 2, 1205, 1366, 1365, 1206, 1550, 1080, 2, 1603, 1043, 1626, 975, 1601, 916, 3, 0, 2226, 799, 2, 2163, 811, 2099, 779, 2074, 720, 2, 2044, 648, 2084, 566, 2161, 551, 2, 2290, 525, 2423, 512, 2560, 512, 2, 2696, 512, 2829, 525, 2958, 551, 2, 3034, 566, 3074, 648, 3045, 720, 2, 3020, 779, 2956, 811, 2893, 799, 2, 2785, 779, 2674, 768, 2560, 768, 2, 2446, 768, 2334, 779, 2226, 799, 3, 0, 4204, 1602, 2, 4145, 1626, 4077, 1603, 4041, 1550, 2, 3914, 1365, 3754, 1205, 3569, 1079, 2, 3516, 1043, 3493, 975, 3518, 915, 2, 3547, 844, 3634, 814, 3698, 857, 2, 3921, 1006, 4113, 1198, 4262, 1421, 2, 4306, 1486, 4276, 1572, 4204, 1602, 3, 0, 2625, 4607, 2, 2560, 4528, 2503, 4441, 2456, 4349, 2, 2378, 4345, 2301, 4335, 2226, 4321, 2, 2163, 4309, 2099, 4341, 2074, 4400, 2, 2044, 4472, 2084, 4554, 2161, 4569, 2, 2290, 4595, 2423, 4608, 2560, 4608, 2, 2582, 4608, 2603, 4608, 2625, 4607, 3, 0, 4349, 2456, 2, 4441, 2503, 4528, 2560, 4607, 2625, 2, 4608, 2603, 4608, 2582, 4608, 2560, 2, 4608, 2423, 4595, 2290, 4569, 2161, 2, 4554, 2085, 4472, 2045, 4400, 2075, 2, 4341, 2099, 4309, 2163, 4321, 2226, 2, 4335, 2301, 4345, 2378, 4349, 2456, 3, 0, 916, 3518, 2, 975, 3493, 1043, 3516, 1079, 3569, 2, 1205, 3754, 1365, 3914, 1550, 4040, 2, 1603, 4077, 1626, 4145, 1601, 4204, 2, 1572, 4276, 1485, 4305, 1421, 4262, 2, 1198, 4113, 1007, 3921, 857, 3699, 2, 814, 3634, 844, 3548, 916, 3518, 3, 0, 720, 2075, 2, 779, 2100, 811, 2164, 799, 2227, 2, 779, 2335, 768, 2446, 768, 2560, 2, 768, 2674, 779, 2785, 799, 2893, 2, 811, 2956, 779, 3020, 720, 3045, 2, 648, 3075, 566, 3035, 551, 2958, 2, 525, 2829, 512, 2696, 512, 2560, 2, 512, 2424, 525, 2291, 551, 2162, 2, 566, 2085, 648, 2045, 720, 2075, 3, 0, 4864, 3712, 2, 4864, 4348, 4348, 4864, 3712, 4864, 2, 3076, 4864, 2560, 4348, 2560, 3712, 2, 2560, 3076, 3076, 2560, 3712, 2560, 2, 4348, 2560, 4864, 3076, 4864, 3712, 3, 0, 4187, 3418, 2, 4236, 3369, 4236, 3287, 4187, 3237, 2, 4137, 3188, 4055, 3188, 4005, 3237, 1, 3712, 3531, 1, 3419, 3237, 2, 3369, 3188, 3287, 3188, 3237, 3237, 2, 3188, 3287, 3188, 3369, 3237, 3418, 1, 3531, 3712, 1, 3237, 4005, 2, 3188, 4055, 3188, 4137, 3237, 4186, 2, 3287, 4236, 3369, 4236, 3419, 4186, 1, 3712, 3893, 1, 4005, 4186, 2, 4055, 4236, 4137, 4236, 4187, 4186, 2, 4236, 4137, 4236, 4055, 4187, 4005, 1, 3893, 3712, 1, 4187, 3418, 3],
    destructive: &[],
};

static CLIPBOARD_PASTE_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1046, 512, 1, 896, 512, 2, 794, 512, 696, 552, 624, 624, 2, 552, 696, 512, 794, 512, 896, 1, 512, 3456, 2, 512, 3558, 552, 3656, 624, 3728, 2, 696, 3800, 794, 3840, 896, 3840, 1, 1565, 3840, 1, 1565, 3584, 1, 896, 3584, 2, 862, 3584, 829, 3571, 805, 3547, 2, 781, 3523, 768, 3490, 768, 3456, 1, 768, 896, 2, 768, 862, 781, 829, 805, 805, 2, 829, 781, 862, 768, 896, 768, 1, 1046, 768, 2, 1099, 917, 1241, 1024, 1408, 1024, 1, 2176, 1024, 2, 2343, 1024, 2485, 917, 2538, 768, 1, 2688, 768, 2, 2722, 768, 2755, 781, 2779, 805, 2, 2803, 829, 2816, 862, 2816, 896, 1, 2816, 1280, 1, 3072, 1280, 1, 3072, 896, 2, 3072, 794, 3032, 696, 2960, 624, 2, 2888, 552, 2790, 512, 2688, 512, 1, 2538, 512, 2, 2485, 363, 2343, 256, 2176, 256, 1, 1408, 256, 2, 1241, 256, 1099, 363, 1046, 512, 3, 0, 1280, 640, 2, 1280, 569, 1337, 512, 1408, 512, 1, 2176, 512, 2, 2247, 512, 2304, 569, 2304, 640, 2, 2304, 711, 2247, 768, 2176, 768, 1, 1408, 768, 2, 1337, 768, 1280, 711, 1280, 640, 3, 0, 2176, 1536, 2, 1964, 1536, 1792, 1708, 1792, 1920, 1, 1792, 3456, 2, 1792, 3668, 1964, 3840, 2176, 3840, 1, 3200, 3840, 2, 3412, 3840, 3584, 3668, 3584, 3456, 1, 3584, 1920, 2, 3584, 1708, 3412, 1536, 3200, 1536, 1, 2176, 1536, 3, 0, 2048, 1920, 2, 2048, 1849, 2105, 1792, 2176, 1792, 1, 3200, 1792, 2, 3271, 1792, 3328, 1849, 3328, 1920, 1, 3328, 3456, 2, 3328, 3527, 3271, 3584, 3200, 3584, 1, 2176, 3584, 2, 2105, 3584, 2048, 3527, 2048, 3456, 1, 2048, 1920, 3],
    destructive: &[],
};

static CLIPBOARD_PASTE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1152, 1024, 1, 1558, 1024, 2, 1611, 1173, 1753, 1280, 1920, 1280, 1, 2688, 1280, 2, 2855, 1280, 2997, 1173, 3050, 1024, 1, 3456, 1024, 2, 3527, 1024, 3584, 1081, 3584, 1152, 1, 3584, 1408, 2, 3584, 1479, 3641, 1536, 3712, 1536, 2, 3783, 1536, 3840, 1479, 3840, 1408, 1, 3840, 1152, 2, 3840, 940, 3668, 768, 3456, 768, 1, 3050, 768, 2, 2997, 619, 2855, 512, 2688, 512, 1, 1920, 512, 2, 1753, 512, 1611, 619, 1558, 768, 1, 1152, 768, 2, 940, 768, 768, 940, 768, 1152, 1, 768, 4224, 2, 768, 4436, 940, 4608, 1152, 4608, 1, 1920, 4608, 2, 1991, 4608, 2048, 4551, 2048, 4480, 2, 2048, 4409, 1991, 4352, 1920, 4352, 1, 1152, 4352, 2, 1081, 4352, 1024, 4295, 1024, 4224, 1, 1024, 1152, 2, 1024, 1081, 1081, 1024, 1152, 1024, 3, 0, 1920, 1024, 2, 1849, 1024, 1792, 967, 1792, 896, 2, 1792, 825, 1849, 768, 1920, 768, 1, 2688, 768, 2, 2759, 768, 2816, 825, 2816, 896, 2, 2816, 967, 2759, 1024, 2688, 1024, 1, 1920, 1024, 3, 0, 2688, 1792, 2, 2476, 1792, 2304, 1964, 2304, 2176, 1, 2304, 4224, 2, 2304, 4436, 2476, 4608, 2688, 4608, 1, 3968, 4608, 2, 4180, 4608, 4352, 4436, 4352, 4224, 1, 4352, 2176, 2, 4352, 1964, 4180, 1792, 3968, 1792, 1, 2688, 1792, 3, 0, 2560, 2176, 2, 2560, 2105, 2617, 2048, 2688, 2048, 1, 3968, 2048, 2, 4039, 2048, 4096, 2105, 4096, 2176, 1, 4096, 4224, 2, 4096, 4295, 4039, 4352, 3968, 4352, 1, 2688, 4352, 2, 2617, 4352, 2560, 4295, 2560, 4224, 1, 2560, 2176, 3],
    destructive: &[],
};

static CLIPBOARD_PASTE_32: Outline = Outline {
    grid: 32,
    ink: &[0, 1920, 1536, 1, 2348, 1536, 2, 2453, 1834, 2738, 2048, 3072, 2048, 1, 4608, 2048, 2, 4942, 2048, 5227, 1834, 5332, 1536, 1, 5760, 1536, 2, 5972, 1536, 6144, 1708, 6144, 1920, 2, 6144, 2061, 6259, 2176, 6400, 2176, 2, 6541, 2176, 6656, 2061, 6656, 1920, 2, 6656, 1425, 6255, 1024, 5760, 1024, 1, 5332, 1024, 2, 5227, 726, 4942, 512, 4608, 512, 1, 3072, 512, 2, 2738, 512, 2453, 726, 2348, 1024, 1, 1920, 1024, 2, 1425, 1024, 1024, 1425, 1024, 1920, 1, 1024, 6784, 2, 1024, 7279, 1425, 7680, 1920, 7680, 1, 3072, 7680, 2, 3213, 7680, 3328, 7565, 3328, 7424, 2, 3328, 7283, 3213, 7168, 3072, 7168, 1, 1920, 7168, 2, 1708, 7168, 1536, 6996, 1536, 6784, 1, 1536, 1920, 2, 1536, 1708, 1708, 1536, 1920, 1536, 3, 0, 3072, 1024, 1, 4608, 1024, 2, 4749, 1024, 4864, 1139, 4864, 1280, 2, 4864, 1421, 4749, 1536, 4608, 1536, 1, 3072, 1536, 2, 2931, 1536, 2816, 1421, 2816, 1280, 2, 2816, 1139, 2931, 1024, 3072, 1024, 3, 0, 4480, 2560, 2, 3985, 2560, 3584, 2961, 3584, 3456, 1, 3584, 6784, 2, 3584, 7279, 3985, 7680, 4480, 7680, 1, 6528, 7680, 2, 7023, 7680, 7424, 7279, 7424, 6784, 1, 7424, 3456, 2, 7424, 2961, 7023, 2560, 6528, 2560, 1, 4480, 2560, 3, 0, 4096, 3456, 2, 4096, 3244, 4268, 3072, 4480, 3072, 1, 6528, 3072, 2, 6740, 3072, 6912, 3244, 6912, 3456, 1, 6912, 6784, 2, 6912, 6996, 6740, 7168, 6528, 7168, 1, 4480, 7168, 2, 4268, 7168, 4096, 6996, 4096, 6784, 1, 4096, 3456, 3],
    destructive: &[],
};

static CLIPBOARD_TASK_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1664, 256, 2, 1497, 256, 1355, 363, 1302, 512, 1, 1152, 512, 2, 940, 512, 768, 684, 768, 896, 1, 768, 3456, 2, 768, 3668, 940, 3840, 1152, 3840, 1, 2944, 3840, 2, 3156, 3840, 3328, 3668, 3328, 3456, 1, 3328, 896, 2, 3328, 684, 3156, 512, 2944, 512, 1, 2794, 512, 2, 2741, 363, 2599, 256, 2432, 256, 1, 1664, 256, 3, 0, 1536, 640, 2, 1536, 569, 1593, 512, 1664, 512, 1, 2432, 512, 2, 2503, 512, 2560, 569, 2560, 640, 2, 2560, 711, 2503, 768, 2432, 768, 1, 1664, 768, 2, 1593, 768, 1536, 711, 1536, 640, 3, 0, 1152, 768, 1, 1302, 768, 2, 1355, 917, 1497, 1024, 1664, 1024, 1, 2432, 1024, 2, 2599, 1024, 2741, 917, 2794, 768, 1, 2944, 768, 2, 3015, 768, 3072, 825, 3072, 896, 1, 3072, 3456, 2, 3072, 3527, 3015, 3584, 2944, 3584, 1, 1152, 3584, 2, 1081, 3584, 1024, 3527, 1024, 3456, 1, 1024, 896, 2, 1024, 825, 1081, 768, 1152, 768, 3, 0, 2779, 2011, 2, 2828, 1961, 2828, 1879, 2779, 1829, 2, 2729, 1780, 2647, 1780, 2597, 1829, 1, 1920, 2507, 1, 1627, 2213, 2, 1577, 2164, 1495, 2164, 1445, 2213, 2, 1396, 2263, 1396, 2345, 1445, 2395, 1, 1829, 2779, 2, 1879, 2828, 1961, 2828, 2011, 2779, 1, 2779, 2011, 3],
    destructive: &[],
};

static CLIPBOARD_TASK_20: Outline = Outline {
    grid: 20,
    ink: &[0, 3291, 2523, 2, 3340, 2473, 3340, 2391, 3291, 2341, 2, 3241, 2292, 3159, 2292, 3109, 2341, 1, 2304, 3147, 1, 2011, 2853, 2, 1961, 2804, 1879, 2804, 1829, 2853, 2, 1780, 2903, 1780, 2985, 1829, 3035, 1, 2213, 3419, 2, 2263, 3468, 2345, 3468, 2395, 3419, 1, 3291, 2523, 3, 0, 2176, 512, 2, 2009, 512, 1867, 619, 1814, 768, 1, 1408, 768, 2, 1196, 768, 1024, 940, 1024, 1152, 1, 1024, 4224, 2, 1024, 4436, 1196, 4608, 1408, 4608, 1, 3712, 4608, 2, 3924, 4608, 4096, 4436, 4096, 4224, 1, 4096, 1152, 2, 4096, 940, 3924, 768, 3712, 768, 1, 3306, 768, 2, 3253, 619, 3111, 512, 2944, 512, 1, 2176, 512, 3, 0, 2048, 896, 2, 2048, 825, 2105, 768, 2176, 768, 1, 2944, 768, 2, 3015, 768, 3072, 825, 3072, 896, 2, 3072, 967, 3015, 1024, 2944, 1024, 1, 2176, 1024, 2, 2105, 1024, 2048, 967, 2048, 896, 3, 0, 1408, 1024, 1, 1814, 1024, 2, 1867, 1173, 2009, 1280, 2176, 1280, 1, 2944, 1280, 2, 3111, 1280, 3253, 1173, 3306, 1024, 1, 3712, 1024, 2, 3783, 1024, 3840, 1081, 3840, 1152, 1, 3840, 4224, 2, 3840, 4295, 3783, 4352, 3712, 4352, 1, 1408, 4352, 2, 1337, 4352, 1280, 4295, 1280, 4224, 1, 1280, 1152, 2, 1280, 1081, 1337, 1024, 1408, 1024, 3],
    destructive: &[],
};

static CLIPBOARD_TASK_LIST_LTR_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2395, 2011, 2, 2444, 1961, 2444, 1879, 2395, 1829, 2, 2345, 1780, 2263, 1780, 2213, 1829, 1, 1852, 2191, 1, 1750, 2098, 2, 1698, 2050, 1617, 2054, 1569, 2106, 2, 1522, 2158, 1525, 2239, 1578, 2287, 1, 1770, 2462, 2, 1820, 2509, 1898, 2507, 1947, 2458, 1, 2395, 2011, 3, 0, 2395, 3110, 2, 2444, 3159, 2444, 3241, 2395, 3291, 1, 1947, 3738, 2, 1898, 3787, 1820, 3789, 1770, 3742, 1, 1578, 3567, 2, 1525, 3519, 1522, 3438, 1569, 3386, 2, 1617, 3334, 1698, 3330, 1750, 3378, 1, 1852, 3471, 1, 2213, 3109, 2, 2263, 3060, 2345, 3060, 2395, 3110, 3, 0, 2816, 3264, 2, 2745, 3264, 2688, 3321, 2688, 3392, 2, 2688, 3463, 2745, 3520, 2816, 3520, 1, 3456, 3520, 2, 3527, 3520, 3584, 3463, 3584, 3392, 2, 3584, 3321, 3527, 3264, 3456, 3264, 1, 2816, 3264, 3, 0, 2688, 2112, 2, 2688, 2041, 2745, 1984, 2816, 1984, 1, 3456, 1984, 2, 3527, 1984, 3584, 2041, 3584, 2112, 2, 3584, 2183, 3527, 2240, 3456, 2240, 1, 2816, 2240, 2, 2745, 2240, 2688, 2183, 2688, 2112, 3, 0, 2176, 512, 2, 2009, 512, 1867, 619, 1814, 768, 1, 1408, 768, 2, 1196, 768, 1024, 940, 1024, 1152, 1, 1024, 4224, 2, 1024, 4436, 1196, 4608, 1408, 4608, 1, 3712, 4608, 2, 3924, 4608, 4096, 4436, 4096, 4224, 1, 4096, 1152, 2, 4096, 940, 3924, 768, 3712, 768, 1, 3306, 768, 2, 3253, 619, 3111, 512, 2944, 512, 1, 2176, 512, 3, 0, 2048, 896, 2, 2048, 825, 2105, 768, 2176, 768, 1, 2944, 768, 2, 3015, 768, 3072, 825, 3072, 896, 2, 3072, 967, 3015, 1024, 2944, 1024, 1, 2176, 1024, 2, 2105, 1024, 2048, 967, 2048, 896, 3, 0, 1408, 1024, 1, 1814, 1024, 2, 1867, 1173, 2009, 1280, 2176, 1280, 1, 2944, 1280, 2, 3111, 1280, 3253, 1173, 3306, 1024, 1, 3712, 1024, 2, 3783, 1024, 3840, 1081, 3840, 1152, 1, 3840, 4224, 2, 3840, 4295, 3783, 4352, 3712, 4352, 1, 1408, 4352, 2, 1337, 4352, 1280, 4295, 1280, 4224, 1, 1280, 1152, 2, 1280, 1081, 1337, 1024, 1408, 1024, 3],
    destructive: &[],
};

static CLIPBOARD_TEXT_EDIT_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1536, 2176, 2, 1536, 2105, 1593, 2048, 1664, 2048, 1, 3456, 2048, 2, 3527, 2048, 3584, 2105, 3584, 2176, 2, 3584, 2247, 3527, 2304, 3456, 2304, 1, 1664, 2304, 2, 1593, 2304, 1536, 2247, 1536, 2176, 3, 0, 1664, 2816, 2, 1593, 2816, 1536, 2873, 1536, 2944, 2, 1536, 3015, 1593, 3072, 1664, 3072, 1, 2432, 3072, 2, 2503, 3072, 2560, 3015, 2560, 2944, 2, 2560, 2873, 2503, 2816, 2432, 2816, 1, 1664, 2816, 3, 0, 1536, 3712, 2, 1536, 3641, 1593, 3584, 1664, 3584, 1, 2802, 3584, 1, 2630, 3756, 2, 2603, 3782, 2579, 3810, 2556, 3840, 1, 1664, 3840, 2, 1593, 3840, 1536, 3783, 1536, 3712, 3, 0, 2361, 4352, 1, 1408, 4352, 2, 1337, 4352, 1280, 4295, 1280, 4224, 1, 1280, 1152, 2, 1280, 1081, 1337, 1024, 1408, 1024, 1, 1814, 1024, 2, 1867, 1173, 2009, 1280, 2176, 1280, 1, 2944, 1280, 2, 3111, 1280, 3253, 1173, 3306, 1024, 1, 3712, 1024, 2, 3783, 1024, 3840, 1081, 3840, 1152, 1, 3840, 2546, 1, 3866, 2519, 2, 3934, 2451, 4013, 2399, 4096, 2363, 1, 4096, 1152, 2, 4096, 940, 3924, 768, 3712, 768, 1, 3306, 768, 2, 3253, 619, 3111, 512, 2944, 512, 1, 2176, 512, 2, 2009, 512, 1867, 619, 1814, 768, 1, 1408, 768, 2, 1196, 768, 1024, 940, 1024, 1152, 1, 1024, 4224, 2, 1024, 4436, 1196, 4608, 1408, 4608, 1, 2305, 4608, 2, 2307, 4579, 2311, 4549, 2319, 4519, 1, 2361, 4352, 3, 0, 3072, 896, 2, 3072, 967, 3015, 1024, 2944, 1024, 1, 2176, 1024, 2, 2105, 1024, 2048, 967, 2048, 896, 2, 2048, 825, 2105, 768, 2176, 768, 1, 2944, 768, 2, 3015, 768, 3072, 825, 3072, 896, 3, 0, 2811, 3937, 1, 4047, 2700, 2, 4234, 2513, 4537, 2513, 4724, 2700, 2, 4911, 2887, 4911, 3190, 4724, 3377, 1, 3488, 4614, 2, 3416, 4686, 3325, 4737, 3227, 4762, 1, 2843, 4857, 2, 2676, 4899, 2525, 4748, 2567, 4581, 1, 2663, 4198, 2, 2688, 4099, 2739, 4009, 2811, 3937, 3],
    destructive: &[],
};

static CLOCK_16: Outline = Outline {
    grid: 16,
    ink: &[0, 512, 2048, 2, 512, 1200, 1200, 512, 2048, 512, 2, 2896, 512, 3584, 1200, 3584, 2048, 2, 3584, 2896, 2896, 3584, 2048, 3584, 2, 1200, 3584, 512, 2896, 512, 2048, 3, 0, 2048, 256, 2, 1058, 256, 256, 1058, 256, 2048, 2, 256, 3038, 1058, 3840, 2048, 3840, 2, 3038, 3840, 3840, 3038, 3840, 2048, 2, 3840, 1058, 3038, 256, 2048, 256, 3, 0, 2048, 1152, 2, 2048, 1081, 1991, 1024, 1920, 1024, 2, 1849, 1024, 1792, 1081, 1792, 1152, 1, 1792, 2176, 2, 1792, 2247, 1849, 2304, 1920, 2304, 1, 2688, 2304, 2, 2759, 2304, 2816, 2247, 2816, 2176, 2, 2816, 2105, 2759, 2048, 2688, 2048, 1, 2048, 2048, 1, 2048, 1152, 3],
    destructive: &[],
};

static CLOCK_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2560, 512, 2, 3691, 512, 4608, 1429, 4608, 2560, 2, 4608, 3691, 3691, 4608, 2560, 4608, 2, 1429, 4608, 512, 3691, 512, 2560, 2, 512, 1429, 1429, 512, 2560, 512, 3, 0, 2560, 768, 2, 1570, 768, 768, 1570, 768, 2560, 2, 768, 3550, 1570, 4352, 2560, 4352, 2, 3550, 4352, 4352, 3550, 4352, 2560, 2, 4352, 1570, 3550, 768, 2560, 768, 3, 0, 2432, 1280, 2, 2495, 1280, 2547, 1325, 2558, 1385, 1, 2560, 1408, 1, 2560, 2560, 1, 3200, 2560, 2, 3271, 2560, 3328, 2617, 3328, 2688, 2, 3328, 2751, 3283, 2803, 3223, 2814, 1, 3200, 2816, 1, 2432, 2816, 2, 2369, 2816, 2317, 2771, 2306, 2711, 1, 2304, 2688, 1, 2304, 1408, 2, 2304, 1337, 2361, 1280, 2432, 1280, 3],
    destructive: &[],
};

static COLOR_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1920, 1408, 2, 1991, 1408, 2048, 1351, 2048, 1280, 2, 2048, 1209, 1991, 1152, 1920, 1152, 2, 1849, 1152, 1792, 1209, 1792, 1280, 2, 1792, 1351, 1849, 1408, 1920, 1408, 3, 0, 2560, 1408, 2, 2560, 1479, 2503, 1536, 2432, 1536, 2, 2361, 1536, 2304, 1479, 2304, 1408, 2, 2304, 1337, 2361, 1280, 2432, 1280, 2, 2503, 1280, 2560, 1337, 2560, 1408, 3, 0, 2944, 1792, 2, 2944, 1863, 2887, 1920, 2816, 1920, 2, 2745, 1920, 2688, 1863, 2688, 1792, 2, 2688, 1721, 2745, 1664, 2816, 1664, 2, 2887, 1664, 2944, 1721, 2944, 1792, 3, 0, 2816, 2432, 2, 2887, 2432, 2944, 2375, 2944, 2304, 2, 2944, 2233, 2887, 2176, 2816, 2176, 2, 2745, 2176, 2688, 2233, 2688, 2304, 2, 2688, 2375, 2745, 2432, 2816, 2432, 3, 0, 2688, 2816, 2, 2688, 2887, 2631, 2944, 2560, 2944, 2, 2489, 2944, 2432, 2887, 2432, 2816, 2, 2432, 2745, 2489, 2688, 2560, 2688, 2, 2631, 2688, 2688, 2745, 2688, 2816, 3, 0, 2048, 512, 2, 1200, 512, 512, 1200, 512, 2048, 2, 512, 2331, 741, 2560, 1024, 2560, 2, 1205, 2560, 1302, 2463, 1367, 2398, 1, 1371, 2395, 2, 1433, 2332, 1464, 2304, 1536, 2304, 2, 1677, 2304, 1792, 2419, 1792, 2560, 1, 1792, 2816, 2, 1792, 3240, 2136, 3584, 2560, 3584, 2, 2901, 3584, 3163, 3393, 3332, 3109, 2, 3500, 2829, 3584, 2452, 3584, 2048, 2, 3584, 1200, 2896, 512, 2048, 512, 3, 0, 768, 2048, 2, 768, 1341, 1341, 768, 2048, 768, 2, 2755, 768, 3328, 1341, 3328, 2048, 2, 3328, 2421, 3250, 2749, 3113, 2978, 2, 2977, 3204, 2791, 3328, 2560, 3328, 2, 2277, 3328, 2048, 3099, 2048, 2816, 1, 2048, 2560, 2, 2048, 2277, 1819, 2048, 1536, 2048, 2, 1355, 2048, 1258, 2145, 1193, 2210, 1, 1189, 2213, 2, 1127, 2276, 1096, 2304, 1024, 2304, 2, 883, 2304, 768, 2189, 768, 2048, 3],
    destructive: &[],
};

static COLOR_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2560, 512, 2, 3691, 512, 4608, 1429, 4608, 2560, 2, 4608, 3381, 4125, 4089, 3427, 4416, 2, 3149, 4546, 2831, 4528, 2585, 4401, 2, 2336, 4272, 2151, 4025, 2163, 3702, 2, 2167, 3587, 2184, 3480, 2199, 3383, 2, 2216, 3284, 2230, 3201, 2234, 3124, 2, 2239, 3047, 2233, 2987, 2214, 2936, 2, 2196, 2887, 2163, 2838, 2099, 2791, 2, 2019, 2730, 1951, 2720, 1883, 2730, 2, 1806, 2741, 1726, 2778, 1623, 2829, 2, 1435, 2922, 1169, 3070, 862, 2914, 2, 580, 2770, 497, 2436, 550, 2167, 2, 733, 1224, 1563, 512, 2560, 512, 3, 0, 2560, 768, 2, 1688, 768, 961, 1391, 801, 2216, 2, 762, 2417, 833, 2612, 978, 2685, 2, 1153, 2775, 1298, 2704, 1509, 2600, 2, 1607, 2551, 1723, 2494, 1847, 2476, 2, 1980, 2457, 2117, 2483, 2253, 2585, 2, 2353, 2660, 2418, 2748, 2454, 2847, 2, 2490, 2944, 2496, 3044, 2490, 3139, 2, 2485, 3232, 2467, 3332, 2452, 3425, 2, 2437, 3520, 2422, 3614, 2419, 3711, 2, 2411, 3919, 2526, 4082, 2702, 4173, 2, 2882, 4266, 3115, 4279, 3319, 4184, 2, 3929, 3898, 4352, 3278, 4352, 2560, 2, 4352, 1570, 3550, 768, 2560, 768, 3, 0, 3200, 3328, 2, 3341, 3328, 3456, 3443, 3456, 3584, 2, 3456, 3725, 3341, 3840, 3200, 3840, 2, 3059, 3840, 2944, 3725, 2944, 3584, 2, 2944, 3443, 3059, 3328, 3200, 3328, 3, 0, 3712, 2688, 2, 3853, 2688, 3968, 2803, 3968, 2944, 2, 3968, 3085, 3853, 3200, 3712, 3200, 2, 3571, 3200, 3456, 3085, 3456, 2944, 2, 3456, 2803, 3571, 2688, 3712, 2688, 3, 0, 3712, 1920, 2, 3853, 1920, 3968, 2035, 3968, 2176, 2, 3968, 2317, 3853, 2432, 3712, 2432, 2, 3571, 2432, 3456, 2317, 3456, 2176, 2, 3456, 2035, 3571, 1920, 3712, 1920, 3, 0, 3200, 1280, 2, 3341, 1280, 3456, 1395, 3456, 1536, 2, 3456, 1677, 3341, 1792, 3200, 1792, 2, 3059, 1792, 2944, 1677, 2944, 1536, 2, 2944, 1395, 3059, 1280, 3200, 1280, 3, 0, 2432, 1152, 2, 2573, 1152, 2688, 1267, 2688, 1408, 2, 2688, 1549, 2573, 1664, 2432, 1664, 2, 2291, 1664, 2176, 1549, 2176, 1408, 2, 2176, 1267, 2291, 1152, 2432, 1152, 3],
    destructive: &[],
};

static COLUMN_DOUBLE_COMPARE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1792, 768, 1, 768, 768, 2, 632, 768, 502, 822, 406, 918, 2, 310, 1014, 256, 1144, 256, 1280, 1, 256, 3840, 2, 256, 3976, 310, 4106, 406, 4202, 2, 502, 4298, 632, 4352, 768, 4352, 1, 1792, 4352, 2, 1928, 4352, 2058, 4298, 2154, 4202, 2, 2250, 4106, 2304, 3976, 2304, 3840, 1, 2304, 1280, 2, 2304, 1144, 2250, 1014, 2154, 918, 2, 2058, 822, 1928, 768, 1792, 768, 3, 0, 768, 1024, 1, 1792, 1024, 2, 1860, 1024, 1925, 1051, 1973, 1099, 2, 2021, 1147, 2048, 1212, 2048, 1280, 1, 2048, 1536, 1, 512, 1536, 1, 512, 1280, 2, 512, 1212, 539, 1147, 587, 1099, 2, 635, 1051, 700, 1024, 768, 1024, 3, 0, 1792, 4096, 1, 768, 4096, 2, 700, 4096, 635, 4069, 587, 4021, 2, 539, 3973, 512, 3908, 512, 3840, 1, 512, 1792, 1, 2048, 1792, 1, 2048, 3840, 2, 2048, 3908, 2021, 3973, 1973, 4021, 2, 1925, 4069, 1860, 4096, 1792, 4096, 3, 0, 4352, 768, 1, 3328, 768, 2, 3192, 768, 3062, 822, 2966, 918, 2, 2870, 1014, 2816, 1144, 2816, 1280, 1, 2816, 3840, 2, 2816, 3976, 2870, 4106, 2966, 4202, 2, 3062, 4298, 3192, 4352, 3328, 4352, 1, 4352, 4352, 2, 4488, 4352, 4618, 4298, 4714, 4202, 2, 4810, 4106, 4864, 3976, 4864, 3840, 1, 4864, 1280, 2, 4864, 1144, 4810, 1014, 4714, 918, 2, 4618, 822, 4488, 768, 4352, 768, 3, 0, 3328, 1024, 1, 4352, 1024, 2, 4420, 1024, 4485, 1051, 4533, 1099, 2, 4581, 1147, 4608, 1212, 4608, 1280, 1, 4608, 2560, 1, 3072, 2560, 1, 3072, 1280, 2, 3072, 1212, 3099, 1147, 3147, 1099, 2, 3195, 1051, 3260, 1024, 3328, 1024, 3, 0, 4352, 4096, 1, 3328, 4096, 2, 3260, 4096, 3195, 4069, 3147, 4021, 2, 3099, 3973, 3072, 3908, 3072, 3840, 1, 3072, 3328, 1, 4608, 3328, 1, 4608, 3840, 2, 4608, 3908, 4581, 3973, 4533, 4021, 2, 4485, 4069, 4420, 4096, 4352, 4096, 3],
    destructive: &[],
};

static COMMENT_ADD_16: Outline = Outline {
    grid: 16,
    ink: &[0, 3840, 1408, 2, 3840, 2044, 3324, 2560, 2688, 2560, 2, 2052, 2560, 1536, 2044, 1536, 1408, 2, 1536, 772, 2052, 256, 2688, 256, 2, 3324, 256, 3840, 772, 3840, 1408, 3, 0, 2816, 896, 2, 2816, 825, 2759, 768, 2688, 768, 2, 2617, 768, 2560, 825, 2560, 896, 1, 2560, 1280, 1, 2176, 1280, 2, 2105, 1280, 2048, 1337, 2048, 1408, 2, 2048, 1479, 2105, 1536, 2176, 1536, 1, 2560, 1536, 1, 2560, 1920, 2, 2560, 1991, 2617, 2048, 2688, 2048, 2, 2759, 2048, 2816, 1991, 2816, 1920, 1, 2816, 1536, 1, 3200, 1536, 2, 3271, 1536, 3328, 1479, 3328, 1408, 2, 3328, 1337, 3271, 1280, 3200, 1280, 1, 2816, 1280, 1, 2816, 896, 3, 0, 896, 768, 1, 1434, 768, 2, 1480, 676, 1537, 591, 1602, 512, 1, 896, 512, 2, 543, 512, 256, 799, 256, 1152, 1, 256, 2432, 2, 256, 2785, 543, 3072, 896, 3072, 1, 1024, 3072, 1, 1024, 3569, 2, 1024, 3785, 1278, 3900, 1440, 3758, 1, 2224, 3072, 1, 3200, 3072, 2, 3553, 3072, 3840, 2785, 3840, 2432, 1, 3840, 2218, 2, 3766, 2323, 3678, 2418, 3578, 2499, 2, 3547, 2679, 3389, 2816, 3200, 2816, 1, 2128, 2816, 1, 1280, 3558, 1, 1280, 2816, 1, 896, 2816, 2, 684, 2816, 512, 2644, 512, 2432, 1, 512, 1152, 2, 512, 940, 684, 768, 896, 768, 3],
    destructive: &[],
};

static COMMENT_ADD_20: Outline = Outline {
    grid: 20,
    ink: &[0, 4864, 1408, 2, 4864, 2044, 4348, 2560, 3712, 2560, 2, 3076, 2560, 2560, 2044, 2560, 1408, 2, 2560, 772, 3076, 256, 3712, 256, 2, 4348, 256, 4864, 772, 4864, 1408, 3, 0, 3840, 896, 2, 3840, 825, 3783, 768, 3712, 768, 2, 3641, 768, 3584, 825, 3584, 896, 1, 3584, 1280, 1, 3200, 1280, 2, 3129, 1280, 3072, 1337, 3072, 1408, 2, 3072, 1479, 3129, 1536, 3200, 1536, 1, 3584, 1536, 1, 3584, 1920, 2, 3584, 1991, 3641, 2048, 3712, 2048, 2, 3783, 2048, 3840, 1991, 3840, 1920, 1, 3840, 1536, 1, 4224, 1536, 2, 4295, 1536, 4352, 1479, 4352, 1408, 2, 4352, 1337, 4295, 1280, 4224, 1280, 1, 3840, 1280, 1, 3840, 896, 3, 0, 4352, 3143, 1, 4352, 2662, 2, 4444, 2616, 4529, 2559, 4608, 2494, 1, 4608, 3143, 2, 4608, 3506, 4310, 3800, 3942, 3800, 1, 2767, 3800, 1, 1741, 4558, 2, 1627, 4641, 1467, 4618, 1382, 4507, 2, 1349, 4463, 1331, 4410, 1331, 4355, 1, 1331, 3800, 1, 1178, 3800, 2, 810, 3800, 512, 3506, 512, 3143, 1, 512, 1425, 2, 512, 1062, 810, 768, 1178, 768, 1, 2458, 768, 2, 2416, 849, 2382, 935, 2357, 1024, 1, 1178, 1024, 2, 948, 1024, 768, 1207, 768, 1425, 1, 768, 3143, 2, 768, 3361, 948, 3544, 1178, 3544, 1, 1587, 3544, 1, 1587, 4352, 1, 1588, 4352, 1, 1588, 4352, 1, 2683, 3544, 1, 3942, 3544, 2, 4172, 3544, 4352, 3361, 4352, 3143, 3],
    destructive: &[],
};

static COMMENT_ARROW_RIGHT_16: Outline = Outline {
    grid: 16,
    ink: &[0, 3840, 1408, 2, 3840, 772, 3324, 256, 2688, 256, 2, 2052, 256, 1536, 772, 1536, 1408, 2, 1536, 2044, 2052, 2560, 2688, 2560, 2, 3324, 2560, 3840, 2044, 3840, 1408, 3, 0, 3290, 1499, 1, 2779, 2011, 2, 2729, 2060, 2647, 2060, 2597, 2011, 2, 2548, 1961, 2548, 1879, 2597, 1829, 1, 2891, 1536, 1, 2176, 1536, 2, 2105, 1536, 2048, 1479, 2048, 1408, 2, 2048, 1337, 2105, 1280, 2176, 1280, 1, 2891, 1280, 1, 2597, 987, 2, 2548, 937, 2548, 855, 2597, 805, 2, 2647, 756, 2729, 756, 2779, 805, 1, 3291, 1317, 2, 3303, 1330, 3312, 1344, 3318, 1359, 2, 3324, 1374, 3328, 1390, 3328, 1407, 1, 3328, 1408, 1, 3328, 1409, 2, 3328, 1426, 3324, 1442, 3318, 1457, 2, 3312, 1472, 3303, 1486, 3291, 1498, 1, 3290, 1499, 3, 0, 896, 768, 1, 1434, 768, 2, 1480, 676, 1537, 591, 1602, 512, 1, 896, 512, 2, 543, 512, 256, 799, 256, 1152, 1, 256, 2432, 2, 256, 2785, 543, 3072, 896, 3072, 1, 1024, 3072, 1, 1024, 3569, 2, 1024, 3785, 1278, 3900, 1440, 3758, 1, 2224, 3072, 1, 3200, 3072, 2, 3553, 3072, 3840, 2785, 3840, 2432, 1, 3840, 2218, 2, 3766, 2323, 3678, 2418, 3578, 2499, 2, 3547, 2679, 3389, 2816, 3200, 2816, 1, 2128, 2816, 1, 1280, 3558, 1, 1280, 2816, 1, 896, 2816, 2, 684, 2816, 512, 2644, 512, 2432, 1, 512, 1152, 2, 512, 940, 684, 768, 896, 768, 3],
    destructive: &[],
};

static COMMENT_ARROW_RIGHT_20: Outline = Outline {
    grid: 20,
    ink: &[0, 3712, 256, 2, 4348, 256, 4864, 772, 4864, 1408, 2, 4864, 2044, 4348, 2560, 3712, 2560, 2, 3076, 2560, 2560, 2044, 2560, 1408, 2, 2560, 772, 3076, 256, 3712, 256, 3, 0, 4314, 1499, 1, 4315, 1498, 2, 4327, 1486, 4336, 1472, 4342, 1457, 2, 4348, 1442, 4352, 1426, 4352, 1409, 1, 4352, 1408, 1, 4352, 1407, 2, 4352, 1390, 4348, 1374, 4342, 1359, 2, 4336, 1344, 4327, 1330, 4315, 1317, 1, 3803, 805, 2, 3753, 756, 3671, 756, 3621, 805, 2, 3572, 855, 3572, 937, 3621, 987, 1, 3915, 1280, 1, 3200, 1280, 2, 3129, 1280, 3072, 1337, 3072, 1408, 2, 3072, 1479, 3129, 1536, 3200, 1536, 1, 3915, 1536, 1, 3621, 1829, 2, 3572, 1879, 3572, 1961, 3621, 2011, 2, 3671, 2060, 3753, 2060, 3803, 2011, 1, 4314, 1499, 3, 0, 4352, 3143, 1, 4352, 2662, 2, 4444, 2616, 4529, 2559, 4608, 2494, 1, 4608, 3143, 2, 4608, 3506, 4310, 3800, 3942, 3800, 1, 2767, 3800, 1, 1741, 4558, 2, 1627, 4641, 1467, 4618, 1382, 4507, 2, 1349, 4463, 1331, 4410, 1331, 4355, 1, 1331, 3800, 1, 1178, 3800, 2, 810, 3800, 512, 3506, 512, 3143, 1, 512, 1425, 2, 512, 1062, 810, 768, 1178, 768, 1, 2458, 768, 2, 2416, 849, 2382, 935, 2357, 1024, 1, 1178, 1024, 2, 948, 1024, 768, 1207, 768, 1425, 1, 768, 3143, 2, 768, 3361, 948, 3544, 1178, 3544, 1, 1587, 3544, 1, 1587, 4352, 1, 1588, 4352, 1, 1588, 4352, 1, 2683, 3544, 1, 3942, 3544, 2, 4172, 3544, 4352, 3361, 4352, 3143, 3],
    destructive: &[],
};

static COMMENT_MULTIPLE_16: Outline = Outline {
    grid: 16,
    ink: &[0, 3584, 2305, 1, 3584, 2747, 2, 3737, 2659, 3840, 2494, 3840, 2304, 1, 3840, 1536, 2, 3840, 970, 3382, 512, 2816, 512, 1, 1280, 512, 2, 1090, 512, 925, 615, 836, 768, 1, 2816, 768, 2, 2969, 768, 3111, 813, 3230, 889, 2, 3443, 1026, 3584, 1265, 3584, 1536, 1, 3584, 2304, 1, 3584, 2305, 3, 0, 768, 1024, 2, 485, 1024, 256, 1253, 256, 1536, 1, 256, 2816, 2, 256, 3099, 485, 3328, 768, 3328, 1, 768, 3584, 2, 768, 3793, 1005, 3914, 1175, 3791, 1, 1811, 3328, 1, 2816, 3328, 2, 3099, 3328, 3328, 3099, 3328, 2816, 1, 3328, 1536, 2, 3328, 1253, 3099, 1024, 2816, 1024, 1, 768, 1024, 3, 0, 512, 1536, 2, 512, 1395, 627, 1280, 768, 1280, 1, 2816, 1280, 2, 2957, 1280, 3072, 1395, 3072, 1536, 1, 3072, 2816, 2, 3072, 2957, 2957, 3072, 2816, 3072, 1, 1727, 3072, 1, 1024, 3584, 1, 1024, 3072, 1, 768, 3072, 2, 627, 3072, 512, 2957, 512, 2816, 1, 512, 1536, 3],
    destructive: &[],
};

static COMMENT_MULTIPLE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 3684, 1053, 2, 4068, 1154, 4352, 1504, 4352, 1920, 1, 4352, 3456, 2, 4507, 3339, 4608, 3153, 4608, 2944, 1, 4608, 1920, 2, 4608, 1284, 4092, 768, 3456, 768, 1, 1664, 768, 2, 1455, 768, 1269, 869, 1152, 1024, 1, 3456, 1024, 2, 3487, 1024, 3517, 1026, 3548, 1029, 2, 3594, 1033, 3640, 1042, 3684, 1053, 3, 0, 1152, 1280, 2, 799, 1280, 512, 1567, 512, 1920, 1, 512, 3456, 2, 512, 3809, 799, 4096, 1152, 4096, 1, 1280, 4096, 1, 1280, 4351, 2, 1280, 4560, 1518, 4681, 1687, 4557, 1, 2319, 4096, 1, 3456, 4096, 2, 3809, 4096, 4096, 3809, 4096, 3456, 1, 4096, 1920, 2, 4096, 1567, 3809, 1280, 3456, 1280, 1, 1152, 1280, 3, 0, 768, 1920, 2, 768, 1708, 940, 1536, 1152, 1536, 1, 3456, 1536, 2, 3668, 1536, 3840, 1708, 3840, 1920, 1, 3840, 3456, 2, 3840, 3668, 3668, 3840, 3456, 3840, 1, 2235, 3840, 1, 1536, 4351, 1, 1536, 3840, 1, 1152, 3840, 2, 940, 3840, 768, 3668, 768, 3456, 1, 768, 1920, 3],
    destructive: &[],
};

static COPY_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1280, 1536, 1, 896, 1536, 2, 684, 1536, 512, 1708, 512, 1920, 1, 512, 3200, 2, 512, 3412, 684, 3584, 896, 3584, 1, 1920, 3584, 2, 2132, 3584, 2304, 3412, 2304, 3200, 1, 2304, 3072, 1, 2560, 3072, 1, 2560, 3200, 2, 2560, 3553, 2273, 3840, 1920, 3840, 1, 896, 3840, 2, 543, 3840, 256, 3553, 256, 3200, 1, 256, 1920, 2, 256, 1567, 543, 1280, 896, 1280, 1, 1280, 1280, 1, 1280, 1536, 3, 0, 3200, 256, 2, 3553, 256, 3840, 543, 3840, 896, 1, 3840, 2176, 2, 3840, 2529, 3553, 2816, 3200, 2816, 1, 2176, 2816, 2, 1823, 2816, 1536, 2529, 1536, 2176, 1, 1536, 896, 2, 1536, 543, 1823, 256, 2176, 256, 1, 3200, 256, 3, 0, 2176, 512, 2, 1964, 512, 1792, 684, 1792, 896, 1, 1792, 2176, 2, 1792, 2388, 1964, 2560, 2176, 2560, 1, 3200, 2560, 2, 3412, 2560, 3584, 2388, 3584, 2176, 1, 3584, 896, 2, 3584, 684, 3412, 512, 3200, 512, 1, 2176, 512, 3],
    destructive: &[],
};

static COPY_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1792, 1792, 1, 1280, 1792, 2, 997, 1792, 768, 2021, 768, 2304, 1, 768, 3840, 2, 768, 4123, 997, 4352, 1280, 4352, 1, 2304, 4352, 2, 2587, 4352, 2816, 4123, 2816, 3840, 1, 3072, 3840, 2, 3072, 4264, 2728, 4608, 2304, 4608, 1, 1280, 4608, 2, 856, 4608, 512, 4264, 512, 3840, 1, 512, 2304, 2, 512, 1880, 856, 1536, 1280, 1536, 1, 1792, 1536, 1, 1792, 1792, 3, 0, 3840, 512, 2, 4264, 512, 4608, 856, 4608, 1280, 1, 4608, 2816, 2, 4608, 3240, 4264, 3584, 3840, 3584, 1, 2816, 3584, 2, 2392, 3584, 2048, 3240, 2048, 2816, 1, 2048, 1280, 2, 2048, 856, 2392, 512, 2816, 512, 1, 3840, 512, 3, 0, 2816, 768, 2, 2533, 768, 2304, 997, 2304, 1280, 1, 2304, 2816, 2, 2304, 3099, 2533, 3328, 2816, 3328, 1, 3840, 3328, 2, 4123, 3328, 4352, 3099, 4352, 2816, 1, 4352, 1280, 2, 4352, 997, 4123, 768, 3840, 768, 1, 2816, 768, 3],
    destructive: &[],
};

static COPY_SELECT_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1792, 1792, 1, 1280, 1792, 2, 997, 1792, 768, 2021, 768, 2304, 1, 768, 3840, 2, 768, 4123, 997, 4352, 1280, 4352, 1, 2304, 4352, 2, 2587, 4352, 2816, 4123, 2816, 3840, 1, 3072, 3840, 2, 3072, 4264, 2728, 4608, 2304, 4608, 1, 1280, 4608, 2, 856, 4608, 512, 4264, 512, 3840, 1, 512, 2304, 2, 512, 1880, 856, 1536, 1280, 1536, 1, 1792, 1536, 1, 1792, 1792, 3, 0, 2176, 2816, 2, 2247, 2816, 2302, 2874, 2320, 2943, 2, 2376, 3164, 2577, 3328, 2816, 3328, 1, 3008, 3328, 2, 3079, 3328, 3136, 3385, 3136, 3456, 2, 3136, 3527, 3079, 3584, 3008, 3584, 1, 2816, 3584, 2, 2435, 3584, 2119, 3307, 2059, 2943, 2, 2047, 2874, 2105, 2816, 2176, 2816, 3, 0, 4480, 2816, 2, 4551, 2816, 4609, 2874, 4598, 2943, 2, 4537, 3307, 4221, 3584, 3840, 3584, 1, 3648, 3584, 2, 3577, 3584, 3520, 3527, 3520, 3456, 2, 3520, 3385, 3577, 3328, 3648, 3328, 1, 3840, 3328, 2, 4079, 3328, 4280, 3164, 4336, 2943, 2, 4354, 2874, 4409, 2816, 4480, 2816, 3, 0, 2176, 1664, 2, 2247, 1664, 2304, 1721, 2304, 1792, 1, 2304, 2304, 2, 2304, 2375, 2247, 2432, 2176, 2432, 2, 2105, 2432, 2048, 2375, 2048, 2304, 1, 2048, 1792, 2, 2048, 1721, 2105, 1664, 2176, 1664, 3, 0, 4480, 1664, 2, 4551, 1664, 4608, 1721, 4608, 1792, 1, 4608, 2304, 2, 4608, 2375, 4551, 2432, 4480, 2432, 2, 4409, 2432, 4352, 2375, 4352, 2304, 1, 4352, 1792, 2, 4352, 1721, 4409, 1664, 4480, 1664, 3, 0, 3008, 512, 2, 3079, 512, 3136, 569, 3136, 640, 2, 3136, 711, 3079, 768, 3008, 768, 1, 2816, 768, 2, 2577, 768, 2376, 932, 2320, 1153, 2, 2302, 1222, 2247, 1280, 2176, 1280, 2, 2105, 1280, 2047, 1222, 2059, 1152, 2, 2119, 789, 2435, 512, 2816, 512, 1, 3008, 512, 3, 0, 3840, 512, 2, 4221, 512, 4537, 789, 4598, 1152, 2, 4609, 1222, 4551, 1280, 4480, 1280, 2, 4409, 1280, 4354, 1222, 4336, 1153, 2, 4280, 932, 4079, 768, 3840, 768, 1, 3648, 768, 2, 3577, 768, 3520, 711, 3520, 640, 2, 3520, 569, 3577, 512, 3648, 512, 1, 3840, 512, 3],
    destructive: &[],
};

static CROP_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1280, 384, 2, 1280, 313, 1223, 256, 1152, 256, 2, 1081, 256, 1024, 313, 1024, 384, 1, 1024, 1024, 1, 384, 1024, 2, 313, 1024, 256, 1081, 256, 1152, 2, 256, 1223, 313, 1280, 384, 1280, 1, 1024, 1280, 1, 1024, 2432, 2, 1024, 2785, 1311, 3072, 1664, 3072, 1, 2816, 3072, 1, 2816, 3712, 2, 2816, 3783, 2873, 3840, 2944, 3840, 2, 3015, 3840, 3072, 3783, 3072, 3712, 1, 3072, 3072, 1, 3712, 3072, 2, 3783, 3072, 3840, 3015, 3840, 2944, 2, 3840, 2873, 3783, 2816, 3712, 2816, 1, 1664, 2816, 2, 1452, 2816, 1280, 2644, 1280, 2432, 1, 1280, 384, 3, 0, 2816, 1664, 1, 2816, 2560, 1, 3072, 2560, 1, 3072, 1664, 2, 3072, 1311, 2785, 1024, 2432, 1024, 1, 1536, 1024, 1, 1536, 1280, 1, 2432, 1280, 2, 2644, 1280, 2816, 1452, 2816, 1664, 3],
    destructive: &[],
};

static CROP_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1536, 640, 2, 1536, 569, 1479, 512, 1408, 512, 2, 1337, 512, 1280, 569, 1280, 640, 1, 1280, 1280, 1, 640, 1280, 2, 569, 1280, 512, 1337, 512, 1408, 2, 512, 1479, 569, 1536, 640, 1536, 1, 1280, 1536, 1, 1280, 3200, 2, 1280, 3553, 1567, 3840, 1920, 3840, 1, 3584, 3840, 1, 3584, 4480, 2, 3584, 4551, 3641, 4608, 3712, 4608, 2, 3783, 4608, 3840, 4551, 3840, 4480, 1, 3840, 3840, 1, 4480, 3840, 2, 4551, 3840, 4608, 3783, 4608, 3712, 2, 4608, 3641, 4551, 3584, 4480, 3584, 1, 1920, 3584, 2, 1708, 3584, 1536, 3412, 1536, 3200, 1, 1536, 640, 3, 0, 3584, 1920, 1, 3584, 3328, 1, 3840, 3328, 1, 3840, 1920, 2, 3840, 1567, 3553, 1280, 3200, 1280, 1, 1792, 1280, 1, 1792, 1536, 1, 3200, 1536, 2, 3412, 1536, 3584, 1708, 3584, 1920, 3],
    destructive: &[],
};

static CURSOR_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1024, 768, 2, 1024, 557, 1265, 436, 1434, 563, 1, 3481, 2099, 2, 3678, 2247, 3574, 2560, 3328, 2560, 1, 2318, 2560, 2, 2238, 2560, 2163, 2597, 2115, 2660, 1, 1484, 3483, 2, 1335, 3677, 1024, 3572, 1024, 3327, 1, 1024, 768, 3, 0, 3328, 2304, 1, 1280, 768, 1, 1280, 3327, 1, 1912, 2504, 2, 2009, 2378, 2159, 2304, 2318, 2304, 1, 3328, 2304, 3],
    destructive: &[],
};

static CURSOR_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1280, 783, 2, 1280, 567, 1532, 448, 1699, 585, 1, 4516, 2905, 2, 4702, 3058, 4594, 3359, 4354, 3359, 1, 2922, 3359, 2, 2811, 3359, 2705, 3407, 2632, 3492, 1, 1730, 4534, 2, 1574, 4713, 1280, 4604, 1280, 4367, 1, 1280, 783, 3, 0, 4354, 3103, 1, 1536, 783, 1, 1536, 4367, 1, 2438, 3324, 2, 2560, 3184, 2736, 3103, 2922, 3103, 1, 4354, 3103, 3],
    destructive: &[],
};

static CURSOR_32: Outline = Outline {
    grid: 32,
    ink: &[0, 2304, 1165, 1, 2304, 6951, 1, 3708, 5029, 2, 3901, 4765, 4208, 4609, 4535, 4609, 1, 6710, 4609, 1, 2304, 1165, 3, 0, 1792, 892, 2, 1792, 577, 2155, 399, 2404, 594, 1, 7266, 4393, 2, 7571, 4632, 7402, 5121, 7015, 5121, 1, 4535, 5121, 2, 4371, 5121, 4218, 5199, 4121, 5331, 1, 2528, 7513, 2, 2295, 7831, 1792, 7667, 1792, 7273, 1, 1792, 892, 3],
    destructive: &[],
};

static CUT_16: Outline = Outline {
    grid: 16,
    ink: &[0, 3016, 276, 2, 3075, 317, 3090, 397, 3052, 456, 1, 2358, 1498, 1, 2202, 1265, 1, 2836, 312, 2, 2877, 253, 2957, 238, 3016, 276, 3, 0, 2772, 2584, 2, 2827, 2568, 2885, 2560, 2944, 2560, 1, 2944, 2560, 2, 3297, 2560, 3584, 2847, 3584, 3200, 2, 3584, 3553, 3297, 3840, 2944, 3840, 2, 2591, 3840, 2304, 3553, 2304, 3200, 2, 2304, 2999, 2397, 2819, 2543, 2702, 1, 2048, 1959, 1, 1554, 2702, 2, 1699, 2820, 1792, 2999, 1792, 3200, 2, 1792, 3553, 1505, 3840, 1152, 3840, 2, 799, 3840, 512, 3553, 512, 3200, 2, 512, 2847, 799, 2560, 1152, 2560, 2, 1211, 2560, 1268, 2568, 1322, 2583, 1, 1893, 1726, 1, 1046, 455, 2, 1006, 396, 1022, 317, 1081, 278, 2, 1139, 238, 1219, 254, 1258, 313, 1, 2772, 2584, 3, 0, 768, 3200, 2, 768, 3412, 940, 3584, 1152, 3584, 2, 1364, 3584, 1536, 3412, 1536, 3200, 2, 1536, 2988, 1364, 2816, 1152, 2816, 2, 940, 2816, 768, 2988, 768, 3200, 3, 0, 2560, 3200, 2, 2560, 3412, 2732, 3584, 2944, 3584, 2, 3156, 3584, 3328, 3412, 3328, 3200, 2, 3328, 2988, 3156, 2816, 2944, 2816, 2, 2732, 2816, 2560, 2988, 2560, 3200, 3],
    destructive: &[],
};

static CUT_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1515, 570, 2, 1477, 511, 1398, 494, 1338, 533, 2, 1279, 571, 1262, 650, 1301, 710, 1, 2407, 2414, 1, 1915, 3172, 2, 1803, 3108, 1674, 3072, 1536, 3072, 2, 1112, 3072, 768, 3416, 768, 3840, 2, 768, 4264, 1112, 4608, 1536, 4608, 2, 1960, 4608, 2304, 4264, 2304, 3840, 2, 2304, 3647, 2233, 3470, 2115, 3335, 1, 2560, 2649, 1, 3005, 3335, 2, 2887, 3470, 2816, 3647, 2816, 3840, 2, 2816, 4264, 3160, 4608, 3584, 4608, 2, 4008, 4608, 4352, 4264, 4352, 3840, 2, 4352, 3416, 4008, 3072, 3584, 3072, 2, 3446, 3072, 3317, 3108, 3205, 3172, 1, 1515, 570, 3, 0, 3584, 4352, 2, 3301, 4352, 3072, 4123, 3072, 3840, 2, 3072, 3557, 3301, 3328, 3584, 3328, 2, 3867, 3328, 4096, 3557, 4096, 3840, 2, 4096, 4123, 3867, 4352, 3584, 4352, 3, 0, 1024, 3840, 2, 1024, 3557, 1253, 3328, 1536, 3328, 2, 1819, 3328, 2048, 3557, 2048, 3840, 2, 2048, 4123, 1819, 4352, 1536, 4352, 2, 1253, 4352, 1024, 4123, 1024, 3840, 3, 0, 2865, 2179, 1, 2713, 1944, 1, 3605, 570, 2, 3643, 511, 3722, 494, 3782, 533, 2, 3841, 571, 3858, 650, 3819, 710, 1, 2865, 2179, 3],
    destructive: &[],
};

static DARK_THEME_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2560, 768, 2, 3550, 768, 4352, 1570, 4352, 2560, 2, 4352, 3550, 3550, 4352, 2560, 4352, 1, 2560, 768, 3, 0, 2560, 512, 2, 1429, 512, 512, 1429, 512, 2560, 2, 512, 3691, 1429, 4608, 2560, 4608, 2, 3691, 4608, 4608, 3691, 4608, 2560, 2, 4608, 1429, 3691, 512, 2560, 512, 3],
    destructive: &[],
};

static DELETE_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1792, 768, 1, 2304, 768, 2, 2304, 627, 2189, 512, 2048, 512, 2, 1907, 512, 1792, 627, 1792, 768, 3, 0, 1536, 768, 2, 1536, 485, 1765, 256, 2048, 256, 2, 2331, 256, 2560, 485, 2560, 768, 1, 3584, 768, 2, 3655, 768, 3712, 825, 3712, 896, 2, 3712, 967, 3655, 1024, 3584, 1024, 1, 3440, 1024, 1, 3131, 3286, 2, 3088, 3604, 2817, 3840, 2497, 3840, 1, 1599, 3840, 2, 1279, 3840, 1008, 3604, 965, 3286, 1, 656, 1024, 1, 512, 1024, 2, 441, 1024, 384, 967, 384, 896, 2, 384, 825, 441, 768, 512, 768, 1, 1536, 768, 3, 0, 1792, 1664, 2, 1792, 1593, 1735, 1536, 1664, 1536, 2, 1593, 1536, 1536, 1593, 1536, 1664, 1, 1536, 2944, 2, 1536, 3015, 1593, 3072, 1664, 3072, 2, 1735, 3072, 1792, 3015, 1792, 2944, 1, 1792, 1664, 3, 0, 2432, 1536, 2, 2503, 1536, 2560, 1593, 2560, 1664, 1, 2560, 2944, 2, 2560, 3015, 2503, 3072, 2432, 3072, 2, 2361, 3072, 2304, 3015, 2304, 2944, 1, 2304, 1664, 2, 2304, 1593, 2361, 1536, 2432, 1536, 3, 0, 1218, 3252, 2, 1244, 3442, 1407, 3584, 1599, 3584, 1, 2497, 3584, 2, 2689, 3584, 2852, 3442, 2878, 3252, 1, 3181, 1024, 1, 915, 1024, 1, 1218, 3252, 3],
    destructive: &[],
};

static DELETE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2176, 1024, 1, 2944, 1024, 2, 2944, 812, 2772, 640, 2560, 640, 2, 2348, 640, 2176, 812, 2176, 1024, 3, 0, 1920, 1024, 2, 1920, 671, 2207, 384, 2560, 384, 2, 2913, 384, 3200, 671, 3200, 1024, 1, 4480, 1024, 2, 4551, 1024, 4608, 1081, 4608, 1152, 2, 4608, 1223, 4551, 1280, 4480, 1280, 1, 4210, 1280, 1, 3905, 3928, 2, 3860, 4316, 3532, 4608, 3142, 4608, 1, 1978, 4608, 2, 1588, 4608, 1260, 4316, 1215, 3928, 1, 910, 1280, 1, 640, 1280, 2, 569, 1280, 512, 1223, 512, 1152, 2, 512, 1081, 569, 1024, 640, 1024, 1, 1920, 1024, 3, 0, 1470, 3899, 2, 1500, 4157, 1718, 4352, 1978, 4352, 1, 3142, 4352, 2, 3402, 4352, 3620, 4157, 3650, 3899, 1, 3952, 1280, 1, 1168, 1280, 1, 1470, 3899, 3, 0, 2176, 1920, 2, 2247, 1920, 2304, 1977, 2304, 2048, 1, 2304, 3584, 2, 2304, 3655, 2247, 3712, 2176, 3712, 2, 2105, 3712, 2048, 3655, 2048, 3584, 1, 2048, 2048, 2, 2048, 1977, 2105, 1920, 2176, 1920, 3, 0, 3072, 2048, 2, 3072, 1977, 3015, 1920, 2944, 1920, 2, 2873, 1920, 2816, 1977, 2816, 2048, 1, 2816, 3584, 2, 2816, 3655, 2873, 3712, 2944, 3712, 2, 3015, 3712, 3072, 3655, 3072, 3584, 1, 3072, 2048, 3],
    destructive: &[],
};

static DISMISS_16: Outline = Outline {
    grid: 16,
    ink: &[0, 663, 695, 1, 677, 677, 2, 722, 633, 791, 628, 841, 663, 1, 859, 677, 1, 2048, 1867, 1, 3237, 677, 2, 3287, 628, 3369, 628, 3419, 677, 2, 3468, 727, 3468, 809, 3419, 859, 1, 2229, 2048, 1, 3419, 3237, 2, 3463, 3282, 3468, 3351, 3433, 3401, 1, 3419, 3419, 2, 3374, 3463, 3305, 3468, 3255, 3433, 1, 3237, 3419, 1, 2048, 2229, 1, 859, 3419, 2, 809, 3468, 727, 3468, 677, 3419, 2, 628, 3369, 628, 3287, 677, 3237, 1, 1867, 2048, 1, 677, 859, 2, 633, 814, 628, 745, 663, 695, 1, 677, 677, 1, 663, 695, 3],
    destructive: &[],
};

static DISMISS_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1047, 1079, 1, 1061, 1061, 2, 1106, 1017, 1175, 1012, 1225, 1047, 1, 1243, 1061, 1, 2560, 2379, 1, 3877, 1061, 2, 3922, 1017, 3991, 1012, 4041, 1047, 1, 4059, 1061, 2, 4103, 1106, 4108, 1175, 4073, 1225, 1, 4059, 1243, 1, 2741, 2560, 1, 4059, 3877, 2, 4103, 3922, 4108, 3991, 4073, 4041, 1, 4059, 4059, 2, 4014, 4103, 3945, 4108, 3895, 4073, 1, 3877, 4059, 1, 2560, 2741, 1, 1243, 4059, 2, 1198, 4103, 1129, 4108, 1079, 4073, 1, 1061, 4059, 2, 1017, 4014, 1012, 3945, 1047, 3895, 1, 1061, 3877, 1, 2379, 2560, 1, 1061, 1243, 2, 1017, 1198, 1012, 1129, 1047, 1079, 1, 1061, 1061, 1, 1047, 1079, 3],
    destructive: &[],
};

static DISMISS_CIRCLE_16: Outline = Outline {
    grid: 16,
    ink: &[0, 512, 2048, 2, 512, 1200, 1200, 512, 2048, 512, 2, 2896, 512, 3584, 1200, 3584, 2048, 2, 3584, 2896, 2896, 3584, 2048, 3584, 2, 1200, 3584, 512, 2896, 512, 2048, 3, 0, 2048, 256, 2, 1058, 256, 256, 1058, 256, 2048, 2, 256, 3038, 1058, 3840, 2048, 3840, 2, 3038, 3840, 3840, 3038, 3840, 2048, 2, 3840, 1058, 3038, 256, 2048, 256, 3, 0, 1627, 1445, 2, 1577, 1396, 1495, 1396, 1445, 1445, 2, 1396, 1495, 1396, 1577, 1445, 1627, 1, 1867, 2048, 1, 1445, 2469, 2, 1396, 2519, 1396, 2601, 1445, 2651, 2, 1495, 2700, 1577, 2700, 1627, 2651, 1, 2048, 2229, 1, 2469, 2651, 2, 2519, 2700, 2601, 2700, 2651, 2651, 2, 2700, 2601, 2700, 2519, 2651, 2469, 1, 2229, 2048, 1, 2651, 1627, 2, 2700, 1577, 2700, 1495, 2651, 1445, 2, 2601, 1396, 2519, 1396, 2469, 1445, 1, 2048, 1867, 1, 1627, 1445, 3],
    destructive: &[],
};

static DISMISS_CIRCLE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2560, 512, 2, 3691, 512, 4608, 1429, 4608, 2560, 2, 4608, 3691, 3691, 4608, 2560, 4608, 2, 1429, 4608, 512, 3691, 512, 2560, 2, 512, 1429, 1429, 512, 2560, 512, 3, 0, 2560, 768, 2, 1570, 768, 768, 1570, 768, 2560, 2, 768, 3550, 1570, 4352, 2560, 4352, 2, 3550, 4352, 4352, 3550, 4352, 2560, 2, 4352, 1570, 3550, 768, 2560, 768, 3, 0, 1999, 1821, 1, 2017, 1836, 1, 2560, 2379, 1, 3103, 1836, 2, 3147, 1791, 3216, 1787, 3266, 1821, 1, 3284, 1836, 2, 3329, 1880, 3333, 1949, 3299, 1999, 1, 3284, 2017, 1, 2741, 2560, 1, 3284, 3103, 2, 3329, 3147, 3333, 3216, 3299, 3266, 1, 3284, 3284, 2, 3240, 3329, 3171, 3333, 3121, 3299, 1, 3103, 3284, 1, 2560, 2741, 1, 2017, 3284, 2, 1973, 3329, 1904, 3333, 1854, 3299, 1, 1836, 3284, 2, 1791, 3240, 1787, 3171, 1821, 3121, 1, 1836, 3103, 1, 2379, 2560, 1, 1836, 2017, 2, 1791, 1973, 1787, 1904, 1821, 1854, 1, 1836, 1836, 2, 1880, 1791, 1949, 1787, 1999, 1821, 3],
    destructive: &[],
};

static DOCUMENT_ADD_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1536, 256, 2, 1253, 256, 1024, 485, 1024, 768, 1, 1024, 1333, 2, 1107, 1310, 1192, 1294, 1280, 1286, 1, 1280, 768, 2, 1280, 627, 1395, 512, 1536, 512, 1, 2304, 512, 1, 2304, 1152, 2, 2304, 1364, 2476, 1536, 2688, 1536, 1, 3328, 1536, 1, 3328, 3328, 2, 3328, 3469, 3213, 3584, 3072, 3584, 1, 2494, 3584, 2, 2414, 3681, 2321, 3767, 2218, 3840, 1, 3072, 3840, 2, 3355, 3840, 3584, 3611, 3584, 3328, 1, 3584, 1386, 2, 3584, 1284, 3544, 1187, 3472, 1115, 1, 2725, 368, 2, 2653, 296, 2556, 256, 2454, 256, 1, 1536, 256, 3, 0, 3275, 1280, 1, 2688, 1280, 2, 2617, 1280, 2560, 1223, 2560, 1152, 1, 2560, 565, 1, 3275, 1280, 3, 0, 2560, 2688, 2, 2560, 3324, 2044, 3840, 1408, 3840, 2, 772, 3840, 256, 3324, 256, 2688, 2, 256, 2052, 772, 1536, 1408, 1536, 2, 2044, 1536, 2560, 2052, 2560, 2688, 3, 0, 1536, 2176, 2, 1536, 2105, 1479, 2048, 1408, 2048, 2, 1337, 2048, 1280, 2105, 1280, 2176, 1, 1280, 2560, 1, 896, 2560, 2, 825, 2560, 768, 2617, 768, 2688, 2, 768, 2759, 825, 2816, 896, 2816, 1, 1280, 2816, 1, 1280, 3200, 2, 1280, 3271, 1337, 3328, 1408, 3328, 2, 1479, 3328, 1536, 3271, 1536, 3200, 1, 1536, 2816, 1, 1920, 2816, 2, 1991, 2816, 2048, 2759, 2048, 2688, 2, 2048, 2617, 1991, 2560, 1920, 2560, 1, 1536, 2560, 1, 1536, 2176, 3],
    destructive: &[],
};

static DOCUMENT_ADD_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1536, 512, 2, 1253, 512, 1024, 741, 1024, 1024, 1, 1024, 2357, 2, 1107, 2334, 1192, 2318, 1280, 2310, 1, 1280, 1024, 2, 1280, 883, 1395, 768, 1536, 768, 1, 2560, 768, 1, 2560, 1664, 2, 2560, 1876, 2732, 2048, 2944, 2048, 1, 3840, 2048, 1, 3840, 4096, 2, 3840, 4237, 3725, 4352, 3584, 4352, 1, 2662, 4352, 2, 2616, 4444, 2559, 4529, 2494, 4608, 1, 3584, 4608, 2, 3867, 4608, 4096, 4379, 4096, 4096, 1, 4096, 1898, 2, 4096, 1796, 4056, 1699, 3984, 1627, 1, 2981, 624, 2, 2909, 552, 2812, 512, 2710, 512, 1, 1536, 512, 3, 0, 3787, 1792, 1, 2944, 1792, 2, 2873, 1792, 2816, 1735, 2816, 1664, 1, 2816, 821, 1, 3787, 1792, 3, 0, 2560, 3712, 2, 2560, 4348, 2044, 4864, 1408, 4864, 2, 772, 4864, 256, 4348, 256, 3712, 2, 256, 3076, 772, 2560, 1408, 2560, 2, 2044, 2560, 2560, 3076, 2560, 3712, 3, 0, 1536, 3200, 2, 1536, 3129, 1479, 3072, 1408, 3072, 2, 1337, 3072, 1280, 3129, 1280, 3200, 1, 1280, 3584, 1, 896, 3584, 2, 825, 3584, 768, 3641, 768, 3712, 2, 768, 3783, 825, 3840, 896, 3840, 1, 1280, 3840, 1, 1280, 4224, 2, 1280, 4295, 1337, 4352, 1408, 4352, 2, 1479, 4352, 1536, 4295, 1536, 4224, 1, 1536, 3840, 1, 1920, 3840, 2, 1991, 3840, 2048, 3783, 2048, 3712, 2, 2048, 3641, 1991, 3584, 1920, 3584, 1, 1536, 3584, 1, 1536, 3200, 3],
    destructive: &[],
};

static DOCUMENT_ADD_24: Outline = Outline {
    grid: 24,
    ink: &[0, 4736, 5120, 2, 4736, 5190, 4679, 5248, 4608, 5248, 1, 3141, 5248, 2, 3067, 5389, 2974, 5518, 2865, 5632, 1, 4608, 5632, 2, 4891, 5632, 5120, 5403, 5120, 5120, 1, 5120, 2516, 2, 5120, 2380, 5066, 2250, 4970, 2154, 1, 3478, 662, 2, 3386, 571, 3244, 512, 3116, 512, 1, 1536, 512, 2, 1253, 512, 1024, 741, 1024, 1024, 1, 1024, 2944, 2, 1145, 2893, 1274, 2856, 1408, 2836, 1, 1408, 1024, 2, 1408, 954, 1465, 896, 1536, 896, 1, 3072, 896, 1, 3072, 2048, 2, 3072, 2331, 3301, 2560, 3584, 2560, 1, 4736, 2560, 1, 4736, 5120, 3, 0, 3456, 1183, 1, 4449, 2176, 1, 3584, 2176, 2, 3513, 2176, 3456, 2118, 3456, 2048, 1, 3456, 1183, 3, 0, 3072, 4480, 2, 3072, 3702, 2442, 3072, 1664, 3072, 2, 886, 3072, 256, 3702, 256, 4480, 2, 256, 5258, 886, 5888, 1664, 5888, 2, 2442, 5888, 3072, 5258, 3072, 4480, 3, 0, 1792, 4608, 1, 1792, 5249, 2, 1792, 5320, 1735, 5377, 1664, 5377, 2, 1594, 5377, 1536, 5320, 1536, 5249, 1, 1536, 4608, 1, 895, 4608, 2, 824, 4608, 767, 4551, 767, 4480, 2, 767, 4409, 824, 4352, 895, 4352, 1, 1536, 4352, 1, 1536, 3712, 2, 1536, 3641, 1593, 3584, 1664, 3584, 2, 1735, 3584, 1792, 3641, 1792, 3712, 1, 1792, 4352, 1, 2431, 4352, 2, 2502, 4352, 2559, 4409, 2559, 4480, 2, 2559, 4551, 2502, 4608, 2431, 4608, 1, 1792, 4608, 3],
    destructive: &[],
};

static DOCUMENT_ARROW_RIGHT_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1024, 768, 2, 1024, 485, 1253, 256, 1536, 256, 1, 2454, 256, 2, 2556, 256, 2653, 296, 2725, 368, 1, 3472, 1115, 2, 3544, 1187, 3584, 1284, 3584, 1386, 1, 3584, 3328, 2, 3584, 3611, 3355, 3840, 3072, 3840, 1, 2218, 3840, 2, 2321, 3767, 2414, 3681, 2494, 3584, 1, 3072, 3584, 2, 3213, 3584, 3328, 3469, 3328, 3328, 1, 3328, 1536, 1, 2688, 1536, 2, 2476, 1536, 2304, 1364, 2304, 1152, 1, 2304, 512, 1, 1536, 512, 2, 1395, 512, 1280, 627, 1280, 768, 1, 1280, 1286, 2, 1192, 1294, 1107, 1310, 1024, 1333, 1, 1024, 768, 3, 0, 2688, 1280, 1, 3275, 1280, 1, 2560, 565, 1, 2560, 1152, 2, 2560, 1223, 2617, 1280, 2688, 1280, 3, 0, 1408, 1536, 2, 2044, 1536, 2560, 2052, 2560, 2688, 2, 2560, 3324, 2044, 3840, 1408, 3840, 2, 772, 3840, 256, 3324, 256, 2688, 2, 256, 2052, 772, 1536, 1408, 1536, 3, 0, 2010, 2779, 1, 2011, 2778, 2, 2023, 2766, 2032, 2752, 2038, 2737, 2, 2044, 2722, 2048, 2706, 2048, 2689, 1, 2048, 2688, 1, 2048, 2687, 2, 2048, 2670, 2044, 2654, 2038, 2639, 2, 2032, 2624, 2023, 2610, 2011, 2597, 1, 1499, 2085, 2, 1449, 2036, 1367, 2036, 1317, 2085, 2, 1268, 2135, 1268, 2217, 1317, 2267, 1, 1611, 2560, 1, 896, 2560, 2, 825, 2560, 768, 2617, 768, 2688, 2, 768, 2759, 825, 2816, 896, 2816, 1, 1611, 2816, 1, 1317, 3109, 2, 1268, 3159, 1268, 3241, 1317, 3291, 2, 1367, 3340, 1449, 3340, 1499, 3291, 1, 2010, 2779, 3],
    destructive: &[],
};

static DOCUMENT_ARROW_RIGHT_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1536, 512, 2, 1253, 512, 1024, 741, 1024, 1024, 1, 1024, 2357, 2, 1107, 2334, 1192, 2318, 1280, 2310, 1, 1280, 1024, 2, 1280, 883, 1395, 768, 1536, 768, 1, 2560, 768, 1, 2560, 1664, 2, 2560, 1876, 2732, 2048, 2944, 2048, 1, 3840, 2048, 1, 3840, 4096, 2, 3840, 4237, 3725, 4352, 3584, 4352, 1, 2662, 4352, 2, 2616, 4444, 2559, 4529, 2494, 4608, 1, 3584, 4608, 2, 3867, 4608, 4096, 4379, 4096, 4096, 1, 4096, 1898, 2, 4096, 1796, 4056, 1699, 3984, 1627, 1, 2981, 624, 2, 2909, 552, 2812, 512, 2710, 512, 1, 1536, 512, 3, 0, 3787, 1792, 1, 2944, 1792, 2, 2873, 1792, 2816, 1735, 2816, 1664, 1, 2816, 821, 1, 3787, 1792, 3, 0, 1408, 4864, 2, 2044, 4864, 2560, 4348, 2560, 3712, 2, 2560, 3076, 2044, 2560, 1408, 2560, 2, 772, 2560, 256, 3076, 256, 3712, 2, 256, 4348, 772, 4864, 1408, 4864, 3, 0, 1499, 4315, 2, 1449, 4364, 1367, 4364, 1317, 4315, 2, 1268, 4265, 1268, 4183, 1317, 4133, 1, 1611, 3840, 1, 896, 3840, 2, 825, 3840, 768, 3783, 768, 3712, 2, 768, 3641, 825, 3584, 896, 3584, 1, 1611, 3584, 1, 1317, 3291, 2, 1268, 3241, 1268, 3159, 1317, 3109, 2, 1367, 3060, 1449, 3060, 1499, 3109, 1, 2011, 3621, 2, 2023, 3634, 2032, 3648, 2038, 3663, 2, 2044, 3678, 2048, 3694, 2048, 3711, 1, 2048, 3712, 1, 2048, 3713, 2, 2048, 3730, 2044, 3746, 2038, 3761, 2, 2032, 3776, 2023, 3790, 2011, 3802, 1, 2010, 3803, 1, 1499, 4315, 3],
    destructive: &[],
};

static DOCUMENT_ARROW_RIGHT_24: Outline = Outline {
    grid: 24,
    ink: &[0, 4736, 5120, 2, 4736, 5190, 4679, 5248, 4608, 5248, 1, 3141, 5248, 2, 3067, 5389, 2974, 5518, 2865, 5632, 1, 4608, 5632, 2, 4891, 5632, 5120, 5403, 5120, 5120, 1, 5120, 2516, 2, 5120, 2380, 5066, 2250, 4970, 2154, 1, 3478, 662, 2, 3384, 568, 3248, 512, 3116, 512, 1, 1536, 512, 2, 1253, 512, 1024, 741, 1024, 1024, 1, 1024, 2944, 2, 1145, 2893, 1274, 2856, 1408, 2836, 1, 1408, 1024, 2, 1408, 954, 1465, 896, 1536, 896, 1, 3072, 896, 1, 3072, 2048, 2, 3072, 2331, 3301, 2560, 3584, 2560, 1, 4736, 2560, 1, 4736, 5120, 3, 0, 3456, 1183, 1, 4449, 2176, 1, 3584, 2176, 2, 3513, 2176, 3456, 2118, 3456, 2048, 1, 3456, 1183, 3, 0, 3072, 4480, 2, 3072, 5258, 2442, 5888, 1664, 5888, 2, 886, 5888, 256, 5258, 256, 4480, 2, 256, 3702, 886, 3072, 1664, 3072, 2, 2442, 3072, 3072, 3702, 3072, 4480, 3, 0, 896, 4352, 2, 825, 4352, 768, 4409, 768, 4480, 2, 768, 4551, 825, 4608, 896, 4608, 1, 2123, 4608, 1, 1701, 5029, 2, 1652, 5079, 1652, 5161, 1701, 5211, 2, 1751, 5260, 1833, 5260, 1883, 5211, 1, 2523, 4571, 2, 2572, 4521, 2572, 4439, 2523, 4389, 1, 1883, 3749, 2, 1833, 3700, 1751, 3700, 1701, 3749, 2, 1652, 3799, 1652, 3881, 1701, 3931, 1, 2123, 4352, 1, 896, 4352, 3],
    destructive: &[],
};

static DOCUMENT_CHECKMARK_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1536, 256, 2, 1253, 256, 1024, 485, 1024, 768, 1, 1024, 1333, 2, 1107, 1310, 1192, 1294, 1280, 1286, 1, 1280, 768, 2, 1280, 627, 1395, 512, 1536, 512, 1, 2304, 512, 1, 2304, 1152, 2, 2304, 1364, 2476, 1536, 2688, 1536, 1, 3328, 1536, 1, 3328, 3328, 2, 3328, 3469, 3213, 3584, 3072, 3584, 1, 2494, 3584, 2, 2414, 3681, 2321, 3767, 2218, 3840, 1, 3072, 3840, 2, 3355, 3840, 3584, 3611, 3584, 3328, 1, 3584, 1386, 2, 3584, 1284, 3544, 1187, 3472, 1115, 1, 2725, 368, 2, 2653, 296, 2556, 256, 2454, 256, 1, 1536, 256, 3, 0, 3275, 1280, 1, 2688, 1280, 2, 2617, 1280, 2560, 1223, 2560, 1152, 1, 2560, 565, 1, 3275, 1280, 3, 0, 2560, 2688, 2, 2560, 3324, 2044, 3840, 1408, 3840, 2, 772, 3840, 256, 3324, 256, 2688, 2, 256, 2052, 772, 1536, 1408, 1536, 2, 2044, 1536, 2560, 2052, 2560, 2688, 3, 0, 2011, 2213, 2, 1961, 2164, 1879, 2164, 1829, 2213, 1, 1152, 2891, 1, 987, 2725, 2, 937, 2676, 855, 2676, 805, 2725, 2, 756, 2775, 756, 2857, 805, 2907, 1, 1061, 3163, 2, 1111, 3212, 1193, 3212, 1243, 3163, 1, 2011, 2395, 2, 2060, 2345, 2060, 2263, 2011, 2213, 3],
    destructive: &[],
};

static DOCUMENT_CHECKMARK_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1536, 512, 2, 1253, 512, 1024, 741, 1024, 1024, 1, 1024, 2357, 2, 1107, 2334, 1192, 2318, 1280, 2310, 1, 1280, 1024, 2, 1280, 883, 1395, 768, 1536, 768, 1, 2560, 768, 1, 2560, 1664, 2, 2560, 1876, 2732, 2048, 2944, 2048, 1, 3840, 2048, 1, 3840, 4096, 2, 3840, 4237, 3725, 4352, 3584, 4352, 1, 2662, 4352, 2, 2616, 4444, 2559, 4529, 2494, 4608, 1, 3584, 4608, 2, 3867, 4608, 4096, 4379, 4096, 4096, 1, 4096, 1898, 2, 4096, 1796, 4056, 1699, 3984, 1627, 1, 2981, 624, 2, 2909, 552, 2812, 512, 2710, 512, 1, 1536, 512, 3, 0, 3787, 1792, 1, 2944, 1792, 2, 2873, 1792, 2816, 1735, 2816, 1664, 1, 2816, 821, 1, 3787, 1792, 3, 0, 2560, 3712, 2, 2560, 4348, 2044, 4864, 1408, 4864, 2, 772, 4864, 256, 4348, 256, 3712, 2, 256, 3076, 772, 2560, 1408, 2560, 2, 2044, 2560, 2560, 3076, 2560, 3712, 3, 0, 2011, 3237, 2, 1961, 3188, 1879, 3188, 1829, 3237, 1, 1152, 3915, 1, 987, 3749, 2, 937, 3700, 855, 3700, 805, 3749, 2, 756, 3799, 756, 3881, 805, 3931, 1, 1061, 4187, 2, 1111, 4236, 1193, 4236, 1243, 4187, 1, 2011, 3419, 2, 2060, 3369, 2060, 3287, 2011, 3237, 3],
    destructive: &[],
};

static DOCUMENT_COPY_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1792, 256, 2, 1509, 256, 1280, 485, 1280, 768, 1, 1280, 2816, 2, 1280, 3099, 1509, 3328, 1792, 3328, 1, 3072, 3328, 2, 3355, 3328, 3584, 3099, 3584, 2816, 1, 3584, 1408, 1, 3584, 1408, 1, 3584, 1130, 2, 3584, 1028, 3543, 931, 3471, 859, 1, 2981, 368, 2, 2909, 296, 2811, 256, 2710, 256, 1, 1792, 256, 3, 0, 3072, 3072, 1, 1792, 3072, 2, 1650, 3072, 1536, 2957, 1536, 2816, 1, 1536, 768, 2, 1536, 627, 1650, 512, 1792, 512, 1, 2560, 512, 1, 2560, 896, 2, 2560, 1108, 2732, 1280, 2944, 1280, 1, 3328, 1280, 1, 3328, 1552, 1, 3328, 1552, 1, 3328, 2816, 2, 3328, 2957, 3213, 3072, 3072, 3072, 3, 0, 3275, 1024, 1, 2944, 1024, 2, 2873, 1024, 2816, 967, 2816, 896, 1, 2816, 565, 1, 3275, 1024, 3, 0, 768, 1024, 2, 768, 883, 883, 768, 1024, 768, 1, 1024, 2816, 2, 1024, 3240, 1368, 3584, 1792, 3584, 1, 3072, 3584, 2, 3072, 3725, 2957, 3840, 2816, 3840, 1, 1738, 3840, 2, 1202, 3840, 768, 3406, 768, 2870, 1, 768, 1024, 3],
    destructive: &[],
};

static DOCUMENT_COPY_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1536, 1024, 2, 1536, 741, 1765, 512, 2048, 512, 1, 2966, 512, 2, 3068, 512, 3165, 552, 3237, 624, 1, 4240, 1627, 2, 4312, 1699, 4352, 1796, 4352, 1898, 1, 4352, 3584, 2, 4352, 3867, 4123, 4096, 3840, 4096, 1, 2048, 4096, 2, 1765, 4096, 1536, 3867, 1536, 3584, 1, 1536, 1024, 3, 0, 2048, 768, 2, 1907, 768, 1792, 883, 1792, 1024, 1, 1792, 3584, 2, 1792, 3725, 1907, 3840, 2048, 3840, 1, 3840, 3840, 2, 3981, 3840, 4096, 3725, 4096, 3584, 1, 4096, 2048, 1, 3200, 2048, 2, 2988, 2048, 2816, 1876, 2816, 1664, 1, 2816, 768, 1, 2048, 768, 3, 0, 3072, 821, 1, 3072, 1664, 2, 3072, 1735, 3129, 1792, 3200, 1792, 1, 4043, 1792, 1, 3072, 821, 3, 0, 1024, 1280, 2, 1024, 1139, 1139, 1024, 1280, 1024, 1, 1280, 3584, 2, 1280, 4008, 1624, 4352, 2048, 4352, 1, 3840, 4352, 2, 3840, 4493, 3725, 4608, 3584, 4608, 1, 2032, 4608, 2, 1476, 4608, 1024, 4156, 1024, 3600, 1, 1024, 1280, 3],
    destructive: &[],
};

static DOCUMENT_DISMISS_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1024, 768, 2, 1024, 485, 1253, 256, 1536, 256, 1, 2454, 256, 2, 2556, 256, 2653, 296, 2725, 368, 1, 3472, 1115, 2, 3544, 1187, 3584, 1284, 3584, 1386, 1, 3584, 3328, 2, 3584, 3611, 3355, 3840, 3072, 3840, 1, 2218, 3840, 2, 2321, 3767, 2414, 3681, 2494, 3584, 1, 3072, 3584, 2, 3213, 3584, 3328, 3469, 3328, 3328, 1, 3328, 1536, 1, 2688, 1536, 2, 2476, 1536, 2304, 1364, 2304, 1152, 1, 2304, 512, 1, 1536, 512, 2, 1395, 512, 1280, 627, 1280, 768, 1, 1280, 1286, 2, 1192, 1294, 1107, 1310, 1024, 1333, 1, 1024, 768, 3, 0, 2688, 1280, 1, 3275, 1280, 1, 2560, 565, 1, 2560, 1152, 2, 2560, 1223, 2617, 1280, 2688, 1280, 3, 0, 593, 1873, 2, 144, 2323, 144, 3053, 593, 3503, 2, 1043, 3952, 1773, 3952, 2223, 3503, 2, 2672, 3053, 2672, 2323, 2223, 1873, 2, 1773, 1424, 1043, 1424, 593, 1873, 3, 0, 1861, 3141, 2, 1811, 3191, 1730, 3191, 1680, 3141, 1, 1408, 2869, 1, 1136, 3141, 2, 1086, 3191, 1005, 3191, 955, 3141, 2, 905, 3091, 905, 3010, 955, 2960, 1, 1227, 2688, 1, 955, 2416, 2, 905, 2366, 905, 2285, 955, 2235, 2, 1005, 2185, 1086, 2185, 1136, 2235, 1, 1408, 2507, 1, 1680, 2235, 2, 1730, 2185, 1811, 2185, 1861, 2235, 2, 1911, 2285, 1911, 2366, 1861, 2416, 1, 1589, 2688, 1, 1861, 2960, 2, 1911, 3010, 1911, 3091, 1861, 3141, 3],
    destructive: &[],
};

static DOCUMENT_DISMISS_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1536, 512, 2, 1253, 512, 1024, 741, 1024, 1024, 1, 1024, 2357, 2, 1107, 2334, 1192, 2318, 1280, 2310, 1, 1280, 1024, 2, 1280, 883, 1395, 768, 1536, 768, 1, 2560, 768, 1, 2560, 1664, 2, 2560, 1876, 2732, 2048, 2944, 2048, 1, 3840, 2048, 1, 3840, 4096, 2, 3840, 4237, 3725, 4352, 3584, 4352, 1, 2662, 4352, 2, 2616, 4444, 2559, 4529, 2494, 4608, 1, 3584, 4608, 2, 3867, 4608, 4096, 4379, 4096, 4096, 1, 4096, 1898, 2, 4096, 1796, 4056, 1699, 3984, 1627, 1, 2981, 624, 2, 2909, 552, 2812, 512, 2710, 512, 1, 1536, 512, 3, 0, 3787, 1792, 1, 2944, 1792, 2, 2873, 1792, 2816, 1735, 2816, 1664, 1, 2816, 821, 1, 3787, 1792, 3, 0, 2223, 4527, 2, 2672, 4077, 2672, 3347, 2223, 2897, 2, 1773, 2448, 1043, 2448, 593, 2897, 2, 144, 3347, 144, 4077, 593, 4527, 2, 1043, 4976, 1773, 4976, 2223, 4527, 3, 0, 955, 3259, 2, 1005, 3209, 1086, 3209, 1136, 3259, 1, 1408, 3531, 1, 1680, 3259, 2, 1730, 3209, 1811, 3209, 1861, 3259, 2, 1911, 3309, 1911, 3390, 1861, 3440, 1, 1589, 3712, 1, 1860, 3984, 2, 1910, 4034, 1910, 4115, 1860, 4165, 2, 1811, 4215, 1729, 4215, 1679, 4165, 1, 1408, 3893, 1, 1136, 4164, 2, 1086, 4214, 1005, 4214, 955, 4164, 2, 905, 4115, 905, 4033, 955, 3983, 1, 1227, 3712, 1, 955, 3441, 2, 905, 3391, 905, 3309, 955, 3259, 3],
    destructive: &[],
};

static DOCUMENT_DISMISS_24: Outline = Outline {
    grid: 24,
    ink: &[0, 1664, 3072, 2, 2442, 3072, 3072, 3702, 3072, 4480, 2, 3072, 5258, 2442, 5888, 1664, 5888, 2, 886, 5888, 256, 5258, 256, 4480, 2, 256, 3702, 886, 3072, 1664, 3072, 3, 0, 3105, 512, 2, 3258, 512, 3404, 573, 3512, 680, 1, 4232, 1400, 1, 4951, 2120, 2, 5059, 2228, 5119, 2374, 5119, 2527, 1, 5119, 5056, 2, 5119, 5374, 4861, 5632, 4543, 5632, 1, 2865, 5632, 2, 2974, 5519, 3067, 5389, 3141, 5248, 1, 4543, 5248, 2, 4649, 5248, 4735, 5162, 4735, 5056, 1, 4735, 2561, 1, 3648, 2561, 2, 3343, 2561, 3094, 2324, 3073, 2024, 1, 3072, 1985, 1, 3072, 896, 1, 1600, 896, 2, 1494, 896, 1408, 982, 1408, 1088, 1, 1408, 2836, 2, 1274, 2856, 1145, 2893, 1024, 2944, 1, 1024, 1088, 2, 1024, 770, 1282, 512, 1600, 512, 1, 3105, 512, 3, 0, 2267, 3878, 2, 2217, 3828, 2135, 3828, 2085, 3878, 1, 1664, 4299, 1, 1243, 3878, 2, 1193, 3828, 1111, 3828, 1061, 3878, 2, 1012, 3927, 1012, 4009, 1061, 4058, 1, 1483, 4480, 1, 1061, 4902, 2, 1012, 4951, 1012, 5033, 1061, 5082, 2, 1111, 5132, 1193, 5132, 1243, 5082, 1, 1664, 4661, 1, 2085, 5082, 2, 2135, 5132, 2217, 5132, 2267, 5082, 2, 2316, 5033, 2316, 4951, 2267, 4902, 1, 1845, 4480, 1, 2267, 4058, 2, 2316, 4009, 2316, 3927, 2267, 3878, 3, 0, 3456, 1985, 2, 3456, 2082, 3528, 2163, 3622, 2175, 1, 3648, 2177, 1, 4465, 2177, 1, 3456, 1167, 1, 3456, 1985, 3],
    destructive: &[],
};

static DOCUMENT_FIT_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1280, 256, 2, 997, 256, 768, 485, 768, 768, 1, 768, 3328, 2, 768, 3611, 997, 3840, 1280, 3840, 1, 2816, 3840, 2, 3099, 3840, 3328, 3611, 3328, 3328, 1, 3328, 768, 2, 3328, 485, 3099, 256, 2816, 256, 1, 1280, 256, 3, 0, 1024, 768, 2, 1024, 627, 1139, 512, 1280, 512, 1, 2816, 512, 2, 2957, 512, 3072, 627, 3072, 768, 1, 3072, 3328, 2, 3072, 3469, 2957, 3584, 2816, 3584, 1, 1280, 3584, 2, 1139, 3584, 1024, 3469, 1024, 3328, 1, 1024, 768, 3, 0, 1280, 1024, 2, 1280, 883, 1395, 768, 1536, 768, 1, 1792, 768, 2, 1863, 768, 1920, 825, 1920, 896, 2, 1920, 967, 1863, 1024, 1792, 1024, 1, 1536, 1024, 1, 1536, 1280, 2, 1536, 1351, 1479, 1408, 1408, 1408, 2, 1337, 1408, 1280, 1351, 1280, 1280, 1, 1280, 1024, 3, 0, 1280, 3072, 2, 1280, 3213, 1395, 3328, 1536, 3328, 1, 1792, 3328, 2, 1863, 3328, 1920, 3271, 1920, 3200, 2, 1920, 3129, 1863, 3072, 1792, 3072, 1, 1536, 3072, 1, 1536, 2816, 2, 1536, 2745, 1479, 2688, 1408, 2688, 2, 1337, 2688, 1280, 2745, 1280, 2816, 1, 1280, 3072, 3, 0, 2560, 768, 2, 2701, 768, 2816, 883, 2816, 1024, 1, 2816, 1280, 2, 2816, 1351, 2759, 1408, 2688, 1408, 2, 2617, 1408, 2560, 1351, 2560, 1280, 1, 2560, 1024, 1, 2304, 1024, 2, 2233, 1024, 2176, 967, 2176, 896, 2, 2176, 825, 2233, 768, 2304, 768, 1, 2560, 768, 3, 0, 2816, 3072, 2, 2816, 3213, 2701, 3328, 2560, 3328, 1, 2304, 3328, 2, 2233, 3328, 2176, 3271, 2176, 3200, 2, 2176, 3129, 2233, 3072, 2304, 3072, 1, 2560, 3072, 1, 2560, 2816, 2, 2560, 2745, 2617, 2688, 2688, 2688, 2, 2759, 2688, 2816, 2745, 2816, 2816, 1, 2816, 3072, 3],
    destructive: &[],
};

static DOCUMENT_FIT_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1536, 512, 2, 1253, 512, 1024, 741, 1024, 1024, 1, 1024, 4096, 2, 1024, 4379, 1253, 4608, 1536, 4608, 1, 3584, 4608, 2, 3867, 4608, 4096, 4379, 4096, 4096, 1, 4096, 1024, 2, 4096, 741, 3867, 512, 3584, 512, 1, 1536, 512, 3, 0, 1280, 1024, 2, 1280, 883, 1395, 768, 1536, 768, 1, 3584, 768, 2, 3725, 768, 3840, 883, 3840, 1024, 1, 3840, 4096, 2, 3840, 4237, 3725, 4352, 3584, 4352, 1, 1536, 4352, 2, 1395, 4352, 1280, 4237, 1280, 4096, 1, 1280, 1024, 3, 0, 1920, 1280, 2, 1849, 1280, 1792, 1337, 1792, 1408, 1, 1792, 1664, 2, 1792, 1735, 1735, 1792, 1664, 1792, 2, 1593, 1792, 1536, 1735, 1536, 1664, 1, 1536, 1408, 2, 1536, 1196, 1708, 1024, 1920, 1024, 1, 2176, 1024, 2, 2247, 1024, 2304, 1081, 2304, 1152, 2, 2304, 1223, 2247, 1280, 2176, 1280, 1, 1920, 1280, 3, 0, 1920, 3840, 2, 1849, 3840, 1792, 3783, 1792, 3712, 1, 1792, 3456, 2, 1792, 3385, 1735, 3328, 1664, 3328, 2, 1593, 3328, 1536, 3385, 1536, 3456, 1, 1536, 3712, 2, 1536, 3924, 1708, 4096, 1920, 4096, 1, 2176, 4096, 2, 2247, 4096, 2304, 4039, 2304, 3968, 2, 2304, 3897, 2247, 3840, 2176, 3840, 1, 1920, 3840, 3, 0, 3328, 1408, 2, 3328, 1337, 3271, 1280, 3200, 1280, 1, 2944, 1280, 2, 2873, 1280, 2816, 1223, 2816, 1152, 2, 2816, 1081, 2873, 1024, 2944, 1024, 1, 3200, 1024, 2, 3412, 1024, 3584, 1196, 3584, 1408, 1, 3584, 1664, 2, 3584, 1735, 3527, 1792, 3456, 1792, 2, 3385, 1792, 3328, 1735, 3328, 1664, 1, 3328, 1408, 3, 0, 3200, 3840, 2, 3271, 3840, 3328, 3783, 3328, 3712, 1, 3328, 3456, 2, 3328, 3385, 3385, 3328, 3456, 3328, 2, 3527, 3328, 3584, 3385, 3584, 3456, 1, 3584, 3712, 2, 3584, 3924, 3412, 4096, 3200, 4096, 1, 2944, 4096, 2, 2873, 4096, 2816, 4039, 2816, 3968, 2, 2816, 3897, 2873, 3840, 2944, 3840, 1, 3200, 3840, 3],
    destructive: &[],
};

static DOCUMENT_FIT_24: Outline = Outline {
    grid: 24,
    ink: &[0, 1600, 512, 2, 1282, 512, 1024, 770, 1024, 1088, 1, 1024, 5056, 2, 1024, 5374, 1282, 5632, 1600, 5632, 1, 4544, 5632, 2, 4862, 5632, 5120, 5374, 5120, 5056, 1, 5120, 1088, 2, 5120, 770, 4862, 512, 4544, 512, 1, 1600, 512, 3, 0, 1408, 1088, 2, 1408, 982, 1494, 896, 1600, 896, 1, 4544, 896, 2, 4650, 896, 4736, 982, 4736, 1088, 1, 4736, 5056, 2, 4736, 5162, 4650, 5248, 4544, 5248, 1, 1600, 5248, 2, 1494, 5248, 1408, 5162, 1408, 5056, 1, 1408, 1088, 3, 0, 2304, 1664, 2, 2233, 1664, 2176, 1721, 2176, 1792, 1, 2176, 2112, 2, 2176, 2218, 2090, 2304, 1984, 2304, 2, 1878, 2304, 1792, 2218, 1792, 2112, 1, 1792, 1792, 2, 1792, 1509, 2021, 1280, 2304, 1280, 1, 2624, 1280, 2, 2730, 1280, 2816, 1366, 2816, 1472, 2, 2816, 1578, 2730, 1664, 2624, 1664, 1, 2304, 1664, 3, 0, 2304, 4480, 2, 2233, 4480, 2176, 4423, 2176, 4352, 1, 2176, 4032, 2, 2176, 3926, 2090, 3840, 1984, 3840, 2, 1878, 3840, 1792, 3926, 1792, 4032, 1, 1792, 4352, 2, 1792, 4635, 2021, 4864, 2304, 4864, 1, 2624, 4864, 2, 2730, 4864, 2816, 4778, 2816, 4672, 2, 2816, 4566, 2730, 4480, 2624, 4480, 1, 2304, 4480, 3, 0, 3968, 1792, 2, 3968, 1721, 3911, 1664, 3840, 1664, 1, 3520, 1664, 2, 3414, 1664, 3328, 1578, 3328, 1472, 2, 3328, 1366, 3414, 1280, 3520, 1280, 1, 3840, 1280, 2, 4123, 1280, 4352, 1509, 4352, 1792, 1, 4352, 2112, 2, 4352, 2218, 4266, 2304, 4160, 2304, 2, 4054, 2304, 3968, 2218, 3968, 2112, 1, 3968, 1792, 3, 0, 3840, 4480, 2, 3911, 4480, 3968, 4423, 3968, 4352, 1, 3968, 4032, 2, 3968, 3926, 4054, 3840, 4160, 3840, 2, 4266, 3840, 4352, 3926, 4352, 4032, 1, 4352, 4352, 2, 4352, 4635, 4123, 4864, 3840, 4864, 1, 3520, 4864, 2, 3414, 4864, 3328, 4778, 3328, 4672, 2, 3328, 4566, 3414, 4480, 3520, 4480, 1, 3840, 4480, 3],
    destructive: &[],
};

static DOCUMENT_HEADER_FOOTER_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1536, 768, 2, 1395, 768, 1280, 883, 1280, 1024, 2, 1280, 1165, 1395, 1280, 1536, 1280, 1, 2560, 1280, 2, 2701, 1280, 2816, 1165, 2816, 1024, 2, 2816, 883, 2701, 768, 2560, 768, 1, 1536, 768, 3, 0, 1536, 2816, 2, 1395, 2816, 1280, 2931, 1280, 3072, 2, 1280, 3213, 1395, 3328, 1536, 3328, 1, 2560, 3328, 2, 2701, 3328, 2816, 3213, 2816, 3072, 2, 2816, 2931, 2701, 2816, 2560, 2816, 1, 1536, 2816, 3, 0, 1216, 256, 2, 969, 256, 768, 457, 768, 704, 1, 768, 3392, 2, 768, 3639, 969, 3840, 1216, 3840, 1, 2880, 3840, 2, 3127, 3840, 3328, 3639, 3328, 3392, 1, 3328, 704, 2, 3328, 457, 3127, 256, 2880, 256, 1, 1216, 256, 3, 0, 1024, 704, 2, 1024, 598, 1110, 512, 1216, 512, 1, 2880, 512, 2, 2986, 512, 3072, 598, 3072, 704, 1, 3072, 3392, 2, 3072, 3498, 2986, 3584, 2880, 3584, 1, 1216, 3584, 2, 1110, 3584, 1024, 3498, 1024, 3392, 1, 1024, 704, 3],
    destructive: &[],
};

static DOCUMENT_HEADER_FOOTER_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1536, 1280, 2, 1536, 1139, 1651, 1024, 1792, 1024, 1, 3328, 1024, 2, 3469, 1024, 3584, 1139, 3584, 1280, 2, 3584, 1421, 3469, 1536, 3328, 1536, 1, 1792, 1536, 2, 1651, 1536, 1536, 1421, 1536, 1280, 3, 0, 1536, 3840, 2, 1536, 3699, 1651, 3584, 1792, 3584, 1, 3328, 3584, 2, 3469, 3584, 3584, 3699, 3584, 3840, 2, 3584, 3981, 3469, 4096, 3328, 4096, 1, 1792, 4096, 2, 1651, 4096, 1536, 3981, 1536, 3840, 3, 0, 1536, 512, 2, 1253, 512, 1024, 741, 1024, 1024, 1, 1024, 4096, 2, 1024, 4379, 1253, 4608, 1536, 4608, 1, 3584, 4608, 2, 3867, 4608, 4096, 4379, 4096, 4096, 1, 4096, 1024, 2, 4096, 741, 3867, 512, 3584, 512, 1, 1536, 512, 3, 0, 3584, 768, 2, 3725, 768, 3840, 883, 3840, 1024, 1, 3840, 4096, 2, 3840, 4237, 3725, 4352, 3584, 4352, 1, 1536, 4352, 2, 1395, 4352, 1280, 4237, 1280, 4096, 1, 1280, 1024, 2, 1280, 883, 1395, 768, 1536, 768, 1, 3584, 768, 3],
    destructive: &[],
};

static DOCUMENT_PAGE_NUMBER_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2067, 3185, 2, 2056, 3255, 2105, 3320, 2175, 3330, 2, 2245, 3341, 2310, 3292, 2320, 3222, 1, 2342, 3072, 1, 2659, 3072, 1, 2643, 3185, 2, 2632, 3255, 2681, 3320, 2751, 3330, 2, 2821, 3341, 2886, 3292, 2896, 3222, 1, 2918, 3072, 1, 3072, 3072, 2, 3143, 3072, 3200, 3015, 3200, 2944, 2, 3200, 2873, 3143, 2816, 3072, 2816, 1, 2955, 2816, 1, 3012, 2432, 1, 3200, 2432, 2, 3271, 2432, 3328, 2375, 3328, 2304, 2, 3328, 2233, 3271, 2176, 3200, 2176, 1, 3049, 2176, 1, 3084, 1938, 2, 3094, 1868, 3046, 1803, 2976, 1793, 2, 2906, 1782, 2841, 1831, 2831, 1901, 1, 2790, 2176, 1, 2473, 2176, 1, 2508, 1938, 2, 2518, 1868, 2470, 1803, 2400, 1793, 2, 2330, 1782, 2265, 1831, 2255, 1901, 1, 2214, 2176, 1, 2048, 2176, 2, 1977, 2176, 1920, 2233, 1920, 2304, 2, 1920, 2375, 1977, 2432, 2048, 2432, 1, 2177, 2432, 1, 2121, 2816, 1, 1920, 2816, 2, 1849, 2816, 1792, 2873, 1792, 2944, 2, 1792, 3015, 1849, 3072, 1920, 3072, 1, 2083, 3072, 1, 2067, 3185, 3, 0, 2753, 2432, 1, 2697, 2816, 1, 2379, 2816, 1, 2436, 2432, 1, 2753, 2432, 3, 0, 1536, 512, 2, 1253, 512, 1024, 741, 1024, 1024, 1, 1024, 4096, 2, 1024, 4379, 1253, 4608, 1536, 4608, 1, 3584, 4608, 2, 3867, 4608, 4096, 4379, 4096, 4096, 1, 4096, 1024, 2, 4096, 741, 3867, 512, 3584, 512, 1, 1536, 512, 3, 0, 1536, 768, 1, 3584, 768, 2, 3725, 768, 3840, 883, 3840, 1024, 1, 3840, 4096, 2, 3840, 4237, 3725, 4352, 3584, 4352, 1, 1536, 4352, 2, 1395, 4352, 1280, 4237, 1280, 4096, 1, 1280, 1024, 2, 1280, 883, 1395, 768, 1536, 768, 3],
    destructive: &[],
};

static DOCUMENT_SEARCH_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1280, 256, 2, 997, 256, 768, 485, 768, 768, 1, 768, 1346, 2, 850, 1317, 935, 1297, 1024, 1287, 1, 1024, 768, 2, 1024, 627, 1139, 512, 1280, 512, 1, 2048, 512, 1, 2048, 1152, 2, 2048, 1364, 2220, 1536, 2432, 1536, 1, 3072, 1536, 1, 3072, 3328, 2, 3072, 3469, 2957, 3584, 2816, 3584, 1, 2794, 3584, 2, 2823, 3667, 2823, 3757, 2794, 3840, 1, 2816, 3840, 2, 3099, 3840, 3328, 3611, 3328, 3328, 1, 3328, 1386, 2, 3328, 1284, 3288, 1187, 3216, 1115, 1, 2469, 368, 2, 2397, 296, 2300, 256, 2198, 256, 1, 1280, 256, 3, 0, 3019, 1280, 1, 2432, 1280, 2, 2361, 1280, 2304, 1223, 2304, 1152, 1, 2304, 565, 1, 3019, 1280, 3, 0, 1689, 3150, 2, 1539, 3262, 1353, 3328, 1152, 3328, 2, 657, 3328, 256, 2927, 256, 2432, 2, 256, 1937, 657, 1536, 1152, 1536, 2, 1647, 1536, 2048, 1937, 2048, 2432, 2, 2048, 2633, 1982, 2819, 1870, 2969, 1, 2523, 3622, 2, 2572, 3672, 2572, 3753, 2523, 3803, 2, 2473, 3853, 2391, 3853, 2341, 3803, 1, 1689, 3150, 3, 0, 1792, 2432, 2, 1792, 2079, 1505, 1792, 1152, 1792, 2, 799, 1792, 512, 2079, 512, 2432, 2, 512, 2785, 799, 3072, 1152, 3072, 2, 1505, 3072, 1792, 2785, 1792, 2432, 3],
    destructive: &[],
};

static DOCUMENT_SEARCH_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1024, 1024, 2, 1024, 741, 1253, 512, 1536, 512, 1, 2710, 512, 2, 2812, 512, 2909, 552, 2981, 624, 1, 3984, 1627, 2, 4056, 1699, 4096, 1796, 4096, 1898, 1, 4096, 4096, 2, 4096, 4379, 3867, 4608, 3584, 4608, 1, 3050, 4608, 2, 3032, 4556, 3001, 4506, 2960, 4464, 1, 2847, 4352, 1, 3584, 4352, 2, 3725, 4352, 3840, 4237, 3840, 4096, 1, 3840, 2048, 1, 2944, 2048, 2, 2732, 2048, 2560, 1876, 2560, 1664, 1, 2560, 768, 1, 1536, 768, 2, 1395, 768, 1280, 883, 1280, 1024, 1, 1280, 2311, 2, 1191, 2321, 1106, 2341, 1024, 2370, 1, 1024, 1024, 3, 0, 2944, 1792, 1, 3787, 1792, 1, 2816, 821, 1, 2816, 1664, 2, 2816, 1735, 2873, 1792, 2944, 1792, 3, 0, 1408, 4352, 2, 1609, 4352, 1795, 4286, 1945, 4174, 1, 2597, 4826, 2, 2647, 4876, 2729, 4876, 2778, 4826, 2, 2828, 4777, 2828, 4695, 2779, 4645, 1, 2126, 3993, 2, 2238, 3843, 2304, 3657, 2304, 3456, 2, 2304, 2961, 1903, 2560, 1408, 2560, 2, 913, 2560, 512, 2961, 512, 3456, 2, 512, 3951, 913, 4352, 1408, 4352, 3, 0, 1408, 4096, 2, 1055, 4096, 768, 3809, 768, 3456, 2, 768, 3103, 1055, 2816, 1408, 2816, 2, 1761, 2816, 2048, 3103, 2048, 3456, 2, 2048, 3809, 1761, 4096, 1408, 4096, 3],
    destructive: &[],
};

static DOCUMENT_SIGNATURE_16: Outline = Outline {
    grid: 16,
    ink: &[0, 512, 768, 2, 512, 485, 741, 256, 1024, 256, 1, 1942, 256, 2, 2044, 256, 2141, 296, 2213, 368, 1, 2960, 1115, 1, 2963, 1118, 1, 2546, 1536, 1, 2176, 1536, 2, 1964, 1536, 1792, 1364, 1792, 1152, 1, 1792, 512, 1, 1024, 512, 2, 883, 512, 768, 627, 768, 768, 1, 768, 3328, 2, 768, 3469, 883, 3584, 1024, 3584, 1, 1993, 3584, 2, 2009, 3585, 2026, 3585, 2043, 3584, 1, 2560, 3584, 2, 2700, 3584, 2813, 3472, 2816, 3333, 2, 2846, 3310, 2874, 3285, 2901, 3259, 1, 3072, 3088, 1, 3072, 3328, 2, 3072, 3611, 2843, 3840, 2560, 3840, 1, 1024, 3840, 2, 741, 3840, 512, 3611, 512, 3328, 1, 512, 768, 3, 0, 2176, 1280, 1, 2763, 1280, 1, 2048, 565, 1, 2048, 1152, 2, 2048, 1223, 2105, 1280, 2176, 1280, 3, 0, 1024, 3200, 2, 1024, 3129, 1081, 3072, 1152, 3072, 1, 1794, 3072, 2, 1795, 3063, 1797, 3054, 1799, 3045, 1, 1895, 2662, 2, 1920, 2563, 1971, 2473, 2043, 2401, 1, 3279, 1164, 2, 3466, 977, 3769, 977, 3956, 1164, 2, 4143, 1351, 4143, 1654, 3956, 1841, 1, 2720, 3078, 2, 2648, 3150, 2557, 3201, 2459, 3226, 1, 2075, 3321, 2, 2048, 3328, 2022, 3330, 1997, 3327, 2, 1993, 3328, 1988, 3328, 1984, 3328, 1, 1152, 3328, 2, 1081, 3328, 1024, 3271, 1024, 3200, 3],
    destructive: &[],
};

static DOCUMENT_SIGNATURE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1024, 1024, 2, 1024, 741, 1253, 512, 1536, 512, 1, 2710, 512, 2, 2812, 512, 2909, 552, 2981, 624, 1, 3984, 1627, 2, 3989, 1632, 3995, 1639, 4001, 1645, 2, 3953, 1674, 3908, 1710, 3866, 1751, 1, 3570, 2048, 1, 2944, 2048, 2, 2732, 2048, 2560, 1876, 2560, 1664, 1, 2560, 768, 1, 1536, 768, 2, 1395, 768, 1280, 883, 1280, 1024, 1, 1280, 4096, 2, 1280, 4237, 1395, 4352, 1536, 4352, 1, 2761, 4352, 2, 2777, 4353, 2794, 4353, 2811, 4352, 1, 3584, 4352, 2, 3725, 4352, 3840, 4237, 3840, 4096, 1, 3840, 3856, 1, 4096, 3600, 1, 4096, 4096, 2, 4096, 4379, 3867, 4608, 3584, 4608, 1, 1536, 4608, 2, 1253, 4608, 1024, 4379, 1024, 4096, 1, 1024, 1024, 3, 0, 2944, 1792, 1, 3787, 1792, 1, 2816, 821, 1, 2816, 1664, 2, 2816, 1735, 2873, 1792, 2944, 1792, 3, 0, 4047, 1932, 1, 2811, 3169, 2, 2739, 3241, 2688, 3331, 2663, 3430, 1, 2567, 3813, 2, 2565, 3822, 2563, 3831, 2562, 3840, 1, 1664, 3840, 2, 1593, 3840, 1536, 3897, 1536, 3968, 2, 1536, 4039, 1593, 4096, 1664, 4096, 1, 2773, 4096, 2, 2782, 4097, 2792, 4097, 2801, 4096, 1, 2816, 4096, 2, 2837, 4096, 2858, 4091, 2876, 4081, 1, 3227, 3994, 2, 3325, 3969, 3416, 3918, 3488, 3846, 1, 4724, 2609, 2, 4911, 2422, 4911, 2119, 4724, 1932, 2, 4537, 1745, 4234, 1745, 4047, 1932, 3],
    destructive: &[],
};

static DOCUMENT_SPLIT_HINT_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1280, 512, 2, 1139, 512, 1024, 627, 1024, 768, 1, 1024, 1920, 2, 1024, 1991, 967, 2048, 896, 2048, 2, 825, 2048, 768, 1991, 768, 1920, 1, 768, 768, 2, 768, 485, 997, 256, 1280, 256, 1, 2198, 256, 2, 2300, 256, 2397, 296, 2469, 368, 1, 3216, 1115, 2, 3288, 1187, 3328, 1284, 3328, 1386, 1, 3328, 1920, 2, 3328, 1991, 3271, 2048, 3200, 2048, 2, 3129, 2048, 3072, 1991, 3072, 1920, 1, 3072, 1536, 1, 2432, 1536, 2, 2220, 1536, 2048, 1364, 2048, 1152, 1, 2048, 512, 1, 1280, 512, 3, 0, 2304, 565, 1, 2304, 1152, 2, 2304, 1223, 2361, 1280, 2432, 1280, 1, 3019, 1280, 1, 2304, 565, 3, 0, 896, 2304, 2, 967, 2304, 1024, 2361, 1024, 2432, 1, 1024, 2688, 2, 1024, 2759, 967, 2816, 896, 2816, 2, 825, 2816, 768, 2759, 768, 2688, 1, 768, 2432, 2, 768, 2361, 825, 2304, 896, 2304, 3, 0, 3200, 2304, 2, 3271, 2304, 3328, 2361, 3328, 2432, 1, 3328, 2688, 2, 3328, 2759, 3271, 2816, 3200, 2816, 2, 3129, 2816, 3072, 2759, 3072, 2688, 1, 3072, 2432, 2, 3072, 2361, 3129, 2304, 3200, 2304, 3, 0, 896, 3072, 2, 967, 3072, 1024, 3129, 1024, 3200, 1, 1024, 3328, 2, 1024, 3469, 1139, 3584, 1280, 3584, 1, 1408, 3584, 2, 1479, 3584, 1536, 3641, 1536, 3712, 2, 1536, 3783, 1479, 3840, 1408, 3840, 1, 1280, 3840, 2, 997, 3840, 768, 3611, 768, 3328, 1, 768, 3200, 2, 768, 3129, 825, 3072, 896, 3072, 3, 0, 3200, 3072, 2, 3271, 3072, 3328, 3129, 3328, 3200, 1, 3328, 3328, 2, 3328, 3611, 3099, 3840, 2816, 3840, 1, 2688, 3840, 2, 2617, 3840, 2560, 3783, 2560, 3712, 2, 2560, 3641, 2617, 3584, 2688, 3584, 1, 2816, 3584, 2, 2957, 3584, 3072, 3469, 3072, 3328, 1, 3072, 3200, 2, 3072, 3129, 3129, 3072, 3200, 3072, 3, 0, 1792, 3712, 2, 1792, 3641, 1849, 3584, 1920, 3584, 1, 2176, 3584, 2, 2247, 3584, 2304, 3641, 2304, 3712, 2, 2304, 3783, 2247, 3840, 2176, 3840, 1, 1920, 3840, 2, 1849, 3840, 1792, 3783, 1792, 3712, 3],
    destructive: &[],
};

static DOCUMENT_SPLIT_HINT_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1024, 1024, 2, 1024, 741, 1253, 512, 1536, 512, 1, 2710, 512, 2, 2812, 512, 2909, 552, 2981, 624, 1, 3984, 1627, 2, 4056, 1699, 4096, 1796, 4096, 1898, 1, 4096, 2432, 2, 4096, 2503, 4039, 2560, 3968, 2560, 2, 3897, 2560, 3840, 2503, 3840, 2432, 1, 3840, 2048, 1, 2944, 2048, 2, 2732, 2048, 2560, 1876, 2560, 1664, 1, 2560, 768, 1, 1536, 768, 2, 1395, 768, 1280, 883, 1280, 1024, 1, 1280, 2432, 2, 1280, 2503, 1223, 2560, 1152, 2560, 2, 1081, 2560, 1024, 2503, 1024, 2432, 1, 1024, 1024, 3, 0, 2816, 821, 1, 2816, 1664, 2, 2816, 1735, 2873, 1792, 2944, 1792, 1, 3787, 1792, 1, 2816, 821, 3, 0, 1152, 2944, 2, 1223, 2944, 1280, 3001, 1280, 3072, 1, 1280, 3328, 2, 1280, 3399, 1223, 3456, 1152, 3456, 2, 1081, 3456, 1024, 3399, 1024, 3328, 1, 1024, 3072, 2, 1024, 3001, 1081, 2944, 1152, 2944, 3, 0, 3968, 2944, 2, 4039, 2944, 4096, 3001, 4096, 3072, 1, 4096, 3328, 2, 4096, 3399, 4039, 3456, 3968, 3456, 2, 3897, 3456, 3840, 3399, 3840, 3328, 1, 3840, 3072, 2, 3840, 3001, 3897, 2944, 3968, 2944, 3, 0, 1152, 3840, 2, 1223, 3840, 1280, 3897, 1280, 3968, 1, 1280, 4096, 2, 1280, 4237, 1395, 4352, 1536, 4352, 1, 1664, 4352, 2, 1735, 4352, 1792, 4409, 1792, 4480, 2, 1792, 4551, 1735, 4608, 1664, 4608, 1, 1536, 4608, 2, 1253, 4608, 1024, 4379, 1024, 4096, 1, 1024, 3968, 2, 1024, 3897, 1081, 3840, 1152, 3840, 3, 0, 3968, 3840, 2, 4039, 3840, 4096, 3897, 4096, 3968, 1, 4096, 4096, 2, 4096, 4379, 3867, 4608, 3584, 4608, 1, 3456, 4608, 2, 3385, 4608, 3328, 4551, 3328, 4480, 2, 3328, 4409, 3385, 4352, 3456, 4352, 1, 3584, 4352, 2, 3725, 4352, 3840, 4237, 3840, 4096, 1, 3840, 3968, 2, 3840, 3897, 3897, 3840, 3968, 3840, 3, 0, 2176, 4480, 2, 2176, 4409, 2233, 4352, 2304, 4352, 1, 2816, 4352, 2, 2887, 4352, 2944, 4409, 2944, 4480, 2, 2944, 4551, 2887, 4608, 2816, 4608, 1, 2304, 4608, 2, 2233, 4608, 2176, 4551, 2176, 4480, 3],
    destructive: &[],
};

static DOCUMENT_SPLIT_HINT_24: Outline = Outline {
    grid: 24,
    ink: &[0, 5120, 2880, 2, 5120, 2986, 5034, 3072, 4928, 3072, 2, 4822, 3072, 4736, 2986, 4736, 2880, 1, 4736, 2560, 1, 3584, 2560, 2, 3301, 2560, 3072, 2331, 3072, 2048, 1, 3072, 896, 1, 1536, 896, 2, 1465, 896, 1408, 954, 1408, 1024, 1, 1408, 2880, 2, 1408, 2986, 1322, 3072, 1216, 3072, 2, 1110, 3072, 1024, 2986, 1024, 2880, 1, 1024, 1024, 2, 1024, 741, 1253, 512, 1536, 512, 1, 3116, 512, 2, 3248, 512, 3384, 568, 3478, 662, 1, 4970, 2154, 2, 5054, 2238, 5105, 2347, 5117, 2464, 2, 5119, 2474, 5120, 2485, 5120, 2496, 1, 5120, 2880, 3, 0, 3456, 1183, 1, 3456, 2048, 2, 3456, 2118, 3513, 2176, 3584, 2176, 1, 4449, 2176, 1, 3456, 1183, 3, 0, 1216, 3328, 2, 1322, 3328, 1408, 3414, 1408, 3520, 1, 1408, 4159, 2, 1408, 4265, 1322, 4351, 1216, 4351, 2, 1110, 4351, 1024, 4265, 1024, 4159, 1, 1024, 3520, 2, 1024, 3414, 1110, 3328, 1216, 3328, 3, 0, 5120, 3520, 2, 5120, 3414, 5034, 3328, 4928, 3328, 2, 4822, 3328, 4736, 3414, 4736, 3520, 1, 4736, 4159, 2, 4736, 4265, 4822, 4351, 4928, 4351, 2, 5034, 4351, 5120, 4265, 5120, 4159, 1, 5120, 3520, 3, 0, 2432, 5440, 2, 2432, 5334, 2518, 5248, 2624, 5248, 1, 3520, 5248, 2, 3626, 5248, 3712, 5334, 3712, 5440, 2, 3712, 5546, 3626, 5632, 3520, 5632, 1, 2624, 5632, 2, 2518, 5632, 2432, 5546, 2432, 5440, 3, 0, 1408, 4928, 2, 1408, 4822, 1322, 4736, 1216, 4736, 2, 1110, 4736, 1024, 4822, 1024, 4928, 1, 1024, 5120, 2, 1024, 5403, 1253, 5632, 1536, 5632, 1, 1856, 5632, 2, 1962, 5632, 2048, 5546, 2048, 5440, 2, 2048, 5334, 1962, 5248, 1856, 5248, 1, 1536, 5248, 2, 1465, 5248, 1408, 5191, 1408, 5120, 1, 1408, 4928, 3, 0, 4928, 4736, 2, 4822, 4736, 4736, 4822, 4736, 4928, 1, 4736, 5120, 2, 4736, 5191, 4679, 5248, 4608, 5248, 1, 4288, 5248, 2, 4182, 5248, 4096, 5334, 4096, 5440, 2, 4096, 5546, 4182, 5632, 4288, 5632, 1, 4608, 5632, 2, 4891, 5632, 5120, 5403, 5120, 5120, 1, 5120, 4928, 2, 5120, 4822, 5034, 4736, 4928, 4736, 3],
    destructive: &[],
};

static DOCUMENT_SYNC_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1536, 256, 2, 1253, 256, 1024, 485, 1024, 768, 1, 1024, 1333, 2, 1107, 1310, 1192, 1294, 1280, 1286, 1, 1280, 768, 2, 1280, 627, 1395, 512, 1536, 512, 1, 2304, 512, 1, 2304, 1152, 2, 2304, 1364, 2476, 1536, 2688, 1536, 1, 3328, 1536, 1, 3328, 3328, 2, 3328, 3469, 3213, 3584, 3072, 3584, 1, 2494, 3584, 2, 2414, 3681, 2321, 3767, 2218, 3840, 1, 3072, 3840, 2, 3355, 3840, 3584, 3611, 3584, 3328, 1, 3584, 1386, 2, 3584, 1284, 3544, 1187, 3472, 1115, 1, 2725, 368, 2, 2653, 296, 2556, 256, 2454, 256, 1, 1536, 256, 3, 0, 3275, 1280, 1, 2688, 1280, 2, 2617, 1280, 2560, 1223, 2560, 1152, 1, 2560, 565, 1, 3275, 1280, 3, 0, 1408, 3840, 2, 772, 3840, 256, 3324, 256, 2688, 2, 256, 2052, 772, 1536, 1408, 1536, 2, 2044, 1536, 2560, 2052, 2560, 2688, 2, 2560, 3324, 2044, 3840, 1408, 3840, 3, 0, 1792, 2048, 1, 1792, 2087, 2, 1769, 2074, 1745, 2061, 1720, 2050, 2, 1626, 2008, 1525, 1986, 1421, 1984, 2, 1318, 1982, 1216, 2001, 1120, 2040, 2, 1025, 2079, 938, 2136, 865, 2209, 2, 815, 2259, 815, 2340, 865, 2390, 2, 915, 2440, 996, 2440, 1046, 2390, 2, 1095, 2341, 1152, 2303, 1216, 2277, 2, 1280, 2252, 1348, 2239, 1417, 2240, 2, 1486, 2241, 1553, 2256, 1616, 2284, 2, 1630, 2290, 1643, 2297, 1656, 2304, 1, 1536, 2304, 2, 1465, 2304, 1408, 2361, 1408, 2432, 2, 1408, 2503, 1465, 2560, 1536, 2560, 1, 1920, 2560, 2, 1991, 2560, 2048, 2503, 2048, 2432, 1, 2048, 2048, 2, 2048, 1977, 1991, 1920, 1920, 1920, 2, 1849, 1920, 1792, 1977, 1792, 2048, 3, 0, 1395, 3392, 2, 1498, 3394, 1600, 3375, 1696, 3336, 2, 1791, 3297, 1878, 3240, 1951, 3167, 2, 2001, 3117, 2001, 3036, 1951, 2986, 2, 1901, 2936, 1820, 2936, 1770, 2986, 2, 1721, 3035, 1664, 3073, 1600, 3099, 2, 1536, 3124, 1468, 3137, 1399, 3136, 2, 1330, 3135, 1263, 3120, 1200, 3092, 2, 1186, 3086, 1173, 3079, 1160, 3072, 1, 1280, 3072, 2, 1351, 3072, 1408, 3015, 1408, 2944, 2, 1408, 2873, 1351, 2816, 1280, 2816, 1, 896, 2816, 2, 825, 2816, 768, 2873, 768, 2944, 1, 768, 3328, 2, 768, 3399, 825, 3456, 896, 3456, 2, 967, 3456, 1024, 3399, 1024, 3328, 1, 1024, 3289, 2, 1047, 3302, 1071, 3315, 1096, 3326, 2, 1190, 3368, 1291, 3390, 1395, 3392, 3],
    destructive: &[],
};

static DOCUMENT_SYNC_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1536, 512, 2, 1253, 512, 1024, 741, 1024, 1024, 1, 1024, 2357, 2, 1107, 2334, 1192, 2318, 1280, 2310, 1, 1280, 1024, 2, 1280, 883, 1395, 768, 1536, 768, 1, 2560, 768, 1, 2560, 1664, 2, 2560, 1876, 2732, 2048, 2944, 2048, 1, 3840, 2048, 1, 3840, 4096, 2, 3840, 4237, 3725, 4352, 3584, 4352, 1, 2662, 4352, 2, 2616, 4444, 2559, 4529, 2494, 4608, 1, 3584, 4608, 2, 3867, 4608, 4096, 4379, 4096, 4096, 1, 4096, 1898, 2, 4096, 1796, 4056, 1699, 3984, 1627, 1, 2981, 624, 2, 2909, 552, 2812, 512, 2710, 512, 1, 1536, 512, 3, 0, 3787, 1792, 1, 2944, 1792, 2, 2873, 1792, 2816, 1735, 2816, 1664, 1, 2816, 821, 1, 3787, 1792, 3, 0, 256, 3712, 2, 256, 4348, 772, 4864, 1408, 4864, 2, 2044, 4864, 2560, 4348, 2560, 3712, 2, 2560, 3076, 2044, 2560, 1408, 2560, 2, 772, 2560, 256, 3076, 256, 3712, 3, 0, 1920, 2944, 2, 1991, 2944, 2048, 3001, 2048, 3072, 1, 2048, 3456, 2, 2048, 3527, 1991, 3584, 1920, 3584, 1, 1536, 3584, 2, 1465, 3584, 1408, 3527, 1408, 3456, 2, 1408, 3385, 1465, 3328, 1536, 3328, 1, 1656, 3328, 2, 1643, 3321, 1630, 3314, 1616, 3308, 2, 1553, 3280, 1486, 3265, 1417, 3264, 2, 1348, 3263, 1280, 3276, 1216, 3301, 2, 1152, 3327, 1095, 3365, 1046, 3414, 2, 996, 3464, 915, 3464, 865, 3414, 2, 815, 3364, 815, 3283, 865, 3233, 2, 938, 3160, 1025, 3103, 1120, 3064, 2, 1216, 3025, 1318, 3006, 1421, 3008, 2, 1525, 3010, 1626, 3032, 1720, 3074, 2, 1745, 3085, 1769, 3098, 1792, 3111, 1, 1792, 3072, 2, 1792, 3001, 1849, 2944, 1920, 2944, 3, 0, 1696, 4360, 2, 1600, 4399, 1498, 4418, 1395, 4416, 2, 1291, 4414, 1190, 4392, 1096, 4350, 2, 1071, 4339, 1047, 4326, 1024, 4313, 1, 1024, 4352, 2, 1024, 4423, 967, 4480, 896, 4480, 2, 825, 4480, 768, 4423, 768, 4352, 1, 768, 3968, 2, 768, 3897, 825, 3840, 896, 3840, 1, 1280, 3840, 2, 1351, 3840, 1408, 3897, 1408, 3968, 2, 1408, 4039, 1351, 4096, 1280, 4096, 1, 1160, 4096, 2, 1173, 4103, 1186, 4110, 1200, 4116, 2, 1263, 4144, 1330, 4159, 1399, 4160, 2, 1468, 4161, 1536, 4148, 1600, 4123, 2, 1664, 4097, 1721, 4059, 1770, 4010, 2, 1820, 3960, 1901, 3960, 1951, 4010, 2, 2001, 4060, 2001, 4141, 1951, 4191, 2, 1878, 4264, 1791, 4321, 1696, 4360, 3],
    destructive: &[],
};

static DOCUMENT_TEXT_CLOCK_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2494, 2816, 2, 2414, 2719, 2321, 2633, 2218, 2560, 1, 3456, 2560, 2, 3527, 2560, 3584, 2617, 3584, 2688, 2, 3584, 2759, 3527, 2816, 3456, 2816, 1, 2494, 2816, 3, 0, 2662, 3072, 2, 2704, 3153, 2738, 3239, 2763, 3328, 1, 3456, 3328, 2, 3527, 3328, 3584, 3271, 3584, 3200, 2, 3584, 3129, 3527, 3072, 3456, 3072, 1, 2662, 3072, 3, 0, 2816, 3712, 2, 2816, 3755, 2814, 3798, 2810, 3840, 1, 3456, 3840, 2, 3527, 3840, 3584, 3783, 3584, 3712, 2, 3584, 3641, 3527, 3584, 3456, 3584, 1, 2810, 3584, 2, 2814, 3626, 2816, 3669, 2816, 3712, 3, 0, 1280, 1024, 1, 1280, 2310, 2, 1192, 2318, 1107, 2334, 1024, 2357, 1, 1024, 1024, 2, 1024, 741, 1253, 512, 1536, 512, 1, 2710, 512, 2, 2812, 512, 2909, 552, 2981, 624, 1, 3984, 1627, 2, 4056, 1699, 4096, 1796, 4096, 1898, 1, 4096, 4096, 2, 4096, 4379, 3867, 4608, 3584, 4608, 1, 2494, 4608, 2, 2559, 4529, 2616, 4444, 2662, 4352, 1, 3584, 4352, 2, 3725, 4352, 3840, 4237, 3840, 4096, 1, 3840, 2048, 1, 2944, 2048, 2, 2732, 2048, 2560, 1876, 2560, 1664, 1, 2560, 768, 1, 1536, 768, 2, 1395, 768, 1280, 883, 1280, 1024, 3, 0, 2944, 1792, 1, 3787, 1792, 1, 2816, 821, 1, 2816, 1664, 2, 2816, 1735, 2873, 1792, 2944, 1792, 3, 0, 1408, 4864, 2, 2044, 4864, 2560, 4348, 2560, 3712, 2, 2560, 3076, 2044, 2560, 1408, 2560, 2, 772, 2560, 256, 3076, 256, 3712, 2, 256, 4348, 772, 4864, 1408, 4864, 3, 0, 1280, 3200, 2, 1280, 3129, 1337, 3072, 1408, 3072, 2, 1479, 3072, 1536, 3129, 1536, 3200, 1, 1536, 3584, 1, 1792, 3584, 2, 1863, 3584, 1920, 3641, 1920, 3712, 2, 1920, 3783, 1863, 3840, 1792, 3840, 1, 1408, 3840, 2, 1337, 3840, 1280, 3783, 1280, 3712, 1, 1280, 3200, 3],
    destructive: &[],
};

static FLASH_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1258, 439, 2, 1290, 330, 1390, 256, 1503, 256, 1, 2631, 256, 2, 2810, 256, 2934, 435, 2871, 602, 1, 2617, 1280, 1, 3136, 1280, 2, 3297, 1280, 3387, 1466, 3287, 1592, 1, 1595, 3716, 2, 1377, 3991, 939, 3764, 1038, 3428, 1, 1365, 2304, 1, 960, 2304, 2, 831, 2304, 739, 2180, 776, 2057, 1, 1258, 439, 3, 0, 2631, 512, 1, 1503, 512, 1, 1046, 2048, 1, 1536, 2048, 2, 1576, 2048, 1614, 2067, 1638, 2099, 2, 1663, 2131, 1670, 2173, 1659, 2212, 1, 1283, 3499, 2, 1277, 3520, 1280, 3534, 1285, 3544, 2, 1290, 3555, 1301, 3566, 1315, 3574, 2, 1330, 3581, 1345, 3584, 1357, 3581, 2, 1368, 3580, 1381, 3574, 1395, 3557, 1, 3004, 1536, 1, 2432, 1536, 2, 2390, 1536, 2351, 1515, 2327, 1481, 2, 2303, 1446, 2297, 1402, 2312, 1363, 1, 2631, 512, 3],
    destructive: &[],
};

static FLASH_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1585, 709, 2, 1618, 592, 1725, 512, 1846, 512, 1, 3190, 512, 2, 3376, 512, 3507, 694, 3448, 870, 1, 3448, 872, 1, 3447, 872, 1, 3125, 1792, 1, 3781, 1792, 2, 4023, 1792, 4141, 2085, 3977, 2256, 1, 3976, 2257, 1, 3976, 2257, 1, 1755, 4524, 2, 1562, 4725, 1228, 4540, 1295, 4269, 1, 1595, 3072, 1, 1270, 3072, 2, 1090, 3072, 959, 2899, 1009, 2725, 1, 1585, 709, 3, 0, 1846, 768, 2, 1839, 768, 1833, 773, 1831, 780, 1, 1255, 2795, 2, 1252, 2805, 1260, 2816, 1270, 2816, 1, 1759, 2816, 2, 1798, 2816, 1835, 2834, 1860, 2865, 2, 1884, 2896, 1893, 2936, 1883, 2975, 1, 1544, 4331, 2, 1543, 4335, 1543, 4338, 1543, 4339, 2, 1543, 4340, 1543, 4341, 1544, 4342, 2, 1545, 4344, 1547, 4347, 1552, 4349, 2, 1556, 4352, 1560, 4352, 1562, 4352, 2, 1563, 4352, 1564, 4352, 1565, 4351, 2, 1566, 4351, 1568, 4349, 1571, 4346, 1, 1572, 4345, 1, 1572, 4345, 1, 3793, 2078, 2, 3796, 2075, 3797, 2072, 3797, 2070, 2, 3797, 2067, 3797, 2063, 3795, 2059, 2, 3793, 2054, 3791, 2051, 3789, 2050, 2, 3787, 2049, 3785, 2048, 3781, 2048, 1, 2944, 2048, 2, 2902, 2048, 2864, 2028, 2840, 1994, 2, 2816, 1960, 2809, 1917, 2823, 1878, 1, 3205, 789, 2, 3208, 778, 3201, 768, 3190, 768, 1, 1846, 768, 3],
    destructive: &[],
};

static FOLDER_16: Outline = Outline {
    grid: 16,
    ink: &[0, 512, 1152, 1, 512, 1536, 1, 1430, 1536, 2, 1464, 1536, 1496, 1523, 1520, 1499, 1, 1867, 1152, 1, 1520, 805, 2, 1496, 781, 1464, 768, 1430, 768, 1, 896, 768, 2, 684, 768, 512, 940, 512, 1152, 3, 0, 256, 1152, 2, 256, 799, 543, 512, 896, 512, 1, 1430, 512, 2, 1532, 512, 1629, 552, 1701, 624, 1, 2101, 1024, 1, 3200, 1024, 2, 3553, 1024, 3840, 1311, 3840, 1664, 1, 3840, 2944, 2, 3840, 3297, 3553, 3584, 3200, 3584, 1, 896, 3584, 2, 543, 3584, 256, 3297, 256, 2944, 1, 256, 1152, 3, 0, 512, 1792, 1, 512, 2944, 2, 512, 3156, 684, 3328, 896, 3328, 1, 3200, 3328, 2, 3412, 3328, 3584, 3156, 3584, 2944, 1, 3584, 1664, 2, 3584, 1452, 3412, 1280, 3200, 1280, 1, 2101, 1280, 1, 1701, 1680, 2, 1629, 1752, 1532, 1792, 1430, 1792, 1, 512, 1792, 3],
    destructive: &[],
};

static FOLDER_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1152, 768, 2, 799, 768, 512, 1055, 512, 1408, 1, 512, 3712, 2, 512, 4065, 799, 4352, 1152, 4352, 1, 3968, 4352, 2, 4321, 4352, 4608, 4065, 4608, 3712, 1, 4608, 1920, 2, 4608, 1567, 4321, 1280, 3968, 1280, 1, 2485, 1280, 1, 2104, 899, 2, 2020, 815, 1906, 768, 1787, 768, 1, 1152, 768, 3, 0, 768, 1408, 2, 768, 1196, 940, 1024, 1152, 1024, 1, 1787, 1024, 2, 1838, 1024, 1887, 1044, 1923, 1080, 1, 2251, 1408, 1, 1904, 1755, 2, 1880, 1779, 1848, 1792, 1814, 1792, 1, 768, 1792, 1, 768, 1408, 3, 0, 768, 2048, 1, 1814, 2048, 2, 1916, 2048, 2013, 2008, 2085, 1936, 1, 2485, 1536, 1, 3968, 1536, 2, 4180, 1536, 4352, 1708, 4352, 1920, 1, 4352, 3712, 2, 4352, 3924, 4180, 4096, 3968, 4096, 1, 1152, 4096, 2, 940, 4096, 768, 3924, 768, 3712, 1, 768, 2048, 3],
    destructive: &[],
};

static FOLDER_OPEN_16: Outline = Outline {
    grid: 16,
    ink: &[0, 512, 1152, 1, 512, 2330, 1, 749, 1920, 2, 886, 1682, 1139, 1536, 1414, 1536, 1, 3050, 1536, 2, 2997, 1387, 2855, 1280, 2688, 1280, 1, 1792, 1280, 2, 1758, 1280, 1725, 1267, 1701, 1243, 1, 1264, 805, 2, 1240, 781, 1208, 768, 1174, 768, 1, 896, 768, 2, 684, 768, 512, 940, 512, 1152, 3, 0, 1810, 3583, 2, 1804, 3584, 1798, 3584, 1792, 3584, 1, 896, 3584, 2, 543, 3584, 256, 3297, 256, 2944, 1, 256, 1152, 2, 256, 799, 543, 512, 896, 512, 1, 1174, 512, 2, 1276, 512, 1373, 552, 1445, 624, 1, 1845, 1024, 1, 2688, 1024, 2, 3001, 1024, 3262, 1249, 3317, 1547, 2, 3739, 1623, 3979, 2105, 3753, 2496, 1, 3348, 3199, 2, 3210, 3436, 2957, 3583, 2682, 3583, 1, 1810, 3583, 3, 0, 1414, 1792, 2, 1231, 1792, 1062, 1890, 970, 2048, 1, 564, 2751, 2, 417, 3007, 601, 3327, 897, 3327, 1, 2682, 3327, 2, 2865, 3327, 3034, 3229, 3126, 3071, 1, 3532, 2368, 2, 3679, 2112, 3495, 1792, 3199, 1792, 1, 1414, 1792, 3],
    destructive: &[],
};

static FOLDER_OPEN_20: Outline = Outline {
    grid: 20,
    ink: &[0, 768, 1408, 1, 768, 3099, 1, 1152, 2433, 2, 1289, 2196, 1543, 2049, 1817, 2049, 1, 3840, 2049, 1, 3840, 1920, 2, 3840, 1708, 3668, 1536, 3456, 1536, 1, 2432, 1536, 2, 2398, 1536, 2366, 1523, 2342, 1499, 1, 1905, 1061, 2, 1881, 1037, 1848, 1024, 1814, 1024, 1, 1152, 1024, 2, 940, 1024, 768, 1196, 768, 1408, 3, 0, 1097, 4092, 2, 1115, 4095, 1134, 4096, 1153, 4096, 1, 3559, 4096, 2, 3742, 4096, 3911, 3998, 4002, 3840, 1, 4556, 2881, 2, 4703, 2625, 4519, 2305, 4223, 2305, 1, 1817, 2305, 2, 1634, 2305, 1465, 2403, 1374, 2561, 1, 820, 3520, 2, 712, 3707, 782, 3929, 943, 4034, 2, 989, 4064, 1041, 4084, 1097, 4092, 3, 0, 512, 3702, 1, 512, 1408, 2, 512, 1055, 799, 768, 1152, 768, 1, 1814, 768, 2, 1916, 768, 2014, 808, 2086, 880, 1, 2485, 1280, 1, 3456, 1280, 2, 3810, 1280, 4096, 1567, 4096, 1920, 1, 4096, 2049, 1, 4223, 2049, 2, 4716, 2049, 5024, 2583, 4777, 3009, 1, 4224, 3968, 2, 4087, 4206, 3833, 4352, 3559, 4352, 1, 1152, 4352, 2, 1136, 4352, 1120, 4351, 1105, 4350, 2, 961, 4340, 835, 4284, 736, 4199, 2, 606, 4087, 520, 3923, 513, 3739, 2, 512, 3727, 512, 3714, 512, 3702, 3],
    destructive: &[],
};

static FOLDER_OPEN_VERTICAL_16: Outline = Outline {
    grid: 16,
    ink: &[0, 2944, 512, 1, 1766, 512, 1, 2176, 749, 2, 2414, 886, 2560, 1139, 2560, 1414, 1, 2560, 3050, 2, 2709, 2997, 2816, 2855, 2816, 2688, 1, 2816, 1792, 2, 2816, 1758, 2829, 1725, 2853, 1701, 1, 3291, 1264, 2, 3315, 1240, 3328, 1208, 3328, 1174, 1, 3328, 896, 2, 3328, 684, 3156, 512, 2944, 512, 3, 0, 513, 1810, 2, 512, 1804, 512, 1798, 512, 1792, 1, 512, 896, 2, 512, 543, 799, 256, 1152, 256, 1, 2944, 256, 2, 3297, 256, 3584, 543, 3584, 896, 1, 3584, 1174, 2, 3584, 1276, 3544, 1373, 3472, 1445, 1, 3072, 1845, 1, 3072, 2688, 2, 3072, 3001, 2847, 3262, 2549, 3317, 2, 2473, 3739, 1991, 3979, 1600, 3753, 1, 897, 3348, 2, 660, 3210, 513, 2957, 513, 2682, 1, 513, 1810, 3, 0, 2304, 1414, 2, 2304, 1231, 2206, 1062, 2048, 970, 1, 1345, 564, 2, 1089, 417, 769, 601, 769, 897, 1, 769, 2682, 2, 769, 2865, 867, 3034, 1025, 3126, 1, 1728, 3532, 2, 1984, 3679, 2304, 3495, 2304, 3199, 1, 2304, 1414, 3],
    destructive: &[],
};

static FOLDER_OPEN_VERTICAL_20: Outline = Outline {
    grid: 20,
    ink: &[0, 3712, 768, 1, 2021, 768, 1, 2687, 1152, 2, 2924, 1289, 3071, 1543, 3071, 1817, 1, 3071, 3840, 1, 3200, 3840, 2, 3412, 3840, 3584, 3668, 3584, 3456, 1, 3584, 2432, 2, 3584, 2398, 3597, 2365, 3621, 2341, 1, 4059, 1904, 2, 4083, 1880, 4096, 1848, 4096, 1814, 1, 4096, 1152, 2, 4096, 940, 3924, 768, 3712, 768, 3, 0, 1028, 1096, 2, 1025, 1115, 1024, 1134, 1024, 1153, 1, 1024, 3559, 2, 1024, 3741, 1122, 3911, 1280, 4002, 1, 2239, 4556, 2, 2495, 4703, 2815, 4519, 2815, 4223, 1, 2815, 1817, 2, 2815, 1634, 2717, 1465, 2559, 1374, 1, 1600, 820, 2, 1413, 712, 1191, 782, 1086, 943, 2, 1056, 989, 1036, 1041, 1028, 1096, 3, 0, 1418, 512, 1, 3712, 512, 2, 4065, 512, 4352, 798, 4352, 1152, 1, 4352, 1814, 2, 4352, 1916, 4312, 2013, 4240, 2085, 1, 3840, 2485, 1, 3840, 3456, 2, 3840, 3809, 3553, 4096, 3200, 4096, 1, 3071, 4096, 1, 3071, 4223, 2, 3071, 4716, 2537, 5024, 2111, 4777, 1, 1152, 4224, 2, 914, 4087, 768, 3833, 768, 3559, 1, 768, 1152, 2, 768, 1136, 769, 1120, 770, 1104, 2, 780, 961, 836, 835, 921, 736, 2, 1033, 605, 1197, 520, 1381, 513, 2, 1393, 512, 1406, 512, 1418, 512, 3],
    destructive: &[],
};

static FOLDER_SEARCH_16: Outline = Outline {
    grid: 16,
    ink: &[0, 896, 512, 2, 543, 512, 256, 799, 256, 1152, 1, 256, 2944, 2, 256, 3297, 543, 3584, 896, 3584, 1, 1964, 3584, 2, 1874, 3511, 1795, 3425, 1730, 3328, 1, 896, 3328, 2, 684, 3328, 512, 3156, 512, 2944, 1, 512, 1792, 1, 1430, 1792, 2, 1532, 1792, 1629, 1752, 1701, 1680, 1, 2101, 1280, 1, 3200, 1280, 2, 3412, 1280, 3584, 1452, 3584, 1664, 1, 3584, 1964, 2, 3719, 2131, 3808, 2336, 3833, 2560, 1, 3840, 2560, 1, 3840, 1664, 2, 3840, 1311, 3553, 1024, 3200, 1024, 1, 2101, 1024, 1, 1701, 624, 2, 1629, 552, 1532, 512, 1430, 512, 1, 896, 512, 3, 0, 512, 1536, 1, 512, 1152, 2, 512, 940, 684, 768, 896, 768, 1, 1430, 768, 2, 1464, 768, 1496, 781, 1520, 805, 1, 1867, 1152, 1, 1520, 1499, 2, 1496, 1523, 1464, 1536, 1430, 1536, 1, 512, 1536, 3, 0, 2688, 3584, 2, 2889, 3584, 3075, 3518, 3225, 3406, 1, 3877, 4058, 2, 3927, 4108, 4009, 4108, 4058, 4058, 2, 4108, 4009, 4108, 3927, 4059, 3877, 1, 3406, 3225, 2, 3518, 3075, 3584, 2889, 3584, 2688, 2, 3584, 2193, 3183, 1792, 2688, 1792, 2, 2193, 1792, 1792, 2193, 1792, 2688, 2, 1792, 3183, 2193, 3584, 2688, 3584, 3, 0, 2688, 3328, 2, 2335, 3328, 2048, 3041, 2048, 2688, 2, 2048, 2335, 2335, 2048, 2688, 2048, 2, 3041, 2048, 3328, 2335, 3328, 2688, 2, 3328, 3041, 3041, 3328, 2688, 3328, 3],
    destructive: &[],
};

static FOLDER_SEARCH_20: Outline = Outline {
    grid: 20,
    ink: &[0, 512, 1408, 2, 512, 1055, 799, 768, 1152, 768, 1, 1787, 768, 2, 1906, 768, 2020, 815, 2104, 899, 1, 2485, 1280, 1, 3968, 1280, 2, 4321, 1280, 4608, 1567, 4608, 1920, 1, 4608, 3072, 1, 4601, 3072, 2, 4576, 2848, 4487, 2643, 4352, 2476, 1, 4352, 1920, 2, 4352, 1708, 4180, 1536, 3968, 1536, 1, 2485, 1536, 1, 2085, 1936, 2, 2013, 2008, 1916, 2048, 1814, 2048, 1, 768, 2048, 1, 768, 3712, 2, 768, 3924, 940, 4096, 1152, 4096, 1, 2732, 4096, 2, 2899, 4231, 3104, 4320, 3328, 4345, 1, 3328, 4352, 1, 1152, 4352, 2, 799, 4352, 512, 4065, 512, 3712, 1, 512, 1408, 3, 0, 1152, 1024, 2, 940, 1024, 768, 1196, 768, 1408, 1, 768, 1792, 1, 1814, 1792, 2, 1848, 1792, 1880, 1779, 1904, 1755, 1, 2251, 1408, 1, 1923, 1080, 2, 1887, 1044, 1838, 1024, 1787, 1024, 1, 1152, 1024, 3, 0, 3456, 4096, 2, 3657, 4096, 3843, 4030, 3993, 3918, 1, 4645, 4570, 2, 4695, 4620, 4777, 4620, 4826, 4570, 2, 4876, 4521, 4876, 4439, 4827, 4389, 1, 4174, 3737, 2, 4286, 3587, 4352, 3401, 4352, 3200, 2, 4352, 2705, 3951, 2304, 3456, 2304, 2, 2961, 2304, 2560, 2705, 2560, 3200, 2, 2560, 3695, 2961, 4096, 3456, 4096, 3, 0, 3456, 3840, 2, 3103, 3840, 2816, 3553, 2816, 3200, 2, 2816, 2847, 3103, 2560, 3456, 2560, 2, 3809, 2560, 4096, 2847, 4096, 3200, 2, 4096, 3553, 3809, 3840, 3456, 3840, 3],
    destructive: &[],
};

static FORM_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1408, 1280, 2, 1337, 1280, 1280, 1337, 1280, 1408, 2, 1280, 1479, 1337, 1536, 1408, 1536, 1, 3712, 1536, 2, 3783, 1536, 3840, 1479, 3840, 1408, 2, 3840, 1337, 3783, 1280, 3712, 1280, 1, 1408, 1280, 3, 0, 1664, 2816, 2, 1876, 2816, 2048, 2644, 2048, 2432, 2, 2048, 2220, 1876, 2048, 1664, 2048, 2, 1452, 2048, 1280, 2220, 1280, 2432, 2, 1280, 2644, 1452, 2816, 1664, 2816, 3, 0, 1664, 2560, 2, 1593, 2560, 1536, 2503, 1536, 2432, 2, 1536, 2361, 1593, 2304, 1664, 2304, 2, 1735, 2304, 1792, 2361, 1792, 2432, 2, 1792, 2503, 1735, 2560, 1664, 2560, 3, 0, 2048, 3456, 2, 2048, 3668, 1876, 3840, 1664, 3840, 2, 1452, 3840, 1280, 3668, 1280, 3456, 2, 1280, 3244, 1452, 3072, 1664, 3072, 2, 1876, 3072, 2048, 3244, 2048, 3456, 3, 0, 1792, 3456, 2, 1792, 3385, 1735, 3328, 1664, 3328, 2, 1593, 3328, 1536, 3385, 1536, 3456, 2, 1536, 3527, 1593, 3584, 1664, 3584, 2, 1735, 3584, 1792, 3527, 1792, 3456, 3, 0, 2304, 2432, 2, 2304, 2361, 2361, 2304, 2432, 2304, 1, 3712, 2304, 2, 3783, 2304, 3840, 2361, 3840, 2432, 2, 3840, 2503, 3783, 2560, 3712, 2560, 1, 2432, 2560, 2, 2361, 2560, 2304, 2503, 2304, 2432, 3, 0, 2432, 3328, 2, 2361, 3328, 2304, 3385, 2304, 3456, 2, 2304, 3527, 2361, 3584, 2432, 3584, 1, 3712, 3584, 2, 3783, 3584, 3840, 3527, 3840, 3456, 2, 3840, 3385, 3783, 3328, 3712, 3328, 1, 2432, 3328, 3, 0, 1536, 768, 2, 1112, 768, 768, 1112, 768, 1536, 1, 768, 3584, 2, 768, 4008, 1112, 4352, 1536, 4352, 1, 3584, 4352, 2, 4008, 4352, 4352, 4008, 4352, 3584, 1, 4352, 1536, 2, 4352, 1112, 4008, 768, 3584, 768, 1, 1536, 768, 3, 0, 1024, 1536, 2, 1024, 1253, 1253, 1024, 1536, 1024, 1, 3584, 1024, 2, 3867, 1024, 4096, 1253, 4096, 1536, 1, 4096, 3584, 2, 4096, 3867, 3867, 4096, 3584, 4096, 1, 1536, 4096, 2, 1253, 4096, 1024, 3867, 1024, 3584, 1, 1024, 1536, 3],
    destructive: &[],
};

static FORM_32: Outline = Outline {
    grid: 32,
    ink: &[0, 6272, 768, 2, 6908, 768, 7424, 1284, 7424, 1920, 1, 7424, 6272, 2, 7424, 6908, 6908, 7424, 6272, 7424, 1, 1920, 7424, 2, 1284, 7424, 768, 6908, 768, 6272, 1, 768, 1920, 2, 768, 1284, 1284, 768, 1920, 768, 1, 6272, 768, 3, 0, 1920, 1280, 2, 1567, 1280, 1280, 1567, 1280, 1920, 1, 1280, 6272, 2, 1280, 6625, 1567, 6912, 1920, 6912, 1, 6272, 6912, 2, 6625, 6912, 6912, 6625, 6912, 6272, 1, 6912, 1920, 2, 6912, 1567, 6625, 1280, 6272, 1280, 1, 1920, 1280, 3, 0, 2560, 4864, 2, 2984, 4864, 3328, 5208, 3328, 5632, 2, 3328, 6056, 2984, 6400, 2560, 6400, 2, 2136, 6400, 1792, 6056, 1792, 5632, 2, 1792, 5208, 2136, 4864, 2560, 4864, 3, 0, 2560, 5376, 2, 2419, 5376, 2304, 5491, 2304, 5632, 2, 2304, 5773, 2419, 5888, 2560, 5888, 2, 2701, 5888, 2816, 5773, 2816, 5632, 2, 2816, 5491, 2701, 5376, 2560, 5376, 3, 0, 6144, 5376, 2, 6285, 5376, 6400, 5491, 6400, 5632, 2, 6400, 5773, 6285, 5888, 6144, 5888, 1, 4096, 5888, 2, 3955, 5888, 3840, 5773, 3840, 5632, 2, 3840, 5491, 3955, 5376, 4096, 5376, 1, 6144, 5376, 3, 0, 2560, 2816, 2, 2984, 2816, 3328, 3160, 3328, 3584, 2, 3328, 4008, 2984, 4352, 2560, 4352, 2, 2136, 4352, 1792, 4008, 1792, 3584, 2, 1792, 3160, 2136, 2816, 2560, 2816, 3, 0, 2560, 3328, 2, 2419, 3328, 2304, 3443, 2304, 3584, 2, 2304, 3725, 2419, 3840, 2560, 3840, 2, 2701, 3840, 2816, 3725, 2816, 3584, 2, 2816, 3443, 2701, 3328, 2560, 3328, 3, 0, 6144, 3328, 2, 6285, 3328, 6400, 3443, 6400, 3584, 2, 6400, 3725, 6285, 3840, 6144, 3840, 1, 4096, 3840, 2, 3955, 3840, 3840, 3725, 3840, 3584, 2, 3840, 3443, 3955, 3328, 4096, 3328, 1, 6144, 3328, 3, 0, 6144, 1792, 2, 6285, 1792, 6400, 1907, 6400, 2048, 2, 6400, 2189, 6285, 2304, 6144, 2304, 1, 2048, 2304, 2, 1907, 2304, 1792, 2189, 1792, 2048, 2, 1792, 1907, 1907, 1792, 2048, 1792, 1, 6144, 1792, 3],
    destructive: &[],
};

static FORM_MULTIPLE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1408, 1536, 2, 1337, 1536, 1280, 1593, 1280, 1664, 2, 1280, 1735, 1337, 1792, 1408, 1792, 1, 3200, 1792, 2, 3271, 1792, 3328, 1735, 3328, 1664, 2, 3328, 1593, 3271, 1536, 3200, 1536, 1, 1408, 1536, 3, 0, 1664, 3072, 2, 1876, 3072, 2048, 2900, 2048, 2688, 2, 2048, 2476, 1876, 2304, 1664, 2304, 2, 1452, 2304, 1280, 2476, 1280, 2688, 2, 1280, 2900, 1452, 3072, 1664, 3072, 3, 0, 1664, 2816, 2, 1593, 2816, 1536, 2759, 1536, 2688, 2, 1536, 2617, 1593, 2560, 1664, 2560, 2, 1735, 2560, 1792, 2617, 1792, 2688, 2, 1792, 2759, 1735, 2816, 1664, 2816, 3, 0, 2432, 2560, 2, 2361, 2560, 2304, 2617, 2304, 2688, 2, 2304, 2759, 2361, 2816, 2432, 2816, 1, 3200, 2816, 2, 3271, 2816, 3328, 2759, 3328, 2688, 2, 3328, 2617, 3271, 2560, 3200, 2560, 1, 2432, 2560, 3, 0, 768, 1536, 2, 768, 1112, 1112, 768, 1536, 768, 1, 3072, 768, 2, 3496, 768, 3840, 1112, 3840, 1536, 1, 3840, 3072, 2, 3840, 3496, 3496, 3840, 3072, 3840, 1, 1536, 3840, 2, 1112, 3840, 768, 3496, 768, 3072, 1, 768, 1536, 3, 0, 1536, 1024, 2, 1253, 1024, 1024, 1253, 1024, 1536, 1, 1024, 3072, 2, 1024, 3167, 1050, 3256, 1095, 3332, 2, 1139, 3407, 1201, 3469, 1276, 3513, 2, 1352, 3558, 1441, 3584, 1536, 3584, 1, 3072, 3584, 2, 3167, 3584, 3256, 3558, 3332, 3513, 2, 3407, 3469, 3469, 3407, 3513, 3332, 2, 3558, 3256, 3584, 3167, 3584, 3072, 1, 3584, 1536, 2, 3584, 1253, 3355, 1024, 3072, 1024, 1, 1536, 1024, 3, 0, 2048, 4352, 2, 1821, 4352, 1616, 4253, 1476, 4096, 1, 3200, 4096, 2, 3664, 4096, 4045, 3743, 4091, 3292, 2, 4094, 3261, 4096, 3231, 4096, 3200, 1, 4096, 1476, 2, 4253, 1616, 4352, 1821, 4352, 2048, 1, 4352, 3200, 2, 4352, 3836, 3836, 4352, 3200, 4352, 1, 2048, 4352, 3],
    destructive: &[],
};

static FORM_MULTIPLE_24: Outline = Outline {
    grid: 24,
    ink: &[0, 1536, 3136, 2, 1536, 2818, 1794, 2560, 2112, 2560, 2, 2430, 2560, 2688, 2818, 2688, 3136, 2, 2688, 3454, 2430, 3712, 2112, 3712, 2, 1794, 3712, 1536, 3454, 1536, 3136, 3, 0, 2112, 2944, 2, 2006, 2944, 1920, 3030, 1920, 3136, 2, 1920, 3242, 2006, 3328, 2112, 3328, 2, 2218, 3328, 2304, 3242, 2304, 3136, 2, 2304, 3030, 2218, 2944, 2112, 2944, 3, 0, 2944, 3136, 2, 2944, 3030, 3030, 2944, 3136, 2944, 1, 3776, 2944, 2, 3882, 2944, 3968, 3030, 3968, 3136, 2, 3968, 3242, 3882, 3328, 3776, 3328, 1, 3136, 3328, 2, 3030, 3328, 2944, 3242, 2944, 3136, 3, 0, 1536, 1984, 2, 1536, 1878, 1622, 1792, 1728, 1792, 1, 3776, 1792, 2, 3882, 1792, 3968, 1878, 3968, 1984, 2, 3968, 2090, 3882, 2176, 3776, 2176, 1, 1728, 2176, 2, 1622, 2176, 1536, 2090, 1536, 1984, 3, 0, 1600, 768, 2, 1140, 768, 768, 1140, 768, 1600, 1, 768, 3904, 2, 768, 4363, 1140, 4736, 1600, 4736, 1, 3904, 4736, 2, 4363, 4736, 4736, 4363, 4736, 3904, 1, 4736, 1600, 2, 4736, 1140, 4363, 768, 3904, 768, 1, 1600, 768, 3, 0, 1152, 1600, 2, 1152, 1353, 1353, 1152, 1600, 1152, 1, 3904, 1152, 2, 4151, 1152, 4352, 1353, 4352, 1600, 1, 4352, 3904, 2, 4352, 3963, 4341, 4020, 4320, 4071, 2, 4270, 4196, 4165, 4292, 4036, 4332, 2, 3994, 4345, 3950, 4352, 3904, 4352, 1, 1600, 4352, 2, 1554, 4352, 1509, 4345, 1468, 4332, 2, 1338, 4292, 1234, 4196, 1184, 4071, 2, 1163, 4020, 1152, 3963, 1152, 3904, 1, 1152, 1600, 3, 0, 2240, 5376, 2, 1945, 5376, 1687, 5223, 1539, 4992, 1, 2233, 4992, 1, 2240, 4992, 1, 4032, 4992, 2, 4562, 4992, 4992, 4562, 4992, 4032, 1, 4992, 1539, 2, 5223, 1687, 5376, 1945, 5376, 2240, 1, 5376, 4032, 2, 5376, 4774, 4774, 5376, 4032, 5376, 1, 2240, 5376, 3],
    destructive: &[],
};

static FORM_NEW_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1536, 768, 2, 1112, 768, 768, 1112, 768, 1536, 1, 768, 3584, 2, 768, 4008, 1112, 4352, 1536, 4352, 1, 2458, 4352, 2, 2416, 4271, 2382, 4185, 2357, 4096, 1, 1536, 4096, 2, 1253, 4096, 1024, 3867, 1024, 3584, 1, 1024, 1536, 2, 1024, 1253, 1253, 1024, 1536, 1024, 1, 3584, 1024, 2, 3867, 1024, 4096, 1253, 4096, 1536, 1, 4096, 2357, 2, 4185, 2382, 4271, 2416, 4352, 2458, 1, 4352, 1536, 2, 4352, 1112, 4008, 768, 3584, 768, 1, 1536, 768, 3, 0, 2432, 2560, 1, 2902, 2560, 2, 3131, 2399, 3411, 2304, 3712, 2304, 1, 2432, 2304, 2, 2361, 2304, 2304, 2361, 2304, 2432, 2, 2304, 2503, 2361, 2560, 2432, 2560, 3, 0, 1408, 1280, 2, 1337, 1280, 1280, 1337, 1280, 1408, 2, 1280, 1479, 1337, 1536, 1408, 1536, 1, 3712, 1536, 2, 3783, 1536, 3840, 1479, 3840, 1408, 2, 3840, 1337, 3783, 1280, 3712, 1280, 1, 1408, 1280, 3, 0, 1664, 2816, 2, 1876, 2816, 2048, 2644, 2048, 2432, 2, 2048, 2220, 1876, 2048, 1664, 2048, 2, 1452, 2048, 1280, 2220, 1280, 2432, 2, 1280, 2644, 1452, 2816, 1664, 2816, 3, 0, 1664, 2560, 2, 1593, 2560, 1536, 2503, 1536, 2432, 2, 1536, 2361, 1593, 2304, 1664, 2304, 2, 1735, 2304, 1792, 2361, 1792, 2432, 2, 1792, 2503, 1735, 2560, 1664, 2560, 3, 0, 1664, 3840, 2, 1876, 3840, 2048, 3668, 2048, 3456, 2, 2048, 3244, 1876, 3072, 1664, 3072, 2, 1452, 3072, 1280, 3244, 1280, 3456, 2, 1280, 3668, 1452, 3840, 1664, 3840, 3, 0, 1664, 3328, 2, 1735, 3328, 1792, 3385, 1792, 3456, 2, 1792, 3527, 1735, 3584, 1664, 3584, 2, 1593, 3584, 1536, 3527, 1536, 3456, 2, 1536, 3385, 1593, 3328, 1664, 3328, 3, 0, 4864, 3712, 2, 4864, 4348, 4348, 4864, 3712, 4864, 2, 3076, 4864, 2560, 4348, 2560, 3712, 2, 2560, 3076, 3076, 2560, 3712, 2560, 2, 4348, 2560, 4864, 3076, 4864, 3712, 3, 0, 3840, 3200, 2, 3840, 3129, 3783, 3072, 3712, 3072, 2, 3641, 3072, 3584, 3129, 3584, 3200, 1, 3584, 3584, 1, 3200, 3584, 2, 3129, 3584, 3072, 3641, 3072, 3712, 2, 3072, 3783, 3129, 3840, 3200, 3840, 1, 3584, 3840, 1, 3584, 4224, 2, 3584, 4295, 3641, 4352, 3712, 4352, 2, 3783, 4352, 3840, 4295, 3840, 4224, 1, 3840, 3840, 1, 4224, 3840, 2, 4295, 3840, 4352, 3783, 4352, 3712, 2, 4352, 3641, 4295, 3584, 4224, 3584, 1, 3840, 3584, 1, 3840, 3200, 3],
    destructive: &[],
};

static FORM_NEW_32: Outline = Outline {
    grid: 32,
    ink: &[0, 5888, 3968, 2, 6948, 3968, 7808, 4828, 7808, 5888, 2, 7808, 6948, 6948, 7808, 5888, 7808, 2, 4828, 7808, 3968, 6948, 3968, 5888, 2, 3968, 4828, 4828, 3968, 5888, 3968, 3, 0, 6272, 768, 2, 6908, 768, 7424, 1284, 7424, 1920, 1, 7424, 4171, 2, 7270, 4034, 7098, 3917, 6912, 3824, 1, 6912, 1920, 2, 6912, 1567, 6625, 1280, 6272, 1280, 1, 1920, 1280, 2, 1567, 1280, 1280, 1567, 1280, 1920, 1, 1280, 6272, 2, 1280, 6625, 1567, 6912, 1920, 6912, 1, 3824, 6912, 2, 3917, 7098, 4034, 7270, 4171, 7424, 1, 1920, 7424, 2, 1284, 7424, 768, 6908, 768, 6272, 1, 768, 1920, 2, 768, 1284, 1284, 768, 1920, 768, 1, 6272, 768, 3, 0, 5952, 4480, 2, 5846, 4480, 5760, 4566, 5760, 4672, 1, 5760, 5632, 1, 4800, 5632, 2, 4694, 5632, 4608, 5718, 4608, 5824, 2, 4608, 5930, 4694, 6016, 4800, 6016, 1, 5760, 6016, 1, 5760, 6976, 2, 5760, 7082, 5846, 7168, 5952, 7168, 2, 6058, 7168, 6144, 7082, 6144, 6976, 1, 6144, 6016, 1, 7104, 6016, 2, 7210, 6016, 7296, 5930, 7296, 5824, 2, 7296, 5718, 7210, 5632, 7104, 5632, 1, 6144, 5632, 1, 6144, 4672, 2, 6144, 4566, 6058, 4480, 5952, 4480, 3, 0, 2560, 4864, 2, 2984, 4864, 3328, 5208, 3328, 5632, 2, 3328, 6056, 2984, 6400, 2560, 6400, 2, 2136, 6400, 1792, 6056, 1792, 5632, 2, 1792, 5208, 2136, 4864, 2560, 4864, 3, 0, 2560, 5376, 2, 2419, 5376, 2304, 5491, 2304, 5632, 2, 2304, 5773, 2419, 5888, 2560, 5888, 2, 2701, 5888, 2816, 5773, 2816, 5632, 2, 2816, 5491, 2701, 5376, 2560, 5376, 3, 0, 2560, 2816, 2, 2984, 2816, 3328, 3160, 3328, 3584, 2, 3328, 4008, 2984, 4352, 2560, 4352, 2, 2136, 4352, 1792, 4008, 1792, 3584, 2, 1792, 3160, 2136, 2816, 2560, 2816, 3, 0, 2560, 3328, 2, 2419, 3328, 2304, 3443, 2304, 3584, 2, 2304, 3725, 2419, 3840, 2560, 3840, 2, 2701, 3840, 2816, 3725, 2816, 3584, 2, 2816, 3443, 2701, 3328, 2560, 3328, 3, 0, 6144, 3328, 2, 6285, 3328, 6400, 3443, 6400, 3584, 2, 6400, 3603, 6398, 3622, 6393, 3640, 2, 6231, 3604, 6062, 3584, 5888, 3584, 2, 5508, 3584, 5149, 3677, 4833, 3840, 1, 4096, 3840, 2, 3955, 3840, 3840, 3725, 3840, 3584, 2, 3840, 3443, 3955, 3328, 4096, 3328, 1, 6144, 3328, 3, 0, 6144, 1792, 2, 6285, 1792, 6400, 1907, 6400, 2048, 2, 6400, 2189, 6285, 2304, 6144, 2304, 1, 2048, 2304, 2, 1907, 2304, 1792, 2189, 1792, 2048, 2, 1792, 1907, 1907, 1792, 2048, 1792, 1, 6144, 1792, 3],
    destructive: &[],
};

static FULL_SCREEN_MAXIMIZE_16: Outline = Outline {
    grid: 16,
    ink: &[0, 960, 768, 2, 854, 768, 768, 854, 768, 960, 1, 768, 1408, 2, 768, 1479, 711, 1536, 640, 1536, 2, 569, 1536, 512, 1479, 512, 1408, 1, 512, 960, 2, 512, 713, 713, 512, 960, 512, 1, 1408, 512, 2, 1479, 512, 1536, 569, 1536, 640, 2, 1536, 711, 1479, 768, 1408, 768, 1, 960, 768, 3, 0, 2560, 640, 2, 2560, 569, 2617, 512, 2688, 512, 1, 3136, 512, 2, 3383, 512, 3584, 713, 3584, 960, 1, 3584, 1408, 2, 3584, 1479, 3527, 1536, 3456, 1536, 2, 3385, 1536, 3328, 1479, 3328, 1408, 1, 3328, 960, 2, 3328, 854, 3242, 768, 3136, 768, 1, 2688, 768, 2, 2617, 768, 2560, 711, 2560, 640, 3, 0, 640, 2560, 2, 711, 2560, 768, 2617, 768, 2688, 1, 768, 3136, 2, 768, 3242, 854, 3328, 960, 3328, 1, 1408, 3328, 2, 1479, 3328, 1536, 3385, 1536, 3456, 2, 1536, 3527, 1479, 3584, 1408, 3584, 1, 960, 3584, 2, 713, 3584, 512, 3383, 512, 3136, 1, 512, 2688, 2, 512, 2617, 569, 2560, 640, 2560, 3, 0, 3456, 2560, 2, 3527, 2560, 3584, 2617, 3584, 2688, 1, 3584, 3136, 2, 3584, 3383, 3383, 3584, 3136, 3584, 1, 2688, 3584, 2, 2617, 3584, 2560, 3527, 2560, 3456, 2, 2560, 3385, 2617, 3328, 2688, 3328, 1, 3136, 3328, 2, 3242, 3328, 3328, 3242, 3328, 3136, 1, 3328, 2688, 2, 3328, 2617, 3385, 2560, 3456, 2560, 3],
    destructive: &[],
};

static FULL_SCREEN_MAXIMIZE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 768, 1280, 2, 768, 997, 997, 768, 1280, 768, 1, 1792, 768, 2, 1863, 768, 1920, 825, 1920, 896, 2, 1920, 967, 1863, 1024, 1792, 1024, 1, 1280, 1024, 2, 1139, 1024, 1024, 1139, 1024, 1280, 1, 1024, 1792, 2, 1024, 1863, 967, 1920, 896, 1920, 2, 825, 1920, 768, 1863, 768, 1792, 1, 768, 1280, 3, 0, 3200, 896, 2, 3200, 825, 3257, 768, 3328, 768, 1, 3840, 768, 2, 4123, 768, 4352, 997, 4352, 1280, 1, 4352, 1792, 2, 4352, 1863, 4295, 1920, 4224, 1920, 2, 4153, 1920, 4096, 1863, 4096, 1792, 1, 4096, 1280, 2, 4096, 1139, 3981, 1024, 3840, 1024, 1, 3328, 1024, 2, 3257, 1024, 3200, 967, 3200, 896, 3, 0, 896, 3200, 2, 967, 3200, 1024, 3257, 1024, 3328, 1, 1024, 3840, 2, 1024, 3981, 1139, 4096, 1280, 4096, 1, 1792, 4096, 2, 1863, 4096, 1920, 4153, 1920, 4224, 2, 1920, 4295, 1863, 4352, 1792, 4352, 1, 1280, 4352, 2, 997, 4352, 768, 4123, 768, 3840, 1, 768, 3328, 2, 768, 3257, 825, 3200, 896, 3200, 3, 0, 4224, 3200, 2, 4295, 3200, 4352, 3257, 4352, 3328, 1, 4352, 3840, 2, 4352, 4123, 4123, 4352, 3840, 4352, 1, 3328, 4352, 2, 3257, 4352, 3200, 4295, 3200, 4224, 2, 3200, 4153, 3257, 4096, 3328, 4096, 1, 3840, 4096, 2, 3981, 4096, 4096, 3981, 4096, 3840, 1, 4096, 3328, 2, 4096, 3257, 4153, 3200, 4224, 3200, 3],
    destructive: &[],
};

static GRID_16: Outline = Outline {
    grid: 16,
    ink: &[0, 896, 512, 2, 684, 512, 512, 684, 512, 896, 1, 512, 1408, 2, 512, 1620, 684, 1792, 896, 1792, 1, 1408, 1792, 2, 1620, 1792, 1792, 1620, 1792, 1408, 1, 1792, 896, 2, 1792, 684, 1620, 512, 1408, 512, 1, 896, 512, 3, 0, 768, 896, 2, 768, 825, 825, 768, 896, 768, 1, 1408, 768, 2, 1479, 768, 1536, 825, 1536, 896, 1, 1536, 1408, 2, 1536, 1479, 1479, 1536, 1408, 1536, 1, 896, 1536, 2, 825, 1536, 768, 1479, 768, 1408, 1, 768, 896, 3, 0, 2688, 512, 2, 2476, 512, 2304, 684, 2304, 896, 1, 2304, 1408, 2, 2304, 1620, 2476, 1792, 2688, 1792, 1, 3200, 1792, 2, 3412, 1792, 3584, 1620, 3584, 1408, 1, 3584, 896, 2, 3584, 684, 3412, 512, 3200, 512, 1, 2688, 512, 3, 0, 2560, 896, 2, 2560, 825, 2617, 768, 2688, 768, 1, 3200, 768, 2, 3271, 768, 3328, 825, 3328, 896, 1, 3328, 1408, 2, 3328, 1479, 3271, 1536, 3200, 1536, 1, 2688, 1536, 2, 2617, 1536, 2560, 1479, 2560, 1408, 1, 2560, 896, 3, 0, 512, 2688, 2, 512, 2476, 684, 2304, 896, 2304, 1, 1408, 2304, 2, 1620, 2304, 1792, 2476, 1792, 2688, 1, 1792, 3200, 2, 1792, 3412, 1620, 3584, 1408, 3584, 1, 896, 3584, 2, 684, 3584, 512, 3412, 512, 3200, 1, 512, 2688, 3, 0, 896, 2560, 2, 825, 2560, 768, 2617, 768, 2688, 1, 768, 3200, 2, 768, 3271, 825, 3328, 896, 3328, 1, 1408, 3328, 2, 1479, 3328, 1536, 3271, 1536, 3200, 1, 1536, 2688, 2, 1536, 2617, 1479, 2560, 1408, 2560, 1, 896, 2560, 3, 0, 2688, 2304, 2, 2476, 2304, 2304, 2476, 2304, 2688, 1, 2304, 3200, 2, 2304, 3412, 2476, 3584, 2688, 3584, 1, 3200, 3584, 2, 3412, 3584, 3584, 3412, 3584, 3200, 1, 3584, 2688, 2, 3584, 2476, 3412, 2304, 3200, 2304, 1, 2688, 2304, 3, 0, 2560, 2688, 2, 2560, 2617, 2617, 2560, 2688, 2560, 1, 3200, 2560, 2, 3271, 2560, 3328, 2617, 3328, 2688, 1, 3328, 3200, 2, 3328, 3271, 3271, 3328, 3200, 3328, 1, 2688, 3328, 2, 2617, 3328, 2560, 3271, 2560, 3200, 1, 2560, 2688, 3],
    destructive: &[],
};

static GRID_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1920, 2816, 2, 2132, 2816, 2304, 2988, 2304, 3200, 1, 2304, 4224, 2, 2304, 4436, 2132, 4608, 1920, 4608, 1, 896, 4608, 2, 684, 4608, 512, 4436, 512, 4224, 1, 512, 3200, 2, 512, 2988, 684, 2816, 896, 2816, 1, 1920, 2816, 3, 0, 4224, 2816, 2, 4436, 2816, 4608, 2988, 4608, 3200, 1, 4608, 4224, 2, 4608, 4436, 4436, 4608, 4224, 4608, 1, 3200, 4608, 2, 2988, 4608, 2816, 4436, 2816, 4224, 1, 2816, 3200, 2, 2816, 2988, 2988, 2816, 3200, 2816, 1, 4224, 2816, 3, 0, 1920, 3072, 1, 896, 3072, 2, 825, 3072, 768, 3129, 768, 3200, 1, 768, 4224, 2, 768, 4295, 825, 4352, 896, 4352, 1, 1920, 4352, 2, 1991, 4352, 2048, 4295, 2048, 4224, 1, 2048, 3200, 2, 2048, 3129, 1991, 3072, 1920, 3072, 3, 0, 4224, 3072, 1, 3200, 3072, 2, 3129, 3072, 3072, 3129, 3072, 3200, 1, 3072, 4224, 2, 3072, 4295, 3129, 4352, 3200, 4352, 1, 4224, 4352, 2, 4295, 4352, 4352, 4295, 4352, 4224, 1, 4352, 3200, 2, 4352, 3129, 4295, 3072, 4224, 3072, 3, 0, 1920, 512, 2, 2132, 512, 2304, 684, 2304, 896, 1, 2304, 1920, 2, 2304, 2132, 2132, 2304, 1920, 2304, 1, 896, 2304, 2, 684, 2304, 512, 2132, 512, 1920, 1, 512, 896, 2, 512, 684, 684, 512, 896, 512, 1, 1920, 512, 3, 0, 4224, 512, 2, 4436, 512, 4608, 684, 4608, 896, 1, 4608, 1920, 2, 4608, 2132, 4436, 2304, 4224, 2304, 1, 3200, 2304, 2, 2988, 2304, 2816, 2132, 2816, 1920, 1, 2816, 896, 2, 2816, 684, 2988, 512, 3200, 512, 1, 4224, 512, 3, 0, 1920, 768, 1, 896, 768, 2, 825, 768, 768, 825, 768, 896, 1, 768, 1920, 2, 768, 1991, 825, 2048, 896, 2048, 1, 1920, 2048, 2, 1991, 2048, 2048, 1991, 2048, 1920, 1, 2048, 896, 2, 2048, 825, 1991, 768, 1920, 768, 3, 0, 4224, 768, 1, 3200, 768, 2, 3129, 768, 3072, 825, 3072, 896, 1, 3072, 1920, 2, 3072, 1991, 3129, 2048, 3200, 2048, 1, 4224, 2048, 2, 4295, 2048, 4352, 1991, 4352, 1920, 1, 4352, 896, 2, 4352, 825, 4295, 768, 4224, 768, 3],
    destructive: &[],
};

static HIGHLIGHT_16: Outline = Outline {
    grid: 16,
    ink: &[0, 640, 256, 2, 711, 256, 768, 313, 768, 384, 1, 768, 1152, 2, 768, 1223, 825, 1280, 896, 1280, 1, 3201, 1280, 2, 3271, 1280, 3329, 1223, 3329, 1152, 1, 3329, 384, 2, 3329, 313, 3386, 256, 3457, 256, 2, 3527, 256, 3585, 313, 3585, 384, 1, 3585, 1152, 2, 3585, 1319, 3478, 1462, 3328, 1514, 1, 3328, 1792, 2, 3328, 2075, 3099, 2304, 2816, 2304, 1, 2816, 2304, 1, 2817, 2749, 2, 2817, 2880, 2750, 3002, 2640, 3073, 1, 1478, 3820, 2, 1438, 3845, 1388, 3847, 1347, 3824, 2, 1306, 3802, 1281, 3759, 1281, 3712, 1, 1281, 2304, 1, 1280, 2304, 2, 997, 2304, 768, 2075, 768, 1792, 1, 768, 1514, 2, 619, 1462, 512, 1319, 512, 1152, 1, 512, 384, 2, 512, 313, 569, 256, 640, 256, 3, 0, 1537, 2304, 1, 1537, 3478, 1, 2502, 2858, 2, 2539, 2834, 2561, 2794, 2561, 2750, 1, 2560, 2304, 1, 1537, 2304, 3, 0, 1024, 1792, 2, 1024, 1933, 1139, 2048, 1280, 2048, 1, 2816, 2048, 2, 2958, 2048, 3072, 1933, 3072, 1792, 1, 3072, 1536, 1, 1024, 1536, 1, 1024, 1792, 3],
    destructive: &[],
};

static HIGHLIGHT_20: Outline = Outline {
    grid: 20,
    ink: &[0, 896, 512, 2, 967, 512, 1024, 569, 1024, 640, 1, 1024, 1664, 2, 1024, 1735, 1081, 1792, 1152, 1792, 1, 3968, 1792, 2, 4039, 1792, 4096, 1735, 4096, 1664, 1, 4096, 640, 2, 4096, 569, 4153, 512, 4224, 512, 2, 4295, 512, 4352, 569, 4352, 640, 1, 4352, 1664, 2, 4352, 1831, 4245, 1973, 4096, 2026, 1, 4096, 2304, 2, 4096, 2587, 3867, 2816, 3584, 2816, 1, 3584, 3347, 2, 3584, 3541, 3474, 3718, 3301, 3805, 1, 1721, 4594, 2, 1682, 4614, 1634, 4612, 1597, 4589, 2, 1559, 4566, 1536, 4524, 1536, 4480, 1, 1536, 2816, 2, 1253, 2816, 1024, 2587, 1024, 2304, 1, 1024, 2026, 2, 875, 1973, 768, 1831, 768, 1664, 1, 768, 640, 2, 768, 569, 825, 512, 896, 512, 3, 0, 1280, 2048, 1, 1280, 2304, 2, 1280, 2445, 1395, 2560, 1536, 2560, 1, 3584, 2560, 2, 3725, 2560, 3840, 2445, 3840, 2304, 1, 3840, 2048, 1, 1280, 2048, 3, 0, 1792, 2816, 1, 1792, 4273, 1, 3186, 3576, 2, 3273, 3532, 3328, 3444, 3328, 3347, 1, 3328, 2816, 1, 1792, 2816, 3],
    destructive: &[],
};

static HIGHLIGHT_24: Outline = Outline {
    grid: 24,
    ink: &[0, 5186, 513, 2, 5283, 513, 5364, 585, 5376, 679, 1, 5378, 705, 1, 5377, 1857, 2, 5376, 2153, 5153, 2396, 4865, 2428, 1, 4865, 3007, 2, 4865, 3312, 4628, 3561, 4328, 3582, 1, 4289, 3583, 1, 4224, 3583, 1, 4224, 4298, 2, 4224, 4506, 4112, 4697, 3932, 4799, 1, 3893, 4819, 1, 2194, 5615, 2, 2075, 5670, 1939, 5592, 1922, 5466, 1, 1921, 5441, 1, 1921, 3583, 1, 1856, 3583, 2, 1551, 3583, 1302, 3346, 1281, 3046, 1, 1280, 3007, 1, 1280, 2429, 2, 1006, 2398, 789, 2175, 770, 1898, 1, 768, 1856, 1, 768, 705, 2, 768, 599, 854, 513, 960, 513, 2, 1057, 513, 1138, 585, 1150, 679, 1, 1152, 705, 1, 1152, 1856, 2, 1152, 1953, 1224, 2034, 1318, 2046, 1, 1344, 2048, 1, 4800, 2048, 2, 4898, 2048, 4978, 1976, 4991, 1882, 1, 4993, 1856, 1, 4994, 705, 2, 4994, 599, 5080, 513, 5186, 513, 3, 0, 3840, 3583, 1, 2305, 3583, 1, 2305, 5139, 1, 3730, 4472, 2, 3789, 4444, 3829, 4389, 3838, 4325, 1, 3840, 4298, 1, 3840, 3583, 3, 0, 4481, 2432, 1, 1664, 2432, 1, 1664, 3007, 2, 1664, 3104, 1736, 3185, 1830, 3197, 1, 1856, 3199, 1, 4289, 3199, 2, 4386, 3199, 4466, 3127, 4479, 3033, 1, 4481, 3007, 1, 4481, 2432, 3],
    destructive: &[],
};

static IMAGE_ADD_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2560, 1408, 2, 2560, 2044, 2044, 2560, 1408, 2560, 2, 772, 2560, 256, 2044, 256, 1408, 2, 256, 772, 772, 256, 1408, 256, 2, 2044, 256, 2560, 772, 2560, 1408, 3, 0, 1536, 896, 2, 1536, 825, 1479, 768, 1408, 768, 2, 1337, 768, 1280, 825, 1280, 896, 1, 1280, 1280, 1, 896, 1280, 2, 825, 1280, 768, 1337, 768, 1408, 2, 768, 1479, 825, 1536, 896, 1536, 1, 1280, 1536, 1, 1280, 1920, 2, 1280, 1991, 1337, 2048, 1408, 2048, 2, 1479, 2048, 1536, 1991, 1536, 1920, 1, 1536, 1536, 1, 1920, 1536, 2, 1991, 1536, 2048, 1479, 2048, 1408, 2, 2048, 1337, 1991, 1280, 1920, 1280, 1, 1536, 1280, 1, 1536, 896, 3, 0, 3584, 1024, 1, 2763, 1024, 2, 2738, 935, 2704, 849, 2662, 768, 1, 3584, 768, 2, 4008, 768, 4352, 1112, 4352, 1536, 1, 4352, 3584, 2, 4352, 4008, 4008, 4352, 3584, 4352, 1, 1536, 4352, 2, 1112, 4352, 768, 4008, 768, 3584, 1, 768, 2662, 2, 849, 2704, 935, 2738, 1024, 2763, 1, 1024, 3584, 2, 1024, 3679, 1050, 3769, 1096, 3845, 1, 2291, 2671, 2, 2440, 2524, 2680, 2524, 2829, 2671, 1, 4024, 3845, 2, 4070, 3769, 4096, 3679, 4096, 3584, 1, 4096, 1536, 2, 4096, 1253, 3867, 1024, 3584, 1024, 3, 0, 3584, 1920, 2, 3584, 2132, 3412, 2304, 3200, 2304, 2, 2988, 2304, 2816, 2132, 2816, 1920, 2, 2816, 1708, 2988, 1536, 3200, 1536, 2, 3412, 1536, 3584, 1708, 3584, 1920, 3, 0, 3328, 1920, 2, 3328, 1849, 3271, 1792, 3200, 1792, 2, 3129, 1792, 3072, 1849, 3072, 1920, 2, 3072, 1991, 3129, 2048, 3200, 2048, 2, 3271, 2048, 3328, 1991, 3328, 1920, 3, 0, 1277, 4026, 2, 1353, 4070, 1441, 4096, 1536, 4096, 1, 3584, 4096, 2, 3679, 4096, 3767, 4070, 3843, 4026, 1, 2650, 2853, 2, 2600, 2804, 2520, 2804, 2470, 2853, 1, 1277, 4026, 3],
    destructive: &[],
};

static IMAGE_ADD_32: Outline = Outline {
    grid: 32,
    ink: &[0, 2176, 4096, 2, 3236, 4096, 4096, 3236, 4096, 2176, 2, 4096, 1116, 3236, 256, 2176, 256, 2, 1116, 256, 256, 1116, 256, 2176, 2, 256, 3236, 1116, 4096, 2176, 4096, 3, 0, 2432, 960, 1, 2432, 1920, 1, 3392, 1920, 2, 3498, 1920, 3584, 2006, 3584, 2112, 2, 3584, 2218, 3498, 2304, 3392, 2304, 1, 2432, 2304, 1, 2432, 3264, 2, 2432, 3370, 2346, 3456, 2240, 3456, 2, 2134, 3456, 2048, 3370, 2048, 3264, 1, 2048, 2304, 1, 1088, 2304, 2, 982, 2304, 896, 2218, 896, 2112, 2, 896, 2006, 982, 1920, 1088, 1920, 1, 2048, 1920, 1, 2048, 960, 2, 2048, 854, 2134, 768, 2240, 768, 2, 2346, 768, 2432, 854, 2432, 960, 3, 0, 768, 4000, 2, 924, 4120, 1096, 4221, 1280, 4299, 1, 1280, 6272, 2, 1280, 6346, 1293, 6417, 1316, 6483, 1, 3643, 4155, 2, 3893, 3906, 4299, 3906, 4549, 4155, 1, 6876, 6483, 2, 6899, 6417, 6912, 6346, 6912, 6272, 1, 6912, 1920, 2, 6912, 1567, 6625, 1280, 6272, 1280, 1, 4299, 1280, 2, 4221, 1096, 4120, 924, 4000, 768, 1, 6272, 768, 2, 6908, 768, 7424, 1284, 7424, 1920, 1, 7424, 6272, 2, 7424, 6908, 6908, 7424, 6272, 7424, 1, 1920, 7424, 2, 1284, 7424, 768, 6908, 768, 6272, 1, 768, 4000, 3, 0, 6528, 6859, 1, 4187, 4517, 2, 4137, 4468, 4056, 4468, 4006, 4517, 1, 1664, 6859, 2, 1743, 6893, 1829, 6912, 1920, 6912, 1, 6272, 6912, 2, 6363, 6912, 6449, 6893, 6528, 6859, 3, 0, 4608, 2816, 2, 4608, 2321, 5009, 1920, 5504, 1920, 2, 5999, 1920, 6400, 2321, 6400, 2816, 2, 6400, 3311, 5999, 3712, 5504, 3712, 2, 5009, 3712, 4608, 3311, 4608, 2816, 3, 0, 5504, 2432, 2, 5292, 2432, 5120, 2604, 5120, 2816, 2, 5120, 3028, 5292, 3200, 5504, 3200, 2, 5716, 3200, 5888, 3028, 5888, 2816, 2, 5888, 2604, 5716, 2432, 5504, 2432, 3],
    destructive: &[],
};

static INFO_16: Outline = Outline {
    grid: 16,
    ink: &[0, 2176, 1920, 2, 2176, 1849, 2118, 1792, 2048, 1792, 2, 1977, 1792, 1920, 1849, 1920, 1920, 1, 1920, 2688, 2, 1920, 2759, 1977, 2816, 2048, 2816, 2, 2118, 2816, 2176, 2759, 2176, 2688, 1, 2176, 1920, 3, 0, 2240, 1408, 2, 2240, 1514, 2154, 1600, 2048, 1600, 2, 1942, 1600, 1856, 1514, 1856, 1408, 2, 1856, 1302, 1942, 1216, 2048, 1216, 2, 2154, 1216, 2240, 1302, 2240, 1408, 3, 0, 2048, 256, 2, 1058, 256, 256, 1058, 256, 2048, 2, 256, 3038, 1058, 3840, 2048, 3840, 2, 3038, 3840, 3840, 3038, 3840, 2048, 2, 3840, 1058, 3038, 256, 2048, 256, 3, 0, 512, 2048, 2, 512, 1200, 1200, 512, 2048, 512, 2, 2896, 512, 3584, 1200, 3584, 2048, 2, 3584, 2896, 2896, 3584, 2048, 3584, 2, 1200, 3584, 512, 2896, 512, 2048, 3],
    destructive: &[],
};

static INFO_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2686, 2281, 2, 2675, 2221, 2623, 2176, 2560, 2176, 2, 2489, 2176, 2432, 2233, 2432, 2304, 1, 2432, 3457, 1, 2434, 3480, 2, 2445, 3539, 2497, 3585, 2560, 3585, 2, 2631, 3585, 2688, 3527, 2688, 3457, 1, 2688, 2304, 1, 2686, 2281, 3, 0, 2764, 1728, 2, 2764, 1622, 2679, 1536, 2572, 1536, 2, 2466, 1536, 2381, 1622, 2381, 1728, 2, 2381, 1834, 2466, 1920, 2572, 1920, 2, 2679, 1920, 2764, 1834, 2764, 1728, 3, 0, 4608, 2560, 2, 4608, 1429, 3691, 512, 2560, 512, 2, 1429, 512, 512, 1429, 512, 2560, 2, 512, 3691, 1429, 4608, 2560, 4608, 2, 3691, 4608, 4608, 3691, 4608, 2560, 3, 0, 768, 2560, 2, 768, 1570, 1570, 768, 2560, 768, 2, 3550, 768, 4352, 1570, 4352, 2560, 2, 4352, 3550, 3550, 4352, 2560, 4352, 2, 1570, 4352, 768, 3550, 768, 2560, 3],
    destructive: &[],
};

static INK_STROKE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 769, 757, 2, 775, 686, 837, 634, 907, 641, 1, 1686, 710, 2, 2237, 763, 2765, 825, 3198, 897, 2, 3624, 967, 3976, 1048, 4163, 1143, 2, 4211, 1167, 4258, 1197, 4293, 1235, 2, 4330, 1275, 4363, 1336, 4349, 1411, 2, 4336, 1479, 4290, 1526, 4249, 1558, 2, 4205, 1590, 4150, 1618, 4086, 1644, 2, 3833, 1744, 3346, 1842, 2570, 1939, 2, 2020, 2008, 1689, 2075, 1518, 2135, 2, 1517, 2136, 1515, 2137, 1513, 2137, 2, 1535, 2145, 1561, 2153, 1591, 2162, 2, 1678, 2186, 1788, 2210, 1916, 2233, 2, 2173, 2278, 2494, 2316, 2835, 2345, 2, 3092, 2367, 3367, 2402, 3601, 2447, 2, 3717, 2469, 3826, 2493, 3917, 2521, 2, 4006, 2547, 4089, 2579, 4149, 2618, 2, 4178, 2638, 4213, 2666, 4235, 2707, 2, 4261, 2755, 4266, 2813, 4241, 2868, 2, 4219, 2915, 4181, 2946, 4148, 2968, 2, 4113, 2991, 4070, 3010, 4022, 3028, 2, 3833, 3098, 3488, 3164, 2940, 3226, 2, 2395, 3289, 2058, 3369, 1868, 3451, 2, 1772, 3493, 1726, 3530, 1706, 3555, 2, 1690, 3574, 1692, 3583, 1694, 3590, 2, 1699, 3607, 1715, 3636, 1760, 3678, 2, 1804, 3717, 1864, 3759, 1938, 3801, 2, 2087, 3885, 2276, 3962, 2457, 4021, 1, 3133, 4230, 2, 3200, 4250, 3238, 4322, 3217, 4390, 2, 3196, 4457, 3125, 4495, 3057, 4474, 1, 2379, 4265, 2, 2188, 4202, 1981, 4119, 1812, 4024, 2, 1728, 3976, 1650, 3924, 1587, 3866, 2, 1526, 3810, 1470, 3741, 1447, 3657, 2, 1422, 3566, 1443, 3474, 1506, 3396, 2, 1563, 3323, 1653, 3265, 1766, 3216, 2, 1993, 3118, 2360, 3035, 2911, 2972, 2, 3447, 2911, 3762, 2849, 3922, 2792, 2, 3900, 2784, 3874, 2775, 3844, 2766, 2, 3764, 2742, 3665, 2719, 3553, 2698, 2, 3330, 2656, 3064, 2622, 2813, 2601, 2, 2468, 2571, 2138, 2532, 1872, 2485, 2, 1739, 2461, 1619, 2436, 1521, 2408, 2, 1426, 2381, 1339, 2349, 1278, 2308, 2, 1248, 2287, 1211, 2256, 1190, 2209, 2, 1166, 2153, 1172, 2094, 1202, 2045, 2, 1227, 2003, 1266, 1974, 1300, 1953, 2, 1337, 1932, 1382, 1912, 1432, 1894, 2, 1632, 1823, 1988, 1754, 2538, 1685, 2, 3317, 1587, 3773, 1492, 3991, 1406, 2, 4018, 1395, 4040, 1385, 4057, 1376, 2, 4054, 1374, 4051, 1373, 4048, 1371, 2, 3901, 1297, 3587, 1220, 3156, 1149, 2, 2731, 1079, 2210, 1017, 1662, 965, 1, 885, 895, 2, 814, 889, 762, 827, 769, 757, 3],
    destructive: &[],
};

static INK_STROKE_24: Outline = Outline {
    grid: 24,
    ink: &[0, 833, 750, 2, 843, 645, 936, 567, 1042, 577, 1, 2001, 666, 2, 2680, 734, 3330, 815, 3864, 907, 2, 4388, 997, 4827, 1102, 5064, 1227, 2, 5125, 1259, 5187, 1299, 5233, 1353, 2, 5282, 1409, 5326, 1494, 5308, 1598, 2, 5291, 1693, 5229, 1760, 5174, 1803, 2, 5118, 1847, 5046, 1885, 4965, 1918, 2, 4649, 2049, 4045, 2175, 3089, 2301, 2, 2480, 2380, 2092, 2458, 1871, 2528, 2, 1877, 2530, 1884, 2532, 1891, 2534, 2, 1996, 2565, 2130, 2596, 2287, 2625, 2, 2601, 2682, 2996, 2731, 3414, 2769, 2, 3732, 2797, 4072, 2842, 4361, 2900, 2, 4505, 2928, 4640, 2960, 4755, 2996, 2, 4865, 3030, 4972, 3072, 5050, 3126, 2, 5088, 3153, 5135, 3193, 5166, 3251, 2, 5201, 3319, 5208, 3400, 5173, 3477, 2, 5144, 3543, 5092, 3588, 5048, 3617, 2, 5002, 3649, 4946, 3675, 4886, 3699, 2, 4649, 3790, 4219, 3876, 3545, 3956, 2, 2875, 4036, 2466, 4138, 2237, 4242, 2, 2122, 4294, 2070, 4339, 2050, 4366, 2, 2037, 4382, 2039, 4387, 2040, 4390, 1, 2040, 4392, 2, 2044, 4407, 2061, 4441, 2114, 4492, 2, 2165, 4540, 2237, 4592, 2327, 4646, 2, 2507, 4752, 2737, 4850, 2958, 4925, 1, 3789, 5193, 2, 3890, 5226, 3946, 5334, 3913, 5435, 2, 3881, 5536, 3772, 5591, 3672, 5559, 1, 2836, 5289, 2, 2599, 5208, 2342, 5101, 2132, 4976, 2, 2027, 4914, 1928, 4845, 1849, 4769, 2, 1771, 4695, 1698, 4601, 1669, 4488, 2, 1637, 4364, 1663, 4240, 1745, 4133, 2, 1820, 4034, 1936, 3957, 2078, 3892, 2, 2363, 3763, 2820, 3656, 3499, 3575, 2, 4085, 3505, 4453, 3434, 4663, 3369, 2, 4655, 3367, 4648, 3365, 4641, 3362, 2, 4543, 3332, 4423, 3303, 4286, 3276, 2, 4013, 3222, 3688, 3179, 3380, 3151, 2, 2955, 3113, 2547, 3063, 2218, 3002, 2, 2053, 2972, 1905, 2939, 1782, 2902, 2, 1664, 2867, 1551, 2824, 1472, 2768, 2, 1432, 2740, 1382, 2695, 1354, 2629, 2, 1320, 2551, 1329, 2468, 1369, 2398, 2, 1403, 2339, 1456, 2299, 1501, 2270, 2, 1549, 2241, 1607, 2215, 1670, 2191, 2, 1920, 2098, 2363, 2008, 3039, 1920, 2, 3999, 1794, 4555, 1672, 4818, 1563, 2, 4830, 1559, 4841, 1554, 4850, 1549, 2, 4663, 1462, 4298, 1371, 3799, 1285, 2, 3277, 1195, 2637, 1115, 1963, 1049, 1, 1006, 959, 2, 901, 949, 823, 856, 833, 750, 3],
    destructive: &[],
};

static KEYBOARD_16: Outline = Outline {
    grid: 16,
    ink: &[0, 768, 2688, 2, 768, 2617, 825, 2560, 896, 2560, 1, 3200, 2560, 2, 3271, 2560, 3328, 2617, 3328, 2688, 2, 3328, 2759, 3271, 2816, 3200, 2816, 1, 896, 2816, 2, 825, 2816, 768, 2759, 768, 2688, 3, 0, 832, 1792, 2, 938, 1792, 1024, 1706, 1024, 1600, 2, 1024, 1494, 938, 1408, 832, 1408, 2, 726, 1408, 640, 1494, 640, 1600, 2, 640, 1706, 726, 1792, 832, 1792, 3, 0, 2560, 1600, 2, 2560, 1706, 2474, 1792, 2368, 1792, 2, 2262, 1792, 2176, 1706, 2176, 1600, 2, 2176, 1494, 2262, 1408, 2368, 1408, 2, 2474, 1408, 2560, 1494, 2560, 1600, 3, 0, 1600, 1792, 2, 1706, 1792, 1792, 1706, 1792, 1600, 2, 1792, 1494, 1706, 1408, 1600, 1408, 2, 1494, 1408, 1408, 1494, 1408, 1600, 2, 1408, 1706, 1494, 1792, 1600, 1792, 3, 0, 3328, 1600, 2, 3328, 1706, 3242, 1792, 3136, 1792, 2, 3030, 1792, 2944, 1706, 2944, 1600, 2, 2944, 1494, 3030, 1408, 3136, 1408, 2, 3242, 1408, 3328, 1494, 3328, 1600, 3, 0, 1344, 2304, 2, 1450, 2304, 1536, 2218, 1536, 2112, 2, 1536, 2006, 1450, 1920, 1344, 1920, 2, 1238, 1920, 1152, 2006, 1152, 2112, 2, 1152, 2218, 1238, 2304, 1344, 2304, 3, 0, 2304, 2112, 2, 2304, 2218, 2218, 2304, 2112, 2304, 2, 2006, 2304, 1920, 2218, 1920, 2112, 2, 1920, 2006, 2006, 1920, 2112, 1920, 2, 2218, 1920, 2304, 2006, 2304, 2112, 3, 0, 2880, 2304, 2, 2986, 2304, 3072, 2218, 3072, 2112, 2, 3072, 2006, 2986, 1920, 2880, 1920, 2, 2774, 1920, 2688, 2006, 2688, 2112, 2, 2688, 2218, 2774, 2304, 2880, 2304, 3, 0, 256, 1216, 2, 256, 969, 457, 768, 704, 768, 1, 3392, 768, 2, 3639, 768, 3840, 969, 3840, 1216, 1, 3840, 2880, 2, 3840, 3127, 3639, 3328, 3392, 3328, 1, 704, 3328, 2, 457, 3328, 256, 3127, 256, 2880, 1, 256, 1216, 3, 0, 704, 1024, 2, 598, 1024, 512, 1110, 512, 1216, 1, 512, 2880, 2, 512, 2986, 598, 3072, 704, 3072, 1, 3392, 3072, 2, 3498, 3072, 3584, 2986, 3584, 2880, 1, 3584, 1216, 2, 3584, 1110, 3498, 1024, 3392, 1024, 1, 704, 1024, 3],
    destructive: &[],
};

static KEYBOARD_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1280, 3200, 2, 1280, 3129, 1337, 3072, 1408, 3072, 1, 3712, 3072, 2, 3783, 3072, 3840, 3129, 3840, 3200, 2, 3840, 3271, 3783, 3328, 3712, 3328, 1, 1408, 3328, 2, 1337, 3328, 1280, 3271, 1280, 3200, 3, 0, 2945, 2049, 2, 3051, 2049, 3137, 1963, 3137, 1857, 2, 3137, 1750, 3051, 1664, 2945, 1664, 2, 2838, 1664, 2752, 1750, 2752, 1857, 2, 2752, 1963, 2838, 2049, 2945, 2049, 3, 0, 3905, 1857, 2, 3905, 1963, 3819, 2049, 3713, 2049, 2, 3606, 2049, 3520, 1963, 3520, 1857, 2, 3520, 1750, 3606, 1664, 3713, 1664, 2, 3819, 1664, 3905, 1750, 3905, 1857, 3, 0, 1409, 2049, 2, 1515, 2049, 1601, 1963, 1601, 1857, 2, 1601, 1750, 1515, 1664, 1409, 1664, 2, 1302, 1664, 1216, 1750, 1216, 1857, 2, 1216, 1963, 1302, 2049, 1409, 2049, 3, 0, 1984, 2497, 2, 1984, 2603, 1898, 2689, 1791, 2689, 2, 1685, 2689, 1599, 2603, 1599, 2497, 2, 1599, 2390, 1685, 2304, 1791, 2304, 2, 1898, 2304, 1984, 2390, 1984, 2497, 3, 0, 2561, 2689, 2, 2667, 2689, 2753, 2603, 2753, 2497, 2, 2753, 2390, 2667, 2304, 2561, 2304, 2, 2454, 2304, 2368, 2390, 2368, 2497, 2, 2368, 2603, 2454, 2689, 2561, 2689, 3, 0, 3522, 2497, 2, 3522, 2603, 3436, 2689, 3330, 2689, 2, 3223, 2689, 3137, 2603, 3137, 2497, 2, 3137, 2390, 3223, 2304, 3330, 2304, 2, 3436, 2304, 3522, 2390, 3522, 2497, 3, 0, 2177, 2049, 2, 2283, 2049, 2369, 1963, 2369, 1857, 2, 2369, 1750, 2283, 1664, 2177, 1664, 2, 2070, 1664, 1984, 1750, 1984, 1857, 2, 1984, 1963, 2070, 2049, 2177, 2049, 3, 0, 512, 1408, 2, 512, 1196, 684, 1024, 896, 1024, 1, 4224, 1024, 2, 4436, 1024, 4608, 1196, 4608, 1408, 1, 4608, 3456, 2, 4608, 3668, 4436, 3840, 4224, 3840, 1, 896, 3840, 2, 684, 3840, 512, 3668, 512, 3456, 1, 512, 1408, 3, 0, 896, 1280, 2, 825, 1280, 768, 1337, 768, 1408, 1, 768, 3456, 2, 768, 3527, 825, 3584, 896, 3584, 1, 4224, 3584, 2, 4295, 3584, 4352, 3527, 4352, 3456, 1, 4352, 1408, 2, 4352, 1337, 4295, 1280, 4224, 1280, 1, 896, 1280, 3],
    destructive: &[],
};

static KEYBOARD_TAB_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2395, 1061, 2, 2345, 1012, 2263, 1012, 2213, 1061, 2, 2164, 1111, 2164, 1193, 2213, 1243, 1, 3403, 2432, 1, 896, 2432, 2, 825, 2432, 768, 2489, 768, 2560, 2, 768, 2631, 825, 2688, 896, 2688, 1, 3403, 2688, 1, 2213, 3877, 2, 2164, 3927, 2164, 4009, 2213, 4059, 2, 2263, 4108, 2345, 4108, 2395, 4059, 1, 3803, 2651, 2, 3852, 2601, 3852, 2519, 3803, 2469, 1, 2395, 1061, 3, 0, 4352, 1152, 2, 4352, 1081, 4295, 1024, 4224, 1024, 2, 4153, 1024, 4096, 1081, 4096, 1152, 1, 4096, 3968, 2, 4096, 4039, 4153, 4096, 4224, 4096, 2, 4295, 4096, 4352, 4039, 4352, 3968, 1, 4352, 1152, 3],
    destructive: &[],
};

static LAYER_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2689, 798, 2, 2609, 751, 2510, 751, 2430, 798, 1, 892, 1699, 2, 723, 1798, 723, 2042, 893, 2141, 1, 2431, 3037, 2, 2511, 3084, 2609, 3084, 2689, 3037, 1, 4227, 2141, 2, 4396, 2042, 4396, 1798, 4227, 1699, 1, 2689, 798, 3, 0, 2430, 1095, 2, 2510, 1048, 2609, 1048, 2689, 1095, 1, 4098, 1920, 1, 2689, 2741, 2, 2609, 2788, 2511, 2788, 2431, 2741, 1, 1021, 1920, 1, 2430, 1095, 3, 0, 786, 2470, 1, 2434, 3398, 2, 2512, 3442, 2607, 3442, 2685, 3398, 1, 4333, 2470, 2, 4381, 2583, 4346, 2724, 4227, 2793, 1, 2689, 3690, 2, 2609, 3736, 2511, 3736, 2431, 3690, 1, 893, 2793, 2, 774, 2724, 738, 2583, 786, 2470, 3, 0, 786, 3098, 1, 2434, 4026, 2, 2512, 4070, 2607, 4070, 2685, 4026, 1, 4333, 3098, 2, 4381, 3211, 4346, 3352, 4227, 3421, 1, 2689, 4318, 2, 2609, 4364, 2511, 4364, 2431, 4318, 1, 893, 3421, 2, 774, 3352, 738, 3211, 786, 3098, 3],
    destructive: &[],
};

static LIGHTBULB_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1152, 1664, 2, 1152, 1169, 1553, 768, 2048, 768, 2, 2543, 768, 2944, 1169, 2944, 1664, 2, 2944, 1914, 2842, 2140, 2676, 2303, 2, 2627, 2351, 2583, 2415, 2562, 2491, 1, 2474, 2816, 1, 1622, 2816, 1, 1534, 2491, 2, 1513, 2415, 1469, 2351, 1420, 2303, 2, 1254, 2140, 1152, 1914, 1152, 1664, 3, 0, 1692, 3072, 1, 2404, 3072, 1, 2360, 3234, 2, 2345, 3289, 2294, 3328, 2236, 3328, 1, 1860, 3328, 2, 1802, 3328, 1751, 3289, 1736, 3234, 1, 1692, 3072, 3, 0, 2048, 512, 2, 1412, 512, 896, 1028, 896, 1664, 2, 896, 1986, 1028, 2277, 1240, 2485, 2, 1265, 2510, 1280, 2535, 1287, 2559, 1, 1489, 3301, 2, 1535, 3468, 1686, 3584, 1860, 3584, 1, 2236, 3584, 2, 2410, 3584, 2561, 3468, 2607, 3301, 1, 2809, 2559, 2, 2816, 2535, 2831, 2510, 2856, 2485, 2, 3068, 2277, 3200, 1986, 3200, 1664, 2, 3200, 1028, 2684, 512, 2048, 512, 3],
    destructive: &[],
};

static LIGHTBULB_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2560, 512, 2, 3408, 512, 4096, 1177, 4096, 1997, 2, 4096, 2426, 3905, 2820, 3532, 3173, 2, 3515, 3188, 3503, 3207, 3495, 3227, 1, 3488, 3248, 1, 3248, 4251, 2, 3201, 4448, 3027, 4591, 2821, 4607, 1, 2784, 4608, 1, 2336, 4608, 2, 2126, 4608, 1943, 4476, 1881, 4285, 1, 1872, 4251, 1, 1632, 3248, 2, 1625, 3220, 1610, 3193, 1589, 3173, 2, 1233, 2837, 1043, 2464, 1025, 2058, 1, 1024, 1997, 1, 1025, 1948, 2, 1052, 1150, 1729, 512, 2560, 512, 3, 0, 3084, 3840, 1, 2036, 3840, 1, 2118, 4182, 1, 2125, 4206, 2, 2150, 4283, 2221, 4340, 2307, 4350, 1, 2336, 4352, 1, 2775, 4352, 1, 2802, 4351, 2, 2889, 4345, 2963, 4291, 2991, 4217, 1, 2999, 4191, 1, 3084, 3840, 3, 0, 2560, 768, 2, 1886, 768, 1334, 1268, 1284, 1898, 1, 1281, 1952, 1, 1280, 1991, 1, 1281, 2047, 2, 1295, 2381, 1453, 2693, 1764, 2987, 2, 1812, 3032, 1849, 3089, 1870, 3151, 1, 1881, 3189, 1, 1975, 3584, 1, 3145, 3584, 1, 3244, 3171, 1, 3257, 3132, 2, 3279, 3077, 3313, 3028, 3356, 2987, 2, 3682, 2679, 3840, 2350, 3840, 1997, 2, 3840, 1320, 3269, 768, 2560, 768, 3],
    destructive: &[],
};

static LINK_16: Outline = Outline {
    grid: 16,
    ink: &[0, 2432, 1024, 1, 2688, 1024, 2, 3183, 1024, 3584, 1425, 3584, 1920, 2, 3584, 2398, 3209, 2789, 2738, 2815, 1, 2689, 2816, 1, 2433, 2817, 2, 2362, 2818, 2304, 2760, 2304, 2690, 2, 2304, 2627, 2349, 2574, 2408, 2563, 1, 2431, 2561, 1, 2688, 2560, 2, 3041, 2560, 3328, 2273, 3328, 1920, 2, 3328, 1581, 3064, 1303, 2730, 1281, 1, 2688, 1280, 1, 2432, 1280, 2, 2361, 1280, 2304, 1223, 2304, 1152, 2, 2304, 1089, 2349, 1037, 2409, 1026, 1, 2432, 1024, 1, 2688, 1024, 1, 2432, 1024, 3, 0, 1408, 1024, 1, 1664, 1024, 2, 1735, 1024, 1792, 1081, 1792, 1152, 2, 1792, 1215, 1747, 1267, 1687, 1278, 1, 1664, 1280, 1, 1408, 1280, 2, 1055, 1280, 768, 1567, 768, 1920, 2, 768, 2259, 1032, 2537, 1366, 2559, 1, 1408, 2560, 1, 1664, 2560, 2, 1735, 2560, 1792, 2617, 1792, 2688, 2, 1792, 2751, 1747, 2803, 1687, 2814, 1, 1664, 2816, 1, 1408, 2816, 2, 913, 2816, 512, 2415, 512, 1920, 2, 512, 1442, 887, 1051, 1359, 1025, 1, 1408, 1024, 1, 1664, 1024, 1, 1408, 1024, 3, 0, 1408, 1792, 1, 2688, 1793, 2, 2759, 1793, 2816, 1850, 2816, 1921, 2, 2816, 1983, 2771, 2036, 2711, 2047, 1, 2688, 2049, 1, 1408, 2048, 2, 1337, 2048, 1280, 1991, 1280, 1920, 2, 1280, 1857, 1325, 1805, 1385, 1794, 1, 1408, 1792, 3],
    destructive: &[],
};

static LINK_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2048, 1536, 2, 2119, 1536, 2176, 1593, 2176, 1664, 2, 2176, 1727, 2131, 1779, 2071, 1790, 1, 2048, 1792, 1, 1536, 1792, 2, 1112, 1792, 768, 2136, 768, 2560, 2, 768, 2967, 1085, 3300, 1486, 3326, 1, 1536, 3328, 1, 2048, 3328, 2, 2119, 3328, 2176, 3385, 2176, 3456, 2, 2176, 3519, 2131, 3571, 2071, 3582, 1, 2048, 3584, 1, 1536, 3584, 2, 970, 3584, 512, 3126, 512, 2560, 2, 512, 2013, 940, 1567, 1480, 1538, 1, 1536, 1536, 1, 2048, 1536, 3, 0, 3584, 1536, 2, 4150, 1536, 4608, 1994, 4608, 2560, 2, 4608, 3107, 4180, 3553, 3640, 3582, 1, 3584, 3584, 1, 3072, 3584, 2, 3001, 3584, 2944, 3527, 2944, 3456, 2, 2944, 3393, 2989, 3341, 3049, 3330, 1, 3072, 3328, 1, 3584, 3328, 2, 4008, 3328, 4352, 2984, 4352, 2560, 2, 4352, 2153, 4035, 1820, 3635, 1794, 1, 3584, 1792, 1, 3072, 1792, 2, 3001, 1792, 2944, 1735, 2944, 1664, 2, 2944, 1601, 2989, 1549, 3049, 1538, 1, 3072, 1536, 1, 3584, 1536, 3, 0, 1536, 2432, 1, 3584, 2432, 2, 3655, 2432, 3712, 2489, 3712, 2560, 2, 3712, 2623, 3667, 2675, 3607, 2686, 1, 3584, 2688, 1, 1536, 2688, 2, 1465, 2688, 1408, 2631, 1408, 2560, 2, 1408, 2497, 1453, 2445, 1513, 2434, 1, 1536, 2432, 1, 3584, 2432, 1, 1536, 2432, 3],
    destructive: &[],
};

static LOCK_CLOSED_16: Outline = Outline {
    grid: 16,
    ink: &[0, 2048, 256, 2, 2472, 256, 2816, 600, 2816, 1024, 1, 2816, 1536, 2, 3099, 1536, 3328, 1765, 3328, 2048, 1, 3328, 3328, 2, 3328, 3611, 3099, 3840, 2816, 3840, 1, 1280, 3840, 2, 997, 3840, 768, 3611, 768, 3328, 1, 768, 2048, 2, 768, 1765, 997, 1536, 1280, 1536, 1, 1280, 1024, 2, 1280, 600, 1624, 256, 2048, 256, 3, 0, 1280, 1792, 2, 1139, 1792, 1024, 1907, 1024, 2048, 1, 1024, 3328, 2, 1024, 3469, 1139, 3584, 1280, 3584, 1, 2816, 3584, 2, 2957, 3584, 3072, 3469, 3072, 3328, 1, 3072, 2048, 2, 3072, 1907, 2957, 1792, 2816, 1792, 1, 1280, 1792, 3, 0, 2048, 2432, 2, 2189, 2432, 2304, 2547, 2304, 2688, 2, 2304, 2829, 2189, 2944, 2048, 2944, 2, 1907, 2944, 1792, 2829, 1792, 2688, 2, 1792, 2547, 1907, 2432, 2048, 2432, 3, 0, 2048, 512, 2, 1765, 512, 1536, 741, 1536, 1024, 1, 1536, 1536, 1, 2560, 1536, 1, 2560, 1024, 2, 2560, 741, 2331, 512, 2048, 512, 3],
    destructive: &[],
};

static LOCK_CLOSED_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2560, 256, 2, 3126, 256, 3584, 714, 3584, 1280, 1, 3584, 1805, 2, 3876, 1864, 4096, 2122, 4096, 2432, 1, 4096, 3968, 2, 4096, 4321, 3809, 4608, 3456, 4608, 1, 1664, 4608, 2, 1311, 4608, 1024, 4321, 1024, 3968, 1, 1024, 2432, 2, 1024, 2122, 1244, 1864, 1536, 1805, 1, 1536, 1280, 2, 1536, 714, 1994, 256, 2560, 256, 3, 0, 1664, 2048, 2, 1452, 2048, 1280, 2220, 1280, 2432, 1, 1280, 3968, 2, 1280, 4180, 1452, 4352, 1664, 4352, 1, 3456, 4352, 2, 3668, 4352, 3840, 4180, 3840, 3968, 1, 3840, 2432, 2, 3840, 2220, 3668, 2048, 3456, 2048, 1, 1664, 2048, 3, 0, 2560, 2944, 2, 2701, 2944, 2816, 3059, 2816, 3200, 2, 2816, 3341, 2701, 3456, 2560, 3456, 2, 2419, 3456, 2304, 3341, 2304, 3200, 2, 2304, 3059, 2419, 2944, 2560, 2944, 3, 0, 2560, 512, 2, 2136, 512, 1792, 856, 1792, 1280, 1, 1792, 1792, 1, 3328, 1792, 1, 3328, 1280, 2, 3328, 856, 2984, 512, 2560, 512, 3],
    destructive: &[],
};

static LOCK_OPEN_16: Outline = Outline {
    grid: 16,
    ink: &[0, 3072, 256, 2, 3496, 256, 3840, 600, 3840, 1024, 1, 3840, 1152, 2, 3840, 1223, 3783, 1280, 3712, 1280, 2, 3641, 1280, 3584, 1223, 3584, 1152, 1, 3584, 1024, 2, 3584, 741, 3355, 512, 3072, 512, 2, 2789, 512, 2560, 741, 2560, 1024, 1, 2560, 1536, 1, 2816, 1536, 2, 3099, 1536, 3328, 1765, 3328, 2048, 1, 3328, 3328, 2, 3328, 3611, 3099, 3840, 2816, 3840, 1, 1280, 3840, 2, 997, 3840, 768, 3611, 768, 3328, 1, 768, 2048, 2, 768, 1765, 997, 1536, 1280, 1536, 1, 2304, 1536, 1, 2304, 1024, 2, 2304, 600, 2648, 256, 3072, 256, 3, 0, 1280, 1792, 2, 1139, 1792, 1024, 1907, 1024, 2048, 1, 1024, 3328, 2, 1024, 3469, 1139, 3584, 1280, 3584, 1, 2816, 3584, 2, 2957, 3584, 3072, 3469, 3072, 3328, 1, 3072, 2048, 2, 3072, 1907, 2957, 1792, 2816, 1792, 1, 1280, 1792, 3, 0, 2048, 2432, 2, 2189, 2432, 2304, 2547, 2304, 2688, 2, 2304, 2829, 2189, 2944, 2048, 2944, 2, 1907, 2944, 1792, 2829, 1792, 2688, 2, 1792, 2547, 1907, 2432, 2048, 2432, 3],
    destructive: &[],
};

static LOCK_OPEN_20: Outline = Outline {
    grid: 20,
    ink: &[0, 3840, 256, 2, 4406, 256, 4864, 714, 4864, 1280, 1, 4864, 1408, 2, 4864, 1479, 4807, 1536, 4736, 1536, 2, 4665, 1536, 4608, 1479, 4608, 1408, 1, 4608, 1280, 2, 4608, 856, 4264, 512, 3840, 512, 2, 3416, 512, 3072, 856, 3072, 1280, 1, 3072, 1792, 1, 3456, 1792, 2, 3809, 1792, 4096, 2079, 4096, 2432, 1, 4096, 3968, 2, 4096, 4321, 3809, 4608, 3456, 4608, 1, 1664, 4608, 2, 1311, 4608, 1024, 4321, 1024, 3968, 1, 1024, 2432, 2, 1024, 2079, 1311, 1792, 1664, 1792, 1, 2816, 1792, 1, 2816, 1280, 2, 2816, 714, 3274, 256, 3840, 256, 3, 0, 1664, 2048, 2, 1452, 2048, 1280, 2220, 1280, 2432, 1, 1280, 3968, 2, 1280, 4180, 1452, 4352, 1664, 4352, 1, 3456, 4352, 2, 3668, 4352, 3840, 4180, 3840, 3968, 1, 3840, 2432, 2, 3840, 2220, 3668, 2048, 3456, 2048, 1, 1664, 2048, 3, 0, 2560, 2944, 2, 2701, 2944, 2816, 3059, 2816, 3200, 2, 2816, 3341, 2701, 3456, 2560, 3456, 2, 2419, 3456, 2304, 3341, 2304, 3200, 2, 2304, 3059, 2419, 2944, 2560, 2944, 3],
    destructive: &[],
};

static MERGE_16: Outline = Outline {
    grid: 16,
    ink: &[0, 2945, 1920, 2, 2945, 1920, 2944, 1920, 2944, 1920, 1, 2529, 1920, 2, 2342, 1920, 2165, 1838, 2043, 1697, 1, 1658, 1247, 2, 1537, 1106, 1359, 1024, 1173, 1024, 1, 640, 1024, 2, 569, 1024, 512, 1081, 512, 1152, 2, 512, 1223, 569, 1280, 640, 1280, 1, 1173, 1280, 2, 1285, 1280, 1391, 1329, 1464, 1414, 1, 1849, 1863, 2, 1912, 1937, 1986, 1999, 2068, 2048, 2, 1986, 2097, 1912, 2159, 1849, 2233, 1, 1464, 2682, 2, 1391, 2767, 1285, 2816, 1173, 2816, 1, 640, 2816, 2, 569, 2816, 512, 2873, 512, 2944, 2, 512, 3015, 569, 3072, 640, 3072, 1, 1173, 3072, 2, 1359, 3072, 1537, 2990, 1658, 2849, 1, 2043, 2399, 2, 2165, 2258, 2342, 2176, 2529, 2176, 1, 3178, 2176, 1, 2591, 2861, 2, 2545, 2914, 2551, 2995, 2605, 3041, 2, 2658, 3087, 2739, 3081, 2785, 3027, 1, 3553, 2131, 2, 3594, 2083, 3594, 2013, 3553, 1965, 1, 2785, 1069, 2, 2739, 1015, 2658, 1009, 2605, 1055, 2, 2551, 1101, 2545, 1182, 2591, 1235, 1, 3178, 1920, 1, 2945, 1920, 3],
    destructive: &[],
};

static MERGE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 768, 1408, 2, 768, 1337, 825, 1280, 896, 1280, 1, 1319, 1280, 2, 1575, 1280, 1819, 1389, 1989, 1581, 1, 2555, 2217, 2, 2676, 2354, 2850, 2432, 3033, 2432, 1, 4171, 2432, 1, 3237, 1499, 2, 3188, 1449, 3188, 1367, 3237, 1317, 2, 3287, 1268, 3369, 1268, 3419, 1317, 1, 4571, 2469, 2, 4620, 2519, 4620, 2601, 4571, 2651, 1, 3419, 3803, 2, 3369, 3852, 3287, 3852, 3237, 3803, 2, 3188, 3753, 3188, 3671, 3237, 3621, 1, 4171, 2688, 1, 3033, 2688, 2, 2850, 2688, 2676, 2766, 2555, 2903, 1, 1989, 3539, 2, 1819, 3731, 1575, 3840, 1319, 3840, 1, 896, 3840, 2, 825, 3840, 768, 3783, 768, 3712, 2, 768, 3641, 825, 3584, 896, 3584, 1, 1319, 3584, 2, 1502, 3584, 1676, 3506, 1797, 3369, 1, 2363, 2733, 2, 2424, 2664, 2494, 2606, 2571, 2560, 2, 2494, 2514, 2424, 2456, 2363, 2387, 1, 1797, 1751, 2, 1676, 1614, 1502, 1536, 1319, 1536, 1, 896, 1536, 2, 825, 1536, 768, 1479, 768, 1408, 3],
    destructive: &[],
};

static MERGE_24: Outline = Outline {
    grid: 24,
    ink: &[0, 768, 1728, 2, 768, 1622, 854, 1536, 960, 1536, 1, 1794, 1536, 2, 2048, 1536, 2293, 1637, 2473, 1817, 1, 3228, 2572, 2, 3384, 2728, 3595, 2816, 3816, 2816, 1, 4976, 2816, 1, 4024, 1864, 2, 3949, 1789, 3949, 1667, 4024, 1592, 2, 4099, 1517, 4221, 1517, 4296, 1592, 1, 5575, 2872, 2, 5650, 2947, 5650, 3069, 5575, 3144, 1, 4296, 4424, 2, 4221, 4499, 4099, 4499, 4024, 4424, 2, 3949, 4349, 3949, 4227, 4024, 4152, 1, 4976, 3200, 1, 3832, 3200, 2, 3604, 3200, 3385, 3294, 3228, 3459, 1, 2542, 4181, 2, 2361, 4372, 2109, 4480, 1846, 4480, 1, 960, 4480, 2, 854, 4480, 768, 4394, 768, 4288, 2, 768, 4182, 854, 4096, 960, 4096, 1, 1846, 4096, 2, 2004, 4096, 2155, 4031, 2264, 3917, 1, 2950, 3194, 2, 3016, 3125, 3089, 3064, 3168, 3013, 2, 3092, 2965, 3021, 2908, 2956, 2844, 1, 2201, 2089, 2, 2093, 1981, 1947, 1920, 1794, 1920, 1, 960, 1920, 2, 854, 1920, 768, 1834, 768, 1728, 3],
    destructive: &[],
};

static MORE_HORIZONTAL_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1280, 2048, 2, 1280, 2189, 1165, 2304, 1024, 2304, 2, 883, 2304, 768, 2189, 768, 2048, 2, 768, 1907, 883, 1792, 1024, 1792, 2, 1165, 1792, 1280, 1907, 1280, 2048, 3, 0, 2304, 2048, 2, 2304, 2189, 2189, 2304, 2048, 2304, 2, 1907, 2304, 1792, 2189, 1792, 2048, 2, 1792, 1907, 1907, 1792, 2048, 1792, 2, 2189, 1792, 2304, 1907, 2304, 2048, 3, 0, 3072, 2304, 2, 3213, 2304, 3328, 2189, 3328, 2048, 2, 3328, 1907, 3213, 1792, 3072, 1792, 2, 2931, 1792, 2816, 1907, 2816, 2048, 2, 2816, 2189, 2931, 2304, 3072, 2304, 3],
    destructive: &[],
};

static MORE_HORIZONTAL_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1600, 2560, 2, 1600, 2737, 1457, 2880, 1280, 2880, 2, 1103, 2880, 960, 2737, 960, 2560, 2, 960, 2383, 1103, 2240, 1280, 2240, 2, 1457, 2240, 1600, 2383, 1600, 2560, 3, 0, 2880, 2560, 2, 2880, 2737, 2737, 2880, 2560, 2880, 2, 2383, 2880, 2240, 2737, 2240, 2560, 2, 2240, 2383, 2383, 2240, 2560, 2240, 2, 2737, 2240, 2880, 2383, 2880, 2560, 3, 0, 3840, 2880, 2, 4017, 2880, 4160, 2737, 4160, 2560, 2, 4160, 2383, 4017, 2240, 3840, 2240, 2, 3663, 2240, 3520, 2383, 3520, 2560, 2, 3520, 2737, 3663, 2880, 3840, 2880, 3],
    destructive: &[],
};

static NOTE_ADD_16: Outline = Outline {
    grid: 16,
    ink: &[0, 2560, 1408, 2, 2560, 2044, 2044, 2560, 1408, 2560, 2, 772, 2560, 256, 2044, 256, 1408, 2, 256, 772, 772, 256, 1408, 256, 2, 2044, 256, 2560, 772, 2560, 1408, 3, 0, 1536, 896, 2, 1536, 825, 1479, 768, 1408, 768, 2, 1337, 768, 1280, 825, 1280, 896, 1, 1280, 1280, 1, 896, 1280, 2, 825, 1280, 768, 1337, 768, 1408, 2, 768, 1479, 825, 1536, 896, 1536, 1, 1280, 1536, 1, 1280, 1920, 2, 1280, 1991, 1337, 2048, 1408, 2048, 2, 1479, 2048, 1536, 1991, 1536, 1920, 1, 1536, 1536, 1, 1920, 1536, 2, 1991, 1536, 2048, 1479, 2048, 1408, 2, 2048, 1337, 1991, 1280, 1920, 1280, 1, 1536, 1280, 1, 1536, 896, 3, 0, 3200, 1024, 1, 2763, 1024, 2, 2738, 935, 2704, 849, 2662, 768, 1, 3200, 768, 2, 3553, 768, 3840, 1055, 3840, 1408, 1, 3840, 2505, 2, 3840, 2607, 3800, 2705, 3728, 2777, 1, 2777, 3728, 2, 2705, 3800, 2607, 3840, 2505, 3840, 1, 1408, 3840, 2, 1055, 3840, 768, 3553, 768, 3200, 1, 768, 2662, 2, 849, 2704, 935, 2738, 1024, 2763, 1, 1024, 3200, 2, 1024, 3412, 1196, 3584, 1408, 3584, 1, 2304, 3584, 1, 2304, 3072, 2, 2304, 2648, 2648, 2304, 3072, 2304, 1, 3584, 2304, 1, 3584, 1408, 2, 3584, 1196, 3412, 1024, 3200, 1024, 3, 0, 2560, 3572, 2, 2573, 3565, 2585, 3557, 2596, 3547, 1, 3547, 2596, 2, 3557, 2585, 3565, 2573, 3572, 2560, 1, 3072, 2560, 2, 2789, 2560, 2560, 2789, 2560, 3072, 1, 2560, 3572, 3],
    destructive: &[],
};

static NOTE_ADD_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2560, 1408, 2, 2560, 2044, 2044, 2560, 1408, 2560, 2, 772, 2560, 256, 2044, 256, 1408, 2, 256, 772, 772, 256, 1408, 256, 2, 2044, 256, 2560, 772, 2560, 1408, 3, 0, 1536, 896, 2, 1536, 825, 1479, 768, 1408, 768, 2, 1337, 768, 1280, 825, 1280, 896, 1, 1280, 1280, 1, 896, 1280, 2, 825, 1280, 768, 1337, 768, 1408, 2, 768, 1479, 825, 1536, 896, 1536, 1, 1280, 1536, 1, 1280, 1920, 2, 1280, 1991, 1337, 2048, 1408, 2048, 2, 1479, 2048, 1536, 1991, 1536, 1920, 1, 1536, 1536, 1, 1920, 1536, 2, 1991, 1536, 2048, 1479, 2048, 1408, 2, 2048, 1337, 1991, 1280, 1920, 1280, 1, 1536, 1280, 1, 1536, 896, 3, 0, 3584, 1024, 1, 2763, 1024, 2, 2738, 935, 2704, 849, 2662, 768, 1, 3584, 768, 2, 3993, 768, 4327, 1088, 4351, 1491, 1, 4352, 1536, 1, 4352, 2657, 2, 4352, 2778, 4309, 2894, 4232, 2986, 1, 4202, 3019, 1, 3019, 4202, 2, 2934, 4287, 2821, 4339, 2702, 4350, 1, 2657, 4352, 1, 1536, 4352, 2, 1127, 4352, 793, 4032, 769, 3629, 1, 768, 3584, 1, 768, 2662, 2, 849, 2704, 935, 2738, 1024, 2763, 1, 1024, 3584, 2, 1024, 3854, 1233, 4075, 1498, 4095, 1, 1536, 4096, 1, 2560, 4096, 1, 2560, 3328, 2, 2560, 2919, 2880, 2585, 3283, 2561, 1, 3328, 2560, 1, 4096, 2560, 1, 4096, 1536, 2, 4096, 1266, 3887, 1045, 3622, 1025, 1, 3584, 1024, 3, 0, 4040, 2816, 1, 3328, 2816, 2, 3058, 2816, 2837, 3025, 2817, 3290, 1, 2816, 3328, 1, 2816, 4040, 1, 2838, 4021, 1, 4021, 2838, 2, 4028, 2831, 4034, 2824, 4040, 2816, 3],
    destructive: &[],
};

static NOTE_ADD_24: Outline = Outline {
    grid: 24,
    ink: &[0, 3072, 1664, 2, 3072, 886, 2442, 256, 1664, 256, 2, 886, 256, 256, 886, 256, 1664, 2, 256, 2442, 886, 3072, 1664, 3072, 2, 2442, 3072, 3072, 2442, 3072, 1664, 3, 0, 1792, 1792, 1, 1792, 2433, 2, 1792, 2504, 1735, 2561, 1664, 2561, 2, 1594, 2561, 1536, 2504, 1536, 2433, 1, 1536, 1792, 1, 895, 1792, 2, 824, 1792, 767, 1735, 767, 1664, 2, 767, 1593, 824, 1536, 895, 1536, 1, 1536, 1536, 1, 1536, 896, 2, 1536, 825, 1593, 768, 1664, 768, 2, 1735, 768, 1792, 825, 1792, 896, 1, 1792, 1536, 1, 2433, 1536, 2, 2503, 1536, 2561, 1593, 2561, 1664, 2, 2561, 1735, 2503, 1792, 2433, 1792, 1, 1792, 1792, 3, 0, 4544, 1152, 1, 3248, 1152, 2, 3204, 1015, 3142, 887, 3066, 768, 1, 4544, 768, 2, 5003, 768, 5376, 1140, 5376, 1600, 1, 5376, 3361, 2, 5376, 3514, 5315, 3660, 5207, 3768, 1, 3768, 5207, 2, 3660, 5315, 3514, 5376, 3361, 5376, 1, 1600, 5376, 2, 1140, 5376, 768, 5003, 768, 4544, 1, 768, 3066, 2, 887, 3142, 1015, 3204, 1152, 3248, 1, 1152, 4544, 2, 1152, 4791, 1353, 4992, 1600, 4992, 1, 3328, 4992, 1, 3328, 4160, 2, 3328, 3716, 3675, 3354, 4113, 3329, 1, 4160, 3328, 1, 4992, 3328, 1, 4992, 1600, 2, 4992, 1353, 4791, 1152, 4544, 1152, 3, 0, 4720, 3712, 1, 4160, 3712, 2, 3925, 3712, 3732, 3893, 3713, 4123, 1, 3712, 4160, 1, 3712, 4720, 1, 4720, 3712, 3],
    destructive: &[],
};

static OWN_BLACK_OUT_20: Outline = Outline {
    grid: 20,
    ink: &[0, 896, 1024, 1, 4224, 1024, 2, 4295, 1024, 4352, 1081, 4352, 1152, 2, 4352, 1223, 4295, 1280, 4224, 1280, 1, 896, 1280, 2, 825, 1280, 768, 1223, 768, 1152, 2, 768, 1081, 825, 1024, 896, 1024, 3, 0, 896, 3840, 1, 3200, 3840, 2, 3271, 3840, 3328, 3897, 3328, 3968, 2, 3328, 4039, 3271, 4096, 3200, 4096, 1, 896, 4096, 2, 825, 4096, 768, 4039, 768, 3968, 2, 768, 3897, 825, 3840, 896, 3840, 3],
    destructive: &[0, 896, 1920, 1, 4224, 1920, 2, 4365, 1920, 4480, 2035, 4480, 2176, 1, 4480, 2944, 2, 4480, 3085, 4365, 3200, 4224, 3200, 1, 896, 3200, 2, 755, 3200, 640, 3085, 640, 2944, 1, 640, 2176, 2, 640, 2035, 755, 1920, 896, 1920, 3],
};

static OWN_BLACK_OUT_24: Outline = Outline {
    grid: 24,
    ink: &[0, 1075, 1190, 1, 5069, 1190, 2, 5175, 1190, 5261, 1276, 5261, 1382, 2, 5261, 1488, 5175, 1574, 5069, 1574, 1, 1075, 1574, 2, 969, 1574, 883, 1488, 883, 1382, 2, 883, 1276, 969, 1190, 1075, 1190, 3, 0, 1075, 4570, 1, 3840, 4570, 2, 3946, 4570, 4032, 4656, 4032, 4762, 2, 4032, 4868, 3946, 4954, 3840, 4954, 1, 1075, 4954, 2, 969, 4954, 883, 4868, 883, 4762, 2, 883, 4656, 969, 4570, 1075, 4570, 3],
    destructive: &[0, 1075, 2304, 1, 5069, 2304, 2, 5238, 2304, 5376, 2442, 5376, 2611, 1, 5376, 3533, 2, 5376, 3702, 5238, 3840, 5069, 3840, 1, 1075, 3840, 2, 906, 3840, 768, 3702, 768, 3533, 1, 768, 2611, 2, 768, 2442, 906, 2304, 1075, 2304, 3],
};

static OWN_MARK_EVERY_PAGE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 896, 1536, 1, 896, 3968, 2, 896, 4039, 839, 4096, 768, 4096, 2, 697, 4096, 640, 4039, 640, 3968, 1, 640, 1536, 2, 640, 1465, 697, 1408, 768, 1408, 2, 839, 1408, 896, 1465, 896, 1536, 3, 0, 1280, 4608, 2, 927, 4608, 640, 4321, 640, 3968, 2, 640, 3897, 697, 3840, 768, 3840, 2, 839, 3840, 896, 3897, 896, 3968, 2, 896, 4180, 1068, 4352, 1280, 4352, 2, 1351, 4352, 1408, 4409, 1408, 4480, 2, 1408, 4551, 1351, 4608, 1280, 4608, 3, 0, 1280, 4352, 1, 2944, 4352, 2, 3015, 4352, 3072, 4409, 3072, 4480, 2, 3072, 4551, 3015, 4608, 2944, 4608, 1, 1280, 4608, 2, 1209, 4608, 1152, 4551, 1152, 4480, 2, 1152, 4409, 1209, 4352, 1280, 4352, 3, 0, 1792, 640, 1, 3968, 640, 2, 4180, 640, 4352, 812, 4352, 1024, 1, 4352, 3584, 2, 4352, 3796, 4180, 3968, 3968, 3968, 1, 1792, 3968, 2, 1580, 3968, 1408, 3796, 1408, 3584, 1, 1408, 1024, 2, 1408, 812, 1580, 640, 1792, 640, 3, 0, 1792, 896, 2, 1721, 896, 1664, 953, 1664, 1024, 1, 1664, 3584, 2, 1664, 3655, 1721, 3712, 1792, 3712, 1, 3968, 3712, 2, 4039, 3712, 4096, 3655, 4096, 3584, 1, 4096, 1024, 2, 4096, 953, 4039, 896, 3968, 896, 3, 0, 1769, 2430, 1, 3356, 1304, 2, 3414, 1263, 3494, 1276, 3535, 1334, 2, 3576, 1392, 3562, 1471, 3504, 1512, 1, 1917, 2639, 2, 1860, 2680, 1780, 2666, 1739, 2608, 2, 1698, 2551, 1711, 2471, 1769, 2430, 3, 0, 3534, 1332, 1, 4020, 1998, 2, 4062, 2055, 4049, 2135, 3992, 2177, 2, 3935, 2219, 3855, 2206, 3813, 2149, 1, 3327, 1484, 2, 3285, 1426, 3298, 1346, 3355, 1305, 2, 3412, 1263, 3492, 1275, 3534, 1332, 3, 0, 3991, 2178, 1, 2404, 3304, 2, 2346, 3345, 2266, 3332, 2225, 3274, 2, 2184, 3216, 2198, 3137, 2256, 3096, 1, 3843, 1969, 2, 3900, 1928, 3980, 1942, 4021, 2000, 2, 4062, 2057, 4049, 2137, 3991, 2178, 3, 0, 2226, 3276, 1, 1740, 2610, 2, 1698, 2553, 1711, 2473, 1768, 2431, 2, 1825, 2389, 1905, 2402, 1947, 2459, 1, 2433, 3124, 2, 2475, 3182, 2462, 3262, 2405, 3303, 2, 2348, 3345, 2268, 3333, 2226, 3276, 3],
    destructive: &[],
};

static OWN_REMOVE_AN_ATTACHED_FILE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1152, 1792, 1, 1152, 3328, 2, 1152, 3399, 1095, 3456, 1024, 3456, 2, 953, 3456, 896, 3399, 896, 3328, 1, 896, 1792, 2, 896, 1721, 953, 1664, 1024, 1664, 2, 1095, 1664, 1152, 1721, 1152, 1792, 3, 0, 2944, 3328, 2, 2944, 3894, 2486, 4352, 1920, 4352, 2, 1354, 4352, 896, 3894, 896, 3328, 2, 896, 3257, 953, 3200, 1024, 3200, 2, 1095, 3200, 1152, 3257, 1152, 3328, 2, 1152, 3752, 1496, 4096, 1920, 4096, 2, 2344, 4096, 2688, 3752, 2688, 3328, 2, 2688, 3257, 2745, 3200, 2816, 3200, 2, 2887, 3200, 2944, 3257, 2944, 3328, 3, 0, 2688, 3328, 1, 2688, 1280, 2, 2688, 1209, 2745, 1152, 2816, 1152, 2, 2887, 1152, 2944, 1209, 2944, 1280, 1, 2944, 3328, 2, 2944, 3399, 2887, 3456, 2816, 3456, 2, 2745, 3456, 2688, 3399, 2688, 3328, 3, 0, 1664, 1280, 2, 1664, 927, 1951, 640, 2304, 640, 2, 2657, 640, 2944, 927, 2944, 1280, 2, 2944, 1351, 2887, 1408, 2816, 1408, 2, 2745, 1408, 2688, 1351, 2688, 1280, 2, 2688, 1068, 2516, 896, 2304, 896, 2, 2092, 896, 1920, 1068, 1920, 1280, 2, 1920, 1351, 1863, 1408, 1792, 1408, 2, 1721, 1408, 1664, 1351, 1664, 1280, 3, 0, 1920, 1280, 1, 1920, 3072, 2, 1920, 3143, 1863, 3200, 1792, 3200, 2, 1721, 3200, 1664, 3143, 1664, 3072, 1, 1664, 1280, 2, 1664, 1209, 1721, 1152, 1792, 1152, 2, 1863, 1152, 1920, 1209, 1920, 1280, 3, 0, 2304, 3072, 2, 2304, 3249, 2161, 3392, 1984, 3392, 2, 1807, 3392, 1664, 3249, 1664, 3072, 2, 1664, 3001, 1721, 2944, 1792, 2944, 2, 1863, 2944, 1920, 3001, 1920, 3072, 2, 1920, 3107, 1949, 3136, 1984, 3136, 2, 2019, 3136, 2048, 3107, 2048, 3072, 2, 2048, 3001, 2105, 2944, 2176, 2944, 2, 2247, 2944, 2304, 3001, 2304, 3072, 3, 0, 2048, 3072, 1, 2048, 1792, 2, 2048, 1721, 2105, 1664, 2176, 1664, 2, 2247, 1664, 2304, 1721, 2304, 1792, 1, 2304, 3072, 2, 2304, 3143, 2247, 3200, 2176, 3200, 2, 2105, 3200, 2048, 3143, 2048, 3072, 3, 0, 3712, 2688, 1, 3712, 2688, 2, 4278, 2688, 4736, 3146, 4736, 3712, 1, 4736, 3712, 2, 4736, 4278, 4278, 4736, 3712, 4736, 1, 3712, 4736, 2, 3146, 4736, 2688, 4278, 2688, 3712, 1, 2688, 3712, 2, 2688, 3146, 3146, 2688, 3712, 2688, 3, 0, 3354, 3558, 2, 3269, 3558, 3200, 3627, 3200, 3712, 1, 3200, 3712, 2, 3200, 3797, 3269, 3866, 3354, 3866, 1, 4070, 3866, 2, 4155, 3866, 4224, 3797, 4224, 3712, 1, 4224, 3712, 2, 4224, 3627, 4155, 3558, 4070, 3558, 3],
    destructive: &[],
};

static OWN_SIGN_SEVERAL_20: Outline = Outline {
    grid: 20,
    ink: &[0, 896, 1792, 1, 896, 3840, 2, 896, 3911, 839, 3968, 768, 3968, 2, 697, 3968, 640, 3911, 640, 3840, 1, 640, 1792, 2, 640, 1721, 697, 1664, 768, 1664, 2, 839, 1664, 896, 1721, 896, 1792, 3, 0, 1280, 4480, 2, 927, 4480, 640, 4193, 640, 3840, 2, 640, 3769, 697, 3712, 768, 3712, 2, 839, 3712, 896, 3769, 896, 3840, 2, 896, 4052, 1068, 4224, 1280, 4224, 2, 1351, 4224, 1408, 4281, 1408, 4352, 2, 1408, 4423, 1351, 4480, 1280, 4480, 3, 0, 1280, 4224, 1, 3328, 4224, 2, 3399, 4224, 3456, 4281, 3456, 4352, 2, 3456, 4423, 3399, 4480, 3328, 4480, 1, 1280, 4480, 2, 1209, 4480, 1152, 4423, 1152, 4352, 2, 1152, 4281, 1209, 4224, 1280, 4224, 3, 0, 1920, 640, 1, 3968, 640, 2, 4251, 640, 4480, 869, 4480, 1152, 1, 4480, 3200, 2, 4480, 3483, 4251, 3712, 3968, 3712, 1, 1920, 3712, 2, 1637, 3712, 1408, 3483, 1408, 3200, 1, 1408, 1152, 2, 1408, 869, 1637, 640, 1920, 640, 3, 0, 1920, 896, 2, 1779, 896, 1664, 1011, 1664, 1152, 1, 1664, 3200, 2, 1664, 3341, 1779, 3456, 1920, 3456, 1, 3968, 3456, 2, 4109, 3456, 4224, 3341, 4224, 3200, 1, 4224, 1152, 2, 4224, 1011, 4109, 896, 3968, 896, 3, 0, 1859, 2447, 1, 2171, 2280, 2, 2234, 2247, 2311, 2270, 2345, 2332, 2, 2378, 2394, 2355, 2472, 2292, 2505, 1, 1981, 2673, 2, 1918, 2706, 1841, 2683, 1807, 2621, 2, 1774, 2558, 1797, 2481, 1859, 2447, 3, 0, 2154, 2291, 1, 2402, 2103, 2, 2458, 2060, 2538, 2071, 2581, 2127, 2, 2624, 2183, 2613, 2264, 2557, 2307, 1, 2309, 2495, 2, 2253, 2537, 2173, 2526, 2130, 2470, 2, 2087, 2414, 2098, 2334, 2154, 2291, 3, 0, 2386, 2117, 1, 2573, 1918, 2, 2622, 1867, 2703, 1864, 2754, 1913, 2, 2806, 1961, 2808, 2042, 2760, 2094, 1, 2572, 2292, 2, 2524, 2344, 2443, 2346, 2391, 2298, 2, 2340, 2249, 2337, 2168, 2386, 2117, 3, 0, 2560, 1935, 1, 2692, 1736, 2, 2731, 1677, 2810, 1661, 2869, 1700, 2, 2928, 1739, 2944, 1818, 2905, 1877, 1, 2773, 2077, 2, 2734, 2136, 2655, 2152, 2596, 2113, 2, 2537, 2074, 2521, 1994, 2560, 1935, 3, 0, 2681, 1756, 1, 2762, 1566, 2, 2790, 1501, 2865, 1471, 2930, 1498, 2, 2995, 1526, 3025, 1601, 2998, 1666, 1, 2916, 1857, 2, 2888, 1922, 2813, 1952, 2748, 1924, 2, 2683, 1896, 2653, 1821, 2681, 1756, 3, 0, 2755, 1590, 1, 2790, 1419, 2, 2804, 1350, 2872, 1305, 2941, 1320, 2, 3010, 1334, 3055, 1401, 3041, 1471, 1, 3005, 1642, 2, 2991, 1711, 2923, 1756, 2854, 1741, 2, 2785, 1727, 2740, 1659, 2755, 1590, 3, 0, 2787, 1450, 1, 2781, 1308, 2, 2778, 1238, 2833, 1178, 2904, 1175, 2, 2974, 1172, 3034, 1227, 3037, 1297, 1, 3043, 1439, 2, 3046, 1510, 2991, 1570, 2921, 1573, 2, 2850, 1576, 2791, 1521, 2787, 1450, 3, 0, 2791, 1352, 1, 2748, 1250, 2, 2721, 1184, 2752, 1109, 2817, 1082, 2, 2882, 1055, 2957, 1086, 2984, 1151, 1, 3027, 1254, 2, 3055, 1319, 3024, 1394, 2959, 1421, 2, 2893, 1448, 2818, 1418, 2791, 1352, 3, 0, 2792, 1304, 1, 2717, 1251, 2, 2659, 1210, 2646, 1130, 2687, 1072, 2, 2728, 1015, 2808, 1001, 2865, 1042, 1, 2940, 1096, 2, 2998, 1137, 3011, 1217, 2970, 1274, 2, 2929, 1332, 2849, 1345, 2792, 1304, 3, 0, 2798, 1274, 1, 2695, 1280, 2, 2624, 1284, 2564, 1229, 2560, 1159, 2, 2556, 1088, 2611, 1028, 2681, 1024, 1, 2784, 1019, 2, 2855, 1015, 2915, 1069, 2919, 1140, 2, 2922, 1210, 2868, 1271, 2798, 1274, 3, 0, 2770, 1250, 1, 2635, 1363, 2, 2581, 1408, 2500, 1401, 2455, 1346, 2, 2410, 1292, 2417, 1211, 2471, 1166, 1, 2606, 1054, 2, 2660, 1008, 2741, 1016, 2786, 1070, 2, 2832, 1124, 2824, 1205, 2770, 1250, 3, 0, 2665, 1328, 1, 2567, 1499, 2, 2532, 1560, 2454, 1582, 2392, 1547, 2, 2331, 1512, 2309, 1434, 2344, 1372, 1, 2442, 1201, 2, 2477, 1139, 2555, 1118, 2617, 1153, 2, 2678, 1188, 2700, 1266, 2665, 1328, 3, 0, 2578, 1472, 1, 2516, 1685, 2, 2496, 1752, 2425, 1791, 2357, 1771, 2, 2289, 1751, 2250, 1680, 2270, 1612, 1, 2333, 1400, 2, 2353, 1332, 2424, 1293, 2492, 1313, 2, 2559, 1333, 2598, 1404, 2578, 1472, 3, 0, 2520, 1664, 1, 2491, 1901, 2, 2483, 1971, 2419, 2021, 2349, 2012, 2, 2279, 2004, 2229, 1940, 2237, 1870, 1, 2266, 1633, 2, 2275, 1563, 2338, 1513, 2408, 1521, 2, 2479, 1530, 2529, 1594, 2520, 1664, 3, 0, 2492, 1883, 1, 2496, 2126, 2, 2497, 2197, 2441, 2255, 2370, 2256, 2, 2299, 2257, 2241, 2201, 2240, 2130, 1, 2236, 1887, 2, 2235, 1816, 2292, 1758, 2363, 1757, 2, 2433, 1756, 2491, 1813, 2492, 1883, 3, 0, 2495, 2109, 1, 2529, 2341, 2, 2539, 2410, 2491, 2476, 2421, 2486, 2, 2351, 2496, 2286, 2448, 2276, 2378, 1, 2241, 2147, 2, 2231, 2077, 2279, 2012, 2349, 2001, 2, 2419, 1991, 2484, 2039, 2495, 2109, 3, 0, 2524, 2321, 1, 2588, 2523, 2, 2609, 2590, 2572, 2662, 2504, 2684, 2, 2437, 2705, 2365, 2667, 2344, 2600, 1, 2280, 2398, 2, 2259, 2330, 2296, 2258, 2364, 2237, 2, 2431, 2216, 2503, 2253, 2524, 2321, 3, 0, 2576, 2497, 1, 2667, 2652, 2, 2703, 2713, 2683, 2791, 2622, 2827, 2, 2561, 2863, 2482, 2842, 2447, 2781, 1, 2355, 2626, 2, 2320, 2565, 2340, 2487, 2401, 2451, 2, 2462, 2415, 2540, 2436, 2576, 2497, 3, 0, 2635, 2615, 1, 2753, 2706, 2, 2808, 2749, 2819, 2830, 2775, 2886, 2, 2732, 2942, 2652, 2952, 2596, 2909, 1, 2479, 2818, 2, 2423, 2775, 2412, 2694, 2456, 2638, 2, 2499, 2582, 2579, 2572, 2635, 2615, 3, 0, 2682, 2680, 1, 2824, 2688, 2, 2894, 2693, 2948, 2753, 2944, 2824, 2, 2939, 2894, 2879, 2948, 2808, 2944, 1, 2666, 2935, 2, 2596, 2931, 2542, 2870, 2546, 2800, 2, 2551, 2729, 2611, 2675, 2682, 2680, 3, 0, 2763, 2699, 1, 2872, 2651, 2, 2936, 2621, 3012, 2650, 3041, 2715, 2, 3070, 2779, 3041, 2855, 2977, 2884, 1, 2869, 2933, 2, 2804, 2962, 2728, 2933, 2699, 2869, 2, 2670, 2804, 2699, 2728, 2763, 2699, 3, 0, 2853, 2661, 1, 2951, 2596, 2, 3010, 2557, 3089, 2573, 3128, 2631, 2, 3168, 2690, 3152, 2770, 3093, 2809, 1, 2995, 2874, 2, 2936, 2913, 2857, 2897, 2818, 2838, 2, 2779, 2779, 2795, 2700, 2853, 2661, 3, 0, 2941, 2603, 1, 3033, 2529, 2, 3088, 2484, 3168, 2493, 3213, 2548, 2, 3257, 2603, 3249, 2683, 3194, 2728, 1, 3102, 2802, 2, 3048, 2846, 2967, 2838, 2922, 2783, 2, 2878, 2728, 2886, 2647, 2941, 2603, 3, 0, 3030, 2531, 1, 3120, 2454, 2, 3174, 2408, 3255, 2415, 3301, 2469, 2, 3346, 2523, 3340, 2604, 3286, 2649, 1, 3196, 2726, 2, 3142, 2772, 3062, 2765, 3016, 2711, 2, 2970, 2657, 2976, 2577, 3030, 2531, 3, 0, 3125, 2451, 1, 3218, 2379, 2, 3274, 2335, 3354, 2346, 3397, 2402, 2, 3441, 2458, 3430, 2538, 3374, 2581, 1, 3281, 2653, 2, 3225, 2696, 3145, 2686, 3102, 2630, 2, 3059, 2574, 3069, 2494, 3125, 2451, 3, 0, 3230, 2370, 1, 3331, 2310, 2, 3391, 2274, 3470, 2293, 3506, 2354, 2, 3543, 2415, 3523, 2493, 3462, 2530, 1, 3362, 2590, 2, 3301, 2626, 3223, 2606, 3186, 2546, 2, 3150, 2485, 3170, 2407, 3230, 2370, 3, 0, 3352, 2300, 1, 3465, 2258, 2, 3531, 2233, 3605, 2267, 3630, 2333, 2, 3654, 2400, 3620, 2473, 3554, 2498, 1, 3441, 2540, 2, 3375, 2564, 3301, 2530, 3277, 2464, 2, 3252, 2398, 3286, 2324, 3352, 2300, 3, 0, 3493, 2251, 1, 3623, 2234, 2, 3693, 2225, 3757, 2275, 3766, 2345, 2, 3775, 2415, 3726, 2479, 3655, 2488, 1, 3526, 2505, 2, 3456, 2514, 3391, 2464, 3383, 2394, 2, 3374, 2324, 3423, 2260, 3493, 2251, 3, 0, 3653, 2234, 1, 3804, 2250, 2, 3874, 2257, 3925, 2320, 3918, 2390, 2, 3911, 2461, 3848, 2512, 3777, 2504, 1, 3626, 2489, 2, 3556, 2481, 3505, 2418, 3512, 2348, 2, 3519, 2278, 3582, 2227, 3653, 2234, 3, 0, 3828, 2255, 1, 4006, 2310, 2, 4073, 2331, 4111, 2402, 4090, 2470, 2, 4069, 2537, 3998, 2575, 3930, 2554, 1, 3753, 2499, 2, 3685, 2478, 3647, 2407, 3668, 2339, 2, 3689, 2272, 3761, 2234, 3828, 2255, 3, 0, 2048, 3072, 1, 3840, 3072, 2, 3911, 3072, 3968, 3129, 3968, 3200, 2, 3968, 3271, 3911, 3328, 3840, 3328, 1, 2048, 3328, 2, 1977, 3328, 1920, 3271, 1920, 3200, 2, 1920, 3129, 1977, 3072, 2048, 3072, 3],
    destructive: &[],
};

static OWN_STAMP_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1923, 1943, 2, 1639, 1605, 1668, 1105, 1989, 803, 2, 2310, 500, 2810, 500, 3131, 803, 2, 3452, 1105, 3481, 1605, 3197, 1943, 2, 3152, 1997, 3071, 2004, 3017, 1959, 2, 2963, 1913, 2956, 1832, 3001, 1778, 2, 3197, 1545, 3177, 1198, 2955, 989, 2, 2733, 780, 2387, 780, 2165, 989, 2, 1943, 1198, 1923, 1545, 2119, 1778, 2, 2164, 1832, 2157, 1913, 2103, 1959, 2, 2049, 2004, 1968, 1997, 1923, 1943, 3, 0, 2149, 1848, 1, 2302, 2796, 2, 2314, 2865, 2266, 2931, 2196, 2942, 2, 2127, 2954, 2061, 2906, 2050, 2836, 1, 1896, 1889, 2, 1885, 1820, 1932, 1754, 2002, 1742, 2, 2072, 1731, 2137, 1779, 2149, 1848, 3, 0, 3224, 1889, 1, 3070, 2836, 2, 3059, 2906, 2993, 2954, 2924, 2942, 2, 2854, 2931, 2806, 2865, 2818, 2796, 1, 2971, 1848, 2, 2983, 1779, 3048, 1731, 3118, 1742, 2, 3188, 1754, 3235, 1820, 3224, 1889, 3, 0, 1280, 2816, 1, 3840, 2816, 2, 4052, 2816, 4224, 2988, 4224, 3200, 1, 4224, 3456, 2, 4224, 3668, 4052, 3840, 3840, 3840, 1, 1280, 3840, 2, 1068, 3840, 896, 3668, 896, 3456, 1, 896, 3200, 2, 896, 2988, 1068, 2816, 1280, 2816, 3, 0, 1280, 3072, 2, 1209, 3072, 1152, 3129, 1152, 3200, 1, 1152, 3456, 2, 1152, 3527, 1209, 3584, 1280, 3584, 1, 3840, 3584, 2, 3911, 3584, 3968, 3527, 3968, 3456, 1, 3968, 3200, 2, 3968, 3129, 3911, 3072, 3840, 3072, 3, 0, 1152, 4352, 1, 3968, 4352, 2, 4039, 4352, 4096, 4409, 4096, 4480, 2, 4096, 4551, 4039, 4608, 3968, 4608, 1, 1152, 4608, 2, 1081, 4608, 1024, 4551, 1024, 4480, 2, 1024, 4409, 1081, 4352, 1152, 4352, 3],
    destructive: &[],
};

static OWN_STAMP_24: Outline = Outline {
    grid: 24,
    ink: &[0, 2278, 2356, 2, 1925, 1935, 1961, 1312, 2360, 935, 2, 2760, 559, 3384, 559, 3784, 935, 2, 4183, 1312, 4219, 1935, 3866, 2356, 2, 3798, 2437, 3677, 2448, 3596, 2380, 2, 3514, 2312, 3504, 2190, 3572, 2109, 2, 3794, 1844, 3771, 1452, 3520, 1215, 2, 3268, 977, 2876, 977, 2624, 1215, 2, 2373, 1452, 2350, 1844, 2572, 2109, 2, 2640, 2190, 2630, 2312, 2548, 2380, 2, 2467, 2448, 2346, 2437, 2278, 2356, 3, 0, 2616, 2212, 1, 2801, 3348, 2, 2818, 3453, 2747, 3552, 2642, 3569, 2, 2537, 3586, 2439, 3515, 2422, 3410, 1, 2237, 2273, 2, 2220, 2169, 2291, 2070, 2396, 2053, 2, 2501, 2036, 2599, 2107, 2616, 2212, 3, 0, 3907, 2273, 1, 3722, 3410, 2, 3705, 3515, 3607, 3586, 3502, 3569, 2, 3397, 3552, 3326, 3453, 3343, 3348, 1, 3528, 2212, 2, 3545, 2107, 3643, 2036, 3748, 2053, 2, 3853, 2070, 3924, 2169, 3907, 2273, 3, 0, 1536, 3379, 1, 4608, 3379, 2, 4862, 3379, 5069, 3586, 5069, 3840, 1, 5069, 4147, 2, 5069, 4402, 4862, 4608, 4608, 4608, 1, 1536, 4608, 2, 1282, 4608, 1075, 4402, 1075, 4147, 1, 1075, 3840, 2, 1075, 3586, 1282, 3379, 1536, 3379, 3, 0, 1536, 3763, 2, 1494, 3763, 1459, 3798, 1459, 3840, 1, 1459, 4147, 2, 1459, 4190, 1494, 4224, 1536, 4224, 1, 4608, 4224, 2, 4650, 4224, 4685, 4190, 4685, 4147, 1, 4685, 3840, 2, 4685, 3798, 4650, 3763, 4608, 3763, 3, 0, 1382, 5184, 1, 4762, 5184, 2, 4868, 5184, 4954, 5270, 4954, 5376, 2, 4954, 5482, 4868, 5568, 4762, 5568, 1, 1382, 5568, 2, 1276, 5568, 1190, 5482, 1190, 5376, 2, 1190, 5270, 1276, 5184, 1382, 5184, 3],
    destructive: &[],
};

static OWN_WAVY_UNDERLINE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1344, 1024, 1, 3776, 1024, 2, 3953, 1024, 4096, 1167, 4096, 1344, 1, 4096, 1344, 2, 4096, 1521, 3953, 1664, 3776, 1664, 1, 1344, 1664, 2, 1167, 1664, 1024, 1521, 1024, 1344, 1, 1024, 1344, 2, 1024, 1167, 1167, 1024, 1344, 1024, 3, 0, 1344, 2176, 1, 2752, 2176, 2, 2929, 2176, 3072, 2319, 3072, 2496, 1, 3072, 2496, 2, 3072, 2673, 2929, 2816, 2752, 2816, 1, 1344, 2816, 2, 1167, 2816, 1024, 2673, 1024, 2496, 1, 1024, 2496, 2, 1024, 2319, 1167, 2176, 1344, 2176, 3, 0, 691, 3866, 1, 1203, 3482, 2, 1260, 3439, 1340, 3451, 1382, 3507, 2, 1425, 3564, 1413, 3644, 1357, 3686, 1, 845, 4070, 2, 788, 4113, 708, 4101, 666, 4045, 2, 623, 3988, 635, 3908, 691, 3866, 3, 0, 1380, 3504, 1, 1892, 4144, 2, 1936, 4199, 1927, 4280, 1872, 4324, 2, 1817, 4368, 1736, 4359, 1692, 4304, 1, 1180, 3664, 2, 1136, 3609, 1145, 3528, 1200, 3484, 2, 1255, 3440, 1336, 3449, 1380, 3504, 3, 0, 1692, 4144, 1, 2204, 3504, 2, 2248, 3449, 2329, 3440, 2384, 3484, 2, 2439, 3528, 2448, 3609, 2404, 3664, 1, 1892, 4304, 2, 1848, 4359, 1767, 4368, 1712, 4324, 2, 1657, 4280, 1648, 4199, 1692, 4144, 3, 0, 2404, 3504, 1, 2916, 4144, 2, 2960, 4199, 2951, 4280, 2896, 4324, 2, 2841, 4368, 2760, 4359, 2716, 4304, 1, 2204, 3664, 2, 2160, 3609, 2169, 3528, 2224, 3484, 2, 2279, 3440, 2360, 3449, 2404, 3504, 3, 0, 2716, 4144, 1, 3228, 3504, 2, 3272, 3449, 3353, 3440, 3408, 3484, 2, 3463, 3528, 3472, 3609, 3428, 3664, 1, 2916, 4304, 2, 2872, 4359, 2791, 4368, 2736, 4324, 2, 2681, 4280, 2672, 4199, 2716, 4144, 3, 0, 3428, 3504, 1, 3940, 4144, 2, 3984, 4199, 3975, 4280, 3920, 4324, 2, 3865, 4368, 3784, 4359, 3740, 4304, 1, 3228, 3664, 2, 3184, 3609, 3193, 3528, 3248, 3484, 2, 3303, 3440, 3384, 3449, 3428, 3504, 3, 0, 3763, 4122, 1, 4275, 3738, 2, 4332, 3695, 4412, 3707, 4454, 3763, 2, 4497, 3820, 4485, 3900, 4429, 3942, 1, 3917, 4326, 2, 3860, 4369, 3780, 4357, 3738, 4301, 2, 3695, 4244, 3707, 4164, 3763, 4122, 3],
    destructive: &[],
};

static PANEL_LEFT_16: Outline = Outline {
    grid: 16,
    ink: &[0, 512, 1408, 2, 512, 1055, 799, 768, 1152, 768, 1, 2944, 768, 2, 3297, 768, 3584, 1055, 3584, 1408, 1, 3584, 2688, 2, 3584, 3041, 3297, 3328, 2944, 3328, 1, 1152, 3328, 2, 799, 3328, 512, 3041, 512, 2688, 1, 512, 1408, 3, 0, 1792, 1024, 1, 1792, 3072, 1, 2944, 3072, 2, 3156, 3072, 3328, 2900, 3328, 2688, 1, 3328, 1408, 2, 3328, 1196, 3156, 1024, 2944, 1024, 1, 1792, 1024, 3, 0, 1536, 1024, 1, 1152, 1024, 2, 940, 1024, 768, 1196, 768, 1408, 1, 768, 2688, 2, 768, 2900, 940, 3072, 1152, 3072, 1, 1536, 3072, 1, 1536, 1024, 3],
    destructive: &[],
};

static PANEL_LEFT_20: Outline = Outline {
    grid: 20,
    ink: &[0, 3840, 1024, 2, 4264, 1024, 4608, 1368, 4608, 1792, 1, 4608, 3328, 2, 4608, 3752, 4264, 4096, 3840, 4096, 1, 1280, 4096, 2, 856, 4096, 512, 3752, 512, 3328, 1, 512, 1792, 2, 512, 1368, 856, 1024, 1280, 1024, 1, 3840, 1024, 3, 0, 2176, 3840, 1, 3840, 3840, 2, 4123, 3840, 4352, 3611, 4352, 3328, 1, 4352, 1792, 2, 4352, 1509, 4123, 1280, 3840, 1280, 1, 2176, 1280, 1, 2176, 3840, 3, 0, 1280, 1280, 2, 997, 1280, 768, 1509, 768, 1792, 1, 768, 3328, 2, 768, 3611, 997, 3840, 1280, 3840, 1, 1920, 3840, 1, 1920, 1280, 1, 1280, 1280, 3],
    destructive: &[],
};

static PANEL_LEFT_32: Outline = Outline {
    grid: 32,
    ink: &[0, 3072, 1536, 1, 3072, 6656, 1, 6528, 6656, 2, 6881, 6656, 7168, 6369, 7168, 6016, 1, 7168, 2176, 2, 7168, 1823, 6881, 1536, 6528, 1536, 1, 3072, 1536, 3, 0, 2560, 1536, 1, 1664, 1536, 2, 1311, 1536, 1024, 1823, 1024, 2176, 1, 1024, 6016, 2, 1024, 6369, 1311, 6656, 1664, 6656, 1, 2560, 6656, 1, 2560, 1536, 3, 0, 512, 2176, 2, 512, 1540, 1028, 1024, 1664, 1024, 1, 6528, 1024, 2, 7164, 1024, 7680, 1540, 7680, 2176, 1, 7680, 6016, 2, 7680, 6652, 7164, 7168, 6528, 7168, 1, 1664, 7168, 2, 1028, 7168, 512, 6652, 512, 6016, 1, 512, 2176, 3],
    destructive: &[],
};

static PANEL_TOP_CONTRACT_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2688, 2259, 1, 2912, 2515, 2, 2958, 2568, 3039, 2574, 3092, 2527, 2, 3145, 2481, 3151, 2400, 3104, 2346, 1, 2656, 1834, 2, 2632, 1807, 2597, 1791, 2560, 1791, 2, 2523, 1791, 2488, 1807, 2464, 1834, 1, 2016, 2346, 2, 1969, 2400, 1975, 2481, 2028, 2527, 2, 2081, 2574, 2162, 2568, 2208, 2515, 1, 2432, 2259, 1, 2432, 3201, 2, 2432, 3272, 2489, 3329, 2560, 3329, 2, 2631, 3329, 2688, 3272, 2688, 3201, 1, 2688, 2259, 3, 0, 1024, 4096, 2, 741, 4096, 512, 3867, 512, 3584, 1, 512, 1536, 2, 512, 1253, 741, 1024, 1024, 1024, 1, 4096, 1024, 2, 4379, 1024, 4608, 1253, 4608, 1536, 1, 4608, 3584, 2, 4608, 3867, 4379, 4096, 4096, 4096, 1, 1024, 4096, 3, 0, 768, 3584, 2, 768, 3725, 883, 3840, 1024, 3840, 1, 4096, 3840, 2, 4237, 3840, 4352, 3725, 4352, 3584, 1, 4352, 2304, 1, 3371, 2304, 2, 3355, 2259, 3330, 2216, 3297, 2178, 1, 3183, 2048, 1, 4352, 2048, 1, 4352, 1536, 2, 4352, 1395, 4237, 1280, 4096, 1280, 1, 1024, 1280, 2, 883, 1280, 768, 1395, 768, 1536, 1, 768, 2048, 1, 1937, 2048, 1, 1823, 2178, 2, 1790, 2216, 1765, 2259, 1749, 2304, 1, 768, 2304, 1, 768, 3584, 3],
    destructive: &[],
};

static PANEL_TOP_EXPAND_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2688, 2861, 1, 2912, 2605, 2, 2958, 2552, 3039, 2546, 3092, 2593, 2, 3145, 2639, 3151, 2720, 3104, 2774, 1, 2656, 3286, 2, 2632, 3313, 2597, 3329, 2560, 3329, 2, 2523, 3329, 2488, 3313, 2464, 3286, 1, 2016, 2774, 2, 1969, 2720, 1975, 2639, 2028, 2593, 2, 2081, 2546, 2162, 2552, 2208, 2605, 1, 2432, 2861, 1, 2432, 1919, 2, 2432, 1848, 2489, 1791, 2560, 1791, 2, 2631, 1791, 2688, 1848, 2688, 1919, 1, 2688, 2861, 3, 0, 1024, 4096, 2, 741, 4096, 512, 3867, 512, 3584, 1, 512, 1536, 2, 512, 1253, 741, 1024, 1024, 1024, 1, 4096, 1024, 2, 4379, 1024, 4608, 1253, 4608, 1536, 1, 4608, 3584, 2, 4608, 3867, 4379, 4096, 4096, 4096, 1, 1024, 4096, 3, 0, 768, 3584, 2, 768, 3725, 883, 3840, 1024, 3840, 1, 4096, 3840, 2, 4237, 3840, 4352, 3725, 4352, 3584, 1, 4352, 2304, 1, 2944, 2304, 1, 2944, 2048, 1, 4352, 2048, 1, 4352, 1536, 2, 4352, 1395, 4237, 1280, 4096, 1280, 1, 1024, 1280, 2, 883, 1280, 768, 1395, 768, 1536, 1, 768, 2048, 1, 2176, 2048, 1, 2176, 2304, 1, 768, 2304, 1, 768, 3584, 3],
    destructive: &[],
};

static PEN_16: Outline = Outline {
    grid: 16,
    ink: &[0, 3441, 656, 2, 3249, 464, 2939, 464, 2748, 656, 1, 855, 2548, 2, 808, 2595, 773, 2651, 753, 2713, 1, 519, 3416, 2, 503, 3462, 515, 3512, 549, 3547, 2, 584, 3581, 634, 3593, 680, 3577, 1, 1383, 3343, 2, 1445, 3323, 1501, 3288, 1548, 3241, 1, 3072, 1717, 1, 3139, 1784, 2, 3214, 1859, 3214, 1981, 3139, 2056, 1, 2854, 2342, 2, 2804, 2392, 2804, 2473, 2854, 2523, 2, 2903, 2573, 2985, 2573, 3035, 2523, 1, 3320, 2237, 2, 3495, 2062, 3495, 1778, 3320, 1603, 1, 3253, 1536, 1, 3441, 1349, 2, 3632, 1157, 3632, 847, 3441, 656, 3, 0, 2985, 1442, 2, 2984, 1443, 2983, 1444, 2982, 1446, 2, 2980, 1447, 2979, 1448, 2978, 1449, 1, 1367, 3060, 2, 1348, 3079, 1326, 3092, 1302, 3101, 1, 842, 3254, 1, 995, 2794, 2, 1004, 2770, 1017, 2748, 1036, 2729, 1, 2929, 837, 2, 3020, 745, 3168, 745, 3260, 837, 2, 3351, 928, 3351, 1076, 3260, 1168, 1, 2985, 1442, 3],
    destructive: &[],
};

static PEN_20: Outline = Outline {
    grid: 20,
    ink: &[0, 4398, 749, 2, 4103, 439, 3610, 433, 3308, 735, 1, 908, 3135, 2, 824, 3219, 765, 3325, 740, 3441, 1, 515, 4452, 2, 506, 4495, 519, 4540, 550, 4570, 2, 580, 4601, 625, 4614, 668, 4605, 1, 1673, 4381, 2, 1793, 4355, 1902, 4295, 1989, 4208, 1, 4032, 2165, 1, 4118, 2251, 2, 4218, 2351, 4218, 2513, 4118, 2613, 1, 3877, 2853, 2, 3828, 2903, 3828, 2984, 3877, 3034, 2, 3927, 3084, 4009, 3084, 4059, 3034, 1, 4299, 2794, 2, 4499, 2594, 4499, 2270, 4299, 2070, 1, 4213, 1984, 1, 4385, 1812, 2, 4677, 1520, 4683, 1048, 4398, 749, 3, 0, 3489, 916, 2, 3690, 715, 4017, 719, 4212, 925, 2, 4401, 1124, 4397, 1437, 4204, 1631, 1, 1808, 4027, 2, 1756, 4079, 1690, 4115, 1617, 4131, 1, 809, 4311, 1, 990, 3497, 2, 1005, 3428, 1039, 3366, 1089, 3316, 1, 3489, 916, 3],
    destructive: &[],
};

static PEN_32: Outline = Outline {
    grid: 32,
    ink: &[0, 7313, 879, 2, 6824, 390, 6031, 390, 5542, 879, 1, 1115, 5307, 2, 986, 5436, 897, 5599, 859, 5778, 1, 518, 7370, 2, 499, 7455, 526, 7544, 587, 7605, 2, 648, 7666, 737, 7692, 822, 7674, 1, 2414, 7333, 2, 2593, 7295, 2756, 7206, 2885, 7077, 1, 6720, 3242, 1, 6790, 3312, 2, 6940, 3462, 6940, 3706, 6790, 3855, 1, 6219, 4427, 2, 6119, 4527, 6119, 4689, 6219, 4789, 2, 6319, 4889, 6481, 4889, 6581, 4789, 1, 7152, 4218, 2, 7502, 3868, 7502, 3300, 7152, 2950, 1, 7082, 2880, 1, 7313, 2649, 2, 7801, 2160, 7801, 1368, 7313, 879, 3, 0, 5904, 1241, 2, 6193, 952, 6662, 952, 6950, 1241, 2, 7239, 1530, 7239, 1998, 6951, 2287, 1, 2523, 6715, 2, 2464, 6774, 2389, 6815, 2307, 6832, 1, 1101, 7091, 1, 1360, 5885, 2, 1377, 5803, 1418, 5728, 1477, 5669, 1, 5904, 1241, 3],
    destructive: &[],
};

static PEOPLE_LOCK_16: Outline = Outline {
    grid: 16,
    ink: &[0, 3200, 1792, 2, 3483, 1792, 3712, 2021, 3712, 2304, 1, 3712, 2560, 1, 3840, 2560, 2, 3981, 2560, 4096, 2675, 4096, 2816, 1, 4096, 3840, 2, 4096, 3981, 3981, 4096, 3840, 4096, 1, 2560, 4096, 2, 2419, 4096, 2304, 3981, 2304, 3840, 1, 2304, 2816, 2, 2304, 2675, 2419, 2560, 2560, 2560, 1, 2688, 2560, 1, 2688, 2304, 2, 2688, 2021, 2917, 1792, 3200, 1792, 3, 0, 3200, 3136, 2, 3094, 3136, 3008, 3222, 3008, 3328, 2, 3008, 3434, 3094, 3520, 3200, 3520, 2, 3306, 3520, 3392, 3434, 3392, 3328, 2, 3392, 3222, 3306, 3136, 3200, 3136, 3, 0, 1920, 2048, 2, 2123, 2048, 2297, 2166, 2380, 2337, 2, 2296, 2368, 2222, 2421, 2166, 2490, 2, 2135, 2382, 2037, 2304, 1920, 2304, 1, 640, 2304, 2, 499, 2304, 384, 2419, 384, 2560, 2, 384, 2690, 462, 2814, 622, 2912, 2, 784, 3010, 1015, 3072, 1280, 3072, 2, 1545, 3072, 1776, 3010, 1938, 2912, 2, 1980, 2886, 2017, 2858, 2048, 2828, 1, 2048, 3144, 2, 1841, 3263, 1570, 3328, 1280, 3328, 2, 979, 3328, 699, 3258, 489, 3131, 2, 279, 3003, 128, 2807, 128, 2560, 2, 128, 2277, 357, 2048, 640, 2048, 1, 1920, 2048, 3, 0, 3200, 2048, 2, 3059, 2048, 2944, 2163, 2944, 2304, 1, 2944, 2560, 1, 3456, 2560, 1, 3456, 2304, 2, 3456, 2163, 3341, 2048, 3200, 2048, 3, 0, 1280, 384, 2, 1669, 384, 1984, 699, 1984, 1088, 2, 1984, 1477, 1669, 1792, 1280, 1792, 2, 891, 1792, 576, 1477, 576, 1088, 2, 576, 699, 891, 384, 1280, 384, 3, 0, 3131, 642, 2, 3422, 672, 3649, 917, 3649, 1216, 1, 3646, 1275, 2, 3633, 1398, 3581, 1510, 3503, 1598, 2, 3410, 1558, 3308, 1536, 3200, 1536, 2, 3028, 1536, 2870, 1593, 2742, 1688, 2, 2609, 1594, 2516, 1446, 2499, 1275, 1, 2496, 1216, 2, 2496, 897, 2754, 639, 3073, 639, 1, 3131, 642, 3, 0, 3073, 895, 2, 2896, 895, 2752, 1039, 2752, 1216, 2, 2752, 1393, 2896, 1536, 3073, 1536, 2, 3249, 1536, 3393, 1393, 3393, 1216, 2, 3393, 1039, 3249, 895, 3073, 895, 3, 0, 1280, 640, 2, 1033, 640, 832, 841, 832, 1088, 2, 832, 1335, 1033, 1536, 1280, 1536, 2, 1527, 1536, 1728, 1335, 1728, 1088, 2, 1728, 841, 1527, 640, 1280, 640, 3],
    destructive: &[],
};

static PEOPLE_LOCK_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1728, 896, 2, 1410, 896, 1152, 1154, 1152, 1472, 2, 1152, 1790, 1410, 2048, 1728, 2048, 2, 2046, 2048, 2304, 1790, 2304, 1472, 2, 2304, 1154, 2046, 896, 1728, 896, 3, 0, 896, 1472, 2, 896, 1012, 1268, 640, 1728, 640, 2, 2188, 640, 2560, 1012, 2560, 1472, 2, 2560, 1932, 2188, 2304, 1728, 2304, 2, 1268, 2304, 896, 1932, 896, 1472, 3, 0, 2816, 3703, 2, 2620, 3919, 2285, 4096, 1728, 4096, 2, 1085, 4096, 738, 3861, 559, 3601, 2, 471, 3474, 428, 3348, 406, 3254, 2, 395, 3207, 390, 3167, 387, 3138, 2, 386, 3124, 385, 3112, 384, 3104, 2, 384, 3099, 384, 3096, 384, 3093, 1, 384, 3090, 1, 384, 3089, 1, 384, 3088, 1, 384, 3088, 1, 384, 3072, 2, 384, 2789, 613, 2560, 896, 2560, 1, 2560, 2560, 2, 2843, 2560, 3072, 2789, 3072, 3072, 1, 3072, 3088, 1, 3072, 3088, 1, 3072, 3089, 1, 3072, 3090, 1, 3072, 3093, 2, 3072, 3096, 3072, 3099, 3072, 3104, 2, 3071, 3112, 3070, 3124, 3069, 3138, 1, 3069, 3142, 2, 2917, 3231, 2816, 3396, 2816, 3584, 1, 2816, 3703, 3, 0, 640, 3088, 1, 640, 3092, 2, 640, 3096, 641, 3104, 642, 3113, 2, 644, 3133, 648, 3162, 656, 3197, 2, 672, 3268, 705, 3362, 769, 3455, 2, 894, 3636, 1155, 3840, 1728, 3840, 2, 2301, 3840, 2562, 3636, 2687, 3455, 2, 2751, 3362, 2784, 3268, 2800, 3197, 2, 2808, 3162, 2812, 3133, 2814, 3113, 2, 2815, 3104, 2816, 3096, 2816, 3092, 1, 2816, 3088, 1, 2816, 3087, 1, 2816, 3072, 2, 2816, 2931, 2701, 2816, 2560, 2816, 1, 896, 2816, 2, 755, 2816, 640, 2931, 640, 3072, 1, 640, 3087, 1, 640, 3088, 3, 0, 3712, 1280, 2, 3500, 1280, 3328, 1452, 3328, 1664, 2, 3328, 1876, 3500, 2048, 3712, 2048, 2, 3924, 2048, 4096, 1876, 4096, 1664, 2, 4096, 1452, 3924, 1280, 3712, 1280, 3, 0, 3072, 1664, 2, 3072, 1311, 3359, 1024, 3712, 1024, 2, 4065, 1024, 4352, 1311, 4352, 1664, 2, 4352, 2017, 4065, 2304, 3712, 2304, 2, 3359, 2304, 3072, 2017, 3072, 1664, 3, 0, 3456, 3072, 1, 3456, 3328, 1, 3328, 3328, 2, 3187, 3328, 3072, 3443, 3072, 3584, 1, 3072, 4608, 2, 3072, 4749, 3187, 4864, 3328, 4864, 1, 4608, 4864, 2, 4749, 4864, 4864, 4749, 4864, 4608, 1, 4864, 3584, 2, 4864, 3443, 4749, 3328, 4608, 3328, 1, 4480, 3328, 1, 4480, 3072, 2, 4480, 2789, 4251, 2560, 3968, 2560, 2, 3685, 2560, 3456, 2789, 3456, 3072, 3, 0, 3712, 3328, 1, 3712, 3072, 2, 3712, 2931, 3827, 2816, 3968, 2816, 2, 4109, 2816, 4224, 2931, 4224, 3072, 1, 4224, 3328, 1, 3712, 3328, 3, 0, 3968, 3904, 2, 4074, 3904, 4160, 3990, 4160, 4096, 2, 4160, 4202, 4074, 4288, 3968, 4288, 2, 3862, 4288, 3776, 4202, 3776, 4096, 2, 3776, 3990, 3862, 3904, 3968, 3904, 3],
    destructive: &[],
};

static PRINT_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1024, 896, 2, 1024, 684, 1196, 512, 1408, 512, 1, 2688, 512, 2, 2900, 512, 3072, 684, 3072, 896, 1, 3072, 1024, 1, 3328, 1024, 2, 3611, 1024, 3840, 1253, 3840, 1536, 1, 3840, 2688, 2, 3840, 2900, 3668, 3072, 3456, 3072, 1, 3072, 3072, 1, 3072, 3200, 2, 3072, 3412, 2900, 3584, 2688, 3584, 1, 1408, 3584, 2, 1196, 3584, 1024, 3412, 1024, 3200, 1, 1024, 3072, 1, 640, 3072, 2, 428, 3072, 256, 2900, 256, 2688, 1, 256, 1536, 2, 256, 1253, 485, 1024, 768, 1024, 1, 1024, 1024, 1, 1024, 896, 3, 0, 1024, 2816, 1, 1024, 2688, 2, 1024, 2476, 1196, 2304, 1408, 2304, 1, 2688, 2304, 2, 2900, 2304, 3072, 2476, 3072, 2688, 1, 3072, 2816, 1, 3456, 2816, 2, 3527, 2816, 3584, 2759, 3584, 2688, 1, 3584, 1536, 2, 3584, 1395, 3469, 1280, 3328, 1280, 1, 768, 1280, 2, 627, 1280, 512, 1395, 512, 1536, 1, 512, 2688, 2, 512, 2759, 569, 2816, 640, 2816, 1, 1024, 2816, 3, 0, 1280, 1024, 1, 2816, 1024, 1, 2816, 896, 2, 2816, 825, 2759, 768, 2688, 768, 1, 1408, 768, 2, 1337, 768, 1280, 825, 1280, 896, 1, 1280, 1024, 3, 0, 1280, 2688, 1, 1280, 3200, 2, 1280, 3271, 1337, 3328, 1408, 3328, 1, 2688, 3328, 2, 2759, 3328, 2816, 3271, 2816, 3200, 1, 2816, 2688, 2, 2816, 2617, 2759, 2560, 2688, 2560, 1, 1408, 2560, 2, 1337, 2560, 1280, 2617, 1280, 2688, 3],
    destructive: &[],
};

static PRINT_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1280, 1152, 2, 1280, 940, 1452, 768, 1664, 768, 1, 3456, 768, 2, 3668, 768, 3840, 940, 3840, 1152, 1, 3840, 1280, 1, 3968, 1280, 2, 4321, 1280, 4608, 1567, 4608, 1920, 1, 4608, 3200, 2, 4608, 3412, 4436, 3584, 4224, 3584, 1, 3840, 3584, 1, 3840, 3968, 2, 3840, 4180, 3668, 4352, 3456, 4352, 1, 1664, 4352, 2, 1452, 4352, 1280, 4180, 1280, 3968, 1, 1280, 3584, 1, 896, 3584, 2, 684, 3584, 512, 3412, 512, 3200, 1, 512, 1920, 2, 512, 1567, 799, 1280, 1152, 1280, 1, 1280, 1280, 1, 1280, 1152, 3, 0, 1536, 1280, 1, 3584, 1280, 1, 3584, 1152, 2, 3584, 1081, 3527, 1024, 3456, 1024, 1, 1664, 1024, 2, 1593, 1024, 1536, 1081, 1536, 1152, 1, 1536, 1280, 3, 0, 1280, 3328, 1, 1280, 2944, 2, 1280, 2732, 1452, 2560, 1664, 2560, 1, 3456, 2560, 2, 3668, 2560, 3840, 2732, 3840, 2944, 1, 3840, 3328, 1, 4224, 3328, 2, 4295, 3328, 4352, 3271, 4352, 3200, 1, 4352, 1920, 2, 4352, 1708, 4180, 1536, 3968, 1536, 1, 1152, 1536, 2, 940, 1536, 768, 1708, 768, 1920, 1, 768, 3200, 2, 768, 3271, 825, 3328, 896, 3328, 1, 1280, 3328, 3, 0, 1664, 2816, 2, 1593, 2816, 1536, 2873, 1536, 2944, 1, 1536, 3968, 2, 1536, 4039, 1593, 4096, 1664, 4096, 1, 3456, 4096, 2, 3527, 4096, 3584, 4039, 3584, 3968, 1, 3584, 2944, 2, 3584, 2873, 3527, 2816, 3456, 2816, 1, 1664, 2816, 3],
    destructive: &[],
};

static PRINT_ADD_20: Outline = Outline {
    grid: 20,
    ink: &[0, 4864, 1408, 2, 4864, 2044, 4348, 2560, 3712, 2560, 2, 3076, 2560, 2560, 2044, 2560, 1408, 2, 2560, 772, 3076, 256, 3712, 256, 2, 4348, 256, 4864, 772, 4864, 1408, 3, 0, 3840, 896, 2, 3840, 825, 3783, 768, 3712, 768, 2, 3641, 768, 3584, 825, 3584, 896, 1, 3584, 1280, 1, 3200, 1280, 2, 3129, 1280, 3072, 1337, 3072, 1408, 2, 3072, 1479, 3129, 1536, 3200, 1536, 1, 3584, 1536, 1, 3584, 1920, 2, 3584, 1991, 3641, 2048, 3712, 2048, 2, 3783, 2048, 3840, 1991, 3840, 1920, 1, 3840, 1536, 1, 4224, 1536, 2, 4295, 1536, 4352, 1479, 4352, 1408, 2, 4352, 1337, 4295, 1280, 4224, 1280, 1, 3840, 1280, 1, 3840, 896, 3, 0, 4352, 3456, 1, 4352, 2662, 2, 4444, 2616, 4529, 2559, 4608, 2494, 1, 4608, 3456, 2, 4608, 3668, 4436, 3840, 4224, 3840, 1, 3840, 3840, 1, 3840, 4224, 2, 3840, 4436, 3668, 4608, 3456, 4608, 1, 1664, 4608, 2, 1452, 4608, 1280, 4436, 1280, 4224, 1, 1280, 3840, 1, 896, 3840, 2, 684, 3840, 512, 3668, 512, 3456, 1, 512, 2176, 2, 512, 1823, 799, 1536, 1152, 1536, 1, 1280, 1536, 1, 1280, 1408, 2, 1280, 1196, 1452, 1024, 1664, 1024, 1, 2357, 1024, 2, 2334, 1107, 2318, 1192, 2310, 1280, 1, 1664, 1280, 2, 1593, 1280, 1536, 1337, 1536, 1408, 1, 1536, 1536, 1, 2310, 1536, 2, 2318, 1624, 2334, 1709, 2357, 1792, 1, 1152, 1792, 2, 940, 1792, 768, 1964, 768, 2176, 1, 768, 3456, 2, 768, 3527, 825, 3584, 896, 3584, 1, 1280, 3584, 1, 1280, 3200, 2, 1280, 2988, 1452, 2816, 1664, 2816, 1, 3456, 2816, 2, 3668, 2816, 3840, 2988, 3840, 3200, 1, 3840, 3584, 1, 4224, 3584, 2, 4295, 3584, 4352, 3527, 4352, 3456, 3, 0, 1664, 3072, 2, 1593, 3072, 1536, 3129, 1536, 3200, 1, 1536, 4224, 2, 1536, 4295, 1593, 4352, 1664, 4352, 1, 3456, 4352, 2, 3527, 4352, 3584, 4295, 3584, 4224, 1, 3584, 3200, 2, 3584, 3129, 3527, 3072, 3456, 3072, 1, 1664, 3072, 3],
    destructive: &[],
};

static QUESTION_CIRCLE_16: Outline = Outline {
    grid: 16,
    ink: &[0, 2048, 256, 2, 3038, 256, 3840, 1058, 3840, 2048, 2, 3840, 3038, 3038, 3840, 2048, 3840, 2, 1058, 3840, 256, 3038, 256, 2048, 2, 256, 1058, 1058, 256, 2048, 256, 3, 0, 2048, 512, 2, 1200, 512, 512, 1200, 512, 2048, 2, 512, 2896, 1200, 3584, 2048, 3584, 2, 2896, 3584, 3584, 2896, 3584, 2048, 2, 3584, 1200, 2896, 512, 2048, 512, 3, 0, 2048, 2688, 2, 2154, 2688, 2240, 2774, 2240, 2880, 2, 2240, 2986, 2154, 3072, 2048, 3072, 2, 1942, 3072, 1856, 2986, 1856, 2880, 2, 1856, 2774, 1942, 2688, 2048, 2688, 3, 0, 2048, 1024, 2, 2331, 1024, 2560, 1253, 2560, 1536, 2, 2560, 1653, 2528, 1742, 2477, 1815, 2, 2431, 1879, 2368, 1933, 2329, 1971, 2, 2285, 2013, 2250, 2052, 2224, 2108, 2, 2197, 2163, 2176, 2243, 2176, 2368, 2, 2176, 2439, 2119, 2496, 2048, 2496, 2, 1977, 2496, 1920, 2439, 1920, 2368, 2, 1920, 2213, 1947, 2094, 1992, 1998, 2, 2038, 1902, 2099, 1837, 2151, 1787, 2, 2208, 1732, 2241, 1706, 2267, 1668, 2, 2288, 1638, 2304, 1601, 2304, 1536, 2, 2304, 1395, 2189, 1280, 2048, 1280, 2, 1907, 1280, 1792, 1395, 1792, 1536, 2, 1792, 1607, 1735, 1664, 1664, 1664, 2, 1593, 1664, 1536, 1607, 1536, 1536, 2, 1536, 1253, 1765, 1024, 2048, 1024, 3],
    destructive: &[],
};

static QUESTION_CIRCLE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2560, 512, 2, 3691, 512, 4608, 1429, 4608, 2560, 2, 4608, 3691, 3691, 4608, 2560, 4608, 2, 1429, 4608, 512, 3691, 512, 2560, 2, 512, 1429, 1429, 512, 2560, 512, 3, 0, 2560, 768, 2, 1570, 768, 768, 1570, 768, 2560, 2, 768, 3550, 1570, 4352, 2560, 4352, 2, 3550, 4352, 4352, 3550, 4352, 2560, 2, 4352, 1570, 3550, 768, 2560, 768, 3, 0, 2560, 3456, 2, 2666, 3456, 2752, 3542, 2752, 3648, 2, 2752, 3754, 2666, 3840, 2560, 3840, 2, 2454, 3840, 2368, 3754, 2368, 3648, 2, 2368, 3542, 2454, 3456, 2560, 3456, 3, 0, 2560, 1408, 2, 2913, 1408, 3200, 1695, 3200, 2048, 2, 3200, 2235, 3119, 2408, 2983, 2529, 1, 2943, 2561, 1, 2887, 2602, 1, 2865, 2621, 2, 2851, 2633, 2837, 2645, 2825, 2659, 2, 2738, 2751, 2688, 2878, 2688, 3072, 2, 2688, 3143, 2631, 3200, 2560, 3200, 2, 2489, 3200, 2432, 3143, 2432, 3072, 2, 2432, 2813, 2507, 2623, 2638, 2484, 2, 2667, 2453, 2696, 2427, 2729, 2401, 1, 2792, 2354, 1, 2823, 2328, 2, 2899, 2256, 2944, 2156, 2944, 2048, 2, 2944, 1836, 2772, 1664, 2560, 1664, 2, 2348, 1664, 2176, 1836, 2176, 2048, 2, 2176, 2119, 2119, 2176, 2048, 2176, 2, 1977, 2176, 1920, 2119, 1920, 2048, 2, 1920, 1695, 2207, 1408, 2560, 1408, 3],
    destructive: &[],
};

static RATIO_ONE_TO_ONE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1731, 1811, 2, 1769, 1834, 1792, 1876, 1792, 1920, 1, 1792, 3200, 2, 1792, 3271, 1735, 3328, 1664, 3328, 2, 1593, 3328, 1536, 3271, 1536, 3200, 1, 1536, 2127, 1, 1465, 2162, 2, 1402, 2194, 1325, 2168, 1294, 2105, 2, 1262, 2042, 1288, 1965, 1351, 1934, 1, 1607, 1806, 2, 1646, 1786, 1694, 1788, 1731, 1811, 3, 0, 3584, 1920, 2, 3584, 1876, 3561, 1834, 3523, 1811, 2, 3486, 1788, 3438, 1786, 3399, 1806, 1, 3143, 1934, 2, 3080, 1965, 3054, 2042, 3086, 2105, 2, 3117, 2168, 3194, 2194, 3257, 2162, 1, 3328, 2127, 1, 3328, 3200, 2, 3328, 3271, 3385, 3328, 3456, 3328, 2, 3527, 3328, 3584, 3271, 3584, 3200, 1, 3584, 1920, 3, 0, 2560, 2176, 2, 2560, 2247, 2503, 2304, 2432, 2304, 2, 2361, 2304, 2304, 2247, 2304, 2176, 2, 2304, 2105, 2361, 2048, 2432, 2048, 2, 2503, 2048, 2560, 2105, 2560, 2176, 3, 0, 2432, 3072, 2, 2503, 3072, 2560, 3015, 2560, 2944, 2, 2560, 2873, 2503, 2816, 2432, 2816, 2, 2361, 2816, 2304, 2873, 2304, 2944, 2, 2304, 3015, 2361, 3072, 2432, 3072, 3, 0, 512, 1728, 2, 512, 1339, 827, 1024, 1216, 1024, 1, 3904, 1024, 2, 4293, 1024, 4608, 1339, 4608, 1728, 1, 4608, 3392, 2, 4608, 3781, 4293, 4096, 3904, 4096, 1, 1216, 4096, 2, 827, 4096, 512, 3781, 512, 3392, 1, 512, 1728, 3, 0, 1216, 1280, 2, 969, 1280, 768, 1481, 768, 1728, 1, 768, 3392, 2, 768, 3639, 969, 3840, 1216, 3840, 1, 3904, 3840, 2, 4151, 3840, 4352, 3639, 4352, 3392, 1, 4352, 1728, 2, 4352, 1481, 4151, 1280, 3904, 1280, 1, 1216, 1280, 3],
    destructive: &[],
};

static READ_ALOUD_16: Outline = Outline {
    grid: 16,
    ink: &[0, 2568, 339, 2, 2593, 273, 2667, 239, 2733, 264, 1, 2733, 264, 1, 2734, 264, 1, 2735, 265, 1, 2738, 266, 2, 2741, 267, 2745, 269, 2749, 271, 2, 2758, 275, 2771, 280, 2787, 288, 2, 2818, 302, 2862, 325, 2914, 356, 2, 3018, 419, 3156, 518, 3293, 664, 2, 3570, 958, 3840, 1437, 3840, 2176, 2, 3840, 2247, 3783, 2304, 3712, 2304, 2, 3641, 2304, 3584, 2247, 3584, 2176, 2, 3584, 1507, 3342, 1090, 3107, 840, 2, 2988, 714, 2870, 629, 2782, 576, 2, 2738, 549, 2702, 531, 2677, 519, 2, 2665, 513, 2656, 509, 2650, 507, 2, 2647, 505, 2645, 505, 2644, 504, 1, 2643, 504, 1, 2643, 504, 2, 2577, 479, 2543, 405, 2568, 339, 3, 0, 1783, 849, 2, 1763, 800, 1716, 768, 1664, 768, 2, 1612, 768, 1565, 800, 1545, 849, 1, 521, 3408, 2, 495, 3474, 527, 3549, 592, 3575, 2, 658, 3601, 733, 3569, 759, 3504, 1, 1034, 2816, 1, 2294, 2816, 1, 2569, 3504, 2, 2595, 3569, 2670, 3601, 2736, 3575, 2, 2801, 3549, 2833, 3474, 2807, 3408, 1, 1783, 849, 3, 0, 2192, 2560, 1, 1136, 2560, 1, 1664, 1241, 1, 2192, 2560, 3, 0, 2617, 910, 2, 2554, 878, 2477, 904, 2446, 967, 2, 2414, 1030, 2439, 1107, 2502, 1138, 1, 2505, 1140, 2, 2507, 1141, 2511, 1143, 2517, 1147, 2, 2528, 1153, 2545, 1164, 2566, 1179, 2, 2608, 1208, 2664, 1254, 2720, 1317, 2, 2832, 1443, 2944, 1638, 2944, 1920, 2, 2944, 1991, 3001, 2048, 3072, 2048, 2, 3143, 2048, 3200, 1991, 3200, 1920, 2, 3200, 1563, 3056, 1309, 2912, 1147, 2, 2840, 1066, 2768, 1008, 2714, 970, 2, 2687, 950, 2664, 936, 2647, 926, 2, 2639, 921, 2632, 917, 2627, 915, 1, 2621, 911, 1, 2619, 910, 1, 2618, 910, 1, 2617, 910, 2, 2617, 910, 2658, 933, 2617, 910, 3, 0, 2502, 1138, 1, 2503, 1138, 3],
    destructive: &[],
};

static READ_ALOUD_20: Outline = Outline {
    grid: 20,
    ink: &[0, 3088, 579, 2, 3121, 517, 3199, 494, 3261, 528, 2, 3751, 795, 4473, 1337, 4607, 2546, 2, 4615, 2616, 4564, 2679, 4494, 2687, 2, 4424, 2695, 4361, 2644, 4353, 2574, 2, 4231, 1479, 3587, 997, 3139, 752, 2, 3077, 719, 3054, 641, 3088, 579, 3, 0, 2166, 1104, 2, 2147, 1055, 2100, 1024, 2048, 1024, 2, 1996, 1024, 1949, 1055, 1930, 1104, 1, 778, 3920, 2, 751, 3985, 782, 4060, 848, 4086, 2, 913, 4113, 988, 4082, 1015, 4016, 1, 1408, 3054, 1, 1408, 3072, 1, 2688, 3072, 1, 2688, 3054, 1, 3082, 4016, 2, 3108, 4082, 3183, 4113, 3248, 4086, 2, 3314, 4060, 3345, 3985, 3318, 3920, 1, 2166, 1104, 3, 0, 2590, 2816, 1, 1506, 2816, 1, 2048, 1490, 1, 2590, 2816, 3, 0, 3136, 1169, 2, 3074, 1134, 2996, 1155, 2961, 1217, 2, 2926, 1278, 2947, 1356, 3008, 1391, 2, 3418, 1625, 3654, 2036, 3713, 2450, 2, 3723, 2520, 3788, 2569, 3858, 2559, 2, 3928, 2549, 3977, 2484, 3967, 2414, 2, 3898, 1932, 3622, 1447, 3136, 1169, 3],
    destructive: &[],
};

static RESIZE_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1664, 512, 1, 1152, 512, 2, 799, 512, 512, 799, 512, 1152, 2, 512, 1223, 569, 1280, 640, 1280, 2, 711, 1280, 768, 1223, 768, 1152, 2, 768, 940, 940, 768, 1152, 768, 1, 1664, 768, 2, 1735, 768, 1792, 711, 1792, 640, 2, 1792, 569, 1735, 512, 1664, 512, 3, 0, 1152, 3328, 1, 1920, 3328, 2, 2132, 3328, 2304, 3156, 2304, 2944, 1, 2304, 2176, 2, 2304, 1964, 2132, 1792, 1920, 1792, 1, 1152, 1792, 2, 940, 1792, 768, 1964, 768, 2176, 1, 768, 2944, 2, 768, 3156, 940, 3328, 1152, 3328, 3, 0, 1152, 3584, 2, 799, 3584, 512, 3297, 512, 2944, 1, 512, 2176, 2, 512, 1823, 799, 1536, 1152, 1536, 1, 1920, 1536, 2, 2273, 1536, 2560, 1823, 2560, 2176, 1, 2560, 2944, 2, 2560, 3297, 2273, 3584, 1920, 3584, 1, 1152, 3584, 3, 0, 2944, 3584, 2, 2873, 3584, 2816, 3527, 2816, 3456, 2, 2816, 3385, 2873, 3328, 2944, 3328, 2, 3156, 3328, 3328, 3156, 3328, 2944, 1, 3328, 2432, 2, 3328, 2361, 3385, 2304, 3456, 2304, 2, 3527, 2304, 3584, 2361, 3584, 2432, 1, 3584, 2944, 2, 3584, 3297, 3297, 3584, 2944, 3584, 3, 0, 3584, 1664, 2, 3584, 1735, 3527, 1792, 3456, 1792, 2, 3385, 1792, 3328, 1735, 3328, 1664, 1, 3328, 1152, 2, 3328, 940, 3156, 768, 2944, 768, 1, 2432, 768, 2, 2361, 768, 2304, 711, 2304, 640, 2, 2304, 569, 2361, 512, 2432, 512, 1, 2944, 512, 2, 3297, 512, 3584, 799, 3584, 1152, 1, 3584, 1664, 3],
    destructive: &[],
};

static RESIZE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2176, 768, 1, 1536, 768, 2, 1112, 768, 768, 1112, 768, 1536, 1, 768, 1664, 2, 768, 1735, 825, 1792, 896, 1792, 2, 967, 1792, 1024, 1735, 1024, 1664, 1, 1024, 1536, 2, 1024, 1253, 1253, 1024, 1536, 1024, 1, 2176, 1024, 2, 2247, 1024, 2304, 967, 2304, 896, 2, 2304, 825, 2247, 768, 2176, 768, 3, 0, 1484, 4093, 2, 1225, 4067, 1024, 3849, 1024, 3584, 1, 1024, 2816, 2, 1024, 2533, 1253, 2304, 1536, 2304, 1, 2304, 2304, 2, 2587, 2304, 2816, 2533, 2816, 2816, 1, 2816, 3584, 2, 2816, 3867, 2587, 4096, 2304, 4096, 1, 1536, 4096, 2, 1518, 4096, 1501, 4095, 1484, 4093, 3, 0, 768, 3584, 2, 768, 4008, 1112, 4352, 1536, 4352, 1, 2304, 4352, 2, 2728, 4352, 3072, 4008, 3072, 3584, 1, 3072, 2816, 2, 3072, 2392, 2728, 2048, 2304, 2048, 1, 1536, 2048, 2, 1112, 2048, 768, 2392, 768, 2816, 1, 768, 3584, 3, 0, 3456, 4352, 2, 3385, 4352, 3328, 4295, 3328, 4224, 2, 3328, 4153, 3385, 4096, 3456, 4096, 1, 3584, 4096, 2, 3867, 4096, 4096, 3867, 4096, 3584, 1, 4096, 2944, 2, 4096, 2873, 4153, 2816, 4224, 2816, 2, 4295, 2816, 4352, 2873, 4352, 2944, 1, 4352, 3584, 2, 4352, 4008, 4008, 4352, 3584, 4352, 1, 3456, 4352, 3, 0, 4352, 2176, 2, 4352, 2247, 4295, 2304, 4224, 2304, 2, 4153, 2304, 4096, 2247, 4096, 2176, 1, 4096, 1536, 2, 4096, 1253, 3867, 1024, 3584, 1024, 1, 2944, 1024, 2, 2873, 1024, 2816, 967, 2816, 896, 2, 2816, 825, 2873, 768, 2944, 768, 1, 3584, 768, 2, 4008, 768, 4352, 1112, 4352, 1536, 1, 4352, 2176, 3],
    destructive: &[],
};

static ROTATE_RIGHT_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1949, 3072, 2, 2024, 3072, 2085, 3012, 2085, 2939, 2, 2085, 2866, 2024, 2806, 1949, 2806, 1, 1858, 2806, 2, 1407, 2806, 1041, 2528, 1041, 2186, 2, 1041, 1854, 1385, 1582, 1817, 1566, 1, 1858, 1566, 1, 3119, 1566, 1, 2806, 1870, 2, 2753, 1922, 2753, 2006, 2806, 2058, 2, 2855, 2105, 2930, 2110, 2984, 2071, 1, 2999, 2058, 1, 3544, 1527, 2, 3597, 1475, 3597, 1391, 3544, 1339, 1, 2999, 807, 1, 2984, 794, 2, 2930, 755, 2855, 760, 2806, 807, 2, 2753, 859, 2753, 943, 2806, 995, 1, 3119, 1300, 1, 1858, 1300, 2, 1256, 1300, 768, 1696, 768, 2186, 2, 768, 2675, 1256, 3072, 1858, 3072, 1, 1949, 3072, 3, 0, 4096, 2666, 1, 4096, 4096, 1, 1490, 4096, 1, 4096, 2666, 3, 0, 4149, 4352, 2, 4261, 4352, 4352, 4266, 4352, 4159, 1, 4352, 2400, 2, 4352, 2347, 4307, 2304, 4250, 2304, 2, 4233, 2304, 4215, 2308, 4200, 2317, 1, 819, 4172, 2, 770, 4199, 754, 4258, 782, 4304, 2, 800, 4334, 833, 4352, 870, 4352, 1, 4149, 4352, 3],
    destructive: &[],
};

static RULER_16: Outline = Outline {
    grid: 16,
    ink: &[0, 2688, 256, 2, 2900, 256, 3072, 428, 3072, 640, 1, 3072, 3456, 2, 3072, 3668, 2900, 3840, 2688, 3840, 1, 1408, 3840, 2, 1196, 3840, 1024, 3668, 1024, 3456, 1, 1024, 640, 2, 1024, 428, 1196, 256, 1408, 256, 1, 2688, 256, 3, 0, 1408, 512, 2, 1337, 512, 1280, 569, 1280, 640, 1, 1280, 1024, 1, 1920, 1024, 2, 1991, 1024, 2048, 1081, 2048, 1152, 2, 2048, 1223, 1991, 1280, 1920, 1280, 1, 1280, 1280, 1, 1280, 1664, 1, 2176, 1664, 2, 2247, 1664, 2304, 1721, 2304, 1792, 2, 2304, 1863, 2247, 1920, 2176, 1920, 1, 1280, 1920, 1, 1280, 2304, 1, 1920, 2304, 2, 1991, 2304, 2048, 2361, 2048, 2432, 2, 2048, 2503, 1991, 2560, 1920, 2560, 1, 1280, 2560, 1, 1280, 2944, 1, 2176, 2944, 2, 2247, 2944, 2304, 3001, 2304, 3072, 2, 2304, 3143, 2247, 3200, 2176, 3200, 1, 1280, 3200, 1, 1280, 3456, 2, 1280, 3527, 1337, 3584, 1408, 3584, 1, 2688, 3584, 2, 2759, 3584, 2816, 3527, 2816, 3456, 1, 2816, 640, 2, 2816, 569, 2759, 512, 2688, 512, 1, 1408, 512, 3],
    destructive: &[],
};

static RULER_20: Outline = Outline {
    grid: 20,
    ink: &[0, 3200, 512, 2, 3412, 512, 3584, 684, 3584, 896, 1, 3584, 4224, 2, 3584, 4436, 3412, 4608, 3200, 4608, 1, 1920, 4608, 2, 1708, 4608, 1536, 4436, 1536, 4224, 1, 1536, 896, 2, 1536, 684, 1708, 512, 1920, 512, 1, 3200, 512, 3, 0, 1920, 768, 2, 1849, 768, 1792, 825, 1792, 896, 1, 1792, 1152, 1, 2432, 1152, 2, 2503, 1152, 2560, 1209, 2560, 1280, 2, 2560, 1351, 2503, 1408, 2432, 1408, 1, 1792, 1408, 1, 1792, 1792, 1, 2688, 1792, 2, 2759, 1792, 2816, 1849, 2816, 1920, 2, 2816, 1991, 2759, 2048, 2688, 2048, 1, 1792, 2048, 1, 1792, 2432, 1, 2432, 2432, 2, 2503, 2432, 2560, 2489, 2560, 2560, 2, 2560, 2631, 2503, 2688, 2432, 2688, 1, 1792, 2688, 1, 1792, 3073, 1, 2688, 3073, 2, 2759, 3073, 2816, 3130, 2816, 3201, 2, 2816, 3272, 2759, 3329, 2688, 3329, 1, 1792, 3329, 1, 1792, 3712, 1, 2432, 3712, 2, 2503, 3712, 2560, 3769, 2560, 3840, 2, 2560, 3911, 2503, 3968, 2432, 3968, 1, 1792, 3968, 1, 1792, 4224, 2, 1792, 4295, 1849, 4352, 1920, 4352, 1, 3200, 4352, 2, 3271, 4352, 3328, 4295, 3328, 4224, 1, 3328, 896, 2, 3328, 825, 3271, 768, 3200, 768, 1, 1920, 768, 3],
    destructive: &[],
};

static SAVE_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1024, 768, 2, 883, 768, 768, 883, 768, 1024, 1, 768, 3072, 2, 768, 3213, 883, 3328, 1024, 3328, 1, 1024, 2432, 2, 1024, 2220, 1196, 2048, 1408, 2048, 1, 2688, 2048, 2, 2900, 2048, 3072, 2220, 3072, 2432, 1, 3072, 3328, 2, 3213, 3328, 3328, 3213, 3328, 3072, 1, 3328, 1439, 2, 3328, 1371, 3301, 1306, 3253, 1258, 1, 2838, 843, 2, 2790, 795, 2725, 768, 2657, 768, 1, 2560, 768, 1, 2560, 1152, 2, 2560, 1364, 2388, 1536, 2176, 1536, 1, 1664, 1536, 2, 1452, 1536, 1280, 1364, 1280, 1152, 1, 1280, 768, 1, 1024, 768, 3, 0, 1536, 768, 1, 1536, 1152, 2, 1536, 1223, 1593, 1280, 1664, 1280, 1, 2176, 1280, 2, 2247, 1280, 2304, 1223, 2304, 1152, 1, 2304, 768, 1, 1536, 768, 3, 0, 2816, 3328, 1, 2816, 2432, 2, 2816, 2361, 2759, 2304, 2688, 2304, 1, 1408, 2304, 2, 1337, 2304, 1280, 2361, 1280, 2432, 1, 1280, 3328, 1, 2816, 3328, 3, 0, 512, 1024, 2, 512, 741, 741, 512, 1024, 512, 1, 2657, 512, 2, 2793, 512, 2923, 566, 3019, 662, 1, 3434, 1077, 2, 3530, 1173, 3584, 1303, 3584, 1439, 1, 3584, 3072, 2, 3584, 3355, 3355, 3584, 3072, 3584, 1, 1024, 3584, 2, 741, 3584, 512, 3355, 512, 3072, 1, 512, 1024, 3],
    destructive: &[],
};

static SAVE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 768, 1280, 2, 768, 997, 997, 768, 1280, 768, 1, 3425, 768, 2, 3561, 768, 3691, 822, 3787, 918, 1, 4202, 1333, 2, 4298, 1429, 4352, 1559, 4352, 1695, 1, 4352, 3840, 2, 4352, 4123, 4123, 4352, 3840, 4352, 1, 1280, 4352, 2, 997, 4352, 768, 4123, 768, 3840, 1, 768, 1280, 3, 0, 1280, 1024, 2, 1139, 1024, 1024, 1139, 1024, 1280, 1, 1024, 3840, 2, 1024, 3981, 1139, 4096, 1280, 4096, 1, 1280, 2944, 2, 1280, 2732, 1452, 2560, 1664, 2560, 1, 3456, 2560, 2, 3668, 2560, 3840, 2732, 3840, 2944, 1, 3840, 4096, 2, 3981, 4096, 4096, 3981, 4096, 3840, 1, 4096, 1695, 2, 4096, 1627, 4069, 1562, 4021, 1514, 1, 3606, 1099, 2, 3558, 1051, 3493, 1024, 3425, 1024, 1, 3328, 1024, 1, 3328, 1664, 2, 3328, 1876, 3156, 2048, 2944, 2048, 1, 1920, 2048, 2, 1708, 2048, 1536, 1876, 1536, 1664, 1, 1536, 1024, 1, 1280, 1024, 3, 0, 1792, 1024, 1, 1792, 1664, 2, 1792, 1735, 1849, 1792, 1920, 1792, 1, 2944, 1792, 2, 3015, 1792, 3072, 1735, 3072, 1664, 1, 3072, 1024, 1, 1792, 1024, 3, 0, 3584, 4096, 1, 3584, 2944, 2, 3584, 2873, 3527, 2816, 3456, 2816, 1, 1664, 2816, 2, 1593, 2816, 1536, 2873, 1536, 2944, 1, 1536, 4096, 1, 3584, 4096, 3],
    destructive: &[],
};

static SAVE_COPY_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2688, 1664, 2, 2688, 1593, 2745, 1536, 2816, 1536, 2, 2887, 1536, 2944, 1593, 2944, 1664, 1, 2944, 2176, 1, 3456, 2176, 2, 3527, 2176, 3584, 2233, 3584, 2304, 2, 3584, 2375, 3527, 2432, 3456, 2432, 1, 2944, 2432, 1, 2944, 2944, 2, 2944, 3015, 2887, 3072, 2816, 3072, 2, 2745, 3072, 2688, 3015, 2688, 2944, 1, 2688, 2432, 1, 2176, 2432, 2, 2105, 2432, 2048, 2375, 2048, 2304, 2, 2048, 2233, 2105, 2176, 2176, 2176, 1, 2688, 2176, 1, 2688, 1664, 3, 0, 3968, 512, 2, 4321, 512, 4608, 799, 4608, 1152, 1, 4608, 3456, 2, 4608, 3809, 4321, 4096, 3968, 4096, 1, 1664, 4096, 2, 1311, 4096, 1024, 3809, 1024, 3456, 1, 1024, 1152, 2, 1024, 799, 1311, 512, 1664, 512, 1, 3968, 512, 3, 0, 4352, 1152, 2, 4352, 940, 4180, 768, 3968, 768, 1, 1664, 768, 2, 1452, 768, 1280, 940, 1280, 1152, 1, 1280, 3456, 2, 1280, 3668, 1452, 3840, 1664, 3840, 1, 3968, 3840, 2, 4180, 3840, 4352, 3668, 4352, 3456, 1, 4352, 1152, 3, 0, 3200, 4608, 2, 3444, 4608, 3665, 4510, 3827, 4352, 1, 1408, 4352, 2, 1055, 4352, 768, 4065, 768, 3712, 1, 768, 1293, 2, 610, 1455, 512, 1676, 512, 1920, 1, 512, 3712, 2, 512, 4207, 913, 4608, 1408, 4608, 1, 3200, 4608, 3],
    destructive: &[],
};

static SCALES_16: Outline = Outline {
    grid: 16,
    ink: &[0, 3456, 512, 2, 3527, 512, 3584, 569, 3584, 640, 2, 3584, 711, 3527, 768, 3456, 768, 1, 3389, 768, 1, 3831, 1872, 2, 3837, 1888, 3840, 1904, 3840, 1920, 2, 3840, 2273, 3553, 2560, 3200, 2560, 2, 2847, 2560, 2560, 2273, 2560, 1920, 2, 2560, 1904, 2563, 1888, 2569, 1872, 1, 3011, 768, 1, 2176, 768, 1, 2176, 2816, 1, 2944, 2816, 2, 3156, 2816, 3328, 2988, 3328, 3200, 2, 3328, 3412, 3156, 3584, 2944, 3584, 1, 1152, 3584, 2, 940, 3584, 768, 3412, 768, 3200, 2, 768, 2988, 940, 2816, 1152, 2816, 1, 1920, 2816, 1, 1920, 768, 1, 1085, 768, 1, 1527, 1872, 2, 1533, 1888, 1536, 1904, 1536, 1920, 2, 1536, 2273, 1249, 2560, 896, 2560, 2, 543, 2560, 256, 2273, 256, 1920, 2, 256, 1904, 259, 1888, 265, 1872, 1, 707, 768, 1, 640, 768, 2, 569, 768, 512, 711, 512, 640, 2, 512, 569, 569, 512, 640, 512, 1, 3456, 512, 3, 0, 1152, 3072, 2, 1081, 3072, 1024, 3129, 1024, 3200, 2, 1024, 3271, 1081, 3328, 1152, 3328, 1, 2944, 3328, 2, 3015, 3328, 3072, 3271, 3072, 3200, 2, 3072, 3129, 3015, 3072, 2944, 3072, 1, 1152, 3072, 3, 0, 534, 2048, 2, 587, 2197, 729, 2304, 896, 2304, 2, 1063, 2304, 1205, 2197, 1258, 2048, 1, 534, 2048, 3, 0, 2838, 2048, 2, 2891, 2197, 3033, 2304, 3200, 2304, 2, 3367, 2304, 3509, 2197, 3562, 2048, 1, 2838, 2048, 3, 0, 573, 1792, 1, 1219, 1792, 1, 896, 984, 1, 573, 1792, 3, 0, 2877, 1792, 1, 3523, 1792, 1, 3200, 984, 1, 2877, 1792, 3],
    destructive: &[],
};

static SCALES_20: Outline = Outline {
    grid: 20,
    ink: &[0, 896, 768, 2, 825, 768, 768, 825, 768, 896, 2, 768, 967, 825, 1024, 896, 1024, 1, 1088, 1024, 1, 532, 2359, 2, 519, 2389, 511, 2425, 513, 2463, 2, 529, 2873, 866, 3200, 1280, 3200, 2, 1694, 3200, 2031, 2873, 2047, 2463, 2, 2049, 2425, 2041, 2389, 2028, 2359, 1, 1472, 1024, 1, 2432, 1024, 1, 2432, 3584, 1, 1536, 3584, 2, 1253, 3584, 1024, 3813, 1024, 4096, 2, 1024, 4379, 1253, 4608, 1536, 4608, 1, 3584, 4608, 2, 3867, 4608, 4096, 4379, 4096, 4096, 2, 4096, 3813, 3867, 3584, 3584, 3584, 1, 2688, 3584, 1, 2688, 1024, 1, 3648, 1024, 1, 3092, 2359, 2, 3079, 2389, 3071, 2425, 3073, 2463, 2, 3089, 2873, 3426, 3200, 3840, 3200, 2, 4254, 3200, 4591, 2873, 4607, 2463, 2, 4609, 2425, 4601, 2389, 4588, 2359, 1, 4032, 1024, 1, 4224, 1024, 2, 4295, 1024, 4352, 967, 4352, 896, 2, 4352, 825, 4295, 768, 4224, 768, 1, 896, 768, 3, 0, 1280, 2944, 2, 1041, 2944, 841, 2781, 784, 2560, 1, 1776, 2560, 2, 1719, 2781, 1519, 2944, 1280, 2944, 3, 0, 1280, 1229, 1, 1728, 2304, 1, 832, 2304, 1, 1280, 1229, 3, 0, 1536, 3840, 1, 3584, 3840, 2, 3725, 3840, 3840, 3955, 3840, 4096, 2, 3840, 4237, 3725, 4352, 3584, 4352, 1, 1536, 4352, 2, 1395, 4352, 1280, 4237, 1280, 4096, 2, 1280, 3955, 1395, 3840, 1536, 3840, 3, 0, 4288, 2304, 1, 3392, 2304, 1, 3840, 1229, 1, 4288, 2304, 3, 0, 3344, 2560, 1, 4336, 2560, 2, 4279, 2781, 4079, 2944, 3840, 2944, 2, 3601, 2944, 3401, 2781, 3344, 2560, 3],
    destructive: &[],
};

static SCAN_OBJECT_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1152, 768, 2, 940, 768, 768, 940, 768, 1152, 1, 768, 1664, 2, 768, 1735, 711, 1792, 640, 1792, 2, 569, 1792, 512, 1735, 512, 1664, 1, 512, 1152, 2, 512, 799, 799, 512, 1152, 512, 1, 1664, 512, 2, 1735, 512, 1792, 569, 1792, 640, 2, 1792, 711, 1735, 768, 1664, 768, 1, 1152, 768, 3, 0, 1152, 4352, 2, 940, 4352, 768, 4180, 768, 3968, 1, 768, 3456, 2, 768, 3385, 711, 3328, 640, 3328, 2, 569, 3328, 512, 3385, 512, 3456, 1, 512, 3968, 2, 512, 4321, 799, 4608, 1152, 4608, 1, 1664, 4608, 2, 1735, 4608, 1792, 4551, 1792, 4480, 2, 1792, 4409, 1735, 4352, 1664, 4352, 1, 1152, 4352, 3, 0, 4352, 1152, 2, 4352, 940, 4180, 768, 3968, 768, 1, 3456, 768, 2, 3385, 768, 3328, 711, 3328, 640, 2, 3328, 569, 3385, 512, 3456, 512, 1, 3968, 512, 2, 4321, 512, 4608, 799, 4608, 1152, 1, 4608, 1664, 2, 4608, 1735, 4551, 1792, 4480, 1792, 2, 4409, 1792, 4352, 1735, 4352, 1664, 1, 4352, 1152, 3, 0, 3968, 4352, 2, 4180, 4352, 4352, 4180, 4352, 3968, 1, 4352, 3456, 2, 4352, 3385, 4409, 3328, 4480, 3328, 2, 4551, 3328, 4608, 3385, 4608, 3456, 1, 4608, 3968, 2, 4608, 4321, 4321, 4608, 3968, 4608, 1, 3456, 4608, 2, 3385, 4608, 3328, 4551, 3328, 4480, 2, 3328, 4409, 3385, 4352, 3456, 4352, 1, 3968, 4352, 3, 0, 2244, 1767, 2, 2397, 1547, 2723, 1547, 2876, 1767, 1, 3539, 2725, 2, 3716, 2980, 3533, 3328, 3223, 3328, 1, 1897, 3328, 2, 1587, 3328, 1405, 2980, 1581, 2725, 1, 2244, 1767, 3, 0, 2665, 1913, 2, 2614, 1839, 2506, 1839, 2455, 1913, 1, 1791, 2871, 2, 1733, 2956, 1793, 3072, 1897, 3072, 1, 3223, 3072, 2, 3327, 3072, 3387, 2956, 3329, 2871, 1, 2665, 1913, 3],
    destructive: &[],
};

static SCAN_TEXT_16: Outline = Outline {
    grid: 16,
    ink: &[0, 896, 512, 2, 684, 512, 512, 684, 512, 896, 1, 512, 1152, 2, 512, 1223, 455, 1280, 384, 1280, 2, 313, 1280, 256, 1223, 256, 1152, 1, 256, 896, 2, 256, 543, 543, 256, 896, 256, 1, 1152, 256, 2, 1223, 256, 1280, 313, 1280, 384, 2, 1280, 455, 1223, 512, 1152, 512, 1, 896, 512, 3, 0, 896, 3584, 2, 684, 3584, 512, 3412, 512, 3200, 1, 512, 2944, 2, 512, 2873, 455, 2816, 384, 2816, 2, 313, 2816, 256, 2873, 256, 2944, 1, 256, 3200, 2, 256, 3553, 543, 3840, 896, 3840, 1, 1152, 3840, 2, 1223, 3840, 1280, 3783, 1280, 3712, 2, 1280, 3641, 1223, 3584, 1152, 3584, 1, 896, 3584, 3, 0, 3584, 896, 2, 3584, 684, 3412, 512, 3200, 512, 1, 2944, 512, 2, 2873, 512, 2816, 455, 2816, 384, 2, 2816, 313, 2873, 256, 2944, 256, 1, 3200, 256, 2, 3553, 256, 3840, 543, 3840, 896, 1, 3840, 1152, 2, 3840, 1223, 3783, 1280, 3712, 1280, 2, 3641, 1280, 3584, 1223, 3584, 1152, 1, 3584, 896, 3, 0, 3200, 3584, 2, 3412, 3584, 3584, 3412, 3584, 3200, 1, 3584, 2944, 2, 3584, 2873, 3641, 2816, 3712, 2816, 2, 3783, 2816, 3840, 2873, 3840, 2944, 1, 3840, 3200, 2, 3840, 3553, 3553, 3840, 3200, 3840, 1, 2944, 3840, 2, 2873, 3840, 2816, 3783, 2816, 3712, 2, 2816, 3641, 2873, 3584, 2944, 3584, 1, 3200, 3584, 3, 0, 1152, 2048, 2, 1152, 1977, 1209, 1920, 1280, 1920, 1, 2816, 1920, 2, 2887, 1920, 2944, 1977, 2944, 2048, 2, 2944, 2119, 2887, 2176, 2816, 2176, 1, 1280, 2176, 2, 1209, 2176, 1152, 2119, 1152, 2048, 3, 0, 1280, 2560, 2, 1209, 2560, 1152, 2617, 1152, 2688, 2, 1152, 2759, 1209, 2816, 1280, 2816, 1, 2176, 2816, 2, 2247, 2816, 2304, 2759, 2304, 2688, 2, 2304, 2617, 2247, 2560, 2176, 2560, 1, 1280, 2560, 3, 0, 1152, 1408, 2, 1152, 1337, 1209, 1280, 1280, 1280, 1, 2816, 1280, 2, 2887, 1280, 2944, 1337, 2944, 1408, 2, 2944, 1479, 2887, 1536, 2816, 1536, 1, 1280, 1536, 2, 1209, 1536, 1152, 1479, 1152, 1408, 3],
    destructive: &[],
};

static SCAN_TEXT_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1152, 768, 2, 940, 768, 768, 940, 768, 1152, 1, 768, 1664, 2, 768, 1735, 711, 1792, 640, 1792, 2, 569, 1792, 512, 1735, 512, 1664, 1, 512, 1152, 2, 512, 799, 799, 512, 1152, 512, 1, 1664, 512, 2, 1735, 512, 1792, 569, 1792, 640, 2, 1792, 711, 1735, 768, 1664, 768, 1, 1152, 768, 3, 0, 1152, 4352, 2, 940, 4352, 768, 4180, 768, 3968, 1, 768, 3456, 2, 768, 3385, 711, 3328, 640, 3328, 2, 569, 3328, 512, 3385, 512, 3456, 1, 512, 3968, 2, 512, 4321, 799, 4608, 1152, 4608, 1, 1664, 4608, 2, 1735, 4608, 1792, 4551, 1792, 4480, 2, 1792, 4409, 1735, 4352, 1664, 4352, 1, 1152, 4352, 3, 0, 4352, 1152, 2, 4352, 940, 4180, 768, 3968, 768, 1, 3456, 768, 2, 3385, 768, 3328, 711, 3328, 640, 2, 3328, 569, 3385, 512, 3456, 512, 1, 3968, 512, 2, 4321, 512, 4608, 799, 4608, 1152, 1, 4608, 1664, 2, 4608, 1735, 4551, 1792, 4480, 1792, 2, 4409, 1792, 4352, 1735, 4352, 1664, 1, 4352, 1152, 3, 0, 3968, 4352, 2, 4180, 4352, 4352, 4180, 4352, 3968, 1, 4352, 3456, 2, 4352, 3385, 4409, 3328, 4480, 3328, 2, 4551, 3328, 4608, 3385, 4608, 3456, 1, 4608, 3968, 2, 4608, 4321, 4321, 4608, 3968, 4608, 1, 3456, 4608, 2, 3385, 4608, 3328, 4551, 3328, 4480, 2, 3328, 4409, 3385, 4352, 3456, 4352, 1, 3968, 4352, 3, 0, 1664, 1536, 2, 1593, 1536, 1536, 1593, 1536, 1664, 2, 1536, 1735, 1593, 1792, 1664, 1792, 1, 3456, 1792, 2, 3527, 1792, 3584, 1735, 3584, 1664, 2, 3584, 1593, 3527, 1536, 3456, 1536, 1, 1664, 1536, 3, 0, 1664, 2304, 2, 1593, 2304, 1536, 2361, 1536, 2432, 2, 1536, 2503, 1593, 2560, 1664, 2560, 1, 3456, 2560, 2, 3527, 2560, 3584, 2503, 3584, 2432, 2, 3584, 2361, 3527, 2304, 3456, 2304, 1, 1664, 2304, 3, 0, 1536, 3200, 2, 1536, 3129, 1593, 3072, 1664, 3072, 1, 2688, 3072, 2, 2759, 3072, 2816, 3129, 2816, 3200, 2, 2816, 3271, 2759, 3328, 2688, 3328, 1, 1664, 3328, 2, 1593, 3328, 1536, 3271, 1536, 3200, 3],
    destructive: &[],
};

static SCAN_TEXT_32: Outline = Outline {
    grid: 32,
    ink: &[0, 768, 5376, 2, 909, 5376, 1024, 5491, 1024, 5632, 1, 1024, 6528, 2, 1024, 6881, 1311, 7168, 1664, 7168, 1, 2560, 7168, 2, 2701, 7168, 2816, 7283, 2816, 7424, 2, 2816, 7565, 2701, 7680, 2560, 7680, 1, 1664, 7680, 2, 1028, 7680, 512, 7164, 512, 6528, 1, 512, 5632, 2, 512, 5491, 627, 5376, 768, 5376, 3, 0, 7424, 5376, 2, 7565, 5376, 7680, 5491, 7680, 5632, 1, 7680, 6528, 2, 7680, 7164, 7164, 7680, 6528, 7680, 1, 5632, 7680, 2, 5491, 7680, 5376, 7565, 5376, 7424, 2, 5376, 7283, 5491, 7168, 5632, 7168, 1, 6528, 7168, 2, 6881, 7168, 7168, 6881, 7168, 6528, 1, 7168, 5632, 2, 7168, 5491, 7283, 5376, 7424, 5376, 3, 0, 4352, 5376, 2, 4493, 5376, 4608, 5491, 4608, 5632, 2, 4608, 5773, 4493, 5888, 4352, 5888, 1, 2560, 5888, 2, 2419, 5888, 2304, 5773, 2304, 5632, 2, 2304, 5491, 2419, 5376, 2560, 5376, 1, 4352, 5376, 3, 0, 5632, 3840, 2, 5773, 3840, 5888, 3955, 5888, 4096, 2, 5888, 4237, 5773, 4352, 5632, 4352, 1, 2560, 4352, 2, 2419, 4352, 2304, 4237, 2304, 4096, 2, 2304, 3955, 2419, 3840, 2560, 3840, 1, 5632, 3840, 3, 0, 2560, 512, 2, 2701, 512, 2816, 627, 2816, 768, 2, 2816, 909, 2701, 1024, 2560, 1024, 1, 1664, 1024, 2, 1311, 1024, 1024, 1311, 1024, 1664, 1, 1024, 2560, 2, 1024, 2701, 909, 2816, 768, 2816, 2, 627, 2816, 512, 2701, 512, 2560, 1, 512, 1664, 2, 512, 1028, 1028, 512, 1664, 512, 1, 2560, 512, 3, 0, 5632, 2304, 2, 5773, 2304, 5888, 2419, 5888, 2560, 2, 5888, 2701, 5773, 2816, 5632, 2816, 1, 2560, 2816, 2, 2419, 2816, 2304, 2701, 2304, 2560, 2, 2304, 2419, 2419, 2304, 2560, 2304, 1, 5632, 2304, 3, 0, 6528, 512, 2, 7164, 512, 7680, 1028, 7680, 1664, 1, 7680, 2560, 2, 7680, 2701, 7565, 2816, 7424, 2816, 2, 7283, 2816, 7168, 2701, 7168, 2560, 1, 7168, 1664, 2, 7168, 1311, 6881, 1024, 6528, 1024, 1, 5632, 1024, 2, 5491, 1024, 5376, 909, 5376, 768, 2, 5376, 627, 5491, 512, 5632, 512, 1, 6528, 512, 3],
    destructive: &[],
};

static SEARCH_16: Outline = Outline {
    grid: 16,
    ink: &[0, 2821, 3002, 2, 2577, 3206, 2263, 3328, 1920, 3328, 2, 1142, 3328, 512, 2698, 512, 1920, 2, 512, 1142, 1142, 512, 1920, 512, 2, 2698, 512, 3328, 1142, 3328, 1920, 2, 3328, 2263, 3206, 2577, 3002, 2821, 1, 3802, 3621, 2, 3852, 3671, 3852, 3753, 3802, 3803, 2, 3753, 3852, 3671, 3852, 3621, 3803, 1, 2821, 3002, 3, 0, 3072, 1920, 2, 3072, 1284, 2556, 768, 1920, 768, 2, 1284, 768, 768, 1284, 768, 1920, 2, 768, 2556, 1284, 3072, 1920, 3072, 2, 2556, 3072, 3072, 2556, 3072, 1920, 3],
    destructive: &[],
};

static SEARCH_20: Outline = Outline {
    grid: 20,
    ink: &[0, 3515, 3696, 2, 3224, 3945, 2845, 4096, 2432, 4096, 2, 1513, 4096, 768, 3351, 768, 2432, 2, 768, 1513, 1513, 768, 2432, 768, 2, 3351, 768, 4096, 1513, 4096, 2432, 2, 4096, 2845, 3945, 3224, 3696, 3515, 1, 4570, 4390, 2, 4620, 4439, 4620, 4521, 4570, 4571, 2, 4526, 4615, 4457, 4620, 4407, 4585, 1, 4389, 4571, 1, 3515, 3696, 3, 0, 3333, 3514, 2, 3399, 3459, 3459, 3399, 3514, 3333, 2, 3718, 3089, 3840, 2775, 3840, 2432, 2, 3840, 1654, 3210, 1024, 2432, 1024, 2, 1654, 1024, 1024, 1654, 1024, 2432, 2, 1024, 3210, 1654, 3840, 2432, 3840, 2, 2775, 3840, 3089, 3718, 3333, 3514, 3],
    destructive: &[],
};

static SEARCH_32: Outline = Outline {
    grid: 32,
    ink: &[0, 5605, 5967, 2, 5093, 6397, 4433, 6656, 3712, 6656, 2, 2086, 6656, 768, 5338, 768, 3712, 2, 768, 2086, 2086, 768, 3712, 768, 2, 5338, 768, 6656, 2086, 6656, 3712, 2, 6656, 4436, 6395, 5099, 5961, 5612, 2, 5963, 5609, 5965, 5607, 5967, 5605, 1, 7605, 7243, 2, 7705, 7343, 7705, 7505, 7605, 7605, 2, 7505, 7705, 7343, 7705, 7243, 7605, 1, 5605, 5967, 3, 0, 6144, 3712, 2, 6144, 2369, 5055, 1280, 3712, 1280, 2, 2369, 1280, 1280, 2369, 1280, 3712, 2, 1280, 5055, 2369, 6144, 3712, 6144, 2, 5055, 6144, 6144, 5055, 6144, 3712, 3],
    destructive: &[],
};

static SELECT_ALL_ON_16: Outline = Outline {
    grid: 16,
    ink: &[0, 2523, 1499, 2, 2572, 1449, 2572, 1367, 2523, 1317, 2, 2473, 1268, 2391, 1268, 2341, 1317, 1, 1664, 1995, 1, 1371, 1701, 2, 1321, 1652, 1239, 1652, 1189, 1701, 2, 1140, 1751, 1140, 1833, 1189, 1883, 1, 1573, 2267, 2, 1623, 2316, 1705, 2316, 1755, 2267, 1, 2523, 1499, 3, 0, 512, 1152, 2, 512, 799, 799, 512, 1152, 512, 1, 2432, 512, 2, 2785, 512, 3072, 799, 3072, 1152, 1, 3072, 2432, 2, 3072, 2785, 2785, 3072, 2432, 3072, 1, 1152, 3072, 2, 799, 3072, 512, 2785, 512, 2432, 1, 512, 1152, 3, 0, 1152, 768, 2, 940, 768, 768, 940, 768, 1152, 1, 768, 2432, 2, 768, 2644, 940, 2816, 1152, 2816, 1, 2432, 2816, 2, 2644, 2816, 2816, 2644, 2816, 2432, 1, 2816, 1152, 2, 2816, 940, 2644, 768, 2432, 768, 1, 1152, 768, 3, 0, 1792, 3584, 2, 1583, 3584, 1397, 3483, 1280, 3328, 1, 2432, 3328, 2, 2927, 3328, 3328, 2927, 3328, 2432, 1, 3328, 1024, 2, 3483, 1141, 3584, 1327, 3584, 1536, 1, 3584, 2432, 2, 3584, 3068, 3068, 3584, 2432, 3584, 1, 1792, 3584, 3],
    destructive: &[],
};

static SELECT_ALL_ON_20: Outline = Outline {
    grid: 20,
    ink: &[0, 3156, 1696, 2, 3209, 1742, 3215, 1823, 3168, 1876, 1, 2272, 2900, 2, 2249, 2927, 2216, 2943, 2180, 2944, 2, 2145, 2945, 2111, 2932, 2085, 2907, 1, 1573, 2395, 2, 1524, 2345, 1524, 2263, 1573, 2213, 2, 1623, 2164, 1705, 2164, 1755, 2213, 1, 2170, 2629, 1, 2976, 1708, 2, 3022, 1655, 3103, 1649, 3156, 1696, 3, 0, 768, 1536, 2, 768, 1112, 1112, 768, 1536, 768, 1, 3072, 768, 2, 3496, 768, 3840, 1112, 3840, 1536, 1, 3840, 3072, 2, 3840, 3496, 3496, 3840, 3072, 3840, 1, 1536, 3840, 2, 1112, 3840, 768, 3496, 768, 3072, 1, 768, 1536, 3, 0, 1536, 1024, 2, 1253, 1024, 1024, 1253, 1024, 1536, 1, 1024, 3072, 2, 1024, 3355, 1253, 3584, 1536, 3584, 1, 3072, 3584, 2, 3355, 3584, 3584, 3355, 3584, 3072, 1, 3584, 1536, 2, 3584, 1253, 3355, 1024, 3072, 1024, 1, 1536, 1024, 3, 0, 1473, 4096, 2, 1614, 4253, 1818, 4352, 2045, 4352, 1, 3197, 4352, 2, 3834, 4352, 4349, 3836, 4349, 3200, 1, 4349, 2048, 2, 4349, 1822, 4251, 1618, 4096, 1478, 1, 4096, 2816, 2, 4096, 2842, 4095, 2867, 4093, 2892, 1, 4093, 3200, 2, 4093, 3695, 3692, 4096, 3197, 4096, 1, 2830, 4096, 2, 2825, 4096, 2820, 4096, 2816, 4096, 1, 1473, 4096, 3],
    destructive: &[],
};

static SETTINGS_16: Outline = Outline {
    grid: 16,
    ink: &[0, 2048, 1536, 2, 1765, 1536, 1536, 1765, 1536, 2048, 2, 1536, 2331, 1765, 2560, 2048, 2560, 2, 2331, 2560, 2560, 2331, 2560, 2048, 2, 2560, 1765, 2331, 1536, 2048, 1536, 3, 0, 1792, 2048, 2, 1792, 1907, 1907, 1792, 2048, 1792, 2, 2189, 1792, 2304, 1907, 2304, 2048, 2, 2304, 2189, 2189, 2304, 2048, 2304, 2, 1907, 2304, 1792, 2189, 1792, 2048, 3, 0, 2718, 1126, 2, 2620, 1144, 2525, 1079, 2507, 981, 1, 2441, 618, 2, 2434, 582, 2406, 554, 2370, 546, 2, 2265, 524, 2157, 512, 2048, 512, 2, 1939, 512, 1831, 524, 1725, 546, 2, 1689, 554, 1662, 582, 1655, 618, 1, 1589, 981, 2, 1587, 990, 1584, 1000, 1581, 1009, 2, 1547, 1103, 1444, 1152, 1349, 1118, 1, 1001, 994, 2, 967, 982, 928, 992, 903, 1019, 2, 758, 1179, 647, 1369, 580, 1575, 2, 569, 1610, 580, 1648, 608, 1672, 1, 890, 1910, 2, 898, 1917, 905, 1924, 911, 1931, 2, 976, 2007, 966, 2121, 890, 2186, 1, 608, 2424, 2, 580, 2448, 569, 2486, 580, 2521, 2, 647, 2727, 758, 2917, 903, 3077, 2, 928, 3104, 967, 3114, 1001, 3102, 1, 1349, 2978, 2, 1359, 2974, 1368, 2972, 1378, 2970, 2, 1476, 2952, 1571, 3017, 1589, 3115, 1, 1655, 3478, 2, 1662, 3514, 1689, 3542, 1725, 3550, 2, 1831, 3572, 1939, 3583, 2048, 3583, 2, 2157, 3583, 2265, 3572, 2370, 3550, 2, 2406, 3542, 2434, 3514, 2441, 3478, 1, 2507, 3115, 2, 2509, 3106, 2512, 3096, 2515, 3087, 2, 2549, 2993, 2652, 2944, 2747, 2978, 1, 3095, 3102, 2, 3129, 3114, 3168, 3104, 3193, 3077, 2, 3338, 2917, 3449, 2727, 3516, 2521, 2, 3527, 2486, 3516, 2448, 3488, 2424, 1, 3206, 2186, 2, 3198, 2179, 3191, 2172, 3185, 2165, 2, 3120, 2089, 3130, 1975, 3206, 1910, 1, 3488, 1672, 2, 3516, 1648, 3527, 1610, 3516, 1575, 2, 3449, 1369, 3338, 1179, 3193, 1019, 2, 3168, 992, 3129, 982, 3095, 994, 1, 2747, 1118, 2, 2737, 1122, 2728, 1124, 2718, 1126, 3, 0, 1024, 1274, 1, 1263, 1360, 2, 1490, 1440, 1740, 1323, 1822, 1096, 2, 1830, 1073, 1836, 1050, 1841, 1027, 1, 1886, 779, 2, 1939, 772, 1993, 768, 2048, 768, 2, 2103, 768, 2157, 772, 2210, 779, 1, 2255, 1027, 2, 2299, 1265, 2527, 1421, 2764, 1378, 2, 2787, 1374, 2810, 1367, 2833, 1360, 1, 3072, 1274, 2, 3138, 1360, 3192, 1453, 3234, 1552, 1, 3041, 1715, 2, 2856, 1871, 2833, 2147, 2990, 2331, 2, 3006, 2349, 3023, 2366, 3041, 2381, 1, 3234, 2544, 2, 3192, 2643, 3138, 2736, 3072, 2822, 1, 2833, 2736, 2, 2606, 2656, 2356, 2773, 2274, 3000, 2, 2266, 3023, 2260, 3046, 2255, 3069, 1, 2210, 3317, 2, 2157, 3324, 2103, 3327, 2048, 3327, 2, 1993, 3327, 1939, 3324, 1886, 3317, 1, 1841, 3069, 2, 1797, 2831, 1569, 2675, 1332, 2718, 2, 1309, 2722, 1286, 2728, 1263, 2736, 1, 1024, 2822, 2, 958, 2736, 904, 2643, 862, 2544, 1, 1055, 2381, 2, 1240, 2225, 1263, 1949, 1106, 1765, 2, 1090, 1747, 1073, 1730, 1055, 1715, 1, 862, 1552, 2, 904, 1453, 958, 1360, 1024, 1274, 3],
    destructive: &[],
};

static SETTINGS_20: Outline = Outline {
    grid: 20,
    ink: &[0, 489, 1890, 2, 584, 1598, 739, 1329, 945, 1102, 2, 980, 1063, 1034, 1050, 1083, 1067, 1, 1574, 1243, 2, 1707, 1290, 1854, 1221, 1901, 1088, 2, 1906, 1075, 1910, 1061, 1912, 1047, 1, 2006, 534, 2, 2015, 483, 2054, 442, 2105, 432, 2, 2253, 400, 2406, 384, 2560, 384, 2, 2714, 384, 2866, 400, 3015, 432, 2, 3066, 442, 3105, 483, 3114, 534, 1, 3208, 1047, 2, 3233, 1187, 3367, 1279, 3506, 1253, 2, 3519, 1251, 3533, 1247, 3546, 1243, 1, 4037, 1067, 2, 4086, 1050, 4140, 1063, 4175, 1102, 2, 4381, 1329, 4536, 1598, 4631, 1890, 2, 4647, 1939, 4632, 1993, 4592, 2027, 1, 4194, 2365, 2, 4086, 2456, 4073, 2618, 4164, 2726, 2, 4173, 2736, 4183, 2746, 4194, 2755, 1, 4592, 3093, 2, 4632, 3127, 4647, 3181, 4631, 3230, 2, 4536, 3522, 4381, 3791, 4175, 4018, 2, 4140, 4057, 4086, 4070, 4037, 4053, 1, 3546, 3877, 2, 3413, 3830, 3266, 3899, 3219, 4032, 2, 3214, 4045, 3210, 4059, 3208, 4073, 1, 3114, 4586, 2, 3105, 4637, 3066, 4678, 3015, 4688, 2, 2866, 4720, 2714, 4736, 2560, 4736, 2, 2406, 4736, 2253, 4720, 2105, 4688, 2, 2054, 4678, 2015, 4637, 2006, 4586, 1, 1912, 4073, 2, 1887, 3933, 1753, 3841, 1614, 3867, 2, 1601, 3869, 1587, 3873, 1574, 3877, 1, 1083, 4053, 2, 1034, 4070, 980, 4057, 945, 4018, 2, 739, 3791, 584, 3522, 489, 3230, 2, 473, 3181, 489, 3127, 528, 3093, 1, 926, 2755, 2, 1034, 2664, 1047, 2502, 956, 2394, 2, 947, 2384, 937, 2374, 926, 2365, 1, 528, 2027, 2, 489, 1993, 473, 1939, 489, 1890, 3, 0, 761, 1889, 1, 1092, 2170, 2, 1113, 2188, 1133, 2207, 1151, 2229, 2, 1334, 2444, 1307, 2767, 1092, 2950, 1, 761, 3231, 2, 835, 3432, 943, 3618, 1079, 3782, 1, 1488, 3636, 2, 1514, 3627, 1541, 3620, 1568, 3615, 2, 1847, 3564, 2113, 3748, 2164, 4027, 1, 2242, 4454, 2, 2346, 4471, 2453, 4480, 2560, 4480, 2, 2668, 4480, 2774, 4471, 2878, 4454, 1, 2956, 4027, 2, 2961, 3999, 2968, 3972, 2978, 3946, 2, 3073, 3680, 3366, 3541, 3632, 3636, 1, 4041, 3782, 2, 4177, 3618, 4285, 3432, 4359, 3231, 1, 4028, 2950, 2, 4007, 2932, 3987, 2913, 3969, 2891, 2, 3786, 2676, 3813, 2353, 4028, 2170, 1, 4359, 1889, 2, 4285, 1688, 4177, 1502, 4041, 1338, 1, 3632, 1484, 2, 3606, 1493, 3579, 1500, 3552, 1505, 2, 3274, 1556, 3007, 1372, 2956, 1093, 1, 2878, 666, 2, 2774, 649, 2668, 640, 2560, 640, 2, 2453, 640, 2346, 649, 2242, 666, 1, 2164, 1093, 2, 2159, 1121, 2152, 1148, 2142, 1174, 2, 2047, 1440, 1754, 1579, 1488, 1484, 1, 1079, 1338, 2, 943, 1502, 835, 1688, 761, 1889, 3, 0, 1920, 2560, 2, 1920, 2207, 2207, 1920, 2560, 1920, 2, 2914, 1920, 3200, 2207, 3200, 2560, 2, 3200, 2913, 2914, 3200, 2560, 3200, 2, 2207, 3200, 1920, 2913, 1920, 2560, 3, 0, 2176, 2560, 2, 2176, 2772, 2348, 2944, 2560, 2944, 2, 2772, 2944, 2944, 2772, 2944, 2560, 2, 2944, 2348, 2772, 2176, 2560, 2176, 2, 2348, 2176, 2176, 2348, 2176, 2560, 3],
    destructive: &[],
};

static SHARE_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1920, 512, 2, 1991, 512, 2048, 569, 2048, 640, 2, 2048, 711, 1991, 768, 1920, 768, 1, 1152, 768, 2, 940, 768, 768, 940, 768, 1152, 1, 768, 2944, 2, 768, 3156, 940, 3328, 1152, 3328, 1, 2944, 3328, 2, 3156, 3328, 3328, 3156, 3328, 2944, 1, 3328, 2432, 2, 3328, 2361, 3385, 2304, 3456, 2304, 2, 3527, 2304, 3584, 2361, 3584, 2432, 1, 3584, 2944, 2, 3584, 3297, 3297, 3584, 2944, 3584, 1, 1152, 3584, 2, 799, 3584, 512, 3297, 512, 2944, 1, 512, 1152, 2, 512, 799, 799, 512, 1152, 512, 1, 1920, 512, 3, 0, 2760, 269, 2, 2804, 248, 2856, 253, 2894, 283, 1, 4046, 1179, 2, 4078, 1203, 4096, 1241, 4096, 1280, 2, 4096, 1319, 4078, 1357, 4046, 1381, 1, 2894, 2277, 2, 2856, 2307, 2804, 2312, 2760, 2291, 2, 2716, 2270, 2688, 2225, 2688, 2176, 1, 2688, 1798, 2, 2117, 1857, 1760, 2304, 1563, 2668, 1, 1523, 2745, 2, 1496, 2798, 1436, 2826, 1379, 2812, 2, 1321, 2799, 1280, 2747, 1280, 2688, 2, 1280, 2156, 1413, 1679, 1674, 1331, 2, 1914, 1011, 2259, 807, 2688, 773, 1, 2688, 384, 2, 2688, 335, 2716, 290, 2760, 269, 3, 0, 2944, 896, 2, 2944, 967, 2887, 1024, 2816, 1024, 2, 2409, 1024, 2095, 1196, 1878, 1485, 2, 1741, 1668, 1641, 1901, 1586, 2171, 2, 1849, 1843, 2246, 1536, 2816, 1536, 2, 2887, 1536, 2944, 1593, 2944, 1664, 1, 2944, 1914, 1, 3759, 1280, 1, 2944, 645, 1, 2944, 896, 3],
    destructive: &[],
};

static SHARE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2432, 768, 2, 2503, 768, 2560, 825, 2560, 896, 2, 2560, 967, 2503, 1024, 2432, 1024, 1, 1536, 1024, 2, 1253, 1024, 1024, 1253, 1024, 1536, 1, 1024, 3584, 2, 1024, 3867, 1253, 4096, 1536, 4096, 1, 3584, 4096, 2, 3867, 4096, 4096, 3867, 4096, 3584, 1, 4096, 3200, 2, 4096, 3129, 4153, 3072, 4224, 3072, 2, 4295, 3072, 4352, 3129, 4352, 3200, 1, 4352, 3584, 2, 4352, 4008, 4008, 4352, 3584, 4352, 1, 1536, 4352, 2, 1112, 4352, 768, 4008, 768, 3584, 1, 768, 1536, 2, 768, 1112, 1112, 768, 1536, 768, 1, 2432, 768, 3, 0, 3404, 523, 2, 3450, 502, 3504, 511, 3542, 545, 1, 4822, 1697, 2, 4849, 1721, 4864, 1756, 4864, 1792, 2, 4864, 1828, 4849, 1863, 4822, 1887, 1, 3542, 3039, 2, 3504, 3073, 3450, 3081, 3404, 3061, 2, 3358, 3040, 3328, 2994, 3328, 2944, 1, 3328, 2391, 2, 2969, 2424, 2646, 2591, 2381, 2803, 2, 2121, 3011, 1926, 3255, 1819, 3439, 1, 1778, 3513, 2, 1752, 3566, 1692, 3594, 1634, 3580, 2, 1577, 3567, 1536, 3515, 1536, 3456, 2, 1536, 2932, 1634, 2359, 1925, 1914, 2, 2204, 1487, 2654, 1189, 3328, 1155, 1, 3328, 640, 1, 3329, 621, 2, 3336, 578, 3364, 541, 3404, 523, 3, 0, 3584, 1280, 2, 3584, 1351, 3527, 1408, 3456, 1408, 2, 2794, 1408, 2387, 1676, 2139, 2054, 2, 1964, 2322, 1864, 2653, 1820, 2997, 2, 1931, 2864, 2066, 2727, 2221, 2603, 2, 2545, 2343, 2970, 2129, 3456, 2129, 2, 3527, 2129, 3584, 2186, 3584, 2257, 1, 3584, 2656, 1, 4544, 1792, 1, 3584, 927, 1, 3584, 1280, 3],
    destructive: &[],
};

static SHIELD_16: Outline = Outline {
    grid: 16,
    ink: &[0, 2049, 3840, 2, 2036, 3840, 2024, 3840, 2011, 3835, 2, 1949, 3814, 512, 3343, 512, 2048, 1, 512, 934, 2, 512, 870, 561, 817, 622, 806, 2, 630, 806, 1370, 701, 1975, 279, 2, 2019, 248, 2077, 248, 2121, 279, 2, 2728, 704, 3466, 806, 3474, 806, 2, 3538, 814, 3584, 870, 3584, 934, 1, 3584, 2048, 2, 3584, 3343, 2147, 3814, 2085, 3835, 2, 2072, 3840, 2060, 3840, 2047, 3840, 1, 2049, 3840, 3, 0, 768, 1042, 1, 768, 2048, 2, 768, 3046, 1831, 3494, 2049, 3576, 2, 2267, 3494, 3330, 3046, 3330, 2048, 1, 3330, 1042, 2, 3100, 998, 2551, 865, 2049, 538, 2, 1547, 865, 999, 998, 768, 1042, 3],
    destructive: &[],
};

static SHIELD_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2489, 533, 2, 2532, 505, 2588, 505, 2631, 533, 2, 3127, 864, 3664, 1071, 4242, 1153, 2, 4305, 1162, 4352, 1216, 4352, 1280, 1, 4352, 2432, 2, 4352, 3428, 3761, 4155, 2606, 4599, 2, 2576, 4611, 2544, 4611, 2514, 4599, 2, 1359, 4155, 768, 3428, 768, 2432, 1, 768, 1280, 2, 768, 1216, 815, 1162, 878, 1153, 2, 1456, 1071, 1993, 864, 2489, 533, 3, 0, 2457, 857, 2, 2010, 1125, 1532, 1303, 1024, 1390, 1, 1024, 2432, 2, 1024, 3300, 1528, 3933, 2560, 4343, 2, 3592, 3933, 4096, 3300, 4096, 2432, 1, 4096, 1390, 2, 3588, 1303, 3110, 1125, 2663, 857, 1, 2560, 793, 1, 2457, 857, 3],
    destructive: &[],
};

static SHIELD_QUESTION_16: Outline = Outline {
    grid: 16,
    ink: &[0, 2049, 3840, 1, 2047, 3840, 1, 2048, 3840, 1, 2049, 3840, 3, 0, 1975, 279, 2, 2019, 248, 2077, 248, 2121, 279, 2, 2727, 703, 3462, 806, 3474, 806, 2, 3538, 814, 3584, 870, 3584, 934, 1, 3584, 2048, 2, 3584, 3343, 2148, 3814, 2085, 3835, 2, 2073, 3840, 2060, 3840, 2048, 3840, 2, 2036, 3840, 2023, 3840, 2011, 3835, 2, 1948, 3814, 512, 3343, 512, 2048, 1, 512, 934, 2, 512, 870, 561, 817, 622, 806, 2, 634, 806, 1372, 700, 1975, 279, 3, 0, 2049, 537, 2, 1547, 865, 999, 998, 768, 1042, 1, 768, 2048, 2, 768, 3046, 1831, 3494, 2049, 3576, 2, 2267, 3494, 3330, 3046, 3330, 2048, 1, 3330, 1042, 2, 3100, 998, 2551, 865, 2049, 537, 3, 0, 2048, 2688, 2, 2154, 2688, 2240, 2774, 2240, 2880, 2, 2240, 2986, 2154, 3072, 2048, 3072, 2, 1942, 3072, 1856, 2986, 1856, 2880, 2, 1856, 2774, 1942, 2688, 2048, 2688, 3, 0, 2048, 1024, 2, 2331, 1024, 2560, 1253, 2560, 1536, 2, 2560, 1653, 2528, 1742, 2477, 1815, 2, 2431, 1879, 2368, 1933, 2329, 1971, 2, 2285, 2013, 2250, 2052, 2224, 2108, 2, 2197, 2163, 2176, 2243, 2176, 2368, 2, 2176, 2439, 2119, 2496, 2048, 2496, 2, 1977, 2496, 1920, 2439, 1920, 2368, 2, 1920, 2213, 1947, 2094, 1992, 1998, 2, 2038, 1902, 2099, 1837, 2151, 1786, 2, 2208, 1732, 2241, 1706, 2267, 1668, 2, 2288, 1638, 2304, 1601, 2304, 1536, 2, 2304, 1395, 2189, 1280, 2048, 1280, 2, 1907, 1280, 1792, 1395, 1792, 1536, 2, 1792, 1607, 1735, 1664, 1664, 1664, 2, 1593, 1664, 1536, 1607, 1536, 1536, 2, 1536, 1253, 1765, 1024, 2048, 1024, 3],
    destructive: &[],
};

static SHIELD_QUESTION_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2489, 533, 2, 2532, 505, 2588, 505, 2631, 533, 2, 3127, 864, 3664, 1071, 4242, 1153, 2, 4305, 1162, 4352, 1216, 4352, 1280, 1, 4352, 2432, 2, 4352, 3428, 3761, 4155, 2606, 4599, 2, 2576, 4611, 2544, 4611, 2514, 4599, 2, 1359, 4155, 768, 3428, 768, 2432, 1, 768, 1280, 2, 768, 1216, 815, 1162, 878, 1153, 2, 1456, 1071, 1993, 864, 2489, 533, 3, 0, 2457, 857, 2, 2010, 1125, 1532, 1303, 1024, 1390, 1, 1024, 2432, 2, 1024, 3300, 1528, 3933, 2560, 4343, 2, 3592, 3933, 4096, 3300, 4096, 2432, 1, 4096, 1390, 2, 3588, 1303, 3110, 1125, 2663, 857, 1, 2560, 793, 1, 2457, 857, 3, 0, 2752, 3520, 2, 2752, 3626, 2666, 3712, 2560, 3712, 2, 2454, 3712, 2368, 3626, 2368, 3520, 2, 2368, 3414, 2454, 3328, 2560, 3328, 2, 2666, 3328, 2752, 3414, 2752, 3520, 3, 0, 2240, 2112, 2, 2240, 1935, 2383, 1792, 2560, 1792, 2, 2737, 1792, 2880, 1935, 2880, 2112, 2, 2880, 2231, 2811, 2307, 2694, 2424, 1, 2685, 2433, 2, 2578, 2539, 2432, 2685, 2432, 2918, 1, 2432, 2944, 2, 2432, 3015, 2489, 3072, 2560, 3072, 2, 2631, 3072, 2688, 3015, 2688, 2944, 1, 2688, 2918, 2, 2688, 2799, 2757, 2723, 2874, 2605, 1, 2884, 2596, 2, 2990, 2491, 3136, 2345, 3136, 2112, 2, 3136, 1794, 2878, 1536, 2560, 1536, 2, 2242, 1536, 1984, 1794, 1984, 2112, 2, 1984, 2183, 2041, 2240, 2112, 2240, 2, 2183, 2240, 2240, 2183, 2240, 2112, 3],
    destructive: &[],
};

static SHIELD_QUESTION_32: Outline = Outline {
    grid: 32,
    ink: &[0, 3964, 550, 2, 4046, 499, 4148, 499, 4230, 550, 2, 5765, 1487, 6917, 1599, 6933, 1602, 2, 7066, 1612, 7168, 1725, 7168, 1858, 1, 7168, 4097, 2, 7168, 6687, 4297, 7629, 4177, 7667, 2, 4151, 7675, 4125, 7680, 4100, 7680, 1, 4095, 7680, 2, 4069, 7680, 4044, 7675, 4018, 7667, 2, 3895, 7629, 1024, 6685, 1024, 4097, 1, 1024, 1858, 2, 1024, 1725, 1126, 1615, 1259, 1602, 2, 1276, 1602, 2427, 1490, 3964, 550, 3, 0, 4095, 1070, 2, 2907, 1771, 1958, 2004, 1536, 2081, 1, 1536, 4097, 2, 1536, 6091, 3660, 6989, 4095, 7153, 2, 4532, 6989, 6654, 6093, 6654, 4097, 1, 6654, 2081, 2, 6232, 2006, 5282, 1771, 4095, 1070, 3, 0, 4096, 5376, 2, 4273, 5376, 4416, 5520, 4416, 5696, 2, 4416, 5873, 4273, 6016, 4096, 6016, 2, 3919, 6016, 3776, 5873, 3776, 5696, 2, 3776, 5520, 3919, 5376, 4096, 5376, 3, 0, 4096, 2304, 2, 4662, 2304, 5120, 2763, 5120, 3328, 2, 5120, 3739, 4864, 3999, 4684, 4181, 1, 4663, 4202, 2, 4463, 4405, 4352, 4534, 4352, 4736, 2, 4352, 4878, 4237, 4992, 4096, 4992, 2, 3955, 4992, 3840, 4878, 3840, 4736, 2, 3840, 4308, 4102, 4042, 4286, 3855, 1, 4297, 3843, 2, 4502, 3636, 4608, 3516, 4608, 3328, 2, 4608, 3046, 4379, 2816, 4096, 2816, 2, 3813, 2816, 3584, 3046, 3584, 3328, 2, 3584, 3470, 3469, 3584, 3328, 3584, 2, 3187, 3584, 3072, 3470, 3072, 3328, 2, 3072, 2763, 3530, 2304, 4096, 2304, 3],
    destructive: &[],
};

static SIGNATURE_16: Outline = Outline {
    grid: 16,
    ink: &[0, 2309, 454, 2, 2554, 209, 2950, 209, 3195, 454, 2, 3439, 698, 3439, 1094, 3195, 1339, 1, 3125, 1408, 1, 3147, 1430, 2, 3347, 1630, 3347, 1954, 3147, 2154, 1, 2779, 2523, 2, 2729, 2573, 2647, 2573, 2597, 2523, 2, 2548, 2473, 2548, 2392, 2597, 2342, 1, 2966, 1973, 2, 3066, 1873, 3066, 1711, 2966, 1611, 1, 2944, 1589, 1, 1499, 3035, 2, 1482, 3051, 1462, 3063, 1439, 3068, 1, 415, 3324, 2, 370, 3336, 322, 3321, 290, 3287, 2, 258, 3253, 248, 3204, 263, 3160, 1, 583, 2200, 2, 589, 2181, 599, 2164, 613, 2150, 1, 2309, 454, 3, 0, 3014, 635, 2, 2869, 490, 2635, 490, 2491, 635, 1, 816, 2309, 1, 579, 3019, 1, 1343, 2828, 1, 3014, 1158, 2, 3158, 1013, 3158, 779, 3014, 635, 3, 0, 1271, 3840, 2, 955, 3840, 706, 3695, 541, 3557, 1, 869, 3475, 2, 983, 3538, 1119, 3584, 1271, 3584, 2, 1375, 3584, 1482, 3542, 1596, 3467, 2, 1711, 3392, 1821, 3291, 1933, 3187, 1, 1962, 3159, 2, 2060, 3067, 2162, 2971, 2260, 2904, 2, 2365, 2833, 2503, 2769, 2649, 2825, 2, 2745, 2862, 2807, 2930, 2851, 3013, 2, 2892, 3091, 2921, 3189, 2948, 3296, 2, 2961, 3345, 2983, 3392, 3007, 3423, 2, 3019, 3439, 3029, 3448, 3037, 3452, 2, 3043, 3456, 3046, 3456, 3046, 3456, 2, 3078, 3456, 3131, 3435, 3208, 3383, 2, 3255, 3351, 3296, 3318, 3336, 3286, 2, 3361, 3266, 3387, 3246, 3413, 3226, 2, 3485, 3172, 3547, 3136, 3592, 3113, 2, 3615, 3102, 3633, 3094, 3647, 3088, 2, 3653, 3085, 3659, 3083, 3663, 3082, 1, 3668, 3080, 1, 3670, 3079, 1, 3671, 3079, 1, 3671, 3079, 2, 3671, 3079, 3671, 3079, 3712, 3200, 1, 3671, 3079, 2, 3738, 3056, 3811, 3092, 3833, 3159, 2, 3856, 3226, 3820, 3298, 3753, 3321, 1, 3752, 3322, 2, 3751, 3322, 3748, 3323, 3745, 3325, 2, 3737, 3328, 3724, 3333, 3708, 3342, 2, 3674, 3359, 3625, 3387, 3567, 3431, 2, 3552, 3442, 3532, 3457, 3510, 3475, 2, 3463, 3512, 3405, 3558, 3352, 3595, 2, 3272, 3649, 3162, 3712, 3046, 3712, 2, 2935, 3712, 2854, 3644, 2804, 3580, 2, 2754, 3514, 2720, 3433, 2701, 3360, 2, 2673, 3252, 2650, 3181, 2625, 3133, 2, 2602, 3089, 2581, 3073, 2557, 3064, 2, 2536, 3055, 2494, 3055, 2404, 3116, 2, 2324, 3170, 2237, 3252, 2133, 3349, 1, 2108, 3373, 2, 1997, 3477, 1872, 3592, 1737, 3681, 2, 1601, 3770, 1445, 3840, 1271, 3840, 3],
    destructive: &[],
};

static SIGNATURE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 3078, 710, 2, 3322, 465, 3718, 465, 3963, 710, 2, 4207, 954, 4207, 1350, 3963, 1595, 1, 3637, 1920, 1, 3659, 1942, 2, 3859, 2142, 3859, 2466, 3659, 2666, 1, 3291, 3035, 2, 3241, 3085, 3159, 3085, 3109, 3035, 2, 3060, 2985, 3060, 2904, 3109, 2854, 1, 3478, 2485, 2, 3578, 2385, 3578, 2223, 3478, 2123, 1, 3456, 2101, 1, 1755, 3803, 2, 1738, 3819, 1718, 3831, 1695, 3836, 1, 671, 4092, 2, 626, 4104, 578, 4089, 546, 4055, 2, 514, 4021, 504, 3972, 519, 3928, 1, 839, 2968, 2, 845, 2949, 855, 2932, 869, 2918, 1, 3078, 710, 3, 0, 3782, 891, 2, 3637, 746, 3403, 746, 3259, 891, 1, 1072, 3077, 1, 835, 3787, 1, 1599, 3596, 1, 3782, 1414, 2, 3926, 1269, 3926, 1035, 3782, 891, 3, 0, 824, 4318, 2, 828, 4321, 832, 4324, 837, 4328, 2, 1027, 4466, 1309, 4608, 1664, 4608, 2, 1854, 4608, 2028, 4542, 2183, 4453, 2, 2338, 4365, 2481, 4251, 2609, 4147, 1, 2639, 4123, 2, 2757, 4026, 2859, 3944, 2953, 3888, 2, 3056, 3828, 3118, 3820, 3160, 3834, 2, 3227, 3856, 3266, 3908, 3333, 4133, 2, 3356, 4208, 3396, 4289, 3454, 4355, 2, 3513, 4421, 3600, 4480, 3712, 4480, 2, 3833, 4480, 3953, 4422, 4046, 4367, 2, 4107, 4331, 4173, 4286, 4226, 4249, 2, 4252, 4231, 4276, 4215, 4294, 4203, 2, 4362, 4159, 4420, 4130, 4460, 4113, 2, 4479, 4104, 4495, 4098, 4504, 4095, 2, 4509, 4093, 4513, 4092, 4514, 4091, 1, 4516, 4091, 2, 4584, 4071, 4623, 4000, 4603, 3932, 2, 4583, 3865, 4512, 3826, 4444, 3845, 1, 4444, 3845, 1, 4443, 3846, 1, 4441, 3846, 1, 4436, 3848, 2, 4431, 3849, 4425, 3851, 4418, 3854, 2, 4403, 3859, 4382, 3867, 4357, 3878, 2, 4306, 3901, 4236, 3936, 4154, 3989, 2, 4124, 4008, 4096, 4028, 4067, 4048, 2, 4019, 4081, 3971, 4114, 3916, 4146, 2, 3829, 4198, 3760, 4224, 3712, 4224, 2, 3696, 4224, 3674, 4216, 3645, 4185, 2, 3617, 4153, 3593, 4106, 3579, 4059, 2, 3517, 3854, 3451, 3661, 3240, 3591, 2, 3090, 3541, 2944, 3597, 2823, 3668, 2, 2712, 3734, 2595, 3829, 2481, 3922, 1, 2447, 3949, 2, 2319, 4053, 2190, 4155, 2057, 4231, 2, 1924, 4307, 1794, 4352, 1664, 4352, 2, 1473, 4352, 1307, 4301, 1169, 4232, 1, 824, 4318, 3, 0, 4480, 3968, 2, 4444, 3845, 4444, 3845, 4444, 3845, 1, 4480, 3968, 3],
    destructive: &[],
};

static SIGNATURE_32: Outline = Outline {
    grid: 32,
    ink: &[0, 4471, 887, 2, 4971, 387, 5782, 387, 6282, 887, 2, 6781, 1387, 6781, 2197, 6282, 2697, 1, 6078, 2901, 1, 6128, 2951, 2, 6478, 3301, 6478, 3868, 6128, 4218, 1, 5301, 5045, 2, 5201, 5145, 5039, 5145, 4939, 5045, 2, 4839, 4945, 4839, 4783, 4939, 4683, 1, 5766, 3856, 2, 5916, 3706, 5916, 3463, 5766, 3313, 1, 5716, 3263, 1, 2933, 6046, 2, 2831, 6148, 2702, 6219, 2562, 6251, 1, 825, 6650, 2, 739, 6669, 649, 6643, 587, 6581, 2, 525, 6519, 499, 6429, 519, 6343, 1, 917, 4607, 2, 950, 4466, 1021, 4337, 1123, 4235, 1, 4471, 887, 3, 0, 5920, 1249, 2, 5620, 949, 5133, 949, 4833, 1249, 1, 1485, 4598, 2, 1451, 4632, 1427, 4674, 1416, 4721, 1, 1109, 6059, 1, 2447, 5752, 2, 2494, 5741, 2537, 5718, 2571, 5684, 1, 5920, 2335, 2, 6219, 2035, 6219, 1549, 5920, 1249, 3, 0, 2191, 7654, 2, 1661, 7564, 1232, 7265, 986, 7007, 1, 1604, 6865, 2, 1786, 6992, 2018, 7105, 2276, 7149, 2, 2670, 7216, 3153, 7129, 3660, 6628, 2, 3945, 6347, 4184, 6128, 4388, 5970, 2, 4588, 5815, 4774, 5702, 4948, 5655, 2, 5142, 5604, 5330, 5633, 5482, 5768, 2, 5613, 5884, 5690, 6055, 5747, 6222, 1, 5755, 6247, 2, 5861, 6561, 5914, 6720, 5968, 6818, 2, 5992, 6862, 6009, 6879, 6020, 6888, 2, 6032, 6898, 6051, 6910, 6096, 6925, 2, 6097, 6925, 6125, 6934, 6210, 6891, 2, 6294, 6848, 6391, 6776, 6512, 6679, 2, 6535, 6661, 6559, 6642, 6583, 6622, 2, 6680, 6544, 6788, 6456, 6896, 6381, 2, 7031, 6287, 7190, 6194, 7363, 6151, 2, 7500, 6118, 7639, 6201, 7673, 6339, 2, 7706, 6476, 7623, 6615, 7485, 6649, 2, 7403, 6669, 7305, 6720, 7188, 6801, 2, 7097, 6865, 7008, 6937, 6913, 7014, 2, 6886, 7035, 6859, 7057, 6832, 7079, 2, 6713, 7174, 6578, 7278, 6442, 7347, 2, 6308, 7416, 6127, 7474, 5936, 7411, 2, 5853, 7384, 5771, 7346, 5696, 7284, 2, 5620, 7223, 5565, 7148, 5520, 7065, 2, 5443, 6925, 5375, 6723, 5285, 6456, 1, 5261, 6386, 2, 5211, 6237, 5168, 6174, 5143, 6151, 2, 5142, 6151, 5142, 6151, 5141, 6150, 2, 5137, 6146, 5130, 6137, 5080, 6150, 2, 5007, 6170, 4887, 6232, 4702, 6375, 2, 4522, 6515, 4299, 6717, 4020, 6992, 2, 3401, 7604, 2753, 7749, 2191, 7654, 3],
    destructive: &[],
};

static SLIDE_PLAY_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1216, 1024, 2, 827, 1024, 512, 1339, 512, 1728, 1, 512, 3392, 2, 512, 3781, 827, 4096, 1216, 4096, 1, 2357, 4096, 2, 2334, 4013, 2318, 3928, 2310, 3840, 1, 1216, 3840, 2, 969, 3840, 768, 3639, 768, 3392, 1, 768, 1728, 2, 768, 1481, 969, 1280, 1216, 1280, 1, 3904, 1280, 2, 4151, 1280, 4352, 1481, 4352, 1728, 1, 4352, 2458, 2, 4444, 2504, 4529, 2561, 4608, 2626, 1, 4608, 1728, 2, 4608, 1339, 4293, 1024, 3904, 1024, 1, 1216, 1024, 3, 0, 4864, 3712, 2, 4864, 4348, 4348, 4864, 3712, 4864, 2, 3076, 4864, 2560, 4348, 2560, 3712, 2, 2560, 3076, 3076, 2560, 3712, 2560, 2, 4348, 2560, 4864, 3076, 4864, 3712, 3, 0, 3328, 4095, 2, 3328, 4194, 3436, 4256, 3522, 4205, 1, 4162, 3821, 2, 4245, 3772, 4245, 3651, 4162, 3602, 1, 3522, 3218, 2, 3436, 3167, 3328, 3229, 3328, 3328, 1, 3328, 4095, 3],
    destructive: &[],
};

static SPLIT_VERTICAL_16: Outline = Outline {
    grid: 16,
    ink: &[0, 2048, 384, 2, 2048, 313, 1991, 256, 1920, 256, 2, 1849, 256, 1792, 313, 1792, 384, 1, 1792, 3712, 2, 1792, 3783, 1849, 3840, 1920, 3840, 2, 1991, 3840, 2048, 3783, 2048, 3712, 1, 2048, 384, 3, 0, 1536, 3328, 1, 1536, 3072, 1, 768, 3072, 2, 627, 3072, 512, 2957, 512, 2816, 1, 512, 1280, 2, 512, 1139, 627, 1024, 768, 1024, 1, 1536, 1024, 1, 1536, 768, 1, 768, 768, 2, 485, 768, 256, 997, 256, 1280, 1, 256, 2816, 2, 256, 3099, 485, 3328, 768, 3328, 1, 1536, 3328, 3, 0, 3072, 3328, 1, 2304, 3328, 1, 2304, 3072, 1, 3072, 3072, 2, 3213, 3072, 3328, 2957, 3328, 2816, 1, 3328, 1280, 2, 3328, 1139, 3213, 1024, 3072, 1024, 1, 2304, 1024, 1, 2304, 768, 1, 3072, 768, 2, 3355, 768, 3584, 997, 3584, 1280, 1, 3584, 2816, 2, 3584, 3099, 3355, 3328, 3072, 3328, 3],
    destructive: &[],
};

static SPLIT_VERTICAL_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2560, 640, 2, 2560, 569, 2503, 512, 2432, 512, 2, 2361, 512, 2304, 569, 2304, 640, 1, 2304, 4480, 2, 2304, 4551, 2361, 4608, 2432, 4608, 2, 2503, 4608, 2560, 4551, 2560, 4480, 1, 2560, 640, 3, 0, 1024, 1024, 2, 741, 1024, 512, 1253, 512, 1536, 1, 512, 3584, 2, 512, 3867, 741, 4096, 1024, 4096, 1, 2048, 4096, 1, 2048, 3840, 1, 1024, 3840, 2, 883, 3840, 768, 3725, 768, 3584, 1, 768, 1536, 2, 768, 1395, 883, 1280, 1024, 1280, 1, 2048, 1280, 1, 2048, 1024, 1, 1024, 1024, 3, 0, 2816, 1024, 1, 2816, 1280, 1, 3840, 1280, 2, 3981, 1280, 4096, 1395, 4096, 1536, 1, 4096, 3584, 2, 4096, 3725, 3981, 3840, 3840, 3840, 1, 2816, 3840, 1, 2816, 4096, 1, 3840, 4096, 2, 4123, 4096, 4352, 3867, 4352, 3584, 1, 4352, 1536, 2, 4352, 1253, 4123, 1024, 3840, 1024, 1, 2816, 1024, 3],
    destructive: &[],
};

static TABLE_16: Outline = Outline {
    grid: 16,
    ink: &[0, 512, 1152, 2, 512, 799, 799, 512, 1152, 512, 1, 2944, 512, 2, 3297, 512, 3584, 799, 3584, 1152, 1, 3584, 2944, 2, 3584, 3297, 3297, 3584, 2944, 3584, 1, 1152, 3584, 2, 799, 3584, 512, 3297, 512, 2944, 1, 512, 1152, 3, 0, 1536, 3328, 1, 2560, 3328, 1, 2560, 2816, 1, 1536, 2816, 1, 1536, 3328, 3, 0, 1280, 2816, 1, 768, 2816, 1, 768, 2944, 2, 768, 3156, 940, 3328, 1152, 3328, 1, 1280, 3328, 1, 1280, 2816, 3, 0, 1536, 2560, 1, 2560, 2560, 1, 2560, 1536, 1, 1536, 1536, 1, 1536, 2560, 3, 0, 1280, 1536, 1, 768, 1536, 1, 768, 2560, 1, 1280, 2560, 1, 1280, 1536, 3, 0, 1536, 1280, 1, 2560, 1280, 1, 2560, 768, 1, 1536, 768, 1, 1536, 1280, 3, 0, 1280, 768, 1, 1152, 768, 2, 940, 768, 768, 940, 768, 1152, 1, 768, 1280, 1, 1280, 1280, 1, 1280, 768, 3, 0, 3328, 1536, 1, 2816, 1536, 1, 2816, 2560, 1, 3328, 2560, 1, 3328, 1536, 3, 0, 3328, 2816, 1, 2816, 2816, 1, 2816, 3328, 1, 2944, 3328, 2, 3156, 3328, 3328, 3156, 3328, 2944, 1, 3328, 2816, 3, 0, 3328, 1280, 1, 3328, 1152, 2, 3328, 940, 3156, 768, 2944, 768, 1, 2816, 768, 1, 2816, 1280, 1, 3328, 1280, 3],
    destructive: &[],
};

static TABLE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 4352, 1408, 2, 4352, 1055, 4065, 768, 3712, 768, 1, 1408, 768, 2, 1055, 768, 768, 1055, 768, 1408, 1, 768, 3712, 2, 768, 4065, 1055, 4352, 1408, 4352, 1, 3712, 4352, 2, 4065, 4352, 4352, 4065, 4352, 3712, 1, 4352, 1408, 3, 0, 1024, 3712, 1, 1024, 3328, 1, 1792, 3328, 1, 1792, 4096, 1, 1408, 4096, 1, 1371, 4094, 2, 1176, 4076, 1024, 3912, 1024, 3712, 3, 0, 3072, 3328, 1, 3072, 4096, 1, 2048, 4096, 1, 2048, 3328, 1, 3072, 3328, 3, 0, 3712, 4096, 1, 3328, 4096, 1, 3328, 3328, 1, 4096, 3328, 1, 4096, 3712, 1, 4094, 3749, 2, 4076, 3944, 3912, 4096, 3712, 4096, 3, 0, 3072, 2048, 1, 3072, 3072, 1, 2048, 3072, 1, 2048, 2048, 1, 3072, 2048, 3, 0, 3328, 2048, 1, 4096, 2048, 1, 4096, 3072, 1, 3328, 3072, 1, 3328, 2048, 3, 0, 3072, 1024, 1, 3072, 1792, 1, 2048, 1792, 1, 2048, 1024, 1, 3072, 1024, 3, 0, 3328, 1024, 1, 3712, 1024, 1, 3749, 1026, 2, 3944, 1044, 4096, 1208, 4096, 1408, 1, 4096, 1792, 1, 3328, 1792, 1, 3328, 1024, 3, 0, 1792, 1024, 1, 1792, 1792, 1, 1024, 1792, 1, 1024, 1408, 1, 1026, 1371, 2, 1044, 1176, 1208, 1024, 1408, 1024, 1, 1792, 1024, 3, 0, 1792, 2048, 1, 1792, 3072, 1, 1024, 3072, 1, 1024, 2048, 1, 1792, 2048, 3],
    destructive: &[],
};

static TAB_DESKTOP_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1024, 512, 2, 741, 512, 512, 741, 512, 1024, 1, 512, 3072, 2, 512, 3355, 741, 3584, 1024, 3584, 1, 3072, 3584, 2, 3355, 3584, 3584, 3355, 3584, 3072, 1, 3584, 1024, 2, 3584, 741, 3355, 512, 3072, 512, 1, 1024, 512, 3, 0, 1792, 768, 1, 1792, 896, 2, 1792, 1108, 1964, 1280, 2176, 1280, 1, 3328, 1280, 1, 3328, 3072, 2, 3328, 3213, 3213, 3328, 3072, 3328, 1, 1024, 3328, 2, 883, 3328, 768, 3213, 768, 3072, 1, 768, 1024, 2, 768, 883, 883, 768, 1024, 768, 1, 1792, 768, 3, 0, 3328, 1024, 1, 2176, 1024, 2, 2105, 1024, 2048, 967, 2048, 896, 1, 2048, 768, 1, 3072, 768, 2, 3213, 768, 3328, 883, 3328, 1024, 3],
    destructive: &[],
};

static TAB_DESKTOP_20: Outline = Outline {
    grid: 20,
    ink: &[0, 767, 1408, 2, 767, 1055, 1054, 768, 1407, 768, 1, 3711, 768, 2, 4065, 768, 4351, 1055, 4351, 1408, 1, 4351, 3712, 2, 4351, 4065, 4065, 4352, 3711, 4352, 1, 1407, 4352, 2, 1054, 4352, 767, 4065, 767, 3712, 1, 767, 1408, 3, 0, 4095, 1536, 1, 4095, 1408, 2, 4095, 1196, 3923, 1024, 3711, 1024, 1, 2303, 1024, 1, 2303, 1408, 2, 2303, 1479, 2361, 1536, 2431, 1536, 1, 4095, 1536, 3, 0, 2047, 1024, 1, 1407, 1024, 2, 1195, 1024, 1023, 1196, 1023, 1408, 1, 1023, 3712, 2, 1023, 3924, 1195, 4096, 1407, 4096, 1, 3711, 4096, 2, 3923, 4096, 4095, 3924, 4095, 3712, 1, 4095, 1792, 1, 2431, 1792, 2, 2219, 1792, 2047, 1620, 2047, 1408, 1, 2047, 1024, 3],
    destructive: &[],
};

static TAB_DESKTOP_ARROW_LEFT_20: Outline = Outline {
    grid: 20,
    ink: &[0, 767, 1408, 2, 767, 1055, 1054, 768, 1407, 768, 1, 3711, 768, 2, 4064, 768, 4351, 1055, 4351, 1408, 1, 4351, 3712, 2, 4351, 4065, 4064, 4352, 3711, 4352, 1, 2662, 4352, 2, 2704, 4271, 2738, 4185, 2763, 4096, 1, 3711, 4096, 2, 3923, 4096, 4095, 3924, 4095, 3712, 1, 4095, 1792, 1, 2431, 1792, 2, 2219, 1792, 2047, 1620, 2047, 1408, 1, 2047, 1024, 1, 1407, 1024, 2, 1195, 1024, 1023, 1196, 1023, 1408, 1, 1023, 2357, 2, 934, 2383, 848, 2417, 767, 2458, 1, 767, 1408, 3, 0, 4095, 1536, 1, 4095, 1408, 2, 4095, 1196, 3923, 1024, 3711, 1024, 1, 2303, 1024, 1, 2303, 1408, 2, 2303, 1479, 2360, 1536, 2431, 1536, 1, 4095, 1536, 3, 0, 2560, 3712, 2, 2560, 4348, 2044, 4864, 1408, 4864, 2, 772, 4864, 256, 4348, 256, 3712, 2, 256, 3076, 772, 2560, 1408, 2560, 2, 2044, 2560, 2560, 3076, 2560, 3712, 3, 0, 806, 3621, 1, 805, 3622, 2, 793, 3634, 784, 3648, 778, 3663, 2, 772, 3678, 768, 3694, 768, 3711, 1, 768, 3712, 1, 768, 3713, 2, 768, 3730, 772, 3746, 778, 3761, 2, 784, 3776, 793, 3790, 805, 3803, 1, 1317, 4315, 2, 1367, 4364, 1449, 4364, 1499, 4315, 2, 1548, 4265, 1548, 4183, 1499, 4133, 1, 1205, 3840, 1, 1920, 3840, 2, 1991, 3840, 2048, 3783, 2048, 3712, 2, 2048, 3641, 1991, 3584, 1920, 3584, 1, 1205, 3584, 1, 1499, 3291, 2, 1548, 3241, 1548, 3159, 1499, 3109, 2, 1449, 3060, 1367, 3060, 1317, 3109, 1, 806, 3621, 3],
    destructive: &[],
};

static TEXTBOX_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1408, 1280, 2, 1337, 1280, 1280, 1337, 1280, 1408, 2, 1280, 1479, 1337, 1536, 1408, 1536, 1, 2688, 1536, 2, 2759, 1536, 2816, 1479, 2816, 1408, 2, 2816, 1337, 2759, 1280, 2688, 1280, 1, 1408, 1280, 3, 0, 1408, 1920, 2, 1337, 1920, 1280, 1977, 1280, 2048, 2, 1280, 2119, 1337, 2176, 1408, 2176, 1, 2176, 2176, 2, 2247, 2176, 2304, 2119, 2304, 2048, 2, 2304, 1977, 2247, 1920, 2176, 1920, 1, 1408, 1920, 3, 0, 1408, 2560, 2, 1337, 2560, 1280, 2617, 1280, 2688, 2, 1280, 2759, 1337, 2816, 1408, 2816, 1, 2688, 2816, 2, 2759, 2816, 2816, 2759, 2816, 2688, 2, 2816, 2617, 2759, 2560, 2688, 2560, 1, 1408, 2560, 3, 0, 1152, 512, 2, 799, 512, 512, 799, 512, 1152, 1, 512, 2944, 2, 512, 3297, 799, 3584, 1152, 3584, 1, 2944, 3584, 2, 3297, 3584, 3584, 3297, 3584, 2944, 1, 3584, 1152, 2, 3584, 799, 3297, 512, 2944, 512, 1, 1152, 512, 3, 0, 768, 1152, 2, 768, 940, 940, 768, 1152, 768, 1, 2944, 768, 2, 3156, 768, 3328, 940, 3328, 1152, 1, 3328, 2944, 2, 3328, 3156, 3156, 3328, 2944, 3328, 1, 1152, 3328, 2, 940, 3328, 768, 3156, 768, 2944, 1, 768, 1152, 3],
    destructive: &[],
};

static TEXTBOX_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1664, 1536, 2, 1593, 1536, 1536, 1593, 1536, 1664, 2, 1536, 1735, 1593, 1792, 1664, 1792, 1, 3456, 1792, 2, 3527, 1792, 3584, 1735, 3584, 1664, 2, 3584, 1593, 3527, 1536, 3456, 1536, 1, 1664, 1536, 3, 0, 1536, 2432, 2, 1536, 2361, 1593, 2304, 1664, 2304, 1, 2688, 2304, 2, 2759, 2304, 2816, 2361, 2816, 2432, 2, 2816, 2503, 2759, 2560, 2688, 2560, 1, 1664, 2560, 2, 1593, 2560, 1536, 2503, 1536, 2432, 3, 0, 1664, 3072, 2, 1593, 3072, 1536, 3129, 1536, 3200, 2, 1536, 3271, 1593, 3328, 1664, 3328, 1, 3456, 3328, 2, 3527, 3328, 3584, 3271, 3584, 3200, 2, 3584, 3129, 3527, 3072, 3456, 3072, 1, 1664, 3072, 3, 0, 4352, 1408, 2, 4352, 1055, 4065, 768, 3712, 768, 1, 1408, 768, 2, 1055, 768, 768, 1055, 768, 1408, 1, 768, 3712, 2, 768, 4065, 1055, 4352, 1408, 4352, 1, 3712, 4352, 2, 4065, 4352, 4352, 4065, 4352, 3712, 1, 4352, 1408, 3, 0, 1408, 1024, 1, 3712, 1024, 2, 3924, 1024, 4096, 1196, 4096, 1408, 1, 4096, 3712, 2, 4096, 3924, 3924, 4096, 3712, 4096, 1, 1408, 4096, 2, 1196, 4096, 1024, 3924, 1024, 3712, 1, 1024, 1408, 2, 1024, 1196, 1196, 1024, 1408, 1024, 3],
    destructive: &[],
};

static TEXTBOX_32: Outline = Outline {
    grid: 32,
    ink: &[0, 1920, 768, 2, 1284, 768, 768, 1284, 768, 1920, 1, 768, 6272, 2, 768, 6908, 1284, 7424, 1920, 7424, 1, 6272, 7424, 2, 6908, 7424, 7424, 6908, 7424, 6272, 1, 7424, 1920, 2, 7424, 1284, 6908, 768, 6272, 768, 1, 1920, 768, 3, 0, 1280, 1920, 2, 1280, 1567, 1567, 1280, 1920, 1280, 1, 6272, 1280, 2, 6625, 1280, 6912, 1567, 6912, 1920, 1, 6912, 6272, 2, 6912, 6625, 6625, 6912, 6272, 6912, 1, 1920, 6912, 2, 1567, 6912, 1280, 6625, 1280, 6272, 1, 1280, 1920, 3, 0, 2560, 2304, 2, 2419, 2304, 2304, 2419, 2304, 2560, 2, 2304, 2701, 2419, 2816, 2560, 2816, 1, 5632, 2816, 2, 5773, 2816, 5888, 2701, 5888, 2560, 2, 5888, 2419, 5773, 2304, 5632, 2304, 1, 2560, 2304, 3, 0, 2304, 4096, 2, 2304, 3955, 2419, 3840, 2560, 3840, 1, 4352, 3840, 2, 4493, 3840, 4608, 3955, 4608, 4096, 2, 4608, 4237, 4493, 4352, 4352, 4352, 1, 2560, 4352, 2, 2419, 4352, 2304, 4237, 2304, 4096, 3, 0, 2560, 5376, 2, 2419, 5376, 2304, 5491, 2304, 5632, 2, 2304, 5773, 2419, 5888, 2560, 5888, 1, 5632, 5888, 2, 5773, 5888, 5888, 5773, 5888, 5632, 2, 5888, 5491, 5773, 5376, 5632, 5376, 1, 2560, 5376, 3],
    destructive: &[],
};

static TEXT_ADD_T_20: Outline = Outline {
    grid: 20,
    ink: &[0, 768, 896, 2, 768, 825, 825, 768, 896, 768, 1, 3456, 768, 2, 3527, 768, 3584, 825, 3584, 896, 1, 3584, 1408, 2, 3584, 1479, 3527, 1536, 3456, 1536, 2, 3385, 1536, 3328, 1479, 3328, 1408, 1, 3328, 1024, 1, 2304, 1024, 1, 2304, 4096, 1, 2357, 4096, 2, 2382, 4185, 2416, 4271, 2458, 4352, 1, 1664, 4352, 2, 1593, 4352, 1536, 4295, 1536, 4224, 2, 1536, 4153, 1593, 4096, 1664, 4096, 1, 2048, 4096, 1, 2048, 1024, 1, 1024, 1024, 1, 1024, 1408, 2, 1024, 1479, 967, 1536, 896, 1536, 2, 825, 1536, 768, 1479, 768, 1408, 1, 768, 896, 3, 0, 4864, 3712, 2, 4864, 4348, 4348, 4864, 3712, 4864, 2, 3076, 4864, 2560, 4348, 2560, 3712, 2, 2560, 3076, 3076, 2560, 3712, 2560, 2, 4348, 2560, 4864, 3076, 4864, 3712, 3, 0, 3840, 3200, 2, 3840, 3129, 3783, 3072, 3712, 3072, 2, 3641, 3072, 3584, 3129, 3584, 3200, 1, 3584, 3584, 1, 3200, 3584, 2, 3129, 3584, 3072, 3641, 3072, 3712, 2, 3072, 3783, 3129, 3840, 3200, 3840, 1, 3584, 3840, 1, 3584, 4224, 2, 3584, 4295, 3641, 4352, 3712, 4352, 2, 3783, 4352, 3840, 4295, 3840, 4224, 1, 3840, 3840, 1, 4224, 3840, 2, 4295, 3840, 4352, 3783, 4352, 3712, 2, 4352, 3641, 4295, 3584, 4224, 3584, 1, 3840, 3584, 1, 3840, 3200, 3],
    destructive: &[],
};

static TEXT_ADD_T_32: Outline = Outline {
    grid: 32,
    ink: &[0, 5888, 3968, 2, 6948, 3968, 7808, 4828, 7808, 5888, 2, 7808, 6948, 6948, 7808, 5888, 7808, 2, 4828, 7808, 3968, 6948, 3968, 5888, 2, 3968, 4828, 4828, 3968, 5888, 3968, 3, 0, 5888, 1024, 2, 6029, 1024, 6144, 1139, 6144, 1280, 1, 6144, 2304, 2, 6144, 2445, 6029, 2560, 5888, 2560, 2, 5747, 2560, 5632, 2445, 5632, 2304, 1, 5632, 1536, 1, 3840, 1536, 1, 3840, 4833, 2, 3677, 5149, 3584, 5508, 3584, 5888, 2, 3584, 6362, 3727, 6802, 3972, 7168, 1, 2816, 7168, 2, 2675, 7168, 2560, 7053, 2560, 6912, 2, 2560, 6771, 2675, 6656, 2816, 6656, 1, 3328, 6656, 1, 3328, 1536, 1, 1536, 1536, 1, 1536, 2304, 2, 1536, 2445, 1421, 2560, 1280, 2560, 2, 1139, 2560, 1024, 2445, 1024, 2304, 1, 1024, 1280, 2, 1024, 1139, 1139, 1024, 1280, 1024, 1, 5888, 1024, 3, 0, 5952, 4480, 2, 5846, 4480, 5760, 4566, 5760, 4672, 1, 5760, 5632, 1, 4800, 5632, 2, 4694, 5632, 4608, 5718, 4608, 5824, 2, 4608, 5930, 4694, 6016, 4800, 6016, 1, 5760, 6016, 1, 5760, 6976, 2, 5760, 7082, 5846, 7168, 5952, 7168, 2, 6058, 7168, 6144, 7082, 6144, 6976, 1, 6144, 6016, 1, 7104, 6016, 2, 7210, 6016, 7296, 5930, 7296, 5824, 2, 7296, 5718, 7210, 5632, 7104, 5632, 1, 6144, 5632, 1, 6144, 4672, 2, 6144, 4566, 6058, 4480, 5952, 4480, 3],
    destructive: &[],
};

static TEXT_ALIGN_LEFT_16: Outline = Outline {
    grid: 16,
    ink: &[0, 256, 896, 2, 256, 825, 313, 768, 384, 768, 1, 2688, 768, 2, 2759, 768, 2816, 825, 2816, 896, 2, 2816, 967, 2759, 1024, 2688, 1024, 1, 384, 1024, 2, 313, 1024, 256, 967, 256, 896, 3, 0, 256, 1920, 2, 256, 1849, 313, 1792, 384, 1792, 1, 3712, 1792, 2, 3783, 1792, 3840, 1849, 3840, 1920, 2, 3840, 1991, 3783, 2048, 3712, 2048, 1, 384, 2048, 2, 313, 2048, 256, 1991, 256, 1920, 3, 0, 256, 2944, 2, 256, 2873, 313, 2816, 384, 2816, 1, 1664, 2816, 2, 1735, 2816, 1792, 2873, 1792, 2944, 2, 1792, 3015, 1735, 3072, 1664, 3072, 1, 384, 3072, 2, 313, 3072, 256, 3015, 256, 2944, 3],
    destructive: &[],
};

static TEXT_ALIGN_LEFT_20: Outline = Outline {
    grid: 20,
    ink: &[0, 512, 1152, 2, 512, 1081, 569, 1024, 640, 1024, 1, 3456, 1024, 2, 3527, 1024, 3584, 1081, 3584, 1152, 2, 3584, 1223, 3527, 1280, 3456, 1280, 1, 640, 1280, 2, 569, 1280, 512, 1223, 512, 1152, 3, 0, 512, 2432, 2, 512, 2361, 569, 2304, 640, 2304, 1, 4480, 2304, 2, 4551, 2304, 4608, 2361, 4608, 2432, 2, 4608, 2503, 4551, 2560, 4480, 2560, 1, 640, 2560, 2, 569, 2560, 512, 2503, 512, 2432, 3, 0, 640, 3584, 2, 569, 3584, 512, 3641, 512, 3712, 2, 512, 3783, 569, 3840, 640, 3840, 1, 2944, 3840, 2, 3015, 3840, 3072, 3783, 3072, 3712, 2, 3072, 3641, 3015, 3584, 2944, 3584, 1, 640, 3584, 3],
    destructive: &[],
};

static TEXT_EDIT_STYLE_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1280, 512, 2, 1334, 512, 1382, 546, 1401, 597, 1, 1877, 1932, 1, 1677, 2132, 1, 1556, 1792, 1, 1005, 1792, 1, 761, 2475, 2, 737, 2542, 664, 2576, 597, 2553, 2, 530, 2529, 496, 2456, 519, 2389, 1, 1159, 597, 2, 1178, 546, 1226, 512, 1280, 512, 3, 0, 1464, 1536, 1, 1280, 1021, 1, 1096, 1536, 1, 1464, 1536, 3, 0, 3440, 1424, 2, 3249, 1232, 2939, 1232, 2747, 1424, 1, 1555, 2616, 2, 1466, 2705, 1405, 2819, 1380, 2943, 1, 1282, 3431, 2, 1274, 3473, 1287, 3516, 1317, 3547, 2, 1348, 3577, 1391, 3590, 1433, 3582, 1, 1921, 3484, 2, 2045, 3459, 2159, 3398, 2248, 3309, 1, 3440, 2117, 2, 3632, 1926, 3632, 1615, 3440, 1424, 3, 0, 2928, 1605, 2, 3020, 1513, 3168, 1513, 3259, 1605, 2, 3351, 1696, 3351, 1844, 3259, 1936, 1, 2067, 3128, 2, 2014, 3182, 1945, 3218, 1871, 3233, 1, 1571, 3293, 1, 1631, 2993, 2, 1646, 2919, 1683, 2851, 1736, 2797, 1, 2928, 1605, 3],
    destructive: &[],
};

static TEXT_EDIT_STYLE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 3606, 1716, 2, 3821, 1500, 4164, 1489, 4392, 1684, 1, 4425, 1714, 1, 4458, 1749, 2, 4643, 1967, 4643, 2288, 4458, 2505, 1, 4427, 2538, 1, 2667, 4305, 2, 2627, 4345, 2579, 4376, 2527, 4395, 1, 2487, 4407, 1, 1697, 4602, 2, 1610, 4623, 1531, 4552, 1538, 4467, 1, 1542, 4446, 1, 1745, 3660, 2, 1758, 3607, 1783, 3557, 1817, 3515, 1, 1845, 3484, 1, 3606, 1716, 3, 0, 4245, 1896, 2, 4127, 1778, 3941, 1771, 3814, 1873, 1, 3788, 1897, 1, 2026, 3665, 2, 2015, 3676, 2007, 3688, 2000, 3702, 1, 1993, 3724, 1, 1843, 4302, 1, 2425, 4159, 2, 2435, 4156, 2445, 4153, 2454, 4148, 1, 2467, 4140, 1, 2485, 4125, 1, 4246, 2358, 2, 4373, 2230, 4373, 2024, 4245, 1896, 3, 0, 1645, 571, 1, 1655, 592, 1, 2419, 2545, 1, 2221, 2744, 1, 2049, 2304, 1, 1026, 2304, 1, 759, 2990, 2, 737, 3048, 675, 3080, 616, 3069, 1, 594, 3062, 2, 535, 3040, 503, 2979, 514, 2919, 1, 521, 2897, 1, 1417, 592, 2, 1456, 491, 1591, 484, 1645, 571, 3, 0, 1536, 991, 1, 1125, 2048, 1, 1949, 2048, 1, 1536, 991, 3],
    destructive: &[],
};

static TEXT_EDIT_STYLE_24: Outline = Outline {
    grid: 24,
    ink: &[0, 5136, 2162, 2, 5458, 2484, 5457, 3005, 5136, 3327, 1, 3312, 5148, 2, 3245, 5215, 3162, 5264, 3071, 5292, 1, 1972, 5621, 2, 1836, 5662, 1694, 5585, 1653, 5450, 2, 1638, 5400, 1639, 5347, 1654, 5298, 1, 2003, 4215, 2, 2031, 4128, 2080, 4049, 2144, 3984, 1, 3970, 2161, 2, 4292, 1840, 4814, 1840, 5136, 2162, 3, 0, 4242, 2433, 1, 2416, 4256, 2, 2394, 4278, 2378, 4304, 2369, 4333, 1, 2095, 5184, 1, 2960, 4924, 2, 2991, 4915, 3018, 4898, 3041, 4876, 1, 4864, 3056, 2, 5036, 2884, 5036, 2605, 4864, 2433, 2, 4693, 2261, 4414, 2261, 4242, 2433, 3, 0, 2087, 607, 1, 2100, 634, 1, 2932, 2745, 1, 2636, 3041, 1, 2446, 2560, 1, 1393, 2560, 1, 1139, 3205, 2, 1103, 3296, 1006, 3344, 914, 3321, 1, 889, 3313, 2, 799, 3278, 751, 3181, 774, 3089, 1, 781, 3064, 1, 1742, 633, 2, 1803, 481, 2009, 472, 2087, 607, 3, 0, 1921, 1227, 1, 1545, 2176, 1, 2295, 2176, 1, 1921, 1227, 3],
    destructive: &[],
};

static TEXT_GRAMMAR_WAND_16: Outline = Outline {
    grid: 16,
    ink: &[0, 640, 768, 2, 569, 768, 512, 825, 512, 896, 2, 512, 967, 569, 1024, 640, 1024, 1, 3456, 1024, 2, 3527, 1024, 3584, 967, 3584, 896, 2, 3584, 825, 3527, 768, 3456, 768, 1, 640, 768, 3, 0, 1137, 3183, 1, 1248, 3072, 1, 640, 3072, 2, 569, 3072, 512, 3129, 512, 3200, 2, 512, 3271, 569, 3328, 640, 3328, 1, 1046, 3328, 2, 1064, 3275, 1094, 3226, 1137, 3183, 3, 0, 1785, 2536, 2, 1679, 2496, 1595, 2410, 1558, 2304, 1, 640, 2304, 2, 569, 2304, 512, 2361, 512, 2432, 2, 512, 2503, 569, 2560, 640, 2560, 1, 1761, 2560, 1, 1785, 2536, 3, 0, 1896, 1792, 1, 1966, 1783, 2, 2014, 1765, 2048, 1718, 2048, 1664, 2, 2048, 1593, 1991, 1536, 1920, 1536, 1, 640, 1536, 2, 569, 1536, 512, 1593, 512, 1664, 2, 512, 1735, 569, 1792, 640, 1792, 1, 1896, 1792, 3, 0, 2688, 1280, 2, 2753, 1280, 2807, 1328, 2815, 1392, 1, 2838, 1580, 2, 2867, 1813, 3051, 1997, 3284, 2026, 1, 3472, 2049, 2, 3536, 2057, 3584, 2111, 3584, 2176, 2, 3584, 2241, 3536, 2295, 3472, 2303, 1, 3284, 2326, 2, 3051, 2355, 2867, 2539, 2838, 2772, 1, 2815, 2960, 2, 2807, 3024, 2753, 3072, 2688, 3072, 2, 2623, 3072, 2569, 3024, 2561, 2960, 1, 2538, 2772, 2, 2509, 2539, 2325, 2355, 2092, 2326, 1, 1904, 2303, 2, 1840, 2295, 1792, 2241, 1792, 2176, 2, 1792, 2111, 1840, 2057, 1904, 2049, 1, 2092, 2026, 2, 2325, 1997, 2509, 1813, 2538, 1580, 1, 2561, 1392, 2, 2569, 1328, 2623, 1280, 2688, 1280, 3, 0, 2688, 1913, 2, 2623, 2021, 2533, 2111, 2425, 2176, 2, 2533, 2241, 2623, 2331, 2688, 2439, 2, 2753, 2331, 2843, 2241, 2951, 2176, 2, 2843, 2111, 2753, 2021, 2688, 1913, 3, 0, 2267, 2598, 2, 2317, 2648, 2316, 2729, 2266, 2779, 1, 1498, 3546, 2, 1448, 3596, 1367, 3596, 1317, 3546, 2, 1267, 3496, 1268, 3415, 1318, 3365, 1, 2086, 2597, 2, 2136, 2547, 2217, 2548, 2267, 2598, 3],
    destructive: &[],
};

static TEXT_GRAMMAR_WAND_20: Outline = Outline {
    grid: 20,
    ink: &[0, 640, 1280, 2, 569, 1280, 512, 1337, 512, 1408, 2, 512, 1479, 569, 1536, 640, 1536, 1, 4480, 1536, 2, 4551, 1536, 4608, 1479, 4608, 1408, 2, 4608, 1337, 4551, 1280, 4480, 1280, 1, 640, 1280, 3, 0, 640, 2048, 2, 569, 2048, 512, 2105, 512, 2176, 2, 512, 2247, 569, 2304, 640, 2304, 1, 2944, 2304, 2, 3015, 2304, 3072, 2247, 3072, 2176, 2, 3072, 2105, 3015, 2048, 2944, 2048, 1, 640, 2048, 3, 0, 640, 2816, 2, 569, 2816, 512, 2873, 512, 2944, 2, 512, 3015, 569, 3072, 640, 3072, 1, 2402, 3072, 2, 2342, 3004, 2307, 2915, 2307, 2819, 1, 2307, 2816, 1, 640, 2816, 3, 0, 640, 3584, 1, 2273, 3584, 1, 2016, 3840, 1, 640, 3840, 2, 569, 3840, 512, 3783, 512, 3712, 2, 512, 3641, 569, 3584, 640, 3584, 3, 0, 3584, 1792, 2, 3649, 1792, 3703, 1840, 3711, 1904, 1, 3736, 2107, 2, 3772, 2398, 4002, 2628, 4293, 2664, 1, 4496, 2689, 2, 4560, 2697, 4608, 2751, 4608, 2816, 2, 4608, 2881, 4560, 2935, 4496, 2943, 1, 4293, 2968, 2, 4002, 3004, 3772, 3234, 3736, 3525, 1, 3711, 3728, 2, 3703, 3792, 3649, 3840, 3584, 3840, 2, 3519, 3840, 3465, 3792, 3457, 3728, 1, 3432, 3525, 2, 3396, 3234, 3166, 3004, 2875, 2968, 1, 2672, 2943, 2, 2608, 2935, 2560, 2881, 2560, 2816, 2, 2560, 2751, 2608, 2697, 2672, 2689, 1, 2875, 2664, 2, 3166, 2628, 3396, 2398, 3432, 2107, 1, 3457, 1904, 2, 3465, 1840, 3519, 1792, 3584, 1792, 3, 0, 3584, 2457, 2, 3501, 2609, 3377, 2733, 3225, 2816, 2, 3377, 2899, 3501, 3023, 3584, 3175, 2, 3667, 3023, 3791, 2899, 3943, 2816, 2, 3791, 2733, 3667, 2609, 3584, 2457, 3, 0, 3034, 3366, 2, 3084, 3416, 3084, 3497, 3034, 3547, 1, 2010, 4570, 2, 1960, 4620, 1879, 4620, 1829, 4570, 2, 1779, 4520, 1780, 4439, 1830, 4389, 1, 2853, 3365, 2, 2903, 3315, 2984, 3316, 3034, 3366, 3],
    destructive: &[],
};

static TEXT_NUMBER_LIST_LTR_16: Outline = Outline {
    grid: 16,
    ink: &[0, 943, 259, 2, 993, 270, 1028, 312, 1028, 361, 1, 1028, 1205, 2, 1028, 1263, 978, 1310, 918, 1310, 2, 858, 1310, 809, 1263, 809, 1205, 1, 809, 660, 2, 761, 701, 704, 740, 638, 772, 2, 584, 798, 519, 777, 492, 725, 2, 465, 673, 486, 609, 541, 583, 2, 631, 540, 702, 473, 750, 414, 2, 774, 385, 792, 359, 804, 341, 2, 810, 332, 815, 324, 820, 315, 2, 843, 272, 893, 247, 943, 259, 3, 0, 552, 1806, 2, 509, 1765, 509, 1698, 552, 1657, 1, 552, 1657, 1, 552, 1657, 1, 553, 1656, 1, 555, 1654, 2, 557, 1653, 559, 1651, 561, 1649, 2, 566, 1644, 573, 1639, 581, 1632, 2, 598, 1620, 622, 1603, 653, 1587, 2, 715, 1554, 805, 1521, 917, 1521, 1, 919, 1521, 2, 1001, 1522, 1090, 1543, 1162, 1594, 2, 1237, 1648, 1286, 1731, 1286, 1837, 2, 1286, 1953, 1233, 2033, 1161, 2091, 2, 1106, 2135, 1036, 2168, 978, 2196, 2, 969, 2200, 960, 2204, 952, 2208, 2, 884, 2241, 832, 2270, 796, 2308, 2, 781, 2324, 768, 2342, 758, 2364, 1, 1177, 2364, 2, 1237, 2364, 1286, 2411, 1286, 2470, 2, 1286, 2528, 1237, 2575, 1176, 2575, 1, 629, 2575, 2, 569, 2575, 520, 2528, 520, 2470, 2, 520, 2339, 563, 2241, 634, 2167, 2, 700, 2096, 785, 2053, 854, 2020, 2, 865, 2014, 875, 2009, 885, 2004, 2, 945, 1976, 988, 1956, 1021, 1929, 2, 1052, 1904, 1067, 1880, 1067, 1837, 2, 1067, 1799, 1052, 1778, 1031, 1763, 2, 1007, 1745, 966, 1733, 917, 1732, 2, 850, 1732, 797, 1751, 759, 1771, 2, 740, 1781, 726, 1791, 717, 1798, 2, 712, 1802, 709, 1804, 707, 1806, 1, 706, 1807, 2, 663, 1847, 594, 1847, 552, 1806, 3, 0, 792, 3313, 2, 792, 3255, 841, 3208, 901, 3208, 2, 977, 3208, 1018, 3187, 1039, 3169, 2, 1060, 3151, 1068, 3129, 1067, 3106, 2, 1066, 3065, 1026, 2997, 901, 2997, 2, 811, 2997, 764, 3018, 743, 3032, 2, 732, 3039, 726, 3045, 724, 3048, 1, 723, 3049, 2, 724, 3047, 725, 3046, 726, 3044, 1, 725, 3044, 1, 725, 3045, 1, 725, 3046, 1, 724, 3047, 2, 723, 3048, 722, 3049, 722, 3049, 1, 723, 3049, 2, 694, 3097, 631, 3116, 579, 3091, 2, 525, 3065, 503, 3002, 530, 2950, 1, 530, 2949, 1, 530, 2949, 1, 530, 2948, 1, 531, 2947, 1, 533, 2944, 2, 535, 2941, 536, 2938, 538, 2935, 2, 543, 2929, 548, 2921, 556, 2913, 2, 570, 2896, 592, 2876, 622, 2856, 2, 683, 2817, 773, 2786, 901, 2786, 2, 1127, 2786, 1279, 2928, 1286, 3098, 2, 1289, 3176, 1260, 3253, 1199, 3313, 2, 1260, 3373, 1289, 3450, 1286, 3528, 2, 1279, 3698, 1127, 3840, 901, 3840, 2, 773, 3840, 683, 3809, 622, 3770, 2, 592, 3750, 570, 3730, 556, 3713, 2, 548, 3705, 543, 3697, 538, 3691, 2, 536, 3688, 535, 3685, 533, 3682, 1, 531, 3679, 1, 530, 3678, 1, 530, 3677, 1, 530, 3677, 1, 530, 3676, 2, 503, 3624, 525, 3561, 579, 3535, 2, 631, 3510, 694, 3529, 723, 3577, 1, 724, 3578, 2, 726, 3581, 732, 3587, 743, 3594, 2, 764, 3608, 811, 3629, 901, 3629, 2, 1026, 3629, 1066, 3561, 1067, 3520, 2, 1068, 3497, 1060, 3475, 1039, 3457, 2, 1018, 3439, 977, 3418, 901, 3418, 2, 841, 3418, 792, 3371, 792, 3313, 3, 0, 1920, 768, 2, 1849, 768, 1792, 825, 1792, 896, 2, 1792, 967, 1849, 1024, 1920, 1024, 1, 3456, 1024, 2, 3527, 1024, 3584, 967, 3584, 896, 2, 3584, 825, 3527, 768, 3456, 768, 1, 1920, 768, 3, 0, 1920, 1792, 2, 1849, 1792, 1792, 1849, 1792, 1920, 2, 1792, 1991, 1849, 2048, 1920, 2048, 1, 3456, 2048, 2, 3527, 2048, 3584, 1991, 3584, 1920, 2, 3584, 1849, 3527, 1792, 3456, 1792, 1, 1920, 1792, 3, 0, 1920, 2816, 2, 1849, 2816, 1792, 2873, 1792, 2944, 2, 1792, 3015, 1849, 3072, 1920, 3072, 1, 3456, 3072, 2, 3527, 3072, 3584, 3015, 3584, 2944, 2, 3584, 2873, 3527, 2816, 3456, 2816, 1, 1920, 2816, 3],
    destructive: &[],
};

static TEXT_NUMBER_LIST_LTR_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1280, 384, 2, 1280, 325, 1239, 273, 1181, 259, 2, 1123, 246, 1065, 275, 1037, 327, 2, 1032, 338, 1025, 349, 1019, 359, 2, 1005, 381, 984, 413, 956, 448, 2, 899, 519, 817, 601, 711, 653, 2, 648, 685, 622, 762, 654, 825, 2, 685, 888, 762, 914, 825, 882, 2, 902, 844, 968, 796, 1024, 747, 1, 1024, 1408, 2, 1024, 1479, 1081, 1536, 1152, 1536, 2, 1223, 1536, 1280, 1479, 1280, 1408, 1, 1280, 384, 3, 0, 677, 1957, 2, 627, 2007, 628, 2089, 677, 2138, 2, 727, 2188, 808, 2188, 858, 2139, 1, 859, 2138, 2, 861, 2136, 865, 2133, 870, 2129, 2, 881, 2120, 898, 2108, 920, 2096, 2, 964, 2072, 1027, 2048, 1104, 2048, 2, 1162, 2049, 1209, 2065, 1238, 2086, 2, 1263, 2104, 1280, 2130, 1280, 2176, 2, 1280, 2228, 1262, 2258, 1226, 2288, 2, 1187, 2320, 1137, 2345, 1068, 2379, 2, 1056, 2385, 1044, 2391, 1031, 2398, 2, 950, 2438, 851, 2491, 773, 2576, 2, 691, 2666, 640, 2785, 640, 2944, 2, 640, 3015, 697, 3072, 768, 3072, 1, 1408, 3072, 2, 1479, 3072, 1536, 3015, 1536, 2944, 2, 1536, 2873, 1479, 2816, 1408, 2816, 1, 919, 2816, 2, 930, 2789, 946, 2767, 963, 2748, 2, 1005, 2701, 1066, 2666, 1145, 2626, 2, 1155, 2622, 1165, 2616, 1176, 2611, 2, 1243, 2578, 1326, 2538, 1390, 2484, 2, 1474, 2414, 1536, 2316, 1536, 2176, 2, 1536, 2047, 1479, 1946, 1391, 1880, 2, 1307, 1818, 1203, 1794, 1107, 1792, 1, 1105, 1792, 2, 974, 1792, 869, 1832, 796, 1872, 2, 760, 1892, 732, 1912, 712, 1927, 2, 702, 1935, 694, 1942, 689, 1947, 2, 686, 1950, 683, 1952, 681, 1954, 1, 679, 1956, 1, 678, 1957, 1, 678, 1957, 1, 677, 1957, 3, 0, 681, 1954, 1, 677, 1957, 2, 677, 1957, 703, 1934, 681, 1954, 3, 0, 1088, 3840, 2, 1017, 3840, 960, 3897, 960, 3968, 2, 960, 4039, 1017, 4096, 1088, 4096, 2, 1176, 4096, 1224, 4121, 1249, 4143, 2, 1273, 4165, 1283, 4192, 1282, 4219, 2, 1280, 4269, 1234, 4352, 1088, 4352, 2, 982, 4352, 928, 4326, 903, 4309, 2, 890, 4301, 883, 4293, 880, 4290, 1, 879, 4289, 2, 846, 4230, 772, 4207, 711, 4237, 2, 648, 4269, 622, 4346, 654, 4409, 1, 654, 4410, 1, 654, 4410, 1, 654, 4411, 1, 655, 4412, 1, 657, 4417, 2, 659, 4419, 661, 4423, 664, 4427, 2, 669, 4434, 675, 4444, 684, 4454, 2, 701, 4475, 726, 4499, 761, 4522, 2, 832, 4570, 938, 4608, 1088, 4608, 2, 1352, 4608, 1530, 4435, 1538, 4229, 2, 1541, 4135, 1507, 4040, 1436, 3968, 2, 1507, 3896, 1541, 3801, 1538, 3707, 2, 1530, 3501, 1352, 3328, 1088, 3328, 2, 938, 3328, 832, 3366, 761, 3413, 2, 726, 3437, 701, 3461, 684, 3482, 2, 675, 3492, 669, 3502, 664, 3509, 2, 661, 3513, 659, 3516, 657, 3519, 1, 655, 3523, 1, 654, 3525, 1, 654, 3526, 1, 654, 3526, 1, 654, 3527, 2, 622, 3590, 648, 3667, 711, 3698, 2, 772, 3729, 846, 3706, 879, 3647, 1, 880, 3646, 2, 883, 3643, 890, 3635, 903, 3626, 2, 928, 3610, 982, 3584, 1088, 3584, 2, 1234, 3584, 1280, 3667, 1282, 3717, 2, 1283, 3744, 1273, 3771, 1249, 3793, 2, 1224, 3815, 1176, 3840, 1088, 3840, 3, 0, 879, 3647, 1, 879, 3648, 1, 879, 3648, 2, 879, 3648, 880, 3647, 880, 3646, 1, 881, 3644, 1, 882, 3643, 1, 882, 3642, 1, 882, 3641, 2, 881, 3643, 880, 3645, 879, 3647, 3, 0, 2176, 1024, 2, 2105, 1024, 2048, 1081, 2048, 1152, 2, 2048, 1223, 2105, 1280, 2176, 1280, 1, 4224, 1280, 2, 4295, 1280, 4352, 1223, 4352, 1152, 2, 4352, 1081, 4295, 1024, 4224, 1024, 1, 2176, 1024, 3, 0, 2176, 2304, 2, 2105, 2304, 2048, 2361, 2048, 2432, 2, 2048, 2503, 2105, 2560, 2176, 2560, 1, 4224, 2560, 2, 4295, 2560, 4352, 2503, 4352, 2432, 2, 4352, 2361, 4295, 2304, 4224, 2304, 1, 2176, 2304, 3, 0, 2048, 3712, 2, 2048, 3641, 2105, 3584, 2176, 3584, 1, 4224, 3584, 2, 4295, 3584, 4352, 3641, 4352, 3712, 2, 4352, 3783, 4295, 3840, 4224, 3840, 1, 2176, 3840, 2, 2105, 3840, 2048, 3783, 2048, 3712, 3],
    destructive: &[],
};

static TEXT_PROOFING_TOOLS_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1265, 768, 2, 1319, 769, 1366, 803, 1384, 853, 1, 1838, 2133, 2, 1862, 2200, 1827, 2273, 1761, 2297, 2, 1694, 2320, 1621, 2285, 1597, 2219, 1, 1531, 2032, 1, 1531, 2048, 1, 955, 2048, 1, 887, 2222, 2, 862, 2288, 788, 2321, 722, 2295, 2, 656, 2270, 623, 2196, 649, 2130, 1, 1144, 850, 2, 1163, 800, 1212, 767, 1265, 768, 3, 0, 1258, 1264, 1, 1054, 1792, 1, 1446, 1792, 1, 1258, 1264, 3, 0, 4456, 1159, 2, 4393, 984, 4302, 876, 4187, 820, 2, 4082, 768, 3974, 768, 3903, 768, 1, 3896, 768, 2, 3754, 768, 3642, 817, 3556, 893, 2, 3474, 966, 3423, 1061, 3391, 1146, 2, 3359, 1232, 3343, 1316, 3336, 1378, 2, 3332, 1409, 3330, 1435, 3329, 1454, 2, 3329, 1463, 3328, 1470, 3328, 1476, 1, 3328, 1482, 1, 3328, 1484, 1, 3328, 1485, 1, 3328, 1486, 1, 3328, 1491, 2, 3328, 1589, 3328, 1769, 3392, 1933, 2, 3425, 2018, 3478, 2104, 3560, 2172, 2, 3643, 2241, 3750, 2286, 3882, 2301, 2, 3988, 2313, 4308, 2304, 4453, 1982, 2, 4482, 1918, 4453, 1842, 4389, 1813, 2, 4324, 1784, 4248, 1812, 4219, 1877, 2, 4144, 2043, 3981, 2054, 3910, 2046, 2, 3822, 2037, 3764, 2008, 3723, 1975, 2, 3682, 1941, 3652, 1895, 3630, 1839, 2, 3585, 1724, 3584, 1588, 3584, 1486, 1, 3584, 1482, 2, 3584, 1479, 3584, 1474, 3585, 1467, 2, 3585, 1454, 3587, 1434, 3590, 1409, 2, 3596, 1360, 3608, 1297, 3631, 1236, 2, 3654, 1174, 3686, 1120, 3727, 1084, 2, 3765, 1049, 3818, 1024, 3896, 1024, 2, 3974, 1024, 4026, 1026, 4074, 1049, 2, 4114, 1069, 4168, 1115, 4216, 1246, 2, 4239, 1312, 4313, 1347, 4379, 1323, 2, 4446, 1299, 4480, 1226, 4456, 1159, 3, 0, 2937, 1494, 2, 2987, 1426, 3019, 1335, 3019, 1218, 2, 3019, 1122, 3000, 1040, 2963, 972, 2, 2926, 904, 2874, 857, 2819, 826, 2, 2715, 768, 2602, 768, 2561, 768, 1, 2176, 768, 2, 2105, 768, 2048, 825, 2048, 896, 1, 2048, 2176, 2, 2048, 2247, 2105, 2304, 2176, 2304, 1, 2624, 2304, 2, 2680, 2304, 2794, 2295, 2898, 2235, 2, 3012, 2168, 3102, 2046, 3102, 1854, 2, 3102, 1756, 3081, 1672, 3039, 1604, 2, 3011, 1557, 2975, 1521, 2937, 1494, 3, 0, 2693, 1050, 2, 2711, 1060, 2727, 1073, 2739, 1095, 2, 2751, 1118, 2763, 1156, 2763, 1218, 2, 2763, 1320, 2725, 1357, 2693, 1377, 2, 2651, 1402, 2597, 1408, 2566, 1408, 1, 2304, 1408, 1, 2304, 1024, 1, 2560, 1024, 2, 2600, 1024, 2653, 1027, 2693, 1050, 3, 0, 2397, 1664, 1, 2399, 1664, 1, 2608, 1664, 2, 2655, 1664, 2718, 1666, 2768, 1690, 2, 2791, 1701, 2808, 1716, 2820, 1737, 2, 2833, 1758, 2846, 1793, 2846, 1854, 2, 2846, 1952, 2807, 1991, 2769, 2013, 2, 2721, 2041, 2660, 2048, 2624, 2048, 1, 2304, 2048, 1, 2304, 1664, 1, 2397, 1664, 3, 0, 3520, 2769, 2, 3565, 2714, 3557, 2634, 3502, 2589, 2, 3447, 2544, 3367, 2552, 3322, 2607, 1, 2364, 3777, 1, 1883, 3296, 2, 1833, 3246, 1751, 3246, 1701, 3296, 2, 1652, 3346, 1652, 3427, 1701, 3477, 1, 2283, 4059, 2, 2309, 4084, 2344, 4098, 2380, 4096, 2, 2416, 4094, 2450, 4077, 2473, 4049, 1, 3520, 2769, 3],
    destructive: &[],
};

static TEXT_STRIKETHROUGH_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1280, 1306, 2, 1280, 1164, 1355, 1033, 1495, 933, 2, 1636, 832, 1840, 768, 2074, 768, 2, 2406, 768, 2684, 912, 2781, 1086, 2, 2815, 1148, 2893, 1170, 2955, 1136, 2, 3017, 1102, 3039, 1024, 3005, 962, 2, 2846, 676, 2458, 512, 2074, 512, 2, 1795, 512, 1538, 588, 1347, 725, 2, 1154, 861, 1024, 1064, 1024, 1306, 2, 1024, 1490, 1101, 1657, 1226, 1792, 1, 1667, 1792, 2, 1421, 1688, 1280, 1493, 1280, 1306, 3, 0, 3456, 2048, 2, 3527, 2048, 3584, 2105, 3584, 2176, 2, 3584, 2247, 3527, 2304, 3456, 2304, 1, 2856, 2304, 2, 2989, 2433, 3072, 2598, 3072, 2790, 2, 3072, 3021, 2940, 3222, 2751, 3361, 2, 2560, 3500, 2303, 3584, 2022, 3584, 2, 1607, 3584, 1254, 3417, 1071, 3143, 2, 1032, 3084, 1048, 3005, 1107, 2966, 2, 1165, 2926, 1245, 2942, 1284, 3001, 2, 1408, 3187, 1670, 3328, 2022, 3328, 2, 2254, 3328, 2457, 3258, 2600, 3154, 2, 2743, 3050, 2816, 2918, 2816, 2790, 2, 2816, 2592, 2655, 2400, 2361, 2304, 1, 640, 2304, 2, 569, 2304, 512, 2247, 512, 2176, 2, 512, 2105, 569, 2048, 640, 2048, 1, 3456, 2048, 3],
    destructive: &[],
};

static TEXT_STRIKETHROUGH_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1671, 1031, 2, 1902, 871, 2215, 768, 2560, 768, 2, 3248, 768, 3667, 1135, 3814, 1331, 2, 3857, 1388, 3845, 1468, 3789, 1510, 2, 3732, 1553, 3652, 1541, 3610, 1485, 2, 3501, 1339, 3152, 1024, 2560, 1024, 2, 2265, 1024, 2002, 1113, 1817, 1241, 2, 1628, 1372, 1536, 1530, 1536, 1664, 2, 1536, 1897, 1647, 2044, 1835, 2159, 2, 1927, 2215, 2035, 2262, 2154, 2304, 1, 1595, 2304, 2, 1407, 2158, 1280, 1955, 1280, 1664, 2, 1280, 1414, 1444, 1188, 1671, 1031, 3, 0, 4224, 2560, 2, 4295, 2560, 4352, 2617, 4352, 2688, 2, 4352, 2759, 4295, 2816, 4224, 2816, 1, 3525, 2816, 2, 3713, 2962, 3840, 3165, 3840, 3456, 2, 3840, 3770, 3655, 3999, 3411, 4142, 2, 3169, 4285, 2857, 4352, 2560, 4352, 2, 2272, 4352, 2028, 4319, 1819, 4230, 2, 1608, 4138, 1441, 3993, 1302, 3783, 2, 1262, 3724, 1278, 3645, 1337, 3606, 2, 1396, 3566, 1475, 3582, 1515, 3641, 2, 1631, 3815, 1760, 3926, 1921, 3994, 2, 2084, 4065, 2288, 4096, 2560, 4096, 2, 2823, 4096, 3087, 4035, 3281, 3922, 2, 3473, 3809, 3584, 3654, 3584, 3456, 2, 3584, 3223, 3473, 3076, 3285, 2961, 2, 3193, 2905, 3085, 2858, 2966, 2816, 1, 896, 2816, 2, 825, 2816, 768, 2759, 768, 2688, 2, 768, 2617, 825, 2560, 896, 2560, 1, 4224, 2560, 3],
    destructive: &[],
};

static TEXT_UNDERLINE_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1152, 512, 2, 1223, 512, 1280, 569, 1280, 640, 1, 1280, 2048, 2, 1280, 2464, 1632, 2816, 2048, 2816, 2, 2464, 2816, 2816, 2464, 2816, 2048, 1, 2816, 640, 2, 2816, 569, 2873, 512, 2944, 512, 2, 3015, 512, 3072, 569, 3072, 640, 1, 3072, 2048, 2, 3072, 2605, 2605, 3072, 2048, 3072, 2, 1491, 3072, 1024, 2605, 1024, 2048, 1, 1024, 640, 2, 1024, 569, 1081, 512, 1152, 512, 3, 0, 1024, 3456, 2, 1024, 3385, 1081, 3328, 1152, 3328, 1, 2944, 3328, 2, 3015, 3328, 3072, 3385, 3072, 3456, 2, 3072, 3527, 3015, 3584, 2944, 3584, 1, 1152, 3584, 2, 1081, 3584, 1024, 3527, 1024, 3456, 3],
    destructive: &[],
};

static TEXT_UNDERLINE_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1536, 896, 2, 1536, 825, 1479, 768, 1408, 768, 2, 1337, 768, 1280, 825, 1280, 896, 1, 1280, 2548, 2, 1280, 3260, 1852, 3840, 2560, 3840, 2, 3268, 3840, 3840, 3260, 3840, 2548, 1, 3840, 896, 2, 3840, 825, 3783, 768, 3712, 768, 2, 3641, 768, 3584, 825, 3584, 896, 1, 3584, 2548, 2, 3584, 3122, 3124, 3584, 2560, 3584, 2, 1996, 3584, 1536, 3122, 1536, 2548, 1, 1536, 896, 3, 0, 1280, 4224, 2, 1280, 4153, 1337, 4096, 1408, 4096, 1, 3712, 4096, 2, 3783, 4096, 3840, 4153, 3840, 4224, 2, 3840, 4295, 3783, 4352, 3712, 4352, 1, 1408, 4352, 2, 1337, 4352, 1280, 4295, 1280, 4224, 3],
    destructive: &[],
};

static TOOLBOX_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1282, 1152, 1, 1282, 1280, 1, 1024, 1280, 2, 741, 1280, 512, 1509, 512, 1792, 1, 512, 2816, 2, 512, 3099, 741, 3328, 1024, 3328, 1, 3072, 3328, 2, 3355, 3328, 3584, 3099, 3584, 2816, 1, 3584, 1792, 2, 3584, 1509, 3355, 1280, 3072, 1280, 1, 2818, 1280, 1, 2818, 1152, 2, 2818, 940, 2646, 768, 2434, 768, 1, 1666, 768, 2, 1454, 768, 1282, 940, 1282, 1152, 3, 0, 1666, 1024, 1, 2434, 1024, 2, 2504, 1024, 2562, 1081, 2562, 1152, 1, 2562, 1280, 1, 1538, 1280, 1, 1538, 1152, 2, 1538, 1081, 1595, 1024, 1666, 1024, 3, 0, 1024, 1536, 1, 3072, 1536, 2, 3213, 1536, 3328, 1651, 3328, 1792, 1, 3328, 2048, 1, 2816, 2048, 1, 2816, 1920, 2, 2816, 1849, 2759, 1792, 2688, 1792, 2, 2617, 1792, 2560, 1849, 2560, 1920, 1, 2560, 2048, 1, 1536, 2048, 1, 1536, 1920, 2, 1536, 1849, 1479, 1792, 1408, 1792, 2, 1337, 1792, 1280, 1849, 1280, 1920, 1, 1280, 2048, 1, 768, 2048, 1, 768, 1792, 2, 768, 1651, 883, 1536, 1024, 1536, 3, 0, 2560, 2304, 1, 2560, 2432, 2, 2560, 2503, 2617, 2560, 2688, 2560, 2, 2759, 2560, 2816, 2503, 2816, 2432, 1, 2816, 2304, 1, 3328, 2304, 1, 3328, 2816, 2, 3328, 2957, 3213, 3072, 3072, 3072, 1, 1024, 3072, 2, 883, 3072, 768, 2957, 768, 2816, 1, 768, 2304, 1, 1280, 2304, 1, 1280, 2433, 2, 1280, 2504, 1337, 2561, 1408, 2561, 2, 1479, 2561, 1536, 2504, 1536, 2433, 1, 1536, 2304, 1, 2560, 2304, 3],
    destructive: &[],
};

static TOOLBOX_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1536, 1152, 1, 1536, 1536, 1, 1024, 1536, 2, 741, 1536, 512, 1765, 512, 2048, 1, 512, 3840, 2, 512, 4123, 741, 4352, 1024, 4352, 1, 4097, 4352, 2, 4379, 4352, 4609, 4123, 4609, 3840, 1, 4609, 2048, 2, 4609, 1765, 4379, 1536, 4097, 1536, 1, 3584, 1536, 1, 3584, 1152, 2, 3584, 940, 3412, 768, 3200, 768, 1, 1920, 768, 2, 1708, 768, 1536, 940, 1536, 1152, 3, 0, 1920, 1024, 1, 3200, 1024, 2, 3271, 1024, 3328, 1081, 3328, 1152, 1, 3328, 1536, 1, 1792, 1536, 1, 1792, 1152, 2, 1792, 1081, 1849, 1024, 1920, 1024, 3, 0, 1024, 1792, 1, 4097, 1792, 2, 4238, 1792, 4353, 1907, 4353, 2048, 1, 4353, 2560, 1, 3584, 2560, 1, 3584, 2432, 2, 3584, 2361, 3527, 2304, 3456, 2304, 2, 3385, 2304, 3328, 2361, 3328, 2432, 1, 3328, 2560, 1, 1792, 2560, 1, 1792, 2432, 2, 1792, 2361, 1735, 2304, 1664, 2304, 2, 1593, 2304, 1536, 2361, 1536, 2432, 1, 1536, 2560, 1, 768, 2560, 1, 768, 2048, 2, 768, 1907, 883, 1792, 1024, 1792, 3, 0, 3328, 2816, 1, 3328, 2944, 2, 3328, 3015, 3385, 3072, 3456, 3072, 2, 3527, 3072, 3584, 3015, 3584, 2944, 1, 3584, 2816, 1, 4353, 2816, 1, 4353, 3840, 2, 4353, 3981, 4238, 4096, 4097, 4096, 1, 1024, 4096, 2, 883, 4096, 768, 3981, 768, 3840, 1, 768, 2816, 1, 1536, 2816, 1, 1536, 2944, 2, 1536, 3015, 1593, 3072, 1664, 3072, 2, 1735, 3072, 1792, 3015, 1792, 2944, 1, 1792, 2816, 1, 3328, 2816, 3],
    destructive: &[],
};

static WARNING_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1490, 582, 2, 1735, 147, 2361, 147, 2606, 582, 1, 3757, 2632, 2, 3997, 3058, 3688, 3585, 3199, 3585, 1, 897, 3585, 2, 407, 3585, 99, 3058, 339, 2632, 1, 1490, 582, 3, 0, 2383, 708, 2, 2236, 447, 1860, 447, 1713, 708, 1, 562, 2757, 2, 418, 3013, 603, 3329, 897, 3329, 1, 3199, 3329, 2, 3493, 3329, 3678, 3013, 3534, 2757, 1, 2383, 708, 3, 0, 2048, 2432, 2, 2154, 2432, 2240, 2518, 2240, 2624, 2, 2240, 2730, 2154, 2816, 2048, 2816, 2, 1942, 2816, 1856, 2730, 1856, 2624, 2, 1856, 2518, 1942, 2432, 2048, 2432, 3, 0, 2048, 1280, 2, 2119, 1280, 2176, 1337, 2176, 1408, 1, 2176, 2048, 2, 2176, 2119, 2119, 2176, 2048, 2176, 2, 1977, 2176, 1920, 2119, 1920, 2048, 1, 1920, 1408, 2, 1920, 1337, 1977, 1280, 2048, 1280, 3],
    destructive: &[],
};

static WARNING_20: Outline = Outline {
    grid: 20,
    ink: &[0, 1887, 910, 2, 2178, 379, 2941, 379, 3233, 910, 1, 4640, 3471, 2, 4921, 3983, 4551, 4609, 3967, 4609, 1, 1153, 4609, 2, 569, 4609, 199, 3983, 480, 3471, 1, 1887, 910, 3, 0, 3009, 1034, 2, 2814, 680, 2306, 680, 2111, 1034, 1, 704, 3595, 2, 517, 3936, 764, 4353, 1153, 4353, 1, 3967, 4353, 2, 4356, 4353, 4603, 3936, 4416, 3595, 1, 3009, 1034, 3, 0, 2560, 3264, 2, 2666, 3264, 2752, 3350, 2752, 3456, 2, 2752, 3562, 2666, 3648, 2560, 3648, 2, 2454, 3648, 2368, 3562, 2368, 3456, 2, 2368, 3350, 2454, 3264, 2560, 3264, 3, 0, 2560, 1664, 2, 2631, 1664, 2688, 1721, 2688, 1792, 1, 2688, 2816, 2, 2688, 2887, 2631, 2944, 2560, 2944, 2, 2489, 2944, 2432, 2887, 2432, 2816, 1, 2432, 1792, 2, 2432, 1721, 2489, 1664, 2560, 1664, 3],
    destructive: &[],
};

static WINDOW_NEW_16: Outline = Outline {
    grid: 16,
    ink: &[0, 2944, 512, 2, 3297, 512, 3584, 799, 3584, 1152, 1, 3584, 2432, 2, 3584, 2746, 3358, 3006, 3061, 3061, 2, 3006, 3358, 2746, 3584, 2432, 3584, 1, 1536, 3584, 2, 970, 3584, 512, 3126, 512, 2560, 1, 512, 1664, 2, 512, 1351, 737, 1090, 1035, 1035, 2, 1090, 737, 1351, 512, 1664, 512, 1, 2944, 512, 3, 0, 1024, 1302, 2, 875, 1355, 768, 1497, 768, 1664, 1, 768, 2560, 2, 768, 2984, 1112, 3328, 1536, 3328, 1, 2432, 3328, 2, 2599, 3328, 2741, 3221, 2794, 3072, 1, 1664, 3072, 2, 1311, 3072, 1024, 2785, 1024, 2432, 1, 1024, 1302, 3, 0, 1664, 768, 2, 1452, 768, 1280, 940, 1280, 1152, 1, 1280, 2432, 2, 1280, 2644, 1452, 2816, 1664, 2816, 1, 2944, 2816, 2, 3156, 2816, 3328, 2644, 3328, 2432, 1, 3328, 1152, 2, 3328, 940, 3156, 768, 2944, 768, 1, 1664, 768, 3, 0, 2688, 1280, 2, 2759, 1280, 2816, 1337, 2816, 1408, 1, 2816, 2048, 2, 2816, 2119, 2759, 2176, 2688, 2176, 2, 2617, 2176, 2560, 2119, 2560, 2048, 1, 2560, 1717, 1, 1883, 2395, 2, 1833, 2444, 1751, 2444, 1701, 2395, 2, 1652, 2345, 1652, 2263, 1701, 2213, 1, 2379, 1536, 1, 2048, 1536, 2, 1977, 1536, 1920, 1479, 1920, 1408, 2, 1920, 1337, 1977, 1280, 2048, 1280, 1, 2688, 1280, 3],
    destructive: &[],
};

static WINDOW_NEW_20: Outline = Outline {
    grid: 20,
    ink: &[0, 3584, 768, 2, 4008, 768, 4352, 1112, 4352, 1536, 1, 4352, 3072, 2, 4352, 3419, 4122, 3712, 3806, 3807, 2, 3711, 4122, 3419, 4352, 3072, 4352, 1, 1920, 4352, 2, 1284, 4352, 768, 3836, 768, 3200, 1, 768, 2048, 2, 768, 1701, 998, 1409, 1313, 1313, 2, 1409, 998, 1701, 768, 2048, 768, 1, 3584, 768, 3, 0, 1280, 1605, 2, 1127, 1694, 1024, 1859, 1024, 2048, 1, 1024, 3200, 2, 1024, 3695, 1425, 4096, 1920, 4096, 1, 3072, 4096, 2, 3261, 4096, 3426, 3993, 3514, 3840, 1, 2048, 3840, 2, 1624, 3840, 1280, 3496, 1280, 3072, 1, 1280, 1605, 3, 0, 2048, 1024, 2, 1765, 1024, 1536, 1253, 1536, 1536, 1, 1536, 3072, 2, 1536, 3355, 1765, 3584, 2048, 3584, 1, 3584, 3584, 2, 3867, 3584, 4096, 3355, 4096, 3072, 1, 4096, 1536, 2, 4096, 1253, 3867, 1024, 3584, 1024, 1, 2048, 1024, 3, 0, 3456, 1536, 2, 3527, 1536, 3584, 1593, 3584, 1664, 1, 3584, 2688, 2, 3584, 2759, 3527, 2816, 3456, 2816, 2, 3385, 2816, 3328, 2759, 3328, 2688, 1, 3328, 1973, 1, 2267, 3034, 2, 2217, 3084, 2135, 3084, 2085, 3034, 2, 2036, 2985, 2036, 2903, 2085, 2854, 1, 3147, 1792, 1, 2432, 1792, 2, 2361, 1792, 2304, 1735, 2304, 1664, 2, 2304, 1593, 2361, 1536, 2432, 1536, 1, 3456, 1536, 3],
    destructive: &[],
};

static ZOOM_IN_16: Outline = Outline {
    grid: 16,
    ink: &[0, 1664, 1024, 2, 1735, 1024, 1792, 1081, 1792, 1152, 1, 1792, 1536, 1, 2176, 1536, 2, 2247, 1536, 2304, 1593, 2304, 1664, 2, 2304, 1735, 2247, 1792, 2176, 1792, 1, 1792, 1792, 1, 1792, 2176, 2, 1792, 2247, 1735, 2304, 1664, 2304, 2, 1593, 2304, 1536, 2247, 1536, 2176, 1, 1536, 1792, 1, 1152, 1792, 2, 1081, 1792, 1024, 1735, 1024, 1664, 2, 1024, 1593, 1081, 1536, 1152, 1536, 1, 1536, 1536, 1, 1536, 1152, 2, 1536, 1081, 1593, 1024, 1664, 1024, 3, 0, 1664, 256, 2, 2442, 256, 3072, 886, 3072, 1664, 2, 3072, 2007, 2950, 2321, 2746, 2565, 1, 3546, 3366, 2, 3596, 3415, 3596, 3497, 3546, 3546, 2, 3497, 3596, 3415, 3596, 3366, 3546, 1, 2565, 2746, 2, 2321, 2950, 2007, 3072, 1664, 3072, 2, 886, 3072, 256, 2442, 256, 1664, 2, 256, 886, 886, 256, 1664, 256, 3, 0, 1664, 512, 2, 1028, 512, 512, 1028, 512, 1664, 2, 512, 2300, 1028, 2816, 1664, 2816, 2, 2300, 2816, 2816, 2300, 2816, 1664, 2, 2816, 1028, 2300, 512, 1664, 512, 3],
    destructive: &[],
};

static ZOOM_IN_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2176, 1408, 2, 2247, 1408, 2304, 1465, 2304, 1536, 1, 2304, 2048, 1, 2816, 2048, 2, 2887, 2048, 2944, 2105, 2944, 2176, 2, 2944, 2247, 2887, 2304, 2816, 2304, 1, 2304, 2304, 1, 2304, 2816, 2, 2304, 2887, 2247, 2944, 2176, 2944, 2, 2105, 2944, 2048, 2887, 2048, 2816, 1, 2048, 2304, 1, 1536, 2304, 2, 1465, 2304, 1408, 2247, 1408, 2176, 2, 1408, 2105, 1465, 2048, 1536, 2048, 1, 2048, 2048, 1, 2048, 1536, 2, 2048, 1465, 2105, 1408, 2176, 1408, 3, 0, 2176, 512, 2, 3095, 512, 3840, 1257, 3840, 2176, 2, 3840, 2589, 3689, 2968, 3440, 3259, 1, 4314, 4134, 2, 4364, 4183, 4364, 4265, 4314, 4314, 2, 4270, 4359, 4201, 4364, 4151, 4329, 1, 4134, 4314, 1, 3259, 3440, 2, 2968, 3689, 2589, 3840, 2176, 3840, 2, 1257, 3840, 512, 3095, 512, 2176, 2, 512, 1257, 1257, 512, 2176, 512, 3, 0, 2176, 768, 2, 1398, 768, 768, 1398, 768, 2176, 2, 768, 2954, 1398, 3584, 2176, 3584, 2, 2519, 3584, 2833, 3462, 3077, 3258, 2, 3143, 3203, 3203, 3143, 3258, 3077, 2, 3462, 2833, 3584, 2519, 3584, 2176, 2, 3584, 1398, 2954, 768, 2176, 768, 3],
    destructive: &[],
};

static ZOOM_OUT_16: Outline = Outline {
    grid: 16,
    ink: &[0, 2176, 1536, 2, 2247, 1536, 2304, 1593, 2304, 1664, 2, 2304, 1735, 2247, 1792, 2176, 1792, 1, 1152, 1792, 2, 1081, 1792, 1024, 1735, 1024, 1664, 2, 1024, 1593, 1081, 1536, 1152, 1536, 1, 2176, 1536, 3, 0, 1664, 256, 2, 2442, 256, 3072, 886, 3072, 1664, 2, 3072, 2007, 2950, 2321, 2746, 2565, 1, 3546, 3366, 2, 3596, 3415, 3596, 3497, 3546, 3546, 2, 3497, 3596, 3415, 3596, 3366, 3546, 1, 2565, 2746, 2, 2321, 2950, 2007, 3072, 1664, 3072, 2, 886, 3072, 256, 2442, 256, 1664, 2, 256, 886, 886, 256, 1664, 256, 3, 0, 1664, 512, 2, 1028, 512, 512, 1028, 512, 1664, 2, 512, 2300, 1028, 2816, 1664, 2816, 2, 2300, 2816, 2816, 2300, 2816, 1664, 2, 2816, 1028, 2300, 512, 1664, 512, 3],
    destructive: &[],
};

static ZOOM_OUT_20: Outline = Outline {
    grid: 20,
    ink: &[0, 2816, 2048, 2, 2887, 2048, 2944, 2105, 2944, 2176, 2, 2944, 2247, 2887, 2304, 2816, 2304, 1, 1536, 2304, 2, 1465, 2304, 1408, 2247, 1408, 2176, 2, 1408, 2105, 1465, 2048, 1536, 2048, 1, 2816, 2048, 3, 0, 2176, 512, 2, 3095, 512, 3840, 1257, 3840, 2176, 2, 3840, 2589, 3689, 2968, 3440, 3259, 1, 4314, 4134, 2, 4364, 4183, 4364, 4265, 4314, 4314, 2, 4270, 4359, 4201, 4364, 4151, 4329, 1, 4134, 4314, 1, 3259, 3440, 2, 2968, 3689, 2589, 3840, 2176, 3840, 2, 1257, 3840, 512, 3095, 512, 2176, 2, 512, 1257, 1257, 512, 2176, 512, 3, 0, 2176, 768, 2, 1398, 768, 768, 1398, 768, 2176, 2, 768, 2954, 1398, 3584, 2176, 3584, 2, 2519, 3584, 2833, 3462, 3077, 3258, 2, 3143, 3203, 3203, 3143, 3258, 3077, 2, 3462, 2833, 3584, 2519, 3584, 2176, 2, 3584, 1398, 2954, 768, 2176, 768, 3],
    destructive: &[],
};
