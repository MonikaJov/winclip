// SPDX-License-Identifier: GPL-3.0-or-later

import GObject from 'gi://GObject';
import St from 'gi://St';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

export const Indicator = GObject.registerClass(
class Indicator extends PanelMenu.Button {
    _init(view, onOpen) {
        super._init(0.5, 'WinClip');
        this.add_child(new St.Icon({
            icon_name: 'edit-paste-symbolic',
            style_class: 'system-status-icon',
        }));

        const section = new PopupMenu.PopupMenuSection();
        section.actor.add_child(view);
        this.menu.addMenuItem(section);
        this.menu.actor.add_style_class_name('winclip-menu');
        this.menu.connect('open-state-changed', (_menu, open) => {
            if (open)
                onOpen();
        });
    }
});
