# Architecture

CabyNotes uses GTK4 for the window, menus, text entry, Undo and Redo, and desktop file chooser. The GTK text buffer owns the editable document. The editor keeps the last saved text and its file metadata so Undo back to the saved contents clears the unsaved indicator. New, Open, and Close prompt before discarding changes.

The document layer decodes UTF-8 and tracks the byte-order mark and the dominant line ending. It represents text internally with LF and restores the tracked format on save. Saving edits to a file with mixed line endings normalizes the lines to that dominant style. GIO replaces the file and uses the version identifier from the previous load or save to detect changes on disk.

Find and Replace delegates literal Unicode matching to the search module. Search ranges use UTF-8 byte offsets, and the window converts them to and from GTK character positions. Replace All is one GTK undo action. The timestamp module uses the local timezone, short date, and 12-hour or 24-hour convention from the system locale.
