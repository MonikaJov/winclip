// SPDX-License-Identifier: GPL-3.0-or-later

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import Pango from 'gi://Pango';
import St from 'gi://St';
import {ensureActorVisibleInScrollView} from 'resource:///org/gnome/shell/misc/animationUtils.js';

const EMPTY_TEXT = 'Clipboard history is empty';
const NO_MATCHES_TEXT = 'No matches';
const CLICK_GUARD_US = 400 * 1000;

export const HistoryView = GObject.registerClass(
class HistoryView extends St.BoxLayout {
    _init({icons, onPick, onDelete, onSetPinned, onClearAll, onSearch, onOpenSettings, onTogglePrivate}) {
        super._init({vertical: true, style_class: 'winclip-view'});
        this._icons = icons;
        this._onPick = onPick;
        this._onDelete = onDelete;
        this._onSetPinned = onSetPinned;
        this._onSearch = onSearch;
        this._items = [];
        this._matches = null;
        this._focusedId = null;
        this._focusFromPointer = false;
        this._ignoreClicksUntil = 0;
        this._fileChecks = new Map();
        this._cancellable = new Gio.Cancellable();
        this._destroyed = false;
        this.connect('destroy', () => {
            this._destroyed = true;
            this._cancellable.cancel();
        });

        this._search = new St.Entry({
            hint_text: 'Search',
            style_class: 'winclip-search',
            can_focus: true,
            x_expand: true,
            primary_icon: new St.Icon({icon_name: 'system-search-symbolic', style_class: 'winclip-search-icon'}),
        });
        this._search.clutter_text.connect('text-changed', () => this._runSearch());
        this._search.clutter_text.connect('key-focus-in', () => (this._focusedId = null));
        this._search.clutter_text.connect('activate', async () => {
            await this._runSearch();
            const first = this._shown()[0];
            if (first)
                this._onPick(first);
        });
        this._search.clutter_text.connect('key-press-event', (_text, event) => {
            if (![Clutter.KEY_Down, Clutter.KEY_Tab].includes(event.get_key_symbol()))
                return Clutter.EVENT_PROPAGATE;
            this._scrollView.navigate_focus(null, St.DirectionType.TAB_FORWARD, false);
            return Clutter.EVENT_STOP;
        });

        const clearButton = new St.Button({style_class: 'button winclip-clear-button', label: 'Clear all'});
        clearButton.connect('clicked', () => onClearAll());
        this._privateButton = this._iconButton(icons.private, onTogglePrivate);
        this._privateNote = new St.Label({
            text: "Private mode: new copies aren't saved",
            style_class: 'winclip-private-note',
            y_align: Clutter.ActorAlign.CENTER,
            visible: false,
        });
        const footer = new St.BoxLayout({style_class: 'winclip-footer'});
        footer.add_child(this._privateNote);
        footer.add_child(new St.Widget({x_expand: true}));
        footer.add_child(clearButton);
        footer.add_child(this._privateButton);
        const header = new St.BoxLayout({style_class: 'winclip-header'});
        header.add_child(this._search);
        const settingsButton = this._iconButton(icons.settings, onOpenSettings);
        settingsButton.set({x_expand: true, x_align: Clutter.ActorAlign.END});
        header.add_child(new St.Bin({style_class: 'winclip-header-side', child: settingsButton}));

        this._list = new St.BoxLayout({vertical: true, style_class: 'winclip-list'});
        this._scrollView = new St.ScrollView({
            style_class: 'winclip-scroll',
            hscrollbar_policy: St.PolicyType.NEVER,
            child: this._list,
        });
        this._message = new St.Label({text: EMPTY_TEXT, style_class: 'winclip-empty'});

        this.add_child(header);
        this.add_child(this._scrollView);
        this.add_child(this._message);
        this.add_child(footer);
        this._render();
    }

    vfunc_key_press_event(event) {
        const char = String.fromCodePoint(Clutter.keysym_to_unicode(event.get_key_symbol()) || 0);
        const modifiers = event.get_state() & (Clutter.ModifierType.CONTROL_MASK | Clutter.ModifierType.MOD1_MASK);
        if (modifiers || !/\S/u.test(char) || char === '\0')
            return super.vfunc_key_press_event(event);
        this._search.grab_key_focus();
        this._search.clutter_text.insert_text(char, this._search.clutter_text.get_cursor_position());
        return Clutter.EVENT_STOP;
    }

    setItems(items, {keepFocus = false} = {}) {
        this._cancellable.cancel();
        this._cancellable = new Gio.Cancellable();
        this._fileChecks = new Map();
        this._items = items;
        if (!keepFocus) {
            this._focusedId = null;
            this._search.set_text('');
            this._search.grab_key_focus();
            this._scrollView.vadjustment.value = 0;
        }
        this._render();
        if (keepFocus && this._search.get_text())
            this._runSearch();
    }

    setPrivate(isPrivate) {
        this._privateNote.visible = isPrivate;
        if (isPrivate)
            this._privateButton.add_style_pseudo_class('checked');
        else
            this._privateButton.remove_style_pseudo_class('checked');
    }

    showMessage(text) {
        this._items = [];
        this._render();
        this._message.text = text;
    }

    _iconButton(gicon, onClick) {
        const button = new St.Button({
            style_class: 'winclip-icon-button',
            y_align: Clutter.ActorAlign.CENTER,
            child: new St.Icon({gicon, icon_size: 16}),
        });
        button.connect('clicked', () => onClick());
        return button;
    }

    async _runSearch() {
        const query = this._search.get_text().trim();
        if (!query) {
            this._matches = null;
            this._render();
            return;
        }
        const ids = await this._onSearch(query);
        if (!this._destroyed && query === this._search.get_text().trim()) {
            this._matches = ids;
            this._render();
        }
    }

    _shown() {
        const items = this._matches ? this._items.filter(i => this._matches.has(i.id)) : this._items;
        return [...items.filter(i => i.pinned), ...items.filter(i => !i.pinned)];
    }

    _render(focusId = this._focusedId) {
        const keyFocus = global.stage.get_key_focus();
        const hadFocus = keyFocus !== null && this._list.contains(keyFocus);
        this._list.destroy_all_children();
        const items = this._shown();
        const hasPinned = items.some(i => i.pinned);
        let first = null;
        let focus = null;
        for (const [index, item] of items.entries()) {
            if (hasPinned && index === 0)
                this._list.add_child(this._createHeading('Pinned'));
            else if (hasPinned && !item.pinned && items[index - 1].pinned)
                this._list.add_child(this._createHeading('Recent'));

            const {box, main} = this._createRow(item);
            this._list.add_child(box);
            first ??= main;
            if (item.id === focusId)
                focus = main;
        }

        const empty = items.length === 0;
        this._scrollView.visible = !empty;
        this._message.visible = empty;
        this._message.text = this._matches ? NO_MATCHES_TEXT : EMPTY_TEXT;
        if (hadFocus)
            (focus ?? first ?? this._search).grab_key_focus();
    }

    _createHeading(text) {
        return new St.Label({text, style_class: 'winclip-heading'});
    }

    _createRow(item) {
        const isFiles = item.kind === 'files';
        const label = new St.Label({
            text: rowText(item),
            x_align: Clutter.ActorAlign.START,
            y_align: Clutter.ActorAlign.CENTER,
            x_expand: true,
        });
        label.clutter_text.ellipsize = Pango.EllipsizeMode.END;

        const content = new St.BoxLayout({style_class: 'winclip-item-content', x_expand: true});
        const fileIcon = isFiles ? new St.Icon({
            icon_name: 'text-x-generic-symbolic',
            style_class: 'winclip-file-icon',
            y_align: Clutter.ActorAlign.CENTER,
        }) : null;
        if (fileIcon)
            content.add_child(fileIcon);
        if (item.kind === 'image') {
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

        const main = new St.Button({
            child: content,
            style_class: 'winclip-item',
            can_focus: true,
            x_expand: true,
        });
        main.connect('clicked', () => {
            if (!this._clicksIgnored())
                this._onPick(item);
        });
        main.connect('key-focus-in', () => {
            this._focusedId = item.id;
            if (!this._focusFromPointer)
                ensureActorVisibleInScrollView(this._scrollView, main);
        });
        this._followPointer(main);
        main.connect('key-press-event', (_main, event) => {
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
        if (isFiles)
            this._showFileState(item, main, label, fileIcon);

        const pin = this._rowButton(item.pinned ? this._icons.pinned : this._icons.pin,
            () => this._togglePinned(item));
        const trash = this._rowButton(new Gio.ThemedIcon({name: 'user-trash-symbolic'}),
            () => this._delete(item));

        const box = new St.BoxLayout({style_class: 'winclip-row'});
        box.add_child(main);
        box.add_child(pin);
        box.add_child(trash);
        return {box, main};
    }

    _followPointer(button) {
        button.connect('motion-event', () => {
            if (!button.has_key_focus()) {
                this._focusFromPointer = true;
                button.grab_key_focus();
                this._focusFromPointer = false;
            }
            return Clutter.EVENT_PROPAGATE;
        });
    }

    _clicksIgnored() {
        return GLib.get_monotonic_time() < this._ignoreClicksUntil;
    }

    _rowButton(gicon, onClick) {
        const button = new St.Button({
            style_class: 'winclip-row-button',
            child: new St.Icon({gicon, icon_size: 16}),
            can_focus: true,
            y_align: Clutter.ActorAlign.CENTER,
        });
        button.connect('clicked', () => {
            if (!this._clicksIgnored())
                onClick();
        });
        this._followPointer(button);
        return button;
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
        const shown = this._shown();
        const index = shown.indexOf(item);
        const neighbour = shown[index + 1] ?? shown[index - 1];
        this._items = this._items.filter(i => i !== item);
        this._onDelete(item.id);
        this._ignoreClicksUntil = GLib.get_monotonic_time() + CLICK_GUARD_US;
        this._focusedId = neighbour?.id ?? null;
        this._render();
    }

    _togglePinned(item) {
        item.pinned = !item.pinned;
        this._onSetPinned(item.id, item.pinned);
        this._ignoreClicksUntil = GLib.get_monotonic_time() + CLICK_GUARD_US;
        this._render(item.id);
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
