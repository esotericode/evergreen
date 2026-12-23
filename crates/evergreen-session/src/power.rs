// SPDX-License-Identifier: GPL-3.0-or-later
//! Sleep, restart and shutdown chosen in the menu. Ask login1 first, so a
//! refusal never costs the user their open windows. No request may prompt.
use crate::feedback::Stream;
use evergreen_state::{
    SessionAction, ask_to_close,
    feedback::{Feedback, Reason},
};
use std::{future::pending, io, os::unix::net::UnixDatagram, time::Duration};
use tokio::{sync::mpsc, time::timeout};
use zbus::Proxy;

const LIMIT: Duration = Duration::from_secs(2);
pub(crate) type Inhibitor = (String, String, String, String, u32, u32);

/// Delay locks (including our own) coordinate an action that is going ahead.
/// Honor even weak blockers owned by this same user.
pub(crate) fn blocks((what, _, _, mode, _, _): &Inhibitor, kinds: &[&str]) -> bool {
    mode != "delay" && what.split(':').any(|s| kinds.contains(&s))
}

// The capability check, the request and the lock that prevents it.
fn calls(action: SessionAction) -> Option<(&'static str, &'static str, &'static str)> {
    match action {
        SessionAction::Sleep => Some(("CanSuspend", "Suspend", "sleep")),
        SessionAction::Restart => Some(("CanReboot", "Reboot", "shutdown")),
        SessionAction::ShutDown => Some(("CanPowerOff", "PowerOff", "shutdown")),
        SessionAction::Lock | SessionAction::SignOut => None,
    }
}

fn verdict(capability: &str, blocked: bool) -> Result<(), Reason> {
    match capability {
        _ if blocked => Err(Reason::Blocked),
        "yes" => Ok(()),
        _ if capability.contains("inhibit") => Err(Reason::Blocked),
        // Another signed-in user is the usual cause.
        "challenge" | "no" => Err(Reason::Denied),
        _ => Err(Reason::Unavailable),
    }
}

async fn check(login: &Proxy<'_>, can: &str, kind: &str) -> zbus::Result<Result<(), Reason>> {
    let capability: String = login.call(can, &()).await?;
    // Look for blockers afterwards. One can start during that call.
    let locks: Vec<Inhibitor> = login.call("ListInhibitors", &()).await?;
    let blocked = locks.iter().any(|lock| blocks(lock, &[kind]));
    Ok(verdict(&capability, blocked))
}

async fn begin(
    login: Option<&Proxy<'_>>,
    control: &UnixDatagram,
    action: SessionAction,
) -> Result<(), Reason> {
    let (Some(login), Some((can, request, kind))) = (login, calls(action)) else {
        return Err(Reason::Unavailable);
    };
    timeout(LIMIT, check(login, can, kind))
        .await
        .map_err(|_| Reason::Unavailable)?
        .map_err(|_| Reason::Unavailable)??;
    if action.closes_windows() {
        return ask_to_close(control, action).map_err(|_| Reason::Unavailable);
    }
    // The sleep guard locks the screen on login1's own signal.
    match timeout(LIMIT, login.call::<_, _, ()>(request, &(false,))).await {
        Ok(Ok(())) => Ok(()),
        _ => Err(Reason::Unavailable),
    }
}

/// Runs beside one manager. Losing that manager also drops its request.
pub async fn serve(
    login: Option<Proxy<'static>>,
    mut requests: mpsc::Receiver<SessionAction>,
    control: &UnixDatagram,
    feedback: Stream,
) {
    while let Some(action) = requests.recv().await {
        eprintln!("menu requested {}", action.name());
        if let Err(reason) = begin(login.as_ref(), control, action).await {
            eprintln!("{} refused: {reason:?}", action.name());
            feedback.show(Feedback::Stopped(action, reason));
        }
    }
    pending().await
}

/// Every window has closed and the session's own processes have stopped.
pub async fn finish(login: Option<&Proxy<'_>>, action: SessionAction) -> io::Result<()> {
    if !matches!(action, SessionAction::Restart | SessionAction::ShutDown) {
        return Ok(());
    }
    let (Some(login), Some((_, request, _))) = (login, calls(action)) else {
        return Err(io::Error::other("no login service for this request"));
    };
    eprintln!("requesting {}", action.name());
    let failed = |e: String| io::Error::other(format!("{} request failed: {e}", action.name()));
    timeout(LIMIT, login.call::<_, _, ()>(request, &(false,)))
        .await
        .map_err(|e| failed(e.to_string()))?
        .map_err(|e| failed(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plain_yes_without_a_blocker_goes_ahead() {
        assert_eq!(verdict("yes", false), Ok(()));
        assert_eq!(verdict("yes", true), Err(Reason::Blocked));
        assert_eq!(verdict("challenge", true), Err(Reason::Blocked));
        for blocked in [
            "inhibited",
            "inhibitor-blocked",
            "challenge-inhibitor-blocked",
        ] {
            assert_eq!(verdict(blocked, false), Err(Reason::Blocked));
        }
        // Never answer an authentication challenge on the user's behalf.
        assert_eq!(verdict("challenge", false), Err(Reason::Denied));
        assert_eq!(verdict("no", false), Err(Reason::Denied));
        assert_eq!(verdict("na", false), Err(Reason::Unavailable));
        assert_eq!(verdict("", false), Err(Reason::Unavailable));
    }

    #[test]
    fn blockers_match_the_action_and_ignore_preparation_delays() {
        let lock = |what: &str, mode: &str| -> Inhibitor {
            (what.into(), "Test".into(), "Busy".into(), mode.into(), 1, 1)
        };
        assert!(blocks(&lock("shutdown:sleep", "block"), &["shutdown"]));
        assert!(blocks(&lock("sleep", "block-weak"), &["sleep"]));
        assert!(!blocks(&lock("sleep", "block"), &["shutdown"]));
        assert!(!blocks(&lock("shutdown", "delay"), &["shutdown"]));
        // A video holds only an idle lock. An explicit choice wins over it.
        assert!(!blocks(&lock("idle", "block"), &["sleep"]));
        assert!(!blocks(&lock("handle-power-key", "block"), &["shutdown"]));
    }
}
