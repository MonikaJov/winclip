# Changelog

## 0.7.0

- Private mode (incognito button): new copies aren't saved until you turn it off; the top-bar icon
  turns into the incognito icon while it's on
- New setting: Clear history at login (pinned items are kept)
- Security: updated the bundled SQLite (RUSTSEC-2026-0459)

## 0.6.1

- Fix WinClip failing to start after logging in, which left Super+V doing nothing

## 0.6.0

- The history opens under a new clipboard icon in the top bar; clicking outside closes it
- Search field: type to search the whole history
- Pin and trash buttons on every item, a Clear all button and a settings button
- The open history updates by itself, e.g. when an image's thumbnail is ready
- A clear message when WinClip's background service isn't installed

## 0.5.0

- Images (screenshots, "Copy Image" in a browser) are saved and shown as thumbnails;
  picking one pastes the picture
- New setting: Largest image (MB), 10 MB by default
- Fixed: text copied in LibreOffice wasn't saved
- Your history is converted to a new format the first time 0.5.0 runs, and older
  versions can't read it afterwards

## 0.4.0

- Files copied in the Files app are saved too, shown with an icon and their names
- Picking a file item pastes the files into a file manager and their paths elsewhere
- Files that no longer exist are greyed out
- Your history is converted to a new format the first time 0.4.0 runs, and older
  versions can't read it afterwards

## 0.3.0

- Picking an item pastes it into the window you were using; terminals get Ctrl+Shift+V
- New setting: Paste automatically (on by default)

## 0.2.0

- Pin items with Ctrl+P; pinned items stay at the top and are never removed by the limits
- The popup is readable in GNOME's light style
- Your history is converted to a new format the first time 0.2.0 runs, and older
  versions can't read it afterwards

## 0.1.1

- Works on GNOME 50 (Ubuntu 26.04)

## 0.1.0

First release. Text only, GNOME 46.

- Super+V opens your clipboard history; pick an item to copy it again
- Delete removes the selected item
- Skips copies that password managers mark as secret (best effort)
- Change the shortcut and history limits in the extension settings
- Items from the history are pasted as plain text
