# 9771 — A file's picture is looked for where its row is

Session 3227. Status: **accepted**, built in `crates/viewer-core/src/viewer/answers.rs`. Context: an audit of the windows; ISO 32000-2
§12.3.5.1 and §12.3.6; ADRs 1251, 3040 and 4033.

`Query::AttachmentPreview` is asked with the name of a row of the files panel. It looked the name up among the files of the document
on the screen. The panel's rows are another list: while one of a collection's files is presented they are the collection's, and
they hold the files of the page in view, with a name met twice told apart. So those rows had no picture, or that of another file of
the same name.

**The name is looked up in the list the panel is built from**, `attachments_in_view`, and the bytes are read out of the document that
list is of. A row extracted is looked up the same way.
