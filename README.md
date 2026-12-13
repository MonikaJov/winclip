# WinClip

Clipboard history for Linux, like Win+V on Windows. Press **Super+V**, pick something
you copied earlier and paste it again.

**Status:** early development. Text, copied files and images work on GNOME 46 and 50 (Wayland).

How it works: [ARCHITECTURE.md](ARCHITECTURE.md). Want to help? See
[CONTRIBUTING.md](CONTRIBUTING.md).

## Requirements

GNOME Shell 46 or 50 on a 64-bit PC, Wayland session. Tested on Ubuntu 26.04 (GNOME 50);
GNOME 46 was last tested with WinClip 0.1.0 on Ubuntu 24.04.

## Install

WinClip installs into your home folder, so you don't need `sudo`.

```sh
curl -fsSL https://github.com/MonikaJov/winclip/releases/latest/download/get.sh | sh
```

Log out and back in (GNOME only picks up new extensions at login), then press Super+V.

To update, run the same command again and log out and back in. Your history and
settings stay.

### Install manually

If you'd rather not pipe a script into `sh`, download `winclip-x86_64.tar.gz` from the
[Releases page](https://github.com/MonikaJov/winclip/releases), then:

```sh
tar xzf winclip-x86_64.tar.gz
cd winclip-*/
./install.sh
```

Then log out and back in.

### Build from source

You'll need [Rust](https://rustup.rs) (stable), a C compiler
(`sudo apt install build-essential`), `make` and `glib-compile-schemas` (package
`libglib2.0-bin`, included with GNOME).

```sh
git clone https://github.com/MonikaJov/winclip.git
cd winclip
make install
```

Then log out and back in.

### What gets installed

| What | Where |
|---|---|
| Background service (daemon) | `~/.local/bin/winclip-daemon` |
| Uninstaller | `~/.local/bin/winclip-uninstall` |
| Start-on-demand files | `~/.local/share/dbus-1/services/`, `~/.config/systemd/user/` |
| GNOME extension | `~/.local/share/gnome-shell/extensions/winclip@monikajov.github.io/` |

The daemon doesn't autostart. It starts the first time the extension needs it.

## Usage

Copy text, files or images as usual. To reuse something, press **Super+V** or click the
clipboard icon in the top bar. The history opens under the icon, newest first:

- **Type** to search the whole history; **↓** moves into the results.
- **Enter** or a click pastes the item into the window you were using.
- The **pin** button keeps an item (**Ctrl+P** does the same); the **trash** button removes
  it (**Delete** does the same).
- The **gear** next to the search field opens the settings.
- At the bottom right: **Clear all** removes everything except pinned items; the
  **incognito** button (hat and glasses) turns on private mode, so new copies aren't saved
  until you press it again and the top-bar icon changes to it as a reminder.
- **Esc**, **Super+V** or a click outside closes it.

Pinned items are listed in their own section at the top. The limits and **Clear all**
never remove them; only the trash button does.

WinClip pastes by pressing **Ctrl+V** for you, or **Ctrl+Shift+V** in terminals. It
can't see terminals built into other apps, such as VS Code's; there, press
**Ctrl+Shift+V** yourself (the item is already copied). To only copy, turn off **Paste
automatically** in the settings.

Files copied in the Files app are saved as file items, shown by name. Picking one pastes
the files into a file manager (Files, the desktop) and their paths everywhere else; with
**Paste automatically** off, it copies the files. Files that were moved or deleted since
are shown as "no longer exists". Only files on this computer are saved, not network
locations.

Images, such as screenshots or a browser's **Copy Image**, are saved too and shown as
thumbnails. Picking one pastes the picture. If the clipboard has text as well, WinClip
saves the text.

Pasting text from the history gives **plain text**: GNOME 46 doesn't let extensions offer
formatted (HTML) and plain text at the same time.

**Super+V** is normally GNOME's shortcut for the notification list. While WinClip is
enabled it takes over Super+V (notifications stay on **Super+M**) and gives it back
when disabled.

## Settings

Open **Extensions** → WinClip's gear icon, or run
`gnome-extensions prefs winclip@monikajov.github.io`.

- **Shortcut**: click the row and press a new combination (must include Ctrl, Alt or
  Super). Backspace restores Super+V.
- **Paste automatically** (on by default): when off, picking an item only copies it.
- **Private mode** (off by default): the same as the incognito button in the history.
- **Clear history at login** (off by default): removes everything except pinned items each
  time you log in.
- **Items to keep** (default 25), **Keep items for (days)** (default 0 = no age limit),
  **Largest item (KB)** (default 1024, for text and file lists), **Largest image (MB)**
  (default 10).

Lowering a limit **permanently deletes** the unpinned items that no longer fit.

## Uninstall

```sh
winclip-uninstall
```

If the command isn't found, run `~/.local/bin/winclip-uninstall`.

This disables the extension, gives Super+V back to GNOME and removes the installed
files. Your history stays; delete it with `rm -rf ~/.local/share/winclip`.

## A note on sensitive content

WinClip skips clipboard items that carry the password-manager "don't record this" hint
(`x-kde-passwordManagerHint`). KeePassXC, KDE Wallet, QtPass and Bitwarden's desktop app set
it; Chrome and other Chromium-based browsers don't. It's the only such hint on Linux, so
this is **best-effort, not a guarantee**: before copying something secret from an app that
doesn't set it, turn on **private mode** first. **Clear history at login** also keeps such
copies from outliving your session. Don't rely on the hint for high-stakes secrets until
stronger protections (encryption at rest, auto-expiry, per-app exclusions) land.

Your history is private from other user accounts and from most sandboxed (Flatpak/Snap)
apps, but **any regular program running as you can read it**, as can sandboxed apps that
were given access to your home folder. Images are kept as separate files in
`~/.local/share/winclip/images/`, readable only by you. Deleting an image deletes its
file, but like any deleted file it can stay readable on the disk until that space is
reused. See the security model in
[ARCHITECTURE.md](ARCHITECTURE.md#security-model) for details.

## Troubleshooting

**The history says "background service isn't installed".** The extension is there but the
daemon isn't; run the install command again.

**Super+V opens notifications instead of WinClip.** Check that the extension is running:
`gnome-extensions info winclip@monikajov.github.io` should say `State: ACTIVE`. If WinClip
was removed without being disabled first, give Super+V back to GNOME with:

```sh
gsettings reset org.gnome.shell.keybindings toggle-message-tray
```

**Something doesn't work.** Logs never contain clipboard contents, so they're safe to share:

```sh
journalctl --user -b -o cat /usr/bin/gnome-shell | grep -i winclip   # extension
journalctl --user -b -u winclip-daemon                                 # daemon
```

## License

[GPL-3.0-or-later](LICENSE).
