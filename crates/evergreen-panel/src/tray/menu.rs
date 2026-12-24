// SPDX-License-Identifier: GPL-3.0-or-later
//! Tray navigation follows registrations, never a changing array position.
use super::{Icon, Tray};
use iced::keyboard::key::Named;
use iced_exwlshell::reexport::LayerSize;

pub const COLUMNS: usize = 5;
pub const CELL: u32 = 36;
pub const WIDTH: u32 = 224;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Volume,
    Network,
    Bluetooth,
    Battery,
    Notifications,
    More,
    Item(u64),
}

#[derive(Default, PartialEq, Eq)]
pub struct Groups {
    pub bar: Vec<Target>,
    pub hidden: Vec<u64>,
    pub attention: bool,
}

impl Groups {
    pub fn new(items: &[(u64, Icon)], compact: bool) -> Self {
        let mut groups = Self::default();
        // Keep one complete window button beside the bell on a narrow bar.
        // The chevron takes as much room as the only icon it would hide.
        let slots = if compact { 1 } else { 5 };
        let quiet = |icon: &Icon| icon.passive || icon.tucked;
        let arrow = items.iter().any(|(_, icon)| quiet(icon));
        let capacity = slots + usize::from(!arrow && items.len() == slots + 1);
        for (id, icon) in items {
            if !quiet(icon) && groups.bar.len() < capacity {
                groups.bar.push(Target::Item(*id));
            } else {
                groups.hidden.push(*id);
                groups.attention |= icon.attention;
            }
        }
        if !groups.hidden.is_empty() {
            groups.bar.insert(0, Target::More);
        }
        groups
    }
}

pub struct Menu {
    pub groups: Groups,
    pub selected: Target,
    pub expanded: bool,
    keyboard: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Volume,
    Network,
    Bluetooth,
    Battery,
    Notifications,
    Stay,
    Resize,
    Close,
    Activate(u64),
    /// Open the application's own menu.
    Menu(u64),
}

impl Menu {
    fn groups(tray: &Tray, compact: bool) -> Groups {
        let mut groups = Groups::new(&tray.items, compact);
        if tray.bell {
            groups.bar.push(Target::Notifications);
        }
        if tray.bluetooth {
            groups.bar.push(Target::Bluetooth);
        }
        if tray.system {
            groups.bar.extend([Target::Network, Target::Volume]);
        }
        if tray.battery {
            groups.bar.push(Target::Battery);
        }
        groups
    }

    pub fn volume_selected(&self) -> bool {
        self.selected == Target::Volume
    }

    pub fn network_selected(&self) -> bool {
        self.selected == Target::Network
    }

    pub fn bluetooth_selected(&self) -> bool {
        self.selected == Target::Bluetooth
    }

    pub fn battery_selected(&self) -> bool {
        self.selected == Target::Battery
    }

    pub fn bell_selected(&self) -> bool {
        self.selected == Target::Notifications
    }

    pub fn open(tray: &Tray, compact: bool, keyboard: bool) -> Option<Self> {
        let groups = Self::groups(tray, compact);
        let selected = if keyboard {
            *groups.bar.first()?
        } else {
            Target::Item(*groups.hidden.first()?)
        };
        Some(Self {
            groups,
            selected,
            expanded: !keyboard,
            keyboard,
        })
    }

    pub fn height(&self) -> u32 {
        if self.expanded {
            48 + self.groups.hidden.len().div_ceil(COLUMNS) as u32 * CELL
        } else {
            44
        }
    }

    pub fn size(&self) -> LayerSize {
        LayerSize::px(WIDTH, self.height())
    }

    // Re-evaluate both surfaces together. If the item moved, follow it.
    // A missing target must never transfer the next Enter to a neighbour.
    pub fn refresh(&mut self, tray: &Tray, compact: bool) -> Action {
        let old = self.height();
        self.groups = Self::groups(tray, compact);
        self.expanded = match self.selected {
            target if self.groups.bar.contains(&target) => false,
            Target::Item(id) if self.groups.hidden.contains(&id) => true,
            _ => return Action::Close,
        };
        if old != self.height() {
            Action::Resize
        } else {
            Action::Stay
        }
    }

    pub fn key(&mut self, key: Named) -> Action {
        use Named::*;
        if key == Escape {
            if self.expanded && self.keyboard {
                self.expanded = false;
                self.selected = Target::More;
                return Action::Resize;
            }
            return Action::Close;
        }
        if self.selected == Target::More && matches!(key, Enter | ArrowUp | ArrowDown) {
            self.expanded = true;
            self.selected = Target::Item(self.groups.hidden[0]);
            return Action::Resize;
        }
        if key == Enter && self.volume_selected() {
            return Action::Volume;
        }
        if key == Enter && self.network_selected() {
            return Action::Network;
        }
        if key == Enter && self.bluetooth_selected() {
            return Action::Bluetooth;
        }
        if key == Enter && self.battery_selected() {
            return Action::Battery;
        }
        if key == Enter && self.bell_selected() {
            return Action::Notifications;
        }
        if let Target::Item(id) = self.selected {
            match key {
                Enter => return Action::Activate(id),
                ContextMenu => return Action::Menu(id),
                _ => {}
            }
        }
        if self.expanded {
            let hidden = &self.groups.hidden;
            let Some(i) = hidden
                .iter()
                .position(|&id| Target::Item(id) == self.selected)
            else {
                return Action::Close;
            };
            let last = hidden.len() - 1;
            let next = match key {
                Home => 0,
                End => last,
                ArrowRight => (i + 1) % hidden.len(),
                ArrowLeft => (i + last) % hidden.len(),
                ArrowUp if i >= COLUMNS => i - COLUMNS,
                ArrowDown if i / COLUMNS < last / COLUMNS => (i + COLUMNS).min(last),
                _ => i,
            };
            self.selected = Target::Item(hidden[next]);
        } else {
            let bar = &self.groups.bar;
            let Some(i) = bar.iter().position(|&slot| slot == self.selected) else {
                return Action::Close;
            };
            let last = bar.len() - 1;
            self.selected = bar[match key {
                Home => 0,
                End => last,
                ArrowRight | ArrowDown => (i + 1) % bar.len(),
                ArrowLeft | ArrowUp => (i + last) % bar.len(),
                _ => i,
            }];
        }
        Action::Stay
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Named::*;

    fn sample(n: u64) -> Tray {
        Tray {
            items: (1..=n).map(|id| (id, Icon::default())).collect(),
            ..Tray::default()
        }
    }

    #[test]
    fn system_controls_stay_last_as_status_items_change() {
        let mut tray = Tray::new(true, true);
        let mut menu = Menu::open(&tray, false, true).unwrap();
        assert_eq!(menu.key(Enter), Action::Notifications);
        menu.key(ArrowRight);
        assert_eq!(menu.key(Enter), Action::Network);
        menu.key(ArrowRight);
        assert!(menu.volume_selected());
        tray.items = sample(4).items;
        assert_eq!(menu.refresh(&tray, true), Action::Stay);
        assert_eq!(menu.key(Enter), Action::Volume);
        menu.key(Home);
        assert_eq!(menu.selected, Target::More);
        menu.key(End);
        assert!(menu.volume_selected());
        menu.key(ArrowLeft);
        assert!(menu.network_selected());
        menu.key(ArrowLeft);
        assert!(menu.bell_selected());
        // An adapter can be plugged in, and out again.
        menu.key(ArrowRight);
        tray.bluetooth = true;
        assert_eq!(menu.refresh(&tray, true), Action::Stay);
        assert!(menu.network_selected());
        menu.key(ArrowLeft);
        assert_eq!(menu.key(Enter), Action::Bluetooth);
        tray.bluetooth = false;
        assert_eq!(menu.refresh(&tray, true), Action::Close);
        menu.selected = Target::Volume;
        tray.battery = true;
        assert_eq!(menu.refresh(&tray, true), Action::Stay);
        menu.key(End);
        assert_eq!(menu.key(Enter), Action::Battery);
        menu.selected = Target::Notifications;
        menu.key(ArrowLeft);
        assert_eq!(menu.key(Enter), Action::Activate(1));
        tray.items.clear();
        assert_eq!(menu.refresh(&tray, true), Action::Close);
    }

    #[test]
    fn no_empty_tray_or_empty_expander() {
        assert!(Menu::open(&sample(0), false, true).is_none());
        assert!(Menu::open(&sample(2), true, false).is_none());
        let mut menu = Menu::open(&sample(2), true, true).unwrap();
        menu.key(ArrowLeft);
        assert_eq!(menu.key(Enter), Action::Activate(2));
        assert_eq!(menu.key(ContextMenu), Action::Menu(2));
        assert_eq!(menu.key(Escape), Action::Close);
    }

    #[test]
    fn a_chevron_never_replaces_a_single_icon() {
        let hidden = |count, compact| Groups::new(&sample(count).items, compact).hidden.len();
        for (compact, expected) in [(true, [0, 0, 2, 3]), (false, [0, 0, 0, 0])] {
            assert_eq!([1, 2, 3, 4].map(|n| hidden(n, compact)), expected);
        }
        assert_eq!([5, 6, 7].map(|n| hidden(n, false)), [0, 0, 2]);
        let mut tray = sample(2);
        tray.items[0].1.passive = true;
        assert_eq!(Groups::new(&tray.items, true).hidden, [1]);
    }

    #[test]
    fn a_single_hidden_icon_brings_the_arrow() {
        let mut tray = sample(3);
        for (id, icon) in &mut tray.items {
            icon.identity = Some(format!("app/{id}"));
        }
        assert_eq!(tray.tucked(2, false), Some(false));
        let _ = tray.tuck(2);
        assert_eq!(tray.tucked(2, false), Some(true));
        let groups = Groups::new(&tray.items, false);
        assert_eq!(groups.hidden, [2]);
        assert_eq!(
            groups.bar,
            [Target::More, Target::Item(1), Target::Item(3)]
        );
        // It is still hidden after its application starts again.
        let mut items = std::mem::take(&mut tray.items);
        items[1].0 = 9;
        items[1].1.tucked = false;
        tray.update(super::super::Change::Icons(items));
        assert_eq!(Groups::new(&tray.items, false).hidden, [9]);
        let _ = tray.tuck(9);
        assert!(Groups::new(&tray.items, false).hidden.is_empty());
        // Icons that are hidden for another reason have nothing to choose.
        tray.items[0].1.passive = true;
        assert_eq!(tray.tucked(1, false), None);
        tray.items[2].1.identity = None;
        assert_eq!(tray.tucked(3, false), None);
    }

    #[test]
    fn passive_items_move_with_status_and_selection_follows_identity() {
        let mut tray = sample(3);
        tray.items[0].1.passive = true;
        let mut menu = Menu::open(&tray, true, true).unwrap();
        assert_eq!(menu.key(Enter), Action::Resize);
        assert_eq!(menu.selected, Target::Item(1));
        tray.items[0].1.passive = false;
        tray.items[2].1.attention = true;
        assert_eq!(menu.refresh(&tray, true), Action::Resize);
        assert!(menu.groups.attention);
        assert_eq!(menu.key(Enter), Action::Activate(1));
        tray.items.remove(0);
        assert_eq!(menu.refresh(&tray, true), Action::Close);
    }

    #[test]
    fn last_partial_row_and_escape_at_each_level() {
        let tray = sample(10);
        let mut menu = Menu::open(&tray, true, true).unwrap();
        menu.key(ArrowUp);
        menu.key(ArrowRight);
        menu.key(ArrowDown);
        assert_eq!(menu.selected, Target::Item(8));
        menu.key(ArrowUp);
        assert_eq!(menu.selected, Target::Item(3));
        menu.key(End);
        assert_eq!(menu.selected, Target::Item(10));
        assert_eq!(menu.key(Escape), Action::Resize);
        assert_eq!(menu.selected, Target::More);
        assert_eq!(menu.key(Escape), Action::Close);
        assert_eq!(
            Menu::open(&tray, true, false).unwrap().key(Escape),
            Action::Close
        );
    }
}
