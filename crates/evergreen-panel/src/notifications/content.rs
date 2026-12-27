// SPDX-License-Identifier: GPL-3.0-or-later
//! Turn what an application sent into bounded plain text and pixels.
//! Never open a supplied path or follow a link. Formatting is only taken out.
use crate::tasks::layout::measure;
use iced::{Font, widget::image::Handle};
use std::{collections::HashMap, time::Duration};
use zbus::Variant;

pub type Hints<'a> = HashMap<&'a str, Variant<'a>>;

const SIDE: i32 = 1024;
const ICON: u32 = 96;

/// Keep right-to-left letters. Drop controls and directional overrides,
/// which could reorder the text around them.
pub fn plain(value: &str, limit: usize) -> String {
    let mut text = String::new();
    let words = value.split_whitespace().map(|word| {
        word.chars().filter(|c| {
            !c.is_control() && !matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
    });
    let mut left = limit;
    for word in words {
        if !text.is_empty() && left > 0 {
            text.push(' ');
            left -= 1;
        }
        for c in word.take(left) {
            text.push(c);
            left -= 1;
        }
        if left == 0 {
            break;
        }
    }
    text
}

/// More than any card shows, also with long links in it.
const SOURCE: usize = 64 * 1024;
/// The tags of the specification and those that programs send anyway.
const TAGS: [&str; 24] = [
    "a", "b", "big", "body", "br", "center", "code", "div", "em", "font", "html", "i", "img", "li",
    "ol", "p", "qt", "s", "small", "span", "strong", "tt", "u", "ul",
];

/// Take formatting out of a body. Many programs send it without asking. What
/// is not clearly a tag or an entity stays, such as an address in brackets.
pub fn unmarked(value: &str) -> String {
    let mut rest = &value[..value.floor_char_boundary(SOURCE)];
    let mut text = String::with_capacity(rest.len());
    while let Some(start) = rest.find(['<', '&']) {
        text.push_str(&rest[..start]);
        rest = &rest[start..];
        let (meaning, length) = tag(rest)
            .or_else(|| entity(rest))
            .unwrap_or_else(|| (rest[..1].to_owned(), 1));
        text.push_str(&meaning);
        rest = &rest[length..];
    }
    text + rest
}

/// Up to `end`, but never past another tag. That also keeps this quick.
fn until(value: &str, end: u8, limit: usize) -> Option<&str> {
    let mut bytes = value.bytes().take(limit);
    let length = bytes.position(|b| b == end || b == b'<')?;
    (value.as_bytes()[length] == end).then(|| &value[..length])
}

/// What to show for the tag at the start, and its length.
fn tag(value: &str) -> Option<(String, usize)> {
    // Stop at a new tag even in a broken quote. No attribute can contain
    // markup, and a long run of unfinished tags costs one scan, not many.
    let source = value.strip_prefix('<')?;
    let source = &source[..source.floor_char_boundary(4096)];
    let source = source.split('<').next()?;
    let mut rest = source;
    let closing = rest.starts_with('/');
    rest = rest.strip_prefix('/').unwrap_or(rest);
    let end = rest.find(|c: char| c.is_whitespace() || matches!(c, '/' | '>'))?;
    let name = rest[..end].to_ascii_lowercase();
    if !TAGS.contains(&name.as_str()) {
        return None;
    }
    rest = &rest[end..];
    let mut alt = None;
    let length = loop {
        let next = rest.trim_start();
        if let Some(after) = next.strip_prefix('>').or_else(|| next.strip_prefix("/>")) {
            break 1 + source.len() - after.len();
        }
        if closing || next.len() == rest.len() {
            return None;
        }
        let (key, tail) = next.split_once('=')?;
        let key = key.trim_end();
        if key.is_empty()
            || !key
                .chars()
                .all(|c| c.is_alphanumeric() || "-_:.".contains(c))
        {
            return None;
        }
        let tail = tail.trim_start();
        // A greater-than sign inside a quoted value is ordinary text.
        let (attribute, after) = match tail.chars().next()? {
            quote @ ('"' | '\'') => tail[1..].split_once(quote)?,
            _ => {
                let (word, end) =
                    tail.split_at(tail.find(|c: char| c.is_whitespace() || c == '>')?);
                (word.strip_suffix('/').unwrap_or(word), end)
            }
        };
        rest = after;
        if key.eq_ignore_ascii_case("alt") {
            alt = Some(attribute);
        }
    };
    let meaning = match name.as_str() {
        "br" => "\n".into(),
        "p" | "div" | "li" if closing => "\n".into(),
        "img" => alt.map(unmarked).unwrap_or_default(),
        _ => String::new(),
    };
    Some((meaning, length))
}

fn entity(value: &str) -> Option<(String, usize)> {
    let name = until(value.strip_prefix('&')?, b';', 12)?;
    let meaning = match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        _ => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16),
                None => number.parse(),
            };
            char::from_u32(code.ok()?)?
        }
    };
    Some((meaning.into(), name.len() + 2))
}

/// Keep the sender's own line breaks. Browsers put the site on its own line.
pub fn paragraphs(value: &str, limit: usize) -> String {
    let mut text = String::new();
    let mut left = limit;
    for line in value.lines() {
        let line = plain(line, left);
        if !line.is_empty() {
            if !text.is_empty() {
                text.push('\n');
            }
            left -= line.chars().count();
            text.push_str(&line);
        }
        if left == 0 {
            break;
        }
    }
    text
}

/// Decided by the first letter, as a text field would.
pub fn right_to_left(value: &str) -> bool {
    value.chars().find(|c| c.is_alphabetic()).is_some_and(
        |c| matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}'),
    )
}

/// Reading time by length. An application can ask for more or less within
/// limits. Zero means it stays until someone acts on it.
pub fn stay(requested: i32, urgent: bool, chars: usize) -> Option<Duration> {
    match requested {
        _ if urgent => None,
        0 => None,
        1.. => Some(
            Duration::from_millis(requested as u64)
                .clamp(Duration::from_secs(4), Duration::from_secs(30)),
        ),
        _ => Some(Duration::from_millis(
            (4000 + 60 * chars as u64).clamp(6000, 12_000),
        )),
    }
}

pub fn text<'a>(hints: &'a Hints<'_>, key: &str) -> Option<&'a str> {
    match hints.get(key)? {
        Variant::Str(value) => Some(value.as_str()),
        _ => None,
    }
}

pub fn flag(hints: &Hints<'_>, key: &str) -> bool {
    matches!(hints.get(key), Some(Variant::Bool(true)))
}

pub fn urgent(hints: &Hints<'_>) -> bool {
    // The specification says byte. Scripts often send an integer.
    match hints.get("urgency") {
        Some(Variant::U8(level)) => *level == 2,
        Some(Variant::I32(level)) => *level == 2,
        Some(Variant::U32(level)) => *level == 2,
        _ => false,
    }
}

pub fn picture(hints: &Hints<'_>) -> Option<Handle> {
    let Variant::Structure(data) = ["image-data", "image_data", "icon_data"]
        .into_iter()
        .find_map(|key| hints.get(key))?
    else {
        return None;
    };
    let [
        Variant::I32(width),
        Variant::I32(height),
        Variant::I32(stride),
        Variant::Bool(_),
        Variant::I32(8),
        Variant::I32(channels @ 3..=4),
        Variant::Array(pixels),
    ] = data.fields()
    else {
        return None;
    };
    // Check the size before copying anything.
    if pixels.len() > (SIDE * SIDE * 4) as usize + 64 * SIDE as usize {
        return None;
    }
    let pixels = Vec::<u8>::try_from(pixels.try_clone().ok()?).ok()?;
    pixmap(*width, *height, *stride, *channels as usize, &pixels)
}

fn pixmap(width: i32, height: i32, stride: i32, channels: usize, data: &[u8]) -> Option<Handle> {
    if !(1..=SIDE).contains(&width) || !(1..=SIDE).contains(&height) {
        return None;
    }
    let row = width as usize * channels;
    let stride = usize::try_from(stride)
        .ok()
        .filter(|s| (row..=row + 64).contains(s))?;
    // The last row may leave out its padding.
    if data.len() < stride * (height as usize - 1) + row {
        return None;
    }
    let rgba: Vec<u8> = data
        .chunks(stride)
        .take(height as usize)
        .flat_map(|line| line[..row].chunks_exact(channels))
        .flat_map(|p| [p[0], p[1], p[2], p.get(3).copied().unwrap_or(255)])
        .collect();
    let mut image = image::RgbaImage::from_raw(width as u32, height as u32, rgba)?;
    if width.max(height) as u32 > ICON {
        image = image::DynamicImage::from(image)
            .thumbnail(ICON, ICON)
            .into_rgba8();
    }
    Some(Handle::from_rgba(
        image.width(),
        image.height(),
        image.into_raw(),
    ))
}

/// Wrap to at most `lines` and mark where the text was cut. The card needs
/// its exact height before the surface opens.
pub fn wrap(value: &str, width: f32, size: f32, font: Font, lines: usize) -> (String, usize) {
    if value.is_empty() {
        return (String::new(), 0);
    }
    let count = |text: &str| rows(text, width, size, font);
    let all = count(value);
    if all <= lines {
        return (value.to_owned(), all);
    }
    let ends: Vec<usize> = value.char_indices().map(|(i, _)| i).collect();
    let cut = |end: usize| format!("{}…", value[..ends[end]].trim_end());
    let (mut low, mut high) = (0, ends.len() - 1);
    while low < high {
        let middle = (low + high).div_ceil(2);
        if count(&cut(middle)) <= lines {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    (cut(low), lines)
}

fn rows(value: &str, width: f32, size: f32, font: Font) -> usize {
    use iced::advanced::text::{self, Paragraph as _};
    const LINE: f32 = 20.;
    let height = <iced::Renderer as text::Renderer>::Paragraph::with_text(text::Text {
        content: value,
        bounds: iced::Size::new(width, f32::INFINITY),
        size: iced::Pixels(size),
        line_height: text::LineHeight::Absolute(iced::Pixels(LINE)),
        font,
        align_x: text::Alignment::Left,
        align_y: iced::alignment::Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::WordOrGlyph,
    })
    .min_height();
    (height / LINE).round().max(1.) as usize
}

/// Up to three choices beside each other. Drop any that would not fit.
pub fn choices(actions: &[(String, String)], width: f32) -> usize {
    let mut left = width + 8.;
    actions
        .iter()
        .take(3)
        .take_while(|(_, label)| {
            left -= measure(label, 14., Font::DEFAULT).ceil() + 24. + 8.;
            left >= 0.
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_one_bounded_run_without_overrides() {
        assert_eq!(plain(" a\n\tb\u{202e}c\u{7} ", 40), "a bc");
        assert_eq!(plain("<b>1 < 2</b>", 40), "<b>1 < 2</b>");
        assert_eq!(plain("سلام دنيا", 40), "سلام دنيا");
        assert_eq!(plain(&"水 ".repeat(500), 9).chars().count(), 9);
        assert_eq!(plain("\n\t", 40), "");
        assert_eq!(
            paragraphs("site\r\n\n \n a  b \u{2028}c\n", 40),
            "site\na b c"
        );
        assert_eq!(paragraphs(&"ab\n".repeat(90), 5), "ab\nab\na");
        assert!(right_to_left("3. שלום world") && right_to_left("سلام"));
        assert!(!right_to_left("Hi سلام") && !right_to_left("42"));
    }

    #[test]
    fn formatting_goes_and_ordinary_text_stays() {
        for (sent, shown) in [
            (
                "Copied to <b>Documents</b>. See <a href='https://example.org/?a=1&amp;b=2'>details</a> &amp; more.",
                "Copied to Documents. See details & more.",
            ),
            ("One<br>two<BR/>three<br />four", "One\ntwo\nthree\nfour"),
            ("<p>First</p><p>Second</p>", "First\nSecond\n"),
            ("<span color=\"red\">Low</span> &lt;5%&gt;", "Low <5%>"),
            ("It&#39;s &#x201c;here&#x201D;", "It's “here”"),
            ("<img src='/a.png' alt='A &amp; B'/>!", "A & B!"),
            ("<img src='/a.png'/>", ""),
            ("<img alt='2 > 1 &amp; 4 > 3'/>!", "2 > 1 & 4 > 3!"),
            ("<img alt=Ready/>", "Ready"),
            ("<img data-alt='old' alt = 'new'/>", "new"),
            ("<IMG src='a' ALT=\"Saved &amp; ready\" />", "Saved & ready"),
            ("<a title='x > y' href='here'>link</a>", "link"),
            (
                "<span title='unfinished>words",
                "<span title='unfinished>words",
            ),
            ("if a <b and c=2> d", "if a <b and c=2> d"),
            // Once only. Somebody wrote about markup.
            ("Use &lt;b&gt; and &amp;amp;", "Use <b> and &amp;"),
            // Programs that send plain text without marking it.
            ("a < b && c > d", "a < b && c > d"),
            ("if a <b and c> d", "if a <b and c> d"),
            ("Ann <ann@example.org>", "Ann <ann@example.org>"),
            ("Vec<String> & <stdin>; R&D;", "Vec<String> & <stdin>; R&D;"),
            ("<b", "<b"),
            ("&#0;&#xd800;&#99999999;", "\0&#xd800;&#99999999;"),
            ("水<b>水</b>&水;", "水水&水;"),
        ] {
            assert_eq!(unmarked(sent), shown, "{sent}");
        }
        // Hostile input ends in time.
        let start = std::time::Instant::now();
        assert_eq!(unmarked(&"<".repeat(1 << 20)).len(), SOURCE);
        assert!(unmarked(&"水".repeat(1 << 20)).len() <= SOURCE);
        unmarked(&"<img alt='".repeat(1 << 17));
        unmarked(&"&".repeat(1 << 20));
        assert!(start.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn time_follows_length_urgency_and_the_request() {
        let secs = |n| Some(Duration::from_secs(n));
        assert_eq!(stay(-1, false, 10), secs(6));
        assert_eq!(stay(-1, false, 100), secs(10));
        assert_eq!(stay(-1, false, 900), secs(12));
        assert_eq!(stay(1, false, 10), secs(4));
        assert_eq!(stay(i32::MAX, false, 10), secs(30));
        assert_eq!(stay(0, false, 10), None);
        assert_eq!(stay(5000, true, 10), None);
    }

    #[test]
    fn pictures_need_consistent_sizes() {
        let Some(Handle::Rgba { pixels, .. }) = pixmap(1, 2, 4, 3, &[1, 2, 3, 0, 4, 5, 6]) else {
            panic!("a padded row without a padded end is valid");
        };
        assert_eq!(&pixels[..], &[1, 2, 3, 255, 4, 5, 6, 255]);
        for (w, h, stride, len) in [
            (0, 1, 4, 4),
            (-1, 1, 4, 4),
            (2, 2, 7, 16),
            (2, 2, 8, 15),
            (2, 2, -8, 16),
            (i32::MAX, i32::MAX, i32::MAX, 16),
            (1025, 1, 4100, 4100),
        ] {
            assert!(
                pixmap(w, h, stride, 4, &vec![0; len]).is_none(),
                "{w}x{h} {stride}"
            );
        }
        let large = pixmap(400, 200, 1600, 4, &vec![9; 1600 * 200]).unwrap();
        assert!(matches!(
            large,
            Handle::Rgba {
                width: 96,
                height: 48,
                ..
            }
        ));
    }

    #[test]
    fn long_text_is_cut_at_the_line_limit() {
        let (short, lines) = wrap("Saved", 280., 14., Font::DEFAULT, 3);
        assert_eq!((short.as_str(), lines), ("Saved", 1));
        assert_eq!(wrap("", 280., 14., Font::DEFAULT, 3).1, 0);
        assert_eq!(
            wrap("a\nb", 280., 14., Font::DEFAULT, 3),
            ("a\nb".into(), 2)
        );
        assert_eq!(
            wrap("a\nb\nc\nd", 280., 14., Font::DEFAULT, 3),
            ("a\nb\nc…".into(), 3)
        );
        let long = "The meeting moved to a later time. ".repeat(12);
        let (cut, lines) = wrap(&long, 280., 14., Font::DEFAULT, 3);
        assert_eq!(lines, 3);
        assert!(cut.ends_with('…') && cut.len() < long.len());
        assert_eq!(rows(&cut, 280., 14., Font::DEFAULT), 3);
        let (word, lines) = wrap(&"x".repeat(400), 280., 14., Font::DEFAULT, 2);
        assert!(lines == 2 && word.ends_with('…'));
    }
}
