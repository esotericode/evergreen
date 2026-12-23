// SPDX-License-Identifier: GPL-3.0-or-later
//! Share UPower and session lifetime between independent idle monitors.
//! This one changes backlight levels. screen_off owns output power.
use crate::{backlight::Backlight, brightness, idle::Monitor, preferences::Preferences, seat};
use evergreen_settings::PowerState;
use futures_util::StreamExt;
use std::{
    io,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::{
    sync::watch,
    task::JoinHandle,
    time::{sleep, timeout},
};
use zbus::{Connection, MessageStream, Proxy, proxy::CacheProperties};

const UPOWER: &str = "org.freedesktop.UPower";
const RETRY: Duration = Duration::from_secs(15);

pub struct Worker {
    pub keys: brightness::Keys,
    stop: watch::Sender<()>,
    task: JoinHandle<()>,
}

impl Worker {
    pub fn start(
        display: PathBuf,
        root: PathBuf,
        seat: &seat::Watch,
        guard: &crate::sleep::Guard,
        settings: watch::Receiver<Preferences>,
        feedback: crate::feedback::Stream,
    ) -> Self {
        let (stop, done) = watch::channel(());
        let login = seat.session.clone();
        let active = seat.active.subscribe();
        let (keys, controls) = brightness::channel(active.clone(), feedback);
        let automatic = crate::automatic_sleep::Controller::new(guard, seat);
        let task = tokio::spawn(async move {
            let runtime = display.parent().expect("display socket in private runtime");
            let status = runtime.join(PowerState::FILE);
            let mut display_control = Backlight::new(root, login.clone());
            let (tx, source) = watch::channel(None);
            let observing = tokio::spawn(observe_source(login.connection().clone(), tx));
            let suspend = automatic.run(&display, settings.clone(), source.clone(), done.clone());
            let off = crate::screen_off::run(
                &display,
                settings.clone(),
                source.clone(),
                active.clone(),
                done.clone(),
            );
            let dim = async {
                let result = run(
                    &display,
                    &mut display_control,
                    settings,
                    source,
                    &active,
                    controls,
                    done,
                )
                .await;
                if let Err(e) = result {
                    eprintln!("display dimming unavailable: {e}");
                    publish(&status, PowerState::Unavailable).await;
                }
                if *active.borrow()
                    && let Err(e) = display_control.restore().await
                {
                    eprintln!("could not restore brightness at exit: {e}");
                }
            };
            tokio::join!(off, dim, suspend);
            observing.abort();
        });
        Self { keys, stop, task }
    }

    pub async fn stop(self) {
        let _ = self.stop.send(());
        if timeout(Duration::from_secs(3), self.task).await.is_err() {
            eprintln!("timed out stopping display timers");
        }
    }
}

// Status is display-only, never a command channel. Publish by replacement so a
// reader cannot observe a partial value or redirect a write through a symlink.
pub(crate) async fn publish(path: &Path, state: PowerState) {
    let target = path.to_owned();
    let _ = tokio::task::spawn_blocking(move || -> io::Result<()> {
        use std::io::Write;
        let mut file = tempfile::NamedTempFile::new_in(target.parent().unwrap())?;
        file.write_all(state.token().as_bytes())?;
        file.persist(target)?;
        Ok(())
    })
    .await;
}

async fn observe_source(connection: Connection, output: watch::Sender<Option<bool>>) {
    loop {
        if let Err(e) = source_events(&connection, &output).await {
            eprintln!("display dimming power source unavailable: {e}");
        }
        output.send_replace(None);
        sleep(RETRY).await;
    }
}

async fn source_events(
    connection: &Connection,
    output: &watch::Sender<Option<bool>>,
) -> zbus::Result<()> {
    let mut changes = MessageStream::for_match_rule(
        "type='signal',sender='org.freedesktop.UPower',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',path='/org/freedesktop/UPower'",
        connection, None).await?;
    let mut owners = MessageStream::for_match_rule(
        "type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.freedesktop.UPower'",
        connection, None).await?;
    let proxy: Proxy<'_> = zbus::proxy::Builder::new(connection)
        .destination(UPOWER)
        .path("/org/freedesktop/UPower")
        .interface(UPOWER)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    loop {
        let on_battery = timeout(
            Duration::from_secs(2),
            proxy.get_property::<bool>("OnBattery"),
        )
        .await
        .ok()
        .and_then(Result::ok);
        output.send_if_modified(|old| {
            let changed = *old != on_battery;
            *old = on_battery;
            changed
        });
        tokio::select! {
            signal = changes.next() => signal.ok_or_else(|| zbus::Error::Failure("power monitor closed".into()))??,
            signal = owners.next() => signal.ok_or_else(|| zbus::Error::Failure("power service lost".into()))??,
            _ = sleep(RETRY), if on_battery.is_none() => continue,
        };
    }
}

async fn run(
    socket: &Path,
    light: &mut Backlight,
    mut settings: watch::Receiver<Preferences>,
    mut source: watch::Receiver<Option<bool>>,
    active: &watch::Receiver<bool>,
    mut controls: brightness::Controls,
    mut done: watch::Receiver<()>,
) -> io::Result<()> {
    let status = socket.parent().unwrap().join(PowerState::FILE);
    let mut active = active.clone();
    let mut timer = Monitor::connect(socket, None).await?;
    timer.arm();
    let mut available = light.available().await;
    let mut previous = None;
    let mut last_status = None;
    let mut dimmed = false;
    let mut failed = false;
    loop {
        let awake = *active.borrow_and_update();
        let battery = *source.borrow_and_update();
        let config = settings.borrow_and_update().power.dim;
        let delay = battery
            .filter(|_| awake && available)
            .and_then(|b| config.delay(b));
        if delay != previous {
            timer.set_timeout(delay);
            previous = delay;
            dimmed = false;
            failed = false;
            match delay {
                Some(ms) => eprintln!("display dim timer {ms} ms"),
                None => eprintln!("display dim timer disabled"),
            }
        }
        if awake
            && !dimmed
            && let Err(e) = light.restore().await
        {
            eprintln!("brightness restoration pending: {e}");
            failed = true;
        }
        let state = match battery {
            _ if failed => PowerState::Failed,
            _ if !available => PowerState::NoBacklight,
            None => PowerState::Unavailable,
            Some(true) => PowerState::Battery,
            Some(false) => PowerState::Plugged,
        };
        if Some(state) != last_status {
            publish(&status, state).await;
            last_status = Some(state);
        }
        tokio::select! {
            biased;
            _ = done.changed() => break,
            changed = active.changed() => if changed.is_err() { break; },
            changed = source.changed() => if changed.is_err() { break; },
            changed = settings.changed() => {
                if changed.is_err() { break; }
                if !available { available = light.available().await; }
            },
            Some((when, up)) = controls.steps.recv() => {
                // Keep slow writes serialized with dim/restore. Never apply
                // stale commands from a previous visit to this seat.
                if !awake || when.elapsed() > Duration::from_millis(350) {
                    continue;
                }
                match light.adjust(up).await {
                    Ok(level) => {
                        available = true;
                        failed = false;
                        dimmed = false;
                        controls.show(Some(level));
                    }
                    Err(error) => {
                        eprintln!("brightness adjustment failed: {error}");
                        available = light.available().await;
                        failed = available;
                        controls.show(None);
                    }
                }
            }
            idle = timer.transition() => {
                dimmed = idle? && delay.is_some();
                if dimmed {
                    match light.dim().await {
                        Ok(()) => failed = false,
                        Err(e) => {
                            eprintln!("could not dim display: {e}");
                            failed = true;
                            dimmed = false;
                        }
                    }
                }
            }
            _ = sleep(Duration::from_secs(2)), if awake && !dimmed && light.pending() => {
                failed = false;
            }
            _ = sleep(RETRY), if failed || !available => {
                available = light.available().await;
            }
        }
    }
    Ok(())
}
