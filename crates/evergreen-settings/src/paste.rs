// SPDX-License-Identifier: GPL-3.0-or-later
//! Reads copied or marked text for the fields of the desktop. The application
//! that copied it hands it over and can be slow, or not answer at all.
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use std::{
    error::Error,
    io::{self, PipeReader, Read},
    os::fd::AsFd,
    time::Instant,
};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, delegate_noop, event_created_child,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_registry::{self, WlRegistry},
        wl_seat::WlSeat,
    },
};
use wayland_protocols::ext::data_control::v1::client::{
    ext_data_control_device_v1::{self as device, ExtDataControlDeviceV1 as Device},
    ext_data_control_manager_v1::ExtDataControlManagerV1 as Manager,
    ext_data_control_offer_v1::{self as offer, ExtDataControlOfferV1 as Offer},
};

/// In the order of preference.
const KINDS: [&str; 5] = [
    "text/plain;charset=utf-8",
    "utf8_string",
    "text/plain",
    "text",
    "string",
];
/// Every field has one line. A document pasted by mistake would only slow
/// down the drawing.
const LONGEST: usize = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Copied,
    /// For the middle button.
    Marked,
}

/// Waits for the application, so call it on a thread of its own.
pub fn read(kind: Kind, until: Instant) -> Option<String> {
    let text = fetch(kind, until)
        .inspect_err(|error| eprintln!("evergreen: reading the clipboard: {error}"))
        .ok()??;
    let line = one_line(&String::from_utf8_lossy(&text));
    (!line.is_empty()).then_some(line)
}

fn one_line(text: &str) -> String {
    // A line copied in a terminal ends with a break that nobody sees.
    text.trim_end_matches(['\r', '\n'])
        .replace("\r\n", " ")
        .chars()
        .map(|c| {
            if matches!(c, '\n' | '\r' | '\t') {
                ' '
            } else {
                c
            }
        })
        .filter(|c| !c.is_control())
        .take(LONGEST)
        .collect()
}

#[derive(Default)]
struct State {
    /// The formats of each offer, in the order of the announcements.
    offers: Vec<(Offer, Vec<String>)>,
    copied: Option<Offer>,
    marked: Option<Offer>,
}

fn fetch(kind: Kind, until: Instant) -> Result<Option<Vec<u8>>, Box<dyn Error>> {
    let conn = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<State>(&conn)?;
    let qh = queue.handle();
    let manager: Manager = globals.bind(&qh, 1..=1, ())?;
    let seat: WlSeat = globals.bind(&qh, 1..=1, ())?;
    let _device = manager.get_data_device(&seat, &qh, ());
    let mut state = State::default();
    queue.roundtrip(&mut state)?;
    let chosen = match kind {
        Kind::Copied => state.copied,
        Kind::Marked => state.marked,
    };
    let Some((offer, kinds)) = state
        .offers
        .iter()
        .find(|(offer, _)| Some(offer) == chosen.as_ref())
    else {
        return Ok(None);
    };
    let known = |known: &&str| kinds.iter().find(|kind| kind.eq_ignore_ascii_case(known));
    let Some(kind) = KINDS.iter().find_map(known) else {
        return Ok(None);
    };
    let (reader, writer) = io::pipe()?;
    offer.receive(kind.clone(), writer.as_fd());
    conn.flush()?;
    // The pipe can only end once our own writing end is gone.
    drop(writer);
    Ok(receive(reader, until)?)
}

/// The beginning is enough. Nothing at all if the application does not finish.
fn receive(mut pipe: PipeReader, until: Instant) -> io::Result<Option<Vec<u8>>> {
    let mut text = Vec::new();
    let mut chunk = [0; 4096];
    // A character has up to four bytes.
    while text.len() < LONGEST * 4 {
        let left = until.saturating_duration_since(Instant::now());
        let left = Timespec::try_from(left).map_err(io::Error::other)?;
        match poll(&mut [PollFd::new(&pipe, PollFlags::IN)], Some(&left)) {
            Ok(0) => return Ok(None),
            Err(rustix::io::Errno::INTR) => continue,
            result => result?,
        };
        match pipe.read(&mut chunk)? {
            0 => break,
            size => text.extend_from_slice(&chunk[..size]),
        }
    }
    Ok(Some(text))
}

impl Dispatch<Device, ()> for State {
    fn event(
        state: &mut Self,
        _: &Device,
        event: device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            device::Event::DataOffer { id } => state.offers.push((id, Vec::new())),
            device::Event::Selection { id } => state.copied = id,
            device::Event::PrimarySelection { id } => state.marked = id,
            _ => (),
        }
    }

    event_created_child!(State, Device, [
        device::EVT_DATA_OFFER_OPCODE => (Offer, ()),
    ]);
}

impl Dispatch<Offer, ()> for State {
    fn event(
        state: &mut Self,
        offer: &Offer,
        event: offer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let announced = |(known, _): &&mut (Offer, _)| known.id() == offer.id();
        if let offer::Event::Offer { mime_type } = event
            && let Some((_, kinds)) = state.offers.iter_mut().find(announced)
        {
            kinds.push(mime_type);
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(State: ignore WlSeat);
delegate_noop!(State: Manager);

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Write, time::Duration};

    #[test]
    fn one_line_of_any_text() {
        assert_eq!(one_line("cargo build\n"), "cargo build");
        assert_eq!(one_line("Größe\r\n한글\tx\u{7}\r\n"), "Größe 한글 x");
        assert_eq!(one_line(" kept "), " kept ");
        assert_eq!(one_line(&"ä".repeat(LONGEST * 2)), "ä".repeat(LONGEST));
        assert_eq!(one_line("\n"), "");
    }

    #[test]
    fn a_silent_application_gives_nothing_in_time() {
        let (reader, mut writer) = io::pipe().unwrap();
        writer.write_all(b"half").unwrap();
        let start = Instant::now();
        let limit = Duration::from_millis(50);
        assert_eq!(receive(reader, start + limit).unwrap(), None);
        assert!(start.elapsed() >= limit && start.elapsed() < limit * 20);
    }

    #[test]
    fn reads_the_beginning_of_a_document() {
        let (reader, mut writer) = io::pipe().unwrap();
        // It gives up as soon as nobody reads the rest.
        let writing = std::thread::spawn(move || writer.write_all(&vec![b'a'; 5 << 20]).is_err());
        let until = Instant::now() + Duration::from_secs(5);
        assert!(receive(reader, until).unwrap().unwrap().len() >= LONGEST);
        assert!(writing.join().unwrap());
    }
}
