<p align="center">
  <img src="assets/nuvra.png" width="108" height="108" alt="Nuvra pixel fox">
</p>
<h1 align="center">Nuvra</h1>
<p align="center"><strong>Copy. Sketch. Convert.</strong><br>
A local desktop toolkit for your clipboard, sketches, images, text and files.</p>
<p align="center">
  <a href="#inside-nuvra">Features</a> · <a href="#privacy">Privacy</a> · <a href="#build">Build</a> · <a href="docs/ROADMAP.md">Roadmap</a>
</p>

> **0.6.0 preview** · Rust + Slint · Windows first · English by default

![Nuvra on Windows](docs/media/home.png)

## Collect files across windows

Select the **Mini window** icon in the top right to keep a small Stash above other windows. Drop files into it, choose **Copy files**, then paste into the destination folder. **Expand** or **Esc** restores the workspace.

![Mini window on Windows](docs/media/mini.png)

Drag a file over Nuvra to open the fox folder. Move away to cancel. When a new file joins Stash, the sheet folds into the folder. The animation runs on Nuvra’s own timer, including when Windows animations are off. Use **Settings → Appearance → Animations** to switch to instant feedback. This preference is saved locally.

![File drop animation preview](docs/media/collect.gif)

## Find your tools

Hover over a toolbar icon for its name and shortcut. The gear opens Settings. The fox changes expression and shows a short action badge as you work. The animation switch also controls the fox.

![Fox action previews](docs/media/fox.gif)

In Canvas, select the lined sheet beside **Text**, click an existing text object or note, edit the text and press Enter. Undo and redo include text edits.

## Inside Nuvra

| Workspace | What you can do |
| --- | --- |
| **Clipboard** | Search text, links, images, HEX colors and code. Cycle the star through collections A, B and C. Send a clip to Text or paste it into the previous Windows app. |
| **Canvas** | Select multiple objects, change layer order, resize or connect two objects with an arrow. Draw with grid and alignment guides. Export PNG, SVG or PDF. |
| **Images** | Choose a region tool and drag across the picture. Crop, blur, pixelate or cover pixels in black. Extract a HEX palette, compare compression or save a PDF. |
| **Capture** | On Windows, select a region of the primary display inside Nuvra. Press Esc to cancel. Choose an installed OCR language to extract text or add the result to Canvas. |
| **QR** | Generate a PNG from text or a link. Use Images → Read QR to decode a picture locally. Links never open automatically. |
| **Text** | Format JSON, change letter case, tidy whitespace or remove common tracking parameters from a URL. |
| **Stash** | Drop files from several folders into Nuvra. Copy the files or their paths together without moving the originals. |

Use **Ctrl + K** inside Nuvra to open the radial menu. Press a number to switch workspaces or Esc to dismiss it. **Ctrl + 1–6** jumps directly to a tool and **Ctrl + 0** returns home.

![Quick menu](docs/media/wheel.png)

<details>
<summary>See Canvas and Text tools</summary>

![A diagram made in Canvas](docs/media/canvas.png)
![Cleaning a link in Text](docs/media/text.png)

</details>

## Windows shortcuts and theme

Open **Settings → Appearance** to follow the system theme or select light or dark. **Windows** controls login startup, closing to the tray, restoring position and size, and snapping Mini to the left or right edge. Mini can open when files enter the window. Drag a dotted handle from Stash into Explorer to copy one file or the whole selection.

In **Shortcuts**, disable the global shortcut before choosing a modifier pair and any letter or digit. The default combination is **Ctrl + Alt + N**. Enable it to open the quick menu from another app. Click the tray icon to restore the window or use **Windows → Quit** to exit.

![Dark mode settings](docs/media/settings.png)

All 22 bundled catalogs cover the interface labels and localized status vocabulary. Some messages are condensed outside English. Translation quality, installed fonts and bidirectional layout need wider testing. Windows OCR uses installed recognition languages independently of the interface.

## Update inside Nuvra

On Windows, open **Settings → Nuvra → Get update**. Nuvra contacts GitHub only on request, verifies the signature of a newer stable build and installs it locally. Quit and reopen to switch versions. Updates require a signed pair of [release assets](docs/UPDATES.md). Source-only commits will not trigger an update.

## What gets saved?

Canvas embeds scaled copies up to 1080 × 620 pixels. Projects support up to 16 images and a total size of 16 MiB. Use short notes as text outside the note area is clipped. Keep the original file for full-resolution work.

Canvas **Save** creates a new `.nuvra` file with the current drawing and viewport. **Open** restores it. **PNG** exports the visible area at 1280 × 720. Click the zoom percentage to reset the view. The Hand style uses bundled Caveat. Click objects with Select to add or remove them from the selection. The eraser removes a whole object. Connections export as arrows. SVG keeps simple shapes and lines as vectors and embeds raster layers for other objects. PDF exports a single rasterized page.

**Settings → Canvas → Auto recovery** is off by default. It saves one unencrypted local recovery file every 15 seconds when the drawing changes and restores it at startup. Turning it off removes that file. Save named projects separately.

**Images → Compare** shows the encoded result and file size. Hold the image to view the input. **Batch** converts selected original files at their native resolution using the chosen format and quality. Edits to the preview apply only to the current image. For sensitive material, use **Redact**, export a new flattened image and verify the result before sharing. Reset can still restore the original inside Nuvra. Blurring and pixelation can leave details recognizable.

Theme, motion, language and global shortcut preferences persist in the user configuration directory. Stash holds up to 256 file references for the current session. Image conversion writes a new file and exports only the first frame of animated files.

## Privacy

Clipboard monitoring starts **off**. Manual capture works while it is paused. By default all entries stay in memory until the app exits. Hiding to the tray keeps the session open.

Windows users can opt into **Settings → Clipboard → Encrypted text history**. Windows DPAPI protects stored snippets for the current account. This includes pinned text and links. Images stay in memory. Turning off storage removes the saved history file. Other programs running under the same account may be able to decrypt it. System clipboard history is separate.

Unpinned items can expire after 5 minutes, 1 hour, 24 hours or 7 days. Checks run every 30 seconds and on restore. To exclude clipboard sources, save a comma-separated list of executable names. When this list is active, Nuvra also skips unidentified sources. Clipboard managers may change the reported owner. Direct paste replaces the system clipboard and requests focus for the previous window.

Keep monitoring paused when copying passwords or private data. Filters cannot recognize every secret. No account or hosted processing service is required.

## Build

Install stable Rust and the native build tools for your platform. Run these commands from the repository root.

~~~sh
cargo test --locked
cargo run --release --locked
~~~

Windows x64 is the first test target. macOS and Linux builds still need native verification. See the [roadmap](docs/ROADMAP.md) for platform work and planned tools.
