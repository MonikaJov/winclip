// SPDX-License-Identifier: GPL-3.0-or-later

import Adw from 'gi://Adw';
import Gio from 'gi://Gio';
import {ExtensionPreferences} from 'resource:///org/gnome/Shell/Extensions/js/extensions/prefs.js';

import {DaemonClient} from './daemonClient.js';
import {LimitsGroup} from './prefsLimits.js';
import {createShortcutGroup} from './prefsShortcut.js';

export default class WinClipPreferences extends ExtensionPreferences {
    fillPreferencesWindow(window) {
        const settings = this.getSettings();
        const showError = title => window.add_toast(new Adw.Toast({title, timeout: 0}));
        const limits = new LimitsGroup(new DaemonClient(), showError);

        const page = new Adw.PreferencesPage();
        page.add(createShortcutGroup(settings));
        page.add(createPastingGroup(settings));
        page.add(limits.widget);
        window.add(page);
        window.default_height = -1;

        window.connect('close-request', () => {
            limits.flush();
            return false;
        });
        limits.load().catch(e => showError(`Couldn't reach WinClip's background service: ${e.message}`));
    }
}

function createPastingGroup(settings) {
    const row = new Adw.SwitchRow({
        title: 'Paste automatically',
        subtitle: 'When off, picking an item only copies it',
    });
    settings.bind('auto-paste', row, 'active', Gio.SettingsBindFlags.DEFAULT);

    const group = new Adw.PreferencesGroup({title: 'Pasting'});
    group.add(row);
    return group;
}
