// SPDX-License-Identifier: GPL-3.0-or-later
//! Offer the last screenshot for pasting. The panel has no window to own the
//! clipboard with, so this uses the protocol of clipboard managers. A thread
//! holds the picture until something else is copied.
use std::{error::Error, fs::File, io::Write, sync::Arc};
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop, event_created_child,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_registry::{self, WlRegistry},
        wl_seat::WlSeat,
    },
};
use wayland_protocols::ext::data_control::v1::client::{
    ext_data_control_device_v1::{self as device, ExtDataControlDeviceV1 as Device},
    ext_data_control_manager_v1::ExtDataControlManagerV1 as Manager,
    ext_data_control_offer_v1::ExtDataControlOfferV1 as Offer,
    ext_data_control_source_v1::{self as source, ExtDataControlSourceV1 as Source},
};

const PNG: &str = "image/png";

struct State {
    picture: Arc<[u8]>,
    replaced: bool,
}

impl Dispatch<Source, ()> for State {
    fn event(
        state: &mut Self,
        _: &Source,
        event: source::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            source::Event::Send { mime_type, fd } if mime_type == PNG => {
                let picture = state.picture.clone();
                // The reader decides how fast this goes, and may give up.
                std::thread::spawn(move || {
                    let _ = File::from(fd).write_all(&picture);
                });
            }
            source::Event::Cancelled => state.replaced = true,
            _ => (),
        }
    }
}

// This also announces what others copy. It is neither asked for nor read.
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
            device::Event::Selection { id: Some(offer) }
            | device::Event::PrimarySelection { id: Some(offer) } => offer.destroy(),
            device::Event::Finished => state.replaced = true,
            _ => (),
        }
    }

    event_created_child!(State, Device, [
        device::EVT_DATA_OFFER_OPCODE => (Offer, ()),
    ]);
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
delegate_noop!(State: ignore Offer);
delegate_noop!(State: Manager);

fn run(picture: Arc<[u8]>) -> Result<(), Box<dyn Error>> {
    let conn = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<State>(&conn)?;
    let qh = queue.handle();
    let manager: Manager = globals.bind(&qh, 1..=1, ())?;
    let seat: WlSeat = globals.bind(&qh, 1..=1, ())?;
    let device = manager.get_data_device(&seat, &qh, ());
    let source = manager.create_data_source(&qh, ());
    source.offer(PNG.into());
    device.set_selection(Some(&source));
    let mut state = State {
        picture,
        replaced: false,
    };
    while !state.replaced {
        queue.blocking_dispatch(&mut state)?;
    }
    Ok(())
}

pub fn offer(picture: Arc<[u8]>) {
    let started = std::thread::Builder::new()
        .name("clipboard".into())
        .spawn(|| {
            if let Err(error) = run(picture) {
                eprintln!("evergreen-panel: screenshot not copied: {error}");
            }
        });
    if let Err(error) = started {
        eprintln!("evergreen-panel: screenshot not copied: {error}");
    }
}
