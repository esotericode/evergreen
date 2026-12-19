// SPDX-License-Identifier: GPL-3.0-or-later
//! Fixed launch positions, independent of the manager's list of windows.
mod icons;
use crate::{
    Message,
    applications::{Application, Catalog},
};
use iced::{
    Border, Center, Color, Element, Task, mouse,
    widget::{container, image, mouse_area, row, rule, text},
    window,
};
use std::{env, sync::Arc, time::Duration};

pub const PREFERENCE: &str = "EVERGREEN_QUICK_LAUNCH";
const COUNT: usize = 3;

#[derive(Debug, Clone)]
pub enum Pointer {
    Enter,
    Leave,
    Press(Option<Arc<Application>>),
    Release,
}

#[derive(Default)]
struct Slot {
    app: Option<Arc<Application>>,
    icon: Option<image::Handle>,
}

pub struct Shortcuts {
    ids: Option<String>,
    slots: [Slot; COUNT],
    hover: Option<usize>,
    pressed: Option<usize>,
    pending: Option<window::Id>,
    hint: Option<window::Id>,
}

impl Shortcuts {
    pub fn new() -> Self {
        Self {
            ids: env::var_os(PREFERENCE).map(|s| s.into_string().unwrap_or_default()),
            slots: Default::default(),
            hover: None,
            pressed: None,
            pending: None,
            hint: None,
        }
    }

    // An explicit list fixes each position to one desktop ID. Neither a
    // missing entry nor an empty position promotes a neighbour.
    fn targets(&self, catalog: &Catalog) -> [Option<Arc<Application>>; COUNT] {
        let find = |id: &str| catalog.apps.iter().find(|app| app.id == id).cloned();
        if let Some(ids) = &self.ids {
            let mut ids = ids.split(':');
            return std::array::from_fn(|_| ids.next().and_then(find));
        }
        [
            find("org.kde.dolphin.desktop"),
            find("firefox.desktop"),
            catalog.terminal.clone(),
        ]
    }

    pub fn refresh(&mut self, catalog: &Catalog) -> Task<Message> {
        let mut loads = Vec::new();
        for (index, app) in self.targets(catalog).into_iter().enumerate() {
            let slot = &mut self.slots[index];
            if slot.app == app {
                continue;
            }
            if self.pressed == Some(index) {
                self.pressed = None;
            }
            slot.app = app;
            slot.icon = None;
            if let Some(name) = slot.app.as_ref().and_then(|app| app.icon.clone()) {
                let source = name.clone();
                loads.push(Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || icons::load(&source))
                            .await
                            .ok()
                            .flatten()
                    },
                    move |icon| Message::QuickIcon(index, name.clone(), icon),
                ));
            }
        }
        Task::batch(loads)
    }

    pub fn loaded(&mut self, index: usize, name: &str, icon: Option<image::Handle>) {
        let slot = &mut self.slots[index];
        if slot.app.as_ref().and_then(|app| app.icon.as_deref()) == Some(name) {
            slot.icon = icon;
        }
    }

    pub fn target(&self, index: usize) -> Option<Arc<Application>> {
        self.slots.get(index)?.app.clone()
    }

    fn hide(&mut self) -> Task<Message> {
        self.pending = None;
        self.hint.take().map_or_else(Task::none, window::close)
    }

    pub fn cancel(&mut self) -> Task<Message> {
        self.pressed = None;
        self.hover = None;
        self.hide()
    }

    pub fn pointer(&mut self, index: usize, event: Pointer) -> (bool, Task<Message>) {
        match event {
            Pointer::Enter => {
                self.hover = Some(index);
                let close = self.hide();
                let token = window::Id::unique();
                self.pending = Some(token);
                return (
                    false,
                    Task::batch([
                        close,
                        Task::perform(
                            async { tokio::time::sleep(Duration::from_millis(600)).await },
                            move |_| Message::QuickHint(token),
                        ),
                    ]),
                );
            }
            Pointer::Leave => {
                if self.pressed == Some(index) {
                    self.pressed = None;
                }
                if self.hover == Some(index) {
                    self.hover = None;
                    return (false, self.hide());
                }
            }
            Pointer::Press(displayed) => {
                self.pressed = displayed
                    .filter(|app| Some(app) == self.target(index).as_ref())
                    .map(|_| index);
                return (false, self.hide());
            }
            Pointer::Release => return (self.pressed.take() == Some(index), self.hide()),
        }
        (false, Task::none())
    }

    // Iced's inline tooltip would cover adjacent task controls inside a
    // 44-pixel layer. Keep the hint above the bar and out of the input path.
    pub fn show_hint(&mut self, token: window::Id, output: u32, compact: bool) -> Task<Message> {
        use iced_exwlshell::reexport::{
            Anchor, KeyboardInteractivity, Layer, LayerSize, Margin, NewLayerShellSettings,
            OutputOption,
        };
        let Some(index) = self.hover else {
            return Task::none();
        };
        if self.pending != Some(token) {
            return Task::none();
        }
        self.pending = None;
        let (id, task) = Message::layershell_open(NewLayerShellSettings {
            size: LayerSize::px(300, 34),
            layer: Layer::Top,
            anchor: Anchor::Bottom | Anchor::Left,
            margin: Some(Margin {
                left: (if compact { 52 } else { 130 }) + index as i32 * 36,
                bottom: 6,
                ..Default::default()
            }),
            exclusive_zone: Some(0),
            keyboard_interactivity: KeyboardInteractivity::None,
            events_transparent: true,
            output_option: OutputOption::GlobalName(output),
            namespace: Some("evergreen-launch-hint".into()),
            ..Default::default()
        });
        self.hint = Some(id);
        task
    }

    pub fn hint(&self, id: window::Id) -> Option<Element<'_, Message>> {
        if self.hint != Some(id) {
            return None;
        }
        let index = self.hover?;
        let name = self.slots[index]
            .app
            .as_ref()
            .map_or("Unavailable", |app| app.name.as_str());
        let label = container(text(name).size(13).wrapping(text::Wrapping::None))
            .max_width(194)
            .clip(true);
        let keys = text(format!("Super+{}", index + 1))
            .size(12)
            .color(Color::from_rgb8(187, 197, 209));
        Some(
            container(row![label, keys].spacing(14).align_y(Center))
                .center_y(34)
                .padding([0, 10])
                .style(|_| {
                    container::Style {
                        border: Border::default()
                            .rounded(5)
                            .width(1)
                            .color(Color::from_rgb8(88, 88, 88)),
                        ..Default::default()
                    }
                    .background(Color::from_rgb8(35, 35, 35))
                })
                .into(),
        )
    }

    pub fn view(&self, id: window::Id) -> Element<'_, Message> {
        let mut buttons = row![].spacing(2).align_y(Center);
        for (index, slot) in self.slots.iter().enumerate() {
            let number = index + 1;
            let icon: Element<'_, Message> = match (&slot.app, &slot.icon) {
                (Some(_), Some(handle)) => image(handle.clone()).width(22).height(22).into(),
                (Some(app), None) => {
                    text(app.name.trim().chars().next().unwrap_or('?').to_string())
                        .size(16)
                        .color(Color::WHITE)
                        .into()
                }
                (None, _) => text(number.to_string())
                    .size(13)
                    .color(Color::from_rgb8(135, 135, 135))
                    .into(),
            };
            let enabled = slot.app.is_some();
            let active = self.pressed == Some(index);
            let hover = self.hover == Some(index);
            let surface = container(icon).center_x(34).center_y(34).style(move |_| {
                let tone = if active {
                    72
                } else if hover && enabled {
                    57
                } else {
                    26
                };
                container::Style {
                    border: Border::default().rounded(5),
                    ..Default::default()
                }
                .background(Color::from_rgb8(tone, tone, tone))
            });
            let event = |kind| Message::QuickPointer(id, index, kind);
            let item = mouse_area(surface)
                .interaction(if enabled {
                    mouse::Interaction::Pointer
                } else {
                    mouse::Interaction::Idle
                })
                .on_enter(event(Pointer::Enter))
                .on_exit(event(Pointer::Leave))
                .on_press(event(Pointer::Press(slot.app.clone())))
                .on_release(event(Pointer::Release));
            buttons = buttons.push(item);
        }
        row![buttons, container(rule::vertical(1)).height(22)]
            .spacing(7)
            .align_y(Center)
            .padding([0, 3])
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn exact_desktop_ids_never_fill_gaps_and_stale_presses_do_not_retarget() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("editor.desktop");
        let read = || Catalog::read(std::iter::once(dir.path().to_owned()), None);
        let write = |program: &str| {
            fs::write(
                &file,
                format!("[Desktop Entry]\nType=Application\nName=Editor\nExec={program}\n"),
            )
            .unwrap()
        };
        write("/bin/true");
        let mut bar = Shortcuts::new();
        bar.ids = Some("editor:editor.desktop:editor.desktop --new".into());
        let _ = bar.refresh(&read());
        assert!(bar.target(0).is_none() && bar.target(2).is_none() && bar.target(255).is_none());
        let old = bar.target(1);
        assert!(old.is_some());
        write("/bin/false");
        let _ = bar.refresh(&read());
        let _ = bar.pointer(1, Pointer::Press(old));
        assert!(!bar.pointer(1, Pointer::Release).0);
        let _ = bar.pointer(1, Pointer::Press(bar.target(1)));
        let _ = bar.pointer(1, Pointer::Leave);
        assert!(!bar.pointer(1, Pointer::Release).0);
    }

    #[test]
    fn cancelled_hover_cannot_open_a_late_hint() {
        let mut bar = Shortcuts::new();
        let _ = bar.pointer(1, Pointer::Enter);
        let token = bar.pending.unwrap();
        let _ = bar.pointer(1, Pointer::Leave);
        let _ = bar.pointer(2, Pointer::Enter);
        let _ = bar.show_hint(token, 1, false);
        assert!(bar.hint.is_none());
    }
}
