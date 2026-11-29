// SPDX-License-Identifier: GPL-3.0-or-later

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import Pango from 'gi://Pango';
import St from 'gi://St';
import {ensureActorVisibleInScrollView} from 'resource:///org/gnome/shell/misc/animationUtils.js';
import * as ModalDialog from 'resource:///org/gnome/shell/ui/modalDialog.js';

export const HistoryPopup = GObject.registerClass(
class HistoryPopup extends ModalDialog.ModalDialog {
    _init(items, {onPick, onDelete, onSetPinned}) {
        super._init({styleClass: 'winclip-popup'});
        this._items = items;
        this._onPick = onPick;
        this._onDelete = onDelete;
        this._onSetPinned = onSetPinned;
        this._fileChecks = new Map();
        this._cancellable = new Gio.Cancellable();
        this.connect('destroy', () => this._cancellable.cancel());

        this._list = new St.BoxLayout({vertical: true, style_class: 'winclip-list'});
        this._scrollView = new St.ScrollView({
            style_class: 'winclip-scroll',
            hscrollbar_policy: St.PolicyType.NEVER,
            child: this._list,
        });
        this._emptyLabel = new St.Label({
            text: 'Clipboard history is empty',
            style_class: 'winclip-empty',
        });
        this.contentLayout.add_child(this._scrollView);
        this.contentLayout.add_child(this._emptyLabel);

        const first = this._render();
        if (first)
            this.setInitialKeyFocus(first);
    }

    vfunc_key_press_event(event) {
        if (event.get_key_symbol() === Clutter.KEY_Escape) {
            this.close();
            return Clutter.EVENT_STOP;
        }
        return super.vfunc_key_press_event(event);
    }

    _displayOrder() {
        return [...this._items.filter(i => i.pinned), ...this._items.filter(i => !i.pinned)];
    }

    _render(focusId) {
        this._list.destroy_all_children();
        const items = this._displayOrder();
        const hasPinned = items.some(i => i.pinned);
        let first = null;
        let focus = null;
        for (const [index, item] of items.entries()) {
            if (hasPinned && index === 0)
                this._list.add_child(this._createHeading('Pinned'));
            else if (hasPinned && !item.pinned && items[index - 1].pinned)
                this._list.add_child(this._createHeading('Recent'));

            const row = this._createRow(item);
            this._list.add_child(row);
            first ??= row;
            if (item.id === focusId)
                focus = row;
        }

        const empty = items.length === 0;
        this._scrollView.visible = !empty;
        this._emptyLabel.visible = empty;
        return focus ?? first;
    }

    _createHeading(text) {
        return new St.Label({text, style_class: 'winclip-heading'});
    }

    _createRow(item) {
        const isFiles = item.kind === 'files';
        const isImage = item.kind === 'image';
        const label = new St.Label({
            text: rowText(item),
            x_align: Clutter.ActorAlign.START,
            y_align: Clutter.ActorAlign.CENTER,
            x_expand: true,
        });
        label.clutter_text.ellipsize = Pango.EllipsizeMode.END;

        const content = new St.BoxLayout({style_class: 'winclip-item-content'});
        const fileIcon = isFiles ? new St.Icon({
            icon_name: 'text-x-generic-symbolic',
            style_class: 'winclip-file-icon',
            y_align: Clutter.ActorAlign.CENTER,
        }) : null;
        if (fileIcon)
            content.add_child(fileIcon);
        if (isImage) {
            const thumbnail = item.thumbnailPath
                ? {gicon: new Gio.FileIcon({file: Gio.File.new_for_path(item.thumbnailPath)})}
                : {icon_name: 'image-x-generic-symbolic'};
            content.add_child(new St.Icon({
                ...thumbnail,
                style_class: 'winclip-thumbnail',
                y_align: Clutter.ActorAlign.CENTER,
            }));
        }
        content.add_child(label);
        if (item.pinned) {
            content.add_child(new St.Icon({
                icon_name: 'view-pin-symbolic',
                style_class: 'winclip-pin',
                y_align: Clutter.ActorAlign.CENTER,
            }));
        }

        const row = new St.Button({
            child: content,
            style_class: 'winclip-item',
            can_focus: true,
            x_expand: true,
        });
        row.connect('clicked', () => this._onPick(item));
        if (isFiles)
            this._showFileState(item, row, label, fileIcon);
        row.connect('key-focus-in', () => ensureActorVisibleInScrollView(this._scrollView, row));
        row.connect('key-press-event', (_row, event) => {
            const symbol = event.get_key_symbol();
            const ctrl = (event.get_state() & Clutter.ModifierType.CONTROL_MASK) !== 0;
            if (symbol === Clutter.KEY_Delete)
                this._delete(item);
            else if (ctrl && (symbol === Clutter.KEY_p || symbol === Clutter.KEY_P))
                this._togglePinned(item);
            else
                return Clutter.EVENT_PROPAGATE;
            return Clutter.EVENT_STOP;
        });
        return row;
    }

    async _showFileState(item, row, label, icon) {
        let alive = true;
        row.connect('destroy', () => (alive = false));
        const states = await Promise.all(item.uris.map(uri => this._checkFile(uri)));
        if (!alive)
            return;
        if (states[0].isDirectory)
            icon.icon_name = 'folder-symbolic';
        if (states.every(state => state.missing)) {
            row.add_style_class_name('winclip-missing');
            label.text = `${label.text} (no longer exists)`;
        }
    }

    // Asynchronous, so a slow or unplugged drive can't freeze GNOME Shell.
    _checkFile(uri) {
        if (!this._fileChecks.has(uri)) {
            this._fileChecks.set(uri, new Promise(resolve => {
                Gio.File.new_for_uri(uri).query_info_async('standard::type',
                    Gio.FileQueryInfoFlags.NONE, GLib.PRIORITY_DEFAULT, this._cancellable,
                    (file, result) => {
                        try {
                            const info = file.query_info_finish(result);
                            resolve({missing: false, isDirectory: info.get_file_type() === Gio.FileType.DIRECTORY});
                        } catch (e) {
                            resolve({missing: e.matches(Gio.IOErrorEnum, Gio.IOErrorEnum.NOT_FOUND), isDirectory: false});
                        }
                    });
            }));
        }
        return this._fileChecks.get(uri);
    }

    _delete(item) {
        const shown = this._displayOrder();
        const index = shown.indexOf(item);
        const neighbour = shown[index + 1] ?? shown[index - 1];
        this._items = this._items.filter(i => i !== item);
        this._onDelete(item.id);
        this._render(neighbour?.id)?.grab_key_focus();
    }

    _togglePinned(item) {
        item.pinned = !item.pinned;
        this._onSetPinned(item.id, item.pinned);
        this._render(item.id)?.grab_key_focus();
    }
});

function rowText(item) {
    if (item.kind === 'files')
        return filesLabel(item.uris);
    if (item.kind === 'image')
        return '';
    return item.preview.replace(/\s+/g, ' ').trim() || '(whitespace)';
}

function filesLabel(uris) {
    const first = Gio.File.new_for_uri(uris[0]).get_basename();
    return uris.length === 1 ? first : `${first} and ${uris.length - 1} more`;
}
