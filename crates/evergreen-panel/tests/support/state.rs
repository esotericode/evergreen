// SPDX-License-Identifier: GPL-3.0-or-later
//! A deliberately slow panel peer connected only to a disposable manager.
use super::{keep_keyboard, open_client, press, support::with_manager};
use evergreen_state::{self as wire, Event, TaskAction, TaskRequest, View};
use std::{
    os::unix::net::{UnixDatagram, UnixStream},
    time::Duration,
};
use tokio::{io::AsyncWriteExt, net::UnixStream as Stream, time::timeout};

struct Peer {
    stream: Stream,
    view: View,
}

impl Peer {
    async fn connect(control: &UnixDatagram) -> Self {
        let (socket, other) = UnixStream::pair().unwrap();
        wire::attach(control, &other).unwrap();
        drop(other);
        socket.set_nonblocking(true).unwrap();
        let mut stream = Stream::from_std(socket).unwrap();
        wire::handshake(&mut stream).await.unwrap();
        let view = View::apply(None, wire::read(&mut stream).await.unwrap()).unwrap();
        Self { stream, view }
    }

    async fn next(&mut self) -> Option<(u64, bool)> {
        let event: Event = wire::read(&mut self.stream).await.unwrap();
        if let Event::Result { handle, accepted } = event {
            return Some((handle, accepted));
        }
        self.view = View::apply(Some(&self.view), event).unwrap();
        None
    }

    async fn request(&mut self, command: TaskRequest, accepted: bool) {
        wire::send(&mut self.stream, &command).await.unwrap();
        loop {
            if let Some(response) = self.next().await {
                assert_eq!(response, (command.handle, accepted));
                return;
            }
        }
    }

    async fn expect(&mut self, count: usize, focus: usize) {
        while self.view.state.windows.len() != count
            || !self.view.state.windows[focus].focused
            || self.view.state.access != wire::TaskAccess::Available
        {
            assert!(self.next().await.is_none());
        }
    }
}

#[test]
#[ignore = "requires private River, wev and wtype"]
fn activation_survives_title_changes_but_not_focus_changes() {
    let (control, manager) = UnixDatagram::pair().unwrap();
    with_manager(1, Some(manager), |session| {
        let _keyboard = keep_keyboard(session);
        let _first = open_client(session, "first");
        session.expect("first", "activated");
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            timeout(
                Duration::from_secs(10),
                super::frames::with_title_client(session, async |client| {
                    let mut peer = Peer::connect(&control).await;
                    peer.expect(2, 0).await;
                    peer.request(peer.view.action(peer.view.state.windows[1].handle), true)
                        .await;
                    peer.expect(2, 1).await;
                    let first = peer.view.action(peer.view.state.windows[0].handle);
                    let second = peer.view.action(peer.view.state.windows[1].handle);
                    let same_title = peer.view.state.windows[0].title.clone();
                    for title in [same_title.as_ref(), "Renamed while the click was in flight"] {
                        client.set_title(title.into());
                        while peer.view.state.windows[1].title.as_ref() != title {
                            assert!(peer.next().await.is_none());
                        }
                        let windows = &peer.view.state.windows;
                        assert_eq!(windows[0].handle, first.handle);
                        assert_eq!(windows[1].handle, second.handle);
                        assert!(windows[0].title == same_title && windows[1].focused);
                    }
                    assert!(peer.view.state.revision > first.revision);
                    peer.request(
                        TaskRequest {
                            revision: u64::MAX,
                            ..first
                        },
                        false,
                    )
                    .await;
                    peer.request(first, true).await;
                    peer.expect(2, 0).await;
                    peer.request(second, false).await;
                    press(session, "x");
                    session.expect("first", "utf8: 'x'");
                }),
            )
            .await
            .expect("title change or activation stalled");
        });
    });
}

#[test]
#[ignore = "requires private River, wev and wtype"]
fn rejects_stale_actions_and_replaces_a_blocked_peer() {
    let (control, manager) = UnixDatagram::pair().unwrap();
    with_manager(1, Some(manager), |session| {
        let _keyboard = keep_keyboard(session);
        let _first = open_client(session, "first");
        session.expect("first", "activated");
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            timeout(Duration::from_secs(15), async {
                let mut peer = Peer::connect(&control).await;
                peer.expect(1, 0).await;
                let first = peer.view.state.windows[0].handle;
                let old = peer.view.action(first);
                let _second = open_client(session, "second");
                peer.expect(2, 0).await;
                peer.request(peer.view.action(peer.view.state.windows[1].handle), true)
                    .await;
                peer.expect(2, 1).await;
                let windows = &peer.view.state.windows;
                assert!(windows[0].title == windows[1].title);
                let second = windows[1].handle;
                assert_ne!(first, second);
                assert_eq!(windows[0].rect, [320, 120, 640, 480]);
                peer.request(old, false).await;
                peer.request(old.with_action(TaskAction::MoveTo(second)), false)
                    .await;
                peer.request(old.with_action(TaskAction::Close), false)
                    .await;
                press(session, "x");
                session.expect("second", "utf8: 'x'");
                peer.request(peer.view.action(first), true).await;
                peer.expect(2, 0).await;
                press(session, "z");
                session.expect("first", "utf8: 'z'");

                // Fill the reply socket without reading. Stale generations
                // require no River request. A blocked writer must not impede
                // normal Alt+F4 or prevent the supervisor replacing this peer.
                let mut bogus = peer.view.action(second);
                bogus.generation = 0;
                let mut frame = Vec::new();
                wire::send(&mut frame, &bogus).await.unwrap();
                let mut sent = 0;
                // Wait for sustained backpressure, rather than stopping on
                // the first temporary WouldBlock while the reader catches up.
                let burst = async {
                    while sent < 50000 {
                        peer.stream.write_all(&frame).await.unwrap();
                        sent += 1;
                    }
                };
                assert!(timeout(Duration::from_millis(500), burst).await.is_err());
                assert!(sent > 20, "too few writes: {sent}");
                session.run(
                    "wtype",
                    &["-s", "150", "-M", "alt", "-k", "F4", "-m", "alt"],
                );
                session.expect("first", "xdg_toplevel] close");
                press(session, "q");
                session.expect("second", "utf8: 'q'");

                let mut fresh = Peer::connect(&control).await;
                fresh.expect(1, 0).await;
                assert_ne!(fresh.view.generation, peer.view.generation);
                assert_eq!(fresh.view.state.windows[0].handle, second);
                let live = fresh.view.action(second);
                fresh
                    .request(
                        TaskRequest {
                            generation: peer.view.generation,
                            ..live
                        },
                        false,
                    )
                    .await;
                fresh.request(fresh.view.action(first), false).await;
                fresh
                    .request(
                        fresh
                            .view
                            .action(second)
                            .with_action(TaskAction::MoveTo(first)),
                        false,
                    )
                    .await;
                fresh.request(live, true).await;
                while !fresh.view.state.windows[0].minimized {
                    assert!(fresh.next().await.is_none());
                }
                assert!(!fresh.view.state.windows[0].focused);
                // A delayed second press cannot undo a just-rendered minimize.
                fresh.request(live, false).await;
                fresh.request(fresh.view.action(second), true).await;
                fresh.expect(1, 0).await;
                press(session, "r");
                session.expect("second", "utf8: 'r'");
                assert!(!session.read("second").contains("xdg_toplevel] close"));

                // Reopen an identically named window. A command carrying
                // the retired handle must fail even at the latest revision.
                let _third = open_client(session, "third");
                fresh.expect(2, 0).await;
                fresh
                    .request(fresh.view.action(fresh.view.state.windows[1].handle), true)
                    .await;
                fresh.expect(2, 1).await;
                let windows = &fresh.view.state.windows;
                assert_eq!(windows[0].handle, second);
                assert!(windows[0].title == windows[1].title);
                assert!(windows[0].app_id == windows[1].app_id);
                assert_ne!(windows[1].handle, first);
                fresh.request(fresh.view.action(first), false).await;
                fresh
                    .request(
                        fresh
                            .view
                            .action(second)
                            .with_action(TaskAction::MoveTo(first)),
                        false,
                    )
                    .await;
                fresh
                    .request(old.with_action(TaskAction::Close), false)
                    .await;
                fresh
                    .request(
                        fresh.view.action(first).with_action(TaskAction::Close),
                        false,
                    )
                    .await;
                press(session, "t");
                session.expect("third", "utf8: 't'");
                fresh.request(fresh.view.action(second), true).await;
                press(session, "s");
                session.expect("second", "utf8: 's'");
                let third = fresh.view.state.windows[1].handle;
                fresh.expect(2, 0).await;
                fresh
                    .request(
                        fresh.view.action(third).with_action(TaskAction::Close),
                        true,
                    )
                    .await;
                session.expect("third", "xdg_toplevel] close");
                fresh.expect(1, 0).await;
            })
            .await
            .expect("private panel traffic stalled");
        });
    });
}

// Exercise manager replacement independently of the launcher. Delete the
// focused window while disconnected so its old handle aliases the survivor.
#[test]
#[ignore = "requires private River, wev and wtype"]
fn manager_replacement_rejects_a_reused_handle_and_clears_missing_focus() {
    use super::{Mouse, begin_drag, support::with_server};
    use std::os::fd::OwnedFd;
    use wire::layout::{Layout, MAX_SIZE};

    with_server(1, |session, manager| {
        let start = |saved: Option<&[u8]>| {
            let (control, endpoint) = UnixDatagram::pair().unwrap();
            let mut command = session.cmd(manager);
            command
                .args(["--panel-state", "--trace"])
                .stdin(OwnedFd::from(endpoint));
            if let Some(packet) = saved {
                control.send(packet).unwrap();
                command.arg("--restore");
            } else {
                command.arg("--checkpoint");
            }
            let wm = session.start(&mut command, "wm");
            session.area(1280, 720);
            (wm, control)
        };
        let (wm, control) = start(None);
        let _keyboard = keep_keyboard(session);
        let first = open_client(session, "first");
        session.expect("first", "activated");
        let _second = open_client(session, "second");
        super::select_client(session, "second");
        let mut mouse = Mouse::new(&session.socket);
        mouse.move_to(640, 338);
        session.expect("second", "wl_pointer] enter:");
        begin_drag(session, &mut mouse, "second", 0x110);
        mouse.drag_by(180, 0);
        session.expect("wm", " 500 120 640 480");
        mouse.button(0x110, false);
        session.expect("wm", "drag commit");
        mouse.move_to(1030, 500);
        begin_drag(session, &mut mouse, "second", 0x111);
        mouse.drag_by(-60, -30);
        session.expect("wm", " 500 120 580 450");
        let mark = session.read("wm").len();
        mouse.button(0x111, false);
        session.expect_after("wm", mark, "drag commit");

        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            timeout(Duration::from_secs(15), async {
                let mut old = Peer::connect(&control).await;
                old.expect(2, 1).await;
                let first_handle = old.view.state.windows[0].handle;
                old.request(old.view.action(first_handle), true).await;
                old.expect(2, 0).await;
                let stale = old.view.action(first_handle);
                control.set_nonblocking(true).unwrap();
                let control = tokio::net::UnixDatagram::from_std(control).unwrap();
                let mut packet = vec![0; MAX_SIZE + 1];
                loop {
                    let len = control.recv(&mut packet).await.unwrap();
                    if &packet[..len] == wire::layout::INVALIDATED {
                        continue;
                    }
                    let saved = Layout::decode(&packet[..len]).unwrap();
                    if saved.windows.len() == 2
                        && saved.recent.last().is_some_and(|id| {
                            saved
                                .windows
                                .iter()
                                .any(|(key, r, _)| key == id && r[0] == 320)
                        })
                        && saved
                            .windows
                            .iter()
                            .any(|(_, r, _)| *r == [500, 120, 580, 450])
                    {
                        packet.truncate(len);
                        break;
                    }
                }
                drop(wm);
                drop(first);
                // Round-trip the private server after closing the client.
                session.run("wlr-randr", &[]);
                let (_replacement, control) = start(Some(&packet));
                let mut new = Peer::connect(&control).await;
                while new.view.state.windows.is_empty()
                    || new.view.state.access != wire::TaskAccess::Available
                {
                    assert!(new.next().await.is_none());
                }
                let windows = &new.view.state.windows;
                assert_eq!(windows.len(), 1);
                let survivor = &windows[0];
                assert_eq!(survivor.handle, first_handle);
                assert_ne!(new.view.generation, stale.generation);
                assert!(!survivor.focused);
                assert_eq!(survivor.rect, [500, 120, 580, 450]);
                let current = new.view.action(survivor.handle);
                new.request(stale, false).await;
                new.request(
                    TaskRequest {
                        generation: stale.generation,
                        ..current.with_action(TaskAction::Close)
                    },
                    false,
                )
                .await;
                new.request(
                    TaskRequest {
                        generation: stale.generation,
                        ..current
                    },
                    false,
                )
                .await;
                press(session, "x");
                new.request(current, true).await;
                new.expect(1, 0).await;
                press(session, "z");
                session.expect("second", "utf8: 'z'");
                assert!(!session.read("second").contains("utf8: 'x'"));
                // Verify the recovered location through River's hit testing.
                let offset = session.read("second").len();
                mouse.move_to(400, 200);
                mouse.move_to(1050, 200);
                session.expect_after("second", offset, "wl_pointer] enter:");
            })
            .await
            .expect("manager replacement stalled");
        });
    });
}
