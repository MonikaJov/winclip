// SPDX-License-Identifier: GPL-3.0-or-later

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

const BUS_NAME = 'org.winclip.Daemon';
const OBJECT_PATH = '/org/winclip/Daemon1';
const INTERFACE = 'org.winclip.Daemon1';
const PROPERTIES_INTERFACE = 'org.freedesktop.DBus.Properties';
const TOO_LARGE = 'org.winclip.Daemon1.Error.TooLarge';

export class DaemonClient {
    constructor() {
        this._cancellable = new Gio.Cancellable();
        this._failing = false;
        this._subscriptions = [];
    }

    destroy() {
        this._cancellable.cancel();
        for (const id of this._subscriptions)
            Gio.DBus.session.signal_unsubscribe(id);
    }

    addItem(text, html) {
        if (text.includes('\0'))
            return;
        const safeHtml = html.includes('\0') ? '' : html;
        this._save('AddItem', new GLib.Variant('(ss)', [text, safeHtml]));
    }

    addFiles(uris) {
        this._save('AddFiles', new GLib.Variant('(as)', [uris]));
    }

    addImage(png) {
        this._save('AddImage', new GLib.Variant('(ay)', [png]));
    }

    _save(method, args) {
        this._call(method, args, '(t)')
            .then(() => (this._failing = false))
            .catch(e => {
                if (isCancelled(e) || Gio.DBusError.get_remote_error(e) === TOO_LARGE)
                    return;
                if (!this._failing)
                    console.warn(`WinClip: saving clipboard items failed: ${e.message}`);
                this._failing = true;
            });
    }

    async getHistory() {
        const [items] = await this._call('ListItems', new GLib.Variant('(u)', [0]), '(a(ta{sv}))');
        return items.map(([id, fields]) => {
            const {
                preview, pinned, kind, uris,
                image_path: imagePath, thumbnail_path: thumbnailPath,
            } = Object.fromEntries(
                Object.entries(fields).map(([key, value]) => [key, value.recursiveUnpack()]));
            return {id, preview, pinned, kind, uris, imagePath, thumbnailPath};
        });
    }

    async getItem(id) {
        const [text, html] = await this._call('GetItem', new GLib.Variant('(t)', [id]), '(ss)');
        return {text, html};
    }

    async search(query) {
        const [items] = await this._call('Search', new GLib.Variant('(su)', [query, 0]), '(a(tsbx))');
        return new Set(items.map(([id]) => id));
    }

    async clearHistory() {
        await this._call('ClearHistory', null, '()');
    }

    onHistoryChanged(callback) {
        const id = Gio.DBus.session.signal_subscribe(BUS_NAME, INTERFACE, 'HistoryChanged',
            OBJECT_PATH, null, Gio.DBusSignalFlags.NONE, () => callback());
        this._subscriptions.push(id);
    }

    async deleteItem(id) {
        await this._call('DeleteItem', new GLib.Variant('(t)', [id]), '()');
    }

    async setPinned(id, pinned) {
        await this._call(pinned ? 'PinItem' : 'UnpinItem', new GLib.Variant('(t)', [id]), '()');
    }

    async getProperty(name) {
        const [value] = await this._call('Get', new GLib.Variant('(ss)', [INTERFACE, name]), '(v)',
            PROPERTIES_INTERFACE);
        return value.unpack();
    }

    async setProperty(name, value) {
        await this._call('Set', new GLib.Variant('(ssv)', [INTERFACE, name, value]), '()',
            PROPERTIES_INTERFACE);
    }

    _call(method, args, replyType, iface = INTERFACE) {
        return new Promise((resolve, reject) => {
            Gio.DBus.session.call(BUS_NAME, OBJECT_PATH, iface, method, args,
                new GLib.VariantType(replyType), Gio.DBusCallFlags.NONE, -1, this._cancellable,
                (connection, result) => {
                    try {
                        resolve(connection.call_finish(result).deepUnpack());
                    } catch (e) {
                        reject(e);
                    }
                });
        });
    }
}

export function isCancelled(e) {
    return e instanceof GLib.Error && e.matches(Gio.IOErrorEnum, Gio.IOErrorEnum.CANCELLED);
}
