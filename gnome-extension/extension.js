// SPDX-License-Identifier: GPL-3.0-or-later

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {ClipboardWatcher} from './clipboardWatcher.js';
import {DaemonClient, isCancelled} from './daemonClient.js';
import {HistoryPopup} from './historyPopup.js';
import {Paster} from './paster.js';
import {Shortcut} from './shortcut.js';

const FILES_MIMETYPE = 'x-special/gnome-copied-files';
const IMAGE_MIMETYPE = 'image/png';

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
        });
        this._shortcut = new Shortcut(this._settings, () => this._togglePopup());
        this._popup = null;
        this._loading = false;
    }

    disable() {
        this._shortcut.destroy();
        this._shortcut = null;
        this._popup?.close();
        this._popup = null;
        this._watcher.destroy();
        this._watcher = null;
        this._paster.destroy();
        this._paster = null;
        this._daemon.destroy();
        this._daemon = null;
        this._settings = null;
    }

    async _togglePopup() {
        if (this._popup) {
            this._popup.close();
            return;
        }
        if (this._loading)
            return;

        this._loading = true;
        const daemon = this._daemon;
        let items;
        try {
            items = await daemon.getHistory();
        } catch (e) {
            if (!isCancelled(e))
                Main.notifyError('WinClip', `Couldn't load the clipboard history: ${e.message}`);
            return;
        } finally {
            this._loading = false;
        }
        if (daemon !== this._daemon)
            return;

        const popup = new HistoryPopup(items, {
            onPick: item => this._pick(item),
            onDelete: id => this._delete(id),
            onSetPinned: (id, pinned) => this._setPinned(id, pinned),
        });
        popup.connect('closed', () => {
            if (this._popup === popup)
                this._popup = null;
        });
        if (popup.open()) {
            this._popup = popup;
        } else {
            console.warn('WinClip: could not open the history popup, another dialog has the keyboard');
            popup.destroy();
        }
    }

    async _pick(item) {
        this._popup?.close();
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
