# Three lines on the Start button

Work ID: L49. Date: 2026-12-24. Replaces the drawing from [L45](2026-12-23-start-button.md). The button keeps its size, its fills and its place.

After a day with the green tree the maintainer no longer liked it. Six other pictures, such as a small sky and a miniature of the wallpaper, did not appeal either. They then asked for the classic menu symbol and chose this form out of six.

## Design check

| Question | Choice | Reason |
| --- | --- | --- |
| What does it show? | Three lines, each shorter than the one above | Three lines are the usual sign for a menu. The steps set it apart from the plain symbol inside application windows. |
| Which color? | The white of the other shell symbols | It belongs to the bar and does not compete with the application icons. |
| How thick? | 2.4 pixels at 26 pixels, centered on whole pixels | All three lines look equally sharp at 100%. |
| Where else is it? | On the About page in Settings | One [drawing](../../crates/evergreen-settings/src/theme.rs) serves both. |

## Checks

- Formatting, Clippy, 259 unit tests and the sound test passed.
- 17 [session cases](../../crates/evergreen-session/tests/private.rs) that use the menu, the button or Show desktop passed in software. The hover check looks for the middle line.
- Pictures of a private session show the button at rest and with Start open, and the About page.

## Remaining

- The drawing does not turn around in the mirrored layout.
- The picture on the home page still shows an older button.
