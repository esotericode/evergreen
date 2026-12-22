// SPDX-License-Identifier: GPL-3.0-or-later
//! The panel applies a saved preference on change and on attachment.
//! Settings observes River independently, including changes by other clients.
use std::{collections::HashMap, os::fd::AsFd};
use tokio::{io::unix::AsyncFd, sync::watch};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum,
    backend::ObjectId,
    event_created_child,
    protocol::{wl_callback, wl_registry},
};

mod input {
    use wayland_client::{self, protocol::wl_output};
    pub mod __interfaces {
        use wayland_client::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("protocols/river-input-management-v1.xml");
    }
    use self::__interfaces::*;
    wayland_scanner::generate_client_code!("protocols/river-input-management-v1.xml");
}

mod libinput {
    use super::input::river_input_device_v1;
    use wayland_client;
    pub mod __interfaces {
        use super::super::input::__interfaces::*;
        wayland_scanner::generate_interfaces!("protocols/river-libinput-config-v1.xml");
    }
    use self::__interfaces::*;
    wayland_scanner::generate_client_code!("protocols/river-libinput-config-v1.xml");
}

use input::{river_input_device_v1 as device, river_input_manager_v1 as manager};
use libinput::{
    river_libinput_config_v1 as config, river_libinput_device_v1 as pad,
    river_libinput_result_v1 as result,
};
use pad::{TapButtonMap, TapState};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Checking,
    Unavailable,
    Missing,
    Ready {
        fingers: i32,
        enabled: Option<bool>,
        right_click: bool,
    },
}

#[derive(Default, Clone, Copy)]
struct Tapping {
    fingers: i32,
    enabled: Option<TapState>,
    map: Option<TapButtonMap>,
    default: Option<TapState>,
    default_map: Option<TapButtonMap>,
}

struct Device {
    proxy: pad::RiverLibinputDeviceV1,
    pending: Tapping,
    current: Tapping,
    applied: Option<bool>,
}

#[derive(Default)]
struct State {
    devices: HashMap<ObjectId, Device>,
    input: Option<u32>,
    config: Option<u32>,
    ready: bool,
}

impl State {
    fn status(&self) -> Status {
        if !self.ready {
            return Status::Checking;
        }
        if self.input.is_none() || self.config.is_none() {
            return Status::Unavailable;
        }
        summarize(self.devices.values().map(|dev| dev.current))
    }
}

fn summarize(pads: impl Iterator<Item = Tapping>) -> Status {
    let mut pads = pads.filter(|p| p.fingers > 0 && p.enabled.is_some());
    let Some(first) = pads.next() else {
        return Status::Missing;
    };
    let mut enabled = first.enabled;
    let mut fingers = first.fingers;
    let mapped = |p: Tapping| p.fingers < 2 || p.map == Some(TapButtonMap::Lrm);
    let mut right_click = mapped(first);
    for pad in pads {
        fingers = fingers.min(pad.fingers);
        if pad.enabled != enabled {
            enabled = None;
        }
        right_click &= mapped(pad);
    }
    Status::Ready {
        fingers,
        enabled: enabled.map(|s| s == TapState::Enabled),
        right_click,
    }
}

impl Device {
    fn apply(&mut self, preference: Option<bool>, qh: &QueueHandle<State>) {
        let current = self.current;
        if current.fingers < 1 || current.enabled.is_none() || preference == self.applied {
            return;
        }
        // Do not take over an unconfigured device or fight a second client.
        // Removing a previous override restores the device defaults.
        self.applied = preference;
        let (tap, map) = match preference {
            Some(true) => (Some(TapState::Enabled), Some(TapButtonMap::Lrm)),
            Some(false) => (Some(TapState::Disabled), None),
            None => (current.default, current.default_map),
        };
        // Changes can arrive before the previous request's current-state
        // event. Always send the new intent, even if the last echo matches.
        if current.fingers >= 2
            && let Some(map) = map
        {
            self.proxy.set_tap_button_map(map, qh, ());
        }
        if let Some(tap) = tap {
            self.proxy.set_tap(tap, qh, ());
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
            && version >= 2
        {
            match interface.as_str() {
                "river_input_manager_v1" => state.input = Some(name),
                "river_libinput_config_v1" => state.config = Some(name),
                _ => (),
            }
        }
    }
}

impl Dispatch<wl_callback::WlCallback, Option<wl_registry::WlRegistry>> for State {
    fn event(
        state: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        registry: &Option<wl_registry::WlRegistry>,
        conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let Some(registry) = registry
            && let (Some(input), Some(config)) = (state.input, state.config)
        {
            registry.bind::<manager::RiverInputManagerV1, _, _>(input, 2, qh, ());
            registry.bind::<config::RiverLibinputConfigV1, _, _>(config, 2, qh, ());
            conn.display().sync(qh, None);
        } else {
            state.ready = true;
        }
    }
}

impl Dispatch<manager::RiverInputManagerV1, ()> for State {
    event_created_child!(State, manager::RiverInputManagerV1, [
        manager::EVT_INPUT_DEVICE_OPCODE => (device::RiverInputDeviceV1, ())
    ]);
    fn event(
        _: &mut Self,
        _: &manager::RiverInputManagerV1,
        _: manager::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<device::RiverInputDeviceV1, ()> for State {
    fn event(
        _: &mut Self,
        dev: &device::RiverInputDeviceV1,
        event: device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let device::Event::Removed = event {
            dev.destroy();
        }
    }
}

impl Dispatch<config::RiverLibinputConfigV1, ()> for State {
    event_created_child!(State, config::RiverLibinputConfigV1, [
        config::EVT_LIBINPUT_DEVICE_OPCODE => (pad::RiverLibinputDeviceV1, ())
    ]);
    fn event(
        state: &mut Self,
        _: &config::RiverLibinputConfigV1,
        event: config::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let config::Event::LibinputDevice { id } = event {
            state.devices.insert(
                id.id(),
                Device {
                    proxy: id,
                    pending: Tapping::default(),
                    current: Tapping::default(),
                    applied: None,
                },
            );
        }
    }
}

impl Dispatch<pad::RiverLibinputDeviceV1, ()> for State {
    fn event(
        state: &mut Self,
        device: &pad::RiverLibinputDeviceV1,
        event: pad::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use pad::Event::*;
        let Some(dev) = state.devices.get_mut(&device.id()) else {
            return;
        };
        match event {
            TapSupport { finger_count } => dev.pending.fingers = finger_count,
            TapDefault {
                state: WEnum::Value(tap),
            } => dev.pending.default = Some(tap),
            TapCurrent {
                state: WEnum::Value(tap),
            } => dev.pending.enabled = Some(tap),
            TapButtonMapDefault {
                button_map: WEnum::Value(map),
            } => dev.pending.default_map = Some(map),
            TapButtonMapCurrent {
                button_map: WEnum::Value(map),
            } => dev.pending.map = Some(map),
            Done => dev.current = dev.pending,
            Removed => {
                state.devices.remove(&device.id());
                device.destroy();
            }
            _ => (),
        }
    }
}

impl Dispatch<result::RiverLibinputResultV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &result::RiverLibinputResultV1,
        event: result::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if !matches!(event, result::Event::Success) {
            eprintln!("River rejected a touchpad setting: {event:?}");
        }
    }
}

/// A private Wayland connection. This task never reads pointer or keyboard events.
pub async fn run(
    mut changes: Option<watch::Receiver<Option<bool>>>,
    status: watch::Sender<Status>,
) -> Option<()> {
    let conn = Connection::connect_to_env().ok()?;
    let mut queue = conn.new_event_queue::<State>();
    let qh = queue.handle();
    let registry = conn.display().get_registry(&qh, ());
    conn.display().sync(&qh, Some(registry));
    // SAFETY: the private connection outlives this registration. Its borrowed
    // descriptor stays open and is never replaced while the task is running.
    let socket =
        unsafe { AsyncFd::register_with_interest(conn.as_fd(), tokio::io::Interest::READABLE) }
            .ok()?;
    let mut state = State::default();
    loop {
        queue.dispatch_pending(&mut state).ok()?;
        if let Some(rx) = &mut changes {
            let preference = *rx.borrow_and_update();
            for dev in state.devices.values_mut() {
                dev.apply(preference, &qh);
            }
        }
        let next = state.status();
        status.send_if_modified(|old| {
            if next == *old {
                false
            } else {
                *old = next;
                true
            }
        });
        if next == Status::Unavailable {
            return Some(());
        }
        queue.flush().ok()?;
        let Some(read) = queue.prepare_read() else {
            continue;
        };
        tokio::select! {
            _ = status.closed() => return Some(()),
            changed = async {changes.as_mut().unwrap().changed().await}, if changes.is_some() => changed.ok()?,
            ready = socket.readable() => {
                let mut ready = ready.ok()?;
                match read.read() {
                    // libwayland can successfully dispatch zero events
                    // after the last batch instead of returning WouldBlock.
                    Ok(0) => ready.clear_ready(),
                    Ok(_) => (),
                    Err(wayland_backend::client::WaylandError::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock => ready.clear_ready(),
                    Err(_) => return None,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignore_incomplete_and_unsupported_devices_and_report_mixed_state() {
        let single = Tapping {
            fingers: 1,
            enabled: Some(TapState::Disabled),
            ..Tapping::default()
        };
        let multi = Tapping {
            fingers: 3,
            enabled: Some(TapState::Enabled),
            map: Some(TapButtonMap::Lmr),
            ..Tapping::default()
        };
        let pending = Tapping {
            fingers: 3,
            ..Tapping::default()
        };
        assert_eq!(
            summarize([pending, Tapping::default()].into_iter()),
            Status::Missing
        );
        assert_eq!(
            summarize([single, multi].into_iter()),
            Status::Ready {
                fingers: 1,
                enabled: None,
                right_click: false
            }
        );
        let standard = Tapping {
            map: Some(TapButtonMap::Lrm),
            ..multi
        };
        assert_eq!(
            summarize([standard, pending].into_iter()),
            Status::Ready {
                fingers: 3,
                enabled: Some(true),
                right_click: true
            }
        );
    }
}
