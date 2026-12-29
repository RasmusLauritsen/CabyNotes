# Architecture

CabyNotes uses egui and eframe with Glow for its window, menus, and editor. Each window holds a single editable document and keeps the last saved text to detect unsaved changes. New, Open, and Close prompt before discarding changes. Linux file dialogs use the desktop portal with a Zenity fallback.

The document layer decodes UTF-8 and tracks the byte-order mark and the dominant line ending. It represents text internally with LF and restores the tracked format on save. Saving edits to a file with mixed line endings normalizes the lines to that dominant style. GIO replaces the file and uses the version identifier from the previous load or save to detect changes on disk.

Find and Replace delegates literal Unicode matching to the search module. Search ranges use UTF-8 byte offsets, and the window converts them to and from egui character positions. Large documents are edited in sections so egui shapes only a bounded portion of the text. Search, saves, and Undo cover the whole document. Replace All is one undo action. The timestamp module uses the local timezone, short date, and 12-hour or 24-hour convention from the system locale.

Appearance is stored in the user's configuration directory. System mode tracks the active palette on Omarchy and uses the Linux appearance portal or eframe's system preference on other desktops.
