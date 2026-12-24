// SPDX-License-Identifier: GPL-3.0-or-later
//! Both workspaces beside the tray. The one on screen looks like the button
//! of the active window.
use super::{Change, Tasks};
use crate::{Message, direction::Direction, direction::flow};
use evergreen_settings::theme;
use evergreen_state::{TaskAccess, TaskAction, Workspace};
use iced::{
    Border, Center, Color, Element,
    widget::{button, container, text},
};

const CELL: u32 = 26;

impl Tasks {
    pub fn workspaces(&self, dir: Direction) -> Option<Element<'_, Message>> {
        let view = self.view.as_ref()?;
        let enabled = view.state.access == TaskAccess::Available && !view.state.overflow;
        let cell = |workspace: Workspace, name: &'static str| {
            let current = view.state.workspace == workspace;
            let request = view
                .action(0)
                .with_action(TaskAction::SwitchWorkspace(workspace));
            let press = Message::Tasks(Change::Press(request));
            button(container(text(name).size(13)).center(CELL))
                .padding(0)
                .on_press_maybe((enabled && !current).then_some(press))
                .style(move |_, status| {
                    let hover = status == button::Status::Hovered;
                    let pressed = status == button::Status::Pressed;
                    button::Style {
                        text_color: if current || hover || pressed {
                            Color::WHITE
                        } else {
                            theme::MUTED
                        },
                        border: Border::default().rounded(theme::RADIUS).width(1).color(
                            if current {
                                theme::CURRENT_EDGE
                            } else {
                                Color::TRANSPARENT
                            },
                        ),
                        ..Default::default()
                    }
                    .with_background(if current {
                        theme::CURRENT
                    } else {
                        theme::fill(Color::TRANSPARENT, false, hover, pressed)
                    })
                })
        };
        let pair = flow![dir, cell(Workspace::One, "1"), cell(Workspace::Two, "2")]
            .spacing(2)
            .align_y(Center);
        Some(container(pair).padding([0, 6]).into())
    }
}
