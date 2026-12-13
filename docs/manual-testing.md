# Manual testing

The daemon has automated tests (`cargo test`); the GNOME extension can only be tested in a
real session. Run this checklist before a release, on a fresh install from `make dist`'s
archive followed by logging out and back in.

## Capture

Copy from each app, then open the history with **Super+V**:

| Source | What to copy | Expected |
|---|---|---|
| Terminal | A command | Appears at the top |
| Firefox / Chrome | Bold text from a web page | Appears; pastes as plain text |
| GNOME Text Editor | Several lines | Shown as one shortened line; pastes in full |
| LibreOffice Writer | A paragraph | Appears |
| Any | Text with emoji and accents (😀, é, ü) | Shown and pasted correctly |
| Any | The same text twice | Appears once, moved to the top |
| Terminal | `seq 1 3000000 \| xclip -selection clipboard` (~20 MB; `sudo apt install xclip`) | Not saved; desktop doesn't freeze |
| Password manager (e.g. KeePassXC) | A password | **Not** saved |
| Browser's saved passwords | A password | Note whether it's saved (browsers may not mark passwords) |

Selecting text without copying (middle-click paste) must **not** add anything.

## Popup

- [ ] A clipboard icon is in the top bar; clicking it opens the history under it, clicking
      it again or anywhere outside closes it
- [ ] **Super+V** opens the same dropdown; **Esc** and **Super+V** close it
- [ ] When it opens, the cursor is in the search field; typing filters the whole history,
      **↓** moves into the results, **Enter** pastes the first one; no match shows
      "No matches"
- [ ] Typing while a row is selected goes into the search field
- [ ] **↑ / ↓** move the highlight; the list scrolls with it
- [ ] **Enter** and clicking paste the item into a text editor, a browser text field and
      a terminal (Ptyxis), also with a non-Latin keyboard layout active
- [ ] With **Paste automatically** off, picking only copies; **Ctrl+V** pastes it
- [ ] Opening the popup from the Overview (Super) and picking an item only copies it;
      nothing is typed into the Overview's search
- [ ] The picked item moves to the top of the history
- [ ] **Delete** and the trash button remove the item; the next one is highlighted
- [ ] **Ctrl+P** and the pin button move the item into a "Pinned" section at the top, and
      the pin turns from outline to filled; doing it again moves it back
- [ ] **Clear all** removes everything except pinned items, and the list updates at once
- [ ] The gear opens the settings window
- [ ] **Private mode** (incognito button): the button is highlighted, a note appears at the
      bottom left and the top-bar icon becomes the incognito icon; new copies aren't saved;
      pressing it again (or the setting) turns it off
- [ ] **Clear history at login** on: after logging out and back in only pinned items are
      left; locking and unlocking the screen doesn't clear anything
- [ ] Copying an image while the history is open shows it with its thumbnail a moment
      later, without reopening
- [ ] With the daemon's start file renamed and the daemon stopped, the history shows
      "WinClip's background service isn't installed"
- [ ] Pinned items are still pinned after logging out and back in
- [ ] The popup is readable in both the light and the dark style (Settings → Appearance)
- [ ] With an empty history the popup says "Clipboard history is empty"

## Copied files

- [ ] Copying a file in Files adds one item with a file icon and its name; a folder gets a
      folder icon; three files show as "name and 2 more"
- [ ] Picking a file item pastes the file into a Files folder, and its path into GNOME
      Text Editor and Ptyxis; the item stays a single entry and moves to the top
- [ ] With **Paste automatically** off, picking a file item and pressing **Ctrl+V** in
      Files pastes the file
- [ ] A copied file that was then deleted is greyed out with "(no longer exists)"
- [ ] A link copied in a browser is saved as text, not as a file

## Images

- [ ] A screenshot (Print Screen) and a browser's **Copy Image** are saved and shown as
      thumbnails; a wide screenshot keeps its shape, with space above and below
- [ ] Text copied in LibreOffice is saved as text, not as an image
- [ ] Picking an image pastes it into LibreOffice Writer and a browser text field; the
      image stays a single entry and moves to the top
- [ ] Deleting an image item removes its two files from `~/.local/share/winclip/images/`
- [ ] Lowering **Largest image (MB)** removes bigger unpinned images

## Shortcut

- [ ] Right after logging in, Super+V opens WinClip and `gnome-extensions info
      winclip@monikajov.github.io` shows `State: ACTIVE`
- [ ] While enabled, `gsettings get org.gnome.shell.keybindings toggle-message-tray` shows
      no `<Super>v`; **Super+M** opens notifications
- [ ] `gnome-extensions disable winclip@monikajov.github.io` gives Super+V back to
      notifications; enabling takes it again
- [ ] After locking and unlocking the screen, Super+V still opens WinClip

## Settings

- [ ] The window shows the current shortcut and the limits (25, 0, 1024 by default)
- [ ] Lowering **Items to keep** removes the oldest items about a second later, but
      keeps pinned items
- [ ] A change made just before closing the window is still saved
- [ ] Changing the shortcut to e.g. **Super+Shift+V** works, and Super+V goes back to
      notifications; **Backspace** in the capture window restores Super+V
- [ ] A shortcut without Ctrl, Alt or Super is ignored; **Esc** cancels

## Daemon

- [ ] After logging out and back in, `journalctl --user -b -u winclip-daemon` shows the
      daemon restarting cleanly (a "lost connection to the session bus" exit at logout
      is expected)
- [ ] `ls -l ~/.local/share/winclip` shows `drwx------` and `history.db` as `-rw-------`

## Afterwards

- [ ] `journalctl --user -b -o cat /usr/bin/gnome-shell | grep -i winclip` shows no errors
- [ ] `winclip-uninstall` removes the installed files and restores Super+V
