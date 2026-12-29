<p align="center">
  <img src="assets/icon.png" width="64" height="64" alt="CabyNotes capybara with a blue notepad">
</p>

<h1 align="center">CabyNotes</h1>

<p align="center">
  A small plain-text editor for Linux in the spirit of classic Windows Notepad.
</p>

<p align="center">
  <a href="#installation">Installation</a> · <a href="#shortcuts">Shortcuts</a> · <a href="#find-and-replace">Find and Replace</a>
</p>

![CabyNotes showing workshop notes and a Danish-format timestamp](docs/screenshot.png)

[View the full-size screenshot](docs/screenshot.png) to see the editor and status bar.

Open a file, jot down a note, or replace a phrase using familiar menus and
shortcuts. CabyNotes opens UTF-8 files and saves using the file’s line-ending
style. Use **Format** to toggle word wrap and **View** to show line numbers or hide
the status bar. Choose **View → Appearance** to follow the system or switch to
Light or Dark. CabyNotes remembers your choice.

Large documents open in editable sections. Use the section buttons to move
through the file. Find, Replace All, and Save work on the whole document.
CabyNotes supports files up to 64 MiB.

## Installation

Download the package for your system from the [latest release](https://github.com/RasmusLauritsen/CabyNotes/releases/latest).
Packages are available for 64-bit Intel and AMD systems.

**Ubuntu 24.04 or newer**

Open a terminal in your downloads folder and run the command below.

```sh
sudo apt install ./cabynotes_*_amd64.deb
```

**Arch Linux and Omarchy**

Open a terminal in your downloads folder and run the command below.

```sh
sudo pacman -U ./cabynotes-*-x86_64.pkg.tar.zst
```

Open **CabyNotes** from your application launcher, or run `cabynotes notes.txt`
to open a file.

## Reference

### Shortcuts

| Shortcut | Action |
| --- | --- |
| **F5** | Insert the local time and date in your system’s format |
| **Ctrl+F** | Find text |
| **F3** / **Shift+F3** | Find the next or previous match |
| **Ctrl+H** | Open Find and Replace |
| **Ctrl+O** | Open a file |
| **Ctrl+S** | Save |
| **Ctrl+Shift+S** | Save As |

### Find and Replace

Search for the text you type, with options to match case, search up or down,
and wrap around the document. Use **Replace** to change one match at a time
or **Replace All** to change every match.

![The CabyNotes Replace dialog showing search and replacement fields](docs/replace.png)
