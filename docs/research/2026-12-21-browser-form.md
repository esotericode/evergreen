# L08 · Clipboard and file selection in a browser draft

**2026-12-21 · [M4](../../ROADMAP.md) · [Q8–Q10](../QUALITY.md) · Synthetic data**

The [browser workflow](../COMPATIBILITY.md) uses a local [form](../../scripts/tests/form.html). Firefox and Google Chrome can exchange a multiline draft with KWrite and paste a GTK image into the same page. The window manager already returns focus to the draft after file selection and cancellation. No shell component needs to read or store clipboard contents.

## Reproduce

Follow [Development](../DEVELOPMENT.md) for browser setup, GTK 4 with PyGObject, KWrite, River and the render node. Run each case separately.

```sh
./scripts/check-apps form-firefox
./scripts/check-apps form-chrome
./scripts/check-apps form-lxqt-firefox
./scripts/check-apps form-lxqt-chrome
```

The first pair exercises the GTK file picker. For the second pair also install `xdg-desktop-portal-lxqt`. The [test driver](../../scripts/tests/applications.py) sets the [FileChooser preference](https://flatpak.github.io/xdg-desktop-portal/docs/portals.conf.html) only inside its temporary home. It keeps GTK as the fallback for unrelated interfaces. Each run uses a separate offline namespace, Wayland socket, private D-Bus and fresh browser profile. Keep the real browser sandboxes enabled. The tests inspect synthetic application protocol traces. Never run them against a personal desktop or an authentication prompt.

1. Copy two lines of text from KWrite, including accented text, Japanese characters and an emoji. In the automated headless cases find the painted field, click it and wait for the page to confirm the click. Type two lines into the page. Require a page acknowledgment of the first letter, the full typed draft and the exact pasted string.
2. Give a separate [GTK window](../../scripts/tests/image-clipboard.py) focus and press Ctrl+C. Use Alt+Tab to return to the browser. Paste the PNG and check its dimensions and exact red and blue pixels. The existing text must stay intact.
3. Press F8 and inspect the active chooser’s parent in River. Cancel with Escape. Require the page’s cancel event, an empty selection and a typed letter without clicking. Reopen, select a synthetic attachment and compare its name and contents. Match both [OpenFile](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.FileChooser.html) calls to the selected backend using method headers and the owner of its bus name.
4. In headless tests only, acquire a synthetic compositor lock, check that tasks disappear, restart the panel and sample the black cover. Release only the fixture’s own lock. Verify the browser regains keyboard focus and accepts another letter into the same draft.
5. Copy the draft back into KWrite, save and compare the bytes, accepting the editor’s optional final newline. Close the editor. Press F9 in the browser, then compare the exact download bytes and confirm the configured Downloads directory contains only that file. Dismiss the download UI with Escape, check another letter reaches the page and close the browser.

## Results

On the dedicated laptop, both browsers completed a scripted pass on the physical 1920 × 1080 display in a disposable local session. Firefox 162.0.1 and Google Chrome 159.0.8154.112 passed the text, image, cancellation, attachment, focus, round trip and download checks. This used the GTK picker configuration with River 0.5.2 and a virtual keyboard. The physical run preceded the extra provider identity, initial click and post-download letter checks. It skipped the synthetic lock and panel restart. Keep automated input away from the login screen.

| Final headless series | Firefox | Chrome |
|---|---|---|
| Intel render node, GTK | 3/3 | 3/3 |
| Intel render node, LXQt | 3/3 | 3/3 |
| Software rendering, GTK | 5/5 | 5/5 |

The Intel runs used xdg-desktop-portal 1.22.2 with GTK 1.15.3 and LXQt 1.5.0. The final headless cases verified the chosen provider, first typed letter after clicking, and draft recovery after panel replacement under lock. River still logged frame warnings.

Two timing issues showed up while developing the check. On software rendering, Firefox sometimes missed input sent as soon as the new page reported focus, even after the field appeared. The scripted click now establishes the initial insertion point. Twelve consecutive Firefox runs passed with the click before the final series. Keep immediate typing into a newly opened tab under observation. Separately, closing Firefox as soon as the download bytes matched once left an extra task and timed out. The test now checks the page accepts input again before closing. Neither change alters browser or manager behavior.

## Limits

All clipboard owners stay alive through the corresponding paste. There is no clipboard history or retention test. The portal checks cover native clients requesting an attachment. A browser download written to its normal directory does not exercise a SaveFile portal. Flatpak document permissions, a GTK-free environment and selecting a default provider remain separate work. The automated lock cycle never authenticates a user or suspends the machine.
