<img src="assets/icon.png" width="64" height="64" alt="Pixel art capybara with a blue notepad">

# CabyNotes

CabyNotes is a small Linux text editor in the spirit of classic Windows Notepad. Open a file, jot down a note, or replace a phrase in a plain text window with familiar menus and shortcuts.

![CabyNotes showing a plain text note with an inserted timestamp](docs/screenshot.png)

## Install

Download the package for your system from the [latest release](https://github.com/RasmusLauritsen/CabyNotes/releases/latest). Packages are available for 64-bit Intel and AMD systems.

**Ubuntu 24.04 or newer** — Open a terminal in your downloads folder and run the command below.

```sh
sudo apt install ./cabynotes_*_amd64.deb
```

**Arch Linux and Omarchy** — Open a terminal in your downloads folder and run the command below.

```sh
sudo pacman -U ./cabynotes-*-x86_64.pkg.tar.zst
```

Open **CabyNotes** from your application launcher, or run `cabynotes notes.txt` to open a file.

## Shortcuts

| Shortcut | Action |
| --- | --- |
| **F5** | Insert the local time and date, such as `4:05 PM 12/28/2026` |
| **Ctrl+F** | Find text |
| **F3** / **Shift+F3** | Find the next or previous match |
| **Ctrl+H** | Replace text one match at a time or all at once |
| **Ctrl+O** | Open a file |
| **Ctrl+S** | Save |
| **Ctrl+Shift+S** | Save As |

Find and Replace searches for the text you type. You can match case, search up or down, and wrap around the document. Toggle word wrap in **Format** and the status bar in **View**. CabyNotes opens UTF-8 files and saves using the file’s line-ending style.

![The Replace dialog with Find Next, Replace, and Replace All](docs/replace.png)
