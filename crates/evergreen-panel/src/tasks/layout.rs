// SPDX-License-Identifier: GPL-3.0-or-later
//! Use the width left by the other controls, including a changing tray.
use std::{borrow::Cow, ops::Range};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

const MAX: f32 = 188.;
const MIN: f32 = 112.;
pub const MORE: f32 = 56.;
pub const ROWS: usize = 5;

#[derive(Debug)]
pub struct Layout {
    pub visible: Range<usize>,
    pub hidden: usize,
    pub button: f32,
    pub gap: f32,
}

impl Layout {
    pub fn new(width: f32, count: usize, focus: usize) -> Self {
        let gap = if count as f32 * (MAX + 5.) - 5. <= width {
            5.
        } else {
            2.
        };
        let slots = if count as f32 * (MIN + gap) - gap <= width {
            count
        } else {
            ((width - MORE) / (MIN + gap)) as usize
        };
        let available = width - if slots < count { MORE + gap } else { 0. };
        let button = ((available + gap) / slots.max(1) as f32 - gap)
            .clamp(0., MAX)
            .floor();
        Self {
            visible: page(count, focus, slots),
            hidden: count - slots,
            button,
            gap,
        }
    }

    pub fn x(&self, index: usize) -> f32 {
        (index - self.visible.start) as f32 * (self.button + self.gap)
    }

    pub fn first_hidden(&self) -> Option<usize> {
        (self.hidden > 0).then_some(if self.visible.start > 0 {
            0
        } else {
            self.visible.end
        })
    }
}

pub fn page(count: usize, index: usize, capacity: usize) -> Range<usize> {
    let size = capacity.min(count);
    let start = (index / size.max(1) * size).min(count - size);
    start..start + size
}

// Keep both ends of a document name without splitting a combining sequence.
// Column counts are an estimate. The shaped text is also clipped to its cell.
pub fn compact(title: &str, width: f32) -> Cow<'_, str> {
    let columns = (width / 7.5) as usize;
    if title.width() <= columns {
        return readable(Cow::Borrowed(title));
    }
    let side = columns.saturating_sub(1) / 2;
    let mut left = 0;
    let mut right = title.len();
    let mut budget = columns / 2;
    for (offset, cluster) in title.grapheme_indices(true) {
        let Some(rest) = budget.checked_sub(cluster.width()) else {
            break;
        };
        left = offset + cluster.len();
        budget = rest;
    }
    budget = side;
    for (offset, cluster) in title.grapheme_indices(true).rev() {
        let Some(rest) = budget.checked_sub(cluster.width()) else {
            break;
        };
        right = offset;
        budget = rest;
    }
    readable(Cow::Owned(format!(
        "{}…{}",
        &title[..left],
        &title[right..]
    )))
}

// A numeric filename at the end of an RTL line can display as odt.02.
// Mark the start of the ASCII filename in the display string only.
pub fn readable(mut title: Cow<'_, str>) -> Cow<'_, str> {
    if !title.is_ascii() {
        let offset = title
            .trim_end_matches(|c: char| c.is_ascii_alphanumeric() || c == '.')
            .len();
        if let Some((number, ext)) = title[offset..].split_once('.')
            && !number.is_empty()
            && number.bytes().all(|b| b.is_ascii_digit())
            && ext.starts_with(|c: char| c.is_ascii_alphabetic())
        {
            title.to_mut().insert(offset, '\u{200e}');
        }
    }
    title
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_before_hiding_and_always_reserve_the_count() {
        let normal = Layout::new(440., 2, 0);
        assert_eq!((normal.button, normal.gap, normal.hidden), (188., 5., 0));
        let exact = Layout::new(340., 3, 0);
        assert_eq!((exact.button, exact.gap, exact.hidden), (112., 2., 0));
        for width in [0., 55., 56., 169., 170., 278., 339.75, 640., 1280.] {
            for count in [0usize, 1, 2, 5, 10, 1024] {
                for focus in [0, count.saturating_sub(1)] {
                    let plan = Layout::new(width, count, focus);
                    let n = plan.visible.len();
                    assert_eq!(n + plan.hidden, count);
                    if n > 0 {
                        assert!(plan.visible.contains(&focus));
                        assert!((MIN..=MAX).contains(&plan.button));
                        let extra = if plan.hidden > 0 { MORE + plan.gap } else { 0. };
                        assert!(plan.x(plan.visible.end - 1) + plan.button + extra <= width);
                    }
                    assert_eq!(
                        plan.first_hidden(),
                        (0..count).find(|i| !plan.visible.contains(i))
                    );
                }
            }
        }
    }

    #[test]
    fn preserve_distinct_suffixes_and_whole_graphemes() {
        assert_eq!(compact("Draft", 120.), "Draft");
        assert_eq!(compact("تقرير — 02.odt", 220.), "تقرير — \u{200e}02.odt");
        assert_eq!(compact("تقرير — 02.35", 220.), "تقرير — 02.35");
        let a = compact("Project report for December 2026 A.odt", 112.);
        let b = compact("Project report for December 2026 B.odt", 112.);
        assert_ne!(a, b);
        assert!(a.starts_with("Project…") && a.ends_with("A.odt"));
        assert_eq!(compact("ábcdefghijklمذكرة", 52.5), "ábc…كرة");
        assert_eq!(compact("文書名長い例文書名", 52.5), "文…名");
        assert!(compact("تقرير المشروع للربع الأخير — 02.odt", 97.5).ends_with("\u{200e}02.odt"));
    }
}
