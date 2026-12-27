// SPDX-License-Identifier: GPL-3.0-or-later
//! Floating geometry in global logical coordinates.
use crate::{
    decorations::{HEIGHT, placement_content},
    policy::Rect,
    river_window_v1::Edges,
};
use evergreen_state::layout::Placement;
use std::time::{Duration, Instant};

/// How long a restored window may take to report its real minimum.
const SETTLE: Duration = Duration::from_secs(1);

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
    pub fn translate(&mut self, from: (i32, i32), to: (i32, i32)) {
        self.x = self.x.saturating_sub(from.0).saturating_add(to.0);
        self.y = self.y.saturating_sub(from.1).saturating_add(to.1);
    }

    pub fn union(self, other: Self) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        let right = |r: Self| r.x.saturating_add(r.width);
        let bottom = |r: Self| r.y.saturating_add(r.height);
        Self {
            x,
            y,
            width: right(self).max(right(other)).saturating_sub(x),
            height: bottom(self).max(bottom(other)).saturating_sub(y),
        }
    }

    // Start at the usual center. Walk down one title at a time, then
    // start another column near the top. Work in content coordinates:
    // the frame and panel have already been reserved by the caller.
    pub fn cascade(self, area: Rect, peers: impl Iterator<Item = Rect>) -> Self {
        let mut occupied = std::collections::HashSet::new();
        let mut next = self;
        for r in peers.filter(|r| r.width == self.width && r.height == self.height) {
            occupied.insert((r.x, r.y));
            // A closed or minimized window can leave a hole at the start
            // of the cascade. Avoid covering a later title by filling it.
            if r.x >= self.x
                && r.x.saturating_sub(self.x) < self.width
                && r.y >= self.y
                && r.y.saturating_sub(self.y) < self.height
                && r.fit(area) == r
            {
                next = r;
            }
        }
        if !occupied.contains(&(next.x, next.y)) {
            return self;
        }

        let across = area.width.saturating_sub(self.width).max(0);
        let down = area.height.saturating_sub(self.height).max(0);
        let right = area.x.saturating_add(across);
        let bottom = area.y.saturating_add(down);
        // On a short display use partial title steps. Reserve more of the
        // previous title at a column break than on an ordinary step.
        let step = (down / 2).clamp(1, HEIGHT);
        let column = (across / 10).clamp(HEIGHT / 3, 4 * HEIGHT);
        // At most one advance per occupied origin, even if the windows
        // fill the entire work area and every candidate repeats.
        for _ in 0..occupied.len() {
            if bottom.saturating_sub(next.y) >= step {
                next.y += step;
                next.x = next.x.saturating_add(HEIGHT / 3).min(right);
            } else {
                next.y = area.y;
                next.x = if next.x == right {
                    area.x
                } else {
                    next.x.saturating_add(column).min(right)
                };
            }
            if !occupied.contains(&(next.x, next.y)) {
                return next;
            }
        }
        self
    }

    /// Centered on the window that opened it, also if that one is smaller.
    pub fn over(mut self, owner: Rect) -> Self {
        let middle = |origin: i32, length: i32, size: i32| {
            origin.saturating_add(length.saturating_sub(size) / 2)
        };
        self.x = middle(owner.x, owner.width, self.width);
        self.y = middle(owner.y, owner.height, self.height);
        self
    }

    pub fn fit(mut self, area: Rect) -> Self {
        let last = |origin: i32, length: i32, size: i32| {
            origin.saturating_add(length.saturating_sub(size).max(0))
        };
        self.x = self.x.clamp(area.x, last(area.x, area.width, self.width));
        self.y = self.y.clamp(area.y, last(area.y, area.height, self.height));
        self
    }

    // A free drop may leave part of a window outside its output. Keep a
    // useful strip at the top, including space beside the close button.
    // For Evergreen frames, area already reserves the whole title above y.
    fn reachable(mut self, area: Rect) -> Self {
        let grip = self.width.min(area.width).min(160);
        let strip = self.height.min(area.height).min(48);
        let left = area.x.saturating_sub(self.width - grip);
        let right = area.x.saturating_add(area.width - grip);
        self.x = self.x.clamp(left, right);
        self.y = self
            .y
            .clamp(area.y, area.y.saturating_add(area.height - strip));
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

    fn constrained_size(self, limits: Limits, area: Rect) -> Self {
        Self {
            width: extent(self.width, area.width, limits.min.0, limits.max.0),
            height: extent(self.height, area.height, limits.min.1, limits.max.1),
            ..self
        }
    }

    // Keep the same horizontal fraction of the title under the pointer. For
    // Super+drag inside the content, keep the corresponding vertical fraction.
    pub fn under_pointer(self, from: Rect, (x, y): (i32, i32)) -> Self {
        let offset = |pos: i32, origin: i32, old: i32, new: i32| {
            let distance = pos.saturating_sub(origin);
            if distance <= 0 {
                origin
            } else {
                pos.saturating_sub(
                    (i64::from(distance.min(old)) * i64::from(new) / i64::from(old)) as i32,
                )
            }
        };
        Self {
            x: offset(x, from.x, from.width, self.width),
            y: offset(y, from.y, from.height, self.height),
            ..self
        }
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
            };
        }
        let width = if edges.contains(Edges::Left) {
            extent(
                self.width.saturating_sub(dx),
                self.width
                    .saturating_add(self.x.saturating_sub(area.x))
                    .min(area.width),
                limits.min.0,
                limits.max.0,
            )
        } else if edges.contains(Edges::Right) {
            extent(
                self.width.saturating_add(dx),
                area.width
                    .saturating_sub(self.x.saturating_sub(area.x))
                    .min(area.width),
                limits.min.0,
                limits.max.0,
            )
        } else {
            self.width
        };
        let height = if edges.contains(Edges::Top) {
            extent(
                self.height.saturating_sub(dy),
                self.height
                    .saturating_add(self.y.saturating_sub(area.y))
                    .min(area.height),
                limits.min.1,
                limits.max.1,
            )
        } else if edges.contains(Edges::Bottom) {
            extent(
                self.height.saturating_add(dy),
                area.height
                    .saturating_sub(self.y.saturating_sub(area.y))
                    .min(area.height),
                limits.min.1,
                limits.max.1,
            )
        } else {
            self.height
        };
        // An overhanging window can have more room on the dragged side
        // than a full output. Keep the opposite edge fixed as it grows.
        self.sized((width, height), edges)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    pub kind: Placement,
    pub outer: Rect,
    content: Rect,
}

struct Placed {
    normal: Rect,
    target: Target,
}

// Divide the outer work area first. With mixed decorations the two clients
// need different content sizes, but their frames must meet at the same edge.
pub fn target(work: Rect, framed: bool, kind: Placement, limits: Limits) -> Option<Target> {
    let left = work.width / 2;
    let outer = match kind {
        Placement::Normal => return None,
        Placement::Maximized => work,
        Placement::Left => Rect {
            width: left,
            ..work
        },
        Placement::Right => Rect {
            x: work.x.saturating_add(left),
            width: work.width - left,
            ..work
        },
    };
    let content = placement_content(outer, framed)?;
    (content.constrained_size(limits, content) == content).then_some(Target {
        kind,
        outer,
        content,
    })
}

#[derive(Default)]
pub struct Floating {
    pub request: Option<Placement>,
    placed: Option<Placed>,
    pub rect: Option<Rect>,
    pub limits: Limits,
    pub dimensions: Option<(i32, i32)>,
    pub proposal: Option<(Rect, Edges)>,
    pub resizing: bool,
    // The size to return to is ours. The application never had one.
    pub guessed: bool,
    // The earlier size, if a larger minimum prevented it. GTK 3 reports one
    // while a window has no shadow and corrects it just after the restore.
    wanted: Option<(Rect, Instant)>,
    // Only an explicit free move can opt out of full containment, and
    // only on the output and work area where the window was dropped.
    partial_area: Option<Rect>,
    bounds: Option<(i32, i32)>,
    tried_fit: bool,
}

impl Floating {
    pub fn dropped(&mut self, area: Rect) {
        self.partial_area = self
            .normal()
            .is_some_and(|r| r.reachable(area) != r.fit(area))
            .then_some(area);
    }

    // A straddling window can lose its neighbor while its own output
    // stays exactly the same size and position.
    pub fn output_removed(&mut self, lost: Rect) {
        if self.partial_area.is_some()
            && let Some(r) = self.normal()
            && r.x < lost.x.saturating_add(lost.width)
            && r.y < lost.y.saturating_add(lost.height)
            && r.x.saturating_add(r.width) > lost.x
            && r.y.saturating_add(r.height) > lost.y
        {
            self.partial_area = None;
        }
    }

    fn position(&self, rect: Rect, area: Rect) -> Rect {
        if self.partial_area == Some(area) {
            rect.reachable(area)
        } else {
            rect.fit(area)
        }
    }

    // Preserve output-relative position across rearrangement and transfers.
    // Rebuild snap targets in configure(), but translate their restore points.
    pub fn translate(&mut self, from: (i32, i32), to: (i32, i32)) {
        self.partial_area = None;
        if let Some(r) = &mut self.rect {
            r.translate(from, to);
        }
        if let Some((r, _)) = &mut self.proposal {
            r.translate(from, to);
        }
        if let Some(placed) = &mut self.placed {
            placed.normal.translate(from, to);
        }
        if let Some((earlier, _)) = &mut self.wanted {
            earlier.translate(from, to);
        }
    }

    pub fn placement(&self) -> Placement {
        self.placed
            .as_ref()
            .map_or(Placement::Normal, |p| p.target.kind)
    }

    pub fn placed(&self) -> bool {
        self.placed.is_some()
    }

    // A restore can be followed by another maximize before the client redraws.
    pub fn normal(&self) -> Option<Rect> {
        if let Some(saved) = &self.placed {
            Some(saved.normal)
        } else if let Some((target, edges)) = self.proposal
            && edges.is_empty()
        {
            Some(target)
        } else {
            self.rect
        }
    }

    pub fn restore_target(&self, area: Rect) -> Rect {
        self.restore_within(self.limits, area)
    }

    fn restore_within(&self, limits: Limits, area: Rect) -> Rect {
        // Some clients request maximization before supplying their first size.
        let normal = self.normal().unwrap_or_else(|| {
            let width = area.width - area.width / 4;
            let height = area.height - area.height / 4;
            let (x, y) = area.center(width, height);
            Rect {
                x,
                y,
                width,
                height,
            }
        });
        self.position(normal.constrained_size(limits, area), area)
    }

    // Where the window was, even if its minimum has grown since.
    fn earlier(&self, area: Rect) -> Rect {
        let mut limits = self.limits;
        if let Some(own) = self.normal().filter(|_| !self.guessed) {
            limits.min = (limits.min.0.min(own.width), limits.min.1.min(own.height));
        }
        self.restore_within(limits, area)
    }

    pub fn restore(&mut self, target: Rect, earlier: Rect) {
        self.wanted = (earlier.width < target.width || earlier.height < target.height)
            .then(|| (earlier, Instant::now()));
        self.placed = None;
        self.proposal = Some((target, Edges::empty()));
    }

    /// The pointer took the window to a new place, or gave it a new size.
    pub fn moved(&mut self, (x, y): (i32, i32), edges: Edges) {
        self.guessed = false;
        if !edges.is_empty() {
            // Never undo a size the user has just chosen.
            self.wanted = None;
        } else if let Some((earlier, _)) = &mut self.wanted {
            (earlier.x, earlier.y) = (x, y);
        }
    }

    pub fn apply_target(&mut self, target: Target, normal: Rect) -> Rect {
        self.placed = Some(Placed { normal, target });
        self.proposal = None;
        target.content
    }

    // Return a size only on a state or work area change. Do not chase a
    // client's rounded or declined configure with an endless series of offers.
    pub fn configure(&mut self, work: Rect, framed: bool) -> Option<Rect> {
        let area = placement_content(work, framed)?;
        if self.partial_area != Some(area) {
            self.partial_area = None;
        }
        let current = self.placement();
        let requested = self.request.take().unwrap_or(current);
        // Declining an impossible snap should leave an existing valid
        // placement intact. A changed work area can invalidate both.
        let select = |kind| target(work, framed, kind, self.limits);
        let next = select(requested).or_else(|| {
            if requested != Placement::Normal && requested != current {
                select(current)
            } else {
                None
            }
        });
        if let Some(target) = next {
            if self.placed.as_ref().is_some_and(|p| p.target == target) {
                return None;
            }
            let normal = self.normal().unwrap_or_else(|| {
                self.guessed = true;
                self.restore_target(area)
            });
            Some(self.apply_target(target, normal))
        } else if self.placed() {
            let target = self.restore_target(area);
            self.restore(target, self.earlier(area));
            Some(target)
        } else {
            None
        }
    }

    // River needs a fresh size on fullscreen exit even when the underlying
    // placement and work area have not changed.
    pub fn resume(&mut self, previous: Rect, area: Rect, placement: Option<Rect>) -> Rect {
        let target = if let Some(placed) = &self.placed {
            placed.target.content
        } else {
            // configure() may have started this restore already.
            let started = self
                .wanted
                .filter(|(_, since)| placement.is_some() && since.elapsed() < SETTLE);
            let earlier = match started {
                Some((earlier, _)) => earlier,
                None => self.earlier(area),
            };
            let normal = placement.unwrap_or_else(|| self.restore_target(area));
            self.restore(normal, earlier);
            normal
        };
        // River can repeat the old fullscreen buffer after a redraw timeout.
        // Let place() recognize its size and retain the pending restore origin.
        // A fit request for this old buffer would overwrite our size proposal.
        self.rect = Some(previous);
        self.tried_fit = true;
        target
    }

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
    // Offer the earlier size once the minimum allows it again.
    pub fn fit_request(&self) -> Option<(i32, i32)> {
        let r = self.rect?;
        let (w, h) = self.bounds?;
        if self.placed() || self.tried_fit || self.resizing || w <= 0 || h <= 0 {
            return None;
        }
        let limit = |size, available, min, max| {
            if size > available {
                extent(size, available, min, max).min(size)
            } else {
                size
            }
        };
        let (min, max) = (self.limits.min, self.limits.max);
        let (width, height) = match self.wanted {
            Some((own, since)) if self.proposal.is_none() && since.elapsed() < SETTLE => {
                (own.width.max(min.0), own.height.max(min.1))
            }
            _ => (r.width, r.height),
        };
        let width = limit(width, w, min.0, max.0);
        let height = limit(height, h, min.1, max.1);
        ((width, height) != (r.width, r.height)).then_some((width, height))
    }

    pub fn take_fit_request(&mut self) -> Option<(i32, i32)> {
        let size = self.fit_request();
        if self.proposal.is_none()
            && let Some((own, since)) = self.wanted
        {
            if let Some((width, height)) = size {
                let target = Rect {
                    width,
                    height,
                    ..own
                };
                self.proposal = Some((target, Edges::empty()));
                self.wanted = None;
            } else if since.elapsed() >= SETTLE {
                self.wanted = None;
            }
        }
        self.tried_fit |= size.is_some();
        size
    }

    pub fn place(&mut self, area: Rect, moving: bool) -> Option<Rect> {
        let mut rect = if let Some((width, height)) = self.dimensions.take() {
            if let Some((anchor, edges)) = self.proposal {
                // After a redraw timeout River can repeat the maximized or
                // snapped size. Render that buffer within the work area, but
                // keep the restore origin for the delayed (possibly rounded)
                // size. A move without a size change completes immediately.
                let size = (width, height);
                let unchanged = self.rect.is_some_and(|r| (r.width, r.height) == size);
                let actual = anchor.sized(size, edges);
                if !edges.is_empty() || !unchanged || size == (anchor.width, anchor.height) {
                    self.proposal = None;
                    // Firefox ignores our guess and uses its own size.
                    if std::mem::take(&mut self.guessed) && edges.is_empty() {
                        actual.over(anchor)
                    } else {
                        actual
                    }
                } else {
                    actual
                }
            } else if let Some(current) = self.rect {
                Rect {
                    width,
                    height,
                    ..current
                }
            } else {
                let (x, y) = area.center(width, height);
                Rect {
                    x,
                    y,
                    width,
                    height,
                }
            }
        } else {
            self.rect?
        };
        if let Some(placed) = &self.placed {
            // Keep the outside edge stable if the client rounds its width.
            rect.x = if placed.target.kind == Placement::Right {
                area.x.saturating_add((area.width - rect.width).max(0))
            } else {
                area.x
            };
            rect.y = area.y;
        } else if !moving {
            rect = self.position(rect, area);
        }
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
    fn dialogs_open_on_their_owner_and_inside_the_work_area() {
        let on = |owner: Rect, width, height| {
            let dialog = Rect {
                width,
                height,
                ..AREA
            };
            let r = dialog.over(owner).fit(AREA);
            (r.x, r.y)
        };
        let left = Rect { width: 400, ..AREA };
        assert_eq!(on(left, 200, 156), (-700, 230));
        // Larger than its owner, in the middle and near an edge.
        assert_eq!(on(START, 500, 300), (-600, 50));
        assert_eq!(on(left, 600, 156), (-800, 230));
        assert_eq!(on(AREA, 900, 600), (-800, 30));
    }

    #[test]
    fn cascade_keeps_ten_titles_exposed_and_wraps_within_the_work_area() {
        for (width, height, w, h) in [
            (1912, 996, 800, 524),
            (1272, 636, 800, 600),
            (1016, 492, 640, 400),
        ] {
            let area = Rect {
                x: -width,
                y: 36,
                width,
                height,
            };
            let (x, y) = area.center(w, h);
            let first = Rect {
                x,
                y,
                width: w,
                height: h,
            };
            let mut stack = vec![first];
            for _ in 1..10 {
                let next = first.cascade(area, stack.iter().copied());
                assert_eq!(next.fit(area), next);
                // A piece of every older title remains available to grab.
                for r in &stack {
                    assert!(
                        next.x >= r.x + 8 || next.y >= r.y + HEIGHT,
                        "{stack:?} -> {next:?}"
                    );
                }
                stack.push(next);
            }
            assert!(stack[1].y > first.y);
            assert!(stack.windows(2).any(|pair| pair[1].y < pair[0].y));
        }
    }

    #[test]
    fn removing_a_peer_keeps_later_titles_clear_and_no_counter_survives() {
        let (x, y) = AREA.center(START.width, START.height);
        let first = Rect { x, y, ..START };
        let second = first.cascade(AREA, [first].into_iter());
        let third = first.cascade(AREA, [second].into_iter());
        assert_eq!((second.x, second.y), (x + 12, y + HEIGHT));
        assert_eq!((third.x, third.y), (x + 24, y + 2 * HEIGHT));
        let different = Rect {
            width: first.width - 60,
            ..first
        };
        let moved = Rect { x: AREA.x, ..first };
        assert_eq!(first.cascade(AREA, [different, moved].into_iter()), first);
    }

    #[test]
    fn cascade_uses_remaining_axis_and_stops_when_there_is_no_room() {
        let tall = Rect {
            x: AREA.x + 100,
            width: AREA.width - 200,
            ..AREA
        };
        let wide = Rect {
            y: AREA.y + 60,
            height: AREA.height - 120,
            ..AREA
        };
        assert!(tall.cascade(AREA, [tall].into_iter()).x > tall.x);
        assert!(wide.cascade(AREA, [wide].into_iter()).y > wide.y);
        assert_eq!(AREA.cascade(AREA, [AREA].into_iter()), AREA);
        let oversized = Rect {
            width: AREA.width + 1,
            height: AREA.height + 1,
            ..AREA
        };
        assert_eq!(oversized.cascade(AREA, [oversized].into_iter()), oversized);
    }

    #[test]
    fn rearrangement_keeps_the_output_relative_restore_position() {
        let mut frame = Floating {
            rect: Some(START),
            ..Floating::default()
        };
        frame.request = Some(Placement::Right);
        frame.configure(AREA, false).unwrap();
        let next = Rect {
            x: 640,
            y: -20,
            ..AREA
        };
        frame.translate((AREA.x, AREA.y), (next.x, next.y));
        assert_eq!(frame.configure(next, false).unwrap().x, 1040);
        frame.request = Some(Placement::Normal);
        let restored = frame.configure(next, false).unwrap();
        assert_eq!(
            restored,
            Rect {
                x: 940,
                y: 50,
                ..START
            }
        );
        // Reposition once more while the client is still redrawing.
        frame.translate((next.x, next.y), (AREA.x, AREA.y));
        assert_eq!(frame.normal(), Some(START));
    }

    #[test]
    fn mixed_frames_share_one_boundary_in_global_coordinates() {
        for width in [800, 801] {
            let work = Rect { width, ..AREA };
            for framed in [false, true] {
                let left = target(work, framed, Placement::Left, Limits::default())
                    .unwrap()
                    .content;
                let right = target(work, !framed, Placement::Right, Limits::default())
                    .unwrap()
                    .content;
                let (a, b) = if framed { (4, 0) } else { (0, 4) };
                let boundary = work.x + width / 2;
                assert_eq!(left.x - a, work.x);
                assert_eq!(left.x + left.width + a, boundary);
                assert_eq!(right.x - b, boundary);
                assert_eq!(right.x + right.width + b, work.x + width);
                assert_eq!(left.y + left.height + a, work.y + work.height);
                assert_eq!(right.y + right.height + b, work.y + work.height);
            }
        }
    }

    #[test]
    fn side_changes_maximize_and_rescale_keep_one_restore_point() {
        let mut f = Floating {
            rect: Some(START),
            ..Default::default()
        };
        for kind in [
            Placement::Left,
            Placement::Right,
            Placement::Maximized,
            Placement::Left,
        ] {
            f.request = Some(kind);
            let r = f.configure(AREA, false).unwrap();
            f.dimensions = Some((r.width, r.height));
            assert_eq!(f.place(AREA, false), Some(r));
            f.request = Some(kind);
            assert_eq!(f.configure(AREA, false), None);
            assert_eq!(f.normal(), Some(START));
        }
        let larger = Rect {
            width: 1025,
            ..AREA
        };
        assert_eq!(f.configure(larger, false).unwrap().width, 512);
        f.request = Some(Placement::Normal);
        assert_eq!(f.configure(larger, false), Some(START));
        assert_eq!(f.placement(), Placement::Normal);
    }

    #[test]
    fn impossible_snap_keeps_previous_placement_or_restores_after_shrink() {
        let mut f = Floating {
            rect: Some(Rect {
                width: 401,
                ..START
            }),
            limits: Limits {
                min: (401, 100),
                max: (0, 0),
            },
            ..Default::default()
        };
        f.request = Some(Placement::Left);
        assert_eq!(f.configure(AREA, false), None);
        assert!(!f.placed());
        f.request = Some(Placement::Maximized);
        assert_eq!(f.configure(AREA, false), Some(AREA));
        f.request = Some(Placement::Right);
        assert_eq!(f.configure(AREA, false), None);
        assert_eq!(f.placement(), Placement::Maximized);
        let odd = Rect { width: 801, ..AREA };
        f.request = Some(Placement::Right);
        assert_eq!(f.configure(odd, false).unwrap().width, 401);
        assert_eq!(f.configure(AREA, false).unwrap().width, 401);
        assert_eq!(f.placement(), Placement::Normal);
        let small = Rect { width: 16, ..AREA };
        assert!(target(small, true, Placement::Left, Limits::default()).is_none());
    }

    #[test]
    fn rounded_right_window_keeps_the_outside_edge_without_a_resize_loop() {
        let mut f = Floating {
            rect: Some(START),
            request: Some(Placement::Right),
            ..Default::default()
        };
        assert_eq!(f.configure(AREA, false).unwrap().width, 400);
        f.dimensions = Some((392, 550));
        assert_eq!(f.place(AREA, false).unwrap().x, -392);
        assert_eq!(f.configure(AREA, false), None);
        assert_eq!(f.normal(), Some(START));
    }

    #[test]
    fn fullscreen_exit_skips_a_repeated_output_size_and_restores_in_the_new_work_area() {
        let mut f = Floating {
            rect: Some(START),
            ..Default::default()
        };
        let full = Rect {
            y: 0,
            height: 600,
            ..AREA
        };
        f.update_bounds((AREA.width, AREA.height));
        assert_eq!(f.resume(full, AREA, None), START);
        for _ in 0..2 {
            f.dimensions = Some((full.width, full.height));
            f.place(AREA, false);
            assert_eq!(f.take_fit_request(), None);
            assert_eq!(f.normal(), Some(START));
        }
        f.dimensions = Some((START.width, START.height));
        assert_eq!(f.place(AREA, false), Some(START));
        f.request = Some(Placement::Right);
        f.configure(AREA, false);
        let smaller = Rect {
            width: 610,
            height: 400,
            ..AREA
        };
        let placement = f.configure(smaller, false);
        let resume = f.resume(full, smaller, placement);
        assert_eq!(
            resume,
            Rect {
                x: -495,
                width: 305,
                ..smaller
            }
        );
        assert_eq!(f.normal(), Some(START));
        f.request = Some(Placement::Normal);
        assert_eq!(f.configure(smaller, false), Some(START));
    }

    #[test]
    fn stale_dimensions_on_restore_do_not_consume_the_saved_origin() {
        let mut f = Floating {
            rect: Some(AREA),
            ..Default::default()
        };
        f.restore(START, START);
        for _ in 0..2 {
            f.dimensions = Some((AREA.width, AREA.height));
            assert_eq!(f.place(AREA, false), Some(AREA));
            assert_eq!(f.normal(), Some(START));
        }
        // A new size can be rounded. Accept it at the intended position.
        f.dimensions = Some((298, 198));
        let actual = Rect {
            width: 298,
            height: 198,
            ..START
        };
        assert_eq!(f.place(AREA, false), Some(actual));
        assert_eq!(f.normal(), Some(actual));
        assert!(f.proposal.is_none());

        // No size change was requested, so one response completes the move.
        let moved = Rect { x: -600, ..actual };
        f.restore(moved, moved);
        f.dimensions = Some((298, 198));
        assert_eq!(f.place(AREA, false), Some(moved));
        assert!(f.proposal.is_none());
    }

    #[test]
    fn repeated_maximize_and_late_commits_keep_the_original_rectangle() {
        let mut f = Floating {
            rect: Some(START),
            ..Default::default()
        };
        for _ in 0..3 {
            f.request = Some(Placement::Maximized);
            assert_eq!(f.configure(AREA, false), Some(AREA));
            f.dimensions = Some((798, 554));
            assert_eq!(
                f.place(AREA, false),
                Some(Rect {
                    width: 798,
                    height: 554,
                    ..AREA
                })
            );
            f.request = Some(Placement::Maximized);
            assert_eq!(f.configure(AREA, false), None);
            assert_eq!(f.normal(), Some(START));
            f.request = Some(Placement::Normal);
            assert_eq!(f.configure(AREA, false), Some(START));
            // Maximize again before a response to the restore.
            assert_eq!(f.normal(), Some(START));
        }
        f.dimensions = Some((300, 200));
        assert_eq!(f.place(AREA, false), Some(START));
        f.request = Some(Placement::Normal);
        assert_eq!(f.configure(AREA, false), None);
    }

    #[test]
    fn maximize_follows_reservations_then_restores_to_reachable_coordinates() {
        let mut f = Floating {
            rect: Some(START),
            request: Some(Placement::Maximized),
            ..Default::default()
        };
        assert_eq!(f.configure(AREA, false), Some(AREA));
        let smaller = Rect {
            x: 0,
            y: 0,
            width: 501,
            height: 173,
        };
        assert_eq!(f.configure(smaller, false), Some(smaller));
        assert_eq!(f.normal(), Some(START));
        f.request = Some(Placement::Normal);
        assert_eq!(
            f.configure(smaller, false),
            Some(Rect {
                width: 300,
                ..smaller
            })
        );
    }

    #[test]
    fn respect_fixed_windows_and_new_limits_while_maximized() {
        let mut f = Floating {
            rect: Some(START),
            ..Default::default()
        };
        for limits in [
            Limits {
                min: (300, 200),
                max: (300, 200),
            },
            Limits {
                min: (801, 1),
                max: (0, 0),
            },
            Limits {
                min: (1, 1),
                max: (0, 555),
            },
        ] {
            f.limits = limits;
            f.request = Some(Placement::Maximized);
            assert_eq!(f.configure(AREA, false), None);
            assert!(!f.placed());
        }
        f.limits = Limits::default();
        f.request = Some(Placement::Maximized);
        assert_eq!(f.configure(AREA, false), Some(AREA));
        f.limits = Limits {
            min: (340, 180),
            max: (600, 190),
        };
        f.update_bounds((AREA.width, AREA.height));
        let needed = Rect {
            width: 340,
            height: 190,
            ..START
        };
        assert_eq!(f.configure(AREA, false), Some(needed));
        assert!(!f.placed());
        f.dimensions = Some((340, 190));
        assert_eq!(f.place(AREA, false), Some(needed));
        // The application really needs that much.
        assert_eq!(f.take_fit_request(), None);
    }

    #[test]
    fn a_minimum_that_grew_while_maximized_does_not_enlarge_the_restored_window() {
        let mut f = Floating {
            rect: Some(START),
            limits: Limits {
                min: (START.width, START.height),
                max: (0, 0),
            },
            bounds: Some((AREA.width, AREA.height)),
            ..Default::default()
        };
        for kind in [Placement::Left, Placement::Maximized] {
            f.request = Some(kind);
            let target = f.configure(AREA, false).unwrap();
            f.dimensions = Some((target.width, target.height));
            f.place(AREA, false);
            f.limits.min = (START.width, START.height + 52);
            f.request = Some(Placement::Normal);
            let height = START.height + 52;
            let large = Rect { height, ..START };
            assert_eq!(f.configure(AREA, false), Some(large));
            assert_eq!(f.take_fit_request(), None);
            f.dimensions = Some((large.width, large.height));
            assert_eq!(f.place(AREA, false), Some(large));
            assert_eq!(f.take_fit_request(), None);
            // Now it reports the real one again.
            f.limits.min = (START.width, START.height);
            assert_eq!(f.take_fit_request(), Some((START.width, START.height)));
            f.dimensions = Some((START.width, START.height));
            assert_eq!(f.place(AREA, false), Some(START));
            assert_eq!(f.take_fit_request(), None);
        }
    }

    #[test]
    fn a_window_that_opened_maximized_is_centered_at_the_size_it_chooses() {
        for (size, expected) in [((700, 500), (-750, 58)), ((760, 580), (-780, 30))] {
            let mut f = Floating {
                request: Some(Placement::Maximized),
                ..Default::default()
            };
            f.configure(AREA, false);
            f.dimensions = Some((AREA.width, AREA.height));
            f.place(AREA, false);
            f.request = Some(Placement::Normal);
            let offer = f.configure(AREA, false).unwrap();
            assert_eq!((offer.width, offer.height), (600, 417));
            // The old frame can come once more.
            f.dimensions = Some((AREA.width, AREA.height));
            f.place(AREA, false);
            f.dimensions = Some(size);
            let r = f.place(AREA, false).unwrap();
            assert_eq!((r.x, r.y), expected);
            // From now on it has a place of its own.
            f.dimensions = Some((640, 480));
            let r = f.place(AREA, false).unwrap();
            assert_eq!((r.x, r.y), expected);
        }
    }

    #[test]
    fn initially_maximized_window_gets_a_centered_normal_size() {
        let mut f = Floating {
            request: Some(Placement::Maximized),
            ..Default::default()
        };
        assert_eq!(f.configure(AREA, false), Some(AREA));
        f.request = Some(Placement::Normal);
        let normal = Rect {
            x: -700,
            y: 99,
            width: 600,
            height: 417,
        };
        assert_eq!(f.configure(AREA, false), Some(normal));
        f.dimensions = Some((600, 417));
        assert_eq!(f.place(AREA, false), Some(normal));
    }

    #[test]
    fn pull_down_preserves_the_grip_on_the_title() {
        let restored = START.under_pointer(AREA, (-200, 14));
        assert_eq!((restored.x, restored.y), (-425, AREA.y));
        let moved = restored.dragged(Edges::empty(), (0, 100), Limits::default(), AREA);
        assert_eq!((moved.x, moved.y), (-425, 130));
    }

    #[test]
    fn motion_preserves_the_grab_and_release_recovers_even_extreme_deltas() {
        let moved = START.dragged(
            Edges::empty(),
            (i32::MAX, i32::MIN),
            Limits::default(),
            AREA,
        );
        assert_eq!((moved.x, moved.y), (i32::MAX - 500, i32::MIN + 100));
        let safe = moved.reachable(AREA);
        assert_eq!((safe.x, safe.y), (-160, 30));
        let moved = START.dragged(
            Edges::empty(),
            (i32::MIN, i32::MAX),
            Limits::default(),
            AREA,
        );
        assert_eq!((moved.x, moved.y), (i32::MIN, i32::MAX));
        let safe = moved.reachable(AREA);
        assert_eq!((safe.x, safe.y), (-940, 538));
        assert_eq!(
            START.dragged(Edges::empty(), (0, 0), Limits::default(), AREA),
            START
        );
    }

    #[test]
    fn free_drop_survives_redraw_and_restore_only_in_the_original_area() {
        let outside = Rect {
            x: -920,
            y: 490,
            ..START
        };
        let mut frame = Floating {
            rect: Some(outside),
            ..Default::default()
        };
        assert_eq!(frame.place(AREA, true), Some(outside));
        frame.dropped(AREA);
        frame.dimensions = Some((300, 200));
        assert_eq!(frame.place(AREA, false), Some(outside));
        frame.request = Some(Placement::Right);
        frame.configure(AREA, false).unwrap();
        assert_eq!(frame.restore_target(AREA), outside);
        frame.configure(
            Rect {
                height: 450,
                ..AREA
            },
            false,
        );
        assert_eq!(frame.restore_target(AREA), outside.fit(AREA));
        frame.request = Some(Placement::Normal);
        frame.configure(AREA, false).unwrap();
        assert_eq!(frame.place(AREA, false), Some(outside.fit(AREA)));
    }

    #[test]
    fn losing_a_neighbor_recovers_only_windows_that_extended_onto_it() {
        let outside = Rect { x: -220, ..START };
        let mut frame = Floating {
            rect: Some(outside),
            ..Default::default()
        };
        frame.dropped(AREA);
        frame.output_removed(Rect { x: -1600, ..AREA });
        assert_eq!(frame.place(AREA, false), Some(outside));
        frame.output_removed(Rect { x: 0, ..AREA });
        assert_eq!(frame.place(AREA, false), Some(outside.fit(AREA)));
        frame.rect = Some(outside);
        frame.dropped(AREA);
        // A replacement at the same origin must also refit the window.
        frame.translate((0, 0), (0, 0));
        assert_eq!(frame.place(AREA, false), Some(outside.fit(AREA)));
    }

    #[test]
    fn release_keeps_a_grip_on_tiny_and_offset_outputs_and_oversized_windows() {
        for width in [1, 88, 160, 801, 3000] {
            for height in [1, 48, 600] {
                let area = Rect {
                    width,
                    height,
                    ..AREA
                };
                for (w, h) in [(1, 1), (90, 32), (310, 400), (4000, 900)] {
                    for x in [i32::MIN, -960, -800, -666, 0, i32::MAX] {
                        for y in [i32::MIN, 30, 65, 585, i32::MAX] {
                            let r = Rect {
                                x,
                                y,
                                width: w,
                                height: h,
                            }
                            .reachable(area);
                            let overlap = (r.x + w).min(area.x + width) - r.x.max(area.x);
                            assert!(overlap >= w.min(width).min(160));
                            assert!(
                                r.y >= area.y && r.y + h.min(height).min(48) <= area.y + height
                            );
                            assert_eq!(r.reachable(area), r);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn resizing_a_partial_window_preserves_its_opposite_edge_and_limits_size() {
        let start = Rect {
            x: -920,
            y: 490,
            ..START
        };
        let right = start.dragged(Edges::Right, (80, 0), Limits::default(), AREA);
        assert_eq!(
            right,
            Rect {
                width: 380,
                ..start
            }
        );
        let wide = start.dragged(Edges::Right, (2000, 0), Limits::default(), AREA);
        assert_eq!(
            wide,
            Rect {
                width: AREA.width,
                ..start
            }
        );
        let top = start.dragged(Edges::Top, (0, -40), Limits::default(), AREA);
        assert_eq!(
            top,
            Rect {
                y: 450,
                height: 240,
                ..start
            }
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
        assert_eq!(frame.place(AREA, false), Some(START));
        frame.dimensions = Some((336, 232));
        let accepted = Rect {
            x: -536,
            y: 68,
            width: 336,
            height: 232,
        };
        assert_eq!(frame.place(AREA, false), Some(accepted));
        assert_eq!(frame.place(AREA, false), Some(accepted));
        frame.dimensions = Some((200, 150));
        assert_eq!(frame.place(AREA, false).unwrap().x, accepted.x);
    }

    #[test]
    fn a_client_ignoring_bounds_gets_one_proposal_per_overflow() {
        let mut frame = Floating {
            dimensions: Some((700, 600)),
            ..Default::default()
        };
        frame.update_bounds((800, 556));
        frame.place(AREA, false);
        assert_eq!(frame.take_fit_request(), Some((700, 556)));
        frame.dimensions = Some((700, 600));
        frame.update_bounds((800, 556));
        frame.place(AREA, false);
        assert_eq!(frame.take_fit_request(), None);
        frame.dimensions = Some((700, 550));
        frame.place(AREA, false);
        frame.dimensions = Some((700, 610));
        frame.place(AREA, false);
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
        assert_eq!(frame.place(AREA, false).unwrap().x, -550);
        frame.rect = Some(START);
        assert_eq!(frame.place(AREA, false), Some(START));
        let small = Rect {
            x: 10,
            y: 50,
            width: 200,
            height: 140,
        };
        assert_eq!(
            frame.place(small, false),
            Some(Rect {
                x: 10,
                y: 50,
                ..START
            })
        );
    }
    // GTK 3 has just been restored and still reports its wrong minimum.
    fn waiting_for_its_minimum() -> (Floating, Rect) {
        let own = Rect {
            x: -600,
            y: 150,
            width: 330,
            height: 230,
        };
        let mut frame = Floating {
            rect: Some(own),
            bounds: Some((AREA.width, AREA.height)),
            request: Some(Placement::Maximized),
            ..Default::default()
        };
        frame.dimensions = frame.configure(AREA, false).map(|r| (r.width, r.height));
        frame.place(AREA, false);
        frame.limits.min = (330, 315);
        frame.request = Some(Placement::Normal);
        frame.configure(AREA, false).unwrap();
        frame.dimensions = Some((330, 315));
        frame.place(AREA, false);
        assert_eq!(frame.take_fit_request(), None);
        (frame, own)
    }

    #[test]
    fn a_late_minimum_keeps_the_place_on_another_output() {
        let (mut frame, own) = waiting_for_its_minimum();
        frame.translate((AREA.x, AREA.y), (AREA.x + 1600, AREA.y));
        frame.limits.min = (330, 230);
        frame.dimensions = frame.take_fit_request();
        let next = Rect {
            x: AREA.x + 1600,
            ..AREA
        };
        let expected = Rect {
            x: own.x + 1600,
            ..own
        };
        assert_eq!(frame.place(next, false), Some(expected));
    }

    #[test]
    fn a_late_minimum_never_undoes_a_deliberate_size() {
        let (mut frame, own) = waiting_for_its_minimum();
        let wider = Rect {
            width: 440,
            height: 315,
            ..own
        };
        frame.resizing = true;
        frame.moved((wider.x, wider.y), Edges::Right);
        frame.proposal = Some((wider, Edges::Right));
        frame.dimensions = Some((440, 315));
        frame.place(AREA, false);
        frame.resizing = false;
        frame.limits.min = (330, 230);
        assert_eq!(frame.take_fit_request(), None);
    }
}
