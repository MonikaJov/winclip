// SPDX-License-Identifier: GPL-3.0-or-later

import Gio from 'gi://Gio';
import Meta from 'gi://Meta';

const CLIPBOARD = Meta.SelectionType.SELECTION_CLIPBOARD;
const SENSITIVE_MIMETYPES = ['x-kde-passwordManagerHint'];
const TEXT_MIMETYPES = ['text/plain;charset=utf-8', 'UTF8_STRING', 'text/plain'];
const HTML_MIMETYPE = 'text/html';
const FILES_MIMETYPES = ['text/uri-list', 'x-special/gnome-copied-files'];
const LOCAL_FILE_PREFIX = 'file:///';
const IMAGE_MIMETYPE = 'image/png';

const MAX_READ_BYTES = 10 * 1024 * 1024;
const MAX_IMAGE_READ_BYTES = 50 * 1024 * 1024;

export class ClipboardWatcher {
    constructor(onCopy, isPrivate) {
        this._onCopy = onCopy;
        this._isPrivate = isPrivate;
        this._selection = global.display.get_selection();
        this._cancellable = new Gio.Cancellable();
        this._latestRead = 0;
        this._ignoring = false;
        this._ownerChangedId = this._selection.connect('owner-changed', (_selection, type) => {
            if (type === CLIPBOARD && !this._ignoring && !this._isPrivate())
                this._read().catch(e => console.error(`WinClip: reading the clipboard failed: ${e.message}`));
        });
    }

    destroy() {
        this._selection.disconnect(this._ownerChangedId);
        this._cancellable.cancel();
        this._latestRead++;
        this._onCopy = null;
    }

    // Mutter announces the new owner synchronously, so the change happens inside `change`.
    ignoreWhile(change) {
        this._ignoring = true;
        try {
            change();
        } finally {
            this._ignoring = false;
        }
    }

    _save(item) {
        if (!this._isPrivate())
            this._onCopy(item);
    }

    async _read() {
        const readId = ++this._latestRead;
        const mimetypes = this._selection.get_mimetypes(CLIPBOARD);
        if (mimetypes.some(m => SENSITIVE_MIMETYPES.includes(m)))
            return;

        const filesMimetype = FILES_MIMETYPES.find(m => mimetypes.includes(m));
        if (filesMimetype) {
            const uriBytes = await this._transfer(filesMimetype);
            if (readId !== this._latestRead)
                return;
            const files = parseLocalFiles(uriBytes);
            if (files) {
                this._save({files});
                return;
            }
        }

        const textMimetype = TEXT_MIMETYPES.find(m => mimetypes.includes(m));
        if (!textMimetype) {
            if (mimetypes.includes(IMAGE_MIMETYPE))
                await this._readImage(readId);
            return;
        }

        const textBytes = await this._transfer(textMimetype);
        if (!textBytes || readId !== this._latestRead)
            return;
        
        const htmlBytes = mimetypes.includes(HTML_MIMETYPE) ? await this._transfer(HTML_MIMETYPE) : null;
        if (readId !== this._latestRead)
            return;

        const text = trimNul(new TextDecoder('utf-8').decode(textBytes));
        if (text)
            this._save({text, html: decodeHtml(htmlBytes)});
    }

    async _readImage(readId) {
        const png = await this._transfer(IMAGE_MIMETYPE, MAX_IMAGE_READ_BYTES);
        if (png && png.length > 0 && readId === this._latestRead)
            this._save({image: png});
    }

    _transfer(mimetype, maxBytes = MAX_READ_BYTES) {
        const stream = Gio.MemoryOutputStream.new_resizable();
        return new Promise((resolve, reject) => {
            this._selection.transfer_async(CLIPBOARD, mimetype, maxBytes + 1, stream,
                this._cancellable, (selection, result) => {
                    try {
                        selection.transfer_finish(result);
                        stream.close(null);
                        const bytes = stream.steal_as_bytes().get_data() ?? new Uint8Array();
                        resolve(bytes.length > maxBytes ? null : bytes);
                    } catch (e) {
                        if (e.matches(Gio.IOErrorEnum, Gio.IOErrorEnum.CANCELLED))
                            resolve(null);
                        else
                            reject(e);
                    }
                });
        });
    }
}

// Only a list made entirely of local files counts as copied files; anything else is
// treated as text, e.g. a link copied in a browser.
function parseLocalFiles(data) {
    if (!data)
        return null;
    const uris = new TextDecoder('utf-8').decode(data)
        .split(/\r?\n/)
        .map(line => line.trim())
        .filter(line => line && !line.startsWith('#') && line !== 'copy' && line !== 'cut');
    return uris.length > 0 && uris.every(uri => uri.startsWith(LOCAL_FILE_PREFIX)) ? uris : null;
}

function decodeHtml(data) {
    if (!data || data.length === 0)
        return '';
    if (data.length >= 2 && data[0] === 0xff && data[1] === 0xfe)
        return trimNul(new TextDecoder('utf-16le').decode(data.subarray(2)));
    if (data.length >= 2 && data[0] === 0xfe && data[1] === 0xff)
        return trimNul(new TextDecoder('utf-16be').decode(data.subarray(2)));
    return trimNul(new TextDecoder('utf-8').decode(data));
}

// Some apps (LibreOffice, for one) end their data with a NUL, which D-Bus strings can't carry.
function trimNul(text) {
    return text.replace(/\0+$/, '');
}
