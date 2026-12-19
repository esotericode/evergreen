// SPDX-License-Identifier: GPL-3.0-or-later
//! A deliberately slow panel peer connected only to a disposable manager.
use super::{keep_keyboard, open_client, press, support::with_manager};
use evergreen_state::{self as wire, Activate, Event, View};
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

    async fn request(&mut self, command: Activate, accepted: bool) {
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
            || !self.view.state.can_activate
        {
            assert!(self.next().await.is_none());
        }
    }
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
                peer.expect(2, 1).await;
                let windows = &peer.view.state.windows;
                assert!(windows[0].title == windows[1].title);
                let second = windows[1].handle;
                assert_ne!(first, second);
                assert_eq!(windows[0].rect, [320, 120, 640, 480]);
                peer.request(old, false).await;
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
                        Activate {
                            generation: peer.view.generation,
                            ..live
                        },
                        false,
                    )
                    .await;
                fresh.request(fresh.view.action(first), false).await;
                fresh.request(live, true).await;
                press(session, "r");
                session.expect("second", "utf8: 'r'");
                assert!(!session.read("second").contains("xdg_toplevel] close"));
            })
            .await
            .expect("private panel traffic stalled");
        });
    });
}
