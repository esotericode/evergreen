// SPDX-License-Identifier: GPL-3.0-or-later
//! Request suspend once per idle period. The existing sleep guard handles
//! PrepareForSleep for every caller, including this one.
use crate::sleep::IdleGate;
use crate::{dimming::publish, idle::Monitor, preferences::Preferences, seat, sleep};
use evergreen_settings::PowerState;
use std::{io, path::Path, time::Duration};
use tokio::{sync::watch::Receiver, time::timeout};
use zbus::Proxy;

const LIMIT: Duration = Duration::from_secs(2);
type Inhibitor = (String, String, String, String, u32, u32);

pub struct Controller {
    login: Proxy<'static>,
    session: Proxy<'static>,
    active: Receiver<bool>,
    gate: Receiver<IdleGate>,
}

enum Decision {
    Allow,
    Postpone,
    Decline,
}

fn blocks(what: &str, mode: &str) -> bool {
    // Delay locks (including our own) coordinate a sleep that is going
    // ahead. Honor even weak blockers owned by this same user.
    mode != "delay" && what.split(':').any(|s| matches!(s, "idle" | "sleep"))
}

async fn check(login: &Proxy<'_>, session: &Proxy<'_>) -> zbus::Result<Decision> {
    let capability: String = login.call("CanSuspend", &()).await?;
    // Capability checks can take time. Check blockers afterwards so a
    // presentation or backup started during that call still wins.
    let locks: Vec<Inhibitor> = login.call("ListInhibitors", &()).await?;
    if locks
        .iter()
        .any(|(what, _, _, mode, _, _)| blocks(what, mode))
    {
        return Ok(Decision::Postpone);
    }
    if capability != "yes"
        || login.get_property::<bool>("PreparingForSleep").await?
        || !session.get_property::<bool>("Active").await?
    {
        return Ok(Decision::Decline);
    }
    Ok(Decision::Allow)
}

impl Controller {
    pub fn new(guard: &sleep::Guard, seat: &seat::Watch) -> Self {
        Self {
            login: guard.login.clone(),
            session: seat.session.clone(),
            active: seat.active.subscribe(),
            gate: guard.idle_gate.subscribe(),
        }
    }

    pub async fn run(
        mut self,
        display: &Path,
        settings: Receiver<Preferences>,
        source: Receiver<Option<bool>>,
        done: Receiver<()>,
    ) {
        let status = display.parent().unwrap().join(PowerState::SLEEP_FILE);
        if let Err(e) = self.observe(display, &status, settings, source, done).await {
            eprintln!("automatic sleep unavailable: {e}");
            publish(&status, PowerState::Unavailable).await;
        }
    }

    async fn observe(
        &mut self,
        display: &Path,
        status: &Path,
        mut settings: Receiver<Preferences>,
        mut source: Receiver<Option<bool>>,
        mut done: Receiver<()>,
    ) -> io::Result<()> {
        let mut timer = Monitor::connect(display, None).await?;
        timer.arm();
        let mut previous = None;
        let mut watching = None;
        let mut last_status = None;
        let mut outcome = None;
        let mut checking = None;
        let mut spent = false;
        let mut gate = *self.gate.borrow_and_update();
        loop {
            let active = *self.active.borrow_and_update();
            let battery = *source.borrow_and_update();
            let delays = settings.borrow_and_update().power.sleep;
            let profile = battery
                .filter(|_| active && gate != IdleGate::Paused)
                .and_then(|b| delays.delay(b).map(|ms| (b, ms)));
            if profile != previous {
                previous = profile;
                checking = None;
                outcome = None;
            }
            // Preserve a failed attempt across charger or seat changes.
            // An actual sleep has its own return path below.
            if spent && delays == Default::default() {
                timer.set_timeout(None);
                watching = None;
                spent = false;
            }
            if !spent && watching != profile {
                watching = profile;
                timer.set_timeout(None);
                if let Some((_, ms)) = profile {
                    // Only the isolated mock service runs on a short clock.
                    let ms = if self.login.destination().as_str() == "org.evergreen.TestLogin1" {
                        ms / 30
                    } else {
                        ms
                    };
                    timer.set_timeout(Some(ms));
                    eprintln!("automatic sleep timer {ms} ms");
                } else {
                    eprintln!("automatic sleep timer disabled");
                }
            }
            let state = outcome.unwrap_or(match battery {
                Some(true) => PowerState::Battery,
                Some(false) => PowerState::Plugged,
                None => PowerState::Unavailable,
            });
            if last_status != Some(state) {
                publish(status, state).await;
                last_status = Some(state);
            }
            // Never hold the supervisor up while checking policy. Activity
            // or a disabled profile can cancel a slow check up to dispatch.
            tokio::select! {
                biased;
                _ = done.changed() => return Ok(()),
                result = self.gate.changed() => {
                    if result.is_err() { return Ok(()); }
                    gate = *self.gate.borrow_and_update();
                    checking = None;
                    watching = None;
                    timer.set_timeout(None);
                    spent = gate == IdleGate::AwaitInput && delays != Default::default();
                    if spent {
                        // With no locker, discard activity from sleep preparation
                        // and device initialization. Require a quiet second and
                        // subsequent input before starting a full idle interval.
                        timer.set_timeout(Some(1000));
                    }
                }
                result = self.active.changed() => {
                    if result.is_err() { return Ok(()); }
                    // A rapid round trip may leave the latest value unchanged.
                    checking = None;
                    if !spent {
                        timer.set_timeout(None);
                        watching = None;
                    }
                }
                result = source.changed() => if result.is_err() { return Ok(()); },
                result = settings.changed() => if result.is_err() { return Ok(()); },
                event = timer.transition() => {
                    if !event? {
                        checking = None;
                        spent = false;
                        // A failed attempt must still be visible when the
                        // user comes back and opens Power.
                        if outcome == Some(PowerState::Blocked) { outcome = None; }
                    } else if !spent && profile.is_some() {
                        checking = Some(Box::pin(timeout(LIMIT, check(&self.login, &self.session))));
                    }
                }
                result = async { checking.as_mut().unwrap().await }, if checking.is_some() => {
                    checking = None;
                    match result {
                        Ok(Ok(Decision::Postpone)) => {
                            // Give the user a fresh full interval before checking
                            // again after a blocker goes away.
                            eprintln!("automatic sleep postponed by inhibitor");
                            outcome = Some(PowerState::Blocked);
                            timer.pause();
                            timer.arm();
                        }
                        Ok(Ok(Decision::Allow)) => {
                            outcome = None;
                            spent = true;
                            eprintln!("requesting automatic sleep");
                            let call = self.login.call::<_, _, ()>("Suspend", &(false,));
                            if !matches!(timeout(LIMIT, call).await, Ok(Ok(()))) {
                                eprintln!("automatic sleep request failed");
                                outcome = Some(PowerState::Failed);
                            }
                        }
                        _ => {
                            eprintln!("automatic sleep not permitted or unavailable");
                            spent = true;
                            outcome = Some(PowerState::Failed);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respect_system_idle_and_sleep_blocks_but_allow_preparation_delays() {
        assert!(blocks("idle", "block"));
        assert!(blocks("shutdown:sleep", "block-weak"));
        assert!(blocks("idle:handle-lid-switch", "block"));
        assert!(!blocks("sleep", "delay"));
        assert!(!blocks("handle-suspend-key:shutdown", "block"));
    }
}
