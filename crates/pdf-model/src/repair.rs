//! The classes of repair this crate's readers make, on `pdf_syntax`'s one channel (ADR 3477,
//! ADR 3505, ADR 3541).
//!
//! # Why this crate declares its own
//!
//! `pdf_syntax::repair` holds the channel — [`pdf_syntax::RepairClass`], [`pdf_syntax::Site`] and
//! the log on the [`pdf_syntax::Document`] — and the classes of the syntax layer. The page tree,
//! the content reader and the interpreter repair at a level that layer cannot name: a `/MediaBox`
//! that is a name, a `/Rotate` of 45, a `Q` with nothing saved. Their classes are declared here,
//! listed in [`CLASSES`], and recorded on the document the reader reads from, so a validator reads
//! one log and maps every class by its stable name.
//!
//! Where a repair is recorded:
//!
//! - **the page tree's** at [`pdf_syntax::Site::Object`] of the node or page that stated the
//!   entry (or [`pdf_syntax::Site::WholeFile`] where no object names it);
//! - **a content stream's** — what lexing it, reading its inline objects and interpreting its
//!   operators needed — at [`pdf_syntax::Site::Content`] of the page or form `XObject` whose stream
//!   it is, so a converter can tell a repair that crosses a rewrite byte for byte (ADR 3521).
//!
//! What is **not** a class is said beside the code, with a `// not a repair:` comment naming the
//! clause that makes the reading the specification's own.

use pdf_syntax::RepairClass;

macro_rules! classes {
    ($($(#[$doc:meta])* $item:ident = $name:literal, $clause:literal, $instead:literal;)*) => {
        $(
            $(#[$doc])*
            pub static $item: RepairClass = RepairClass {
                name: $name,
                clause: $clause,
                read_instead: $instead,
            };
        )*
        /// Every class this crate records, in declaration order (ADR 3477).
        pub static CLASSES: &[&RepairClass] = &[$(&$item),*];
    };
}

classes! {
    // ---- the page tree, §7.7.2 to §7.7.3.4 and §14.11.2 ------------------------------------

    /// A document catalog that could not be read, so no page tree was reached through it.
    CATALOG_UNREADABLE = "model/catalog-unreadable", "ISO 32000-2 §7.7.2",
        "a document catalog that could not be read was read as one naming no page tree";
    /// A root `/Count` that is absent, no integer, or no positive count of leaves; and any node's
    /// that is below the number of its own `/Kids` and of the pages they lead to (ADR 9801).
    PAGE_COUNT_UNUSABLE = "model/page-count-unusable", "ISO 32000-2 §7.7.3.2",
        "a page tree node whose /Count is absent, not a positive integer or below the pages its \
         Kids lead to was counted by walking its leaves";
    /// A page tree that reaches no page, replaced by the page objects a scan of the file finds.
    PAGE_TREE_FOUND_BY_SCANNING = "model/page-tree-found-by-scanning", "ISO 32000-2 §7.7.3.2",
        "a page tree that reaches no page was replaced by the page objects a scan of the file \
         found";
    /// A page object whose dictionary stops part way, read as the entries before the damage.
    PAGE_DICTIONARY_DAMAGED = "model/page-dictionary-damaged", "ISO 32000-2 §7.7.3.3",
        "a page object whose dictionary does not parse was read as the entries before the damage";
    /// A `/Kids` element that is neither a reference nor a dictionary.
    KIDS_ENTRY_NOT_A_NODE = "model/kids-entry-not-a-node", "ISO 32000-2 §7.7.3.2",
        "a /Kids element that is not a reference to a page tree node or page was skipped";
    /// A `/Kids` element naming the node it is in, or a node above it.
    PAGE_TREE_CYCLE = "model/page-tree-cycle", "ISO 32000-2 §7.7.3.2",
        "a /Kids element naming a node above it in the tree was skipped";
    /// A `/Resources` that is not a dictionary, read as the one an ancestor states.
    RESOURCES_NOT_A_DICTIONARY = "model/resources-not-a-dictionary", "ISO 32000-2 §7.7.3.3",
        "a /Resources entry that is not a dictionary was read as the one an ancestor states, or \
         as none";
    /// A page whose whole ancestry states no `/Resources`.
    RESOURCES_ABSENT = "model/resources-absent", "ISO 32000-2 §7.7.3.4",
        "a page whose ancestry states no /Resources, which Table 31 requires, was read with an \
         empty resource dictionary";
    /// A page whose ancestry states no usable `/MediaBox`, drawn on this reader's own box.
    MEDIA_BOX_SUBSTITUTED = "model/media-box-substituted", "ISO 32000-2 §7.7.3.3",
        "a page whose ancestry states no /MediaBox that is a rectangle with an area was read on \
         this reader's own box";
    /// A `/CropBox`, `/BleedBox`, `/TrimBox` or `/ArtBox` that is no rectangle with an area.
    PAGE_BOUNDARY_UNUSABLE = "model/page-boundary-unusable", "ISO 32000-2 §14.11.2.1",
        "a /CropBox, /BleedBox, /TrimBox or /ArtBox that is not a rectangle with an area was \
         read as absent";
    /// One of the five page boundaries stated as an array of more than four numbers.
    PAGE_BOUNDARY_PAST_FOUR = "model/page-boundary-past-four", "ISO 32000-2 §7.9.5",
        "a /MediaBox, /CropBox, /BleedBox, /TrimBox or /ArtBox of more than four numbers was read \
         as the rectangle its first four state";
    /// A `/Rotate` that is not an integer.
    ROTATE_NOT_AN_INTEGER = "model/rotate-not-an-integer", "ISO 32000-2 §7.7.3.3",
        "a /Rotate that is not an integer was read as the value an ancestor states, or 0";
    /// A `/Rotate` that is an integer and not a multiple of 90.
    ROTATE_NOT_A_MULTIPLE_OF_NINETY = "model/rotate-not-a-multiple-of-ninety",
        "ISO 32000-2 §7.7.3.3",
        "a /Rotate that is not a multiple of 90 was read as the multiple of 90 below it";
    /// A `/UserUnit` that is not a positive number.
    USER_UNIT_UNUSABLE = "model/user-unit-unusable", "ISO 32000-2 §7.7.3.3",
        "a /UserUnit that is not a positive finite number was read as 1";

    // ---- a content stream: its parts, its inline objects, §7.7.3.3, §7.8.2, §8.9.7 ----------

    /// An entry of `/Contents` that is not a stream.
    CONTENTS_ENTRY_NOT_A_STREAM = "model/contents-entry-not-a-stream", "ISO 32000-2 §7.7.3.3",
        "an entry of a page's /Contents that is not a stream was read as no content";
    /// An inline dictionary or array holding a token that is no object where one belongs.
    INLINE_OBJECT_MALFORMED = "model/inline-object-malformed", "ISO 32000-2 §7.8.2",
        "a dictionary or array written inside a content stream holding a token that is no \
         object where one belongs was read without it";
    /// An inline image dictionary naming one key twice, abbreviated and in full.
    INLINE_IMAGE_KEY_TWICE = "model/inline-image-key-twice", "ISO 32000-2 §8.9.7",
        "an inline image dictionary stating one key twice was read at one of them";
    /// An inline image `/CS` naming a space the resources do not define.
    INLINE_IMAGE_COLOUR_SPACE_UNRESOLVED = "model/inline-image-colour-space-unresolved",
        "ISO 32000-2 §8.9.7",
        "an inline image /ColorSpace naming no space the resources define was read as a device \
         space";
    /// Inline image data whose `/L` is no length, or whose extent does not end at `EI`.
    INLINE_IMAGE_DATA_EXTENT = "model/inline-image-data-extent", "ISO 32000-2 §8.9.7",
        "inline image data whose /L is no length, or whose stated or computed length does not \
         end at EI, was read to the EI found";

    // ---- images and their soft masks, §8.9.5.1 and §11.6.5.2 ---------------------------------

    /// An image whose depth no codec states and whose `/BitsPerComponent` is not an integer.
    IMAGE_DEPTH_ABSENT = "model/image-depth-absent", "ISO 32000-2 §8.9.5.1",
        "an image or soft mask with no /BitsPerComponent that is a non-negative integer, which \
         Table 87 requires where no codec states the depth, was read at 8 bits";
    /// An image whose `/BitsPerComponent` contradicts the depth its codec delivers.
    IMAGE_DEPTH_CONTRADICTS_CODEC = "model/image-depth-contradicts-codec", "ISO 32000-2 §8.9.5.1",
        "an image whose /BitsPerComponent contradicts the depth Table 87 fixes for its \
         DCTDecode, CCITTFaxDecode or JBIG2Decode filter was read at the codec's depth";
    /// A soft mask whose data does not decode.
    SOFT_MASK_UNDECODABLE = "model/soft-mask-undecodable", "ISO 32000-2 §11.6.5.2",
        "a soft mask whose data did not decode was not applied, and its image was drawn without \
         it";
    /// A JPEG 2000 image's `/SMaskInData` that is no integer.
    SOFT_MASK_IN_DATA_UNUSABLE = "model/soft-mask-in-data-unusable", "ISO 32000-2 §8.9.5.1",
        "a JPEG 2000 image's /SMaskInData that is no integer was read as 0, and any opacity its \
         codestream encodes ignored";
    /// A `/Luminosity` soft mask's `/BC` that is not as many numbers as its group's `/CS` has
    /// components.
    SOFT_MASK_BACKDROP_UNUSABLE = "model/soft-mask-backdrop-unusable", "ISO 32000-2 §11.6.5.1",
        "a luminosity soft mask's /BC that is not n numbers, n the components of its group's /CS, \
         was read as absent, the space's initial colour its backdrop";

    // ---- the interpreter's operands, §7.8.2, §8.4.2, §8.6.8, §9.4.1 -------------------------

    /// An operator given an operand of a type its table does not state.
    OPERAND_OF_THE_WRONG_TYPE = "model/operand-of-the-wrong-type", "ISO 32000-2 §7.8.2",
        "an operator given an operand of a type its table does not state was not carried out";
    /// An operator given fewer operands than its table states.
    OPERATOR_SHORT_OF_OPERANDS = "model/operator-short-of-operands", "ISO 32000-2 §7.8.2",
        "an operator given fewer operands than its table states was carried out with what was \
         there, or not at all";
    /// A `Q` with no `q` before it in the same stream.
    RESTORE_WITH_NOTHING_SAVED = "model/restore-with-nothing-saved", "ISO 32000-2 §8.4.2",
        "a Q with no q before it in the same content stream was ignored";
    /// A `q` its stream ends with no `Q` to balance.
    SAVE_LEFT_OPEN = "model/save-left-open", "ISO 32000-2 §8.4.2",
        "a q with no Q after it in the same content stream was read as if balanced where the \
         stream ended, the state it saved discarded there";
    /// A text-showing or text-positioning operator outside `BT` … `ET`.
    TEXT_OPERATOR_OUTSIDE_A_TEXT_OBJECT = "model/text-operator-outside-a-text-object",
        "ISO 32000-2 §9.4.1",
        "a text operator outside BT and ET was carried out as if inside a text object";
    /// Colour operands whose count is not the current colour space's.
    COLOUR_OPERANDS_DO_NOT_FIT_THE_SPACE = "model/colour-operands-do-not-fit-the-space",
        "ISO 32000-2 §8.6.8",
        "a colour operator given a number of operands other than the current colour space's \
         components was read in the device space with that many, or not at all";
    /// Operands left in front of the ones an operator takes.
    OPERANDS_LEFT_OVER = "model/operands-left-over", "ISO 32000-2 §7.8.2",
        "operands left over in front of an operator's own were dropped, and the operator given \
         the last of them";

    // ---- the interpreter's sections and resources, §7.8.2, §8.4.5, §8.10.2, §10.5, §14.6 ------

    /// An `EX` with no `BX` open, or a `BX` its stream leaves open.
    COMPATIBILITY_SECTIONS_UNBALANCED = "model/compatibility-sections-unbalanced",
        "ISO 32000-2 §7.8.2",
        "a BX or EX without its pair was read as if the pair were there: an EX ending nothing \
         was ignored, and a section left open ended with its stream";
    /// An `EMC` with no marked-content sequence open, or a sequence its stream leaves open.
    MARKED_CONTENT_UNBALANCED = "model/marked-content-unbalanced", "ISO 32000-2 §14.6.1",
        "a BMC or BDC without its balancing EMC was read as if the EMC were there: an EMC \
         ending nothing was ignored, and a sequence left open ended with its stream";
    /// A `BDC` naming a property list its resources do not hold as a dictionary.
    PROPERTY_LIST_UNRESOLVED = "model/property-list-unresolved", "ISO 32000-2 §14.6.2",
        "a BDC naming a property list the Properties resources do not hold as a dictionary was \
         read as stating no properties, and an optional-content sequence as shown; an AF section \
         whose named resource is the array of file specifications itself was associated with \
         those files";
    /// A graphics state parameter dictionary's entry of a type Table 57 does not give it.
    GRAPHICS_STATE_ENTRY_OF_THE_WRONG_TYPE = "model/graphics-state-entry-of-the-wrong-type",
        "ISO 32000-2 §8.4.5",
        "a graphics state parameter dictionary entry of a type Table 57 does not give it was \
         ignored, and the parameter left as it was";
    /// An external object's `/Type` that is not `XObject`.
    XOBJECT_TYPE_WRONG = "model/xobject-type-wrong", "ISO 32000-2 §8.8.1",
        "an external object whose Type is present and is not XObject was drawn by its Subtype";
    /// A `/TR` or `/TR2` that is no function, array of four functions or name Table 57 gives.
    TRANSFER_FUNCTION_UNREADABLE = "model/transfer-function-unreadable", "ISO 32000-2 §10.5",
        "a transfer function that could not be read was ignored, and the transfer in force left \
         as it was";
    /// A form's `/Matrix` that is not an array of six numbers.
    FORM_MATRIX_MALFORMED = "model/form-matrix-malformed", "ISO 32000-2 §8.10.2",
        "a form's /Matrix that is not six numbers was read as the identity, or from the first \
         six numbers it holds";
    /// A form's `/BBox` absent, or not an array of four numbers.
    FORM_BBOX_UNUSABLE = "model/form-bbox-unusable", "ISO 32000-2 §8.10.2",
        "a form with no /BBox of four numbers was drawn unclipped, clipped to the first four \
         numbers its /BBox holds, or, as an annotation's appearance, given the annotation \
         rectangle's dimensions at the origin";
    /// A catalog's `/PageMode`, `/PageLayout` or `/ViewerPreferences` of a type or name Table 29
    /// does not give it.
    CATALOG_DISPLAY_ENTRY_UNUSABLE = "model/catalog-display-entry-unusable", "ISO 32000-2 §7.7.2",
        "a catalog's /PageMode, /PageLayout or /ViewerPreferences of a type or a name Table 29 does \
         not give it was read as absent, and the entry's default used";
    /// A viewer preference of a type or name Table 147 does not give it.
    VIEWER_PREFERENCE_UNUSABLE = "model/viewer-preference-unusable", "ISO 32000-2 §12.2",
        "a viewer preference of a type or a name Table 147 does not give it was read as absent, \
         and the entry's default used";
    /// An action's entry of a type or value its table does not give it.
    ACTION_ENTRY_UNUSABLE = "model/action-entry-unusable", "ISO 32000-2 §12.6.4",
        "an action entry of a type or value its table does not give it was read as absent: a \
         boolean, flag word or number as its default, a number past its range as the nearer end, \
         a negative index as naming no target";
    /// A page's `/Annots` that is not an array.
    PAGE_ANNOTS_NOT_AN_ARRAY = "model/page-annots-not-an-array", "ISO 32000-2 §7.7.3.3",
        "a page whose /Annots is neither absent nor an array, which Table 31 requires, was read \
         as listing no annotation";
    /// An annotation's entry of a type or value its table does not give it.
    ANNOTATION_ENTRY_UNUSABLE = "model/annotation-entry-unusable", "ISO 32000-2 §12.5.2",
        "an annotation entry of a type or value its table does not give it was read as absent, \
         or a number outside its range as the nearer end of it";
    /// A free text annotation with no `/DA`, which Table 177 requires of it.
    FREE_TEXT_DEFAULT_APPEARANCE_FROM_FORM = "model/free-text-default-appearance-from-form",
        "ISO 32000-2 §12.5.6.6",
        "a free text annotation with no /DA, which Table 177 requires, was laid out with the \
         interactive form's /DA";
    /// An interactive form dictionary, or a field's entry, of a type or value its table does not
    /// give it.
    FIELD_ENTRY_UNUSABLE = "model/field-entry-unusable", "ISO 32000-2 §12.7",
        "an /AcroForm, or a field entry, of a type or value its table does not give it was read \
         as absent, and an index naming no option dropped";
    /// An optional content group's `/Name` absent or not a text string.
    OPTIONAL_CONTENT_GROUP_NAME_UNUSABLE = "model/optional-content-group-name-unusable",
        "ISO 32000-2 §8.11.2.1",
        "an optional content group whose required /Name is absent or not a text string was named \
         by the empty string";
    /// A file specification naming no file, or an embedded file stream's `/Params` that is no
    /// dictionary.
    FILE_SPECIFICATION_ENTRY_UNUSABLE = "model/file-specification-entry-unusable",
        "ISO 32000-2 §7.11.3",
        "a file specification in which no /UF, /F, /DOS, /Mac or /Unix is a string, where Table \
         43 requires /F, was shown with the empty name, and an embedded file stream's /Params \
         that is no dictionary was read as absent";
    /// An optional content properties dictionary's `/D`, or a group's `/Usage` or one of its
    /// dictionaries, absent where required or not a dictionary.
    OPTIONAL_CONTENT_ENTRY_UNUSABLE = "model/optional-content-entry-unusable",
        "ISO 32000-2 §8.11.4",
        "an /OCProperties whose required /D is absent or no dictionary was read with every group \
         on, and a group's /Usage, or an entry of it, that is no dictionary was read as absent";
    /// A form's `/Resources` present and not a dictionary.
    FORM_RESOURCES_NOT_A_DICTIONARY = "model/form-resources-not-a-dictionary",
        "ISO 32000-2 §8.10.2",
        "a form's /Resources that is not a dictionary was read as the dictionary of a stream, or \
         else as absent, the form's names then looked up in the page's resources";
    /// A form's, an appearance's or a page's `/Group` that is no dictionary, or a group attributes
    /// dictionary whose required `/S` is absent or no name.
    GROUP_ATTRIBUTES_UNUSABLE = "model/group-attributes-unusable", "ISO 32000-2 §8.10.3",
        "a /Group that is not a dictionary, or a group attributes dictionary whose required /S is \
         absent or not a name, was read as stating no group";
    /// A tiling pattern's required `/BBox` or `/Resources` absent or of a shape Table 74 does not
    /// give it.
    TILING_PATTERN_ENTRY_UNUSABLE = "model/tiling-pattern-entry-unusable", "ISO 32000-2 §8.7.3.1",
        "a tiling pattern whose /BBox is not four finite numbers was tiled from a cell of its step's \
         size at the origin, unclipped, and one whose /Resources is absent or no dictionary was \
         read as the dictionary of a stream, or else as defining nothing";
    /// A tiling or shading pattern's `/Matrix` that is present and is not an array of six numbers.
    PATTERN_MATRIX_MALFORMED = "model/pattern-matrix-malformed", "ISO 32000-2 §8.7.2",
        "a pattern's /Matrix that is not an array of six numbers was read as the identity, the \
         entry's default";
    /// A graphics state's `/CA` or `/ca` outside the range 0.0 to 1.0.
    ALPHA_CONSTANT_OUT_OF_RANGE = "model/alpha-constant-out-of-range", "ISO 32000-2 §11.3.7.2",
        "an alpha constant outside the range 0.0 to 1.0 was read as the nearer end of the range";
    /// A resource category of a stream's `/Resources` that is not a dictionary.
    RESOURCE_CATEGORY_NOT_A_DICTIONARY = "model/resource-category-not-a-dictionary",
        "ISO 32000-2 §7.8.3",
        "a resource category (/Font, /XObject and the rest) that is not the dictionary Table 34 \
         gives it was read as an empty one";
    /// A `/BM` naming a blend mode neither Table 134 nor Table 135 lists.
    BLEND_MODE_UNKNOWN = "model/blend-mode-unknown", "ISO 32000-2 §11.6.3",
        "a /BM name that neither Table 134 nor Table 135 lists was read as Normal";
    /// A halftone's `/HT` of a type Table 57 does not give it, or naming a halftone other than
    /// `/Default`.
    HALFTONE_UNREADABLE = "model/halftone-unreadable", "ISO 32000-2 §8.4.5",
        "an /HT that is no halftone dictionary, stream or the name Default was ignored, and the \
         halftone's transfer function left as it was";
    /// A halftone's `/TransferFunction` that is no function and not the name `/Identity`.
    HALFTONE_TRANSFER_FUNCTION_UNREADABLE = "model/halftone-transfer-function-unreadable",
        "ISO 32000-2 §10.6.5.2",
        "a halftone's /TransferFunction that could not be read was ignored, and the transfer \
         function of the graphics state used for its component";

    // ---- a Type 3 font, §9.6.4 ----------------------------------------------------------------

    /// A Type 3 font's `/FontMatrix` of more than the six numbers Table 110 states.
    TYPE3_FONT_MATRIX_LONG = "model/type3-font-matrix-long", "ISO 32000-2 §9.6.4",
        "a Type 3 /FontMatrix of more than six elements was read from its first six, each a \
         number";
    /// A Type 3 font's `/Resources` that is present and is no dictionary.
    TYPE3_RESOURCES_NOT_A_DICTIONARY = "model/type3-resources-not-a-dictionary",
        "ISO 32000-2 §9.6.4",
        "a Type 3 font's /Resources that is no dictionary was read as absent, its glyphs read \
         against the page's resources";
    /// A Type 3 font's `/CharProcs` value that is present and is no content stream.
    TYPE3_GLYPH_NOT_A_STREAM = "model/type3-glyph-not-a-stream", "ISO 32000-2 §9.6.4",
        "a Type 3 /CharProcs value that is no content stream was read as no glyph description, \
         the code painting nothing and advancing by its width";

    // ---- rich text, §12.7.4.3 and the XFA 3.3 grammar it names ---------------------------------

    /// A field's `/RV` or an annotation's `/RC` that is not well-formed XML.
    RICH_TEXT_MALFORMED = "model/rich-text-malformed", "ISO 32000-2 §12.7.4.3",
        "a rich text string (/RV or /RC) that is not well-formed XML was not read as rich text, \
         and the field's or the annotation's plain text was drawn in its place, or its characters \
         were shown as far as they read; an entity reference in it that XML 1.0 does not define \
         was kept as the text it is written as";
    /// An attribute of a rich text string's markup that does not read as its grammar's value.
    RICH_TEXT_ATTRIBUTE_UNUSABLE = "model/rich-text-attribute-unusable", "ISO 32000-2 §12.7.4.3",
        "an ol start, an li value or a body's xfa:spec in a rich text string that does not read \
         as the number or version its grammar gives it was read as absent";

    // ---- an XFA template, §12.7.3's `/XFA` and the XFA 3.3 grammar it names ------------------

    /// An attribute of an XFA template that does not read as the value its grammar gives it.
    XFA_TEMPLATE_ATTRIBUTE_UNUSABLE = "model/xfa-template-attribute-unusable",
        "ISO 32000-2 §12.7.3",
        "an attribute of an XFA template that does not read as the value its grammar gives it (an \
         occur bound, a fracDigits or leadDigits, a measurement, an anchor, a rotation, a font \
         size, a colour) was read as absent, the grammar's default standing in its place";
    /// An XFA template's `contentArea` stating no `w` or no `h`, both mandatory.
    XFA_CONTENT_AREA_SIZE_ABSENT = "model/xfa-content-area-size-absent",
        "ISO 32000-2 §12.7.3",
        "a contentArea of an XFA template that states no w or no h, which XFA 3.3 makes \
         mandatory, was given its stated minimum or zero in its place, the inference XFA 3.3 \
         allows so that processing continues";
    /// A `locale` of an XFA `localeSet` packet stating no `name`.
    XFA_LOCALE_NAME_ABSENT = "model/xfa-locale-name-absent", "ISO 32000-2 §12.7.3",
        "a locale of an XFA localeSet packet with no name, which XFA 3.3 says must be supplied, was \
         not kept, so no picture clause reads its symbols or patterns";
    /// A `config` packet the array form of an XFA resource states, which does not read.
    XFA_CONFIG_UNREADABLE = "model/xfa-config-unreadable", "ISO 32000-2 §K.2",
        "a config packet of an XFA resource that did not decode or read as XML was set aside, and \
         the form read under XFA 3.3's configuration defaults: its locale and its validation \
         activities, and no mapping rule it may state";
    /// A BMP in an XFA `image` whose file header places its bits at offset 0, read where a packed
    /// bitmap's begin (ADR 8638).
    XFA_BMP_OFFSET_ZERO = "model/xfa-bmp-offset-zero", "ISO 32000-2 §12.7.3",
        "a BMP in an XFA image whose file header states its bits begin at byte 0, on the header \
         itself, had its bits read after its colour table, where a packed bitmap's begin";
    /// An XFA packet's entity or character reference that XML does not define.
    XFA_REFERENCE_UNDEFINED = "model/xfa-reference-undefined", "ISO 32000-2 §12.7.3",
        "an entity reference in an XFA packet that XML 1.0 does not define, or a character \
         reference naming no character, was kept as the text it is written as";

    // ---- portable collections, §12.3.5 ----------------------------------------------------------

    /// A collection split's `/Position` or a folder's `/ID` of a type or value its table does not
    /// give it.
    COLLECTION_ENTRY_UNUSABLE = "model/collection-entry-unusable", "ISO 32000-2 §12.3.5",
        "a collection split's /Position outside 0 to 100 was read as the nearer end, or of another \
         type as absent, and a folder's required /ID that is no non-negative integer as 0";
    /// An outline item's `/F` or `/C` of a type or value Table 151 does not give it.
    OUTLINE_ENTRY_UNUSABLE = "model/outline-entry-unusable", "ISO 32000-2 §12.3.3",
        "an outline item's /F that is no integer was read as 0, and a /C that is not three numbers \
         from 0.0 to 1.0 as black where it is no array, each other component as 0 and each number \
         outside the range as the nearer end";
    /// A page label dictionary's `/St` that is no integer of at least 1.
    PAGE_LABEL_ENTRY_UNUSABLE = "model/page-label-entry-unusable", "ISO 32000-2 §12.4.2",
        "a page label range's /St that is no integer of at least 1 was read as 1, its default";
    /// A page label whose value its range's style writes past this reader's bound.
    PAGE_LABEL_PAST_A_BOUND = "model/page-label-past-a-bound", "ISO 32000-2 §12.4.2",
        "a page label's numeric portion past 3999 in Roman numerals or 64 repeated letters was \
         written in decimal";

    // ---- document requirements, §12.11, and media criteria, §13.2.3 ----------------------------

    /// A requirement dictionary's `/Penalty` of a type or value Table 273 does not give it.
    REQUIREMENT_ENTRY_UNUSABLE = "model/requirement-entry-unusable", "ISO 32000-2 §12.11.1",
        "a requirement's /Penalty outside 0 to 100 was read as the nearer end, and one that is no \
         integer as its default 100";
    /// A media criteria dictionary's `/L` that is not an array of language identifiers.
    MEDIA_CRITERION_UNUSABLE = "model/media-criterion-unusable", "ISO 32000-2 §13.2.3",
        "a media criteria dictionary's /L that is no array, or an element of it that is no text \
         string, was read as absent, so it decided nothing about the object's viability";

    // ---- logical structure and page output, §14.8.5, §14.11, and §7.4.9 -----------------------

    /// A structure element's span or writing mode of a type or value its table does not give it.
    STRUCTURE_ATTRIBUTE_UNUSABLE = "model/structure-attribute-unusable", "ISO 32000-2 §14.8.5",
        "a table cell's /RowSpan or /ColSpan that is no integer of at least 1 was read as 1, a \
         /WritingMode that is none of Table 378's names as LrTb, and a /TextDecorationType, \
         /TextPosition or PrintField /Checked that is none of its table's names as its default";
    /// An output intent whose `/DestOutputProfile` is no profile this reader can take: no stream, no
    /// ICC profile, a damaged one, or one of a class Table 67 does not admit.
    OUTPUT_INTENT_PROFILE_UNUSABLE = "model/output-intent-profile-unusable", "ISO 32000-2 §14.11.5",
        "an output intent whose /DestOutputProfile is damaged, or is no profile of a kind this \
         reader reads, was read as one that states no profile";
    /// An output intent's profile whose filters read it to the end and reported an error over it.
    OUTPUT_INTENT_PROFILE_DOUBTED = "model/output-intent-profile-doubted", "ISO 32000-2 §14.11.5",
        "an output intent's profile whose stream decoded to its end with an error over the bytes, \
         such as a check value that is not theirs, was used as it decoded";
    /// A JPEG 2000 image's own ICC profile that is damaged or is none.
    JPX_PROFILE_UNUSABLE = "model/jpx-profile-unusable", "ISO 32000-2 §7.4.9",
        "a JPEG 2000 image's own ICC profile that is damaged was not used, and its next colour \
         specification, or else the device space of its channels, was drawn";
    /// A page's `/BoxColorInfo`, or one of its box style dictionaries' entries, of a type or value
    /// Table 396 or Table 397 does not give it.
    BOX_COLOUR_INFO_UNUSABLE = "model/box-colour-info-unusable", "ISO 32000-2 §14.11.2.2",
        "a page's /BoxColorInfo, or a box style's /C, /W, /S or /D, of a type or value Tables 396 \
         and 397 do not give it was read as absent, and the guideline drawn in its default";

    // ---- metadata, §14.3.2 -------------------------------------------------------------------

    /// An XMP packet's entity or character reference that XML does not define.
    XMP_REFERENCE_UNDEFINED = "model/xmp-reference-undefined", "ISO 32000-2 §14.3.2",
        "an entity reference in a metadata stream's XMP packet that XML 1.0 does not define, or a \
         character reference naming no character, was kept as the text it is written as";

    // ---- measurement, §12.9 and §12.10.5 -------------------------------------------------------

    /// A number format's, a point data dictionary's or a geospatial measure dictionary's entry of a
    /// type or value its table does not give it.
    MEASUREMENT_ENTRY_UNUSABLE = "model/measurement-entry-unusable", "ISO 32000-2 §12.9",
        "a number format's /D that is no positive integer was read at its default, a point data \
         dictionary's required /Names or /XPTS that is no array was read as an empty one, and a \
         geospatial measure's point that is no pair of numbers was left out, a registration point \
         with the point it is paired with";

    // ---- a coordinate system's Well Known Text, §12.10.3 and ISO 19162 ------------------------

    /// A system, a datum or a unit of a `/WKT` string with no name.
    WKT_NAME_ABSENT = "model/wkt-name-absent", "ISO 32000-2 §12.10.3",
        "a coordinate system, datum or unit that the /WKT string's grammar (ISO 19162) gives a \
         name and the string states without one was named by the empty string";
    /// An `ID` or `AUTHORITY` of a `/WKT` string whose EPSG code is text that is not a number.
    WKT_IDENTIFIER_UNUSABLE = "model/wkt-identifier-unusable", "ISO 32000-2 §12.10.3",
        "an EPSG identifier in a /WKT string whose code is not a whole number was read as no \
         identifier, the component then known by its name alone";
    /// A `Mercator_Auxiliary_Sphere` projection of a `/WKT` string with no
    /// `Auxiliary_Sphere_Type`.
    WKT_AUXILIARY_SPHERE_TYPE_ABSENT = "model/wkt-auxiliary-sphere-type-absent",
        "ISO 32000-2 §12.10.4",
        "a Mercator_Auxiliary_Sphere projection stating no Auxiliary_Sphere_Type was read as \
         type 0, the sphere of the ellipsoid's semi-major axis";
    /// A projection of a `/WKT` string stating no false easting, or no false northing.
    WKT_FALSE_ORIGIN_ABSENT = "model/wkt-false-origin-absent", "ISO 32000-2 §12.10.4",
        "a projection whose /WKT string states no false easting or no false northing, each among \
         the parameters IOGP Guidance Note 7-2 requires to define its method, was evaluated with \
         zero in its place";
}

/// The [`pdf_syntax::Cut`] of a reading that asked `spent` of `bound`, whose figure is `limit`.
pub(crate) fn cut(
    bound: &'static pdf_syntax::BoundClass,
    at: pdf_syntax::Site,
    spent: usize,
    limit: usize,
) -> pdf_syntax::Cut {
    // not a repair: this reader's own counts, widened to be reported.
    let count = |figure| u64::try_from(figure).unwrap_or(u64::MAX);
    pdf_syntax::Cut {
        bound,
        at,
        spent: count(spent),
        limit: count(limit),
    }
}

// The bounds this crate's readers keep against a hostile file, each a cut on the same channel
// when a reading runs out of it (ADR 4393, `doc/questions/A1746`). A bound is not a repair: the
// file may be valid, and a validator maps every one to "not fully read". The figures are each
// reader's own and are argued beside it; ADR 4396 argues the walks'.
pdf_syntax::bound_classes! {
    /// Levels of §7.7.3.2's page tree walked down, or climbed by `/Parent` from one page
    /// (ADR 9630).
    PAGE_TREE_DEPTH = "model/page-tree-depth",
        "levels of the page tree, per walk down it or climb up it",
        "the nodes past the bound are not read: the pages below them are not counted, or what \
         they pass down is not inherited";
    /// Nodes of §7.7.3.2's page tree entered (ADR 9630).
    PAGE_TREE_NODES = "model/page-tree-nodes",
        "nodes of the page tree entered, per walk of it",
        "the nodes past the allowance are not read, and the pages they hold are not counted";
    /// Levels of §12.3.3's outline read below its root (ADR 9655).
    OUTLINE_DEPTH = "model/outline-depth",
        "levels of outline items nested, per reading of the outline",
        "the items nested deeper than the bound are not read, nor the actions they state";
    /// Items of §12.3.3's outline read (ADR 9655).
    OUTLINE_ITEMS = "model/outline-items",
        "outline items, per reading of the outline",
        "the items past the allowance are not read, nor the actions they state";
    /// Embedded files one list a person reads from holds (§7.11.4, §13.7.2.3.2, §14.13; ADR 10604).
    LISTED_FILES = "model/listed-files",
        "embedded files, per list of them",
        "the files past the bound are not listed, and no window can save one";
    /// Bytes of the names one specification's §7.11.4.2 arrays give its related files (ADR 10604).
    RELATED_NAME_BYTES = "model/related-name-bytes",
        "bytes of related files' names, per file specification",
        "the related files whose names pass the bound are not read";
    /// Scripts of Table 32's `/JavaScript` name tree read (§12.6.4.17; ADR 10604).
    DOCUMENT_SCRIPTS = "model/document-scripts",
        "document-level scripts, per document",
        "the scripts past the bound are not read, and none of them runs";
    /// Bytes of its annotations' texts one page's popup windows carry (§12.5.6.14; ADR 10604).
    WINDOW_WORDS = "model/window-words",
        "bytes of the texts popup windows show, per page",
        "the windows past the bound stand on the page with no words in them";
    /// Levels of §14.7.2's structure hierarchy walked below its root (ADR 9656).
    STRUCTURE_DEPTH = "model/structure-depth",
        "levels of structure elements nested, per walk of the structure tree",
        "the elements and content items nested deeper than the bound are not read";
    /// Structure elements and content items one walk of the structure tree yields (ADR 9656).
    STRUCTURE_ITEMS = "model/structure-items",
        "structure elements and content items, per walk of the structure tree",
        "the elements and content items past the allowance are not read";
    /// Children read out of one structure element's `/K` array (ADR 9656).
    STRUCTURE_CHILDREN = "model/structure-children",
        "entries of one /K array, per structure element",
        "the element's children past the bound are not read";
    /// Bytes one content stream decodes to (§7.8.2), the parts of a page's `/Contents` together
    /// (ADR 9630).
    CONTENT_STREAM_BYTES = "model/content-stream-bytes",
        "bytes of decoded content, per content stream",
        "the content past the bound is not read, nor what it paints";
    /// Bytes one token of a content stream spans (ADR 9630).
    CONTENT_TOKEN_BYTES = "model/content-token-bytes",
        "bytes of one token, per token of a content stream",
        "the token is stepped over";
    /// How deep arrays and dictionaries written in a content stream nest (ADR 9630).
    CONTENT_OBJECT_DEPTH = "model/content-object-depth",
        "levels of arrays and dictionaries nested, per object written in a content stream",
        "what is nested past the bound is not read, and is taken as empty";
    /// Elements of one array written in a content stream (ADR 9630).
    CONTENT_ARRAY_ELEMENTS = "model/content-array-elements",
        "elements of one array, per array written in a content stream",
        "the elements past the bound are not read, and an operator is given the array without \
         them";
    /// Bytes buffered to find where an inline image's data ends (§8.9.7; ADR 9630).
    INLINE_IMAGE_LOOKAHEAD = "model/inline-image-lookahead",
        "bytes buffered, per inline image",
        "the image is not read, and the stream is taken up again past what was buffered";
    /// How long, wide or deep one value of an inline image's dictionary is, or how many entries
    /// the dictionary has (§8.9.7; ADR 9630).
    INLINE_IMAGE_VALUE = "model/inline-image-value",
        "elements, bytes or levels of one value, or entries, per inline image's dictionary",
        "the image's dictionary is not read, nor the image";
    /// Field dictionaries entered in an FDF file's §12.7.8.3.1 `/Fields` trees, its templates'
    /// and its embedded files' included (review 2496, B02 and B03).
    FDF_FIELD_TREE_ENTRIES = "model/fdf-field-tree-entries",
        "field dictionaries entered, per outermost FDF file",
        "the field dictionaries of the /Fields trees past the allowance are not read";
    /// Bytes one FDF file's field values would hold matched to a document's widgets, each field's
    /// once per widget of its name (review 2496, B13; ADR 6119).
    FDF_MATCHED_BYTES = "model/fdf-matched-bytes",
        "bytes held by the matched field values, per outermost FDF file",
        "the list of fields that would pass the allowance is not imported, and none after it: the \
         file's own list, or a template's";
    /// Bytes held by the values copied out of an FDF file, or out of a file of named pages an import
    /// asked for (ADR 9862), or written for them by a save (ADR 10226).
    FDF_COPIED_BYTES = "model/fdf-copied-bytes",
        "bytes held by the values copied out of it, or that a save would write for them, per \
         outermost FDF file and per supplied file",
        "the values past the allowance are not copied, and what states them is not imported";
    /// Fields an FDF file yields, over its `/Fields`, its templates' and its embedded files'
    /// (review 2496, B03).
    FDF_FIELDS = "model/fdf-fields",
        "fields listed, per outermost FDF file",
        "the fields past the allowance are not listed, and their values are not imported";
    /// Bytes of text decoded out of an FDF file's field names, `/Opt` entries and template page
    /// names, over every field and template it lists (review 2496, B04; ADR 9928).
    FDF_TEXT_BYTES = "model/fdf-text-bytes",
        "bytes of field names, /Opt text and template page names decoded, per outermost FDF file",
        "the names and /Opt entries past the allowance are not decoded: such a field or template \
         is not listed, and such an option is read as empty";
    /// Table 251 pages read out of an FDF file's `/Pages`, its embedded files' included.
    FDF_PAGES = "model/fdf-pages",
        "Table 251 pages read, per outermost FDF file",
        "the /Pages entries past the allowance are not read";
    /// Table 252 templates read out of an FDF file's pages, its embedded files' included
    /// (review 2496, B03).
    FDF_TEMPLATES = "model/fdf-templates",
        "Table 252 templates read, per outermost FDF file",
        "the templates past the allowance are not read";
    /// How deep one FDF file's `/Fields` tree nests.
    FDF_FIELD_TREE_DEPTH = "model/fdf-field-tree-depth",
        "levels of /Kids nested, per /Fields tree of an FDF file",
        "the fields nested deeper than the bound are not read";
    /// FDF files decoded out of one `/EmbeddedFDFs` nesting (Table 246).
    FDF_EMBEDDED_FILES = "model/fdf-embedded-files",
        "embedded FDF files read, per outermost FDF file",
        "the embedded FDF files past the allowance are not read";
    /// Bytes decoded out of one `/EmbeddedFDFs` nesting's streams (Table 246).
    FDF_EMBEDDED_BYTES = "model/fdf-embedded-bytes",
        "decoded bytes of embedded FDF streams, per outermost FDF file",
        "the embedded FDF file whose bytes would pass the allowance, and the ones after it, are \
         not read";
    /// Array entries the actions of one `/Next` tree read: Table 217's `/State`, Table 214's `/T`
    /// and the `/Fields` of Tables 239 and 241 (review 2497, D07; ADR 6118).
    ACTION_ARRAY_ENTRIES = "model/action-array-entries",
        "array entries read into actions, per flattening of one action and its /Next tree",
        "the action whose arrays would pass the allowance, and every action after it, is not performed";
    /// Stored bytes of the strings the actions of one `/Next` tree decode: the field names of
    /// Table 214's `/T` and of the `/Fields` of Tables 239 and 241, Table 210's `/URI`, Table 209's
    /// thread title and the file specifications the actions name (review 2497, D07; ADRs 7133 and
    /// 7166). The name is the bound's published identity and predates the wider charge.
    ACTION_NAME_BYTES = "model/action-name-bytes",
        "stored bytes of the strings read into actions (field names, URIs, thread titles, file \
         specifications), per flattening of one action and its /Next tree",
        "the action whose strings would pass the allowance, and every action after it, is not \
         performed";
    /// Objects entered reading one configuration's §8.11.4.3 `/Order` (review 2491, Q05).
    OPTIONAL_CONTENT_ORDER_ENTRIES = "model/optional-content-order-entries",
        "groups and arrays entered, per reading of one /Order",
        "the /Order entries past the allowance are not presented";
    /// How deep one `/Order` nests.
    OPTIONAL_CONTENT_ORDER_DEPTH = "model/optional-content-order-depth",
        "levels of nested arrays, per reading of one /Order",
        "the /Order arrays nested deeper than the bound are not presented";
    /// Objects entered reading one §8.11.2.2 visibility expression (review 2491, Q06 and Q07).
    VISIBILITY_EXPRESSION_ENTRIES = "model/visibility-expression-entries",
        "operands entered, per reading of one /VE expression",
        "the operands past the allowance are not read, and the content is drawn";
    /// How deep one visibility expression nests.
    VISIBILITY_EXPRESSION_DEPTH = "model/visibility-expression-depth",
        "levels of nested expressions, per reading of one /VE expression",
        "the expression nested deeper than the bound is not read, and the content is drawn";
    /// Structure elements entered finding the page of a §12.3.2.2 structure destination
    /// (review 2497, D01).
    STRUCTURE_DESTINATION_ENTRIES = "model/structure-destination-entries",
        "structure elements entered, per search for one destination's page",
        "the structure elements past the allowance are not searched for the page";
    /// How deep that search descends.
    STRUCTURE_DESTINATION_DEPTH = "model/structure-destination-depth",
        "levels of /K descended, per search for one destination's page",
        "the structure elements deeper than the bound are not searched for the page";
    /// Stored bytes of the text strings one host-side read decodes for a person to read — one
    /// field's `/Opt` or `/V`, one outline's titles, one `/Threads` list's titles (the owner's
    /// `doc/questions/A1743`, ADR 4455; review 2498, R12), and one document's page label
    /// prefixes (review 2497, D05).
    DISPLAYED_TEXT_BYTES = "model/displayed-text-bytes",
        "stored bytes of text strings decoded for display, per read of one field's options or \
         value, one outline, one thread list or one document's page labels",
        "the text string that would pass the allowance, and the entries after it, are not read";
    /// Coordinates one moved annotation's geometry is written out with, over every entry
    /// `crate::view`'s move maps (Tables 178 to 185): an `/InkList` may name one stroke as often as
    /// it likes, and each naming is a stroke of its own once it is moved (ADR 9536).
    MOVED_COORDINATES = "model/moved-coordinates",
        "coordinates written, per annotation moved or resized",
        "the entry of its geometry that would pass the allowance is carried as the file states \
         it, where it stood before the move";
    /// Bytes one interpretation keeps alive at once — its list, rasters, fonts, colour tables and
    /// saved states — against the account taken from the confined worker's ceiling (ADR 4485,
    /// review 2498's R13).
    RESIDENT_BYTES = "model/resident-bytes",
        "bytes kept alive at once, per interpretation of one page",
        "the page's content past the operator whose charge passed the account is not drawn";
}

/// The cut of [`RESIDENT_BYTES`]: an interpretation at `at` asked `spent` bytes of an account of
/// `limit` (ADR 4485). Made here, beside the class, so that the interpreter, which logs only
/// repair classes by name, names no bound class.
pub(crate) const fn resident_cut(at: pdf_syntax::Site, spent: u64, limit: u64) -> pdf_syntax::Cut {
    pdf_syntax::Cut {
        bound: &RESIDENT_BYTES,
        at,
        spent,
        limit,
    }
}

#[cfg(test)]
mod tests {
    use super::{BOUNDS, CLASSES};

    /// Every bound is named once, under this crate.
    #[test]
    fn every_bound_is_named_once_under_this_crate() {
        let mut names = std::collections::BTreeSet::new();
        for bound in BOUNDS {
            assert!(bound.name.starts_with("model/"), "{}", bound.name);
            assert!(names.insert(bound.name), "{} twice", bound.name);
        }
    }

    /// Every name is this crate's, unique, and every clause is ISO 32000-2's.
    #[test]
    fn every_class_is_named_once_under_this_crate() {
        let mut names = std::collections::BTreeSet::new();
        for class in CLASSES {
            assert!(class.name.starts_with("model/"), "{}", class.name);
            assert!(
                class.clause.starts_with("ISO 32000-2 \u{a7}"),
                "{}",
                class.name
            );
            assert!(names.insert(class.name), "{} twice", class.name);
        }
    }
}
