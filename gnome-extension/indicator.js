// SPDX-License-Identifier: GPL-3.0-or-later

import GObject from 'gi://GObject';
import St from 'gi://St';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

export const Indicator = GObject.registerClass(
class Indicator extends PanelMenu.Button {
    _init(view, icons, onOpen) {
        super._init(0.5, 'WinClip');
        this._icon = new St.Icon({style_class: 'system-status-icon'});
        this.add_child(this._icon);
        this._icons = icons;
        this.setPrivate(false);

        const section = new PopupMenu.PopupMenuSection();
        section.actor.add_child(view);
        this.menu.addMenuItem(section);
        this.menu.actor.add_style_class_name('winclip-menu');
        this.menu.connect('open-state-changed', (_menu, open) => {
            if (open)
                onOpen();
        });
    }

    setPrivate(isPrivate) {
        this._icon.gicon = isPrivate ? this._icons.private : this._icons.normal;
    }
});
