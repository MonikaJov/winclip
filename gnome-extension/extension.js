// SPDX-License-Identifier: GPL-3.0-or-later

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {ClipboardWatcher} from './clipboardWatcher.js';
import {DaemonClient, isCancelled} from './daemonClient.js';
import {HistoryView} from './historyView.js';
import {Indicator} from './indicator.js';
import {Paster} from './paster.js';
import {Shortcut} from './shortcut.js';

const FILES_MIMETYPE = 'x-special/gnome-copied-files';
const IMAGE_MIMETYPE = 'image/png';
const SERVICE_UNKNOWN = 'org.freedesktop.DBus.Error.ServiceUnknown';
const REFRESH_DELAY_MS = 100;

// enable() also runs after every screen unlock; this module stays loaded for the whole login.
let startedThisLogin = false;

export default class WinClipExtension extends Extension {
    enable() {
        this._settings = this.getSettings();
        this._daemon = new DaemonClient();
        this._paster = new Paster();
        this._watcher = new ClipboardWatcher(({text, html, files, image}) => {
            if (files)
                this._daemon.addFiles(files);
            else if (image)
                this._daemon.addImage(image);
            else
                this._daemon.addItem(text, html);
        }, () => this._settings.get_boolean('private-mode'));
        const icon = name => new Gio.FileIcon({file: this.dir.resolve_relative_path(`icons/${name}.svg`)});
        const privateIcon = icon('winclip-private-symbolic');
        this._view = new HistoryView({
            icons: {pin: icon('winclip-pin-symbolic'), pinned: icon('winclip-pinned-symbolic'), private: privateIcon, settings: icon('winclip-settings-symbolic')},
            onPick: item => this._pick(item),
            onDelete: id => this._delete(id),
            onSetPinned: (id, pinned) => this._setPinned(id, pinned),
            onClearAll: () => this._clearAll(),
            onSearch: query => this._search(query),
            onOpenSettings: () => {
                this._indicator.menu.close();
                this.openPreferences();
            },
            onTogglePrivate: () => this._settings.set_boolean('private-mode', !this._settings.get_boolean('private-mode')),
        });
        this._indicator = new Indicator(this._view, {normal: new Gio.ThemedIcon({name: 'edit-paste-symbolic'}), private: privateIcon}, () => this._load());
        Main.panel.addToStatusArea(this.uuid, this._indicator);
        const showPrivate = () => {
            const isPrivate = this._settings.get_boolean('private-mode');
            this._indicator.setPrivate(isPrivate);
            this._view.setPrivate(isPrivate);
        };
        this._settings.connectObject('changed::private-mode', showPrivate, this);
        showPrivate();
        this._shortcut = new Shortcut(this._settings, () => this._indicator.menu.toggle());
        this._refreshId = 0;
        this._daemon.onHistoryChanged(() => this._scheduleRefresh());

        if (!startedThisLogin) {
            startedThisLogin = true;
            if (this._settings.get_boolean('clear-on-login'))
                this._clearAll();
        }
    }

    disable() {
        if (this._refreshId)
            GLib.source_remove(this._refreshId);
        this._refreshId = 0;
        this._shortcut.destroy();
        this._shortcut = null;
        this._indicator.destroy();
        this._indicator = null;
        this._view = null;
        this._watcher.destroy();
        this._watcher = null;
        this._paster.destroy();
        this._paster = null;
        this._daemon.destroy();
        this._daemon = null;
        this._settings.disconnectObject(this);
        this._settings = null;
    }

    async _load({keepFocus = false} = {}) {
        const daemon = this._daemon;
        try {
            const items = await daemon.getHistory();
            if (daemon === this._daemon && this._indicator.menu.isOpen)
                this._view.setItems(items, {keepFocus});
        } catch (e) {
            if (isCancelled(e) || daemon !== this._daemon)
                return;
            if (Gio.DBusError.get_remote_error(e) === SERVICE_UNKNOWN) {
                this._view.showMessage("WinClip's background service isn't installed.\nReinstall WinClip to fix this.");
            } else {
                console.warn(`WinClip: loading the history failed: ${e.message}`);
                this._view.showMessage("Couldn't load the clipboard history.");
            }
        }
    }

    // The daemon announces every change, also those made from the open popup itself;
    // a short delay merges bursts of them into one reload.
    _scheduleRefresh() {
        if (this._refreshId || !this._indicator?.menu.isOpen)
            return;
        this._refreshId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, REFRESH_DELAY_MS, () => {
            this._refreshId = 0;
            this._load({keepFocus: true});
            return GLib.SOURCE_REMOVE;
        });
    }

    async _search(query) {
        try {
            return await this._daemon.search(query);
        } catch (e) {
            if (!isCancelled(e))
                console.warn(`WinClip: searching failed: ${e.message}`);
            return new Set();
        }
    }

    async _clearAll() {
        try {
            await this._daemon.clearHistory();
        } catch (e) {
            if (!isCancelled(e))
                Main.notifyError('WinClip', `Couldn't clear the history: ${e.message}`);
        }
    }

    async _pick(item) {
        this._indicator.menu.close();
        const clipboard = St.Clipboard.get_default();
        try {
            const autoPaste = this._settings?.get_boolean('auto-paste');
            if (item.kind === 'image') {
                const png = await loadFile(item.imagePath);
                clipboard.set_content(St.ClipboardType.CLIPBOARD, IMAGE_MIMETYPE, png);
            } else if (item.kind === 'files' && (!autoPaste || this._paster.targetIsFileManager())) {
                // GNOME 46 and 50 offer one format at a time: file managers get files, and
                // everything else gets their paths as text (editors ignore copied files).
                // Always "copy": a cut file is gone from its old place after the first paste.
                const data = new TextEncoder().encode(['copy', ...item.uris].join('\n'));
                clipboard.set_content(St.ClipboardType.CLIPBOARD, FILES_MIMETYPE, new GLib.Bytes(data));
            } else {
                const {text} = await this._daemon.getItem(item.id);
                if (item.kind === 'files') {
                    this._watcher.ignoreWhile(() => clipboard.set_text(St.ClipboardType.CLIPBOARD, text));
                    this._daemon.addFiles(item.uris);
                } else {
                    clipboard.set_text(St.ClipboardType.CLIPBOARD, text);
                }
            }
            if (autoPaste)
                this._paster.paste();
        } catch (e) {
            if (!isCancelled(e))
                Main.notifyError('WinClip', `Couldn't copy that item: ${e.message}`);
        }
    }

    async _delete(id) {
        try {
            await this._daemon.deleteItem(id);
        } catch (e) {
            if (!isCancelled(e))
                console.warn(`WinClip: deleting an item failed: ${e.message}`);
        }
    }

    async _setPinned(id, pinned) {
        try {
            await this._daemon.setPinned(id, pinned);
        } catch (e) {
            if (!isCancelled(e))
                console.warn(`WinClip: ${pinned ? 'pinning' : 'unpinning'} an item failed: ${e.message}`);
        }
    }
}

function loadFile(path) {
    return new Promise((resolve, reject) => {
        Gio.File.new_for_path(path).load_bytes_async(null, (file, result) => {
            try {
                resolve(file.load_bytes_finish(result)[0]);
            } catch (e) {
                reject(e);
            }
        });
    });
}
