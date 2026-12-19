// SPDX-License-Identifier: GPL-3.0-or-later
use super::Probe;
use std::{io::Write, os::fd::AsFd, time::Instant};
use wayland_client::{
    Connection, Dispatch, QueueHandle, WEnum, delegate_noop,
    protocol::{wl_keyboard, wl_seat, wl_shm, wl_surface},
};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

impl Probe {
    pub fn open(&mut self, qh: &QueueHandle<Self>) {
        let id = self.windows.len();
        let surface = self.compositor.create_surface(qh, ());
        let xdg = self.shell.get_xdg_surface(&surface, qh, id);
        let window = xdg.get_toplevel(qh, ());
        window.set_title(format!("Window {id}"));
        surface.commit();
        self.windows.push(surface);
    }
}

delegate_noop!(Probe: ignore wl_surface::WlSurface);
delegate_noop!(Probe: ignore xdg_toplevel::XdgToplevel);

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for Probe {
    fn event(
        _: &mut Self,
        shell: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            shell.pong(serial);
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, usize> for Probe {
    fn event(
        state: &mut Self,
        xdg: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        id: &usize,
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        let xdg_surface::Event::Configure { serial } = event else {
            return;
        };
        let surface = &state.windows[*id];
        xdg.ack_configure(serial);
        // Contents never change on focus. Reuse the original buffer and
        // commit the new state, keeping application repaint out of the path.
        if !state.mapped[*id] {
            let color = [[210, 120, 40, 255], [80, 140, 190, 255]][*id];
            let mut file = tempfile::tempfile().unwrap();
            file.write_all(&color.repeat(320 * 200)).unwrap();
            let pool = state.shm.create_pool(file.as_fd(), 320 * 200 * 4, qh, ());
            let buffer = pool.create_buffer(0, 320, 200, 320 * 4, wl_shm::Format::Xrgb8888, qh, ());
            surface.attach(Some(&buffer), 0, 0);
            surface.damage(0, 0, 320, 200);
            surface.commit();
            buffer.destroy();
            pool.destroy();
            state.mapped[*id] = true;
        } else {
            surface.commit();
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for Probe {
    fn event(
        state: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(caps),
        } = event
            && caps.contains(wl_seat::Capability::Keyboard)
            && state.keyboard.is_none()
        {
            state.keyboard = Some(seat.get_keyboard(qh, ()));
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for Probe {
    fn event(
        state: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Enter { surface, .. } => {
                let at = Instant::now();
                let id = state.windows.iter().position(|w| w == &surface).unwrap();
                state.focus = Some((id, at));
            }
            wl_keyboard::Event::Leave { .. } => state.focus = None,
            _ => {}
        }
    }
}
