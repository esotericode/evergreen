// SPDX-License-Identifier: GPL-3.0-or-later
//! Fixed launch positions, independent of the manager's list of windows.
pub(crate) mod icons;
use crate::{
    Message,
    applications::{Application, Catalog},
    direction::{Direction, flow},
    tasks::layout::measure,
};
use evergreen_settings::theme;
use iced::{
    Border, Center, Color, Element, Fill, Font, Task, mouse,
    widget::{container, image, mouse_area, rule, text},
    window,
};
use std::{sync::Arc, time::Duration};

pub use evergreen_settings::QUICK_LAUNCH as PREFERENCE;
const COUNT: usize = 3;

#[derive(Debug, Clone)]
pub enum Pointer {
    Enter,
    Leave,
    Press(Option<Arc<Application>>),
    Release,
}

// An explicit list fixes each position to one desktop ID. Neither a
// missing entry nor an empty position promotes a neighbour.
pub fn targets(catalog: &Catalog) -> [Option<Arc<Application>>; COUNT] {
    let find = |id: &str| catalog.apps.iter().find(|app| app.id == id).cloned();
    std::array::from_fn(|i| match catalog.quick_launch.get(i)?.as_str() {
        "@terminal" => catalog.terminal.clone(),
        id => find(id),
    })
}

fn shortcut(index: usize) -> String {
    format!("Super+{}", index + 1)
}

pub struct Shortcuts {
    slots: [Option<Arc<Application>>; COUNT],
    hover: Option<usize>,
    pressed: Option<usize>,
    pending: Option<window::Id>,
    hint: Option<window::Id>,
}

impl Shortcuts {
    pub fn new() -> Self {
        Self {
            slots: Default::default(),
            hover: None,
            pressed: None,
            pending: None,
            hint: None,
        }
    }

    pub fn refresh(&mut self, catalog: &Catalog) {
        for (index, app) in targets(catalog).into_iter().enumerate() {
            if self.slots[index] != app && self.pressed == Some(index) {
                self.pressed = None;
            }
            self.slots[index] = app;
        }
    }

    pub fn target(&self, index: usize) -> Option<Arc<Application>> {
        self.slots.get(index)?.clone()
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
    pub fn show_hint(
        &mut self,
        token: window::Id,
        output: u32,
        compact: bool,
        dir: Direction,
    ) -> Task<Message> {
        use iced_exwlshell::reexport::{
            KeyboardInteractivity, Layer, LayerSize, NewLayerShellSettings, OutputOption,
        };
        let Some(index) = self.hover else {
            return Task::none();
        };
        if self.pending != Some(token) {
            return Task::none();
        }
        self.pending = None;
        let (id, task) = Message::layershell_open(NewLayerShellSettings {
            size: LayerSize::px(self.hint_width(index), 34),
            layer: Layer::Top,
            anchor: dir.anchor(),
            margin: Some(dir.margin((if compact { 52 } else { 130 }) + index as i32 * 36)),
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

    pub fn hint(&self, id: window::Id, dir: Direction) -> Option<Element<'_, Message>> {
        if self.hint != Some(id) {
            return None;
        }
        let index = self.hover?;
        let label = container(
            text(self.name(index))
                .size(13)
                .shaping(text::Shaping::Advanced)
                .wrapping(text::Wrapping::None),
        )
        .width(Fill)
        .align_x(dir.start())
        .clip(true);
        let keys = text(shortcut(index)).size(12).color(theme::MUTED);
        Some(
            container(flow![dir, label, keys].spacing(14).align_y(Center))
                .width(Fill)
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
                    .background(theme::SURFACE)
                })
                .into(),
        )
    }

    fn name(&self, index: usize) -> &str {
        self.slots[index]
            .as_ref()
            .map_or("Unavailable", |app| app.name.as_str())
    }

    // Software rendering has no transparency, so the surface itself fits
    // the text. Long names are clipped.
    fn hint_width(&self, index: usize) -> u32 {
        let name: String = self.name(index).chars().take(100).collect();
        let name = measure(&name, 13., Font::DEFAULT).min(194.);
        let keys = measure(&shortcut(index), 12., Font::DEFAULT);
        (name.ceil() + keys.ceil()) as u32 + 14 + 20
    }

    pub fn view(
        &self,
        id: window::Id,
        icons: &icons::Cache,
        dir: Direction,
    ) -> Element<'_, Message> {
        let mut buttons = Vec::with_capacity(COUNT);
        for (index, slot) in self.slots.iter().enumerate() {
            let number = index + 1;
            let icon: Element<'_, Message> =
                match (slot, slot.as_ref().and_then(|app| icons.get(app))) {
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
            let enabled = slot.is_some();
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
                .on_press(event(Pointer::Press(slot.clone())))
                .on_release(event(Pointer::Release));
            buttons.push(item.into());
        }
        flow![
            dir,
            dir.row(buttons).spacing(2).align_y(Center),
            container(rule::vertical(1).style(crate::divider)).height(22)
        ]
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
        let read = || {
            let mut catalog = Catalog::read(std::iter::once(dir.path().to_owned()), None);
            catalog.quick_launch = vec![
                "editor".into(),
                "editor.desktop".into(),
                "editor.desktop --new".into(),
            ];
            catalog
        };
        let write = |program: &str| {
            fs::write(
                &file,
                format!("[Desktop Entry]\nType=Application\nName=Editor\nExec={program}\n"),
            )
            .unwrap()
        };
        write("/bin/true");
        let mut bar = Shortcuts::new();
        bar.refresh(&read());
        assert!(bar.target(0).is_none() && bar.target(2).is_none() && bar.target(255).is_none());
        let old = bar.target(1);
        assert!(old.is_some());
        write("/bin/false");
        bar.refresh(&read());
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
        let _ = bar.show_hint(token, 1, false, Direction::Ltr);
        assert!(bar.hint.is_none());
    }
}
