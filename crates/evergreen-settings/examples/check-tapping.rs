// SPDX-License-Identifier: GPL-3.0-or-later
//! Run in a disposable River login. By default only report capability and state.
use evergreen_settings::touchpad::{self, Status};
use std::time::Duration;
use tokio::sync::watch;

async fn wait(rx: &mut watch::Receiver<Status>, want: impl Fn(Status) -> bool) -> Status {
    let observed = tokio::time::timeout(Duration::from_secs(4), rx.wait_for(|s| want(*s)))
        .await
        .expect("timed out waiting for River")
        .expect("lost the display");
    println!("{:?}", *observed);
    *observed
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let (observer, mut rx) = watch::channel(Status::Checking);
    tokio::spawn(touchpad::run(None, observer));
    let initial = wait(&mut rx, |s| s != Status::Checking).await;
    if !std::env::args().skip(1).eq(["--test-console"]) {
        return;
    }
    // This mode assumes the disposable login starts with default settings.
    assert!(matches!(
        initial,
        Status::Ready {
            fingers: 2..,
            enabled: Some(false),
            right_click: true
        }
    ));
    let (tx, config) = watch::channel(None);
    let (status, mut feedback) = watch::channel(Status::Checking);
    tokio::spawn(touchpad::run(Some(config), status));
    wait(&mut feedback, |s| s == initial).await;
    tx.send(Some(true)).unwrap();
    let enabled = |s| {
        matches!(
            s,
            Status::Ready {
                fingers: 2..,
                enabled: Some(true),
                right_click: true
            }
        )
    };
    wait(&mut feedback, enabled).await;
    wait(&mut rx, enabled).await;
    tx.send(None).unwrap();
    wait(&mut feedback, |s| s == initial).await;
    wait(&mut rx, |s| s == initial).await;
}
