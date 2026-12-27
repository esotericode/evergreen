// SPDX-License-Identifier: GPL-3.0-or-later
use crate::{
    Seat, State, Window,
    policy::{ExitGuard, ExitPress},
    protocol::{
        keys::{
            river_xkb_binding_v1::{Event, RiverXkbBindingV1 as Binding},
            river_xkb_bindings_v1::RiverXkbBindingsV1 as Bindings,
        },
        wm::river_seat_v1::Modifiers,
    },
};
use evergreen_state::{PanelTarget, SpecialKey, layout::Placement};
use std::time::Instant;
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};
use xkeysym::key;

delegate_noop!(State: ignore Bindings);

const SPECIAL: [(u32, SpecialKey); 10] = [
    (key::XF86_AudioLowerVolume, SpecialKey::Down),
    (key::XF86_AudioRaiseVolume, SpecialKey::Up),
    (key::XF86_AudioMute, SpecialKey::Mute),
    (key::XF86_AudioMicMute, SpecialKey::Microphone),
    // Keyboards have one key for both. A headset can also ask for a pause.
    (key::XF86_AudioPlay, SpecialKey::Play),
    (key::XF86_AudioPause, SpecialKey::Pause),
    (key::XF86_AudioStop, SpecialKey::Stop),
    (key::XF86_AudioNext, SpecialKey::Next),
    (key::XF86_AudioPrev, SpecialKey::Previous),
    (key::Print, SpecialKey::Screenshot),
];

enum WorkspaceRequest {
    Switch,
    Move(Window),
    Display(Window, bool),
}

pub struct Shortcuts {
    pub switch: Option<crate::switcher::Switch>,
    close: Binding,
    arrows: [(Binding, Placement); 4],
    pages: Vec<(Binding, bool)>,
    displays: [Binding; 2],
    displays_enabled: bool,
    workspace: Option<WorkspaceRequest>,
    placement: Option<(Window, Placement)>,
    exit: Option<Binding>,
    lock: Option<Binding>,
    map: Option<crate::keymap::Map>,
    brightness: Option<[Binding; 2]>,
    held: Option<Binding>,
    special: Vec<(Binding, SpecialKey)>,
    special_held: Option<Binding>,
    desktop: Option<Binding>,
    toggle_desktop: bool,
    panel: Vec<(Binding, PanelTarget)>,
    panel_target: Option<PanelTarget>,
    /// Either Super key, without another key or button before its release.
    tap: Vec<Binding>,
    tapping: bool,
    enabled: bool,
    close_request: Option<Window>,
    guard: ExitGuard,
    confirmed: bool,
}

impl Shortcuts {
    pub fn new(
        keys: &Bindings,
        seat: &Seat,
        private: bool,
        panel: bool,
        brightness: bool,
        qh: &QueueHandle<State>,
    ) -> Self {
        Self {
            switch: crate::switcher::Switch::new(keys, seat, qh),
            close: keys.get_xkb_binding(seat, key::F4, Modifiers::Mod1, qh, ()),
            arrows: [
                (key::Up, Placement::Maximized),
                (key::Down, Placement::Normal),
                (key::Left, Placement::Left),
                (key::Right, Placement::Right),
            ]
            .map(|(key, placement)| {
                (
                    keys.get_xkb_binding(seat, key, Modifiers::Mod4, qh, ()),
                    placement,
                )
            }),
            placement: None,
            displays: [key::Left, key::Right].map(|key| {
                keys.get_xkb_binding(seat, key, Modifiers::Mod4 | Modifiers::Shift, qh, ())
            }),
            displays_enabled: false,
            pages: if panel {
                [key::Page_Up, key::Page_Down]
                    .into_iter()
                    .flat_map(|key| {
                        [false, true].map(|send| {
                            let mods = if send {
                                Modifiers::Mod4 | Modifiers::Shift
                            } else {
                                Modifiers::Mod4
                            };
                            (keys.get_xkb_binding(seat, key, mods, qh, ()), send)
                        })
                    })
                    .collect()
            } else {
                Vec::new()
            },
            workspace: None,
            desktop: None,
            toggle_desktop: false,
            panel: Vec::new(),
            panel_target: None,
            tap: if panel {
                [key::Super_L, key::Super_R]
                    .map(|key| keys.get_xkb_binding(seat, key, Modifiers::empty(), qh, ()))
                    .into()
            } else {
                Vec::new()
            },
            tapping: false,
            brightness: brightness.then(|| {
                [key::XF86_MonBrightnessDown, key::XF86_MonBrightnessUp]
                    .map(|symbol| keys.get_xkb_binding(seat, symbol, Modifiers::empty(), qh, ()))
            }),
            held: None,
            special: if panel {
                SPECIAL
                    .map(|(symbol, special)| {
                        let none = Modifiers::empty();
                        (keys.get_xkb_binding(seat, symbol, none, qh, ()), special)
                    })
                    .into()
            } else {
                Vec::new()
            },
            special_held: None,
            lock: None,
            map: None,
            exit: private.then(|| {
                keys.get_xkb_binding(seat, key::Escape, Modifiers::Ctrl | Modifiers::Mod4, qh, ())
            }),
            enabled: false,
            close_request: None,
            guard: ExitGuard::default(),
            confirmed: false,
        }
    }

    pub fn destroy(self) {
        if let Some(switch) = self.switch {
            switch.destroy();
        }
        self.close.destroy();
        for binding in self.brightness.into_iter().flatten() {
            binding.destroy();
        }
        for (binding, _) in self.special {
            binding.destroy();
        }
        for binding in self.displays {
            binding.destroy();
        }
        for (binding, _) in self.arrows {
            binding.destroy();
        }
        for (binding, _) in self.pages {
            binding.destroy();
        }
        for (binding, _) in self.panel {
            binding.destroy();
        }
        for binding in self.tap {
            binding.destroy();
        }
        if let Some(desktop) = self.desktop {
            desktop.destroy();
        }
        if let Some(lock) = self.lock {
            lock.destroy();
        }
        if let Some(exit) = self.exit {
            exit.destroy();
        }
    }

    fn remap(
        &mut self,
        map: crate::keymap::Map,
        keys: &Bindings,
        seat: &Seat,
        lock: bool,
        qh: &QueueHandle<State>,
    ) {
        if self.map == Some(map) {
            return;
        }
        self.map = Some(map);
        for binding in self
            .panel
            .drain(..)
            .map(|p| p.0)
            .chain(self.desktop.take())
            .chain(self.lock.take())
        {
            binding.destroy();
        }
        let bind = |(symbol, group), modifiers| {
            let binding = keys.get_xkb_binding(seat, symbol, modifiers, qh, ());
            if let Some(group) = group {
                binding.set_layout_override(group);
            }
            if self.enabled {
                binding.enable();
            }
            binding
        };
        let [
            tasks,
            tray,
            notifications,
            one,
            two,
            three,
            desktop,
            screen_lock,
        ] = map.0;
        if !self.tap.is_empty() {
            for (key, target) in [
                (tasks, PanelTarget::Tasks),
                (tray, PanelTarget::Tray),
                (notifications, PanelTarget::Notifications),
                (one, PanelTarget::QuickLaunch(0)),
                (two, PanelTarget::QuickLaunch(1)),
                (three, PanelTarget::QuickLaunch(2)),
            ] {
                self.panel.push((bind(key, Modifiers::Mod4), target));
            }
            self.panel.push((
                bind((key::F1, None), Modifiers::Mod1),
                PanelTarget::Launcher,
            ));
            self.desktop = Some(bind(desktop, Modifiers::Mod4));
        }
        if lock {
            self.lock = Some(bind(screen_lock, Modifiers::Mod4));
        }
    }

    fn enable(&mut self, enabled: bool, displays: bool) {
        if self.displays_enabled != displays {
            for binding in &self.displays {
                if displays {
                    binding.enable();
                } else {
                    binding.disable();
                }
            }
            self.displays_enabled = displays;
        }
        if self.enabled != enabled {
            for binding in std::iter::once(&self.close)
                .chain(self.arrows.iter().map(|(binding, _)| binding))
                .chain(self.pages.iter().map(|(binding, _)| binding))
                .chain(&self.exit)
                .chain(&self.lock)
                .chain(self.brightness.iter().flatten())
                .chain(self.special.iter().map(|(binding, _)| binding))
                .chain(&self.desktop)
                .chain(self.panel.iter().map(|(binding, _)| binding))
                .chain(&self.tap)
            {
                if enabled {
                    binding.enable();
                } else {
                    binding.disable();
                }
            }
            self.enabled = enabled;
        }
    }

    pub fn preview(&self) -> Option<&evergreen_state::Switcher> {
        self.switch.as_ref()?.preview.as_ref()
    }

    pub fn cancel_switch(&mut self) {
        if let Some(switch) = &mut self.switch {
            switch.cancel();
        }
    }

    /// Super belongs to something else, such as a drag.
    pub fn cancel_tap(&mut self) {
        self.tapping = false;
    }

    fn reset(&mut self) {
        self.cancel_switch();
        self.cancel_tap();
        self.guard = ExitGuard::default();
        self.confirmed = false;
        self.close_request = None;
        self.placement = None;
        self.workspace = None;
        self.toggle_desktop = false;
        self.panel_target = None;
    }
}

impl Dispatch<Binding, ()> for State {
    fn event(
        state: &mut Self,
        binding: &Binding,
        event: Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if state.locked {
            return;
        }
        for input in &mut state.inputs {
            if matches!(event, Event::Pressed) && input.pointer.cancel_pressed(binding) {
                break;
            }
            let keys = &mut input.shortcuts;
            // Start can also close again with the same key.
            let start =
                !input.pointer.busy() && (input.focus.available() || input.focus.on_demand());
            if keys.tap.contains(binding) {
                match event {
                    Event::Pressed => keys.tapping = start,
                    // River sends this for any other key, also an unbound one.
                    Event::StopRepeat => keys.tapping = false,
                    Event::Released if std::mem::take(&mut keys.tapping) && start => {
                        keys.panel_target = Some(PanelTarget::Launcher);
                    }
                    _ => {}
                }
            } else if let Some(pair) = &keys.brightness
                && pair.contains(binding)
            {
                match event {
                    Event::Pressed => {
                        keys.guard = ExitGuard::default();
                        keys.held = Some(binding.clone());
                        let report = if binding == &pair[0] {
                            "brightness-down-v1"
                        } else {
                            "brightness-up-v1"
                        };
                        state.report(report);
                    }
                    Event::Released | Event::StopRepeat if keys.held.as_ref() == Some(binding) => {
                        keys.held = None;
                        state.report("brightness-stop-v1");
                    }
                    _ => {}
                }
            } else if let Some(&(_, special)) = keys.special.iter().find(|(key, _)| key == binding)
            {
                match event {
                    Event::Pressed => {
                        keys.guard = ExitGuard::default();
                        keys.special_held = Some(binding.clone());
                        state.press_special(Some(special));
                    }
                    Event::Released | Event::StopRepeat
                        if keys.special_held.as_ref() == Some(binding) =>
                    {
                        keys.special_held = None;
                        state.press_special(None);
                    }
                    _ => {}
                }
            } else if matches!(event, Event::Pressed)
                && keys
                    .switch
                    .as_mut()
                    .is_some_and(|switch| switch.pressed(binding))
            {
                keys.guard = ExitGuard::default();
            } else if binding == &keys.close && matches!(event, Event::Pressed) {
                keys.guard = ExitGuard::default();
                keys.close_request = input.focus.focused_window().cloned();
            } else if matches!(event, Event::Pressed)
                && let Some((_, kind)) = keys.arrows.iter().find(|(key, _)| key == binding)
            {
                keys.guard = ExitGuard::default();
                if !input.pointer.busy() {
                    keys.placement = input.focus.focused_window().map(|w| (w.clone(), *kind));
                }
            } else if matches!(event, Event::Pressed) && keys.displays.contains(binding) {
                keys.guard = ExitGuard::default();
                if input.focus.available() && !input.pointer.busy() {
                    keys.workspace = input.focus.focused_window().cloned().map(|window| {
                        WorkspaceRequest::Display(window, binding == &keys.displays[1])
                    });
                }
            } else if matches!(event, Event::Pressed)
                && let Some((_, send)) = keys.pages.iter().find(|(key, _)| key == binding)
            {
                keys.guard = ExitGuard::default();
                if input.focus.available() && !input.pointer.busy() {
                    keys.workspace = if *send {
                        input
                            .focus
                            .focused_window()
                            .cloned()
                            .map(WorkspaceRequest::Move)
                    } else {
                        Some(WorkspaceRequest::Switch)
                    };
                }
            } else if keys.desktop.as_ref() == Some(binding) && matches!(event, Event::Pressed) {
                keys.guard = ExitGuard::default();
                if input.focus.available() && !input.pointer.busy() {
                    keys.toggle_desktop = !keys.toggle_desktop;
                }
            } else if matches!(event, Event::Pressed)
                && let Some((_, target)) = keys.panel.iter().find(|(key, _)| key == binding)
            {
                keys.guard = ExitGuard::default();
                if start && (input.focus.available() || *target == PanelTarget::Launcher) {
                    keys.panel_target = Some(*target);
                }
            } else if keys.lock.as_ref() == Some(binding) && matches!(event, Event::Pressed) {
                state.request_lock();
            } else if keys.exit.as_ref() == Some(binding) {
                match event {
                    Event::Pressed => match keys.guard.press(Instant::now()) {
                        ExitPress::Arm => state.report("confirm-v1"),
                        ExitPress::Confirm => keys.confirmed = true,
                        ExitPress::Repeated => {}
                    },
                    Event::Released => keys.guard.release(),
                    _ => {}
                }
            } else {
                continue;
            }
            break;
        }
    }
}

impl State {
    pub(super) fn report(&self, message: &str) {
        if let Some(sender) = &self.reports {
            let _ = sender.try_send(message.to_owned());
        }
    }

    pub(super) fn request_lock(&mut self) -> bool {
        if !self.test_lock || self.locked {
            return false;
        }
        self.reset_shortcuts();
        self.reports
            .as_ref()
            .is_some_and(|sender| sender.try_send("lock-v1".into()).is_ok())
    }

    pub fn reset_shortcuts(&mut self) {
        self.cancel_exit();
        let mut stop = false;
        let mut release = false;
        for input in &mut self.inputs {
            stop |= input.shortcuts.held.take().is_some();
            release |= input.shortcuts.special_held.take().is_some();
            input.shortcuts.reset();
        }
        if stop {
            self.report("brightness-stop-v1");
        }
        if release {
            self.press_special(None);
        }
    }

    // Enable bindings and send window requests only inside manage_start.
    pub fn manage_shortcuts(&mut self) {
        let mut confirmed = false;
        let mut workspace = None;
        let mut panel_target = None;
        let mut toggle_desktop = false;
        let can_switch = !self.locked && self.inputs.len() == 1;
        for input in &mut self.inputs {
            let keys = &mut input.shortcuts;
            keys.remap(
                input.frame_input.keymap,
                &self.keys,
                &input.seat,
                self.test_lock,
                &self.decorations.qh,
            );
            keys.enable(!self.locked, can_switch && self.screens.len() > 1);
            if let Some(switch) = &mut keys.switch {
                switch.manage(
                    can_switch,
                    self.links_changed || input.pointer.busy() || self.exit.is_some(),
                    &mut self.clients,
                    &mut input.focus,
                );
            }
            workspace = keys.workspace.take().or(workspace);
            confirmed |= std::mem::take(&mut keys.confirmed);
            toggle_desktop |= std::mem::take(&mut keys.toggle_desktop);
            panel_target = keys.panel_target.take().or(panel_target);
            if let Some((target, placement)) = keys.placement.take()
                && !self.locked
                && !confirmed
                && self.exit.is_none()
                && !input.pointer.busy()
                && input.focus.focused_window() == Some(&target)
                && let Some(client) = self
                    .clients
                    .iter_mut()
                    .find(|c| c.visible() && c.window == target)
            {
                if client.fullscreen.is_some() {
                    client.fullscreen_request = Some(false);
                    if placement != Placement::Normal {
                        client.frame.request = Some(placement);
                    }
                } else if placement != Placement::Normal || client.frame.placed() {
                    client.frame.request = Some(placement);
                } else if self.panel.is_some() {
                    client.minimize(input);
                }
            }
            if let Some(target) = input.shortcuts.close_request.take()
                && input.focus.focused_window() == Some(&target)
            {
                target.close();
            }
        }

        if let Some(request) = workspace
            && can_switch
            && !confirmed
            && self.exit.is_none()
            && let [input] = self.inputs.as_mut_slice()
            && input.focus.available()
            && !input.pointer.busy()
            && input.shortcuts.preview().is_none()
        {
            if let WorkspaceRequest::Display(target, right) = request {
                if input.focus.focused_window() == Some(&target)
                    && let Some(client) = self
                        .clients
                        .iter()
                        .find(|c| c.visible() && c.window == target)
                    && let Some(screen) = client.screen(&self.screens)
                    && let Some(destination) = screen.neighbor(&self.screens, right)
                {
                    let handle = client.handle;
                    crate::outputs::move_family(
                        &mut self.clients,
                        handle,
                        destination,
                        crate::outputs::Transfer::Shortcut,
                    );
                }
            } else if let WorkspaceRequest::Move(target) = request {
                if input.focus.focused_window() == Some(&target)
                    && let Some(handle) = self
                        .clients
                        .iter()
                        .find(|c| c.visible() && c.window == target)
                        .map(|c| c.handle)
                {
                    self.workspaces
                        .move_family(&mut self.clients, input, handle);
                }
            } else {
                self.workspaces.switch(&mut self.clients, input);
            }
        } else if toggle_desktop
            && !self.locked
            && !confirmed
            && self.exit.is_none()
            && let [input] = self.inputs.as_mut_slice()
        {
            crate::desktop::toggle(&mut self.clients, input);
        } else if let Some(target) = panel_target
            && !confirmed
            && self.exit.is_none()
        {
            // River hides the top layer under fullscreen. Expose it before
            // handing the keyboard to a menu or task selection.
            if !matches!(target, PanelTarget::QuickLaunch(_)) {
                for client in &mut self.clients {
                    client.fullscreen_request = Some(false);
                }
            }
            self.focus_panel(target);
        }

        if confirmed {
            self.close_windows(evergreen_state::SessionAction::SignOut);
        }
    }
}
