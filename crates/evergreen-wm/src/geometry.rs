// SPDX-License-Identifier: GPL-3.0-or-later
//! Floating geometry in global logical coordinates.
use crate::{policy::Rect, river_window_v1::Edges};

#[derive(Debug, Clone, Copy, Default)]
pub struct Limits {
    pub min: (i32, i32),
    pub max: (i32, i32),
}

fn extent(request: i32, available: i32, min: i32, max: i32) -> i32 {
    // Zero means no hint. An application's minimum can exceed the work area.
    let min = min.max(1);
    let upper = if max > 0 {
        available.min(max)
    } else {
        available
    };
    request.clamp(min, upper.max(min))
}

impl Rect {
    pub fn fit(mut self, area: Rect) -> Self {
        let last = |origin: i32, length: i32, size: i32| {
            origin.saturating_add(length.saturating_sub(size).max(0))
        };
        self.x = self.x.clamp(area.x, last(area.x, area.width, self.width));
        self.y = self.y.clamp(area.y, last(area.y, area.height, self.height));
        self
    }

    // The client can round the proposed size (for example to character cells).
    // Preserve the opposite edge using the size it actually supplied.
    fn sized(self, (width, height): (i32, i32), edges: Edges) -> Self {
        let mut actual = Self {
            width,
            height,
            ..self
        };
        if edges.contains(Edges::Left) {
            actual.x = self.x.saturating_add(self.width - width);
        }
        if edges.contains(Edges::Top) {
            actual.y = self.y.saturating_add(self.height - height);
        }
        actual
    }

    pub fn corner(self, (x, y): (i32, i32)) -> Edges {
        let horizontal = if x < self.x.saturating_add(self.width / 2) {
            Edges::Left
        } else {
            Edges::Right
        };
        let vertical = if y < self.y.saturating_add(self.height / 2) {
            Edges::Top
        } else {
            Edges::Bottom
        };
        horizontal | vertical
    }

    // River sends cumulative deltas. Always derive from the drag's start,
    // independent of how many motion events or client commits have arrived.
    pub fn dragged(self, edges: Edges, (dx, dy): (i32, i32), limits: Limits, area: Rect) -> Self {
        if edges.is_empty() {
            return Self {
                x: self.x.saturating_add(dx),
                y: self.y.saturating_add(dy),
                ..self
            }
            .fit(area);
        }
        let width = if edges.contains(Edges::Left) {
            extent(
                self.width.saturating_sub(dx),
                self.width.saturating_add(self.x.saturating_sub(area.x)),
                limits.min.0,
                limits.max.0,
            )
        } else if edges.contains(Edges::Right) {
            extent(
                self.width.saturating_add(dx),
                area.width.saturating_sub(self.x.saturating_sub(area.x)),
                limits.min.0,
                limits.max.0,
            )
        } else {
            self.width
        };
        let height = if edges.contains(Edges::Top) {
            extent(
                self.height.saturating_sub(dy),
                self.height.saturating_add(self.y.saturating_sub(area.y)),
                limits.min.1,
                limits.max.1,
            )
        } else if edges.contains(Edges::Bottom) {
            extent(
                self.height.saturating_add(dy),
                area.height.saturating_sub(self.y.saturating_sub(area.y)),
                limits.min.1,
                limits.max.1,
            )
        } else {
            self.height
        };
        self.sized((width, height), edges).fit(area)
    }
}

#[derive(Default)]
pub struct Floating {
    pub rect: Option<Rect>,
    pub limits: Limits,
    pub dimensions: Option<(i32, i32)>,
    pub proposal: Option<(Rect, Edges)>,
    pub resizing: bool,
    bounds: Option<(i32, i32)>,
    tried_fit: bool,
}

impl Floating {
    pub fn update_bounds(&mut self, size: (i32, i32)) -> bool {
        if self.bounds == Some(size) {
            return false;
        }
        self.bounds = Some(size);
        self.tried_fit = false;
        true
    }

    // Bounds are advisory. Offer one smaller size if a client still overflows.
    // A client can ignore a proposal or have a minimum larger than the output.
    pub fn fit_request(&self) -> Option<(i32, i32)> {
        let r = self.rect?;
        let (w, h) = self.bounds?;
        if self.tried_fit || self.resizing || w <= 0 || h <= 0 {
            return None;
        }
        let limit = |size, available, min, max| {
            if size > available {
                extent(size, available, min, max).min(size)
            } else {
                size
            }
        };
        let width = limit(r.width, w, self.limits.min.0, self.limits.max.0);
        let height = limit(r.height, h, self.limits.min.1, self.limits.max.1);
        ((width, height) != (r.width, r.height)).then_some((width, height))
    }

    pub fn take_fit_request(&mut self) -> Option<(i32, i32)> {
        let size = self.fit_request()?;
        self.tried_fit = true;
        Some(size)
    }

    pub fn place(&mut self, area: Rect) -> Option<Rect> {
        let rect = match (self.rect, self.dimensions.take()) {
            (None, Some((width, height))) => {
                let (x, y) = area.center(width, height);
                Rect {
                    x,
                    y,
                    width,
                    height,
                }
            }
            (Some(current), Some(size)) => {
                let (anchor, edges) = self.proposal.take().unwrap_or((current, Edges::empty()));
                anchor.sized(size, edges)
            }
            (unchanged, None) => unchanged?,
        }
        .fit(area);
        if rect.width <= area.width && rect.height <= area.height {
            self.tried_fit = false;
        }
        self.rect = Some(rect);
        self.rect
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const AREA: Rect = Rect {
        x: -800,
        y: 30,
        width: 800,
        height: 556,
    };
    const START: Rect = Rect {
        x: -500,
        y: 100,
        width: 300,
        height: 200,
    };

    #[test]
    fn motion_stays_inside_the_work_area_even_at_extreme_deltas() {
        let moved = START.dragged(
            Edges::empty(),
            (i32::MAX, i32::MIN),
            Limits::default(),
            AREA,
        );
        assert_eq!((moved.x, moved.y), (-300, 30));
        let moved = START.dragged(
            Edges::empty(),
            (i32::MIN, i32::MAX),
            Limits::default(),
            AREA,
        );
        assert_eq!((moved.x, moved.y), (-800, 386));
        assert_eq!(
            START.dragged(Edges::empty(), (0, 0), Limits::default(), AREA),
            START
        );
    }

    #[test]
    fn opposite_edges_survive_minimum_maximum_and_work_area_limits() {
        let limits = Limits {
            min: (120, 80),
            max: (460, 0),
        };
        let edges = Edges::Left | Edges::Top;
        assert_eq!(
            START.dragged(edges, (-300, -400), limits, AREA),
            Rect {
                x: -660,
                y: 30,
                width: 460,
                height: 270
            }
        );
        assert_eq!(
            START.dragged(edges, (500, 500), limits, AREA),
            Rect {
                x: -320,
                y: 220,
                width: 120,
                height: 80
            }
        );
        assert_eq!(
            START.dragged(Edges::Right | Edges::Bottom, (400, 600), limits, AREA),
            Rect {
                width: 460,
                height: 486,
                ..START
            }
        );
    }

    #[test]
    fn a_single_edge_leaves_the_other_axis_alone_and_fixed_sizes_hold() {
        let limits = Limits {
            min: (300, 200),
            max: (300, 200),
        };
        for edge in [Edges::Top, Edges::Bottom, Edges::Left, Edges::Right] {
            assert_eq!(START.dragged(edge, (260, -60), limits, AREA), START);
        }
        assert_eq!(
            START.dragged(Edges::Right, (40, 90), Limits::default(), AREA),
            Rect {
                width: 340,
                ..START
            }
        );
        assert_eq!(
            START.dragged(Edges::Top, (60, 10), Limits::default(), AREA),
            Rect {
                y: 110,
                height: 190,
                ..START
            }
        );
    }

    #[test]
    fn a_late_rounded_size_preserves_the_anchor_and_future_redraws() {
        let mut frame = Floating {
            rect: Some(START),
            ..Default::default()
        };
        let edges = START.corner((-480, 105));
        let target = START.dragged(edges, (-42, -39), frame.limits, AREA);
        frame.proposal = Some((target, edges));
        assert_eq!(frame.place(AREA), Some(START));
        frame.dimensions = Some((336, 232));
        let accepted = Rect {
            x: -536,
            y: 68,
            width: 336,
            height: 232,
        };
        assert_eq!(frame.place(AREA), Some(accepted));
        assert_eq!(frame.place(AREA), Some(accepted));
        frame.dimensions = Some((200, 150));
        assert_eq!(frame.place(AREA).unwrap().x, accepted.x);
    }

    #[test]
    fn a_client_ignoring_bounds_gets_one_proposal_per_overflow() {
        let mut frame = Floating {
            dimensions: Some((700, 600)),
            ..Default::default()
        };
        frame.update_bounds((800, 556));
        frame.place(AREA);
        assert_eq!(frame.take_fit_request(), Some((700, 556)));
        frame.dimensions = Some((700, 600));
        frame.update_bounds((800, 556));
        frame.place(AREA);
        assert_eq!(frame.take_fit_request(), None);
        frame.dimensions = Some((700, 550));
        frame.place(AREA);
        frame.dimensions = Some((700, 610));
        frame.place(AREA);
        assert_eq!(frame.take_fit_request(), Some((700, 556)));
        frame.update_bounds((650, 500));
        frame.limits.min = (700, 520);
        assert_eq!(frame.take_fit_request(), Some((700, 520)));
    }

    #[test]
    fn only_first_placement_is_centered_and_stranded_windows_are_recovered() {
        let mut frame = Floating {
            dimensions: Some((300, 200)),
            ..Default::default()
        };
        assert_eq!(frame.place(AREA).unwrap().x, -550);
        frame.rect = Some(START);
        assert_eq!(frame.place(AREA), Some(START));
        let small = Rect {
            x: 10,
            y: 50,
            width: 200,
            height: 140,
        };
        assert_eq!(
            frame.place(small),
            Some(Rect {
                x: 10,
                y: 50,
                ..START
            })
        );
    }
}
