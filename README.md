<p align="center">
  <img src="assets/nuvra.png" width="108" height="108" alt="Nuvra pixel fox">
</p>
<h1 align="center">Nuvra</h1>
<p align="center"><strong>Copy. Sketch. Convert.</strong><br>
A local desktop toolkit for your clipboard, sketches, images, text and files.</p>
<p align="center">
  <a href="#inside-nuvra">Features</a> · <a href="#privacy">Privacy</a> · <a href="#build">Build</a> · <a href="docs/ROADMAP.md">Roadmap</a>
</p>

> **0.8.0** · Rust + Slint · English by default
>
> [Download the latest Windows release](https://github.com/boranseasonnew/nuvra/releases/latest). Choose the Windows x64 installer or extract the portable ZIP. The source archive is also available on the release page.

![Nuvra on Windows](docs/media/home.png)

## Collect files across windows

Select the **Mini window** icon in the top right to keep a small Stash above other windows. Drop files into it, choose **Copy files**, then paste into the destination folder. **Expand** or **Esc** restores the workspace.

![Mini window on Windows](docs/media/mini.png)

Drag a file over Nuvra to open the fox folder. Move away to cancel. When a new file joins Stash, the sheet folds into the folder. The animation runs on Nuvra’s own timer, including when Windows animations are off. Use **Settings → Appearance → Animations** to switch to instant feedback. This preference is saved locally.

![File drop animation preview](docs/media/collect.gif)

## Find your tools

Press **Ctrl + P** or click the magnifying glass to search workspaces, settings and actions. Try “JSON”, “theme” or “QR”. Move with the arrow keys, press Enter to choose or Esc to cancel. Search runs locally on tool labels and aliases. It never scans your clipboard or documents.

![Search tools](docs/media/finder.png)

In **Text**, choose **Use result** to run another transformation on the output. Undo restores the previous input after applying a result or clearing the editor. In **QR**, generate a code and choose **Copy** to put the image on the clipboard.

Hover over a toolbar icon for its name and shortcut. The gear opens Settings. The fox changes expression and shows a short action badge as you work. The animation switch also controls the fox.

![Fox action previews](docs/media/fox.gif)

In Canvas, select the lined sheet beside **Text**, click an existing text object or note, edit the text and press Enter. Undo and redo include text edits.

## Inside Nuvra

| Workspace | What you can do |
| --- | --- |
| **Clipboard** | Inspect clips, filter by type or collection, save templates and select multiple entries to copy as text, pin or delete. Paste into the previous Windows app. |
| **Canvas** | Sketch across pages. Drag a selection, group, duplicate, rotate or reorder objects. Link objects with arrows and export PNG, SVG or PDF. |
| **Images** | Crop, redact, sample colors and add a watermark. Undo edits, compare compression and target a JPEG size. HEIC and AVIF input depends on installed Windows codecs. |
| **Capture** | Choose the primary display, virtual desktop or visible foreground window area on Windows. Set a delay, drag to select or press Esc to cancel. Run local OCR or send the result to Canvas. |
| **QR** | Generate a PNG from text or a link. Use Images → Read QR to decode a picture locally. Links never open automatically. |
| **Text** | Format JSON, change letter case, tidy whitespace or remove common tracking parameters from a URL. |
| **Stash** | Organize files across three shelves. Copy paths, export numbered copies or build a ZIP including folders. Original files stay in place. |

Use **Ctrl + K** inside Nuvra to open the radial menu. Press a number to switch workspaces or Esc to dismiss it. **Ctrl + 1–6** jumps directly to a tool and **Ctrl + 0** returns home.

![Quick menu](docs/media/wheel.png)

<details>
<summary>Explore the workspaces</summary>

![Clipboard history](docs/media/clipboard.png)
![Image tools](docs/media/images.png)
![Stash shelves](docs/media/stash.png)

![A diagram made in Canvas](docs/media/canvas.png)
![Cleaning a link in Text](docs/media/text.png)

</details>

## Drawing in Canvas

Pick a color from the 28 swatches or enter a six-digit HEX color and press Enter. To recolor existing strokes, select them first. Use the bottom slider, presets or numeric field to choose **1–150 px**. Pen, brush, highlighter and text each remember their own size while Canvas stays open. The sheet stays white in both themes.

| With the drawing area focused | Keys |
| --- | --- |
| Pen, brush, highlighter, eraser | P, B, H, E |
| Rectangle, ellipse, line, arrow | R, O, L, A |
| Text, select | T, V |
| Decrease or increase width by 1 px | [ or ] |
| Undo or redo | Ctrl + Z or Ctrl + Y |

Older builds through 0.7.0 cannot open projects containing widths above 80 px. Keep an editable copy for older clients or export a PNG, SVG or PDF for sharing.

## Windows shortcuts and theme

Open **Settings → Appearance** to follow the system theme or select light or dark. **Windows** controls login startup, closing to the tray, restoring position and size, and snapping Mini to the left or right edge. Mini can hide at a snapped edge and respond to Explorer drag events when enabled. If Windows does not send a drag event, drag over Nuvra. Drag a dotted handle from Stash into Explorer to copy one file or the whole selection.

In **Shortcuts**, disable the global shortcut before choosing a modifier pair and any letter or digit. The default combination is **Ctrl + Alt + N**. Choose the quick menu or clipboard panel as its destination. You can also swap workspace shortcuts. With the workspace focused, **Ctrl + Shift + V** opens the clipboard panel. Click the tray icon to restore the window or use **Windows → Quit** to exit.

![Dark mode settings](docs/media/settings.png)

All 22 bundled catalogs cover the interface labels and localized status vocabulary. Some messages are condensed outside English. Translation quality, installed fonts and bidirectional layout need wider testing. Windows OCR uses installed recognition languages independently of the interface.

## Update inside Nuvra

On Windows x64, open **Settings → Nuvra → Get update**. An optional startup check can notify you about new stable releases. Review the notes, request the download and restart after verification. Updates require a signed pair of [release assets](docs/UPDATES.md).

## What gets saved?

Canvas embeds scaled copies up to 1080 × 620 pixels. Projects support up to 16 images and a total size of 16 MiB. Use short notes as text outside the note area is clipped. Keep the original file for full-resolution work.

Canvas **Save** creates a new `.nuvra` file with pages, objects and connections. **Open** restores it. **PNG** exports the visible area at 1280 × 720. Click the zoom percentage to reset the view. The Hand style uses bundled Caveat. Click objects with Select to add or remove them from the selection. The eraser removes a whole object. Connections export as arrows. SVG preserves vector shapes and text and embeds bitmap images. PDF exports a single rasterized page.

**Settings → Canvas → Auto recovery** is off by default. It saves one unencrypted local recovery file every 15 seconds when the drawing changes and restores it at startup. Turning it off removes that file. Save named projects separately.

**Images → Compare** shows the encoded result and file size. Use the comparison slider to inspect the result. **Batch** converts original files with an optional output width. Edits to the preview apply only to the current image. For sensitive material, use **Redact**, export a new flattened image and verify the result before sharing. Reset can still restore the original inside Nuvra. Blurring and pixelation can leave details recognizable.

Both the portable and installed app use the account configuration directory for preferences. Extract the portable ZIP before launching Nuvra. Stash holds up to 256 file references for the current session. Image conversion writes a new file and exports only the first frame of animated files.

## Privacy

Clipboard monitoring starts **off**. Manual capture works while it is paused. By default all entries stay in memory until the app exits. Hiding to the tray keeps the session open.

Windows users can opt into **Settings → Clipboard → Encrypted text history**. Windows DPAPI protects stored snippets for the current account. This includes pinned text and links. Images stay in memory. Turning off storage removes the saved history file. Other programs running under the same account may be able to decrypt it. System clipboard history is separate.

Times are shown in UTC. Changing the search or filter clears the bulk selection. Unpinned items can expire after 5 minutes, 1 hour, 24 hours or 7 days. Checks run every 30 seconds and on restore. To exclude clipboard sources, save a comma-separated list of executable names. When this list is active, Nuvra also skips unidentified sources. Clipboard managers may change the reported owner. Direct paste replaces the system clipboard and requests focus for the previous window.

Keep monitoring paused when copying passwords or private data. Filters cannot recognize every secret. No account or hosted processing service is required.

## Build

Install stable Rust and the native build tools for your platform. Run these commands from the repository root.

~~~sh
cargo test --locked
cargo run --release --locked
~~~

Windows x64 is the packaged release target. [Desktop checks](https://github.com/boranseasonnew/nuvra/actions/workflows/check.yml) builds and tests the development source on Ubuntu and macOS (Apple Silicon and Intel) for branch pushes and pull requests. The UI checks use sample data and save screen captures for seven days. Manual runs also cover Windows x64 and ARM64. Native capture, OCR, tray integration, global shortcuts and signed updates are Windows features. See the [roadmap](docs/ROADMAP.md) for platform work and planned tools.
