// SPDX-License-Identifier: GPL-3.0-or-later

import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

// Hardware (evdev) key codes, so pasting works whatever keyboard layout is active.
const KEY_LEFTCTRL = 29;
const KEY_LEFTSHIFT = 42;
const KEY_V = 47;

const TERMINALS = new Set([
    'org.gnome.ptyxis',
    'org.gnome.terminal',
    'gnome-terminal-server',
    'org.gnome.console',
    'kgx',
    'kitty',
    'alacritty',
    'foot',
    'footclient',
    'org.wezfurlong.wezterm',
    'com.mitchellh.ghostty',
    'com.gexperts.tilix',
    'tilix',
    'terminator',
    'org.kde.konsole',
    'konsole',
]);

export class Paster {
    constructor() {
        const backend = global.stage.context?.get_backend() ?? Clutter.get_default_backend();
        this._keyboard = backend.get_default_seat()
            .create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
        this._idleId = 0;
    }

    destroy() {
        if (this._idleId)
            GLib.source_remove(this._idleId);
        this._idleId = 0;
        this._keyboard = null;
    }

    paste() {
        // In the Overview the keys would go to its search field, not the window.
        const window = global.display.focus_window;
        if (!window || Main.overview.visible)
            return;
        const keys = isTerminal(window) ? [KEY_LEFTCTRL, KEY_LEFTSHIFT, KEY_V] : [KEY_LEFTCTRL, KEY_V];
        if (this._idleId)
            GLib.source_remove(this._idleId);
        this._idleId = GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
            this._idleId = 0;
            this._send(keys);
            return GLib.SOURCE_REMOVE;
        });
    }

    _send(keys) {
        const time = GLib.get_monotonic_time();
        try {
            for (const key of keys)
                this._keyboard.notify_key(time, key, Clutter.KeyState.PRESSED);
        } finally {
            for (const key of [...keys].reverse())
                this._keyboard.notify_key(time, key, Clutter.KeyState.RELEASED);
        }
    }
}

function isTerminal(window) {
    return [window.get_wm_class(), window.get_wm_class_instance(), window.get_gtk_application_id()]
        .some(id => id && TERMINALS.has(id.toLowerCase()));
}
