// SPDX-License-Identifier: GPL-3.0-or-later
//! Idle display power. An output stays in River's layout while powered down.
//! Ownership ends when the compositor reports On or removes that output.
use crate::{
    dimming::publish,
    idle::{self, Monitor},
    preferences::Preferences,
};
use evergreen_settings::PowerState;
use std::{io, os::fd::AsFd, path::Path, time::Duration};
use tokio::{
    net::UnixStream,
    sync::watch,
    time::{sleep, timeout},
};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop,
    protocol::{
        wl_output::WlOutput,
        wl_registry::{self, WlRegistry},
    },
};
use wayland_protocols_wlr::output_power_management::v1::client::{
    zwlr_output_power_manager_v1::ZwlrOutputPowerManagerV1 as Manager,
    zwlr_output_power_v1::{self as power, Mode, ZwlrOutputPowerV1 as Control},
};

#[derive(Default)]
struct Level {
    current: Option<Mode>,
    ours: bool,
}

impl Level {
    fn report(&mut self, mode: Mode) {
        self.current = Some(mode);
        if mode == Mode::On {
            self.ours = false;
        }
    }

    fn begin(&mut self) -> bool {
        // Never claim another client's blanked output, including at startup.
        self.ours = self.current == Some(Mode::On);
        self.ours
    }
}

struct Output {
    name: u32,
    output: WlOutput,
    control: Option<Control>,
    level: Level,
}

#[derive(Default)]
struct Outputs {
    manager: Option<(u32, Manager)>,
    outputs: Vec<Output>,
    topology_changed: bool,
    failed: bool,
}

impl Outputs {
    fn supported(&self) -> bool {
        self.manager.is_some() && !self.outputs.is_empty()
    }

    fn release_unused(&mut self) {
        for output in &mut self.outputs {
            if !output.level.ours
                && let Some(control) = output.control.take()
            {
                control.destroy();
                output.level.current = None;
            }
        }
    }

    fn ready(&self) -> bool {
        self.supported()
            && self
                .outputs
                .iter()
                .all(|o| o.control.is_some() && o.level.current.is_some())
    }

    fn sleeping(&self) -> bool {
        self.outputs.iter().any(|o| o.level.ours)
    }

    fn blank(&mut self) {
        if !self.ready() || self.sleeping() {
            return;
        }
        for output in &mut self.outputs {
            if output.level.begin() {
                output.control.as_ref().unwrap().set_mode(Mode::Off);
            }
        }
    }

    fn wake(&self) {
        // Activity may arrive before the Off event. Queue On even then.
        for output in &self.outputs {
            if output.level.ours
                && let Some(control) = &output.control
            {
                control.set_mode(Mode::On);
            }
        }
    }

    fn bind(&mut self, qh: &QueueHandle<Self>) {
        if let Some((_, manager)) = &self.manager {
            for output in &mut self.outputs {
                if output.control.is_none() {
                    output.control = Some(manager.get_output_power(&output.output, qh, ()));
                }
            }
        }
    }
}

delegate_noop!(Outputs: ignore Manager);
delegate_noop!(Outputs: ignore WlOutput);

impl Dispatch<WlRegistry, ()> for Outputs {
    fn event(
        state: &mut Self,
        registry: &WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        use wl_registry::Event;
        match event {
            Event::Global {
                name, interface, ..
            } if interface == Manager::interface().name => {
                state.manager = Some((name, registry.bind(name, 1, qh, ())));
            }
            Event::Global {
                name,
                interface,
                version,
            } if interface == WlOutput::interface().name => {
                state.outputs.push(Output {
                    name,
                    output: registry.bind(name, version.min(3), qh, ()),
                    control: None,
                    level: Level::default(),
                });
            }
            Event::GlobalRemove { name } => {
                if state.manager.as_ref().is_some_and(|(n, _)| *n == name) {
                    // Existing controls remain valid for a final wake.
                    if let Some((_, manager)) = state.manager.take() {
                        manager.destroy();
                    }
                } else if let Some(i) = state.outputs.iter().position(|o| o.name == name) {
                    let old = state.outputs.swap_remove(i);
                    if let Some(control) = old.control {
                        control.destroy();
                    }
                    if old.output.version() >= 3 {
                        old.output.release();
                    }
                } else {
                    return;
                }
            }
            _ => return,
        }
        state.topology_changed = true;
        state.failed = false;
    }
}

impl Dispatch<Control, ()> for Outputs {
    fn event(
        state: &mut Self,
        control: &Control,
        event: power::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(output) = state
            .outputs
            .iter_mut()
            .find(|o| o.control.as_ref() == Some(control))
        else {
            return;
        };
        match event {
            power::Event::Mode {
                mode: WEnum::Value(mode),
            } => {
                if output.level.current != Some(mode) {
                    output.level.report(mode);
                    eprintln!("display power output={} {mode:?}", output.name);
                }
            }
            _ => {
                // A failed control is inert. Don't spin rebinding it.
                control.destroy();
                output.control = None;
                output.level.current = None;
                state.failed = true;
                state.topology_changed = true;
            }
        }
    }
}

struct Session {
    socket: UnixStream,
    queue: wayland_client::EventQueue<Outputs>,
    outputs: Outputs,
    timer: Monitor,
}

impl Session {
    async fn connect(display: &Path) -> io::Result<Self> {
        let socket = UnixStream::connect(display).await?;
        let stream = socket.as_fd().try_clone_to_owned()?.into();
        let connection = Connection::from_socket(stream).map_err(io::Error::other)?;
        let queue = connection.new_event_queue();
        connection.display().get_registry(&queue.handle(), ());
        let mut timer = Monitor::connect(display, None).await?;
        timer.arm();
        Ok(Self {
            socket,
            queue,
            outputs: Outputs::default(),
            timer,
        })
    }

    async fn finish(&mut self) -> io::Result<()> {
        self.outputs.wake();
        while self.outputs.sleeping() {
            idle::dispatch(&self.socket, &mut self.queue, &mut self.outputs).await?;
        }
        Ok(())
    }

    async fn observe(
        &mut self,
        status: &Path,
        mut settings: watch::Receiver<Preferences>,
        mut source: watch::Receiver<Option<bool>>,
        active: &mut watch::Receiver<bool>,
        mut done: watch::Receiver<()>,
    ) -> io::Result<()> {
        let mut previous = None;
        let mut reported = None;
        let mut idle = false;
        let mut acquiring = false;
        let outputs = &mut self.outputs;
        loop {
            let foreground = *active.borrow_and_update();
            let battery = *source.borrow_and_update();
            let off = settings.borrow_and_update().power.off;
            let delay = battery
                .filter(|_| foreground && outputs.supported())
                .and_then(|b| off.delay(b));
            if delay.is_none() {
                outputs.failed = false;
            }
            if std::mem::take(&mut outputs.topology_changed) || delay != previous {
                // A newly connected display should be usable immediately.
                idle = false;
                self.timer.set_timeout(None);
                self.timer.set_timeout(delay);
                previous = delay;
            }
            if !idle {
                acquiring = false;
                if foreground {
                    outputs.wake();
                }
                outputs.release_unused();
            } else if acquiring && outputs.ready() {
                // Wait for every initial mode. A failed or busy output must
                // not leave part of the desktop unexpectedly powered down.
                acquiring = false;
                outputs.blank();
                outputs.release_unused();
            }
            let next = match battery {
                None => PowerState::Unavailable,
                _ if !outputs.supported() => PowerState::Unavailable,
                _ if outputs.failed => PowerState::Failed,
                Some(true) => PowerState::Battery,
                Some(false) => PowerState::Plugged,
            };
            if reported != Some(next) {
                publish(status, next).await;
                reported = Some(next);
            }
            tokio::select! {
                biased;
                _ = done.changed() => return Ok(()),
                change = active.changed() => if change.is_err() { return Ok(()); },
                change = source.changed() => if change.is_err() { return Ok(()); },
                change = settings.changed() => if change.is_err() { return Ok(()); },
                event = self.timer.transition() => {
                    idle = event? && delay.is_some() && !outputs.sleeping();
                    if idle {
                        // River allows only one controller per output. Never
                        // hold an exclusive handle while the user is active.
                        acquiring = true;
                        outputs.failed = false;
                        outputs.bind(&self.queue.handle());
                    }
                }
                result = idle::dispatch(&self.socket, &mut self.queue, outputs) => result?,
                _ = sleep(Duration::from_secs(2)), if foreground && !idle && outputs.sleeping() => {
                    outputs.bind(&self.queue.handle());
                }
            }
        }
    }
}

pub async fn run(
    display: &Path,
    settings: watch::Receiver<Preferences>,
    source: watch::Receiver<Option<bool>>,
    mut active: watch::Receiver<bool>,
    done: watch::Receiver<()>,
) {
    let status = display.parent().unwrap().join(PowerState::OFF_FILE);
    let result = match Session::connect(display).await {
        Ok(mut session) => {
            let result = session
                .observe(&status, settings, source, &mut active, done)
                .await;
            if *active.borrow()
                && !matches!(
                    timeout(Duration::from_secs(1), session.finish()).await,
                    Ok(Ok(()))
                )
            {
                eprintln!("could not confirm display wake before exit");
            }
            result
        }
        Err(error) => Err(error),
    };
    if let Err(error) = result {
        eprintln!("screen off unavailable: {error}");
        publish(&status, PowerState::Unavailable).await;
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_protocol_or_outputs_never_arm_screen_off() {
        // Inert handles let us exercise the registry states independently
        // without needing a compositor which omits the optional global.
        let (socket, _peer) = std::os::unix::net::UnixStream::pair().unwrap();
        let connection = Connection::from_socket(socket).unwrap();
        let inert = || connection.backend().downgrade();
        let mut outputs = Outputs::default();
        assert!(!outputs.supported());
        outputs.manager = Some((1, Manager::inert(inert())));
        assert!(!outputs.supported());
        let manager = outputs.manager.take();
        outputs.outputs.push(Output {
            name: 2,
            output: WlOutput::inert(inert()),
            control: None,
            level: Level::default(),
        });
        assert!(!outputs.supported());
        outputs.manager = manager;
        assert!(outputs.supported());
        assert!(!outputs.ready());
        outputs.outputs[0].control = Some(Control::inert(inert()));
        assert!(!outputs.ready());
        outputs.outputs[0].level.report(Mode::On);
        assert!(outputs.ready());
        outputs.outputs[0].control = None;
        outputs.blank();
        assert!(!outputs.sleeping());
    }

    #[test]
    fn only_wake_displays_we_turned_off_even_before_confirmation() {
        let mut level = Level::default();
        assert!(!level.begin());
        level.report(Mode::Off);
        assert!(!level.begin());
        level.report(Mode::On);
        assert!(level.begin());
        assert!(level.ours);
        level.report(Mode::Off);
        assert!(level.ours);
        level.report(Mode::On);
        assert!(!level.ours);
    }
}
